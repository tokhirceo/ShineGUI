//! Interactive button widgets and event state.

use std::{cell::RefCell, rc::Rc};

use crate::{
    core::{Offset, Rect, Size, Widget},
    events::{
        ElementState, Event, FocusEvent, InteractionState, Key, NamedKey, PointerButton,
        PointerEvent, PointerPhase,
    },
    layout::BoxConstraints,
    render::DisplayList,
    style::{Border, BoxStyle, Styled},
    theme::Theme,
};

type ClickCallback = Rc<RefCell<Box<dyn FnMut()>>>;

#[derive(Clone, Default)]
struct ButtonRuntimeState {
    state: InteractionState,
    pointer_pressed: bool,
    keyboard_pressed: Option<Key>,
    bounds: Rect,
}

/// A pressable action control.
#[derive(Default)]
pub struct Button {
    label: String,
    style: BoxStyle,
    state: InteractionState,
    pointer_pressed: bool,
    keyboard_pressed: Option<Key>,
    bounds: Rect,
    on_click: Option<ClickCallback>,
}

impl Button {
    fn sync_runtime_state(&mut self, runtime: &ButtonRuntimeState) {
        self.state = runtime.state;
        self.pointer_pressed = runtime.pointer_pressed;
        self.keyboard_pressed = runtime.keyboard_pressed.clone();
        self.bounds = runtime.bounds;
    }

    fn write_runtime_state(&self, runtime: &mut ButtonRuntimeState) {
        runtime.state = self.state;
        runtime.pointer_pressed = self.pointer_pressed;
        runtime.keyboard_pressed = self.keyboard_pressed.clone();
        runtime.bounds = self.bounds;
    }

