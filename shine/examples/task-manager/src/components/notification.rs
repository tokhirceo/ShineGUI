//! The dismissible message bar shown at the bottom of the window.

use shine::prelude::*;

use super::ui::{boxed, fill, flat_button, row_of, text};
use crate::app::{NoticeKind, Shared};

/// Returns the notification bar, or `None` when there is nothing to show.
pub fn notification_bar(app: &Shared) -> Option<Container> {
    let notice = app.notice.get()?;
    let colors = Theme::current().colors();
    let accent = match notice.kind {
        NoticeKind::Success => Color::rgb(22, 163, 74),
        NoticeKind::Error => colors.error,
        NoticeKind::Info => colors.primary,
    };
    let dismiss = app.clone();
    Some(
        Container::new()
            .background(colors.surface)
            .border(Border::new(accent, 2.0))
            .border_radius(10.0)
            .margin(EdgeInsets::only(0.0, 24.0, 16.0, 24.0))
            .padding(EdgeInsets::only(8.0, 12.0, 4.0, 14.0))
            .child(row_of(
                8.0,
                vec![
                    boxed(text(notice.text.clone()).color(accent)),
                    fill(),
                    boxed(flat_button("Dismiss", move || dismiss.dismiss_notice())),
                ],
            )),
    )
}
