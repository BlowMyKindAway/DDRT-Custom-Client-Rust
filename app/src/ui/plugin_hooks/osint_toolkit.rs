//! OSINTToolkit: Snowflake ID decoder, RDAP domain lookup, public IP geolocation, and user/message inspection tools.

use super::super::context_menu::{Act, Entry, Row};
use super::super::{Root, color, editor_style};
use crate::editor::Editor;
use crate::net::{Request, ServiceBody};
use chrono::{DateTime, Utc};
use dc_state::Id;
use gpui::{
    AnyElement, AppContext, ClipboardItem, Context, Entity, FontWeight, InteractiveElement,
    IntoElement, ParentElement, StatefulInteractiveElement, Styled, div, px,
};
use reqwest::Method;
use serde_json::Value;
use std::cell::RefCell;
use std::net::Ipv4Addr;

pub(in crate::ui) const ID: &str = "OSINTToolkit";
pub(in crate::ui) const DISCORD_EPOCH_MS: u64 = 1_420_070_400_000;
const KEY_PREFIX: &str = "plugin-osint:";

thread_local! {
    static QUERY_INPUT: RefCell<Option<Entity<Editor>>> = const { RefCell::new(None) };
    static LAST_OUTPUT: RefCell<String> = RefCell::new(
        "Enter a Snowflake ID, domain (example.com), or public IPv4 address.".to_owned(),
    );
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) struct SnowflakeInfo {
    pub id: u64,
    pub timestamp_ms: u64,
    pub worker_id: u64,
    pub process_id: u64,
    pub increment: u64,
}

impl SnowflakeInfo {
    pub(in crate::ui) fn decode(id: u64) -> Self {
        Self {
            id,
            timestamp_ms: (id >> 22) + DISCORD_EPOCH_MS,
            worker_id: (id & 0x003E_0000) >> 17,
            process_id: (id & 0x0001_F000) >> 12,
            increment: id & 0x0FFF,
        }
    }

    pub(in crate::ui) fn utc_string(self) -> String {
        let secs = (self.timestamp_ms / 1000) as i64;
        let nanos = ((self.timestamp_ms % 1000) * 1_000_000) as u32;
        DateTime::<Utc>::from_timestamp(secs, nanos)
            .map(|dt| dt.format("%Y-%m-%d %H:%M:%S UTC").to_string())
            .unwrap_or_else(|| "Invalid timestamp".to_owned())
    }
}

pub(in crate::ui) fn on() -> bool {
    !crate::plugins::bypassed() && crate::plugins::on(ID)
}

pub(in crate::ui) fn parse_snowflake_id(raw: &str) -> Option<u64> {
    let trimmed = raw.trim();
    if let Ok(id) = trimmed.parse::<u64>() {
        return (id > 0).then_some(id);
    }
    let inner = trimmed
        .strip_prefix("<@!")
        .or_else(|| trimmed.strip_prefix("<@&"))
        .or_else(|| trimmed.strip_prefix("<@"))
        .or_else(|| trimmed.strip_prefix("<#"))
        .and_then(|rest| rest.strip_suffix('>'))
        .or_else(|| trimmed.rsplit('/').next());
    inner
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|id| *id > 0)
}

pub(in crate::ui) fn normalize_domain(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let without_scheme = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .unwrap_or(trimmed);
    let host = without_scheme
        .split(['/', '?', '#'])
        .next()?
        .split(':')
        .next()?
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if host.is_empty() || host.len() > 253 || !host.contains('.') || host.contains("..") {
        return None;
    }
    if host.parse::<Ipv4Addr>().is_ok() {
        return None;
    }
    let valid_labels = host.split('.').all(|label| {
        !label.is_empty()
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    });
    valid_labels.then_some(host)
}

pub(in crate::ui) fn parse_public_ipv4(raw: &str) -> Option<Ipv4Addr> {
    let ip: Ipv4Addr = raw.trim().parse().ok()?;
    if ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_multicast()
    {
        return None;
    }
    Some(ip)
}

pub(in crate::ui) fn format_snowflake_report(id: u64) -> String {
    let info = SnowflakeInfo::decode(id);
    let unix_secs = info.timestamp_ms / 1000;
    format!(
        "Snowflake `{}`\nCreated: `{}` (<t:{}:R>)\nWorker ID: `{}` | Process ID: `{}` | Increment: `{}`",
        info.id,
        info.utc_string(),
        unix_secs,
        info.worker_id,
        info.process_id,
        info.increment
    )
}

