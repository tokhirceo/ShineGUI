//! Backend-independent drawing commands.

use crate::{
    core::{Color, Rect},
    text::TextCommand,
};

/// One operation in a display list.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum DrawCommand {
    /// Clears the active drawing surface.
    Clear(Color),
    /// Fills an axis-aligned rectangle.
    FillRect {
        /// Rectangle to fill in logical coordinates.
        rect: Rect,
        /// Fill color.
        color: Color,
    },
    /// Strokes an axis-aligned rectangle.
    StrokeRect {
        /// Rectangle boundary to stroke in logical coordinates.
        rect: Rect,
        /// Stroke color.
        color: Color,
        /// Stroke width in logical pixels.
        width: f32,
    },
    /// Fills a rectangle with uniformly rounded corners.
    FillRoundedRect {
        /// Rectangle to fill in logical coordinates.
        rect: Rect,
        /// Radius applied to each corner in logical pixels.
        radius: f32,
        /// Fill color.
        color: Color,
    },
    /// Strokes a rectangle with uniformly rounded corners.
    StrokeRoundedRect {
        /// Rectangle boundary to stroke in logical coordinates.
        rect: Rect,
        /// Radius applied to each corner in logical pixels.
        radius: f32,
        /// Stroke color.
        color: Color,
        /// Stroke width in logical pixels.
        width: f32,
    },
    /// Shapes and draws a text run within logical-pixel bounds.
    Text(TextCommand),
    /// Begins a rectangular clip.
    PushClip(Rect),
    /// Ends the most recently pushed rectangular clip.
    PopClip,
    /// Begins an opacity group.
    PushOpacity(f32),
    /// Ends the most recently pushed opacity group.
    PopOpacity,
}

/// An ordered sequence of drawing commands.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DisplayList {
    commands: Vec<DrawCommand>,
}

impl DisplayList {
    /// Creates an empty display list.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a surface clear.
    pub fn clear(&mut self, color: Color) -> &mut Self {
        self.commands.push(DrawCommand::Clear(color));
        self
    }

    /// Appends a filled rectangle.
    pub fn fill_rect(&mut self, rect: Rect, color: Color) -> &mut Self {
        self.commands.push(DrawCommand::FillRect { rect, color });
        self
    }

    /// Appends a stroked rectangle.
    pub fn stroke_rect(&mut self, rect: Rect, color: Color, width: f32) -> &mut Self {
        self.commands
            .push(DrawCommand::StrokeRect { rect, color, width });
        self
    }

    /// Appends a filled rounded rectangle.
    pub fn fill_rounded_rect(&mut self, rect: Rect, radius: f32, color: Color) -> &mut Self {
        self.commands.push(DrawCommand::FillRoundedRect {
            rect,
            radius,
            color,
        });
        self
    }

    /// Appends a stroked rounded rectangle.
    pub fn stroke_rounded_rect(
        &mut self,
        rect: Rect,
        radius: f32,
        color: Color,
        width: f32,
    ) -> &mut Self {
        self.commands.push(DrawCommand::StrokeRoundedRect {
            rect,
            radius,
            color,
            width,
        });
        self
    }

    /// Appends a shaped text run.
    pub fn draw_text(&mut self, command: TextCommand) -> &mut Self {
        self.commands.push(DrawCommand::Text(command));
        self
    }

    /// Appends a clip-group start.
    pub fn push_clip(&mut self, rect: Rect) -> &mut Self {
        self.commands.push(DrawCommand::PushClip(rect));
        self
    }

    /// Appends a clip-group end.
    pub fn pop_clip(&mut self) -> &mut Self {
        self.commands.push(DrawCommand::PopClip);
        self
    }

    /// Appends an opacity-group start. The value must be in `0.0..=1.0`.
    pub fn push_opacity(&mut self, opacity: f32) -> &mut Self {
        self.commands.push(DrawCommand::PushOpacity(opacity));
        self
    }

    /// Appends an opacity-group end.
    pub fn pop_opacity(&mut self) -> &mut Self {
        self.commands.push(DrawCommand::PopOpacity);
        self
    }

    /// Returns the commands in drawing order.
    pub fn commands(&self) -> &[DrawCommand] {
        &self.commands
    }
}
