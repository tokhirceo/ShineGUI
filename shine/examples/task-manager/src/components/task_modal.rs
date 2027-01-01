//! The create/edit task dialog.

use std::{cell::Cell, rc::Rc};

use shine::prelude::*;

use super::ui::{
    boxed, chip, colored_chip, column_of, dialog_frame, error_text, flat_button, hex, muted,
    primary_button, priority_color, row_of, status_color, vgap,
};
use crate::{
    app::{NoticeKind, Shared},
    error::AppError,
    models::{Category, Priority, Status, Task, TaskInput},
    utils::{
        animation::animate,
        validation::{ValidationErrors, parse_tags},
    },
};

const FIELD_WIDTH: f32 = 440.0;

struct TaskForm {
    editing: Option<i64>,
    title: TextController,
    description: TextController,
    start: TextController,
    due: TextController,
    tags: TextController,
    category: State<Option<i64>>,
    priority: State<Priority>,
    status: State<Status>,
    errors: State<ValidationErrors>,
    fade: State<f32>,
    saving: Cell<bool>,
}

impl TaskForm {
    fn new(editing: Option<&Task>, preset_due: Option<String>) -> Rc<Self> {
        let input = editing.map(TaskInput::from).unwrap_or_default();
        Rc::new(Self {
            editing: editing.map(|task| task.id),
            title: TextController::new(input.title),
            description: TextController::new(input.description),
            start: TextController::new(input.start_date.unwrap_or_default()),
            due: TextController::new(input.due_date.or(preset_due).unwrap_or_default()),
            tags: TextController::new(input.tags.join(", ")),
            category: State::new(input.category_id),
            priority: State::new(input.priority),
            status: State::new(input.status),
            errors: State::new(ValidationErrors::new()),
            fade: State::new(1.0),
            saving: Cell::new(false),
        })
    }

    fn read(&self) -> TaskInput {
        let optional = |text: String| {
            let text = text.trim().to_owned();
            (!text.is_empty()).then_some(text)
        };
        TaskInput {
            title: self.title.value(),
            description: self.description.value(),
            category_id: self.category.get(),
            priority: self.priority.get(),
            status: self.status.get(),
            start_date: optional(self.start.value()),
            due_date: optional(self.due.value()),
            tags: parse_tags(&self.tags.value()),
        }
    }
}

/// Opens the dialog to create a task (`editing = None`) or edit one. `preset_due` pre-fills
/// the due date of a new task (used by the calendar).
pub fn open(app: &Shared, editing: Option<Task>, preset_due: Option<String>) {
    let categories = app
        .report(app.services.categories.list())
        .unwrap_or_default();
    let form = TaskForm::new(editing.as_ref(), preset_due);
    let title = if editing.is_some() {
        "Edit task"
    } else {
        "New task"
    };
    let content_app = app.clone();
    let content_form = form.clone();
    app.overlay().show_dialog_with(
        |spec| spec.dismiss_on_barrier_tap(true),
        move |dialog: &DialogHandle<()>| {
            let (app, form, categories) = (
                content_app.clone(),
                content_form.clone(),
                categories.clone(),
            );
            let (save_dialog, cancel_dialog) = (dialog.clone(), dialog.clone());
            let (save_app, save_form, cancel_form) = (app.clone(), form.clone(), form.clone());
            let body_form = form.clone();
            dialog_frame(title)
                .opacity(form.fade.get())
                .content_builder(move || form_body(&body_form, &categories))
                .action_builder(move || {
                    let (dialog, form) = (cancel_dialog.clone(), cancel_form.clone());
                    flat_button("Cancel", move || close_animated(&form, &dialog))
                })
                .action_builder(move || {
                    let (app, form, dialog) =
                        (save_app.clone(), save_form.clone(), save_dialog.clone());
                    primary_button("Save", move || submit(&app, &form, &dialog))
                })
        },
    );
    fade_in(&form);
}

fn fade_in(form: &Rc<TaskForm>) {
    form.fade.set(0.0);
    let fade = form.fade.clone();
    if !animate(8, 16, move |progress| fade.set(progress)) {
        form.fade.set(1.0);
    }
}

fn close_animated(form: &Rc<TaskForm>, dialog: &DialogHandle<()>) {
    let (fade, closing) = (form.fade.clone(), dialog.clone());
    let started = animate(6, 16, move |progress| {
        fade.set(1.0 - progress);
        if progress >= 1.0 {
            closing.close();
        }
    });
    if !started {
        dialog.close();
    }
}

