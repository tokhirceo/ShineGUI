//! Overlay entries: modal and non-modal layers shown above the app tree.
//!
//! An overlay entry is an ordinary widget subtree (ADR-0014). It uses the same element
//! tree, layout, rendering, events, state and lifecycle as the rest of the UI; the
//! runtime merely stacks it above the app root and routes input to it first.
//! [`OverlayController`] is the cloneable handle used to open entries from anywhere on the
//! UI thread (event handlers included).

use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    rc::{Rc, Weak},
};

use super::{Child, Color, Scope, Widget};

thread_local! {
    static NEXT_ENTRY: Cell<u64> = const { Cell::new(1) };
    static CURRENT: RefCell<Weak<OverlayShared>> = const { RefCell::new(Weak::new()) };
    // Elements are built before their runtime exists; the next runtime adopts this.
    static PENDING: RefCell<Option<Rc<OverlayShared>>> = const { RefCell::new(None) };
}

/// Identifies one overlay entry for its whole life.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct EntryId(u64);

impl EntryId {
    fn next() -> Self {
        NEXT_ENTRY.with(|next| {
            let id = next.get();
            next.set(id + 1);
            Self(id)
        })
    }
}

/// Whether an entry blocks input to everything underneath it.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Modality {
    /// Input outside the entry never reaches lower layers.
    Modal,
    /// Lower layers stay interactive; the entry only captures input on its own content.
    NonModal,
}

/// How an entry's content is placed inside the viewport.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OverlayAlignment {
    /// Top-left corner.
    TopLeft,
    /// Top edge, centered.
    TopCenter,
    /// Top-right corner.
    TopRight,
    /// Left edge, centered.
    CenterLeft,
    /// Centered both ways.
    Center,
    /// Right edge, centered.
    CenterRight,
    /// Bottom-left corner.
    BottomLeft,
    /// Bottom edge, centered.
    BottomCenter,
    /// Bottom-right corner.
    BottomRight,
}

impl OverlayAlignment {
    /// Horizontal and vertical factors in `0.0..=1.0`.
    pub fn factors(self) -> (f32, f32) {
        match self {
            Self::TopLeft => (0.0, 0.0),
            Self::TopCenter => (0.5, 0.0),
            Self::TopRight => (1.0, 0.0),
            Self::CenterLeft => (0.0, 0.5),
            Self::Center => (0.5, 0.5),
            Self::CenterRight => (1.0, 0.5),
            Self::BottomLeft => (0.0, 1.0),
            Self::BottomCenter => (0.5, 1.0),
            Self::BottomRight => (1.0, 1.0),
        }
    }
}

/// Requested presentation. Native windows and sheets are not available in v0.0.2: such
/// requests fall back to an in-window overlay and the handle reports the downgrade.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Presentation {
    /// Choose by platform capability (an in-window overlay today).
    #[default]
    Auto,
    /// An in-window overlay.
    Overlay,
    /// A separate native window (not yet available).
    Window,
    /// A platform sheet (not yet available).
    Sheet,
}

/// Describes an overlay entry to open.
#[non_exhaustive]
#[derive(Clone)]
pub struct OverlaySpec {
    pub(crate) builder: Rc<dyn Fn() -> Child>,
    pub(crate) modality: Modality,
    pub(crate) alignment: OverlayAlignment,
    pub(crate) barrier_color: Option<Color>,
    pub(crate) dismiss_on_escape: bool,
    pub(crate) dismiss_on_barrier_tap: bool,
    pub(crate) trap_focus: bool,
    pub(crate) presentation: Presentation,
}

