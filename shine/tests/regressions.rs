use std::{cell::Cell, rc::Rc};

use shine_gui::prelude::*;

fn ptr(phase: PointerPhase, x: f32, y: f32) -> Event {
    let mut event = PointerEvent::new(phase, Offset::new(x, y));
    if matches!(phase, PointerPhase::Down | PointerPhase::Up) {
        event = event.with_button(PointerButton::Left);
    }
    Event::Pointer(event)
}

fn setup(count: Rc<Cell<u32>>) -> Element {
    let callback = count.clone();
    let mut root = Element::new(
        Column::new().child(Button::new("A").on_click(move || callback.set(callback.get() + 1))),
    );
    root.set_bounds(Rect::new(0.0, 0.0, 400.0, 300.0));
    root.layout_tree(BoxConstraints::tight(Size::new(400.0, 300.0)));
    root
}

#[test]
fn regression_control_clicks_when_pointer_stays_inside() {
    let count = Rc::new(Cell::new(0));
    let mut root = setup(count.clone());

    root.dispatch_event(&ptr(PointerPhase::Move, 10.0, 10.0));
    root.dispatch_event(&ptr(PointerPhase::Down, 10.0, 10.0));
    root.dispatch_event(&ptr(PointerPhase::Up, 10.0, 10.0));

    assert_eq!(count.get(), 1);
}

#[test]
fn r1_click_after_a_one_pixel_drag_is_not_lost() {
    let count = Rc::new(Cell::new(0));
    let mut root = setup(count.clone());

    root.dispatch_event(&ptr(PointerPhase::Move, 10.0, 10.0));
    root.dispatch_event(&ptr(PointerPhase::Down, 10.0, 10.0));
    root.dispatch_event(&ptr(PointerPhase::Move, 11.0, 10.0));
    root.dispatch_event(&ptr(PointerPhase::Up, 11.0, 10.0));

    assert_eq!(count.get(), 1);
}

#[test]
fn r2_expanded_children_take_full_available_width() {
    let mut root = Element::new(
        Row::new()
            .child(
                Expanded::new().child(
                    Container::new()
                        .height(100.0)
                        .background(Color::rgb(200, 0, 0)),
                ),
            )
            .child(
                Expanded::new().child(
                    Container::new()
                        .height(100.0)
                        .background(Color::rgb(0, 0, 200)),
                ),
            ),
    );
    root.set_bounds(Rect::new(0.0, 0.0, 400.0, 300.0));
    root.layout_tree(BoxConstraints::tight(Size::new(400.0, 300.0)));

    let mut display_list = DisplayList::new();
    root.paint_tree(&mut display_list);

    let filled_widths = display_list
        .commands()
        .iter()
        .filter_map(|command| match command {
            DrawCommand::FillRect { rect, .. } => Some(rect.width),
            DrawCommand::FillRoundedRect { rect, .. } => Some(rect.width),
            _ => None,
        })
        .collect::<Vec<_>>();

    assert!(!filled_widths.is_empty());
    assert!(
        filled_widths
            .iter()
            .all(|width| (width - 200.0).abs() < 0.01)
    );
}

#[test]
fn r3_keyed_children_are_retained_after_reorder() {
    struct KeyedItem {
        key: Key,
    }

    impl Widget for KeyedItem {
        fn key(&self) -> Option<&Key> {
            Some(&self.key)
        }
    }

    struct KeyedList {
        items: State<Vec<String>>,
    }

    impl Widget for KeyedList {
        fn children(&self) -> Vec<Child> {
            self.items
                .get()
                .iter()
                .map(|label| {
                    KeyedItem {
                        key: Key::new(label.clone()),
                    }
                    .boxed()
                })
                .collect()
        }

        fn state_signals(&self) -> Vec<StateSignal> {
            vec![self.items.signal()]
        }
    }

    let items = State::new(vec!["a".to_string(), "b".to_string(), "c".to_string()]);
    let mut root = Element::new(KeyedList {
        items: items.clone(),
    });
    root.children_mut()[1].set_bounds(Rect::new(7.0, 7.0, 7.0, 7.0));

    items.update(|values| {
        values.remove(0);
    });
    root.rebuild(KeyedList {
        items: items.clone(),
    });

    assert_eq!(root.children()[0].bounds().x, 7.0);
}

#[test]
#[should_panic(expected = "State re-entrancy: set cannot run while a State value borrow is active")]
fn r4_state_set_inside_with_panics_with_a_clear_message() {
    let state = State::new(1);
    let clone = state.clone();

    state.with(|value| {
        assert_eq!(*value, 1);
        clone.set(2);
    });
}
