//! Nimbus Setup — the app's own installer, built with the same GPUI toolkit
//! and theme as Nimbus itself instead of a generic wizard.
//!
//! The release pipeline appends the portable `nimbus.exe` (gzip-compressed,
//! followed by an 8-byte length and an `NIMBSET1` magic trailer) to this
//! binary. At install time the payload is extracted from our own executable
//! into the folder the user picked, shortcuts are created, and the entry is
//! registered under `HKCU\...\Uninstall\Nimbus` so Windows Settings can
//! remove it. A copy of this binary lands in the install folder as
//! `uninstall.exe`; run with `--uninstall` it becomes the uninstaller and
//! removes the program files and shortcuts — but deliberately keeps
//! `%APPDATA%\Nimbus\tasks.json`, so reinstalling restores everything.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui::{
    div, px, size, Animation, AnimationExt, App, AppContext, Bounds, ClickEvent, Context, Entity,
    Focusable,
    KeyBinding, PathPromptOptions, Render, TaskExt, TitlebarOptions, Window,
    WindowBackgroundAppearance, WindowBounds, WindowControlArea, WindowOptions, prelude::*,
};
use gpui_platform::application;

// The installer reuses the app's own theme, icons and text field directly —
// one visual language for the product and its setup.
#[path = "../icons.rs"]
mod icons;
#[path = "../text_field.rs"]
mod text_field;
#[path = "../theme.rs"]
mod theme;

use text_field::TextField;
use theme::{AccentPreset, Theme, ThemeMode};

gpui::actions!([SetupPrimary, SetupQuit]);

const TRAILER_MAGIC: &[u8; 8] = b"NIMBSET1";
const UNINSTALL_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Nimbus";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Install,
    Uninstall,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Path,
    Installing,
    Done,
    UninstallConfirm,
    Uninstalling,
    UninstallDone,
}

/// Progress shared between the background job and the UI poll loop.
#[derive(Default, Clone)]
struct Progress {
    note: String,
    result: Option<Result<String, String>>,
}

fn set_note(progress: &Arc<Mutex<Progress>>, note: &str) {
    if let Ok(mut guard) = progress.lock() {
        guard.note = note.to_string();
    }
}

struct Setup {
    theme: Theme,
    mode: Mode,
    page: Page,
    path_field: Entity<TextField>,
    desktop_shortcut: bool,
    launch_after: bool,
    busy: bool,
    status: String,
    error: Option<String>,
    installed_dir: String,
    payload_ok: bool,
    window_hover: Option<&'static str>,
}

