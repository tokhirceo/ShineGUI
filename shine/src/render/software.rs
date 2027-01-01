//! CPU rasterizer backed by tiny-skia.

use tiny_skia::{
    Color as SkiaColor, FillRule, Mask, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Stroke,
    Transform,
};

use crate::{
    core::{Color, Rect},
    render::{DisplayList, DrawCommand, RenderError, RenderTarget, Renderer},
};

/// A deterministic CPU renderer.
#[derive(Default)]
pub struct SoftwareRenderer;

impl Renderer for SoftwareRenderer {
    fn render(
        &mut self,
        display_list: &DisplayList,
        target: &mut RenderTarget,
        scale_factor: f32,
    ) -> Result<(), RenderError> {
        if !scale_factor.is_finite() || scale_factor <= 0.0 {
            return Err(RenderError::InvalidScaleFactor);
        }

        let mut pixmap =
            Pixmap::new(target.width(), target.height()).ok_or(RenderError::InvalidTargetSize)?;
        let mut clips: Vec<Mask> = Vec::new();
        let mut opacity_layers: Vec<(Pixmap, f32)> = Vec::new();
        let transform = Transform::from_scale(scale_factor, scale_factor);

        for (index, command) in display_list.commands().iter().enumerate() {
            let current_clip = clips.last();
            match command {
                DrawCommand::Clear(color) => pixmap.fill(skia_color(*color)),
                DrawCommand::FillRect { rect, color } => {
                    let rect = checked_rect(*rect, scale_factor, index)?;
                    let paint = paint_for(*color);
                    pixmap
                        .as_mut()
                        .fill_rect(rect, &paint, transform, current_clip);
                }
                DrawCommand::StrokeRect { rect, color, width } => {
                    let path = PathBuilder::from_rect(checked_rect(*rect, scale_factor, index)?);
                    let stroke = checked_stroke(*width, index)?;
                    let paint = paint_for(*color);
                    pixmap
                        .as_mut()
                        .stroke_path(&path, &paint, &stroke, transform, current_clip);
                }
                DrawCommand::FillRoundedRect {
                    rect,
                    radius,
                    color,
                } => {
                    let rect = checked_rect(*rect, scale_factor, index)?;
                    let path = rounded_rect_path(rect, *radius, index)?;
                    let paint = paint_for(*color);
                    pixmap.as_mut().fill_path(
                        &path,
                        &paint,
                        FillRule::Winding,
                        transform,
                        current_clip,
                    );
                }
                DrawCommand::StrokeRoundedRect {
                    rect,
                    radius,
                    color,
                    width,
                } => {
                    let rect = checked_rect(*rect, scale_factor, index)?;
                    let path = rounded_rect_path(rect, *radius, index)?;
                    let stroke = checked_stroke(*width, index)?;
                    let paint = paint_for(*color);
                    pixmap
                        .as_mut()
                        .stroke_path(&path, &paint, &stroke, transform, current_clip);
                }
                DrawCommand::Text(command) => {
                    let bounds = command.bounds();
                    if !bounds.x.is_finite()
                        || !bounds.y.is_finite()
                        || !bounds.width.is_finite()
                        || !bounds.height.is_finite()
                        || bounds.width < 0.0
                        || bounds.height < 0.0
                    {
                        return Err(RenderError::InvalidCommand {
                            index,
                            reason: "text bounds must be finite and non-negative",
                        });
                    }
                    if bounds.width == 0.0 || bounds.height == 0.0 {
                        continue;
                    }
                    let text_rect = checked_rect(bounds, scale_factor, index)?;
                    let mut text_clip = Mask::new(target.width(), target.height())
                        .ok_or(RenderError::AllocationFailed)?;
                    text_clip.fill_path(
                        &PathBuilder::from_rect(text_rect),
                        FillRule::Winding,
                        true,
                        transform,
                    );
                    if let Some(parent) = current_clip {
                        for (coverage, parent_coverage) in
                            text_clip.data_mut().iter_mut().zip(parent.data())
                        {
                            *coverage =
                                ((*coverage as u16 * *parent_coverage as u16 + 127) / 255) as u8;
                        }
                    }
                    let mut invalid_pixel = false;
                    crate::text::rasterize(command, scale_factor, |x, y, width, height, color| {
                        let x = bounds.x * scale_factor + x as f32;
                        let y = bounds.y * scale_factor + y as f32;
                        let Some(rect) =
                            tiny_skia::Rect::from_xywh(x, y, width as f32, height as f32)
                        else {
                            invalid_pixel = true;
                            return;
                        };
                        let alpha = ((u16::from(color.a) * u16::from(command.color_value().a)
                            + 127)
                            / 255) as u8;
                        let paint = paint_for(Color::new(color.r, color.g, color.b, alpha));
                        pixmap.as_mut().fill_rect(
                            rect,
                            &paint,
                            Transform::identity(),
                            Some(&text_clip),
                        );
                    })
                    .map_err(|reason| RenderError::InvalidCommand { index, reason })?;
                    if invalid_pixel {
                        return Err(RenderError::InvalidCommand {
                            index,
                            reason: "text glyph is outside the supported range",
                        });
                    }
                }
                DrawCommand::PushClip(rect) => {
                    let rect = checked_rect(*rect, scale_factor, index)?;
                    let path = PathBuilder::from_rect(rect);
                    let mut mask = Mask::new(target.width(), target.height())
                        .ok_or(RenderError::AllocationFailed)?;
                    mask.fill_path(&path, FillRule::Winding, true, transform);
                    if let Some(parent) = clips.last() {
                        for (coverage, parent_coverage) in
                            mask.data_mut().iter_mut().zip(parent.data())
                        {
                            *coverage =
                                ((*coverage as u16 * *parent_coverage as u16 + 127) / 255) as u8;
                        }
                    }
                    clips.push(mask);
                }
                DrawCommand::PopClip => {
                    if clips.pop().is_none() {
                        return Err(RenderError::UnbalancedClip {
                            command_index: index,
                        });
                    }
                }
                DrawCommand::PushOpacity(opacity) => {
                    if !opacity.is_finite() || !(0.0..=1.0).contains(opacity) {
                        return Err(RenderError::InvalidCommand {
                            index,
                            reason: "opacity must be between zero and one",
                        });
                    }
                    let layer = Pixmap::new(target.width(), target.height())
                        .ok_or(RenderError::AllocationFailed)?;
                    let parent = std::mem::replace(&mut pixmap, layer);
                    opacity_layers.push((parent, *opacity));
                }
                DrawCommand::PopOpacity => {
                    let Some((mut parent, opacity)) = opacity_layers.pop() else {
                        return Err(RenderError::UnbalancedOpacity {
                            command_index: index,
                        });
                    };
                    let layer_paint = PixmapPaint {
                        opacity,
                        ..PixmapPaint::default()
                    };
                    parent.as_mut().draw_pixmap(
                        0,
                        0,
                        pixmap.as_ref(),
                        &layer_paint,
                        Transform::identity(),
                        None,
                    );
                    pixmap = parent;
                }
            }
        }

        if !clips.is_empty() {
            return Err(RenderError::UnbalancedClip {
                command_index: display_list.commands().len(),
            });
        }
        if !opacity_layers.is_empty() {
            return Err(RenderError::UnbalancedOpacity {
                command_index: display_list.commands().len(),
            });
        }

        let pixels = pixmap
            .pixels()
            .iter()
            .map(|pixel| unpremultiply(pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()))
            .collect();
        target.replace_pixels(pixels);
        Ok(())
    }
}

