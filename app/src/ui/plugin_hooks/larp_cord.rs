//! LarpCord: client-side local profile & Nitro cosmetic spoofer for your own account.
//! Visual overrides stay strictly local to this client and never mutate Discord server state.

use super::super::context_menu::{Act, Entry, Row};
use super::super::tooltip::{Body, Side, Tip};
use super::super::{Root, bar_button, cdn, color, editor_style};
use crate::editor::Editor;
use crate::plugins::client_theme::hex_to_u32;
use dc_state::Id;
use gpui::{
    AnyElement, Context, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, div, img, linear_color_stop,
    linear_gradient, prelude::*, px, rgba,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};

pub(in crate::ui) const ID: &str = "LarpCord";
const STORAGE_KEY: &str = "plugin-larp-cord-profile";

/// Signed-in user ID synced from `Root::render`, used by free profile/avatar helpers.
static ACTIVE_ME: AtomicU64 = AtomicU64::new(0);

/// Curated Discord profile badges with CDN icon hashes matching `show_badges_in_chat`.
pub(in crate::ui) const SPOOF_BADGES: &[(&str, &str, &str)] = &[
    ("staff", "Discord Staff", "5e74e9b61934fc1f67c65515d1f7e60d"),
    (
        "partner",
        "Partnered Server Owner",
        "3f9748e53446a137a052f3454e2de41e",
    ),
    (
        "certified_moderator",
        "Moderator Programs Alumni",
        "fee1624003e2fee35cb398e125dc479b",
    ),
    ("hypesquad", "HypeSquad Events", "bf01d1073931f921909045f3a39fd264"),
    (
        "hypesquad_house_1",
        "HypeSquad Bravery",
        "8a88d63823d8a71cd5e390baa45efa02",
    ),
    (
        "hypesquad_house_2",
        "HypeSquad Brilliance",
        "011940fd013da3f7fb926e4a1cd2e618",
    ),
    (
        "hypesquad_house_3",
        "HypeSquad Balance",
        "3aa41de486fa12454c3761e8e223442e",
    ),
    (
        "bug_hunter_level_1",
        "Discord Bug Hunter",
        "2717692c7dca7289b35297368a940dd0",
    ),
    (
        "bug_hunter_level_2",
        "Discord Bug Hunter Level 2",
        "848f79194d4be5ff5f81505cbd0ce1e6",
    ),
    (
        "verified_developer",
        "Early Verified Bot Developer",
        "6df5892e0f35b051f8b61eace34f4967",
    ),
    (
        "early_supporter",
        "Early Supporter",
        "7060786766c9c840eb3019e725d2b358",
    ),
    (
        "active_developer",
        "Active Developer",
        "6bdc42827a38498929a4920da12695d9",
    ),
    ("premium", "Nitro", "2ba85e8026a8614b640c2837bcdfe56b"),
];

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub(in crate::ui) struct LocalProfile {
    pub enabled: bool,
    pub fake_nitro: bool,
    pub display_name: String,
    pub username: String,
    pub bio: String,
    pub pronouns: String,
    pub avatar_url: String,
    pub banner_url: String,
    pub accent_primary: String,
    pub accent_secondary: String,
    pub badge_ids: Vec<String>,
    pub copied_from_id: Option<String>,
}

struct CardInputs {
    display_name: Entity<Editor>,
    username: Entity<Editor>,
    pronouns: Entity<Editor>,
    bio: Entity<Editor>,
    avatar_url: Entity<Editor>,
    banner_url: Entity<Editor>,
    accent_primary: Entity<Editor>,
    accent_secondary: Entity<Editor>,
}

thread_local! {
    static PROFILE: RefCell<Option<LocalProfile>> = const { RefCell::new(None) };
    static CARD_INPUTS: RefCell<Option<CardInputs>> = const { RefCell::new(None) };
}

pub(in crate::ui) fn on() -> bool {
    !crate::plugins::bypassed() && crate::plugins::on(ID)
}

