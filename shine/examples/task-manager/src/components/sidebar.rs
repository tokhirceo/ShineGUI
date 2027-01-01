//! The left navigation column.

use shine::prelude::*;

use super::ui::{boxed, chip, column_of, fill, heading, muted};
use crate::{
    app::{Page, Shared},
    config::APP_VERSION,
};

pub const SIDEBAR_WIDTH: f32 = 220.0;

pub fn sidebar(app: &Shared, current: Page) -> Container {
    let colors = Theme::current().colors();
    let mut items = vec![
        boxed(heading("Tasks")),
        boxed(muted("Offline task manager")),
        boxed(SizedBox::new().height(16.0)),
    ];
    for page in Page::ALL {
        let app = app.clone();
        items.push(boxed(
            chip(page.label(), page == current, move || app.navigate(page))
                .width(SIDEBAR_WIDTH - 32.0)
                .height(40.0)
                .border_radius(10.0),
        ));
    }
    items.push(fill());
    items.push(boxed(muted(format!("Version {APP_VERSION}"))));
    Container::new()
        .width(SIDEBAR_WIDTH)
        .background(colors.surface)
        .border(Border::new(colors.border, 1.0))
        .padding(EdgeInsets::all(16.0))
        .child(column_of(6.0, items))
}
