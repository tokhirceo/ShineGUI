//! Widget descriptions used to build the persistent element tree.

use std::{
    any::{Any, TypeId},
    cell::RefCell,
    rc::Rc,
};

use crate::{
    core::{Offset, Rect, Size},
    events::{Event, EventCtx, EventResult},
    layout::BoxConstraints,
    render::DisplayList,
};

use super::{Key, StateSignal};

/// A boxed widget child.
pub type Child = Box<dyn Widget>;

/// An immutable description of a UI node.
///
/// Implement `layout` for leaf widgets. Single-child layout widgets can delegate
/// to their child with adjusted constraints.
pub trait Widget: Any {
    /// Returns the concrete widget type represented by this description.
    fn widget_type_id(&self) -> TypeId {
        Any::type_id(self)
    }

    /// Returns the stable key for this widget, if it has one.
    fn key(&self) -> Option<&Key> {
        None
    }

    /// Creates this widget's children.
    fn children(&self) -> Vec<Child> {
        Vec::new()
    }

    /// Builds this widget's children with access to the build context.
    ///
    /// Reads of [`State`](super::State) values (and [`BuildContext::watch`](super::BuildContext::watch)) performed here
    /// subscribe the element automatically. The default delegates to [`Widget::children`].
    /// `build` must be free of side effects.
    fn build(&self, _context: &mut super::BuildContext) -> Vec<Child> {
        self.children()
    }

    /// Paints after this widget's children (for example to close a clip opened in `paint`).
    fn paint_after_children(&self, _bounds: Rect, _display_list: &mut DisplayList) {}

    /// Returns whether children are clipped to this widget's bounds, which also excludes
    /// the clipped-away parts from hit testing.
    fn clips_children(&self) -> bool {
        false
    }

    /// Returns the constraints this widget gives its `index`th child when it is laid out
    /// with `constraints` (the size the parent decided for it).
    ///
    /// Containers override this (padding deflates, `Align` loosens, `SizedBox` tightens) so the
    /// element tree lays children out exactly as the widget's own `layout` measured them.
    /// The default passes `constraints` through unchanged.
    fn child_constraints(&self, _index: usize, constraints: BoxConstraints) -> BoxConstraints {
        constraints
    }

    /// Returns a theme that applies to this widget's whole subtree during layout and paint.
    ///
    /// Overridden by `ThemeScope`; most widgets return `None`.
    fn theme_override(&self) -> Option<crate::theme::Theme> {
        None
    }

    /// Returns whether a parent rebuild should rebuild this widget's element when it is
    /// replaced by `self`. Return `false` when `old` is equivalent to skip the subtree.
    fn should_update(&self, _old: &dyn Widget) -> bool {
        true
    }

    /// Returns state signals that should invalidate this widget's element.
    fn state_signals(&self) -> Vec<StateSignal> {
        Vec::new()
    }

    /// Creates the per-element runtime state for this widget.
    fn create_state(&self) -> Box<dyn Any> {
        Box::new(())
    }

    /// Creates or restores the widget-local runtime state from a node state slot.
    fn sync_state(&mut self, _state: &dyn Any) {}

    /// Copies the widget's current live runtime state into the node state slot.
    fn capture_state(&mut self, _state: &mut dyn Any) {}

    /// Handles an event with a node-local state slot.
    fn handle_event_with_state(
        &mut self,
        event: &Event,
        bounds: Rect,
        state: &mut dyn Any,
    ) -> bool {
        let _ = (event, bounds, state);
        false
    }

    /// Handles an event with dispatch controls for propagation, focus, and deferred work.
    fn handle_event_with_context(
        &mut self,
        event: &Event,
        bounds: Rect,
        state: &mut dyn Any,
        _context: &mut EventCtx,
    ) -> EventResult {
        if self.handle_event_with_state(event, bounds, state) || self.handle_event(event, bounds) {
            EventResult::Handled
        } else {
            EventResult::Ignored
        }
    }

    /// Computes this widget's size under the given constraints.
    ///
    /// The default suits composite widgets that only describe `children()`: the widget is
    /// as large as its first child. A widget without children is as small as the
    /// constraints allow.
    fn layout(&self, constraints: BoxConstraints) -> Size {
        match self.children().into_iter().next() {
            Some(child) => child.layout(constraints),
            None => constraints.constrain(Size::default()),
        }
    }

    /// Returns the origin offset for one of this widget's children.
    fn child_offset(&self, _index: usize, _parent: Size, _child: Size) -> Offset {
        Offset::default()
    }

    /// Appends this widget's drawing operations for its logical-pixel bounds.
    fn paint(&self, _bounds: Rect, _display_list: &mut DisplayList) {}

    /// Appends this widget's drawing operations using its element-local state.
    fn paint_with_state(&self, bounds: Rect, _state: &dyn Any, display_list: &mut DisplayList) {
        self.paint(bounds, display_list);
    }

    /// Handles an input event for this widget at the provided logical bounds.
    fn handle_event(&mut self, _event: &Event, _bounds: Rect) -> bool {
        false
    }