impl Setup {
    fn new(window: &mut Window, cx: &mut Context<Self>, uninstall: bool) -> Self {
        let theme = Theme::new(ThemeMode::Dark, AccentPreset::Sky);
        let (text, _placeholder, caret, selection) = theme.text_field_colors();
        let field = cx.new(|cx| {
            TextField::new(cx)
                .with_placeholder("Choose a folder")
                .with_font(px(13.0), px(20.0))
                .with_colors(text, caret, selection)
        });
        let default_dir = default_install_dir();
        field.update(cx, |field, cx| {
            field.set_text(&default_dir.to_string_lossy(), window, cx)
        });
        window.focus(&field.focus_handle(cx), cx);

        let mode = if uninstall { Mode::Uninstall } else { Mode::Install };
        let page = if uninstall { Page::UninstallConfirm } else { Page::Path };
        let installed_dir = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|p| p.to_string_lossy().into_owned()))
            .unwrap_or_default();

        Self {
            theme,
            mode,
            page,
            path_field: field,
            desktop_shortcut: false,
            launch_after: true,
            busy: false,
            status: String::new(),
            error: None,
            installed_dir,
            payload_ok: payload_present(),
            window_hover: None,
        }
    }

    fn browse(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choose the install folder".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                if let Some(chosen) = paths.into_iter().next() {
                    // Picking a parent folder appends `\Nimbus`; picking a
                    // folder already named Nimbus uses it as-is.
                    let target = install_target(&chosen);
                    this.update_in(cx, |view, window, cx| {
                        view.path_field.update(cx, |field, cx| {
                            field.set_text(&target.to_string_lossy(), window, cx)
                        });
                        window.focus(&view.path_field.focus_handle(cx), cx);
                        view.error = None;
                        cx.notify();
                    })
                    .ok();
                }
            }
        })
        .detach();
    }

    fn toggle_desktop(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        if !self.busy {
            self.desktop_shortcut = !self.desktop_shortcut;
            cx.notify();
        }
    }

    fn toggle_launch(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.launch_after = !self.launch_after;
        cx.notify();
    }

    fn quit(&mut self, _: &SetupQuit, _: &mut Window, cx: &mut Context<Self>) {
        if !self.busy {
            cx.quit();
        }
    }

    /// Enter key and the primary buttons land here.
    fn on_primary(&mut self, _: &SetupPrimary, window: &mut Window, cx: &mut Context<Self>) {
        match self.page {
            Page::Path => self.start_install(cx),
            Page::Done => self.finish(window, cx),
            Page::UninstallConfirm => self.start_uninstall(cx),
            Page::UninstallDone => cx.quit(),
            Page::Installing | Page::Uninstalling => {}
        }
    }

    fn start_install(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let raw = self.path_field.read(cx).content().trim().to_string();
        let dir = PathBuf::from(&raw);
        if let Err(message) = validate_dir(&dir) {
            self.error = Some(message);
            cx.notify();
            return;
        }
        self.error = None;
        self.busy = true;
        self.page = Page::Installing;
        self.status = "Preparing…".into();

        let progress = Arc::new(Mutex::new(Progress::default()));
        let desktop = self.desktop_shortcut;
        self.spawn_job(cx, progress.clone(), move |job| {
            let result = run_install(&dir, desktop, &job);
            if let Ok(mut guard) = job.lock() {
                guard.result = Some(result);
            }
        });
        cx.notify();
    }

    fn start_uninstall(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let dir = PathBuf::from(&self.installed_dir);
        self.error = None;
        self.busy = true;
        self.page = Page::Uninstalling;
        self.status = "Preparing…".into();

        let progress = Arc::new(Mutex::new(Progress::default()));
        self.spawn_job(cx, progress.clone(), move |job| {
            let result = run_uninstall(&dir, &job);
            if let Ok(mut guard) = job.lock() {
                guard.result = Some(result);
            }
        });
        cx.notify();
    }

    /// Runs `job` on the background executor, polling its progress into the
    /// view until it reports a result.
    fn spawn_job(
        &self,
        cx: &mut Context<Self>,
        progress: Arc<Mutex<Progress>>,
        job: impl FnOnce(Arc<Mutex<Progress>>) + Send + 'static,
    ) {
        let job_progress = progress.clone();
        cx.background_executor()
            .spawn(async move { job(job_progress) })
            .detach();
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(100))
                .await;
            let (note, result) = {
                let guard = progress.lock().unwrap();
                (guard.note.clone(), guard.result.clone())
            };
            let done = result.is_some();
            this.update(cx, |view, cx| {
                view.status = note;
                if let Some(result) = result {
                    view.busy = false;
                    match result {
                        Ok(dir) => {
                            view.installed_dir = dir;
                            view.error = None;
                            view.page = if view.mode == Mode::Install {
                                Page::Done
                            } else {
                                Page::UninstallDone
                            };
                        }
                        Err(message) => {
                            view.error = Some(message);
                            view.page = if view.mode == Mode::Install {
                                Page::Path
                            } else {
                                Page::UninstallConfirm
                            };
                        }
                    }
                }
                cx.notify();
            })
            .ok();
            if done {
                break;
            }
        })
        .detach();
    }

    fn finish(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.launch_after {
            let exe = Path::new(&self.installed_dir).join("nimbus.exe");
            let _ = hidden_command(&exe).spawn();
        }
        cx.quit();
    }

    // -- chrome -----------------------------------------------------------

    fn window_button(
        &self,
        id: &'static str,
        area: WindowControlArea,
        icon: gpui::Svg,
        theme: Theme,
        cx: &mut Context<Self>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> impl IntoElement {
        let is_close = id == "close";
        div()
            .id(id)
            .flex()
            .items_center()
            .justify_center()
            .w(px(46.0))
            .h(px(40.0))
            .window_control_area(area)
            .cursor_pointer()
            .hover(move |style| {
                style.bg(if is_close { theme.danger_deep } else { theme.raised })
            })
            .on_hover(cx.listener(
                move |this, hovered: &bool, _: &mut Window, cx: &mut Context<Self>| {
                    let next = if *hovered {
                        Some(id)
                    } else if this.window_hover == Some(id) {
                        None
                    } else {
                        this.window_hover
                    };
                    if next != this.window_hover {
                        this.window_hover = next;
                        cx.notify();
                    }
                },
            ))
            .on_click(on_click)
            .child(icon)
    }

    fn titlebar(&self, theme: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let minimize_color = if self.window_hover == Some("minimize") {
            theme.text
        } else {
            theme.text_muted
        };
        let close_color = if self.window_hover == Some("close") {
            theme.text
        } else {
            theme.text_muted
        };
        div()
            .flex()
            .items_center()
            .justify_between()
            .h(px(40.0))
            .pl_3()
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .items_center()
                    .gap_2()
                    .h_full()
                    .window_control_area(WindowControlArea::Drag)
                    .child(brand_mark(theme, 20.0))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme.text_muted)
                            .child(if self.mode == Mode::Install {
                                "Nimbus Setup"
                            } else {
                                "Nimbus Uninstaller"
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(self.window_button(
                        "minimize",
                        WindowControlArea::Min,
                        icons::minimize(minimize_color, 12.0),
                        theme,
                        cx,
                        cx.listener(
                            |_, _: &ClickEvent, window: &mut Window, _: &mut Context<Self>| {
                                window.minimize_window();
                            },
                        ),
                    ))
                    .child(self.window_button(
                        "close",
                        WindowControlArea::Close,
                        icons::close(close_color, 12.0),
                        theme,
                        cx,
                        cx.listener(
                            |this, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>| {
                                if !this.busy {
                                    cx.quit();
                                }
                            },
                        ),
                    )),
            )
    }

    fn sidebar(&self, theme: Theme) -> impl IntoElement {
        let mut sidebar = div()
            .flex()
            .flex_col()
            .w(px(238.0))
            .h_full()
            .bg(theme.sidebar)
            .border_r_1()
            .border_color(theme.border)
            .p_5()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(brand_mark(theme, 38.0))
                    .child(
                        div()
                            .text_lg()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child("Nimbus"),
                    )
                    .child(
                        div().text_xs().text_color(theme.text_faint).child(format!(
                            "v{} — your day, beautifully organized.",
                            env!("CARGO_PKG_VERSION")
                        )),
                    ),
            );
        if self.mode == Mode::Install {
            sidebar = sidebar.child(self.steps(theme));
        }
        sidebar
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.text_faint)
                            .child("Installed just for you —"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.text_faint)
                            .child("no admin rights needed."),
                    )
                    .child(
                        div()
                            .mt_2()
                            .text_xs()
                            .text_color(theme.text_faint)
                            .child("Your tasks are never touched."),
                    ),
            )
    }

    fn steps(&self, theme: Theme) -> impl IntoElement {
        let labels = ["Folder", "Install", "Done"];
        let current = match self.page {
            Page::Path => 0,
            Page::Installing => 1,
            _ => 2,
        };
        let mut col = div().flex().flex_col();
        for (index, label) in labels.iter().enumerate() {
            if index > 0 {
                col = col.child(
                    div()
                        .ml(px(11.0))
                        .my(px(3.0))
                        .h(px(12.0))
                        .w(px(1.0))
                        .bg(theme.border),
                );
            }
            let circle = if index < current {
                div()
                    .size(px(22.0))
                    .rounded_full()
                    .bg(theme.accent)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icons::check(theme.on_accent, 12.0))
                    .into_any_element()
            } else if index == current {
                div()
                    .size(px(22.0))
                    .rounded_full()
                    .bg(theme.accent_soft)
                    .border_1()
                    .border_color(theme.accent.opacity(0.5))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme.accent_text)
                            .child((index + 1).to_string()),
                    )
                    .into_any_element()
            } else {
                div()
                    .size(px(22.0))
                    .rounded_full()
                    .border_1()
                    .border_color(theme.border_strong)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.text_faint)
                            .child((index + 1).to_string()),
                    )
                    .into_any_element()
            };
            let label_color = if index == current {
                theme.text
            } else if index < current {
                theme.text_muted
            } else {
                theme.text_faint
            };
            col = col.child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(circle)
                    .child(
                        div()
                            .text_sm()
                            .text_color(label_color)
                            .child(*label),
                    ),
            );
        }
        col
    }

    // -- pages --------------------------------------------------------------

    fn path_page(&self, theme: Theme, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.path_field.read(cx).is_focused(window);
        let mut page = div()
            .flex()
            .flex_col()
            .flex_1()
            .child(
                div()
                    .text_xl()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child("Install Nimbus"),
            )
            .child(
                div()
                    .mt_2()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child("Choose where Nimbus will live. It installs only for your account — your existing tasks and settings carry over untouched."),
            )
            .child(
                div()
                    .mt_6()
                    .mb_2()
                    .text_xs()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme.text_faint)
                    .child("INSTALL FOLDER"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .px_3()
                            .py_2()
                            .rounded_lg()
                            .bg(theme.panel)
                            .border_1()
                            .border_color(if focused {
                                theme.accent.opacity(0.6)
                            } else {
                                theme.border
                            })
                            .child(self.path_field.clone()),
                    )
                    .child(
                        div()
                            .id(("setup-browse", 0usize))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_4()
                            .py_2()
                            .rounded_lg()
                            .bg(theme.panel_hi)
                            .border_1()
                            .border_color(theme.border)
                            .hover(|style| style.bg(theme.raised))
                            .on_click(cx.listener(Self::browse))
                            .child(icons::folder(theme.text_muted, 15.0))
                            .child(div().text_sm().child("Browse…")),
                    ),
            )
            .child(
                div()
                    .mt_5()
                    .child(check_row(
                        theme,
                        self.desktop_shortcut,
                        "Create a desktop shortcut",
                        ("setup-desktop", 0usize),
                        cx.listener(Self::toggle_desktop),
                    )),
            );
        if let Some(message) = self.error.as_deref().or(if self.payload_ok {
            None
        } else {
            Some("This setup file is missing its app payload — download Nimbus-Setup again from the release page.")
        }) {
            page = page.child(error_box(theme, message));
        }
        page.child(div().flex_1()).child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(ghost_button(
                    theme,
                    "Cancel",
                    ("setup-cancel", 0usize),
                    cx.listener(|_, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>| {
                        cx.quit();
                    }),
                ))
                .child(primary_button(
                    theme,
                    "Install",
                    ("setup-install", 0usize),
                    self.busy,
                    cx.listener(|this, event, window, cx| this.on_primary_click(event, window, cx)),
                )),
        )
    }

    fn installing_page(&self, theme: Theme, title: &'static str) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .justify_center()
            .child(
                div()
                    .text_lg()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(
                div()
                    .mt_2()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child(self.status.clone()),
            )
            .child(
                div()
                    .relative()
                    .mt_6()
                    .w(px(420.0))
                    .h(px(6.0))
                    .rounded_full()
                    .bg(theme.raised)
                    .overflow_hidden()
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .h_full()
                            .w(px(96.0))
                            .rounded_full()
                            .bg(theme.accent)
                            .with_animation(
                                ("install-bar", 0usize),
                                Animation::new(Duration::from_millis(1400))
                                    .repeat()
                                    .with_max_fps(60.0),
                                |el, delta| el.left(px(-96.0 + delta * 540.0)),
                            ),
                    ),
            )
    }

    fn done_page(&self, theme: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let mut page = div()
            .flex()
            .flex_col()
            .flex_1()
            .child(
                div()
                    .size(px(64.0))
                    .rounded_full()
                    .bg(theme.accent_soft)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icons::check(theme.accent_text, 30.0)),
            )
            .child(
                div()
                    .mt_5()
                    .text_lg()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child("Nimbus is installed"),
            )
            .child(
                div()
                    .mt_2()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child("Find Nimbus in the Start Menu. Your existing tasks and settings were left exactly as they were."),
            )
            .child(
                div()
                    .mt_4()
                    .text_xs()
                    .font_family("Consolas")
                    .text_color(theme.text_faint)
                    .child(self.installed_dir.clone()),
            )
            .child(
                div()
                    .mt_6()
                    .child(check_row(
                        theme,
                        self.launch_after,
                        "Launch Nimbus when I finish",
                        ("setup-launch", 0usize),
                        cx.listener(Self::toggle_launch),
                    )),
            );
        if let Some(message) = &self.error {
            page = page.child(error_box(theme, message));
        }
        page.child(div().flex_1()).child(
            div()
                .flex()
                .items_center()
                .justify_end()
                .child(primary_button(
                    theme,
                    "Finish",
                    ("setup-finish", 0usize),
                    false,
                    cx.listener(|this, event, window, cx| this.on_primary_click(event, window, cx)),
                )),
        )
    }

    fn uninstall_confirm_page(&self, theme: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let mut page = div()
            .flex()
            .flex_col()
            .flex_1()
            .child(
                div()
                    .size(px(64.0))
                    .rounded_full()
                    .bg(theme.danger_soft)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icons::trash(theme.danger_deep, 28.0)),
            )
            .child(
                div()
                    .mt_5()
                    .text_lg()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child("Uninstall Nimbus"),
            )
            .child(
                div()
                    .mt_2()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child(format!(
                        "This removes Nimbus from {}. The program files and shortcuts go away — nothing else.",
                        self.installed_dir
                    )),
            )
            .child(
                div()
                    .mt_4()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child(format!(
                        "Your tasks and settings in {} stay untouched, ready if you ever install Nimbus again.",
                        data_dir_display()
                    )),
            );
        if let Some(message) = &self.error {
            page = page.child(error_box(theme, message));
        }
        page.child(div().flex_1()).child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(ghost_button(
                    theme,
                    "Cancel",
                    ("setup-keep", 0usize),
                    cx.listener(|_, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>| {
                        cx.quit();
                    }),
                ))
                .child(
                    div()
                        .id(("setup-uninstall", 0usize))
                        .cursor_pointer()
                        .px_5()
                        .py_2p5()
                        .rounded_lg()
                        .bg(theme.danger_deep)
                        .hover(|style| style.opacity(0.88))
                        .on_click(cx.listener(
                            |this, event, window, cx| this.on_primary_click(event, window, cx),
                        ))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme.text)
                                .child("Uninstall"),
                        ),
                ),
        )
    }

    fn uninstall_done_page(&self, theme: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .child(
                div()
                    .size(px(64.0))
                    .rounded_full()
                    .bg(theme.accent_soft)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icons::check(theme.accent_text, 30.0)),
            )
            .child(
                div()
                    .mt_5()
                    .text_lg()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child("Nimbus was uninstalled"),
            )
            .child(
                div()
                    .mt_2()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child(format!(
                        "Your tasks and settings in {} were kept, just in case you come back."
                    , data_dir_display())),
            )
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .child(primary_button(
                        theme,
                        "Finish",
                        ("setup-done", 0usize),
                        false,
                        cx.listener(|this, event, window, cx| this.on_primary_click(event, window, cx)),
                    )),
            )
    }

    fn on_primary_click(
        &mut self,
        _: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.on_primary(&SetupPrimary, window, cx);
    }
}

