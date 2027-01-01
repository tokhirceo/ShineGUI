//! Input-field primitives and basic form validation helpers.

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use crate::{
    core::{Offset, Rect, Size, State, Widget},
    events::{
        ElementState, Event, FocusEvent, ImeEvent, Key, KeyEvent, NamedKey, PointerEvent,
        PointerPhase,
    },
    layout::BoxConstraints,
    render::DisplayList,
    style::{BoxStyle, Styled},
    text::TextCommand,
    theme::Theme,
};

/// Validation callback used by controller and form field values.
pub type Validator = Rc<dyn Fn(&str) -> Option<String>>;

type ChangedCallback = Rc<RefCell<Box<dyn FnMut(String)>>>;
type SubmitCallback = Rc<RefCell<Box<dyn FnMut(String)>>>;
type FormSubmitCallback = Rc<RefCell<Box<dyn FnMut(HashMap<String, String>)>>>;
type ToggleChangedCallback = Rc<RefCell<Box<dyn FnMut(bool)>>>;

/// A shared text value controller used by input widgets and forms.
#[derive(Clone)]
pub struct TextController {
    state: State<String>,
    validator: Option<Validator>,
}

impl TextController {
    /// Creates a controller with an initial value.
    pub fn new(initial_value: impl Into<String>) -> Self {
        Self {
            state: State::new(initial_value.into()),
            validator: None,
        }
    }

    /// Sets a validation callback for the controller.
    pub fn validator(mut self, validator: Validator) -> Self {
        self.validator = Some(validator);
        self
    }

    /// Replaces the current value.
    pub fn set_value(&self, value: impl Into<String>) {
        self.state.set(value.into());
    }

    /// Returns the current value.
    pub fn value(&self) -> String {
        self.state.get().clone()
    }

    /// Runs the controller validation callback, if present.
    pub fn validate(&self) -> Option<String> {
        let value = self.state.get();
        self.validator
            .as_ref()
            .and_then(|validator| validator(value.as_str()))
    }
}

/// A text input field with lightweight keyboard editing and validation.
#[derive(Clone)]
pub struct TextField {
    controller: TextController,
    placeholder: String,
    style: BoxStyle,
    disabled: bool,
    focused: bool,
    on_changed: Option<ChangedCallback>,
    on_submit: Option<SubmitCallback>,
}

#[derive(Clone, Copy, Default)]
struct TextFieldRuntimeState {
    focused: bool,
}

impl TextField {
    /// Creates a text input with a controller-backed value.
    pub fn new(controller: TextController) -> Self {
        Self {
            controller,
            placeholder: String::new(),
            style: BoxStyle::default(),
            disabled: false,
            focused: false,
            on_changed: None,
            on_submit: None,
        }
    }

    /// Sets the hint text displayed when the field is empty.
    pub fn placeholder(mut self, value: impl Into<String>) -> Self {
        self.placeholder = value.into();
        self
    }

