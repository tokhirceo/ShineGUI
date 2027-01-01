//! Bar charts and meters drawn from plain containers.

use shine::prelude::*;

use super::ui::{boxed, column_of, flex, flex_weight, muted, row_of, text};
use crate::services::SeriesPoint;

const BAR_AREA: f32 = 140.0;

/// Vertical bars for `completed` (accent) and, optionally, `created` (muted) per point.
pub fn bar_chart(points: &[SeriesPoint], show_created: bool) -> Row {
    let colors = Theme::current().colors();
    let max = points
        .iter()
        .map(|point| {
            point
                .completed
                .max(if show_created { point.created } else { 0 })
        })
        .max()
        .unwrap_or(0)
        .max(1) as f32;
    let bar = |value: i64, color: Color| -> Column {
        let height = (value as f32 / max * BAR_AREA).max(if value > 0 { 3.0 } else { 0.0 });
        // The bar sits in a one-cell row so it takes the full width of its column.
        Column::new().child(Spacer::new()).child(
            Row::new().child(
                Expanded::new().child(
                    Container::new()
                        .height(height)
                        .background(color)
                        .border_radius(3.0),
                ),
            ),
        )
    };
    let columns: Vec<Child> = points
        .iter()
        .map(|point| {
            let mut bars = vec![flex(bar(point.completed, colors.primary))];
            if show_created {
                bars.push(flex(bar(point.created, colors.border)));
            }
            let plot = SizedBox::new().height(BAR_AREA).child(row_of(3.0, bars));
            flex(column_of(
                6.0,
                vec![
                    boxed(plot),
                    boxed(muted(point.label.clone())),
                    boxed(text(point.completed.to_string())),
                ],
            ))
        })
        .collect();
    row_of(10.0, columns)
}

/// A horizontal meter filled to `percent` (0–100).
pub fn meter(percent: f32, color: Color) -> Container {
    let percent = percent.clamp(0.0, 100.0);
    let mut parts: Vec<Child> = Vec::new();
    if percent > 0.0 {
        parts.push(flex_weight(
            percent,
            Container::new()
                .height(10.0)
                .background(color)
                .border_radius(5.0),
        ));
    }
    if percent < 100.0 {
        parts.push(flex_weight(100.0 - percent, Container::new().height(10.0)));
    }
    Container::new()
        .height(10.0)
        .background(Color::new(128, 128, 128, 55))
        .border_radius(5.0)
        .child(Row::new().children(parts))
}
