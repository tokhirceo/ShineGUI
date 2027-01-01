use std::{cell::RefCell, collections::HashSet, rc::Rc};

use super::Subscriber;

#[derive(Default)]
struct BatchState {
    depth: usize,
    flushing: bool,
    pending: Vec<Rc<dyn Subscriber>>,
    pending_ids: HashSet<usize>,
    seen_subscribers: Vec<Rc<dyn Subscriber>>,
}

thread_local! {
    static BATCH_STATE: RefCell<BatchState> = RefCell::new(BatchState::default());
}

/// Runs `operation` while coalescing each subscriber's invalidation to once.
///
/// Nested batches share the outer batch. Notifications are delivered after the
/// outermost operation has returned.
pub fn batch<R>(operation: impl FnOnce() -> R) -> R {
    BATCH_STATE.with(|state| state.borrow_mut().depth += 1);
    let guard = BatchGuard;
    let result = operation();
    drop(guard);
    result
}

pub(crate) fn notify_subscribers(subscribers: Vec<Rc<dyn Subscriber>>) {
    let immediate = BATCH_STATE.with(|state| {
        let mut state = state.borrow_mut();
        if state.depth == 0 && !state.flushing {
            return Some(subscribers);
        }

        for subscriber in subscribers {
            let id = Rc::as_ptr(&subscriber) as *const () as usize;
            if state.pending_ids.insert(id) {
                state.pending.push(subscriber.clone());
                state.seen_subscribers.push(subscriber);
            }
        }
        None
    });

    if let Some(subscribers) = immediate {
        for subscriber in subscribers {
            subscriber.invalidate();
        }
    }
}

struct BatchGuard;

impl Drop for BatchGuard {
    fn drop(&mut self) {
        let pending = BATCH_STATE.with(|state| {
            let mut state = state.borrow_mut();
            state.depth -= 1;
            if state.depth == 0 && !state.flushing {
                state.flushing = true;
                Some(std::mem::take(&mut state.pending))
            } else {
                None
            }
        });

        let Some(mut pending) = pending else {
            return;
        };

        loop {
            for subscriber in pending {
                subscriber.invalidate();
            }

            let next_batch = BATCH_STATE.with(|state| {
                let mut state = state.borrow_mut();
                if state.pending.is_empty() {
                    state.flushing = false;
                    state.pending_ids.clear();
                    state.seen_subscribers.clear();
                    None
                } else {
                    Some(std::mem::take(&mut state.pending))
                }
            });
            let Some(next_batch) = next_batch else {
                break;
            };
            pending = next_batch;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use super::batch;
    use crate::state::{Notifier, Subscriber};

    struct CountSubscriber(Cell<usize>);

    impl Subscriber for CountSubscriber {
        fn invalidate(&self) {
            self.0.set(self.0.get() + 1);
        }
    }

    struct ForwardSubscriber(Rc<Notifier>);

    impl Subscriber for ForwardSubscriber {
        fn invalidate(&self) {
            self.0.notify();
        }
    }

    #[test]
    fn nested_batch_notifies_a_subscriber_once() {
        let notifier = Notifier::new();
        let count = Rc::new(CountSubscriber(Cell::new(0)));
        let subscriber: Rc<dyn Subscriber> = count.clone();
        notifier.subscribe(Rc::downgrade(&subscriber));

        batch(|| {
            notifier.notify();
            batch(|| {
                notifier.notify();
                notifier.notify();
            });
        });

        assert_eq!(count.0.get(), 1);
    }

    #[test]
    fn batch_deduplicates_downstream_notifications_from_distinct_sources() {
        let first_source = Notifier::new();
        let second_source = Notifier::new();
        let downstream = Rc::new(Notifier::new());
        let count = Rc::new(CountSubscriber(Cell::new(0)));
        let count_subscriber: Rc<dyn Subscriber> = count.clone();
        downstream.subscribe(Rc::downgrade(&count_subscriber));

        let first_bridge: Rc<dyn Subscriber> = Rc::new(ForwardSubscriber(downstream.clone()));
        let second_bridge: Rc<dyn Subscriber> = Rc::new(ForwardSubscriber(downstream.clone()));
        first_source.subscribe(Rc::downgrade(&first_bridge));
        second_source.subscribe(Rc::downgrade(&second_bridge));

        batch(|| {
            first_source.notify();
            second_source.notify();
        });

        assert_eq!(count.0.get(), 1);
    }
}
