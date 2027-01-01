//! V2-010: background threads update UI state through `Sender<T>` (public API only).

use std::{cell::Cell, rc::Rc, thread};

use shine_gui::{
    core::{Child, Element, Size, State, Widget},
    layout::BoxConstraints,
    runtime::UiRuntime,
};

struct Label {
    state: State<u32>,
    builds: Rc<Cell<usize>>,
}

impl Widget for Label {
    fn layout(&self, constraints: BoxConstraints) -> Size {
        constraints.constrain(Size::default())
    }

    fn children(&self) -> Vec<Child> {
        self.builds.set(self.builds.get() + 1);
        let _ = self.state.get();
        Vec::new()
    }
}

fn runtime(state: &State<u32>, builds: &Rc<Cell<usize>>) -> UiRuntime {
    let mut runtime = UiRuntime::new(Element::new(Label {
        state: state.clone(),
        builds: builds.clone(),
    }));
    runtime.set_viewport(Size::new(100.0, 100.0));
    runtime.frame().unwrap();
    runtime
}

#[test]
fn thread_message_updates_state_and_rebuilds_once_per_frame() {
    let state = State::new(0);
    let builds = Rc::new(Cell::new(0));
    let mut runtime = runtime(&state, &builds);
    let target = state.clone();
    let sender = runtime.channel(move |value: u32| target.set(value));

    thread::spawn(move || {
        for value in 1..=3 {
            sender.send(value).unwrap();
        }
    })
    .join()
    .unwrap();

    runtime.frame().unwrap();
    assert_eq!(state.get(), 3);
    assert_eq!(builds.get(), 2, "three messages are one batch, one rebuild");
}

#[test]
fn senders_fail_after_the_runtime_is_dropped() {
    let state = State::new(0);
    let builds = Rc::new(Cell::new(0));
    let runtime = runtime(&state, &builds);
    let sender = runtime.channel(|_: u32| {});
    let handle = runtime.handle();
    drop(runtime);
    assert!(handle.is_closed());
    assert!(sender.send(1).is_err());
}

#[test]
fn free_function_channel_uses_the_runtime_of_this_thread() {
    let state = State::new(0);
    let builds = Rc::new(Cell::new(0));
    let mut runtime = runtime(&state, &builds);
    let target = state.clone();
    let sender = shine_gui::runtime::channel(move |value: u32| target.set(value)).unwrap();
    thread::spawn(move || sender.send(9).unwrap())
        .join()
        .unwrap();
    runtime.frame().unwrap();
    assert_eq!(state.get(), 9);
}
