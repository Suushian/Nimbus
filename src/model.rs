//! Task model, views and on-disk persistence.
//!
//! The store is intentionally small: a flat list of tasks plus a list of
//! projects, serialised as JSON in the platform config directory. Every
//! mutation is written straight back to disk so the app can be closed at any
//! moment without losing state.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::theme::{AccentPreset, ThemeMode};

/// Identifier for a task.
pub type TaskId = u64;
/// Identifier for a project.
pub type ProjectId = u64;

/// Bumped whenever the on-disk shape changes in a way old files cannot satisfy.
const SCHEMA_VERSION: u32 = 2;

/// Default palette assigned to new projects, in order.
pub const PROJECT_COLORS: [u32; 8] = [
    0x38BDF8, 0xA78BFA, 0xF472B6, 0xFB923C, 0xFBBF24, 0x4ADE80, 0x2DD4BF, 0x94A3B8,
];

/// Importance of a task. `None` is the default for a freshly added task.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Priority {
    None,
    Low,
    Medium,
    High,
}

impl Priority {
    /// Cycles to the next priority in `None -> Low -> Medium -> High -> None`.
    pub fn next(self) -> Self {
        match self {
            Priority::None => Priority::Low,
            Priority::Low => Priority::Medium,
            Priority::Medium => Priority::High,
            Priority::High => Priority::None,
        }
    }

    /// Sort key with the most urgent priority first.
    pub fn rank(self) -> u8 {
        match self {
            Priority::High => 3,
            Priority::Medium => 2,
            Priority::Low => 1,
            Priority::None => 0,
        }
    }
}

/// Interface language. `English` is the default (and the fallback for
/// store files written before the preference existed); `Persian` selects
/// the `crate::strings` Persian table. Calendar *names* follow the same
/// choice — see `DueDate::label_lang`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    English,
    Persian,
}

impl Language {
    /// The language's own name for itself, shown on the onboarding
    /// language cards regardless of the current interface language.
    pub fn own_name(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::Persian => "فارسی",
        }
    }
}

/// Which calendar due dates are displayed in. Storage is always Gregorian
/// epoch days; this only changes formatting (see `crate::jalali`).
///
/// `Jalali` is the default because Persian dates were requested as a
/// first-class display mode; the status bar toggle flips it and the choice
/// persists in the store file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DateFormat {
    #[default]
    Jalali,
    Gregorian,
}

impl DateFormat {
    pub fn other(self) -> Self {
        match self {
            DateFormat::Jalali => DateFormat::Gregorian,
            DateFormat::Gregorian => DateFormat::Jalali,
        }
    }

    /// Short label for the status-bar toggle and settings.
    pub fn label(self) -> &'static str {
        match self {
            DateFormat::Jalali => "Shamsi",
            DateFormat::Gregorian => "Gregorian",
        }
    }
}

/// How close a due date is, which drives its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Urgency {
    Overdue,
    Today,
    Soon,
    Later,
}

/// A calendar day, stored as whole days since 1970-01-01 so that comparisons
/// never depend on the time of day.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DueDate(pub i64);

impl DueDate {
    pub fn today() -> Self {
        Self(today())
    }

    pub fn tomorrow() -> Self {
        Self(today() + 1)
    }

    pub fn next_week() -> Self {
        Self(today() + 7)
    }

    pub fn is_overdue(self) -> bool {
        self.0 < today()
    }

    pub fn is_today(self) -> bool {
        self.0 == today()
    }

    pub fn is_future(self) -> bool {
        self.0 > today()
    }

    pub fn urgency(self) -> Urgency {
        if self.is_overdue() {
            Urgency::Overdue
        } else if self.is_today() {
            Urgency::Today
        } else if self.0 - today() <= 3 {
            Urgency::Soon
        } else {
            Urgency::Later
        }
    }

    /// A short human label, e.g. `Today`, `Overdue 2d`, `Fri`, `12 Mar`.
    pub fn label(self) -> String {
        self.label_lang(Language::English)
    }

