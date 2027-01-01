//! Text shaping, measurement, and typography.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    thread_local,
};

use cosmic_text::{
    Attrs, Buffer, Ellipsize, EllipsizeHeightLimit, FontSystem, Metrics, Shaping, SwashCache,
    fontdb::{Family, Weight},
};

use crate::{
    core::{Color, Rect, Size, Widget},
    layout::BoxConstraints,
    render::DisplayList,
    style::{TextStyle, TextStyled},
    theme::Theme,
};

thread_local! {
    static TEXT_CONTEXT: RefCell<Option<TextContext>> = const { RefCell::new(None) };
    static SHAPING_COUNT: Cell<u64> = const { Cell::new(0) };
}

/// Entries kept per cache generation (so at most twice this many are retained).
const CACHE_GENERATION_CAPACITY: usize = 512;

/// Returns how many times text has been shaped on this thread.
///
/// Intended for tests and profiling: repeated layout and paint of unchanged text must not
/// increase it (shaped layouts are cached).
pub fn shaping_count() -> u64 {
    SHAPING_COUNT.with(Cell::get)
}

/// Registers a font so `Text` can use it through `font_family(<asset family name>)`.
///
/// Clears cached layouts because font availability changed. Font matching is strict about
/// weight: request the weight the registered face actually has (for example
/// `TextWeight::Medium` for a Medium face).
///
/// # Errors
///
/// Returns the error reported by [`FontAsset::register`](crate::assets::FontAsset::register).
pub fn register_font(font: &crate::assets::FontAsset) -> Result<(), crate::assets::AssetError> {
    with_text_context(|context| {
        // Rebuild the font system so every internal font index sees the new face.
        let locale = context.font_system.locale().to_owned();
        let mut database = std::mem::take(context.font_system.db_mut());
        let result = font.register(&mut database);
        context.font_system = FontSystem::new_with_locale_and_db(locale, database);
        context.clear_caches();
        result
    })
}

/// Everything that influences how a string shapes, as a hashable key.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct ShapeKey {
    text: String,
    family: Option<String>,
    font_size: u32,
    line_height: u32,
    weight: u16,
    letter_spacing: u32,
    align: u8,
    wrap: u8,
    max_lines: Option<usize>,
    width: Option<u32>,
    height: Option<u32>,
    scale: u32,
}

impl ShapeKey {
    fn new(
        command: &TextCommand,
        width: Option<f32>,
        height: Option<f32>,
        scale_factor: f32,
    ) -> Self {
        Self {
            text: command.text.clone(),
            family: command.font_family.clone(),
            font_size: command.font_size.to_bits(),
            line_height: command.line_height.to_bits(),
            weight: font_weight(command.weight).0,
            letter_spacing: command.letter_spacing.to_bits(),
            align: command.align as u8,
            wrap: command.wrap as u8,
            max_lines: command.max_lines,
            width: width.map(f32::to_bits),
            height: height.map(f32::to_bits),
            scale: scale_factor.to_bits(),
        }
    }
}

/// A two-generation cache: recent entries survive one rotation, so working sets that fit in
/// one generation never evict each other (an inexpensive approximation of LRU).
struct GenerationalCache<V> {
    current: HashMap<ShapeKey, V>,
    previous: HashMap<ShapeKey, V>,
}

impl<V> GenerationalCache<V> {
    fn new() -> Self {
        Self {
            current: HashMap::new(),
            previous: HashMap::new(),
        }
    }

    fn take(&mut self, key: &ShapeKey) -> Option<V> {
        self.current
            .remove(key)
            .or_else(|| self.previous.remove(key))
    }

    fn put(&mut self, key: ShapeKey, value: V) {
        if self.current.len() >= CACHE_GENERATION_CAPACITY {
            self.previous = std::mem::take(&mut self.current);
        }
        self.current.insert(key, value);
    }

    fn clear(&mut self) {
        self.current.clear();
        self.previous.clear();
    }
}

