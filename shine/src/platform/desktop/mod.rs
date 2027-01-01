//! Desktop windowing and software-buffer host.

use std::{
    error::Error,
    io,
    num::NonZeroU32,
    rc::{Rc, Weak},
};

use softbuffer::{Context, Surface};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalPosition, PhysicalSize},
    event::{ElementState, Ime, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{Key as WinitKey, ModifiersState, NamedKey as WinitNamedKey, PhysicalKey},
    window::{Window, WindowAttributes, WindowId},
};

use crate::{
    core::{Color, Offset, Size},
    events::{
        ElementState as UiElementState, Event, EventResult, ImeEvent, Key, KeyCode, KeyEvent,
        Modifiers, NamedKey, PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase,
        TextEvent, WindowEvent as UiWindowEvent,
    },
    render::{RenderTarget, Renderer, SoftwareRenderer},
    runtime::{FrameRequester, UiRuntime},
    window::{CloseBehavior, WindowConfig},
};

const BACKGROUND_COLOR: u32 = 0x00202020;

type DesktopWindow = Rc<Window>;
type DesktopContext = Context<DesktopWindow>;
type DesktopSurface = Surface<DesktopWindow, DesktopWindow>;

struct WindowFrameRequester(Weak<Window>);

impl FrameRequester for WindowFrameRequester {
    fn request_redraw(&self) {
        if let Some(window) = self.0.upgrade() {
            window.request_redraw();
        }
    }
}

/// Events posted to the event loop from other threads.
#[derive(Clone, Copy, Debug)]
enum UserEvent {
    /// A background thread queued work for the UI thread.
    Wake,
}

