//! Commonly used Shine types.

pub use crate::app::App;
pub use crate::assets::{AssetCache, AssetError, AssetSource, FontAsset};
pub use crate::core::{
    BuildContext, DialogHandle, OverlayAlignment, OverlayController, OverlaySpec, Scope,
};
pub use crate::core::{
    Child, ChildBuilder, Color, Element, Key, Offset, Rect, Size, State, StateSignal, Widget,
};
pub use crate::error::Error;
pub use crate::events::{
    ElementState, Event, EventCtx, EventResult, FocusEvent, HitTest, ImeEvent, InteractionState,
    Key as LogicalKey, KeyCode, KeyEvent, Lifecycle, Modifiers, NamedKey, PointerButton,
    PointerEvent, PointerId, PointerKind, PointerPhase, TextEvent, WindowEvent, point_in_rect,
};
pub use crate::layout::BoxConstraints;
pub use crate::platform::{Capability, PlatformCapabilities, PlatformError, ViewMetrics};
pub use crate::render::{
    DisplayList, DrawCommand, RenderError, RenderTarget, Renderer, SoftwareRenderer,
};
pub use crate::runtime::{
    FocusScope, FocusTree, FrameOutput, FrameRequester, PointerLayer, PointerRouter, Scheduler,
    UiRuntime,
};
pub use crate::state::{
    Notifier, Revision, Source, Subscriber, Subscription, SubscriptionId, batch,
};
pub use crate::style::{Border, BoxStyle, EdgeInsets, Styled, TextStyle, TextStyled};
pub use crate::text::{Text, TextAlign, TextCommand, TextWeight, TextWrap};
pub use crate::theme::{Theme, ThemeColors, ThemeTypography};
pub use crate::widgets::{
    Align, AppBar, BoolController, Button, Card, Center, Checkbox, Column, Container, Expanded,
    Form, Icon, IconButton, Padding, Row, Scaffold, Sidebar, SizedBox, Spacer, Stack, Switch,
    TextButton, TextController, TextField, Validator, required_validator,
};
pub use crate::widgets::{DialogFrame, Provide, ScrollController, Scrollable, ThemeScope};
pub use crate::window::{CloseBehavior, WindowConfig};

#[cfg(test)]
mod tests {
    use super::{
        Align, AppBar, AssetCache, AssetError, AssetSource, BoolController, BoxConstraints, Card,
        Center, Checkbox, ChildBuilder, Column, Container, DisplayList, DrawCommand, EdgeInsets,
        Element, ElementState, Expanded, FontAsset, Form, FrameOutput, FrameRequester, Icon,
        ImeEvent, Key, KeyCode, KeyEvent, Lifecycle, LogicalKey, NamedKey, Padding, PointerEvent,
        PointerId, PointerKind, RenderError, RenderTarget, Renderer, Row, Scaffold, Scheduler,
        Sidebar, Size, SizedBox, SoftwareRenderer, Spacer, Stack, State, Styled, Switch, Text,
        TextAlign, TextCommand, TextController, TextEvent, TextField, TextStyled, TextWeight,
        TextWrap, Theme, ThemeColors, ThemeTypography, UiRuntime, Validator, Widget,
        required_validator,
    };

    struct Leaf;

    impl Widget for Leaf {}

    #[test]
    fn exports_widget_tree_types() {
        let element = Element::new(Leaf);
        let key = Key::new("root");
        let state = State::new(1);
        let insets = EdgeInsets::all(3.0);
        let constraints = BoxConstraints::unbounded();
        let _widgets = (
            Align::new(),
            Card::new(),
            Center::new(),
            Container::new(),
            Padding::new(insets),
            SizedBox::new(),
            Row::new(),
            Column::new(),
            Expanded::new(),
            Spacer::new(),
            Stack::new(),
        );
        let _icon = Icon::new("★")
            .size(18.0)
            .text_color(crate::core::Color::rgb(20, 30, 40));
        let _scaffold = Scaffold::new()
            .app_bar(AppBar::new("Demo"))
            .sidebar(Sidebar::new().width(140.0))
            .body(Text::new("Body"));
        let _child_builder = ChildBuilder::new(|| Text::new("Factory child"));
        let _asset_source = AssetSource::Embedded(b"bytes");
        let _asset_cache = AssetCache::new();
        let _font_asset = FontAsset::new(vec![0u8; 2], "Fira Mono");
        let _asset_error: Option<AssetError> = None;
        let _styled = Container::new().background(crate::core::Color::rgb(10, 20, 30));
        let _text = Text::new("Shine").align(TextAlign::Center);
        let _text_command = TextCommand::new("Shine", crate::core::Rect::new(0.0, 0.0, 10.0, 10.0))
            .weight(TextWeight::Bold)
            .wrap(TextWrap::Glyph);
        let _text_event = TextEvent::new("input");
        let _key_event =
            KeyEvent::named(NamedKey::Tab, ElementState::Pressed).with_code(KeyCode::new("Tab"));
        let _logical_key = LogicalKey::Named(NamedKey::Tab);
        let _ime_event = ImeEvent::Commit("input".to_owned());
        let _pointer = PointerEvent::new(
            crate::events::PointerPhase::Down,
            crate::core::Offset::default(),
        )
        .with_id(PointerId(1))
        .with_kind(PointerKind::Touch);
        let _input = TextField::new(TextController::new("name").validator(required_validator()));
        let _checkbox = Checkbox::new(BoolController::new(true));
        let _switch = Switch::new(BoolController::new(false));
        let _form = Form::new().field("name", TextController::new("Shine"));
        let _validator: Validator = required_validator();
        let _theme = Theme::new(ThemeColors::light(), ThemeTypography::default());
        let _runtime_types = (None::<UiRuntime>, None::<Scheduler>, None::<FrameOutput>);
        let _requester: Option<&dyn FrameRequester> = None;
        let _lifecycle = Lifecycle::Resumed;
        let mut renderer = SoftwareRenderer;
        let mut target = RenderTarget::new(1, 1).unwrap();
        let display_list = DisplayList::new();
        renderer.render(&display_list, &mut target, 1.0).unwrap();
        let _command = DrawCommand::PopClip;
        let _error: Option<RenderError> = None;

        assert_eq!(element.children().len(), 0);
        assert_eq!(key.value(), "root");
        assert_eq!(state.get(), 1);
        assert_eq!(insets.horizontal(), 6.0);
        assert_eq!(constraints.smallest(), Size::default());
    }
}