impl OverlaySpec {
    /// Creates a modal entry whose content is produced by `builder`.
    ///
    /// The builder runs on every rebuild of the entry, so reading `State` in it keeps
    /// the entry reactive. Defaults: modal, centered, dimming barrier, Escape closes,
    /// barrier taps do not, focus is trapped.
    pub fn new<W: Widget + 'static>(builder: impl Fn() -> W + 'static) -> Self {
        Self {
            builder: Rc::new(move || Box::new(builder())),
            modality: Modality::Modal,
            alignment: OverlayAlignment::Center,
            barrier_color: Some(Color::new(0, 0, 0, 128)),
            dismiss_on_escape: true,
            dismiss_on_barrier_tap: false,
            trap_focus: true,
            presentation: Presentation::Auto,
        }
    }

    /// Makes the entry modal (the default).
    pub fn modal(mut self) -> Self {
        self.modality = Modality::Modal;
        self.trap_focus = true;
        if self.barrier_color.is_none() {
            self.barrier_color = Some(Color::new(0, 0, 0, 128));
        }
        self
    }

    /// Makes the entry non-modal: no barrier, no focus trap, Escape does not close it.
    pub fn non_modal(mut self) -> Self {
        self.modality = Modality::NonModal;
        self.trap_focus = false;
        self.barrier_color = None;
        self.dismiss_on_escape = false;
        self
    }

    /// Sets the content alignment.
    pub fn align(mut self, alignment: OverlayAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// Sets the barrier (scrim) color of a modal entry.
    pub fn barrier(mut self, color: Color) -> Self {
        self.barrier_color = Some(color);
        self
    }

    /// Chooses whether Escape closes the entry.
    pub fn dismiss_on_escape(mut self, dismiss: bool) -> Self {
        self.dismiss_on_escape = dismiss;
        self
    }

    /// Chooses whether a tap on the barrier closes the entry.
    pub fn dismiss_on_barrier_tap(mut self, dismiss: bool) -> Self {
        self.dismiss_on_barrier_tap = dismiss;
        self
    }

    /// Chooses whether Tab traversal stays inside the entry.
    pub fn trap_focus(mut self, trap: bool) -> Self {
        self.trap_focus = trap;
        self
    }

    /// Requests a presentation; unavailable ones fall back to an overlay.
    pub fn presentation(mut self, presentation: Presentation) -> Self {
        self.presentation = presentation;
        self
    }

    /// Returns the modality.
    pub fn modality(&self) -> Modality {
        self.modality
    }
}

pub(crate) struct ShowCommand {
    pub(crate) id: EntryId,
    pub(crate) spec: OverlaySpec,
    pub(crate) scope: Scope,
}

pub(crate) enum Command {
    Show(ShowCommand),
    Close(EntryId),
    BringToFront(EntryId),
}

/// State shared between controllers, handles and the runtime that applies commands.
type ClosedCallbacks = HashMap<EntryId, Vec<Box<dyn FnOnce()>>>;

pub(crate) struct OverlayShared {
    commands: RefCell<Vec<Command>>,
    open: RefCell<HashSet<EntryId>>,
    downgraded: RefCell<HashSet<EntryId>>,
    on_closed: RefCell<ClosedCallbacks>,
    requester: RefCell<Option<Rc<dyn Fn()>>>,
}

impl OverlayShared {
    fn create() -> Rc<Self> {
        Rc::new(Self {
            commands: RefCell::new(Vec::new()),
            open: RefCell::new(HashSet::new()),
            downgraded: RefCell::new(HashSet::new()),
            on_closed: RefCell::new(HashMap::new()),
            requester: RefCell::new(None),
        })
    }

    /// Called by a new runtime: adopts the controller state handed out before it existed.
    pub(crate) fn adopt() -> Rc<Self> {
        let shared = PENDING
            .with(|pending| pending.borrow_mut().take())
            .unwrap_or_else(Self::create);
        CURRENT.with(|current| *current.borrow_mut() = Rc::downgrade(&shared));
        shared
    }

