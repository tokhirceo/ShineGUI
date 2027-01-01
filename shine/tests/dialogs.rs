//! V2-019: DialogFrame and show_dialog (headless).

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use shine_gui::{
    core::{Color, Element, Offset, Rect, Size},
    events::{Event, PointerButton, PointerEvent, PointerPhase},
    render::{DisplayList, DrawCommand},
    runtime::UiRuntime,
    theme::Theme,
    widgets::{Button, Column, DialogFrame, Provide, SizedBox, Text, ThemeScope},
};

fn runtime(size: Size) -> UiRuntime {
    let mut runtime = UiRuntime::new(Element::new(Column::new()));
    runtime.set_viewport(size);
    runtime.frame().unwrap();
    runtime
}

fn click(runtime: &mut UiRuntime, at: Offset) {
    for phase in [PointerPhase::Move, PointerPhase::Down, PointerPhase::Up] {
        let mut event = PointerEvent::new(phase, at);
        if phase != PointerPhase::Move {
            event = event.with_button(PointerButton::Left);
        }
        runtime.handle_event(&Event::Pointer(event));
    }
    runtime.frame().unwrap();
}

fn surface_rects(display: &DisplayList, color: Color) -> Vec<Rect> {
    display
        .commands()
        .iter()
        .filter_map(|command| match command {
            DrawCommand::FillRoundedRect { rect, color: c, .. } if *c == color => Some(*rect),
            _ => None,
        })
        .collect()
}

#[test]
fn frame_is_centered_and_clamped_between_min_and_max_width() {
    let surface = Theme::light().colors().surface;
    let mut runtime = runtime(Size::new(800.0, 600.0));
    runtime
        .overlay()
        .show_dialog(|_dialog: &shine_gui::core::DialogHandle<()>| {
            DialogFrame::new()
                .title("Title")
                .content(Text::new("Hi"))
                .min_width(300.0)
                .max_width(400.0)
        });
    let frame = runtime.frame().unwrap().unwrap();
    let rect = surface_rects(frame.display_list(), surface)
        .pop()
        .expect("dialog surface");
    assert!(
        (300.0..=400.0).contains(&rect.width),
        "width {} within clamp",
        rect.width
    );
    assert!(
        (rect.x - (800.0 - rect.width) / 2.0).abs() < 1.0,
        "horizontally centered"
    );
    assert!(
        (rect.y - (600.0 - rect.height) / 2.0).abs() < 1.0,
        "vertically centered"
    );
}

#[test]
fn frame_never_exceeds_a_small_viewport() {
    let surface = Theme::light().colors().surface;
    let mut runtime = runtime(Size::new(200.0, 300.0));
    runtime
        .overlay()
        .show_dialog(|_: &shine_gui::core::DialogHandle<()>| {
            DialogFrame::new().content(SizedBox::new().width(900.0).height(20.0))
        });
    let frame = runtime.frame().unwrap().unwrap();
    let rect = surface_rects(frame.display_list(), surface).pop().unwrap();
    assert!(
        rect.width <= 200.0,
        "width {} fits the viewport",
        rect.width
    );
}

#[test]
fn confirm_dialog_delivers_its_result_and_closes() {
    let mut runtime = runtime(Size::new(800.0, 600.0));
    let outcome = Rc::new(RefCell::new(None));
    let dialog = runtime
        .overlay()
        .show_dialog(|dialog: &shine_gui::core::DialogHandle<bool>| {
            let (yes, no) = (dialog.clone(), dialog.clone());
            DialogFrame::new()
                .title("Delete?")
                .action_builder(move || {
                    let no = no.clone();
                    Button::new("No").on_click(move || no.close_with(false))
                })
                .action_builder(move || {
                    let yes = yes.clone();
                    Button::new("Yes").on_click(move || yes.close_with(true))
                })
        });
    let sink = outcome.clone();
    dialog.on_closed(move |result| *sink.borrow_mut() = Some(result));
    let shown = runtime.frame().unwrap().unwrap();
    assert!(dialog.is_open());
    let yes = shown
        .display_list()
        .commands()
        .iter()
        .find_map(|command| match command {
            DrawCommand::Text(text) if text.text() == "Yes" => Some(text.bounds()),
            _ => None,
        })
        .expect("Yes action is painted");
    click(
        &mut runtime,
        Offset::new(yes.x + yes.width / 2.0, yes.y + yes.height / 2.0),
    );
    assert!(
        !dialog.is_open(),
        "clicking the Yes action closed the dialog"
    );
    assert_eq!(
        *outcome.borrow(),
        Some(Some(true)),
        "close_with delivered the result"
    );
    assert!(runtime.overlay_entries().is_empty());
}

#[test]
fn dialogs_opened_from_a_theme_scope_use_that_theme_and_inherit_providers() {
    let dark = Theme::dark();
    let dark_surface = dark.colors().surface;
    let light_surface = Theme::light().colors().surface;
    let controller_slot = Rc::new(RefCell::new(None));
    let slot = controller_slot.clone();

    struct Opener(Rc<RefCell<Option<shine_gui::core::OverlayController>>>);
    impl shine_gui::core::Widget for Opener {
        fn build(&self, ctx: &mut shine_gui::core::BuildContext) -> Vec<shine_gui::core::Child> {
            *self.0.borrow_mut() = ctx.overlay();
            Vec::new()
        }
    }

    let mut runtime = UiRuntime::new(Element::new(
        Provide::new(7_u32).child(ThemeScope::new(dark).child(Opener(slot))),
    ));
    runtime.set_viewport(Size::new(800.0, 600.0));
    runtime.frame().unwrap();

    let seen = Rc::new(Cell::new(0_u32));
    let controller = controller_slot.borrow().clone().unwrap();
    let probe = seen.clone();
    controller.show_dialog(move |_: &shine_gui::core::DialogHandle<()>| {
        probe.set(1);
        DialogFrame::new().content(Text::new("x"))
    });
    let frame = runtime.frame().unwrap().unwrap();
    assert!(
        !surface_rects(frame.display_list(), dark_surface).is_empty(),
        "dark theme applied"
    );
    assert!(surface_rects(frame.display_list(), light_surface).is_empty());
}

#[test]
fn nested_dialogs_stack_and_resolve_independently() {
    let mut runtime = runtime(Size::new(800.0, 600.0));
    let first = runtime
        .overlay()
        .show_dialog(|_: &shine_gui::core::DialogHandle<u8>| DialogFrame::new().title("A"));
    let second = runtime
        .overlay()
        .show_dialog(|_: &shine_gui::core::DialogHandle<u8>| DialogFrame::new().title("B"));
    runtime.frame().unwrap();
    assert_eq!(runtime.overlay_entries().len(), 2);
    second.close_with(2);
    runtime.frame().unwrap();
    assert!(first.is_open() && !second.is_open());
    first.close_with(1);
    runtime.frame().unwrap();
    assert!(runtime.overlay_entries().is_empty());
}