    /// Returns whether a point falls within this widget's logical bounds.
    fn hit_test(&self, _point: Offset, _bounds: Rect) -> bool {
        false
    }

    /// Returns whether this widget participates in tab-focus traversal.
    fn is_focusable(&self) -> bool {
        false
    }

    /// Returns whether the widget is currently focused.
    fn is_focused(&self) -> bool {
        false
    }

    /// Updates the focus state for this widget.
    fn set_focused(&mut self, _focused: bool) -> bool {
        false
    }

    /// Invoked when this widget is mounted into an element tree.
    fn mounted(&self, _scope: &super::Scope) {}

    /// Invoked when this widget is unmounted from an element tree.
    fn unmounted(&self, _scope: &super::Scope) {}

    /// Returns this child's flex weight when placed directly inside a flex widget.
    fn flex_factor(&self) -> Option<f32> {
        None
    }

    /// Boxes this widget as a child.
    fn boxed(self) -> Child
    where
        Self: Sized + 'static,
    {
        Box::new(self)
    }
}

/// A reusable factory for creating fresh widget child descriptions.
///
/// The factory is called whenever a parent requests its children; it should be side-effect-free.
#[derive(Clone)]
pub struct ChildBuilder {
    factory: Rc<dyn Fn() -> Child>,
}

impl ChildBuilder {
    /// Creates a child builder from a factory that returns a new widget description.
    ///
    /// The factory must return a fresh description each time it is called.
    pub fn new<W, F>(factory: F) -> Self
    where
        W: Widget + 'static,
        F: Fn() -> W + 'static,
    {
        Self {
            factory: Rc::new(move || Box::new(factory())),
        }
    }

    /// Builds a fresh boxed widget child.
    pub fn build(&self) -> Child {
        (self.factory)()
    }
}

pub(crate) type SharedWidgetNode = Rc<RefCell<Box<dyn Widget>>>;

pub(crate) struct SharedWidget {
    widget: SharedWidgetNode,
    key: Option<Key>,
}

impl SharedWidget {
    pub(crate) fn new(widget: SharedWidgetNode) -> Self {
        let key = widget.borrow().key().cloned();

        Self { widget, key }
    }
}

impl Widget for SharedWidget {
    fn create_state(&self) -> Box<dyn Any> {
        self.widget.borrow().create_state()
    }

    fn widget_type_id(&self) -> TypeId {
        self.widget.borrow().widget_type_id()
    }

    fn key(&self) -> Option<&Key> {
        self.key.as_ref()
    }

    fn children(&self) -> Vec<Child> {
        self.widget.borrow().children()
    }

    fn build(&self, context: &mut super::BuildContext) -> Vec<Child> {
        self.widget.borrow().build(context)
    }

    fn theme_override(&self) -> Option<crate::theme::Theme> {
        self.widget.borrow().theme_override()
    }

    fn child_constraints(&self, index: usize, constraints: BoxConstraints) -> BoxConstraints {
        self.widget.borrow().child_constraints(index, constraints)
    }

    fn paint_after_children(&self, bounds: Rect, display_list: &mut DisplayList) {
        self.widget
            .borrow()
            .paint_after_children(bounds, display_list);
    }

    fn clips_children(&self) -> bool {
        self.widget.borrow().clips_children()
    }

    fn state_signals(&self) -> Vec<StateSignal> {
        self.widget.borrow().state_signals()
    }

    fn layout(&self, constraints: BoxConstraints) -> Size {
        self.widget.borrow().layout(constraints)
    }

    fn child_offset(&self, index: usize, parent: Size, child: Size) -> Offset {
        self.widget.borrow().child_offset(index, parent, child)
    }

    fn paint(&self, bounds: Rect, display_list: &mut DisplayList) {
        self.widget.borrow().paint(bounds, display_list)
    }

    fn paint_with_state(&self, bounds: Rect, state: &dyn Any, display_list: &mut DisplayList) {
        self.widget
            .borrow()
            .paint_with_state(bounds, state, display_list)
    }

    fn handle_event(&mut self, event: &Event, bounds: Rect) -> bool {
        self.widget.borrow_mut().handle_event(event, bounds)
    }

    fn hit_test(&self, point: Offset, bounds: Rect) -> bool {
        self.widget.borrow().hit_test(point, bounds)
    }

    fn is_focusable(&self) -> bool {
        self.widget.borrow().is_focusable()
    }

    fn is_focused(&self) -> bool {
        self.widget.borrow().is_focused()
    }

    fn set_focused(&mut self, focused: bool) -> bool {
        self.widget.borrow_mut().set_focused(focused)
    }

    fn sync_state(&mut self, state: &dyn Any) {
        self.widget.borrow_mut().sync_state(state);
    }

    fn capture_state(&mut self, state: &mut dyn Any) {
        self.widget.borrow_mut().capture_state(state);
    }

    fn handle_event_with_state(
        &mut self,
        event: &Event,
        bounds: Rect,
        state: &mut dyn Any,
    ) -> bool {
        self.widget
            .borrow_mut()
            .handle_event_with_state(event, bounds, state)
    }

