//! Platform-independent core types.

pub mod build_context;
pub mod color;
pub mod element;
pub mod element_id;
pub mod geometry;
pub mod key;
pub mod node_state;
pub mod overlay;
pub mod scope;
pub mod state;
pub mod widget;

pub use crate::state::{
    Notifier, Revision, Source, Subscriber, Subscription, SubscriptionId, batch,
};
pub use build_context::BuildContext;
pub use color::Color;
pub use element::Element;
pub use element_id::ElementId;
pub use geometry::{Offset, Rect, Size};
pub use key::Key;
pub use node_state::NodeState;
pub use overlay::{
    DialogHandle, EntryId, Modality, OverlayAlignment, OverlayController, OverlayHandle,
    OverlaySpec, Presentation,
};
pub use scope::Scope;
pub use state::{State, StateSignal};
pub use widget::{Child, ChildBuilder, Widget};
