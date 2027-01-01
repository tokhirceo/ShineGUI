//! V2-018: modal and non-modal overlay entries, input blocking, focus and cleanup (headless).

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use shine_gui::{
    core::{
        BuildContext, Child, Element, Offset, OverlayController, OverlaySpec, Size, State, Widget,
    },
    events::{
        ElementState, Event, Key, KeyEvent, NamedKey, PointerButton, PointerEvent, PointerPhase,
        TextEvent,
    },
    layout::BoxConstraints,
    runtime::UiRuntime,
    widgets::{Button, Checkbox, Column, Row, TextController, TextField},
};

fn pointer(phase: PointerPhase, x: f32, y: f32) -> Event {
    let mut event = PointerEvent::new(phase, Offset::new(x, y));
    if matches!(phase, PointerPhase::Down | PointerPhase::Up) {
        event = event.with_button(PointerButton::Left);
    }
    Event::Pointer(event)
}

fn click(runtime: &mut UiRuntime, x: f32, y: f32) {
    runtime.handle_event(&pointer(PointerPhase::Move, x, y));
    runtime.handle_event(&pointer(PointerPhase::Down, x, y));
    runtime.handle_event(&pointer(PointerPhase::Up, x, y));
    runtime.frame().unwrap();
}

fn key(runtime: &mut UiRuntime, named: NamedKey) {
    runtime.handle_event(&Event::Key(KeyEvent::new(
        Key::Named(named),
        ElementState::Pressed,
    )));
    runtime.handle_event(&Event::Key(KeyEvent::new(
        Key::Named(named),
        ElementState::Released,
    )));
    runtime.frame().unwrap();
}

/// A zero-size leaf that counts how often the app tree is rebuilt.
struct BuildProbe {
    builds: Rc<Cell<u32>>,
    tick: State<u32>,
}

impl Widget for BuildProbe {
    fn layout(&self, constraints: BoxConstraints) -> Size {
        constraints.constrain(Size::default())
    }

    fn children(&self) -> Vec<Child> {
        self.builds.set(self.builds.get() + 1);
        let _ = self.tick.get();
        Vec::new()
    }
}

struct Fixture {
    runtime: UiRuntime,
    app_clicks: Rc<Cell<u32>>,
    app_builds: Rc<Cell<u32>>,
    tick: State<u32>,
}

fn fixture() -> Fixture {
    let app_clicks = Rc::new(Cell::new(0));
    let app_builds = Rc::new(Cell::new(0));
    let tick = State::new(0);
    let clicks = app_clicks.clone();
    let mut runtime = UiRuntime::new(Element::new(
        Column::new()
            .child(Button::new("App").on_click(move || clicks.set(clicks.get() + 1)))
            .child(BuildProbe {
                builds: app_builds.clone(),
                tick: tick.clone(),
            }),
    ));
    runtime.set_viewport(Size::new(400.0, 300.0));
    runtime.frame().unwrap();
    Fixture {
        runtime,
        app_clicks,
        app_builds,
        tick,
    }
}

fn ok_dialog(counter: Rc<Cell<u32>>) -> OverlaySpec {
    OverlaySpec::new(move || {
        let counter = counter.clone();
        Button::new("OK").on_click(move || counter.set(counter.get() + 1))
    })
}

#[test]
fn modal_blocks_the_app_and_does_not_rebuild_it_but_content_works() {
    let mut f = fixture();
    click(&mut f.runtime, 10.0, 10.0);
    assert_eq!(f.app_clicks.get(), 1, "app button works before the modal");

    let ok_clicks = Rc::new(Cell::new(0));
    let handle = f.runtime.overlay().show(ok_dialog(ok_clicks.clone()));
    f.runtime.frame().unwrap();
    assert!(handle.is_open());
    assert_eq!(f.runtime.overlay_entries().len(), 1);

    let builds_before = f.app_builds.get();
    click(&mut f.runtime, 10.0, 10.0); // app button position, covered by the barrier
    assert_eq!(f.app_clicks.get(), 1, "pointer input is blocked");
    click(&mut f.runtime, 200.0, 150.0); // dialog button, centered
    assert_eq!(ok_clicks.get(), 1, "dialog content receives input");
    assert_eq!(
        f.app_builds.get(),
        builds_before,
        "app tree is not rebuilt by the modal"
    );

    handle.close();
    f.runtime.frame().unwrap();
    assert!(!handle.is_open());
    assert!(f.runtime.overlay_entries().is_empty());
    click(&mut f.runtime, 10.0, 10.0);
    assert_eq!(f.app_clicks.get(), 2, "app continues in its previous state");
}

