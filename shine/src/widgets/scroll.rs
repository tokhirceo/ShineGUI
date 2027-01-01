//! A vertically scrolling viewport.

use std::{cell::Cell, rc::Rc};

use crate::{
    core::{Child, ChildBuilder, Color, Offset, Rect, Size, State, Widget},
    events::{Event, EventCtx, EventResult, PointerPhase, point_in_rect},
    layout::BoxConstraints,
    render::DisplayList,
};

/// Pixels scrolled per wheel unit reported by the platform.
const WHEEL_SPEED: f32 = 2.0;
const BAR_WIDTH: f32 = 6.0;

/// Holds a scroll position. Clone it to read or move the scroll from elsewhere.
#[derive(Clone)]
pub struct ScrollController {
    offset: State<f32>,
    metrics: Rc<Cell<(f32, f32)>>,
}

impl Default for ScrollController {
    fn default() -> Self {
        Self::new()
    }
}

impl ScrollController {
    /// Creates a controller scrolled to the top.
    pub fn new() -> Self {
        Self {
            offset: State::new(0.0),
            metrics: Rc::new(Cell::new((0.0, 0.0))),
        }
    }

    /// Returns the current offset, clamped to the scrollable range.
    pub fn offset(&self) -> f32 {
        self.offset.get().clamp(0.0, self.max_offset())
    }

    /// Returns how far the content can scroll (0 when it fits).
    pub fn max_offset(&self) -> f32 {
        let (content, viewport) = self.metrics.get();
        (content - viewport).max(0.0)
    }

    /// Scrolls to `offset`, clamped to the scrollable range.
    pub fn scroll_to(&self, offset: f32) {
        let target = offset.clamp(0.0, self.max_offset());
        if (target - self.offset.get()).abs() > f32::EPSILON {
            self.offset.set(target);
        }
    }

    /// Scrolls by `delta` pixels (positive moves the content up).
    pub fn scroll_by(&self, delta: f32) {
        self.scroll_to(self.offset() + delta);
    }

    /// Scrolls back to the top.
    pub fn reset(&self) {
        self.scroll_to(0.0);
    }

    fn set_metrics(&self, content: f32, viewport: f32) {
        self.metrics.set((content, viewport));
    }
}

/// Shows part of a taller child and scrolls it with the mouse wheel.
///
/// The child gets the viewport's width and unbounded height. Clicks on parts that are
/// scrolled out of view do not reach the child.
pub struct Scrollable {
    controller: ScrollController,
    child_builder: Option<ChildBuilder>,
}

impl Scrollable {
    /// Creates a scrollable bound to `controller`.
    pub fn new(controller: ScrollController) -> Self {
        Self {
            controller,
            child_builder: None,
        }
    }

    /// Sets the scrolled content; the factory runs on every rebuild.
    pub fn child_builder<W, F>(mut self, builder: F) -> Self
    where
        W: Widget + 'static,
        F: Fn() -> W + 'static,
    {
        self.child_builder = Some(ChildBuilder::new(builder));
        self
    }

    fn viewport(&self, constraints: BoxConstraints, content: Size) -> Size {
        let width = if constraints.max.width.is_finite() {
            constraints.max.width
        } else {
            content.width
        };
        let height = if constraints.max.height.is_finite() {
            constraints.max.height
        } else {
            content.height
        };
        constraints.constrain(Size::new(width, height))
    }

    fn content_size(&self, viewport_width: f32) -> Size {
        let Some(builder) = &self.child_builder else {
            return Size::default();
        };
        builder.build().layout(BoxConstraints {
            min: Size::new(viewport_width, 0.0),
            max: Size::new(viewport_width, f32::INFINITY),
        })
    }
}

impl Widget for Scrollable {
    fn children(&self) -> Vec<Child> {
        // Reading the offset subscribes the element, so scrolling re-lays-out the content.
        let _ = self.controller.offset.get();
        self.child_builder.iter().map(ChildBuilder::build).collect()
    }

    fn layout(&self, constraints: BoxConstraints) -> Size {
        let width = if constraints.max.width.is_finite() {
            constraints.max.width
        } else {
            0.0
        };
        let content = self.content_size(width);
        let viewport = self.viewport(constraints, content);
        self.controller.set_metrics(content.height, viewport.height);
        viewport
    }

    fn child_constraints(&self, _index: usize, constraints: BoxConstraints) -> BoxConstraints {
        BoxConstraints {
            min: Size::new(constraints.max.width, 0.0),
            max: Size::new(constraints.max.width, f32::INFINITY),
        }
    }

    fn child_offset(&self, _index: usize, _parent: Size, _child: Size) -> Offset {
        Offset::new(0.0, -self.controller.offset())
    }

    fn hit_test(&self, point: Offset, bounds: Rect) -> bool {
        point_in_rect(bounds, point)
    }

    fn clips_children(&self) -> bool {
        true
    }

    fn paint(&self, bounds: Rect, display_list: &mut DisplayList) {
        display_list.push_clip(bounds);
    }

    fn paint_after_children(&self, bounds: Rect, display_list: &mut DisplayList) {
        display_list.pop_clip();
        let max = self.controller.max_offset();
        if max <= 0.0 || bounds.height <= 0.0 {
            return;
        }
        let (content, viewport) = self.controller.metrics.get();
        let thumb = (viewport / content * bounds.height).clamp(24.0, bounds.height);
        let travel = bounds.height - thumb;
        let top = bounds.y + travel * (self.controller.offset() / max);
        display_list.fill_rounded_rect(
            Rect::new(
                bounds.x + bounds.width - BAR_WIDTH - 2.0,
                top,
                BAR_WIDTH,
                thumb,
            ),
            BAR_WIDTH / 2.0,
            Color::new(128, 128, 128, 110),
        );
    }

    fn handle_event_with_context(
        &mut self,
        event: &Event,
        bounds: Rect,
        _state: &mut dyn std::any::Any,
        _context: &mut EventCtx,
    ) -> EventResult {
        let Event::Pointer(pointer) = event else {
            return EventResult::Ignored;
        };
        if pointer.phase != PointerPhase::Scroll
            || !point_in_rect(bounds, pointer.position)
            || self.controller.max_offset() <= 0.0
        {
            return EventResult::Ignored;
        }
        self.controller.scroll_by(-pointer.delta.y * WHEEL_SPEED);
        EventResult::Handled
    }
}