fn submit(app: &Shared, form: &Rc<TaskForm>, dialog: &DialogHandle<()>) {
    if form.saving.replace(true) {
        return; // a save is already in progress: ignore repeated clicks
    }
    let input = form.read();
    let result = match form.editing {
        Some(id) => app.services.tasks.update(id, &input),
        None => app.services.tasks.create(&input),
    };
    match result {
        Ok(task) => {
            app.refresh();
            let verb = if form.editing.is_some() {
                "updated"
            } else {
                "created"
            };
            app.notify(
                NoticeKind::Success,
                format!("Task \"{}\" {verb}", task.title),
            );
            close_animated(form, dialog); // `saving` stays set: the dialog is closing
        }
        Err(AppError::Validation(errors)) => {
            form.errors.set(errors);
            form.saving.set(false);
        }
        Err(other) => {
            form.saving.set(false);
            app.notify(NoticeKind::Error, other.to_string());
        }
    }
}

fn field(label: &str, input: impl Widget + 'static, error: Option<&str>) -> Column {
    let mut items = vec![
        boxed(muted(label.to_owned())),
        boxed(vgap(4.0)),
        boxed(input),
    ];
    if let Some(message) = error {
        items.push(boxed(error_text(message.to_owned())));
    }
    Column::new().children(items)
}

fn form_body(form: &Rc<TaskForm>, categories: &[Category]) -> Column {
    let errors = form.errors.get();
    let error = |name: &str| errors.get(name).map(str::to_owned);
    let text_field = |controller: &TextController, hint: &str| {
        TextField::new(controller.clone())
            .placeholder(hint.to_owned())
            .width(FIELD_WIDTH)
    };

    let mut category_chips: Vec<Child> = vec![boxed({
        let selected = form.category.clone();
        chip("None", selected.get().is_none(), move || selected.set(None))
    })];
    for category in categories {
        let (selected, id) = (form.category.clone(), category.id);
        category_chips.push(boxed(colored_chip(
            category.name.clone(),
            selected.get() == Some(id),
            hex(&category.color),
            move || selected.set(Some(id)),
        )));
    }
    let mut category_rows: Vec<Child> = Vec::new();
    let mut current: Vec<Child> = Vec::new();
    for item in category_chips {
        current.push(item);
        if current.len() == 3 {
            category_rows.push(boxed(row_of(6.0, std::mem::take(&mut current))));
        }
    }
    if !current.is_empty() {
        category_rows.push(boxed(row_of(6.0, current)));
    }

    let priority_chips = Priority::ALL.into_iter().map(|priority| {
        let selected = form.priority.clone();
        boxed(colored_chip(
            priority.as_str(),
            selected.get() == priority,
            priority_color(priority),
            move || selected.set(priority),
        ))
    });
    let status_chips = Status::ALL.into_iter().map(|status| {
        let selected = form.status.clone();
        boxed(colored_chip(
            status.label(),
            selected.get() == status,
            status_color(status),
            move || selected.set(status),
        ))
    });

    column_of(
        12.0,
        vec![
            boxed(field(
                "Title *",
                text_field(&form.title, "What needs to be done?"),
                error("title").as_deref(),
            )),
            boxed(field(
                "Description",
                text_field(&form.description, "Details (optional)"),
                error("description").as_deref(),
            )),
            boxed(field("Category", column_of(6.0, category_rows), None)),
            boxed(field(
                "Priority",
                row_of(6.0, priority_chips.collect()),
                None,
            )),
            boxed(field("Status", row_of(6.0, status_chips.collect()), None)),
            boxed(row_of(
                16.0,
                vec![
                    boxed(field(
                        "Start date (YYYY-MM-DD)",
                        TextField::new(form.start.clone())
                            .placeholder("2025-01-31")
                            .width(208.0),
                        error("start_date").as_deref(),
                    )),
                    boxed(field(
                        "Due date (YYYY-MM-DD)",
                        TextField::new(form.due.clone())
                            .placeholder("2025-02-28")
                            .width(208.0),
                        error("due_date").as_deref(),
                    )),
                ],
            )),
            boxed(field(
                "Tags (comma separated)",
                text_field(&form.tags, "work, urgent"),
                error("tags").as_deref(),
            )),
        ],
    )
}
