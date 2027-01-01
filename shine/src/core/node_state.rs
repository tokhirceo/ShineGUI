//! Per-element runtime state as a typed, erased container.

use std::any::Any;

/// A boxed state object owned by a single element instance.
pub struct NodeState {
    value: Box<dyn Any>,
}

impl Default for NodeState {
    fn default() -> Self {
        Self::new(())
    }
}

impl NodeState {
    /// Creates a new state container from a concrete state value.
    pub fn new<T>(value: T) -> Self
    where
        T: Any + 'static,
    {
        Self {
            value: Box::new(value),
        }
    }

    /// Creates a state container from an already boxed value.
    pub fn from_boxed(value: Box<dyn Any>) -> Self {
        Self { value }
    }

    /// Returns the boxed value as a `&mut dyn Any` for event dispatch.
    pub fn as_any_mut(&mut self) -> &mut dyn Any {
        self.value.as_mut()
    }

    /// Returns the boxed value as a `&dyn Any` for inspection.
    pub fn as_any(&self) -> &dyn Any {
        self.value.as_ref()
    }

    /// Returns a mutable reference to the stored state after downcasting.
    ///
    /// # Panics
    ///
    /// Panics if the stored value is not `T`.
    pub fn get_mut<T>(&mut self) -> &mut T
    where
        T: Any + 'static,
    {
        self.value
            .downcast_mut::<T>()
            .expect("NodeState type mismatch during downcast")
    }

    /// Returns an immutable reference to the stored state after downcasting.
    ///
    /// # Panics
    ///
    /// Panics if the stored value is not `T`.
    pub fn get_ref<T>(&self) -> &T
    where
        T: Any + 'static,
    {
        self.value
            .downcast_ref::<T>()
            .expect("NodeState type mismatch during downcast")
    }
}

#[cfg(test)]
mod tests {
    use super::NodeState;

    #[test]
    fn node_state_round_trips_typed_value() {
        let mut state = NodeState::new(7usize);
        assert_eq!(*state.get_ref::<usize>(), 7);
        *state.get_mut::<usize>() = 9;
        assert_eq!(*state.get_ref::<usize>(), 9);
    }
}
