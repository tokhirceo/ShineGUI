//! Platform-independent UI events and interaction state.

use crate::core::{ElementId, Offset, Size};

/// Pointer button used by low-level pointer events.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PointerButton {
    /// Primary pointer button.
    #[default]
    Left,
    /// Middle pointer button.
    Middle,
    /// Secondary pointer button.
    Right,
}

/// Pointer event phase.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PointerPhase {
    /// Pointer moved while no button transition occurred.
    #[default]
    Move,
    /// A pointer button was pressed.
    Down,
    /// A pointer button was released.
    Up,
    /// A scroll gesture occurred.
    Scroll,
    /// The pointer entered a widget's hit region.
    Enter,
    /// The pointer left a widget's hit region.
    Leave,
    /// The pointer interaction was cancelled.
    Cancel,
}

/// Identifies one active pointer device contact.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PointerId(pub u64);

impl PointerId {
    /// The stable identifier used for the desktop mouse.
    pub const MOUSE: Self = Self(0);
}

/// The physical kind of pointer that produced an event.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PointerKind {
    /// A mouse or trackpad pointer.
    #[default]
    Mouse,
    /// A touch contact.
    Touch,
    /// A pen or stylus pointer.
    Pen,
}

/// Pointer coordinates and button state for a single interaction event.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerEvent {
    /// Identifier of the active pointer contact.
    pub id: PointerId,
    /// Physical kind of pointer that produced the event.
    pub kind: PointerKind,
    /// Kind of pointer transition or movement.
    pub phase: PointerPhase,
    /// Pointer position in logical window coordinates.
    pub position: Offset,
    /// Button involved in this event, if any.
    pub button: Option<PointerButton>,
    /// Scroll delta in logical pixels.
    pub delta: Offset,
    /// Keyboard modifiers active during the event.
    pub modifiers: Modifiers,
}

impl PointerEvent {
    /// Creates an event with an explicit phase and pointer position.
    pub fn new(phase: PointerPhase, position: Offset) -> Self {
        Self {
            id: PointerId::MOUSE,
            kind: PointerKind::Mouse,
            phase,
            position,
            button: None,
            delta: Offset::default(),
            modifiers: Modifiers::default(),
        }
    }

    /// Sets the pointer identifier.
    pub fn with_id(mut self, id: PointerId) -> Self {
        self.id = id;
        self
    }

    /// Sets the pointer kind.
    pub fn with_kind(mut self, kind: PointerKind) -> Self {
        self.kind = kind;
        self
    }

    /// Sets the pointer button involved.
    pub fn with_button(mut self, button: PointerButton) -> Self {
        self.button = Some(button);
        self
    }

    /// Sets the scroll delta.
    pub fn with_delta(mut self, delta: Offset) -> Self {
        self.delta = delta;
        self
    }

    /// Sets the keyboard modifiers active during the pointer event.
    pub fn with_modifiers(mut self, modifiers: Modifiers) -> Self {
        self.modifiers = modifiers;
        self
    }
}

/// Keyboard modifiers that may be active while a key event is generated.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    /// Whether Shift is held.
    pub shift: bool,
    /// Whether Control is held.
    pub ctrl: bool,
    /// Whether Alt or Option is held.
    pub alt: bool,
    /// Whether the platform Meta or Command key is held.
    pub meta: bool,
}

impl Modifiers {
    /// Creates a modifier set with all flags unset.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the shift-modifier flag.
    pub fn with_shift(mut self, shift: bool) -> Self {
        self.shift = shift;
        self
    }

    /// Sets the control-modifier flag.
    pub fn with_ctrl(mut self, ctrl: bool) -> Self {
        self.ctrl = ctrl;
        self
    }

    /// Sets the alt-modifier flag.
    pub fn with_alt(mut self, alt: bool) -> Self {
        self.alt = alt;
        self
    }

    /// Sets the meta-modifier flag.
    pub fn with_meta(mut self, meta: bool) -> Self {
        self.meta = meta;
        self
    }
}

/// Logical key value, independent of the physical keyboard position.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// A named key such as Enter or ArrowLeft.
    Named(NamedKey),
    /// A character produced by the keyboard or input method.
    Character(String),
    /// The platform could not identify a logical key.
    Unidentified,
}