pub(super) fn run(config: WindowConfig, runtime: Option<UiRuntime>) -> Result<(), Box<dyn Error>> {
    let event_loop = EventLoop::<UserEvent>::with_user_event().build()?;
    let mut host = DesktopHost::new(config, runtime);
    if let Some(runtime) = host.runtime.as_mut() {
        let proxy = event_loop.create_proxy();
        runtime.set_waker(std::sync::Arc::new(move || {
            let _ = proxy.send_event(UserEvent::Wake);
        }));
    }
    event_loop.run_app(&mut host)?;

    match host.error {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

struct DesktopHost {
    config: WindowConfig,
    runtime: Option<UiRuntime>,
    window: Option<DesktopWindow>,
    _context: Option<DesktopContext>,
    surface: Option<DesktopSurface>,
    surface_size: Option<PhysicalSize<u32>>,
    cursor_position: Offset,
    modifiers: ModifiersState,
    error: Option<Box<dyn Error>>,
}

impl DesktopHost {
    fn new(config: WindowConfig, runtime: Option<UiRuntime>) -> Self {
        Self {
            config,
            runtime,
            window: None,
            _context: None,
            surface: None,
            surface_size: None,
            cursor_position: Offset::default(),
            modifiers: ModifiersState::empty(),
            error: None,
        }
    }

    fn dispatch_ui_event(&mut self, event: &Event) -> EventResult {
        self.runtime
            .as_mut()
            .map_or(EventResult::Ignored, |runtime| runtime.handle_event(event))
    }

    fn create_window(&mut self, event_loop: &ActiveEventLoop) -> Result<(), Box<dyn Error>> {
        let attributes = window_attributes(&self.config)?;
        let window = Rc::new(event_loop.create_window(attributes)?);
        window.set_ime_allowed(true);
        let context = Context::new(window.clone())?;
        let surface = Surface::new(&context, window.clone())?;

        self.window = Some(window.clone());
        self._context = Some(context);
        self.surface = Some(surface);
        if let Some(runtime) = self.runtime.as_mut() {
            runtime.set_frame_requester(Rc::new(WindowFrameRequester(Rc::downgrade(&window))));
            self.sync_runtime_viewport();
            let _ = self.dispatch_ui_event(&Event::Lifecycle(crate::events::Lifecycle::Resumed));
        } else {
            window.request_redraw();
        }
        Ok(())
    }

    fn sync_runtime_viewport(&mut self) {
        let Some(window) = self.window.as_ref() else {
            return;
        };
        let size = window.inner_size();
        let logical = Size::new(
            (size.width as f64 / window.scale_factor()) as f32,
            (size.height as f64 / window.scale_factor()) as f32,
        );
        let Some(runtime) = self.runtime.as_mut() else {
            return;
        };
        runtime.set_scale_factor(window.scale_factor() as f32);
        runtime.set_viewport(logical);
    }

    fn redraw(&mut self) -> Result<(), Box<dyn Error>> {
        let Some(window) = self.window.as_ref() else {
            return Ok(());
        };
        let size = window.inner_size();

        let (Some(width), Some(height)) =
            (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
        else {
            return Ok(());
        };

        let surface = self.surface.as_mut().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotConnected,
                "window surface is not initialized",
            )
        })?;
        if self.surface_size != Some(size) {
            surface.resize(width, height)?;
            self.surface_size = Some(size);
        }

        let frame = if let Some(runtime) = self.runtime.as_mut() {
            let Some(frame) = runtime.frame()? else {
                return Ok(());
            };
            let scale_factor = window.scale_factor() as f32;
            let mut render_target = RenderTarget::new(width.get(), height.get())?;
            let mut renderer = SoftwareRenderer;
            renderer.render(frame.display_list(), &mut render_target, scale_factor)?;
            render_target
        } else {
            RenderTarget::new(width.get(), height.get())?
        };

        let mut buffer = surface.buffer_mut()?;
        buffer.fill(BACKGROUND_COLOR);
        for (target, pixel) in buffer.iter_mut().zip(frame.pixels()) {
            *target = softbuffer_pixel(*pixel);
        }
        buffer.present()?;
        Ok(())
    }

    fn request_redraw(&self) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    fn exit_if_requested(&mut self, event_loop: &ActiveEventLoop) {
        if self
            .runtime
            .as_ref()
            .is_some_and(UiRuntime::take_exit_request)
        {
            event_loop.exit();
        }
    }

    fn handle_close_requested(&mut self, event_loop: &ActiveEventLoop) {
        match self.config.close_behavior() {
            CloseBehavior::ExitApp | CloseBehavior::CloseView => event_loop.exit(),
            CloseBehavior::Custom => {
                let handled = self.dispatch_ui_event(&Event::Window(UiWindowEvent::CloseRequested))
                    == EventResult::Handled;
                if !handled {
                    event_loop.exit();
                }
            }
        }
    }

    fn exit_with_error(&mut self, event_loop: &ActiveEventLoop, error: Box<dyn Error>) {
        self.error = Some(error);
        event_loop.exit();
    }
}

