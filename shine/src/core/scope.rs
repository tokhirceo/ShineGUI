//! Lifecycle scopes: cleanup callbacks, subscriptions and inherited values.

use std::{
    any::{Any, TypeId},
    cell::{Cell, RefCell},
    collections::HashMap,
    fmt,
    rc::{Rc, Weak},
};

use crate::state::Subscription;

struct ScopeInner {
    parent: Option<Scope>,
    provided: RefCell<HashMap<TypeId, Rc<dyn Any>>>,
    cleanups: RefCell<Vec<Box<dyn FnOnce()>>>,
    subscriptions: RefCell<Vec<Subscription>>,
    children: RefCell<Vec<Weak<ScopeInner>>>,
    disposed: Cell<bool>,
}

/// A disposable scope tied to a mounted element or overlay entry.
///
/// Scopes form an ownership chain: a child keeps its parent alive (so inherited
/// lookups stay valid), while a parent only weakly tracks children and disposes
/// them before itself.
#[derive(Clone)]
pub struct Scope {
    inner: Rc<ScopeInner>,
}

impl Default for Scope {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for Scope {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Scope")
            .field("disposed", &self.is_disposed())
            .finish_non_exhaustive()
    }
}

impl PartialEq for Scope {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.inner, &other.inner)
    }
}

impl Eq for Scope {}

impl Scope {
    /// Creates a fresh root scope.
    pub fn new() -> Self {
        Self::with_parent(None)
    }

    fn with_parent(parent: Option<Scope>) -> Self {
        Self {
            inner: Rc::new(ScopeInner {
                parent,
                provided: RefCell::new(HashMap::new()),
                cleanups: RefCell::new(Vec::new()),
                subscriptions: RefCell::new(Vec::new()),
                children: RefCell::new(Vec::new()),
                disposed: Cell::new(false),
            }),
        }
    }

    /// Creates a child scope that inherits provided values and is disposed with `self`.
    pub fn child(&self) -> Scope {
        let child = Self::with_parent(Some(self.clone()));
        if self.is_disposed() {
            child.dispose();
        } else {
            let mut children = self.inner.children.borrow_mut();
            children.retain(|existing| existing.strong_count() > 0);
            children.push(Rc::downgrade(&child.inner));
        }
        child
    }

    /// Returns the parent scope, if any.
    pub fn parent(&self) -> Option<&Scope> {
        self.inner.parent.as_ref()
    }

    /// Disposes children, runs cleanups in reverse registration order and drops
    /// subscriptions. Calling it again is a no-op.
    pub fn dispose(&self) {
        if self.inner.disposed.replace(true) {
            return;
        }
        let children: Vec<_> = self.inner.children.borrow_mut().drain(..).collect();
        for child in children.into_iter().filter_map(|child| child.upgrade()) {
            Scope { inner: child }.dispose();
        }
        let cleanups: Vec<_> = self.inner.cleanups.borrow_mut().drain(..).collect();
        for cleanup in cleanups.into_iter().rev() {
            cleanup();
        }
        self.inner.subscriptions.borrow_mut().clear();
        self.inner.provided.borrow_mut().clear();
    }

    /// Returns whether the scope has already been disposed.
    pub fn is_disposed(&self) -> bool {
        self.inner.disposed.get()
    }

    /// Registers a callback run when the scope is disposed (immediately if it already was).
    pub fn on_dispose(&self, callback: impl FnOnce() + 'static) {
        if self.is_disposed() {
            callback();
            return;
        }
        self.inner.cleanups.borrow_mut().push(Box::new(callback));
    }

    /// Ties a subscription's lifetime to this scope.
    pub fn own_subscription(&self, subscription: Subscription) {
        if self.is_disposed() {
            return;
        }
        self.inner.subscriptions.borrow_mut().push(subscription);
    }

    /// Makes `value` visible to this scope and every descendant scope.
    pub fn provide<T: 'static>(&self, value: T) {
        self.provide_rc(Rc::new(value));
    }

    /// Like [`Scope::provide`] for an already shared value.
    pub fn provide_rc<T: 'static>(&self, value: Rc<T>) {
        if self.is_disposed() {
            return;
        }
        self.inner
            .provided
            .borrow_mut()
            .insert(TypeId::of::<T>(), value);
    }

    /// Finds the nearest provided `T`, searching this scope and then its ancestors.
    pub fn lookup<T: 'static>(&self) -> Option<Rc<T>> {
        let mut scope = Some(self);
        while let Some(current) = scope {
            if let Some(value) = current.inner.provided.borrow().get(&TypeId::of::<T>()) {
                return value.clone().downcast::<T>().ok();
            }
            scope = current.parent();
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use super::Scope;

    #[test]
    fn dispose_is_idempotent_and_runs_cleanups_in_reverse_order() {
        let scope = Scope::new();
        let log = Rc::new(RefCell::new(Vec::new()));
        for label in ["a", "b", "c"] {
            let log = log.clone();
            scope.on_dispose(move || log.borrow_mut().push(label));
        }
        scope.dispose();
        scope.dispose();
        assert!(scope.is_disposed());
        assert_eq!(*log.borrow(), vec!["c", "b", "a"]);
    }

    #[test]
    fn child_scopes_dispose_before_parent_and_inherit_values() {
        let root = Scope::new();
        root.provide(String::from("theme"));
        let child = root.child();
        child.provide(7_u32);
        let log = Rc::new(RefCell::new(Vec::new()));
        {
            let log = log.clone();
            root.on_dispose(move || log.borrow_mut().push("root"));
        }
        {
            let log = log.clone();
            child.on_dispose(move || log.borrow_mut().push("child"));
        }
        assert_eq!(
            child.lookup::<String>().as_deref().map(String::as_str),
            Some("theme")
        );
        assert_eq!(child.lookup::<u32>().as_deref(), Some(&7));
        assert!(root.lookup::<u32>().is_none());
        root.dispose();
        assert!(child.is_disposed());
        assert_eq!(*log.borrow(), vec!["child", "root"]);
    }

    #[test]
    fn on_dispose_after_disposal_runs_immediately() {
        let scope = Scope::new();
        scope.dispose();
        let ran = Rc::new(RefCell::new(false));
        let flag = ran.clone();
        scope.on_dispose(move || *flag.borrow_mut() = true);
        assert!(*ran.borrow());
    }
}
