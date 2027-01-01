//! Stable runtime identity for an element instance.

use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ELEMENT_ID: AtomicU64 = AtomicU64::new(1);

/// A stable runtime identity for a single element instance.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ElementId {
    index: u32,
    generation: u32,
}

impl ElementId {
    /// Creates a new element id from the underlying slot and generation.
    pub const fn new(index: u32, generation: u32) -> Self {
        Self { index, generation }
    }

    /// Returns the index portion of the element id.
    pub const fn index(self) -> u32 {
        self.index
    }

    /// Returns the generation portion of the element id.
    pub const fn generation(self) -> u32 {
        self.generation
    }

    /// Creates a stable runtime id from an integer value.
    pub fn from_u64(value: u64) -> Self {
        let index = (value & 0xffff_ffff) as u32;
        let generation = ((value >> 32) & 0xffff_ffff) as u32;
        Self::new(index, generation)
    }

    /// Produces a unique element id for a newly created element.
    pub fn unique() -> Self {
        let value = NEXT_ELEMENT_ID.fetch_add(1, Ordering::Relaxed);
        Self::from_u64(value)
    }
}

impl Default for ElementId {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::ElementId;

    #[test]
    fn element_ids_round_trip_through_u64() {
        let id = ElementId::new(42, 7);
        assert_eq!(
            ElementId::from_u64(id.index() as u64 | ((id.generation() as u64) << 32)),
            id
        );
    }
}