/// Horizontal alignment for text lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextAlign {
    /// Aligns text to the start of the line.
    #[default]
    Left,
    /// Centers text within the line.
    Center,
    /// Aligns text to the end of the line.
    Right,
    /// Expands spaces so the line fills its available width.
    Justified,
    /// Aligns text according to its writing direction.
    End,
}

/// Font weight used by a text run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextWeight {
    /// Regular weight.
    #[default]
    Normal,
    /// Medium weight.
    Medium,
    /// Semibold weight.
    SemiBold,
    /// Bold weight.
    Bold,
}

/// Line wrapping behavior.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextWrap {
    /// Keeps each paragraph on one line.
    None,
    /// Wraps only at word boundaries.
    Word,
    /// Wraps at word boundaries, then at glyph boundaries when necessary.
    #[default]
    WordOrGlyph,
    /// Wraps at glyph boundaries.
    Glyph,
}

/// A text command recorded in a [`DisplayList`].
#[derive(Clone, Debug, PartialEq)]
pub struct TextCommand {
    text: String,
    bounds: Rect,
    color: Color,
    font_family: Option<String>,
    font_size: f32,
    line_height: f32,
    weight: TextWeight,
    letter_spacing: f32,
    align: TextAlign,
    wrap: TextWrap,
    max_lines: Option<usize>,
}

impl TextCommand {
    /// Creates a text command at the given logical-pixel bounds.
    pub fn new(text: impl Into<String>, bounds: Rect) -> Self {
        Self {
            text: text.into(),
            bounds,
            color: Color::rgb(0, 0, 0),
            font_family: None,
            font_size: 14.0,
            line_height: 20.0,
            weight: TextWeight::Normal,
            letter_spacing: 0.0,
            align: TextAlign::Left,
            wrap: TextWrap::WordOrGlyph,
            max_lines: None,
        }
    }

    /// Sets the text color.
    pub fn color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    /// Sets the font family name.
    pub fn font_family(mut self, family: impl Into<String>) -> Self {
        self.font_family = Some(family.into());
        self
    }

    /// Sets the font size in logical pixels.
    pub fn font_size(mut self, font_size: f32) -> Self {
        self.font_size = positive_metric(font_size, 14.0);
        self
    }

    /// Sets the line height in logical pixels.
    pub fn line_height(mut self, line_height: f32) -> Self {
        self.line_height = positive_metric(line_height, 20.0);
        self
    }

    /// Sets the font weight.
    pub fn weight(mut self, weight: TextWeight) -> Self {
        self.weight = weight;
        self
    }

    /// Sets letter spacing in em units.
    pub fn letter_spacing(mut self, letter_spacing: f32) -> Self {
        self.letter_spacing = if letter_spacing.is_finite() {
            letter_spacing
        } else {
            0.0
        };
        self
    }

    /// Sets horizontal line alignment.
    pub fn align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    /// Sets line wrapping behavior.
    pub fn wrap(mut self, wrap: TextWrap) -> Self {
        self.wrap = wrap;
        self
    }

    /// Limits visible lines and adds an ellipsis when text is truncated.
    pub fn max_lines(mut self, max_lines: usize) -> Self {
        self.max_lines = Some(max_lines.max(1));
        self
    }

    /// Returns the text content.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Returns the command bounds.
    pub fn bounds(&self) -> Rect {
        self.bounds
    }

    /// Returns the text color.
    pub fn color_value(&self) -> Color {
        self.color
    }

    /// Returns the font family override, if one was set.
    pub fn font_family_name(&self) -> Option<&str> {
        self.font_family.as_deref()
    }

    /// Returns the font size in logical pixels.
    pub fn font_size_value(&self) -> f32 {
        self.font_size
    }

    /// Returns the line height in logical pixels.
    pub fn line_height_value(&self) -> f32 {
        self.line_height
    }

    /// Returns the font weight.
    pub fn weight_value(&self) -> TextWeight {
        self.weight
    }

    /// Returns letter spacing in em units.
    pub fn letter_spacing_value(&self) -> f32 {
        self.letter_spacing
    }

    /// Returns the horizontal line alignment.
    pub fn align_value(&self) -> TextAlign {
        self.align
    }

