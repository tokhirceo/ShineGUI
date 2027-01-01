//! Category management.

use shine::{
    core::{BuildContext, Child, Widget},
    prelude::*,
};

use crate::{
    app::{NoticeKind, Shared},
    components::{
        category_modal, confirmation_modal,
        ui::{
            boxed, card, column_of, danger_button, empty_state, error_state, fill, flat_button,
            flex, hex, muted, page_scroll, pill, primary_button, row_of, subheading,
        },
    },
    models::CategoryWithCount,
};

pub struct CategoriesPage {
    app: Shared,
}

impl CategoriesPage {
    pub fn new(app: Shared) -> Self {
        Self { app }
    }
}

impl Widget for CategoriesPage {
    fn build(&self, context: &mut BuildContext) -> Vec<Child> {
        context.theme().with(|| self.children())
    }

    fn children(&self) -> Vec<Child> {
        let _ = (self.app.version.get(), self.app.prefs.get());
        let categories = self
            .app
            .services
            .categories
            .list_with_counts()
            .map_err(|error| error.to_string());
        let app = self.app.clone();
        vec![Box::new(page_scroll(
            self.app.scrolls.categories.clone(),
            move || content(&app, &categories),
        ))]
    }
}

fn content(app: &Shared, categories: &Result<Vec<CategoryWithCount>, String>) -> Column {
    let new_app = app.clone();
    let mut items: Vec<Child> = vec![boxed(row_of(
        12.0,
        vec![
            boxed(subheading("Categories")),
            fill(),
            boxed(primary_button("+ New category", move || {
                category_modal::open(&new_app, None)
            })),
        ],
    ))];
    match categories {
        Err(message) => items.push(boxed(error_state(message))),
        Ok(list) if list.is_empty() => {
            items.push(boxed(empty_state(
                "No categories",
                "Categories group your tasks. Create the first one.",
            )));
        }
        Ok(list) => {
            for entry in list {
                items.push(boxed(category_row(app, entry)));
            }
        }
    }
    column_of(12.0, items)
}

fn category_row(app: &Shared, entry: &CategoryWithCount) -> Container {
    let category = &entry.category;
    let (edit_app, delete_app) = (app.clone(), app.clone());
    let (edit_category, delete_category, count) =
        (category.clone(), category.clone(), entry.task_count);
    let mut text_items: Vec<Child> = vec![boxed(
        Text::new(category.name.clone())
            .font_size(16.0)
            .weight(TextWeight::Bold),
    )];
    if !category.description.is_empty() {
        text_items.push(boxed(muted(category.description.clone())));
    }
    card().child(row_of(
        14.0,
        vec![
            boxed(Container::new().width(20.0).height(20.0).background(hex(&category.color)).border_radius(10.0)),
            flex(column_of(4.0, text_items)),
            boxed(pill(
                format!("{} task{}", entry.task_count, if entry.task_count == 1 { "" } else { "s" }),
                hex(&category.color),
            )),
            boxed(flat_button("Edit", move || category_modal::open(&edit_app, Some(edit_category.clone())))),
            boxed(danger_button("Delete", move || {
                let app = delete_app.clone();
                let (id, name) = (delete_category.id, delete_category.name.clone());
                let message = if count > 0 {
                    format!("\"{name}\" will be deleted. Its {count} task(s) are kept but will have no category.")
                } else {
                    format!("\"{name}\" will be deleted.")
                };
                confirmation_modal::confirm(&delete_app, "Delete category?", message, "Delete", move || {
                    if app.report(app.services.categories.delete(id)).is_some() {
                        app.refresh();
                        app.notify(NoticeKind::Success, "Category deleted");
                    }
                });
            })),
        ],
    ))
}
