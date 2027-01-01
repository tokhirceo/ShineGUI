//! Basic widgets that size or position a single child.

use std::{cell::RefCell, rc::Rc};

use crate::{
    core::{Child, ChildBuilder, Offset, Rect, Size, Widget, widget::SharedWidget},
    layout::BoxConstraints,
    render::DisplayList,
    style::{Border, BoxStyle, EdgeInsets, Styled},
    theme::Theme,
};

/// A widget that optionally sets its own width and height.
#[derive(Default)]
pub struct Container {
    child: Option<Rc<RefCell<Box<dyn Widget>>>>,
    child_builder: Option<ChildBuilder>,
    style: BoxStyle,
}

impl Container {
    /// Creates a container with no child or explicit dimensions.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the configured box style.
    pub fn box_style(&self) -> &BoxStyle {
        &self.style
    }

    /// Sets the container's child widget.
    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.child = Some(Rc::new(RefCell::new(Box::new(child))));
        self.child_builder = None;
        self
    }

    /// Sets a factory that creates a fresh child description for the container.
    pub fn child_builder<W, F>(mut self, builder: F) -> Self
    where
        W: Widget + 'static,
        F: Fn() -> W + 'static,
    {
        self.child = None;
        self.child_builder = Some(ChildBuilder::new(builder));
        self
    }

    /// Sets the preferred width in logical pixels.
    pub fn width(mut self, width: f32) -> Self {
        self.style.width = Some(valid_dimension(width));
        self
    }

    /// Sets the preferred height in logical pixels.
    pub fn height(mut self, height: f32) -> Self {
        self.style.height = Some(valid_dimension(height));
        self
    }
}

impl Widget for Container {
    fn children(&self) -> Vec<Child> {
        child_descriptions(&self.child, &self.child_builder)
    }

    fn layout(&self, constraints: BoxConstraints) -> Size {
        let margin = self.style.margin.unwrap_or(EdgeInsets::ZERO);
        let padding = self.style.padding.unwrap_or(EdgeInsets::ZERO);
        let border_insets = EdgeInsets::all(
            self.style
                .border
                .map_or(0.0, |border| border.width.max(0.0)),
        );
        let content_insets = add_insets(padding, border_insets);
        let outer_constraints = constraints.deflate(margin);
        let box_constraints = outer_constraints.tighten(self.style.width, self.style.height);
        let content_constraints = box_constraints.deflate(content_insets);
        let content_size = child_layout(&self.child, &self.child_builder, content_constraints);
        let box_size = box_constraints.constrain(Size::new(
            content_size.width + content_insets.horizontal(),
            content_size.height + content_insets.vertical(),
        ));
        constraints.constrain(Size::new(
            box_size.width + margin.horizontal(),
            box_size.height + margin.vertical(),
        ))
    }

    fn child_constraints(&self, _index: usize, constraints: BoxConstraints) -> BoxConstraints {
        let margin = self.style.margin.unwrap_or(EdgeInsets::ZERO);
        let padding = self.style.padding.unwrap_or(EdgeInsets::ZERO);
        let border_insets = EdgeInsets::all(
            self.style
                .border
                .map_or(0.0, |border| border.width.max(0.0)),
        );
        constraints
            .deflate(margin)
            .tighten(self.style.width, self.style.height)
            .deflate(add_insets(padding, border_insets))
    }

    fn child_offset(&self, index: usize, parent: Size, child: Size) -> Offset {
        if index != 0 || !has_child(&self.child, &self.child_builder) {
            return Offset::default();
        }
        let margin = self.style.margin.unwrap_or(EdgeInsets::ZERO);
        let padding = self.style.padding.unwrap_or(EdgeInsets::ZERO);
        let border_width = self
            .style
            .border
            .map_or(0.0, |border| border.width.max(0.0));
        let left = margin.left + padding.left + border_width;
        let top = margin.top + padding.top + border_width;
        let free_width = (parent.width
            - margin.horizontal()
            - padding.horizontal()
            - 2.0 * border_width
            - child.width)
            .max(0.0);
        let free_height = (parent.height
            - margin.vertical()
            - padding.vertical()
            - 2.0 * border_width
            - child.height)
            .max(0.0);
        let alignment = self.style.alignment.unwrap_or(Offset::new(-1.0, -1.0));
        Offset::new(
            left + free_width * (alignment.x + 1.0) / 2.0,
            top + free_height * (alignment.y + 1.0) / 2.0,
        )
    }

