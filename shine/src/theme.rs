//! Theme colors and typography defaults.

use std::{cell::RefCell, thread_local};

use crate::{core::Color, text::TextWeight};

thread_local! {
    static THEME_STACK: RefCell<Vec<Theme>> = const { RefCell::new(Vec::new()) };
}

/// Semantic colors used by built-in widgets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemeColors {
    /// Main accent color.
    pub primary: Color,
    /// Application background.
    pub background: Color,
    /// Raised surface such as a card.
    pub surface: Color,
    /// Primary text.
    pub text: Color,
    /// Secondary text.
    pub muted_text: Color,
    /// Borders and dividers.
    pub border: Color,
    /// Error text and decoration.
    pub error: Color,
}

impl ThemeColors {
    /// Creates a semantic color palette.
    pub const fn new(
        primary: Color,
        background: Color,
        surface: Color,
        text: Color,
        muted_text: Color,
        border: Color,
        error: Color,
    ) -> Self {
        Self {
            primary,
            background,
            surface,
            text,
            muted_text,
            border,
            error,
        }
    }

    /// The default light palette.
    pub const fn light() -> Self {
        Self::new(
            Color::rgb(38, 99, 235),
            Color::rgb(248, 249, 252),
            Color::rgb(255, 255, 255),
            Color::rgb(30, 34, 43),
            Color::rgb(101, 109, 122),
            Color::rgb(220, 224, 231),
            Color::rgb(190, 43, 52),
        )
    }

    /// A dark palette with readable foreground and surface colors.
    pub const fn dark() -> Self {
        Self::new(
            Color::rgb(124, 160, 255),
            Color::rgb(24, 27, 33),
            Color::rgb(35, 39, 47),
            Color::rgb(239, 242, 248),
            Color::rgb(168, 176, 190),
            Color::rgb(69, 75, 88),
            Color::rgb(255, 132, 138),
        )
    }
}

/// Default typography used when a text widget leaves a value unset.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeTypography {
    /// Default font size in logical pixels.
    pub font_size: f32,
    /// Default line height in logical pixels.
    pub line_height: f32,
    /// Default font weight.
    pub weight: TextWeight,
    /// Optional default font family.
    pub font_family: Option<String>,
}

impl ThemeTypography {
    /// Creates theme typography defaults.
    pub fn new(
        font_size: f32,
        line_height: f32,
        weight: TextWeight,
        font_family: Option<String>,
    ) -> Self {
        Self {
            font_size: positive(font_size, 14.0),
            line_height: positive(line_height, 20.0),
            weight,
            font_family,
        }
    }
}

impl Default for ThemeTypography {
    fn default() -> Self {
        Self::new(14.0, 20.0, TextWeight::Normal, None)
    }
}

/// Colors and typography defaults for a widget subtree or frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    colors: ThemeColors,
    typography: ThemeTypography,
}

impl Theme {
    /// Creates a custom theme.
    pub fn new(colors: ThemeColors, typography: ThemeTypography) -> Self {
        Self { colors, typography }
    }

    /// Creates the default light theme.
    pub fn light() -> Self {
        Self::new(ThemeColors::light(), ThemeTypography::default())
    }

    /// Creates a dark theme.
    pub fn dark() -> Self {
        Self::new(ThemeColors::dark(), ThemeTypography::default())
    }

    /// Returns the theme colors.
    pub fn colors(&self) -> ThemeColors {
        self.colors
    }

    /// Returns the typography defaults.
    pub fn typography(&self) -> &ThemeTypography {
        &self.typography
    }

    /// Returns the innermost active theme, or the default light theme.
    pub fn current() -> Self {
        THEME_STACK.with(|stack| stack.borrow().last().cloned().unwrap_or_else(Self::light))
    }

    /// Runs `build` with this theme active, restoring the previous theme afterward.
    pub fn with<R>(&self, build: impl FnOnce() -> R) -> R {
        THEME_STACK.with(|stack| stack.borrow_mut().push(self.clone()));
        let _restore = ThemeRestore;
        build()
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::light()
    }
}

struct ThemeRestore;

impl Drop for ThemeRestore {
    fn drop(&mut self) {
        THEME_STACK.with(|stack| {
            stack.borrow_mut().pop();
        });
    }
}

fn positive(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        fallback
    }
}

#[cfg(test)]
mod tests {
    use crate::{core::Color, text::TextWeight};

    use super::{Theme, ThemeColors, ThemeTypography};

    #[test]
    fn light_dark_and_custom_themes_expose_their_defaults() {
        let light = Theme::light();
        let dark = Theme::dark();
        let custom = Theme::new(
            ThemeColors::new(
                Color::rgb(1, 2, 3),
                Color::rgb(4, 5, 6),
                Color::rgb(7, 8, 9),
                Color::rgb(10, 11, 12),
                Color::rgb(13, 14, 15),
                Color::rgb(16, 17, 18),
                Color::rgb(19, 20, 21),
            ),
            ThemeTypography::new(18.0, 26.0, TextWeight::Bold, Some("Test Sans".into())),
        );

        assert_ne!(light.colors(), dark.colors());
        assert_eq!(custom.colors().text, Color::rgb(10, 11, 12));
        assert_eq!(custom.typography().font_size, 18.0);
        assert_eq!(
            custom.typography().font_family.as_deref(),
            Some("Test Sans")
        );
    }

    #[test]
    fn theme_scope_is_nested_and_restored_after_use() {
        let outer = Theme::dark();
        let inner = Theme::light();
        let before = Theme::current();

        outer.with(|| {
            assert_eq!(Theme::current(), outer);
            inner.with(|| assert_eq!(Theme::current(), inner));
            assert_eq!(Theme::current(), outer);
        });

        assert_eq!(Theme::current(), before);
    }
}
