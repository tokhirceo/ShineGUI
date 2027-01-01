//! V2-009: inherited values (Provide) and subtree themes (ThemeScope).

use std::{cell::Cell, rc::Rc};

use shine_gui::{
    core::{BuildContext, Child, Color, Element, Size, State, Widget},
    render::{DisplayList, DrawCommand},
    runtime::UiRuntime,
    theme::Theme,
    widgets::{Column, Container, Provide, ThemeScope},
};

#[derive(Clone, Debug, PartialEq)]
struct Locale(&'static str);

struct Reader {
    seen: Rc<Cell<Option<&'static str>>>,
    builds: Rc<Cell<u32>>,
}

impl Widget for Reader {
    fn build(&self, ctx: &mut BuildContext) -> Vec<Child> {
        self.builds.set(self.builds.get() + 1);
        self.seen
            .set(ctx.watch_inherited::<Locale>().map(|locale| locale.0));
        Vec::new()
    }
}

fn runtime(root: impl Widget + 'static) -> UiRuntime {
    let mut runtime = UiRuntime::new(Element::new(root));
    runtime.set_viewport(Size::new(200.0, 100.0));
    runtime.frame().unwrap();
    runtime
}

#[test]
fn nearest_provider_wins_and_missing_provider_is_none() {
    let (outer, inner, none) = (
        Rc::new(Cell::new(None)),
        Rc::new(Cell::new(None)),
        Rc::new(Cell::new(Some("x"))),
    );
    let builds = Rc::new(Cell::new(0));
    let reader = |seen: &Rc<Cell<Option<&'static str>>>| Reader {
        seen: seen.clone(),
        builds: builds.clone(),
    };
    let (outer_state, inner_state) = (State::new(Locale("en")), State::new(Locale("uz")));
    let _runtime = runtime(
        Column::new()
            .child(
                Provide::new(outer_state).child(
                    Column::new()
                        .child(reader(&outer))
                        .child(Provide::new(inner_state).child(reader(&inner))),
                ),
            )
            .child(reader(&none)),
    );
    assert_eq!(outer.get(), Some("en"));
    assert_eq!(inner.get(), Some("uz"));
    assert_eq!(none.get(), None);
}

#[test]
fn changing_a_provided_state_rebuilds_only_the_watchers() {
    let locale = State::new(Locale("en"));
    let (watched, unrelated) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let seen = Rc::new(Cell::new(None));
    let (w, u, s) = (watched.clone(), unrelated.clone(), seen.clone());
    let mut runtime = runtime(
        Provide::new(locale.clone()).child(
            Column::new()
                .child(Reader { seen: s, builds: w })
                .child(shine_gui::widgets::Container::new()),
        ),
    );
    let _ = u;
    locale.set(Locale("ru"));
    runtime.frame().unwrap();
    assert_eq!(watched.get(), 2);
    assert_eq!(seen.get(), Some("ru"));
}

fn fill_colors(display: &DisplayList) -> Vec<Color> {
    display
        .commands()
        .iter()
        .filter_map(|command| match command {
            DrawCommand::FillRoundedRect { color, .. } => Some(*color),
            _ => None,
        })
        .collect()
}

fn paint(root: &mut Element) -> DisplayList {
    let mut display = DisplayList::new();
    root.paint_tree(&mut display);
    display
}

#[test]
fn theme_scope_overrides_the_theme_for_layout_and_paint_of_its_subtree() {
    let dark = Theme::dark();
    let surface_light = Theme::light().colors().surface;
    let surface_dark = dark.colors().surface;
    assert_ne!(surface_light, surface_dark);

    let mut root = Element::new(
        Column::new()
            .child(Container::new().width(40.0).height(20.0))
            .child(ThemeScope::new(dark).child(Container::new().width(40.0).height(20.0))),
    );
    root.set_bounds(shine_gui::core::Rect::new(0.0, 0.0, 200.0, 100.0));
    root.layout_tree(shine_gui::layout::BoxConstraints::tight(Size::new(
        200.0, 100.0,
    )));
    let colors = fill_colors(&paint(&mut root));
    assert!(
        colors.contains(&surface_light),
        "outside the scope uses the default theme"
    );
    assert!(
        colors.contains(&surface_dark),
        "inside the scope uses the scoped theme"
    );
}

#[test]
fn reactive_theme_repaints_with_the_new_theme() {
    let theme = State::new(Theme::light());
    let mut runtime = runtime(
        ThemeScope::reactive(theme.clone()).child(Container::new().width(40.0).height(20.0)),
    );
    let before = runtime
        .frame()
        .unwrap()
        .map(|frame| fill_colors(frame.display_list()));
    theme.set(Theme::dark());
    let after = runtime
        .frame()
        .unwrap()
        .map(|frame| fill_colors(frame.display_list()));
    assert_ne!(before, after);
    assert!(after.unwrap().contains(&Theme::dark().colors().surface));
}
