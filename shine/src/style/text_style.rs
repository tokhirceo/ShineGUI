//! Optional typography overrides for text widgets.

use crate::{
    core::Color,
    text::{TextAlign, TextWeight, TextWrap},
};

/// Optional typography values inherited from the active theme when absent.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextStyle {
    pub(crate) color: Option<Color>,
    pub(crate) font_family: Option<String>,
    pub(crate) font_size: Option<f32>,
    pub(crate) weight: Option<TextWeight>,
    pub(crate) line_height: Option<f32>,
    pub(crate) letter_spacing: Option<f32>,
    pub(crate) align: Option<TextAlign>,
    pub(crate) wrap: Option<TextWrap>,
    pub(crate) max_lines: Option<usize>,
}

impl TextStyle {
    /// Returns the explicit text color.
    pub fn color(&self) -> Option<Color> {
        self.color
    }

    /// Returns the explicit font family.
    pub fn font_family(&self) -> Option<&str> {
        self.font_family.as_deref()
    }

    /// Returns the explicit font size.
    pub fn font_size(&self) -> Option<f32> {
        self.font_size
    }

    /// Returns the explicit font weight.
    pub fn weight(&self) -> Option<TextWeight> {
        self.weight
    }

    /// Returns the explicit line height.
    pub fn line_height(&self) -> Option<f32> {
        self.line_height
    }

    /// Returns the explicit letter spacing.
    pub fn letter_spacing(&self) -> Option<f32> {
        self.letter_spacing
    }

    /// Returns the explicit alignment.
    pub fn align(&self) -> Option<TextAlign> {
        self.align
    }

    /// Returns the explicit wrapping mode.
    pub fn wrap(&self) -> Option<TextWrap> {
        self.wrap
    }

    /// Returns the explicit line limit.
    pub fn max_lines(&self) -> Option<usize> {
        self.max_lines
    }
}

/// Typography styling builders for text widgets.
pub trait TextStyled: Sized {
    /// Returns the mutable text style for this widget.
    fn text_style_mut(&mut self) -> &mut TextStyle;

    /// Replaces the text style.
    fn text_style(mut self, style: TextStyle) -> Self {
        *self.text_style_mut() = style;
        self
    }

    /// Sets an explicit text color.
    fn text_color(mut self, color: Color) -> Self {
        self.text_style_mut().color = Some(color);
        self
    }

    /// Sets the font family.
    fn font(mut self, family: impl Into<String>) -> Self {
        self.text_style_mut().font_family = Some(family.into());
        self
    }

    /// Sets font size in logical pixels.
    fn size(mut self, size: f32) -> Self {
        self.text_style_mut().font_size = Some(positive(size, 14.0));
        self
    }

    /// Sets font weight.
    fn weight(mut self, weight: TextWeight) -> Self {
        self.text_style_mut().weight = Some(weight);
        self
    }

    /// Sets line height in logical pixels.
    fn line_height(mut self, line_height: f32) -> Self {
        self.text_style_mut().line_height = Some(positive(line_height, 20.0));
        self
    }

    /// Sets letter spacing in em units.
    fn letter_spacing(mut self, letter_spacing: f32) -> Self {
        self.text_style_mut().letter_spacing = Some(if letter_spacing.is_finite() {
            letter_spacing
        } else {
            0.0
        });
        self
    }

    /// Sets horizontal line alignment.
    fn text_align(mut self, align: TextAlign) -> Self {
        self.text_style_mut().align = Some(align);
        self
    }

    /// Sets line wrapping behavior.
    fn wrap(mut self, wrap: TextWrap) -> Self {
        self.text_style_mut().wrap = Some(wrap);
        self
    }

    /// Limits visible lines and adds an ellipsis when text is truncated.
    fn max_lines(mut self, max_lines: usize) -> Self {
        self.text_style_mut().max_lines = Some(max_lines.max(1));
        self
    }
}

fn positive(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        fallback
    }
}
