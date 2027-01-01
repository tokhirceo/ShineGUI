//! Persistent elements built from widget descriptions.

use std::{
    any::Any,
    cell::{Cell, RefCell},
    collections::{HashSet, VecDeque},
    rc::{Rc, Weak},
};

use crate::{
    core::{Offset, Size},
    layout::BoxConstraints,
    state::{Dependencies, Source, Subscriber, Subscription, deps_changed, track},
};

use super::{BuildContext, Child, ElementId, Key, NodeState, Scope, Widget};

/// A persistent node in a widget tree.
pub struct Element {
    id: ElementId,
    widget: Child,
    node_state: NodeState,
    children: Vec<Element>,
    deps: Dependencies,
    subscriptions: Vec<(Rc<dyn Source>, Subscription)>,
    dirty: Rc<ElementDirty>,
    dirty_queue: Rc<DirtyQueue>,
    bounds: crate::core::Rect,
    scope: Scope,
    pointer_dragging: bool,
    pointer_capture: Option<ElementId>,
    pointer_hover: Option<ElementId>,
    #[allow(dead_code)]
    focus_manager: crate::events::FocusManager,
}

pub(crate) struct DirtyQueue {
    pending: RefCell<VecDeque<ElementId>>,
    queued: RefCell<HashSet<ElementId>>,
    frame_requested: Cell<bool>,
    force_frame: Cell<bool>,
    wake_sent: Cell<bool>,
    suspended: Cell<bool>,
    suppress_wake: Cell<bool>,
    building: Cell<bool>,
    requester: RefCell<Option<Rc<dyn Fn()>>>,
}

impl DirtyQueue {
    fn new() -> Self {
        Self {
            pending: RefCell::new(VecDeque::new()),
            queued: RefCell::new(HashSet::new()),
            frame_requested: Cell::new(false),
            force_frame: Cell::new(false),
            wake_sent: Cell::new(false),
            suspended: Cell::new(false),
            suppress_wake: Cell::new(false),
            building: Cell::new(false),
            requester: RefCell::new(None),
        }
    }

    pub(crate) fn request_frame(&self, force: bool) {
        if self.suspended.get() {
            return;
        }
        if force {
            self.force_frame.set(true);
        }
        self.frame_requested.set(true);
        self.wake_if_needed();
    }

    fn wake_if_needed(&self) {
        if self.suppress_wake.get() || self.wake_sent.replace(true) {
            return;
        }
        let requester = self.requester.borrow().clone();
        if let Some(requester) = requester {
            requester();
        }
    }

    pub(crate) fn set_requester(&self, requester: Rc<dyn Fn()>) {
        *self.requester.borrow_mut() = Some(requester);
        if self.frame_requested.get() && !self.suspended.get() {
            self.wake_sent.set(false);
            self.wake_if_needed();
        }
    }

    pub(crate) fn set_suspended(&self, suspended: bool) {
        let was_suspended = self.suspended.replace(suspended);
        if suspended {
            self.frame_requested.set(false);
            self.force_frame.set(false);
            self.wake_sent.set(false);
        } else if was_suspended {
            self.request_frame(true);
        }
    }

    pub(crate) fn begin_frame(&self) -> bool {
        if self.suspended.get() {
            return false;
        }
        self.suppress_wake.set(true);
        let requested = self.frame_requested.replace(false);
        self.force_frame.set(false);
        self.wake_sent.set(false);
        requested
    }

    pub(crate) fn finish_frame(&self, pending_work: bool) {
        self.building.set(false);
        self.suppress_wake.set(false);
        if !pending_work && !self.force_frame.get() {
            self.frame_requested.set(false);
            self.wake_sent.set(false);
            return;
        }
        self.frame_requested.set(true);
        self.wake_if_needed();
    }

    pub(crate) fn take_dirty(&self) -> Vec<ElementId> {
        let dirty = self.pending.borrow_mut().drain(..).collect();
        self.queued.borrow_mut().clear();
        dirty
    }

    pub(crate) fn has_dirty(&self) -> bool {
        !self.pending.borrow().is_empty()
    }

    pub(crate) fn set_building(&self, building: bool) {
        self.building.set(building);
    }

    fn enqueue(&self, id: ElementId) {
        if !self.queued.borrow_mut().insert(id) {
            return;
        }
        self.pending.borrow_mut().push_back(id);
        if self.building.get() && cfg!(debug_assertions) {
            eprintln!("State changed during widget build; deferring rebuild to the next frame");
        }
        self.request_frame(false);
    }
}

struct ElementDirty {
    id: ElementId,
    dirty: Cell<bool>,
    queue: Weak<DirtyQueue>,
}

impl Subscriber for ElementDirty {
    fn invalidate(&self) {
        if self.dirty.replace(true) {
            return;
        }
        if let Some(queue) = self.queue.upgrade() {
            queue.enqueue(self.id);
        }
    }
}

impl Element {
    /// Builds an element tree from a widget and its children.
    pub fn new(widget: impl Widget + 'static) -> Self {
        Self::from_boxed(Box::new(widget), Rc::new(DirtyQueue::new()))
    }

    /// Builds an element tree that shares an existing dirty queue and lives in `scope`.
    pub(crate) fn new_in(widget: Child, dirty_queue: Rc<DirtyQueue>, scope: Scope) -> Self {
        Self::from_boxed_in(widget, dirty_queue, scope)
    }

    pub(crate) fn dirty_queue(&self) -> Rc<DirtyQueue> {
        self.dirty_queue.clone()
    }

    /// Returns this element's runtime id.
    pub fn id(&self) -> ElementId {
        self.id
    }

    /// Returns this element's key, if it has one.
    pub fn key(&self) -> Option<&Key> {
        self.widget.key()
    }

    /// Returns this element's child elements.
    pub fn children(&self) -> &[Element] {
        &self.children
    }

    /// Returns this element's child elements mutably.
    pub fn children_mut(&mut self) -> &mut [Element] {
        &mut self.children
    }

    /// Sets the current logical bounds of this element.
    pub fn set_bounds(&mut self, bounds: crate::core::Rect) {
        self.bounds = bounds;
    }

    /// Returns the current logical bounds of this element.
    pub fn bounds(&self) -> crate::core::Rect {
        self.bounds
    }

    /// Returns whether this element or a descendant currently has focus.
    pub fn has_focus(&self) -> bool {
        self.widget.is_focused() || self.children.iter().any(Element::has_focus)
    }

    /// Lays out this subtree from its root bounds and propagates child geometry.
    pub fn layout_tree(&mut self, constraints: BoxConstraints) -> Size {
        match self.widget.theme_override() {
            Some(theme) => theme.with(|| self.layout_tree_inner(constraints)),
            None => self.layout_tree_inner(constraints),
        }
    }

