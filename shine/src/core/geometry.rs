//! Basic geometry types used throughout Shine.

/// A two-dimensional size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    /// The width.
    pub width: f32,
    /// The height.
    pub height: f32,
}

impl Size {
    /// Creates a size from its width and height.
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }
}

/// A two-dimensional offset.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Offset {
    /// The horizontal offset.
    pub x: f32,
    /// The vertical offset.
    pub y: f32,
}

impl Offset {
    /// Creates an offset from its horizontal and vertical components.
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// An axis-aligned rectangle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    /// The horizontal coordinate of the top-left corner.
    pub x: f32,
    /// The vertical coordinate of the top-left corner.
    pub y: f32,
    /// The width.
    pub width: f32,
    /// The height.
    pub height: f32,
}

impl Rect {
    /// Creates a rectangle from its position, width, and height.
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Offset, Rect, Size};

    #[test]
    fn size_stores_width_and_height() {
        assert_eq!(
            Size::new(12.0, 24.0),
            Size {
                width: 12.0,
                height: 24.0
            }
        );
    }

    #[test]
    fn offset_stores_horizontal_and_vertical_components() {
        assert_eq!(Offset::new(3.0, 7.0), Offset { x: 3.0, y: 7.0 });
    }

    #[test]
    fn rect_stores_position_and_dimensions() {
        assert_eq!(
            Rect::new(1.0, 2.0, 3.0, 4.0),
            Rect {
                x: 1.0,
                y: 2.0,
                width: 3.0,
                height: 4.0,
            }
        );
    }
}
