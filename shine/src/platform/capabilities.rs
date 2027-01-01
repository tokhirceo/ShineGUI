//! Platform capability model: what a backend can do, and what happens when it cannot.
//!
//! Platforms differ in real ways (windows, touch, native dialogs, suspend/resume). SHINE
//! does not hide those differences behind fake abstractions: optional features are
//! advertised through [`PlatformCapabilities`] and fail with [`PlatformError::Unsupported`],
//! never with a silent no-op.

use std::{error::Error as StdError, fmt, path::PathBuf};

use crate::{core::Size, style::EdgeInsets};

/// An optional platform feature.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Capability {
    /// More than one top-level native window.
    MultiWindow,
    /// Native message boxes and modal dialogs.
    NativeDialogs,
    /// System clipboard access.
    Clipboard,
    /// Native open/save file pickers.
    FilePicker,
    /// System notifications.
    Notifications,
    /// Touch input.
    Touch,
    /// Input method (IME) or soft keyboard text input.
    Ime,
    /// Light/dark system theme information.
    SystemTheme,
    /// Native window decorations (title bar, borders).
    WindowDecorations,
    /// The OS can suspend the app and destroy its render surface.
    SuspendResume,
    /// Platform accessibility tree integration.
    Accessibility,
}

impl fmt::Display for Capability {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::MultiWindow => "multiple windows",
            Self::NativeDialogs => "native dialogs",
            Self::Clipboard => "clipboard",
            Self::FilePicker => "file picker",
            Self::Notifications => "notifications",
            Self::Touch => "touch input",
            Self::Ime => "input method",
            Self::SystemTheme => "system theme",
            Self::WindowDecorations => "window decorations",
            Self::SuspendResume => "suspend/resume",
            Self::Accessibility => "accessibility",
        };
        formatter.write_str(name)
    }
}

/// The set of optional features a platform backend provides.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PlatformCapabilities {
    /// See [`Capability::MultiWindow`].
    pub multi_window: bool,
    /// See [`Capability::NativeDialogs`].
    pub native_dialogs: bool,
    /// See [`Capability::Clipboard`].
    pub clipboard: bool,
    /// See [`Capability::FilePicker`].
    pub file_picker: bool,
    /// See [`Capability::Notifications`].
    pub notifications: bool,
    /// See [`Capability::Touch`].
    pub touch: bool,
    /// See [`Capability::Ime`].
    pub ime: bool,
    /// See [`Capability::SystemTheme`].
    pub system_theme: bool,
    /// See [`Capability::WindowDecorations`].
    pub window_decorations: bool,
    /// See [`Capability::SuspendResume`].
    pub suspend_resume: bool,
    /// See [`Capability::Accessibility`].
    pub accessibility: bool,
}

impl PlatformCapabilities {
    /// A backend that provides no optional feature (headless baseline).
    pub const fn none() -> Self {
        Self {
            multi_window: false,
            native_dialogs: false,
            clipboard: false,
            file_picker: false,
            notifications: false,
            touch: false,
            ime: false,
            system_theme: false,
            window_decorations: false,
            suspend_resume: false,
            accessibility: false,
        }
    }

    /// What the v0.0.2 desktop backend actually implements.
    ///
    /// `multi_window` stays `false` until native secondary views exist (V3-001), even
    /// though the OS supports them.
    pub const fn desktop() -> Self {
        let mut capabilities = Self::none();
        capabilities.touch = true;
        capabilities.ime = true;
        capabilities.window_decorations = true;
        capabilities.suspend_resume = true;
        capabilities
    }

    /// Returns whether `capability` is available.
    pub const fn supports(&self, capability: Capability) -> bool {
        match capability {
            Capability::MultiWindow => self.multi_window,
            Capability::NativeDialogs => self.native_dialogs,
            Capability::Clipboard => self.clipboard,
            Capability::FilePicker => self.file_picker,
            Capability::Notifications => self.notifications,
            Capability::Touch => self.touch,
            Capability::Ime => self.ime,
            Capability::SystemTheme => self.system_theme,
            Capability::WindowDecorations => self.window_decorations,
            Capability::SuspendResume => self.suspend_resume,
            Capability::Accessibility => self.accessibility,
        }
    }

    /// Returns a copy with `capability` set to `available` (useful for tests and hosts).
    pub const fn with(mut self, capability: Capability, available: bool) -> Self {
        match capability {
            Capability::MultiWindow => self.multi_window = available,
            Capability::NativeDialogs => self.native_dialogs = available,
            Capability::Clipboard => self.clipboard = available,
            Capability::FilePicker => self.file_picker = available,
            Capability::Notifications => self.notifications = available,
            Capability::Touch => self.touch = available,
            Capability::Ime => self.ime = available,
            Capability::SystemTheme => self.system_theme = available,
            Capability::WindowDecorations => self.window_decorations = available,
            Capability::SuspendResume => self.suspend_resume = available,
            Capability::Accessibility => self.accessibility = available,
        }
        self
    }

