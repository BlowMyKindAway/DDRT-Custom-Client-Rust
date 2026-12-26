//! DDTQuestAutomator: Quest automation controller wired directly into the Quest runner.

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
    pub(in crate::ui) fn ddt_quest_automator_run(&mut self, cx: &mut Context<Self>) {
        if !on() {
            return;
        }
        crate::plugins::note("DDTQuestAutomator.run");
        if self.quests.store.quests.is_empty() && !self.quests.store.is_fetching_current_quests {
            self.quests_connection_open();
        }
        self.questify_process_ddt_automator(cx);
        cx.notify();
    }

    pub(super) fn ddt_quest_automator_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let now_ms = chrono::Utc::now().timestamp_millis();
        let total = self.quests.store.quests.len();
        let enrolled = self
            .quests
            .store
            .quests
            .iter()
            .filter(|q| q.is_enrolled() && !q.is_completed() && !q.is_expired(now_ms))
            .count();
        let completed = self
            .quests
            .store
            .quests
            .iter()
            .filter(|q| q.is_completed() && !q.is_claimed())
            .count();
        let queue = super::questify::questify_queue_snapshot();
        let active = on();

        let button = |id: &'static str, label: &'static str, primary: bool| {
            div()
                .id(id)
                .px(px(12.))
                .py(px(6.))
                .rounded(px(6.))
                .cursor_pointer()
                .bg(color(if primary {
                    "--brand-500"
                } else {
                    "--background-mod-subtle"
                }))
                .hover(|s| {
                    s.bg(color(if primary {
                        "--brand-560"
                    } else {
                        "--background-mod-normal"
                    }))
                })
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(color(if primary { "--white" } else { "--text-default" }))
                .child(label)
        };

        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(color("--text-muted"))
                    .child(format!(
                        "Quests: {total} | Enrolled: {enrolled} | Claimable: {completed} | Active Runners: {} | Auto Enroll: {} | Notify: {}",
                        queue.len(),
                        if auto_enroll_enabled() { "ON" } else { "OFF" },
                        if notify_on_complete() { "ON" } else { "OFF" },
                    )),
            )
            .children((!queue.is_empty()).then(|| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .children(queue.into_iter().take(6).map(|(_, name, progress, target, running)| {
                        let pct = if target > 0.0 {
                            ((progress / target) * 100.0).floor().clamp(0.0, 100.0) as u64
                        } else {
                            0
                        };
                        div()
                            .px(px(8.))
                            .py(px(4.))
                            .rounded(px(4.))
                            .bg(color("--background-mod-subtle"))
                            .text_size(px(12.))
                            .text_color(color("--text-default"))
                            .child(format!(
                                "{} {} ({pct}%)",
                                if running { "[Running]" } else { "[Queued]" },
                                name
                            ))
                    }))
            }))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(button("ddt-quest-run-now", "Run All Quests Now", active).on_click(
                        cx.listener(|this, _, _, cx| {
                            if !on() {
                                this.show_app_toast("Enable DDTQuestAutomator first.", cx);
                                return;
                            }
                            this.ddt_quest_automator_run(cx);
                            this.show_success_toast("Quest automator scan started.".to_owned(), cx);
                        }),
                    ))
                    .child(button("ddt-quest-stop-all", "Stop Queue", false).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.questify_clear_queue(cx);
                            this.show_success_toast("Quest queue cleared.".to_owned(), cx);
                        }),
                    ))
                    .child(button("ddt-quest-open-page", "Open Quests", false).on_click(
                        cx.listener(|this, _, _, cx| {
                            crate::plugins::note("DDTQuestAutomator.open_quests");
                            this.open_quests(cx);
                        }),
                    )),
            )
            .into_any_element()
    }
}