    /// Marks the input as disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        if disabled {
            self.focused = false;
        }
        self
    }

    /// Marks the input as focused.
    pub fn focused(mut self, value: bool) -> Self {
        self.focused = value && !self.disabled;
        self
    }

    /// Sets the callback invoked whenever the value changes.
    pub fn on_changed<F>(mut self, callback: F) -> Self
    where
        F: FnMut(String) + 'static,
    {
        self.on_changed = Some(Rc::new(RefCell::new(Box::new(callback))));
        self
    }

    /// Sets the callback invoked when the user submits the field.
    pub fn on_submit<F>(mut self, callback: F) -> Self
    where
        F: FnMut(String) + 'static,
    {
        self.on_submit = Some(Rc::new(RefCell::new(Box::new(callback))));
        self
    }

    /// Returns the current value.
    pub fn value(&self) -> String {
        self.controller.value()
    }

    /// Updates the field value and invokes the change callback.
    pub fn set_value(&mut self, value: impl Into<String>) {
        let next = value.into();
        let previous = self.controller.value();
        self.controller.set_value(next.clone());
        if previous != next
            && let Some(callback) = self.on_changed.as_ref()
        {
            let mut callback = callback.borrow_mut();
            callback(next.clone());
        }
    }

    /// Validates the field through the controller validator.
    pub fn validate(&self) -> Option<String> {
        self.controller.validate()
    }

    /// Returns the field's active validation error, if any.
    pub fn error(&self) -> Option<String> {
        self.validate()
    }

    /// Dispatches a raw event using this field's logical bounds.
    pub fn handle_event_at(&mut self, event: &Event, bounds: Rect) -> bool {
        if self.disabled {
            return false;
        }

        match event {
            Event::Pointer(PointerEvent {
                phase: PointerPhase::Down,
                position,
                ..
            }) => {
                let inside = point_in_rect(bounds, *position);
                self.focused = inside;
                inside
            }
            Event::Focus(FocusEvent { gained }) => {
                self.focused = *gained;
                true
            }
            Event::Text(text_event) if self.focused => handle_text_event(self, text_event),
            Event::Ime(ImeEvent::Commit(text)) if self.focused => handle_text_value(self, text),
            Event::Key(key_event) if self.focused => handle_key_event(self, key_event),
            _ => false,
        }
    }

    fn fire_submit(&mut self) {
        let value = self.controller.value();
        if let Some(callback) = self.on_submit.as_ref() {
            let mut callback = callback.borrow_mut();
            callback(value.clone());
        }
    }

    fn paint_with_focus(&self, bounds: Rect, focused: bool, display_list: &mut DisplayList) {
        let theme = Theme::current();
        let colors = theme.colors();
        let fill = if self.disabled {
            colors.surface
        } else {
            colors.background
        };
        let border_color = if self.error().is_some() {
            colors.error
        } else if focused {
            colors.primary
        } else {
            colors.border
        };
        let border_width = if focused { 2.0 } else { 1.0 };
        let value = self.value();
        let display_value = if value.is_empty() {
            self.placeholder.clone()
        } else {
            value.clone()
        };
        let text_color = if value.is_empty() || self.disabled {
            colors.muted_text
        } else {
            colors.text
        };

        display_list.fill_rounded_rect(bounds, 8.0, fill);
        display_list.stroke_rounded_rect(bounds, 8.0, border_color, border_width);

        let text_bounds = Rect::new(
            bounds.x + 10.0,
            bounds.y + 10.0,
            bounds.width - 20.0,
            bounds.height - 20.0,
        );
        let text = TextCommand::new(display_value, text_bounds)
            .color(text_color)
            .font_size(14.0)
            .max_lines(1);
        display_list.draw_text(text);
    }
}

impl Widget for TextField {
    fn create_state(&self) -> Box<dyn std::any::Any> {
        Box::new(TextFieldRuntimeState {
            focused: self.focused,
        })
    }

    fn sync_state(&mut self, state: &dyn std::any::Any) {
        if let Some(runtime) = state.downcast_ref::<TextFieldRuntimeState>() {
            self.focused = runtime.focused;
        }
    }

    fn capture_state(&mut self, state: &mut dyn std::any::Any) {
        let runtime = state
            .downcast_mut::<TextFieldRuntimeState>()
            .expect("TextField node state type mismatch during state capture");
        runtime.focused = self.focused;
    }

    fn handle_event_with_state(
        &mut self,
        event: &Event,
        bounds: Rect,
        state: &mut dyn std::any::Any,
    ) -> bool {
        let runtime = state
            .downcast_mut::<TextFieldRuntimeState>()
            .expect("TextField node state type mismatch during event dispatch");
        let handled = self.handle_event_at(event, bounds);
        runtime.focused = self.focused;
        handled
    }

    fn layout(&self, constraints: BoxConstraints) -> Size {
        let width = self.style.width.unwrap_or(220.0);
        let height = self.style.height.unwrap_or(38.0);
        constraints.constrain(Size::new(width, height))
    }

    fn handle_event(&mut self, event: &Event, bounds: Rect) -> bool {
        self.handle_event_at(event, bounds)
    }

    fn hit_test(&self, point: Offset, bounds: Rect) -> bool {
        point_in_rect(bounds, point)
    }

    fn is_focusable(&self) -> bool {
        !self.disabled
    }

    fn is_focused(&self) -> bool {
        self.focused
    }

    fn set_focused(&mut self, focused: bool) -> bool {
        self.focused = focused && !self.disabled;
        true
    }

    fn paint(&self, bounds: Rect, display_list: &mut DisplayList) {
        self.paint_with_focus(bounds, self.focused, display_list);
    }

