//! Text-glyph icons.

use crate::{
    core::{Size, Widget},
    layout::BoxConstraints,
    render::DisplayList,
    style::{TextStyle, TextStyled},
    text::Text,
};

/// Displays a Unicode glyph using the active theme's text defaults.
///
/// This is a lightweight glyph-based icon; image and SVG icon assets are handled separately.
#[derive(Clone, Debug, PartialEq)]
pub struct Icon {
    glyph: Text,
}

impl Icon {
    /// Creates an icon from a Unicode glyph or short text symbol.
    pub fn new(glyph: impl Into<String>) -> Self {
        Self {
            glyph: Text::new(glyph),
        }
    }
}

impl TextStyled for Icon {
    fn text_style_mut(&mut self) -> &mut TextStyle {
        self.glyph.text_style_mut()
    }
}

impl Widget for Icon {
    fn layout(&self, constraints: BoxConstraints) -> Size {
        self.glyph.layout(constraints)
    }

    fn paint(&self, bounds: crate::core::Rect, display_list: &mut DisplayList) {
        self.glyph.paint(bounds, display_list);
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        core::{Color, Rect, Widget},
        render::{DisplayList, DrawCommand},
        style::TextStyled,
    };

    use super::Icon;

    #[test]
    fn icon_records_the_glyph_with_explicit_text_style() {
        let icon = Icon::new("★").size(18.0).text_color(Color::rgb(20, 30, 40));
        let mut display_list = DisplayList::new();
        icon.paint(Rect::new(0.0, 0.0, 24.0, 24.0), &mut display_list);

        assert!(matches!(
            &display_list.commands()[0],
            DrawCommand::Text(command)
                if command.text() == "★"
                    && command.font_size_value() == 18.0
                    && command.color_value() == Color::rgb(20, 30, 40)
        ));
    }
}
