//! One-dimensional flex layout widgets.

use std::{cell::RefCell, rc::Rc};

use crate::{
    core::{Child, ChildBuilder, Offset, Size, Widget, widget::SharedWidget},
    layout::BoxConstraints,
};

/// Lays out children horizontally.
#[derive(Default)]
pub struct Row {
    children: Vec<Rc<RefCell<Box<dyn Widget>>>>,
    child_builders: Vec<ChildBuilder>,
}

impl Row {
    /// Creates an empty row.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a child to the end of the row.
    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.children.push(Rc::new(RefCell::new(Box::new(child))));
        self
    }

    /// Adds a factory that creates a fresh child description for the row.
    pub fn child_builder<W, F>(mut self, builder: F) -> Self
    where
        W: Widget + 'static,
        F: Fn() -> W + 'static,
    {
        self.child_builders.push(ChildBuilder::new(builder));
        self
    }

    /// Adds boxed children to the end of the row.
    pub fn children(mut self, children: Vec<Child>) -> Self {
        self.children.extend(
            children
                .into_iter()
                .map(|child| Rc::new(RefCell::new(child))),
        );
        self
    }

    fn resolved_children(&self) -> Vec<Rc<RefCell<Box<dyn Widget>>>> {
        let mut resolved = self.children.clone();
        for builder in &self.child_builders {
            resolved.push(Rc::new(RefCell::new(builder.build())));
        }
        resolved
    }
}

impl Widget for Row {
    fn children(&self) -> Vec<Child> {
        shared_children(&self.resolved_children())
    }

    fn layout(&self, constraints: BoxConstraints) -> Size {
        let children = self.resolved_children();
        layout_flex(&children, Axis::Horizontal, constraints).size
    }

    fn child_offset(&self, index: usize, parent: Size, _child: Size) -> Offset {
        let children = self.resolved_children();
        flex_child_offset(&children, Axis::Horizontal, index, parent)
    }
}

/// Lays out children vertically.
#[derive(Default)]
pub struct Column {
    children: Vec<Rc<RefCell<Box<dyn Widget>>>>,
    child_builders: Vec<ChildBuilder>,
}

impl Column {
    /// Creates an empty column.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a child to the end of the column.
    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.children.push(Rc::new(RefCell::new(Box::new(child))));
        self
    }

    /// Adds a factory that creates a fresh child description for the column.
    pub fn child_builder<W, F>(mut self, builder: F) -> Self
    where
        W: Widget + 'static,
        F: Fn() -> W + 'static,
    {
        self.child_builders.push(ChildBuilder::new(builder));
        self
    }

    /// Adds boxed children to the end of the column.
    pub fn children(mut self, children: Vec<Child>) -> Self {
        self.children.extend(
            children
                .into_iter()
                .map(|child| Rc::new(RefCell::new(child))),
        );
        self
    }

    fn resolved_children(&self) -> Vec<Rc<RefCell<Box<dyn Widget>>>> {
        let mut resolved = self.children.clone();
        for builder in &self.child_builders {
            resolved.push(Rc::new(RefCell::new(builder.build())));
        }
        resolved
    }
}

impl Widget for Column {
    fn children(&self) -> Vec<Child> {
        shared_children(&self.resolved_children())
    }

    fn layout(&self, constraints: BoxConstraints) -> Size {
        let children = self.resolved_children();
        layout_flex(&children, Axis::Vertical, constraints).size
    }

    fn child_offset(&self, index: usize, parent: Size, _child: Size) -> Offset {
        let children = self.resolved_children();
        flex_child_offset(&children, Axis::Vertical, index, parent)
    }
}

/// Takes a share of the remaining main-axis space in a `Row` or `Column`.
pub struct Expanded {
    child: Option<Rc<RefCell<Box<dyn Widget>>>>,
    child_builder: Option<ChildBuilder>,
    flex: f32,
}

impl Expanded {
    /// Creates an expanded widget with flex weight one.
    pub fn new() -> Self {
        Self {
            child: None,
            child_builder: None,
            flex: 1.0,
        }
    }

    /// Sets the child's flex weight.
    pub fn flex(mut self, flex: f32) -> Self {
        debug_assert!(flex.is_finite() && flex > 0.0);
        self.flex = if flex.is_finite() && flex > 0.0 {
            flex
        } else {
            1.0
        };
        self
    }

    /// Sets the expanded child widget.
    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.child = Some(Rc::new(RefCell::new(Box::new(child))));
        self.child_builder = None;
        self
    }

    /// Sets a factory that creates a fresh child description for the expanded widget.
    pub fn child_builder<W, F>(mut self, builder: F) -> Self
    where
        W: Widget + 'static,
        F: Fn() -> W + 'static,
    {
        self.child = None;
        self.child_builder = Some(ChildBuilder::new(builder));
        self
    }

    fn resolved_child(&self) -> Option<Rc<RefCell<Box<dyn Widget>>>> {
        if let Some(builder) = &self.child_builder {
            Some(Rc::new(RefCell::new(builder.build())))
        } else {
            self.child.clone()
        }
    }
}

