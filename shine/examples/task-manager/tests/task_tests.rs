mod common;

use common::*;
use task_management::{
    error::AppError,
    models::{Priority, SortKey, Status, TaskFilter, TaskInput, TaskView},
};

fn titles(tasks: &[task_management::models::Task]) -> Vec<&str> {
    tasks.iter().map(|task| task.title.as_str()).collect()
}

#[test]
fn creates_reads_updates_and_deletes_a_task_with_tags() {
    let s = services();
    let category = s.categories.create(&category("Work")).unwrap();
    let mut new = input("  Write report  ");
    new.description = "Q1 numbers".into();
    new.category_id = Some(category.id);
    new.priority = Priority::High;
    new.start_date = Some("2025-03-30".into());
    new.due_date = Some("2025-04-02".into());
    new.tags = vec!["finance".into(), "Q1".into()];
    let task = s.tasks.create(&new).unwrap();

    assert_eq!(task.title, "Write report", "title is trimmed");
    assert_eq!(task.priority, Priority::High);
    assert_eq!(task.status, Status::Todo);
    assert_eq!(
        task.category.as_ref().map(|c| c.name.as_str()),
        Some("Work")
    );
    assert_eq!(task.tags, vec!["finance", "Q1"]);
    assert_eq!(task.created_at, "2025-03-31 09:00:00");
    assert_eq!(task.completed_at, None);

    let mut edit = TaskInput::from(&task);
    edit.title = "Write the report".into();
    edit.tags = vec!["finance".into()];
    edit.category_id = None;
    let updated = s.tasks.update(task.id, &edit).unwrap();
    assert_eq!(updated.title, "Write the report");
    assert_eq!(updated.tags, vec!["finance"]);
    assert!(updated.category.is_none());

    s.tasks.delete(task.id).unwrap();
    assert!(matches!(s.tasks.get(task.id), Err(AppError::NotFound(_))));
    assert!(matches!(
        s.tasks.delete(task.id),
        Err(AppError::NotFound(_))
    ));
    assert!(matches!(
        s.tasks.update(task.id, &input("x")),
        Err(AppError::NotFound(_))
    ));
}

#[test]
fn status_changes_manage_the_completion_timestamp() {
    let s = services();
    let task = s.tasks.create(&input("a")).unwrap();
    assert_eq!(task.completed_at, None);
    let done = s.tasks.set_status(task.id, Status::Completed).unwrap();
    assert_eq!(done.completed_at.as_deref(), Some("2025-03-31 09:00:00"));
    let progress = s.tasks.set_status(task.id, Status::InProgress).unwrap();
    assert_eq!(progress.completed_at, None, "reopening clears completed_at");
    let cancelled = s.tasks.set_status(task.id, Status::Cancelled).unwrap();
    assert_eq!(cancelled.completed_at, None);

    let created_done = s
        .tasks
        .create(&input_with("b", Priority::Low, Status::Completed, None))
        .unwrap();
    assert!(created_done.completed_at.is_some(), "created as completed");
}

#[test]
fn priority_and_status_round_trip_and_reject_unknown_values() {
    for priority in Priority::ALL {
        assert_eq!(Priority::parse(priority.as_str()), Some(priority));
    }
    for status in Status::ALL {
        assert_eq!(Status::parse(status.as_str()), Some(status));
    }
    assert_eq!(Priority::parse("Critical"), None);
    assert_eq!(Priority::parse("low"), None);
    assert_eq!(Status::parse("Done"), None);
}

#[test]
fn rejects_invalid_titles_and_dates_with_field_messages() {
    let s = services();
    let Err(AppError::Validation(errors)) = s.tasks.create(&input("   ")) else {
        panic!("expected validation")
    };
    assert!(errors.get("title").is_some());
    let long = "x".repeat(121);
    assert!(matches!(
        s.tasks.create(&input(&long)),
        Err(AppError::Validation(_))
    ));

    let mut bad_date = input("ok");
    bad_date.due_date = Some("2025-02-30".into());
    let Err(AppError::Validation(errors)) = s.tasks.create(&bad_date) else {
        panic!()
    };
    assert!(errors.get("due_date").is_some());

    let mut reversed = input("ok");
    reversed.start_date = Some("2025-04-10".into());
    reversed.due_date = Some("2025-04-01".into());
    let Err(AppError::Validation(errors)) = s.tasks.create(&reversed) else {
        panic!()
    };
    assert!(errors.get("due_date").unwrap().contains("before"));
    assert_eq!(
        s.tasks.list(&TaskFilter::default()).unwrap().len(),
        0,
        "nothing was stored"
    );
}

#[test]
fn a_failed_create_rolls_back_the_task_and_its_tags() {
    let s = services();
    let mut bad = input("orphan");
    bad.category_id = Some(9999); // no such category: the foreign key rejects the insert
    bad.tags = vec!["ghost".into()];
    assert!(s.tasks.create(&bad).is_err());
    assert!(s.tasks.list(&TaskFilter::default()).unwrap().is_empty());
    assert!(
        s.tags.list_with_counts().unwrap().is_empty(),
        "no tag was left behind"
    );
}