/// Named logical keys used for navigation and editing commands.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NamedKey {
    /// Tab navigation key.
    Tab,
    /// Enter or Return key.
    Enter,
    /// Space key.
    Space,
    /// Backspace editing key.
    Backspace,
    /// Delete editing key.
    Delete,
    /// Escape key.
    Escape,
    /// Left arrow navigation key.
    ArrowLeft,
    /// Right arrow navigation key.
    ArrowRight,
    /// Up arrow navigation key.
    ArrowUp,
    /// Down arrow navigation key.
    ArrowDown,
    /// Home navigation key.
    Home,
    /// End navigation key.
    End,
    /// Page Up navigation key.
    PageUp,
    /// Page Down navigation key.
    PageDown,
    /// Insert key.
    Insert,
}

/// Physical keyboard code, represented by the platform-independent code name.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct KeyCode(String);

impl KeyCode {
    /// Creates a physical key code from its stable code name.
    pub fn new(code: impl Into<String>) -> Self {
        Self(code.into())
    }

    /// Returns the stable physical code name.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Creates the sentinel code used when a physical key is unavailable.
    pub fn unidentified() -> Self {
        Self::new("Unidentified")
    }
}

/// Whether a keyboard key is pressed or released.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ElementState {
    /// The key is pressed.
    #[default]
    Pressed,
    /// The key is released.
    Released,
}

/// A keyboard event with separate logical and physical key identities.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyEvent {
    /// Logical meaning of the key.
    pub key: Key,
    /// Physical key location code.
    pub code: KeyCode,
    /// Modifiers active when the key event occurred.
    pub modifiers: Modifiers,
    /// Whether the key was pressed or released.
    pub state: ElementState,
    /// Whether this event is an auto-repeat event.
    pub repeat: bool,
}

impl KeyEvent {
    /// Creates a keyboard event with a logical key and state.
    pub fn new(key: Key, state: ElementState) -> Self {
        Self {
            key,
            code: KeyCode::unidentified(),
            state,
            modifiers: Modifiers::default(),
            repeat: false,
        }
    }

    /// Creates an event for a named logical key without a physical code.
    pub fn named(key: NamedKey, state: ElementState) -> Self {
        Self::new(Key::Named(key), state)
    }

    /// Creates an event for a produced character without a physical code.
    pub fn character(text: impl Into<String>, state: ElementState) -> Self {
        Self::new(Key::Character(text.into()), state)
    }

    /// Sets the physical key code.
    pub fn with_code(mut self, code: KeyCode) -> Self {
        self.code = code;
        self
    }

    /// Sets the key modifiers active during the event.
    pub fn with_modifiers(mut self, modifiers: Modifiers) -> Self {
        self.modifiers = modifiers;
        self
    }

    /// Marks the event as a repeated auto-repeat key press.
    pub fn with_repeat(mut self, repeat: bool) -> Self {
        self.repeat = repeat;
        self
    }
}

/// Text produced by a keyboard or input method event.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextEvent {
    /// Text committed by the keyboard or input method.
    pub text: String,
}

impl TextEvent {
    /// Creates a text input event.
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into() }
    }
}

/// Input-method composition and committed text events.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImeEvent {
    /// Input-method composition was enabled.
    Enabled,
    /// The input method updated its uncommitted composition and optional selection range.
    Preedit(String, Option<(usize, usize)>),
    /// The input method committed text.
    Commit(String),
    /// Input-method composition was disabled.
    Disabled,
}

/// Focus transitions for interactive widgets.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FocusEvent {
    /// Whether focus was gained; `false` indicates focus loss.
    pub gained: bool,
}

impl FocusEvent {
    /// Creates a focus-gain event.
    pub fn gained() -> Self {
        Self { gained: true }
    }

    /// Creates a focus-loss event.
    pub fn lost() -> Self {
        Self { gained: false }
    }
}

