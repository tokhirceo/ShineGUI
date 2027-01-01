//! Built-in UI widgets.

pub mod basic;
pub mod button;
pub mod dialog;
pub mod flex;
pub mod icon;
pub mod input;
pub mod provide;
pub mod scaffold;
pub mod scroll;
pub mod stack;

pub use crate::text::Text;
pub use basic::{Align, Card, Center, Container, Padding, SizedBox};
pub use button::{Button, IconButton, TextButton};
pub use dialog::DialogFrame;
pub use flex::{Column, Expanded, Row, Spacer};
pub use icon::Icon;
pub use input::{
    BoolController, Checkbox, Form, Switch, TextController, TextField, Validator,
    required_validator,
};
pub use provide::{Provide, ThemeScope};
pub use scaffold::{AppBar, Scaffold, Sidebar};
pub use scroll::{ScrollController, Scrollable};
pub use stack::Stack;
