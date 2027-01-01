//! Shell widgets for app layout with a top app bar and optional sidebar.

use std::{cell::RefCell, rc::Rc};

use crate::{
    core::{Child, ChildBuilder, Color, Offset, Rect, Size, Widget, widget::SharedWidget},
    events::{Event, PointerButton, PointerEvent, PointerPhase, point_in_rect},
    layout::BoxConstraints,
    render::DisplayList,
    text::TextCommand,
    theme::Theme,
};

const DEFAULT_APP_BAR_HEIGHT: f32 = 48.0;
const DEFAULT_SIDEBAR_WIDTH: f32 = 220.0;
const DEFAULT_BREAKPOINT: f32 = 640.0;

fn positive_dimension(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        fallback
    }
}

/// Simple top app bar used inside a `Scaffold`.
#[derive(Clone, Debug, PartialEq)]
pub struct AppBar {
    title: String,
    height: f32,
    background: Option<Color>,
    theme: Option<Theme>,
}

impl AppBar {
    /// Creates a new app bar with the given title.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            height: DEFAULT_APP_BAR_HEIGHT,
            background: None,
            theme: None,
        }
    }

    /// Sets the app bar theme used for default colors.
    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = Some(theme);
        self
    }

    /// Sets the app bar height.
    pub fn height(mut self, value: f32) -> Self {
        self.height = positive_dimension(value, DEFAULT_APP_BAR_HEIGHT);
        self
    }

    /// Sets the app bar background color.
    pub fn background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    /// Returns the app bar height in logical pixels.
    pub fn height_value(&self) -> f32 {
        self.height
    }
}

impl Widget for AppBar {
    fn layout(&self, constraints: BoxConstraints) -> Size {
        let height = self.height.min(constraints.max.height);
        constraints.constrain(Size::new(constraints.max.width, height))
    }

    fn paint(&self, bounds: Rect, display_list: &mut DisplayList) {
        let theme = self.theme.clone().unwrap_or_else(Theme::current);
        let colors = theme.colors();
        let background = self.background.unwrap_or(colors.surface);
        display_list.fill_rect(bounds, background);
        display_list.stroke_rect(
            Rect::new(bounds.x, bounds.y + bounds.height - 1.0, bounds.width, 1.0),
            colors.border,
            1.0,
        );

        if !self.title.is_empty() {
            let text_bounds = Rect::new(
                bounds.x + 16.0,
                bounds.y + 12.0,
                bounds.width - 32.0,
                bounds.height - 20.0,
            );
            display_list.draw_text(
                TextCommand::new(self.title.clone(), text_bounds)
                    .color(colors.text)
                    .font_size(14.0)
                    .max_lines(1),
            );
        }
    }
}

/// A sidebar placed to the left of the main content in a `Scaffold`.
#[derive(Clone)]
pub struct Sidebar {
    width: f32,
    background: Option<Color>,
    child: Option<Rc<RefCell<Box<dyn Widget>>>>,
    child_builder: Option<ChildBuilder>,
    items: Vec<String>,
    theme: Theme,
    selected_index: Option<usize>,
    pressed_index: Option<usize>,
    focused_index: Option<usize>,
    on_select: Option<Rc<dyn Fn(usize)>>,
}

#[derive(Clone, Copy, Default)]
struct SidebarRuntimeState {
    pressed_index: Option<usize>,
    focused_index: Option<usize>,
}

impl Sidebar {
    /// Creates a sidebar with the default width.
    pub fn new() -> Self {
        Self {
            width: DEFAULT_SIDEBAR_WIDTH,
            background: None,
            child: None,
            child_builder: None,
            items: Vec::new(),
            theme: Theme::current(),
            selected_index: None,
            pressed_index: None,
            focused_index: None,
            on_select: None,
        }
    }

    /// Sets the sidebar navigation labels shown in the left rail.
    pub fn items<I, S>(mut self, items: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.items = items.into_iter().map(Into::into).collect();
        self
    }

    /// Sets the sidebar width.
    pub fn width(mut self, value: f32) -> Self {
        self.width = positive_dimension(value, DEFAULT_SIDEBAR_WIDTH);
        self
    }