pub(in crate::ui) fn show_icon() -> bool {
    crate::plugins::with(|state| state.value(ID, "showIcon") != Value::Bool(false))
}

pub(in crate::ui) fn sync_me(me: Option<Id>) {
    ACTIVE_ME.store(me.unwrap_or(0), Ordering::Relaxed);
}

pub(in crate::ui) fn is_me(user: Id) -> bool {
    let me = ACTIVE_ME.load(Ordering::Relaxed);
    me != 0 && user == me
}

fn load_profile() -> LocalProfile {
    if cfg!(test) || crate::storage::is_capture_run() {
        return LocalProfile::default();
    }
    crate::storage::get(STORAGE_KEY)
        .and_then(|value| serde_json::from_value::<LocalProfile>(value).ok())
        .unwrap_or_default()
}

fn with_profile<R>(f: impl FnOnce(&LocalProfile) -> R) -> R {
    PROFILE.with(|cell| {
        let mut slot = cell.borrow_mut();
        let profile = slot.get_or_insert_with(load_profile);
        f(profile)
    })
}

fn update_profile(f: impl FnOnce(&mut LocalProfile)) -> LocalProfile {
    let updated = PROFILE.with(|cell| {
        let mut slot = cell.borrow_mut();
        let profile = slot.get_or_insert_with(load_profile);
        f(profile);
        profile.clone()
    });
    if !cfg!(test)
        && !crate::storage::is_capture_run()
        && let Ok(val) = serde_json::to_value(&updated)
    {
        crate::storage::set(STORAGE_KEY, val);
    }
    updated
}

fn clear_card_inputs() {
    CARD_INPUTS.with(|cell| {
        *cell.borrow_mut() = None;
    });
}

fn non_empty_trimmed(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

pub(in crate::ui) fn normalize_media_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
        Some(trimmed.to_owned())
    } else {
        None
    }
}

pub(in crate::ui) fn format_hex(rgb: u64) -> String {
    format!("#{:06X}", rgb & 0x00FF_FFFF)
}

pub(in crate::ui) fn parse_accent_pair(primary: &str, secondary: &str) -> Option<(u32, u32)> {
    let p = hex_to_u32(primary.trim());
    let s = hex_to_u32(secondary.trim());
    match (p, s) {
        (Some(p), Some(s)) => Some((p, s)),
        (Some(p), None) => Some((p, p)),
        (None, Some(s)) => Some((s, s)),
        (None, None) => None,
    }
}

fn badge_meta(id: &str) -> Option<(&'static str, &'static str, &'static str)> {
    SPOOF_BADGES.iter().copied().find(|(bid, _, _)| *bid == id)
}

fn normalize_badge_id(raw: &str) -> Option<&'static str> {
    if raw.starts_with("premium_tenure_") && raw.ends_with("_month_v2") {
        return Some("premium");
    }
    if raw == "staff_hidden" || raw == "staff_personal" {
        return Some("staff");
    }
    badge_meta(raw).map(|(id, _, _)| id)
}

fn resolved_badges(profile: &LocalProfile) -> Vec<(&'static str, &'static str, &'static str)> {
    let mut out = Vec::new();
    for raw in &profile.badge_ids {
        if let Some(meta) = badge_meta(raw)
            && !out.iter().any(|(id, _, _)| *id == meta.0)
        {
            out.push(meta);
        }
    }
    if profile.fake_nitro
        && let Some(nitro) = badge_meta("premium")
        && !out.iter().any(|(id, _, _)| *id == "premium")
    {
        out.push(nitro);
    }
    out
}

pub(in crate::ui) fn fake_nitro_active() -> bool {
    on() && with_profile(|p| p.enabled && p.fake_nitro)
}

pub(in crate::ui) fn avatar_override(user: Id) -> Option<String> {
    if !on() || !is_me(user) {
        return None;
    }
    with_profile(|p| p.enabled.then(|| normalize_media_url(&p.avatar_url)).flatten())
}

