//! Small building blocks shared by pages and modals: text styles, cards, pills, chips.

use shine::{
    core::Widget,
    prelude::*,
    widgets::{DialogFrame, Scrollable},
};

use crate::{
    models::{Priority, Status},
    utils::validation::parse_color,
};

/// A button width that fits `label` (the framework's buttons have a fixed default width).
pub fn fit_width(label: &str) -> f32 {
    // The button keeps 16px of padding on each side of its text.
    let measured = Text::new(label.to_owned())
        .font_size(14.0)
        .layout(shine::layout::BoxConstraints::unbounded())
        .width;
    (measured + 38.0).ceil().max(48.0)
}

pub fn hex(color: &str) -> Color {
    parse_color(color).map_or(Color::rgb(107, 114, 128), |(r, g, b)| Color::rgb(r, g, b))
}

pub fn status_color(status: Status) -> Color {
    match status {
        Status::Todo => Color::rgb(100, 116, 139),
        Status::InProgress => Color::rgb(217, 119, 6),
        Status::Completed => Color::rgb(22, 163, 74),
        Status::Cancelled => Color::rgb(156, 163, 175),
    }
}

pub fn priority_color(priority: Priority) -> Color {
    match priority {
        Priority::Low => Color::rgb(34, 160, 107),
        Priority::Medium => Color::rgb(59, 130, 246),
        Priority::High => Color::rgb(234, 130, 20),
        Priority::Urgent => Color::rgb(220, 38, 38),
    }
}

pub fn text(value: impl Into<String>) -> Text {
    Text::new(value).font_size(14.0)
}

pub fn heading(value: impl Into<String>) -> Text {
    Text::new(value).font_size(24.0).weight(TextWeight::Bold)
}

pub fn subheading(value: impl Into<String>) -> Text {
    Text::new(value).font_size(16.0).weight(TextWeight::Bold)
}

pub fn muted(value: impl Into<String>) -> Text {
    Text::new(value)
        .font_size(12.0)
        .color(Theme::current().colors().muted_text)
}

pub fn error_text(value: impl Into<String>) -> Text {
    Text::new(value)
        .font_size(12.0)
        .color(Theme::current().colors().error)
}

pub fn vgap(height: f32) -> SizedBox {
    SizedBox::new().height(height)
}

pub fn hgap(width: f32) -> SizedBox {
    SizedBox::new().width(width)
}

/// A raised, rounded surface with padding.
pub fn card() -> Container {
    let colors = Theme::current().colors();
    Container::new()
        .background(colors.surface)
        .border(Border::new(colors.border, 1.0))
        .border_radius(12.0)
        .padding(EdgeInsets::all(16.0))
}

/// A small colored label (status, priority, category).
pub fn pill(label: impl Into<String>, color: Color) -> Container {
    Container::new()
        .background(color)
        .border_radius(10.0)
        .padding(EdgeInsets::only(3.0, 10.0, 3.0, 10.0))
        .child(
            Text::new(label)
                .font_size(11.0)
                .color(Color::rgb(255, 255, 255)),
        )
}

/// A selectable option button: filled with the theme accent when selected.
pub fn chip(label: impl Into<String>, selected: bool, on_click: impl FnMut() + 'static) -> Button {
    let colors = Theme::current().colors();
    let label = label.into();
    let button = Button::new(label.clone())
        .width(fit_width(&label))
        .height(32.0)
        .border_radius(16.0);
    if selected {
        button.background(colors.primary).on_click(on_click)
    } else {
        button.background(Color::new(0, 0, 0, 0)).on_click(on_click)
    }
}

/// Like [`chip`] with an explicit fill color when selected.
pub fn colored_chip(
    label: impl Into<String>,
    selected: bool,
    color: Color,
    on_click: impl FnMut() + 'static,
) -> Button {
    let label = label.into();
    let button = Button::new(label.clone())
        .width(fit_width(&label))
        .height(32.0)
        .border_radius(16.0);
    if selected {
        button.background(color).on_click(on_click)
    } else {
        button.background(Color::new(0, 0, 0, 0)).on_click(on_click)
    }
}