fn checked_rect(
    rect: Rect,
    scale_factor: f32,
    index: usize,
) -> Result<tiny_skia::Rect, RenderError> {
    if !rect.x.is_finite()
        || !rect.y.is_finite()
        || !rect.width.is_finite()
        || !rect.height.is_finite()
        || rect.width <= 0.0
        || rect.height <= 0.0
    {
        return Err(RenderError::InvalidCommand {
            index,
            reason: "rectangle must have finite coordinates and positive dimensions",
        });
    }

    tiny_skia::Rect::from_xywh(
        rect.x * scale_factor,
        rect.y * scale_factor,
        rect.width * scale_factor,
        rect.height * scale_factor,
    )
    .ok_or(RenderError::InvalidCommand {
        index,
        reason: "scaled rectangle is outside the supported range",
    })?;
    tiny_skia::Rect::from_xywh(rect.x, rect.y, rect.width, rect.height).ok_or(
        RenderError::InvalidCommand {
            index,
            reason: "rectangle is outside the supported range",
        },
    )
}

fn checked_stroke(width: f32, index: usize) -> Result<Stroke, RenderError> {
    if !width.is_finite() || width <= 0.0 {
        return Err(RenderError::InvalidCommand {
            index,
            reason: "stroke width must be finite and positive",
        });
    }
    Ok(Stroke {
        width,
        ..Stroke::default()
    })
}

