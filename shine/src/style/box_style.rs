//! Box decoration and layout overrides shared by styled widgets.

use crate::{
    core::{Color, Offset},
    style::EdgeInsets,
};

/// A rectangular border.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Border {
    /// Border color.
    pub color: Color,
    /// Border width in logical pixels.
    pub width: f32,
}

impl Border {
    /// Creates a border with the given color and logical-pixel width.
    pub const fn new(color: Color, width: f32) -> Self {
        Self { color, width }
    }
}

/// Optional layout and decoration overrides for a box widget.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BoxStyle {
    pub(crate) padding: Option<EdgeInsets>,
    pub(crate) margin: Option<EdgeInsets>,
    pub(crate) width: Option<f32>,
    pub(crate) height: Option<f32>,
    pub(crate) background: Option<Color>,
    pub(crate) border: Option<Border>,
    pub(crate) border_radius: Option<f32>,
    pub(crate) opacity: Option<f32>,
    pub(crate) visible: Option<bool>,
    pub(crate) alignment: Option<Offset>,
}

impl BoxStyle {
    /// Returns configured padding.
    pub fn padding(&self) -> Option<EdgeInsets> {
        self.padding
    }

    /// Returns configured margin.
    pub fn margin(&self) -> Option<EdgeInsets> {
        self.margin
    }

    /// Returns the preferred width.
    pub fn width(&self) -> Option<f32> {
        self.width
    }

    /// Returns the preferred height.
    pub fn height(&self) -> Option<f32> {
        self.height
    }

    /// Returns the explicit background color.
    pub fn background(&self) -> Option<Color> {
        self.background
    }

    /// Returns the border.
    pub fn border(&self) -> Option<Border> {
        self.border
    }

    /// Returns the corner radius.
    pub fn border_radius(&self) -> Option<f32> {
        self.border_radius
    }

    /// Returns the opacity override.
    pub fn opacity(&self) -> Option<f32> {
        self.opacity
    }

    /// Returns the visibility override.
    pub fn visible(&self) -> Option<bool> {
        self.visible
    }

    /// Returns the child alignment override.
    pub fn alignment(&self) -> Option<Offset> {
        self.alignment
    }
}

/// Common box styling builders.
pub trait Styled: Sized {
    /// Returns the mutable box style for this widget.
    fn box_style_mut(&mut self) -> &mut BoxStyle;

    /// Replaces the box style.
    fn style(mut self, style: BoxStyle) -> Self {
        *self.box_style_mut() = style;
        self
    }

    /// Sets padding in logical pixels.
    fn padding(mut self, padding: EdgeInsets) -> Self {
        self.box_style_mut().padding = Some(padding);
        self
    }

    /// Sets margin in logical pixels.
    fn margin(mut self, margin: EdgeInsets) -> Self {
        self.box_style_mut().margin = Some(margin);
        self
    }

    /// Sets the preferred width in logical pixels.
    fn width(mut self, width: f32) -> Self {
        self.box_style_mut().width = Some(non_negative(width));
        self
    }

    /// Sets the preferred height in logical pixels.
    fn height(mut self, height: f32) -> Self {
        self.box_style_mut().height = Some(non_negative(height));
        self
    }

    /// Sets an explicit background color.
    fn background(mut self, color: Color) -> Self {
        self.box_style_mut().background = Some(color);
        self
    }

    /// Sets a border.
    fn border(mut self, border: Border) -> Self {
        self.box_style_mut().border = Some(Border::new(border.color, non_negative(border.width)));
        self
    }

    /// Sets a uniform corner radius.
    fn border_radius(mut self, radius: f32) -> Self {
        self.box_style_mut().border_radius = Some(non_negative(radius));
        self
    }

    /// Sets the opacity in the inclusive range `0.0..=1.0`.
    fn opacity(mut self, opacity: f32) -> Self {
        self.box_style_mut().opacity = Some(opacity.clamp(0.0, 1.0));
        self
    }

    /// Sets whether this widget is visible.
    fn visible(mut self, visible: bool) -> Self {
        self.box_style_mut().visible = Some(visible);
        self
    }

    /// Aligns the child from `(-1, -1)` top-left to `(1, 1)` bottom-right.
    fn align(mut self, alignment: Offset) -> Self {
        self.box_style_mut().alignment = Some(Offset::new(
            alignment.x.clamp(-1.0, 1.0),
            alignment.y.clamp(-1.0, 1.0),
        ));
        self
    }
}

fn non_negative(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}