    /// Creates a button with the given text label.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            style: BoxStyle::default(),
            state: InteractionState::default(),
            pointer_pressed: false,
            keyboard_pressed: None,
            bounds: Rect::default(),
            on_click: None,
        }
    }

    /// Replaces the button label.
    pub fn text(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// Returns the button label.
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Sets the button's logical bounds used by hit-testing.
    pub fn bounds(mut self, bounds: Rect) -> Self {
        self.bounds = bounds;
        self
    }

    /// Marks the button as disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.state.disabled = disabled;
        if disabled {
            self.state.hovered = false;
            self.state.focused = false;
            self.pointer_pressed = false;
            self.keyboard_pressed = None;
            self.state.pressed = false;
        }
        self
    }

    /// Marks the button as hovered.
    pub fn hovered(mut self, hovered: bool) -> Self {
        self.state.hovered = hovered && !self.state.disabled;
        self
    }

    /// Marks the button as pressed.
    pub fn pressed(mut self, pressed: bool) -> Self {
        self.state.pressed = pressed && !self.state.disabled;
        self
    }

    /// Marks the button as focused.
    pub fn focused(mut self, focused: bool) -> Self {
        self.state.focused = focused && !self.state.disabled;
        self
    }

    /// Sets the click callback.
    pub fn on_click<F>(mut self, callback: F) -> Self
    where
        F: FnMut() + 'static,
    {
        self.on_click = Some(Rc::new(RefCell::new(Box::new(callback))));
        self
    }

    /// Returns the active interaction state.
    pub fn state(&self) -> InteractionState {
        self.state
    }

    /// Dispatches a raw event to this button.
    pub fn handle_event(&mut self, event: &Event) -> bool {
        self.handle_event_at(event, self.bounds)
    }

    fn refresh_pressed_state(&mut self) {
        self.state.pressed = self.pointer_pressed || self.keyboard_pressed.is_some();
    }

    /// Dispatches a raw event using explicit bounds for hit-testing.
    pub fn handle_event_at(&mut self, event: &Event, bounds: Rect) -> bool {
        self.bounds = bounds;
        if self.state.disabled {
            return false;
        }

        match event {
            Event::Pointer(PointerEvent {
                phase: phase @ (PointerPhase::Move | PointerPhase::Enter),
                position,
                ..
            }) => {
                self.state.hovered =
                    *phase == PointerPhase::Enter || point_in_rect(bounds, *position);
                true
            }
            Event::Pointer(PointerEvent {
                phase: PointerPhase::Leave,
                ..
            }) => {
                self.state.hovered = false;
                true
            }
            Event::Pointer(PointerEvent {
                phase: PointerPhase::Cancel,
                ..
            }) => {
                self.state.hovered = false;
                self.pointer_pressed = false;
                self.refresh_pressed_state();
                true
            }
            Event::Pointer(PointerEvent {
                phase: PointerPhase::Down,
                position,
                button: Some(PointerButton::Left),
                ..
            }) => {
                let inside = point_in_rect(bounds, *position);
                self.state.hovered = inside;
                if inside {
                    self.pointer_pressed = true;
                    self.refresh_pressed_state();
                }
                inside
            }
            Event::Pointer(PointerEvent {
                phase: PointerPhase::Up,
                position,
                button: Some(PointerButton::Left),
                ..
            }) => {
                let inside = point_in_rect(bounds, *position);
                self.state.hovered = inside;
                if self.pointer_pressed && inside {
                    self.fire_click();
                }
                self.pointer_pressed = false;
                self.refresh_pressed_state();
                true
            }
            Event::Pointer(PointerEvent {
                phase: PointerPhase::Scroll,
                position,
                ..
            }) => {
                self.state.hovered = point_in_rect(bounds, *position);
                true
            }
            Event::Focus(FocusEvent { gained }) => {
                self.state.focused = *gained;
                if !gained {
                    self.keyboard_pressed = None;
                    self.pointer_pressed = false;
                    self.refresh_pressed_state();
                }
                true
            }
            Event::Window(crate::events::WindowEvent::Focused(focused)) => {
                if !*focused {
                    self.state.focused = false;
                    self.keyboard_pressed = None;
                    self.pointer_pressed = false;
                    self.refresh_pressed_state();
                }
                true
            }
            Event::Window(crate::events::WindowEvent::PointerLeft) => {
                self.state.hovered = false;
                self.pointer_pressed = false;
                self.keyboard_pressed = None;
                self.refresh_pressed_state();
                true
            }
            Event::Key(key_event)
                if self.state.focused
                    && (matches!(key_event.key, Key::Named(NamedKey::Enter | NamedKey::Space))
                        || matches!(&key_event.key, Key::Character(text) if text == " ")) =>
            {
                if key_event.state == ElementState::Pressed {
                    if key_event.repeat && self.keyboard_pressed.is_none() {
                        return false;
                    }
                    self.keyboard_pressed = Some(key_event.key.clone());
                    self.refresh_pressed_state();
                } else if self.keyboard_pressed.as_ref() == Some(&key_event.key) {
                    self.keyboard_pressed = None;
                    self.refresh_pressed_state();
                    self.fire_click();
                }
                true
            }
            _ => false,
        }
    }

    fn fire_click(&mut self) {
        if let Some(callback) = self.on_click.as_ref() {
            let mut callback = callback.borrow_mut();
            callback();
        }
    }

    fn paint_with_interaction_state(
        &self,
        bounds: Rect,
        state: InteractionState,
        display_list: &mut DisplayList,
    ) {
        let theme = Theme::current();
        let colors = theme.colors();
        // An explicit `background` replaces the theme's primary fill. A (nearly) transparent
        // one makes a flat button: no resting fill or border, text in the theme text color.
        let custom = self.style.background;
        let flat = custom.is_some_and(|color| color.a < 40);
        let resting = custom.unwrap_or(colors.primary);
        let background = if state.disabled {
            colors.surface
        } else if state.pressed {
            pressed_color(if flat { colors.surface } else { resting })
        } else if state.hovered || state.focused {
            colors.surface
        } else {
            resting
        };
        let foreground = if state.disabled {
            colors.muted_text
        } else if state.pressed {
            if flat { colors.text } else { colors.background }
        } else if state.hovered || state.focused || flat {
            colors.text
        } else if custom.is_some() {
            contrasting_text(blend_over(resting, colors.background))
        } else {
            colors.background
        };
        let border = if state.focused {
            Border::new(colors.border, 2.0)
        } else if flat && !state.hovered {
            Border::new(crate::core::Color::new(0, 0, 0, 0), 0.0)
        } else {
            Border::new(colors.border, 1.0)
        };
        let radius = self.style.border_radius.unwrap_or(8.0);

        display_list.fill_rounded_rect(bounds, radius, background);
        if border.width > 0.0 {
            display_list.stroke_rounded_rect(bounds, radius, border.color, border.width);
        }

        if !self.label.is_empty() {
            let text_bounds = Rect::new(
                bounds.x + 12.0,
                bounds.y + 8.0,
                bounds.width - 24.0,
                bounds.height - 16.0,
            );
            let text = crate::text::TextCommand::new(self.label.clone(), text_bounds)
                .color(foreground)
                .font_size(14.0);
            display_list.push_clip(bounds);
            display_list.draw_text(text);
            display_list.pop_clip();
        }
    }
}