impl Render for Setup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let page = match self.page {
            Page::Path => self.path_page(theme, window, cx).into_any_element(),
            Page::Installing => self.installing_page(theme, "Installing Nimbus").into_any_element(),
            Page::Uninstalling => self.uninstalling_page(theme).into_any_element(),
            Page::Done => self.done_page(theme, cx).into_any_element(),
            Page::UninstallConfirm => self.uninstall_confirm_page(theme, cx).into_any_element(),
            Page::UninstallDone => self.uninstall_done_page(theme, cx).into_any_element(),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.canvas)
            .text_color(theme.text)
            .font_family("Segoe UI")
            .on_action(cx.listener(Self::on_primary))
            .on_action(cx.listener(Self::quit))
            .child(self.titlebar(theme, cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.sidebar(theme))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .p_8()
                            .child(page),
                    ),
            )
    }
}

impl Setup {
    fn uninstalling_page(&self, theme: Theme) -> impl IntoElement {
        self.installing_page(theme, "Removing Nimbus")
    }
}

// -- shared bits ------------------------------------------------------------

fn brand_mark(theme: Theme, mark: f32) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_center()
        .size(px(mark))
        .rounded_md()
        .bg(theme.accent)
        .shadow(vec![gpui::BoxShadow::new(
            px(0.0),
            px(2.0),
            theme.accent.opacity(0.35),
        )
        .blur_radius(px(10.0))])
        .child(icons::check(theme.on_accent, mark * 0.55))
}

