//! Stable identity for widgets across rebuilds.

use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_KEY_ID: AtomicU64 = AtomicU64::new(1);

/// A key used to identify a widget within its parent's child list.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct Key(String);

impl Key {
    /// Creates a key from a string-like value.
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// Creates a key from a numeric value.
    pub fn from_u64(value: u64) -> Self {
        Self(format!("key-{value}"))
    }

    /// Creates a fresh unique key for one-off runtime identity.
    pub fn unique() -> Self {
        Self::from_u64(NEXT_KEY_ID.fetch_add(1, Ordering::Relaxed))
    }

    /// Returns the key's string value.
    pub fn value(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::Key;

    #[test]
    fn keys_compare_by_value() {
        assert_eq!(Key::new("item"), Key::new("item"));
        assert_ne!(Key::new("first"), Key::new("second"));
    }

    #[test]
    fn unique_keys_are_distinct() {
        assert_ne!(Key::unique(), Key::unique());
    }
}
