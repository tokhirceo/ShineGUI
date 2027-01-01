//! Scrollable viewport: wheel scrolling, clipping of hit testing, scrollbar.

use std::{cell::Cell, rc::Rc};

use shine_gui::{
    core::{Child, Widget},
    render::DrawCommand,
    testing::Harness,
    widgets::{Button, Column, ScrollController, Scrollable, SizedBox},
};

struct Page {
    scroll: ScrollController,
    clicks: Rc<Cell<u32>>,
}

impl Widget for Page {
    fn children(&self) -> Vec<Child> {
        let clicks = self.clicks.clone();
        vec![Box::new(
            Scrollable::new(self.scroll.clone()).child_builder(move || {
                let clicks = clicks.clone();
                Column::new()
                    .child(SizedBox::new().height(500.0))
                    .child(Button::new("Deep").on_click(move || clicks.set(clicks.get() + 1)))
                    .child(SizedBox::new().height(200.0))
            }),
        )]
    }
}

fn ui() -> (Harness, ScrollController, Rc<Cell<u32>>) {
    let scroll = ScrollController::new();
    let clicks = Rc::new(Cell::new(0));
    let mut ui = Harness::new(Page {
        scroll: scroll.clone(),
        clicks: clicks.clone(),
    });
    ui.resize(shine_gui::core::Size::new(400.0, 300.0));
    (ui, scroll, clicks)
}

#[test]
fn content_taller_than_the_viewport_scrolls_with_the_wheel_and_clamps() {
    let (mut ui, scroll, _) = ui();
    assert_eq!(scroll.max_offset(), 736.0 - 300.0);
    ui.scroll_at(50.0, 50.0, -10.0); // wheel down
    assert_eq!(scroll.offset(), 20.0);
    ui.scroll_at(50.0, 50.0, -10_000.0);
    assert_eq!(scroll.offset(), scroll.max_offset(), "clamped at the end");
    ui.scroll_at(50.0, 50.0, 10_000.0);
    assert_eq!(scroll.offset(), 0.0, "clamped at the start");
}

#[test]
fn a_button_scrolled_into_view_is_clickable_and_one_scrolled_away_is_not() {
    let (mut ui, scroll, clicks) = ui();
    // "Deep" starts at y = 500: outside the 300px viewport.
    ui.click_at(60.0, 520.0);
    assert_eq!(clicks.get(), 0, "clipped-away content is not hit");
    scroll.scroll_to(400.0);
    ui.pump();
    ui.click_at(60.0, 120.0); // 500 - 400 + 18
    assert_eq!(clicks.get(), 1);
}

#[test]
fn painting_is_clipped_and_a_scrollbar_appears_only_when_needed() {
    let (ui, _, _) = ui();
    let commands = ui.display_list();
    let commands = commands.commands();
    let push = commands
        .iter()
        .position(|c| matches!(c, DrawCommand::PushClip(_)))
        .expect("clip pushed");
    let pop = commands
        .iter()
        .position(|c| matches!(c, DrawCommand::PopClip))
        .expect("clip popped");
    assert!(push < pop);
    assert!(
        commands[pop..]
            .iter()
            .any(|c| matches!(c, DrawCommand::FillRoundedRect { rect, .. } if rect.width == 6.0)),
        "scrollbar thumb"
    );
}
