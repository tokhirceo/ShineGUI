//! A general-purpose dialog frame. It is an ordinary composite widget, so any widget
//! can be its content (ADR-0014); there is no special dialog renderer.

use std::{cell::RefCell, rc::Rc};

use crate::{
    core::{BuildContext, Child, ChildBuilder, Offset, Size, Widget},
    layout::BoxConstraints,
    style::{Border, BoxStyle, EdgeInsets, Styled},
    theme::Theme,
};

use super::{
    basic::{Container, SizedBox, child_descriptions},
    flex::{Column, Row, Spacer},
};
use crate::text::Text;

/// Title, content and action slots inside a styled surface.
///
/// Size: `width`/`height` are preferred sizes; `min_width`/`max_width` clamp the width
/// (the natural content width is used when no width is set); the frame never exceeds the
/// available space. Appearance comes from the theme and the [`Styled`] setters.
pub struct DialogFrame {
    style: BoxStyle,
    title: Option<String>,
    content: Option<Rc<RefCell<Box<dyn Widget>>>>,
    content_builder: Option<ChildBuilder>,
    actions: Vec<ChildBuilder>,
    min_width: f32,
    max_width: f32,
    action_spacing: f32,
}

impl Default for DialogFrame {
    fn default() -> Self {
        Self::new()
    }
}

impl DialogFrame {
    /// Creates an empty frame.
    pub fn new() -> Self {
        Self {
            style: BoxStyle::default(),
            title: None,
            content: None,
            content_builder: None,
            actions: Vec::new(),
            min_width: 280.0,
            max_width: 560.0,
            action_spacing: 8.0,
        }
    }

    /// Sets the header text.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Sets the body widget.
    pub fn content(mut self, content: impl Widget + 'static) -> Self {
        self.content = Some(Rc::new(RefCell::new(Box::new(content))));
        self.content_builder = None;
        self
    }

    /// Sets a factory that creates the body on every rebuild.
    pub fn content_builder<W, F>(mut self, builder: F) -> Self
    where
        W: Widget + 'static,
        F: Fn() -> W + 'static,
    {
        self.content = None;
        self.content_builder = Some(ChildBuilder::new(builder));
        self
    }

    /// Adds a footer action (usually a button), right-aligned in the order added.
    pub fn action_builder<W, F>(mut self, builder: F) -> Self
    where
        W: Widget + 'static,
        F: Fn() -> W + 'static,
    {
        self.actions.push(ChildBuilder::new(builder));
        self
    }

    /// Clamps the width to at least `min` logical pixels.
    pub fn min_width(mut self, min: f32) -> Self {
        self.min_width = min.max(0.0);
        self
    }

    /// Clamps the width to at most `max` logical pixels.
    pub fn max_width(mut self, max: f32) -> Self {
        self.max_width = max.max(0.0);
        self
    }

    fn resolved_style(&self) -> BoxStyle {
        let colors = Theme::current().colors();
        let mut style = self.style.clone();
        style.background.get_or_insert(colors.surface);
        style.border.get_or_insert(Border::new(colors.border, 1.0));
        style.border_radius.get_or_insert(12.0);
        style.padding.get_or_insert(EdgeInsets::all(24.0));
        style
    }

    fn body(&self) -> Column {
        let mut items: Vec<Child> = Vec::new();
        if let Some(title) = &self.title {
            items.push(Box::new(Text::new(title.clone()).font_size(20.0)));
            items.push(Box::new(SizedBox::new().height(12.0)));
        }
        items.extend(child_descriptions(&self.content, &self.content_builder));
        if !self.actions.is_empty() {
            items.push(Box::new(SizedBox::new().height(16.0)));
            let mut actions: Vec<Child> = vec![Box::new(Spacer::new())];
            for (index, action) in self.actions.iter().enumerate() {
                if index > 0 {
                    actions.push(Box::new(SizedBox::new().width(self.action_spacing)));
                }
                actions.push(action.build());
            }
            items.push(Box::new(Row::new().children(actions)));
        }
        Column::new().children(items)
    }

    fn frame(&self, constraints: BoxConstraints) -> Container {
        let style = self.resolved_style();
        let insets = style.padding.unwrap_or(EdgeInsets::ZERO);
        let border = style.border.map_or(0.0, |border| border.width);
        let chrome_x = insets.horizontal() + 2.0 * border;
        let chrome_y = insets.vertical() + 2.0 * border;
        // Flex containers fill a bounded main axis, so measure the natural size unbounded.
        let natural = self.body().layout(BoxConstraints::loose(Size::new(
            f32::INFINITY,
            f32::INFINITY,
        )));
        let wanted_width = self.style.width().unwrap_or(natural.width + chrome_x);
        let mut width = wanted_width.clamp(self.min_width, self.max_width.max(self.min_width));
        if constraints.max.width.is_finite() {
            width = width.min(constraints.max.width);
        }
        let mut height = self.style.height().unwrap_or(natural.height + chrome_y);
        if constraints.max.height.is_finite() {
            height = height.min(constraints.max.height);
        }
        Container::new()
            .style(style)
            .width(width)
            .height(height)
            .child(self.body())
    }
}

impl Styled for DialogFrame {
    fn box_style_mut(&mut self) -> &mut BoxStyle {
        &mut self.style
    }
}

impl Widget for DialogFrame {
    fn children(&self) -> Vec<Child> {
        vec![Box::new(self.frame(BoxConstraints::loose(Size::new(
            f32::INFINITY,
            f32::INFINITY,
        ))))]
    }

    fn build(&self, context: &mut BuildContext) -> Vec<Child> {
        // Resolve theme-derived defaults against the theme in effect where the dialog was opened.
        context.theme().with(|| self.children())
    }

    fn layout(&self, constraints: BoxConstraints) -> Size {
        self.frame(constraints).layout(constraints)
    }

    fn child_offset(&self, _index: usize, _parent: Size, _child: Size) -> Offset {
        Offset::default()
    }
}
