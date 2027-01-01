//! Per-runtime microtask and post-frame scheduling.

use std::{cell::RefCell, collections::VecDeque, rc::Rc};

use crate::core::element::DirtyQueue;

type ScheduledTask = Box<dyn FnOnce() + 'static>;

/// Queues callbacks for the next runtime microtask or post-frame phase.
#[non_exhaustive]
pub struct Scheduler {
    dirty_queue: Rc<DirtyQueue>,
    microtasks: RefCell<VecDeque<ScheduledTask>>,
    post_frame: RefCell<VecDeque<ScheduledTask>>,
}

impl Scheduler {
    pub(crate) fn new(dirty_queue: Rc<DirtyQueue>) -> Self {
        Self {
            dirty_queue,
            microtasks: RefCell::new(VecDeque::new()),
            post_frame: RefCell::new(VecDeque::new()),
        }
    }

    /// Schedules work to run after the event phase and before build.
    pub fn post_microtask(&self, callback: impl FnOnce() + 'static) {
        self.microtasks.borrow_mut().push_back(Box::new(callback));
        self.dirty_queue.request_frame(true);
    }

    /// Schedules work to run after the current frame has been painted.
    pub fn post_frame(&self, callback: impl FnOnce() + 'static) {
        self.post_frame.borrow_mut().push_back(Box::new(callback));
        self.dirty_queue.request_frame(true);
    }

    pub(crate) fn run_microtasks(&self) {
        let tasks = self.microtasks.borrow_mut().drain(..).collect::<Vec<_>>();
        for task in tasks {
            task();
        }
    }

    pub(crate) fn run_post_frame(&self) {
        let tasks = self.post_frame.borrow_mut().drain(..).collect::<Vec<_>>();
        for task in tasks {
            task();
        }
    }

    pub(crate) fn has_pending(&self) -> bool {
        !self.microtasks.borrow().is_empty() || !self.post_frame.borrow().is_empty()
    }
}
