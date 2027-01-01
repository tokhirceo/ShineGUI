//! Layer-aware pointer hit-testing, hover transitions, and pointer capture.

use std::collections::HashMap;

use crate::{
    core::{Element, ElementId},
    events::{
        Event, EventResult, PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase,
    },
};

use super::{dispatch_path, dispatch_to_id};

/// A root element in a top-to-bottom pointer hit-test stack.
pub struct PointerLayer<'a> {
    root: &'a mut Element,
    barrier: bool,
}

impl<'a> PointerLayer<'a> {
    /// Adds a normal layer to a pointer router dispatch.
    pub fn new(root: &'a mut Element) -> Self {
        Self {
            root,
            barrier: false,
        }
    }

    /// Adds a layer that consumes pointer events even when no child handles them.
    pub fn with_barrier(root: &'a mut Element) -> Self {
        Self {
            root,
            barrier: true,
        }
    }
}

#[derive(Clone, Copy)]
struct Capture {
    layer: usize,
    target: ElementId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct PointerKey {
    id: PointerId,
    kind: PointerKind,
}

enum LayerHit {
    Target(usize, Vec<ElementId>),
    Blocked,
    None,
}

/// Routes pointer events through hit-tested layers and tracks per-pointer state.
#[derive(Default)]
pub struct PointerRouter {
    captures: HashMap<PointerKey, Capture>,
    hover_paths: HashMap<PointerKey, (usize, Vec<ElementId>)>,
    hover_changed: bool,
}

impl PointerRouter {
    /// Creates a router with no active captures or hover paths.
    pub fn new() -> Self {
        Self::default()
    }

