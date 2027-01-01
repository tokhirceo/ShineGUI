//! Runtime coordinators for input routing and focus.

pub mod focus;
pub mod handle;
mod overlay;
pub mod pointer_router;
pub mod scheduler;
mod view;

use std::rc::Rc;

use crate::{
    core::{
        Element, ElementId, EntryId, Modality, OverlayController, Scope, Size,
        overlay::{Command, OverlayShared},
    },
    events::{Event, EventCtx, EventResult, Lifecycle, PointerId, WindowEvent},
    layout::BoxConstraints,
    render::DisplayList,
    state::batch,
};

use crate::core::element::DirtyQueue;

pub use focus::{FocusScope, FocusTree};
pub use handle::{Closed, Sender, UiHandle, Waker, channel};
pub use pointer_router::{PointerLayer, PointerRouter};
pub use scheduler::Scheduler;
pub use view::ViewId;

const MAX_REBUILD_PASSES: u8 = 8;

/// Requests presentation of a newly prepared runtime frame.
pub trait FrameRequester {
    /// Asks the platform host to schedule a redraw.
    fn request_redraw(&self);
}

/// A prepared frame that can be presented by a platform renderer.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct FrameOutput {
    display_list: Rc<DisplayList>,
    size: Size,
}

impl FrameOutput {
    /// Returns the backend-independent commands for this frame.
    pub fn display_list(&self) -> &DisplayList {
        &self.display_list
    }

    /// Returns the logical viewport size used to prepare this frame.
    pub fn size(&self) -> Size {
        self.size
    }
}

/// Owns the root element and coordinates event, microtask, build, layout, paint,
/// and post-frame phases on the UI thread.
#[non_exhaustive]
pub struct UiRuntime {
    root: Element,
    pointer_router: PointerRouter,
    focus_tree: FocusTree,
    dirty_queue: Rc<DirtyQueue>,
    scheduler: Scheduler,
    registry: Rc<handle::Registry>,
    view: Rc<overlay::ViewState>,
    scale_factor: f32,
    overlay: Rc<OverlayShared>,
    layers: Vec<overlay::Layer>,
    active_entry: Option<EntryId>,
    scope: Scope,
    viewport: Size,
    needs_layout: bool,
    suspended: bool,
    rebuild_passes: u8,
    last_frame: Option<FrameOutput>,
}

impl UiRuntime {
    /// Creates a runtime that owns the element tree.
    pub fn new(root: Element) -> Self {
        let dirty_queue = root.dirty_queue();
        let scheduler = Scheduler::new(dirty_queue.clone());
        let overlay = OverlayShared::adopt();
        let overlay_queue = dirty_queue.clone();
        overlay.set_requester(Rc::new(move || overlay_queue.request_frame(true)));
        let runtime = Self {
            overlay,
            layers: Vec::new(),
            active_entry: None,
            scope: Scope::new(),
            root,
            pointer_router: PointerRouter::new(),
            focus_tree: FocusTree::new(),
            dirty_queue,
            scheduler,
            registry: handle::Registry::new(),
            view: overlay::ViewState::new(),
            scale_factor: 1.0,
            viewport: Size::default(),
            needs_layout: true,
            suspended: false,
            rebuild_passes: 0,
            last_frame: None,
        };
        runtime.request_frame();
        runtime
    }

    /// Returns a controller that opens overlay entries (dialogs, popups) above the app tree.
    ///
    /// Entries opened through it are not tied to any element; they close only when asked.
    /// Use [`BuildContext::overlay`](crate::core::BuildContext::overlay) to bind entries to
    /// the calling element's scope.
    pub fn overlay(&self) -> OverlayController {
        OverlayController::new(self.overlay.clone(), self.scope.clone())
    }

    /// Returns the ids of open overlay entries from bottom to top.
    pub fn overlay_entries(&self) -> Vec<EntryId> {
        self.layers.iter().map(|layer| layer.id).collect()
    }

    /// Returns this runtime's scheduler.
    pub fn scheduler(&self) -> &Scheduler {
        &self.scheduler
    }

    /// Returns a `Send + Sync` handle that can wake this runtime from any thread.
    pub fn handle(&self) -> UiHandle {
        self.registry.handle()
    }

    /// Asks the host to exit the application.
    pub fn request_exit(&self) {
        self.registry.handle().request_exit();
    }