pub(in crate::ui) fn format_rdap_report(domain: &str, body: &Value) -> String {
    let name = body["ldhName"].as_str().unwrap_or(domain);
    let statuses: Vec<&str> = body["status"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .take(5)
        .collect();
    let event_date = |kind: &str| -> Option<&str> {
        body["events"]
            .as_array()?
            .iter()
            .find(|ev| ev["eventAction"].as_str() == Some(kind))
            .and_then(|ev| ev["eventDate"].as_str())
    };
    let registrar = body["entities"]
        .as_array()
        .and_then(|arr| {
            arr.iter().find(|ent| {
                ent["roles"]
                    .as_array()
                    .is_some_and(|r| r.iter().any(|role| role.as_str() == Some("registrar")))
            })
        })
        .and_then(|ent| ent["vcardArray"][1].as_array())
        .and_then(|props| {
            props
                .iter()
                .find(|prop| prop[0].as_str() == Some("fn"))
                .and_then(|prop| prop[3].as_str())
        });
    let nameservers: Vec<&str> = body["nameservers"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|ns| ns["ldhName"].as_str())
        .take(4)
        .collect();

    let mut lines = vec![format!("RDAP Domain: `{name}`")];
    if let Some(reg) = registrar {
        lines.push(format!("Registrar: `{reg}`"));
    }
    if let Some(created) = event_date("registration") {
        lines.push(format!("Registered: `{created}`"));
    }
    if let Some(expires) = event_date("expiration") {
        lines.push(format!("Expires: `{expires}`"));
    }
    if !statuses.is_empty() {
        lines.push(format!("Status: `{}`", statuses.join(", ")));
    }
    if !nameservers.is_empty() {
        lines.push(format!("Nameservers: `{}`", nameservers.join(", ")));
    }
    lines.join("\n")
}

pub(in crate::ui) fn format_ip_report(body: &Value) -> String {
    let ip = body["ipAddress"].as_str().unwrap_or("unknown");
    let country = body["countryName"].as_str().unwrap_or("Unknown");
    let code = body["countryCode"].as_str().unwrap_or("--");
    let region = body["regionName"].as_str().unwrap_or("");
    let city = body["cityName"].as_str().unwrap_or("");
    let tz = body["timeZone"].as_str().unwrap_or("");
    let proxy = body["isProxy"].as_bool().unwrap_or(false);
    let location = [city, region, country]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    let mut lines = vec![format!("IP Address: `{ip}` ({code})")];
    if !location.is_empty() {
        lines.push(format!("Location: `{location}`"));
    }
    if !tz.is_empty() {
        lines.push(format!("Timezone: `{tz}`"));
    }
    lines.push(format!("Proxy Flag: `{}`", if proxy { "Yes" } else { "No" }));
    lines.join("\n")
}

pub(in crate::ui) fn format_cordcat_report(body: &Value) -> String {
    if let Some(obj) = body.as_object() {
        let mut lines = vec!["Cord.cat API Status:".to_owned()];
        for (k, v) in obj.iter().take(6) {
            let formatted = match v {
                Value::String(s) => s.clone(),
                Value::Bool(b) => b.to_string(),
                Value::Number(n) => n.to_string(),
                other => other.to_string(),
            };
            lines.push(format!("• `{k}`: {formatted}"));
        }
        if lines.len() > 1 {
            return lines.join("\n");
        }
    }
    format!("Cord.cat Status: `{body}`")
}

fn set_last_output(text: impl Into<String>) {
    LAST_OUTPUT.with(|cell| {
        *cell.borrow_mut() = text.into();
    });
}

fn urlencode_query(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for byte in raw.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => {
                out.push(byte as char);
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

impl Root {
    fn send_osint_service(&self, tag: &str, url: String) {
        let _ = self.requests.send(Request::PluginService {
            key: format!("{KEY_PREFIX}{tag}"),
            method: Method::GET,
            url,
            bearer: None,
            body: ServiceBody::None,
            exchange: false,
        });
    }

    pub(in crate::ui) fn osint_lookup_snowflake(
        &mut self,
        raw: &str,
        channel: Option<Id>,
        cx: &mut Context<Self>,
    ) {
        crate::plugins::note("OSINTToolkit.snowflake");
        let Some(id) = parse_snowflake_id(raw) else {
            let msg = "Invalid Discord Snowflake ID.".to_owned();
            set_last_output(msg.clone());
            if let Some(ch) = channel {
                self.clyde_says(ch, &msg, "Clyde");
            } else {
                self.put_app_toast(msg, false, cx);
            }
            cx.notify();
            return;
        };
        let report = format_snowflake_report(id);
        set_last_output(report.clone());
        if let Some(ch) = channel {
            self.clyde_says(ch, &report, "Clyde");
        } else {
            let info = SnowflakeInfo::decode(id);
            self.show_success_toast(
                format!(
                    "Snowflake {id} created {} (W:{} P:{} #{})",
                    info.utc_string(),
                    info.worker_id,
                    info.process_id,
                    info.increment
                ),
                cx,
            );
        }
        cx.notify();
    }

    pub(in crate::ui) fn osint_lookup_domain(
        &mut self,
        raw: &str,
        channel: Option<Id>,
        cx: &mut Context<Self>,
    ) {
        crate::plugins::note("OSINTToolkit.domain");
        let Some(domain) = normalize_domain(raw) else {
            let msg = "Enter a valid domain name such as example.com.".to_owned();
            set_last_output(msg.clone());
            if let Some(ch) = channel {
                self.clyde_says(ch, &msg, "Clyde");
            } else {
                self.put_app_toast(msg, false, cx);
            }
            cx.notify();
            return;
        };
        set_last_output(format!("Looking up RDAP for {domain}..."));
        let scope = channel.map_or_else(|| "panel".to_owned(), |ch| format!("chat:{ch}"));
        let url = format!("https://rdap.org/domain/{domain}");
        self.send_osint_service(&format!("{scope}:domain:{domain}"), url);
        cx.notify();
    }

    pub(in crate::ui) fn osint_lookup_ip(
        &mut self,
        raw: Option<&str>,
        channel: Option<Id>,
        cx: &mut Context<Self>,
    ) {
        crate::plugins::note("OSINTToolkit.ip");
        let url = match raw {
            Some(input) if !input.trim().is_empty() => {
                let Some(ip) = parse_public_ipv4(input) else {
                    let msg = "Enter a valid public IPv4 address.".to_owned();
                    set_last_output(msg.clone());
                    if let Some(ch) = channel {
                        self.clyde_says(ch, &msg, "Clyde");
                    } else {
                        self.put_app_toast(msg, false, cx);
                    }
                    cx.notify();
                    return;
                };
                format!("https://free.freeipapi.com/api/json/{ip}")
            }
            _ => "https://free.freeipapi.com/api/json".to_owned(),
        };
        set_last_output("Fetching public IP metadata...");
        let scope = channel.map_or_else(|| "panel".to_owned(), |ch| format!("chat:{ch}"));
        self.send_osint_service(&format!("{scope}:ip"), url);
        cx.notify();
    }

    pub(in crate::ui) fn osint_lookup_usersearch(&mut self, raw: &str, channel: Id) {
        crate::plugins::note("OSINTToolkit.usersearch");
        let q = raw.trim();
        if q.is_empty() {
            self.clyde_says(channel, "Provide a username to search.", "Clyde");
            return;
        }
        let encoded = urlencode_query(q);
        let text = format!(
            "Profile search links for `{q}`:\n• GitHub Users: https://github.com/search?q={encoded}&type=users\n• GitLab Users: https://gitlab.com/search?search={encoded}&nav_source=navbar\n• NPM Profiles: https://www.npmjs.com/~{encoded}"
        );
        self.clyde_says(channel, &text, "Clyde");
    }

    pub(in crate::ui) fn osint_lookup_cordcat(&mut self, channel: Id) {
        crate::plugins::note("OSINTToolkit.cordcat");
        self.send_osint_service(
            &format!("chat:{channel}:cordcat"),
            "https://api.cord.cat/api/status".to_owned(),
        );
    }

    pub(in crate::ui) fn osint_inspect_user(&mut self, user_id: Id, cx: &mut Context<Self>) {
        if !on() {
            return;
        }
        crate::plugins::note("OSINTToolkit.inspect_user");
        let info = SnowflakeInfo::decode(user_id);
        let known = self.stores.users.get(&user_id).or_else(|| {
            self.stores
                .current_user
                .as_ref()
                .filter(|me| me.id == user_id)
        });
        let report = if let Some(user) = known {
            format!(
                "User @{} ({user_id})\nCreated: {} (Worker {} | Process {} | Inc {})\nPublic Flags: {:#x} | Profile: https://discord.com/users/{user_id}",
                user.username,
                info.utc_string(),
                info.worker_id,
                info.process_id,
                info.increment,
                user.public_flags | user.flags,
            )
        } else {
            format!(
                "User ID {user_id}\nCreated: {} (Worker {} | Process {} | Inc {})",
                info.utc_string(),
                info.worker_id,
                info.process_id,
                info.increment,
            )
        };
        set_last_output(report);
        self.show_success_toast(
            format!("ID {user_id}: created {} (copied)", info.utc_string()),
            cx,
        );
        cx.write_to_clipboard(ClipboardItem::new_string(user_id.to_string()));
        cx.notify();
    }

    pub(in crate::ui) fn osint_copy_profile_url(&mut self, user_id: Id, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(format!(
            "https://discord.com/users/{user_id}"
        )));
        self.show_success_toast("Copied Discord profile URL.".to_owned(), cx);
    }

    pub(in crate::ui) fn with_osint_rows(&self, user: Id, items: &mut Vec<Entry>) {
        if !on() || user == 0 {
            return;
        }
        items.push(Entry::Row(
            Row::new(Act::PluginOsintInspect(user), "OSINT: Inspect User ID").icon("menu_id"),
        ));
        items.push(Entry::Row(
            Row::new(Act::PluginOsintCopyProfileUrl(user), "Copy Profile Link")
                .icon("menu_copy_message_link"),
        ));
    }

    pub(in crate::ui) fn osint_toolkit_answered(
        &mut self,
        key: &str,
        body: &Value,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(rest) = key.strip_prefix(KEY_PREFIX) else {
            return false;
        };
        let (target_channel, kind_arg) = if let Some(after) = rest.strip_prefix("chat:") {
            let Some((ch_str, tail)) = after.split_once(':') else {
                return true;
            };
            (ch_str.parse::<Id>().ok(), tail)
        } else if let Some(tail) = rest.strip_prefix("panel:") {
            (None, tail)
        } else {
            return true;
        };

        let ok = body["ok"].as_bool() == Some(true);
        let status = body["status"].as_u64().unwrap_or(0);
        let answer = &body["body"];
        let text = if !ok {
            format!("Lookup failed (HTTP {status}).")
        } else if let Some(domain) = kind_arg.strip_prefix("domain:") {
            format_rdap_report(domain, answer)
        } else if kind_arg == "ip" {
            format_ip_report(answer)
        } else if kind_arg == "cordcat" {
            format_cordcat_report(answer)
        } else {
            return true;
        };

        set_last_output(text.clone());
        if let Some(ch) = target_channel {
            self.clyde_says(ch, &text, "Clyde");
        } else if ok {
            self.show_success_toast("OSINTToolkit lookup complete.".to_owned(), cx);
        } else {
            self.put_app_toast(text, false, cx);
        }
        cx.notify();
        true
    }

    pub(super) fn osint_toolkit_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let default_id = self
            .stores
            .current_user
            .as_ref()
            .map(|u| u.id)
            .unwrap_or(175_928_847_299_117_063);
        let input = QUERY_INPUT.with(|cell| {
            let mut slot = cell.borrow_mut();
            if let Some(existing) = slot.as_ref() {
                return existing.clone();
            }
            let ed = cx.new(|ecx| {
                let mut editor = Editor::new(editor_style(), ecx);
                editor.set_text(&default_id.to_string());
                editor
            });
            *slot = Some(ed.clone());
            ed
        });
        let focus = gpui::Focusable::focus_handle(input.read(cx), cx);
        let sample = SnowflakeInfo::decode(default_id);
        let output = LAST_OUTPUT.with(|cell| cell.borrow().clone());

        let in_snowflake = input.clone();
        let in_domain = input.clone();
        let in_ip = input.clone();

        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(color("--text-default"))
                    .child(format!(
                        "Current Account Snowflake: {} | Created: {}",
                        sample.id,
                        sample.utc_string(),
                    )),
            )
            .child(
                div()
                    .px(px(8.))
                    .py(px(6.))
                    .rounded(px(6.))
                    .bg(color("--input-background-default"))
                    .border_1()
                    .border_color(color("--input-border-default"))
                    .cursor_text()
                    .on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| {
                        window.focus(&focus, cx);
                    })
                    .child(input),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(
                        super::action_chip("osint-decode-snowflake", "Decode Snowflake", true, false)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let raw = in_snowflake.read(cx).text().to_owned();
                                this.osint_lookup_snowflake(&raw, None, cx);
                            })),
                    )
                    .child(
                        super::action_chip("osint-lookup-domain", "Lookup Domain", false, false)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let raw = in_domain.read(cx).text().to_owned();
                                this.osint_lookup_domain(&raw, None, cx);
                            })),
                    )
                    .child(
                        super::action_chip("osint-lookup-ip", "Lookup IP", false, false).on_click(
                            cx.listener(move |this, _, _, cx| {
                                let raw = in_ip.read(cx).text().to_owned();
                                this.osint_lookup_ip(Some(&raw), None, cx);
                            }),
                        ),
                    )
                    .child(
                        super::action_chip("osint-my-ip", "My Public IP", false, false).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.osint_lookup_ip(None, None, cx);
                            }),
                        ),
                    )
                    .child(
                        super::action_chip(
                            "osint-copy-self-url",
                            "Copy Profile Link",
                            false,
                            false,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.osint_copy_profile_url(default_id, cx);
                        })),
                    ),
            )
            .child(
                div()
                    .p(px(10.))
                    .rounded(px(6.))
                    .bg(color("--background-surface-higher"))
                    .border_1()
                    .border_color(color("--border-subtle"))
                    .text_size(px(12.))
                    .text_color(color("--text-default"))
                    .child(output),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn decodes_discord_example_snowflake() {
        let info = SnowflakeInfo::decode(175_928_847_299_117_063);
        assert_eq!(info.timestamp_ms, 1_462_015_105_796);
        assert_eq!(info.worker_id, 1);
        assert_eq!(info.process_id, 0);
        assert_eq!(info.increment, 7);
    }

    #[test]
    fn parses_snowflake_mentions_urls_and_rejects_garbage() {
        assert_eq!(parse_snowflake_id("175928847299117063"), Some(175_928_847_299_117_063));
        assert_eq!(parse_snowflake_id("<@!175928847299117063>"), Some(175_928_847_299_117_063));
        assert_eq!(
            parse_snowflake_id("https://discord.com/users/175928847299117063"),
            Some(175_928_847_299_117_063)
        );
        assert_eq!(parse_snowflake_id("0"), None);
        assert_eq!(parse_snowflake_id("not-an-id"), None);
    }

    #[test]
    fn validates_domains_and_public_ipv4_only() {
        assert_eq!(
            normalize_domain("https://Example.COM/path"),
            Some("example.com".to_owned())
        );
        assert_eq!(normalize_domain("localhost"), None);
        assert_eq!(normalize_domain("1.1.1.1"), None);
        assert_eq!(normalize_domain("bad..domain.com"), None);

        assert_eq!(parse_public_ipv4("1.1.1.1"), Some(Ipv4Addr::new(1, 1, 1, 1)));
        assert_eq!(parse_public_ipv4("127.0.0.1"), None);
        assert_eq!(parse_public_ipv4("192.168.1.1"), None);
        assert_eq!(parse_public_ipv4("10.0.0.1"), None);
    }

    #[test]
    fn formats_rdap_and_ip_json_responses() {
        let rdap = json!({
            "ldhName": "EXAMPLE.COM",
            "status": ["client transfer prohibited"],
            "events": [
                {"eventAction": "registration", "eventDate": "1995-08-14T04:00:00Z"},
                {"eventAction": "expiration", "eventDate": "2027-08-13T04:00:00Z"}
            ],
            "entities": [
                {"roles": ["registrar"], "vcardArray": ["vcard", [["fn", {}, "text", "RESERVED-IANA"]]]}
            ],
            "nameservers": [{"ldhName": "A.IANA-SERVERS.NET"}]
        });
        let rdap_text = format_rdap_report("example.com", &rdap);
        assert!(rdap_text.contains("EXAMPLE.COM"));
        assert!(rdap_text.contains("RESERVED-IANA"));
        assert!(rdap_text.contains("A.IANA-SERVERS.NET"));

        let ip = json!({
            "ipAddress": "1.1.1.1",
            "countryName": "Australia",
            "countryCode": "AU",
            "regionName": "Queensland",
            "cityName": "Brisbane",
            "timeZone": "+10:00",
            "isProxy": false
        });
        let ip_text = format_ip_report(&ip);
        assert!(ip_text.contains("1.1.1.1"));
        assert!(ip_text.contains("Brisbane, Queensland, Australia"));
        assert!(ip_text.contains("Proxy Flag: `No`"));
    }
}
