//! V2-004 acceptance: interaction state lives with the element, so building a brand-new widget
//! description on every rebuild does not lose focus.

use std::{cell::Cell, rc::Rc};

use shine_gui::{
    core::{Child, Element, Size, State, Widget},
    events::{ElementState, Event, Key, KeyEvent, NamedKey},
    runtime::UiRuntime,
    widgets::Button,
};

struct FreshButtonEveryBuild {
    tick: State<u32>,
    clicks: Rc<Cell<u32>>,
}

impl Widget for FreshButtonEveryBuild {
    fn children(&self) -> Vec<Child> {
        let _ = self.tick.get();
        let clicks = self.clicks.clone();
        // A brand-new Button description on every rebuild.
        vec![Box::new(
            Button::new("Go").on_click(move || clicks.set(clicks.get() + 1)),
        )]
    }
}

fn tap(runtime: &mut UiRuntime, key: NamedKey) {
    for state in [ElementState::Pressed, ElementState::Released] {
        runtime.handle_event(&Event::Key(KeyEvent::new(Key::Named(key), state)));
    }
    runtime.frame().unwrap();
}

#[test]
fn focus_survives_rebuilds_that_create_new_widget_instances() {
    let tick = State::new(0);
    let clicks = Rc::new(Cell::new(0));
    let mut runtime = UiRuntime::new(Element::new(FreshButtonEveryBuild {
        tick: tick.clone(),
        clicks: clicks.clone(),
    }));
    runtime.set_viewport(Size::new(300.0, 200.0));
    runtime.frame().unwrap();

    assert!(runtime.focus_next());
    for round in 1..=3 {
        tick.set(round);
        runtime.frame().unwrap();
        tap(&mut runtime, NamedKey::Enter);
        assert_eq!(
            clicks.get(),
            round,
            "the rebuilt button is still focused (round {round})"
        );
    }
}
