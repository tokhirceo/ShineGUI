use std::{
    cell::{Cell, RefCell},
    rc::Weak,
};

use super::{Subscriber, SubscriptionId, notify_subscribers};

/// Stores weak subscribers and notifies a snapshot when a source changes.
#[non_exhaustive]
pub struct Notifier {
    next_id: Cell<u64>,
    subscribers: RefCell<Vec<(SubscriptionId, Weak<dyn Subscriber>)>>,
}

impl Notifier {
    /// Creates an empty notifier.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a weak subscriber and returns its identifier.
    pub fn subscribe(&self, subscriber: Weak<dyn Subscriber>) -> SubscriptionId {
        let id = SubscriptionId::new(self.next_id.get());
        self.next_id.set(self.next_id.get().wrapping_add(1));
        self.subscribers.borrow_mut().push((id, subscriber));
        id
    }

    /// Removes the subscription with `id` if it is still registered.
    pub fn unsubscribe(&self, id: SubscriptionId) {
        self.subscribers
            .borrow_mut()
            .retain(|(candidate, _)| *candidate != id);
    }

    /// Notifies live subscribers after taking a snapshot and pruning dead ones.
    pub fn notify(&self) {
        let mut subscribers = self.subscribers.borrow_mut();
        if subscribers.is_empty() {
            return;
        }

        let mut snapshot = Vec::with_capacity(subscribers.len());
        subscribers.retain(|(_, subscriber)| {
            if let Some(subscriber) = subscriber.upgrade() {
                snapshot.push(subscriber);
                true
            } else {
                false
            }
        });
        drop(subscribers);

        notify_subscribers(snapshot);
    }

    #[cfg(test)]
    fn subscriber_count(&self) -> usize {
        self.subscribers.borrow().len()
    }
}

impl Default for Notifier {
    fn default() -> Self {
        Self {
            next_id: Cell::new(0),
            subscribers: RefCell::new(Vec::new()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
        time::Instant,
    };

    use super::Notifier;
    use crate::state::{Source, Subscriber, SubscriptionId};

    struct CallbackSubscriber(Box<dyn Fn()>);

    impl Subscriber for CallbackSubscriber {
        fn invalidate(&self) {
            (self.0)();
        }
    }

    #[test]
    fn notify_uses_a_snapshot_so_subscribers_can_unsubscribe_during_callback() {
        let notifier = Rc::new(Notifier::new());
        let source: Rc<dyn Source> = Rc::new(TestSource {
            revision: Cell::new(0),
            notifier: notifier.clone(),
        });
        let count = Rc::new(Cell::new(0));
        let subscription_slot = Rc::new(RefCell::new(None));
        let count_handle = count.clone();
        let slot_handle = subscription_slot.clone();
        let subscriber: Rc<dyn Subscriber> = Rc::new(CallbackSubscriber(Box::new(move || {
            count_handle.set(count_handle.get() + 1);
            slot_handle.borrow_mut().take();
        })));
        let subscription = crate::state::Subscription::new(source, Rc::downgrade(&subscriber));
        *subscription_slot.borrow_mut() = Some(subscription);

        notifier.notify();
        notifier.notify();

        assert_eq!(count.get(), 1);
        assert_eq!(notifier.subscriber_count(), 0);
    }

    #[test]
    fn notify_prunes_dead_weak_subscribers() {
        let notifier = Notifier::new();
        let subscriber: Rc<dyn Subscriber> = Rc::new(CallbackSubscriber(Box::new(|| {})));
        notifier.subscribe(Rc::downgrade(&subscriber));
        drop(subscriber);

        notifier.notify();

        assert_eq!(notifier.subscriber_count(), 0);
    }

    #[test]
    fn notifies_ten_thousand_subscribers() {
        let notifier = Notifier::new();
        let total = Rc::new(Cell::new(0));
        let subscribers = (0..10_000)
            .map(|_| {
                let total = total.clone();
                let subscriber: Rc<dyn Subscriber> =
                    Rc::new(CallbackSubscriber(Box::new(move || {
                        total.set(total.get() + 1);
                    })));
                notifier.subscribe(Rc::downgrade(&subscriber));
                subscriber
            })
            .collect::<Vec<_>>();

        let started = Instant::now();
        notifier.notify();
        let elapsed = started.elapsed();

        assert_eq!(total.get(), 10_000);
        eprintln!("Notifier::notify with 10,000 subscribers: {elapsed:?}");
        drop(subscribers);
    }

    struct TestSource {
        revision: Cell<u64>,
        notifier: Rc<Notifier>,
    }

    impl Source for TestSource {
        fn revision(&self) -> u64 {
            self.revision.get()
        }

        fn subscribe(&self, subscriber: std::rc::Weak<dyn Subscriber>) -> SubscriptionId {
            self.notifier.subscribe(subscriber)
        }

        fn unsubscribe(&self, id: SubscriptionId) {
            self.notifier.unsubscribe(id);
        }
    }
}
