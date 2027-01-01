//! Shared mutable state backed by the public source protocol.

use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};

use crate::state::{Notifier, Revision, Source, Subscriber, SubscriptionId};

struct StateInner<T> {
    value: RefCell<T>,
    revision: Cell<Revision>,
    notifier: Notifier,
}

impl<T> StateInner<T> {
    fn mark_changed(&self) {
        self.revision.set(self.revision.get().wrapping_add(1));
        self.notifier.notify();
    }
}

impl<T> Source for StateInner<T> {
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

/// A cloneable handle to shared UI state.
#[non_exhaustive]
pub struct State<T> {
    inner: Rc<StateInner<T>>,
}

impl<T> State<T> {
    /// Creates state with an initial value.
    pub fn new(value: T) -> Self {
        let inner = Rc::new(StateInner {
            value: RefCell::new(value),
            revision: Cell::new(0),
            notifier: Notifier::new(),
        });
        Self { inner }
    }

    /// Replaces the current value and notifies subscribers after the write.
    pub fn set(&self, value: T) {
        let mut current = self.inner.value.try_borrow_mut().unwrap_or_else(|_| {
            panic!("State re-entrancy: set cannot run while a State value borrow is active")
        });
        *current = value;
        drop(current);
        self.inner.mark_changed();
    }

    /// Mutates the current value and notifies subscribers after the mutation.
    pub fn update<R>(&self, update: impl FnOnce(&mut T) -> R) -> R {
        let result = {
            let mut current = self.inner.value.try_borrow_mut().unwrap_or_else(|_| {
                panic!("State re-entrancy: update cannot run while a State value borrow is active")
            });
            update(&mut current)
        };
        self.inner.mark_changed();
        result
    }
}

impl<T: PartialEq + 'static> State<T> {
    /// Replaces the current value only when it differs from the existing value.
    pub fn set_if_changed(&self, value: T) -> bool {
        if self.with(|current| current == &value) {
            return false;
        }
        self.set(value);
        true
    }
}

impl<T: 'static> State<T> {
    /// Reads the current value without exposing an internal borrow guard.
    ///
    /// Inside a tracking scope (such as a widget build) the read is recorded as a
    /// dependency of that scope.
    pub fn with<R>(&self, read: impl FnOnce(&T) -> R) -> R {
        if crate::state::is_tracking() {
            crate::state::report_read(self.inner.clone());
        }
        read(&self.inner.value.borrow())
    }

    /// Returns the signal widgets use to expose this state to an `Element`.
    pub fn signal(&self) -> StateSignal {
        StateSignal {
            source: self.inner.clone(),
        }
    }

    /// Returns this state as a type-erased subscribable source.
    pub fn source(&self) -> Rc<dyn Source> {
        self.inner.clone()
    }
}

impl<T: Clone + 'static> State<T> {
    /// Returns a clone of the current value.
    pub fn get(&self) -> T {
        self.with(Clone::clone)
    }
}

impl<T> Clone for State<T> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

/// A compatibility wrapper around a subscribable source revision.
#[derive(Clone)]
#[non_exhaustive]
pub struct StateSignal {
    source: Rc<dyn Source>,
}

impl StateSignal {
    pub(crate) fn revision(&self) -> Revision {
        self.source.revision()
    }

    pub(crate) fn source(&self) -> Rc<dyn Source> {
        self.source.clone()
    }
}

impl Default for StateSignal {
    fn default() -> Self {
        Self {
            source: Rc::new(StandaloneSignalSource::default()),
        }
    }
}

impl std::fmt::Debug for StateSignal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("StateSignal")
            .field("revision", &self.revision())
            .finish()
    }
}

impl Source for StateSignal {
    fn revision(&self) -> Revision {
        self.source.revision()
    }

    fn subscribe(&self, subscriber: Weak<dyn Subscriber>) -> SubscriptionId {
        self.source.subscribe(subscriber)
    }

    fn unsubscribe(&self, id: SubscriptionId) {
        self.source.unsubscribe(id);
    }

    fn debug_name(&self) -> &str {
        self.source.debug_name()
    }
}

#[derive(Default)]
struct StandaloneSignalSource {
    revision: Cell<Revision>,
    notifier: Notifier,
}

impl Source for StandaloneSignalSource {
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

#[cfg(test)]
mod tests {
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
    };

    use super::State;
    use crate::state::Subscriber;

    struct CallbackSubscriber(RefCell<Box<dyn FnMut()>>);

    impl Subscriber for CallbackSubscriber {
        fn invalidate(&self) {
            (self.0.borrow_mut())();
        }
    }

    #[test]
    #[should_panic(
        expected = "State re-entrancy: set cannot run while a State value borrow is active"
    )]
    fn set_inside_with_panics_with_a_clear_message() {
        let state = State::new(1);
        let nested = state.clone();

        state.with(|value| {
            assert_eq!(*value, 1);
            nested.set(2);
        });
    }

    #[test]
    fn cloned_handles_share_values_and_invalidation() {
        let state = State::new(1);
        let clone = state.clone();
        let signal = state.signal();

        clone.set(2);

        assert_eq!(state.get(), 2);
        assert_eq!(signal.revision(), 1);
    }

    #[test]
    fn update_mutates_before_notifying_subscribers() {
        let state = State::new(1);
        let observed = Rc::new(Cell::new(0));
        let observed_in_callback = observed.clone();
        let state_in_callback = state.clone();
        let subscriber: Rc<dyn Subscriber> =
            Rc::new(CallbackSubscriber(RefCell::new(Box::new(move || {
                observed_in_callback.set(state_in_callback.get())
            }))));
        let source = state.source();
        source.subscribe(Rc::downgrade(&subscriber));

        state.update(|value| *value = 7);

        assert_eq!(observed.get(), 7);
        assert_eq!(source.revision(), 1);
    }

    #[test]
    fn set_if_changed_skips_revision_and_notification_for_equal_values() {
        let state = State::new(String::from("same"));
        let source = state.source();
        let revision = source.revision();

        assert!(!state.set_if_changed(String::from("same")));
        assert_eq!(source.revision(), revision);
        assert!(state.set_if_changed(String::from("changed")));
        assert_eq!(state.get(), "changed");
        assert_eq!(source.revision(), revision + 1);
    }
}
