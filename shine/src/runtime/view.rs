//! View identity. v0.0.2 has exactly one view; the id exists so APIs are multi-view ready
//! (ADR-0016) and native secondary views can be added without breaking them.

/// Identifies a view (a window or screen the UI is drawn on).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ViewId(u32);

impl ViewId {
    /// The application's primary view.
    pub const PRIMARY: ViewId = ViewId(0);
}