impl Default for Expanded {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Expanded {
    fn children(&self) -> Vec<Child> {
        if let Some(builder) = &self.child_builder {
            vec![builder.build()]
        } else {
            shared_children_from_option(&self.child)
        }
    }

    fn layout(&self, constraints: BoxConstraints) -> Size {
        self.resolved_child().map_or_else(
            || constraints.constrain(Size::default()),
            |child| child.borrow().layout(constraints),
        )
    }

    fn flex_factor(&self) -> Option<f32> {
        Some(self.flex)
    }
}

/// An empty flex child that consumes remaining main-axis space.
pub struct Spacer {
    flex: f32,
}

impl Spacer {
    /// Creates a spacer with flex weight one.
    pub fn new() -> Self {
        Self { flex: 1.0 }
    }

    /// Sets the spacer's flex weight.
    pub fn flex(mut self, flex: f32) -> Self {
        debug_assert!(flex.is_finite() && flex > 0.0);
        self.flex = if flex.is_finite() && flex > 0.0 {
            flex
        } else {
            1.0
        };
        self
    }
}

impl Default for Spacer {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Spacer {
    fn layout(&self, constraints: BoxConstraints) -> Size {
        constraints.constrain(Size::default())
    }

    fn flex_factor(&self) -> Option<f32> {
        Some(self.flex)
    }
}

#[derive(Clone, Copy)]
enum Axis {
    Horizontal,
    Vertical,
}

impl Axis {
    fn main(self, size: Size) -> f32 {
        match self {
            Self::Horizontal => size.width,
            Self::Vertical => size.height,
        }
    }

    fn cross(self, size: Size) -> f32 {
        match self {
            Self::Horizontal => size.height,
            Self::Vertical => size.width,
        }
    }

    fn size(self, main: f32, cross: f32) -> Size {
        match self {
            Self::Horizontal => Size::new(main, cross),
            Self::Vertical => Size::new(cross, main),
        }
    }