    /// Sets the sidebar theme used for default colors.
    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }

    /// Marks one item as selected for navigation highlighting.
    pub fn selected(mut self, index: usize) -> Self {
        self.selected_index = Some(index);
        self
    }

    /// Sets the callback invoked when a navigation item is clicked.
    pub fn on_select(mut self, callback: impl Fn(usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(callback));
        self
    }

    /// Sets the sidebar background color.
    pub fn background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    /// Adds a child to the sidebar.
    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.child = Some(Rc::new(RefCell::new(Box::new(child))));
        self.child_builder = None;
        self
    }

    /// Sets a factory that creates a fresh child description for the sidebar.
    pub fn child_builder<W, F>(mut self, builder: F) -> Self
    where
        W: Widget + 'static,
        F: Fn() -> W + 'static,
    {
        self.child = None;
        self.child_builder = Some(ChildBuilder::new(builder));
        self
    }

    /// Returns the sidebar width in logical pixels.
    pub fn width_value(&self) -> f32 {
        self.width
    }

    fn item_bounds(bounds: Rect, index: usize) -> Rect {
        let row_height = 36.0;
        let row_gap = 8.0;
        Rect::new(
            bounds.x + 8.0,
            bounds.y + row_gap + index as f32 * (row_height + row_gap),
            (bounds.width - 16.0).max(0.0),
            row_height,
        )
    }

    fn item_at(items: &[String], bounds: Rect, position: Offset) -> Option<usize> {
        items.iter().enumerate().find_map(|(index, _)| {
            point_in_rect(Self::item_bounds(bounds, index), position).then_some(index)
        })
    }

    fn handle_event_with_runtime_state(
        items: &[String],
        on_select: &Option<Rc<dyn Fn(usize)>>,
        event: &Event,
        bounds: Rect,
        pressed_index: &mut Option<usize>,
        focused_index: &mut Option<usize>,
    ) -> bool {
        match event {
            Event::Pointer(PointerEvent {
                phase: PointerPhase::Leave | PointerPhase::Cancel,
                ..
            }) => {
                *pressed_index = None;
                true
            }
            Event::Pointer(PointerEvent {
                phase: PointerPhase::Down,
                position,
                button: Some(PointerButton::Left),
                ..
            }) => {
                *pressed_index = Self::item_at(items, bounds, *position);
                *focused_index = *pressed_index;
                pressed_index.is_some()
            }
            Event::Pointer(PointerEvent {
                phase: PointerPhase::Up,
                position,
                button: Some(PointerButton::Left),
                ..
            }) => {
                let pressed = pressed_index.take();
                let selected = Self::item_at(items, bounds, *position);
                if pressed.is_some()
                    && pressed == selected
                    && let (Some(index), Some(callback)) = (selected, on_select)
                {
                    callback(index);
                }
                pressed.is_some() || selected.is_some()
            }
            Event::Key(key_event)
                if key_event.state == crate::events::ElementState::Pressed
                    && matches!(
                        key_event.key,
                        crate::events::Key::Named(
                            crate::events::NamedKey::Enter | crate::events::NamedKey::Space
                        )
                    ) =>
            {
                let Some(index) = *focused_index else {
                    return false;
                };
                if let Some(callback) = on_select {
                    callback(index);
                }
                true
            }
            Event::Window(crate::events::WindowEvent::PointerLeft) => {
                *pressed_index = None;
                true
            }
            _ => false,
        }
    }

    fn paint_with_focus(
        &self,
        bounds: Rect,
        focused_index: Option<usize>,
        display_list: &mut DisplayList,
    ) {
        let theme = self.theme.clone();
        let background = self.background.unwrap_or(theme.colors().surface);
        display_list.fill_rect(bounds, background);

        if self.items.is_empty() {
            if self.selected_index.is_some() {
                display_list.fill_rect(
                    Rect::new(bounds.x, bounds.y, 4.0, bounds.height),
                    theme.colors().primary,
                );
            }
            display_list.stroke_rect(
                Rect::new(bounds.x + bounds.width - 1.0, bounds.y, 1.0, bounds.height),
                theme.colors().border,
                1.0,
            );
            return;
        }

        for (index, item) in self.items.iter().enumerate() {
            let row_rect = Self::item_bounds(bounds, index);
            let row_y = row_rect.y;
            let is_selected = Some(index) == self.selected_index;

            if is_selected {
                display_list.fill_rounded_rect(row_rect, 8.0, theme.colors().primary);
            }
            if Some(index) == focused_index {
                display_list.stroke_rounded_rect(row_rect, 8.0, theme.colors().primary, 2.0);
            }

            let text_color = if is_selected {
                theme.colors().surface
            } else {
                theme.colors().muted_text
            };
            display_list.draw_text(
                TextCommand::new(
                    item.clone(),
                    Rect::new(bounds.x + 18.0, row_y + 9.0, bounds.width - 28.0, 18.0),
                )
                .color(text_color)
                .font_size(13.0)
                .max_lines(1),
            );
        }

        if self.selected_index.is_some() {
            display_list.fill_rect(
                Rect::new(bounds.x, bounds.y, 4.0, bounds.height),
                theme.colors().primary,
            );
        }
        display_list.stroke_rect(
            Rect::new(bounds.x + bounds.width - 1.0, bounds.y, 1.0, bounds.height),
            theme.colors().border,
            1.0,
        );
    }
}

