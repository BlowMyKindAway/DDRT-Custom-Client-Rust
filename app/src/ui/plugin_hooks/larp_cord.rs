//! LarpCord: local client-side profile customizer (fake Nitro badge & local display overrides).

use super::super::{Root, color};
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use serde_json::{Value, json};
use std::cell::RefCell;

#[allow(dead_code)]
pub(in crate::ui) const ID: &str = "LarpCord";
const STORAGE_KEY: &str = "plugin-larpcord-data";

#[derive(Clone, Debug, Default)]
pub(in crate::ui) struct LocalProfile {
    pub enabled: bool,
    pub fake_nitro: bool,
}

thread_local! {
    static STATE: RefCell<Option<LocalProfile>> = const { RefCell::new(None) };
}

fn load() -> LocalProfile {
    let val = crate::storage::get(STORAGE_KEY).unwrap_or(Value::Null);
    LocalProfile {
        enabled: val["enabled"].as_bool().unwrap_or(false),
        fake_nitro: val["fake_nitro"].as_bool().unwrap_or(false),
    }
}

fn save(profile: &LocalProfile) {
    if !cfg!(test) {
        crate::storage::set(
            STORAGE_KEY,
            json!({
                "enabled": profile.enabled,
                "fake_nitro": profile.fake_nitro,
            }),
        );
    }
}

#[allow(dead_code)]
pub(in crate::ui) fn on() -> bool {
    !crate::plugins::bypassed() && crate::plugins::on(ID)
}

pub(in crate::ui) fn state() -> LocalProfile {
    STATE.with(|cell| {
        cell.borrow_mut()
            .get_or_insert_with(load)
            .clone()
    })
}

pub(in crate::ui) fn set_state(mut change: impl FnMut(&mut LocalProfile)) {
    STATE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let profile = guard.get_or_insert_with(load);
        change(profile);
        save(profile);
    });
    crate::plugins::note("LarpCord.update");
}

impl Root {
    pub(super) fn larp_cord_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let current = state();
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
                    .child("Local-only profile customization stored in storage.json."),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(
                        pill("larpcord-enabled", "Local Override", current.enabled).on_click(
                            cx.listener(|_, _, _, cx| {
                                set_state(|p| p.enabled = !p.enabled);
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        pill("larpcord-nitro", "Local Nitro", current.fake_nitro).on_click(
                            cx.listener(|_, _, _, cx| {
                                set_state(|p| p.fake_nitro = !p.fake_nitro);
                                cx.notify();
                            }),
                        ),
                    ),
            )
            .into_any_element()
    }
}