impl ApplicationHandler<UserEvent> for DesktopHost {
    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Wake => {
                self.request_redraw();
                self.exit_if_requested(_event_loop);
            }
        }
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.error.is_some() {
            return;
        }

        if self.window.is_none() {
            if let Err(error) = self.create_window(event_loop) {
                self.exit_with_error(event_loop, error);
            }
        } else {
            self.sync_runtime_viewport();
            let _ = self.dispatch_ui_event(&Event::Lifecycle(crate::events::Lifecycle::Resumed));
            if self.runtime.is_none() {
                self.request_redraw();
            }
        }
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        let _ = self.dispatch_ui_event(&Event::Lifecycle(crate::events::Lifecycle::Suspended));
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        if self.window.as_ref().map(|window| window.id()) != Some(window_id) {
            return;
        }

        match event {
            WindowEvent::CloseRequested => self.handle_close_requested(event_loop),
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                self.sync_runtime_viewport();
                if self.runtime.is_none() {
                    self.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => {
                if let Err(error) = self.redraw() {
                    self.exit_with_error(event_loop, error);
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let position = logical_position(
                    position,
                    self.window
                        .as_ref()
                        .map_or(1.0, |window| window.scale_factor()),
                );
                self.cursor_position = position;
                let event = convert_pointer_event(
                    PointerPhase::Move,
                    position,
                    None,
                    Offset::default(),
                    modifiers_from_winit(self.modifiers),
                );
                let _ = self.dispatch_ui_event(&event);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let phase = match state {
                    ElementState::Pressed => PointerPhase::Down,
                    ElementState::Released => PointerPhase::Up,
                };
                let button_kind = match button {
                    MouseButton::Left => Some(PointerButton::Left),
                    MouseButton::Middle => Some(PointerButton::Middle),
                    MouseButton::Right => Some(PointerButton::Right),
                    _ => None,
                };
                let event = convert_pointer_event(
                    phase,
                    self.cursor_position,
                    button_kind,
                    Offset::default(),
                    modifiers_from_winit(self.modifiers),
                );
                let _ = self.dispatch_ui_event(&event);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let scale_factor = self
                    .window
                    .as_ref()
                    .map_or(1.0, |window| window.scale_factor());
                let scroll = match delta {
                    MouseScrollDelta::LineDelta(x, y) => Offset::new(x * 16.0, y * 16.0),
                    MouseScrollDelta::PixelDelta(pos) => {
                        Offset::new((pos.x / scale_factor) as f32, (pos.y / scale_factor) as f32)
                    }
                };
                let event = convert_pointer_event(
                    PointerPhase::Scroll,
                    self.cursor_position,
                    None,
                    scroll,
                    modifiers_from_winit(self.modifiers),
                );
                let _ = self.dispatch_ui_event(&event);
            }
            WindowEvent::Touch(touch) => {
                let phase = touch_phase_for_pointer(touch.phase);
                let scale_factor = self
                    .window
                    .as_ref()
                    .map_or(1.0, |window| window.scale_factor());
                let position = logical_position(touch.location, scale_factor);
                let button = matches!(
                    phase,
                    PointerPhase::Down | PointerPhase::Up | PointerPhase::Cancel
                )
                .then_some(PointerButton::Left);
                let event = convert_pointer_event_for(
                    phase,
                    position,
                    button,
                    Offset::default(),
                    PointerId(touch.id),
                    PointerKind::Touch,
                    modifiers_from_winit(self.modifiers),
                );
                let _ = self.dispatch_ui_event(&event);
            }
            WindowEvent::Ime(ime) => {
                let event = Event::Ime(convert_ime_event(ime));
                let _ = self.dispatch_ui_event(&event);
            }
            WindowEvent::KeyboardInput {
                event: key_event, ..
            } => {
                let key = logical_key(&key_event.logical_key);
                let text = key_event.text.as_ref().map(ToString::to_string);
                let modifiers = modifiers_from_winit(self.modifiers);
                let state = match key_event.state {
                    ElementState::Pressed => UiElementState::Pressed,
                    ElementState::Released => UiElementState::Released,
                };
                let event = Event::Key(
                    KeyEvent::new(key, state)
                        .with_code(physical_key_code(&key_event.physical_key))
                        .with_modifiers(modifiers)
                        .with_repeat(key_event.repeat),
                );
                let _ = self.dispatch_ui_event(&event);
                if should_dispatch_text(
                    state == UiElementState::Pressed,
                    text.as_deref(),
                    modifiers,
                ) && let Some(text) = text
                {
                    let text_event = Event::Text(TextEvent::new(text));
                    let _ = self.dispatch_ui_event(&text_event);
                }
            }
            WindowEvent::CursorLeft { .. } => {
                self.cursor_position = Offset::default();
                let event = Event::Window(UiWindowEvent::PointerLeft);
                let _ = self.dispatch_ui_event(&event);
            }
            WindowEvent::Focused(focused) => {
                if !focused {
                    self.cursor_position = Offset::default();
                }
                let event = Event::Window(UiWindowEvent::Focused(focused));
                let _ = self.dispatch_ui_event(&event);
            }
            _ => {}
        }
    }
}

fn softbuffer_pixel(color: Color) -> u32 {
    ((color.r as u32) << 16) | ((color.g as u32) << 8) | (color.b as u32)
}

fn logical_position(position: PhysicalPosition<f64>, scale_factor: f64) -> Offset {
    Offset::new(
        (position.x / scale_factor) as f32,
        (position.y / scale_factor) as f32,
    )
}