fn rounded_rect_path(
    rect: tiny_skia::Rect,
    radius: f32,
    index: usize,
) -> Result<Path, RenderError> {
    if !radius.is_finite() || radius < 0.0 {
        return Err(RenderError::InvalidCommand {
            index,
            reason: "corner radius must be finite and non-negative",
        });
    }

    let radius = radius.min(rect.width() / 2.0).min(rect.height() / 2.0);
    if radius == 0.0 {
        return Ok(PathBuilder::from_rect(rect));
    }

    let x = rect.left();
    let y = rect.top();
    let right = rect.right();
    let bottom = rect.bottom();
    let curve = radius * 0.552_284_8;
    let mut path = PathBuilder::new();
    path.move_to(x + radius, y);
    path.line_to(right - radius, y);
    path.cubic_to(
        right - radius + curve,
        y,
        right,
        y + radius - curve,
        right,
        y + radius,
    );
    path.line_to(right, bottom - radius);
    path.cubic_to(
        right,
        bottom - radius + curve,
        right - radius + curve,
        bottom,
        right - radius,
        bottom,
    );
    path.line_to(x + radius, bottom);
    path.cubic_to(
        x + radius - curve,
        bottom,
        x,
        bottom - radius + curve,
        x,
        bottom - radius,
    );
    path.line_to(x, y + radius);
    path.cubic_to(x, y + radius - curve, x + radius - curve, y, x + radius, y);
    path.close();
    path.finish().ok_or(RenderError::InvalidCommand {
        index,
        reason: "rounded rectangle path could not be created",
    })
}

fn paint_for(color: Color) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(skia_color(color));
    paint.anti_alias = true;
    paint
}

fn skia_color(color: Color) -> SkiaColor {
    SkiaColor::from_rgba8(color.r, color.g, color.b, color.a)
}

fn unpremultiply(red: u8, green: u8, blue: u8, alpha: u8) -> Color {
    if alpha == 0 {
        return Color::default();
    }
    let straight = |channel: u8| {
        ((u16::from(channel) * 255 + u16::from(alpha) / 2) / u16::from(alpha)).min(255) as u8
    };
    Color::new(straight(red), straight(green), straight(blue), alpha)
}

#[cfg(test)]
mod tests {
    use crate::{
        core::{Color, Rect},
        render::{DisplayList, RenderError, RenderTarget, Renderer},
    };

    use super::SoftwareRenderer;

    fn create_target(width: u32, height: u32) -> RenderTarget {
        RenderTarget::new(width, height).unwrap()
    }

    fn assert_color_approx(actual: Color, expected: Color) {
        assert!(actual.r.abs_diff(expected.r) <= 1);
        assert!(actual.g.abs_diff(expected.g) <= 1);
        assert!(actual.b.abs_diff(expected.b) <= 1);
    }

    #[test]
    fn fills_rectangles_and_scales_logical_coordinates() {
        let mut list = DisplayList::new();
        list.clear(Color::rgb(10, 20, 30))
            .fill_rect(Rect::new(1.0, 1.0, 2.0, 2.0), Color::rgb(200, 30, 40));
        let mut target = create_target(8, 8);

        SoftwareRenderer.render(&list, &mut target, 2.0).unwrap();

        assert_eq!(target.pixel(2, 2), Some(Color::rgb(200, 30, 40)));
        assert_eq!(target.pixel(5, 5), Some(Color::rgb(200, 30, 40)));
        assert_eq!(target.pixel(1, 1), Some(Color::rgb(10, 20, 30)));
        assert_eq!(target.pixel(8, 0), None);
    }