    /// Returns the live runtime's state, or a pending one the next runtime will adopt.
    pub(crate) fn current() -> Option<Rc<OverlayShared>> {
        if let Some(shared) = CURRENT.with(|current| current.borrow().upgrade()) {
            return Some(shared);
        }
        Some(PENDING.with(|pending| {
            pending
                .borrow_mut()
                .get_or_insert_with(Self::create)
                .clone()
        }))
    }

    pub(crate) fn set_requester(&self, requester: Rc<dyn Fn()>) {
        *self.requester.borrow_mut() = Some(requester);
    }

    fn request_frame(&self) {
        let requester = self.requester.borrow().clone();
        if let Some(requester) = requester {
            requester();
        }
    }

    pub(crate) fn take_commands(&self) -> Vec<Command> {
        std::mem::take(&mut *self.commands.borrow_mut())
    }

    pub(crate) fn has_commands(&self) -> bool {
        !self.commands.borrow().is_empty()
    }

    pub(crate) fn request_close(&self, id: EntryId) {
        if self.open.borrow().contains(&id) {
            self.commands.borrow_mut().push(Command::Close(id));
            self.request_frame();
        }
    }

    pub(crate) fn handle_for(self: &Rc<Self>, id: EntryId) -> OverlayHandle {
        OverlayHandle {
            id,
            shared: Rc::downgrade(self),
        }
    }

    /// Marks an entry closed and returns its `on_closed` callbacks for the runtime to run.
    pub(crate) fn finish_close(&self, id: EntryId) -> Vec<Box<dyn FnOnce()>> {
        self.open.borrow_mut().remove(&id);
        self.downgraded.borrow_mut().remove(&id);
        self.on_closed.borrow_mut().remove(&id).unwrap_or_default()
    }
}

/// Opens overlay entries. Cheap to clone and to move into callbacks.
#[derive(Clone)]
pub struct OverlayController {
    shared: Rc<OverlayShared>,
    scope: Scope,
}

impl OverlayController {
    pub(crate) fn new(shared: Rc<OverlayShared>, scope: Scope) -> Self {
        Self { shared, scope }
    }

    /// Returns the controller of the runtime on this thread, bound to `scope`.
    ///
    /// Entries opened through it inherit values provided in `scope` and are closed
    /// automatically when `scope` is disposed.
    pub fn current(scope: &Scope) -> Option<Self> {
        OverlayShared::current().map(|shared| Self::new(shared, scope.clone()))
    }

    /// Opens an entry above all existing ones and returns its handle.
    pub fn show(&self, spec: OverlaySpec) -> OverlayHandle {
        let id = EntryId::next();
        if !matches!(
            spec.presentation,
            Presentation::Auto | Presentation::Overlay
        ) {
            self.shared.downgraded.borrow_mut().insert(id);
        }
        self.shared.open.borrow_mut().insert(id);
        let handle = OverlayHandle {
            id,
            shared: Rc::downgrade(&self.shared),
        };
        let owner = handle.clone();
        self.scope.on_dispose(move || owner.close());
        self.shared
            .commands
            .borrow_mut()
            .push(Command::Show(ShowCommand {
                id,
                spec,
                scope: self.scope.clone(),
            }));
        self.shared.request_frame();
        handle
    }
}

/// A handle to an open dialog that can deliver a typed result when it closes.
pub struct DialogHandle<R> {
    slot: Rc<RefCell<Option<OverlayHandle>>>,
    result: Rc<RefCell<Option<R>>>,
}

impl<R> Clone for DialogHandle<R> {
    fn clone(&self) -> Self {
        Self {
            slot: self.slot.clone(),
            result: self.result.clone(),
        }
    }
}

