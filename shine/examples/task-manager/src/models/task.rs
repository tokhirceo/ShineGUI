//! Task domain types.

use std::fmt;

/// How important a task is.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Priority {
    Low,
    Medium,
    High,
    Urgent,
}

impl Priority {
    pub const ALL: [Priority; 4] = [Self::Low, Self::Medium, Self::High, Self::Urgent];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
            Self::Urgent => "Urgent",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|priority| priority.as_str() == text)
    }
}

impl fmt::Display for Priority {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Where a task is in its life.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Status {
    Todo,
    InProgress,
    Completed,
    Cancelled,
}

impl Status {
    pub const ALL: [Status; 4] = [
        Self::Todo,
        Self::InProgress,
        Self::Completed,
        Self::Cancelled,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Todo => "Todo",
            Self::InProgress => "InProgress",
            Self::Completed => "Completed",
            Self::Cancelled => "Cancelled",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Todo => "To do",
            Self::InProgress => "In progress",
            Self::Completed => "Completed",
            Self::Cancelled => "Cancelled",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|status| status.as_str() == text)
    }

    /// Open tasks are the ones that can be overdue.
    pub fn is_open(self) -> bool {
        matches!(self, Self::Todo | Self::InProgress)
    }
}

impl fmt::Display for Status {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.label())
    }
}

/// The category a task belongs to, as shown with the task.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CategoryRef {
    pub id: i64,
    pub name: String,
    pub color: String,
}

/// A stored task.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Task {
    pub id: i64,
    pub title: String,
    pub description: String,
    pub category: Option<CategoryRef>,
    pub priority: Priority,
    pub status: Status,
    pub start_date: Option<String>,
    pub due_date: Option<String>,
    pub completed_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub tags: Vec<String>,
}

impl Task {
    /// Whether the task is open and past its due date as of `today` (ISO).
    pub fn is_overdue(&self, today: &str) -> bool {
        self.status.is_open() && self.due_date.as_deref().is_some_and(|due| due < today)
    }
}

/// The editable part of a task (what the create/edit form submits).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TaskInput {
    pub title: String,
    pub description: String,
    pub category_id: Option<i64>,
    pub priority: Priority,
    pub status: Status,
    pub start_date: Option<String>,
    pub due_date: Option<String>,
    pub tags: Vec<String>,
}

impl Default for TaskInput {
    fn default() -> Self {
        Self {
            title: String::new(),
            description: String::new(),
            category_id: None,
            priority: Priority::Medium,
            status: Status::Todo,
            start_date: None,
            due_date: None,
            tags: Vec::new(),
        }
    }
}

impl From<&Task> for TaskInput {
    fn from(task: &Task) -> Self {
        Self {
            title: task.title.clone(),
            description: task.description.clone(),
            category_id: task.category.as_ref().map(|category| category.id),
            priority: task.priority,
            status: task.status,
            start_date: task.start_date.clone(),
            due_date: task.due_date.clone(),
            tags: task.tags.clone(),
        }
    }
}

/// The smart lists on the Tasks page.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TaskView {
    #[default]
    All,
    Today,
    Upcoming,
    InProgress,
    Completed,
    Overdue,
}

impl TaskView {
    pub const ALL: [TaskView; 6] = [
        Self::All,
        Self::Today,
        Self::Upcoming,
        Self::InProgress,
        Self::Completed,
        Self::Overdue,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All Tasks",
            Self::Today => "Today",
            Self::Upcoming => "Upcoming",
            Self::InProgress => "In Progress",
            Self::Completed => "Completed",
            Self::Overdue => "Overdue",
        }
    }
}

/// Which column the list is ordered by.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SortKey {
    #[default]
    DueDate,
    Priority,
    Created,
    Title,
}

impl SortKey {
    pub const ALL: [SortKey; 4] = [Self::DueDate, Self::Priority, Self::Created, Self::Title];

    pub fn label(self) -> &'static str {
        match self {
            Self::DueDate => "Due date",
            Self::Priority => "Priority",
            Self::Created => "Created",
            Self::Title => "Title",
        }
    }
}

/// Everything the task list can be narrowed and ordered by.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct TaskFilter {
    pub view: TaskView,
    pub search: String,
    pub priority: Option<Priority>,
    pub category_id: Option<i64>,
    /// Inclusive lower bound for the due date (ISO).
    pub due_from: Option<String>,
    /// Inclusive upper bound for the due date (ISO).
    pub due_to: Option<String>,
    pub sort: SortKey,
    pub descending: bool,
}