fn convert_pointer_event(
    phase: PointerPhase,
    position: Offset,
    button: Option<PointerButton>,
    delta: Offset,
    modifiers: Modifiers,
) -> Event {
    convert_pointer_event_for(
        phase,
        position,
        button,
        delta,
        PointerId::MOUSE,
        PointerKind::Mouse,
        modifiers,
    )
}

fn convert_pointer_event_for(
    phase: PointerPhase,
    position: Offset,
    button: Option<PointerButton>,
    delta: Offset,
    id: PointerId,
    kind: PointerKind,
    modifiers: Modifiers,
) -> Event {
    let mut event = PointerEvent::new(phase, position)
        .with_id(id)
        .with_kind(kind)
        .with_delta(delta)
        .with_modifiers(modifiers);
    if let Some(button) = button {
        event = event.with_button(button);
    }
    Event::Pointer(event)
}

fn modifiers_from_winit(modifiers: ModifiersState) -> Modifiers {
    Modifiers::new()
        .with_shift(modifiers.contains(ModifiersState::SHIFT))
        .with_ctrl(modifiers.contains(ModifiersState::CONTROL))
        .with_alt(modifiers.contains(ModifiersState::ALT))
        .with_meta(modifiers.contains(ModifiersState::SUPER))
}

fn logical_key(key: &WinitKey) -> Key {
    match key {
        WinitKey::Named(named) => match named {
            WinitNamedKey::Tab => Key::Named(NamedKey::Tab),
            WinitNamedKey::Enter => Key::Named(NamedKey::Enter),
            WinitNamedKey::Space => Key::Named(NamedKey::Space),
            WinitNamedKey::Backspace => Key::Named(NamedKey::Backspace),
            WinitNamedKey::Delete => Key::Named(NamedKey::Delete),
            WinitNamedKey::Escape => Key::Named(NamedKey::Escape),
            WinitNamedKey::ArrowLeft => Key::Named(NamedKey::ArrowLeft),
            WinitNamedKey::ArrowRight => Key::Named(NamedKey::ArrowRight),
            WinitNamedKey::ArrowUp => Key::Named(NamedKey::ArrowUp),
            WinitNamedKey::ArrowDown => Key::Named(NamedKey::ArrowDown),
            WinitNamedKey::Home => Key::Named(NamedKey::Home),
            WinitNamedKey::End => Key::Named(NamedKey::End),
            WinitNamedKey::PageUp => Key::Named(NamedKey::PageUp),
            WinitNamedKey::PageDown => Key::Named(NamedKey::PageDown),
            WinitNamedKey::Insert => Key::Named(NamedKey::Insert),
            _ => Key::Unidentified,
        },
        WinitKey::Character(text) => Key::Character(text.to_string()),
        _ => Key::Unidentified,
    }
}

fn physical_key_code(key: &PhysicalKey) -> KeyCode {
    match key {
        PhysicalKey::Code(code) => KeyCode::new(format!("{code:?}")),
        PhysicalKey::Unidentified(_) => KeyCode::unidentified(),
    }
}

fn convert_ime_event(event: Ime) -> ImeEvent {
    match event {
        Ime::Enabled => ImeEvent::Enabled,
        Ime::Preedit(text, selection) => ImeEvent::Preedit(text, selection),
        Ime::Commit(text) => ImeEvent::Commit(text),
        Ime::Disabled => ImeEvent::Disabled,
    }
}

fn touch_phase_for_pointer(phase: TouchPhase) -> PointerPhase {
    match phase {
        TouchPhase::Started => PointerPhase::Down,
        TouchPhase::Moved => PointerPhase::Move,
        TouchPhase::Ended => PointerPhase::Up,
        TouchPhase::Cancelled => PointerPhase::Cancel,
    }
}

fn should_dispatch_text(pressed: bool, text: Option<&str>, modifiers: Modifiers) -> bool {
    let modifier_shortcut = modifiers.meta || (modifiers.ctrl ^ modifiers.alt);
    pressed
        && text.is_some_and(|text| !text.is_empty() && !text.chars().any(char::is_control))
        && !modifier_shortcut
}

