mod common;

use common::*;
use task_management::{
    models::{Priority, Status},
    services::Period,
};

/// today = 2025-03-31 (Monday).
fn populated() -> task_management::services::Services {
    let s = services();
    let work = s.categories.create(&category("Work")).unwrap();
    let mut a = input_with(
        "overdue",
        Priority::Urgent,
        Status::Todo,
        Some("2025-03-29"),
    );
    a.category_id = Some(work.id);
    let b = input_with(
        "today",
        Priority::High,
        Status::InProgress,
        Some("2025-03-31"),
    );
    let c = input_with("soon", Priority::Low, Status::Todo, Some("2025-04-03"));
    let d = input_with("later", Priority::Low, Status::Todo, Some("2025-05-01"));
    let e = input_with(
        "done",
        Priority::Medium,
        Status::Completed,
        Some("2025-03-25"),
    );
    let f = input_with(
        "dropped",
        Priority::Low,
        Status::Cancelled,
        Some("2025-03-01"),
    );
    for task in [a, b, c, d, e, f] {
        s.tasks.create(&task).unwrap();
    }
    s
}

#[test]
fn counts_cover_every_dashboard_number() {
    let s = populated();
    let stats = s.stats.dashboard().unwrap();
    let counts = stats.counts;
    assert_eq!(counts.total, 6);
    assert_eq!(counts.todo, 3);
    assert_eq!(counts.in_progress, 1);
    assert_eq!(counts.completed, 1);
    assert_eq!(counts.cancelled, 1);
    assert_eq!(counts.overdue, 1);
    assert_eq!(counts.due_today, 1);
    assert_eq!(
        counts.upcoming, 1,
        "only open tasks due within the next 7 days"
    );
    assert_eq!(
        stats.completion_percent, 20,
        "1 completed of 5 non-cancelled"
    );
    assert_eq!(stats.recent.len(), 5);
    assert_eq!(
        stats
            .upcoming
            .iter()
            .map(|t| t.title.as_str())
            .collect::<Vec<_>>(),
        vec!["today", "soon"]
    );
}

#[test]
fn an_empty_database_has_zero_statistics_without_dividing_by_zero() {
    let s = services();
    let stats = s.stats.dashboard().unwrap();
    assert_eq!(stats.counts.total, 0);
    assert_eq!(stats.completion_percent, 0);
    assert!(
        stats
            .week
            .iter()
            .all(|point| point.completed == 0 && point.created == 0)
    );
    assert_eq!(stats.week.len(), 7);
}

#[test]
fn series_bucket_completions_by_day_week_and_month() {
    let s = services();
    let make = |status, due: Option<&str>| {
        s.tasks
            .create(&input_with("t", Priority::Low, status, due))
            .unwrap()
    };
    let done = make(Status::Completed, None); // completed today (clock is fixed at 2025-03-31)
    let _ = make(Status::Todo, None);
    // Backdate completion times directly: the service always stamps "now".
    let db = &s.db;
    db.conn()
        .execute(
            "UPDATE tasks SET completed_at = '2025-03-29 10:00:00' WHERE id = ?1",
            [done.id],
        )
        .unwrap();
    for stamp in ["2025-03-18 10:00:00", "2025-02-10 10:00:00"] {
        let extra = make(Status::Completed, None);
        db.conn()
            .execute(
                "UPDATE tasks SET completed_at = ?1 WHERE id = ?2",
                rusqlite::params![stamp, extra.id],
            )
            .unwrap();
    }

    let days = s.stats.series(Period::Day).unwrap();
    assert_eq!(days.len(), 7);
    assert_eq!(days.last().unwrap().label, "Mon 31");
    assert_eq!(days[days.len() - 3].label, "Sat 29");
    assert_eq!(days[days.len() - 3].completed, 1);
    assert_eq!(
        days.iter().map(|d| d.completed).sum::<i64>(),
        1,
        "18 March and 10 Feb are outside 7 days"
    );
    assert_eq!(
        days.last().unwrap().created,
        4,
        "all four were created today"
    );

    let weeks = s.stats.series(Period::Week).unwrap();
    assert_eq!(weeks.len(), 8);
    assert_eq!(
        weeks.last().unwrap().label,
        "31.03",
        "weeks start on Monday"
    );
    assert_eq!(
        weeks[weeks.len() - 2].completed,
        1,
        "week of 24–30 March holds the 29th"
    );
    assert_eq!(
        weeks[weeks.len() - 3].completed,
        1,
        "week of 17–23 March holds the 18th"
    );

    let months = s.stats.series(Period::Month).unwrap();
    assert_eq!(months.len(), 6);
    assert_eq!(months.last().unwrap().label, "Mar");
    assert_eq!(months.last().unwrap().completed, 2, "29th and 18th");
    assert_eq!(months[months.len() - 2].label, "Feb");
    assert_eq!(months[months.len() - 2].completed, 1);
}

#[test]
fn distributions_by_priority_and_category() {
    let s = populated();
    let by_priority = s.stats.priority_distribution().unwrap();
    assert_eq!(
        by_priority.len(),
        4,
        "every priority appears, even with zero tasks"
    );
    let count = |p: Priority| {
        by_priority
            .iter()
            .find(|(priority, _)| *priority == p)
            .unwrap()
            .1
    };
    assert_eq!(
        (
            count(Priority::Low),
            count(Priority::Medium),
            count(Priority::High),
            count(Priority::Urgent)
        ),
        (3, 1, 1, 1)
    );

    let by_category = s.stats.category_distribution().unwrap();
    assert_eq!(by_category[0].label, "No category");
    assert_eq!(by_category[0].count, 5);
    assert_eq!(by_category[1].label, "Work");
    assert_eq!(by_category[1].count, 1);
}

#[test]
fn due_counts_feed_calendar_indicators() {
    let s = populated();
    let counts = s
        .stats
        .due_counts(today().first_of_month(), today().add_days(40))
        .unwrap();
    assert_eq!(counts.get(&today()), Some(&1));
    assert_eq!(counts.get(&today().add_days(3)), Some(&1));
    assert_eq!(counts.get(&today().add_days(1)), None);
}
