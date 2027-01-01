//! Central focus order and nested focus scopes.

use crate::{
    core::{Element, ElementId},
    events::{ElementState, Event, EventResult, Key, KeyEvent, NamedKey, WindowEvent},
};

use super::dispatch_path;

/// A focus boundary that may trap traversal within its subtree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FocusScope {
    root: ElementId,
    trap: bool,
    saved_focus: Option<ElementId>,
    saved_path: Vec<ElementId>,
}

impl FocusScope {
    /// Creates a scope for an element subtree.
    pub fn new(root: ElementId, trap: bool) -> Self {
        Self {
            root,
            trap,
            saved_focus: None,
            saved_path: Vec::new(),
        }
    }

    /// Returns the element that owns this scope.
    pub fn root(&self) -> ElementId {
        self.root
    }

    /// Returns whether traversal is trapped inside this scope.
    pub fn traps_focus(&self) -> bool {
        self.trap
    }
}

/// Maintains a single focused element and a stack of focus scopes.
#[derive(Default)]
pub struct FocusTree {
    focused: Option<ElementId>,
    focus_path: Vec<ElementId>,
    scopes: Vec<FocusScope>,
}

impl FocusTree {
    /// Creates an empty focus tree.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the currently focused element id.
    pub fn focused(&self) -> Option<ElementId> {
        self.focused
    }

    /// Returns the active focus scopes from outermost to innermost.
    pub fn scopes(&self) -> &[FocusScope] {
        &self.scopes
    }

    /// Requests focus for a live focusable element.
    pub fn request_focus(&mut self, root: &mut Element, target: ElementId) -> bool {
        if !self.is_in_active_scope(root, target) || !root.set_focus_target(Some(target)) {
            return false;
        }
        self.focused = Some(target);
        self.focus_path = root.path_to_id(target).unwrap_or_default();
        true
    }

    /// Saves the current focus id for a later scope restoration.
    pub fn save_focus(&self) -> Option<ElementId> {
        self.focused
    }

    /// Restores focus to a live, focusable element.
    pub fn restore_focus(&mut self, root: &mut Element, saved: ElementId) -> bool {
        self.request_focus(root, saved)
    }

    /// Pushes a scope and optionally traps focus inside its subtree.
    pub fn push_scope(&mut self, root: &mut Element, scope_root: ElementId, trap: bool) -> bool {
        if !root.contains_id(scope_root) {
            return false;
        }
        let saved_focus = self.focused.or_else(|| root.focused_id());
        let saved_path = saved_focus
            .and_then(|id| root.path_to_id(id))
            .unwrap_or_default();
        self.scopes.push(FocusScope {
            root: scope_root,
            trap,
            saved_focus,
            saved_path,
        });
        if trap {
            let candidates = root.focusable_ids(Some(scope_root));
            if saved_focus.is_none_or(|id| !candidates.contains(&id))
                && let Some(first) = candidates.first().copied()
            {
                self.request_focus(root, first);
            }
        }
        true
    }

    /// Pops the active scope and restores the previously focused element if it remains mounted.
    pub fn pop_scope(&mut self, root: &mut Element) -> bool {
        let Some(scope) = self.scopes.pop() else {
            return false;
        };
        let restore = scope
            .saved_focus
            .filter(|id| root.is_focusable_id(*id))
            .or_else(|| {
                scope
                    .saved_path
                    .iter()
                    .rev()
                    .copied()
                    .find(|id| root.is_focusable_id(*id))
            })
            .or_else(|| {
                self.scopes
                    .last()
                    .and_then(|outer| root.focusable_ids(Some(outer.root)).first().copied())
            });
        if let Some(target) = restore {
            self.request_focus(root, target)
        } else {
            self.focused = None;
            self.focus_path.clear();
            root.set_focus_target(None)
        }
    }

