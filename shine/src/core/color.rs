//! RGBA color type.

/// An 8-bit-per-channel RGBA color.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Color {
    /// The red channel.
    pub r: u8,
    /// The green channel.
    pub g: u8,
    /// The blue channel.
    pub b: u8,
    /// The alpha channel.
    pub a: u8,
}

impl Color {
    /// Creates a color from red, green, blue, and alpha channels.
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// Creates an opaque color from red, green, and blue channels.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self::new(r, g, b, u8::MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::Color;

    #[test]
    fn rgba_constructor_stores_all_channels() {
        assert_eq!(
            Color::new(10, 20, 30, 40),
            Color {
                r: 10,
                g: 20,
                b: 30,
                a: 40,
            }
        );
    }

    #[test]
    fn rgb_constructor_creates_an_opaque_color() {
        assert_eq!(Color::rgb(10, 20, 30).a, u8::MAX);
    }
}