fn primary_button(
    theme: Theme,
    label: &'static str,
    id: (&'static str, usize),
    disabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .cursor_pointer()
        .px_5()
        .py_2p5()
        .rounded_lg()
        .bg(theme.accent)
        .shadow(vec![gpui::BoxShadow::new(
            px(0.0),
            px(2.0),
            theme.accent.opacity(0.35),
        )
        .blur_radius(px(10.0))])
        .hover(move |style| style.bg(theme.accent_hi))
        .opacity(if disabled { 0.5 } else { 1.0 })
        .on_click(on_click)
        .child(
            div()
                .text_sm()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme.on_accent)
                .child(label),
        )
}

fn ghost_button(
    theme: Theme,
    label: &'static str,
    id: (&'static str, usize),
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .cursor_pointer()
        .px_4()
        .py_2p5()
        .rounded_lg()
        .hover(move |style| style.bg(theme.raised))
        .on_click(on_click)
        .child(
            div()
                .text_sm()
                .text_color(theme.text_muted)
                .child(label),
        )
}

fn check_row(
    theme: Theme,
    checked: bool,
    label: &'static str,
    id: (&'static str, usize),
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let checkbox = if checked {
        div()
            .size(px(18.0))
            .rounded_sm()
            .bg(theme.accent)
            .flex()
            .items_center()
            .justify_center()
            .child(icons::check(theme.on_accent, 11.0))
            .into_any_element()
    } else {
        div()
            .size(px(18.0))
            .rounded_sm()
            .bg(theme.panel)
            .border_1()
            .border_color(theme.border_strong)
            .into_any_element()
    };
    div()
        .id(id)
        .cursor_pointer()
        .flex()
        .items_center()
        .gap_3()
        .on_click(on_click)
        .child(checkbox)
        .child(div().text_sm().text_color(theme.text_muted).child(label))
}

fn error_box(theme: Theme, message: &str) -> impl IntoElement {
    div()
        .mt_4()
        .px_3()
        .py_2()
        .rounded_md()
        .bg(theme.danger_soft)
        .border_1()
        .border_color(theme.danger.opacity(0.35))
        .child(div().text_sm().text_color(theme.danger_deep).child(message.to_string()))
}

// -- paths --------------------------------------------------------------------

fn default_install_dir() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local).join("Programs").join("Nimbus");
    }
    if let Ok(profile) = std::env::var("USERPROFILE") {
        return PathBuf::from(profile)
            .join("AppData")
            .join("Local")
            .join("Programs")
            .join("Nimbus");
    }
    PathBuf::from("Nimbus")
}

