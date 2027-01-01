//! Persistence for tasks. All queries are parameterized.

use std::rc::Rc;

use rusqlite::{Connection, Row, params, params_from_iter, types::Value};

use super::tag_repository::replace_task_tags;
use crate::{
    database::Database,
    error::{AppError, Result},
    models::{CategoryRef, Priority, SortKey, Status, Task, TaskFilter, TaskInput, TaskView},
};

pub(super) const SELECT_TASK: &str = "SELECT t.id, t.title, t.description, t.category_id, c.name, c.color, \
    t.priority, t.status, t.start_date, t.due_date, t.completed_at, t.created_at, t.updated_at, \
    (SELECT GROUP_CONCAT(g.name, char(31)) FROM task_tags tt JOIN tags g ON g.id = tt.tag_id \
     WHERE tt.task_id = t.id) \
    FROM tasks t LEFT JOIN categories c ON c.id = t.category_id";

pub struct TaskRepository {
    db: Rc<Database>,
}

impl TaskRepository {
    pub fn new(db: Rc<Database>) -> Self {
        Self { db }
    }

    /// Inserts a task and its tags in one transaction.
    pub fn create(&self, input: &TaskInput, completed_at: Option<&str>, now: &str) -> Result<i64> {
        self.db.transaction(|conn| {
            conn.execute(
                "INSERT INTO tasks (title, description, category_id, priority, status, start_date, \
                 due_date, completed_at, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
                params![
                    input.title.trim(),
                    input.description,
                    input.category_id,
                    input.priority.as_str(),
                    input.status.as_str(),
                    input.start_date,
                    input.due_date,
                    completed_at,
                    now,
                ],
            )?;
            let id = conn.last_insert_rowid();
            replace_task_tags(conn, id, &input.tags)?;
            Ok(id)
        })
    }

    pub fn update(
        &self,
        id: i64,
        input: &TaskInput,
        completed_at: Option<&str>,
        now: &str,
    ) -> Result<()> {
        self.db.transaction(|conn| {
            let changed = conn.execute(
                "UPDATE tasks SET title = ?1, description = ?2, category_id = ?3, priority = ?4, \
                 status = ?5, start_date = ?6, due_date = ?7, completed_at = ?8, updated_at = ?9 WHERE id = ?10",
                params![
                    input.title.trim(),
                    input.description,
                    input.category_id,
                    input.priority.as_str(),
                    input.status.as_str(),
                    input.start_date,
                    input.due_date,
                    completed_at,
                    now,
                    id,
                ],
            )?;
            if changed == 0 {
                return Err(AppError::NotFound("Task"));
            }
            replace_task_tags(conn, id, &input.tags)
        })
    }

    pub fn set_status(
        &self,
        id: i64,
        status: Status,
        completed_at: Option<&str>,
        now: &str,
    ) -> Result<()> {
        let changed = self.db.conn().execute(
            "UPDATE tasks SET status = ?1, completed_at = ?2, updated_at = ?3 WHERE id = ?4",
            params![status.as_str(), completed_at, now, id],
        )?;
        if changed == 0 {
            Err(AppError::NotFound("Task"))
        } else {
            Ok(())
        }
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        let changed = self
            .db
            .conn()
            .execute("DELETE FROM tasks WHERE id = ?1", [id])?;
        if changed == 0 {
            Err(AppError::NotFound("Task"))
        } else {
            Ok(())
        }
    }

    pub fn get(&self, id: i64) -> Result<Option<Task>> {
        let conn = self.db.conn();
        let mut statement = conn.prepare(&format!("{SELECT_TASK} WHERE t.id = ?1"))?;
        let mut rows = statement.query_map([id], map_task)?;
        Ok(rows.next().transpose()?)
    }

