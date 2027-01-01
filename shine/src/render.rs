//! Backend-independent display lists and rendering abstractions.

use std::{error::Error, fmt};

use crate::core::Color;

pub mod display_list;
pub mod software;

pub use display_list::{DisplayList, DrawCommand};
pub use software::SoftwareRenderer;

/// A CPU-accessible RGBA frame in physical pixels.
#[derive(Debug, PartialEq)]
pub struct RenderTarget {
    width: u32,
    height: u32,
    pixels: Vec<Color>,
}

impl RenderTarget {
    /// Creates a transparent target with the given physical dimensions.
    pub fn new(width: u32, height: u32) -> Result<Self, RenderError> {
        let pixel_count = (width as usize)
            .checked_mul(height as usize)
            .filter(|_| width > 0 && height > 0)
            .ok_or(RenderError::InvalidTargetSize)?;
        let mut pixels = Vec::new();
        pixels
            .try_reserve_exact(pixel_count)
            .map_err(|_| RenderError::AllocationFailed)?;
        pixels.resize(pixel_count, Color::default());
        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    /// Returns the target width in physical pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Returns the target height in physical pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Returns frame pixels in row-major RGBA order.
    pub fn pixels(&self) -> &[Color] {
        &self.pixels
    }

    /// Returns one pixel, or `None` when the coordinates are outside the target.
    pub fn pixel(&self, x: u32, y: u32) -> Option<Color> {
        if x >= self.width || y >= self.height {
            return None;
        }
        self.pixels
            .get(y as usize * self.width as usize + x as usize)
            .copied()
    }

    pub(crate) fn replace_pixels(&mut self, pixels: Vec<Color>) {
        debug_assert_eq!(pixels.len(), self.pixels.len());
        self.pixels = pixels;
    }
}

/// Errors returned while preparing or rasterizing a display list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderError {
    /// A target must have non-zero dimensions and fit in memory.
    InvalidTargetSize,
    /// The frame buffer could not be allocated.
    AllocationFailed,
    /// A scale factor must be finite and greater than zero.
    InvalidScaleFactor,
    /// A drawing command contains invalid geometry or opacity.
    InvalidCommand {
        /// Index of the invalid command in the display list.
        index: usize,
        /// Reason the command could not be rendered.
        reason: &'static str,
    },
    /// A clip pop had no matching clip push, or a clip remained open.
    UnbalancedClip {
        /// Index of the offending command, or the command count if left open.
        command_index: usize,
    },
    /// An opacity pop had no matching opacity push, or an opacity remained open.
    UnbalancedOpacity {
        /// Index of the offending command, or the command count if left open.
        command_index: usize,
    },
}

impl fmt::Display for RenderError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTargetSize => formatter.write_str("render target dimensions are invalid"),
            Self::AllocationFailed => formatter.write_str("render target allocation failed"),
            Self::InvalidScaleFactor => {
                formatter.write_str("scale factor must be finite and positive")
            }
            Self::InvalidCommand { index, reason } => {
                write!(
                    formatter,
                    "invalid display-list command at index {index}: {reason}"
                )
            }
            Self::UnbalancedClip { command_index } => {
                write!(
                    formatter,
                    "unbalanced clip at command index {command_index}"
                )
            }
            Self::UnbalancedOpacity { command_index } => {
                write!(
                    formatter,
                    "unbalanced opacity at command index {command_index}"
                )
            }
        }
    }
}

impl Error for RenderError {}

/// Rasterizes a display list onto a physical-pixel target.
pub trait Renderer {
    /// Renders logical-pixel commands using `scale_factor` into `target`.
    fn render(
        &mut self,
        display_list: &DisplayList,
        target: &mut RenderTarget,
        scale_factor: f32,
    ) -> Result<(), RenderError>;
}