    fn paint(&self, bounds: Rect, display_list: &mut DisplayList) {
        // An empty box paints nothing (the renderer rejects zero-sized rectangles).
        if !(bounds.width > 0.0 && bounds.height > 0.0) {
            return;
        }
        if self.style.visible == Some(false) {
            return;
        }
        let theme = Theme::current();
        let background = self.style.background.unwrap_or(theme.colors().surface);
        let radius = self.style.border_radius.unwrap_or(0.0);
        let opacity = self.style.opacity.unwrap_or(1.0);
        let border = self
            .style
            .border
            .unwrap_or(Border::new(theme.colors().border, 0.0));

        if opacity < 1.0 {
            display_list.push_opacity(opacity);
        }
        display_list.fill_rounded_rect(bounds, radius, background);
        if border.width > 0.0 {
            display_list.stroke_rounded_rect(bounds, radius, border.color, border.width);
        }
        if opacity < 1.0 {
            display_list.pop_opacity();
        }
    }
}

impl Styled for Container {
    fn box_style_mut(&mut self) -> &mut BoxStyle {
        &mut self.style
    }
}

/// A surface container with standard card padding and rounded corners.
pub struct Card {
    container: Container,
}

impl Card {
    /// Creates a card with default padding and corner radius.
    pub fn new() -> Self {
        Self {
            container: Container::new()
                .padding(EdgeInsets::all(16.0))
                .border_radius(8.0),
        }
    }

    /// Sets the card's child widget.
    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.container = self.container.child(child);
        self
    }

    /// Sets a factory that creates a fresh child description for the card.
    pub fn child_builder<W, F>(mut self, builder: F) -> Self
    where
        W: Widget + 'static,
        F: Fn() -> W + 'static,
    {
        self.container = self.container.child_builder(builder);
        self
    }
}

impl Default for Card {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Card {
    fn children(&self) -> Vec<Child> {
        self.container.children()
    }

    fn layout(&self, constraints: BoxConstraints) -> Size {
        self.container.layout(constraints)
    }

    fn child_constraints(&self, index: usize, constraints: BoxConstraints) -> BoxConstraints {
        self.container.child_constraints(index, constraints)
    }

    fn child_offset(&self, index: usize, parent: Size, child: Size) -> Offset {
        self.container.child_offset(index, parent, child)
    }

    fn paint(&self, bounds: Rect, display_list: &mut DisplayList) {
        self.container.paint(bounds, display_list);
    }
}

impl Styled for Card {
    fn box_style_mut(&mut self) -> &mut BoxStyle {
        self.container.box_style_mut()
    }
}

fn valid_dimension(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

fn add_insets(left: EdgeInsets, right: EdgeInsets) -> EdgeInsets {
    EdgeInsets::only(
        left.top + right.top,
        left.right + right.right,
        left.bottom + right.bottom,
        left.left + right.left,
    )
}
/// Adds fixed insets around its child.
pub struct Padding {
    padding: EdgeInsets,
    child: Option<Rc<RefCell<Box<dyn Widget>>>>,
    child_builder: Option<ChildBuilder>,
}

impl Padding {
    /// Creates padding with the given per-edge insets.
    pub fn new(padding: EdgeInsets) -> Self {
        Self {
            padding,
            child: None,
            child_builder: None,
        }
    }

    /// Sets the padded child widget.
    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.child = Some(Rc::new(RefCell::new(Box::new(child))));
        self.child_builder = None;
        self
    }

    /// Sets a factory that creates a fresh padded child description.
    pub fn child_builder<W, F>(mut self, builder: F) -> Self
    where
        W: Widget + 'static,
        F: Fn() -> W + 'static,
    {
        self.child = None;
        self.child_builder = Some(ChildBuilder::new(builder));
        self
    }

    /// Returns the configured insets.
    pub fn insets(&self) -> EdgeInsets {
        self.padding
    }
}

impl Widget for Padding {
    fn children(&self) -> Vec<Child> {
        child_descriptions(&self.child, &self.child_builder)
    }

    fn layout(&self, constraints: BoxConstraints) -> Size {
        let child_constraints = constraints.deflate(self.padding);
        let child_size = child_layout(&self.child, &self.child_builder, child_constraints);
        constraints.constrain(Size::new(
            child_size.width + self.padding.horizontal(),
            child_size.height + self.padding.vertical(),
        ))
    }