    /// Routes one pointer event through layers ordered from top to bottom.
    pub fn dispatch(
        &mut self,
        layers: &mut [PointerLayer<'_>],
        pointer: &PointerEvent,
    ) -> EventResult {
        self.hover_changed = false;
        if pointer.phase == PointerPhase::Leave {
            return self.clear_pointer(layers, pointer.id, pointer.kind, pointer.position);
        }

        let pointer_key = PointerKey {
            id: pointer.id,
            kind: pointer.kind,
        };
        let hit = hit_layers(layers, pointer.position);
        let mut capture = self.captures.get(&pointer_key).copied().filter(|capture| {
            layers
                .get(capture.layer)
                .is_some_and(|layer| layer.root.contains_id(capture.target))
        });
        if capture.is_none() {
            self.captures.remove(&pointer_key);
        }

        let blocked_capture = capture.is_some_and(|captured| match &hit {
            LayerHit::Blocked => true,
            LayerHit::Target(index, _) => *index < captured.layer,
            LayerHit::None => false,
        });
        if blocked_capture {
            let _ = self.clear_pointer(layers, pointer.id, pointer.kind, pointer.position);
            capture = None;
        }

        if pointer.kind == PointerKind::Mouse {
            self.update_hover(layers, pointer, &hit);
        }

        let (hit_layer, hit_path, blocked) = match hit {
            LayerHit::Target(index, path) => (Some(index), path, false),
            LayerHit::Blocked => (None, Vec::new(), true),
            LayerHit::None => (None, Vec::new(), false),
        };

        if let Some(capture) = capture
            && matches!(
                pointer.phase,
                PointerPhase::Move | PointerPhase::Up | PointerPhase::Cancel
            )
        {
            let Some(path) = layers[capture.layer].root.path_to_id(capture.target) else {
                self.captures.remove(&pointer_key);
                return EventResult::Ignored;
            };
            let captured_result =
                dispatch_path(layers[capture.layer].root, &path, &Event::Pointer(*pointer));
            let hover_result = if pointer.phase == PointerPhase::Move
                && let Some(layer) = hit_layer
                && hit_path
                    .last()
                    .is_some_and(|target| *target != capture.target)
            {
                dispatch_path(layers[layer].root, &hit_path, &Event::Pointer(*pointer))
            } else {
                EventResult::Ignored
            };
            if matches!(pointer.phase, PointerPhase::Up | PointerPhase::Cancel) {
                self.captures.remove(&pointer_key);
            }
            return combine(captured_result, hover_result);
        }

        if blocked {
            return EventResult::Handled;
        }

        let Some(layer_index) = hit_layer else {
            if matches!(pointer.phase, PointerPhase::Up | PointerPhase::Cancel) {
                self.captures.remove(&pointer_key);
            }
            return EventResult::Ignored;
        };
        let Some(target) = hit_path.last().copied() else {
            return EventResult::Ignored;
        };

        if pointer.phase == PointerPhase::Down && layers[layer_index].root.is_focusable_id(target) {
            let _ = layers[layer_index].root.set_focus_target(Some(target));
        }

        let result = dispatch_path(
            layers[layer_index].root,
            &hit_path,
            &Event::Pointer(*pointer),
        );
        if pointer.phase == PointerPhase::Down
            && pointer.button == Some(PointerButton::Left)
            && result == EventResult::Handled
        {
            self.captures.insert(
                pointer_key,
                Capture {
                    layer: layer_index,
                    target,
                },
            );
        }
        if matches!(pointer.phase, PointerPhase::Up | PointerPhase::Cancel) {
            self.captures.remove(&pointer_key);
        }
        if layers[layer_index].barrier {
            EventResult::Handled
        } else {
            result
        }
    }

    /// Clears a pointer's capture and hover state, for example on window leave.
    pub fn clear_pointer(
        &mut self,
        layers: &mut [PointerLayer<'_>],
        id: PointerId,
        kind: PointerKind,
        position: crate::core::Offset,
    ) -> EventResult {
        let mut result = EventResult::Ignored;
        let key = PointerKey { id, kind };
        if let Some(capture) = self.captures.remove(&key)
            && let Some(layer) = layers.get_mut(capture.layer)
            && layer.root.contains_id(capture.target)
        {
            let cancel = PointerEvent::new(PointerPhase::Cancel, position)
                .with_id(id)
                .with_kind(kind)
                .with_button(PointerButton::Left);
            if let Some(path) = layer.root.path_to_id(capture.target) {
                result = dispatch_path(layer.root, &path, &Event::Pointer(cancel));
            }
        }
        if let Some((layer_index, path)) = self.hover_paths.remove(&key)
            && let Some(layer) = layers.get_mut(layer_index)
        {
            self.hover_changed = true;
            let leave = PointerEvent::new(PointerPhase::Leave, position)
                .with_id(id)
                .with_kind(kind);
            for element_id in path.iter().rev() {
                result = combine(
                    result,
                    dispatch_to_id(layer.root, *element_id, &Event::Pointer(leave)),
                );
            }
        }
        result
    }

    /// Clears all active pointers when a window loses focus.
    pub fn clear_all(&mut self, layers: &mut [PointerLayer<'_>]) -> EventResult {
        let mut ids: Vec<_> = self
            .captures
            .keys()
            .chain(self.hover_paths.keys())
            .copied()
            .collect();
        ids.sort_unstable_by_key(|key| key.id.0);
        ids.dedup();
        ids.into_iter().fold(EventResult::Ignored, |result, id| {
            combine(
                result,
                self.clear_pointer(layers, id.id, id.kind, crate::core::Offset::default()),
            )
        })
    }

    /// Returns whether a pointer currently owns a capture target.
    pub fn has_capture(&self, id: PointerId) -> bool {
        self.has_capture_for(id, PointerKind::Mouse)
    }

    /// Returns whether a pointer of the given kind owns a capture target.
    pub fn has_capture_for(&self, id: PointerId, kind: PointerKind) -> bool {
        self.captures.contains_key(&PointerKey { id, kind })
    }

    /// Returns and clears whether the most recent routing operation changed a mouse hover path.
    pub fn take_hover_changed(&mut self) -> bool {
        std::mem::take(&mut self.hover_changed)
    }

    /// Removes captures and hover paths that reference elements no longer mounted.
    pub fn synchronize_layers(&mut self, roots: &[&Element]) {
        self.captures.retain(|_, capture| {
            roots
                .get(capture.layer)
                .is_some_and(|root| root.contains_id(capture.target))
        });
        self.hover_paths.retain(|_, (layer, path)| {
            roots
                .get(*layer)
                .is_some_and(|root| path.iter().all(|element| root.contains_id(*element)))
        });
    }

    fn update_hover(
        &mut self,
        layers: &mut [PointerLayer<'_>],
        pointer: &PointerEvent,
        hit: &LayerHit,
    ) {
        let key = PointerKey {
            id: pointer.id,
            kind: pointer.kind,
        };
        let old = self.hover_paths.remove(&key);
        let new = match hit {
            LayerHit::Target(index, path) if !path.is_empty() => Some((*index, path.clone())),
            _ => None,
        };
        self.hover_changed |= old != new;
        let common = match (&old, &new) {
            (Some((old_layer, old_path)), Some((new_layer, new_path)))
                if old_layer == new_layer =>
            {
                old_path
                    .iter()
                    .zip(new_path)
                    .take_while(|(old, new)| old == new)
                    .count()
            }
            _ => 0,
        };

        if let Some((layer_index, path)) = &old
            && let Some(layer) = layers.get_mut(*layer_index)
        {
            let leave = pointer.with_phase(PointerPhase::Leave);
            for element_id in path[common..].iter().rev() {
                let _ = dispatch_to_id(layer.root, *element_id, &Event::Pointer(leave));
            }
        }
        if let Some((layer_index, path)) = &new
            && let Some(layer) = layers.get_mut(*layer_index)
        {
            let enter = pointer.with_phase(PointerPhase::Enter);
            for element_id in &path[common..] {
                let _ = dispatch_to_id(layer.root, *element_id, &Event::Pointer(enter));
            }
        }
        if let Some(new) = new {
            self.hover_paths.insert(key, new);
        }
    }
}

impl PointerEvent {
    fn with_phase(mut self, phase: PointerPhase) -> Self {
        self.phase = phase;
        self
    }
}

fn hit_layers(layers: &mut [PointerLayer<'_>], position: crate::core::Offset) -> LayerHit {
    for (index, layer) in layers.iter_mut().enumerate() {
        let path = layer.root.hit_path(position);
        if !path.is_empty() {
            return LayerHit::Target(index, path);
        }
        if layer.barrier {
            return LayerHit::Blocked;
        }
    }
    LayerHit::None
}

fn combine(left: EventResult, right: EventResult) -> EventResult {
    if left == EventResult::Handled || right == EventResult::Handled {
        EventResult::Handled
    } else {
        EventResult::Ignored
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use crate::{
        core::{Child, Element, ElementId, Offset, Rect, Size, Widget},
        events::{
            Event, EventCtx, EventResult, PointerButton, PointerEvent, PointerId, PointerKind,
            PointerPhase,
        },
        widgets::Button,
    };

    use super::{PointerLayer, PointerRouter};

    struct HoverProbe(Rc<Cell<usize>>);

    struct Empty;

    impl Widget for Empty {}

    #[derive(Clone)]
    struct ContextChild {
        id: Rc<Cell<Option<ElementId>>>,
        deferred: Rc<Cell<bool>>,
        focused: bool,
    }

    impl Widget for ContextChild {
        fn layout(&self, constraints: crate::layout::BoxConstraints) -> Size {
            constraints.constrain(Size::new(30.0, 20.0))
        }

        fn hit_test(&self, point: Offset, bounds: Rect) -> bool {
            crate::events::point_in_rect(bounds, point)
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

        fn handle_event_with_context(
            &mut self,
            event: &Event,
            _bounds: Rect,
            _state: &mut dyn std::any::Any,
            context: &mut EventCtx,
        ) -> EventResult {
            if matches!(
                event,
                Event::Pointer(PointerEvent {
                    phase: PointerPhase::Down,
                    ..
                })
            ) {
                context.stop_propagation();
                if let Some(id) = self.id.get() {
                    context.request_focus(id);
                }
                let deferred = self.deferred.clone();
                context.defer(move || deferred.set(true));
            }
            EventResult::Ignored
        }
    }

    struct ContextParent {
        child: ContextChild,
        bubbled: Rc<Cell<usize>>,
    }

    impl Widget for ContextParent {
        fn children(&self) -> Vec<Child> {
            vec![Box::new(self.child.clone())]
        }

        fn handle_event(&mut self, event: &Event, _bounds: Rect) -> bool {
            if matches!(
                event,
                Event::Pointer(PointerEvent {
                    phase: PointerPhase::Down,
                    ..
                })
            ) {
                self.bubbled.set(self.bubbled.get() + 1);
                return true;
            }
            false
        }
    }

    impl Widget for HoverProbe {
        fn layout(&self, constraints: crate::layout::BoxConstraints) -> Size {
            constraints.constrain(Size::new(40.0, 30.0))
        }

        fn hit_test(&self, point: Offset, bounds: Rect) -> bool {
            crate::events::point_in_rect(bounds, point)
        }

        fn handle_event(&mut self, event: &Event, _bounds: Rect) -> bool {
            if let Event::Pointer(pointer) = event
                && matches!(pointer.phase, PointerPhase::Enter | PointerPhase::Leave)
            {
                self.0.set(self.0.get() + 1);
                return true;
            }
            false
        }
    }

    #[test]
    fn capture_delivers_release_outside_and_clears_without_clicking() {
        let clicks = Rc::new(Cell::new(0));
        let click_count = clicks.clone();
        let mut button = Element::new(Button::new("Action").on_click(move || {
            click_count.set(click_count.get() + 1);
        }));
        button.set_bounds(Rect::new(0.0, 0.0, 40.0, 30.0));
        let mut layers = [PointerLayer::new(&mut button)];
        let mut router = PointerRouter::new();
        let down = PointerEvent::new(PointerPhase::Down, Offset::new(10.0, 10.0))
            .with_button(PointerButton::Left);
        let up_outside = PointerEvent::new(PointerPhase::Up, Offset::new(80.0, 80.0))
            .with_button(PointerButton::Left);

        assert_eq!(
            router.dispatch(&mut layers, &down),
            crate::events::EventResult::Handled
        );
        assert!(router.has_capture(PointerId::MOUSE));
        assert_eq!(
            router.dispatch(&mut layers, &up_outside),
            crate::events::EventResult::Handled
        );
        assert!(!router.has_capture(PointerId::MOUSE));
        assert_eq!(clicks.get(), 0);
        let stray_up = PointerEvent::new(PointerPhase::Up, Offset::new(10.0, 10.0))
            .with_button(PointerButton::Left);
        let _ = router.dispatch(&mut layers, &stray_up);
        assert_eq!(clicks.get(), 0);
    }

    #[test]
    fn captured_click_survives_a_one_pixel_pointer_move() {
        let clicks = Rc::new(Cell::new(0));
        let click_count = clicks.clone();
        let mut button = Element::new(Button::new("Action").on_click(move || {
            click_count.set(click_count.get() + 1);
        }));
        button.set_bounds(Rect::new(0.0, 0.0, 40.0, 30.0));
        let mut layers = [PointerLayer::new(&mut button)];
        let mut router = PointerRouter::new();
        for pointer in [
            PointerEvent::new(PointerPhase::Down, Offset::new(10.0, 10.0))
                .with_button(PointerButton::Left),
            PointerEvent::new(PointerPhase::Move, Offset::new(11.0, 10.0)),
            PointerEvent::new(PointerPhase::Up, Offset::new(11.0, 10.0))
                .with_button(PointerButton::Left),
        ] {
            let _ = router.dispatch(&mut layers, &pointer);
        }

        assert_eq!(clicks.get(), 1);
        assert!(!router.has_capture(PointerId::MOUSE));
    }

    #[test]
    fn top_layer_receives_pointer_before_lower_layers() {
        let top_clicks = Rc::new(Cell::new(0));
        let lower_clicks = Rc::new(Cell::new(0));
        let top_count = top_clicks.clone();
        let lower_count = lower_clicks.clone();
        let mut top = Element::new(Button::new("Top").on_click(move || {
            top_count.set(top_count.get() + 1);
        }));
        let mut lower = Element::new(Button::new("Lower").on_click(move || {
            lower_count.set(lower_count.get() + 1);
        }));
        let bounds = Rect::new(0.0, 0.0, 40.0, 30.0);
        top.set_bounds(bounds);
        lower.set_bounds(bounds);
        let mut layers = [PointerLayer::new(&mut top), PointerLayer::new(&mut lower)];
        let mut router = PointerRouter::new();

        for phase in [PointerPhase::Down, PointerPhase::Up] {
            let event =
                PointerEvent::new(phase, Offset::new(10.0, 10.0)).with_button(PointerButton::Left);
            assert_eq!(
                router.dispatch(&mut layers, &event),
                crate::events::EventResult::Handled
            );
        }
        assert_eq!(top_clicks.get(), 1);
        assert_eq!(lower_clicks.get(), 0);
    }

    #[test]
    fn barrier_layer_consumes_events_over_lower_layers() {
        let lower_clicks = Rc::new(Cell::new(0));
        let click_count = lower_clicks.clone();
        let mut barrier_root = Element::new(HoverProbe(Rc::new(Cell::new(0))));
        let mut lower = Element::new(Button::new("Lower").on_click(move || {
            click_count.set(click_count.get() + 1);
        }));
        barrier_root.set_bounds(Rect::new(0.0, 0.0, 100.0, 100.0));
        lower.set_bounds(Rect::new(0.0, 0.0, 100.0, 100.0));
        let mut layers = [
            PointerLayer::with_barrier(&mut barrier_root),
            PointerLayer::new(&mut lower),
        ];
        let mut router = PointerRouter::new();
        let down = PointerEvent::new(PointerPhase::Down, Offset::new(10.0, 10.0))
            .with_button(PointerButton::Left);

        assert_eq!(
            router.dispatch(&mut layers, &down),
            crate::events::EventResult::Handled
        );
        assert_eq!(lower_clicks.get(), 0);
    }

    #[test]
    fn capture_is_cancelled_when_a_higher_barrier_blocks_its_layer() {
        let clicks = Rc::new(Cell::new(0));
        let click_count = clicks.clone();
        let mut barrier_root = Element::new(Empty);
        let mut lower = Element::new(Button::new("Lower").on_click(move || {
            click_count.set(click_count.get() + 1);
        }));
        barrier_root.set_bounds(Rect::new(0.0, 0.0, 100.0, 100.0));
        lower.set_bounds(Rect::new(0.0, 0.0, 100.0, 100.0));
        let mut router = PointerRouter::new();
        let down = PointerEvent::new(PointerPhase::Down, Offset::new(10.0, 10.0))
            .with_button(PointerButton::Left);
        {
            let mut layers = [
                PointerLayer::new(&mut barrier_root),
                PointerLayer::new(&mut lower),
            ];
            assert_eq!(
                router.dispatch(&mut layers, &down),
                crate::events::EventResult::Handled
            );
        }
        assert!(router.has_capture(PointerId::MOUSE));

        let up = PointerEvent::new(PointerPhase::Up, Offset::new(10.0, 10.0))
            .with_button(PointerButton::Left);
        let mut layers = [
            PointerLayer::with_barrier(&mut barrier_root),
            PointerLayer::new(&mut lower),
        ];
        assert_eq!(
            router.dispatch(&mut layers, &up),
            crate::events::EventResult::Handled
        );
        assert!(!router.has_capture(PointerId::MOUSE));
        assert_eq!(clicks.get(), 0);
    }

    #[test]
    fn mouse_and_touch_with_the_same_id_capture_independently() {
        let mut mouse_target = Element::new(Button::new("Mouse"));
        let mut touch_target = Element::new(Button::new("Touch"));
        mouse_target.set_bounds(Rect::new(0.0, 0.0, 40.0, 30.0));
        touch_target.set_bounds(Rect::new(50.0, 0.0, 40.0, 30.0));
        let mut layers = [
            PointerLayer::new(&mut mouse_target),
            PointerLayer::new(&mut touch_target),
        ];
        let mut router = PointerRouter::new();
        let touch_down = PointerEvent::new(PointerPhase::Down, Offset::new(60.0, 10.0))
            .with_id(PointerId(0))
            .with_kind(PointerKind::Touch)
            .with_button(PointerButton::Left);
        let mouse_down = PointerEvent::new(PointerPhase::Down, Offset::new(10.0, 10.0))
            .with_id(PointerId(0))
            .with_kind(PointerKind::Mouse)
            .with_button(PointerButton::Left);

        assert_eq!(
            router.dispatch(&mut layers, &touch_down),
            EventResult::Handled
        );
        assert_eq!(
            router.dispatch(&mut layers, &mouse_down),
            EventResult::Handled
        );
        assert!(router.has_capture_for(PointerId(0), PointerKind::Touch));
        assert!(router.has_capture_for(PointerId(0), PointerKind::Mouse));
    }

    #[test]
    fn touch_pointer_does_not_create_mouse_hover_transitions() {
        let hover_events = Rc::new(Cell::new(0));
        let mut root = Element::new(HoverProbe(hover_events.clone()));
        root.set_bounds(Rect::new(0.0, 0.0, 40.0, 30.0));
        let mut layers = [PointerLayer::new(&mut root)];
        let mut router = PointerRouter::new();

        let touch_move = PointerEvent::new(PointerPhase::Move, Offset::new(10.0, 10.0))
            .with_id(PointerId(1))
            .with_kind(PointerKind::Touch);
        let _ = router.dispatch(&mut layers, &touch_move);
        assert_eq!(hover_events.get(), 0);

        let mouse_move = PointerEvent::new(PointerPhase::Move, Offset::new(10.0, 10.0));
        let _ = router.dispatch(&mut layers, &mouse_move);
        assert_eq!(hover_events.get(), 1);
    }

    #[test]
    fn mouse_hover_emits_enter_and_leave_for_path_changes() {
        let hover_events = Rc::new(Cell::new(0));
        let mut root = Element::new(HoverProbe(hover_events.clone()));
        root.set_bounds(Rect::new(0.0, 0.0, 40.0, 30.0));
        let mut layers = [PointerLayer::new(&mut root)];
        let mut router = PointerRouter::new();

        let _ = router.dispatch(
            &mut layers,
            &PointerEvent::new(PointerPhase::Move, Offset::new(10.0, 10.0)),
        );
        let _ = router.dispatch(
            &mut layers,
            &PointerEvent::new(PointerPhase::Move, Offset::new(80.0, 80.0)),
        );

        assert_eq!(hover_events.get(), 2);
    }

    #[test]
    fn unchanged_mouse_move_does_not_report_hover_change() {
        let hover_events = Rc::new(Cell::new(0));
        let mut root = Element::new(HoverProbe(hover_events));
        root.set_bounds(Rect::new(0.0, 0.0, 40.0, 30.0));
        let mut layers = [PointerLayer::new(&mut root)];
        let mut router = PointerRouter::new();
        let position = Offset::new(10.0, 10.0);

        let _ = router.dispatch(
            &mut layers,
            &PointerEvent::new(PointerPhase::Move, position),
        );
        assert!(router.take_hover_changed());
        let _ = router.dispatch(
            &mut layers,
            &PointerEvent::new(PointerPhase::Move, position),
        );
        assert!(!router.take_hover_changed());
    }

    #[test]
    fn event_context_stops_bubbling_requests_focus_and_defers_work() {
        let id = Rc::new(Cell::new(None));
        let deferred = Rc::new(Cell::new(false));
        let bubbled = Rc::new(Cell::new(0));
        let mut root = Element::new(ContextParent {
            child: ContextChild {
                id: id.clone(),
                deferred: deferred.clone(),
                focused: false,
            },
            bubbled: bubbled.clone(),
        });
        let bounds = Rect::new(0.0, 0.0, 40.0, 30.0);
        root.set_bounds(bounds);
        root.layout_tree(crate::layout::BoxConstraints::tight(Size::new(40.0, 30.0)));
        id.set(Some(root.children()[0].id()));
        let mut layers = [PointerLayer::new(&mut root)];
        let mut router = PointerRouter::new();
        let down = PointerEvent::new(PointerPhase::Down, Offset::new(10.0, 10.0))
            .with_button(PointerButton::Left);

        assert_eq!(router.dispatch(&mut layers, &down), EventResult::Handled);
        assert!(root.has_focus());
        assert!(deferred.get());
        assert_eq!(bubbled.get(), 0);
    }

    #[test]
    fn synchronize_drops_capture_after_target_unmounts() {
        let mut root = Element::new(crate::widgets::Column::new().child(Button::new("Action")));
        root.set_bounds(Rect::new(0.0, 0.0, 40.0, 30.0));
        root.layout_tree(crate::layout::BoxConstraints::tight(Size::new(40.0, 30.0)));
        let mut router = PointerRouter::new();
        let down = PointerEvent::new(PointerPhase::Down, Offset::new(10.0, 10.0))
            .with_button(PointerButton::Left);
        {
            let mut layers = [PointerLayer::new(&mut root)];
            assert_eq!(
                router.dispatch(&mut layers, &down),
                crate::events::EventResult::Handled
            );
        }
        assert!(router.has_capture(PointerId::MOUSE));

        assert!(root.rebuild(crate::widgets::Column::new()));
        router.synchronize_layers(&[&root]);

        assert!(!router.has_capture(PointerId::MOUSE));
    }
}
