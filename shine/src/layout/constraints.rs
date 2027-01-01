//! Box constraints passed from parents to child widgets.

use crate::{core::Size, style::EdgeInsets};

/// Minimum and maximum dimensions a widget may use, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxConstraints {
    /// The minimum allowed width and height.
    pub min: Size,
    /// The maximum allowed width and height.
    pub max: Size,
}

impl BoxConstraints {
    /// Creates constraints from minimum and maximum sizes.
    pub const fn new(min: Size, max: Size) -> Self {
        debug_assert!(min.width >= 0.0 && min.height >= 0.0);
        debug_assert!(min.width.is_finite() && min.height.is_finite());
        debug_assert!(max.width >= min.width && max.height >= min.height);
        debug_assert!(max.width.is_finite() || max.width == f32::INFINITY);
        debug_assert!(max.height.is_finite() || max.height == f32::INFINITY);
        Self { min, max }
    }

    /// Creates constraints requiring exactly the given size.
    pub const fn tight(size: Size) -> Self {
        Self::new(size, size)
    }

    /// Creates constraints allowing any size from zero to the given size.
    pub const fn loose(size: Size) -> Self {
        Self::new(Size::new(0.0, 0.0), size)
    }

    /// Creates constraints without a maximum size.
    pub const fn unbounded() -> Self {
        Self::new(Size::new(0.0, 0.0), Size::new(f32::INFINITY, f32::INFINITY))
    }

    /// Returns the smallest size satisfying these constraints.
    pub const fn smallest(self) -> Size {
        self.min
    }

    /// Returns the largest size satisfying these constraints.
    pub const fn biggest(self) -> Size {
        self.max
    }

    /// Clamps a size to these constraints.
    pub fn constrain(self, size: Size) -> Size {
        Size::new(
            self.constrain_width(size.width),
            self.constrain_height(size.height),
        )
    }

    /// Clamps a width to these constraints.
    pub fn constrain_width(self, width: f32) -> f32 {
        width.max(self.min.width).min(self.max.width)
    }

    /// Clamps a height to these constraints.
    pub fn constrain_height(self, height: f32) -> f32 {
        height.max(self.min.height).min(self.max.height)
    }

    /// Returns constraints with optional dimensions fixed to their constrained values.
    pub fn tighten(self, width: Option<f32>, height: Option<f32>) -> Self {
        let min = Size::new(
            width.map_or(self.min.width, |value| self.constrain_width(value)),
            height.map_or(self.min.height, |value| self.constrain_height(value)),
        );
        Self {
            min,
            max: Size::new(
                width.map_or(self.max.width, |value| self.constrain_width(value)),
                height.map_or(self.max.height, |value| self.constrain_height(value)),
            ),
        }
    }

    /// Removes minimum dimensions while preserving the maximum dimensions.
    pub const fn loosen(self) -> Self {
        Self {
            min: Size::new(0.0, 0.0),
            max: self.max,
        }
    }

    /// Reduces the constraints by the given insets without allowing negative bounds.
    pub fn deflate(self, insets: EdgeInsets) -> Self {
        let horizontal = insets.horizontal();
        let vertical = insets.vertical();
        let max = Size::new(
            (self.max.width - horizontal).max(0.0),
            (self.max.height - vertical).max(0.0),
        );
        let min = Size::new(
            (self.min.width - horizontal).max(0.0).min(max.width),
            (self.min.height - vertical).max(0.0).min(max.height),
        );
        Self { min, max }
    }

    /// Returns whether both dimensions have equal minimum and maximum bounds.
    pub const fn is_tight(self) -> bool {
        self.min.width == self.max.width && self.min.height == self.max.height
    }

    /// Returns whether the maximum width is finite.
    pub fn has_bounded_width(self) -> bool {
        self.max.width.is_finite()
    }

    /// Returns whether the maximum height is finite.
    pub fn has_bounded_height(self) -> bool {
        self.max.height.is_finite()
    }
}

impl Default for BoxConstraints {
    fn default() -> Self {
        Self::unbounded()
    }
}

#[cfg(test)]
mod tests {
    use super::BoxConstraints;
    use crate::{core::Size, style::EdgeInsets};

    #[test]
    fn constructors_provide_expected_bounds() {
        let size = Size::new(100.0, 60.0);

        assert_eq!(BoxConstraints::tight(size), BoxConstraints::new(size, size));
        assert_eq!(
            BoxConstraints::loose(size),
            BoxConstraints::new(Size::default(), size)
        );
        assert_eq!(
            BoxConstraints::unbounded(),
            BoxConstraints::new(Size::default(), Size::new(f32::INFINITY, f32::INFINITY))
        );
    }

    #[test]
    fn constrain_and_tighten_clamp_to_existing_bounds() {
        let constraints = BoxConstraints::new(Size::new(10.0, 20.0), Size::new(100.0, 80.0));

        assert_eq!(
            constraints.constrain(Size::new(5.0, 120.0)),
            Size::new(10.0, 80.0)
        );
        assert_eq!(
            constraints.tighten(Some(200.0), Some(40.0)),
            BoxConstraints::tight(Size::new(100.0, 40.0))
        );
    }

    #[test]
    fn loosen_and_deflate_adjust_bounds() {
        let constraints = BoxConstraints::new(Size::new(20.0, 15.0), Size::new(100.0, 60.0));
        let insets = EdgeInsets::symmetric(10.0, 5.0);

        assert_eq!(constraints.loosen().min, Size::default());
        assert_eq!(
            constraints.deflate(insets),
            BoxConstraints::new(Size::new(0.0, 5.0), Size::new(80.0, 50.0))
        );
    }

    #[test]
    fn deflate_keeps_bounds_non_negative_when_insets_exceed_maximum() {
        let result = BoxConstraints::loose(Size::new(10.0, 8.0)).deflate(EdgeInsets::all(20.0));

        assert_eq!(result, BoxConstraints::tight(Size::default()));
    }
}