fn data_dir_display() -> String {
    if let Ok(appdata) = std::env::var("APPDATA") {
        return PathBuf::from(appdata).join("Nimbus").to_string_lossy().into_owned();
    }
    r"%APPDATA%\Nimbus".to_string()
}

fn install_target(chosen: &Path) -> PathBuf {
    let already = chosen
        .file_name()
        .map(|name| name.to_string_lossy().eq_ignore_ascii_case("nimbus"))
        .unwrap_or(false);
    if already {
        chosen.to_path_buf()
    } else {
        chosen.join("Nimbus")
    }
}

fn validate_dir(dir: &Path) -> Result<(), String> {
    let text = dir.to_string_lossy();
    if text.trim().is_empty() {
        return Err("Choose an install folder first.".into());
    }
    if text.chars().any(|c| matches!(c, '<' | '>' | '"' | '|' | '?' | '*')) {
        return Err("That folder name contains characters Windows doesn't allow.".into());
    }
    if !dir.is_absolute() {
        return Err(r"Enter a full path, like C:\Programs\Nimbus.".into());
    }
    Ok(())
}

// -- payload ------------------------------------------------------------------

/// The gzip-compressed `nimbus.exe` appended to this executable, if present.
fn payload_slice(bytes: &[u8]) -> Option<&[u8]> {
    if bytes.len() < 16 || &bytes[bytes.len() - 8..] != TRAILER_MAGIC {
        return None;
    }
    let mut length = [0u8; 8];
    length.copy_from_slice(&bytes[bytes.len() - 16..bytes.len() - 8]);
    let compressed = usize::from_le_bytes(length);
    let end = bytes.len() - 16;
    if compressed > end {
        return None;
    }
    Some(&bytes[end - compressed..end])
}

