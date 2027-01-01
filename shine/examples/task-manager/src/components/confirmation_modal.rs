//! A yes/no dialog used before destructive actions.

use std::rc::Rc;

use shine::prelude::*;

use super::ui::{danger_button, dialog_frame, flat_button, text};
use crate::app::Shared;

/// Asks the user to confirm; `on_confirm` runs only on "confirm". Escape, a click outside and
/// "Cancel" all dismiss without running it.
pub fn confirm(
    app: &Shared,
    title: &str,
    message: String,
    confirm_label: &str,
    on_confirm: impl Fn() + 'static,
) {
    let title = title.to_owned();
    let confirm_label = confirm_label.to_owned();
    let on_confirm: Rc<dyn Fn()> = Rc::new(on_confirm);
    app.overlay().show_dialog_with(
        |spec| spec.dismiss_on_barrier_tap(true),
        move |dialog: &DialogHandle<bool>| {
            let (cancel, accept) = (dialog.clone(), dialog.clone());
            let on_confirm = on_confirm.clone();
            let confirm_label = confirm_label.clone();
            let message = message.clone();
            dialog_frame(&title)
                .min_width(420.0)
                .max_width(480.0)
                .content_builder(move || text(message.clone()))
                .action_builder(move || {
                    let cancel = cancel.clone();
                    flat_button("Cancel", move || cancel.close())
                })
                .action_builder({
                    let on_confirm = on_confirm.clone();
                    move || {
                        let (accept, on_confirm) = (accept.clone(), on_confirm.clone());
                        danger_button(confirm_label.clone(), move || {
                            on_confirm();
                            accept.close_with(true);
                        })
                    }
                })
        },
    );
}