    /// Returns and clears a pending exit request. Called by platform hosts.
    pub fn take_exit_request(&self) -> bool {
        self.registry.take_exit()
    }

    /// Installs the thread-safe wake-up used by [`UiHandle::wake`] and [`Sender::send`].
    pub fn set_waker(&mut self, waker: Waker) {
        self.registry.set_waker(waker);
    }

    /// Creates a channel whose callback runs on the UI thread. See [`handle`].
    pub fn channel<T: Send + 'static>(&self, on_message: impl FnMut(T) + 'static) -> Sender<T> {
        self.registry.channel(on_message)
    }

    /// Installs the platform redraw callback.
    pub fn set_frame_requester(&mut self, requester: Rc<dyn FrameRequester>) {
        let callback = Rc::new(move || requester.request_redraw());
        self.dirty_queue.set_requester(callback);
    }

    /// Sets the logical viewport and requests layout if it changed.
    pub fn set_viewport(&mut self, viewport: Size) {
        if self.viewport == viewport {
            return;
        }
        self.viewport = viewport;
        self.view.viewport.set(viewport);
        self.needs_layout = true;
        self.request_frame();
    }

    /// Returns the id of the application's only view (multi-view support is planned).
    pub fn view_id(&self) -> ViewId {
        ViewId::PRIMARY
    }

    /// Returns the geometry of `view`, or `None` for an unknown view.
    pub fn view_metrics(&self, view: ViewId) -> Option<crate::platform::ViewMetrics> {
        (view == ViewId::PRIMARY).then(|| {
            let mut metrics = crate::platform::ViewMetrics::new(self.viewport, self.scale_factor);
            metrics.insets = self.view.insets.get();
            metrics
        })
    }

    /// Sets the physical-pixels-per-logical-pixel factor reported in [`ViewMetrics`](crate::platform::ViewMetrics).
    pub fn set_scale_factor(&mut self, scale_factor: f32) {
        self.scale_factor = scale_factor;
    }

    /// Sets the areas covered by system UI. Overlay content is kept inside the remaining
    /// safe area; modal barriers still cover the whole view.
    pub fn set_view_insets(&mut self, insets: crate::style::EdgeInsets) {
        if self.view.insets.get() != insets {
            self.view.insets.set(insets);
            self.needs_layout = true;
            self.request_frame();
        }
    }

    /// Requests one coalesced frame from the platform host.
    pub fn request_frame(&self) {
        self.dirty_queue.request_frame(true);
    }

    /// Suspends or resumes frame production.
    pub fn set_suspended(&mut self, suspended: bool) {
        self.suspended = suspended;
        self.dirty_queue.set_suspended(suspended);
    }

    /// Handles one platform-independent event and batches state notifications.
    pub fn handle_event(&mut self, event: &Event) -> EventResult {
        if let Event::Lifecycle(lifecycle) = event {
            match lifecycle {
                Lifecycle::Suspended => {
                    self.set_suspended(true);
                }
                Lifecycle::Resumed => {
                    self.set_suspended(false);
                }
                Lifecycle::MemoryWarning => {}
            }
            return EventResult::Handled;
        }

        let result = batch(|| self.dispatch_event(event));
        if result == EventResult::Handled
            && !matches!(event, Event::Pointer(pointer) if pointer.phase == crate::events::PointerPhase::Move)
        {
            self.request_frame();
        }
        result
    }

    /// Runs one requested frame and returns the cached display list for expose-only redraws.
    ///
    /// Returns `None` while suspended. Returns a runtime error if a build-triggered
    /// state loop continues beyond the configured consecutive-frame limit.
    pub fn frame(&mut self) -> Result<Option<FrameOutput>, crate::Error> {
        if self.suspended {
            return Ok(None);
        }
        if self.registry.take_signal() {
            self.request_frame();
        }
        let requested = self.dirty_queue.begin_frame();
        if !requested && self.last_frame.is_some() {
            self.dirty_queue.finish_frame(false);
            return Ok(self.last_frame.clone());
        }

        batch(|| {
            self.registry.drain();
            self.scheduler.run_microtasks();
        });
        self.apply_overlay_commands();

        if self.dirty_queue.has_dirty() && self.rebuild_passes >= MAX_REBUILD_PASSES {
            self.dirty_queue.finish_frame(false);
            return Err(crate::Error::Runtime(format!(
                "state-triggered rebuild exceeded {MAX_REBUILD_PASSES} consecutive frames"
            )));
        }

        let dirty_ids = self.dirty_queue.take_dirty();
        if !dirty_ids.is_empty() {
            self.dirty_queue.set_building(true);
            let mut rebuilt = self.root.refresh_dirty_elements(&dirty_ids);
            for layer in &mut self.layers {
                rebuilt += layer.element.refresh_dirty_elements(&dirty_ids);
            }
            self.dirty_queue.set_building(false);
            self.needs_layout |= rebuilt > 0;
            if self.dirty_queue.has_dirty() {
                self.rebuild_passes = self.rebuild_passes.saturating_add(1);
            } else {
                self.rebuild_passes = 0;
            }
        } else {
            self.rebuild_passes = 0;
        }

        if self.needs_layout {
            self.root.set_bounds(crate::core::Rect::new(
                0.0,
                0.0,
                self.viewport.width,
                self.viewport.height,
            ));
            let _ = self.root.layout_tree(BoxConstraints::tight(self.viewport));
            let viewport_rect =
                crate::core::Rect::new(0.0, 0.0, self.viewport.width, self.viewport.height);
            for layer in &mut self.layers {
                layer.element.set_bounds(viewport_rect);
                let loose = BoxConstraints::loose(self.viewport);
                let element = &mut layer.element;
                with_scope_theme(&layer.scope, || {
                    let _ = element.layout_tree(loose);
                });
            }
            self.needs_layout = false;
        }

        let mut display_list = DisplayList::new();
        display_list.clear(crate::core::Color::rgb(0x20, 0x20, 0x20));
        self.root.paint_tree(&mut display_list);
        for layer in &mut self.layers {
            let element = &mut layer.element;
            with_scope_theme(&layer.scope, || element.paint_tree(&mut display_list));
        }
        let frame = FrameOutput {
            display_list: Rc::new(display_list),
            size: self.viewport,
        };
        self.last_frame = Some(frame.clone());

        batch(|| self.scheduler.run_post_frame());
        let pending_work = self.dirty_queue.has_dirty()
            || self.scheduler.has_pending()
            || self.needs_layout
            || self.overlay.has_commands();
        self.dirty_queue.finish_frame(pending_work);
        Ok(Some(frame))
    }

    /// Moves focus to the next focusable widget in the active layer.
    pub fn focus_next(&mut self) -> bool {
        self.move_active_focus(false)
    }

    /// Moves focus to the previous focusable widget in the active layer.
    pub fn focus_previous(&mut self) -> bool {
        self.move_active_focus(true)
    }

    /// Returns whether any widget in the active layer currently has focus.
    pub fn has_focus(&self) -> bool {
        match self.active_index() {
            Some(index) => self.layers[index].element.has_focus(),
            None => self.root.has_focus(),
        }
    }

    fn move_active_focus(&mut self, reverse: bool) -> bool {
        match self.active_index() {
            Some(index) => {
                let layer = &mut self.layers[index];
                layer.focus.move_focus(&mut layer.element, reverse)
            }
            None => self.focus_tree.move_focus(&mut self.root, reverse),
        }
    }

    /// Returns the index of the layer that receives keyboard input, or `None` for the app.
    ///
    /// A focus-trapping layer always wins; otherwise the layer last clicked is active.
    fn active_index(&self) -> Option<usize> {
        if let Some(index) = self.layers.iter().rposition(|layer| layer.trap_focus) {
            return Some(index);
        }
        let id = self.active_entry?;
        self.layers.iter().position(|layer| layer.id == id)
    }

    fn activate_layer_at(&mut self, point: crate::core::Offset) {
        let hit = self
            .layers
            .iter()
            .rev()
            .find(|layer| layer.element.hit_test(point))
            .map(|layer| layer.id);
        self.active_entry = hit;
    }

    fn dispatch_to_active(&mut self, event: &Event) -> EventResult {
        match self.active_index() {
            Some(index) => {
                let layer = &mut self.layers[index];
                layer.focus.dispatch(&mut layer.element, event)
            }
            None => self.focus_tree.dispatch(&mut self.root, event),
        }
    }

    fn escape_target(&self) -> Option<EntryId> {
        self.layers
            .iter()
            .rev()
            .find(|layer| layer.modality == Modality::Modal || layer.trap_focus)
            .filter(|layer| layer.dismiss_on_escape)
            .map(|layer| layer.id)
    }

    fn apply_overlay_commands(&mut self) {
        loop {
            let commands = self.overlay.take_commands();
            if commands.is_empty() {
                break;
            }
            for command in commands {
                match command {
                    Command::Show(show) => self.open_layer(show),
                    Command::Close(id) => self.close_layer(id),
                    Command::BringToFront(id) => {
                        if let Some(position) = self.layers.iter().position(|layer| layer.id == id)
                        {
                            let layer = self.layers.remove(position);
                            self.layers.push(layer);
                        }
                    }
                }
            }
            self.needs_layout = true;
        }
    }

    fn open_layer(&mut self, show: crate::core::overlay::ShowCommand) {
        let spec = show.spec;
        let modal = spec.modality == Modality::Modal;
        let handle = self.overlay.handle_for(show.id);
        let scope = show.scope.child();
        let root = overlay::EntryRoot {
            builder: spec.builder.clone(),
            alignment: spec.alignment,
            barrier: modal.then(|| {
                spec.barrier_color
                    .unwrap_or(crate::core::Color::new(0, 0, 0, 0))
            }),
            dismiss_on_tap: (modal && spec.dismiss_on_barrier_tap).then_some(handle),
            view: self.view.clone(),
        };
        let mut element = Element::new_in(Box::new(root), self.dirty_queue.clone(), scope.clone());
        let mut focus = FocusTree::new();
        if spec.trap_focus {
            focus.move_focus(&mut element, false);
        }
        if spec.trap_focus || modal {
            self.active_entry = Some(show.id);
        }
        self.layers.push(overlay::Layer {
            id: show.id,
            element,
            focus,
            modality: spec.modality,
            trap_focus: spec.trap_focus,
            dismiss_on_escape: spec.dismiss_on_escape,
            scope,
        });
    }

    fn close_layer(&mut self, id: EntryId) {
        let Some(position) = self.layers.iter().position(|layer| layer.id == id) else {
            return;
        };
        let mut layer = self.layers.remove(position);
        layer.element.unmount();
        layer.scope.dispose();
        if self.active_entry == Some(id) {
            self.active_entry = None;
        }
        for callback in self.overlay.finish_close(id) {
            callback();
        }
    }

    fn dispatch_event(&mut self, event: &Event) -> EventResult {
        match event {
            Event::Pointer(pointer) => {
                let phase = pointer.phase;
                if phase == crate::events::PointerPhase::Down {
                    self.activate_layer_at(pointer.position);
                }
                let result = {
                    let mut layers = pointer_layers(&mut self.root, &mut self.layers);
                    self.pointer_router.dispatch(&mut layers, pointer)
                };
                if phase == crate::events::PointerPhase::Down {
                    self.synchronize_active_focus();
                }
                if self.pointer_router.take_hover_changed() {
                    self.request_frame();
                }
                result
            }
            Event::Key(key) => {
                let result = self.dispatch_to_active(event);
                if result == EventResult::Ignored
                    && key.state == crate::events::ElementState::Pressed
                    && matches!(
                        key.key,
                        crate::events::Key::Named(crate::events::NamedKey::Escape)
                    )
                    && let Some(id) = self.escape_target()
                {
                    self.overlay.request_close(id);
                    return EventResult::Handled;
                }
                result
            }
            Event::Text(_) | Event::Ime(_) | Event::Focus(_) => self.dispatch_to_active(event),
            Event::Window(WindowEvent::PointerLeft) => {
                let mut layers = pointer_layers(&mut self.root, &mut self.layers);
                let _ = self.pointer_router.clear_pointer(
                    &mut layers,
                    PointerId::MOUSE,
                    crate::events::PointerKind::Mouse,
                    crate::core::Offset::default(),
                );
                if self.pointer_router.take_hover_changed() {
                    self.request_frame();
                }
                EventResult::Handled
            }
            Event::Window(WindowEvent::Focused(false)) => {
                {
                    let mut layers = pointer_layers(&mut self.root, &mut self.layers);
                    let _ = self.pointer_router.clear_all(&mut layers);
                }
                for layer in &mut self.layers {
                    let _ = layer.focus.dispatch(&mut layer.element, event);
                }
                self.focus_tree.dispatch(&mut self.root, event)
            }
            _ => {
                if self.root.dispatch_event(event) {
                    EventResult::Handled
                } else {
                    EventResult::Ignored
                }
            }
        }
    }

    fn synchronize_active_focus(&mut self) {
        match self.active_index() {
            Some(index) => {
                let layer = &mut self.layers[index];
                layer.focus.synchronize(&mut layer.element);
            }
            None => self.focus_tree.synchronize(&mut self.root),
        }
    }
}

