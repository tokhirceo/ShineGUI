//! Calendar: month, week and day views with deadline indicators.

use std::collections::HashMap;

use shine::{
    core::{BuildContext, Child, Widget},
    prelude::*,
};

use crate::{
    app::{CalendarView, Shared},
    components::{
        task_card::task_card,
        task_modal,
        ui::{
            boxed, card, chip, column_of, empty_state, error_state, flat_button, flex, muted,
            page_scroll, pill, primary_button, priority_color, row_of, status_color, subheading,
            text,
        },
    },
    models::Task,
    utils::date::{Date, WEEKDAY_SHORT},
};

pub struct CalendarPage {
    app: Shared,
}

impl CalendarPage {
    pub fn new(app: Shared) -> Self {
        Self { app }
    }
}

/// Everything loaded for one render of the page.
struct CalendarData {
    view: CalendarView,
    anchor: Date,
    selected: Date,
    /// Tasks due per day, for the visible range.
    counts: HashMap<Date, i64>,
    /// Tasks of every visible day (week view only).
    week: Vec<(Date, Vec<Task>)>,
    selected_tasks: Result<Vec<Task>, String>,
}

impl Widget for CalendarPage {
    fn build(&self, context: &mut BuildContext) -> Vec<Child> {
        context.theme().with(|| self.children())
    }

    fn children(&self) -> Vec<Child> {
        let app = &self.app;
        let ui = &app.calendar_ui;
        let _ = (app.version.get(), app.prefs.get());
        let (view, anchor, selected) = (ui.view.get(), ui.anchor.get(), ui.selected.get());

        let (first, last) = visible_range(view, anchor);
        let counts = app
            .services
            .stats
            .due_counts(first, last)
            .unwrap_or_default();
        let week = if view == CalendarView::Week {
            (0..7)
                .map(|offset| {
                    let day = first.add_days(offset);
                    (
                        day,
                        app.services.tasks.due_on(&day.to_iso()).unwrap_or_default(),
                    )
                })
                .collect()
        } else {
            Vec::new()
        };
        let selected_tasks = app
            .services
            .tasks
            .due_on(&selected.to_iso())
            .map_err(|error| error.to_string());

        let data = CalendarData {
            view,
            anchor,
            selected,
            counts,
            week,
            selected_tasks,
        };
        let content_app = app.clone();
        vec![Box::new(page_scroll(
            app.scrolls.calendar.clone(),
            move || content(&content_app, &data),
        ))]
    }
}

/// The first and last date shown for `view` around `anchor`.
fn visible_range(view: CalendarView, anchor: Date) -> (Date, Date) {
    match view {
        CalendarView::Month => {
            let start = anchor.first_of_month().start_of_week();
            (start, start.add_days(41))
        }
        CalendarView::Week => {
            let start = anchor.start_of_week();
            (start, start.add_days(6))
        }
        CalendarView::Day => (anchor, anchor),
    }
}

fn content(app: &Shared, data: &CalendarData) -> Column {
    let mut items: Vec<Child> = vec![boxed(header(app, data))];
    match data.view {
        CalendarView::Month => {
            items.push(boxed(month_grid(app, data)));
            items.push(boxed(day_list(app, data, true)));
        }
        CalendarView::Week => {
            items.push(boxed(week_columns(app, data)));
            items.push(boxed(day_list(app, data, true)));
        }
        CalendarView::Day => items.push(boxed(day_list(app, data, false))),
    }
    column_of(14.0, items)
}

fn header(app: &Shared, data: &CalendarData) -> Row {
    let ui = &app.calendar_ui;
    let view = data.view;
    let shift = |direction: i32| {
        let (anchor, selected) = (ui.anchor.clone(), ui.selected.clone());
        move || {
            let current = anchor.get();
            let moved = match view {
                CalendarView::Month => current.add_months(direction),
                CalendarView::Week => current.add_days(7 * i64::from(direction)),
                CalendarView::Day => current.add_days(i64::from(direction)),
            };
            anchor.set(moved);
            if view == CalendarView::Day {
                selected.set(moved);
            }
        }
    };
    let title = match view {
        CalendarView::Month => data.anchor.month_title(),
        CalendarView::Week => {
            let start = data.anchor.start_of_week();
            format!(
                "{} – {}",
                app.fmt_date(&start.to_iso()),
                app.fmt_date(&start.add_days(6).to_iso())
            )
        }
        CalendarView::Day => format!(
            "{} {}",
            WEEKDAY_SHORT[data.anchor.weekday() as usize],
            app.fmt_date(&data.anchor.to_iso())
        ),
    };
    let today_app = app.clone();
    let mut tabs: Vec<Child> = Vec::new();
    for (label, tab) in [
        ("Month", CalendarView::Month),
        ("Week", CalendarView::Week),
        ("Day", CalendarView::Day),
    ] {
        let state = ui.view.clone();
        tabs.push(boxed(chip(label, view == tab, move || state.set(tab))));
    }
    let (new_app, selected) = (app.clone(), data.selected);
    row_of(
        8.0,
        vec![
            boxed(flat_button("<", shift(-1))),
            boxed(flat_button(">", shift(1))),
            boxed(Padding::new(EdgeInsets::only(6.0, 8.0, 0.0, 8.0)).child(subheading(title))),
            boxed(flat_button("Today", move || {
                let today = today_app.today();
                today_app.calendar_ui.anchor.set(today);
                today_app.calendar_ui.selected.set(today);
            })),
            flex(row_of(6.0, tabs)),
            boxed(primary_button(
                format!("+ Task on {}", new_app.fmt_date(&selected.to_iso())),
                move || {
                    task_modal::open(&new_app, None, Some(selected.to_iso()));
                },
            )),
        ],
    )
}