    fn child_constraints(&self, _index: usize, constraints: BoxConstraints) -> BoxConstraints {
        constraints.deflate(self.padding)
    }

    fn child_offset(&self, index: usize, _parent: Size, _child: Size) -> Offset {
        if index == 0 && has_child(&self.child, &self.child_builder) {
            Offset::new(self.padding.left, self.padding.top)
        } else {
            Offset::default()
        }
    }
}

/// Positions a child within the available space.
pub struct Align {
    alignment: Offset,
    child: Option<Rc<RefCell<Box<dyn Widget>>>>,
    child_builder: Option<ChildBuilder>,
}

impl Align {
    /// Creates an alignment widget centered by default.
    pub fn new() -> Self {
        Self {
            alignment: Offset::default(),
            child: None,
            child_builder: None,
        }
    }

    /// Sets the alignment, where each axis ranges from `-1.0` to `1.0`.
    ///
    /// `(-1, -1)` aligns to the top-left, `(0, 0)` centers, and `(1, 1)`
    /// aligns to the bottom-right.
    pub fn alignment(mut self, alignment: Offset) -> Self {
        self.alignment = alignment;
        self
    }

    /// Sets the aligned child widget.
    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.child = Some(Rc::new(RefCell::new(Box::new(child))));
        self.child_builder = None;
        self
    }

    /// Sets a factory that creates a fresh aligned child description.
    pub fn child_builder<W, F>(mut self, builder: F) -> Self
    where
        W: Widget + 'static,
        F: Fn() -> W + 'static,
    {
        self.child = None;
        self.child_builder = Some(ChildBuilder::new(builder));
        self
    }

    /// Returns the child's offset within a parent of the given size.
    pub fn child_offset(&self, parent: Size, child: Size) -> Offset {
        Offset::new(
            (parent.width - child.width) * (self.alignment.x + 1.0) / 2.0,
            (parent.height - child.height) * (self.alignment.y + 1.0) / 2.0,
        )
    }
}

impl Default for Align {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Align {
    fn children(&self) -> Vec<Child> {
        child_descriptions(&self.child, &self.child_builder)
    }

    fn layout(&self, constraints: BoxConstraints) -> Size {
        let child_size = child_layout(&self.child, &self.child_builder, constraints.loosen());
        aligned_size(constraints, child_size)
    }

    fn child_constraints(&self, _index: usize, constraints: BoxConstraints) -> BoxConstraints {
        constraints.loosen()
    }

    fn child_offset(&self, index: usize, parent: Size, child: Size) -> Offset {
        if index == 0 && has_child(&self.child, &self.child_builder) {
            self.child_offset(parent, child)
        } else {
            Offset::default()
        }
    }
}

/// Centers a child within the available space.
#[derive(Default)]
pub struct Center {
    child: Option<Rc<RefCell<Box<dyn Widget>>>>,
    child_builder: Option<ChildBuilder>,
}

impl Center {
    /// Creates a center widget.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the centered child widget.
    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.child = Some(Rc::new(RefCell::new(Box::new(child))));
        self.child_builder = None;
        self
    }

    /// Sets a factory that creates a fresh centered child description.
    pub fn child_builder<W, F>(mut self, builder: F) -> Self
    where
        W: Widget + 'static,
        F: Fn() -> W + 'static,
    {
        self.child = None;
        self.child_builder = Some(ChildBuilder::new(builder));
        self
    }

    /// Returns the centered child's offset within its parent.
    pub fn child_offset(&self, parent: Size, child: Size) -> Offset {
        Offset::new(
            (parent.width - child.width) / 2.0,
            (parent.height - child.height) / 2.0,
        )
    }
}

impl Widget for Center {
    fn children(&self) -> Vec<Child> {
        child_descriptions(&self.child, &self.child_builder)
    }

    fn layout(&self, constraints: BoxConstraints) -> Size {
        let child_size = child_layout(&self.child, &self.child_builder, constraints.loosen());
        aligned_size(constraints, child_size)
    }

    fn child_constraints(&self, _index: usize, constraints: BoxConstraints) -> BoxConstraints {
        constraints.loosen()
    }

