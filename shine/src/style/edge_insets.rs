//! Per-side spacing values used by widget styles and layout.

/// Insets measured in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EdgeInsets {
    /// Inset on the top edge.
    pub top: f32,
    /// Inset on the right edge.
    pub right: f32,
    /// Inset on the bottom edge.
    pub bottom: f32,
    /// Inset on the left edge.
    pub left: f32,
}

impl EdgeInsets {
    /// Insets with no spacing on any edge.
    pub const ZERO: Self = Self::all(0.0);

    /// Creates equal insets on all four edges.
    pub const fn all(value: f32) -> Self {
        Self {
            top: value,
            right: value,
            bottom: value,
            left: value,
        }
    }

    /// Creates insets with shared horizontal and vertical values.
    pub const fn symmetric(horizontal: f32, vertical: f32) -> Self {
        Self {
            top: vertical,
            right: horizontal,
            bottom: vertical,
            left: horizontal,
        }
    }

    /// Creates insets with independently specified edge values.
    pub const fn only(top: f32, right: f32, bottom: f32, left: f32) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    /// Returns the sum of the left and right insets.
    pub const fn horizontal(self) -> f32 {
        self.left + self.right
    }

    /// Returns the sum of the top and bottom insets.
    pub const fn vertical(self) -> f32 {
        self.top + self.bottom
    }
}

#[cfg(test)]
mod tests {
    use super::EdgeInsets;

    #[test]
    fn default_and_zero_have_no_insets() {
        assert_eq!(EdgeInsets::default(), EdgeInsets::ZERO);
        assert_eq!(EdgeInsets::ZERO, EdgeInsets::all(0.0));
    }

    #[test]
    fn all_sets_every_edge() {
        assert_eq!(
            EdgeInsets::all(8.0),
            EdgeInsets {
                top: 8.0,
                right: 8.0,
                bottom: 8.0,
                left: 8.0,
            }
        );
    }

    #[test]
    fn symmetric_sets_horizontal_and_vertical_edges() {
        assert_eq!(
            EdgeInsets::symmetric(4.0, 6.0),
            EdgeInsets {
                top: 6.0,
                right: 4.0,
                bottom: 6.0,
                left: 4.0,
            }
        );
    }

    #[test]
    fn only_sets_individual_edges_and_sums_axes() {
        let insets = EdgeInsets::only(1.0, 2.0, 3.0, 4.0);

        assert_eq!(insets.horizontal(), 6.0);
        assert_eq!(insets.vertical(), 4.0);
    }
}
