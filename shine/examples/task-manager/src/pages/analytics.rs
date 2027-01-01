//! Statistics over time and by priority and category.

use shine::{
    core::{BuildContext, Child, Widget},
    prelude::*,
};

use crate::{
    app::Shared,
    components::{
        charts::{bar_chart, meter},
        ui::{
            boxed, card, chip, column_of, empty_state, error_state, flex, hex, muted, page_scroll,
            priority_color, row_of, status_color, subheading, text,
        },
    },
    models::{Priority, Status},
    repositories::{Bucket, Counts},
    services::{Period, SeriesPoint, statistics_service::completion_percent},
};

pub struct AnalyticsPage {
    app: Shared,
}

impl AnalyticsPage {
    pub fn new(app: Shared) -> Self {
        Self { app }
    }
}

struct AnalyticsData {
    period: Period,
    counts: Counts,
    series: Vec<SeriesPoint>,
    priorities: Vec<(Priority, i64)>,
    categories: Vec<Bucket>,
}

impl Widget for AnalyticsPage {
    fn build(&self, context: &mut BuildContext) -> Vec<Child> {
        context.theme().with(|| self.children())
    }

    fn children(&self) -> Vec<Child> {
        let app = &self.app;
        let _ = (app.version.get(), app.prefs.get());
        let period = app.analytics_period.get();
        let stats = &app.services.stats;
        let data = (|| -> Result<AnalyticsData, String> {
            Ok(AnalyticsData {
                period,
                counts: stats.counts().map_err(|e| e.to_string())?,
                series: stats.series(period).map_err(|e| e.to_string())?,
                priorities: stats.priority_distribution().map_err(|e| e.to_string())?,
                categories: stats.category_distribution().map_err(|e| e.to_string())?,
            })
        })();
        let content_app = app.clone();
        vec![Box::new(page_scroll(
            app.scrolls.analytics.clone(),
            move || content(&content_app, &data),
        ))]
    }
}

fn content(app: &Shared, data: &Result<AnalyticsData, String>) -> Column {
    let data = match data {
        Ok(data) => data,
        Err(message) => return Column::new().child(error_state(message)),
    };
    let colors = Theme::current().colors();
    let periods: Vec<Child> = Period::ALL
        .into_iter()
        .map(|period| {
            let state = app.analytics_period.clone();
            boxed(chip(period.label(), data.period == period, move || {
                state.set(period)
            }))
        })
        .collect();

    if data.counts.total == 0 {
        return column_of(
            12.0,
            vec![
                boxed(row_of(6.0, periods)),
                boxed(empty_state(
                    "No data yet",
                    "Statistics appear once you have tasks.",
                )),
            ],
        );
    }

    let completed: i64 = data.series.iter().map(|point| point.completed).sum();
    let created: i64 = data.series.iter().map(|point| point.created).sum();
    let percent = completion_percent(&data.counts);
    let label = match data.period {
        Period::Day => "last 7 days",
        Period::Week => "last 8 weeks",
        Period::Month => "last 6 months",
    };

    let summary = row_of(
        12.0,
        vec![
            summary_card(
                "Completion rate",
                format!("{percent}%"),
                status_color(Status::Completed),
            ),
            summary_card(
                &format!("Completed ({label})"),
                completed.to_string(),
                colors.primary,
            ),
            summary_card(
                &format!("Created ({label})"),
                created.to_string(),
                colors.muted_text,
            ),
            summary_card(
                "Open tasks",
                (data.counts.todo + data.counts.in_progress).to_string(),
                status_color(Status::InProgress),
            ),
        ],
    );

    let chart = card().child(column_of(
        10.0,
        vec![
            boxed(row_of(
                8.0,
                vec![
                    boxed(subheading(format!("{} activity", data.period.label()))),
                    boxed(muted("filled = completed, light = created")),
                ],
            )),
            boxed(bar_chart(&data.series, true)),
        ],
    ));

    let total_priority: i64 = data.priorities.iter().map(|(_, count)| count).sum();
    let mut priority_rows: Vec<Child> = vec![boxed(subheading("By priority"))];
    for (priority, count) in &data.priorities {
        priority_rows.push(boxed(distribution_row(
            priority.as_str(),
            *count,
            total_priority,
            priority_color(*priority),
        )));
    }
    let total_category: i64 = data.categories.iter().map(|bucket| bucket.count).sum();
    let mut category_rows: Vec<Child> = vec![boxed(subheading("By category"))];
    for bucket in &data.categories {
        let color = bucket.color.as_deref().map_or(colors.muted_text, hex);
        category_rows.push(boxed(distribution_row(
            &bucket.label,
            bucket.count,
            total_category,
            color,
        )));
    }

    column_of(
        14.0,
        vec![
            boxed(row_of(6.0, periods)),
            boxed(summary),
            boxed(chart),
            boxed(row_of(
                12.0,
                vec![
                    flex(card().child(column_of(10.0, priority_rows))),
                    flex(card().child(column_of(10.0, category_rows))),
                ],
            )),
        ],
    )
}

fn summary_card(label: &str, value: String, color: Color) -> Child {
    flex(card().child(column_of(
        4.0,
        vec![
                boxed(muted(label.to_owned())),
                boxed(
                    Text::new(value)
                        .font_size(28.0)
                        .weight(TextWeight::Bold)
                        .color(color),
                ),
            ],
    )))
}

fn distribution_row(label: &str, count: i64, total: i64, color: Color) -> Row {
    let percent = if total > 0 {
        count as f32 * 100.0 / total as f32
    } else {
        0.0
    };
    row_of(
        10.0,
        vec![
            boxed(SizedBox::new().width(110.0).child(text(label.to_owned()))),
            flex(Padding::new(EdgeInsets::only(6.0, 0.0, 0.0, 0.0)).child(meter(percent, color))),
            boxed(
                SizedBox::new()
                    .width(70.0)
                    .child(muted(format!("{count}  ({}%)", percent.round() as i64))),
            ),
        ],
    )
}