impl Default for Sidebar {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Sidebar {
    fn create_state(&self) -> Box<dyn std::any::Any> {
        Box::new(SidebarRuntimeState {
            pressed_index: self.pressed_index,
            focused_index: self.focused_index,
        })
    }

    fn sync_state(&mut self, state: &dyn std::any::Any) {
        if let Some(runtime) = state.downcast_ref::<SidebarRuntimeState>() {
            self.pressed_index = runtime.pressed_index;
            self.focused_index = runtime.focused_index;
        }
    }

    fn capture_state(&mut self, state: &mut dyn std::any::Any) {
        let runtime = state
            .downcast_mut::<SidebarRuntimeState>()
            .expect("Sidebar node state type mismatch during state capture");
        runtime.pressed_index = self.pressed_index;
        runtime.focused_index = self.focused_index;
    }

    fn handle_event_with_state(
        &mut self,
        event: &Event,
        bounds: Rect,
        state: &mut dyn std::any::Any,
    ) -> bool {
        let runtime = state
            .downcast_mut::<SidebarRuntimeState>()
            .expect("Sidebar node state type mismatch during event dispatch");
        let handled = Self::handle_event_with_runtime_state(
            &self.items,
            &self.on_select,
            event,
            bounds,
            &mut runtime.pressed_index,
            &mut runtime.focused_index,
        );
        self.pressed_index = runtime.pressed_index;
        self.focused_index = runtime.focused_index;
        handled
    }

    fn children(&self) -> Vec<Child> {
        if let Some(builder) = &self.child_builder {
            vec![builder.build()]
        } else {
            self.child
                .iter()
                .map(|child| Box::new(SharedWidget::new(Rc::clone(child))) as Child)
                .collect()
        }
    }

    fn layout(&self, constraints: BoxConstraints) -> Size {
        let width = self.width.min(constraints.max.width);
        constraints.constrain(Size::new(width, constraints.max.height))
    }

    fn child_offset(&self, _index: usize, _parent: Size, _child: Size) -> Offset {
        Offset::default()
    }

    fn is_focusable(&self) -> bool {
        !self.items.is_empty()
    }

    fn is_focused(&self) -> bool {
        self.focused_index.is_some()
    }

    fn set_focused(&mut self, focused: bool) -> bool {
        self.focused_index = if focused && !self.items.is_empty() {
            Some(
                self.selected_index
                    .filter(|index| *index < self.items.len())
                    .unwrap_or(0),
            )
        } else {
            None
        };
        true
    }

    fn handle_event(&mut self, event: &Event, bounds: Rect) -> bool {
        Self::handle_event_with_runtime_state(
            &self.items,
            &self.on_select,
            event,
            bounds,
            &mut self.pressed_index,
            &mut self.focused_index,
        )
    }