    fn paint_with_state(
        &self,
        bounds: Rect,
        state: &dyn std::any::Any,
        display_list: &mut DisplayList,
    ) {
        let Some(runtime) = state.downcast_ref::<TextFieldRuntimeState>() else {
            debug_assert!(false, "TextField node state type mismatch during paint");
            return self.paint(bounds, display_list);
        };
        self.paint_with_focus(bounds, runtime.focused, display_list);
    }
}

impl Styled for TextField {
    fn box_style_mut(&mut self) -> &mut BoxStyle {
        &mut self.style
    }
}

fn handle_key_event(field: &mut TextField, key_event: &KeyEvent) -> bool {
    if key_event.state != ElementState::Pressed || key_event.repeat {
        return false;
    }

    if key_event.modifiers.ctrl || key_event.modifiers.alt || key_event.modifiers.meta {
        return false;
    }

    let mut value = field.controller.value();
    match &key_event.key {
        Key::Named(NamedKey::Backspace) => {
            value.pop();
        }
        Key::Named(NamedKey::Delete) => {
            value.clear();
        }
        Key::Named(NamedKey::Enter) => {
            field.fire_submit();
            return true;
        }
        _ => return false,
    }

    field.set_value(value);
    true
}

fn handle_text_event(field: &mut TextField, text_event: &crate::events::TextEvent) -> bool {
    handle_text_value(field, &text_event.text)
}

fn handle_text_value(field: &mut TextField, text: &str) -> bool {
    if text.is_empty() || text.chars().any(char::is_control) {
        return false;
    }

    let mut value = field.controller.value();
    value.push_str(text);
    field.set_value(value);
    true
}

fn point_in_rect(bounds: Rect, point: Offset) -> bool {
    point.x >= bounds.x
        && point.x <= bounds.x + bounds.width
        && point.y >= bounds.y
        && point.y <= bounds.y + bounds.height
}

/// A controller for boolean values used by toggles and forms.
#[derive(Clone)]
pub struct BoolController {
    state: State<bool>,
    validator: Option<Validator>,
}

impl BoolController {
    /// Creates a controller with an initial boolean value.
    pub fn new(initial_value: bool) -> Self {
        Self {
            state: State::new(initial_value),
            validator: None,
        }
    }

    /// Sets a validation callback for the controller.
    pub fn validator(mut self, validator: Validator) -> Self {
        self.validator = Some(validator);
        self
    }

    /// Returns whether the value is enabled.
    pub fn value(&self) -> bool {
        self.state.get()
    }

    /// Sets the current value.
    pub fn set_value(&self, value: bool) {
        self.state.set(value);
    }

    /// Runs the validator, if present.
    pub fn validate(&self) -> Option<String> {
        let value = self.state.get();
        self.validator
            .as_ref()
            .and_then(|validator| validator(if value { "true" } else { "false" }))
    }
}

/// A label-capable checkbox toggle.
#[derive(Clone)]
pub struct Checkbox {
    label: String,
    controller: BoolController,
    focus: bool,
    disabled: bool,
    on_changed: Option<ToggleChangedCallback>,
}

#[derive(Clone, Copy, Default)]
struct CheckboxRuntimeState {
    focused: bool,
}

impl Checkbox {
    /// Creates a checkbox bound to a boolean controller.
    pub fn new(controller: BoolController) -> Self {
        Self {
            label: String::new(),
            controller,
            focus: false,
            disabled: false,
            on_changed: None,
        }
    }

    /// Sets the checkbox label text.
    pub fn label(mut self, text: impl Into<String>) -> Self {
        self.label = text.into();
        self
    }

