//! V2-008: automatic dependency tracking, granular rebuild and equality cutoff (public API only).

use std::{
    cell::Cell,
    rc::{Rc, Weak},
};

use shine_gui::{
    core::{BuildContext, Child, Element, Size, State, Widget},
    layout::BoxConstraints,
    runtime::UiRuntime,
    state::{Notifier, Revision, Source, Subscriber, SubscriptionId},
    widgets::Column,
};

struct Counter {
    value: State<i32>,
    builds: Rc<Cell<usize>>,
}

impl Widget for Counter {
    fn layout(&self, constraints: BoxConstraints) -> Size {
        constraints.constrain(Size::default())
    }

    // Note: no `state_signals()` — the read below is tracked automatically.
    fn children(&self) -> Vec<Child> {
        self.builds.set(self.builds.get() + 1);
        let _ = self.value.get();
        Vec::new()
    }
}

fn run_frame(runtime: &mut UiRuntime) {
    runtime.frame().unwrap();
}

fn runtime_for(root: impl Widget + 'static) -> UiRuntime {
    let mut runtime = UiRuntime::new(Element::new(root));
    runtime.set_viewport(Size::new(200.0, 200.0));
    run_frame(&mut runtime);
    runtime
}

#[test]
fn reads_in_children_subscribe_the_element_without_state_signals() {
    let (a, b) = (State::new(0), State::new(0));
    let (a_builds, b_builds) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let mut runtime = runtime_for(
        Column::new()
            .child(Counter {
                value: a.clone(),
                builds: a_builds.clone(),
            })
            .child(Counter {
                value: b.clone(),
                builds: b_builds.clone(),
            }),
    );
    a.set(1);
    run_frame(&mut runtime);
    assert_eq!((a_builds.get(), b_builds.get()), (2, 1));
    b.set(1);
    run_frame(&mut runtime);
    assert_eq!((a_builds.get(), b_builds.get()), (2, 2));
}

struct Switcher {
    flag: State<bool>,
    x: State<i32>,
    y: State<i32>,
    builds: Rc<Cell<usize>>,
}

impl Widget for Switcher {
    fn build(&self, ctx: &mut BuildContext) -> Vec<Child> {
        self.builds.set(self.builds.get() + 1);
        if ctx.watch(&self.flag) {
            let _ = ctx.watch(&self.x);
        } else {
            let _ = ctx.watch(&self.y);
        }
        Vec::new()
    }
}

#[test]
fn dependencies_are_dynamic() {
    let (flag, x, y) = (State::new(true), State::new(0), State::new(0));
    let builds = Rc::new(Cell::new(0));
    let mut runtime = runtime_for(Switcher {
        flag: flag.clone(),
        x: x.clone(),
        y: y.clone(),
        builds: builds.clone(),
    });
    y.set(1); // not a dependency yet
    run_frame(&mut runtime);
    assert_eq!(builds.get(), 1);
    flag.set(false);
    run_frame(&mut runtime);
    assert_eq!(builds.get(), 2);
    x.set(5); // no longer a dependency
    run_frame(&mut runtime);
    assert_eq!(builds.get(), 2);
    y.set(2);
    run_frame(&mut runtime);
    assert_eq!(builds.get(), 3);
}

struct Untracked {
    state: State<i32>,
    builds: Rc<Cell<usize>>,
}

impl Widget for Untracked {
    fn build(&self, ctx: &mut BuildContext) -> Vec<Child> {
        self.builds.set(self.builds.get() + 1);
        let _ = ctx.untracked(|| self.state.get());
        Vec::new()
    }
}

#[test]
fn untracked_reads_do_not_subscribe() {
    let state = State::new(0);
    let builds = Rc::new(Cell::new(0));
    let mut runtime = runtime_for(Untracked {
        state: state.clone(),
        builds: builds.clone(),
    });
    state.set(1);
    run_frame(&mut runtime);
    assert_eq!(builds.get(), 1);
}

/// A derived-style source that can notify without changing its revision (equality cutoff).
struct Gate {
    revision: Cell<Revision>,
    notifier: Notifier,
}