/// Runs `f` under the theme provided above an overlay entry's opener, if any, so dialogs
/// opened inside a `ThemeScope` use that theme.
fn with_scope_theme<R>(scope: &Scope, f: impl FnOnce() -> R) -> R {
    match scope.lookup::<crate::theme::Theme>() {
        Some(theme) => theme.with(f),
        None => f(),
    }
}

/// Builds the top-to-bottom pointer layer stack: overlay entries (topmost first), then the app.
fn pointer_layers<'a>(
    root: &'a mut Element,
    layers: &'a mut [overlay::Layer],
) -> Vec<PointerLayer<'a>> {
    let mut stack = Vec::with_capacity(layers.len() + 1);
    for layer in layers.iter_mut().rev() {
        stack.push(if layer.modality == Modality::Modal {
            PointerLayer::with_barrier(&mut layer.element)
        } else {
            PointerLayer::new(&mut layer.element)
        });
    }
    stack.push(PointerLayer::new(root));
    stack
}

impl Drop for UiRuntime {
    fn drop(&mut self) {
        self.registry.close();
        for mut layer in std::mem::take(&mut self.layers) {
            layer.element.unmount();
            layer.scope.dispose();
        }
        self.root.unmount();
        self.scope.dispose();
    }
}

pub(crate) fn dispatch_path(root: &mut Element, path: &[ElementId], event: &Event) -> EventResult {
    let mut context = EventCtx::new();
    let result = root.dispatch_path(path, event, &mut context);
    if let Some(focus) = context.take_focus_request() {
        let _ = root.set_focus_target(Some(focus));
    }
    context.run_deferred();
    result
}