    /// Marks the checkbox as disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        if disabled {
            self.focus = false;
        }
        self
    }

    /// Sets the callback invoked when the checked value changes.
    pub fn on_changed<F>(mut self, callback: F) -> Self
    where
        F: FnMut(bool) + 'static,
    {
        self.on_changed = Some(Rc::new(RefCell::new(Box::new(callback))));
        self
    }

    /// Returns the current checked value.
    pub fn value(&self) -> bool {
        self.controller.value()
    }

    /// Toggles the checked value and emits the callback.
    pub fn toggle(&mut self) {
        let next = !self.controller.value();
        self.controller.set_value(next);
        if let Some(callback) = self.on_changed.as_ref() {
            let mut callback = callback.borrow_mut();
            callback(next);
        }
    }

    /// Dispatches a raw event at the supplied bounds.
    pub fn handle_event_at(&mut self, event: &Event, bounds: Rect) -> bool {
        if self.disabled {
            return false;
        }

        match event {
            Event::Pointer(PointerEvent {
                phase: PointerPhase::Down,
                position,
                ..
            }) => {
                let inside = point_in_rect(bounds, *position);
                self.focus = inside;
                if inside {
                    self.toggle();
                    return true;
                }
                false
            }
            Event::Key(key_event) if self.focus && key_event.state == ElementState::Pressed => {
                if matches!(key_event.key, Key::Named(NamedKey::Space | NamedKey::Enter)) {
                    self.toggle();
                    return true;
                }
                false
            }
            Event::Focus(FocusEvent { gained }) => {
                self.focus = *gained;
                true
            }
            _ => false,
        }
    }

    fn paint_with_focus(&self, bounds: Rect, focused: bool, display_list: &mut DisplayList) {
        let theme = Theme::current();
        let colors = theme.colors();
        let check_color = if self.value() {
            colors.primary
        } else {
            colors.surface
        };
        let border_color = if focused {
            colors.primary
        } else {
            colors.border
        };

        display_list.fill_rounded_rect(bounds, 4.0, colors.background);
        display_list.stroke_rounded_rect(
            bounds,
            4.0,
            border_color,
            if focused { 2.0 } else { 1.0 },
        );
        if self.value() {
            let inner = Rect::new(
                bounds.x + 4.0,
                bounds.y + 4.0,
                bounds.width - 8.0,
                bounds.height - 8.0,
            );
            display_list.fill_rounded_rect(inner, 2.0, check_color);
        }
        if !self.label.is_empty() {
            let text_bounds = Rect::new(
                bounds.x + 24.0,
                bounds.y + 2.0,
                bounds.width - 24.0,
                bounds.height,
            );
            display_list.draw_text(
                TextCommand::new(self.label.clone(), text_bounds)
                    .color(colors.text)
                    .font_size(14.0),
            );
        }
    }
}

impl Widget for Checkbox {
    fn create_state(&self) -> Box<dyn std::any::Any> {
        Box::new(CheckboxRuntimeState {
            focused: self.focus,
        })
    }

    fn sync_state(&mut self, state: &dyn std::any::Any) {
        if let Some(runtime) = state.downcast_ref::<CheckboxRuntimeState>() {
            self.focus = runtime.focused;
        }
    }

    fn capture_state(&mut self, state: &mut dyn std::any::Any) {
        let runtime = state
            .downcast_mut::<CheckboxRuntimeState>()
            .expect("Checkbox node state type mismatch during state capture");
        runtime.focused = self.focus;
    }

    fn handle_event_with_state(
        &mut self,
        event: &Event,
        bounds: Rect,
        state: &mut dyn std::any::Any,
    ) -> bool {
        let runtime = state
            .downcast_mut::<CheckboxRuntimeState>()
            .expect("Checkbox node state type mismatch during event dispatch");
        let handled = self.handle_event_at(event, bounds);
        runtime.focused = self.focus;
        handled
    }

    fn layout(&self, constraints: BoxConstraints) -> Size {
        let width = if self.label.is_empty() {
            18.0
        } else {
            18.0 + self.label.len() as f32 * 7.5
        };
        let height = 18.0;
        constraints.constrain(Size::new(width, height))
    }

    fn handle_event(&mut self, event: &Event, bounds: Rect) -> bool {
        self.handle_event_at(event, bounds)
    }

    fn hit_test(&self, point: Offset, bounds: Rect) -> bool {
        point_in_rect(bounds, point)
    }

    fn is_focusable(&self) -> bool {
        !self.disabled
    }

    fn is_focused(&self) -> bool {
        self.focus
    }

    fn set_focused(&mut self, focused: bool) -> bool {
        self.focus = focused && !self.disabled;
        true
    }

    fn paint(&self, bounds: Rect, display_list: &mut DisplayList) {
        self.paint_with_focus(bounds, self.focus, display_list);
    }

    fn paint_with_state(
        &self,
        bounds: Rect,
        state: &dyn std::any::Any,
        display_list: &mut DisplayList,
    ) {
        let Some(runtime) = state.downcast_ref::<CheckboxRuntimeState>() else {
            debug_assert!(false, "Checkbox node state type mismatch during paint");
            return self.paint(bounds, display_list);
        };
        self.paint_with_focus(bounds, runtime.focused, display_list);
    }
}