    fn layout_tree_inner(&mut self, constraints: BoxConstraints) -> Size {
        let size = self.widget.layout(constraints);
        let mut root_bounds = self.bounds;
        if root_bounds.width == 0.0 && root_bounds.height == 0.0 {
            root_bounds = crate::core::Rect::new(0.0, 0.0, size.width, size.height);
        }
        let size = if root_bounds.width > 0.0 || root_bounds.height > 0.0 {
            Size::new(root_bounds.width, root_bounds.height)
        } else {
            size
        };
        self.bounds = crate::core::Rect::new(root_bounds.x, root_bounds.y, size.width, size.height);

        let child_sizes: Vec<(usize, Size)> = self
            .child_sizes_for_layout(constraints, size)
            .into_iter()
            .enumerate()
            .collect();

        // Row and Column offsets are prefix sums of the sizes just computed. Asking the widget
        // for each offset would re-run the whole flex layout per child (O(n²)).
        let flex_axis = if self.widget.widget_type_id()
            == std::any::TypeId::of::<crate::widgets::Row>()
        {
            Some(Axis::Horizontal)
        } else if self.widget.widget_type_id() == std::any::TypeId::of::<crate::widgets::Column>() {
            Some(Axis::Vertical)
        } else {
            None
        };
        let mut main_offset = 0.0_f32;

        for (index, child_size) in child_sizes {
            let child_bounds = match flex_axis {
                Some(axis) => {
                    let offset = match axis {
                        Axis::Horizontal => Offset::new(main_offset, 0.0),
                        Axis::Vertical => Offset::new(0.0, main_offset),
                    };
                    main_offset += match axis {
                        Axis::Horizontal => child_size.width,
                        Axis::Vertical => child_size.height,
                    };
                    crate::core::Rect::new(
                        self.bounds.x + offset.x,
                        self.bounds.y + offset.y,
                        child_size.width,
                        child_size.height,
                    )
                }
                None => self.child_bounds(index, size, child_size),
            };
            if let Some(child) = self.children.get_mut(index) {
                child.set_bounds(child_bounds);
                let child_constraints = BoxConstraints::tight(child_size);
                let _ = child.layout_tree(child_constraints);
            }
        }

        size
    }

    /// Paints this element and all descendants into the given display list.
    pub fn paint_tree(&mut self, display_list: &mut crate::render::DisplayList) {
        match self.widget.theme_override() {
            Some(theme) => theme.with(|| self.paint_tree_inner(display_list)),
            None => self.paint_tree_inner(display_list),
        }
    }

    fn paint_tree_inner(&mut self, display_list: &mut crate::render::DisplayList) {
        let bounds = self.bounds;
        self.widget
            .as_ref()
            .paint_with_state(bounds, self.node_state.as_any(), display_list);
        for child in &mut self.children {
            child.paint_tree(display_list);
        }
        self.widget
            .as_ref()
            .paint_after_children(bounds, display_list);
    }

    /// Computes this element's layout using its widget's layout behavior.
    pub fn layout(&self, constraints: BoxConstraints) -> Size {
        self.widget.layout(constraints)
    }

    /// Returns the offset assigned by this widget to one of its children.
    pub fn child_offset(&self, index: usize, parent: Size, child: Size) -> Offset {
        self.widget.child_offset(index, parent, child)
    }

    fn child_bounds(&self, index: usize, parent: Size, child: Size) -> crate::core::Rect {
        let offset = self.child_offset(index, parent, child);
        crate::core::Rect::new(
            self.bounds.x + offset.x,
            self.bounds.y + offset.y,
            child.width,
            child.height,
        )
    }

    fn child_sizes_for_layout(&self, constraints: BoxConstraints, parent_size: Size) -> Vec<Size> {
        if let Some(scaffold) =
            (&*self.widget as &dyn Any).downcast_ref::<crate::widgets::Scaffold>()
        {
            return self
                .children
                .iter()
                .enumerate()
                .map(|(index, child)| child.layout(scaffold.child_constraints(index, constraints)))
                .collect();
        }

        if self.widget.widget_type_id() == std::any::TypeId::of::<crate::widgets::Row>() {
            return compute_flex_child_sizes(
                self.children.iter().map(|child| child.widget.as_ref()),
                constraints,
                parent_size,
                Axis::Horizontal,
            );
        }

        if self.widget.widget_type_id() == std::any::TypeId::of::<crate::widgets::Column>() {
            return compute_flex_child_sizes(
                self.children.iter().map(|child| child.widget.as_ref()),
                constraints,
                parent_size,
                Axis::Vertical,
            );
        }

        self.children
            .iter()
            .enumerate()
            .map(|(index, child)| child.layout(self.widget.child_constraints(index, constraints)))
            .collect()
    }