    /// [`DueDate::label`] in the interface language: relative words and
    /// the weekday/month name tables follow `lang` (see `crate::strings`).
    pub fn label_lang(self, lang: Language) -> String {
        let strings = crate::strings::Strings::for_lang(lang);
        let delta = self.0 - today();
        match delta {
            i64::MIN..=-2 => strings.overdue_label((-delta) as u32),
            -1 => strings.due_yesterday.to_string(),
            0 => strings.due_today.to_string(),
            1 => strings.due_tomorrow.to_string(),
            2..=6 => strings.weekday_short_sun[weekday(self.0) as usize].to_string(),
            _ => {
                let (_year, month, day) = civil_from_days(self.0);
                format!("{} {}", day, strings.month_short_greg[(month - 1) as usize])
            }
        }
    }

    /// The badge label in the chosen calendar: relative labels stay relative
    /// (`Today`, `Tomorrow`, `Overdue 2d`) and absolute dates switch
    /// calendars (Shamsi month names follow the interface language).
    pub fn label_fmt(self, format: DateFormat) -> String {
        self.label_fmt_lang(format, Language::English)
    }

    pub fn label_fmt_lang(self, format: DateFormat, lang: Language) -> String {
        match format {
            DateFormat::Gregorian => self.label_lang(lang),
            DateFormat::Jalali => self.label_shamsi_lang(lang),
        }
    }

    fn label_shamsi_lang(self, lang: Language) -> String {
        let strings = crate::strings::Strings::for_lang(lang);
        let delta = self.0 - today();
        match delta {
            i64::MIN..=-2 => strings.overdue_label((-delta) as u32),
            -1 => strings.due_yesterday.to_string(),
            0 => strings.due_today.to_string(),
            1 => strings.due_tomorrow.to_string(),
            2..=6 => strings.jalali_weekday_short[fa_weekday_index(self.0)].to_string(),
            _ => {
                let date = crate::jalali::from_epoch_days(self.0);
                format!(
                    "{} {}",
                    date.day,
                    strings.jalali_months[(date.month - 1) as usize]
                )
            }
        }
    }
}

/// How a task repeats. Completing a recurring task leaves the finished
/// instance in Done and spawns the next occurrence (see `Store::toggle`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Recurrence {
    Daily,
    Weekly,
    Monthly,
}

impl Recurrence {
    pub const ALL: [Recurrence; 3] = [Recurrence::Daily, Recurrence::Weekly, Recurrence::Monthly];

    /// Next step in the cycle, `None` after `Monthly` (the row button cycles
    /// `off → Daily → Weekly → Monthly → off`).
    pub fn cycled(self) -> Option<Self> {
        match self {
            Recurrence::Daily => Some(Recurrence::Weekly),
            Recurrence::Weekly => Some(Recurrence::Monthly),
            Recurrence::Monthly => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Recurrence::Daily => "Daily",
            Recurrence::Weekly => "Weekly",
            Recurrence::Monthly => "Monthly",
        }
    }

    /// The due date one period after `due`. Monthly clamps the day to the
    /// next month's length (Jan 31 → Feb 28/29).
    pub fn advance(self, due: DueDate) -> DueDate {
        match self {
            Recurrence::Daily => DueDate(due.0 + 1),
            Recurrence::Weekly => DueDate(due.0 + 7),
            Recurrence::Monthly => {
                let (year, month, day) = civil_from_days(due.0);
                let (year, month) = if month == 12 {
                    (year + 1, 1)
                } else {
                    (year, month + 1)
                };
                let day = day.min(days_in_month(year, month));
                DueDate(days_from_civil(year, month, day))
            }
        }
    }
}

/// Gregorian month length, leap-aware.
fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => {
            if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                29
            } else {
                28
            }
        }
    }
}

/// A single task in the list.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Task {
    pub id: TaskId,
    pub title: String,
    pub done: bool,
    pub priority: Priority,
    /// Owning project, or `None` for the inbox.
    pub project: Option<ProjectId>,
    /// When the task is due, if at all.
    pub due: Option<DueDate>,
    /// Repetition rule, or `None` for a one-off task. `#[serde(default)]`
    /// keeps data files written before recurrence existed loadable.
    #[serde(default)]
    pub recurrence: Option<Recurrence>,
    pub created_at: i64,
    pub completed_at: Option<i64>,
}

/// A named bucket tasks can be filed into.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    pub id: ProjectId,
    pub name: String,
    pub color: u32,
    pub created_at: i64,
}

/// The built-in views shown in the ribbon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Inbox,
    Today,
    Upcoming,
    Done,
}