    fn hit_test(&self, point: Offset, bounds: Rect) -> bool {
        Self::item_at(&self.items, bounds, point).is_some()
    }

    fn paint(&self, bounds: Rect, display_list: &mut DisplayList) {
        self.paint_with_focus(bounds, self.focused_index, display_list);
    }

    fn paint_with_state(
        &self,
        bounds: Rect,
        state: &dyn std::any::Any,
        display_list: &mut DisplayList,
    ) {
        let Some(runtime) = state.downcast_ref::<SidebarRuntimeState>() else {
            debug_assert!(false, "Sidebar node state type mismatch during paint");
            return self.paint(bounds, display_list);
        };
        self.paint_with_focus(bounds, runtime.focused_index, display_list);
    }
}

/// A shell layout with an optional app bar and sidebar around a body widget.
pub struct Scaffold {
    app_bar: Option<AppBar>,
    sidebar: Option<Sidebar>,
    body: Option<Rc<RefCell<Box<dyn Widget>>>>,
    body_builder: Option<ChildBuilder>,
    breakpoint: f32,
    selected_index: usize,
    theme: Theme,
}

impl Default for Scaffold {
    fn default() -> Self {
        Self {
            app_bar: None,
            sidebar: None,
            body: None,
            body_builder: None,
            breakpoint: DEFAULT_BREAKPOINT,
            selected_index: 0,
            theme: Theme::current(),
        }
    }
}

impl Scaffold {
    /// Creates an empty scaffold.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the shell theme used by default for the app bar and sidebar.
    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = theme.clone();
        if let Some(app_bar) = &mut self.app_bar {
            app_bar.theme = Some(theme.clone());
        }
        if let Some(sidebar) = &mut self.sidebar {
            sidebar.theme = theme.clone();
        }
        self
    }

    /// Sets the active sidebar navigation index.
    pub fn selected_index(mut self, index: usize) -> Self {
        self.selected_index = index;
        if let Some(sidebar) = &mut self.sidebar {
            sidebar.selected_index = Some(index);
        }
        self
    }

    /// Returns the active sidebar navigation index.
    pub fn selected_index_value(&self) -> usize {
        self.selected_index
    }

    /// Sets the width threshold below which the sidebar collapses to the full-width body.
    pub fn breakpoint(mut self, value: f32) -> Self {
        self.breakpoint = positive_dimension(value, DEFAULT_BREAKPOINT);
        self
    }

    /// Returns the configured sidebar breakpoint in logical pixels.
    pub fn breakpoint_value(&self) -> f32 {
        self.breakpoint
    }

    /// Adds an optional app bar to the scaffold.
    pub fn app_bar(mut self, app_bar: AppBar) -> Self {
        self.app_bar = Some(app_bar.theme(self.theme.clone()));
        self
    }

    /// Adds an optional sidebar to the scaffold.
    pub fn sidebar(mut self, sidebar: Sidebar) -> Self {
        self.sidebar = Some(
            sidebar
                .theme(self.theme.clone())
                .selected(self.selected_index),
        );
        self
    }

    /// Sets the main body widget.
    pub fn body(mut self, body: impl Widget + 'static) -> Self {
        self.body = Some(Rc::new(RefCell::new(Box::new(body))));
        self.body_builder = None;
        self
    }

    /// Sets a factory that creates a fresh body description for the scaffold.
    pub fn body_builder<W, F>(mut self, builder: F) -> Self
    where
        W: Widget + 'static,
        F: Fn() -> W + 'static,
    {
        self.body = None;
        self.body_builder = Some(ChildBuilder::new(builder));
        self
    }

    /// Returns the configured app bar height, or `0.0` when absent.
    pub fn app_bar_height(&self) -> f32 {
        self.app_bar.as_ref().map_or(0.0, AppBar::height_value)
    }

    /// Returns the configured sidebar width, or `None` when absent.
    pub fn sidebar_width(&self) -> Option<f32> {
        self.sidebar.as_ref().map(Sidebar::width_value)
    }