    /// Returns `Ok(())` when `capability` is available, otherwise [`PlatformError::Unsupported`].
    pub fn require(&self, capability: Capability) -> Result<(), PlatformError> {
        if self.supports(capability) {
            Ok(())
        } else {
            Err(PlatformError::Unsupported(capability))
        }
    }
}

/// An error from an optional platform service.
#[non_exhaustive]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PlatformError {
    /// The platform does not provide this capability.
    Unsupported(Capability),
    /// The capability exists but the operation failed.
    Failed(String),
}

impl fmt::Display for PlatformError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(capability) => {
                write!(formatter, "{capability} is not supported on this platform")
            }
            Self::Failed(message) => formatter.write_str(message),
        }
    }
}

impl StdError for PlatformError {}

/// Geometry of the surface an app view is drawn on.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewMetrics {
    /// Logical size of the drawable area.
    pub size: Size,
    /// Physical pixels per logical pixel.
    pub scale_factor: f32,
    /// Areas covered by system UI (notch, home indicator, soft keyboard). Zero on desktop.
    pub insets: EdgeInsets,
}

impl ViewMetrics {
    /// Metrics for a surface without system insets.
    pub fn new(size: Size, scale_factor: f32) -> Self {
        Self {
            size,
            scale_factor,
            insets: EdgeInsets::default(),
        }
    }

    /// Returns the size left after removing the system insets.
    pub fn safe_size(&self) -> Size {
        Size::new(
            (self.size.width - self.insets.left - self.insets.right).max(0.0),
            (self.size.height - self.insets.top - self.insets.bottom).max(0.0),
        )
    }
}

/// System clipboard access. Backends that lack it return `None` from [`Services::clipboard`].
pub trait Clipboard {
    /// Returns the clipboard's text, if any.
    fn text(&self) -> Result<Option<String>, PlatformError>;
    /// Replaces the clipboard's text.
    fn set_text(&self, text: &str) -> Result<(), PlatformError>;
}

/// Native file pickers.
pub trait FileDialog {
    /// Asks the user to choose one file; `Ok(None)` means the dialog was cancelled.
    fn pick_file(&self) -> Result<Option<PathBuf>, PlatformError>;
}

/// System notifications.
pub trait Notifications {
    /// Shows a notification.
    fn notify(&self, title: &str, body: &str) -> Result<(), PlatformError>;
}

/// Optional platform services. Every method defaults to "not available".
pub trait Services {
    /// Returns the clipboard service, if the platform has one.
    fn clipboard(&self) -> Option<&dyn Clipboard> {
        None
    }

    /// Returns the native file dialog service, if the platform has one.
    fn file_dialog(&self) -> Option<&dyn FileDialog> {
        None
    }

    /// Returns the notification service, if the platform has one.
    fn notifications(&self) -> Option<&dyn Notifications> {
        None
    }
}

/// Resolves an optional service or reports it as unsupported.
pub fn require_service<S: ?Sized>(
    service: Option<&S>,
    capability: Capability,
) -> Result<&S, PlatformError> {
    service.ok_or(PlatformError::Unsupported(capability))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Headless;
    impl Services for Headless {}

    #[test]
    fn baseline_has_nothing_and_desktop_declares_only_what_is_implemented() {
        assert!(!PlatformCapabilities::none().supports(Capability::Ime));
        let desktop = PlatformCapabilities::desktop();
        assert!(desktop.supports(Capability::Ime) && desktop.supports(Capability::Touch));
        assert!(!desktop.supports(Capability::MultiWindow));
        assert!(!desktop.supports(Capability::Clipboard));
    }

    #[test]
    fn missing_capability_is_an_explicit_error_not_a_silent_noop() {
        let capabilities = PlatformCapabilities::none();
        assert_eq!(
            capabilities.require(Capability::FilePicker),
            Err(PlatformError::Unsupported(Capability::FilePicker))
        );
        let with_picker = capabilities.with(Capability::FilePicker, true);
        assert!(with_picker.require(Capability::FilePicker).is_ok());
    }

    #[test]
    fn default_services_are_unavailable() {
        let services = Headless;
        let error = match require_service(services.clipboard(), Capability::Clipboard) {
            Ok(_) => panic!("clipboard should be unavailable"),
            Err(error) => error,
        };
        assert_eq!(
            error.to_string(),
            "clipboard is not supported on this platform"
        );
        assert!(services.file_dialog().is_none() && services.notifications().is_none());
    }

    #[test]
    fn safe_size_subtracts_insets_and_never_goes_negative() {
        let mut metrics = ViewMetrics::new(Size::new(400.0, 800.0), 2.0);
        metrics.insets = EdgeInsets::only(40.0, 10.0, 30.0, 10.0);
        assert_eq!(metrics.safe_size(), Size::new(380.0, 730.0));
        metrics.insets = EdgeInsets::all(1000.0);
        assert_eq!(metrics.safe_size(), Size::new(0.0, 0.0));
    }
}
