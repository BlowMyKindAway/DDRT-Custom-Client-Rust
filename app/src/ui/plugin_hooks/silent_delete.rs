//! SilentDelete: send a replacement message before deleting the original message.

use super::super::{Root, color};
use crate::net::Request;
use dc_state::Id;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};

pub(in crate::ui) const ID: &str = "SilentDelete";

#[allow(dead_code)]
pub(in crate::ui) fn on() -> bool {
    !crate::plugins::bypassed() && crate::plugins::on(ID)
}

pub(in crate::ui) fn replacement_text() -> String {
    let text = crate::plugins::with(|state| {
        state
            .value(ID, "replacementText")
            .as_str()
            .unwrap_or("** **")
            .to_owned()
    });
    if text.is_empty() {
        "** **".to_owned()
    } else {
        text
    }
}

impl Root {
    /// Sends the replacement text and deletes the original message in `channel`.
    #[allow(dead_code)]
    pub(in crate::ui) fn execute_silent_delete(&self, channel: Id, message: Id) {
        if !on() {
            return;
        }
        crate::plugins::note("SilentDelete.execute");
        let _ = self.requests.send(Request::Send {
            channel,
            content: replacement_text(),
            files: Vec::new(),
            reply: None,
            context: None,
        });
        let _ = self.requests.send(Request::Delete { channel, message });
    }

    pub(super) fn silent_delete_settings(&self, _cx: &mut Context<Self>) -> AnyElement {
        div()
            .text_size(px(12.))
            .text_color(color("--text-muted"))
            .child(format!(
                "Active replacement text: {:?}. Triggered from message silent delete actions.",
                replacement_text()
            ))
            .into_any_element()
    }
}