/// A toggle switch that exposes a boolean value.
#[derive(Clone)]
pub struct Switch {
    controller: BoolController,
    focus: bool,
    disabled: bool,
    on_changed: Option<ToggleChangedCallback>,
}

#[derive(Clone, Copy, Default)]
struct SwitchRuntimeState {
    focused: bool,
}

impl Switch {
    /// Creates a switch bound to a boolean controller.
    pub fn new(controller: BoolController) -> Self {
        Self {
            controller,
            focus: false,
            disabled: false,
            on_changed: None,
        }
    }

    /// Marks the switch as disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        if disabled {
            self.focus = false;
        }
        self
    }

    /// Sets the callback invoked when the switch changes.
    pub fn on_changed<F>(mut self, callback: F) -> Self
    where
        F: FnMut(bool) + 'static,
    {
        self.on_changed = Some(Rc::new(RefCell::new(Box::new(callback))));
        self
    }

    /// Returns the current switch state.
    pub fn value(&self) -> bool {
        self.controller.value()
    }

    /// Toggles the switch value.
    pub fn toggle(&mut self) {
        let next = !self.controller.value();
        self.controller.set_value(next);
        if let Some(callback) = self.on_changed.as_ref() {
            let mut callback = callback.borrow_mut();
            callback(next);
        }
    }

    /// Dispatches a raw event using the provided bounds.
    pub fn handle_event_at(&mut self, event: &Event, bounds: Rect) -> bool {
        if self.disabled {
            return false;
        }

        match event {
            Event::Pointer(PointerEvent {
                phase: PointerPhase::Down,
                position,
                ..
            }) => {
                let inside = point_in_rect(bounds, *position);
                self.focus = inside;
                if inside {
                    self.toggle();
                    return true;
                }
                false
            }
            Event::Key(key_event) if self.focus && key_event.state == ElementState::Pressed => {
                if matches!(key_event.key, Key::Named(NamedKey::Space | NamedKey::Enter)) {
                    self.toggle();
                    return true;
                }
                false
            }
            Event::Focus(FocusEvent { gained }) => {
                self.focus = *gained;
                true
            }
            _ => false,
        }
    }

    fn paint_with_focus(&self, bounds: Rect, focused: bool, display_list: &mut DisplayList) {
        let theme = Theme::current();
        let colors = theme.colors();
        let track_color = if self.value() {
            colors.primary
        } else {
            colors.border
        };
        let knob_color = colors.surface;
        let track_rect = Rect::new(bounds.x, bounds.y + 6.0, bounds.width, 12.0);
        let knob_size = 16.0;
        let knob_x = if self.value() {
            bounds.x + bounds.width - knob_size - 2.0
        } else {
            bounds.x + 2.0
        };

        display_list.fill_rounded_rect(track_rect, 6.0, track_color);
        display_list.fill_rounded_rect(
            Rect::new(knob_x, bounds.y + 4.0, knob_size, knob_size),
            8.0,
            knob_color,
        );
        if focused {
            display_list.stroke_rounded_rect(bounds, 8.0, colors.primary, 2.0);
        }
    }
}

impl Widget for Switch {
    fn create_state(&self) -> Box<dyn std::any::Any> {
        Box::new(SwitchRuntimeState {
            focused: self.focus,
        })
    }

    fn sync_state(&mut self, state: &dyn std::any::Any) {
        if let Some(runtime) = state.downcast_ref::<SwitchRuntimeState>() {
            self.focus = runtime.focused;
        }
    }

    fn capture_state(&mut self, state: &mut dyn std::any::Any) {
        let runtime = state
            .downcast_mut::<SwitchRuntimeState>()
            .expect("Switch node state type mismatch during state capture");
        runtime.focused = self.focus;
    }

    fn handle_event_with_state(
        &mut self,
        event: &Event,
        bounds: Rect,
        state: &mut dyn std::any::Any,
    ) -> bool {
        let runtime = state
            .downcast_mut::<SwitchRuntimeState>()
            .expect("Switch node state type mismatch during event dispatch");
        let handled = self.handle_event_at(event, bounds);
        runtime.focused = self.focus;
        handled
    }

    fn layout(&self, constraints: BoxConstraints) -> Size {
        constraints.constrain(Size::new(44.0, 24.0))
    }

