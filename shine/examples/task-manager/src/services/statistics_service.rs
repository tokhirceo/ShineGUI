//! Dashboard, calendar and analytics numbers, all computed from the database.

use std::{collections::HashMap, rc::Rc};

use super::Clock;
use crate::{
    database::Database,
    error::Result,
    models::{Priority, Task},
    repositories::{Bucket, Counts, StatisticsRepository, TaskRepository},
    utils::date::{Date, MONTH_NAMES, WEEKDAY_SHORT},
};

/// Everything the dashboard shows.
#[derive(Clone, Debug)]
pub struct DashboardStats {
    pub counts: Counts,
    /// Completed tasks as a share of tasks that were not cancelled, 0–100.
    pub completion_percent: u32,
    pub recent: Vec<Task>,
    pub upcoming: Vec<Task>,
    /// Completed per day for the last 7 days.
    pub week: Vec<SeriesPoint>,
}

/// The bucket size of an analytics series.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Period {
    #[default]
    Day,
    Week,
    Month,
}

impl Period {
    pub const ALL: [Period; 3] = [Self::Day, Self::Week, Self::Month];

    pub fn label(self) -> &'static str {
        match self {
            Self::Day => "Daily",
            Self::Week => "Weekly",
            Self::Month => "Monthly",
        }
    }
}

/// One bar of a series.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SeriesPoint {
    pub label: String,
    pub completed: i64,
    pub created: i64,
}

pub struct StatisticsService {
    statistics: StatisticsRepository,
    tasks: TaskRepository,
    clock: Clock,
}

pub fn completion_percent(counts: &Counts) -> u32 {
    let relevant = counts.total - counts.cancelled;
    if relevant <= 0 {
        return 0;
    }
    ((counts.completed * 100) as f64 / relevant as f64).round() as u32
}

impl StatisticsService {
    pub fn new(db: Rc<Database>, clock: Clock) -> Self {
        Self {
            statistics: StatisticsRepository::new(db.clone()),
            tasks: TaskRepository::new(db),
            clock,
        }
    }

    pub fn counts(&self) -> Result<Counts> {
        let today = self.clock.today();
        self.statistics
            .counts(&today.to_iso(), &today.add_days(7).to_iso())
    }

    pub fn dashboard(&self) -> Result<DashboardStats> {
        let today = self.clock.today();
        let counts = self.counts()?;
        Ok(DashboardStats {
            completion_percent: completion_percent(&counts),
            counts,
            recent: self.tasks.recent(5)?,
            upcoming: self.statistics.upcoming_deadlines(
                &today.to_iso(),
                &today.add_days(7).to_iso(),
                5,
            )?,
            week: self.series(Period::Day)?,
        })
    }

    /// Completed/created counts: 7 days, 8 weeks (Monday-based) or 6 months, ending today.
    pub fn series(&self, period: Period) -> Result<Vec<SeriesPoint>> {
        let today = self.clock.today();
        let ranges: Vec<(String, Date, Date)> = match period {
            Period::Day => (0..7)
                .rev()
                .map(|back| {
                    let day = today.add_days(-back);
                    (
                        format!("{} {}", WEEKDAY_SHORT[day.weekday() as usize], day.day),
                        day,
                        day,
                    )
                })
                .collect(),
            Period::Week => (0..8)
                .rev()
                .map(|back| {
                    let start = today.start_of_week().add_days(-7 * back);
                    (
                        format!("{:02}.{:02}", start.day, start.month),
                        start,
                        start.add_days(6),
                    )
                })
                .collect(),
            Period::Month => (0..6)
                .rev()
                .map(|back| {
                    let first = today.first_of_month().add_months(-(back as i32));
                    let last = first.add_months(1).add_days(-1);
                    (
                        MONTH_NAMES[first.month as usize - 1][..3].to_owned(),
                        first,
                        last,
                    )
                })
                .collect(),
        };
        let (from, to) = (ranges[0].1.to_iso(), ranges[ranges.len() - 1].2.to_iso());
        let completed = to_map(self.statistics.completed_per_day(&from, &to)?);
        let created = to_map(self.statistics.created_per_day(&from, &to)?);
        Ok(ranges
            .into_iter()
            .map(|(label, first, last)| SeriesPoint {
                label,
                completed: sum_days(&completed, first, last),
                created: sum_days(&created, first, last),
            })
            .collect())
    }

    pub fn priority_distribution(&self) -> Result<Vec<(Priority, i64)>> {
        self.statistics.priority_distribution()
    }

    pub fn category_distribution(&self) -> Result<Vec<Bucket>> {
        self.statistics.category_distribution()
    }

    /// Number of tasks due on each day of `[first, last]`, for calendar indicators.
    pub fn due_counts(&self, first: Date, last: Date) -> Result<HashMap<Date, i64>> {
        Ok(self
            .statistics
            .due_per_day(&first.to_iso(), &last.to_iso())?
            .into_iter()
            .filter_map(|(day, count)| Date::parse(&day).map(|date| (date, count)))
            .collect())
    }
}

fn to_map(rows: Vec<(String, i64)>) -> HashMap<Date, i64> {
    rows.into_iter()
        .filter_map(|(day, count)| Date::parse(&day).map(|date| (date, count)))
        .collect()
}

fn sum_days(counts: &HashMap<Date, i64>, first: Date, last: Date) -> i64 {
    (first.to_days()..=last.to_days())
        .filter_map(|day| counts.get(&Date::from_days(day)))
        .sum()
}
