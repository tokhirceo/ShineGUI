//! Platform-independent window configuration.

use crate::core::Size;

/// What happens when the user asks to close the window.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum CloseBehavior {
    /// Close the window and exit the application.
    #[default]
    ExitApp,
    /// Close only this view. With the single view of v0.0.2 this also exits the application.
    CloseView,
    /// Forward `WindowEvent::CloseRequested` to the UI; exit only if the UI ignores it or
    /// calls `UiRuntime::request_exit` / `UiHandle::request_exit`.
    Custom,
}

/// Platform-independent settings used to create a window.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowConfig {
    title: String,
    window_size: Size,
    window_position: Option<crate::core::Offset>,
    min_window_size: Option<Size>,
    max_window_size: Option<Size>,
    resizable: bool,
    close_behavior: CloseBehavior,
}

impl WindowConfig {
    /// Creates a window configuration with default values.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the window title.
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Sets the initial window size in logical pixels.
    pub fn with_window_size(mut self, size: Size) -> Self {
        self.window_size = size;
        self
    }

    /// Sets the initial window position in logical pixels relative to the desktop origin.
    pub fn with_window_position(mut self, position: crate::core::Offset) -> Self {
        self.window_position = Some(position);
        self
    }

    /// Sets the minimum window size in logical pixels.
    pub fn with_min_window_size(mut self, size: Size) -> Self {
        self.min_window_size = Some(size);
        self
    }

    /// Sets the maximum window size in logical pixels.
    pub fn with_max_window_size(mut self, size: Size) -> Self {
        self.max_window_size = Some(size);
        self
    }

    /// Sets whether the window can be resized.
    pub fn with_resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    /// Returns the window title.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Returns the initial window size in logical pixels.
    pub fn window_size(&self) -> Size {
        self.window_size
    }

    /// Returns the initial window position in logical pixels, if set.
    pub fn window_position(&self) -> Option<crate::core::Offset> {
        self.window_position
    }

    /// Returns the optional minimum window size in logical pixels.
    pub fn min_window_size(&self) -> Option<Size> {
        self.min_window_size
    }

    /// Returns the optional maximum window size in logical pixels.
    pub fn max_window_size(&self) -> Option<Size> {
        self.max_window_size
    }

    /// Sets what happens when the user asks to close the window.
    pub fn with_close_behavior(mut self, behavior: CloseBehavior) -> Self {
        self.close_behavior = behavior;
        self
    }

    /// Returns the close behavior.
    pub fn close_behavior(&self) -> CloseBehavior {
        self.close_behavior
    }

    /// Returns whether the window can be resized.
    pub fn resizable(&self) -> bool {
        self.resizable
    }
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            title: String::from("Shine"),
            window_size: Size::new(800.0, 600.0),
            window_position: None,
            min_window_size: None,
            max_window_size: None,
            resizable: true,
            close_behavior: CloseBehavior::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::WindowConfig;
    use crate::core::Size;

    #[test]
    fn default_has_expected_window_settings() {
        let config = WindowConfig::default();

        assert_eq!(config.title(), "Shine");
        assert_eq!(config.window_size(), Size::new(800.0, 600.0));
        assert_eq!(config.window_position(), None);
        assert_eq!(config.min_window_size(), None);
        assert_eq!(config.max_window_size(), None);
        assert!(config.resizable());
    }

    #[test]
    fn builder_sets_window_settings() {
        let config = WindowConfig::new()
            .with_title("Custom")
            .with_window_size(Size::new(640.0, 480.0))
            .with_min_window_size(Size::new(300.0, 200.0))
            .with_max_window_size(Size::new(1280.0, 960.0))
            .with_resizable(false);

        assert_eq!(config.title(), "Custom");
        assert_eq!(config.window_size(), Size::new(640.0, 480.0));
        assert_eq!(config.min_window_size(), Some(Size::new(300.0, 200.0)));
        assert_eq!(config.max_window_size(), Some(Size::new(1280.0, 960.0)));
        assert!(!config.resizable());
    }

    #[test]
    fn builder_sets_window_position() {
        let config =
            WindowConfig::new().with_window_position(crate::core::Offset::new(180.0, 90.0));

        assert_eq!(
            config.window_position(),
            Some(crate::core::Offset::new(180.0, 90.0))
        );
    }

    #[test]
    fn close_behavior_defaults_to_exit_and_is_configurable() {
        assert_eq!(
            WindowConfig::new().close_behavior(),
            super::CloseBehavior::ExitApp
        );
        let config = WindowConfig::new().with_close_behavior(super::CloseBehavior::Custom);
        assert_eq!(config.close_behavior(), super::CloseBehavior::Custom);
    }
}