fn window_attributes(config: &WindowConfig) -> Result<WindowAttributes, io::Error> {
    let mut attributes = Window::default_attributes()
        .with_title(config.title())
        .with_inner_size(logical_size(config.window_size())?)
        .with_resizable(config.resizable());

    if let Some(position) = config.window_position() {
        attributes = attributes.with_position(logical_window_position(position)?);
    }

    if let Some(size) = config.min_window_size() {
        attributes = attributes.with_min_inner_size(logical_size(size)?);
    }

    if let Some(size) = config.max_window_size() {
        attributes = attributes.with_max_inner_size(logical_size(size)?);
    }

    if let (Some(min), Some(max)) = (config.min_window_size(), config.max_window_size())
        && (min.width > max.width || min.height > max.height)
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "minimum window size must not exceed maximum window size",
        ));
    }

    Ok(attributes)
}

fn logical_size(size: Size) -> Result<LogicalSize<f64>, io::Error> {
    if !size.width.is_finite()
        || !size.height.is_finite()
        || size.width <= 0.0
        || size.height <= 0.0
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "window dimensions must be finite and greater than zero",
        ));
    }

    Ok(LogicalSize::new(size.width as f64, size.height as f64))
}

fn logical_window_position(
    position: Offset,
) -> Result<winit::dpi::LogicalPosition<f64>, io::Error> {
    if !position.x.is_finite() || !position.y.is_finite() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "window position must be finite",
        ));
    }

    Ok(winit::dpi::LogicalPosition::new(
        position.x as f64,
        position.y as f64,
    ))
}

#[cfg(test)]
mod tests {
    use std::io::ErrorKind;

