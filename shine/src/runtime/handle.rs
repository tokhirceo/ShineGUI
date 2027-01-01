//! Thread-safe access to the UI thread: [`UiHandle`] and typed [`Sender`] channels.
//!
//! The UI thread owns every `!Send` UI primitive (`State`, `Element`, callbacks). Other
//! threads talk to it only through `Send` messages: a [`Sender<T>`] queues `T` and wakes
//! the platform host; the registered callback then runs **on the UI thread**, during the
//! runtime's microtask phase and inside a single `batch`.

use std::{
    cell::RefCell,
    collections::VecDeque,
    error::Error as StdError,
    fmt,
    rc::{Rc, Weak},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

/// Callback that wakes the platform event loop from any thread.
pub type Waker = Arc<dyn Fn() + Send + Sync>;

/// Queue length at which a debug build warns about an unbounded backlog (OQ-004).
const BACKLOG_WARNING: usize = 10_000;

struct Shared {
    signal: AtomicBool,
    closed: AtomicBool,
    exit: AtomicBool,
    waker: Mutex<Option<Waker>>,
}

/// A `Send + Sync + Clone` handle that can wake the UI thread from anywhere.
#[derive(Clone)]
pub struct UiHandle {
    shared: Arc<Shared>,
}

impl fmt::Debug for UiHandle {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("UiHandle")
            .field("closed", &self.is_closed())
            .finish_non_exhaustive()
    }
}

impl UiHandle {
    /// Asks the UI thread to run a frame soon. Cheap and safe to call repeatedly.
    pub fn wake(&self) {
        self.shared.signal.store(true, Ordering::Release);
        let waker = self
            .shared
            .waker
            .lock()
            .map(|waker| waker.clone())
            .unwrap_or_default();
        if let Some(waker) = waker {
            waker();
        }
    }

    /// Asks the application to exit (for example after a confirmed "unsaved changes" dialog).
    pub fn request_exit(&self) {
        self.shared.exit.store(true, Ordering::Release);
        self.wake();
    }

    /// Returns whether the runtime this handle belongs to has been dropped.
    pub fn is_closed(&self) -> bool {
        self.shared.closed.load(Ordering::Acquire)
    }
}

/// Returned by [`Sender::send`] when the UI runtime no longer exists.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Closed;

impl fmt::Display for Closed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the UI runtime has shut down")
    }
}

impl StdError for Closed {}

/// A `Send` sender for messages that are delivered to a UI-thread callback.
///
/// Messages must be `Send`; `Rc`-based values are rejected at compile time:
///
/// ```compile_fail
/// let _: Option<shine_gui::runtime::Sender<std::rc::Rc<u8>>> = None;
/// ```
pub struct Sender<T: Send> {
    queue: Arc<Mutex<VecDeque<T>>>,
    handle: UiHandle,
}

impl<T: Send> Clone for Sender<T> {
    fn clone(&self) -> Self {
        Self {
            queue: self.queue.clone(),
            handle: self.handle.clone(),
        }
    }
}

impl<T: Send> Sender<T> {
    /// Queues `message` for the UI thread and wakes it.
    ///
    /// Returns [`Closed`] if the runtime has been dropped.
    pub fn send(&self, message: T) -> Result<(), Closed> {
        if self.handle.is_closed() {
            return Err(Closed);
        }
        let backlog = {
            let mut queue = self.queue.lock().map_err(|_| Closed)?;
            queue.push_back(message);
            queue.len()
        };
        if cfg!(debug_assertions) && backlog == BACKLOG_WARNING {
            eprintln!("shine: {BACKLOG_WARNING} undelivered UI messages are queued");
        }
        self.handle.wake();
        Ok(())
    }

    /// Returns the handle used to wake the UI thread.
    pub fn handle(&self) -> UiHandle {
        self.handle.clone()
    }
}

trait Drain {
    /// Delivers queued messages on the UI thread; returns how many were delivered.
    fn drain(&self) -> usize;
    /// Returns whether no sender can ever produce another message.
    fn is_finished(&self) -> bool;
}

struct Inbox<T: Send> {
    queue: Arc<Mutex<VecDeque<T>>>,
    callback: RefCell<Box<dyn FnMut(T)>>,
}

impl<T: Send> Drain for Inbox<T> {
    fn drain(&self) -> usize {
        let messages: Vec<T> = match self.queue.lock() {
            Ok(mut queue) => queue.drain(..).collect(),
            Err(_) => return 0,
        };
        let count = messages.len();
        let mut callback = self.callback.borrow_mut();
        for message in messages {
            callback(message);
        }
        count
    }

    fn is_finished(&self) -> bool {
        Arc::strong_count(&self.queue) == 1 && self.queue.lock().is_ok_and(|queue| queue.is_empty())
    }
}

/// UI-thread registry of inboxes, owned by the runtime.
pub(crate) struct Registry {
    shared: Arc<Shared>,
    inboxes: RefCell<Vec<Rc<dyn Drain>>>,
}

thread_local! {
    static CURRENT: RefCell<Weak<Registry>> = const { RefCell::new(Weak::new()) };
}