    /// Dispatches an event to this element and its children, returning true if handled.
    pub fn dispatch_event(&mut self, event: &crate::events::Event) -> bool {
        if let crate::events::Event::Window(crate::events::WindowEvent::Focused(focused)) = event {
            self.pointer_dragging = false;
            self.pointer_capture = None;
            if !*focused {
                self.clear_focus_states();
                self.clear_hover_path();
                self.focus_manager = crate::events::FocusManager::default();
                return true;
            }
            return false;
        }

        if matches!(
            event,
            crate::events::Event::Window(crate::events::WindowEvent::PointerLeft)
        ) {
            self.pointer_dragging = false;
            self.pointer_capture = None;
            self.clear_hover_path();
            return true;
        }

        if let crate::events::Event::Pointer(pointer) = event {
            match pointer.phase {
                crate::events::PointerPhase::Down
                    if pointer.button == Some(crate::events::PointerButton::Left) =>
                {
                    self.pointer_dragging = true;
                }
                crate::events::PointerPhase::Up | crate::events::PointerPhase::Scroll
                    if pointer.button == Some(crate::events::PointerButton::Left)
                        || matches!(pointer.phase, crate::events::PointerPhase::Up) =>
                {
                    self.pointer_dragging = false;
                }
                _ => {}
            }
        }

        if let crate::events::Event::Pointer(pointer) = event
            && self.pointer_capture.is_some()
            && matches!(
                pointer.phase,
                crate::events::PointerPhase::Move | crate::events::PointerPhase::Up
            )
        {
            let capture_id = self.pointer_capture.unwrap();
            if let Some(target) = self.find_by_id(capture_id) {
                let handled = target.dispatch_event(event);
                let hover_handled = if matches!(pointer.phase, crate::events::PointerPhase::Move) {
                    let previous_hover_id = self.pointer_hover;
                    let hover_target_id = self
                        .children
                        .iter()
                        .rev()
                        .find(|child| child.hit_test(pointer.position))
                        .map(Element::id);
                    self.pointer_hover = hover_target_id;

                    let previous_handled = previous_hover_id
                        .filter(|hover_id| {
                            *hover_id != capture_id && Some(*hover_id) != hover_target_id
                        })
                        .and_then(|hover_id| {
                            self.find_by_id(hover_id)
                                .map(|previous| previous.dispatch_event(event))
                        })
                        .unwrap_or(false);
                    let current_handled = hover_target_id
                        .filter(|hover_id| *hover_id != capture_id)
                        .and_then(|hover_id| {
                            self.find_by_id(hover_id)
                                .map(|current| current.dispatch_event(event))
                        })
                        .unwrap_or(false);
                    previous_handled || current_handled
                } else {
                    false
                };
                if matches!(pointer.phase, crate::events::PointerPhase::Up) {
                    self.pointer_capture = None;
                }
                return handled || hover_handled;
            }
            self.pointer_capture = None;
        }

        if matches!(event, crate::events::Event::Focus(_)) {
            let focused_path = self
                .focus_paths()
                .into_iter()
                .find(|path| self.element_at_path(path).widget.is_focused());
            let Some(path) = focused_path else {
                return false;
            };
            let element = self.element_at_path(&path);
            return element.widget.as_mut().handle_event(event, element.bounds);
        }

        if let crate::events::Event::Key(key_event) = event
            && key_event.state == crate::events::ElementState::Pressed
            && key_event.key == crate::events::Key::Named(crate::events::NamedKey::Tab)
        {
            if key_event.modifiers.shift {
                self.focus_previous();
            } else {
                self.focus_next();
            }
            return true;
        }

        if let crate::events::Event::Pointer(pointer) = event {
            let point = pointer.position;
            let previous_hover_id = if matches!(pointer.phase, crate::events::PointerPhase::Move) {
                self.pointer_hover
            } else {
                None
            };
            let mut target_id = None;
            let mut handled = false;
            for child in self.children.iter_mut().rev() {
                if child.hit_test(point) {
                    target_id = Some(child.id());
                    handled = child.dispatch_event(event);
                    if handled {
                        if matches!(pointer.phase, crate::events::PointerPhase::Down)
                            && pointer.button == Some(crate::events::PointerButton::Left)
                        {
                            self.pointer_capture = Some(child.id());
                        }
                        if matches!(pointer.phase, crate::events::PointerPhase::Up) {
                            self.pointer_capture = None;
                        }
                        break;
                    }
                }
            }
            if matches!(
                pointer.phase,
                crate::events::PointerPhase::Move | crate::events::PointerPhase::Down
            ) {
                self.pointer_hover = target_id;
            }
            if let Some(previous_id) =
                previous_hover_id.filter(|previous_id| Some(*previous_id) != target_id)
                && let Some(previous) = self.find_by_id(previous_id)
            {
                previous.dispatch_event(event);
            }
            if handled {
                if matches!(pointer.phase, crate::events::PointerPhase::Up) {
                    self.pointer_dragging = false;
                }
                return true;
            }
            if target_id.is_none() && matches!(pointer.phase, crate::events::PointerPhase::Up) {
                self.pointer_capture = None;
            }
        }

        if self.widget.as_mut().handle_event_with_state(
            event,
            self.bounds,
            self.node_state.as_any_mut(),
        ) {
            return true;
        }

        if self.widget.as_mut().handle_event(event, self.bounds) {
            return true;
        }

        for child in self.children.iter_mut().rev() {
            if child.dispatch_event(event) {
                return true;
            }
        }

        false
    }

    /// Moves focus to the next focusable descendant in the tree.
    pub fn focus_next(&mut self) -> bool {
        self.move_focus(true)
    }

    /// Moves focus to the previous focusable descendant in the tree.
    pub fn focus_previous(&mut self) -> bool {
        self.move_focus(false)
    }

    /// Returns true when the point falls within this element or any descendant.
    pub fn hit_test(&self, point: Offset) -> bool {
        if self.widget.clips_children() && !crate::events::point_in_rect(self.bounds, point) {
            return false;
        }
        self.children
            .iter()
            .rev()
            .any(|child| child.hit_test(point))
            || self.widget.as_ref().hit_test(point, self.bounds)
    }

    pub(crate) fn hit_path(&self, point: Offset) -> Vec<ElementId> {
        let mut path = Vec::new();
        self.collect_hit_path(point, &mut path);
        path
    }

    pub(crate) fn path_to_id(&self, id: ElementId) -> Option<Vec<ElementId>> {
        let mut path = Vec::new();
        self.collect_path_to_id(id, &mut path).then_some(path)
    }

    pub(crate) fn focusable_ids(&self, scope_root: Option<ElementId>) -> Vec<ElementId> {
        let scope = match scope_root {
            Some(id) => self.find_ref_by_id(id),
            None => Some(self),
        };
        let mut ids = Vec::new();
        if let Some(scope) = scope {
            scope.collect_focusable_ids(&mut ids);
        }
        ids
    }

    pub(crate) fn is_focusable_id(&self, id: ElementId) -> bool {
        self.find_ref_by_id(id)
            .is_some_and(|element| element.widget.is_focusable())
    }

    pub(crate) fn focused_id(&self) -> Option<ElementId> {
        if self.widget.is_focused() {
            return Some(self.id);
        }
        self.children.iter().find_map(Element::focused_id)
    }

    pub(crate) fn set_focus_target(&mut self, target: Option<ElementId>) -> bool {
        if target.is_some_and(|id| !self.is_focusable_id(id)) {
            return false;
        }
        self.clear_focus_states();
        let Some(target) = target else {
            return true;
        };
        let Some(element) = self.find_by_id(target) else {
            return false;
        };
        let focused = element.widget.as_mut().set_focused(true);
        element
            .widget
            .as_mut()
            .capture_state(element.node_state.as_any_mut());
        focused
    }

    pub(crate) fn dispatch_to_id(
        &mut self,
        id: ElementId,
        event: &crate::events::Event,
        context: &mut crate::events::EventCtx,
    ) -> crate::events::EventResult {
        let Some(element) = self.find_by_id(id) else {
            return crate::events::EventResult::Ignored;
        };
        let result = element.widget.as_mut().handle_event_with_context(
            event,
            element.bounds,
            element.node_state.as_any_mut(),
            context,
        );
        element
            .widget
            .as_mut()
            .capture_state(element.node_state.as_any_mut());
        result
    }

    pub(crate) fn dispatch_path(
        &mut self,
        path: &[ElementId],
        event: &crate::events::Event,
        context: &mut crate::events::EventCtx,
    ) -> crate::events::EventResult {
        let mut result = crate::events::EventResult::Ignored;
        for id in path.iter().rev() {
            result = self.dispatch_to_id(*id, event, context);
            if result == crate::events::EventResult::Handled || context.propagation_stopped() {
                break;
            }
        }
        if context.propagation_stopped() {
            crate::events::EventResult::Handled
        } else {
            result
        }
    }

