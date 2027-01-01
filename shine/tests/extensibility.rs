//! V2-015: proof that external state-management styles can be built on the public State
//! Core API alone (no crate-internal access) and still drive the UI reactively.
//!
//! The adapters here are tests, not shipped libraries (ADR-0006, STATE_EXTENSION_MODEL).

use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
    thread,
};

use shine_gui::{
    core::{BuildContext, Child, Element, Size, State, Widget},
    layout::BoxConstraints,
    runtime::UiRuntime,
    state::{
        Dependencies, Notifier, Revision, Source, Subscriber, Subscription, SubscriptionId, batch,
        deps_changed, report_read, track, untracked,
    },
    widgets::{Column, Provide},
};

// ---------------------------------------------------------------- Signals-style Memo

struct MemoInner<T> {
    compute: Box<dyn Fn() -> T>,
    cache: RefCell<Option<T>>,
    deps: RefCell<Dependencies>,
    subscriptions: RefCell<Vec<Subscription>>,
    revision: Cell<Revision>,
    stale: Cell<bool>,
    notifier: Notifier,
    me: Weak<MemoInner<T>>,
    runs: Cell<u32>,
}

#[derive(Clone)]
struct Memo<T: Clone + PartialEq + 'static>(Rc<MemoInner<T>>);

impl<T: Clone + PartialEq + 'static> Memo<T> {
    fn new(compute: impl Fn() -> T + 'static) -> Self {
        Self(Rc::new_cyclic(|me| MemoInner {
            compute: Box::new(compute),
            cache: RefCell::new(None),
            deps: RefCell::new(Vec::new()),
            subscriptions: RefCell::new(Vec::new()),
            revision: Cell::new(0),
            stale: Cell::new(true),
            notifier: Notifier::new(),
            me: me.clone(),
            runs: Cell::new(0),
        }))
    }

    fn validate(inner: &Rc<MemoInner<T>>) {
        let recompute = inner.cache.borrow().is_none()
            || (inner.stale.get() && deps_changed(&inner.deps.borrow()));
        if recompute {
            let (value, deps) = track(|| (inner.compute)());
            inner.runs.set(inner.runs.get() + 1);
            let me: Rc<dyn Subscriber> = inner.clone();
            *inner.subscriptions.borrow_mut() = deps
                .iter()
                .map(|(source, _)| Subscription::new(source.clone(), Rc::downgrade(&me)))
                .collect();
            *inner.deps.borrow_mut() = deps;
            if inner.cache.borrow().as_ref() != Some(&value) {
                *inner.cache.borrow_mut() = Some(value);
                inner.revision.set(inner.revision.get() + 1);
            }
        }
        let refreshed: Dependencies = inner
            .deps
            .borrow()
            .iter()
            .map(|(source, _)| (source.clone(), source.revision()))
            .collect();
        *inner.deps.borrow_mut() = refreshed;
        inner.stale.set(false);
    }

    fn get(&self) -> T {
        report_read(self.0.clone());
        Self::validate(&self.0);
        self.0.cache.borrow().clone().expect("memo computed")
    }

    fn runs(&self) -> u32 {
        self.0.runs.get()
    }
}

impl<T: Clone + PartialEq + 'static> Subscriber for MemoInner<T> {
    fn invalidate(&self) {
        if !self.stale.replace(true) {
            self.notifier.notify();
        }
    }
}

impl<T: Clone + PartialEq + 'static> Source for MemoInner<T> {
    fn revision(&self) -> Revision {
        if let Some(me) = self.me.upgrade() {
            Memo::<T>::validate(&me);
        }
        self.revision.get()
    }
    fn subscribe(&self, subscriber: Weak<dyn Subscriber>) -> SubscriptionId {
        self.notifier.subscribe(subscriber)
    }
    fn unsubscribe(&self, id: SubscriptionId) {
        self.notifier.unsubscribe(id);
    }
}

// ---------------------------------------------------------------- UI helpers

struct Display<R: Fn() -> String + 'static> {
    read: R,
    builds: Rc<Cell<u32>>,
    shown: Rc<RefCell<String>>,
}

impl<R: Fn() -> String + 'static> Widget for Display<R> {
    fn layout(&self, constraints: BoxConstraints) -> Size {
        constraints.constrain(Size::default())
    }

    fn children(&self) -> Vec<Child> {
        self.builds.set(self.builds.get() + 1);
        *self.shown.borrow_mut() = (self.read)();
        Vec::new()
    }
}

fn runtime(root: impl Widget + 'static) -> UiRuntime {
    let mut runtime = UiRuntime::new(Element::new(root));
    runtime.set_viewport(Size::new(100.0, 100.0));
    runtime.frame().unwrap();
    runtime
}

fn probe<R: Fn() -> String + 'static>(read: R) -> (Display<R>, Rc<Cell<u32>>, Rc<RefCell<String>>) {
    let (builds, shown) = (Rc::new(Cell::new(0)), Rc::new(RefCell::new(String::new())));
    (
        Display {
            read,
            builds: builds.clone(),
            shown: shown.clone(),
        },
        builds,
        shown,
    )
}

