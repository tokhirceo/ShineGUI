//! Task rules: validation, completion timestamps and listing.

use std::rc::Rc;

use super::Clock;
use crate::{
    database::Database,
    error::{AppError, Result},
    models::{Status, Task, TaskFilter, TaskInput},
    repositories::TaskRepository,
    utils::validation::validate_task_input,
};

pub struct TaskService {
    repository: TaskRepository,
    clock: Clock,
}

impl TaskService {
    pub fn new(db: Rc<Database>, clock: Clock) -> Self {
        Self {
            repository: TaskRepository::new(db),
            clock,
        }
    }

    pub fn create(&self, input: &TaskInput) -> Result<Task> {
        validate_task_input(input)?;
        let now = self.clock.now();
        let completed_at = (input.status == Status::Completed).then_some(now.as_str());
        let id = self.repository.create(input, completed_at, &now)?;
        self.get(id)
    }

    /// Updates a task. `completed_at` is set when the task becomes completed, kept while it
    /// stays completed, and cleared when it is reopened or cancelled.
    pub fn update(&self, id: i64, input: &TaskInput) -> Result<Task> {
        validate_task_input(input)?;
        let existing = self.get(id)?;
        let now = self.clock.now();
        let completed_at = completed_at_for(input.status, existing.completed_at.as_deref(), &now);
        self.repository
            .update(id, input, completed_at.as_deref(), &now)?;
        self.get(id)
    }

    pub fn set_status(&self, id: i64, status: Status) -> Result<Task> {
        let existing = self.get(id)?;
        let now = self.clock.now();
        let completed_at = completed_at_for(status, existing.completed_at.as_deref(), &now);
        self.repository
            .set_status(id, status, completed_at.as_deref(), &now)?;
        self.get(id)
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        self.repository.delete(id)
    }

    pub fn get(&self, id: i64) -> Result<Task> {
        self.repository.get(id)?.ok_or(AppError::NotFound("Task"))
    }

    pub fn list(&self, filter: &TaskFilter) -> Result<Vec<Task>> {
        self.repository.list(filter, &self.clock.today().to_iso())
    }

    /// Tasks due on `date` (ISO).
    pub fn due_on(&self, date: &str) -> Result<Vec<Task>> {
        self.repository.due_on(date)
    }
}

fn completed_at_for(status: Status, existing: Option<&str>, now: &str) -> Option<String> {
    match status {
        Status::Completed => Some(existing.unwrap_or(now).to_owned()),
        _ => None,
    }
}
