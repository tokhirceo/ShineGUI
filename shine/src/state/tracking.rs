//! Automatic dependency tracking for reads performed inside a tracking scope.

use std::{cell::RefCell, rc::Rc};

use super::{Revision, Source};

/// Sources read during a tracking scope together with the revision seen at read time.
pub type Dependencies = Vec<(Rc<dyn Source>, Revision)>;

thread_local! {
    // `Some` frames collect reads; `None` frames (from `untracked`) hide reads from outer scopes.
    static TRACKER: RefCell<Vec<Option<Dependencies>>> = const { RefCell::new(Vec::new()) };
}

struct FrameGuard {
    collected: Option<Dependencies>,
    armed: bool,
}

impl FrameGuard {
    fn push(frame: Option<Dependencies>) -> Self {
        TRACKER.with(|tracker| tracker.borrow_mut().push(frame));
        Self {
            collected: None,
            armed: true,
        }
    }

    fn finish(mut self) -> Option<Dependencies> {
        self.armed = false;
        TRACKER.with(|tracker| tracker.borrow_mut().pop().flatten())
    }
}

impl Drop for FrameGuard {
    fn drop(&mut self) {
        if self.armed {
            // Unwinding: keep the stack balanced.
            let _ = TRACKER.with(|tracker| tracker.borrow_mut().pop());
            let _ = self.collected.take();
        }
    }
}

/// Runs `f` and returns its result together with every [`Source`] reported by
/// [`report_read`] while it ran.
pub fn track<R>(f: impl FnOnce() -> R) -> (R, Dependencies) {
    let guard = FrameGuard::push(Some(Vec::new()));
    let result = f();
    let dependencies = guard.finish().unwrap_or_default();
    (result, dependencies)
}

/// Runs `f` without recording reads in any enclosing tracking scope.
pub fn untracked<R>(f: impl FnOnce() -> R) -> R {
    let guard = FrameGuard::push(None);
    let result = f();
    let _ = guard.finish();
    result
}

/// Returns whether reads are currently being recorded.
pub fn is_tracking() -> bool {
    TRACKER.with(|tracker| matches!(tracker.borrow().last(), Some(Some(_))))
}

/// Records that `source` was read by the innermost tracking scope, if any.
pub fn report_read(source: Rc<dyn Source>) {
    if !is_tracking() {
        return;
    }
    let revision = source.revision();
    TRACKER.with(|tracker| {
        if let Some(Some(dependencies)) = tracker.borrow_mut().last_mut()
            && !dependencies
                .iter()
                .any(|(existing, _)| Rc::ptr_eq(existing, &source))
        {
            dependencies.push((source, revision));
        }
    });
}

/// Returns whether any dependency's current revision differs from the recorded one.
pub fn deps_changed(dependencies: &Dependencies) -> bool {
    dependencies
        .iter()
        .any(|(source, revision)| source.revision() != *revision)
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Weak};

    use super::*;
    use crate::state::{Notifier, Subscriber, SubscriptionId};

    struct Probe {
        revision: Cell<Revision>,
        notifier: Notifier,
    }

    impl Source for Probe {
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

    fn probe() -> Rc<Probe> {
        Rc::new(Probe {
            revision: Cell::new(0),
            notifier: Notifier::new(),
        })
    }

    #[test]
    fn track_collects_unique_reads_and_untracked_hides_them() {
        let a = probe();
        let b = probe();
        let (_, deps) = track(|| {
            report_read(a.clone());
            report_read(a.clone());
            untracked(|| report_read(b.clone()));
        });
        assert_eq!(deps.len(), 1);
        assert!(!is_tracking());
    }

    #[test]
    fn nested_scopes_are_independent_and_changes_are_detected() {
        let a = probe();
        let (inner, outer) = {
            let mut inner_deps = Vec::new();
            let (_, outer) = track(|| {
                let (_, inner) = track(|| report_read(a.clone()));
                inner_deps = inner;
            });
            (inner_deps, outer)
        };
        assert_eq!(inner.len(), 1);
        assert!(outer.is_empty());
        assert!(!deps_changed(&inner));
        a.revision.set(1);
        assert!(deps_changed(&inner));
    }

    #[test]
    fn stack_stays_balanced_after_panic() {
        let result = std::panic::catch_unwind(|| {
            track(|| panic!("boom"));
        });
        assert!(result.is_err());
        assert!(!is_tracking());
    }
}