    fn move_focus(&mut self, forward: bool) -> bool {
        let paths = self.focus_paths();
        if paths.is_empty() {
            return false;
        }

        let current_index = paths
            .iter()
            .position(|path| self.element_at_path(path).widget.is_focused());
        let mut manager = crate::events::FocusManager::new().set_order(0..paths.len());
        let next_index = match current_index {
            Some(index) => {
                manager.request_focus(index);
                if forward {
                    manager.next()
                } else {
                    manager.previous()
                }
            }
            None => manager.request_focus(if forward { 0 } else { paths.len() - 1 }),
        };
        let Some(next_index) = next_index else {
            return false;
        };
        self.focus_manager = manager;

        self.clear_focus_states();
        let element = self.element_at_path(&paths[next_index]);
        element.widget.as_mut().set_focused(true);
        element
            .widget
            .as_mut()
            .capture_state(element.node_state.as_any_mut());
        true
    }

    fn clear_focus_states(&mut self) {
        self.widget.as_mut().set_focused(false);
        self.widget
            .as_mut()
            .capture_state(self.node_state.as_any_mut());
        for child in &mut self.children {
            child.clear_focus_states();
        }
    }

    fn clear_hover_path(&mut self) {
        let hovered_child = self.pointer_hover.take();
        let event = crate::events::Event::Window(crate::events::WindowEvent::PointerLeft);
        self.widget.as_mut().handle_event(&event, self.bounds);
        self.widget
            .as_mut()
            .capture_state(self.node_state.as_any_mut());
        if let Some(child_id) = hovered_child
            && let Some(child) = self.find_by_id(child_id)
        {
            child.clear_hover_path();
        }
    }

    fn focus_paths(&self) -> Vec<Vec<usize>> {
        let mut paths = Vec::new();
        self.collect_focus_paths(&mut Vec::new(), &mut paths);
        paths
    }

    fn collect_focus_paths(&self, prefix: &mut [usize], paths: &mut Vec<Vec<usize>>) {
        if self.widget.is_focusable() {
            paths.push(prefix.to_owned());
        }

        for (index, child) in self.children.iter().enumerate() {
            let mut next_prefix = prefix.to_owned();
            next_prefix.push(index);
            child.collect_focus_paths(&mut next_prefix, paths);
        }
    }

    fn element_at_path<'a>(&'a mut self, path: &[usize]) -> &'a mut Element {
        let mut current = self;
        for &index in path {
            current = &mut current.children[index];
        }
        current
    }

    fn find_by_id(&mut self, id: ElementId) -> Option<&mut Element> {
        if self.id == id {
            return Some(self);
        }

        for child in &mut self.children {
            if let Some(found) = child.find_by_id(id) {
                return Some(found);
            }
        }

        None
    }

    fn find_ref_by_id(&self, id: ElementId) -> Option<&Element> {
        if self.id == id {
            return Some(self);
        }
        self.children
            .iter()
            .find_map(|child| child.find_ref_by_id(id))
    }

    fn collect_hit_path(&self, point: Offset, path: &mut Vec<ElementId>) -> bool {
        if !self.hit_test(point) {
            return false;
        }
        path.push(self.id);
        if let Some(child) = self
            .children
            .iter()
            .rev()
            .find(|child| child.hit_test(point))
        {
            child.collect_hit_path(point, path);
        }
        true
    }

    fn collect_path_to_id(&self, id: ElementId, path: &mut Vec<ElementId>) -> bool {
        path.push(self.id);
        if self.id == id {
            return true;
        }
        for child in &self.children {
            if child.collect_path_to_id(id, path) {
                return true;
            }
        }
        path.pop();
        false
    }

    fn collect_focusable_ids(&self, ids: &mut Vec<ElementId>) {
        if self.widget.is_focusable() {
            ids.push(self.id);
        }
        for child in &self.children {
            child.collect_focusable_ids(ids);
        }
    }

    pub(crate) fn contains_id(&self, id: ElementId) -> bool {
        self.id == id || self.children.iter().any(|child| child.contains_id(id))
    }

    /// Returns whether this element or a descendant needs rebuilding.
    pub fn needs_rebuild(&self) -> bool {
        self.dirty.dirty.get() || self.children.iter().any(Self::needs_rebuild)
    }

    /// Reconciles this element with a new widget description.
    ///
    /// Returns `true` when this element was retained because its widget type and
    /// key still match; otherwise this node is replaced and the method returns
    /// `false`.
    pub fn rebuild(&mut self, widget: impl Widget + 'static) -> bool {
        self.rebuild_boxed(Box::new(widget))
    }

    /// Rebuilds this tree from `build` only when a state signal has changed.
    ///
    /// Returns `true` if the builder ran.
    pub fn rebuild_if_dirty<W>(&mut self, build: impl FnOnce() -> W) -> bool
    where
        W: Widget + 'static,
    {
        if !self.needs_rebuild() {
            return false;
        }

        self.rebuild(build());
        true
    }

    pub(crate) fn refresh_dirty_elements(&mut self, dirty_ids: &[ElementId]) -> usize {
        let mut refreshed = 0;
        if dirty_ids.contains(&self.id)
            && self.dirty.dirty.replace(false)
            && deps_changed(&self.deps)
        {
            self.reconcile_children();
            refreshed += 1;
        }
        for child in &mut self.children {
            refreshed += child.refresh_dirty_elements(dirty_ids);
        }
        refreshed
    }

    fn from_boxed(widget: Child, dirty_queue: Rc<DirtyQueue>) -> Self {
        Self::from_boxed_in(widget, dirty_queue, Scope::new())
    }

    fn from_boxed_in(widget: Child, dirty_queue: Rc<DirtyQueue>, scope: Scope) -> Self {
        let id = ElementId::unique();
        let dirty = Rc::new(ElementDirty {
            id,
            dirty: Cell::new(false),
            queue: Rc::downgrade(&dirty_queue),
        });
        let (new_children, deps) = build_children(widget.as_ref(), id, &scope);
        let subscriptions = resubscribe(Vec::new(), &deps, &dirty);
        let children = new_children
            .into_iter()
            .map(|child| Self::from_boxed_in(child, dirty_queue.clone(), scope.child()))
            .collect();

        let node_state = NodeState::from_boxed(widget.create_state());

        Self {
            id,
            widget,
            node_state,
            children,
            deps,
            subscriptions,
            dirty,
            dirty_queue,
            bounds: crate::core::Rect::default(),
            scope,
            pointer_dragging: false,
            pointer_capture: None,
            pointer_hover: None,
            focus_manager: crate::events::FocusManager::default(),
        }
    }

    fn rebuild_boxed(&mut self, widget: Child) -> bool {
        if !same_identity(self.widget.as_ref(), widget.as_ref()) {
            let dirty_queue = self.dirty_queue.clone();
            let parent_scope = self.scope.parent().cloned();
            self.unmount();
            let scope = parent_scope.map_or_else(Scope::new, |parent| parent.child());
            *self = Self::from_boxed_in(widget, dirty_queue, scope);
            return false;
        }

        if !self.dirty.dirty.get() && !widget.should_update(self.widget.as_ref()) {
            return true;
        }

        let (new_children, deps) = build_children(widget.as_ref(), self.id, &self.scope);
        self.dirty.dirty.set(false);
        self.subscriptions =
            resubscribe(std::mem::take(&mut self.subscriptions), &deps, &self.dirty);
        self.deps = deps;
        self.widget = widget;
        self.widget.as_mut().sync_state(self.node_state.as_any());

        self.reconcile_children_from(new_children);
        true
    }

    fn reconcile_children(&mut self) {
        let (new_children, deps) = build_children(self.widget.as_ref(), self.id, &self.scope);
        self.subscriptions =
            resubscribe(std::mem::take(&mut self.subscriptions), &deps, &self.dirty);
        self.deps = deps;
        self.reconcile_children_from(new_children);
    }

    fn reconcile_children_from(&mut self, new_children: Vec<Child>) {
        let dirty_queue = self.dirty_queue.clone();
        let mut old_children = std::mem::take(&mut self.children)
            .into_iter()
            .map(Some)
            .collect::<Vec<_>>();
        let mut children = Vec::with_capacity(new_children.len());
        let mut used = vec![false; old_children.len()];

        for child in new_children {
            let match_index = if let Some(key) = child.key() {
                old_children
                    .iter()
                    .enumerate()
                    .find(|(index, old_child)| {
                        !used[*index]
                            && old_child.as_ref().is_some_and(|old_child| {
                                old_child.widget.key().is_some_and(|old_key| old_key == key)
                            })
                    })
                    .map(|(index, _)| index)
            } else {
                old_children
                    .iter()
                    .enumerate()
                    .find(|(index, old_child)| {
                        !used[*index]
                            && old_child.as_ref().is_some_and(|old_child| {
                                same_identity(old_child.widget.as_ref(), child.as_ref())
                            })
                    })
                    .map(|(index, _)| index)
            };

            match match_index {
                Some(index) => {
                    used[index] = true;
                    let Some(mut old_child) = old_children[index].take() else {
                        continue;
                    };
                    old_child.rebuild_boxed(child);
                    children.push(old_child);
                }
                None => children.push(Self::from_boxed_in(
                    child,
                    dirty_queue.clone(),
                    self.scope.child(),
                )),
            }
        }

        if self
            .pointer_capture
            .is_some_and(|id| !children.iter().any(|child| child.contains_id(id)))
        {
            self.pointer_capture = None;
            self.pointer_dragging = false;
        }
        if self
            .pointer_hover
            .is_some_and(|id| !children.iter().any(|child| child.contains_id(id)))
        {
            self.pointer_hover = None;
        }

        for old_child in old_children.into_iter().flatten() {
            let mut old_child = old_child;
            old_child.unmount();
        }

        self.children = children;
    }

    /// Unmounts this element and its descendants.
    pub fn unmount(&mut self) {
        self.dirty.dirty.set(false);
        self.subscriptions.clear();
        self.pointer_capture = None;
        self.pointer_hover = None;
        self.pointer_dragging = false;
        self.widget.as_mut().set_focused(false);
        self.widget
            .as_mut()
            .capture_state(self.node_state.as_any_mut());
        let pointer_left = crate::events::Event::Window(crate::events::WindowEvent::PointerLeft);
        self.widget
            .as_mut()
            .handle_event(&pointer_left, self.bounds);
        self.widget
            .as_mut()
            .capture_state(self.node_state.as_any_mut());
        for child in &mut self.children {
            child.unmount();
        }
        self.widget.as_ref().unmounted(&self.scope);
        self.scope.dispose();
    }
}

