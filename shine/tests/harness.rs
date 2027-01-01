//! V2-011/V2-014: the headless harness, fake platform and lifecycle.

use std::{cell::Cell, rc::Rc};

use shine_gui::{
    core::State,
    events::{Lifecycle, NamedKey},
    platform::{Capability, Platform},
    testing::Harness,
    widgets::{Button, Column, DialogFrame, Text, TextController, TextField},
};

#[test]
fn a_widget_test_fits_in_a_few_lines() {
    let clicks = Rc::new(Cell::new(0));
    let counter = clicks.clone();
    let mut ui = Harness::new(
        Column::new().child(Button::new("Go").on_click(move || counter.set(counter.get() + 1))),
    );
    ui.click_text("Go");
    assert_eq!(clicks.get(), 1);
}

#[test]
fn typing_and_keyboard_navigation_work_without_a_window() {
    let name = TextController::new("");
    let mut ui = Harness::new(
        Column::new()
            .child(TextField::new(name.clone()))
            .child(Button::new("Send")),
    );
    ui.tab().type_text("Ada ").type_text("Lovelace");
    assert_eq!(
        name.value(),
        "Ada Lovelace",
        "Space and multiple chunks are accepted"
    );
    ui.shift_tab();
}

#[test]
fn state_changes_request_a_redraw_through_the_platform() {
    let label = State::new(String::from("one"));
    let shown = label.clone();
    struct Label(State<String>);
    impl shine_gui::core::Widget for Label {
        fn children(&self) -> Vec<shine_gui::core::Child> {
            vec![Box::new(Text::new(self.0.get()))]
        }
    }
    let mut ui = Harness::new(Label(shown));
    assert_eq!(ui.texts(), vec!["one"]);
    let before = ui.platform().redraw_requests();
    label.set("two".into());
    assert!(
        ui.platform().redraw_requests() > before,
        "the platform was asked to redraw"
    );
    ui.pump();
    assert_eq!(ui.texts(), vec!["two"]);
}

#[test]
fn capabilities_are_inspectable_and_adjustable() {
    let ui = Harness::new(Column::new());
    assert!(ui.platform().capabilities().supports(Capability::Ime));
    ui.platform()
        .set_capabilities(ui.platform().capabilities().with(Capability::Touch, false));
    assert!(!ui.platform().capabilities().supports(Capability::Touch));
}

#[test]
fn suspend_stops_frames_and_resume_redraws() {
    let tick = State::new(0_u32);
    let seen = tick.clone();
    struct Probe(State<u32>);
    impl shine_gui::core::Widget for Probe {
        fn children(&self) -> Vec<shine_gui::core::Child> {
            vec![Box::new(Text::new(format!("tick {}", self.0.get())))]
        }
    }
    let mut ui = Harness::new(Probe(seen));
    ui.lifecycle(Lifecycle::Suspended);
    tick.set(1);
    ui.pump();
    assert_eq!(
        ui.texts(),
        vec!["tick 0"],
        "nothing is drawn while suspended"
    );
    ui.lifecycle(Lifecycle::Resumed);
    assert_eq!(
        ui.texts(),
        vec!["tick 1"],
        "resume catches up with pending changes"
    );
}

#[test]
fn dialog_visual_snapshot_is_stable() {
    let mut ui = Harness::new(Column::new());
    ui.overlay()
        .show_dialog(|_: &shine_gui::core::DialogHandle<()>| {
            DialogFrame::new()
                .title("Hello")
                .content(Text::new("Dialog body"))
                .action_builder(|| Button::new("OK"))
        });
    ui.pump();
    assert_eq!(ui.overlay_count(), 1);
    ui.assert_snapshot("dialog_basic");
    ui.tap_key(NamedKey::Escape);
    assert_eq!(ui.overlay_count(), 0);
}