/// Window-level events forwarded by the desktop host.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WindowEvent {
    /// The logical window size changed.
    Resized(Size),
    /// The window gained or lost operating-system focus.
    Focused(bool),
    /// The pointer left the window surface.
    PointerLeft,
    /// The window has closed.
    Closed,
    /// The user requested that the window close.
    CloseRequested,
}

/// Application lifecycle changes that affect frame production.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lifecycle {
    /// The application is suspended and should stop producing frames.
    Suspended,
    /// The application is active and may produce frames.
    Resumed,
    /// The platform signalled memory pressure.
    MemoryWarning,
}

/// A platform-independent input event.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Pointer movement, button, or scroll input.
    Pointer(PointerEvent),
    /// A logical or physical keyboard event.
    Key(KeyEvent),
    /// Text committed by text input.
    Text(TextEvent),
    /// Input-method composition event.
    Ime(ImeEvent),
    /// Focus gained or lost.
    Focus(FocusEvent),
    /// Window-level state or lifecycle event.
    Window(WindowEvent),
    /// Application lifecycle transition.
    Lifecycle(Lifecycle),
}

/// Whether an event handler consumed an event.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EventResult {
    /// No widget consumed the event.
    #[default]
    Ignored,
    /// A widget consumed the event.
    Handled,
}

/// Per-dispatch controls for propagation, focus requests, and deferred work.
#[derive(Default)]
pub struct EventCtx {
    propagation_stopped: bool,
    focus_request: Option<ElementId>,
    deferred: Vec<Box<dyn FnOnce()>>,
}

impl EventCtx {
    /// Creates an empty event context.
    pub fn new() -> Self {
        Self::default()
    }

    /// Prevents this event from bubbling to ancestor elements.
    pub fn stop_propagation(&mut self) {
        self.propagation_stopped = true;
    }

    /// Requests focus for an element after dispatch completes.
    pub fn request_focus(&mut self, element: ElementId) {
        self.focus_request = Some(element);
    }

    /// Schedules work to run after the current event has finished dispatching.
    pub fn defer(&mut self, callback: impl FnOnce() + 'static) {
        self.deferred.push(Box::new(callback));
    }

    /// Returns whether propagation has been stopped.
    pub fn propagation_stopped(&self) -> bool {
        self.propagation_stopped
    }

    pub(crate) fn take_focus_request(&mut self) -> Option<ElementId> {
        self.focus_request.take()
    }

    pub(crate) fn run_deferred(&mut self) {
        for callback in std::mem::take(&mut self.deferred) {
            callback();
        }
    }
}

/// Interaction state for hover, press, focus, and disabled indications.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InteractionState {
    /// The pointer is over the widget.
    pub hovered: bool,
    /// The widget is in a pressed state.
    pub pressed: bool,
    /// The widget currently has keyboard focus.
    pub focused: bool,
    /// The widget does not accept interaction.
    pub disabled: bool,
}

impl InteractionState {
    /// Creates an interaction state from explicit flags.
    pub fn new(hovered: bool, pressed: bool, focused: bool, disabled: bool) -> Self {
        Self {
            hovered,
            pressed,
            focused,
            disabled,
        }
    }
}

/// Hit-testing trait for geometry-aware widgets.
pub trait HitTest {
    /// Returns true if `point` falls within this geometry.
    fn hit_test(&self, point: Offset) -> bool;
}

impl HitTest for crate::core::Rect {
    fn hit_test(&self, point: Offset) -> bool {
        point_in_rect(*self, point)
    }
}

/// Returns true when a point is inside a rectangle.
pub fn point_in_rect(bounds: crate::core::Rect, point: Offset) -> bool {
    point.x >= bounds.x
        && point.x < bounds.x + bounds.width
        && point.y >= bounds.y
        && point.y < bounds.y + bounds.height
}

/// Manages a simple tab order for focusable widgets.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct FocusManager {
    order: Vec<usize>,
    current: usize,
}

impl FocusManager {
    /// Creates an empty focus manager.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the focus order for the manager.
    pub fn set_order(mut self, order: impl IntoIterator<Item = usize>) -> Self {
        self.order = order.into_iter().collect();
        if self.order.is_empty() {
            self.current = 0;
        }
        self
    }

