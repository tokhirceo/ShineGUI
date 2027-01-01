//! Platform host implementations and the platform capability model.

mod capabilities;
mod desktop;

use std::error::Error;

use crate::{runtime::UiRuntime, window::WindowConfig};

pub use capabilities::{
    Capability, Clipboard, FileDialog, Notifications, PlatformCapabilities, PlatformError,
    Services, ViewMetrics, require_service,
};

/// The minimal contract every platform backend fulfils (ADR-0015).
///
/// Everything optional lives behind [`PlatformCapabilities`] and [`Services`]; code that
/// needs an optional feature checks [`Platform::capabilities`] first.
pub trait Platform {
    /// Returns the optional features this backend implements.
    fn capabilities(&self) -> PlatformCapabilities;

    /// Asks the backend to draw another frame soon. Must be cheap and idempotent.
    fn request_redraw(&self);

    /// Enables or disables text input method composition (a soft keyboard on mobile).
    /// The default does nothing; backends without IME support keep it.
    fn set_ime_allowed(&self, _allowed: bool) {}
}

pub(crate) fn run(config: WindowConfig, runtime: Option<UiRuntime>) -> Result<(), Box<dyn Error>> {
    desktop::run(config, runtime)
}