    #[test]
    fn rounded_rectangles_and_strokes_are_rasterized() {
        let mut list = DisplayList::new();
        list.fill_rounded_rect(Rect::new(1.0, 1.0, 6.0, 6.0), 2.0, Color::rgb(20, 100, 220))
            .stroke_rect(Rect::new(0.5, 0.5, 7.0, 7.0), Color::rgb(250, 20, 10), 1.0);
        let mut target = create_target(8, 8);

        SoftwareRenderer.render(&list, &mut target, 1.0).unwrap();

        assert_eq!(target.pixel(3, 3), Some(Color::rgb(20, 100, 220)));
        let edge = target.pixel(0, 0).unwrap();
        assert_color_approx(edge, Color::rgb(250, 20, 10));
        assert!(edge.a > 0);

        let mut rounded_stroke = DisplayList::new();
        rounded_stroke.stroke_rounded_rect(
            Rect::new(1.0, 1.0, 6.0, 6.0),
            2.0,
            Color::rgb(20, 220, 100),
            1.0,
        );
        let mut target = create_target(8, 8);
        SoftwareRenderer
            .render(&rounded_stroke, &mut target, 1.0)
            .unwrap();
        let rounded_edge = target.pixel(4, 1).unwrap();
        assert_color_approx(rounded_edge, Color::rgb(20, 220, 100));
        assert!(rounded_edge.a > 0);
    }

    #[test]
    fn clip_and_opacity_groups_are_applied() {
        let mut list = DisplayList::new();
        list.push_clip(Rect::new(0.0, 0.0, 2.0, 4.0))
            .push_opacity(0.5)
            .fill_rect(Rect::new(0.0, 0.0, 4.0, 4.0), Color::rgb(200, 40, 20))
            .pop_opacity()
            .pop_clip();
        let mut target = create_target(4, 4);

        SoftwareRenderer.render(&list, &mut target, 1.0).unwrap();

        let inside = target.pixel(0, 0).unwrap();
        assert_color_approx(inside, Color::rgb(200, 40, 20));
        assert!((127..=128).contains(&inside.a));
        assert_eq!(target.pixel(3, 0), Some(Color::default()));
    }

    #[test]
    fn invalid_commands_and_unbalanced_groups_return_errors_without_changing_target() {
        let mut target = create_target(2, 2);
        let mut invalid_geometry = DisplayList::new();
        invalid_geometry.fill_rect(Rect::new(0.0, 0.0, f32::NAN, 1.0), Color::rgb(255, 0, 0));
        assert_eq!(
            SoftwareRenderer.render(&invalid_geometry, &mut target, 1.0),
            Err(RenderError::InvalidCommand {
                index: 0,
                reason: "rectangle must have finite coordinates and positive dimensions",
            })
        );
        assert_eq!(target.pixel(0, 0), Some(Color::default()));

        let mut unbalanced = DisplayList::new();
        unbalanced.push_clip(Rect::new(0.0, 0.0, 1.0, 1.0));
        assert_eq!(
            SoftwareRenderer.render(&unbalanced, &mut target, 1.0),
            Err(RenderError::UnbalancedClip { command_index: 1 })
        );

        let mut unbalanced_opacity = DisplayList::new();
        unbalanced_opacity.push_opacity(0.5);
        assert_eq!(
            SoftwareRenderer.render(&unbalanced_opacity, &mut target, 1.0),
            Err(RenderError::UnbalancedOpacity { command_index: 1 })
        );

        let mut invalid_opacity = DisplayList::new();
        invalid_opacity.push_opacity(1.5).pop_opacity();
        assert_eq!(
            SoftwareRenderer.render(&invalid_opacity, &mut target, 1.0),
            Err(RenderError::InvalidCommand {
                index: 0,
                reason: "opacity must be between zero and one",
            })
        );
    }

    #[test]
    fn rejects_invalid_scale_and_target_dimensions() {
        assert_eq!(
            RenderTarget::new(0, 1).unwrap_err(),
            RenderError::InvalidTargetSize
        );
        let mut target = create_target(1, 1);
        assert_eq!(
            SoftwareRenderer.render(&DisplayList::new(), &mut target, f32::INFINITY),
            Err(RenderError::InvalidScaleFactor)
        );
    }
}