pub(crate) fn dispatch_to_id(root: &mut Element, id: ElementId, event: &Event) -> EventResult {
    let mut context = EventCtx::new();
    let result = root.dispatch_to_id(id, event, &mut context);
    if let Some(focus) = context.take_focus_request() {
        let _ = root.set_focus_target(Some(focus));
    }
    context.run_deferred();
    result
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use crate::{
        core::{Child, Element, Offset, Scope, Size, State, StateSignal, Widget},
        events::{Event, EventResult, Lifecycle, PointerEvent, PointerPhase, WindowEvent},
        layout::BoxConstraints,
        text::Text,
        widgets::Column,
    };

    use super::{FrameRequester, UiRuntime};

    struct BuildProbe {
        value: State<usize>,
        builds: Rc<Cell<usize>>,
    }

    impl Widget for BuildProbe {
        fn children(&self) -> Vec<Child> {
            self.builds.set(self.builds.get() + 1);
            vec![Box::new(Text::new(self.value.get().to_string()))]
        }

        fn state_signals(&self) -> Vec<StateSignal> {
            vec![self.value.signal()]
        }

        fn layout(&self, constraints: BoxConstraints) -> Size {
            constraints.constrain(Size::new(80.0, 24.0))
        }
    }

    #[derive(Default)]
    struct RequestCounter(Cell<usize>);

    impl FrameRequester for RequestCounter {
        fn request_redraw(&self) {
            self.0.set(self.0.get() + 1);
        }
    }

    #[test]
    fn state_change_rebuilds_only_the_subscribed_element() {
        let first_state = State::new(0);
        let second_state = State::new(0);
        let first_builds = Rc::new(Cell::new(0));
        let second_builds = Rc::new(Cell::new(0));
        let root = Element::new(
            Column::new()
                .child(BuildProbe {
                    value: first_state.clone(),
                    builds: first_builds.clone(),
                })
                .child(BuildProbe {
                    value: second_state,
                    builds: second_builds.clone(),
                }),
        );
        let mut runtime = UiRuntime::new(root);
        runtime.set_viewport(Size::new(320.0, 120.0));
        runtime.frame().unwrap();
        assert_eq!(first_builds.get(), 1);
        assert_eq!(second_builds.get(), 1);

        first_state.set(1);
        runtime.frame().unwrap();

        assert_eq!(first_builds.get(), 2);
        assert_eq!(second_builds.get(), 1);
    }

    #[test]
    fn exit_request_is_thread_safe_and_consumed_once() {
        let runtime = UiRuntime::new(Element::new(Text::new("x")));
        let handle = runtime.handle();
        std::thread::spawn(move || handle.request_exit())
            .join()
            .unwrap();
        assert!(runtime.take_exit_request());
        assert!(!runtime.take_exit_request());
    }

    #[test]
    fn frame_requests_are_coalesced_and_suppressed_while_suspended() {
        let mut runtime = UiRuntime::new(Element::new(Text::new("frame")));
        let requester = Rc::new(RequestCounter::default());
        runtime.set_frame_requester(requester.clone());
        runtime.frame().unwrap();

        let before = requester.0.get();
        runtime.request_frame();
        runtime.request_frame();
        assert_eq!(requester.0.get(), before + 1);

        runtime.handle_event(&Event::Lifecycle(Lifecycle::Suspended));
        runtime.request_frame();
        assert_eq!(requester.0.get(), before + 1);
        assert!(runtime.frame().unwrap().is_none());

        runtime.handle_event(&Event::Lifecycle(Lifecycle::Resumed));
        assert_eq!(requester.0.get(), before + 2);
    }

    #[test]
    fn pointer_move_without_hover_change_does_not_run_layout() {
        let layouts = Rc::new(Cell::new(0));
        let mut runtime = UiRuntime::new(Element::new(LayoutProbe {
            layouts: layouts.clone(),
        }));
        let requester = Rc::new(RequestCounter::default());
        runtime.set_viewport(Size::new(100.0, 40.0));
        runtime.set_frame_requester(requester.clone());
        runtime.frame().unwrap();
        let layouts_after_first_frame = layouts.get();
        let redraws_before_move = requester.0.get();

        runtime.handle_event(&Event::Pointer(PointerEvent::new(
            PointerPhase::Move,
            Offset::new(10.0, 10.0),
        )));
        assert_eq!(requester.0.get(), redraws_before_move + 1);
        runtime.frame().unwrap();

        assert_eq!(layouts.get(), layouts_after_first_frame);
    }

    #[test]
    fn one_event_batches_multiple_state_changes_into_one_redraw() {
        let requester = Rc::new(RequestCounter::default());
        let mut runtime = UiRuntime::new(Element::new(BatchEventProbe {
            first: State::new(0),
            second: State::new(0),
        }));
        runtime.set_viewport(Size::new(100.0, 40.0));
        runtime.set_frame_requester(requester.clone());
        runtime.frame().unwrap();
        let before = requester.0.get();

        assert_eq!(
            runtime.handle_event(&Event::Window(WindowEvent::Closed)),
            EventResult::Handled
        );

        assert_eq!(requester.0.get(), before + 1);
    }

    #[test]
    fn dropping_runtime_unmounts_its_root_tree() {
        let unmounts = Rc::new(Cell::new(0));
        let runtime = UiRuntime::new(Element::new(UnmountProbe(unmounts.clone())));

        drop(runtime);

        assert_eq!(unmounts.get(), 1);
    }

    #[test]
    fn runtime_runs_event_microtask_build_layout_paint_and_post_frame_in_order() {
        let state = State::new(0);
        let phases = Rc::new(std::cell::RefCell::new(Vec::new()));
        let mut runtime = UiRuntime::new(Element::new(PhaseProbe {
            state,
            phases: phases.clone(),
        }));
        runtime.set_viewport(Size::new(100.0, 40.0));
        runtime.frame().unwrap();
        phases.borrow_mut().clear();

        let microtask_phases = phases.clone();
        runtime
            .scheduler()
            .post_microtask(move || microtask_phases.borrow_mut().push("microtask"));
        let post_frame_phases = phases.clone();
        runtime
            .scheduler()
            .post_frame(move || post_frame_phases.borrow_mut().push("post-frame"));
        runtime.handle_event(&Event::Window(WindowEvent::Closed));
        runtime.frame().unwrap();

        assert_eq!(
            *phases.borrow(),
            [
                "event",
                "microtask",
                "build",
                "layout",
                "paint",
                "post-frame"
            ]
        );
    }

    #[test]
    fn state_written_during_build_is_deferred_and_loop_guard_returns_runtime_error() {
        let state = State::new(0);
        let mutate_during_build = Rc::new(Cell::new(false));
        let mut runtime = UiRuntime::new(Element::new(BuildMutationProbe {
            state: state.clone(),
            mutate_during_build: mutate_during_build.clone(),
            builds: Rc::new(Cell::new(0)),
        }));
        runtime.set_viewport(Size::new(100.0, 40.0));
        runtime.frame().unwrap();
        mutate_during_build.set(true);
        state.set(1);

        for expected_value in 2..=9 {
            runtime.frame().unwrap();
            assert_eq!(state.get(), expected_value);
        }

        assert!(matches!(runtime.frame(), Err(crate::Error::Runtime(_))));
    }

    struct PhaseProbe {
        state: State<usize>,
        phases: Rc<std::cell::RefCell<Vec<&'static str>>>,
    }

    impl Widget for PhaseProbe {
        fn children(&self) -> Vec<Child> {
            self.phases.borrow_mut().push("build");
            vec![Box::new(Text::new(self.state.get().to_string()))]
        }

        fn state_signals(&self) -> Vec<StateSignal> {
            vec![self.state.signal()]
        }

        fn layout(&self, constraints: BoxConstraints) -> Size {
            self.phases.borrow_mut().push("layout");
            constraints.constrain(Size::new(100.0, 40.0))
        }

        fn paint(
            &self,
            _bounds: crate::core::Rect,
            _display_list: &mut crate::render::DisplayList,
        ) {
            self.phases.borrow_mut().push("paint");
        }

        fn handle_event(&mut self, _event: &Event, _bounds: crate::core::Rect) -> bool {
            self.phases.borrow_mut().push("event");
            self.state.set(self.state.get() + 1);
            true
        }
    }

    struct BuildMutationProbe {
        state: State<usize>,
        mutate_during_build: Rc<Cell<bool>>,
        builds: Rc<Cell<usize>>,
    }

    impl Widget for BuildMutationProbe {
        fn layout(&self, constraints: BoxConstraints) -> Size {
            // Deliberately does not delegate to `children()`, which has side effects here.
            constraints.constrain(Size::default())
        }

        fn children(&self) -> Vec<Child> {
            self.builds.set(self.builds.get() + 1);
            if self.mutate_during_build.get() {
                self.state.set(self.state.get() + 1);
            }
            vec![Box::new(Text::new(self.state.get().to_string()))]
        }

        fn state_signals(&self) -> Vec<StateSignal> {
            vec![self.state.signal()]
        }
    }

    struct LayoutProbe {
        layouts: Rc<Cell<usize>>,
    }

    struct BatchEventProbe {
        first: State<usize>,
        second: State<usize>,
    }

    struct UnmountProbe(Rc<Cell<usize>>);

    impl Widget for UnmountProbe {
        fn unmounted(&self, _scope: &Scope) {
            self.0.set(self.0.get() + 1);
        }
    }

    impl Widget for BatchEventProbe {
        fn state_signals(&self) -> Vec<StateSignal> {
            vec![self.first.signal(), self.second.signal()]
        }

        fn layout(&self, constraints: BoxConstraints) -> Size {
            constraints.constrain(Size::new(100.0, 40.0))
        }

        fn handle_event(&mut self, _event: &Event, _bounds: crate::core::Rect) -> bool {
            self.first.set(self.first.get() + 1);
            self.second.set(self.second.get() + 1);
            true
        }
    }

    impl Widget for LayoutProbe {
        fn layout(&self, constraints: BoxConstraints) -> Size {
            self.layouts.set(self.layouts.get() + 1);
            constraints.constrain(Size::new(100.0, 40.0))
        }

        fn hit_test(&self, point: Offset, bounds: crate::core::Rect) -> bool {
            crate::events::point_in_rect(bounds, point)
        }

        fn handle_event(&mut self, event: &Event, _bounds: crate::core::Rect) -> bool {
            matches!(event, Event::Pointer(pointer) if pointer.phase == PointerPhase::Move)
        }
    }
}
