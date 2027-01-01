//! Headless test harness: drive a UI without a window.
//!
//! [`Harness`] owns a [`UiRuntime`] and a fake [`Platform`], feeds it events, runs frames
//! and exposes the resulting display list, so widget, state and dialog behavior can be
//! tested in a few lines.
//!
//! ```
//! use shine_gui::testing::Harness;
//! use shine_gui::widgets::{Column, Text};
//!
//! let mut ui = Harness::new(Column::new().child(Text::new("hello")));
//! assert!(ui.find_text("hello").is_some());
//! ```

use std::{
    cell::{Cell, RefCell},
    fmt::Write as _,
    path::PathBuf,
    rc::Rc,
};

use crate::{
    core::{Element, Offset, OverlayController, Rect, Size, Widget},
    events::{
        ElementState, Event, Key, KeyEvent, Lifecycle, Modifiers, NamedKey, PointerButton,
        PointerEvent, PointerPhase, TextEvent,
    },
    platform::{Platform, PlatformCapabilities},
    render::{DisplayList, DrawCommand},
    runtime::{FrameRequester, UiRuntime},
};

/// A [`Platform`] that records what the runtime asked of it.
#[derive(Default)]
pub struct TestPlatform {
    capabilities: Cell<PlatformCapabilities>,
    redraws: Cell<usize>,
    ime_allowed: Cell<bool>,
}

impl TestPlatform {
    /// Returns how many redraws the runtime requested.
    pub fn redraw_requests(&self) -> usize {
        self.redraws.get()
    }

    /// Returns whether the UI last asked for text input composition.
    pub fn ime_allowed(&self) -> bool {
        self.ime_allowed.get()
    }

    /// Replaces the advertised capabilities.
    pub fn set_capabilities(&self, capabilities: PlatformCapabilities) {
        self.capabilities.set(capabilities);
    }
}

impl Platform for TestPlatform {
    fn capabilities(&self) -> PlatformCapabilities {
        self.capabilities.get()
    }

    fn request_redraw(&self) {
        self.redraws.set(self.redraws.get() + 1);
    }

    fn set_ime_allowed(&self, allowed: bool) {
        self.ime_allowed.set(allowed);
    }
}

struct PlatformRequester(Rc<TestPlatform>);

impl FrameRequester for PlatformRequester {
    fn request_redraw(&self) {
        self.0.request_redraw();
    }
}

/// Drives a widget tree without a window.
pub struct Harness {
    runtime: UiRuntime,
    platform: Rc<TestPlatform>,
    last: RefCell<Option<Rc<DisplayList>>>,
}

impl Harness {
    /// Creates a harness with an 800×600 viewport and desktop capabilities, and runs the
    /// first frame.
    pub fn new(root: impl Widget + 'static) -> Self {
        let platform = Rc::new(TestPlatform::default());
        platform.set_capabilities(PlatformCapabilities::desktop());
        let mut runtime = UiRuntime::new(Element::new(root));
        runtime.set_frame_requester(Rc::new(PlatformRequester(platform.clone())));
        runtime.set_viewport(Size::new(800.0, 600.0));
        let mut harness = Self {
            runtime,
            platform,
            last: RefCell::new(None),
        };
        harness.pump();
        harness
    }

    /// Resizes the viewport and runs a frame.
    pub fn resize(&mut self, size: Size) -> &mut Self {
        self.runtime.set_viewport(size);
        self.pump();
        self
    }

    /// Returns the underlying runtime for APIs the harness does not wrap.
    pub fn runtime(&mut self) -> &mut UiRuntime {
        &mut self.runtime
    }

    /// Returns the fake platform.
    pub fn platform(&self) -> &TestPlatform {
        &self.platform
    }

    /// Runs one frame (a no-op when nothing changed) and remembers its display list.
    pub fn pump(&mut self) -> &mut Self {
        if let Ok(Some(frame)) = self.runtime.frame() {
            *self.last.borrow_mut() = Some(Rc::new(frame.display_list().clone()));
        }
        self
    }

    fn send(&mut self, event: Event) {
        self.runtime.handle_event(&event);
    }

    /// Moves the pointer.
    pub fn move_to(&mut self, x: f32, y: f32) -> &mut Self {
        self.send(Event::Pointer(PointerEvent::new(
            PointerPhase::Move,
            Offset::new(x, y),
        )));
        self.pump()
    }

    /// Presses and releases the left button at `(x, y)`.
    pub fn click_at(&mut self, x: f32, y: f32) -> &mut Self {
        self.move_to(x, y);
        for phase in [PointerPhase::Down, PointerPhase::Up] {
            let event =
                PointerEvent::new(phase, Offset::new(x, y)).with_button(PointerButton::Left);
            self.send(Event::Pointer(event));
        }
        self.pump()
    }

    /// Scrolls the mouse wheel at `(x, y)`; positive `dy` scrolls up, like a physical wheel.
    pub fn scroll_at(&mut self, x: f32, y: f32, dy: f32) -> &mut Self {
        let mut event = PointerEvent::new(PointerPhase::Scroll, Offset::new(x, y));
        event.delta = Offset::new(0.0, dy);
        self.send(Event::Pointer(event));
        self.pump()
    }