    /// Returns the effective sidebar width for the provided available width.
    pub fn sidebar_width_for(&self, available_width: f32) -> Option<f32> {
        if self.sidebar.is_some() && available_width >= self.breakpoint {
            return self.sidebar_width();
        }
        None
    }

    fn sidebar_bounds(&self, bounds: Rect) -> Option<Rect> {
        let sidebar = self.sidebar.as_ref()?;
        self.sidebar_width_for(bounds.width)?;
        let top = self.app_bar_height();
        Some(Rect::new(
            bounds.x,
            bounds.y + top,
            sidebar.width_value(),
            (bounds.height - top).max(0.0),
        ))
    }

    fn child_indices(&self) -> (Option<usize>, Option<usize>, Option<usize>) {
        let mut next = 0;
        let app_bar = self.app_bar.as_ref().map(|_| {
            let index = next;
            next += 1;
            index
        });
        let sidebar = self.sidebar.as_ref().map(|_| {
            let index = next;
            next += 1;
            index
        });
        let body = (self.body.is_some() || self.body_builder.is_some()).then_some(next);
        (app_bar, sidebar, body)
    }

    pub(crate) fn child_constraints(
        &self,
        index: usize,
        constraints: BoxConstraints,
    ) -> BoxConstraints {
        let (app_bar_index, sidebar_index, body_index) = self.child_indices();
        let app_bar_height = self.app_bar_height().min(constraints.max.height);
        let content_height = if constraints.max.height.is_finite() {
            (constraints.max.height - app_bar_height).max(0.0)
        } else {
            f32::INFINITY
        };
        let sidebar_width = self.sidebar_width_for(constraints.max.width).unwrap_or(0.0);

        if Some(index) == app_bar_index {
            BoxConstraints::loose(Size::new(constraints.max.width, app_bar_height))
        } else if Some(index) == sidebar_index {
            BoxConstraints::loose(Size::new(sidebar_width, content_height))
        } else if Some(index) == body_index {
            let body_width = if constraints.max.width.is_finite() {
                (constraints.max.width - sidebar_width).max(0.0)
            } else {
                f32::INFINITY
            };
            let body_min = Size::new(
                if body_width.is_finite() {
                    body_width
                } else {
                    0.0
                },
                if content_height.is_finite() {
                    content_height
                } else {
                    0.0
                },
            );
            BoxConstraints::new(body_min, Size::new(body_width, content_height))
        } else {
            BoxConstraints::loose(constraints.max)
        }
    }
}

impl Widget for Scaffold {
    fn children(&self) -> Vec<Child> {
        let mut children = Vec::with_capacity(
            usize::from(self.app_bar.is_some())
                + usize::from(self.sidebar.is_some())
                + usize::from(self.body.is_some() || self.body_builder.is_some()),
        );
        if let Some(app_bar) = &self.app_bar {
            children.push(Box::new(app_bar.clone()) as Child);
        }
        if let Some(sidebar) = &self.sidebar {
            children.push(Box::new(sidebar.clone()) as Child);
        }
        if let Some(builder) = &self.body_builder {
            children.push(builder.build());
        } else if let Some(body) = &self.body {
            children.push(Box::new(SharedWidget::new(Rc::clone(body))) as Child);
        }
        children
    }

    fn layout(&self, constraints: BoxConstraints) -> Size {
        let app_bar_height = self.app_bar_height();
        let sidebar_width = self.sidebar_width_for(constraints.max.width).unwrap_or(0.0);
        let body_width = if constraints.max.width.is_finite() {
            (constraints.max.width - sidebar_width).max(0.0)
        } else {
            f32::INFINITY
        };
        let body_height = if constraints.max.height.is_finite() {
            (constraints.max.height - app_bar_height).max(0.0)
        } else {
            f32::INFINITY
        };

        let body_constraints =
            BoxConstraints::new(Size::default(), Size::new(body_width, body_height));
        let body_size = if let Some(builder) = &self.body_builder {
            builder.build().layout(body_constraints)
        } else {
            self.body.as_ref().map_or(Size::default(), |body| {
                body.borrow().layout(body_constraints)
            })
        };

        let width = if constraints.max.width.is_finite() {
            constraints.max.width
        } else {
            body_size.width + sidebar_width
        };
        let height = if constraints.max.height.is_finite() {
            constraints.max.height
        } else {
            body_size.height + app_bar_height
        };

        constraints.constrain(Size::new(width, height))
    }