impl View {
    pub const ALL: [View; 4] = [View::Inbox, View::Today, View::Upcoming, View::Done];

    pub fn label(self) -> &'static str {
        match self {
            View::Inbox => "Inbox",
            View::Today => "Today",
            View::Upcoming => "Upcoming",
            View::Done => "Done",
        }
    }

    /// Position in [`View::ALL`], used to drive the animated ribbon indicator.
    pub fn index(self) -> f32 {
        match self {
            View::Inbox => 0.0,
            View::Today => 1.0,
            View::Upcoming => 2.0,
            View::Done => 3.0,
        }
    }

    /// The due date a new task inherits when created from this view.
    pub fn default_due(self) -> Option<DueDate> {
        match self {
            View::Today => Some(DueDate::today()),
            View::Upcoming => Some(DueDate::tomorrow()),
            _ => None,
        }
    }

    /// Whether a task belongs in this view.
    pub fn contains(self, task: &Task) -> bool {
        match self {
            View::Inbox => true,
            View::Today => !task.done && task.due.is_some_and(|due| !due.is_future()),
            View::Upcoming => !task.done && task.due.is_some_and(|due| due.is_future()),
            View::Done => task.done,
        }
    }
}

/// What the main pane is currently showing: a built-in view or one project.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    View(View),
    Project(ProjectId),
}

/// How the visible list is ordered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Manual,
    Priority,
    Due,
}

impl Sort {
    pub const ALL: [Sort; 3] = [Sort::Manual, Sort::Priority, Sort::Due];

    pub fn label(self) -> &'static str {
        match self {
            Sort::Manual => "Manual",
            Sort::Priority => "Priority",
            Sort::Due => "Due date",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Sort::Manual => Sort::Priority,
            Sort::Priority => Sort::Due,
            Sort::Due => Sort::Manual,
        }
    }
}

/// User preferences, persisted inside the same JSON file as the tasks.
/// Every field defaults (via `Default` + `#[serde(default)]`) so files
/// written before the settings panel existed load with the historical
/// behaviour: dark theme, sky accent, 25-minute focus sessions, grain on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme_mode: ThemeMode,
    pub accent: AccentPreset,
    /// Length of a focus session in minutes (15, 25 or 50 in the UI).
    pub focus_minutes: u32,
    /// Film-grain overlay across the window.
    pub grain: bool,
    /// Launch at Windows sign-in (the HKCU `Run` registry key).
    pub autostart: bool,
    /// Interface language (see [`Language`]).
    pub language: Language,
    /// Major app version whose welcome/setup flow was last completed
    /// (0 = never). Onboarding shows while this is behind the running
    /// app's major version ([`app_major_version`]): a major upgrade
    /// re-offers setup once (its preferences — language included — may
    /// have grown), point releases never re-onboard, and the flow stays
    /// skippable with the user's current choices preselected. Store
    /// files written before the flow existed have no field and read as
    /// 0 through the struct-level serde default.
    pub onboarded_major: u32,
}

