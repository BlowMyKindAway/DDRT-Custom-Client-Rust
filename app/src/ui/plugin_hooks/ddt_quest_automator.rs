//! DDTQuestAutomator: companion Quest automation panel alongside Questify.

use super::super::{Root, color};
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

pub(in crate::ui) const ID: &str = "DDTQuestAutomator";

pub(in crate::ui) fn on() -> bool {
    !crate::plugins::bypassed() && crate::plugins::on(ID)
}

pub(in crate::ui) fn auto_enroll_enabled() -> bool {
    crate::plugins::with(|state| state.value(ID, "autoEnroll").as_bool().unwrap_or(true))
}

pub(in crate::ui) fn notify_on_complete() -> bool {
    crate::plugins::with(|state| state.value(ID, "notifyOnComplete").as_bool().unwrap_or(true))
}

impl Root {
    pub(super) fn ddt_quest_automator_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let total = self.quests.store.quests.len();
        let active = on();
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(color("--text-muted"))
                    .child(format!(
                        "Loaded quests: {total} | Auto Enroll: {} | Notify: {}",
                        if auto_enroll_enabled() { "ON" } else { "OFF" },
                        if notify_on_complete() { "ON" } else { "OFF" },
                    )),
            )
            .child(
                div()
                    .id("ddt-quest-open-page")
                    .self_start()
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
                    .child("Open Quests")
                    .on_click(cx.listener(|this, _, _, cx| {
                        crate::plugins::note("DDTQuestAutomator.open_quests");
                        this.open_quests(cx);
                    })),
            )
            .into_any_element()
    }
}