    /// Clicks the center of the first painted text equal to `text`.
    ///
    /// # Panics
    ///
    /// Panics when no such text is painted.
    pub fn click_text(&mut self, text: &str) -> &mut Self {
        let bounds = self
            .find_text(text)
            .unwrap_or_else(|| panic!("no painted text {text:?}"));
        self.click_at(
            bounds.x + bounds.width / 2.0,
            bounds.y + bounds.height / 2.0,
        )
    }

    /// Presses and releases a named key.
    pub fn tap_key(&mut self, key: NamedKey) -> &mut Self {
        self.tap_key_with(key, Modifiers::default())
    }

    /// Presses and releases a named key with modifiers held.
    pub fn tap_key_with(&mut self, key: NamedKey, modifiers: Modifiers) -> &mut Self {
        for state in [ElementState::Pressed, ElementState::Released] {
            let event = KeyEvent::new(Key::Named(key), state).with_modifiers(modifiers);
            self.send(Event::Key(event));
        }
        self.pump()
    }

    /// Moves focus forward (Tab).
    pub fn tab(&mut self) -> &mut Self {
        self.tap_key(NamedKey::Tab)
    }

    /// Moves focus backward (Shift+Tab).
    pub fn shift_tab(&mut self) -> &mut Self {
        self.tap_key_with(
            NamedKey::Tab,
            Modifiers {
                shift: true,
                ..Modifiers::default()
            },
        )
    }

    /// Delivers typed text to the focused widget.
    pub fn type_text(&mut self, text: &str) -> &mut Self {
        self.send(Event::Text(TextEvent::new(text)));
        self.pump()
    }

    /// Delivers a lifecycle event (for example suspend and resume).
    pub fn lifecycle(&mut self, event: Lifecycle) -> &mut Self {
        self.send(Event::Lifecycle(event));
        self.pump()
    }

    /// Returns the controller for opening overlay entries.
    pub fn overlay(&self) -> OverlayController {
        self.runtime.overlay()
    }

    /// Returns how many overlay entries are open.
    pub fn overlay_count(&self) -> usize {
        self.runtime.overlay_entries().len()
    }

    /// Returns the most recent display list.
    pub fn display_list(&self) -> Rc<DisplayList> {
        self.last
            .borrow()
            .clone()
            .unwrap_or_else(|| Rc::new(DisplayList::new()))
    }

    /// Returns the bounds of the first painted text equal to `text`.
    pub fn find_text(&self, text: &str) -> Option<Rect> {
        self.display_list()
            .commands()
            .iter()
            .find_map(|command| match command {
                DrawCommand::Text(command) if command.text() == text => Some(command.bounds()),
                _ => None,
            })
    }

    /// Returns all painted texts in paint order.
    pub fn texts(&self) -> Vec<String> {
        self.display_list()
            .commands()
            .iter()
            .filter_map(|command| match command {
                DrawCommand::Text(command) => Some(command.text().to_owned()),
                _ => None,
            })
            .collect()
    }

    /// Renders the last display list as deterministic text, one command per line. Text
    /// commands record only the string and rounded origin (font-independent).
    pub fn snapshot(&self) -> String {
        let mut out = String::new();
        for command in self.display_list().commands() {
            match command {
                // Measured text width depends on installed fonts, so only the text and its
                // origin are recorded to keep snapshots portable across machines.
                DrawCommand::Text(text) => {
                    let bounds = text.bounds();
                    let _ = writeln!(
                        out,
                        "Text({:?}) at ({}, {})",
                        text.text(),
                        bounds.x.round(),
                        bounds.y.round()
                    );
                }
                other => {
                    let _ = writeln!(out, "{other:?}");
                }
            }
        }
        out
    }

    /// Compares [`Harness::snapshot`] with `tests/snapshots/<name>.txt` under the crate
    /// being tested. Set `UPDATE_SNAPSHOTS=1` to (re)write the file.
    ///
    /// # Panics
    ///
    /// Panics when the snapshot differs or does not exist.
    pub fn assert_snapshot(&self, name: &str) {
        let dir = std::env::var_os("CARGO_MANIFEST_DIR")
            .map_or_else(|| PathBuf::from("."), PathBuf::from)
            .join("tests")
            .join("snapshots");
        let path = dir.join(format!("{name}.txt"));
        let actual = self.snapshot();
        if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
            std::fs::create_dir_all(&dir).expect("create snapshot directory");
            std::fs::write(&path, &actual).expect("write snapshot");
            return;
        }
        let expected = std::fs::read_to_string(&path).unwrap_or_else(|_| {
            panic!("missing snapshot {path:?}; run with UPDATE_SNAPSHOTS=1 to create it")
        });
        assert_eq!(
            expected, actual,
            "snapshot {name:?} differs (UPDATE_SNAPSHOTS=1 to accept)"
        );
    }
}