pub fn primary_button(label: impl Into<String>, on_click: impl FnMut() + 'static) -> Button {
    let label = label.into();
    Button::new(label.clone())
        .width(fit_width(&label))
        .height(36.0)
        .background(Theme::current().colors().primary)
        .on_click(on_click)
}

/// A button without a resting fill.
pub fn flat_button(label: impl Into<String>, on_click: impl FnMut() + 'static) -> Button {
    let label = label.into();
    Button::new(label.clone())
        .width(fit_width(&label))
        .height(32.0)
        .background(Color::new(0, 0, 0, 0))
        .on_click(on_click)
}

pub fn danger_button(label: impl Into<String>, on_click: impl FnMut() + 'static) -> Button {
    let label = label.into();
    Button::new(label.clone())
        .width(fit_width(&label))
        .height(32.0)
        .background(Theme::current().colors().error)
        .on_click(on_click)
}

/// A horizontal row of widgets separated by `gap`.
pub fn row_of(gap: f32, items: Vec<Child>) -> Row {
    let mut spaced: Vec<Child> = Vec::with_capacity(items.len() * 2);
    for (index, item) in items.into_iter().enumerate() {
        if index > 0 {
            spaced.push(Box::new(hgap(gap)));
        }
        spaced.push(item);
    }
    Row::new().children(spaced)
}

/// A vertical stack of widgets separated by `gap`.
pub fn column_of(gap: f32, items: Vec<Child>) -> Column {
    let mut spaced: Vec<Child> = Vec::with_capacity(items.len() * 2);
    for (index, item) in items.into_iter().enumerate() {
        if index > 0 {
            spaced.push(Box::new(vgap(gap)));
        }
        spaced.push(item);
    }
    Column::new().children(spaced)
}

/// Boxes a widget for use in `row_of`/`column_of`.
pub fn boxed(widget: impl Widget + 'static) -> Child {
    Box::new(widget)
}

/// A flexible cell for rows that should share space.
pub fn flex(widget: impl Widget + 'static) -> Child {
    Box::new(Expanded::new().child(widget))
}

/// A flexible cell taking `weight` shares of the row.
pub fn flex_weight(weight: f32, widget: impl Widget + 'static) -> Child {
    Box::new(Expanded::new().flex(weight).child(widget))
}

/// Pushes the following items to the end of a row.
pub fn fill() -> Child {
    Box::new(Spacer::new())
}

/// Shown when a list has nothing to display.
pub fn empty_state(title: &str, hint: &str) -> Container {
    card().child(column_of(
        6.0,
        vec![boxed(subheading(title)), boxed(muted(hint))],
    ))
}

/// Shown when loading data failed.
pub fn error_state(message: &str) -> Container {
    let colors = Theme::current().colors();
    Container::new()
        .background(colors.surface)
        .border(Border::new(colors.error, 1.0))
        .border_radius(12.0)
        .padding(EdgeInsets::all(16.0))
        .child(column_of(
            6.0,
            vec![
                boxed(subheading("Something went wrong")),
                boxed(error_text(message.to_owned())),
            ],
        ))
}

/// A page body: a scrolling column with standard margins.
///
/// The closure builds widgets only (no database access) and runs under the theme that is
/// current when the page is built, also at layout time.
pub fn page_scroll(
    controller: ScrollController,
    content: impl Fn() -> Column + 'static,
) -> Scrollable {
    let theme = Theme::current();
    Scrollable::new(controller).child_builder(move || {
        theme.with(|| {
            Container::new()
                .background(Color::new(0, 0, 0, 0))
                .padding(EdgeInsets::all(24.0))
                .child(content())
        })
    })
}

/// A dialog frame sized for forms.
pub fn dialog_frame(title: &str) -> DialogFrame {
    DialogFrame::new()
        .title(title.to_owned())
        .min_width(480.0)
        .max_width(560.0)
}