fn payload_present() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let Ok(mut file) = std::fs::File::open(&exe) else { return false };
    let Ok(len) = file.seek(SeekFrom::End(0)) else { return false };
    if len < 16 {
        return false;
    }
    let mut trailer = [0u8; 16];
    if file.seek(SeekFrom::End(-16)).is_err() || file.read_exact(&mut trailer).is_err() {
        return false;
    }
    &trailer[8..] == TRAILER_MAGIC
        && usize::from_le_bytes(trailer[..8].try_into().unwrap()) as u64 <= len - 16
}

// -- jobs ---------------------------------------------------------------------

fn run_install(dir: &Path, desktop_shortcut: bool, progress: &Arc<Mutex<Progress>>) -> Result<String, String> {
    set_note(progress, "Copying Nimbus…");
    let own_exe = std::env::current_exe()
        .map_err(|e| format!("Could not locate the installer: {e}"))?;
    let bytes = std::fs::read(&own_exe)
        .map_err(|e| format!("Could not read the installer: {e}"))?;
    let payload = payload_slice(&bytes).ok_or_else(|| {
        "This setup file is incomplete (its app payload is missing). Download Nimbus-Setup again from the release page."
            .to_string()
    })?;

    std::fs::create_dir_all(dir)
        .map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    let dest = dir.join("nimbus.exe");
    let mut out = std::fs::File::create(&dest).map_err(|e| {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            "Nimbus is already running — close it, then try again.".to_string()
        } else {
            format!("Could not write {}: {e}", dest.display())
        }
    })?;
    let mut decoder = flate2::read::GzDecoder::new(payload);
    std::io::copy(&mut decoder, &mut out)
        .map_err(|e| format!("Extracting Nimbus failed: {e}"))?;
    drop(out);

    set_note(progress, "Adding shortcuts…");
    create_shortcuts(dir, desktop_shortcut)?;

    set_note(progress, "Registering the uninstaller…");
    register_uninstall(dir)?;

    std::fs::copy(&own_exe, dir.join("uninstall.exe"))
        .map_err(|e| format!("Could not install the uninstaller: {e}"))?;

    set_note(progress, "Finishing up…");
    Ok(dir.to_string_lossy().into_owned())
}

