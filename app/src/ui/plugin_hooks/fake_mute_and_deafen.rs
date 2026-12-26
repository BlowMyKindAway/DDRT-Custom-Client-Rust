//! FakeMuteAndDeafen: advertise fake self_mute / self_deaf / self_video to Discord
//! while keeping the local audio engine live so you can still speak and hear.

use super::super::{Root, color};
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use std::cell::Cell;

pub(in crate::ui) const ID: &str = "FakeMuteAndDeafen";

thread_local! {
    static FAKE_MUTE: Cell<bool> = const { Cell::new(false) };
    static FAKE_DEAF: Cell<bool> = const { Cell::new(false) };
    static FAKE_VIDEO: Cell<bool> = const { Cell::new(false) };
}

pub(in crate::ui) fn on() -> bool {
    !crate::plugins::bypassed() && crate::plugins::on(ID)
}

pub(in crate::ui) fn auto_mute_on_deafen() -> bool {
    crate::plugins::with(|state| state.value(ID, "autoMute").as_bool().unwrap_or(false))
}

pub(in crate::ui) fn is_fake_muted() -> bool {
    on() && (FAKE_MUTE.get() || (auto_mute_on_deafen() && FAKE_DEAF.get()))
}

pub(in crate::ui) fn is_fake_deafened() -> bool {
    on() && FAKE_DEAF.get()
}

pub(in crate::ui) fn is_fake_video() -> bool {
    on() && FAKE_VIDEO.get()
}

pub(in crate::ui) fn toggle_auto_mute() -> bool {
    let next = !auto_mute_on_deafen();
    crate::plugins::update(|state| {
        state.set_value(ID, "autoMute", &serde_json::Value::Bool(next));
    });
    crate::plugins::note("FakeMuteAndDeafen.toggle_auto_mute");
    next
}

pub(in crate::ui) fn mic_tooltip(base: &str) -> String {
    if is_fake_muted() {
        format!("{base} (Fake Mute ON)")
    } else {
        base.to_owned()
    }
}

pub(in crate::ui) fn deafen_tooltip(base: &str) -> String {
    if is_fake_deafened() {
        format!("{base} (Fake Deafen ON)")
    } else {
        base.to_owned()
    }
}

/// Applies fake voice state flags only to the outbound gateway VoiceState payload.
/// The local audio engine keeps using the real mute/deaf state.
pub(in crate::ui) fn apply_outbound(
    real_mute: bool,
    real_deaf: bool,
    real_video: bool,
) -> (bool, bool, bool) {
    if !on() {
        return (real_mute, real_deaf, real_video);
    }
    let deaf = real_deaf || FAKE_DEAF.get();
    let mute = real_mute || FAKE_MUTE.get() || (auto_mute_on_deafen() && deaf);
    let video = real_video || FAKE_VIDEO.get();
    (mute, deaf, video)
}

pub(in crate::ui) fn toggle_fake_mute() -> bool {
    let next = !FAKE_MUTE.get();
    FAKE_MUTE.set(next);
    crate::plugins::note("FakeMuteAndDeafen.toggle_mute");
    next
}

pub(in crate::ui) fn toggle_fake_deaf() -> bool {
    let next = !FAKE_DEAF.get();
    FAKE_DEAF.set(next);
    crate::plugins::note("FakeMuteAndDeafen.toggle_deaf");
    next
}

pub(in crate::ui) fn toggle_fake_video() -> bool {
    let next = !FAKE_VIDEO.get();
    FAKE_VIDEO.set(next);
    crate::plugins::note("FakeMuteAndDeafen.toggle_video");
    next
}

impl Root {
    pub(in crate::ui) fn resend_fake_voice_state(&self) {
        if let Some(call) = &self.call {
            self.send_voice_state(call.guild, Some(call.channel));
        }
    }

    pub(super) fn fake_mute_and_deafen_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let pill = |id: &'static str, label: &'static str, active: bool| {
            div()
                .id(id)
                .px(px(12.))
                .py(px(6.))
                .rounded(px(6.))
                .cursor_pointer()
                .bg(color(if active {
                    "--brand-500"
                } else {
                    "--background-mod-subtle"
                }))
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(color(if active { "--white" } else { "--text-default" }))
                .child(format!("{label}: {}", if active { "ON" } else { "OFF" }))
        };

        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(color("--text-muted"))
                    .child("Spoofs your gateway voice state while keeping mic and audio active."),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(pill("fmd-mute", "Fake Mute", is_fake_muted()).on_click(cx.listener(
                        |this, _, _, cx| {
                            toggle_fake_mute();
                            this.resend_fake_voice_state();
                            cx.notify();
                        },
                    )))
                    .child(pill("fmd-deaf", "Fake Deafen", is_fake_deafened()).on_click(
                        cx.listener(|this, _, _, cx| {
                            toggle_fake_deaf();
                            this.resend_fake_voice_state();
                            cx.notify();
                        }),
                    ))
                    .child(pill("fmd-video", "Fake Video", is_fake_video()).on_click(
                        cx.listener(|this, _, _, cx| {
                            toggle_fake_video();
                            this.resend_fake_voice_state();
                            cx.notify();
                        }),
                    )),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outbound_returns_real_when_flags_clear() {
        FAKE_MUTE.set(false);
        FAKE_DEAF.set(false);
        FAKE_VIDEO.set(false);
        assert_eq!(apply_outbound(true, false, false), (true, false, false));
    }
}
