use std::rc::{Rc, Weak};

use super::{Source, Subscriber, SubscriptionId};

/// An RAII subscription that unregisters its subscriber when dropped.
#[must_use = "dropping the subscription immediately unsubscribes"]
#[non_exhaustive]
pub struct Subscription {
    source: Rc<dyn Source>,
    id: SubscriptionId,
}

impl Subscription {
    /// Subscribes `subscriber` to `source` and owns the resulting registration.
    pub fn new(source: Rc<dyn Source>, subscriber: Weak<dyn Subscriber>) -> Self {
        let id = source.subscribe(subscriber);
        Self { source, id }
    }

    /// Returns the source-local subscription identifier.
    pub fn id(&self) -> SubscriptionId {
        self.id
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        self.source.unsubscribe(self.id);
    }
}

#[cfg(test)]
mod tests {
    use std::{
        cell::Cell,
        rc::{Rc, Weak},
    };

    use super::Subscription;
    use crate::state::{Notifier, Revision, Source, Subscriber, SubscriptionId};

    struct TestSource {
        revision: Cell<Revision>,
        notifier: Notifier,
    }

    impl Source for TestSource {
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

    struct CountSubscriber(Cell<usize>);

    impl Subscriber for CountSubscriber {
        fn invalidate(&self) {
            self.0.set(self.0.get() + 1);
        }
    }

    #[test]
    fn dropping_subscription_unregisters_the_subscriber() {
        let concrete_source = Rc::new(TestSource {
            revision: Cell::new(0),
            notifier: Notifier::new(),
        });
        let source: Rc<dyn Source> = concrete_source.clone();
        let subscriber = Rc::new(CountSubscriber(Cell::new(0)));
        let subscriber_dyn: Rc<dyn Subscriber> = subscriber.clone();
        let subscription = Subscription::new(source, Rc::downgrade(&subscriber_dyn));

        drop(subscription);
        concrete_source.notifier.notify();

        assert_eq!(subscriber.0.get(), 0);
    }
}
