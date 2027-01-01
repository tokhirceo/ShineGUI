//! A task as a card with status, priority, category, due date and actions.

use shine::prelude::*;

use super::{
    confirmation_modal, task_modal,
    ui::{
        boxed, card, column_of, danger_button, fill, flat_button, flex, hex, muted, pill,
        priority_color, row_of, status_color,
    },
};
use crate::{
    app::{NoticeKind, Shared},
    models::{Status, Task},
};

/// A full task card. Set `compact` to hide the description and tags (calendar lists).
pub fn task_card(app: &Shared, task: &Task, compact: bool) -> Container {
    let today = app.today().to_iso();
    let colors = Theme::current().colors();
    let overdue = task.is_overdue(&today);

    let mut meta: Vec<Child> = vec![
        boxed(pill(task.status.label(), status_color(task.status))),
        boxed(pill(task.priority.as_str(), priority_color(task.priority))),
    ];
    if let Some(category) = &task.category {
        meta.push(boxed(pill(category.name.clone(), hex(&category.color))));
    }
    if let Some(due) = &task.due_date {
        let label = if overdue {
            format!("Due {} (overdue)", app.fmt_date(due))
        } else {
            format!("Due {}", app.fmt_date(due))
        };
        let color = if overdue {
            colors.error
        } else {
            colors.muted_text
        };
        meta.push(boxed(
            Padding::new(EdgeInsets::only(2.0, 0.0, 0.0, 0.0))
                .child(Text::new(label).font_size(12.0).color(color)),
        ));
    }

    let mut body = vec![
        boxed(
            Text::new(task.title.clone())
                .font_size(16.0)
                .weight(TextWeight::Bold),
        ),
        boxed(row_of(8.0, meta)),
    ];
    if !compact {
        if !task.description.is_empty() {
            body.push(boxed(muted(task.description.clone())));
        }
        if !task.tags.is_empty() {
            let tags: Vec<String> = task.tags.iter().map(|tag| format!("#{tag}")).collect();
            body.push(boxed(muted(tags.join("  "))));
        }
    }

    let completed = task.status == Status::Completed;
    let (toggle_app, edit_app, delete_app) = (app.clone(), app.clone(), app.clone());
    let (toggle_id, edit_task, delete_task) = (task.id, task.clone(), task.clone());
    let toggle_label = if completed { "Reopen" } else { "Done" };

    card().child(row_of(
        12.0,
        vec![
            flex(column_of(6.0, body)),
            fill(),
            boxed(flat_button(toggle_label, move || {
                let next = if completed {
                    Status::Todo
                } else {
                    Status::Completed
                };
                if toggle_app
                    .report(toggle_app.services.tasks.set_status(toggle_id, next))
                    .is_some()
                {
                    toggle_app.refresh();
                    toggle_app.notify(
                        NoticeKind::Success,
                        if completed {
                            "Task reopened"
                        } else {
                            "Task completed"
                        },
                    );
                }
            })),
            boxed(flat_button("Edit", move || {
                task_modal::open(&edit_app, Some(edit_task.clone()), None)
            })),
            boxed(danger_button("Delete", move || {
                let app = delete_app.clone();
                let (id, title) = (delete_task.id, delete_task.title.clone());
                confirmation_modal::confirm(
                    &delete_app,
                    "Delete task?",
                    format!("\"{title}\" will be permanently deleted. This cannot be undone."),
                    "Delete",
                    move || {
                        if app.report(app.services.tasks.delete(id)).is_some() {
                            app.refresh();
                            app.notify(NoticeKind::Success, "Task deleted");
                        }
                    },
                );
            })),
        ],
    ))
}
