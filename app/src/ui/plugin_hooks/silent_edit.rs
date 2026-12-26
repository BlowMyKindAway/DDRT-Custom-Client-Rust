//! SilentEdit: replace a message by sending a new message and deleting the original
//! so Discord does not attach an `(edited)` timestamp.

use super::super::{Root, color};
use crate::net::Request;
use dc_state::Id;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, px};
use std::cell::Cell;
use std::time::Duration;

pub(in crate::ui) const ID: &str = "SilentEdit";

thread_local! {
    static ARMED: Cell<Option<Id>> = const { Cell::new(None) };
}

pub(in crate::ui) fn on() -> bool {
    !crate::plugins::bypassed() && crate::plugins::on(ID)
}

pub(in crate::ui) fn suppress_notifications() -> bool {
    crate::plugins::with(|state| {
        state
            .value(ID, "suppressNotifications")
            .as_bool()
            .unwrap_or(false)
    })
}

pub(in crate::ui) fn delete_original_message() -> bool {
    crate::plugins::with(|state| {
        state
            .value(ID, "deleteOriginalMessage")
            .as_bool()
            .unwrap_or(true)
    })
}

pub(in crate::ui) fn delete_delay_ms() -> u64 {
    crate::plugins::with(|state| {
        state
            .value(ID, "deleteDelay")
            .as_f64()
            .unwrap_or(500.0)
            .clamp(50.0, 5000.0) as u64
    })
}

pub(in crate::ui) fn intercept_all_edits() -> bool {
    crate::plugins::with(|state| {
        state
            .value(ID, "interceptAllEdits")
            .as_bool()
            .unwrap_or(false)
    })
}

pub(in crate::ui) fn arm(message: Id) {
    ARMED.with(|cell| cell.set(Some(message)));
}

pub(in crate::ui) fn disarm() {
    ARMED.with(|cell| cell.set(None));
}

pub(in crate::ui) fn should_intercept(message: Id) -> bool {
    let armed = ARMED.with(|cell| {
        let hit = cell.get() == Some(message);
        cell.set(None);
        hit
    });
    on() && (armed || intercept_all_edits())
}

impl Root {
    /// Opens the inline editor armed to perform a silent replacement on submit.
    pub(in crate::ui) fn start_silent_edit(
        &mut self,
        message: Id,
        content: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.begin_edit(message, content, window, cx);
        arm(message);
    }

    /// Replaces `message` in `channel` with `content` and deletes the original message after `deleteDelay`.
    pub(in crate::ui) fn execute_silent_edit(
        &self,
        channel: Id,
        message: Id,
        content: String,
        reply: Option<(Option<Id>, Id, bool)>,
        cx: &mut Context<Self>,
    ) {
        if !on() || content.trim().is_empty() {
            return;
        }
        crate::plugins::note("SilentEdit.execute");
        let final_content = if suppress_notifications() && !content.starts_with("@silent ") {
            format!("@silent {content}")
        } else {
            content
        };
        let _ = self.requests.send(Request::Send {
            channel,
            content: final_content,
            files: Vec::new(),
            reply,
            context: None,
        });
        if delete_original_message() {
            let delay = delete_delay_ms();
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(delay))
                    .await;
                let _ = this.update(cx, |this, _| {
                    let _ = this.requests.send(Request::Delete { channel, message });
                });
            })
            .detach();
        }
    }

    pub(super) fn silent_edit_settings(&self, _cx: &mut Context<Self>) -> AnyElement {
        div()
            .text_size(px(12.))
            .text_color(color("--text-muted"))
            .child(format!(
                "Delay: {}ms | Intercept All Edits: {} | Suppress Pings: {} | Available via message right-click & hover bar.",
                delete_delay_ms(),
                if intercept_all_edits() { "ON" } else { "OFF" },
                if suppress_notifications() { "ON" } else { "OFF" }
            ))
            .into_any_element()
    }
}