    use super::{
        convert_ime_event, convert_pointer_event, convert_pointer_event_for, logical_key,
        logical_position, logical_size, logical_window_position, physical_key_code,
        should_dispatch_text, softbuffer_pixel, touch_phase_for_pointer, window_attributes,
    };
    use crate::{
        core::{Color, Offset, Size},
        events::{Event, Modifiers, PointerPhase},
        window::WindowConfig,
    };
    use winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition, Position};
    use winit::{
        event::{Ime, TouchPhase},
        keyboard::{
            Key as WinitKey, KeyCode as WinitKeyCode, NamedKey as WinitNamedKey, PhysicalKey,
        },
    };

    #[test]
    fn logical_and_physical_winit_keys_map_to_typed_keys() {
        assert_eq!(
            logical_key(&WinitKey::Named(WinitNamedKey::Tab)),
            crate::events::Key::Named(crate::events::NamedKey::Tab)
        );
        assert_eq!(
            logical_key(&WinitKey::Character("ж".into())),
            crate::events::Key::Character("ж".to_owned())
        );
        assert_eq!(
            logical_key(&WinitKey::Named(WinitNamedKey::F1)),
            crate::events::Key::Unidentified
        );
        assert_eq!(
            physical_key_code(&PhysicalKey::Code(WinitKeyCode::KeyX)).as_str(),
            "KeyX"
        );
        assert_eq!(
            physical_key_code(&PhysicalKey::Unidentified(
                winit::keyboard::NativeKeyCode::Unidentified,
            )),
            crate::events::KeyCode::unidentified()
        );
    }

    #[test]
    fn ime_and_touch_phases_are_converted_without_loss() {
        assert_eq!(
            convert_ime_event(Ime::Preedit("kana".to_owned(), Some((1, 3)))),
            crate::events::ImeEvent::Preedit("kana".to_owned(), Some((1, 3)))
        );
        assert_eq!(
            convert_ime_event(Ime::Commit("かな".to_owned())),
            crate::events::ImeEvent::Commit("かな".to_owned())
        );
        assert_eq!(
            touch_phase_for_pointer(TouchPhase::Started),
            PointerPhase::Down
        );
        assert_eq!(
            touch_phase_for_pointer(TouchPhase::Moved),
            PointerPhase::Move
        );
        assert_eq!(touch_phase_for_pointer(TouchPhase::Ended), PointerPhase::Up);
        assert_eq!(
            touch_phase_for_pointer(TouchPhase::Cancelled),
            PointerPhase::Cancel
        );

        let Event::Pointer(pointer) = convert_pointer_event_for(
            PointerPhase::Down,
            Offset::new(4.0, 5.0),
            Some(crate::events::PointerButton::Left),
            Offset::default(),
            crate::events::PointerId(7),
            crate::events::PointerKind::Touch,
            Modifiers::new().with_shift(true),
        ) else {
            unreachable!("pointer conversion should return a pointer event");
        };
        assert_eq!(pointer.id, crate::events::PointerId(7));
        assert_eq!(pointer.kind, crate::events::PointerKind::Touch);
        assert!(pointer.modifiers.shift);
    }

    #[test]
    fn mouse_pointer_conversion_preserves_active_modifiers() {
        let Event::Pointer(pointer) = convert_pointer_event(
            PointerPhase::Move,
            Offset::new(4.0, 5.0),
            None,
            Offset::default(),
            Modifiers::new().with_ctrl(true),
        ) else {
            unreachable!("pointer conversion should return a pointer event");
        };

        assert_eq!(pointer.id, crate::events::PointerId::MOUSE);
        assert_eq!(pointer.kind, crate::events::PointerKind::Mouse);
        assert!(pointer.modifiers.ctrl);
    }

    #[test]
    fn text_input_uses_platform_text_and_ignores_key_release() {
        assert!(should_dispatch_text(true, Some(" "), Modifiers::default()));
        assert!(!should_dispatch_text(
            true,
            Some("\u{8}"),
            Modifiers::default()
        ));
        assert!(!should_dispatch_text(true, None, Modifiers::default()));
        assert!(!should_dispatch_text(
            false,
            Some("x"),
            Modifiers::default()
        ));
        assert!(!should_dispatch_text(
            true,
            Some("c"),
            Modifiers::new().with_ctrl(true),
        ));
        assert!(!should_dispatch_text(
            true,
            Some("x"),
            Modifiers::new().with_alt(true),
        ));
        assert!(!should_dispatch_text(
            true,
            Some("x"),
            Modifiers::new().with_meta(true),
        ));
        assert!(should_dispatch_text(
            true,
            Some("@"),
            Modifiers::new().with_ctrl(true).with_alt(true),
        ));
    }

    #[test]
    fn pointer_positions_are_converted_from_physical_to_logical_pixels() {
        assert_eq!(
            logical_position(PhysicalPosition::new(300.0, 150.0), 1.5),
            crate::core::Offset::new(200.0, 100.0)
        );
    }

    #[test]
    fn softbuffer_pixel_matches_the_backend_rgb_layout() {
        assert_eq!(softbuffer_pixel(Color::new(10, 20, 30, 255)), 0x000a141e);
    }

    #[test]
    fn logical_size_preserves_positive_dimensions() {
        assert_eq!(
            logical_size(Size::new(640.0, 480.0)).unwrap(),
            LogicalSize::new(640.0, 480.0)
        );
    }

    #[test]
    fn logical_size_rejects_non_positive_or_non_finite_dimensions() {
        for size in [
            Size::new(0.0, 10.0),
            Size::new(10.0, -1.0),
            Size::new(f32::NAN, 10.0),
            Size::new(10.0, f32::INFINITY),
        ] {
            assert_eq!(
                logical_size(size).unwrap_err().kind(),
                ErrorKind::InvalidInput
            );
        }
    }

    #[test]
    fn window_attributes_reject_inconsistent_size_limits() {
        let config = WindowConfig::new()
            .with_min_window_size(Size::new(800.0, 600.0))
            .with_max_window_size(Size::new(700.0, 500.0));

        assert_eq!(
            window_attributes(&config).unwrap_err().kind(),
            ErrorKind::InvalidInput
        );
    }

    #[test]
    fn window_attributes_apply_initial_position() {
        let config = WindowConfig::new().with_window_position(Offset::new(160.0, 90.0));
        let attributes = window_attributes(&config).unwrap();

        assert!(matches!(
            attributes.position,
            Some(Position::Logical(LogicalPosition { x, y })) if x == 160.0 && y == 90.0
        ));
        assert_eq!(
            logical_window_position(Offset::new(160.0, 90.0)).unwrap(),
            LogicalPosition::new(160.0, 90.0)
        );
    }
}
