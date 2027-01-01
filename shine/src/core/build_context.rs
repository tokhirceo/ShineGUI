//! The context passed to [`Widget::build`](super::Widget::build).

use std::rc::Rc;

use crate::state::{Source, report_read, untracked};

use super::{ElementId, Scope, State};

/// Build-time access to the element's scope, dependency tracking and inherited values.
///
/// A `BuildContext` only lives for the duration of one `build` call; do not store it.
#[non_exhaustive]
pub struct BuildContext {
    element_id: ElementId,
    scope: Scope,
}

impl BuildContext {
    pub(crate) fn new(element_id: ElementId, scope: Scope) -> Self {
        Self { element_id, scope }
    }

    /// Returns the id of the element being built.
    pub fn element_id(&self) -> ElementId {
        self.element_id
    }

    /// Returns the element's lifecycle scope.
    pub fn scope(&self) -> &Scope {
        &self.scope
    }

    /// Reads `state` and subscribes this element to it.
    pub fn watch<T: Clone + 'static>(&mut self, state: &State<T>) -> T {
        state.get()
    }

    /// Subscribes this element to an arbitrary [`Source`].
    pub fn watch_source(&mut self, source: Rc<dyn Source>) {
        report_read(source);
    }

    /// Runs `f` without subscribing this element to anything `f` reads.
    pub fn untracked<R>(&mut self, f: impl FnOnce() -> R) -> R {
        untracked(f)
    }

    /// Returns a controller for opening overlay entries (dialogs, popups) from this element.
    ///
    /// Entries inherit this element's provided values and close when it unmounts.
    /// Returns `None` when no UI runtime exists on this thread.
    pub fn overlay(&self) -> Option<super::OverlayController> {
        super::OverlayController::current(&self.scope)
    }

    /// Reads a provided `State<T>` and subscribes this element to it.
    ///
    /// Returns `None` when no `State<T>` was provided above this element.
    pub fn watch_inherited<T: Clone + 'static>(&mut self) -> Option<T> {
        self.lookup::<State<T>>().map(|state| state.get())
    }

    /// Returns the theme in effect for this element.
    pub fn theme(&self) -> crate::theme::Theme {
        self.lookup::<crate::theme::Theme>()
            .map_or_else(crate::theme::Theme::current, |theme| (*theme).clone())
    }

    /// Provides `value` to this element's subtree.
    pub fn provide<T: 'static>(&mut self, value: T) {
        self.scope.provide(value);
    }

    /// Finds the nearest provided `T` in this element or an ancestor.
    pub fn lookup<T: 'static>(&self) -> Option<Rc<T>> {
        self.scope.lookup::<T>()
    }
}
