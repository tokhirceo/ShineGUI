//! Overview: counts, completion, the last week and what is due soon.

use shine::{
    core::{BuildContext, Child, Widget},
    prelude::*,
};

use crate::{
    app::{Page, Shared},
    components::{
        charts::{bar_chart, meter},
        ui::{
            boxed, card, column_of, empty_state, error_state, fill, flat_button, flex, flex_weight,
            muted, page_scroll, pill, row_of, status_color, subheading, text, vgap,
        },
    },
    models::Status,
    services::DashboardStats,
};

pub struct DashboardPage {
    app: Shared,
}

impl DashboardPage {
    pub fn new(app: Shared) -> Self {
        Self { app }
    }
}

impl Widget for DashboardPage {
    fn build(&self, context: &mut BuildContext) -> Vec<Child> {
        context.theme().with(|| self.children())
    }

    fn children(&self) -> Vec<Child> {
        let _ = (self.app.version.get(), self.app.prefs.get());
        let stats = self
            .app
            .services
            .stats
            .dashboard()
            .map_err(|error| error.to_string());
        let app = self.app.clone();
        vec![Box::new(page_scroll(
            self.app.scrolls.dashboard.clone(),
            move || content(&app, &stats),
        ))]
    }
}

fn content(app: &Shared, stats: &Result<DashboardStats, String>) -> Column {
    match stats {
        Ok(stats) => {
            let colors = Theme::current().colors();
            column_of(
                16.0,
                vec![
                    boxed(row_of(
                        12.0,
                        vec![
                            stat("Total tasks", stats.counts.total, colors.text),
                            stat(
                                "Completed",
                                stats.counts.completed,
                                status_color(Status::Completed),
                            ),
                            stat(
                                "In progress",
                                stats.counts.in_progress,
                                status_color(Status::InProgress),
                            ),
                        ],
                    )),
                    boxed(row_of(
                        12.0,
                        vec![
                            stat("Overdue", stats.counts.overdue, colors.error),
                            stat("Due today", stats.counts.due_today, colors.primary),
                            stat(
                                "Due in 7 days",
                                stats.counts.upcoming,
                                Color::rgb(139, 92, 246),
                            ),
                        ],
                    )),
                    boxed(row_of(
                        12.0,
                        vec![
                            flex_weight(3.0, progress_card(stats)),
                            flex_weight(2.0, upcoming_card(app, stats)),
                        ],
                    )),
                    boxed(recent_card(app, stats)),
                ],
            )
        }
        Err(message) => Column::new().child(error_state(message)),
    }
}

fn stat(label: &str, value: i64, color: Color) -> Child {
    flex(card().child(column_of(
        4.0,
        vec![
                boxed(muted(label.to_owned())),
                boxed(
                    Text::new(value.to_string())
                        .font_size(30.0)
                        .weight(TextWeight::Bold)
                        .color(color),
                ),
            ],
    )))
}

fn progress_card(stats: &DashboardStats) -> Container {
    card().child(column_of(
        10.0,
        vec![
            boxed(subheading("Completion")),
            boxed(row_of(
                12.0,
                vec![
                    boxed(
                        Text::new(format!("{}%", stats.completion_percent))
                            .font_size(30.0)
                            .weight(TextWeight::Bold),
                    ),
                    flex(
                        Padding::new(EdgeInsets::only(16.0, 0.0, 0.0, 0.0)).child(meter(
                            stats.completion_percent as f32,
                            status_color(Status::Completed),
                        )),
                    ),
                ],
            )),
            boxed(muted(format!(
                "{} of {} tasks completed (cancelled tasks are not counted)",
                stats.counts.completed,
                stats.counts.total - stats.counts.cancelled
            ))),
            boxed(vgap(6.0)),
            boxed(subheading("Completed per day, last 7 days")),
            boxed(bar_chart(&stats.week, false)),
        ],
    ))
}

fn upcoming_card(app: &Shared, stats: &DashboardStats) -> Container {
    let mut rows: Vec<Child> = vec![boxed(subheading("Upcoming deadlines"))];
    if stats.upcoming.is_empty() {
        rows.push(boxed(muted("Nothing due in the next 7 days.")));
    }
    for task in &stats.upcoming {
        let due = task
            .due_date
            .as_deref()
            .map(|due| app.fmt_date(due))
            .unwrap_or_default();
        rows.push(boxed(row_of(
            8.0,
            vec![flex(text(task.title.clone())), boxed(muted(due))],
        )));
    }
    let go = app.clone();
    rows.push(boxed(flat_button("Open tasks", move || {
        go.navigate(Page::Tasks)
    })));
    card().child(column_of(8.0, rows))
}

fn recent_card(app: &Shared, stats: &DashboardStats) -> Container {
    if stats.recent.is_empty() {
        return empty_state("No tasks yet", "Use \"+ New task\" to add your first task.");
    }
    let mut rows: Vec<Child> = vec![boxed(subheading("Recently created"))];
    for task in &stats.recent {
        rows.push(boxed(row_of(
            10.0,
            vec![
                flex(
                    Padding::new(EdgeInsets::only(4.0, 0.0, 0.0, 0.0))
                        .child(text(task.title.clone())),
                ),
                boxed(pill(task.status.label(), status_color(task.status))),
                boxed(
                    Padding::new(EdgeInsets::only(5.0, 0.0, 0.0, 0.0))
                        .child(muted(app.fmt_timestamp(&task.created_at))),
                ),
                fill(),
            ],
        )));
    }
    card().child(column_of(8.0, rows))
}