pub(in crate::ui) fn banner_override(user: Id) -> Option<String> {
    if !on() || !is_me(user) {
        return None;
    }
    with_profile(|p| p.enabled.then(|| normalize_media_url(&p.banner_url)).flatten())
}

pub(in crate::ui) fn display_name_override(user: Id) -> Option<String> {
    if !on() || !is_me(user) {
        return None;
    }
    with_profile(|p| p.enabled.then(|| non_empty_trimmed(&p.display_name)).flatten())
}

pub(in crate::ui) fn username_override(user: Id) -> Option<String> {
    if !on() || !is_me(user) {
        return None;
    }
    with_profile(|p| p.enabled.then(|| non_empty_trimmed(&p.username)).flatten())
}

pub(in crate::ui) fn bio_override(user: Id) -> Option<String> {
    if !on() || !is_me(user) {
        return None;
    }
    with_profile(|p| p.enabled.then(|| non_empty_trimmed(&p.bio)).flatten())
}

pub(in crate::ui) fn pronouns_override(user: Id) -> Option<String> {
    if !on() || !is_me(user) {
        return None;
    }
    with_profile(|p| p.enabled.then(|| non_empty_trimmed(&p.pronouns)).flatten())
}

pub(in crate::ui) fn accent_colors(user: Id) -> Option<(u32, u32)> {
    if !on() || !is_me(user) {
        return None;
    }
    with_profile(|p| {
        p.enabled
            .then(|| parse_accent_pair(&p.accent_primary, &p.accent_secondary))
            .flatten()
    })
}

pub(in crate::ui) fn profile_colors(
    user: Id,
    current: Option<(u32, u32)>,
) -> Option<(u32, u32)> {
    accent_colors(user).or(current)
}

fn banner_cdn_url(user: Id, hash: &str) -> String {
    let ext = if hash.starts_with("a_") { "gif" } else { "png" };
    format!("https://cdn.discordapp.com/banners/{user}/{hash}.{ext}?size=1024")
}

impl Root {
    fn ensure_larp_cord_inputs(&self, cx: &mut Context<Self>) -> (
        Entity<Editor>,
        Entity<Editor>,
        Entity<Editor>,
        Entity<Editor>,
        Entity<Editor>,
        Entity<Editor>,
        Entity<Editor>,
        Entity<Editor>,
    ) {
        let initial = with_profile(|p| p.clone());
        CARD_INPUTS.with(|cell| {
            let mut slot = cell.borrow_mut();
            if let Some(existing) = slot.as_ref() {
                return (
                    existing.display_name.clone(),
                    existing.username.clone(),
                    existing.pronouns.clone(),
                    existing.bio.clone(),
                    existing.avatar_url.clone(),
                    existing.banner_url.clone(),
                    existing.accent_primary.clone(),
                    existing.accent_secondary.clone(),
                );
            }
            let make = |cx: &mut Context<Self>, value: &str| {
                cx.new(|ecx| {
                    let mut ed = Editor::new(editor_style(), ecx);
                    ed.set_text(value);
                    ed
                })
            };
            let display_name = make(cx, &initial.display_name);
            let username = make(cx, &initial.username);
            let pronouns = make(cx, &initial.pronouns);
            let bio = make(cx, &initial.bio);
            let avatar_url = make(cx, &initial.avatar_url);
            let banner_url = make(cx, &initial.banner_url);
            let accent_primary = make(cx, &initial.accent_primary);
            let accent_secondary = make(cx, &initial.accent_secondary);
            *slot = Some(CardInputs {
                display_name: display_name.clone(),
                username: username.clone(),
                pronouns: pronouns.clone(),
                bio: bio.clone(),
                avatar_url: avatar_url.clone(),
                banner_url: banner_url.clone(),
                accent_primary: accent_primary.clone(),
                accent_secondary: accent_secondary.clone(),
            });
            (
                display_name,
                username,
                pronouns,
                bio,
                avatar_url,
                banner_url,
                accent_primary,
                accent_secondary,
            )
        })
    }