    /// Returns the line wrapping behavior.
    pub fn wrap_value(&self) -> TextWrap {
        self.wrap
    }

    /// Returns the visible line limit, if one was set.
    pub fn max_lines_value(&self) -> Option<usize> {
        self.max_lines
    }

    fn measure(&self, constraints: BoxConstraints, context: &mut TextContext) -> Size {
        let max_width = finite_dimension(constraints.max.width);
        let max_height = finite_dimension(constraints.max.height);
        let key = ShapeKey::new(self, max_width, max_height, 1.0);
        let (width, height) = if let Some(size) = context.measured.take(&key) {
            context.measured.put(key, size);
            size
        } else {
            let mut buffer = context.shaped_buffer(self, max_width, max_height, 1.0);
            let mut width: f32 = 0.0;
            let mut height: f32 = 0.0;
            for run in buffer.borrow_with(&mut context.font_system).layout_runs() {
                width = width.max(run.line_w);
                height = height.max(run.line_top + run.line_height);
            }
            context.measured.put(key, (width, height));
            context
                .shaped
                .put(ShapeKey::new(self, max_width, max_height, 1.0), buffer);
            (width, height)
        };
        constraints.constrain(Size::new(width, height))
    }
}

/// A widget that displays a shaped text string.
///
/// ```
/// use shine_gui::prelude::Text;
///
/// let label = Text::new("Hello, Shine!").font_size(18.0);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    command: TextCommand,
    style: TextStyle,
}

impl Text {
    /// Creates text that uses the active theme's typography and text color.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            command: TextCommand::new(text, Rect::default()),
            style: TextStyle::default(),
        }
    }

    /// Sets the text color.
    pub fn color(mut self, color: Color) -> Self {
        self.style.color = Some(color);
        self
    }

    /// Sets the font family name.
    pub fn font_family(mut self, family: impl Into<String>) -> Self {
        self.style.font_family = Some(family.into());
        self
    }

    /// Sets the font size in logical pixels.
    pub fn font_size(mut self, font_size: f32) -> Self {
        self.style.font_size = Some(positive_metric(font_size, 14.0));
        self
    }

    /// Sets the line height in logical pixels.
    pub fn line_height(mut self, line_height: f32) -> Self {
        self.style.line_height = Some(positive_metric(line_height, 20.0));
        self
    }

    /// Sets the font weight.
    pub fn weight(mut self, weight: TextWeight) -> Self {
        self.style.weight = Some(weight);
        self
    }

    /// Sets letter spacing in em units.
    pub fn letter_spacing(mut self, letter_spacing: f32) -> Self {
        self.style.letter_spacing = Some(if letter_spacing.is_finite() {
            letter_spacing
        } else {
            0.0
        });
        self
    }

    /// Sets horizontal line alignment.
    pub fn align(mut self, align: TextAlign) -> Self {
        self.style.align = Some(align);
        self
    }

    /// Sets line wrapping behavior.
    pub fn wrap(mut self, wrap: TextWrap) -> Self {
        self.style.wrap = Some(wrap);
        self
    }

    /// Limits visible lines and adds an ellipsis when text is truncated.
    pub fn max_lines(mut self, max_lines: usize) -> Self {
        self.style.max_lines = Some(max_lines.max(1));
        self
    }

    fn command(&self, bounds: Rect, theme: &Theme) -> TextCommand {
        let typography = theme.typography();
        let mut command = self.command.clone();
        command.bounds = bounds;
        command.color = self.style.color.unwrap_or(theme.colors().text);
        command.font_family = self
            .style
            .font_family
            .clone()
            .or_else(|| typography.font_family.clone());
        command.font_size = self.style.font_size.unwrap_or(typography.font_size);
        command.line_height = self.style.line_height.unwrap_or(typography.line_height);
        command.weight = self.style.weight.unwrap_or(typography.weight);
        command.letter_spacing = self.style.letter_spacing.unwrap_or(0.0);
        command.align = self.style.align.unwrap_or_default();
        command.wrap = self.style.wrap.unwrap_or_default();
        command.max_lines = self.style.max_lines;
        command
    }
}