/// The running app's major version (`2` for `2.0.0`), parsed from the
/// crate version the binary was built with.
pub fn app_major_version() -> u32 {
    env!("CARGO_PKG_VERSION")
        .split('.')
        .next()
        .and_then(|major| major.parse().ok())
        .unwrap_or(0)
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme_mode: ThemeMode::Dark,
            accent: AccentPreset::Sky,
            focus_minutes: 25,
            grain: true,
            autostart: false,
            language: Language::English,
            onboarded_major: 0,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct StoreFile {
    version: u32,
    tasks: Vec<Task>,
    projects: Vec<Project>,
    next_task_id: TaskId,
    next_project_id: ProjectId,
    /// Display calendar for dates. `#[serde(default)]` keeps files written
    /// before the setting existed loadable (they get the Jalali default).
    #[serde(default)]
    date_format: DateFormat,
    /// User preferences; defaulted for files predating the settings panel.
    #[serde(default)]
    settings: Settings,
}

/// In-memory task list with JSON persistence.
pub struct Store {
    tasks: Vec<Task>,
    projects: Vec<Project>,
    next_task_id: TaskId,
    next_project_id: ProjectId,
    date_format: DateFormat,
    settings: Settings,
    path: PathBuf,
}

impl Store {
    /// Loads the store from disk, falling back to a freshly seeded list when the
    /// file is missing, unreadable or written by an older schema.
    pub fn load() -> Self {
        let path = Self::path();
        let loaded = std::fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<StoreFile>(&raw).ok())
            .filter(|file| file.version == SCHEMA_VERSION);

        match loaded {
            Some(file) => Store {
                tasks: file.tasks,
                projects: file.projects,
                next_task_id: file.next_task_id,
                next_project_id: file.next_project_id,
                date_format: file.date_format,
                settings: file.settings,
                path,
            },
            None => {
                let mut store = Store {
                    tasks: Vec::new(),
                    projects: Vec::new(),
                    next_task_id: 1,
                    next_project_id: 1,
                    date_format: DateFormat::default(),
                    settings: Settings::default(),
                    path,
                };
                store.seed();
                store
            }
        }
    }

    /// Creates a few example tasks and projects so the app never opens empty.
    fn seed(&mut self) {
        let work = self.add_project("Work");
        let personal = self.add_project("Personal");
        let now = now();
        // (title, priority, done, project, days from today)
        let samples: [(&str, Priority, bool, Option<ProjectId>, Option<i64>); 7] = [
            ("Review the quarterly roadmap", Priority::High, false, Some(work), Some(0)),
            ("Draft the release notes", Priority::Medium, false, Some(work), Some(0)),
            ("Book a dentist appointment", Priority::Low, false, Some(personal), Some(-1)),
            ("Walk for 30 minutes", Priority::None, false, Some(personal), Some(0)),
            ("Plan the weekend trip", Priority::Low, false, Some(personal), Some(3)),
            ("Reply to the design review", Priority::Medium, false, Some(work), Some(1)),
            ("Read two chapters", Priority::None, true, Some(personal), Some(0)),
        ];
        for (index, (title, priority, done, project, due)) in samples.into_iter().enumerate() {
            let id = self.next_task_id;
            self.next_task_id += 1;
            self.tasks.push(Task {
                id,
                title: title.to_string(),
                done,
                priority,
                project,
                due: due.map(|offset| DueDate(today() + offset)),
                recurrence: None,
                created_at: now - index as i64 * 60,
                completed_at: if done { Some(now) } else { None },
            });
        }
        self.save();
    }

    fn path() -> PathBuf {
        let mut dir = config_dir();
        dir.push("Nimbus");
        dir.push("tasks.json");
        dir
    }

    /// Writes the current state to disk. Failures are ignored on purpose: the
    /// UI must never break because the disk is unavailable.
    pub fn save(&self) {
        let file = StoreFile {
            version: SCHEMA_VERSION,
            tasks: self.tasks.clone(),
            projects: self.projects.clone(),
            next_task_id: self.next_task_id,
            next_project_id: self.next_project_id,
            date_format: self.date_format,
            settings: self.settings,
        };
        let Ok(json) = serde_json::to_string_pretty(&file) else {
            return;
        };
        if let Some(parent) = self.path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&self.path, json);
    }

    // -- settings ----------------------------------------------------------

    /// The calendar dates are displayed in (display-only; storage is
    /// always Gregorian epoch days).
    pub fn settings(&self) -> Settings {
        self.settings
    }

    pub fn set_settings(&mut self, settings: Settings) {
        self.settings = settings;
    }

    pub fn date_format(&self) -> DateFormat {
        self.date_format
    }

    pub fn set_date_format(&mut self, format: DateFormat) {
        self.date_format = format;
    }

    // -- tasks -------------------------------------------------------------

    /// Appends a new task and returns its id.
    pub fn add(
        &mut self,
        title: &str,
        project: Option<ProjectId>,
        due: Option<DueDate>,
    ) -> TaskId {
        let id = self.next_task_id;
        self.next_task_id += 1;
        self.tasks.push(Task {
            id,
            title: title.to_string(),
            done: false,
            priority: Priority::None,
            project,
            due,
            recurrence: None,
            created_at: now(),
            completed_at: None,
        });
        id
    }

    /// Flips a task's done state. Completing a recurring task also spawns
    /// its next occurrence: the finished instance stays in Done (with its
    /// completion timestamp, for the daily summary), and a fresh copy —
    /// same title, project, priority and rule — is appended with the due
    /// date advanced one period at a time until it lands in the future, so
    /// an overdue recurring task completed late does not instantly respawn
    /// overdue. Un-completing a task never removes a spawned occurrence.
    pub fn toggle(&mut self, id: TaskId) {
        let Some(index) = self.tasks.iter().position(|task| task.id == id) else {
            return;
        };

        // Flip first, clone second: the clone (if this completion spawns a
        // successor) must not hold a borrow on `self.tasks` while we push.
        let spawned_source = {
            let task = &mut self.tasks[index];
            task.done = !task.done;
            task.completed_at = if task.done { Some(now()) } else { None };
            if task.done && task.recurrence.is_some() {
                Some(task.clone())
            } else {
                None
            }
        };

        if let Some(mut next) = spawned_source {
            let recurrence = next.recurrence.expect("checked above");
            let today = today();
            let mut due = next.due.unwrap_or_else(DueDate::today);
            loop {
                due = recurrence.advance(due);
                if due.0 > today {
                    break;
                }
            }
            next.id = self.next_task_id;
            self.next_task_id += 1;
            next.done = false;
            next.completed_at = None;
            next.created_at = now();
            next.due = Some(due);
            self.tasks.push(next);
        }
    }

    /// Removes a task and returns it, so the caller can offer an undo.
    pub fn remove(&mut self, id: TaskId) -> Option<Task> {
        let index = self.tasks.iter().position(|task| task.id == id)?;
        Some(self.tasks.remove(index))
    }

    /// Puts a previously removed task back, preserving its original position.
    pub fn restore(&mut self, task: Task) {
        if self.tasks.iter().any(|existing| existing.id == task.id) {
            return;
        }
        let index = self
            .tasks
            .iter()
            .position(|existing| existing.created_at > task.created_at)
            .unwrap_or(self.tasks.len());
        self.tasks.insert(index, task);
    }

    pub fn cycle_priority(&mut self, id: TaskId) {
        if let Some(task) = self.tasks.iter_mut().find(|task| task.id == id) {
            task.priority = task.priority.next();
        }
    }

    /// Cycles the repetition rule: `off → Daily → Weekly → Monthly → off`.
    pub fn cycle_recurrence(&mut self, id: TaskId) {
        if let Some(task) = self.tasks.iter_mut().find(|task| task.id == id) {
            task.recurrence = match task.recurrence {
                None => Some(Recurrence::Daily),
                Some(recurrence) => recurrence.cycled(),
            };
        }
    }

    pub fn set_due(&mut self, id: TaskId, due: Option<DueDate>) {
        if let Some(task) = self.tasks.iter_mut().find(|task| task.id == id) {
            task.due = due;
        }
    }

    pub fn set_project(&mut self, id: TaskId, project: Option<ProjectId>) {
        if let Some(task) = self.tasks.iter_mut().find(|task| task.id == id) {
            task.project = project;
        }
    }

    /// Renames a task. The new title is trimmed; an empty or unchanged
    /// title leaves the task untouched and returns `false`, so an inline
    /// editor left blank simply reverts.
    pub fn rename_task(&mut self, id: TaskId, title: &str) -> bool {
        let title = title.trim();
        if title.is_empty() {
            return false;
        }
        match self.tasks.iter_mut().find(|task| task.id == id) {
            Some(task) if task.title != title => {
                task.title = title.to_string();
                true
            }
            _ => false,
        }
    }

    /// Removes every completed task and returns how many were removed.
    pub fn clear_completed(&mut self) -> usize {
        let before = self.tasks.len();
        self.tasks.retain(|task| !task.done);
        before - self.tasks.len()
    }

    // -- projects ----------------------------------------------------------

    /// Creates a project with the next free name and returns its id.
    pub fn add_project(&mut self, name: &str) -> ProjectId {
        let id = self.next_project_id;
        self.next_project_id += 1;
        let color = PROJECT_COLORS[self.projects.len() % PROJECT_COLORS.len()];
        self.projects.push(Project {
            id,
            name: name.to_string(),
            color,
            created_at: now(),
        });
        id
    }

    /// A unique default name for a new project: `Project 1`, `Project 2`, ...
    pub fn next_project_name(&self) -> String {
        let mut index = self.projects.len() + 1;
        loop {
            let candidate = format!("Project {index}");
            if !self.projects.iter().any(|project| project.name == candidate) {
                return candidate;
            }
            index += 1;
        }
    }

    /// Renames a project. Trimmed; empty or unchanged names are rejected
    /// (`false`) so a blank inline edit simply reverts.
    pub fn rename_project(&mut self, id: ProjectId, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() {
            return false;
        }
        match self.projects.iter_mut().find(|project| project.id == id) {
            Some(project) if project.name != name => {
                project.name = name.to_string();
                true
            }
            _ => false,
        }
    }

    /// Removes a project and moves its tasks back to the inbox.
    pub fn remove_project(&mut self, id: ProjectId) {
        self.projects.retain(|project| project.id != id);
        for task in self.tasks.iter_mut() {
            if task.project == Some(id) {
                task.project = None;
            }
        }
    }

    pub fn task(&self, id: TaskId) -> Option<&Task> {
        self.tasks.iter().find(|task| task.id == id)
    }

    pub fn project(&self, id: ProjectId) -> Option<&Project> {
        self.projects.iter().find(|project| project.id == id)
    }

    pub fn projects(&self) -> &[Project] {
        &self.projects
    }

    // -- queries -----------------------------------------------------------

    /// Tasks matching `scope` and `query`, ordered by `sort`.
    ///
    /// Completed tasks always sink to the bottom so the open work stays in
    /// reach, whichever ordering is active.
    pub fn visible(&self, scope: Scope, sort: Sort, query: &str) -> Vec<Task> {
        let needle = query.trim().to_lowercase();
        let mut list: Vec<Task> = self
            .tasks
            .iter()
            .filter(|task| {
                let in_scope = match scope {
                    Scope::View(view) => view.contains(task),
                    Scope::Project(id) => task.project == Some(id),
                };
                in_scope && (needle.is_empty() || task.title.to_lowercase().contains(&needle))
            })
            .cloned()
            .collect();

        list.sort_by(|a, b| {
            a.done
                .cmp(&b.done)
                .then_with(|| match sort {
                    Sort::Manual => a.created_at.cmp(&b.created_at),
                    Sort::Priority => b.priority.rank().cmp(&a.priority.rank()),
                    Sort::Due => match (a.due, b.due) {
                        (Some(x), Some(y)) => x.cmp(&y),
                        (Some(_), None) => std::cmp::Ordering::Less,
                        (None, Some(_)) => std::cmp::Ordering::Greater,
                        (None, None) => a.created_at.cmp(&b.created_at),
                    },
                })
        });
        list
    }

    /// Number of tasks in a view.
    pub fn view_count(&self, view: View) -> usize {
        self.tasks.iter().filter(|task| view.contains(task)).count()
    }

    /// Number of tasks filed under a project.
    pub fn project_count(&self, id: ProjectId) -> usize {
        self.tasks.iter().filter(|task| task.project == Some(id)).count()
    }

    /// `(completed, total)` across the whole list.
    pub fn counts(&self) -> (usize, usize) {
        let total = self.tasks.len();
        let done = self.tasks.iter().filter(|task| task.done).count();
        (done, total)
    }

    /// Tasks completed since local midnight.
    pub fn completed_today(&self) -> usize {
        let start = today() * 86_400;
        self.tasks
            .iter()
            .filter(|task| task.completed_at.is_some_and(|at| at >= start))
            .count()
    }
}

