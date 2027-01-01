//! Platform-independent source and subscription primitives.

mod batch;
mod notifier;
mod source;
mod subscription;
mod tracking;

pub use batch::batch;
pub use notifier::Notifier;
pub use source::{Revision, Source, Subscriber, SubscriptionId};
pub use subscription::Subscription;
pub use tracking::{Dependencies, deps_changed, is_tracking, report_read, track, untracked};

pub(crate) use batch::notify_subscribers;
