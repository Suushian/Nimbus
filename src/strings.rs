//! Interface text in both supported languages.
//!
//! [`Strings`] is a flat table of every user-visible string plus the
//! calendar name tables; [`Strings::for_lang`] hands out the English or
//! Persian instance as a `&'static` reference. Render code reaches it
//! through `Nimbus::strings()` (directly, or via the view snapshots), so
//! switching the language preference re-renders the whole window in the
//! new language with no signature churn beyond the snapshot fields.
//!
//! Model enum labels (`View::label` and friends) stay the canonical
//! English; the `*_label` helpers here delegate to them for English and
//! keep the Persian wording in this file. The Jalali name tables are
//! canonical in `crate::jalali`; the Gregorian ones live here (they used
//! to be private consts in `model.rs`).
//!
//! Persian text relies on the platform text layout (DirectWrite on
//! Windows) for shaping and bidi ordering — both are correct there.

use crate::{
    model::{DateFormat, Language, Priority, Recurrence, Sort, View},
    theme::{AccentPreset, ThemeMode},
};

pub struct Strings {
    pub lang: Language,

    // -- calendar name tables -------------------------------------------
    /// Sunday-first short weekday names (`Sun`, `Mon`, …).
    pub weekday_short_sun: [&'static str; 7],
    /// Sunday-first full weekday names.
    pub weekday_full_sun: [&'static str; 7],
    /// Short Gregorian month names (`Jan`, `Feb`, …).
    pub month_short_greg: [&'static str; 12],
    /// Full Gregorian month names.
    pub month_full_greg: [&'static str; 12],
    /// Jalali month names, فروردین first.
    pub jalali_months: [&'static str; 12],
    /// Saturday-first full Jalali weekday names.
    pub jalali_weekday_full: [&'static str; 7],
    /// Saturday-first short Jalali weekday names.
    pub jalali_weekday_short: [&'static str; 7],

    // -- relative due-date words -----------------------------------------
    pub due_yesterday: &'static str,
    pub due_today: &'static str,
    pub due_tomorrow: &'static str,

    // -- chrome ------------------------------------------------------------
    pub composer_placeholder: &'static str,
    pub search_placeholder: &'static str,
    pub projects_section: &'static str,
    pub new_project: &'static str,
    pub today_section: &'static str,
    pub completed_today: &'static str,
    pub still_open: &'static str,
    pub project_fallback: &'static str,
    pub saved: &'static str,
    pub undo_label: &'static str,
    pub repeat_off: &'static str,

    // -- focus session -----------------------------------------------------
    pub session_complete: &'static str,
    pub paused: &'static str,
    pub focusing: &'static str,
    pub resume: &'static str,
    pub pause_btn: &'static str,
    pub again: &'static str,
    pub complete_task: &'static str,
    pub stop_btn: &'static str,

    // -- tooltips ------------------------------------------------------------
    pub double_click_rename: &'static str,
    pub focus_tooltip: &'static str,
    pub delete_tooltip: &'static str,
    pub settings_tooltip: &'static str,

    // -- empty states ----------------------------------------------------------
    pub empty_no_matches_title: &'static str,
    pub empty_no_matches_sub: &'static str,
    pub empty_inbox_title: &'static str,
    pub empty_inbox_sub: &'static str,
    pub empty_today_title: &'static str,
    pub empty_today_sub: &'static str,
    pub empty_upcoming_title: &'static str,
    pub empty_upcoming_sub: &'static str,
    pub empty_done_title: &'static str,
    pub empty_done_sub: &'static str,
    pub empty_project_title: &'static str,
    pub empty_project_sub: &'static str,

    // -- settings ----------------------------------------------------------------
    pub settings_title: &'static str,
    pub appearance_section: &'static str,
    pub theme_setting: &'static str,
    pub accent_setting: &'static str,
    pub general_section: &'static str,
    pub language_setting: &'static str,
    pub default_calendar: &'static str,
    pub focus_session_setting: &'static str,
    pub focus_caption: &'static str,
    pub film_grain: &'static str,
    pub grain_caption: &'static str,
    pub autostart_label: &'static str,
    pub autostart_caption: &'static str,
    pub settings_footer: &'static str,
    pub replay_setup_label: &'static str,
    pub replay_setup_caption: &'static str,
    pub replay_setup_button: &'static str,

    // -- onboarding -------------------------------------------------------------
    pub ob_welcome_title: &'static str,
    pub ob_welcome_sub: &'static str,
    pub ob_feat_tasks: &'static str,
    pub ob_feat_calendar: &'static str,
    pub ob_feat_focus: &'static str,
    pub ob_get_started: &'static str,
    pub ob_language_title: &'static str,
    pub ob_language_sub: &'static str,
    pub ob_to_english_caption: &'static str,
    pub ob_to_persian_caption: &'static str,
    pub ob_theme_title: &'static str,
    pub ob_theme_sub: &'static str,
    pub ob_dark_caption: &'static str,
    pub ob_light_caption: &'static str,
    pub ob_accent_title: &'static str,
    pub ob_accent_sub: &'static str,
    pub ob_calendar_title: &'static str,
    pub ob_calendar_sub: &'static str,
    pub ob_gregorian_caption: &'static str,
    pub ob_shamsi_caption: &'static str,
    pub ob_done_title: &'static str,
    pub ob_done_sub: &'static str,
    pub ob_star_title: &'static str,
    pub ob_star_sub: &'static str,
    pub ob_start_button: &'static str,
    pub ob_continue: &'static str,
    pub ob_back: &'static str,
    pub ob_skip: &'static str,
}

pub static EN: Strings = Strings {
    lang: Language::English,
    weekday_short_sun: ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"],
    weekday_full_sun: [
        "Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday",
    ],
    month_short_greg: [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ],
    month_full_greg: [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ],
    jalali_months: crate::jalali::MONTH_NAMES_EN,
    jalali_weekday_full: crate::jalali::WEEKDAY_NAMES_EN,
    jalali_weekday_short: crate::jalali::WEEKDAY_SHORT_EN,
    due_yesterday: "Yesterday",
    due_today: "Today",
    due_tomorrow: "Tomorrow",
    composer_placeholder: "Add a task…",
    search_placeholder: "Search",
    projects_section: "PROJECTS",
    new_project: "New project",
    today_section: "TODAY",
    completed_today: "Completed today",
    still_open: "Still open",
    project_fallback: "Project",
    saved: "Saved",
    undo_label: "Undo",
    repeat_off: "Off",
    session_complete: "Session complete",
    paused: "Paused",
    focusing: "Focusing",
    resume: "Resume",
    pause_btn: "Pause",
    again: "Again",
    complete_task: "Complete task",
    stop_btn: "Stop",
    double_click_rename: "Double-click to rename",
    focus_tooltip: "Start a focus session",
    delete_tooltip: "Delete task",
    settings_tooltip: "Settings (Ctrl+,)",
    empty_no_matches_title: "No matches",
    empty_no_matches_sub: "Try a different search term.",
    empty_inbox_title: "Inbox zero",
    empty_inbox_sub: "Add your first task above.",
    empty_today_title: "Nothing due today",
    empty_today_sub: "Add a task and it lands right here.",
    empty_upcoming_title: "Nothing upcoming",
    empty_upcoming_sub: "Schedule something for later.",
    empty_done_title: "Nothing completed yet",
    empty_done_sub: "Tick a task off to see it here.",
    empty_project_title: "This project is empty",
    empty_project_sub: "Add a task to get started.",
    settings_title: "Settings",
    appearance_section: "APPEARANCE",
    theme_setting: "Theme",
    accent_setting: "Accent",
    general_section: "GENERAL",
    language_setting: "Language",
    default_calendar: "Default calendar",
    focus_session_setting: "Focus session",
    focus_caption: "Applies to the next session you start",
    film_grain: "Film grain",
    grain_caption: "Analog noise laid over the whole window",
    autostart_label: "Start with Windows",
    autostart_caption: "Launch Nimbus when you sign in",
    settings_footer: "Changes save immediately · Esc closes this panel",
    replay_setup_label: "Welcome setup",
    replay_setup_caption: "Replay the first-run setup",
    replay_setup_button: "Run again",
    ob_welcome_title: "Welcome to Nimbus",
    ob_welcome_sub: "A calm, keyboard-first home for your tasks. Take a minute to make it yours.",
    ob_feat_tasks: "Tasks, projects and priorities — without the clutter",
    ob_feat_calendar: "Shamsi and Gregorian dates, side by side",
    ob_feat_focus: "Focus sessions for when you want to dive in",
    ob_get_started: "Get started",
    ob_language_title: "App language",
    ob_language_sub: "Pick the language the interface is shown in. You can change it later in Settings.",
    ob_to_english_caption: "Continue in English",
    ob_to_persian_caption: "Continue in Persian",
    ob_theme_title: "Theme",
    ob_theme_sub: "Light or dark — it changes right away, and you can switch any time in Settings.",
    ob_dark_caption: "Easier on the eyes after dark",
    ob_light_caption: "Bright and clean, like daylight",
    ob_accent_title: "Accent colour",
    ob_accent_sub: "It tints buttons, checkboxes and progress rings. Pick the one that feels like you.",
    ob_calendar_title: "Calendar",
    ob_calendar_sub: "How due dates are displayed. Storage stays Gregorian either way — only the labels change.",
    ob_gregorian_caption: "Used in most of the world",
    ob_shamsi_caption: "The Persian solar calendar",
    ob_done_title: "You're all set",
    ob_done_sub: "Nimbus is ready — add a task with the composer above, or press Ctrl+N anywhere.",
    ob_star_title: "Star Nimbus on GitHub",
    ob_star_sub: "If Nimbus earns a place in your day, a star on the repo means a lot.",
    ob_start_button: "Start using Nimbus",
    ob_continue: "Continue",
    ob_back: "Back",
    ob_skip: "Skip setup",
};

pub static FA: Strings = Strings {
    lang: Language::Persian,
    weekday_short_sun: ["یکشنبه", "دوشنبه", "سه‌شنبه", "چهارشنبه", "پنجشنبه", "جمعه", "شنبه"],
    weekday_full_sun: ["یکشنبه", "دوشنبه", "سه‌شنبه", "چهارشنبه", "پنجشنبه", "جمعه", "شنبه"],
    month_short_greg: [
        "ژانویه", "فوریه", "مارس", "آوریل", "مه", "ژوئن", "ژوئیه", "اوت", "سپتامبر", "اکتبر",
        "نوامبر", "دسامبر",
    ],
    month_full_greg: [
        "ژانویه", "فوریه", "مارس", "آوریل", "مه", "ژوئن", "ژوئیه", "اوت", "سپتامبر", "اکتبر",
        "نوامبر", "دسامبر",
    ],
    jalali_months: crate::jalali::MONTH_NAMES_FA,
    jalali_weekday_full: crate::jalali::WEEKDAY_NAMES_FA,
    jalali_weekday_short: crate::jalali::WEEKDAY_SHORT_FA,
    due_yesterday: "دیروز",
    due_today: "امروز",
    due_tomorrow: "فردا",
    composer_placeholder: "تسکی اضافه کنید…",
    search_placeholder: "جستجو",
    projects_section: "پروژه‌ها",
    new_project: "پروژه جدید",
    today_section: "امروز",
    completed_today: "امروز تکمیل‌شده",
    still_open: "هنوز باز",
    project_fallback: "پروژه",
    saved: "ذخیره شد",
    undo_label: "واگرد",
    repeat_off: "بدون تکرار",
    session_complete: "جلسه کامل شد",
    paused: "مکث شده",
    focusing: "در حال تمرکز",
    resume: "ادامه",
    pause_btn: "مکث",
    again: "دوباره",
    complete_task: "تکمیل تسک",
    stop_btn: "توقف",
    double_click_rename: "دوبار کلیک کنید تا نام تغییر کند",
    focus_tooltip: "شروع جلسهٔ تمرکز",
    delete_tooltip: "حذف تسک",
    settings_tooltip: "تنظیمات (Ctrl+,)",
    empty_no_matches_title: "موردی پیدا نشد",
    empty_no_matches_sub: "عبارت دیگری برای جستجو امتحان کنید.",
    empty_inbox_title: "ورودی‌ها خالی است",
    empty_inbox_sub: "اولین تسک خود را در بالا اضافه کنید.",
    empty_today_title: "امروز چیزی سررسید نشده است",
    empty_today_sub: "تسکی اضافه کنید تا همین‌جا ظاهر شود.",
    empty_upcoming_title: "تسک آینده‌ای وجود ندارد",
    empty_upcoming_sub: "کاری را برای بعد زمان‌بندی کنید.",
    empty_done_title: "هنوز کاری تکمیل نشده است",
    empty_done_sub: "یک تسک را تیک بزنید تا اینجا ظاهر شود.",
    empty_project_title: "این پروژه خالی است",
    empty_project_sub: "برای شروع یک تسک اضافه کنید.",
    settings_title: "تنظیمات",
    appearance_section: "ظاهر",
    theme_setting: "تم",
    accent_setting: "رنگ اصلی",
    general_section: "عمومی",
    language_setting: "زبان",
    default_calendar: "تقویم پیش‌فرض",
    focus_session_setting: "جلسهٔ تمرکز",
    focus_caption: "برای جلسهٔ بعدی انجام می‌شود",
    film_grain: "نویز فیلم",
    grain_caption: "نویز آنالوگ روی کل پنجره",
    autostart_label: "شروع با ویندوز",
    autostart_caption: "اجرا هنگام ورود به ویندوز",
    settings_footer: "تغییرات بلافاصله ذخیره می‌شوند · Esc این پنل را می‌بندد",
    replay_setup_label: "راه‌اندازی خوش‌آمد",
    replay_setup_caption: "صفحه‌های خوش‌آمد و انتخاب ترجیحات را دوباره ببینید",
    replay_setup_button: "اجرای دوباره",
    ob_welcome_title: "به Nimbus خوش آمدید",
    ob_welcome_sub: "خانه‌ای آرام و کیبورد‌محور برای تسک‌های شما. یک دقیقه وقت بگذارید تا آن را مال خودتان کنید.",
    ob_feat_tasks: "تسک‌ها، پروژه‌ها و اولویت‌ها — بدون شلوغی",
    ob_feat_calendar: "تاریخ شمسی و میلادی در کنار هم",
    ob_feat_focus: "جلسه‌های تمرکز برای وقتی که می‌خواهید غرق شوید",
    ob_get_started: "شروع کنید",
    ob_language_title: "زبان برنامه",
    ob_language_sub: "زبانی را انتخاب کنید که رابط برنامه با آن نمایش داده می‌شود. بعداً از تنظیمات می‌توانید تغییرش دهید.",
    ob_to_english_caption: "ادامه به انگلیسی",
    ob_to_persian_caption: "ادامه به فارسی",
    ob_theme_title: "تم برنامه",
    ob_theme_sub: "روشن یا تیره — بلافاصله تغییر می‌کند و هر وقت خواستید از تنظیمات عوضش کنید.",
    ob_dark_caption: "چشم‌ها در شب راحت‌ترند",
    ob_light_caption: "روشن و تمیز، مثل روز",
    ob_accent_title: "رنگ اصلی برنامه",
    ob_accent_sub: "روی دکمه‌ها، چک‌باکس‌ها و حلقه‌های پیشرفت می‌نشیند. آنی را انتخاب کنید که بیشتر شبیه شماست.",
    ob_calendar_title: "نوع تقویم",
    ob_calendar_sub: "نمایش تاریخ‌های سررسید چطور باشد. ذخیره‌سازی در هر حال میلادی است؛ فقط برچسب‌ها عوض می‌شوند.",
    ob_gregorian_caption: "رایج در بیشتر جهان",
    ob_shamsi_caption: "تقویم خورشیدی فارسی",
    ob_done_title: "همه‌چیز آماده است",
    ob_done_sub: "Nimbus آماده است — با کادر بالا یک تسک اضافه کنید، یا هر جا بودید Ctrl+N را بزنید.",
    ob_star_title: "Nimbus را در گیت‌هاب ستاره کنید",
    ob_star_sub: "اگر Nimbus جای خودش را در برنامهٔ روزانهٔ شما پیدا کرد، یک ستاره در گیت‌هاب خیلی ارزش دارد.",
    ob_start_button: "شروع استفاده",
    ob_continue: "ادامه",
    ob_back: "بازگشت",
    ob_skip: "رد کردن راه‌اندازی",
};

impl Strings {
    pub fn for_lang(lang: Language) -> &'static Strings {
        match lang {
            Language::English => &EN,
            Language::Persian => &FA,
        }
    }

    // -- enum labels (English delegates to the model's canonical label) ----

    pub fn view_label(&self, view: View) -> &'static str {
        match self.lang {
            Language::English => view.label(),
            Language::Persian => match view {
                View::Inbox => "ورودی‌ها",
                View::Today => "امروز",
                View::Upcoming => "پیش‌رو",
                View::Done => "انجام‌شده",
            },
        }
    }

    pub fn sort_label(&self, sort: Sort) -> &'static str {
        match self.lang {
            Language::English => sort.label(),
            Language::Persian => match sort {
                Sort::Manual => "دستی",
                Sort::Priority => "اولویت",
                Sort::Due => "تاریخ سررسید",
            },
        }
    }

    pub fn date_format_label(&self, format: DateFormat) -> &'static str {
        match self.lang {
            Language::English => format.label(),
            Language::Persian => match format {
                DateFormat::Jalali => "شمسی",
                DateFormat::Gregorian => "میلادی",
            },
        }
    }

    pub fn recurrence_label(&self, rule: Recurrence) -> &'static str {
        match self.lang {
            Language::English => rule.label(),
            Language::Persian => match rule {
                Recurrence::Daily => "روزانه",
                Recurrence::Weekly => "هفتگی",
                Recurrence::Monthly => "ماهانه",
            },
        }
    }

    pub fn recurrence_label_opt(&self, rule: Option<Recurrence>) -> &'static str {
        match rule {
            Some(rule) => self.recurrence_label(rule),
            None => self.repeat_off,
        }
    }

    pub fn priority_name(&self, priority: Priority) -> &'static str {
        match self.lang {
            Language::English => match priority {
                Priority::None => "None",
                Priority::Low => "Low",
                Priority::Medium => "Medium",
                Priority::High => "High",
            },
            Language::Persian => match priority {
                Priority::None => "بدون اولویت",
                Priority::Low => "کم",
                Priority::Medium => "متوسط",
                Priority::High => "بالا",
            },
        }
    }

