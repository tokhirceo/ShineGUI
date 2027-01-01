//! Application setup and lifecycle.

use crate::{
    core::{Element, Size, Widget},
    events::Event,
    runtime::UiRuntime,
    window::WindowConfig,
};

/// A platform-independent application configuration.
#[derive(Default)]
pub struct App {
    window: WindowConfig,
    runtime: Option<UiRuntime>,
}

impl PartialEq for App {
    fn eq(&self, other: &Self) -> bool {
        self.window == other.window && self.runtime.is_some() == other.runtime.is_some()
    }
}

impl App {
    /// Creates an application with the default window configuration.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the window title.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.window = self.window.with_title(title);
        self
    }

    /// Sets the initial window size in logical pixels.
    pub fn window_size(mut self, size: Size) -> Self {
        self.window = self.window.with_window_size(size);
        self
    }

    /// Sets the initial window position in logical pixels.
    pub fn window_position(mut self, position: crate::core::Offset) -> Self {
        self.window = self.window.with_window_position(position);
        self
    }

    /// Sets the minimum window size in logical pixels.
    pub fn min_window_size(mut self, size: Size) -> Self {
        self.window = self.window.with_min_window_size(size);
        self
    }

    /// Sets the maximum window size in logical pixels.
    pub fn max_window_size(mut self, size: Size) -> Self {
        self.window = self.window.with_max_window_size(size);
        self
    }

    /// Sets what happens when the user asks to close the window.
    pub fn close_behavior(mut self, behavior: crate::window::CloseBehavior) -> Self {
        self.window = self.window.with_close_behavior(behavior);
        self
    }

    /// Sets whether the window can be resized.
    pub fn resizable(mut self, resizable: bool) -> Self {
        self.window = self.window.with_resizable(resizable);
        self
    }

    /// Sets the app's root widget, which receives dispatched input and focus events.
    pub fn root(mut self, widget: impl Widget + 'static) -> Self {
        self.runtime = Some(UiRuntime::new(Element::new(widget)));
        self
    }

    /// Replaces the app's root widget.
    pub fn set_root(&mut self, widget: impl Widget + 'static) {
        self.runtime = Some(UiRuntime::new(Element::new(widget)));
    }

    /// Returns a thread-safe handle for waking the UI thread, once a root widget is set.
    pub fn ui_handle(&self) -> Option<crate::runtime::UiHandle> {
        self.runtime.as_ref().map(UiRuntime::handle)
    }

    /// Creates a typed channel to the UI thread, once a root widget is set.
    ///
    /// `on_message` runs on the UI thread; the returned `Sender` can be moved to any thread.
    pub fn channel<T: Send + 'static>(
        &self,
        on_message: impl FnMut(T) + 'static,
    ) -> Result<crate::runtime::Sender<T>, crate::Error> {
        self.runtime
            .as_ref()
            .map(|runtime| runtime.channel(on_message))
            .ok_or_else(|| {
                crate::Error::Runtime("set a root widget before creating channels".into())
            })
    }

    /// Dispatches an event through the current root widget tree, if one exists.
    pub fn dispatch_event(&mut self, event: &Event) -> bool {
        self.runtime.as_mut().is_some_and(|runtime| {
            runtime.handle_event(event) == crate::events::EventResult::Handled
        })
    }

    /// Moves focus to the next focusable widget in the root tree.
    pub fn focus_next(&mut self) -> bool {
        self.runtime.as_mut().is_some_and(UiRuntime::focus_next)
    }

    /// Moves focus to the previous focusable widget in the root tree.
    pub fn focus_previous(&mut self) -> bool {
        self.runtime.as_mut().is_some_and(UiRuntime::focus_previous)
    }

    /// Returns whether the root tree currently has any focused widget.
    pub fn has_focus(&self) -> bool {
        self.runtime.as_ref().is_some_and(UiRuntime::has_focus)
    }

    /// Borrows this application's window configuration.
    pub fn window_config(&self) -> &WindowConfig {
        &self.window
    }

    /// Consumes the application and returns its window configuration.
    pub fn into_window_config(self) -> WindowConfig {
        self.window
    }

    /// Opens a desktop window and runs its event loop.
    ///
    /// Returns an error if the window or its software rendering surface cannot be created,
    /// or if the event loop fails.
    pub fn run(self) -> Result<(), crate::Error> {
        crate::platform::run(self.window, self.runtime).map_err(Into::into)
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use super::App;
    use crate::{
        core::{Offset, Size},
        events::{
            ElementState, Event, KeyEvent, Modifiers, NamedKey, PointerButton, PointerEvent,
            PointerPhase, TextEvent, WindowEvent,
        },
        widgets::{Button, Column, TextController, TextField},
        window::WindowConfig,
    };

    #[test]
    fn new_uses_the_default_window_configuration() {
        assert_eq!(App::new().window_config(), &WindowConfig::default());
    }

    #[test]
    fn prelude_exports_application_types() {
        let app = crate::prelude::App::new();
        let config = crate::prelude::WindowConfig::new();

        assert_eq!(app.window_config(), &config);
    }

    #[test]
    fn builder_configures_window_and_can_return_its_configuration() {
        let config = App::new()
            .title("Example")
            .window_size(Size::new(1024.0, 768.0))
            .min_window_size(Size::new(320.0, 240.0))
            .max_window_size(Size::new(1920.0, 1080.0))
            .resizable(false)
            .into_window_config();

        assert_eq!(config.title(), "Example");
        assert_eq!(config.window_size(), Size::new(1024.0, 768.0));
        assert_eq!(config.min_window_size(), Some(Size::new(320.0, 240.0)));
        assert_eq!(config.max_window_size(), Some(Size::new(1920.0, 1080.0)));
        assert!(!config.resizable());
    }

    #[test]
    fn app_dispatches_events_through_its_root_widget_tree() {
        let mut app = App::new().root(crate::widgets::Button::new("Focus me"));

        assert!(
            app.dispatch_event(&crate::events::Event::Key(KeyEvent::named(
                NamedKey::Tab,
                ElementState::Pressed,
            )))
        );
        assert!(app.has_focus());
        assert!(
            app.dispatch_event(&crate::events::Event::Key(
                KeyEvent::named(NamedKey::Tab, ElementState::Pressed)
                    .with_modifiers(Modifiers::new().with_shift(true)),
            ))
        );
        assert!(app.has_focus());
    }

    #[test]
    fn app_exposes_focus_traversal_helpers() {
        let mut app = App::new().root(crate::widgets::Button::new("Focus me"));

        assert!(app.focus_next());
        assert!(app.has_focus());
        assert!(app.focus_previous());
        assert!(app.has_focus());
    }

    #[test]
    fn app_routes_keyboard_activation_to_a_focused_nested_button() {
        let click_count = Rc::new(Cell::new(0));
        let click_count_handle = click_count.clone();
        let mut app =
            App::new().root(Column::new().child(Button::new("Submit").on_click(move || {
                click_count_handle.set(click_count_handle.get() + 1);
            })));

        app.dispatch_event(&Event::Window(WindowEvent::Focused(true)));
        assert!(!app.has_focus());
        assert!(app.dispatch_event(&Event::Key(KeyEvent::named(
            NamedKey::Tab,
            ElementState::Pressed,
        ))));
        assert!(app.dispatch_event(&Event::Key(KeyEvent::named(
            NamedKey::Enter,
            ElementState::Pressed,
        ))));
        assert_eq!(click_count.get(), 0);
        assert!(app.dispatch_event(&Event::Key(KeyEvent::named(
            NamedKey::Enter,
            ElementState::Released,
        ))));
        assert_eq!(click_count.get(), 1);
    }

    #[test]
    fn pointer_focus_routes_text_events_to_a_text_field() {
        let controller = TextController::new("");
        let mut app = App::new().root(Column::new().child(TextField::new(controller.clone())));
        let size = Size::new(240.0, 40.0);
        let runtime = app.runtime.as_mut().expect("runtime was just configured");
        runtime.set_viewport(size);
        runtime.frame().expect("headless frame should succeed");

        let pointer_down = Event::Pointer(
            PointerEvent::new(PointerPhase::Down, Offset::new(12.0, 12.0))
                .with_button(PointerButton::Left),
        );
        assert!(app.dispatch_event(&pointer_down));
        assert!(app.has_focus());
        assert!(app.dispatch_event(&Event::Text(TextEvent::new("x"))));
        assert_eq!(controller.value(), "x");
    }
}