fn run_uninstall(dir: &Path, progress: &Arc<Mutex<Progress>>) -> Result<String, String> {
    set_note(progress, "Removing Nimbus…");
    let app = dir.join("nimbus.exe");
    match std::fs::remove_file(&app) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            return Err("Nimbus is currently running — close it, then uninstall again.".into());
        }
        Err(e) => {
            return Err(format!("Could not remove {}: {e}", app.display()));
        }
    }

    set_note(progress, "Removing shortcuts…");
    remove_shortcuts();

    set_note(progress, "Wrapping up…");
    let _ = hidden_command("reg")
        .args(["delete", UNINSTALL_KEY, "/f"])
        .status();

    // We are (a copy of) the uninstaller living in the folder being removed:
    // hand the final deletion of ourselves and the folder to a detached
    // shell that waits for this process to exit.
    let me = dir.join("uninstall.exe");
    let script = format!(
        "ping 127.0.0.1 -n 3 >nul & del /f /q \"{}\" & rmdir \"{}\"",
        me.display(),
        dir.display()
    );
    let _ = hidden_command("cmd").arg("/C").arg(script).spawn();

    Ok(dir.to_string_lossy().into_owned())
}

// -- shell helpers --------------------------------------------------------------

/// A command that does not flash a console window on Windows.
fn hidden_command<S: AsRef<std::ffi::OsStr>>(program: S) -> Command {
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    command
}

fn ps_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