impl Widget for Button {
    fn create_state(&self) -> Box<dyn std::any::Any> {
        Box::new(ButtonRuntimeState {
            state: self.state,
            pointer_pressed: self.pointer_pressed,
            keyboard_pressed: self.keyboard_pressed.clone(),
            bounds: self.bounds,
        })
    }

    fn sync_state(&mut self, state: &dyn std::any::Any) {
        let Some(runtime) = state.downcast_ref::<ButtonRuntimeState>() else {
            return;
        };
        self.sync_runtime_state(runtime);
    }

    fn capture_state(&mut self, state: &mut dyn std::any::Any) {
        let runtime = state
            .downcast_mut::<ButtonRuntimeState>()
            .expect("Button node state type mismatch during state capture");
        self.write_runtime_state(runtime);
    }

    fn handle_event_with_state(
        &mut self,
        event: &Event,
        bounds: Rect,
        state: &mut dyn std::any::Any,
    ) -> bool {
        let runtime = state
            .downcast_mut::<ButtonRuntimeState>()
            .expect("Button node state type mismatch during event dispatch");

        self.bounds = bounds;
        let handled = self.handle_event_at(event, bounds);
        self.write_runtime_state(runtime);
        handled
    }

    fn layout(&self, constraints: BoxConstraints) -> Size {
        let width = self.style.width.unwrap_or(120.0);
        let height = self.style.height.unwrap_or(36.0);
        constraints.constrain(Size::new(width, height))
    }

    fn is_focusable(&self) -> bool {
        !self.state.disabled
    }

    fn is_focused(&self) -> bool {
        self.state.focused
    }

    fn set_focused(&mut self, focused: bool) -> bool {
        self.state.focused = focused && !self.state.disabled;
        if !self.state.focused {
            self.keyboard_pressed = None;
            self.pointer_pressed = false;
            self.refresh_pressed_state();
        }
        true
    }

    fn handle_event(&mut self, event: &Event, bounds: Rect) -> bool {
        self.handle_event_at(event, bounds)
    }

    fn hit_test(&self, point: Offset, bounds: Rect) -> bool {
        point_in_rect(bounds, point)
    }

    fn paint(&self, bounds: Rect, display_list: &mut DisplayList) {
        self.paint_with_interaction_state(bounds, self.state, display_list);
    }

    fn paint_with_state(
        &self,
        bounds: Rect,
        state: &dyn std::any::Any,
        display_list: &mut DisplayList,
    ) {
        let Some(runtime) = state.downcast_ref::<ButtonRuntimeState>() else {
            debug_assert!(false, "Button node state type mismatch during paint");
            return self.paint(bounds, display_list);
        };
        self.paint_with_interaction_state(bounds, runtime.state, display_list);
    }
}

impl Styled for Button {
    fn box_style_mut(&mut self) -> &mut BoxStyle {
        &mut self.style
    }
}

/// A thin wrapper around [`Button`] for explicit text actions.
pub type TextButton = Button;

/// A button designed to carry a single icon glyph.
pub type IconButton = Button;

/// Composites `top` (with its alpha) over an opaque `bottom` color.
fn blend_over(top: crate::core::Color, bottom: crate::core::Color) -> crate::core::Color {
    let alpha = f32::from(top.a) / 255.0;
    let mix = |t: u8, b: u8| (f32::from(t) * alpha + f32::from(b) * (1.0 - alpha)).round() as u8;
    crate::core::Color::new(
        mix(top.r, bottom.r),
        mix(top.g, bottom.g),
        mix(top.b, bottom.b),
        255,
    )
}

/// Picks dark or light text for readable contrast on `background`.
fn contrasting_text(background: crate::core::Color) -> crate::core::Color {
    let luminance = 0.299 * f32::from(background.r)
        + 0.587 * f32::from(background.g)
        + 0.114 * f32::from(background.b);
    if luminance > 150.0 {
        crate::core::Color::new(17, 24, 39, 255)
    } else {
        crate::core::Color::new(255, 255, 255, 255)
    }
}

fn point_in_rect(bounds: Rect, point: Offset) -> bool {
    point.x >= bounds.x
        && point.x <= bounds.x + bounds.width
        && point.y >= bounds.y
        && point.y <= bounds.y + bounds.height
}