    pub(in crate::ui) fn larp_cord_badge_elements(
        &self,
        place: &'static str,
        user: Id,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if !on() || !is_me(user) {
            return Vec::new();
        }
        let badges = with_profile(|p| {
            if p.enabled {
                resolved_badges(p)
            } else {
                Vec::new()
            }
        });
        badges
            .into_iter()
            .enumerate()
            .map(|(idx, (id, label, hash))| {
                let img_key = format!("badge:{hash}");
                let pic = self.images.get(&img_key).cloned();
                if pic.is_none() {
                    self.want_image(img_key, cdn::badge_icon(hash), cx);
                }
                let target = div()
                    .id(SharedString::from(format!(
                        "{place}-larpcord-badge-{user}-{id}-{idx}"
                    )))
                    .size(px(20.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .children(pic.map(|picture| img(picture).size(px(20.))));
                self.with_tip(
                    format!("{place}-larpcord-badge-tip-{user}-{id}-{idx}"),
                    Tip::body(Body::Text(label.into()), Side::Top),
                    target,
                    cx,
                )
                .into_any_element()
            })
            .collect()
    }

    pub(in crate::ui) fn larp_cord_button(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !on() || !show_icon() {
            return None;
        }
        let active = with_profile(|p| p.enabled);
        let tip = if active {
            "LarpCord: Local Spoof ACTIVE (click to configure)"
        } else {
            "LarpCord: Local Profile Spoofer (click to configure)"
        };
        let btn = self
            .title_stop(bar_button("larp-cord", "magic_wand", active), "larp-cord", 6., cx)
            .on_click(cx.listener(|this, _, _, cx| {
                this.tip = None;
                this.open_plugin_settings(ID, cx);
            }));
        Some(
            self.with_tip("larp-cord-tip", Tip::text(tip, Side::Bottom), btn, cx)
                .into_any_element(),
        )
    }

    pub(in crate::ui) fn with_larp_cord_rows(
        &self,
        user: Id,
        items: &mut Vec<Entry>,
    ) {
        if !on() || user == 0 {
            return;
        }
        items.push(Entry::Row(
            Row::new(Act::PluginLarpCordImport(user), "LarpCord: Import Profile")
                .icon("magic_wand"),
        ));
        if with_profile(|p| p.enabled) {
            items.push(Entry::Row(
                Row::new(Act::PluginLarpCordClear, "LarpCord: Reset Spoof")
                    .icon("menu_delete"),
            ));
        }
    }

    fn prefetch_larp_cord_media(&mut self, profile: &LocalProfile) {
        if let Some(url) = normalize_media_url(&profile.avatar_url) {
            self.request_image(format!("larpcord-avatar:{url}"), url);
        }
        if let Some(url) = normalize_media_url(&profile.banner_url) {
            self.request_image(format!("larpcord-banner:{url}"), url);
        }
    }

    pub(in crate::ui) fn larp_cord_import_user(&mut self, user_id: Id, cx: &mut Context<Self>) {
        if !on() {
            return;
        }
        crate::plugins::note("LarpCord.import_user");
        let cached = self.fetched.get(&format!("profile:{user_id}")).cloned();
        let known = self.stores.users.get(&user_id).cloned().or_else(|| {
            self.stores
                .current_user
                .as_ref()
                .filter(|me| me.id == user_id)
                .cloned()
        });
        let Some(known) = known else {
            self.put_app_toast(
                "User data not cached yet — open their profile first.".to_owned(),
                false,
                cx,
            );
            return;
        };
        let avatar_url = known
            .avatar
            .as_deref()
            .map(|h| cdn::user_avatar(user_id, h, 512, h.starts_with("a_")))
            .unwrap_or_default();
        let banner_url = cached
            .as_ref()
            .and_then(|body| {
                body["user_profile"]["banner"]
                    .as_str()
                    .or_else(|| body["user"]["banner"].as_str())
            })
            .filter(|h| !h.is_empty())
            .map(|h| banner_cdn_url(user_id, h))
            .unwrap_or_default();
        let bio = cached
            .as_ref()
            .and_then(|body| body["user_profile"]["bio"].as_str())
            .unwrap_or_default()
            .to_owned();
        let pronouns = cached
            .as_ref()
            .and_then(|body| body["user_profile"]["pronouns"].as_str())
            .unwrap_or_default()
            .to_owned();
        let theme = cached
            .as_ref()
            .and_then(|body| body["user_profile"]["theme_colors"].as_array());
        let accent_primary = theme
            .and_then(|arr| arr.first()?.as_u64())
            .map(format_hex)
            .unwrap_or_default();
        let accent_secondary = theme
            .and_then(|arr| arr.get(1)?.as_u64())
            .map(format_hex)
            .unwrap_or_else(|| accent_primary.clone());
        let mut badge_ids: Vec<String> = Vec::new();
        if let Some(badges) = cached.as_ref().and_then(|b| b["badges"].as_array()) {
            for b in badges {
                if let Some(raw) = b["id"].as_str()
                    && let Some(norm) = normalize_badge_id(raw)
                    && !badge_ids.iter().any(|existing| existing == norm)
                {
                    badge_ids.push(norm.to_owned());
                }
            }
        }
        let fake_nitro = cached
            .as_ref()
            .and_then(|b| b["premium_type"].as_u64())
            .unwrap_or(0)
            > 0
            || badge_ids.iter().any(|b| b == "premium");

        let next = update_profile(|p| {
            p.enabled = true;
            p.fake_nitro = fake_nitro;
            p.display_name = known.display_name().to_owned();
            p.username = known.username.clone();
            p.bio = bio;
            p.pronouns = pronouns;
            p.avatar_url = avatar_url;
            p.banner_url = banner_url;
            p.accent_primary = accent_primary;
            p.accent_secondary = accent_secondary;
            p.badge_ids = badge_ids;
            p.copied_from_id = Some(user_id.to_string());
        });
        clear_card_inputs();
        self.prefetch_larp_cord_media(&next);
        self.show_success_toast(
            format!("LarpCord imported @{} locally.", known.username),
            cx,
        );
        cx.notify();
    }

    pub(in crate::ui) fn larp_cord_clear(&mut self, cx: &mut Context<Self>) {
        crate::plugins::note("LarpCord.clear");
        update_profile(|p| *p = LocalProfile::default());
        clear_card_inputs();
        self.show_success_toast("LarpCord local spoof reset.".to_owned(), cx);
        cx.notify();
    }

    fn larp_cord_apply(&mut self, next_values: LocalProfile, cx: &mut Context<Self>) {
        if !next_values.avatar_url.trim().is_empty()
            && normalize_media_url(&next_values.avatar_url).is_none()
        {
            self.put_app_toast(
                "Avatar URL must start with https:// or http://".to_owned(),
                false,
                cx,
            );
            return;
        }
        if !next_values.banner_url.trim().is_empty()
            && normalize_media_url(&next_values.banner_url).is_none()
        {
            self.put_app_toast(
                "Banner URL must start with https:// or http://".to_owned(),
                false,
                cx,
            );
            return;
        }
        crate::plugins::note("LarpCord.apply");
        let saved = update_profile(|p| {
            p.enabled = true;
            p.display_name = next_values.display_name;
            p.username = next_values.username;
            p.pronouns = next_values.pronouns;
            p.bio = next_values.bio;
            p.avatar_url = next_values.avatar_url;
            p.banner_url = next_values.banner_url;
            p.accent_primary = next_values.accent_primary;
            p.accent_secondary = next_values.accent_secondary;
        });
        self.prefetch_larp_cord_media(&saved);
        self.show_success_toast("LarpCord local profile applied.".to_owned(), cx);
        cx.notify();
    }

    pub(super) fn larp_cord_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let profile = with_profile(|p| p.clone());
        let (
            display_name,
            username,
            pronouns,
            bio,
            avatar_url,
            banner_url,
            accent_primary,
            accent_secondary,
        ) = self.ensure_larp_cord_inputs(cx);

        let (p_hex, s_hex) = parse_accent_pair(
            accent_primary.read(cx).text(),
            accent_secondary.read(cx).text(),
        )
        .unwrap_or((0x5865F2, 0xEB459E));

        let field = |label: &'static str, editor: Entity<Editor>| {
            let focus = gpui::Focusable::focus_handle(editor.read(cx), cx);
            div()
                .flex_1()
                .min_w(px(160.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(color("--text-muted"))
                        .child(label),
                )
                .child(
                    div()
                        .px(px(8.))
                        .py(px(5.))
                        .rounded(px(6.))
                        .bg(color("--input-background-default"))
                        .border_1()
                        .border_color(color("--input-border-default"))
                        .cursor_text()
                        .on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| {
                            window.focus(&focus, cx);
                        })
                        .child(editor),
                )
        };

        let mut badge_row = div().flex().flex_wrap().gap(px(6.));
        for (bid, label, _hash) in SPOOF_BADGES {
            let selected = profile.badge_ids.iter().any(|existing| existing == bid);
            let id_owned = (*bid).to_owned();
            badge_row = badge_row.child(
                super::action_chip(
                    SharedString::from(format!("larpcord-badge-toggle-{bid}")),
                    *label,
                    selected,
                    false,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    crate::plugins::note("LarpCord.toggle_badge");
                    update_profile(|p| {
                        p.enabled = true;
                        if let Some(pos) = p.badge_ids.iter().position(|x| x == &id_owned) {
                            p.badge_ids.remove(pos);
                        } else {
                            p.badge_ids.push(id_owned.clone());
                        }
                    });
                    this.show_success_toast(format!("Updated LarpCord badge: {label}"), cx);
                    cx.notify();
                })),
            );
        }

        let imported = profile
            .copied_from_id
            .as_deref()
            .map(|id| format!(" | Imported ID: {id}"))
            .unwrap_or_default();

        let dn_apply = display_name.clone();
        let un_apply = username.clone();
        let pr_apply = pronouns.clone();
        let bio_apply = bio.clone();
        let av_apply = avatar_url.clone();
        let bn_apply = banner_url.clone();
        let ap_apply = accent_primary.clone();
        let as_apply = accent_secondary.clone();
        let own_id = self.stores.current_user.as_ref().map(|u| u.id);

        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(color("--text-muted"))
                    .child(format!(
                        "Client-side visual spoofer | Status: {} | Fake Nitro: {} | Badges: {}{}",
                        if profile.enabled && on() { "ACTIVE" } else { "STANDBY" },
                        if profile.fake_nitro { "ON" } else { "OFF" },
                        resolved_badges(&profile).len(),
                        imported,
                    )),
            )
            .child(
                div()
                    .h(px(22.))
                    .w_full()
                    .rounded(px(6.))
                    .bg(linear_gradient(
                        90.,
                        linear_color_stop(rgba((p_hex << 8) | 0xff), 0.),
                        linear_color_stop(rgba((s_hex << 8) | 0xff), 1.),
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(field("Display Name", display_name))
                    .child(field("Username", username))
                    .child(field("Pronouns", pronouns)),
            )
            .child(field("Bio", bio))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(field("Avatar URL (https://...)", avatar_url))
                    .child(field("Banner URL (https://...)", banner_url)),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(field("Accent Primary (#RRGGBB)", accent_primary))
                    .child(field("Accent Secondary (#RRGGBB)", accent_secondary)),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(color("--text-muted"))
                    .child("Spoofed Badges (Local Only)"),
            )
            .child(badge_row)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        super::action_chip(
                            "larpcord-apply",
                            "Apply Spoof",
                            true,
                            false,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let next = LocalProfile {
                                display_name: dn_apply.read(cx).text().to_owned(),
                                username: un_apply.read(cx).text().to_owned(),
                                pronouns: pr_apply.read(cx).text().to_owned(),
                                bio: bio_apply.read(cx).text().to_owned(),
                                avatar_url: av_apply.read(cx).text().to_owned(),
                                banner_url: bn_apply.read(cx).text().to_owned(),
                                accent_primary: ap_apply.read(cx).text().to_owned(),
                                accent_secondary: as_apply.read(cx).text().to_owned(),
                                ..LocalProfile::default()
                            };
                            this.larp_cord_apply(next, cx);
                        })),
                    )
                    .child(
                        super::action_chip(
                            "larpcord-toggle-nitro",
                            if profile.fake_nitro {
                                "Fake Nitro: ON"
                            } else {
                                "Fake Nitro: OFF"
                            },
                            profile.fake_nitro,
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            crate::plugins::note("LarpCord.toggle_nitro");
                            let updated = update_profile(|p| {
                                p.enabled = true;
                                p.fake_nitro = !p.fake_nitro;
                            });
                            this.show_success_toast(
                                format!(
                                    "LarpCord Fake Nitro {}.",
                                    if updated.fake_nitro { "enabled" } else { "disabled" }
                                ),
                                cx,
                            );
                            cx.notify();
                        })),
                    )
                    .children(own_id.map(|me| {
                        super::action_chip("larpcord-import-self", "Load My Profile", false, false)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.larp_cord_import_user(me, cx);
                            }))
                    }))
                    .child(
                        super::action_chip("larpcord-reset", "Reset Spoof", false, false).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.larp_cord_clear(cx);
                            }),
                        ),
                    ),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_url_and_hex_validation_accept_valid_inputs_only() {
        assert_eq!(
            normalize_media_url("  https://cdn.example.com/a.png  "),
            Some("https://cdn.example.com/a.png".to_owned())
        );
        assert_eq!(normalize_media_url("javascript:alert(1)"), None);
        assert_eq!(normalize_media_url(""), None);
        assert_eq!(parse_accent_pair("#5865F2", "#EB459E"), Some((0x5865F2, 0xEB459E)));
        assert_eq!(parse_accent_pair("#112233", "bad"), Some((0x112233, 0x112233)));
        assert_eq!(parse_accent_pair("bad", ""), None);
    }

    #[test]
    fn resolved_badges_deduplicates_and_appends_nitro_when_enabled() {
        let profile = LocalProfile {
            enabled: true,
            fake_nitro: true,
            badge_ids: vec!["staff".to_owned(), "staff".to_owned(), "unknown".to_owned()],
            ..LocalProfile::default()
        };
        let badges: Vec<&str> = resolved_badges(&profile).into_iter().map(|(id, ..)| id).collect();
        assert_eq!(badges, vec!["staff", "premium"]);
    }

    #[test]
    fn local_profile_round_trips_and_active_me_defaults_disabled() {
        sync_me(None);
        assert!(!is_me(42));
        sync_me(Some(42));
        assert!(is_me(42));
        assert!(!is_me(99));
        sync_me(None);

        let profile = LocalProfile {
            enabled: true,
            fake_nitro: true,
            display_name: "Asrar".to_owned(),
            username: "asrar".to_owned(),
            badge_ids: vec!["verified_developer".to_owned()],
            ..LocalProfile::default()
        };
        let json = serde_json::to_value(&profile).unwrap();
        let parsed: LocalProfile = serde_json::from_value(json).unwrap();
        assert_eq!(parsed, profile);
    }
}