#[test]
fn escape_closes_modal_and_focus_returns_to_the_app() {
    let mut f = fixture();
    f.runtime.focus_next(); // focus the app button
    let handle = f.runtime.overlay().show(ok_dialog(Rc::new(Cell::new(0))));
    f.runtime.frame().unwrap();
    assert!(
        f.runtime.has_focus(),
        "the dialog's first focusable is focused"
    );

    key(&mut f.runtime, NamedKey::Escape);
    assert!(!handle.is_open());
    assert!(f.runtime.overlay_entries().is_empty());
    assert!(f.runtime.has_focus(), "app focus is restored");
    key(&mut f.runtime, NamedKey::Enter);
    assert_eq!(
        f.app_clicks.get(),
        1,
        "the previously focused app button is activated"
    );
}

#[test]
fn tab_stays_inside_the_trapped_modal() {
    let mut f = fixture();
    let first = Rc::new(Cell::new(0));
    let second = Rc::new(Cell::new(0));
    let (a, b) = (first.clone(), second.clone());
    f.runtime.overlay().show(OverlaySpec::new(move || {
        let (a, b) = (a.clone(), b.clone());
        Column::new()
            .child(Button::new("One").on_click(move || a.set(a.get() + 1)))
            .child(Button::new("Two").on_click(move || b.set(b.get() + 1)))
    }));
    f.runtime.frame().unwrap();
    key(&mut f.runtime, NamedKey::Enter);
    assert_eq!((first.get(), second.get()), (1, 0));
    key(&mut f.runtime, NamedKey::Tab);
    key(&mut f.runtime, NamedKey::Enter);
    assert_eq!((first.get(), second.get()), (1, 1));
    key(&mut f.runtime, NamedKey::Tab); // wraps back inside the dialog, never reaches the app
    key(&mut f.runtime, NamedKey::Enter);
    assert_eq!((first.get(), second.get()), (2, 1));
    assert_eq!(f.app_clicks.get(), 0);
}

#[test]
fn barrier_tap_dismisses_only_when_enabled() {
    let mut f = fixture();
    let sticky = f.runtime.overlay().show(ok_dialog(Rc::new(Cell::new(0))));
    f.runtime.frame().unwrap();
    click(&mut f.runtime, 10.0, 10.0);
    assert!(sticky.is_open(), "default: barrier taps do not dismiss");
    sticky.close();
    f.runtime.frame().unwrap();

    let dismissable = f
        .runtime
        .overlay()
        .show(ok_dialog(Rc::new(Cell::new(0))).dismiss_on_barrier_tap(true));
    f.runtime.frame().unwrap();
    click(&mut f.runtime, 10.0, 10.0);
    assert!(!dismissable.is_open());
}

#[test]
fn non_modal_entry_keeps_the_app_interactive() {
    let mut f = fixture();
    let panel_clicks = Rc::new(Cell::new(0));
    let counter = panel_clicks.clone();
    let handle = f.runtime.overlay().show(
        OverlaySpec::new(move || {
            let counter = counter.clone();
            Button::new("Panel").on_click(move || counter.set(counter.get() + 1))
        })
        .non_modal()
        .align(shine_gui::core::OverlayAlignment::BottomRight),
    );
    f.runtime.frame().unwrap();
    click(&mut f.runtime, 10.0, 10.0);
    assert_eq!(f.app_clicks.get(), 1, "app stays interactive");
    click(&mut f.runtime, 380.0, 280.0); // bottom-right panel button
    assert_eq!(panel_clicks.get(), 1);
    assert_eq!(f.app_clicks.get(), 1);
    handle.close();
    f.runtime.frame().unwrap();
    assert!(f.runtime.overlay_entries().is_empty());
}

#[test]
fn any_widget_works_inside_a_dialog() {
    let mut f = fixture();
    let text = TextController::new("");
    let checked = shine_gui::widgets::BoolController::new(false);
    let (t, c) = (text.clone(), checked.clone());
    f.runtime.overlay().show(OverlaySpec::new(move || {
        Column::new()
            .child(TextField::new(t.clone()))
            .child(Row::new().child(Checkbox::new(c.clone())))
    }));
    f.runtime.frame().unwrap();
    // First focusable (the TextField) is focused by the trap and receives text.
    f.runtime.handle_event(&Event::Text(TextEvent::new("hi")));
    f.runtime.frame().unwrap();
    assert_eq!(text.value(), "hi");
}

