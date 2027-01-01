mod common;

use common::*;
use task_management::{
    error::AppError,
    models::{CategoryInput, TaskFilter},
};

#[test]
fn category_crud_with_counts() {
    let s = services();
    let work = s
        .categories
        .create(&CategoryInput {
            name: "Work".into(),
            description: "Office".into(),
            color: "#ff8800".into(),
        })
        .unwrap();
    assert_eq!(
        (work.name.as_str(), work.color.as_str()),
        ("Work", "#ff8800")
    );

    let renamed = s
        .categories
        .update(
            work.id,
            &CategoryInput {
                name: "Job".into(),
                description: String::new(),
                color: "#112233".into(),
            },
        )
        .unwrap();
    assert_eq!(renamed.name, "Job");
    assert_eq!(renamed.description, "");

    let mut task = input("t");
    task.category_id = Some(work.id);
    s.tasks.create(&task).unwrap();
    s.tasks.create(&task).unwrap();
    let counts = s.categories.list_with_counts().unwrap();
    assert_eq!(counts.len(), 1);
    assert_eq!(counts[0].task_count, 2);

    s.categories.delete(work.id).unwrap();
    assert!(matches!(
        s.categories.get(work.id),
        Err(AppError::NotFound(_))
    ));
    assert!(matches!(
        s.categories.delete(work.id),
        Err(AppError::NotFound(_))
    ));
}

#[test]
fn deleting_a_category_keeps_its_tasks_uncategorized() {
    let s = services();
    let cat = s.categories.create(&category("Temp")).unwrap();
    let mut task = input("keep me");
    task.category_id = Some(cat.id);
    let created = s.tasks.create(&task).unwrap();
    s.categories.delete(cat.id).unwrap();
    let reloaded = s.tasks.get(created.id).unwrap();
    assert!(reloaded.category.is_none());
    assert_eq!(s.tasks.list(&TaskFilter::default()).unwrap().len(), 1);
}

#[test]
fn names_are_unique_ignoring_case_and_must_be_valid() {
    let s = services();
    s.categories.create(&category("Work")).unwrap();
    assert!(matches!(
        s.categories.create(&category("work")),
        Err(AppError::Conflict(_))
    ));
    let other = s.categories.create(&category("Home")).unwrap();
    assert!(matches!(
        s.categories.update(other.id, &category("WORK")),
        Err(AppError::Conflict(_))
    ));

    let Err(AppError::Validation(errors)) = s.categories.create(&category("  ")) else {
        panic!()
    };
    assert!(errors.get("name").is_some());
    let Err(AppError::Validation(errors)) = s.categories.create(&CategoryInput {
        name: "X".into(),
        color: "red".into(),
        ..CategoryInput::default()
    }) else {
        panic!()
    };
    assert!(errors.get("color").is_some());
}

#[test]
fn tag_crud_and_links() {
    let s = services();
    let urgent = s.tags.create("urgent").unwrap();
    assert!(
        matches!(s.tags.create("URGENT"), Err(AppError::Conflict(_))),
        "unique ignoring case"
    );
    assert!(matches!(s.tags.create(" "), Err(AppError::Validation(_))));

    let mut task = input("tagged");
    task.tags = vec!["urgent".into(), "home".into()];
    let created = s.tasks.create(&task).unwrap();
    let tags = s.tags.list_with_counts().unwrap();
    assert_eq!(tags.len(), 2, "the existing tag is reused, not duplicated");
    assert_eq!(
        tags.iter()
            .find(|t| t.tag.id == urgent.id)
            .unwrap()
            .task_count,
        1
    );

    let renamed = s.tags.rename(urgent.id, "asap").unwrap();
    assert_eq!(renamed.name, "asap");
    assert_eq!(s.tasks.get(created.id).unwrap().tags, vec!["asap", "home"]);

    s.tags.delete(urgent.id).unwrap();
    assert_eq!(
        s.tasks.get(created.id).unwrap().tags,
        vec!["home"],
        "links go, the task stays"
    );
    assert!(matches!(
        s.tags.delete(urgent.id),
        Err(AppError::NotFound(_))
    ));
}