    /// Moves focus to the next or previous focusable element in the active traversal order.
    pub fn move_focus(&mut self, root: &mut Element, reverse: bool) -> bool {
        self.synchronize(root);
        let scope = self
            .scopes
            .last()
            .filter(|scope| scope.trap)
            .map(|scope| scope.root);
        let candidates = root.focusable_ids(scope);
        if candidates.is_empty() {
            self.focused = None;
            self.focus_path.clear();
            root.set_focus_target(None);
            return false;
        }
        let current = self
            .focused
            .or_else(|| root.focused_id())
            .and_then(|id| candidates.iter().position(|candidate| *candidate == id));
        let index = match current {
            Some(index) if reverse => (index + candidates.len() - 1) % candidates.len(),
            Some(index) => (index + 1) % candidates.len(),
            None if reverse => candidates.len() - 1,
            None => 0,
        };
        self.request_focus(root, candidates[index])
    }

    /// Dispatches keyboard, text, and IME events through the focused path.
    pub fn dispatch(&mut self, root: &mut Element, event: &Event) -> EventResult {
        self.synchronize(root);
        if let Event::Window(WindowEvent::Focused(false)) = event {
            self.focused = None;
            self.focus_path.clear();
            let _ = root.set_focus_target(None);
            return if root.dispatch_event(event) {
                EventResult::Handled
            } else {
                EventResult::Ignored
            };
        }
        if let Event::Key(KeyEvent {
            key: Key::Named(NamedKey::Tab),
            state: ElementState::Pressed,
            modifiers,
            ..
        }) = event
        {
            return if self.move_focus(root, modifiers.shift) {
                EventResult::Handled
            } else {
                EventResult::Ignored
            };
        }
        if matches!(event, Event::Key(_) | Event::Text(_) | Event::Ime(_))
            && let Some(target) = self.focused
            && let Some(path) = root.path_to_id(target)
        {
            return dispatch_path(root, &path, event);
        }
        if matches!(event, Event::Focus(_)) {
            return if root.dispatch_event(event) {
                EventResult::Handled
            } else {
                EventResult::Ignored
            };
        }
        EventResult::Ignored
    }

    /// Drops focus and scopes whose elements are no longer mounted.
    pub fn synchronize(&mut self, root: &mut Element) {
        while self
            .scopes
            .last()
            .is_some_and(|scope| !root.contains_id(scope.root))
        {
            let _ = self.pop_scope(root);
        }
        if self.focused.is_some_and(|id| !root.is_focusable_id(id)) {
            let fallback = self
                .focus_path
                .iter()
                .rev()
                .copied()
                .find(|id| root.is_focusable_id(*id));
            if let Some(target) = fallback {
                let _ = root.set_focus_target(Some(target));
                self.focused = Some(target);
                self.focus_path = root.path_to_id(target).unwrap_or_default();
            } else {
                self.focused = None;
                self.focus_path.clear();
                let _ = root.set_focus_target(None);
            }
        } else {
            let actual_focus = root.focused_id();
            if self.focused != actual_focus {
                self.focused = actual_focus;
            }
            self.focus_path = self
                .focused
                .and_then(|id| root.path_to_id(id))
                .unwrap_or_default();
        }
    }

