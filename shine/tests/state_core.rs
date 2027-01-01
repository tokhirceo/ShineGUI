use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use shine_gui::prelude::{
    Notifier, Revision, Source, State, Subscriber, Subscription, SubscriptionId, batch,
};

struct Memo {
    dependencies: Vec<Rc<dyn Source>>,
    subscriptions: RefCell<Vec<Subscription>>,
    compute: Box<dyn Fn() -> i32>,
    value: Cell<i32>,
    revision: Cell<Revision>,
    dirty: Cell<bool>,
    notifier: Notifier,
}

impl Memo {
    fn new(dependencies: Vec<Rc<dyn Source>>, compute: impl Fn() -> i32 + 'static) -> Rc<Self> {
        let value = compute();
        let memo = Rc::new(Self {
            dependencies,
            subscriptions: RefCell::new(Vec::new()),
            compute: Box::new(compute),
            value: Cell::new(value),
            revision: Cell::new(0),
            dirty: Cell::new(false),
            notifier: Notifier::new(),
        });
        let subscriber: Rc<dyn Subscriber> = memo.clone();
        let subscriptions = memo
            .dependencies
            .iter()
            .map(|source| Subscription::new(source.clone(), Rc::downgrade(&subscriber)))
            .collect();
        *memo.subscriptions.borrow_mut() = subscriptions;
        memo
    }

    fn value(&self) -> i32 {
        if self.dirty.replace(false) {
            let next = (self.compute)();
            if next != self.value.get() {
                self.value.set(next);
                self.revision.set(self.revision.get().wrapping_add(1));
            }
        }
        self.value.get()
    }
}

impl Subscriber for Memo {
    fn invalidate(&self) {
        if !self.dirty.replace(true) {
            self.notifier.notify();
        }
    }
}

impl Source for Memo {
    fn revision(&self) -> Revision {
        let _ = self.value();
        self.revision.get()
    }

    fn subscribe(&self, subscriber: std::rc::Weak<dyn Subscriber>) -> SubscriptionId {
        self.notifier.subscribe(subscriber)
    }

    fn unsubscribe(&self, id: SubscriptionId) {
        self.notifier.unsubscribe(id);
    }
}

struct DynamicMemo {
    owner: std::rc::Weak<DynamicMemo>,
    selector: State<bool>,
    left: State<i32>,
    right: State<i32>,
    subscriptions: RefCell<Vec<Subscription>>,
    value: Cell<i32>,
    revision: Cell<Revision>,
    dirty: Cell<bool>,
    notifier: Notifier,
}

impl DynamicMemo {
    fn new(selector: State<bool>, left: State<i32>, right: State<i32>) -> Rc<Self> {
        let initial_value = if selector.get() {
            right.get()
        } else {
            left.get()
        };
        let memo = Rc::new_cyclic(|owner| Self {
            owner: owner.clone(),
            selector,
            left,
            right,
            subscriptions: RefCell::new(Vec::new()),
            value: Cell::new(initial_value),
            revision: Cell::new(0),
            dirty: Cell::new(false),
            notifier: Notifier::new(),
        });
        memo.subscribe_to_selected_sources();
        memo
    }

    fn subscribe_to_selected_sources(&self) {
        let Some(owner) = self.owner.upgrade() else {
            return;
        };
        let subscriber: Rc<dyn Subscriber> = owner;
        let selected_source = if self.selector.get() {
            self.right.source()
        } else {
            self.left.source()
        };
        let subscriptions = vec![
            Subscription::new(self.selector.source(), Rc::downgrade(&subscriber)),
            Subscription::new(selected_source, Rc::downgrade(&subscriber)),
        ];
        *self.subscriptions.borrow_mut() = subscriptions;
    }

    fn value(&self) -> i32 {
        if self.dirty.replace(false) {
            let next = if self.selector.get() {
                self.right.get()
            } else {
                self.left.get()
            };
            if next != self.value.get() {
                self.value.set(next);
                self.revision.set(self.revision.get().wrapping_add(1));
            }
            self.subscribe_to_selected_sources();
        }
        self.value.get()
    }
}

impl Subscriber for DynamicMemo {
    fn invalidate(&self) {
        if !self.dirty.replace(true) {
            self.notifier.notify();
        }
    }
}

impl Source for DynamicMemo {
    fn revision(&self) -> Revision {
        let _ = self.value();
        self.revision.get()
    }

    fn subscribe(&self, subscriber: std::rc::Weak<dyn Subscriber>) -> SubscriptionId {
        self.notifier.subscribe(subscriber)
    }

    fn unsubscribe(&self, id: SubscriptionId) {
        self.notifier.unsubscribe(id);
    }
}

struct Store {
    value: State<Vec<i32>>,
}

