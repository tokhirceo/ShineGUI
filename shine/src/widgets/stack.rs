//! A widget that overlays children at their top-left origins.

use std::{cell::RefCell, rc::Rc};

use crate::{
    core::{Child, ChildBuilder, Offset, Size, Widget, widget::SharedWidget},
    layout::BoxConstraints,
};

/// Overlays all children and sizes itself to the largest child.
#[derive(Default)]
pub struct Stack {
    children: Vec<Rc<RefCell<Box<dyn Widget>>>>,
    child_builders: Vec<ChildBuilder>,
}

impl Stack {
    /// Creates an empty stack.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a child to the stack.
    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.children.push(Rc::new(RefCell::new(Box::new(child))));
        self
    }

    /// Adds a factory that creates a fresh child description for the stack.
    pub fn child_builder<W, F>(mut self, builder: F) -> Self
    where
        W: Widget + 'static,
        F: Fn() -> W + 'static,
    {
        self.child_builders.push(ChildBuilder::new(builder));
        self
    }

    /// Adds boxed children to the stack.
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

impl Widget for Stack {
    fn children(&self) -> Vec<Child> {
        self.resolved_children()
            .iter()
            .map(|child| Box::new(SharedWidget::new(Rc::clone(child))) as Child)
            .collect()
    }

    fn layout(&self, constraints: BoxConstraints) -> Size {
        let child_constraints = constraints.loosen();
        let mut size = Size::default();
        for child in self.resolved_children() {
            let child_size = child.borrow().layout(child_constraints);
            size.width = size.width.max(child_size.width);
            size.height = size.height.max(child_size.height);
        }
        constraints.constrain(size)
    }

    fn child_offset(&self, _index: usize, _parent: Size, _child: Size) -> Offset {
        Offset::default()
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        core::{Element, Offset, Size, Widget},
        layout::BoxConstraints,
    };

    use super::Stack;

    struct FixedSize(Size);

    impl Widget for FixedSize {
        fn layout(&self, constraints: BoxConstraints) -> Size {
            constraints.constrain(self.0)
        }
    }

    #[test]
    fn stack_sizes_to_largest_child_and_overlays_all_children() {
        let tree = Element::new(
            Stack::new()
                .child(FixedSize(Size::new(20.0, 15.0)))
                .child(FixedSize(Size::new(40.0, 10.0)))
                .child(FixedSize(Size::new(10.0, 30.0))),
        );

        assert_eq!(tree.children().len(), 3);
        assert_eq!(
            tree.layout(BoxConstraints::loose(Size::new(100.0, 80.0))),
            Size::new(40.0, 30.0)
        );
        assert_eq!(
            tree.layout(BoxConstraints::tight(Size::new(60.0, 50.0))),
            Size::new(60.0, 50.0)
        );
        for index in 0..3 {
            assert_eq!(
                tree.child_offset(index, Size::new(40.0, 30.0), Size::default()),
                Offset::default()
            );
        }
    }

    #[test]
    fn stack_supports_factory_children() {
        let tree = Element::new(Stack::new().child_builder(|| FixedSize(Size::new(10.0, 8.0))));

        assert_eq!(tree.children().len(), 1);
        assert_eq!(
            tree.layout(BoxConstraints::unbounded()),
            Size::new(10.0, 8.0)
        );
    }
}