    fn is_in_active_scope(&self, root: &Element, target: ElementId) -> bool {
        root.is_focusable_id(target)
            && self
                .scopes
                .last()
                .filter(|scope| scope.trap)
                .is_none_or(|scope| root.focusable_ids(Some(scope.root)).contains(&target))
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use crate::{
        core::{Child, Element, ElementId, Widget},
        events::{ElementState, Event, EventResult, KeyEvent, NamedKey},
        widgets::{Button, Column},
    };

    use super::FocusTree;

    struct FocusableParent {
        has_child: bool,
        focused: bool,
    }

    impl Widget for FocusableParent {
        fn children(&self) -> Vec<Child> {
            if self.has_child {
                vec![Box::new(Button::new("Temporary"))]
            } else {
                Vec::new()
            }
        }

        fn is_focusable(&self) -> bool {
            true
        }

        fn is_focused(&self) -> bool {
            self.focused
        }

        fn set_focused(&mut self, focused: bool) -> bool {
            self.focused = focused;
            true
        }
    }

    #[test]
    fn tab_and_shift_tab_follow_element_order() {
        let mut root = Element::new(
            Column::new()
                .child(Button::new("First"))
                .child(Button::new("Second")),
        );
        let first = root.children()[0].id();
        let second = root.children()[1].id();
        let mut focus = FocusTree::new();
        let tab = Event::Key(KeyEvent::named(NamedKey::Tab, ElementState::Pressed));

        assert_eq!(focus.dispatch(&mut root, &tab), EventResult::Handled);
        assert_eq!(focus.focused(), Some(first));
        let reverse = Event::Key(
            KeyEvent::named(NamedKey::Tab, ElementState::Pressed)
                .with_modifiers(crate::events::Modifiers::new().with_shift(true)),
        );
        assert_eq!(focus.dispatch(&mut root, &reverse), EventResult::Handled);
        assert_eq!(focus.focused(), Some(second));
    }

    #[test]
    fn trapped_scope_wraps_and_restores_saved_focus() {
        let mut root = Element::new(
            Column::new()
                .child(Button::new("Outside"))
                .child(Button::new("Inside")),
        );
        let outside = root.children()[0].id();
        let inside = root.children()[1].id();
        let mut focus = FocusTree::new();

        assert!(focus.request_focus(&mut root, outside));
        assert!(focus.push_scope(&mut root, inside, true));
        assert_eq!(focus.focused(), Some(inside));
        assert!(focus.move_focus(&mut root, false));
        assert_eq!(focus.focused(), Some(inside));
        assert!(focus.pop_scope(&mut root));
        assert_eq!(focus.focused(), Some(outside));
    }

    #[test]
    fn unmounted_focused_element_is_removed_from_the_focus_tree() {
        let mut root = Element::new(Column::new().child(Button::new("Temporary")));
        let focused = root.children()[0].id();
        let mut focus = FocusTree::new();

        assert!(focus.request_focus(&mut root, focused));
        assert!(root.rebuild(Column::new()));
        focus.synchronize(&mut root);

        assert_eq!(focus.focused(), None);
        assert!(!root.has_focus());
    }

    #[test]
    fn focused_key_dispatch_activates_the_target() {
        let activations = Rc::new(Cell::new(0));
        let count = activations.clone();
        let mut root = Element::new(Column::new().child(Button::new("Run").on_click(move || {
            count.set(count.get() + 1);
        })));
        let button = root.children()[0].id();
        let mut focus = FocusTree::new();
        assert!(focus.request_focus(&mut root, button));

        assert_eq!(
            focus.dispatch(
                &mut root,
                &Event::Key(KeyEvent::named(NamedKey::Enter, ElementState::Pressed)),
            ),
            EventResult::Handled
        );
        assert_eq!(
            focus.dispatch(
                &mut root,
                &Event::Key(KeyEvent::named(NamedKey::Enter, ElementState::Released)),
            ),
            EventResult::Handled
        );
        assert_eq!(activations.get(), 1);
    }

    #[test]
    fn scope_push_rejects_an_unmounted_scope_root() {
        let mut root = Element::new(Column::new());
        let mut focus = FocusTree::new();

        assert!(!focus.push_scope(&mut root, ElementId::new(4, 9), true));
        assert!(focus.scopes().is_empty());
    }

    #[test]
    fn scope_restore_falls_back_to_nearest_live_focusable_ancestor() {
        let build = |has_child| {
            Column::new()
                .child(FocusableParent {
                    has_child,
                    focused: false,
                })
                .child(Button::new("Scope"))
        };
        let mut root = Element::new(build(true));
        let parent = root.children()[0].id();
        let removed_child = root.children()[0].children()[0].id();
        let scope = root.children()[1].id();
        let mut focus = FocusTree::new();

        assert!(focus.request_focus(&mut root, removed_child));
        assert!(focus.push_scope(&mut root, scope, true));
        assert!(root.rebuild(build(false)));
        assert!(focus.pop_scope(&mut root));

        assert_eq!(focus.focused(), Some(parent));
        assert!(root.has_focus());
    }
}
