//! The top bar: page title, date, theme switch and the "New task" action.

use shine::prelude::*;

use super::{
    task_modal,
    ui::{boxed, fill, flat_button, heading, muted, primary_button, row_of},
};
use crate::{
    app::{Page, Shared},
    services::ThemeMode,
};

pub const NAVBAR_HEIGHT: f32 = 64.0;

pub fn navbar(app: &Shared, page: Page) -> Container {
    let colors = Theme::current().colors();
    let prefs = app.prefs.get();
    let (switch_label, next_theme) = match prefs.theme {
        ThemeMode::Light => ("Dark mode", ThemeMode::Dark),
        ThemeMode::Dark => ("Light mode", ThemeMode::Light),
    };
    let (theme_app, new_app) = (app.clone(), app.clone());
    let today = app.fmt_date(&app.today().to_iso());
    Container::new()
        .height(NAVBAR_HEIGHT)
        .background(colors.surface)
        .border(Border::new(colors.border, 1.0))
        .padding(EdgeInsets::only(14.0, 24.0, 0.0, 24.0))
        .child(row_of(
            12.0,
            vec![
                boxed(
                    Padding::new(EdgeInsets::only(2.0, 0.0, 0.0, 0.0)).child(heading(page.label())),
                ),
                fill(),
                boxed(Padding::new(EdgeInsets::only(8.0, 0.0, 0.0, 0.0)).child(muted(today))),
                boxed(flat_button(switch_label, move || {
                    theme_app.set_theme(next_theme)
                })),
                boxed(primary_button("+ New task", move || {
                    task_modal::open(&new_app, None, None)
                })),
            ],
        ))
}