impl Store {
    fn dispatch(&self, value: i32) {
        batch(|| self.value.update(|values| values.push(value)));
    }
}

struct CountSubscriber(Cell<usize>);

impl Subscriber for CountSubscriber {
    fn invalidate(&self) {
        self.0.set(self.0.get() + 1);
    }
}

#[test]
fn public_state_sources_compose_into_a_batched_diamond_memo() {
    let source = State::new(1);
    let left_state = source.clone();
    let left = Memo::new(vec![source.source()], move || left_state.get() * 2);
    let right_state = source.clone();
    let right = Memo::new(vec![source.source()], move || right_state.get() * 3);

    let left_memo = left.clone();
    let right_memo = right.clone();
    let sum = Memo::new(
        vec![
            left.clone() as Rc<dyn Source>,
            right.clone() as Rc<dyn Source>,
        ],
        move || left_memo.value() + right_memo.value(),
    );

    let changes = Rc::new(CountSubscriber(Cell::new(0)));
    let changes_subscriber: Rc<dyn Subscriber> = changes.clone();
    let _subscription = Subscription::new(
        sum.clone() as Rc<dyn Source>,
        Rc::downgrade(&changes_subscriber),
    );

    batch(|| {
        source.set(2);
        source.set(3);
    });

    assert_eq!(sum.value(), 15);
    assert_eq!(sum.revision(), 1);
    assert_eq!(changes.0.get(), 1);
}

#[test]
fn public_state_set_if_changed_provides_equality_cutoff() {
    let source = State::new(4);
    let memo_source = source.clone();
    let memo = Memo::new(vec![source.source()], move || memo_source.get() % 2);
    let changes = Rc::new(CountSubscriber(Cell::new(0)));
    let changes_subscriber: Rc<dyn Subscriber> = changes.clone();
    let _subscription = Subscription::new(
        memo.clone() as Rc<dyn Source>,
        Rc::downgrade(&changes_subscriber),
    );

    source.set(6);
    assert_eq!(memo.value(), 0);
    assert_eq!(memo.revision(), 0);
    assert_eq!(changes.0.get(), 1);

    assert!(!source.set_if_changed(6));
    assert_eq!(changes.0.get(), 1);
}

#[test]
fn public_source_subscription_does_not_keep_subscriber_alive() {
    let source = State::new(1);
    let weak_source = source.source();
    let changes = Rc::new(CountSubscriber(Cell::new(0)));
    let changes_subscriber: Rc<dyn Subscriber> = changes.clone();
    let subscription = Subscription::new(weak_source, Rc::downgrade(&changes_subscriber));
    drop(changes_subscriber);
    drop(changes);

    source.set(2);
    drop(subscription);
    assert_eq!(source.get(), 2);
}

#[test]
fn dropping_public_memo_releases_its_source_handles() {
    let state = State::new(5);
    let source = state.source();
    let source_strong_count = Rc::strong_count(&source);
    let memo_state = state.clone();
    let memo = Memo::new(vec![source.clone()], move || memo_state.get());
    let weak_memo = Rc::downgrade(&memo);

    drop(memo);

    assert!(weak_memo.upgrade().is_none());
    assert_eq!(Rc::strong_count(&source), source_strong_count);
}

#[test]
fn public_memo_replaces_dynamic_dependencies_after_recompute() {
    let selector = State::new(false);
    let left = State::new(3);
    let right = State::new(8);
    let memo = DynamicMemo::new(selector.clone(), left.clone(), right.clone());
    let changes = Rc::new(CountSubscriber(Cell::new(0)));
    let changes_subscriber: Rc<dyn Subscriber> = changes.clone();
    let _subscription = Subscription::new(
        memo.clone() as Rc<dyn Source>,
        Rc::downgrade(&changes_subscriber),
    );

    selector.set(true);
    assert_eq!(memo.value(), 8);
    let after_switch = changes.0.get();
    left.set(5);
    assert_eq!(changes.0.get(), after_switch);
    right.set(9);

    assert_eq!(memo.value(), 9);
    assert_eq!(changes.0.get(), after_switch + 1);
}

#[test]
fn public_state_and_batch_support_a_small_store_adapter() {
    let store = Store {
        value: State::new(Vec::new()),
    };
    let notifications = Rc::new(CountSubscriber(Cell::new(0)));
    let subscriber: Rc<dyn Subscriber> = notifications.clone();
    let _subscription = Subscription::new(store.value.source(), Rc::downgrade(&subscriber));

    batch(|| {
        store.dispatch(10);
        store.dispatch(20);
        store.dispatch(30);
    });

    assert_eq!(store.value.get(), vec![10, 20, 30]);
    assert_eq!(notifications.0.get(), 1);
}