    pub fn accent_name(&self, preset: AccentPreset) -> &'static str {
        match self.lang {
            Language::English => preset.label(),
            Language::Persian => match preset {
                AccentPreset::Sky => "آسمانی",
                AccentPreset::Indigo => "نیلی",
                AccentPreset::Violet => "بنفش",
                AccentPreset::Rose => "صورتی",
                AccentPreset::Amber => "کهربایی",
                AccentPreset::Emerald => "زمردی",
            },
        }
    }

    pub fn theme_mode_name(&self, mode: ThemeMode) -> &'static str {
        match self.lang {
            Language::English => match mode {
                ThemeMode::Dark => "Dark",
                ThemeMode::Light => "Light",
            },
            Language::Persian => match mode {
                ThemeMode::Dark => "تیره",
                ThemeMode::Light => "روشن",
            },
        }
    }

    // -- parameterized lines -------------------------------------------------

    pub fn overdue_label(&self, days: u32) -> String {
        match self.lang {
            Language::English => format!("Overdue {days}d"),
            Language::Persian => format!("{days} روز تأخیر"),
        }
    }

    pub fn focus_minutes_label(&self, minutes: u32) -> String {
        match self.lang {
            Language::English => format!("{minutes} min"),
            Language::Persian => format!("{minutes} دقیقه"),
        }
    }

    pub fn session_line(&self, status: &str, minutes: u32) -> String {
        match self.lang {
            Language::English => format!("{status} · {minutes} min session"),
            Language::Persian => format!("{status} · جلسه {minutes} دقیقه‌ای"),
        }
    }

    pub fn all_clear_line(&self, done: usize, total: usize) -> String {
        match self.lang {
            Language::English => format!("All clear — {done} of {total} done"),
            Language::Persian => format!("همه‌چیز تمام است — {done} از {total} انجام شده"),
        }
    }

    pub fn progress_line(&self, date_label: &str, done: usize, total: usize) -> String {
        match self.lang {
            Language::English => format!("{date_label} · {done} of {total} done"),
            Language::Persian => format!("{date_label} · {done} از {total} انجام شده"),
        }
    }

    pub fn open_done_line(&self, open: usize, done: usize) -> String {
        match self.lang {
            Language::English => format!("{open} open · {done} done"),
            Language::Persian => format!("{open} باز · {done} انجام‌شده"),
        }
    }

    pub fn priority_tooltip(&self, name: &str) -> String {
        match self.lang {
            Language::English => format!("Priority: {name} — click to cycle"),
            Language::Persian => format!("اولویت: {name} — برای تغییر کلیک کنید"),
        }
    }

    pub fn repeat_tooltip(&self, label: &str) -> String {
        match self.lang {
            Language::English => format!("Repeat: {label} — click to cycle"),
            Language::Persian => format!("تکرار: {label} — برای تغییر کلیک کنید"),
        }
    }

    pub fn calendar_tooltip(&self, label: &str) -> String {
        match self.lang {
            Language::English => format!("Calendar: {label} — click to switch"),
            Language::Persian => format!("تقویم: {label} — برای تغییر کلیک کنید"),
        }
    }

    pub fn sort_tooltip(&self, label: &str) -> String {
        match self.lang {
            Language::English => format!("Sort: {label} — click to cycle"),
            Language::Persian => format!("مرتب‌سازی: {label} — برای تغییر کلیک کنید"),
        }
    }

    pub fn step_of(&self, step: usize, total: usize) -> String {
        match self.lang {
            Language::English => format!("Step {step} of {total}"),
            Language::Persian => format!("گام {step} از {total}"),
        }
    }
}