    /// Returns the tasks matching `filter`; `today` is an ISO date used by the smart views.
    pub fn list(&self, filter: &TaskFilter, today: &str) -> Result<Vec<Task>> {
        let mut conditions: Vec<String> = Vec::new();
        let mut values: Vec<Value> = Vec::new();

        match filter.view {
            TaskView::All => {}
            TaskView::Today => {
                conditions.push("t.due_date = ?".into());
                values.push(today.to_owned().into());
            }
            TaskView::Upcoming => {
                conditions.push("t.due_date > ? AND t.status IN ('Todo', 'InProgress')".into());
                values.push(today.to_owned().into());
            }
            TaskView::InProgress => conditions.push("t.status = 'InProgress'".into()),
            TaskView::Completed => conditions.push("t.status = 'Completed'".into()),
            TaskView::Overdue => {
                conditions.push("t.due_date < ? AND t.status IN ('Todo', 'InProgress')".into());
                values.push(today.to_owned().into());
            }
        }
        let search = filter.search.trim();
        if !search.is_empty() {
            let pattern = format!("%{}%", escape_like(search));
            conditions.push(
                "(t.title LIKE ? ESCAPE '\\' OR t.description LIKE ? ESCAPE '\\' OR EXISTS \
                 (SELECT 1 FROM task_tags tt JOIN tags g ON g.id = tt.tag_id \
                  WHERE tt.task_id = t.id AND g.name LIKE ? ESCAPE '\\'))"
                    .into(),
            );
            values.extend(std::iter::repeat_n(Value::from(pattern), 3));
        }
        if let Some(priority) = filter.priority {
            conditions.push("t.priority = ?".into());
            values.push(priority.as_str().to_owned().into());
        }
        if let Some(category_id) = filter.category_id {
            conditions.push("t.category_id = ?".into());
            values.push(category_id.into());
        }
        if let Some(from) = &filter.due_from {
            conditions.push("t.due_date >= ?".into());
            values.push(from.clone().into());
        }
        if let Some(to) = &filter.due_to {
            conditions.push("t.due_date <= ?".into());
            values.push(to.clone().into());
        }

        let mut sql = String::from(SELECT_TASK);
        if !conditions.is_empty() {
            sql.push_str(" WHERE ");
            sql.push_str(&conditions.join(" AND "));
        }
        sql.push_str(&order_clause(filter.sort, filter.descending));
        query_tasks(&self.db.conn(), &sql, values)
    }

    /// Tasks whose due date is `date` (ISO), regardless of status.
    pub fn due_on(&self, date: &str) -> Result<Vec<Task>> {
        let filter = TaskFilter {
            due_from: Some(date.to_owned()),
            due_to: Some(date.to_owned()),
            sort: SortKey::Priority,
            ..TaskFilter::default()
        };
        self.list(&filter, date)
    }

    pub fn recent(&self, limit: usize) -> Result<Vec<Task>> {
        query_tasks(
            &self.db.conn(),
            &format!("{SELECT_TASK} ORDER BY t.created_at DESC, t.id DESC LIMIT ?1"),
            vec![Value::from(limit as i64)],
        )
    }
}

fn escape_like(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

fn order_clause(sort: SortKey, descending: bool) -> String {
    // Each key has a natural direction; `descending` reverses it. Missing due dates sort last.
    let (expression, natural_descending) = match sort {
        SortKey::DueDate => ("t.due_date", false),
        SortKey::Priority => (
            "CASE t.priority WHEN 'Urgent' THEN 4 WHEN 'High' THEN 3 WHEN 'Medium' THEN 2 ELSE 1 END",
            true,
        ),
        SortKey::Created => ("t.created_at", true),
        SortKey::Title => ("t.title COLLATE NOCASE", false),
    };
    let direction = if natural_descending != descending {
        "DESC"
    } else {
        "ASC"
    };
    let nulls_last = if sort == SortKey::DueDate {
        "t.due_date IS NULL, "
    } else {
        ""
    };
    format!(" ORDER BY {nulls_last}{expression} {direction}, t.id {direction}")
}

fn map_task(row: &Row<'_>) -> rusqlite::Result<Task> {
    let category = match (
        row.get::<_, Option<i64>>(3)?,
        row.get::<_, Option<String>>(4)?,
        row.get::<_, Option<String>>(5)?,
    ) {
        (Some(id), Some(name), Some(color)) => Some(CategoryRef { id, name, color }),
        _ => None,
    };
    let priority: String = row.get(6)?;
    let status: String = row.get(7)?;
    let mut tags: Vec<String> = row
        .get::<_, Option<String>>(13)?
        .map(|joined| joined.split('\u{1f}').map(str::to_owned).collect())
        .unwrap_or_default();
    tags.sort_by_key(|tag| tag.to_lowercase());
    let invalid = |column: usize, value: &str| {
        rusqlite::Error::FromSqlConversionFailure(
            column,
            rusqlite::types::Type::Text,
            format!("unexpected value {value:?}").into(),
        )
    };
    Ok(Task {
        id: row.get(0)?,
        title: row.get(1)?,
        description: row.get(2)?,
        category,
        priority: Priority::parse(&priority).ok_or_else(|| invalid(6, &priority))?,
        status: Status::parse(&status).ok_or_else(|| invalid(7, &status))?,
        start_date: row.get(8)?,
        due_date: row.get(9)?,
        completed_at: row.get(10)?,
        created_at: row.get(11)?,
        updated_at: row.get(12)?,
        tags,
    })
}

/// Runs a task `SELECT` (built from [`SELECT_TASK`]) with positional parameters.
pub(super) fn query_tasks(conn: &Connection, sql: &str, values: Vec<Value>) -> Result<Vec<Task>> {
    let mut statement = conn.prepare(sql)?;
    let tasks = statement
        .query_map(params_from_iter(values), map_task)?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(tasks)
}
