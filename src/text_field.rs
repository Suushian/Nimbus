//! A single-line text field.
//!
//! GPUI ships no text-input widget, so this module builds one:
//!
//! * [`TextField`] implements [`EntityInputHandler`], which is how the platform
//!   delivers text (including IME composition) into the app.
//! * [`TextElement`] is a custom [`gpui::Element`] that shapes the text, paints
//!   the selection and the caret, and registers the input handler with the
//!   window.
//!
//! The implementation is deliberately small: single line, no clipboard history,
//! no undo stack — just the behaviours a task title needs.

use std::ops::Range;
use std::time::{Duration, Instant};

use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, ElementInputHandler, Entity, EntityInputHandler,
    FocusHandle, Focusable, GlobalElementId, InspectorElementId, LayoutId, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Point, ShapedLine, SharedString, SpringConfig, SpringState, Style, TextAlign,
    TextRun, UTF16Selection, UnderlineStyle, Window, div, fill, point, prelude::*, px, rgba, size,
};

gpui::actions!([
    Backspace,
    Delete,
    Left,
    Right,
    SelectLeft,
    SelectRight,
    SelectAll,
    Home,
    End,
    Paste,
    Copy,
    Cut,
    WordLeft,
    WordRight,
    SelectWordLeft,
    SelectWordRight,
    DeleteWordBack,
    DeleteWordForward,
    UndoText,
    RedoText,
]);

/// Caret glide spring — the theme's snappy preset, driven in pixel units.
const CARET_SPRING: SpringConfig = crate::theme::SPRING_SNAPPY;
/// Insertion-pop spring, driven in normalised 0..=1 progress.
const POP_SPRING: SpringConfig = crate::theme::SPRING_SNAPPY;
/// Caret settle tolerance, in pixels.
const CARET_EPSILON_PX: f32 = 0.25;
/// Insertion-pop settle tolerance, in normalised progress.
const POP_EPSILON: f32 = 0.02;

/// A just-inserted run of text still popping into place: it starts a few
/// pixels raised and faded, then its spring settles it over ~150 ms.
struct InsertionAnim {
    /// Byte range of the inserted text in the current content.
    range: Range<usize>,
    spring: SpringState,
    updated_at: Instant,
}

/// A restorable point in the editor: content plus the selection that
/// belonged with it, captured before an edit so undo can put both back.
#[derive(Clone)]
struct EditSnapshot {
    content: SharedString,
    selected_range: Range<usize>,
    reversed: bool,
}

/// State of the text field.
pub struct TextField {
    focus_handle: FocusHandle,
    content: SharedString,
    placeholder: SharedString,
    placeholder_color: gpui::Hsla,
    /// Text colour while the field has content.
    text_color: gpui::Hsla,
    caret_color: gpui::Hsla,
    selection_color: gpui::Hsla,
    font_size: Pixels,
    line_height: Pixels,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    last_layout: Option<ShapedLine>,
    last_bounds: Option<Bounds<Pixels>>,
    is_selecting: bool,
    /// The most recent insertion, still popping into place.
    insertion_anim: Option<InsertionAnim>,
    /// Spring driving the caret's displayed x (in px). `None` until the
    /// first paint positions it at the target.
    caret_spring: Option<SpringState>,
    caret_updated_at: Option<Instant>,
    /// Undo history (most recent last), bounded; each entry is the state
    /// before its edit. Cleared when the field is seeded programmatically.
    undo_stack: Vec<EditSnapshot>,
    redo_stack: Vec<EditSnapshot>,
    /// `(when, caret end)` of the latest contiguous typing run, so a burst
    /// of typed characters undoes as one step instead of one letter each.
    insert_run: Option<(Instant, usize)>,
}

