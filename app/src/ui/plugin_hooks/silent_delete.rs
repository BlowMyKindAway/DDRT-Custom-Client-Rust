//! SilentDelete: replaces a message with a placeholder, deletes the placeholder, and deletes the original.

use super::super::{Root, color};
use crate::net::Request;
use dc_state::Id;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};
use serde_json::Value;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

pub(in crate::ui) const ID: &str = "SilentDelete";
const DELETE_KEY_PREFIX: &str = "silent-delete:";
const PURGE_KEY_PREFIX: &str = "silent-purge:";
static SEQ: AtomicU64 = AtomicU64::new(0);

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
    if text.trim().is_empty() {
        "** **".to_owned()
    } else {
        text
    }
}

pub(in crate::ui) fn suppress_notifications() -> bool {
    crate::plugins::with(|state| {
        state
            .value(ID, "suppressNotifications")
            .as_bool()
            .unwrap_or(true)
    })
}

pub(in crate::ui) fn delete_original() -> bool {
    crate::plugins::with(|state| {
        state
            .value(ID, "deleteOriginal")
            .as_bool()
            .unwrap_or(true)
    })
}

pub(in crate::ui) fn delete_delay_ms() -> u64 {
    crate::plugins::with(|state| {
        state
            .value(ID, "deleteDelay")
            .as_f64()
            .unwrap_or(200.0)
            .clamp(50.0, 2000.0) as u64
    })
}

pub(in crate::ui) fn purge_interval_ms() -> u64 {
    crate::plugins::with(|state| {
        state
            .value(ID, "purgeInterval")
            .as_f64()
            .unwrap_or(500.0)
            .clamp(200.0, 3000.0) as u64
    })
}

impl Root {
    /// Sends the replacement text and, once Discord confirms its message ID, deletes both the replacement and original.
    pub(in crate::ui) fn execute_silent_delete(&self, channel: Id, message: Id) {
        if !on() {
            return;
        }
        crate::plugins::note("SilentDelete.execute");
        let raw = replacement_text();
        let text = if suppress_notifications() && !raw.starts_with("@silent ") {
            format!("@silent {raw}")
        } else {
            raw
        };
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let body = crate::net::send_body(channel, &text, None);
        let _ = self.requests.send(Request::Rest {
            key: Some(format!("{DELETE_KEY_PREFIX}{channel}:{message}:{seq}")),
            method: reqwest::Method::POST,
            route: format!("/channels/{channel}/messages"),
            body: Some(body),
        });
    }

    pub(in crate::ui) fn silent_purge_start(&self, channel: Id, count: u64) {
        if !on() {
            return;
        }
        let count = count.clamp(1, 100);
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let _ = self.requests.send(Request::Rest {
            key: Some(format!("{PURGE_KEY_PREFIX}{channel}:{count}:{seq}")),
            method: reqwest::Method::GET,
            route: format!("/channels/{channel}/messages?limit=100"),
            body: None,
        });
    }

    pub(in crate::ui) fn silent_delete_answered(
        &mut self,
        key: &str,
        body: &Value,
        cx: &mut Context<Self>,
    ) -> bool {
        if let Some(rest) = key.strip_prefix(DELETE_KEY_PREFIX) {
            let mut parts = rest.split(':');
            let (Some(channel), Some(orig_msg)) = (
                parts.next().and_then(|s| s.parse::<Id>().ok()),
                parts.next().and_then(|s| s.parse::<Id>().ok()),
            ) else {
                return true;
            };
            if body["ok"].as_bool() != Some(true) {
                self.show_app_toast("Silent Delete failed to send placeholder.", cx);
                return true;
            }
            let Some(rep_id) = body["body"]["id"]
                .as_str()
                .and_then(|s| s.parse::<Id>().ok())
            else {
                return true;
            };
            let delay = delete_delay_ms();
            let del_orig = delete_original();
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(delay))
                    .await;
                let _ = this.update(cx, |this, _| {
                    let _ = this.requests.send(Request::Delete {
                        channel,
                        message: rep_id,
                    });
                });
                if del_orig {
                    cx.background_executor()
                        .timer(Duration::from_millis(100))
                        .await;
                    let _ = this.update(cx, |this, _| {
                        let _ = this.requests.send(Request::Delete {
                            channel,
                            message: orig_msg,
                        });
                    });
                }
            })
            .detach();
            return true;
        }

        if let Some(rest) = key.strip_prefix(PURGE_KEY_PREFIX) {
            let mut parts = rest.split(':');
            let (Some(channel), Some(count)) = (
                parts.next().and_then(|s| s.parse::<Id>().ok()),
                parts.next().and_then(|s| s.parse::<usize>().ok()),
            ) else {
                return true;
            };
            if body["ok"].as_bool() != Some(true) {
                self.clyde_says(channel, "Failed to fetch messages for /silentpurge.", "Clyde");
                return true;
            }
            let Some(me_id) = self.stores.current_user.as_ref().map(|u| u.id) else {
                return true;
            };
            let targets: Vec<Id> = body["body"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|msg| {
                    msg["author"]["id"]
                        .as_str()
                        .and_then(|s| s.parse::<Id>().ok())
                        == Some(me_id)
                })
                .filter_map(|msg| msg["id"].as_str().and_then(|s| s.parse::<Id>().ok()))
                .take(count)
                .collect();
            if targets.is_empty() {
                self.clyde_says(channel, "No recent messages from you found to silent-purge.", "Clyde");
                return true;
            }
            let interval = purge_interval_ms();
            let total = targets.len();
            cx.spawn(async move |this, cx| {
                for (idx, msg_id) in targets.into_iter().enumerate() {
                    if idx > 0 {
                        cx.background_executor()
                            .timer(Duration::from_millis(interval))
                            .await;
                    }
                    let ok = this
                        .update(cx, |this, _| {
                            this.execute_silent_delete(channel, msg_id);
                        })
                        .is_ok();
                    if !ok {
                        return;
                    }
                }
                let _ = this.update(cx, |this, _| {
                    this.clyde_says(
                        channel,
                        &format!("Successfully silently deleted {total} message(s)."),
                        "Clyde",
                    );
                });
            })
            .detach();
            return true;
        }

        false
    }

    pub(super) fn silent_delete_settings(&self, _cx: &mut Context<Self>) -> AnyElement {
        div()
            .text_size(px(12.))
            .text_color(color("--text-muted"))
            .child(format!(
                "Placeholder: {:?} | Delay: {}ms | Delete Original: {} | Use message right-click, hover bar, or /silentpurge <count>.",
                replacement_text(),
                delete_delay_ms(),
                if delete_original() { "ON" } else { "OFF" }
            ))
            .into_any_element()
    }
}
