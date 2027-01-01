//! Time-based progress ticks for UI animations.
//!
//! Shine has no animation system yet, so a short-lived thread sends progress values to the
//! UI thread through a `shine::runtime::Sender`; the callback updates a `State` and the
//! normal frame pipeline redraws.

use std::{cell::Cell, thread, time::Duration};

thread_local! {
    static ENABLED: Cell<bool> = const { Cell::new(true) };
}

/// Turns animations on or off for the current thread (tests switch them off).
pub fn set_enabled(enabled: bool) {
    ENABLED.with(|flag| flag.set(enabled));
}

/// Calls `on_tick` on the UI thread with `1/steps, 2/steps, …, 1.0` about `frame_ms` apart.
///
/// Returns `false` **without calling `on_tick`** when animations are disabled or no UI
/// runtime exists on this thread; callers then jump straight to the final state.
pub fn animate(steps: u32, frame_ms: u64, mut on_tick: impl FnMut(f32) + 'static) -> bool {
    if !ENABLED.with(Cell::get) {
        return false;
    }
    let steps = steps.max(1);
    let Ok(sender) = shine::runtime::channel(move |progress: f32| on_tick(progress)) else {
        return false;
    };
    thread::spawn(move || {
        for step in 1..=steps {
            thread::sleep(Duration::from_millis(frame_ms));
            if sender.send(step as f32 / steps as f32).is_err() {
                return;
            }
        }
    });
    true
}