impl TextField {
    /// A field sized for the task composer: 15px text on a 22px line.
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self::base(cx)
            .with_placeholder("Add a task…")
            .with_font(px(15.0), px(22.0))
    }

    /// A compact field for the sidebar search box: 13px text on an 18px line.
    pub fn search(cx: &mut Context<Self>) -> Self {
        Self::base(cx)
            .with_placeholder("Search")
            .with_font(px(13.0), px(18.0))
    }

    fn base(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            content: SharedString::new_static(""),
            placeholder: SharedString::new_static(""),
            // Matches theme.text_faint (kept in sync by hand: the field is
            // constructed before/outside a Theme value).
            placeholder_color: rgba(0x75808EFF).into(),
            text_color: rgba(0xE7EAF0FF).into(),
            caret_color: rgba(0x38BDF8FF).into(),
            selection_color: rgba(0x38BDF840).into(),
            font_size: px(14.0),
            line_height: px(20.0),
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            last_layout: None,
            last_bounds: None,
            is_selecting: false,
            insertion_anim: None,
            caret_spring: None,
            caret_updated_at: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            insert_run: None,
        }
    }

    /// Sets the greyed-out hint shown while the field is empty.
    pub fn with_placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Replaces the placeholder at runtime (interface-language switch).
    /// The text-field colours are untouched.
    pub fn set_placeholder(&mut self, placeholder: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.placeholder = placeholder.into();
        cx.notify();
    }

    /// Sets the type size and the line box it is laid out in.
    pub fn with_font(mut self, font_size: Pixels, line_height: Pixels) -> Self {
        self.font_size = font_size;
        self.line_height = line_height;
        self
    }

    /// Overrides the colours used for text, the caret and the selection.
    pub fn with_colors(
        mut self,
        text_color: gpui::Hsla,
        caret_color: gpui::Hsla,
        selection_color: gpui::Hsla,
    ) -> Self {
        self.text_color = text_color;
        self.caret_color = caret_color;
        self.selection_color = selection_color;
        self
    }

    /// Re-colours the field at runtime (theme changes). Paint reads these
    /// fields every frame, so a notify is all it takes.
    pub fn set_colors(
        &mut self,
        text_color: gpui::Hsla,
        placeholder_color: gpui::Hsla,
        caret_color: gpui::Hsla,
        selection_color: gpui::Hsla,
        cx: &mut Context<Self>,
    ) {
        self.text_color = text_color;
        self.placeholder_color = placeholder_color;
        self.caret_color = caret_color;
        self.selection_color = selection_color;
        cx.notify();
    }

    pub fn content(&self) -> &SharedString {
        &self.content
    }

    pub fn is_empty(&self) -> bool {
        self.content.is_empty()
    }

    pub fn is_focused(&self, window: &Window) -> bool {
        self.focus_handle.is_focused(window)
    }

    pub fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.content = SharedString::new_static("");
        self.selected_range = 0..0;
        self.selection_reversed = false;
        self.marked_range = None;
        self.last_layout = None;
        self.last_bounds = None;
        self.is_selecting = false;
        self.insertion_anim = None;
        self.caret_spring = None;
        self.caret_updated_at = None;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.insert_run = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    /// Replaces the whole content and selects it all — used to seed an
    /// inline rename editor, so the user can type over the old name or
    /// collapse the selection with the arrow keys and edit in place.
    pub fn set_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.content = text.into();
        self.selected_range = 0..self.content.len();
        self.selection_reversed = false;
        self.marked_range = None;
        self.is_selecting = false;
        self.insertion_anim = None;
        self.caret_spring = None;
        self.caret_updated_at = None;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.insert_run = None;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    fn move_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        self.selected_range = offset..offset;
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn select_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        if self.selection_reversed {
            self.selected_range.start = offset;
        } else {
            self.selected_range.end = offset;
        }
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn previous_boundary(&self, offset: usize) -> usize {
        self.content[..offset]
            .char_indices()
            .next_back()
            .map(|(index, _)| index)
            .unwrap_or(0)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        self.content[offset..]
            .char_indices()
            .nth(1)
            .map(|(index, _)| offset + index)
            .unwrap_or(self.content.len())
    }

    fn prev_char(&self, offset: usize) -> Option<(usize, char)> {
        if offset == 0 {
            return None;
        }
        let start = self.previous_boundary(offset);
        self.content[start..offset].chars().next().map(|ch| (start, ch))
    }

    fn next_char(&self, offset: usize) -> Option<(usize, char)> {
        if offset >= self.content.len() {
            return None;
        }
        let ch = self.content[offset..].chars().next()?;
        Some((offset + ch.len_utf8(), ch))
    }

    /// Character classes word motion steps over: whitespace, word
    /// characters (alphanumeric in any script, plus `_`), and everything
    /// else. A jump crosses one run of a single class.
    fn char_class(ch: char) -> u8 {
        if ch.is_whitespace() {
            0
        } else if ch.is_alphanumeric() || ch == '_' {
            1
        } else {
            2
        }
    }

    fn word_boundary_left(&self, offset: usize) -> usize {
        let mut pos = offset;
        while let Some((start, ch)) = self.prev_char(pos) {
            if ch.is_whitespace() {
                pos = start;
            } else {
                break;
            }
        }
        let Some((_, first)) = self.prev_char(pos) else {
            return pos;
        };
        let class = Self::char_class(first);
        while let Some((start, ch)) = self.prev_char(pos) {
            if Self::char_class(ch) == class {
                pos = start;
            } else {
                break;
            }
        }
        pos
    }

    fn word_boundary_right(&self, offset: usize) -> usize {
        let mut pos = offset;
        while let Some((end, ch)) = self.next_char(pos) {
            if ch.is_whitespace() {
                pos = end;
            } else {
                break;
            }
        }
        let Some((_, first)) = self.next_char(pos) else {
            return pos;
        };
        let class = Self::char_class(first);
        while let Some((end, ch)) = self.next_char(pos) {
            if Self::char_class(ch) == class {
                pos = end;
            } else {
                break;
            }
        }
        pos
    }

    /// The run of same-class characters around `offset` (for double-click
    /// word selection).
    fn word_range_at(&self, offset: usize) -> Range<usize> {
        if self.content.is_empty() {
            return 0..0;
        }
        let probe = if offset < self.content.len() {
            offset
        } else {
            self.previous_boundary(offset)
        };
        let Some((_, ch)) = self.next_char(probe) else {
            return offset..offset;
        };
        let class = Self::char_class(ch);
        let mut start = probe;
        while let Some((s, c)) = self.prev_char(start) {
            if Self::char_class(c) == class {
                start = s;
            } else {
                break;
            }
        }
        let mut end = probe;
        while let Some((e, c)) = self.next_char(end) {
            if Self::char_class(c) == class {
                end = e;
            } else {
                break;
            }
        }
        start..end
    }

    fn snapshot(&self) -> EditSnapshot {
        EditSnapshot {
            content: self.content.clone(),
            selected_range: self.selected_range.clone(),
            reversed: self.selection_reversed,
        }
    }

    /// Records the pre-edit state for undo. A contiguous typing burst
    /// (caret continuing where the last insert stopped, under a second
    /// apart) shares the step already recorded, so undo removes the run
    /// rather than one letter at a time. Any edit clears the redo future.
    fn push_history(&mut self, range: &Range<usize>, new_text: &str) {
        if range.is_empty() && new_text.is_empty() {
            return;
        }
        let grouped = !new_text.is_empty()
            && range.is_empty()
            && matches!(self.insert_run, Some((at, end)) if end == range.start && at.elapsed() < Duration::from_secs(1));
        if !grouped {
            self.undo_stack.push(self.snapshot());
            if self.undo_stack.len() > 100 {
                self.undo_stack.remove(0);
            }
        }
        self.redo_stack.clear();
        self.insert_run = if !new_text.is_empty() && range.is_empty() {
            Some((Instant::now(), range.start + new_text.len()))
        } else {
            None
        };
    }

    fn restore(&mut self, snap: EditSnapshot, window: &mut Window, cx: &mut Context<Self>) {
        self.content = snap.content;
        self.selected_range = snap.selected_range;
        self.selection_reversed = snap.reversed;
        self.marked_range = None;
        self.insertion_anim = None;
        self.caret_spring = None;
        self.caret_updated_at = None;
        self.insert_run = None;
        window.notify_text_input_changed(&self.focus_handle);
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;
        for ch in self.content.chars() {
            if utf16_count >= offset {
                break;
            }
            utf16_count += ch.len_utf16();
            utf8_offset += ch.len_utf8();
        }
        utf8_offset
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16_offset = 0;
        let mut utf8_count = 0;
        for ch in self.content.chars() {
            if utf8_count >= offset {
                break;
            }
            utf8_count += ch.len_utf8();
            utf16_offset += ch.len_utf16();
        }
        utf16_offset
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn range_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range.start)..self.offset_from_utf16(range.end)
    }

    fn index_for_mouse_position(&self, position: Point<Pixels>) -> usize {
        if self.content.is_empty() {
            return 0;
        }
        let (Some(bounds), Some(line)) = (self.last_bounds.as_ref(), self.last_layout.as_ref())
        else {
            return 0;
        };
        if position.y < bounds.top() {
            return 0;
        }
        if position.y > bounds.bottom() {
            return self.content.len();
        }
        line.closest_index_for_x(position.x - bounds.left())
    }

    // -- actions -----------------------------------------------------------

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let previous = self.previous_boundary(self.cursor_offset());
            if self.cursor_offset() == previous {
                return;
            }
            self.select_to(previous, window, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let next = self.next_boundary(self.cursor_offset());
            if self.cursor_offset() == next {
                return;
            }
            self.select_to(next, window, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn left(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.previous_boundary(self.cursor_offset()), window, cx);
        } else {
            self.move_to(self.selected_range.start, window, cx);
        }
    }

    fn right(&mut self, _: &Right, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.next_boundary(self.selected_range.end), window, cx);
        } else {
            self.move_to(self.selected_range.end, window, cx);
        }
    }

    fn select_left(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.previous_boundary(self.cursor_offset()), window, cx);
    }

    fn select_right(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next_boundary(self.cursor_offset()), window, cx);
    }

    fn select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
        self.select_to(self.content.len(), window, cx);
    }

    fn home(&mut self, _: &Home, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
    }

    fn end(&mut self, _: &End, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.content.len(), window, cx);
    }

    fn word_left(&mut self, _: &WordLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.word_boundary_left(self.cursor_offset()), window, cx);
    }

    fn word_right(&mut self, _: &WordRight, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.word_boundary_right(self.cursor_offset()), window, cx);
    }

    fn select_word_left(&mut self, _: &SelectWordLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.word_boundary_left(self.cursor_offset()), window, cx);
    }

    fn select_word_right(&mut self, _: &SelectWordRight, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.word_boundary_right(self.cursor_offset()), window, cx);
    }

    fn delete_word_back(&mut self, _: &DeleteWordBack, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let target = self.word_boundary_left(self.cursor_offset());
            if target == self.cursor_offset() {
                return;
            }
            self.select_to(target, window, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn delete_word_forward(&mut self, _: &DeleteWordForward, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let target = self.word_boundary_right(self.cursor_offset());
            if target == self.cursor_offset() {
                return;
            }
            self.select_to(target, window, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn undo_text(&mut self, _: &UndoText, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(snap) = self.undo_stack.pop() {
            self.redo_stack.push(self.snapshot());
            self.restore(snap, window, cx);
        }
    }

    fn redo_text(&mut self, _: &RedoText, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(snap) = self.redo_stack.pop() {
            self.undo_stack.push(self.snapshot());
            self.restore(snap, window, cx);
        }
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.replace_text_in_range(None, &text.replace('\n', " "), window, cx);
        }
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
        }
    }

    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
            self.replace_text_in_range(None, "", window, cx);
        }
    }

    // -- pointer -----------------------------------------------------------

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.is_selecting = true;
        window.request_virtual_keyboard();
        let index = self.index_for_mouse_position(event.position);
        if event.click_count >= 2 && !event.modifiers.shift {
            // Double-click selects the word (or run) under the pointer.
            let range = self.word_range_at(index);
            self.move_to(range.start, window, cx);
            self.select_to(range.end, window, cx);
        } else if event.modifiers.shift {
            self.select_to(index, window, cx);
        } else {
            self.move_to(index, window, cx);
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.is_selecting = false;
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_selecting {
            self.select_to(self.index_for_mouse_position(event.position), window, cx);
        }
    }
}