impl TextStyled for Text {
    fn text_style_mut(&mut self) -> &mut TextStyle {
        &mut self.style
    }
}

impl Widget for Text {
    fn layout(&self, constraints: BoxConstraints) -> Size {
        let command = self.command(Rect::default(), &Theme::current());
        with_text_context(|context| command.measure(constraints, context))
    }

    fn paint(&self, bounds: Rect, display_list: &mut DisplayList) {
        display_list.draw_text(self.command(bounds, &Theme::current()));
    }
}

pub(crate) fn rasterize(
    command: &TextCommand,
    scale_factor: f32,
    mut callback: impl FnMut(i32, i32, u32, u32, Color),
) -> Result<(), &'static str> {
    let font_size = command.font_size * scale_factor;
    let line_height = command.line_height * scale_factor;
    let width = command.bounds.width * scale_factor;
    let height = command.bounds.height * scale_factor;
    if !font_size.is_finite()
        || font_size <= 0.0
        || !line_height.is_finite()
        || line_height <= 0.0
        || !width.is_finite()
        || !height.is_finite()
    {
        return Err("scaled text dimensions are outside the supported range");
    }

    with_text_context(|context| {
        let key = ShapeKey::new(
            command,
            Some(command.bounds.width),
            Some(command.bounds.height),
            scale_factor,
        );
        let mut buffer = match context.shaped.take(&key) {
            Some(buffer) => buffer,
            None => create_buffer(
                &mut context.font_system,
                command,
                Some(command.bounds.width),
                Some(command.bounds.height),
                scale_factor,
            ),
        };
        let text_color = cosmic_text::Color::rgba(
            command.color.r,
            command.color.g,
            command.color.b,
            command.color.a,
        );
        buffer.borrow_with(&mut context.font_system).draw(
            &mut context.swash_cache,
            text_color,
            |x, y, width, height, color| {
                let (r, g, b, a) = color.as_rgba_tuple();
                callback(x, y, width, height, Color::new(r, g, b, a));
            },
        );
        context.shaped.put(key, buffer);
    });
    Ok(())
}

fn create_buffer(
    font_system: &mut FontSystem,
    command: &TextCommand,
    width: Option<f32>,
    height: Option<f32>,
    scale_factor: f32,
) -> Buffer {
    SHAPING_COUNT.with(|count| count.set(count.get() + 1));
    let metrics = Metrics::new(
        command.font_size * scale_factor,
        command.line_height * scale_factor,
    );
    let mut buffer = Buffer::new(font_system, metrics);
    let mut attrs = Attrs::new()
        .weight(font_weight(command.weight))
        .letter_spacing(command.letter_spacing);
    if let Some(family) = command.font_family.as_deref() {
        attrs = attrs.family(Family::Name(family));
    }

    let alignment = match command.align {
        TextAlign::Left => Some(cosmic_text::Align::Left),
        TextAlign::Center => Some(cosmic_text::Align::Center),
        TextAlign::Right => Some(cosmic_text::Align::Right),
        TextAlign::Justified => Some(cosmic_text::Align::Justified),
        TextAlign::End => Some(cosmic_text::Align::End),
    };
    let wrap = match command.wrap {
        TextWrap::None => cosmic_text::Wrap::None,
        TextWrap::Word => cosmic_text::Wrap::Word,
        TextWrap::WordOrGlyph => cosmic_text::Wrap::WordOrGlyph,
        TextWrap::Glyph => cosmic_text::Wrap::Glyph,
    };
    let ellipsize = command.max_lines.map_or(Ellipsize::None, |max_lines| {
        Ellipsize::End(EllipsizeHeightLimit::Lines(max_lines))
    });

    {
        let mut buffer_with_system = buffer.borrow_with(font_system);
        buffer_with_system.set_wrap(wrap);
        buffer_with_system.set_ellipsize(ellipsize);
        buffer_with_system.set_size(
            width.map(|value| value * scale_factor),
            height.map(|value| value * scale_factor),
        );
        buffer_with_system.set_text(&command.text, &attrs, Shaping::Advanced, alignment);
    }
    buffer
}