fn month_grid(app: &Shared, data: &CalendarData) -> Container {
    let ui = &app.calendar_ui;
    let colors = Theme::current().colors();
    let today = app.today();
    let start = data.anchor.first_of_month().start_of_week();

    let mut rows: Vec<Child> = Vec::new();
    let heads: Vec<Child> = WEEKDAY_SHORT
        .iter()
        .map(|name| flex(Padding::new(EdgeInsets::only(0.0, 0.0, 0.0, 8.0)).child(muted(*name))))
        .collect();
    rows.push(boxed(row_of(4.0, heads)));
    for week in 0..6 {
        let cells: Vec<Child> = (0..7)
            .map(|weekday| {
                let day = start.add_days(week * 7 + weekday);
                if day.month != data.anchor.month {
                    return flex(
                        Button::new("")
                            .height(52.0)
                            .background(Color::new(0, 0, 0, 0))
                            .disabled(true),
                    );
                }
                let count = data.counts.get(&day).copied().unwrap_or(0);
                let label = if count > 0 {
                    format!("{}   ● {}", day.day, count)
                } else {
                    day.day.to_string()
                };
                let background = if day == data.selected {
                    colors.primary
                } else if day == today {
                    Color::new(59, 130, 246, 70)
                } else if count > 0 {
                    Color::new(128, 128, 128, 45)
                } else {
                    Color::new(0, 0, 0, 0)
                };
                let (anchor, selected) = (ui.anchor.clone(), ui.selected.clone());
                flex(
                    Button::new(label)
                        .height(52.0)
                        .border_radius(8.0)
                        .background(background)
                        .on_click(move || {
                            selected.set(day);
                            anchor.set(day);
                        }),
                )
            })
            .collect();
        rows.push(boxed(row_of(4.0, cells)));
    }
    card().child(column_of(4.0, rows))
}

fn week_columns(app: &Shared, data: &CalendarData) -> Row {
    let ui = &app.calendar_ui;
    let colors = Theme::current().colors();
    let today = app.today();
    let columns: Vec<Child> = data
        .week
        .iter()
        .map(|(day, tasks)| {
            let background = if *day == data.selected {
                colors.primary
            } else if *day == today {
                Color::new(59, 130, 246, 70)
            } else {
                Color::new(0, 0, 0, 0)
            };
            let (anchor, selected, day_value) = (ui.anchor.clone(), ui.selected.clone(), *day);
            let mut items: Vec<Child> = vec![boxed(
                Button::new(format!(
                    "{} {}",
                    WEEKDAY_SHORT[day.weekday() as usize],
                    day.day
                ))
                .height(36.0)
                .border_radius(8.0)
                .background(background)
                .on_click(move || {
                    selected.set(day_value);
                    anchor.set(day_value);
                }),
            )];
            if tasks.is_empty() {
                items.push(boxed(muted("—")));
            }
            for task in tasks {
                items.push(boxed(card().padding(EdgeInsets::all(8.0)).child(
                    column_of(
                        4.0,
                        vec![
                            boxed(
                                Text::new(task.title.clone())
                                    .font_size(12.0)
                                    .weight(TextWeight::Bold),
                            ),
                            boxed(pill(task.priority.as_str(), priority_color(task.priority))),
                            boxed(pill(task.status.label(), status_color(task.status))),
                        ],
                    ),
                )));
            }
            flex(column_of(6.0, items))
        })
        .collect();
    row_of(6.0, columns)
}

fn day_list(app: &Shared, data: &CalendarData, compact: bool) -> Column {
    let heading = format!("Tasks due on {}", app.fmt_date(&data.selected.to_iso()));
    let mut items: Vec<Child> = vec![boxed(subheading(heading))];
    match &data.selected_tasks {
        Err(message) => items.push(boxed(error_state(message))),
        Ok(tasks) if tasks.is_empty() => {
            let (new_app, date) = (app.clone(), data.selected.to_iso());
            items.push(boxed(empty_state(
                "Nothing due this day",
                "Create a task with this deadline.",
            )));
            items.push(boxed(primary_button("+ New task", move || {
                task_modal::open(&new_app, None, Some(date.clone()))
            })));
        }
        Ok(tasks) => {
            for task in tasks {
                items.push(boxed(task_card(app, task, compact)));
            }
        }
    }
    items.push(boxed(text("")));
    column_of(10.0, items)
}