/// Builds a widget's children under a tracking scope, merging the widget's declared
/// `state_signals()` into the tracked dependency list.
fn build_children(widget: &dyn Widget, id: ElementId, scope: &Scope) -> (Vec<Child>, Dependencies) {
    let mut context = BuildContext::new(id, scope.clone());
    let (children, mut deps) = track(|| widget.build(&mut context));
    for signal in widget.state_signals() {
        let source = signal.source();
        if !deps
            .iter()
            .any(|(existing, _)| Rc::ptr_eq(existing, &source))
        {
            let revision = source.revision();
            deps.push((source, revision));
        }
    }
    (children, deps)
}

/// Subscribes `dirty` to every dependency, reusing existing subscriptions for sources
/// that are still read and dropping the ones that no longer are.
fn resubscribe(
    mut existing: Vec<(Rc<dyn Source>, Subscription)>,
    deps: &Dependencies,
    dirty: &Rc<ElementDirty>,
) -> Vec<(Rc<dyn Source>, Subscription)> {
    let subscriber: Rc<dyn Subscriber> = dirty.clone();
    let mut next = Vec::with_capacity(deps.len());
    for (source, _) in deps {
        if let Some(position) = existing
            .iter()
            .position(|(current, _)| Rc::ptr_eq(current, source))
        {
            next.push(existing.swap_remove(position));
        } else {
            let subscription = Subscription::new(source.clone(), Rc::downgrade(&subscriber));
            next.push((source.clone(), subscription));
        }
    }
    next
}

fn same_identity(left: &dyn Widget, right: &dyn Widget) -> bool {
    left.widget_type_id() == right.widget_type_id() && left.key() == right.key()
}

#[derive(Clone, Copy)]
enum Axis {
    Horizontal,
    Vertical,
}