    fn child_offset(&self, index: usize, parent: Size, child: Size) -> Offset {
        if index == 0 && has_child(&self.child, &self.child_builder) {
            self.child_offset(parent, child)
        } else {
            Offset::default()
        }
    }
}

/// Constrains a child to an optional width and height.
#[derive(Default)]
pub struct SizedBox {
    width: Option<f32>,
    height: Option<f32>,
    child: Option<Rc<RefCell<Box<dyn Widget>>>>,
    child_builder: Option<ChildBuilder>,
}

impl SizedBox {
    /// Creates a sized box without explicit dimensions.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the preferred width in logical pixels.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Sets the preferred height in logical pixels.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// Sets the child widget.
    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.child = Some(Rc::new(RefCell::new(Box::new(child))));
        self.child_builder = None;
        self
    }

    /// Sets a factory that creates a fresh sized-box child description.
    pub fn child_builder<W, F>(mut self, builder: F) -> Self
    where
        W: Widget + 'static,
        F: Fn() -> W + 'static,
    {
        self.child = None;
        self.child_builder = Some(ChildBuilder::new(builder));
        self
    }
}

impl Widget for SizedBox {
    fn children(&self) -> Vec<Child> {
        child_descriptions(&self.child, &self.child_builder)
    }

    fn child_constraints(&self, _index: usize, constraints: BoxConstraints) -> BoxConstraints {
        constraints.tighten(self.width, self.height)
    }

    fn layout(&self, constraints: BoxConstraints) -> Size {
        let constraints = constraints.tighten(self.width, self.height);
        if has_child(&self.child, &self.child_builder) {
            child_layout(&self.child, &self.child_builder, constraints)
        } else {
            constraints.smallest()
        }
    }
}

pub(super) fn child_descriptions(
    child: &Option<Rc<RefCell<Box<dyn Widget>>>>,
    builder: &Option<ChildBuilder>,
) -> Vec<Child> {
    if let Some(builder) = builder {
        vec![builder.build()]
    } else {
        shared_child(child)
    }
}

pub(super) fn child_layout(
    child: &Option<Rc<RefCell<Box<dyn Widget>>>>,
    builder: &Option<ChildBuilder>,
    constraints: BoxConstraints,
) -> Size {
    if let Some(builder) = builder {
        builder.build().layout(constraints)
    } else {
        child
            .as_ref()
            .map_or_else(Size::default, |child| child.borrow().layout(constraints))
    }
}

pub(super) fn has_child(
    child: &Option<Rc<RefCell<Box<dyn Widget>>>>,
    builder: &Option<ChildBuilder>,
) -> bool {
    child.is_some() || builder.is_some()
}

fn shared_child(child: &Option<Rc<RefCell<Box<dyn Widget>>>>) -> Vec<Child> {
    child
        .iter()
        .map(|child| Box::new(SharedWidget::new(Rc::clone(child))) as Child)
        .collect()
}

fn aligned_size(constraints: BoxConstraints, child: Size) -> Size {
    let width = if constraints.has_bounded_width() {
        constraints.max.width
    } else {
        child.width
    };
    let height = if constraints.has_bounded_height() {
        constraints.max.height
    } else {
        child.height
    };
    constraints.constrain(Size::new(width, height))
}

#[cfg(test)]
mod tests {
    use crate::{
        core::{Element, Size, Widget},
        layout::BoxConstraints,
        render::{DisplayList, DrawCommand},
        style::{Border, EdgeInsets, Styled},
        theme::Theme,
    };

    use super::{Align, Card, Center, Container, Padding, SizedBox};

    struct FixedSize(Size);

    impl Widget for FixedSize {
        fn layout(&self, constraints: BoxConstraints) -> Size {
            constraints.constrain(self.0)
        }
    }

    fn bounded_constraints(width: f32, height: f32) -> BoxConstraints {
        BoxConstraints::loose(Size::new(width, height))
    }

    #[test]
    fn container_and_sized_box_apply_explicit_dimensions() {
        let constraints = bounded_constraints(100.0, 80.0);
        let container = Container::new()
            .width(40.0)
            .height(30.0)
            .child(FixedSize(Size::new(10.0, 12.0)));
        let sized_box = SizedBox::new()
            .width(70.0)
            .height(50.0)
            .child(FixedSize(Size::new(10.0, 12.0)));

        assert_eq!(container.layout(constraints), Size::new(40.0, 30.0));
        assert_eq!(sized_box.layout(constraints), Size::new(70.0, 50.0));
        assert_eq!(
            SizedBox::new().width(150.0).layout(constraints),
            Size::new(100.0, 0.0)
        );
    }

