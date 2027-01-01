//! The task list: smart views, search, filters and sorting.

use shine::{
    core::{BuildContext, Child, Widget},
    prelude::*,
};

use crate::{
    app::Shared,
    components::{
        task_card::task_card,
        task_modal,
        ui::{
            boxed, card, chip, colored_chip, column_of, empty_state, error_state, flat_button, hex,
            muted, page_scroll, primary_button, priority_color, row_of, text, vgap,
        },
    },
    models::{Category, Priority, SortKey, Task, TaskFilter, TaskView},
    utils::date::Date,
};

pub struct TasksPage {
    app: Shared,
}

impl TasksPage {
    pub fn new(app: Shared) -> Self {
        Self { app }
    }
}

impl Widget for TasksPage {
    fn build(&self, context: &mut BuildContext) -> Vec<Child> {
        context.theme().with(|| self.children())
    }

    fn children(&self) -> Vec<Child> {
        let app = &self.app;
        let ui = &app.tasks_ui;
        let _ = (app.version.get(), app.prefs.get());
        let filter = ui.filter.get();
        let (search, from, to) = (ui.search.value(), ui.from.value(), ui.to.value());

        let mut effective = filter.clone();
        effective.search = search;
        effective.due_from = Date::parse(from.trim()).map(Date::to_iso);
        effective.due_to = Date::parse(to.trim()).map(Date::to_iso);
        let tasks = app
            .services
            .tasks
            .list(&effective)
            .map_err(|error| error.to_string());
        let categories = app.services.categories.list().unwrap_or_default();

        let content_app = app.clone();
        vec![Box::new(page_scroll(
            app.scrolls.tasks.clone(),
            move || content(&content_app, &filter, &categories, &tasks),
        ))]
    }
}

fn content(
    app: &Shared,
    filter: &TaskFilter,
    categories: &[Category],
    tasks: &Result<Vec<Task>, String>,
) -> Column {
    let mut items: Vec<Child> = vec![boxed(filters_card(app, filter, categories))];
    match tasks {
        Err(message) => items.push(boxed(error_state(message))),
        Ok(tasks) if tasks.is_empty() => {
            let new_app = app.clone();
            items.push(boxed(column_of(
                10.0,
                vec![
                    boxed(empty_state(
                        "No tasks found",
                        "Nothing matches the current view and filters. Change them or add a task.",
                    )),
                    boxed(primary_button("+ New task", move || {
                        task_modal::open(&new_app, None, None)
                    })),
                ],
            )));
        }
        Ok(tasks) => {
            items.push(boxed(muted(format!(
                "{} task{}",
                tasks.len(),
                if tasks.len() == 1 { "" } else { "s" }
            ))));
            for task in tasks {
                items.push(boxed(task_card(app, task, false)));
            }
        }
    }
    column_of(12.0, items)
}

fn filters_card(app: &Shared, filter: &TaskFilter, categories: &[Category]) -> Container {
    let ui = &app.tasks_ui;

    let views: Vec<Child> = TaskView::ALL
        .into_iter()
        .map(|view| {
            let state = ui.filter.clone();
            boxed(chip(view.label(), filter.view == view, move || {
                state.update(|f| f.view = view)
            }))
        })
        .collect();

    let clear_app = app.clone();
    let search_row = row_of(
        10.0,
        vec![
            boxed(
                TextField::new(ui.search.clone())
                    .placeholder("Search title, description, tags")
                    .width(300.0),
            ),
            boxed(
                TextField::new(ui.from.clone())
                    .placeholder("Due from YYYY-MM-DD")
                    .width(190.0),
            ),
            boxed(
                TextField::new(ui.to.clone())
                    .placeholder("Due to YYYY-MM-DD")
                    .width(190.0),
            ),
            boxed(flat_button("Clear filters", move || {
                let ui = &clear_app.tasks_ui;
                ui.filter.set(TaskFilter::default());
                ui.search.set_value("");
                ui.from.set_value("");
                ui.to.set_value("");
            })),
        ],
    );

    let mut priorities: Vec<Child> = vec![boxed({
        let state = ui.filter.clone();
        chip("Any priority", filter.priority.is_none(), move || {
            state.update(|f| f.priority = None)
        })
    })];
    for priority in Priority::ALL {
        let state = ui.filter.clone();
        priorities.push(boxed(colored_chip(
            priority.as_str(),
            filter.priority == Some(priority),
            priority_color(priority),
            move || state.update(|f| f.priority = Some(priority)),
        )));
    }

    let mut category_chips: Vec<Child> = vec![boxed({
        let state = ui.filter.clone();
        chip("Any category", filter.category_id.is_none(), move || {
            state.update(|f| f.category_id = None)
        })
    })];
    for category in categories {
        let (state, id) = (ui.filter.clone(), category.id);
        category_chips.push(boxed(colored_chip(
            category.name.clone(),
            filter.category_id == Some(id),
            hex(&category.color),
            move || state.update(|f| f.category_id = Some(id)),
        )));
    }

    let mut sorting: Vec<Child> = vec![boxed(
        Padding::new(EdgeInsets::only(6.0, 0.0, 0.0, 0.0)).child(muted("Sort by")),
    )];
    for key in SortKey::ALL {
        let state = ui.filter.clone();
        sorting.push(boxed(chip(key.label(), filter.sort == key, move || {
            state.update(|f| f.sort = key)
        })));
    }
    let direction_state = ui.filter.clone();
    sorting.push(boxed(flat_button(
        if filter.descending {
            "Reversed order"
        } else {
            "Natural order"
        },
        move || direction_state.update(|f| f.descending = !f.descending),
    )));

    card().child(column_of(
        10.0,
        vec![
            boxed(row_of(6.0, views)),
            boxed(search_row),
            boxed(row_of(6.0, priorities)),
            boxed(row_of(6.0, category_chips)),
            boxed(row_of(6.0, sorting)),
            boxed(vgap(0.0)),
            boxed(
                text("Dates are matched against the due date (inclusive).")
                    .color(Theme::current().colors().muted_text)
                    .font_size(11.0),
            ),
        ],
    ))
}