fn config_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            return PathBuf::from(appdata);
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
            return PathBuf::from(xdg);
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(".config");
        }
    }
    PathBuf::from(".")
}

/// Seconds since the Unix epoch.
pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

/// Whole days since 1970-01-01, in the user's local timezone.
pub fn today() -> i64 {
    #[cfg(target_os = "windows")]
    {
        if let Some((year, month, day)) = crate::win32::local_date() {
            return days_from_civil(year, month, day);
        }
    }
    now().div_euclid(86_400)
}

/// Converts a `(year, month, day)` civil date into days since 1970-01-01.
///
/// Howard Hinnant's `days_from_civil` algorithm.
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let yoe = (year - era * 400) as u64;
    let mp = if month > 2 { month - 3 } else { month + 9 } as u64;
    let doy = (153 * mp + 2) / 5 + day as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

/// Converts days-since-epoch into a `(year, month, day)` civil date.
///
/// Howard Hinnant's `civil_from_days` algorithm.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

/// `0` is Sunday, `6` is Saturday.
fn weekday(days: i64) -> u32 {
    (days + 4).rem_euclid(7) as u32
}

/// Index into `jalali::WEEKDAY_NAMES_EN`, whose week starts on Saturday:
/// Saturday → 0, Sunday → 1, …, Friday → 6.
fn fa_weekday_index(days: i64) -> usize {
    ((weekday(days) + 1) % 7) as usize
}

