//! Regression: containers pass the correct constraints to children in the element tree
//! (padding deflates, align loosens, sized box tightens) — same family as audit F-001.

use shine_gui::{
    core::{Element, Offset, Rect, Size},
    layout::BoxConstraints,
    style::{EdgeInsets, Styled},
    widgets::{Align, Button, Column, Container, Padding, Row, SizedBox, Spacer},
};

fn laid_out(root: impl shine_gui::core::Widget + 'static, size: Size) -> Element {
    let mut element = Element::new(root);
    element.set_bounds(Rect::new(0.0, 0.0, size.width, size.height));
    element.layout_tree(BoxConstraints::tight(size));
    element
}

fn bounds_of(element: &Element, path: &[usize]) -> Rect {
    let mut current = element;
    for index in path {
        current = &current.children()[*index];
    }
    current.bounds()
}

#[test]
fn padded_row_with_spacer_right_aligns_inside_the_padding() {
    let root = Padding::new(EdgeInsets::all(20.0))
        .child(Row::new().child(Spacer::new()).child(Button::new("OK")));
    let element = laid_out(root, Size::new(400.0, 100.0));
    let row = bounds_of(&element, &[0]);
    assert_eq!(
        (row.x, row.width),
        (20.0, 360.0),
        "the row gets the deflated width"
    );
    let button = bounds_of(&element, &[0, 1]);
    assert_eq!(
        button.x + button.width,
        380.0,
        "button ends at the padded right edge"
    );
}

#[test]
fn container_padding_and_border_shrink_the_child_area() {
    let root = Container::new()
        .width(300.0)
        .height(120.0)
        .padding(EdgeInsets::all(10.0))
        .child(Column::new().child(Row::new().child(Spacer::new()).child(Button::new("A"))));
    let element = laid_out(root, Size::new(300.0, 120.0));
    let column = bounds_of(&element, &[0]);
    assert_eq!((column.width, column.height), (280.0, 100.0));
    let button = bounds_of(&element, &[0, 0, 1]);
    assert_eq!(button.x + button.width, 290.0);
}

#[test]
fn align_gives_its_child_loose_constraints_so_it_keeps_its_natural_size() {
    let root = Align::new()
        .alignment(Offset::new(1.0, 1.0))
        .child(Button::new("OK"));
    let element = laid_out(root, Size::new(400.0, 300.0));
    let button = bounds_of(&element, &[0]);
    assert_eq!((button.width, button.height), (120.0, 36.0));
    assert_eq!((button.x, button.y), (280.0, 264.0));
}

#[test]
fn sized_box_forces_its_child_to_the_requested_size() {
    let root = Align::new().child(
        SizedBox::new()
            .width(50.0)
            .height(40.0)
            .child(Container::new()),
    );
    let element = laid_out(root, Size::new(200.0, 200.0));
    let boxed = bounds_of(&element, &[0, 0]);
    assert_eq!((boxed.width, boxed.height), (50.0, 40.0));
}

#[test]
fn composite_widgets_without_layout_are_as_large_as_their_child() {
    use shine_gui::core::{Child, Widget};

    struct Card;
    impl Widget for Card {
        fn children(&self) -> Vec<Child> {
            vec![Box::new(Button::new("Inside"))]
        }
    }
    // Nested in a Column (loose constraints) a composite widget must not collapse to 0x0.
    let element = laid_out(
        Column::new().child(Card).child(Button::new("Next")),
        Size::new(400.0, 300.0),
    );
    let card = bounds_of(&element, &[0]);
    assert_eq!((card.width, card.height), (120.0, 36.0));
    let inner = bounds_of(&element, &[0, 0]);
    assert_eq!((inner.width, inner.height), (120.0, 36.0));
    let next = bounds_of(&element, &[1]);
    assert_eq!(
        next.y, 36.0,
        "the following sibling is placed below the composite widget"
    );
}

#[test]
fn nested_flex_containers_size_to_their_content_inside_a_bounded_parent() {
    use shine_gui::widgets::Text;
    // Column > Container(padding) > Column(2 texts) in a 900x700 window: the inner column must
    // not fill the parent's 700px; non-flexible children see an unbounded main axis.
    let root = Column::new().child(
        Container::new()
            .padding(EdgeInsets::all(16.0))
            .child(Column::new().child(Text::new("a")).child(Text::new("b"))),
    );
    let element = laid_out(root, Size::new(900.0, 700.0));
    let container = bounds_of(&element, &[0]);
    assert!(
        container.height < 100.0,
        "container height {} is content-sized",
        container.height
    );
}

#[test]
fn an_empty_container_paints_nothing_because_the_renderer_rejects_zero_sized_rectangles() {
    use shine_gui::{core::Color, render::DisplayList};
    let mut element = laid_out(
        Column::new().child(
            Container::new()
                .height(0.0)
                .width(50.0)
                .background(Color::rgb(255, 0, 0)),
        ),
        Size::new(200.0, 200.0),
    );
    let mut list = DisplayList::new();
    element.paint_tree(&mut list);
    assert!(
        list.commands().is_empty(),
        "nothing is recorded for a zero-height box"
    );
}