impl EntityInputHandler for TextField {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range),
            reversed: self.selection_reversed,
        })
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selected_range = self.range_from_utf16(&range_utf16);
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn text_length_utf16(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.content.encode_utf16().count())
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked_range = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Text arriving through IME composition is already on screen
        // while composing; only committed insertions pop in.
        let was_marked = self.marked_range.is_some();
        let range = range_utf16
            .as_ref()
            .map(|range| self.range_from_utf16(range))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        self.push_history(&range, new_text);
        self.content =
            (self.content[0..range.start].to_owned() + new_text + &self.content[range.end..]).into();
        self.selected_range = range.start + new_text.len()..range.start + new_text.len();
        self.selection_reversed = false;
        self.marked_range.take();
        if !new_text.is_empty() && !was_marked {
            self.insertion_anim = Some(InsertionAnim {
                range: range.start..range.start + new_text.len(),
                spring: SpringState::default(),
                updated_at: Instant::now(),
            });
        } else {
            self.insertion_anim = None;
        }
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|range| self.range_from_utf16(range))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        self.content =
            (self.content[0..range.start].to_owned() + new_text + &self.content[range.end..]).into();
        if !new_text.is_empty() {
            self.marked_range = Some(range.start..range.start + new_text.len());
        } else {
            self.marked_range = None;
        }
        let insertion_start_utf16 = self.offset_to_utf16(range.start);
        let inserted_length_utf16 = new_text.encode_utf16().count();
        self.selected_range = new_selected_range_utf16
            .map(|selected| {
                self.range_from_utf16(
                    &(insertion_start_utf16 + selected.start.min(inserted_length_utf16)
                        ..insertion_start_utf16 + selected.end.min(inserted_length_utf16)),
                )
            })
            .unwrap_or_else(|| range.start + new_text.len()..range.start + new_text.len());
        self.selection_reversed = false;
        self.insertion_anim = None;

        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let last_layout = self.last_layout.as_ref()?;
        if last_layout.text != self.content {
            return None;
        }
        let range = self.range_from_utf16(&range_utf16);
        Some(Bounds::from_corners(
            point(
                bounds.left() + last_layout.x_for_index(range.start),
                bounds.top(),
            ),
            point(
                bounds.left() + last_layout.x_for_index(range.end),
                bounds.bottom(),
            ),
        ))
    }

    fn selection_bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        self.bounds_for_range(range_utf16, bounds, window, cx)
            .into_iter()
            .collect()
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let line_point = self.last_bounds?.localize(&point)?;
        let last_layout = self.last_layout.as_ref()?;
        if last_layout.text != self.content {
            return None;
        }
        let utf8_index = last_layout.closest_index_for_x(line_point.x);
        Some(self.offset_to_utf16(utf8_index))
    }
}

