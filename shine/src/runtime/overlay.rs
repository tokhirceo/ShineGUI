//! Runtime-side overlay layers: the entry root widget, the modal barrier and layer state.

use std::{cell::Cell, rc::Rc};

use crate::{
    core::{
        Child, Color, Element, EntryId, Modality, Offset, OverlayAlignment, OverlayHandle, Rect,
        Scope, Size, Widget,
    },
    events::{Event, EventCtx, EventResult, PointerPhase, point_in_rect},
    layout::BoxConstraints,
    render::DisplayList,
    style::EdgeInsets,
};

use super::FocusTree;

/// One open overlay entry: its own element tree plus per-layer focus.
pub(crate) struct Layer {
    pub(crate) id: EntryId,
    pub(crate) element: Element,
    pub(crate) focus: FocusTree,
    pub(crate) modality: Modality,
    pub(crate) trap_focus: bool,
    pub(crate) dismiss_on_escape: bool,
    pub(crate) scope: Scope,
}

/// Viewport geometry shared between the runtime and its overlay entries.
pub(crate) struct ViewState {
    pub(crate) viewport: Cell<Size>,
    pub(crate) insets: Cell<EdgeInsets>,
}

impl ViewState {
    pub(crate) fn new() -> Rc<Self> {
        Rc::new(Self {
            viewport: Cell::new(Size::default()),
            insets: Cell::new(EdgeInsets::ZERO),
        })
    }

    pub(crate) fn safe_size(&self) -> Size {
        let (size, insets) = (self.viewport.get(), self.insets.get());
        Size::new(
            (size.width - insets.horizontal()).max(0.0),
            (size.height - insets.vertical()).max(0.0),
        )
    }
}

/// Root widget of an overlay entry: an optional barrier plus the aligned user content.
pub(crate) struct EntryRoot {
    pub(crate) builder: Rc<dyn Fn() -> Child>,
    pub(crate) alignment: OverlayAlignment,
    pub(crate) barrier: Option<Color>,
    pub(crate) dismiss_on_tap: Option<OverlayHandle>,
    pub(crate) view: Rc<ViewState>,
}

impl EntryRoot {
    fn has_barrier(&self) -> bool {
        self.barrier.is_some()
    }
}

impl Widget for EntryRoot {
    fn children(&self) -> Vec<Child> {
        let mut children: Vec<Child> = Vec::with_capacity(2);
        if let Some(color) = self.barrier {
            children.push(Box::new(Barrier {
                color,
                close: self.dismiss_on_tap.clone(),
                view: self.view.clone(),
            }));
        }
        children.push((self.builder)());
        children
    }

    /// The entry is as large as the safe area; content is aligned inside it and the barrier
    /// (sized from the full viewport) still covers system-inset regions.
    fn layout(&self, constraints: BoxConstraints) -> Size {
        let safe = self.view.safe_size();
        if constraints.max.width.is_finite() && constraints.max.height.is_finite() {
            constraints.constrain(safe)
        } else {
            constraints.constrain(Size::default())
        }
    }

    fn child_offset(&self, index: usize, _parent: Size, child: Size) -> Offset {
        if self.has_barrier() && index == 0 {
            return Offset::default();
        }
        // The element's own bounds span the whole view, so align inside the safe area.
        let (insets, safe) = (self.view.insets.get(), self.view.safe_size());
        let (fx, fy) = self.alignment.factors();
        Offset::new(
            insets.left + ((safe.width - child.width).max(0.0)) * fx,
            insets.top + ((safe.height - child.height).max(0.0)) * fy,
        )
    }
}

/// Fills the viewport behind a modal entry, dims it and swallows pointer input.
struct Barrier {
    color: Color,
    close: Option<OverlayHandle>,
    view: Rc<ViewState>,
}

impl Widget for Barrier {
    fn layout(&self, constraints: BoxConstraints) -> Size {
        let full = self.view.viewport.get();
        if full.width.is_finite() && full.height.is_finite() {
            Size::new(full.width, full.height)
        } else {
            constraints.constrain(Size::default())
        }
    }

    fn paint(&self, bounds: Rect, display_list: &mut DisplayList) {
        if self.color.a > 0 {
            display_list.fill_rect(bounds, self.color);
        }
    }

    fn hit_test(&self, point: Offset, bounds: Rect) -> bool {
        point_in_rect(bounds, point)
    }

    fn handle_event_with_context(
        &mut self,
        event: &Event,
        bounds: Rect,
        _state: &mut dyn std::any::Any,
        context: &mut EventCtx,
    ) -> EventResult {
        let Event::Pointer(pointer) = event else {
            return EventResult::Ignored;
        };
        if pointer.phase == PointerPhase::Up
            && point_in_rect(bounds, pointer.position)
            && let Some(handle) = self.close.clone()
        {
            context.defer(move || handle.close());
        }
        EventResult::Handled
    }
}