    /// Requests focus for a specific index.
    pub fn request_focus(&mut self, index: usize) -> Option<usize> {
        if self.order.is_empty() {
            return None;
        }
        self.current = index % self.order.len();
        Some(self.current)
    }

    /// Moves the focus to the next index.
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Option<usize> {
        if self.order.is_empty() {
            return None;
        }
        self.current = (self.current + 1) % self.order.len();
        Some(self.current)
    }

    /// Moves the focus to the previous index.
    #[allow(clippy::should_implement_trait)]
    pub fn previous(&mut self) -> Option<usize> {
        if self.order.is_empty() {
            return None;
        }
        let len = self.order.len();
        self.current = (self.current + len - 1) % len;
        Some(self.current)
    }

    /// Returns the currently focused index.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn current(&self) -> Option<usize> {
        if self.order.is_empty() {
            None
        } else {
            Some(self.current)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ElementState, FocusEvent, FocusManager, HitTest, Key, KeyCode, KeyEvent, Modifiers,
        NamedKey, PointerButton, PointerEvent, PointerPhase, WindowEvent, point_in_rect,
    };
    use crate::core::{Offset, Rect, Size};

    #[test]
    fn pointer_and_focus_events_preserve_their_data() {
        let event = PointerEvent::new(PointerPhase::Down, Offset::new(10.0, 20.0))
            .with_button(PointerButton::Left)
            .with_delta(Offset::new(1.0, 2.0))
            .with_modifiers(Modifiers::new().with_shift(true));
        let focus = FocusEvent::gained();
        let key = KeyEvent::named(NamedKey::Tab, ElementState::Pressed);
        let window = WindowEvent::Resized(Size::new(640.0, 480.0));
        let rect = Rect::new(0.0, 0.0, 10.0, 20.0);
        let mut manager = FocusManager::new().set_order([0, 1, 2]);

        assert_eq!(event.phase, PointerPhase::Down);
        assert_eq!(event.button, Some(PointerButton::Left));
        assert_eq!(event.delta, Offset::new(1.0, 2.0));
        assert!(event.modifiers.shift);
        assert!(focus.gained);
        assert_eq!(key.key, Key::Named(NamedKey::Tab));
        assert_eq!(window, WindowEvent::Resized(Size::new(640.0, 480.0)));
        assert!(rect.hit_test(Offset::new(5.0, 10.0)));
        assert_eq!(manager.next(), Some(1));
        assert_eq!(manager.current(), Some(1));
    }

    #[test]
    fn rectangle_hit_testing_uses_half_open_bounds() {
        let rect = Rect::new(10.0, 20.0, 30.0, 40.0);

        assert!(point_in_rect(rect, Offset::new(10.0, 20.0)));
        assert!(point_in_rect(rect, Offset::new(39.999, 59.999)));
        assert!(!point_in_rect(rect, Offset::new(40.0, 30.0)));
        assert!(!point_in_rect(rect, Offset::new(20.0, 60.0)));
    }

    #[test]
    fn key_event_keeps_logical_physical_and_state_values_separate() {
        let event = KeyEvent::character("x", ElementState::Pressed)
            .with_code(KeyCode::new("KeyX"))
            .with_modifiers(Modifiers::new().with_shift(true))
            .with_repeat(true);

        assert_eq!(event.key, Key::Character("x".to_owned()));
        assert_eq!(event.code.as_str(), "KeyX");
        assert_eq!(event.state, ElementState::Pressed);
        assert!(event.modifiers.shift);
        assert!(event.repeat);
    }

    #[test]
    fn event_context_defers_callbacks_until_after_dispatch() {
        use std::{cell::Cell, rc::Rc};

        let completed = Rc::new(Cell::new(false));
        let callback_state = completed.clone();
        let mut context = super::EventCtx::new();
        context.stop_propagation();
        context.request_focus(crate::core::ElementId::new(4, 2));
        context.defer(move || callback_state.set(true));

        assert!(context.propagation_stopped());
        assert!(!completed.get());
        assert_eq!(
            context.take_focus_request(),
            Some(crate::core::ElementId::new(4, 2))
        );
        context.run_deferred();
        assert!(completed.get());
    }
}