/// Paints the text, selection and caret of a [`TextField`].
pub struct TextElement {
    input: Entity<TextField>,
}

pub struct PrepaintState {
    line: Option<ShapedLine>,
    cursor: Option<PaintQuad>,
    selection: Option<PaintQuad>,
    /// Segmented paint (line, origin) used while an insertion pops in;
    /// empty when the full `line` is painted instead.
    segments: Vec<(ShapedLine, Point<Pixels>)>,
    /// Where the caret belongs this frame (its spring chases it in paint).
    caret_target_x: Pixels,
}

impl gpui::Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = PrepaintState;

    fn id(&self) -> Option<gpui::ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = gpui::relative(1.).into();
        style.size.height = self.input.read(cx).line_height.into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let input = self.input.read(cx);
        let content = input.content.clone();
        let selected_range = input.selected_range.clone();
        let cursor = input.cursor_offset();
        let style = window.text_style();

        let has_content = !content.is_empty();
        let (display_text, text_color) = if content.is_empty() {
            (input.placeholder.clone(), input.placeholder_color)
        } else {
            (content, style.color)
        };

        let run = TextRun {
            len: display_text.len(),
            font: style.font(),
            color: text_color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs: Vec<TextRun> = if let Some(marked_range) = input.marked_range.as_ref() {
            vec![
                TextRun {
                    len: marked_range.start,
                    ..run.clone()
                },
                TextRun {
                    len: marked_range.end - marked_range.start,
                    underline: Some(UnderlineStyle {
                        color: Some(run.color),
                        thickness: px(1.0),
                        wavy: false,
                    }),
                    ..run.clone()
                },
                TextRun {
                    len: display_text.len() - marked_range.end,
                    ..run
                },
            ]
            .into_iter()
            .filter(|run| run.len > 0)
            .collect()
        } else {
            vec![run]
        };

        let font_size = style.font_size.to_pixels(window.rem_size());
        let line = window
            .text_system()
            .shape_line(display_text.clone(), font_size, &runs, None);

        let cursor_pos = line.x_for_index(cursor);
        // The caret glides: until its spring settles it is drawn at the
        // spring's current position rather than the target.
        let display_cursor_x = if cx.reduce_motion() {
            cursor_pos
        } else {
            input
                .caret_spring
                .map(|spring| px(spring.position))
                .unwrap_or(cursor_pos)
        };
        let (selection, cursor) = if selected_range.is_empty() {
            (
                None,
                Some(fill(
                    Bounds::new(
                        point(bounds.left() + display_cursor_x, bounds.top()),
                        size(px(2.0), bounds.bottom() - bounds.top()),
                    ),
                    input.caret_color,
                )),
            )
        } else {
            (
                Some(fill(
                    Bounds::from_corners(
                        point(
                            bounds.left() + line.x_for_index(selected_range.start),
                            bounds.top(),
                        ),
                        point(
                            bounds.left() + line.x_for_index(selected_range.end),
                            bounds.bottom(),
                        ),
                    ),
                    input.selection_color,
                )),
                None,
            )
        };
        // While freshly typed text pops in, paint the line as three
        // segments — before / inserted / after — so the inserted run can
        // rise and fade without disturbing the rest. The full `line` is
        // still shaped above for hit-testing (`last_layout`).
        let mut segments: Vec<(ShapedLine, Point<Pixels>)> = Vec::new();
        if !cx.reduce_motion()
            && has_content
            && input.marked_range.is_none()
            && let Some(anim) = input.insertion_anim.as_ref()
        {
            let range = anim.range.clone();
            if range.start <= range.end
                && range.end <= display_text.len()
                && display_text.is_char_boundary(range.start)
                && display_text.is_char_boundary(range.end)
            {
                let progress = anim.spring.position.clamp(0.0, 1.0);
                let run_for = |len: usize, color: gpui::Hsla| TextRun {
                    len,
                    font: style.font(),
                    color,
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                let prefix_width = if range.start > 0 {
                    let prefix = window.text_system().shape_line(
                        display_text[..range.start].into(),
                        font_size,
                        &[run_for(range.start, text_color)],
                        None,
                    );
                    let width = prefix.width();
                    segments.push((prefix, bounds.origin));
                    width
                } else {
                    px(0.0)
                };
                let inserted = window.text_system().shape_line(
                    display_text[range.clone()].into(),
                    font_size,
                    &[run_for(
                        range.end - range.start,
                        text_color.opacity(0.25 + 0.75 * progress),
                    )],
                    None,
                );
                let inserted_width = inserted.width();
                segments.push((
                    inserted,
                    point(
                        bounds.left() + prefix_width,
                        bounds.top() - px(3.0 * (1.0 - progress)),
                    ),
                ));
                if range.end < display_text.len() {
                    let suffix = window.text_system().shape_line(
                        display_text[range.end..].into(),
                        font_size,
                        &[run_for(display_text.len() - range.end, text_color)],
                        None,
                    );
                    segments.push((
                        suffix,
                        point(
                            bounds.left() + prefix_width + inserted_width,
                            bounds.top(),
                        ),
                    ));
                }
            }
        }

        PrepaintState {
            line: Some(line),
            cursor,
            selection,
            segments,
            caret_target_x: cursor_pos,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.input.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        if let Some(selection) = prepaint.selection.take() {
            window.paint_quad(selection);
        }
        let line = prepaint.line.take().unwrap();
        if prepaint.segments.is_empty() {
            line.paint(
                bounds.origin,
                window.line_height(),
                TextAlign::Left,
                None,
                window,
                cx,
            )
            .unwrap();
        } else {
            for (segment, origin) in prepaint.segments.drain(..) {
                segment
                    .paint(
                        origin,
                        window.line_height(),
                        TextAlign::Left,
                        None,
                        window,
                        cx,
                    )
                    .unwrap();
            }
        }

        let focused = focus_handle.is_focused(window);
        if focused && let Some(cursor) = prepaint.cursor.take() {
            window.paint_quad(cursor);
        }

        // Advance the caret and insertion springs by the elapsed time and
        // keep the frame loop alive only while they are still moving —
        // once settled, no frames are requested and the field goes fully
        // idle again.
        let target_x = prepaint.caret_target_x.as_f32();
        let reduce_motion = cx.reduce_motion();
        let mut needs_frame = false;
        self.input.update(cx, |input, cx| {
            input.last_layout = Some(line);
            input.last_bounds = Some(bounds);
            let now = Instant::now();

            let caret_was_moving = input.caret_spring.is_some_and(|spring| {
                !CARET_SPRING.is_settled(spring, target_x, CARET_EPSILON_PX)
            });
            let pop_was_active = input.insertion_anim.is_some();
            if reduce_motion || !focused {
                input.caret_spring = Some(SpringState {
                    position: target_x,
                    velocity: 0.0,
                });
                input.caret_updated_at = Some(now);
                input.insertion_anim = None;
            } else {
                let spring = input.caret_spring.get_or_insert(SpringState {
                    position: target_x,
                    velocity: 0.0,
                });
                if let Some(updated_at) = input.caret_updated_at {
                    let elapsed = now.saturating_duration_since(updated_at).as_secs_f32();
                    *spring = CARET_SPRING.step(*spring, target_x, elapsed);
                }
                input.caret_updated_at = Some(now);
                if CARET_SPRING.is_settled(*spring, target_x, CARET_EPSILON_PX) {
                    *spring = SpringState {
                        position: target_x,
                        velocity: 0.0,
                    };
                } else {
                    needs_frame = true;
                }

                let mut pop_settled = false;
                if let Some(anim) = input.insertion_anim.as_mut() {
                    let elapsed = now.saturating_duration_since(anim.updated_at).as_secs_f32();
                    anim.spring = POP_SPRING.step(anim.spring, 1.0, elapsed);
                    anim.updated_at = now;
                    if POP_SPRING.is_settled(anim.spring, 1.0, POP_EPSILON) {
                        pop_settled = true;
                    } else {
                        needs_frame = true;
                    }
                }
                if pop_settled {
                    input.insertion_anim = None;
                }
            }

            // One extra frame paints the settled state exactly; after
            // that the springs have nothing left to say.
            if needs_frame || caret_was_moving || pop_was_active {
                cx.notify();
            }
        });
        if needs_frame {
            window.request_animation_frame();
        }
    }
}

impl Render for TextField {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_1()
            .min_w_0()
            .key_context("TextField")
            .track_focus(&self.focus_handle)
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::word_left))
            .on_action(cx.listener(Self::word_right))
            .on_action(cx.listener(Self::select_word_left))
            .on_action(cx.listener(Self::select_word_right))
            .on_action(cx.listener(Self::delete_word_back))
            .on_action(cx.listener(Self::delete_word_forward))
            .on_action(cx.listener(Self::undo_text))
            .on_action(cx.listener(Self::redo_text))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .line_height(self.line_height)
            .text_size(self.font_size)
            .text_color(self.text_color)
            .py_0p5()
            .child(TextElement {
                input: cx.entity(),
            })
    }
}

impl Focusable for TextField {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}