fn sample(s: &task_management::services::Services) {
    // today = 2025-03-31
    let work = s.categories.create(&category("Work")).unwrap();
    let home = s.categories.create(&category("Home")).unwrap();
    let mut a = input_with(
        "Overdue report",
        Priority::Urgent,
        Status::Todo,
        Some("2025-03-29"),
    );
    a.category_id = Some(work.id);
    let mut b = input_with(
        "Today standup",
        Priority::Medium,
        Status::InProgress,
        Some("2025-03-31"),
    );
    b.category_id = Some(work.id);
    b.tags = vec!["meeting".into()];
    let mut c = input_with(
        "Next week plan",
        Priority::Low,
        Status::Todo,
        Some("2025-04-04"),
    );
    c.category_id = Some(home.id);
    let d = input_with("Someday", Priority::High, Status::Todo, None);
    let e = input_with(
        "Finished",
        Priority::Low,
        Status::Completed,
        Some("2025-03-20"),
    );
    let f = input_with(
        "Dropped",
        Priority::High,
        Status::Cancelled,
        Some("2025-03-10"),
    );
    for task in [a, b, c, d, e, f] {
        s.tasks.create(&task).unwrap();
    }
}

fn view(s: &task_management::services::Services, view: TaskView) -> Vec<String> {
    s.tasks
        .list(&TaskFilter {
            view,
            ..TaskFilter::default()
        })
        .unwrap()
        .into_iter()
        .map(|task| task.title)
        .collect()
}

#[test]
fn smart_views_select_the_right_tasks() {
    let s = services();
    sample(&s);
    assert_eq!(view(&s, TaskView::All).len(), 6);
    assert_eq!(view(&s, TaskView::Today), vec!["Today standup"]);
    assert_eq!(view(&s, TaskView::Upcoming), vec!["Next week plan"]);
    assert_eq!(view(&s, TaskView::InProgress), vec!["Today standup"]);
    assert_eq!(view(&s, TaskView::Completed), vec!["Finished"]);
    assert_eq!(
        view(&s, TaskView::Overdue),
        vec!["Overdue report"],
        "completed and cancelled are never overdue"
    );
}

#[test]
fn search_priority_category_and_date_filters_combine() {
    let s = services();
    sample(&s);
    let list = |filter: TaskFilter| s.tasks.list(&filter).unwrap();

    assert_eq!(
        titles(&list(TaskFilter {
            search: "REPORT".into(),
            ..TaskFilter::default()
        })),
        vec!["Overdue report"]
    );
    assert_eq!(
        list(TaskFilter {
            search: "meeting".into(),
            ..TaskFilter::default()
        })
        .len(),
        1,
        "matches tags"
    );
    assert!(
        list(TaskFilter {
            search: "100%".into(),
            ..TaskFilter::default()
        })
        .is_empty(),
        "% is literal"
    );
    assert!(
        list(TaskFilter {
            search: "_".into(),
            ..TaskFilter::default()
        })
        .is_empty(),
        "_ is literal"
    );
    assert_eq!(
        list(TaskFilter {
            priority: Some(Priority::High),
            ..TaskFilter::default()
        })
        .len(),
        2
    );
    let work = s
        .categories
        .list()
        .unwrap()
        .into_iter()
        .find(|c| c.name == "Work")
        .unwrap();
    assert_eq!(
        list(TaskFilter {
            category_id: Some(work.id),
            ..TaskFilter::default()
        })
        .len(),
        2
    );
    let ranged = list(TaskFilter {
        due_from: Some("2025-03-29".into()),
        due_to: Some("2025-03-31".into()),
        ..TaskFilter::default()
    });
    assert_eq!(ranged.len(), 2);
    let combined = list(TaskFilter {
        view: TaskView::All,
        category_id: Some(work.id),
        priority: Some(Priority::Urgent),
        ..TaskFilter::default()
    });
    assert_eq!(titles(&combined), vec!["Overdue report"]);
}

#[test]
fn sorting_orders_by_the_chosen_key_and_direction() {
    let s = services();
    sample(&s);
    let sorted = |sort, descending| {
        s.tasks
            .list(&TaskFilter {
                sort,
                descending,
                ..TaskFilter::default()
            })
            .unwrap()
            .into_iter()
            .map(|task| task.title)
            .collect::<Vec<_>>()
    };
    let by_due = sorted(SortKey::DueDate, false);
    assert_eq!(by_due.first().map(String::as_str), Some("Dropped"));
    assert_eq!(
        by_due.last().map(String::as_str),
        Some("Someday"),
        "no due date sorts last"
    );
    assert_eq!(
        sorted(SortKey::DueDate, true).last().map(String::as_str),
        Some("Someday"),
        "still last when reversed"
    );
    assert_eq!(
        sorted(SortKey::Priority, false)[0],
        "Overdue report",
        "urgent first"
    );
    assert_eq!(sorted(SortKey::Title, false)[0], "Dropped");
    assert_eq!(sorted(SortKey::Title, true)[0], "Today standup");
}