    #[test]
    fn padding_deflates_child_constraints_and_adds_insets() {
        let padding =
            Padding::new(EdgeInsets::symmetric(10.0, 5.0)).child(FixedSize(Size::new(60.0, 30.0)));

        assert_eq!(
            padding.layout(bounded_constraints(100.0, 80.0)),
            Size::new(80.0, 40.0)
        );
        assert_eq!(
            Padding::new(EdgeInsets::all(8.0)).layout(BoxConstraints::unbounded()),
            Size::new(16.0, 16.0)
        );
        let tree = crate::core::Element::new(
            Padding::new(EdgeInsets::only(5.0, 6.0, 7.0, 8.0))
                .child(FixedSize(Size::new(1.0, 1.0))),
        );
        assert_eq!(
            tree.child_offset(0, Size::new(20.0, 20.0), Size::new(1.0, 1.0)),
            crate::core::Offset::new(8.0, 5.0)
        );
    }

    #[test]
    fn align_and_center_fill_bounded_space_and_center_the_child() {
        let constraints = bounded_constraints(100.0, 80.0);
        let align = Align::new()
            .alignment(crate::core::Offset::new(1.0, -1.0))
            .child(FixedSize(Size::new(20.0, 10.0)));
        let center = Center::new().child(FixedSize(Size::new(20.0, 10.0)));

        assert_eq!(align.layout(constraints), Size::new(100.0, 80.0));
        assert_eq!(
            align.child_offset(Size::new(100.0, 80.0), Size::new(20.0, 10.0)),
            crate::core::Offset::new(80.0, 0.0)
        );
        assert_eq!(center.layout(constraints), Size::new(100.0, 80.0));
        assert_eq!(
            center.child_offset(Size::new(100.0, 80.0), Size::new(20.0, 10.0)),
            crate::core::Offset::new(40.0, 35.0)
        );
        assert_eq!(
            Center::new()
                .child(FixedSize(Size::new(20.0, 10.0)))
                .layout(BoxConstraints::unbounded()),
            Size::new(20.0, 10.0)
        );
    }

    #[test]
    fn element_layout_handles_nested_widgets_headlessly() {
        let tree = Element::new(
            Padding::new(EdgeInsets::all(4.0)).child(SizedBox::new().width(30.0).height(20.0)),
        );

        assert_eq!(tree.children().len(), 1);
        assert_eq!(
            tree.layout(bounded_constraints(100.0, 60.0)),
            Size::new(38.0, 28.0)
        );
    }

    #[test]
    fn element_rebuild_updates_layout_through_shared_child_descriptions() {
        let constraints = BoxConstraints::unbounded();
        let mut tree =
            Element::new(Padding::new(EdgeInsets::all(2.0)).child(FixedSize(Size::new(10.0, 8.0))));

        assert_eq!(tree.children()[0].layout(constraints), Size::new(10.0, 8.0));
        assert!(
            tree.rebuild(
                Padding::new(EdgeInsets::all(2.0)).child(FixedSize(Size::new(30.0, 18.0)))
            )
        );
        assert_eq!(
            tree.children()[0].layout(constraints),
            Size::new(30.0, 18.0)
        );
        assert_eq!(tree.layout(constraints), Size::new(34.0, 22.0));
    }

    #[test]
    fn container_child_builder_recreates_description_on_rebuild() {
        use std::{cell::Cell, rc::Rc};

        let builds = Rc::new(Cell::new(0));
        let build_container = || {
            let builds = builds.clone();
            Container::new().child_builder(move || {
                builds.set(builds.get() + 1);
                FixedSize(Size::new(12.0, 8.0))
            })
        };
        let mut tree = Element::new(build_container());
        let child_id = tree.children()[0].id();

        assert!(tree.rebuild(build_container()));

        assert_eq!(builds.get(), 2);
        assert_eq!(tree.children()[0].id(), child_id);
        assert_eq!(
            tree.layout(BoxConstraints::unbounded()),
            Size::new(12.0, 8.0)
        );
    }