fn compute_flex_child_sizes<'a>(
    children: impl Iterator<Item = &'a dyn Widget>,
    constraints: BoxConstraints,
    _parent_size: Size,
    axis: Axis,
) -> Vec<Size> {
    let children: Vec<&dyn Widget> = children.collect();
    let max_main = match axis {
        Axis::Horizontal => constraints.max.width,
        Axis::Vertical => constraints.max.height,
    };

    let mut child_sizes = vec![Size::default(); children.len()];
    let mut fixed_main = 0.0_f32;
    let mut total_flex = 0.0_f64;
    let mut flexible: Vec<(usize, f32)> = Vec::new();

    for (index, child) in children.iter().enumerate() {
        if let Some(flex) = flex_weight(*child) {
            total_flex += f64::from(flex);
            flexible.push((index, flex));
            continue;
        }

        // Like a Flutter flex: non-flexible children see an unbounded main axis, so a nested
        // Column/Row sizes to its content instead of filling the parent's extent.
        let child_constraints = match axis {
            Axis::Horizontal => BoxConstraints::new(
                Size::new(0.0, 0.0),
                Size::new(f32::INFINITY, constraints.max.height),
            ),
            Axis::Vertical => BoxConstraints::new(
                Size::new(0.0, 0.0),
                Size::new(constraints.max.width, f32::INFINITY),
            ),
        };
        let size = child.layout(child_constraints);
        fixed_main += match axis {
            Axis::Horizontal => size.width,
            Axis::Vertical => size.height,
        };
        child_sizes[index] = size;
    }

    if total_flex <= 0.0 {
        return child_sizes;
    }

    let mut remaining_main = (max_main - fixed_main).max(0.0);
    let mut remaining_flex = total_flex;

    for (index, flex) in flexible {
        let allocation = if max_main.is_finite() && remaining_flex > 0.0 {
            let value = (f64::from(remaining_main) * f64::from(flex) / remaining_flex) as f32;
            remaining_main = (remaining_main - value).max(0.0);
            remaining_flex -= f64::from(flex);
            value
        } else {
            0.0
        };

        let child_constraints = match axis {
            Axis::Horizontal => BoxConstraints::new(
                Size::new(allocation, 0.0),
                Size::new(allocation, constraints.max.height),
            ),
            Axis::Vertical => BoxConstraints::new(
                Size::new(0.0, allocation),
                Size::new(constraints.max.width, allocation),
            ),
        };
        child_sizes[index] = children[index].layout(child_constraints);
    }

    child_sizes
}