    fn child_offset(&self, index: usize, parent: Size, _child: Size) -> Offset {
        let (app_bar_index, sidebar_index, body_index) = self.child_indices();
        if Some(index) == app_bar_index {
            Offset::default()
        } else if Some(index) == sidebar_index {
            Offset::new(0.0, self.app_bar_height())
        } else if Some(index) == body_index {
            Offset::new(
                self.sidebar_width_for(parent.width).unwrap_or(0.0),
                self.app_bar_height(),
            )
        } else {
            Offset::default()
        }
    }

    fn handle_event(&mut self, event: &Event, bounds: Rect) -> bool {
        let Some(sidebar_bounds) = self.sidebar_bounds(bounds) else {
            return false;
        };
        self.sidebar
            .as_mut()
            .is_some_and(|sidebar| sidebar.handle_event(event, sidebar_bounds))
    }

    fn hit_test(&self, point: Offset, bounds: Rect) -> bool {
        let Some(sidebar_bounds) = self.sidebar_bounds(bounds) else {
            return false;
        };
        self.sidebar
            .as_ref()
            .is_some_and(|sidebar| sidebar.hit_test(point, sidebar_bounds))
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        core::{Offset, Rect, Size, Widget},
        events::{Event, PointerButton, PointerEvent, PointerPhase},
        layout::BoxConstraints,
        theme::{Theme, ThemeColors},
    };

    use super::{AppBar, Scaffold, Sidebar};

    struct FixedSize(Size);

    impl Widget for FixedSize {
        fn layout(&self, constraints: BoxConstraints) -> Size {
            constraints.constrain(self.0)
        }
    }

    struct FillsAvailable;

    impl Widget for FillsAvailable {
        fn layout(&self, constraints: BoxConstraints) -> Size {
            constraints.max
        }
    }

    #[test]
    fn scaffold_applies_app_bar_and_sidebar_layout() {
        let scaffold = Scaffold::new()
            .app_bar(AppBar::new("Shine"))
            .sidebar(Sidebar::new().width(120.0))
            .body(FixedSize(Size::new(40.0, 20.0)));

        let size = scaffold.layout(BoxConstraints::loose(Size::new(200.0, 120.0)));
        assert_eq!(size, Size::new(200.0, 120.0));
        assert_eq!(scaffold.app_bar_height(), 48.0);
        assert_eq!(scaffold.sidebar_width(), Some(120.0));
    }

    #[test]
    fn scaffold_collapses_sidebar_below_a_responsive_breakpoint() {
        let scaffold = Scaffold::new()
            .breakpoint(640.0)
            .app_bar(AppBar::new("Shine"))
            .sidebar(Sidebar::new().width(180.0))
            .body(FixedSize(Size::new(40.0, 20.0)));

        let size = scaffold.layout(BoxConstraints::loose(Size::new(480.0, 160.0)));
        assert_eq!(size, Size::new(480.0, 160.0));
        assert_eq!(scaffold.sidebar_width_for(480.0), None);
        assert_eq!(scaffold.sidebar_width_for(720.0), Some(180.0));
    }

    #[test]
    fn scaffold_tracks_theme_and_navigation_state() {
        let theme = Theme::new(
            ThemeColors::dark(),
            crate::theme::ThemeTypography::default(),
        );
        let scaffold = Scaffold::new()
            .theme(theme.clone())
            .selected_index(2)
            .app_bar(AppBar::new("Shine"))
            .sidebar(Sidebar::new().width(160.0));

        assert_eq!(scaffold.theme.colors(), theme.colors());
        assert_eq!(scaffold.selected_index_value(), 2);
    }