    fn flex_factor(&self) -> Option<f32> {
        self.widget.borrow().flex_factor()
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use crate::core::{Color, Rect};
    use crate::widgets::Button;

    use super::{ChildBuilder, SharedWidget, Widget};
    use std::cell::RefCell;

    struct Painted;

    impl Widget for Painted {
        fn paint(&self, bounds: Rect, display_list: &mut crate::render::DisplayList) {
            display_list.fill_rect(bounds, Color::rgb(10, 20, 30));
        }
    }

    struct Interactable {
        reacted: bool,
    }

    impl Widget for Interactable {
        fn handle_event(&mut self, _event: &crate::events::Event, _bounds: Rect) -> bool {
            self.reacted = true;
            true
        }

        fn hit_test(&self, point: crate::core::Offset, bounds: Rect) -> bool {
            point.x >= bounds.x
                && point.x <= bounds.x + bounds.width
                && point.y >= bounds.y
                && point.y <= bounds.y + bounds.height
        }
    }

    struct Focusable {
        focused: bool,
    }

    impl Widget for Focusable {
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
    fn shared_widget_forwards_paint_calls() {
        let widget = SharedWidget::new(Rc::new(RefCell::new(Box::new(Painted))));
        let bounds = Rect::new(1.0, 2.0, 3.0, 4.0);
        let mut display_list = crate::render::DisplayList::new();

        widget.paint(bounds, &mut display_list);

        assert_eq!(
            display_list.commands(),
            &[crate::render::DrawCommand::FillRect {
                rect: bounds,
                color: Color::rgb(10, 20, 30),
            }]
        );
    }

    #[test]
    fn shared_widget_forwards_event_and_hit_test_when_unique() {
        let mut widget = SharedWidget::new(Rc::new(RefCell::new(Box::new(Interactable {
            reacted: false,
        }))));
        let bounds = Rect::new(0.0, 0.0, 10.0, 20.0);

        assert!(widget.handle_event(
            &crate::events::Event::Pointer(crate::events::PointerEvent::new(
                crate::events::PointerPhase::Move,
                crate::core::Offset::new(5.0, 5.0),
            )),
            bounds,
        ));
        assert!(widget.hit_test(crate::core::Offset::new(5.0, 5.0), bounds));
    }

    #[test]
    fn shared_widget_focus_state_is_shared_across_clones() {
        let shared = Rc::new(RefCell::new(
            Box::new(Focusable { focused: false }) as Box<dyn Widget>
        ));
        let mut first = SharedWidget::new(shared.clone());
        let mut second = SharedWidget::new(shared);

        assert!(!first.is_focused());
        assert!(!second.is_focused());

        assert!(first.set_focused(true));
        assert!(first.is_focused());
        assert!(second.is_focused());

        assert!(second.set_focused(false));
        assert!(!first.is_focused());
        assert!(!second.is_focused());
    }

    #[test]
    fn shared_focus_state_updates_the_underlying_widget_paint() {
        let button = Rc::new(RefCell::new(Box::new(Button::new("")) as Box<dyn Widget>));
        let mut shared = SharedWidget::new(button);
        let bounds = Rect::new(0.0, 0.0, 120.0, 36.0);
        let mut display_list = crate::render::DisplayList::new();

        assert!(shared.set_focused(true));
        shared.paint(bounds, &mut display_list);

        assert!(matches!(
            &display_list.commands()[1],
            crate::render::DrawCommand::StrokeRoundedRect { width, .. } if *width == 2.0
        ));
    }
    #[test]
    fn shared_widget_state_round_trips_through_capture_and_sync_hooks() {
        struct StatefulFocus {
            focused: bool,
        }

        impl Widget for StatefulFocus {
            fn create_state(&self) -> Box<dyn std::any::Any> {
                Box::new(self.focused)
            }

            fn sync_state(&mut self, state: &dyn std::any::Any) {
                if let Some(focused) = state.downcast_ref::<bool>() {
                    self.focused = *focused;
                }
            }

            fn capture_state(&mut self, state: &mut dyn std::any::Any) {
                let focused = state
                    .downcast_mut::<bool>()
                    .expect("button shared state should be bool");
                *focused = self.focused;
            }

            fn is_focused(&self) -> bool {
                self.focused
            }

            fn set_focused(&mut self, focused: bool) -> bool {
                self.focused = focused;
                true
            }
        }

        let widget = Rc::new(RefCell::new(
            Box::new(StatefulFocus { focused: false }) as Box<dyn Widget>
        ));
        let mut shared = SharedWidget::new(widget);
        let mut state = Box::new(false);

        assert!(shared.set_focused(true));
        shared.capture_state(&mut *state);
        assert!(shared.is_focused());

        let mut restored = StatefulFocus { focused: false };
        restored.sync_state(&*state);
        assert!(restored.is_focused());
    }

    #[test]
    fn child_builder_creates_a_fresh_description_for_each_build() {
        let builds = Rc::new(Cell::new(0));
        let builder = ChildBuilder::new({
            let builds = builds.clone();
            move || {
                builds.set(builds.get() + 1);
                Painted
            }
        });

        let _first = builder.build();
        let _second = builder.build();

        assert_eq!(builds.get(), 2);
    }
}