fn flex_weight(widget: &dyn Widget) -> Option<f32> {
    widget
        .flex_factor()
        .filter(|flex| flex.is_finite() && *flex > 0.0)
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use super::Element;
    use crate::widgets::{Button, Column};
    use crate::{
        core::{Child, Key, Rect, State, StateSignal, Widget},
        events::{Event, PointerButton, PointerEvent, PointerPhase},
    };

    struct TestWidget {
        key: Option<Key>,
        state: State<u32>,
        child_count: usize,
    }

    impl TestWidget {
        fn new(state: State<u32>, child_count: usize) -> Self {
            Self {
                key: None,
                state,
                child_count,
            }
        }

        fn keyed(mut self, key: &str) -> Self {
            self.key = Some(Key::new(key));
            self
        }
    }

    impl Widget for TestWidget {
        fn key(&self) -> Option<&Key> {
            self.key.as_ref()
        }

        fn children(&self) -> Vec<Child> {
            (0..self.child_count)
                .map(|_| Self::new(self.state.clone(), 0).boxed())
                .collect()
        }

        fn state_signals(&self) -> Vec<StateSignal> {
            vec![self.state.signal()]
        }
    }

    struct OtherWidget {
        key: Key,
    }

    impl Widget for OtherWidget {
        fn key(&self) -> Option<&Key> {
            Some(&self.key)
        }
    }

    struct StatefulTracker {
        count: usize,
    }

    impl Widget for StatefulTracker {
        fn create_state(&self) -> Box<dyn std::any::Any> {
            Box::new(self.count)
        }

        fn handle_event_with_state(
            &mut self,
            _event: &crate::events::Event,
            _bounds: Rect,
            state: &mut dyn std::any::Any,
        ) -> bool {
            let counter = state.downcast_mut::<usize>().expect("expected usize state");
            *counter += 1;
            true
        }
    }

    #[test]
    fn node_state_is_created_and_reused_for_stateful_events() {
        let mut element = Element::new(StatefulTracker { count: 4 });

        assert!(element.dispatch_event(&Event::Pointer(PointerEvent::new(
            PointerPhase::Move,
            crate::core::Offset::new(5.0, 5.0)
        ),)));
        assert_eq!(*element.node_state.get_ref::<usize>(), 5);
    }

    #[test]
    fn column_button_keeps_its_intrinsic_width_in_full_width_layout() {
        let mut element = Element::new(Column::new().child(Button::new("Continue")));
        let size = crate::core::Size::new(960.0, 640.0);
        element.set_bounds(Rect::new(0.0, 0.0, size.width, size.height));

        element.layout_tree(crate::layout::BoxConstraints::tight(size));

        assert_eq!(element.children()[0].bounds().width, 120.0);
    }

    #[test]
    fn state_changes_mark_the_tree_dirty_until_rebuilt() {
        let state = State::new(0);
        let mut element = Element::new(TestWidget::new(state.clone(), 1));
        let mut build_count = 0;

        assert_eq!(element.children().len(), 1);
        assert!(!element.needs_rebuild());

        state.set(1);
        assert!(element.needs_rebuild());
        assert!(element.rebuild_if_dirty(|| {
            build_count += 1;
            TestWidget::new(state.clone(), 2)
        }));

        assert_eq!(build_count, 1);
        assert_eq!(element.children().len(), 2);
        assert!(!element.needs_rebuild());
        assert_eq!(state.get(), 1);
    }

    struct StateChildren(State<usize>);

    impl Widget for StateChildren {
        fn children(&self) -> Vec<Child> {
            (0..self.0.get())
                .map(|_| crate::widgets::Button::new("Item").boxed())
                .collect()
        }

        fn state_signals(&self) -> Vec<StateSignal> {
            vec![self.0.signal()]
        }
    }

    #[test]
    fn dirty_tree_refresh_rebuilds_children_from_current_widget_state() {
        let state = State::new(1);
        let mut element = Element::new(StateChildren(state.clone()));
        assert_eq!(element.children().len(), 1);

        state.set(2);

        let dirty_ids = element.dirty_queue.take_dirty();
        assert_eq!(element.refresh_dirty_elements(&dirty_ids), 1);
        assert_eq!(element.children().len(), 2);
        assert!(!element.needs_rebuild());
        let dirty_ids = element.dirty_queue.take_dirty();
        assert_eq!(element.refresh_dirty_elements(&dirty_ids), 0);
    }

    #[test]
    fn compatible_widget_rebuild_retains_the_element() {
        let state = State::new(0);
        let mut element = Element::new(TestWidget::new(state.clone(), 1).keyed("root"));

        assert!(element.rebuild(TestWidget::new(state, 2).keyed("root")));
        assert_eq!(element.children().len(), 2);
    }

    #[test]
    fn different_widget_type_or_key_replaces_the_element() {
        let state = State::new(0);
        let mut element = Element::new(TestWidget::new(state.clone(), 0).keyed("first"));

        assert!(!element.rebuild(TestWidget::new(state.clone(), 0).keyed("second")));
        assert!(!element.rebuild(OtherWidget {
            key: Key::new("second"),
        }));
    }

    #[test]
    fn descendant_state_changes_mark_the_root_dirty() {
        let state = State::new(0);
        let element = Element::new(TestWidget::new(state.clone(), 1));

        state.set(1);

        assert!(element.needs_rebuild());
    }

    #[test]
    fn focus_traversal_uses_root_order_and_starts_at_first_enabled_child() {
        let mut root = Element::new(
            Column::new()
                .child(Button::new("First"))
                .child(Button::new("Disabled").disabled(true))
                .child(Button::new("Last")),
        );

        assert!(root.focus_next());
        assert!(root.children()[0].has_focus());
        assert!(!root.children()[1].has_focus());
        assert!(!root.children()[2].has_focus());

        assert!(root.focus_next());
        assert!(!root.children()[0].has_focus());
        assert!(!root.children()[1].has_focus());
        assert!(root.children()[2].has_focus());

        assert!(root.focus_next());
        assert!(root.children()[0].has_focus());
    }

    #[test]
    fn reverse_focus_traversal_without_current_focus_starts_at_last_enabled_child() {
        let mut root = Element::new(
            Column::new()
                .child(Button::new("First"))
                .child(Button::new("Disabled").disabled(true))
                .child(Button::new("Last")),
        );

        assert!(root.focus_previous());
        assert!(!root.children()[0].has_focus());
        assert!(!root.children()[1].has_focus());
        assert!(root.children()[2].has_focus());

        assert!(root.focus_previous());
        assert!(root.children()[0].has_focus());
    }

    struct HoverWidget {
        hovered: Rc<Cell<bool>>,
        pointer_left_count: Rc<Cell<usize>>,
    }

    impl HoverWidget {
        fn new(hovered: Rc<Cell<bool>>, pointer_left_count: Rc<Cell<usize>>) -> Self {
            Self {
                hovered,
                pointer_left_count,
            }
        }
    }

    impl Widget for HoverWidget {
        fn handle_event(&mut self, event: &crate::events::Event, bounds: Rect) -> bool {
            match event {
                crate::events::Event::Pointer(pointer) => {
                    self.hovered
                        .set(crate::events::point_in_rect(bounds, pointer.position));
                    true
                }
                crate::events::Event::Window(crate::events::WindowEvent::PointerLeft) => {
                    self.hovered.set(false);
                    self.pointer_left_count
                        .set(self.pointer_left_count.get() + 1);
                    true
                }
                _ => false,
            }
        }

        fn hit_test(&self, point: crate::core::Offset, bounds: Rect) -> bool {
            crate::events::point_in_rect(bounds, point)
        }
    }

    #[test]
    fn focus_events_are_delivered_only_to_the_focused_widget() {
        let mut root = Element::new(
            Column::new()
                .child(Button::new("First"))
                .child(Button::new("Second")),
        );

        assert!(root.focus_next());
        assert!(root.dispatch_event(&crate::events::Event::Focus(
            crate::events::FocusEvent::gained(),
        )));

        assert!(root.children()[0].has_focus());
        assert!(!root.children()[1].has_focus());
    }

    #[test]
    fn pointer_move_clears_hover_state_from_the_previous_button() {
        let first_hovered = Rc::new(Cell::new(false));
        let second_hovered = Rc::new(Cell::new(false));
        let third_hovered = Rc::new(Cell::new(false));
        let third_pointer_left_count = Rc::new(Cell::new(0));
        let mut root = Element::new(
            Column::new()
                .child(HoverWidget::new(
                    first_hovered.clone(),
                    Rc::new(Cell::new(0)),
                ))
                .child(HoverWidget::new(
                    second_hovered.clone(),
                    Rc::new(Cell::new(0)),
                ))
                .child(HoverWidget::new(
                    third_hovered.clone(),
                    third_pointer_left_count.clone(),
                )),
        );

        let bounds = Rect::new(0.0, 0.0, 100.0, 60.0);
        root.set_bounds(bounds);
        root.children_mut()[0].set_bounds(Rect::new(0.0, 0.0, 80.0, 20.0));
        root.children_mut()[1].set_bounds(Rect::new(0.0, 20.0, 80.0, 20.0));
        root.children_mut()[2].set_bounds(Rect::new(0.0, 40.0, 80.0, 20.0));

        root.dispatch_event(&crate::events::Event::Pointer(
            crate::events::PointerEvent::new(
                crate::events::PointerPhase::Move,
                crate::core::Offset::new(10.0, 10.0),
            ),
        ));
        assert!(first_hovered.get());
        let unrelated_leave_count = third_pointer_left_count.get();

        root.dispatch_event(&crate::events::Event::Pointer(
            crate::events::PointerEvent::new(
                crate::events::PointerPhase::Move,
                crate::core::Offset::new(10.0, 30.0),
            ),
        ));
        assert!(!first_hovered.get());
        assert!(second_hovered.get());
        assert_eq!(third_pointer_left_count.get(), unrelated_leave_count);
    }

    #[test]
    fn window_blur_clears_focus_state_across_the_tree() {
        let mut root = Element::new(
            Column::new()
                .child(Button::new("First"))
                .child(Button::new("Second")),
        );

        assert!(root.focus_next());
        assert!(root.has_focus());
        assert!(root.dispatch_event(&crate::events::Event::Window(
            crate::events::WindowEvent::Focused(false),
        )));
        assert!(!root.has_focus());
        assert!(!root.children()[0].has_focus());
        assert!(!root.children()[1].has_focus());
    }

    #[test]
    fn unmount_clears_focus_state_from_removed_children() {
        struct FocusProbe {
            focused: Rc<Cell<bool>>,
            hovered: Rc<Cell<bool>>,
        }

        impl Widget for FocusProbe {
            fn handle_event(&mut self, event: &crate::events::Event, bounds: Rect) -> bool {
                match event {
                    crate::events::Event::Pointer(pointer)
                        if matches!(pointer.phase, crate::events::PointerPhase::Move) =>
                    {
                        self.hovered
                            .set(crate::events::point_in_rect(bounds, pointer.position));
                        true
                    }
                    crate::events::Event::Window(crate::events::WindowEvent::PointerLeft) => {
                        self.hovered.set(false);
                        true
                    }
                    _ => false,
                }
            }

            fn hit_test(&self, point: crate::core::Offset, bounds: Rect) -> bool {
                crate::events::point_in_rect(bounds, point)
            }

            fn is_focusable(&self) -> bool {
                true
            }

            fn is_focused(&self) -> bool {
                self.focused.get()
            }

            fn set_focused(&mut self, focused: bool) -> bool {
                self.focused.set(focused);
                true
            }
        }

        let focused = Rc::new(Cell::new(false));
        let hovered = Rc::new(Cell::new(false));
        let mut root = Element::new(Column::new().child(FocusProbe {
            focused: focused.clone(),
            hovered: hovered.clone(),
        }));
        root.children_mut()[0].set_bounds(Rect::new(0.0, 0.0, 20.0, 20.0));

        assert!(root.dispatch_event(&Event::Pointer(PointerEvent::new(
            PointerPhase::Move,
            crate::core::Offset::new(5.0, 5.0),
        ))));
        assert!(hovered.get());

        assert!(root.focus_next());
        assert!(focused.get());
        assert!(root.rebuild(Column::new()));
        assert!(!focused.get());
        assert!(!root.has_focus());
        assert!(!hovered.get());
    }

    #[test]
    fn replacing_focused_element_clears_old_focus_state() {
        struct FocusProbe {
            focused: Rc<Cell<bool>>,
        }

        impl Widget for FocusProbe {
            fn is_focusable(&self) -> bool {
                true
            }

            fn is_focused(&self) -> bool {
                self.focused.get()
            }

            fn set_focused(&mut self, focused: bool) -> bool {
                self.focused.set(focused);
                true
            }
        }

        let focused = Rc::new(Cell::new(false));
        let mut element = Element::new(FocusProbe {
            focused: focused.clone(),
        });

        assert!(element.focus_next());
        assert!(focused.get());
        assert!(!element.rebuild(Button::new("Replacement")));
        assert!(!focused.get());
    }

    #[test]
    fn reconcile_clears_pointer_capture_when_target_is_removed() {
        let mut root = Element::new(Column::new().child(Button::new("Remove me")));
        root.set_bounds(Rect::new(0.0, 0.0, 100.0, 40.0));
        root.layout_tree(crate::layout::BoxConstraints::tight(
            crate::core::Size::new(100.0, 40.0),
        ));

        assert!(
            root.dispatch_event(&Event::Pointer(
                PointerEvent::new(PointerPhase::Down, crate::core::Offset::new(10.0, 10.0))
                    .with_button(PointerButton::Left),
            ))
        );
        assert!(root.pointer_capture.is_some());
        assert!(root.pointer_dragging);

        assert!(root.rebuild(Column::new()));

        assert!(root.pointer_capture.is_none());
        assert!(!root.pointer_dragging);
    }

    #[test]
    fn layout_tree_propagates_bounds_to_the_root_and_children() {
        let mut root = Element::new(Column::new().child(Button::new("First")));
        let size = root.layout_tree(crate::layout::BoxConstraints::tight(
            crate::core::Size::new(200.0, 100.0),
        ));

        assert_eq!(size, crate::core::Size::new(200.0, 100.0));
        assert_eq!(root.bounds(), Rect::new(0.0, 0.0, 200.0, 100.0));
        assert_ne!(root.children()[0].bounds(), Rect::default());
    }

    #[test]
    fn child_bounds_accumulate_parent_origins_and_local_offsets() {
        let click_count = Rc::new(Cell::new(0));

        struct OffsetParent {
            click_count: Rc<Cell<usize>>,
        }

        impl Widget for OffsetParent {
            fn children(&self) -> Vec<Child> {
                vec![
                    OffsetChild {
                        click_count: self.click_count.clone(),
                    }
                    .boxed(),
                ]
            }

            fn layout(&self, constraints: crate::layout::BoxConstraints) -> crate::core::Size {
                constraints.constrain(crate::core::Size::new(80.0, 40.0))
            }

            fn child_offset(
                &self,
                _index: usize,
                parent: crate::core::Size,
                child: crate::core::Size,
            ) -> crate::core::Offset {
                assert_eq!(parent, crate::core::Size::new(80.0, 40.0));
                assert_eq!(child, crate::core::Size::new(80.0, 40.0));
                crate::core::Offset::new(5.0, 7.0)
            }
        }

        struct OffsetChild {
            click_count: Rc<Cell<usize>>,
        }

        impl Widget for OffsetChild {
            fn children(&self) -> Vec<Child> {
                let click_count = self.click_count.clone();
                vec![
                    Button::new("Grandchild")
                        .on_click(move || click_count.set(click_count.get() + 1))
                        .boxed(),
                ]
            }

            fn layout(&self, constraints: crate::layout::BoxConstraints) -> crate::core::Size {
                constraints.constrain(crate::core::Size::new(40.0, 20.0))
            }

            fn child_offset(
                &self,
                _index: usize,
                parent: crate::core::Size,
                child: crate::core::Size,
            ) -> crate::core::Offset {
                assert_eq!(parent, crate::core::Size::new(80.0, 40.0));
                assert_eq!(child, crate::core::Size::new(80.0, 40.0));
                crate::core::Offset::new(3.0, 4.0)
            }
        }

        let mut root = Element::new(OffsetParent {
            click_count: click_count.clone(),
        });
        root.set_bounds(Rect::new(13.0, 17.0, 80.0, 40.0));
        root.layout_tree(crate::layout::BoxConstraints::tight(
            crate::core::Size::new(80.0, 40.0),
        ));

        assert_eq!(root.children()[0].bounds().x, 18.0);
        assert_eq!(root.children()[0].bounds().y, 24.0);
        assert_eq!(root.children()[0].children()[0].bounds().x, 21.0);
        assert_eq!(root.children()[0].children()[0].bounds().y, 28.0);
        assert!(root.hit_test(crate::core::Offset::new(25.0, 30.0)));

        assert!(
            root.dispatch_event(&Event::Pointer(
                PointerEvent::new(PointerPhase::Down, crate::core::Offset::new(25.0, 30.0))
                    .with_button(PointerButton::Left),
            ))
        );
        assert!(
            root.dispatch_event(&Event::Pointer(
                PointerEvent::new(PointerPhase::Up, crate::core::Offset::new(25.0, 30.0))
                    .with_button(PointerButton::Left),
            ))
        );
        assert_eq!(click_count.get(), 1);
    }

    #[test]
    fn nested_shared_button_receives_pointer_events_and_fires_its_callback() {
        let click_count = Rc::new(Cell::new(0));
        let click_count_handle = click_count.clone();
        let mut root = Element::new(
            Column::new().child(
                Button::new("Submit")
                    .on_click(move || click_count_handle.set(click_count_handle.get() + 1)),
            ),
        );
        let bounds = Rect::new(10.0, 20.0, 80.0, 30.0);
        root.children[0].set_bounds(bounds);

        assert!(
            root.dispatch_event(&Event::Pointer(
                PointerEvent::new(PointerPhase::Down, crate::core::Offset::new(20.0, 25.0))
                    .with_button(PointerButton::Left),
            ))
        );
        assert!(
            root.dispatch_event(&Event::Pointer(
                PointerEvent::new(PointerPhase::Up, crate::core::Offset::new(20.0, 25.0))
                    .with_button(PointerButton::Left),
            ))
        );
        assert_eq!(click_count.get(), 1);
    }
}