    fn constraints(
        self,
        min_main: f32,
        max_main: f32,
        min_cross: f32,
        max_cross: f32,
    ) -> BoxConstraints {
        match self {
            Self::Horizontal => BoxConstraints::new(
                Size::new(min_main, min_cross),
                Size::new(max_main, max_cross),
            ),
            Self::Vertical => BoxConstraints::new(
                Size::new(min_cross, min_main),
                Size::new(max_cross, max_main),
            ),
        }
    }
}

struct FlexLayout {
    size: Size,
    child_sizes: Vec<Size>,
}

fn layout_flex(
    children: &[Rc<RefCell<Box<dyn Widget>>>],
    axis: Axis,
    constraints: BoxConstraints,
) -> FlexLayout {
    let (min_main, max_main) = axis_bounds(axis, constraints);
    let (min_cross, max_cross) = cross_bounds(axis, constraints);
    let child_constraints = axis.constraints(0.0, f32::INFINITY, 0.0, max_cross);
    let mut child_sizes = vec![Size::default(); children.len()];
    let mut total_flex = 0.0_f64;
    let mut fixed_main = 0.0;
    let mut max_cross_size = 0.0_f32;

    for (index, child) in children.iter().enumerate() {
        if let Some(flex) = flex_weight(&**child.borrow()) {
            total_flex += f64::from(flex);
        } else {
            let size = child.borrow().layout(child_constraints);
            fixed_main += axis.main(size);
            max_cross_size = max_cross_size.max(axis.cross(size));
            child_sizes[index] = size;
        }
    }

    let available_main = if max_main.is_finite() {
        (max_main - fixed_main).max(0.0)
    } else {
        0.0
    };
    let mut remaining_flex = total_flex;
    let mut remaining_main = available_main;

    for (index, child) in children.iter().enumerate() {
        let Some(flex) = flex_weight(&**child.borrow()) else {
            continue;
        };
        let child_constraints = if max_main.is_finite() && remaining_flex > 0.0 {
            let allocation = (f64::from(remaining_main) * f64::from(flex) / remaining_flex) as f32;
            remaining_main = (remaining_main - allocation).max(0.0);
            remaining_flex -= f64::from(flex);
            axis.constraints(allocation, allocation, 0.0, max_cross)
        } else {
            child_constraints
        };
        let size = child.borrow().layout(child_constraints);
        max_cross_size = max_cross_size.max(axis.cross(size));
        child_sizes[index] = size;
    }

    let children_main = child_sizes.iter().map(|size| axis.main(*size)).sum();
    let desired_main = if max_main.is_finite() {
        max_main
    } else {
        children_main
    };
    let desired_cross = max_cross_size.max(min_cross).min(max_cross);
    FlexLayout {
        size: constraints.constrain(axis.size(desired_main.max(min_main), desired_cross)),
        child_sizes,
    }
}

fn flex_weight(widget: &dyn Widget) -> Option<f32> {
    widget
        .flex_factor()
        .filter(|flex| flex.is_finite() && *flex > 0.0)
}

fn flex_child_offset(
    children: &[Rc<RefCell<Box<dyn Widget>>>],
    axis: Axis,
    index: usize,
    parent: Size,
) -> Offset {
    if index >= children.len() {
        return Offset::default();
    }
    let constraints = BoxConstraints::loose(parent);
    let layout = layout_flex(children, axis, constraints);
    let main_offset: f32 = layout.child_sizes[..index]
        .iter()
        .map(|size| axis.main(*size))
        .sum();
    match axis {
        Axis::Horizontal => Offset::new(main_offset, 0.0),
        Axis::Vertical => Offset::new(0.0, main_offset),
    }
}

fn axis_bounds(axis: Axis, constraints: BoxConstraints) -> (f32, f32) {
    match axis {
        Axis::Horizontal => (constraints.min.width, constraints.max.width),
        Axis::Vertical => (constraints.min.height, constraints.max.height),
    }
}

fn cross_bounds(axis: Axis, constraints: BoxConstraints) -> (f32, f32) {
    match axis {
        Axis::Horizontal => (constraints.min.height, constraints.max.height),
        Axis::Vertical => (constraints.min.width, constraints.max.width),
    }
}

fn shared_children(children: &[Rc<RefCell<Box<dyn Widget>>>]) -> Vec<Child> {
    children
        .iter()
        .map(|child| Box::new(SharedWidget::new(Rc::clone(child))) as Child)
        .collect()
}

fn shared_children_from_option(child: &Option<Rc<RefCell<Box<dyn Widget>>>>) -> Vec<Child> {
    child
        .iter()
        .map(|child| Box::new(SharedWidget::new(Rc::clone(child))) as Child)
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::{
        core::{Element, Offset, Size, Widget},
        layout::BoxConstraints,
    };

    use super::{Column, Expanded, Row, Spacer};

    struct FixedSize(Size);

    impl Widget for FixedSize {
        fn layout(&self, constraints: BoxConstraints) -> Size {
            constraints.constrain(self.0)
        }
    }

    struct ConstraintRecorder(std::rc::Rc<std::cell::Cell<Size>>);

    impl Widget for ConstraintRecorder {
        fn layout(&self, constraints: BoxConstraints) -> Size {
            self.0.set(constraints.min);
            constraints.constrain(Size::new(120.0, 36.0))
        }
    }

    fn bounded_constraints(width: f32, height: f32) -> BoxConstraints {
        BoxConstraints::loose(Size::new(width, height))
    }

    fn assert_offset_approx_eq(actual: Offset, expected: Offset) {
        assert!((actual.x - expected.x).abs() < 0.001);
        assert!((actual.y - expected.y).abs() < 0.001);
    }

    #[test]
    fn row_divides_remaining_space_by_flex_weight() {
        let row = Row::new()
            .child(FixedSize(Size::new(20.0, 10.0)))
            .child(Expanded::new().child(FixedSize(Size::new(1.0, 5.0))))
            .child(
                Expanded::new()
                    .flex(2.0)
                    .child(FixedSize(Size::new(1.0, 5.0))),
            );
        let tree = Element::new(row);

        assert_eq!(
            tree.layout(bounded_constraints(120.0, 40.0)),
            Size::new(120.0, 10.0)
        );
        assert_offset_approx_eq(
            tree.child_offset(1, Size::new(120.0, 10.0), Size::new(33.333336, 5.0)),
            Offset::new(20.0, 0.0),
        );
        assert_offset_approx_eq(
            tree.child_offset(2, Size::new(120.0, 10.0), Size::new(66.666664, 5.0)),
            Offset::new(53.333336, 0.0),
        );
    }

    #[test]
    fn column_expands_vertically_and_preserves_child_order() {
        let tree = Element::new(
            Column::new()
                .child(FixedSize(Size::new(12.0, 10.0)))
                .child(Expanded::new().child(FixedSize(Size::new(5.0, 1.0))))
                .child(FixedSize(Size::new(8.0, 20.0))),
        );

        assert_eq!(
            tree.layout(bounded_constraints(50.0, 100.0)),
            Size::new(12.0, 100.0)
        );
        assert_eq!(
            tree.child_offset(1, Size::new(12.0, 100.0), Size::new(5.0, 70.0)),
            Offset::new(0.0, 10.0)
        );
        assert_eq!(
            tree.child_offset(2, Size::new(12.0, 100.0), Size::new(8.0, 20.0)),
            Offset::new(0.0, 80.0)
        );
    }

    #[test]
    fn bounded_flex_without_flexible_children_uses_available_main_axis() {
        let tree = Element::new(
            Row::new()
                .child(FixedSize(Size::new(12.0, 4.0)))
                .child(FixedSize(Size::new(8.0, 7.0))),
        );

        assert_eq!(
            tree.layout(bounded_constraints(100.0, 30.0)),
            Size::new(100.0, 7.0)
        );
        assert_eq!(
            tree.child_offset(1, Size::new(100.0, 7.0), Size::new(8.0, 7.0)),
            Offset::new(12.0, 0.0)
        );
    }

    #[test]
    fn column_does_not_force_its_cross_axis_minimum_on_children() {
        let child_minimum = std::rc::Rc::new(std::cell::Cell::new(Size::default()));
        let column = Column::new().child(ConstraintRecorder(child_minimum.clone()));

        assert_eq!(
            column.layout(BoxConstraints::tight(Size::new(960.0, 640.0))),
            Size::new(960.0, 640.0)
        );
        assert_eq!(child_minimum.get(), Size::default());
    }

    #[test]
    fn flex_without_children_or_with_unbounded_main_axis_stays_finite() {
        assert_eq!(
            Row::new().layout(BoxConstraints::unbounded()),
            Size::default()
        );
        assert_eq!(
            Row::new()
                .child(FixedSize(Size::new(12.0, 4.0)))
                .child(Expanded::new().child(FixedSize(Size::new(20.0, 6.0))))
                .layout(BoxConstraints::unbounded()),
            Size::new(32.0, 6.0)
        );
    }

    #[test]
    fn spacer_consumes_flex_space_and_children_vec_is_supported() {
        let tree = Element::new(Row::new().children(vec![
            FixedSize(Size::new(10.0, 5.0)).boxed(),
            Spacer::new().boxed(),
            FixedSize(Size::new(20.0, 8.0)).boxed(),
        ]));

        assert_eq!(tree.children().len(), 3);
        assert_eq!(
            tree.layout(bounded_constraints(100.0, 30.0)),
            Size::new(100.0, 8.0)
        );
        assert_eq!(
            tree.child_offset(2, Size::new(100.0, 8.0), Size::new(20.0, 8.0)),
            Offset::new(80.0, 0.0)
        );
    }

    #[test]
    fn expanded_supports_factory_child_descriptions() {
        use std::{cell::Cell, rc::Rc};

        let builds = Rc::new(Cell::new(0));
        let build_expanded = || {
            let builds = builds.clone();
            Expanded::new().child_builder(move || {
                builds.set(builds.get() + 1);
                FixedSize(Size::new(12.0, 8.0))
            })
        };
        let mut tree = Element::new(build_expanded());
        let child_id = tree.children()[0].id();

        assert!(tree.rebuild(build_expanded()));

        assert_eq!(builds.get(), 2);
        assert_eq!(tree.children()[0].id(), child_id);
        assert_eq!(
            tree.layout(BoxConstraints::unbounded()),
            Size::new(12.0, 8.0)
        );
    }

    #[test]
    fn row_and_column_support_factory_child_descriptions() {
        use std::{cell::Cell, rc::Rc};

        let row_builds = Rc::new(Cell::new(0));
        let col_builds = Rc::new(Cell::new(0));

        let build_row = || {
            let builds = row_builds.clone();
            Row::new().child_builder(move || {
                builds.set(builds.get() + 1);
                FixedSize(Size::new(10.0, 6.0))
            })
        };
        let build_column = || {
            let builds = col_builds.clone();
            Column::new().child_builder(move || {
                builds.set(builds.get() + 1);
                FixedSize(Size::new(6.0, 10.0))
            })
        };

        let mut row_tree = Element::new(build_row());
        let mut col_tree = Element::new(build_column());

        assert_eq!(row_tree.children().len(), 1);
        assert_eq!(col_tree.children().len(), 1);
        assert!(row_tree.rebuild(build_row()));
        assert!(col_tree.rebuild(build_column()));

        assert_eq!(row_builds.get(), 2);
        assert_eq!(col_builds.get(), 2);
        assert_eq!(
            row_tree.layout(BoxConstraints::unbounded()),
            Size::new(10.0, 6.0)
        );
        assert_eq!(
            col_tree.layout(BoxConstraints::unbounded()),
            Size::new(6.0, 10.0)
        );
    }
}