impl<R: 'static> DialogHandle<R> {
    fn overlay(&self) -> Option<OverlayHandle> {
        self.slot.borrow().clone()
    }

    /// Closes the dialog without a result.
    pub fn close(&self) {
        if let Some(handle) = self.overlay() {
            handle.close();
        }
    }

    /// Stores `result` and closes the dialog.
    pub fn close_with(&self, result: R) {
        *self.result.borrow_mut() = Some(result);
        self.close();
    }

    /// Returns whether the dialog is open.
    pub fn is_open(&self) -> bool {
        self.overlay().is_some_and(|handle| handle.is_open())
    }

    /// Runs `callback` once when the dialog closes with `Some(result)` if
    /// [`DialogHandle::close_with`] was used, otherwise `None`.
    pub fn on_closed(&self, callback: impl FnOnce(Option<R>) + 'static) {
        let result = self.result.clone();
        if let Some(handle) = self.overlay() {
            handle.on_closed(move || callback(result.borrow_mut().take()));
        }
    }
}

impl OverlayController {
    /// Opens a modal dialog whose content is built by `builder`.
    ///
    /// The builder receives the dialog's own handle so buttons can call
    /// [`DialogHandle::close_with`]. Use [`OverlayController::show`] for full control over
    /// modality, alignment and dismissal.
    pub fn show_dialog<R: 'static, W: Widget + 'static>(
        &self,
        builder: impl Fn(&DialogHandle<R>) -> W + 'static,
    ) -> DialogHandle<R> {
        self.show_dialog_with(|spec| spec, builder)
    }

    /// Like [`OverlayController::show_dialog`], with `configure` adjusting the entry's
    /// [`OverlaySpec`] (alignment, barrier tap dismissal, focus trapping...).
    pub fn show_dialog_with<R: 'static, W: Widget + 'static>(
        &self,
        configure: impl FnOnce(OverlaySpec) -> OverlaySpec,
        builder: impl Fn(&DialogHandle<R>) -> W + 'static,
    ) -> DialogHandle<R> {
        let dialog = DialogHandle {
            slot: Rc::new(RefCell::new(None)),
            result: Rc::new(RefCell::new(None)),
        };
        let content = dialog.clone();
        let handle = self.show(configure(OverlaySpec::new(move || builder(&content))));
        *dialog.slot.borrow_mut() = Some(handle);
        dialog
    }
}

/// A handle to an open overlay entry. Holds no strong reference to the runtime.
#[derive(Clone)]
pub struct OverlayHandle {
    id: EntryId,
    shared: Weak<OverlayShared>,
}

impl OverlayHandle {
    /// Returns the entry's id.
    pub fn id(&self) -> EntryId {
        self.id
    }

    /// Closes the entry. Does nothing if it is already closed.
    pub fn close(&self) {
        let Some(shared) = self.shared.upgrade() else {
            return;
        };
        if !shared.open.borrow().contains(&self.id) {
            return;
        }
        shared.commands.borrow_mut().push(Command::Close(self.id));
        shared.request_frame();
    }

    /// Moves the entry above all others.
    pub fn bring_to_front(&self) {
        let Some(shared) = self.shared.upgrade() else {
            return;
        };
        if shared.open.borrow().contains(&self.id) {
            shared
                .commands
                .borrow_mut()
                .push(Command::BringToFront(self.id));
            shared.request_frame();
        }
    }

    /// Returns whether the entry is open (including one queued to open this frame).
    pub fn is_open(&self) -> bool {
        self.shared
            .upgrade()
            .is_some_and(|shared| shared.open.borrow().contains(&self.id))
    }

    /// Returns whether the requested presentation was unavailable and replaced by an overlay.
    pub fn was_downgraded(&self) -> bool {
        self.shared
            .upgrade()
            .is_some_and(|shared| shared.downgraded.borrow().contains(&self.id))
    }

    /// Runs `callback` once when the entry closes (immediately if it is already closed).
    pub fn on_closed(&self, callback: impl FnOnce() + 'static) {
        match self.shared.upgrade() {
            Some(shared) if shared.open.borrow().contains(&self.id) => {
                shared
                    .on_closed
                    .borrow_mut()
                    .entry(self.id)
                    .or_default()
                    .push(Box::new(callback));
            }
            _ => callback(),
        }
    }
}