    fn handle_event(&mut self, event: &Event, bounds: Rect) -> bool {
        self.handle_event_at(event, bounds)
    }

    fn hit_test(&self, point: Offset, bounds: Rect) -> bool {
        point_in_rect(bounds, point)
    }

    fn is_focusable(&self) -> bool {
        !self.disabled
    }

    fn is_focused(&self) -> bool {
        self.focus
    }

    fn set_focused(&mut self, focused: bool) -> bool {
        self.focus = focused && !self.disabled;
        true
    }

    fn paint(&self, bounds: Rect, display_list: &mut DisplayList) {
        self.paint_with_focus(bounds, self.focus, display_list);
    }

    fn paint_with_state(
        &self,
        bounds: Rect,
        state: &dyn std::any::Any,
        display_list: &mut DisplayList,
    ) {
        let Some(runtime) = state.downcast_ref::<SwitchRuntimeState>() else {
            debug_assert!(false, "Switch node state type mismatch during paint");
            return self.paint(bounds, display_list);
        };
        self.paint_with_focus(bounds, runtime.focused, display_list);
    }
}

/// A simple value container used by `Form` to track named fields.
#[derive(Clone)]
pub struct FormField {
    name: String,
    controller: TextController,
}

impl FormField {
    /// Creates a named field bound to a controller.
    pub fn new(name: impl Into<String>, controller: TextController) -> Self {
        Self {
            name: name.into(),
            controller,
        }
    }

    /// Returns the field name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the current value.
    pub fn value(&self) -> String {
        self.controller.value()
    }

    /// Validates the field value.
    pub fn validate(&self) -> Option<String> {
        self.controller.validate()
    }
}

/// A simple form model that stores named text fields and validates them together.
#[derive(Default, Clone)]
pub struct Form {
    fields: Vec<FormField>,
    on_submit: Option<FormSubmitCallback>,
}

impl Form {
    /// Creates an empty form.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a text field to the form.
    pub fn field(mut self, name: impl Into<String>, controller: TextController) -> Self {
        self.fields.push(FormField::new(name, controller));
        self
    }

    /// Registers a callback for successful submission.
    pub fn on_submit<F>(mut self, callback: F) -> Self
    where
        F: FnMut(HashMap<String, String>) + 'static,
    {
        self.on_submit = Some(Rc::new(RefCell::new(Box::new(callback))));
        self
    }

    /// Runs field validation and returns whether every field is valid.
    pub fn validate(&self) -> bool {
        self.fields.iter().all(|field| field.validate().is_none())
    }

    /// Returns all current field values as a map.
    pub fn values(&self) -> HashMap<String, String> {
        self.fields
            .iter()
            .map(|field| (field.name.clone(), field.value()))
            .collect()
    }

    /// Submits the form if valid.
    pub fn submit(&self) -> bool {
        if !self.validate() {
            return false;
        }
        if let Some(callback) = self.on_submit.as_ref() {
            let mut callback = callback.borrow_mut();
            callback(self.values());
        }
        true
    }
}

impl Widget for Form {
    fn layout(&self, constraints: BoxConstraints) -> Size {
        constraints.constrain(Size::default())
    }

    fn hit_test(&self, point: Offset, bounds: Rect) -> bool {
        point_in_rect(bounds, point)
    }
}

