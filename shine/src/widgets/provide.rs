//! Widgets that publish values to their subtree: [`Provide`] and [`ThemeScope`].

use std::{cell::RefCell, rc::Rc};

use crate::{
    core::{BuildContext, Child, ChildBuilder, Size, State, Widget},
    layout::BoxConstraints,
    theme::Theme,
};

use super::basic::{child_descriptions, child_layout, has_child};

/// Provides a value of type `T` to every descendant.
///
/// Descendants read it with [`BuildContext::lookup`]. To make the value reactive,
/// provide a [`State<T>`] and read it with [`BuildContext::watch_inherited`]: only the
/// elements that watch it rebuild when it changes.
pub struct Provide<T: 'static> {
    value: Rc<T>,
    child: Option<Rc<RefCell<Box<dyn Widget>>>>,
    child_builder: Option<ChildBuilder>,
}

impl<T: 'static> Provide<T> {
    /// Creates a provider for `value`.
    pub fn new(value: T) -> Self {
        Self::from_rc(Rc::new(value))
    }

    /// Creates a provider for an already shared value.
    pub fn from_rc(value: Rc<T>) -> Self {
        Self {
            value,
            child: None,
            child_builder: None,
        }
    }

    /// Sets the subtree that can see the provided value.
    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.child = Some(Rc::new(RefCell::new(Box::new(child))));
        self.child_builder = None;
        self
    }

    /// Sets a factory that creates a fresh child description on every rebuild.
    pub fn child_builder<W, F>(mut self, builder: F) -> Self
    where
        W: Widget + 'static,
        F: Fn() -> W + 'static,
    {
        self.child = None;
        self.child_builder = Some(ChildBuilder::new(builder));
        self
    }
}

impl<T: 'static> Widget for Provide<T> {
    fn children(&self) -> Vec<Child> {
        child_descriptions(&self.child, &self.child_builder)
    }

    fn build(&self, context: &mut BuildContext) -> Vec<Child> {
        context.scope().provide_rc(self.value.clone());
        self.children()
    }

    fn layout(&self, constraints: BoxConstraints) -> Size {
        if has_child(&self.child, &self.child_builder) {
            child_layout(&self.child, &self.child_builder, constraints)
        } else {
            constraints.constrain(Size::default())
        }
    }
}

enum ThemeSource {
    Fixed(Theme),
    Reactive(State<Theme>),
}

/// Applies a [`Theme`] to its whole subtree during build, layout and paint.
///
/// Nested scopes override outer ones. With [`ThemeScope::reactive`] the theme follows a
/// `State<Theme>` and the subtree is re-laid-out and repainted when it changes.
pub struct ThemeScope {
    source: ThemeSource,
    child: Option<Rc<RefCell<Box<dyn Widget>>>>,
    child_builder: Option<ChildBuilder>,
}

impl ThemeScope {
    /// Creates a scope with a fixed theme.
    pub fn new(theme: Theme) -> Self {
        Self {
            source: ThemeSource::Fixed(theme),
            child: None,
            child_builder: None,
        }
    }

    /// Creates a scope whose theme follows `theme`.
    pub fn reactive(theme: State<Theme>) -> Self {
        Self {
            source: ThemeSource::Reactive(theme),
            child: None,
            child_builder: None,
        }
    }

    /// Sets the themed subtree.
    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.child = Some(Rc::new(RefCell::new(Box::new(child))));
        self.child_builder = None;
        self
    }

    /// Sets a factory that creates a fresh child description on every rebuild.
    pub fn child_builder<W, F>(mut self, builder: F) -> Self
    where
        W: Widget + 'static,
        F: Fn() -> W + 'static,
    {
        self.child = None;
        self.child_builder = Some(ChildBuilder::new(builder));
        self
    }

    fn theme(&self) -> Theme {
        match &self.source {
            ThemeSource::Fixed(theme) => theme.clone(),
            ThemeSource::Reactive(state) => state.get(),
        }
    }
}

impl Widget for ThemeScope {
    fn children(&self) -> Vec<Child> {
        // Reading the state here subscribes the element, so theme changes rebuild it.
        let theme = self.theme();
        theme.with(|| child_descriptions(&self.child, &self.child_builder))
    }

    fn build(&self, context: &mut BuildContext) -> Vec<Child> {
        context.scope().provide(self.theme());
        self.children()
    }

    fn theme_override(&self) -> Option<Theme> {
        Some(match &self.source {
            ThemeSource::Fixed(theme) => theme.clone(),
            ThemeSource::Reactive(state) => state.with(Theme::clone),
        })
    }

    fn layout(&self, constraints: BoxConstraints) -> Size {
        if has_child(&self.child, &self.child_builder) {
            child_layout(&self.child, &self.child_builder, constraints)
        } else {
            constraints.constrain(Size::default())
        }
    }
}