impl Registry {
    pub(crate) fn new() -> Rc<Self> {
        let registry = Rc::new(Self {
            shared: Arc::new(Shared {
                signal: AtomicBool::new(false),
                closed: AtomicBool::new(false),
                exit: AtomicBool::new(false),
                waker: Mutex::new(None),
            }),
            inboxes: RefCell::new(Vec::new()),
        });
        CURRENT.with(|current| *current.borrow_mut() = Rc::downgrade(&registry));
        registry
    }

    pub(crate) fn current() -> Option<Rc<Registry>> {
        CURRENT.with(|current| current.borrow().upgrade())
    }

    pub(crate) fn handle(&self) -> UiHandle {
        UiHandle {
            shared: self.shared.clone(),
        }
    }

    pub(crate) fn set_waker(&self, waker: Waker) {
        if let Ok(mut slot) = self.shared.waker.lock() {
            *slot = Some(waker);
        }
        if self.shared.signal.load(Ordering::Acquire) {
            self.handle().wake();
        }
    }

    pub(crate) fn take_exit(&self) -> bool {
        self.shared.exit.swap(false, Ordering::AcqRel)
    }

    pub(crate) fn close(&self) {
        self.shared.closed.store(true, Ordering::Release);
    }

    /// Returns and clears the "messages may be pending" flag.
    pub(crate) fn take_signal(&self) -> bool {
        self.shared.signal.swap(false, Ordering::AcqRel)
    }

    pub(crate) fn channel<T: Send + 'static>(
        &self,
        on_message: impl FnMut(T) + 'static,
    ) -> Sender<T> {
        let queue = Arc::new(Mutex::new(VecDeque::new()));
        self.inboxes.borrow_mut().push(Rc::new(Inbox {
            queue: queue.clone(),
            callback: RefCell::new(Box::new(on_message)),
        }));
        Sender {
            queue,
            handle: self.handle(),
        }
    }

    /// Drains every inbox on the UI thread. Returns the number of delivered messages.
    pub(crate) fn drain(&self) -> usize {
        let inboxes: Vec<_> = self.inboxes.borrow().clone();
        let delivered = inboxes.iter().map(|inbox| inbox.drain()).sum();
        self.inboxes
            .borrow_mut()
            .retain(|inbox| !inbox.is_finished());
        delivered
    }
}

/// Creates a channel whose callback runs on the current thread's UI runtime.
///
/// Must be called from the UI thread after a runtime exists (for example inside an event
/// handler or `App::run`'s root widget). Returns an error otherwise.
pub fn channel<T: Send + 'static>(
    on_message: impl FnMut(T) + 'static,
) -> Result<Sender<T>, crate::Error> {
    Registry::current()
        .map(|registry| registry.channel(on_message))
        .ok_or_else(|| crate::Error::Runtime("no UI runtime exists on this thread".into()))
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc, thread};

    use super::*;

    #[test]
    fn messages_from_other_threads_run_callbacks_on_the_ui_thread_in_order() {
        let registry = Registry::new();
        let received = Rc::new(RefCell::new(Vec::new()));
        let ui_thread = thread::current().id();
        let sink = received.clone();
        let sender = registry.channel(move |value: u32| {
            assert_eq!(thread::current().id(), ui_thread);
            sink.borrow_mut().push(value);
        });
        let handles: Vec<_> = (0..4)
            .map(|worker| {
                let sender = sender.clone();
                thread::spawn(move || {
                    for index in 0..25 {
                        sender.send(worker * 100 + index).unwrap();
                    }
                })
            })
            .collect();
        for handle in handles {
            handle.join().unwrap();
        }
        assert!(registry.take_signal());
        assert_eq!(registry.drain(), 100);
        let received = received.borrow();
        assert_eq!(received.len(), 100);
        for worker in 0..4 {
            let own: Vec<_> = received.iter().filter(|v| **v / 100 == worker).collect();
            assert!(
                own.windows(2).all(|pair| pair[0] < pair[1]),
                "per-sender order kept"
            );
        }
    }

    #[test]
    fn send_wakes_the_host_and_fails_after_close() {
        let registry = Registry::new();
        let wakes = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter = wakes.clone();
        registry.set_waker(Arc::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        }));
        let sender = registry.channel(|_: u8| {});
        sender.send(1).unwrap();
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
        registry.close();
        assert_eq!(sender.send(2), Err(Closed));
        assert!(sender.handle().is_closed());
    }

    #[test]
    fn finished_inboxes_are_released() {
        let registry = Registry::new();
        let delivered = Rc::new(Cell::new(0));
        let sink = delivered.clone();
        let sender = registry.channel(move |_: u8| sink.set(sink.get() + 1));
        sender.send(1).unwrap();
        drop(sender);
        registry.drain();
        assert_eq!(delivered.get(), 1);
        assert!(registry.inboxes.borrow().is_empty());
    }

    #[test]
    fn free_channel_fails_without_a_runtime() {
        let result = thread::spawn(|| channel(|_: u8| {}).is_err())
            .join()
            .unwrap();
        assert!(result);
    }
}