impl Source for Gate {
    fn revision(&self) -> Revision {
        self.revision.get()
    }
    fn subscribe(&self, subscriber: Weak<dyn Subscriber>) -> SubscriptionId {
        self.notifier.subscribe(subscriber)
    }
    fn unsubscribe(&self, id: SubscriptionId) {
        self.notifier.unsubscribe(id);
    }
}

struct WatchGate {
    gate: Rc<Gate>,
    builds: Rc<Cell<usize>>,
}

impl Widget for WatchGate {
    fn build(&self, ctx: &mut BuildContext) -> Vec<Child> {
        self.builds.set(self.builds.get() + 1);
        ctx.watch_source(self.gate.clone());
        Vec::new()
    }
}

#[test]
fn unchanged_revision_cuts_off_the_rebuild() {
    let gate = Rc::new(Gate {
        revision: Cell::new(0),
        notifier: Notifier::new(),
    });
    let builds = Rc::new(Cell::new(0));
    let mut runtime = runtime_for(WatchGate {
        gate: gate.clone(),
        builds: builds.clone(),
    });
    gate.notifier.notify(); // dirty, but revision unchanged → cutoff
    run_frame(&mut runtime);
    assert_eq!(builds.get(), 1);
    gate.revision.set(1);
    gate.notifier.notify();
    run_frame(&mut runtime);
    assert_eq!(builds.get(), 2);
}

#[test]
fn unmount_releases_subscriptions() {
    let state = State::new(0);
    let baseline = Rc::strong_count(&state.source());
    let builds = Rc::new(Cell::new(0));
    let runtime = runtime_for(Counter {
        value: state.clone(),
        builds,
    });
    assert!(Rc::strong_count(&state.source()) > baseline);
    drop(runtime);
    assert_eq!(Rc::strong_count(&state.source()), baseline);
}

struct Stable {
    id: u32,
    builds: Rc<Cell<usize>>,
}

impl Widget for Stable {
    fn layout(&self, constraints: BoxConstraints) -> Size {
        constraints.constrain(Size::default())
    }

    fn children(&self) -> Vec<Child> {
        self.builds.set(self.builds.get() + 1);
        Vec::new()
    }
    fn should_update(&self, old: &dyn Widget) -> bool {
        (old as &dyn std::any::Any)
            .downcast_ref::<Stable>()
            .is_none_or(|old| old.id != self.id)
    }
}

struct Parent {
    tick: State<u32>,
    child_id: u32,
    child_builds: Rc<Cell<usize>>,
}

impl Widget for Parent {
    fn children(&self) -> Vec<Child> {
        let _ = self.tick.get();
        vec![Box::new(Stable {
            id: self.child_id,
            builds: self.child_builds.clone(),
        })]
    }
}

#[test]
fn should_update_false_skips_the_child_subtree() {
    let tick = State::new(0);
    let child_builds = Rc::new(Cell::new(0));
    let mut element = Element::new(Parent {
        tick: tick.clone(),
        child_id: 1,
        child_builds: child_builds.clone(),
    });
    assert_eq!(child_builds.get(), 1);
    element.rebuild(Parent {
        tick: tick.clone(),
        child_id: 1,
        child_builds: child_builds.clone(),
    });
    assert_eq!(
        child_builds.get(),
        1,
        "identical child description is skipped"
    );
    element.rebuild(Parent {
        tick,
        child_id: 2,
        child_builds: child_builds.clone(),
    });
    assert_eq!(child_builds.get(), 2);
}

#[test]
fn one_dirty_leaf_in_a_large_tree_rebuilds_only_that_leaf() {
    let states: Vec<_> = (0..1000).map(|_| State::new(0)).collect();
    let builds: Vec<_> = (0..1000).map(|_| Rc::new(Cell::new(0))).collect();
    let mut column = Column::new();
    for (state, count) in states.iter().zip(&builds) {
        column = column.child(Counter {
            value: state.clone(),
            builds: count.clone(),
        });
    }
    let mut runtime = runtime_for(column);
    states[417].set(1);
    run_frame(&mut runtime);
    let rebuilt: usize = builds.iter().map(|count| count.get() - 1).sum();
    assert_eq!(rebuilt, 1);
    assert_eq!(builds[417].get(), 2);
}
