//! SilentEdit: replace a message by sending a new message and deleting the original
//! so Discord does not attach an `(edited)` timestamp.

use super::super::{Root, color};
use crate::net::Request;
use dc_state::Id;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};

pub(in crate::ui) const ID: &str = "SilentEdit";

#[allow(dead_code)]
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

impl Root {
    /// Replaces `message` in `channel` with `content` and deletes the original message.
    #[allow(dead_code)]
    pub(in crate::ui) fn execute_silent_edit(&self, channel: Id, message: Id, content: String) {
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
            reply: None,
            context: None,
        });
        let _ = self.requests.send(Request::Delete { channel, message });
    }

    pub(super) fn silent_edit_settings(&self, _cx: &mut Context<Self>) -> AnyElement {
        div()
            .text_size(px(12.))
            .text_color(color("--text-muted"))
            .child(format!(
                "Silent replace mode active (suppress notifications: {}).",
                if suppress_notifications() { "ON" } else { "OFF" }
            ))
            .into_any_element()
    }
}