// Weekday/month name tables for both languages live in `crate::strings`
// (`weekday_full_sun`, `month_full_greg`, …); the Jalali tables are split
// between `crate::jalali` (canonical arrays) and `crate::strings`.

/// A human readable label for today, e.g. `Tuesday, 30 December`.
pub fn date_label() -> String {
    date_label_lang(Language::English)
}

/// [`date_label`] in the interface language.
pub fn date_label_lang(lang: Language) -> String {
    let strings = crate::strings::Strings::for_lang(lang);
    let days = today();
    let (_year, month, day) = civil_from_days(days);
    format!(
        "{}, {} {}",
        strings.weekday_full_sun[weekday(days) as usize],
        day,
        strings.month_full_greg[(month - 1) as usize]
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn due_on(year: i64, month: u32, day: u32) -> DueDate {
        DueDate(days_from_civil(year, month, day))
    }

    fn make_task(id: TaskId, due: Option<DueDate>, recurrence: Option<Recurrence>) -> Task {
        Task {
            id,
            title: "Task".to_string(),
            done: false,
            priority: Priority::None,
            project: None,
            due,
            recurrence,
            created_at: id as i64,
            completed_at: None,
        }
    }

    fn test_store(tasks: Vec<Task>) -> Store {
        let next_task_id = tasks.iter().map(|task| task.id).max().unwrap_or(0) + 1;
        Store {
            tasks,
            projects: Vec::new(),
            next_task_id,
            next_project_id: 1,
            date_format: DateFormat::default(),
            settings: Settings::default(),
            path: PathBuf::new(),
        }
    }

    #[test]
    fn settings_default_when_missing_from_file() {
        // A file written before the settings panel existed must load with
        // the historical defaults, not fail to parse.
        let raw = r#"{"version":2,"tasks":[],"projects":[],"next_task_id":1,"next_project_id":1}"#;
        let file: StoreFile = serde_json::from_str(raw).expect("pre-settings file parses");
        assert_eq!(file.settings, Settings::default());
        assert_eq!(file.settings.focus_minutes, 25);
    }

    #[test]
    fn recurrence_advances_by_period() {
        let jan_31 = due_on(2024, 1, 31);
        assert_eq!(
            Recurrence::Daily.advance(jan_31),
            due_on(2024, 2, 1),
            "daily rolls into the next month"
        );
        assert_eq!(
            Recurrence::Weekly.advance(jan_31),
            due_on(2024, 2, 7),
            "weekly adds seven days"
        );
        assert_eq!(
            Recurrence::Monthly.advance(jan_31),
            due_on(2024, 2, 29),
            "monthly clamps Jan 31 to Feb 29 in a leap year"
        );
        assert_eq!(
            Recurrence::Monthly.advance(due_on(2023, 1, 31)),
            due_on(2023, 2, 28),
            "monthly clamps Jan 31 to Feb 28 in a common year"
        );
        assert_eq!(
            Recurrence::Monthly.advance(due_on(2024, 12, 15)),
            due_on(2025, 1, 15),
            "monthly rolls December into January"
        );
    }

    #[test]
    fn cycle_recurrence_walks_the_full_ring() {
        let mut store = test_store(vec![make_task(1, None, None)]);
        for expected in [
            Some(Recurrence::Daily),
            Some(Recurrence::Weekly),
            Some(Recurrence::Monthly),
            None,
        ] {
            store.cycle_recurrence(1);
            assert_eq!(store.tasks[0].recurrence, expected);
        }
    }

    #[test]
    fn completing_recurring_task_spawns_next_occurrence() {
        let today = DueDate::today();
        let mut store = test_store(vec![make_task(1, Some(today), Some(Recurrence::Daily))]);

        store.toggle(1);

        assert_eq!(store.tasks.len(), 2, "the next occurrence was spawned");
        let finished = &store.tasks[0];
        assert!(finished.done && finished.completed_at.is_some());
        let next = &store.tasks[1];
        assert!(!next.done && next.completed_at.is_none());
        assert_eq!(next.recurrence, Some(Recurrence::Daily));
        assert_eq!(next.due, Some(DueDate(today.0 + 1)));
        assert_ne!(next.id, finished.id);
    }

    #[test]
    fn overdue_recurring_task_respawns_in_the_future() {
        let today = today();
        let overdue = DueDate(today - 10);
        let mut store = test_store(vec![make_task(1, Some(overdue), Some(Recurrence::Weekly))]);

        store.toggle(1);

        let next = &store.tasks[1];
        let due = next.due.expect("spawned occurrence has a due date");
        assert!(due.0 > today, "next occurrence must not be overdue");
        assert!(due.0 <= today + 7, "and must be the soonest future slot");
    }

    #[test]
    fn non_recurring_and_uncompleting_spawn_nothing() {
        let mut store = test_store(vec![
            make_task(1, Some(DueDate::today()), None),
            make_task(2, Some(DueDate::today()), Some(Recurrence::Weekly)),
        ]);

        store.toggle(1);
        assert_eq!(store.tasks.len(), 2, "one-off completion spawns nothing");

        store.toggle(2);
        assert_eq!(store.tasks.len(), 3, "recurring completion spawns one");

        store.toggle(2);
        assert_eq!(
            store.tasks.len(),
            3,
            "un-completing does not spawn or remove occurrences"
        );
        assert!(store.tasks[0].done, "the one-off task stayed completed");
        assert!(!store.tasks[1].done, "the recurring task is open again");
    }

    #[test]
    fn rename_task_trims_and_rejects_empty() {
        let mut store = test_store(vec![make_task(1, None, None)]);
        assert!(store.rename_task(1, "  Renamed  "));
        assert_eq!(store.tasks[0].title, "Renamed");
        assert!(!store.rename_task(1, "Renamed"), "unchanged title is a no-op");
        assert!(!store.rename_task(1, "   "), "blank reverts");
        assert_eq!(store.tasks[0].title, "Renamed");
        assert!(!store.rename_task(99, "Ghost"), "unknown id is a no-op");
    }

    #[test]
    fn rename_project_trims_and_rejects_empty() {
        let mut store = test_store(Vec::new());
        let id = store.add_project("Alpha");
        assert!(store.rename_project(id, "  Beta "));
        assert_eq!(store.projects[0].name, "Beta");
        assert!(!store.rename_project(id, "Beta"), "unchanged name is a no-op");
        assert!(!store.rename_project(id, "  "), "blank reverts");
        assert_eq!(store.projects[0].name, "Beta");
    }

    #[test]
    fn pre_setup_settings_offer_onboarding_for_this_major() {
        // A store file written before the setup flag existed (or by a
        // 2.0.0 build whose only marker was the old bool) reads as
        // "never set up", so the flow is offered once on this major —
        // with the existing choices preselected — and the historical
        // English UI is the language fallback.
        let settings: Settings = serde_json::from_str("{}").expect("empty settings object");
        assert_eq!(settings.onboarded_major, 0);
        assert!(settings.onboarded_major < app_major_version());
        assert_eq!(settings.language, Language::English);
        assert_eq!(Settings::default().onboarded_major, 0);
        // Finishing the flow stamps the current major; from then on the
        // same major (including point releases) skips it.
        let done: Settings =
            serde_json::from_str(r#"{"onboarded_major": 2}"#).expect("stamped settings object");
        assert_eq!(done.onboarded_major, app_major_version());
    }
}

/// Today's label in the chosen calendar, e.g. `Thursday, 10 Dey 1405`.
pub fn date_label_fmt(format: DateFormat) -> String {
    date_label_fmt_lang(format, Language::English)
}

/// [`date_label_fmt`] in the interface language.
pub fn date_label_fmt_lang(format: DateFormat, lang: Language) -> String {
    match format {
        DateFormat::Gregorian => date_label_lang(lang),
        DateFormat::Jalali => {
            let strings = crate::strings::Strings::for_lang(lang);
            let days = today();
            let date = crate::jalali::from_epoch_days(days);
            format!(
                "{}, {} {} {}",
                strings.jalali_weekday_full[fa_weekday_index(days)],
                date.day,
                strings.jalali_months[(date.month - 1) as usize],
                date.year,
            )
        }
    }
}