fn pressed_color(color: crate::core::Color) -> crate::core::Color {
    crate::core::Color::rgb(
        color.r.saturating_sub(24),
        color.g.saturating_sub(24),
        color.b.saturating_sub(24),
    )
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use crate::{
        core::{Color, Rect, Size, Widget},
        events::{
            ElementState, Event, FocusEvent, KeyEvent, NamedKey, PointerButton, PointerEvent,
            PointerPhase,
        },
        layout::BoxConstraints,
        render::{DisplayList, DrawCommand},
    };

    use super::Button;

    #[test]
    fn button_dispatches_hover_press_and_click() {
        let mut button = Button::new("Install");
        let bounds = Rect::new(10.0, 20.0, 80.0, 30.0);

        assert!(button.handle_event_at(
            &Event::Pointer(PointerEvent::new(
                PointerPhase::Move,
                crate::core::Offset::new(15.0, 25.0)
            )),
            bounds,
        ));
        assert!(button.state().hovered);

        assert!(
            button.handle_event_at(
                &Event::Pointer(
                    PointerEvent::new(PointerPhase::Down, crate::core::Offset::new(30.0, 28.0))
                        .with_button(PointerButton::Left)
                ),
                bounds,
            )
        );
        assert!(button.state().pressed);

        let clicked = Rc::new(Cell::new(false));
        let clicked_handle = clicked.clone();
        let mut clickable = Button::new("Install").on_click(move || {
            clicked_handle.set(true);
        });
        clickable.handle_event_at(
            &Event::Pointer(
                PointerEvent::new(PointerPhase::Down, crate::core::Offset::new(30.0, 28.0))
                    .with_button(PointerButton::Left),
            ),
            bounds,
        );
        clickable.handle_event_at(
            &Event::Pointer(
                PointerEvent::new(PointerPhase::Up, crate::core::Offset::new(30.0, 28.0))
                    .with_button(PointerButton::Left),
            ),
            bounds,
        );
        assert!(clicked.get());
    }

    #[test]
    fn button_click_requires_press_and_release_inside_its_bounds() {
        let clicked = Rc::new(Cell::new(false));
        let clicked_handle = clicked.clone();
        let mut button = Button::new("Submit").on_click(move || clicked_handle.set(true));
        let bounds = Rect::new(10.0, 20.0, 80.0, 30.0);

        button.handle_event_at(
            &Event::Pointer(
                PointerEvent::new(PointerPhase::Down, crate::core::Offset::new(20.0, 25.0))
                    .with_button(PointerButton::Left),
            ),
            bounds,
        );
        button.handle_event_at(
            &Event::Pointer(
                PointerEvent::new(PointerPhase::Up, crate::core::Offset::new(200.0, 200.0))
                    .with_button(PointerButton::Left),
            ),
            bounds,
        );

        assert!(!clicked.get());
        assert!(!button.state().pressed);
    }

    #[test]
    fn button_scroll_updates_hover_state() {
        let mut button = Button::new("Scroll");
        let bounds = Rect::new(10.0, 20.0, 80.0, 30.0);

        assert!(
            button.handle_event_at(
                &Event::Pointer(
                    PointerEvent::new(PointerPhase::Scroll, crate::core::Offset::new(20.0, 25.0))
                        .with_delta(crate::core::Offset::new(0.0, 12.0)),
                ),
                bounds,
            )
        );
        assert!(button.state().hovered);
    }

    #[test]
    fn button_paint_distinguishes_normal_hover_pressed_disabled_and_focused_states() {
        let bounds = Rect::new(0.0, 0.0, 120.0, 36.0);
        let buttons = [
            Button::new("Action"),
            Button::new("Action").hovered(true),
            Button::new("Action").pressed(true),
            Button::new("Action").disabled(true),
            Button::new("Action").focused(true),
        ];
        let painted: Vec<_> = buttons
            .iter()
            .map(|button| {
                let mut display_list = DisplayList::new();
                button.paint(bounds, &mut display_list);
                display_list
            })
            .collect();

        for left in 0..painted.len() {
            for right in left + 1..painted.len() {
                assert_ne!(painted[left], painted[right]);
            }
        }

        assert!(matches!(
            painted[2].commands()[0],
            DrawCommand::FillRoundedRect { color, .. }
                if color == Color::rgb(14, 75, 211)
        ));

        let pressed_hover = Button::new("Action").hovered(true).pressed(true);
        let mut display_list = DisplayList::new();
        pressed_hover.paint(bounds, &mut display_list);
        let first = display_list.commands()[0].clone();
        assert!(matches!(
            first,
            DrawCommand::FillRoundedRect { color, .. }
                if color == Color::rgb(14, 75, 211)
        ));
    }

    #[test]
    fn button_element_paint_reads_interaction_from_node_state() {
        let button = Button::new("Action");
        let mut state = button.create_state();
        let runtime = state
            .downcast_mut::<super::ButtonRuntimeState>()
            .expect("button node state should have the button runtime type");
        runtime.state.hovered = true;

        let mut display_list = DisplayList::new();
        button.paint_with_state(
            Rect::new(0.0, 0.0, 120.0, 36.0),
            state.as_ref(),
            &mut display_list,
        );

        assert!(matches!(
            display_list.commands()[0],
            DrawCommand::FillRoundedRect { color, .. }
                if color == crate::theme::Theme::light().colors().surface
        ));
    }

    #[test]
    fn button_element_paint_preserves_initial_disabled_state() {
        let size = crate::core::Size::new(120.0, 36.0);
        let mut element = crate::core::Element::new(Button::new("Disabled").disabled(true));
        element.set_bounds(Rect::new(0.0, 0.0, size.width, size.height));
        element.layout_tree(crate::layout::BoxConstraints::tight(size));

        let mut display_list = DisplayList::new();
        element.paint_tree(&mut display_list);

        assert!(matches!(
            display_list.commands()[0],
            DrawCommand::FillRoundedRect { color, .. }
                if color == crate::theme::Theme::light().colors().surface
        ));
    }

    #[test]
    fn disabled_button_clears_hover_focus_and_press_flags() {
        let mut button = Button::new("Save")
            .hovered(true)
            .focused(true)
            .pressed(true);

        button = button.disabled(true);

        assert!(!button.state().hovered);
        assert!(!button.state().focused);
        assert!(!button.state().pressed);
        assert!(button.state().disabled);
    }

    #[test]
    fn button_focus_and_disabled_states_are_respected() {
        let mut button = Button::new("Save").disabled(true);

        assert!(button.set_focused(true));
        assert!(!button.is_focused());
        assert!(
            !button.handle_event_at(
                &Event::Pointer(
                    PointerEvent::new(PointerPhase::Down, crate::core::Offset::new(5.0, 5.0))
                        .with_button(PointerButton::Left)
                ),
                Rect::new(0.0, 0.0, 50.0, 20.0),
            )
        );
        assert!(!button.handle_event_at(
            &Event::Focus(FocusEvent::gained()),
            Rect::new(0.0, 0.0, 50.0, 20.0),
        ));
        assert!(!button.state().focused);
        assert!(!button.is_focusable());
    }

    #[test]
    fn focus_loss_clears_pending_keyboard_and_pointer_press_state() {
        let clicked = Rc::new(Cell::new(false));
        let clicked_handle = clicked.clone();
        let mut button = Button::new("Submit").on_click(move || clicked_handle.set(true));

        assert!(button.handle_event(&Event::Focus(FocusEvent::gained())));
        assert!(button.handle_event(&Event::Key(KeyEvent::named(
            NamedKey::Enter,
            ElementState::Pressed,
        ))));
        assert!(button.state().pressed);

        assert!(button.handle_event(&Event::Focus(FocusEvent::lost())));
        assert!(!button.state().pressed);
        assert!(!button.handle_event(&Event::Key(KeyEvent::named(
            NamedKey::Enter,
            ElementState::Released,
        ))));
        assert!(!clicked.get());

        let mut pointer_button = Button::new("Pointer");
        let bounds = Rect::new(0.0, 0.0, 40.0, 20.0);
        assert!(
            pointer_button.handle_event_at(
                &Event::Pointer(
                    PointerEvent::new(PointerPhase::Down, crate::core::Offset::new(10.0, 10.0))
                        .with_button(PointerButton::Left)
                ),
                bounds,
            )
        );
        assert!(pointer_button.state().pressed);
        assert!(pointer_button.handle_event(&Event::Focus(FocusEvent::lost())));
        assert!(!pointer_button.state().pressed);
    }

    #[test]
    fn window_focus_and_pointer_leave_clear_hover_and_pending_press_state() {
        let mut button = Button::new("Submit");

        button.handle_event(&Event::Focus(FocusEvent::gained()));
        button.handle_event(&Event::Key(KeyEvent::named(
            NamedKey::Space,
            ElementState::Pressed,
        )));
        assert!(button.state().pressed);

        assert!(button.handle_event(&Event::Window(crate::events::WindowEvent::Focused(false))));
        assert!(!button.state().focused);
        assert!(!button.state().pressed);

        button.handle_event_at(
            &Event::Pointer(PointerEvent::new(
                PointerPhase::Move,
                crate::core::Offset::new(10.0, 10.0),
            )),
            Rect::new(0.0, 0.0, 40.0, 20.0),
        );
        assert!(button.state().hovered);

        assert!(button.handle_event(&Event::Window(crate::events::WindowEvent::PointerLeft)));
        assert!(!button.state().hovered);
        assert!(!button.state().pressed);
    }

    #[test]
    fn pointer_release_outside_the_button_clears_hover_and_does_not_click() {
        let clicked = Rc::new(Cell::new(false));
        let clicked_handle = clicked.clone();
        let mut button = Button::new("Submit").on_click(move || clicked_handle.set(true));
        let bounds = Rect::new(0.0, 0.0, 40.0, 20.0);

        assert!(
            button.handle_event_at(
                &Event::Pointer(
                    PointerEvent::new(PointerPhase::Down, crate::core::Offset::new(10.0, 10.0))
                        .with_button(PointerButton::Left),
                ),
                bounds,
            )
        );
        assert!(button.state().hovered);
        assert!(button.state().pressed);

        assert!(
            button.handle_event_at(
                &Event::Pointer(
                    PointerEvent::new(PointerPhase::Up, crate::core::Offset::new(200.0, 200.0))
                        .with_button(PointerButton::Left),
                ),
                bounds,
            )
        );
        assert!(!button.state().hovered);
        assert!(!button.state().pressed);
        assert!(!clicked.get());
    }

    #[test]
    fn element_tree_captures_pointer_release_for_the_pressed_button() {
        struct ProbeWidget {
            pressed: Rc<Cell<bool>>,
        }

        impl Widget for ProbeWidget {
            fn layout(&self, constraints: BoxConstraints) -> Size {
                constraints.constrain(Size::new(200.0, 200.0))
            }

            fn hit_test(&self, point: crate::core::Offset, bounds: Rect) -> bool {
                crate::events::point_in_rect(bounds, point)
            }

            fn handle_event(&mut self, event: &Event, bounds: Rect) -> bool {
                match event {
                    Event::Pointer(PointerEvent {
                        phase: PointerPhase::Down,
                        position,
                        button: Some(PointerButton::Left),
                        ..
                    }) => {
                        if crate::events::point_in_rect(bounds, *position) {
                            self.pressed.set(true);
                            true
                        } else {
                            false
                        }
                    }
                    Event::Pointer(PointerEvent {
                        phase: PointerPhase::Up,
                        position: _,
                        button: Some(PointerButton::Left),
                        ..
                    }) => {
                        self.pressed.set(false);
                        true
                    }
                    _ => false,
                }
            }
        }

        let pressed = Rc::new(Cell::new(false));
        let mut root =
            crate::core::Element::new(crate::widgets::Column::new().child(ProbeWidget {
                pressed: pressed.clone(),
            }));
        root.set_bounds(Rect::new(0.0, 0.0, 200.0, 200.0));
        root.layout_tree(BoxConstraints::tight(Size::new(200.0, 200.0)));

        assert!(
            root.dispatch_event(&Event::Pointer(
                PointerEvent::new(PointerPhase::Down, crate::core::Offset::new(10.0, 10.0))
                    .with_button(PointerButton::Left),
            ))
        );
        assert!(pressed.get());

        assert!(
            root.dispatch_event(&Event::Pointer(
                PointerEvent::new(PointerPhase::Up, crate::core::Offset::new(200.0, 200.0))
                    .with_button(PointerButton::Left),
            ))
        );
        assert!(!pressed.get());
    }

    #[test]
    fn pointer_capture_preserves_drag_delivery_and_scroll_hit_testing() {
        struct ScrollProbe {
            downs: Rc<Cell<usize>>,
            moves: Rc<Cell<usize>>,
            hovered: Rc<Cell<bool>>,
            scrolls: Rc<Cell<usize>>,
        }

        impl Widget for ScrollProbe {
            fn layout(&self, constraints: BoxConstraints) -> Size {
                constraints.constrain(Size::new(50.0, 40.0))
            }

            fn hit_test(&self, point: crate::core::Offset, bounds: Rect) -> bool {
                crate::events::point_in_rect(bounds, point)
            }

            fn handle_event(&mut self, event: &Event, bounds: Rect) -> bool {
                match event {
                    Event::Pointer(PointerEvent {
                        phase: PointerPhase::Down,
                        position,
                        button: Some(PointerButton::Left),
                        ..
                    }) if crate::events::point_in_rect(bounds, *position) => {
                        self.downs.set(self.downs.get() + 1);
                        true
                    }
                    Event::Pointer(PointerEvent {
                        phase: PointerPhase::Move,
                        position,
                        ..
                    }) => {
                        self.moves.set(self.moves.get() + 1);
                        self.hovered
                            .set(crate::events::point_in_rect(bounds, *position));
                        true
                    }
                    Event::Pointer(PointerEvent {
                        phase: PointerPhase::Scroll,
                        position,
                        ..
                    }) if crate::events::point_in_rect(bounds, *position) => {
                        self.scrolls.set(self.scrolls.get() + 1);
                        true
                    }
                    _ => false,
                }
            }
        }

        let first_downs = Rc::new(Cell::new(0));
        let first_moves = Rc::new(Cell::new(0));
        let first_hovered = Rc::new(Cell::new(false));
        let first_scrolls = Rc::new(Cell::new(0));
        let second_downs = Rc::new(Cell::new(0));
        let second_moves = Rc::new(Cell::new(0));
        let second_hovered = Rc::new(Cell::new(false));
        let second_scrolls = Rc::new(Cell::new(0));
        let mut root = crate::core::Element::new(
            crate::widgets::Row::new()
                .child(ScrollProbe {
                    downs: first_downs.clone(),
                    moves: first_moves.clone(),
                    hovered: first_hovered.clone(),
                    scrolls: first_scrolls.clone(),
                })
                .child(ScrollProbe {
                    downs: second_downs.clone(),
                    moves: second_moves.clone(),
                    hovered: second_hovered.clone(),
                    scrolls: second_scrolls.clone(),
                }),
        );
        root.set_bounds(Rect::new(0.0, 0.0, 100.0, 40.0));
        root.layout_tree(BoxConstraints::tight(Size::new(100.0, 40.0)));

        assert!(
            root.dispatch_event(&Event::Pointer(
                PointerEvent::new(PointerPhase::Down, crate::core::Offset::new(10.0, 10.0))
                    .with_button(PointerButton::Left),
            ))
        );
        assert_eq!(first_downs.get(), 1);

        assert!(root.dispatch_event(&Event::Pointer(PointerEvent::new(
            PointerPhase::Move,
            crate::core::Offset::new(70.0, 10.0),
        ))));
        assert_eq!(first_moves.get(), 1);
        assert_eq!(second_moves.get(), 1);
        assert!(second_hovered.get());

        assert!(root.dispatch_event(&Event::Pointer(PointerEvent::new(
            PointerPhase::Move,
            crate::core::Offset::new(120.0, 10.0),
        ))));
        assert!(!second_hovered.get());

        assert!(
            root.dispatch_event(&Event::Pointer(
                PointerEvent::new(PointerPhase::Scroll, crate::core::Offset::new(70.0, 10.0))
                    .with_delta(crate::core::Offset::new(0.0, 12.0)),
            ))
        );
        assert_eq!(first_scrolls.get(), 0);
        assert_eq!(second_scrolls.get(), 1);
    }

    #[test]
    fn focused_button_activates_once_after_enter_or_space_is_released() {
        let clicked = Rc::new(Cell::new(0));
        let clicked_handle = clicked.clone();
        let mut button = Button::new("Submit").on_click(move || {
            clicked_handle.set(clicked_handle.get() + 1);
        });

        assert!(!button.handle_event(&Event::Key(KeyEvent::named(
            NamedKey::Enter,
            ElementState::Pressed,
        ))));
        assert!(button.handle_event(&Event::Focus(FocusEvent::gained())));
        assert!(button.handle_event(&Event::Key(KeyEvent::named(
            NamedKey::Enter,
            ElementState::Pressed,
        ))));
        assert!(button.state().pressed);
        assert_eq!(clicked.get(), 0);

        assert!(button.handle_event(&Event::Key(KeyEvent::named(
            NamedKey::Enter,
            ElementState::Released,
        ))));
        assert!(!button.state().pressed);
        assert_eq!(clicked.get(), 1);

        assert!(button.handle_event(&Event::Key(KeyEvent::named(
            NamedKey::Space,
            ElementState::Pressed,
        ))));
        assert!(button.handle_event(&Event::Key(KeyEvent::named(
            NamedKey::Space,
            ElementState::Released,
        ))));
        assert_eq!(clicked.get(), 2);
    }

    #[test]
    fn focused_button_does_not_start_activation_from_a_repeated_key() {
        let clicked = Rc::new(Cell::new(0));
        let clicked_handle = clicked.clone();
        let mut button = Button::new("Submit").on_click(move || {
            clicked_handle.set(clicked_handle.get() + 1);
        });
        button.handle_event(&Event::Focus(FocusEvent::gained()));

        assert!(!button.handle_event(&Event::Key(
            KeyEvent::named(NamedKey::Enter, ElementState::Pressed).with_repeat(true)
        )));
        assert!(button.handle_event(&Event::Key(KeyEvent::named(
            NamedKey::Enter,
            ElementState::Released,
        ))));
        assert_eq!(clicked.get(), 0);

        assert!(button.handle_event(&Event::Key(KeyEvent::named(
            NamedKey::Enter,
            ElementState::Pressed,
        ))));
        assert!(button.handle_event(&Event::Key(
            KeyEvent::named(NamedKey::Enter, ElementState::Pressed).with_repeat(true)
        )));
        assert!(button.handle_event(&Event::Key(KeyEvent::named(
            NamedKey::Enter,
            ElementState::Released,
        ))));
        assert_eq!(clicked.get(), 1);
    }

    #[test]
    fn focus_loss_cancels_keyboard_press_without_activating() {
        let clicked = Rc::new(Cell::new(false));
        let clicked_handle = clicked.clone();
        let mut button = Button::new("Submit").on_click(move || clicked_handle.set(true));

        button.handle_event(&Event::Focus(FocusEvent::gained()));
        button.handle_event(&Event::Key(KeyEvent::named(
            NamedKey::Space,
            ElementState::Pressed,
        )));
        assert!(button.state().pressed);

        button.handle_event(&Event::Focus(FocusEvent::lost()));
        assert!(!button.state().pressed);
        assert!(!button.handle_event(&Event::Key(KeyEvent::named(
            NamedKey::Space,
            ElementState::Released,
        ))));
        assert!(!clicked.get());
    }

    #[test]
    fn button_widget_hit_test_and_element_dispatch_work() {
        let mut element = crate::core::Element::new(Button::new("Go"));
        let bounds = Rect::new(10.0, 20.0, 80.0, 30.0);
        element.set_bounds(bounds);

        assert!(element.hit_test(crate::core::Offset::new(30.0, 30.0)));
        assert!(element.dispatch_event(&Event::Pointer(PointerEvent::new(
            PointerPhase::Move,
            crate::core::Offset::new(30.0, 30.0)
        ))));
        assert!(crate::events::point_in_rect(
            element.bounds(),
            crate::core::Offset::new(30.0, 30.0),
        ));
    }

    #[test]
    fn tab_key_moves_focus_for_direct_focusable_widgets() {
        let mut root = crate::core::Element::new(Button::new("Focus me"));

        assert!(root.dispatch_event(&Event::Key(KeyEvent::named(
            NamedKey::Tab,
            ElementState::Pressed,
        ))));
        assert!(root.has_focus());
    }

    #[test]
    fn shift_tab_moves_focus_backwards_for_direct_focusable_widgets() {
        let mut root = crate::core::Element::new(Button::new("Focus me"));

        assert!(root.dispatch_event(&Event::Key(KeyEvent::named(
            NamedKey::Tab,
            ElementState::Pressed,
        ))));
        assert!(root.has_focus());

        assert!(
            root.dispatch_event(&Event::Key(
                KeyEvent::named(NamedKey::Tab, ElementState::Pressed)
                    .with_modifiers(crate::events::Modifiers::new().with_shift(true),),
            ))
        );
        assert!(root.has_focus());
    }

    #[test]
    fn button_state_survives_same_identity_rebuild() {
        let size = crate::core::Size::new(120.0, 36.0);
        let mut element =
            crate::core::Element::new(crate::widgets::Column::new().child(Button::new("Focus me")));
        element.set_bounds(Rect::new(0.0, 0.0, size.width, size.height));
        element.layout_tree(crate::layout::BoxConstraints::tight(size));

        assert!(element.dispatch_event(&Event::Pointer(PointerEvent::new(
            PointerPhase::Move,
            crate::core::Offset::new(10.0, 10.0),
        ))));
        assert!(element.dispatch_event(&Event::Key(KeyEvent::named(
            NamedKey::Tab,
            ElementState::Pressed,
        ))));
        assert!(element.has_focus());

        let rebuilt = element.rebuild(crate::widgets::Column::new().child(Button::new("Focus me")));
        assert!(rebuilt);
        assert!(element.has_focus());

        let mut display_list = DisplayList::new();
        element.paint_tree(&mut display_list);
        assert!(matches!(
            display_list.commands()[0],
            DrawCommand::FillRoundedRect { color, .. }
                if color == crate::theme::Theme::light().colors().surface
        ));
    }
}