fn font_weight(weight: TextWeight) -> Weight {
    Weight(match weight {
        TextWeight::Normal => 400,
        TextWeight::Medium => 500,
        TextWeight::SemiBold => 600,
        TextWeight::Bold => 700,
    })
}

fn finite_dimension(value: f32) -> Option<f32> {
    value.is_finite().then_some(value)
}

fn positive_metric(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        fallback
    }
}

struct TextContext {
    font_system: FontSystem,
    swash_cache: SwashCache,
    /// Unconstrained content sizes by layout input.
    measured: GenerationalCache<(f32, f32)>,
    /// Shaped buffers, reused by layout-then-paint of the same text.
    shaped: GenerationalCache<Buffer>,
}

impl TextContext {
    fn new() -> Self {
        Self {
            font_system: FontSystem::new(),
            swash_cache: SwashCache::new(),
            measured: GenerationalCache::new(),
            shaped: GenerationalCache::new(),
        }
    }

    fn clear_caches(&mut self) {
        self.measured.clear();
        self.shaped.clear();
    }

    fn shaped_buffer(
        &mut self,
        command: &TextCommand,
        width: Option<f32>,
        height: Option<f32>,
        scale_factor: f32,
    ) -> Buffer {
        create_buffer(&mut self.font_system, command, width, height, scale_factor)
    }
}

fn with_text_context<R>(run: impl FnOnce(&mut TextContext) -> R) -> R {
    TEXT_CONTEXT.with(|context| {
        let mut context = context.borrow_mut();
        run(context.get_or_insert_with(TextContext::new))
    })
}

#[cfg(test)]
mod tests {
    use cosmic_text::{FontSystem, fontdb::Database};

    use crate::{
        core::{Color, Rect, Size, Widget},
        layout::BoxConstraints,
        render::{RenderTarget, Renderer, SoftwareRenderer},
        theme::Theme,
    };

    use super::{
        GenerationalCache, TEXT_CONTEXT, Text, TextAlign, TextCommand, TextContext, TextWeight,
        TextWrap, create_buffer, register_font, shaping_count, with_text_context,
    };

    #[test]
    fn layout_uses_font_metrics_and_wraps_within_constraints() {
        with_test_context(|| {
            let text = Text::new("Latin kirill")
                .font_family("Fira Mono")
                .font_size(12.0)
                .line_height(16.0);
            let natural = text.layout(BoxConstraints::unbounded());
            let larger = text
                .clone()
                .font_size(24.0)
                .layout(BoxConstraints::unbounded());
            let wrapped = text.layout(BoxConstraints::loose(Size::new(24.0, 100.0)));

            assert!(natural.width > 0.0);
            assert!(larger.width > natural.width);
            assert!(wrapped.height > 16.0);
            assert!(wrapped.width <= 24.0);
        });
    }

    #[test]
    fn text_rasterizes_latin_and_cyrillic_to_the_display_list() {
        with_test_context(|| {
            let content = "Hello, Мир!";
            let text = Text::new(content)
                .font_family("Fira Mono")
                .font_size(18.0)
                .line_height(24.0)
                .weight(TextWeight::Medium)
                .letter_spacing(0.02)
                .align(TextAlign::Center)
                .wrap(TextWrap::WordOrGlyph)
                .color(Color::rgb(30, 60, 90));
            let cyrillic = content.find("Мир").unwrap();
            let cyrillic_end = cyrillic + "Мир".len();
            let has_cyrillic_glyphs = with_text_context(|context| {
                let command = text.command(Rect::default(), &Theme::current());
                let mut buffer = create_buffer(&mut context.font_system, &command, None, None, 1.0);
                buffer
                    .borrow_with(&mut context.font_system)
                    .layout_runs()
                    .any(|run| {
                        run.glyphs
                            .iter()
                            .any(|glyph| glyph.start < cyrillic_end && glyph.end > cyrillic)
                    })
            });
            assert!(has_cyrillic_glyphs);

            let mut display_list = crate::render::DisplayList::new();
            let bounds = Rect::new(0.0, 0.0, 180.0, 40.0);
            text.paint(bounds, &mut display_list);
            assert!(matches!(
                display_list.commands(),
                [crate::render::DrawCommand::Text(command)]
                    if command.text() == content && command.bounds() == bounds
            ));

            let mut renderer = SoftwareRenderer;
            let mut target = RenderTarget::new(180, 40).unwrap();
            renderer.render(&display_list, &mut target, 1.0).unwrap();

            assert!(target.pixels().iter().any(|pixel| pixel.a > 0));
            assert!(
                target.pixels().iter().any(|pixel| {
                    pixel.r == 30 && pixel.g == 60 && pixel.b == 90 && pixel.a > 0
                })
            );

            let mut scaled_target = RenderTarget::new(360, 80).unwrap();
            renderer
                .render(&display_list, &mut scaled_target, 2.0)
                .unwrap();
            assert!(scaled_target.pixels().iter().any(|pixel| pixel.a > 0));
        });
    }

