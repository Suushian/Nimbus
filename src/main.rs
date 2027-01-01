//! Nimbus — a minimal daily task tracker built with Rust and GPUI.
//!
//! The binary is intentionally thin: it creates the application, registers the
//! global key bindings and opens the single main window. Everything else lives
//! in the modules below.

mod components;
mod content;
mod icons;
mod jalali;
mod model;
mod onboarding;
mod settings;
mod sidebar;
mod strings;
mod text_field;
mod theme;
mod win32;
mod ui;

use gpui::{
    App, AppContext, Bounds, KeyBinding, TaskExt, TitlebarOptions, WindowBackgroundAppearance,
    WindowBounds, WindowOptions, px, size,
};
use gpui_platform::application;

use crate::text_field::{
    Backspace, Copy, Cut, Delete, DeleteWordBack, DeleteWordForward, End, Home, Left, Paste,
    RedoText, Right, SelectAll, SelectLeft, SelectRight, SelectWordLeft, SelectWordRight, UndoText,
    WordLeft, WordRight,
};
use crate::ui::actions::{
    ClearInput, CycleSort, DeleteFocusedTask, FocusComposer, FocusSearch, NavigateDown,
    NavigateUp, NewProject, SubmitTask, ToggleFocusedTask, ToggleSettings, ToggleSidebar, Undo,
    ViewDone, ViewInbox, ViewToday, ViewUpcoming,
};
use crate::ui::Nimbus;

fn main() {
    application().run(|cx: &mut App| {
        cx.bind_keys([
            // Text editing, shared by the composer and the search box.
            KeyBinding::new("backspace", Backspace, None),
            KeyBinding::new("delete", Delete, Some("TextField")),
            KeyBinding::new("left", Left, None),
            KeyBinding::new("right", Right, None),
            KeyBinding::new("shift-left", SelectLeft, None),
            KeyBinding::new("shift-right", SelectRight, None),
            KeyBinding::new("cmd-a", SelectAll, None),
            KeyBinding::new("cmd-v", Paste, None),
            KeyBinding::new("cmd-c", Copy, None),
            KeyBinding::new("cmd-x", Cut, None),
            KeyBinding::new("home", Home, None),
            KeyBinding::new("end", End, None),
            KeyBinding::new("ctrl-left", WordLeft, None),
            KeyBinding::new("alt-left", WordLeft, None),
            KeyBinding::new("ctrl-right", WordRight, None),
            KeyBinding::new("alt-right", WordRight, None),
            KeyBinding::new("ctrl-shift-left", SelectWordLeft, None),
            KeyBinding::new("ctrl-shift-right", SelectWordRight, None),
            KeyBinding::new("ctrl-backspace", DeleteWordBack, None),
            KeyBinding::new("ctrl-delete", DeleteWordForward, None),
            // Text undo/redo win over the app-level Undo while a field is
            // focused, via the field's key context.
            KeyBinding::new("cmd-z", UndoText, Some("TextField")),
            KeyBinding::new("cmd-shift-z", RedoText, Some("TextField")),
            KeyBinding::new("cmd-y", RedoText, Some("TextField")),
            // Composer.
            KeyBinding::new("enter", SubmitTask, None),
            KeyBinding::new("escape", ClearInput, None),
            // Navigation.
            KeyBinding::new("cmd-n", FocusComposer, None),
            KeyBinding::new("cmd-k", FocusSearch, None),
            KeyBinding::new("cmd-b", ToggleSidebar, None),
            KeyBinding::new("cmd-z", Undo, None),
            KeyBinding::new("cmd-shift-n", NewProject, None),
            KeyBinding::new("cmd-shift-s", CycleSort, None),
            KeyBinding::new("cmd-1", ViewInbox, None),
            KeyBinding::new("cmd-2", ViewToday, None),
            KeyBinding::new("cmd-3", ViewUpcoming, None),
            KeyBinding::new("cmd-4", ViewDone, None),
            KeyBinding::new("cmd-,", ToggleSettings, None),
            // Task-list keyboard navigation (inert while editing text).
            KeyBinding::new("up", NavigateUp, None),
            KeyBinding::new("down", NavigateDown, None),
            KeyBinding::new("ctrl-enter", ToggleFocusedTask, None),
            KeyBinding::new("delete", DeleteFocusedTask, None),
        ]);

        // Windows 11 22H2 and later get the Mica Alt material — the tabbed
        // window backdrop, which is the right one for an app with a sidebar.
        // Older systems fall back to acrylic blur, which is the best glass
        // available there. Either way the surfaces are translucent, so the
        // material shows through.
        let window_background = if win32::supports_mica() {
            WindowBackgroundAppearance::MicaAltBackdrop
        } else {
            WindowBackgroundAppearance::Blurred
        };

        let bounds = Bounds::centered(None, size(px(1120.0), px(760.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(900.0), px(600.0))),
                window_background,
                titlebar: Some(TitlebarOptions {
                    title: Some("Nimbus".into()),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| Nimbus::new(window, cx)),
        )
        .detach_and_log_err(cx);

        cx.on_window_closed(|cx, _window_id| cx.quit()).detach();
        cx.activate(true);
    });
}