fn run_powershell(script: &str) -> Result<(), String> {
    let path = std::env::temp_dir().join(format!("nimbus-setup-{}.ps1", std::process::id()));
    std::fs::write(&path, script)
        .map_err(|e| format!("Could not prepare the shortcut step: {e}"))?;
    let result = hidden_command("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&path)
        .status();
    let _ = std::fs::remove_file(&path);
    match result {
        Ok(status) if status.success() => Ok(()),
        _ => Err("Creating the shortcuts failed. Nimbus itself installed fine.".into()),
    }
}

fn shortcut_line(link_var: &str, link_name: &str, target: &Path, work_dir: &Path, args: Option<&str>) -> String {
    let mut line = format!(
        "${link_var} = $ws.CreateShortcut((Join-Path ${link_var_dir} {})); \
         ${link_var}.TargetPath = {}; ${link_var}.WorkingDirectory = {}; ${link_var}.Description = 'Nimbus'; ",
        ps_quote(link_name),
        ps_quote(&target.to_string_lossy()),
        ps_quote(&work_dir.to_string_lossy()),
        link_var_dir = match link_var {
            "desktop" => "desktop",
            _ => "programs",
        },
    );
    if let Some(args) = args {
        line.push_str(&format!("${link_var}.Arguments = {}; ", ps_quote(args)));
    }
    line.push_str(&format!("${link_var}.Save()\n"));
    line
}

fn create_shortcuts(dir: &Path, desktop_shortcut: bool) -> Result<(), String> {
    let app = dir.join("nimbus.exe");
    let uninstaller = dir.join("uninstall.exe");
    let mut script = String::from(
        "$ws = New-Object -ComObject WScript.Shell\n\
         $programs = [Environment]::GetFolderPath('Programs')\n",
    );
    script.push_str(&shortcut_line("startMenu", "Nimbus.lnk", &app, dir, None));
    script.push_str(&shortcut_line(
        "uninstallMenu",
        "Uninstall Nimbus.lnk",
        &uninstaller,
        dir,
        Some("--uninstall"),
    ));
    if desktop_shortcut {
        script.push_str("$desktop = [Environment]::GetFolderPath('Desktop')\n");
        script.push_str(&shortcut_line("desktop", "Nimbus.lnk", &app, dir, None));
    }
    run_powershell(&script)
}

fn remove_shortcuts() {
    let script = "\
$programs = [Environment]::GetFolderPath('Programs')\n\
$desktop = [Environment]::GetFolderPath('Desktop')\n\
foreach ($p in @((Join-Path $programs 'Nimbus.lnk'), (Join-Path $programs 'Uninstall Nimbus.lnk'), (Join-Path $desktop 'Nimbus.lnk'))) {\n\
    if (Test-Path -LiteralPath $p) { Remove-Item -LiteralPath $p -Force }\n\
}\n";
    let _ = run_powershell(script);
}

fn register_uninstall(dir: &Path) -> Result<(), String> {
    let exe = dir.join("nimbus.exe");
    let uninstaller = dir.join("uninstall.exe");
    let size_kb = std::fs::metadata(&exe).map(|m| (m.len() / 1024).to_string()).unwrap_or_default();
    let values: [(&str, &str, String); 9] = [
        ("DisplayName", "REG_SZ", "Nimbus".into()),
        ("Publisher", "REG_SZ", "Suushian".into()),
        ("DisplayVersion", "REG_SZ", env!("CARGO_PKG_VERSION").into()),
        ("DisplayIcon", "REG_SZ", format!("\"{}\"", exe.display())),
        ("UninstallString", "REG_SZ", format!("\"{}\" --uninstall", uninstaller.display())),
        ("EstimatedSize", "REG_DWORD", size_kb),
        ("NoModify", "REG_DWORD", "1".into()),
        ("NoRepair", "REG_DWORD", "1".into()),
        ("QuietUninstallString", "REG_SZ", format!("\"{}\" --uninstall", uninstaller.display())),
    ];
    for (name, kind, value) in values {
        let ok = hidden_command("reg")
            .args(["add", UNINSTALL_KEY, "/v", name, "/t", kind, "/d", &value, "/f"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok {
            return Err(format!("Registering the uninstaller failed ({name})."));
        }
    }
    Ok(())
}

// -- entry point ------------------------------------------------------------------

fn main() {
    application().run(|cx: &mut App| {
        let uninstall = std::env::args()
            .any(|arg| arg.eq_ignore_ascii_case("--uninstall") || arg.eq_ignore_ascii_case("/uninstall"));
        cx.bind_keys([
            KeyBinding::new("backspace", text_field::Backspace, None),
            KeyBinding::new("delete", text_field::Delete, None),
            KeyBinding::new("left", text_field::Left, None),
            KeyBinding::new("right", text_field::Right, None),
            KeyBinding::new("shift-left", text_field::SelectLeft, None),
            KeyBinding::new("shift-right", text_field::SelectRight, None),
            KeyBinding::new("cmd-a", text_field::SelectAll, None),
            KeyBinding::new("cmd-v", text_field::Paste, None),
            KeyBinding::new("cmd-c", text_field::Copy, None),
            KeyBinding::new("cmd-x", text_field::Cut, None),
            KeyBinding::new("home", text_field::Home, None),
            KeyBinding::new("end", text_field::End, None),
            KeyBinding::new("enter", SetupPrimary, None),
            KeyBinding::new("escape", SetupQuit, None),
        ]);

        let bounds = Bounds::centered(None, size(px(780.0), px(540.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(780.0), px(540.0))),
                window_background: WindowBackgroundAppearance::Blurred,
                titlebar: Some(TitlebarOptions {
                    title: Some(if uninstall {
                        "Nimbus Uninstaller".into()
                    } else {
                        "Nimbus Setup".into()
                    }),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                ..Default::default()
            },
            move |window, cx| {
                let uninstall = uninstall;
                cx.new(|cx| Setup::new(window, cx, uninstall))
            },
        )
        .detach_and_log_err(cx);

        cx.on_window_closed(|cx, _window_id| cx.quit()).detach();
        cx.activate(true);
    });
}