/// Creates a validator requiring the field to contain non-whitespace text.
pub fn required_validator() -> Validator {
    Rc::new(|value: &str| {
        if value.trim().is_empty() {
            Some("This field is required.".to_string())
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use crate::{
        core::{Rect, Widget},
        events::{
            ElementState, Event, FocusEvent, ImeEvent, KeyEvent, Modifiers, NamedKey, TextEvent,
        },
        render::{DisplayList, DrawCommand},
    };

    use super::{
        BoolController, Checkbox, Form, Switch, TextController, TextField, required_validator,
    };

    #[test]
    fn text_field_accepts_text_and_backspace_input() {
        let changed = Rc::new(RefCell::new(String::new()));
        let changed_handle = changed.clone();
        let mut field = TextField::new(TextController::new("Hi")).on_changed(move |value| {
            let _ = changed_handle.replace(value);
        });
        let bounds = Rect::new(0.0, 0.0, 200.0, 32.0);

        field.handle_event_at(&Event::Focus(FocusEvent::gained()), bounds);
        assert!(field.handle_event_at(&Event::Text(TextEvent::new("a")), bounds));
        assert_eq!(field.value(), "Hia");
        assert_eq!(changed.borrow().as_str(), "Hia");
        assert!(field.handle_event_at(
            &Event::Key(KeyEvent::named(NamedKey::Backspace, ElementState::Pressed)),
            bounds,
        ));
        assert_eq!(field.value(), "Hi");
        assert_eq!(changed.borrow().as_str(), "Hi");
    }

    #[test]
    fn text_field_inserts_space_from_text_event() {
        let mut field = TextField::new(TextController::new(""));
        let bounds = Rect::new(0.0, 0.0, 200.0, 32.0);

        field.handle_event_at(&Event::Focus(FocusEvent::gained()), bounds);
        assert!(field.handle_event_at(&Event::Text(TextEvent::new(" ")), bounds));
        assert_eq!(field.value(), " ");
    }

    #[test]
    fn text_field_accepts_ime_commit_when_focused() {
        let mut field = TextField::new(TextController::new(""));
        let bounds = Rect::new(0.0, 0.0, 200.0, 32.0);

        field.handle_event_at(&Event::Focus(FocusEvent::gained()), bounds);
        assert!(field.handle_event_at(&Event::Ime(ImeEvent::Commit("Ж".to_owned())), bounds,));
        assert_eq!(field.value(), "Ж");
    }

    #[test]
    fn text_field_submit_callback_runs_on_enter() {
        let submitted = Rc::new(RefCell::new(String::new()));
        let submitted_handle = submitted.clone();
        let mut field = TextField::new(TextController::new("Shine")).on_submit(move |value| {
            let _ = submitted_handle.replace(value);
        });

        field.handle_event_at(
            &Event::Focus(FocusEvent::gained()),
            Rect::new(0.0, 0.0, 200.0, 32.0),
        );
        assert!(field.handle_event_at(
            &Event::Key(KeyEvent::named(NamedKey::Enter, ElementState::Pressed)),
            Rect::new(0.0, 0.0, 200.0, 32.0),
        ));
        assert_eq!(submitted.borrow().as_str(), "Shine");
    }

    #[test]
    fn text_field_element_paint_reads_focus_from_node_state() {
        let field = TextField::new(TextController::new(""));
        let mut state = field.create_state();
        let runtime = state
            .downcast_mut::<super::TextFieldRuntimeState>()
            .expect("text field node state should have the text field runtime type");
        runtime.focused = true;

        let mut display_list = DisplayList::new();
        field.paint_with_state(
            Rect::new(0.0, 0.0, 220.0, 38.0),
            state.as_ref(),
            &mut display_list,
        );

        assert!(display_list.commands().iter().any(|command| matches!(
            command,
            DrawCommand::StrokeRoundedRect { width, .. } if *width == 2.0
        )));
    }

    #[test]
    fn text_field_focus_and_editing_survive_same_identity_rebuild() {
        let controller = TextController::new("");
        let build = || crate::widgets::Column::new().child(TextField::new(controller.clone()));
        let size = crate::core::Size::new(240.0, 38.0);
        let mut element = crate::core::Element::new(build());
        element.set_bounds(Rect::new(0.0, 0.0, size.width, size.height));
        element.layout_tree(crate::layout::BoxConstraints::tight(size));

        assert!(element.dispatch_event(&Event::Key(KeyEvent::named(
            NamedKey::Tab,
            ElementState::Pressed,
        ))));
        assert!(element.has_focus());
        assert!(element.rebuild(build()));
        assert!(element.has_focus());
        assert!(element.dispatch_event(&Event::Text(TextEvent::new("x"))));
        assert_eq!(controller.value(), "x");

        let mut display_list = DisplayList::new();
        element.paint_tree(&mut display_list);
        assert!(display_list.commands().iter().any(|command| matches!(
            command,
            DrawCommand::StrokeRoundedRect { width, .. } if *width == 2.0
        )));
    }

    #[test]
    fn text_field_ignores_repeated_and_modified_text_input() {
        let mut field = TextField::new(TextController::new("Hi"));
        let bounds = Rect::new(0.0, 0.0, 200.0, 32.0);

        field.handle_event_at(&Event::Focus(FocusEvent::gained()), bounds);
        assert!(
            !field.handle_event_at(
                &Event::Key(
                    KeyEvent::character("c", ElementState::Pressed)
                        .with_modifiers(Modifiers::new().with_ctrl(true)),
                ),
                bounds,
            )
        );
        assert_eq!(field.value(), "Hi");

        assert!(!field.handle_event_at(
            &Event::Key(KeyEvent::character("x", ElementState::Pressed).with_repeat(true),),
            bounds,
        ));
        assert_eq!(field.value(), "Hi");

        assert!(!field.handle_event_at(&Event::Text(TextEvent::new("\u{8}")), bounds));
        assert_eq!(field.value(), "Hi");
    }

    #[test]
    fn form_collects_values_and_validates_required_fields() {
        let empty = TextController::new(String::new()).validator(required_validator());
        let filled = TextController::new("Ada").validator(required_validator());
        let form = Form::new().field("name", empty).field("city", filled);

        assert!(!form.validate());
        assert_eq!(form.values().get("name"), Some(&String::new()));

        let valid = Form::new()
            .field(
                "name",
                TextController::new("Ada").validator(required_validator()),
            )
            .field(
                "city",
                TextController::new("London").validator(required_validator()),
            );
        assert!(valid.validate());
        assert_eq!(valid.values().get("city"), Some(&"London".to_string()));
    }

    #[test]
    fn checkbox_and_switch_toggle_on_pointer_down() {
        let mut checkbox = Checkbox::new(BoolController::new(false));
        let mut switch_widget = Switch::new(BoolController::new(true));
        let bounds = Rect::new(0.0, 0.0, 32.0, 32.0);
        let press = Event::Pointer(crate::events::PointerEvent::new(
            crate::events::PointerPhase::Down,
            crate::core::Offset::new(8.0, 8.0),
        ));

        assert!(checkbox.handle_event_at(&press, bounds));
        assert!(checkbox.value());

        assert!(switch_widget.handle_event_at(&press, bounds));
        assert!(!switch_widget.value());
    }

    #[test]
    fn checkbox_element_paint_reads_focus_from_node_state() {
        let checkbox = Checkbox::new(BoolController::new(false));
        let mut state = checkbox.create_state();
        let runtime = state
            .downcast_mut::<super::CheckboxRuntimeState>()
            .expect("checkbox node state should have the checkbox runtime type");
        runtime.focused = true;

        let mut display_list = DisplayList::new();
        checkbox.paint_with_state(
            Rect::new(0.0, 0.0, 18.0, 18.0),
            state.as_ref(),
            &mut display_list,
        );

        assert!(matches!(
            display_list.commands()[1],
            DrawCommand::StrokeRoundedRect { width, .. } if width == 2.0
        ));
    }

    #[test]
    fn checkbox_focus_survives_same_identity_rebuild() {
        let controller = BoolController::new(false);
        let build = || {
            crate::widgets::Column::new()
                .child(Checkbox::new(controller.clone()).label("Keep focus"))
        };
        let size = crate::core::Size::new(120.0, 18.0);
        let mut element = crate::core::Element::new(build());
        element.set_bounds(Rect::new(0.0, 0.0, size.width, size.height));
        element.layout_tree(crate::layout::BoxConstraints::tight(size));

        assert!(element.dispatch_event(&Event::Key(KeyEvent::named(
            NamedKey::Tab,
            ElementState::Pressed,
        ))));
        assert!(element.has_focus());
        assert!(element.rebuild(build()));
        assert!(element.has_focus());

        let mut display_list = DisplayList::new();
        element.paint_tree(&mut display_list);
        assert!(display_list.commands().iter().any(|command| matches!(
            command,
            DrawCommand::StrokeRoundedRect { width, .. } if *width == 2.0
        )));
    }

    #[test]
    fn switch_element_paint_reads_focus_from_node_state() {
        let switch = Switch::new(BoolController::new(false));
        let mut state = switch.create_state();
        let runtime = state
            .downcast_mut::<super::SwitchRuntimeState>()
            .expect("switch node state should have the switch runtime type");
        runtime.focused = true;

        let mut display_list = DisplayList::new();
        switch.paint_with_state(
            Rect::new(0.0, 0.0, 44.0, 24.0),
            state.as_ref(),
            &mut display_list,
        );

        assert!(display_list.commands().iter().any(|command| matches!(
            command,
            DrawCommand::StrokeRoundedRect { width, .. } if *width == 2.0
        )));
    }
}