// ---------------------------------------------------------------- tests

#[test]
fn signals_memo_is_glitch_free_cuts_off_and_cleans_up() {
    let count = State::new(1_i32);
    let baseline = Rc::strong_count(&count.source());
    let c = count.clone();
    let double = Memo::new(move || c.get() * 2);
    let d = double.clone();
    let parity = Memo::new(move || d.get() % 2); // always 0: downstream cutoff
    let p = parity.clone();
    let label = Memo::new(move || format!("parity {}", p.get()));

    let l = label.clone();
    let (widget, builds, shown) = probe(move || l.get());
    let mut runtime = runtime(Column::new().child(widget));
    assert_eq!(*shown.borrow(), "parity 0");

    count.set(5);
    runtime.frame().unwrap();
    assert_eq!(
        builds.get(),
        1,
        "equality cutoff: the derived value did not change"
    );
    assert_eq!(
        double.runs(),
        2,
        "each derived node recomputed once per change"
    );
    assert_eq!(label.runs(), 1);

    drop(runtime);
    drop((label, parity, double));
    assert_eq!(
        Rc::strong_count(&count.source()),
        baseline,
        "no subscription outlives its owners"
    );
}

#[test]
fn redux_style_store_with_selector_updates_only_when_the_selection_changes() {
    #[derive(Clone, PartialEq)]
    struct AppState {
        count: i32,
        name: &'static str,
    }
    enum Action {
        Increment,
        Rename(&'static str),
    }
    struct Store {
        state: State<AppState>,
    }
    impl Store {
        fn dispatch(&self, action: Action) {
            let next = {
                let mut next = untracked(|| self.state.get());
                match action {
                    Action::Increment => next.count += 1,
                    Action::Rename(name) => next.name = name,
                }
                next
            };
            self.state.set(next);
        }
    }

    let store = Store {
        state: State::new(AppState {
            count: 0,
            name: "a",
        }),
    };
    let state = store.state.clone();
    let count = Memo::new(move || state.get().count); // selector
    let (widget, builds, shown) = probe({
        let count = count.clone();
        move || format!("count={}", count.get())
    });
    let mut runtime = runtime(widget);
    store.dispatch(Action::Rename("b"));
    runtime.frame().unwrap();
    assert_eq!(builds.get(), 1, "an unrelated field changed: no rebuild");
    store.dispatch(Action::Increment);
    runtime.frame().unwrap();
    assert_eq!((builds.get(), shown.borrow().as_str()), (2, "count=1"));
}

#[test]
fn bloc_style_events_from_any_thread_reduce_on_the_ui_thread() {
    enum Event {
        Add(u32),
    }
    let total = State::new(0_u32);
    let (widget, _, shown) = {
        let total = total.clone();
        probe(move || format!("total={}", total.get()))
    };
    let mut runtime = runtime(widget);
    let state = total.clone();
    let events = runtime.channel(move |event: Event| {
        let Event::Add(amount) = event;
        state.set(untracked(|| state.get()) + amount); // the reducer, on the UI thread
    });
    let workers: Vec<_> = (1..=4)
        .map(|n| {
            let events = events.clone();
            thread::spawn(move || events.send(Event::Add(n)).unwrap())
        })
        .collect();
    for worker in workers {
        worker.join().unwrap();
    }
    runtime.frame().unwrap();
    assert_eq!(*shown.borrow(), "total=10");
}

#[test]
fn provider_style_inherited_state_is_found_and_watched_by_descendants() {
    let theme_name = State::new(String::from("light"));
    struct Consumer {
        shown: Rc<RefCell<String>>,
        builds: Rc<Cell<u32>>,
    }
    impl Widget for Consumer {
        fn build(&self, ctx: &mut BuildContext) -> Vec<Child> {
            self.builds.set(self.builds.get() + 1);
            *self.shown.borrow_mut() = ctx.watch_inherited::<String>().unwrap_or_default();
            Vec::new()
        }
    }
    let (shown, builds) = (Rc::new(RefCell::new(String::new())), Rc::new(Cell::new(0)));
    let mut runtime = runtime(Provide::new(theme_name.clone()).child(Consumer {
        shown: shown.clone(),
        builds: builds.clone(),
    }));
    assert_eq!(*shown.borrow(), "light");
    batch(|| {
        theme_name.set("dark".into());
        theme_name.set("darker".into());
    });
    runtime.frame().unwrap();
    assert_eq!(
        (builds.get(), shown.borrow().as_str()),
        (2, "darker"),
        "batched updates rebuild once"
    );
}

#[test]
fn different_paradigms_compose_on_one_graph() {
    // A Memo (signals) derived from a State owned by a bloc-like holder, shown by the UI.
    let level = State::new(1_u32);
    let source = level.clone();
    let doubled = Memo::new(move || source.get() * 2);
    let d = doubled.clone();
    let (widget, builds, shown) = probe(move || format!("{}", d.get()));
    let mut runtime = runtime(widget);
    level.set(21);
    runtime.frame().unwrap();
    assert_eq!((*shown.borrow()).clone(), "42");
    assert_eq!(builds.get(), 2);
}