    #[test]
    fn max_lines_limits_layout_and_emits_ellipsis() {
        with_test_context(|| {
            let text = Text::new("one two three four five")
                .font_family("Fira Mono")
                .font_size(12.0)
                .line_height(16.0)
                .max_lines(1);
            let size = text.layout(BoxConstraints::loose(Size::new(40.0, 80.0)));
            let has_ellipsis = with_text_context(|context| {
                let command = text.command(Rect::default(), &Theme::current());
                let mut buffer = create_buffer(
                    &mut context.font_system,
                    &command,
                    Some(40.0),
                    Some(80.0),
                    1.0,
                );
                buffer
                    .borrow_with(&mut context.font_system)
                    .layout_runs()
                    .any(|run| run.glyphs.iter().any(|glyph| glyph.start == glyph.end))
            });

            assert!(size.height <= 16.0);
            assert!(has_ellipsis);
        });
    }

    #[test]
    fn active_theme_changes_defaults_while_explicit_text_color_wins() {
        with_test_context(|| {
            let themed = Text::new("theme");
            let explicit = Text::new("override").color(Color::rgb(1, 2, 3));
            let light = Theme::light();
            let dark = Theme::dark();
            let mut light_list = crate::render::DisplayList::new();
            light.with(|| themed.paint(Rect::new(0.0, 0.0, 80.0, 24.0), &mut light_list));
            let mut dark_list = crate::render::DisplayList::new();
            dark.with(|| themed.paint(Rect::new(0.0, 0.0, 80.0, 24.0), &mut dark_list));
            let mut override_list = crate::render::DisplayList::new();
            dark.with(|| explicit.paint(Rect::new(0.0, 0.0, 80.0, 24.0), &mut override_list));

            let color = |list: &crate::render::DisplayList| match &list.commands()[0] {
                crate::render::DrawCommand::Text(command) => command.color_value(),
                _ => panic!("text widget should record a text command"),
            };
            assert_ne!(color(&light_list), color(&dark_list));
            assert_eq!(color(&override_list), Color::rgb(1, 2, 3));
        });
    }

    #[test]
    fn active_theme_changes_text_layout_unless_font_size_is_explicit() {
        with_test_context(|| {
            let text = Text::new("theme");
            let explicit = Text::new("theme").font_size(14.0);
            let small = Theme::new(
                crate::theme::ThemeColors::light(),
                crate::theme::ThemeTypography::new(
                    10.0,
                    12.0,
                    TextWeight::Normal,
                    Some("Fira Mono".into()),
                ),
            );
            let large = Theme::new(
                crate::theme::ThemeColors::light(),
                crate::theme::ThemeTypography::new(
                    20.0,
                    24.0,
                    TextWeight::Normal,
                    Some("Fira Mono".into()),
                ),
            );

            let small_size = small.with(|| text.layout(BoxConstraints::unbounded()));
            let large_size = large.with(|| text.layout(BoxConstraints::unbounded()));
            let explicit_small = small.with(|| explicit.layout(BoxConstraints::unbounded()));
            let explicit_large = large.with(|| explicit.layout(BoxConstraints::unbounded()));

            assert!(large_size.width > small_size.width);
            assert_eq!(explicit_small.width, explicit_large.width);
            assert_ne!(explicit_small.height, explicit_large.height);
        });
    }