struct Capture {
    slot: Rc<RefCell<Option<OverlayController>>>,
}

impl Widget for Capture {
    fn build(&self, ctx: &mut BuildContext) -> Vec<Child> {
        *self.slot.borrow_mut() = ctx.overlay();
        Vec::new()
    }
}

#[test]
fn nested_entries_close_with_their_owner() {
    let mut f = fixture();
    let slot = Rc::new(RefCell::new(None));
    let captured = slot.clone();
    let outer = f.runtime.overlay().show(OverlaySpec::new(move || Capture {
        slot: captured.clone(),
    }));
    f.runtime.frame().unwrap();

    let inner_controller = slot
        .borrow()
        .clone()
        .expect("controller from the entry's context");
    let inner = inner_controller.show(ok_dialog(Rc::new(Cell::new(0))));
    f.runtime.frame().unwrap();
    assert_eq!(f.runtime.overlay_entries().len(), 2);

    outer.close();
    f.runtime.frame().unwrap();
    assert!(
        !inner.is_open(),
        "child entry closes when its owner entry closes"
    );
    assert!(f.runtime.overlay_entries().is_empty());
}

#[test]
fn closing_releases_subscriptions_and_runs_on_closed_once() {
    let mut f = fixture();
    let state = State::new(0_u32);
    let baseline = Rc::strong_count(&state.source());
    let closed = Rc::new(Cell::new(0));
    let watched = state.clone();
    let handle = f.runtime.overlay().show(OverlaySpec::new(move || {
        let _ = watched.get();
        Column::new()
    }));
    let flag = closed.clone();
    handle.on_closed(move || flag.set(flag.get() + 1));
    f.runtime.frame().unwrap();
    assert!(Rc::strong_count(&state.source()) > baseline);

    handle.close();
    handle.close();
    f.runtime.frame().unwrap();
    assert_eq!(closed.get(), 1);
    assert_eq!(Rc::strong_count(&state.source()), baseline);
    handle.on_closed({
        let flag = closed.clone();
        move || flag.set(flag.get() + 10)
    });
    assert_eq!(closed.get(), 11, "late on_closed runs immediately");
}

#[test]
fn entry_content_is_reactive_without_touching_the_app() {
    let mut f = fixture();
    let label = State::new(0_u32);
    let builds = Rc::new(Cell::new(0));
    let (state, counter) = (label.clone(), builds.clone());
    f.runtime.overlay().show(OverlaySpec::new(move || {
        counter.set(counter.get() + 1);
        let _ = state.get();
        Column::new()
    }));
    f.runtime.frame().unwrap();
    let app_builds = f.app_builds.get();
    label.set(1);
    f.runtime.frame().unwrap();
    assert_eq!(builds.get(), 2);
    assert_eq!(f.app_builds.get(), app_builds);
    f.tick.set(1);
    f.runtime.frame().unwrap();
    assert_eq!(builds.get(), 2, "app updates do not rebuild the dialog");
}

#[test]
fn unavailable_presentation_downgrades_to_an_overlay() {
    let mut f = fixture();
    let handle = f
        .runtime
        .overlay()
        .show(ok_dialog(Rc::new(Cell::new(0))).presentation(shine_gui::core::Presentation::Window));
    f.runtime.frame().unwrap();
    assert!(handle.was_downgraded());
    assert!(handle.is_open());
}

#[test]
fn a_controller_obtained_before_the_runtime_exists_is_adopted_by_it() {
    use shine_gui::core::Scope;
    // Mirrors `examples/dialogs.rs`: the controller is captured in callbacks built before `App::run`.
    let early = OverlayController::current(&Scope::new()).expect("pending controller");
    let ok_clicks = Rc::new(Cell::new(0));
    let handle = early.show(ok_dialog(ok_clicks.clone()));
    let mut f = fixture();
    f.runtime.frame().unwrap();
    assert!(handle.is_open());
    assert_eq!(
        f.runtime.overlay_entries().len(),
        1,
        "the queued entry opened in the new runtime"
    );
    click(&mut f.runtime, 200.0, 150.0);
    assert_eq!(ok_clicks.get(), 1);
}