    #[test]
    fn scaffold_body_uses_content_bounds_under_app_bar_and_sidebar() {
        let mut tree = crate::core::Element::new(
            Scaffold::new()
                .app_bar(AppBar::new("Shine"))
                .sidebar(Sidebar::new().width(180.0).items(["Overview"]))
                .body(FillsAvailable),
        );
        let size = Size::new(960.0, 640.0);

        tree.set_bounds(Rect::new(0.0, 0.0, size.width, size.height));
        tree.layout_tree(BoxConstraints::tight(size));

        assert_eq!(tree.children().len(), 3);
        assert_eq!(
            tree.children()[0].bounds(),
            Rect::new(0.0, 0.0, 960.0, 48.0)
        );
        assert_eq!(
            tree.children()[1].bounds(),
            Rect::new(0.0, 48.0, 180.0, 592.0)
        );
        assert_eq!(
            tree.children()[2].bounds(),
            Rect::new(180.0, 48.0, 780.0, 592.0)
        );

        let mut display_list = crate::render::DisplayList::new();
        tree.paint_tree(&mut display_list);
        assert!(display_list.commands().iter().any(|command| matches!(
            command,
            crate::render::DrawCommand::Text(text) if text.text() == "Shine"
        )));
        assert!(display_list.commands().iter().any(|command| matches!(
            command,
            crate::render::DrawCommand::Text(text) if text.text() == "Overview"
        )));
    }

    #[test]
    fn scaffold_body_fills_remaining_viewport_with_intrinsic_content() {
        let mut tree = crate::core::Element::new(
            Scaffold::new()
                .app_bar(AppBar::new("Shine"))
                .sidebar(Sidebar::new().width(180.0))
                .body(FixedSize(Size::new(200.0, 40.0))),
        );
        let size = Size::new(960.0, 640.0);
        tree.set_bounds(Rect::new(0.0, 0.0, size.width, size.height));

        tree.layout_tree(BoxConstraints::tight(size));

        assert_eq!(
            tree.children()[2].bounds(),
            Rect::new(180.0, 48.0, 780.0, 592.0)
        );
    }

    #[test]
    fn scaffold_body_builder_creates_fresh_descriptions_on_rebuild() {
        use std::{cell::Cell, rc::Rc};

        let builds = Rc::new(Cell::new(0));
        let build_scaffold = || {
            let builds = builds.clone();
            Scaffold::new().body_builder(move || {
                builds.set(builds.get() + 1);
                FillsAvailable
            })
        };
        let mut tree = crate::core::Element::new(build_scaffold());
        let child_id = tree.children()[0].id();

        assert!(tree.rebuild(build_scaffold()));

        assert_eq!(builds.get(), 2);
        assert_eq!(tree.children()[0].id(), child_id);
    }

    #[test]
    fn sidebar_renders_navigation_items_with_a_selected_highlight() {
        let sidebar = Sidebar::new()
            .width(180.0)
            .items(["Overview", "Layout", "Settings"])
            .selected(1);
        let mut display_list = crate::render::DisplayList::new();
        sidebar.paint(Rect::new(0.0, 0.0, 180.0, 200.0), &mut display_list);

        assert!(display_list
            .commands()
            .iter()
            .any(|command| matches!(command, crate::render::DrawCommand::FillRoundedRect { color, .. } if *color == Theme::light().colors().primary)));
        assert!(display_list
            .commands()
            .iter()
            .any(|command| matches!(command, crate::render::DrawCommand::Text(text) if text.text() == "Overview")));
        assert!(display_list
            .commands()
            .iter()
            .any(|command| matches!(command, crate::render::DrawCommand::Text(text) if text.text() == "Layout" && text.color_value() == Theme::light().colors().surface)));
        assert!(display_list
            .commands()
            .iter()
            .any(|command| matches!(command, crate::render::DrawCommand::Text(text) if text.text() == "Settings")));
    }

    #[test]
    fn sidebar_child_builder_creates_fresh_descriptions() {
        use std::{cell::Cell, rc::Rc};

        let builds = Rc::new(Cell::new(0));
        let sidebar = Sidebar::new().child_builder({
            let builds = builds.clone();
            move || {
                builds.set(builds.get() + 1);
                FillsAvailable
            }
        });

        assert_eq!(sidebar.children().len(), 1);
        assert_eq!(sidebar.children().len(), 1);
        assert_eq!(builds.get(), 2);
    }

