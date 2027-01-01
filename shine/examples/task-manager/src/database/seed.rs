//! First-run sample data, so the app is not empty on first launch.

use std::rc::Rc;

use super::Database;
use crate::{
    error::Result,
    models::{CategoryInput, Priority, Status, TaskInput},
    repositories::{CategoryRepository, SettingsRepository, TaskRepository},
    utils::date::Date,
};

const SEEDED_KEY: &str = "seeded";

/// Inserts sample categories and tasks once (tracked in settings), relative to `today`.
pub fn seed_defaults(db: &Rc<Database>, today: Date, now: &str) -> Result<()> {
    let settings = SettingsRepository::new(db.clone());
    if settings.get(SEEDED_KEY)?.is_some() {
        return Ok(());
    }
    let categories = CategoryRepository::new(db.clone());
    let tasks = TaskRepository::new(db.clone());
    let mut ids = Vec::new();
    for (name, description, color) in [
        ("Work", "Projects and meetings", "#3B82F6"),
        ("Personal", "Home and errands", "#10B981"),
        ("Study", "Courses and reading", "#F59E0B"),
    ] {
        let input = CategoryInput {
            name: name.into(),
            description: description.into(),
            color: color.into(),
        };
        ids.push(categories.create(&input, now)?);
    }
    let day = |offset: i64| Some(today.add_days(offset).to_iso());
    let samples = [
        (
            "Plan the week",
            "List the main goals for this week.",
            ids[0],
            Priority::High,
            Status::InProgress,
            day(-1),
            day(0),
        ),
        (
            "Prepare the quarterly report",
            "Collect figures and write the summary.",
            ids[0],
            Priority::Urgent,
            Status::Todo,
            day(-5),
            day(-2),
        ),
        (
            "Buy groceries",
            "Milk, bread, vegetables.",
            ids[1],
            Priority::Low,
            Status::Todo,
            day(0),
            day(1),
        ),
        (
            "Read chapter 4",
            "Notes for the study group.",
            ids[2],
            Priority::Medium,
            Status::Todo,
            day(1),
            day(4),
        ),
        (
            "Book a dentist appointment",
            "",
            ids[1],
            Priority::Medium,
            Status::Completed,
            day(-6),
            day(-3),
        ),
    ];
    for (title, description, category, priority, status, start, due) in samples {
        let input = TaskInput {
            title: title.into(),
            description: description.into(),
            category_id: Some(category),
            priority,
            status,
            start_date: start,
            due_date: due,
            tags: Vec::new(),
        };
        let completed_at = (status == Status::Completed).then_some(now);
        tasks.create(&input, completed_at, now)?;
    }
    settings.set(SEEDED_KEY, "1")?;
    Ok(())
}