    #[test]
    fn single_child_wrappers_support_factory_descriptions() {
        let container = Container::new().child_builder(|| FixedSize(Size::new(10.0, 8.0)));
        let card = Card::new().child_builder(|| FixedSize(Size::new(10.0, 8.0)));
        let padding =
            Padding::new(EdgeInsets::all(2.0)).child_builder(|| FixedSize(Size::new(10.0, 8.0)));
        let align = Align::new().child_builder(|| FixedSize(Size::new(10.0, 8.0)));
        let center = Center::new().child_builder(|| FixedSize(Size::new(10.0, 8.0)));
        let sized_box = SizedBox::new()
            .width(20.0)
            .height(12.0)
            .child_builder(|| FixedSize(Size::new(10.0, 8.0)));

        assert_eq!(container.children().len(), 1);
        assert_eq!(card.children().len(), 1);
        assert_eq!(padding.children().len(), 1);
        assert_eq!(align.children().len(), 1);
        assert_eq!(center.children().len(), 1);
        assert_eq!(sized_box.children().len(), 1);
        assert_eq!(
            container.layout(BoxConstraints::unbounded()),
            Size::new(10.0, 8.0)
        );
        assert_eq!(
            card.layout(BoxConstraints::unbounded()),
            Size::new(42.0, 40.0)
        );
        assert_eq!(
            padding.layout(BoxConstraints::unbounded()),
            Size::new(14.0, 12.0)
        );
        assert_eq!(
            align.layout(BoxConstraints::unbounded()),
            Size::new(10.0, 8.0)
        );
        assert_eq!(
            center.layout(BoxConstraints::unbounded()),
            Size::new(10.0, 8.0)
        );
        assert_eq!(
            sized_box.layout(BoxConstraints::unbounded()),
            Size::new(20.0, 12.0)
        );
    }

    #[test]
    fn container_style_applies_padding_margin_and_dimensions() {
        let container = Container::new()
            .padding(EdgeInsets::all(4.0))
            .margin(EdgeInsets::symmetric(3.0, 2.0))
            .width(40.0)
            .height(30.0)
            .child(FixedSize(Size::new(10.0, 8.0)));

        assert_eq!(
            container.layout(bounded_constraints(100.0, 80.0)),
            Size::new(46.0, 34.0)
        );
        assert_eq!(
            container.child_offset(0, Size::new(46.0, 34.0), Size::new(10.0, 8.0)),
            crate::core::Offset::new(7.0, 6.0)
        );
    }

    #[test]
    fn container_paints_theme_surface_and_explicit_style_overrides() {
        let bounds = crate::core::Rect::new(0.0, 0.0, 20.0, 20.0);
        let default = Container::new();
        let custom = Container::new()
            .background(crate::core::Color::rgb(10, 20, 30))
            .border(Border::new(crate::core::Color::rgb(40, 50, 60), 2.0))
            .border_radius(4.0)
            .opacity(0.5);
        let mut light_list = DisplayList::new();
        Theme::light().with(|| default.paint(bounds, &mut light_list));
        let mut dark_list = DisplayList::new();
        Theme::dark().with(|| default.paint(bounds, &mut dark_list));
        let mut custom_list = DisplayList::new();
        custom.paint(bounds, &mut custom_list);

        assert_ne!(light_list.commands(), dark_list.commands());
        assert_eq!(
            custom_list.commands(),
            &[
                DrawCommand::PushOpacity(0.5),
                DrawCommand::FillRoundedRect {
                    rect: bounds,
                    radius: 4.0,
                    color: crate::core::Color::rgb(10, 20, 30),
                },
                DrawCommand::StrokeRoundedRect {
                    rect: bounds,
                    radius: 4.0,
                    color: crate::core::Color::rgb(40, 50, 60),
                    width: 2.0,
                },
                DrawCommand::PopOpacity,
            ]
        );
    }

    #[test]
    fn card_uses_default_padding_and_theme_surface() {
        let card = Card::new().child(FixedSize(Size::new(10.0, 8.0)));
        assert_eq!(
            card.layout(bounded_constraints(100.0, 80.0)),
            Size::new(42.0, 40.0)
        );

        let mut display_list = DisplayList::new();
        card.paint(
            crate::core::Rect::new(0.0, 0.0, 42.0, 40.0),
            &mut display_list,
        );
        assert!(matches!(
            display_list.commands(),
            [DrawCommand::FillRoundedRect { radius: 8.0, .. }]
        ));
    }
}
