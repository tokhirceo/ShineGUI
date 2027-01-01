//! The create/edit category dialog.

use std::{cell::Cell, rc::Rc};

use shine::prelude::*;

use super::ui::{
    boxed, column_of, dialog_frame, error_text, flat_button, hex, muted, primary_button, row_of,
    vgap,
};
use crate::{
    app::{NoticeKind, Shared},
    error::AppError,
    models::{Category, CategoryInput},
    utils::{animation::animate, validation::ValidationErrors},
};

const PALETTE: [&str; 8] = [
    "#3B82F6", "#10B981", "#F59E0B", "#EF4444", "#8B5CF6", "#EC4899", "#14B8A6", "#6B7280",
];
const FIELD_WIDTH: f32 = 400.0;

struct CategoryForm {
    editing: Option<i64>,
    name: TextController,
    description: TextController,
    color: State<String>,
    errors: State<ValidationErrors>,
    fade: State<f32>,
    saving: Cell<bool>,
}

/// Opens the dialog to create (`None`) or edit a category.
pub fn open(app: &Shared, editing: Option<Category>) {
    let input = editing
        .as_ref()
        .map(CategoryInput::from)
        .unwrap_or_default();
    let form = Rc::new(CategoryForm {
        editing: editing.as_ref().map(|category| category.id),
        name: TextController::new(input.name),
        description: TextController::new(input.description),
        color: State::new(input.color),
        errors: State::new(ValidationErrors::new()),
        fade: State::new(0.0),
        saving: Cell::new(false),
    });
    let title = if editing.is_some() {
        "Edit category"
    } else {
        "New category"
    };
    let (content_app, content_form) = (app.clone(), form.clone());
    app.overlay().show_dialog_with(
        |spec| spec.dismiss_on_barrier_tap(true),
        move |dialog: &DialogHandle<()>| {
            let (app, form) = (content_app.clone(), content_form.clone());
            let (save_dialog, cancel_dialog) = (dialog.clone(), dialog.clone());
            let (save_app, save_form, cancel_form, body_form) =
                (app.clone(), form.clone(), form.clone(), form.clone());
            dialog_frame(title)
                .min_width(440.0)
                .max_width(480.0)
                .opacity(form.fade.get())
                .content_builder(move || body(&body_form))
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
    let fade = form.fade.clone();
    if !animate(8, 16, move |progress| fade.set(progress)) {
        form.fade.set(1.0);
    }
}

fn close_animated(form: &Rc<CategoryForm>, dialog: &DialogHandle<()>) {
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

fn submit(app: &Shared, form: &Rc<CategoryForm>, dialog: &DialogHandle<()>) {
    if form.saving.replace(true) {
        return;
    }
    let input = CategoryInput {
        name: form.name.value(),
        description: form.description.value(),
        color: form.color.get(),
    };
    let result = match form.editing {
        Some(id) => app.services.categories.update(id, &input),
        None => app.services.categories.create(&input),
    };
    match result {
        Ok(category) => {
            app.refresh();
            app.notify(
                NoticeKind::Success,
                format!("Category \"{}\" saved", category.name),
            );
            close_animated(form, dialog);
        }
        Err(AppError::Validation(errors)) => {
            form.errors.set(errors);
            form.saving.set(false);
        }
        Err(AppError::Conflict(message)) => {
            let mut errors = ValidationErrors::new();
            errors.add("name", message);
            form.errors.set(errors);
            form.saving.set(false);
        }
        Err(other) => {
            form.saving.set(false);
            app.notify(NoticeKind::Error, other.to_string());
        }
    }
}

fn body(form: &Rc<CategoryForm>) -> Column {
    let errors = form.errors.get();
    let selected = form.color.get();
    let swatches: Vec<Child> = PALETTE
        .iter()
        .map(|color| {
            let state = form.color.clone();
            let value = (*color).to_owned();
            let label = if value.eq_ignore_ascii_case(&selected) {
                "✓"
            } else {
                ""
            };
            boxed(
                Button::new(label)
                    .width(36.0)
                    .height(32.0)
                    .border_radius(16.0)
                    .background(hex(color))
                    .on_click(move || state.set(value.clone())),
            )
        })
        .collect();
    let labeled = |label: &str, input: Child, error: Option<&str>| {
        let mut items = vec![boxed(muted(label.to_owned())), boxed(vgap(4.0)), input];
        if let Some(message) = error {
            items.push(boxed(error_text(message.to_owned())));
        }
        boxed(Column::new().children(items))
    };
    column_of(
        12.0,
        vec![
            labeled(
                "Name *",
                boxed(
                    TextField::new(form.name.clone())
                        .placeholder("Category name")
                        .width(FIELD_WIDTH),
                ),
                errors.get("name"),
            ),
            labeled(
                "Description",
                boxed(
                    TextField::new(form.description.clone())
                        .placeholder("Optional")
                        .width(FIELD_WIDTH),
                ),
                errors.get("description"),
            ),
            labeled("Color", boxed(row_of(8.0, swatches)), errors.get("color")),
        ],
    )
}