    #[test]
    fn scaffold_dispatches_sidebar_clicks_to_the_selected_item() {
        use std::{cell::Cell, rc::Rc};

        let selected = Rc::new(Cell::new(0));
        let selected_handle = selected.clone();
        let mut scaffold = Scaffold::new().app_bar(AppBar::new("Test")).sidebar(
            Sidebar::new()
                .items(["Overview", "Reports", "Settings"])
                .on_select(move |index| selected_handle.set(index)),
        );
        let bounds = Rect::new(0.0, 0.0, 960.0, 640.0);
        let position = Offset::new(32.0, 116.0);

        assert!(scaffold.handle_event(
            &Event::Pointer(
                PointerEvent::new(PointerPhase::Down, position).with_button(PointerButton::Left),
            ),
            bounds,
        ));
        assert!(scaffold.handle_event(
            &Event::Pointer(
                PointerEvent::new(PointerPhase::Up, position).with_button(PointerButton::Left),
            ),
            bounds,
        ));

        assert_eq!(selected.get(), 1);
    }

    #[test]
    fn scaffold_sidebar_press_survives_same_identity_rebuild() {
        use std::{cell::Cell, rc::Rc};

        let selected = Rc::new(Cell::new(0));
        let build = || {
            let selected_handle = selected.clone();
            Scaffold::new().app_bar(AppBar::new("Test")).sidebar(
                Sidebar::new()
                    .items(["Overview", "Reports", "Settings"])
                    .on_select(move |index| selected_handle.set(index)),
            )
        };
        let bounds = Rect::new(0.0, 0.0, 960.0, 640.0);
        let position = Offset::new(32.0, 116.0);
        let mut tree = crate::core::Element::new(build());
        tree.set_bounds(bounds);
        tree.layout_tree(BoxConstraints::tight(Size::new(
            bounds.width,
            bounds.height,
        )));

        assert!(tree.dispatch_event(&Event::Pointer(
            PointerEvent::new(PointerPhase::Down, position).with_button(PointerButton::Left),
        ),));
        assert!(tree.rebuild(build()));
        assert!(tree.dispatch_event(&Event::Pointer(
            PointerEvent::new(PointerPhase::Up, position).with_button(PointerButton::Left),
        ),));

        assert_eq!(selected.get(), 1);
    }

    #[test]
    fn scaffold_sidebar_participates_in_tab_focus_traversal() {
        use std::{cell::Cell, rc::Rc};

        let activated = Rc::new(Cell::new(usize::MAX));
        let build = || {
            let activated_handle = activated.clone();
            Scaffold::new().sidebar(
                Sidebar::new()
                    .items(["Overview", "Reports"])
                    .on_select(move |index| activated_handle.set(index)),
            )
        };
        let size = Size::new(960.0, 640.0);
        let mut tree = crate::core::Element::new(build());
        tree.set_bounds(Rect::new(0.0, 0.0, size.width, size.height));
        tree.layout_tree(BoxConstraints::tight(size));

        assert!(
            tree.dispatch_event(&Event::Key(crate::events::KeyEvent::named(
                crate::events::NamedKey::Tab,
                crate::events::ElementState::Pressed,
            )))
        );
        assert!(tree.has_focus());
        assert!(tree.rebuild(build()));
        assert!(tree.has_focus());

        let mut display_list = crate::render::DisplayList::new();
        tree.paint_tree(&mut display_list);
        assert!(display_list.commands().iter().any(|command| matches!(
            command,
            crate::render::DrawCommand::StrokeRoundedRect { width, .. } if *width == 2.0
        )));

        assert!(
            tree.dispatch_event(&Event::Key(crate::events::KeyEvent::named(
                crate::events::NamedKey::Enter,
                crate::events::ElementState::Pressed,
            )))
        );
        assert_eq!(activated.get(), 0);
    }
}
