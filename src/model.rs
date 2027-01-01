//! Task model, views and on-disk persistence.
//!
//! The store is intentionally small: a flat list of tasks plus a list of
//! projects, serialised as JSON in the platform config directory. Every
//! mutation is written straight back to disk so the app can be closed at any
//! moment without losing state.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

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

    /// Short label for the status-bar toggle, in the language the dates
    /// themselves will be shown in.
    pub fn label(self) -> &'static str {
        match self {
            DateFormat::Jalali => "خورشیدی",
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
        let delta = self.0 - today();
        match delta {
            i64::MIN..=-2 => format!("Overdue {}d", -delta),
            -1 => "Yesterday".to_string(),
            0 => "Today".to_string(),
            1 => "Tomorrow".to_string(),
            2..=6 => WEEKDAYS_SHORT[weekday(self.0) as usize].to_string(),
            _ => {
                let (_year, month, day) = civil_from_days(self.0);
                format!("{} {}", day, MONTHS_SHORT[(month - 1) as usize])
            }
        }
    }

    /// The badge label in the chosen calendar: relative labels stay relative
    /// («امروز»، «فردا»، «۲ روز پیش») and absolute dates switch calendars.
    pub fn label_fmt(self, format: DateFormat) -> String {
        match format {
            DateFormat::Gregorian => self.label(),
            DateFormat::Jalali => self.label_jalali(),
        }
    }

    fn label_jalali(self) -> String {
        let delta = self.0 - today();
        match delta {
            i64::MIN..=-2 => format!(
                "{} روز پیش",
                crate::jalali::persian_digits(&(-delta).to_string())
            ),
            -1 => "دیروز".to_string(),
            0 => "امروز".to_string(),
            1 => "فردا".to_string(),
            2..=6 => {
                crate::jalali::WEEKDAY_NAMES_FA[fa_weekday_index(self.0)].to_string()
            }
            _ => {
                let date = crate::jalali::from_epoch_days(self.0);
                format!(
                    "{} {}",
                    crate::jalali::persian_digits(&date.day.to_string()),
                    crate::jalali::MONTH_NAMES_FA[(date.month - 1) as usize]
                )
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
}

/// In-memory task list with JSON persistence.
pub struct Store {
    tasks: Vec<Task>,
    projects: Vec<Project>,
    next_task_id: TaskId,
    next_project_id: ProjectId,
    date_format: DateFormat,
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
                path,
            },
            None => {
                let mut store = Store {
                    tasks: Vec::new(),
                    projects: Vec::new(),
                    next_task_id: 1,
                    next_project_id: 1,
                    date_format: DateFormat::default(),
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
            created_at: now(),
            completed_at: None,
        });
        id
    }

    pub fn toggle(&mut self, id: TaskId) {
        if let Some(task) = self.tasks.iter_mut().find(|task| task.id == id) {
            task.done = !task.done;
            task.completed_at = if task.done { Some(now()) } else { None };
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

    /// Removes a project and moves its tasks back to the inbox.
    pub fn remove_project(&mut self, id: ProjectId) {
        self.projects.retain(|project| project.id != id);
        for task in self.tasks.iter_mut() {
            if task.project == Some(id) {
                task.project = None;
            }
        }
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

/// Index into `jalali::WEEKDAY_NAMES_FA`, whose week starts on Saturday:
/// Saturday → 0, Sunday → 1, …, Friday → 6.
fn fa_weekday_index(days: i64) -> usize {
    ((weekday(days) + 1) % 7) as usize
}

const WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

const WEEKDAYS_SHORT: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

const MONTHS_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

const MONTHS: [&str; 12] = [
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
];

/// A human readable label for today, e.g. `Tuesday, 30 December`.
pub fn date_label() -> String {
    let days = today();
    let (_year, month, day) = civil_from_days(days);
    format!(
        "{}, {} {}",
        WEEKDAYS[weekday(days) as usize],
        day,
        MONTHS[(month - 1) as usize]
    )
}

/// Today's label in the chosen calendar, e.g. «سه‌شنبه، ۱۰ دی ۱۴۰۵».
pub fn date_label_fmt(format: DateFormat) -> String {
    match format {
        DateFormat::Gregorian => date_label(),
        DateFormat::Jalali => {
            let days = today();
            let date = crate::jalali::from_epoch_days(days);
            format!(
                "{}، {} {} {}",
                crate::jalali::WEEKDAY_NAMES_FA[fa_weekday_index(days)],
                crate::jalali::persian_digits(&date.day.to_string()),
                crate::jalali::MONTH_NAMES_FA[(date.month - 1) as usize],
                crate::jalali::persian_digits(&date.year.to_string()),
            )
        }
    }
}