    #[test]
    fn text_respects_clip_and_opacity_groups() {
        with_test_context(|| {
            let text = Text::new("Shine")
                .font_family("Fira Mono")
                .font_size(18.0)
                .line_height(24.0);
            let mut display_list = crate::render::DisplayList::new();
            display_list
                .push_clip(Rect::new(0.0, 0.0, 45.0, 32.0))
                .push_opacity(0.5);
            text.paint(Rect::new(0.0, 0.0, 160.0, 32.0), &mut display_list);
            display_list.pop_opacity().pop_clip();

            let mut renderer = SoftwareRenderer;
            let mut target = RenderTarget::new(160, 32).unwrap();
            renderer.render(&display_list, &mut target, 1.0).unwrap();

            assert!(target.pixels().iter().any(|pixel| pixel.a > 0));
            for (index, pixel) in target.pixels().iter().enumerate() {
                let x = index as u32 % target.width();
                if x >= 45 {
                    assert_eq!(pixel.a, 0);
                }
                assert!(pixel.a <= 128);
            }
        });
    }

    #[test]
    fn repeated_layout_and_paint_of_unchanged_text_shapes_once() {
        with_test_context(|| {
            let text = Text::new("cached text").font_size(16.0);
            let constraints = BoxConstraints::loose(Size::new(300.0, 100.0));
            let first = text.layout(constraints);
            let after_first = shaping_count();
            for _ in 0..20 {
                assert_eq!(text.layout(constraints), first);
            }
            assert_eq!(
                shaping_count(),
                after_first,
                "layout reuses the cached measurement"
            );
        });
    }

    #[test]
    fn rasterizing_the_same_text_reuses_the_shaped_buffer() {
        with_test_context(|| {
            let command = TextCommand::new("paint me", Rect::new(0.0, 0.0, 200.0, 40.0));
            super::rasterize(&command, 1.0, |_, _, _, _, _| {}).unwrap();
            let after_first = shaping_count();
            for _ in 0..10 {
                super::rasterize(&command, 1.0, |_, _, _, _, _| {}).unwrap();
            }
            assert_eq!(shaping_count(), after_first);
        });
    }

    #[test]
    fn registered_fonts_are_usable_by_family_name() {
        let font = crate::assets::FontAsset::new(
            include_bytes!("../tests/fonts/FiraMono-Medium.ttf").to_vec(),
            "Fira Mono",
        );
        register_font(&font).expect("font registers");
        let constraints = BoxConstraints::loose(Size::new(1000.0, 100.0));
        let narrow = Text::new("iiii")
            .font_family("Fira Mono")
            .weight(TextWeight::Medium)
            .layout(constraints);
        let wide = Text::new("WWWW")
            .font_family("Fira Mono")
            .weight(TextWeight::Medium)
            .layout(constraints);
        assert_eq!(
            narrow.width, wide.width,
            "a monospace family gives equal advances"
        );
    }

    fn with_test_context(run: impl FnOnce()) {
        let test_context = TextContext {
            font_system: test_font_system(),
            swash_cache: cosmic_text::SwashCache::new(),
            measured: GenerationalCache::new(),
            shaped: GenerationalCache::new(),
        };
        let previous = TEXT_CONTEXT.with(|context| context.borrow_mut().replace(test_context));
        let guard = ContextGuard(previous);
        run();
        drop(guard);
    }

    fn test_font_system() -> FontSystem {
        let mut database = Database::new();
        database.load_font_data(include_bytes!("../tests/fonts/FiraMono-Medium.ttf").to_vec());
        database.set_sans_serif_family("Fira Mono");
        database.set_monospace_family("Fira Mono");
        FontSystem::new_with_locale_and_db("en-US".to_owned(), database)
    }

    struct ContextGuard(Option<TextContext>);

    impl Drop for ContextGuard {
        fn drop(&mut self) {
            TEXT_CONTEXT.with(|context| {
                *context.borrow_mut() = self.0.take();
            });
        }
    }
}
