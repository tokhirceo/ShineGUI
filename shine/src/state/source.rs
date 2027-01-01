use std::rc::Weak;

/// Monotonically increasing source version.
pub type Revision = u64;

/// Receives invalidation after a subscribed source changes.
///
/// Implementations must be cheap and must not assume a source borrow is held
/// while `invalidate` runs.
pub trait Subscriber {
    /// Marks the subscriber as needing validation or recomputation.
    fn invalidate(&self);
}

/// A versioned, subscribable source of changes.
///
/// Revisions must increase monotonically for each observable mutation.
/// Subscribers are weakly held, and invalidation is delivered only after the
/// source mutation is complete and its internal borrows have been released.
pub trait Source {
    /// Returns the current revision.
    fn revision(&self) -> Revision;

    /// Registers a weak subscriber and returns its source-local identifier.
    fn subscribe(&self, subscriber: Weak<dyn Subscriber>) -> SubscriptionId;

    /// Removes a previously registered subscriber.
    fn unsubscribe(&self, id: SubscriptionId);

    /// Returns a stable diagnostic label when one is available.
    fn debug_name(&self) -> &str {
        ""
    }
}

/// Identifies one subscription within its source.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[non_exhaustive]
pub struct SubscriptionId(u64);

impl SubscriptionId {
    /// Creates a source-local subscription identifier.
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// Returns the identifier's numeric value.
    pub const fn value(self) -> u64 {
        self.0
    }
}
