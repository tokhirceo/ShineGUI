//! Aggregate queries behind the dashboard, calendar and analytics pages.

use std::rc::Rc;

use rusqlite::params;

use super::task_repository::{SELECT_TASK, query_tasks};
use crate::{
    database::Database,
    error::Result,
    models::{Priority, Task},
};

/// Task counts by state, as of a given day.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Counts {
    pub total: i64,
    pub todo: i64,
    pub in_progress: i64,
    pub completed: i64,
    pub cancelled: i64,
    pub overdue: i64,
    pub due_today: i64,
    pub upcoming: i64,
}

/// A label with a number of tasks.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Bucket {
    pub label: String,
    pub color: Option<String>,
    pub count: i64,
}

pub struct StatisticsRepository {
    db: Rc<Database>,
}

impl StatisticsRepository {
    pub fn new(db: Rc<Database>) -> Self {
        Self { db }
    }

    /// `upcoming_to` is the last ISO date that counts as "upcoming" (inclusive).
    pub fn counts(&self, today: &str, upcoming_to: &str) -> Result<Counts> {
        let conn = self.db.conn();
        let counts = conn.query_row(
            "SELECT COUNT(*), \
             COALESCE(SUM(status = 'Todo'), 0), COALESCE(SUM(status = 'InProgress'), 0), \
             COALESCE(SUM(status = 'Completed'), 0), COALESCE(SUM(status = 'Cancelled'), 0), \
             COALESCE(SUM(due_date < ?1 AND status IN ('Todo', 'InProgress')), 0), \
             COALESCE(SUM(due_date = ?1), 0), \
             COALESCE(SUM(due_date > ?1 AND due_date <= ?2 AND status IN ('Todo', 'InProgress')), 0) \
             FROM tasks",
            params![today, upcoming_to],
            |row| {
                Ok(Counts {
                    total: row.get(0)?,
                    todo: row.get(1)?,
                    in_progress: row.get(2)?,
                    completed: row.get(3)?,
                    cancelled: row.get(4)?,
                    overdue: row.get(5)?,
                    due_today: row.get(6)?,
                    upcoming: row.get(7)?,
                })
            },
        )?;
        Ok(counts)
    }

    /// Open tasks due soonest within `[from, to]`.
    pub fn upcoming_deadlines(&self, from: &str, to: &str, limit: usize) -> Result<Vec<Task>> {
        query_tasks(
            &self.db.conn(),
            &format!(
                "{SELECT_TASK} WHERE t.due_date >= ?1 AND t.due_date <= ?2 \
                 AND t.status IN ('Todo', 'InProgress') ORDER BY t.due_date, t.id LIMIT {limit}"
            ),
            vec![from.to_owned().into(), to.to_owned().into()],
        )
    }

    /// Number of tasks completed per day within `[from, to]` (days without any are omitted).
    pub fn completed_per_day(&self, from: &str, to: &str) -> Result<Vec<(String, i64)>> {
        self.per_day("completed_at", "status = 'Completed'", from, to)
    }

    /// Number of tasks created per day within `[from, to]`.
    pub fn created_per_day(&self, from: &str, to: &str) -> Result<Vec<(String, i64)>> {
        self.per_day("created_at", "1 = 1", from, to)
    }

    /// Number of tasks due per day within `[from, to]` (calendar deadline indicators).
    pub fn due_per_day(&self, from: &str, to: &str) -> Result<Vec<(String, i64)>> {
        self.per_day("due_date", "1 = 1", from, to)
    }

    fn per_day(
        &self,
        column: &str,
        condition: &str,
        from: &str,
        to: &str,
    ) -> Result<Vec<(String, i64)>> {
        // `column` and `condition` are internal constants, never user input.
        let sql = format!(
            "SELECT substr({column}, 1, 10) AS day, COUNT(*) FROM tasks \
             WHERE {condition} AND {column} IS NOT NULL AND substr({column}, 1, 10) BETWEEN ?1 AND ?2 \
             GROUP BY day ORDER BY day"
        );
        let conn = self.db.conn();
        let mut statement = conn.prepare(&sql)?;
        let rows = statement.query_map(params![from, to], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn priority_distribution(&self) -> Result<Vec<(Priority, i64)>> {
        let conn = self.db.conn();
        let mut statement =
            conn.prepare("SELECT priority, COUNT(*) FROM tasks GROUP BY priority")?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })?;
        let found: Vec<(String, i64)> = rows.collect::<std::result::Result<_, _>>()?;
        Ok(Priority::ALL
            .into_iter()
            .map(|priority| {
                let count = found
                    .iter()
                    .find(|(name, _)| name == priority.as_str())
                    .map_or(0, |(_, count)| *count);
                (priority, count)
            })
            .collect())
    }

    /// Tasks per category, including a bucket for tasks without one.
    pub fn category_distribution(&self) -> Result<Vec<Bucket>> {
        let conn = self.db.conn();
        let mut statement = conn.prepare(
            "SELECT COALESCE(c.name, 'No category'), c.color, COUNT(t.id) \
             FROM tasks t LEFT JOIN categories c ON c.id = t.category_id \
             GROUP BY c.id ORDER BY COUNT(t.id) DESC, c.name COLLATE NOCASE",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(Bucket {
                label: row.get(0)?,
                color: row.get(1)?,
                count: row.get(2)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }
}
