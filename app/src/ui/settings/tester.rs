//! The DDRT overview page and its nested Report a Bug page, in the DDRT Settings group.
//!
//! Built cleanly from settings primitives and surfaces (`headings`, `rows`, `buttons`, `color` tokens) so it reads
//! natively inside the settings dialog while giving Vencord-style quick actions, runtime telemetry, release notes,
//! update controls, bug reporting, and community access.

use super::client_theme::solid;
use super::{ButtonKind, button, color, mask_icon};
use crate::parity::Parity;
use crate::ui::{Root, motion};
use crate::updater::{self, Channel, State, Version};
use gpui::{
    AnyElement, ClipboardItem, Context, FontWeight, SharedString, Window, div, img, prelude::*, px,
};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Invite code for the XploitHub community server, opened inside DDRT through the existing invite modal.
pub(crate) const DDRT_INVITE_CODE: &str = "3fb9Q7ucSN";

/// How often the DDRT page refreshes the process's private working set while visible.
const MEMORY_REFRESH_INTERVAL: Duration = Duration::from_secs(2);

/// Where testers open an issue: the update repository's new-issue page (`updater::repository`).
pub(crate) fn issues_url() -> String {
    format!("{}/issues/new", updater::repository().trim_end_matches('/'))
}

/// The repository's releases page ("All releases").
pub(crate) fn releases_url() -> String {
    format!("{}/releases", updater::repository().trim_end_matches('/'))
}

/// Who testers can reach out to for support.
pub(crate) const CONTACT: &str = "asrarkahnn";

/// Live private working set sample and its cancellable 2-second refresh task.
#[derive(Default)]
pub(in crate::ui) struct MemoryMonitor {
    bytes: Option<u64>,
    task: Option<gpui::Task<()>>,
}

impl MemoryMonitor {
    /// Drops any running refresh task immediately so no timer remains after leaving the page or hiding the window.
    pub(in crate::ui) fn stop(&mut self) {
        self.task = None;
    }

    #[cfg(all(test, feature = "capture"))]
    pub(in crate::ui) fn is_running(&self) -> bool {
        self.task.is_some()
    }
}

/// Formats private working set bytes as rounded MiB ("214 MB"), matching Task Manager's MB units.
pub(crate) fn format_memory_mb(bytes: u64) -> String {
    let mb = bytes.saturating_add(1 << 19) >> 20;
    format!("{mb} MB")
}

/// Platform capability for updater status copy when `status.not_installed` is set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UpdatePlatform {
    Windows,
    Linux,
    Unsupported,
}

impl UpdatePlatform {
    fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(target_os = "linux") {
            Self::Linux
        } else {
            Self::Unsupported
        }
    }
}

/// What clicking the DDRT page's updater button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UpdaterAction {
    None,
    Check,
    Restart,
}

/// Button state and accompanying status note derived from [`updater::State`] and [`updater::Status`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct UpdaterView {
    pub button_label: String,
    pub primary: bool,
    pub enabled: bool,
    pub action: UpdaterAction,
    pub note: Option<String>,
    pub is_error: bool,
}

fn month_name(month: u32) -> Option<&'static str> {
    match month {
        1 => Some("January"),
        2 => Some("February"),
        3 => Some("March"),
        4 => Some("April"),
        5 => Some("May"),
        6 => Some("June"),
        7 => Some("July"),
        8 => Some("August"),
        9 => Some("September"),
        10 => Some("October"),
        11 => Some("November"),
        12 => Some("December"),
        _ => None,
    }
}

fn parse_iso_date(text: &str) -> Option<(i32, u32, u32)> {
    let mut parts = text.trim().split('-');
    let year: i32 = parts.next()?.parse().ok()?;
    let month: u32 = parts.next()?.parse().ok()?;
    let day: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    Some((year, month, day))
}

/// Formats the running version with its channel and build date (e.g. `"0.6.0 nightly, 17 December"`).
pub(crate) fn version_subtitle(version: &Version, tester: bool, build_date: &str) -> String {
    let nightly = version.is_nightly() || tester;
    let ver = if version.is_nightly() {
        version.core_string()
    } else {
        version.to_string()
    };
    let channel = if nightly { "nightly" } else { "stable" };
    let date = version
        .nightly_stamp_date()
        .or_else(|| parse_iso_date(build_date))
        .and_then(|(_, month, day)| month_name(month).map(|name| format!("{day} {name}")));
    match date {
        Some(date) => format!("{ver} {channel}, {date}"),
        None => format!("{ver} {channel}"),
    }
}

/// "Last checked at 18:30." in local time.
fn checked_at(seconds: u64) -> String {
    use chrono::TimeZone as _;
    chrono::Local
        .timestamp_opt(seconds as i64, 0)
        .single()
        .map(|time| format!("Last checked at {}.", time.format("%H:%M")))
        .unwrap_or_default()
}

/// Computes the single updater button state and status message for every updater state and platform.
pub(crate) fn updater_view_for(
    state: &State,
    status: &updater::Status,
    platform: UpdatePlatform,
) -> UpdaterView {
    let checked = status.last_checked.map(checked_at).unwrap_or_default();
    match state {
        State::Ready { version } => {
            let note = if let Some((done, total)) = status.progress {
                format!(
                    "Version {version} is ready. Downloading newer version ({}% of {:.1} MB).",
                    done.saturating_mul(100) / total.max(1),
                    total as f64 / 1_000_000.
                )
            } else if status.checking {
                format!("Version {version} is ready. Checking for a newer update...")
            } else if let Some(error) = &status.error {
                format!("Version {version} is ready. Last check failed: {error}. {checked}")
                    .trim()
                    .to_owned()
            } else if status.last_checked.is_some() {
                format!(
                    "Version {version} is ready. Restart to install it. DDRT opens again on its own. {checked}"
                )
            } else {
                format!(
                    "Version {version} is ready. Restart to install it. DDRT opens again on its own."
                )
            };
            UpdaterView {
                button_label: "Restart to Update".to_owned(),
                primary: true,
                enabled: true,
                action: UpdaterAction::Restart,
                note: Some(note),
                is_error: false,
            }
        }
        State::Downloading { version } => {
            let (button_label, progress_note) = match status.progress {
                Some((done, total)) => {
                    let pct = done.saturating_mul(100) / total.max(1);
                    (
                        format!("Downloading {pct}%"),
                        format!(" {pct}% of {:.1} MB.", total as f64 / 1_000_000.),
                    )
                }
                None => ("Downloading...".to_owned(), String::new()),
            };
            UpdaterView {
                button_label,
                primary: false,
                enabled: false,
                action: UpdaterAction::None,
                note: Some(format!(
                    "Downloading version {version}. Checked and verified before it can be installed.{progress_note}"
                )),
                is_error: false,
            }
        }
        State::NotAvailable if status.checking => UpdaterView {
            button_label: "Checking...".to_owned(),
            primary: false,
            enabled: false,
            action: UpdaterAction::None,
            note: Some("Checking for updates.".to_owned()),
            is_error: false,
        },
        State::NotAvailable if status.not_installed => {
            let note = match platform {
                UpdatePlatform::Linux => {
                    "Updates need the AppImage. This copy was not started from the AppImage, so it is updated by the package or archive it came from."
                }
                UpdatePlatform::Windows => {
                    "Updates require an installed copy (ddrt-win-x64-setup.exe); portable builds do not self-update."
                }
                UpdatePlatform::Unsupported => {
                    "This build does not update itself. Install updates from the package or archive it came from."
                }
            };
            UpdaterView {
                button_label: "Check for Updates".to_owned(),
                primary: false,
                enabled: false,
                action: UpdaterAction::None,
                note: Some(note.to_owned()),
                is_error: false,
            }
        }
        State::NotAvailable => match &status.error {
            Some(error) => UpdaterView {
                button_label: "Retry".to_owned(),
                primary: false,
                enabled: true,
                action: UpdaterAction::Check,
                note: Some(format!("The last check failed: {error}. {checked}").trim().to_owned()),
                is_error: true,
            },
            None if status.last_checked.is_some() => UpdaterView {
                button_label: "Check for Updates".to_owned(),
                primary: false,
                enabled: true,
                action: UpdaterAction::Check,
                note: Some(format!("DDRT is up to date. {checked}").trim().to_owned()),
                is_error: false,
            },
            None => UpdaterView {
                button_label: "Check for Updates".to_owned(),
                primary: false,
                enabled: true,
                action: UpdaterAction::Check,
                note: Some("Updates are checked every hour.".to_owned()),
                is_error: false,
            },
        },
    }
}

fn heading(text: &'static str) -> AnyElement {
    div()
        .pb(px(20.))
        .text_size(px(24.))
        .line_height(px(32.))
        .font_weight(FontWeight(500.))
        .text_color(color("--text-strong"))
        .child(text)
        .into_any_element()
}

fn label(text: impl Into<SharedString>) -> gpui::Div {
    div()
        .text_size(px(16.))
        .line_height(px(20.))
        .font_weight(FontWeight(500.))
        .text_color(color("--text-strong"))
        .child(text.into())
}

fn subtle(text: impl Into<SharedString>) -> gpui::Div {
    div()
        .text_size(px(14.))
        .line_height(px(18.))
        .text_color(color("--text-subtle"))
        .child(text.into())
}

/// A row: label and description on the left, the controls at the end, wrapping cleanly on narrow widths.
fn row(
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    controls: Vec<AnyElement>,
) -> AnyElement {
    let description: SharedString = description.into();
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(16.))
        .child(
            div()
                .flex_1()
                .min_w(px(180.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(label(title))
                .when(!description.is_empty(), |this| {
                    this.child(subtle(description))
                }),
        )
        .child(div().flex_none().flex().gap(px(8.)).children(controls))
        .into_any_element()
}

/// The log files a bug report needs, as (title, description, path, whether it is a folder).
pub(crate) fn report_files() -> Vec<(&'static str, &'static str, PathBuf, bool)> {
    let Some(data) = crate::storage::data_dir() else {
        return Vec::new();
    };
    vec![
        (
            "App logs",
            "What the app did, one file per start (the newest five are kept).",
            crate::logging::tester_folder().unwrap_or_else(|| data.join("logs")),
            true,
        ),
        (
            "Crash log",
            "Written when the app closes on an error.",
            data.join("panic.log"),
            false,
        ),
        (
            "Voice logs",
            "Written while Debug Logging is on in Voice & Video > Advanced.",
            data.join("voice"),
            true,
        ),
    ]
}

/// Shows a file in Explorer (a folder opens; a file is selected in its folder). A capture run only logs it.
fn reveal(path: &Path, cx: &mut gpui::App) {
    if crate::storage::is_capture_run() {
        tracing::info!("report a bug: reveal (capture no-op)");
        return;
    }
    if path.is_dir() {
        cx.open_with_system(path);
    } else {
        cx.reveal_path(path);
    }
}

fn latest_crash_report(data_dir: &Path) -> Option<String> {
    let raw = std::fs::read_to_string(data_dir.join("panic.log")).ok()?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    const MAX_BYTES: usize = 8192;
    let slice = if trimmed.len() <= MAX_BYTES {
        trimmed
    } else {
        let mut start = trimmed.len() - MAX_BYTES;
        while start < trimmed.len() && !trimmed.is_char_boundary(start) {
            start += 1;
        }
        &trimmed[start..]
    };
    Some(slice.to_owned())
}

impl Root {
    /// Whether the DDRT overview page is open and visible so the memory readout should refresh.
    pub(in crate::ui) fn ddrt_memory_active(&self, window_visible: bool) -> bool {
        self.settings
            .as_ref()
            .is_some_and(|open| open.page == super::Page::Ddrt)
            && self.settings_extra.subpage.is_none()
            && window_visible
    }

    /// Starts or cancels the 2-second private working set refresh task based on page and window visibility.
    pub(in crate::ui) fn sync_ddrt_memory_timer(
        &mut self,
        window_visible: bool,
        cx: &mut Context<Self>,
    ) {
        if !self.ddrt_memory_active(window_visible) {
            self.settings_extra.memory.stop();
            return;
        }
        if self.settings_extra.memory.task.is_some() {
            return;
        }
        let sample = crate::mem_report::private_working_set();
        self.settings_extra.memory.bytes = sample;
        if sample.is_none() {
            return;
        }
        let task = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(MEMORY_REFRESH_INTERVAL)
                    .await;
                let next = crate::mem_report::private_working_set();
                let keep = this
                    .update(cx, |this, cx| {
                        if !this.ddrt_memory_active(motion::window_visible()) {
                            this.settings_extra.memory.stop();
                            return false;
                        }
                        let prev_text = this.settings_extra.memory.bytes.map(format_memory_mb);
                        let next_text = next.map(format_memory_mb);
                        this.settings_extra.memory.bytes = next;
                        if prev_text != next_text {
                            cx.notify();
                        }
                        true
                    })
                    .unwrap_or(false);
                if !keep {
                    break;
                }
            }
        });
        self.settings_extra.memory.task = Some(task);
    }

    fn copy_crash_log(&mut self, cx: &mut Context<Self>) {
        let header = format!(
            "DDRT {} ({})",
            updater::current_version(),
            crate::provenance::short()
        );
        let Some(report) = crate::storage::data_dir().and_then(|dir| latest_crash_report(&dir)) else {
            self.put_app_toast("No crash log recorded".to_owned(), true, cx);
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(format!("{header}\n\n{report}")));
        self.put_app_toast("Copied latest crash log".to_owned(), true, cx);
    }

    /// The DDRT overview settings page: identity card + updater action, runtime stats, quick actions,
    /// release notes, updates & diagnostics card, and community invite card.
    pub(super) fn ddrt_page(
        &self,
        width: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let state = updater::state();
        let status = updater::status();
        let current = updater::current_version();
        let view = updater_view_for(&state, &status, UpdatePlatform::current());
        let subtitle = version_subtitle(&current, updater::tester_build(), crate::provenance::BUILD_DATE);

        let app_icon = div()
            .flex_none()
            .size(px(52.))
            .rounded_full()
            .border_1()
            .border_color(color("--border-subtle"))
            .overflow_hidden()
            .child(img(crate::branding::qr_logo()).size(px(52.)).rounded_full());

        let btn_kind = if view.primary {
            ButtonKind::Primary
        } else {
            ButtonKind::Secondary
        };
        let action = view.action;
        let action_btn: AnyElement = if view.enabled {
            self.settings_stop(
                div()
                    .id("ddrt-update-action-press")
                    .flex_none()
                    .rounded(px(8.))
                    .child(button("ddrt-update-action", view.button_label, btn_kind)),
                "ddrt-update-action",
                8.,
                cx,
            )
            .on_click(cx.listener(move |this, _, _, cx| match action {
                UpdaterAction::Check => {
                    updater::request_check();
                    cx.notify();
                }
                UpdaterAction::Restart => this.update_clicked(cx),
                UpdaterAction::None => {}
            }))
            .into_any_element()
        } else {
            div()
                .id("ddrt-update-action-disabled")
                .flex_none()
                .opacity(0.5)
                .child(button("ddrt-update-action", view.button_label, btn_kind))
                .into_any_element()
        };

        let card_shell = || {
            div()
                .p(px(16.))
                .rounded(px(8.))
                .border_1()
                .border_color(color("--border-subtle"))
                .bg(solid("--background-surface-high"))
                .flex()
                .flex_col()
        };

        let section_heading = |title_text: &'static str| {
            div()
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(FontWeight(600.))
                .text_color(color("--text-muted"))
                .child(title_text)
        };

        let hero = card_shell()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(16.))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(200.))
                            .flex()
                            .items_center()
                            .gap(px(14.))
                            .child(app_icon)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.))
                                    .child(
                                        div()
                                            .flex()
                                            .items_baseline()
                                            .gap(px(8.))
                                            .child(
                                                div()
                                                    .text_size(px(22.))
                                                    .line_height(px(28.))
                                                    .font_weight(FontWeight(600.))
                                                    .text_color(color("--text-strong"))
                                                    .child("DDRT"),
                                            )
                                            .child(
                                                div()
                                                    .px(px(6.))
                                                    .py(px(2.))
                                                    .rounded(px(4.))
                                                    .bg(solid("--background-base-lowest"))
                                                    .border_1()
                                                    .border_color(color("--border-subtle"))
                                                    .text_size(px(11.))
                                                    .line_height(px(14.))
                                                    .font_weight(FontWeight(500.))
                                                    .text_color(color("--text-subtle"))
                                                    .child(subtitle),
                                            ),
                                    )
                                    .child(subtle("Discord Developer Rust Tool \u{00b7} Native Rust desktop client")),
                            ),
                    )
                    .child(action_btn),
            )
            .when_some(view.note, |col, note| {
                col.child(
                    div()
                        .pt(px(10.))
                        .border_t_1()
                        .border_color(color("--border-subtle"))
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(color(if view.is_error {
                            "--text-feedback-critical"
                        } else {
                            "--text-subtle"
                        }))
                        .child(note),
                )
            })
            .into_any_element();

        let plugin_count = crate::plugins::DEFS.len();
        let enabled_count = crate::plugins::with(|s| {
            crate::plugins::DEFS
                .iter()
                .filter(|d| s.is_on(d.id))
                .count()
        });
        let memory_text = self
            .settings_extra
            .memory
            .bytes
            .map(format_memory_mb)
            .unwrap_or_else(|| "Unavailable".to_owned());

        let stat_tile = |id: &'static str, title: &'static str, value: String, detail: &'static str| {
            div()
                .id(id)
                .flex_1()
                .min_w(px(140.))
                .px(px(14.))
                .py(px(12.))
                .rounded(px(8.))
                .border_1()
                .border_color(color("--border-subtle"))
                .bg(solid("--background-surface-high"))
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .font_weight(FontWeight(500.))
                        .text_color(color("--text-muted"))
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(16.))
                        .line_height(px(20.))
                        .font_weight(FontWeight(600.))
                        .text_color(color("--text-strong"))
                        .child(value),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(color("--text-subtle"))
                        .child(detail),
                )
        };

        let runtime_summary = div()
            .flex()
            .flex_wrap()
            .gap(px(10.))
            .child(stat_tile(
                "ddrt-stat-engine",
                "Engine",
                "Rust + GPUI".to_owned(),
                if cfg!(windows) { "Windows x64" } else { "Linux x64" },
            ))
            .child(stat_tile(
                "ddrt-stat-plugins",
                "Plugins",
                format!("{enabled_count} / {plugin_count} active"),
                "Native modules",
            ))
            .child(stat_tile(
                "ddrt-stat-memory",
                "Memory in use",
                memory_text,
                "Private working set",
            ))
            .into_any_element();

        let mut sections = vec![hero, div().h(px(16.)).into_any_element(), runtime_summary];

        let quick_card = |id: &'static str, title: &'static str, subtitle_text: &'static str, icon_name: &'static str| {
            div()
                .id(id)
                .flex_1()
                .min_w(px(160.))
                .px(px(14.))
                .py(px(12.))
                .rounded(px(8.))
                .border_1()
                .border_color(color("--border-subtle"))
                .bg(solid("--background-surface-high"))
                .flex()
                .items_center()
                .gap(px(12.))
                .cursor_pointer()
                .hover(|s| s.bg(color("--background-mod-subtle")))
                .child(mask_icon(icon_name, 20., "--text-default"))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(px(14.))
                                .line_height(px(18.))
                                .font_weight(FontWeight(600.))
                                .text_color(color("--text-strong"))
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .text_color(color("--text-subtle"))
                                .child(subtitle_text),
                        ),
                )
        };
        sections.push(div().h(px(20.)).into_any_element());
        sections.push(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(section_heading("QUICK ACTIONS"))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(10.))
                        .child(
                            self.settings_stop(
                                quick_card("ddrt-qa-bug", "Report a Bug", "Logs & issue tracker", "report_bug"),
                                "ddrt-qa-bug",
                                8.,
                                cx,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.settings_subpage_open(
                                    super::actions::Subpage::ReportBug,
                                    cx,
                                );
                            })),
                        )
                        .child(
                            self.settings_stop(
                                quick_card("ddrt-qa-themes", "Themes", "Quick CSS & stores", "appearance"),
                                "ddrt-qa-themes",
                                8.,
                                cx,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_settings_page("themes", cx);
                            })),
                        )
                        .child(
                            self.settings_stop(
                                quick_card("ddrt-qa-source", "Source Code", "GitHub repository", "developer"),
                                "ddrt-qa-source",
                                8.,
                                cx,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.settings_open_url(
                                    "https://github.com/BlowMyKindAway/DDRT-Custom-Client-Rust",
                                    cx,
                                );
                            })),
                        ),
                )
                .into_any_element(),
        );

        if let Some((notes_heading, bullets)) = updater::notes::notes_for_display(
            &current,
            &state,
            status.release_notes.as_ref(),
        )
        .or_else(|| updater::notes::bundled_highlights(&current))
        {
            let all_releases = self
                .settings_stop(
                    div()
                        .id("ddrt-all-releases")
                        .flex_none()
                        .rounded(px(4.))
                        .cursor_pointer()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(FontWeight(500.))
                        .text_color(color("--text-link"))
                        .when(self.underline_links(), |link| link.underline())
                        .hover(|s| s.underline()),
                    "ddrt-all-releases",
                    4.,
                    cx,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.settings_open_url(&releases_url(), cx);
                }))
                .child("All releases");

            sections.push(div().h(px(20.)).into_any_element());
            sections.push(
                card_shell()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_baseline()
                            .justify_between()
                            .gap(px(12.))
                            .child(
                                div()
                                    .text_size(px(16.))
                                    .line_height(px(22.))
                                    .font_weight(FontWeight(600.))
                                    .text_color(color("--text-strong"))
                                    .child(notes_heading),
                            )
                            .child(all_releases),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .children(bullets.into_iter().map(|item| {
                                div()
                                    .flex()
                                    .items_start()
                                    .gap(px(10.))
                                    .pl(px(2.))
                                    .child(
                                        div()
                                            .mt(px(7.))
                                            .size(px(5.))
                                            .rounded_full()
                                            .flex_none()
                                            .bg(color("--text-subtle")),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.))
                                            .text_size(px(14.))
                                            .line_height(px(20.))
                                            .text_color(color("--text-default"))
                                            .child(SharedString::from(item)),
                                    )
                            })),
                    )
                    .into_any_element(),
            );
        }

        let current_channel = updater::channel();
        let segment = |id: &'static str, choice: Channel, name: &'static str, cx: &mut Context<Self>| {
            let active = current_channel == choice;
            self.settings_stop(
                div()
                    .id(id)
                    .h(px(30.))
                    .px(px(14.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(if active {
                        color("--border-subtle")
                    } else {
                        gpui::rgba(0)
                    })
                    .when(active, |s| s.bg(color("--background-surface-highest")))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .font_weight(FontWeight(500.))
                    .text_color(color(if active {
                        "--text-strong"
                    } else {
                        "--text-subtle"
                    }))
                    .when(!active, |s| s.hover(|h| h.text_color(color("--text-strong")))),
                id,
                6.,
                cx,
            )
            .on_click(cx.listener(move |_, _, _, cx| {
                if updater::channel() != choice {
                    updater::set_channel(choice);
                }
                cx.notify();
            }))
            .child(name)
            .into_any_element()
        };

        let channel_control = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(2.))
            .p(px(3.))
            .rounded(px(8.))
            .border_1()
            .border_color(color("--border-subtle"))
            .bg(solid("--background-base-lowest"))
            .child(segment("ddrt-channel-stable", Channel::Stable, "Stable", cx))
            .child(segment("ddrt-channel-nightly", Channel::Nightly, "Nightly", cx))
            .into_any_element();

        let channel_row = row(
            "Update channel",
            "Nightly delivers latest changes first; Stable ships verified milestones.",
            vec![channel_control],
        );

        let crash_copy_btn = self
            .settings_stop(
                div()
                    .id("ddrt-copy-crash-press")
                    .flex_none()
                    .rounded(px(8.))
                    .child(button(
                        "ddrt-copy-crash",
                        "Copy Crash Log",
                        ButtonKind::Secondary,
                    )),
                "ddrt-copy-crash",
                8.,
                cx,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.copy_crash_log(cx);
            }))
            .into_any_element();

        let crash_row = row(
            "Latest crash report",
            "Copy the trailing crash trace from panic.log together with your running build version.",
            vec![crash_copy_btn],
        );

        let report_row = self
            .settings_stop(
                div()
                    .id("ddrt-report-bug")
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .min_h(px(44.))
                    .p(px(8.))
                    .mx(px(-8.))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .hover(|style| style.bg(color("--background-mod-subtle"))),
                "ddrt-report-bug",
                8.,
                cx,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.settings_subpage_open(super::actions::Subpage::ReportBug, cx);
            }))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(label("Report a bug & logs"))
                    .child(subtle("Open app logs, crash dumps, voice debug traces, or file a GitHub issue.")),
            )
            .child(mask_icon(
                "settings_chevron",
                20.,
                "--interactive-text-default",
            ))
            .into_any_element();

        let copy_diagnostics_btn = self
            .settings_stop(
                div()
                    .id("ddrt-open-diagnostics-press")
                    .flex_none()
                    .rounded(px(8.))
                    .child(button(
                        "ddrt-open-diagnostics",
                        "Open Diagnostics",
                        ButtonKind::Secondary,
                    )),
                "ddrt-open-diagnostics",
                8.,
                cx,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.open_settings_page("client-diagnostics", cx);
            }))
            .into_any_element();

        let diagnostics_row = row(
            "Client diagnostics",
            "Inspect per-plugin timing, frame cadence, memory trend, and blocking spans.",
            vec![copy_diagnostics_btn],
        );

        let console_btn = self
            .settings_stop(
                div()
                    .id("ddrt-open-console-press")
                    .flex_none()
                    .rounded(px(8.))
                    .child(button(
                        "ddrt-open-console",
                        "Open Console",
                        ButtonKind::Secondary,
                    )),
                "ddrt-open-console",
                8.,
                cx,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.open_settings_page("console", cx);
            }))
            .into_any_element();

        let console_row = row(
            "Developer console",
            "Live redacted log stream and diagnostic commands (Ctrl+Shift+I).",
            vec![console_btn],
        );

        sections.push(div().h(px(20.)).into_any_element());
        sections.push(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(section_heading("INTERFACE"))
                .child(
                    card_shell()
                        .gap(px(16.))
                        .children(super::pages::nodes(super::Page::Ddrt).iter().map(|node| {
                            div()
                                .parity(node.key())
                                .child(self.render_node(node, width, window, cx))
                        })),
                )
                .into_any_element(),
        );

        sections.push(div().h(px(20.)).into_any_element());
        sections.push(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(section_heading("UPDATES & DIAGNOSTICS"))
                .child(
                    card_shell()
                        .gap(px(16.))
                        .child(channel_row)
                        .child(div().h(px(1.)).bg(color("--border-subtle")))
                        .child(crash_row)
                        .child(div().h(px(1.)).bg(color("--border-subtle")))
                        .child(diagnostics_row)
                        .child(div().h(px(1.)).bg(color("--border-subtle")))
                        .child(console_row)
                        .child(div().h(px(1.)).bg(color("--border-subtle")))
                        .child(report_row),
                )
                .into_any_element(),
        );

        let server_btn = self
            .settings_stop(
                div()
                    .id("ddrt-server-open-press")
                    .flex_none()
                    .rounded(px(8.))
                    .child(button("ddrt-server-open", "Join Server", ButtonKind::Primary)),
                "ddrt-server-open",
                8.,
                cx,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.open_invite_link(DDRT_INVITE_CODE, cx);
            }))
            .into_any_element();

        let server_row = row(
            "XploitHub",
            "Community support, release notifications, and nightly announcements.",
            vec![server_btn],
        );

        sections.push(div().h(px(20.)).into_any_element());
        sections.push(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(section_heading("COMMUNITY"))
                .child(card_shell().child(server_row))
                .into_any_element(),
        );

        sections
    }

    pub(super) fn report_bug_page(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let logging = crate::logging::tester_folder().is_some();
        let issues_btn = self
            .settings_stop(
                div()
                    .id("report-open-issues-press")
                    .flex_none()
                    .rounded(px(8.))
                    .child(button(
                        "report-open-issues",
                        "Open GitHub Issues",
                        ButtonKind::Primary,
                    )),
                "report-open-issues",
                8.,
                cx,
            )
            .on_click(cx.listener(|_, _, _, cx| {
                if crate::storage::is_capture_run() {
                    tracing::info!("report a bug: issues (capture no-op)");
                } else {
                    cx.open_url(&issues_url());
                }
            }));
        let copy_contact_btn = self
            .settings_stop(
                div()
                    .id("report-copy-contact-press")
                    .flex_none()
                    .rounded(px(8.))
                    .child(button(
                        "report-copy-contact",
                        "Copy Discord Username",
                        ButtonKind::Secondary,
                    )),
                "report-copy-contact",
                8.,
                cx,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(CONTACT.to_owned()));
                this.put_app_toast("Copied!".to_owned(), true, cx);
            }));
        let intro = div()
            .p(px(16.))
            .rounded(px(8.))
            .bg(color("--background-mod-subtle"))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(label("Something went wrong?"))
            .child(subtle(format!(
                "Open an issue on GitHub Issues (a free GitHub account is enough) and attach the files below, or send \
                 them to {CONTACT} on Discord. Say what you did and what happened; a screenshot or video helps too. The \
                 logs say what the app did; they hold no password or token."
            )))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .pt(px(4.))
                    .child(issues_btn)
                    .child(copy_contact_btn),
            )
            .into_any_element();
        // The whole version and commit: a report has to say which build it is about.
        let build = format!(
            "{} ({})",
            updater::current_version(),
            crate::provenance::short()
        );
        let copied = build.clone();
        let version = row(
            "Version",
            build,
            vec![
                self.settings_stop(
                    div()
                        .id("report-copy-version-press")
                        .flex_none()
                        .rounded(px(8.))
                        .child(button("report-copy-version", "Copy", ButtonKind::Secondary)),
                    "report-copy-version",
                    8.,
                    cx,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
                    this.put_app_toast("Copied!".to_owned(), true, cx);
                }))
                .into_any_element(),
            ],
        );
        let files: Vec<AnyElement> = report_files()
            .into_iter()
            .enumerate()
            .map(|(index, (title, about, path, _))| {
                let shown = path.display().to_string();
                let (open, copy) = (path.clone(), shown.clone());
                let open_key = format!("report-open-{index}");
                let copy_key = format!("report-copy-{index}");
                let description = if title == "App logs" && !logging {
                    "Off: only tester builds keep one. Turn it on below, then do what went wrong again.".to_owned()
                } else {
                    format!("{about}\n{shown}")
                };
                let mut controls = vec![
                    self.settings_stop(
                        div()
                            .id(SharedString::from(open_key.clone()))
                            .rounded(px(8.))
                            .child(button(
                                SharedString::from(format!("report-open-button-{index}")),
                                "Open Folder",
                                ButtonKind::Secondary,
                            )),
                        &open_key,
                        8.,
                        cx,
                    )
                    .on_click(cx.listener(move |_, _, _, cx| reveal(&open, cx)))
                    .into_any_element(),
                    self.settings_stop(
                        div()
                            .id(SharedString::from(copy_key.clone()))
                            .rounded(px(8.))
                            .child(button(
                                SharedString::from(format!("report-copy-button-{index}")),
                                "Copy Path",
                                ButtonKind::Secondary,
                            )),
                        &copy_key,
                        8.,
                        cx,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                        this.put_app_toast("Copied!".to_owned(), true, cx);
                    }))
                    .into_any_element(),
                ];
                if title == "Crash log" {
                    controls.push(
                        self.settings_stop(
                            div()
                                .id("report-copy-crash-contents")
                                .rounded(px(8.))
                                .child(button(
                                    "report-copy-crash-btn",
                                    "Copy Log",
                                    ButtonKind::Secondary,
                                )),
                            "report-copy-crash-contents",
                            8.,
                            cx,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.copy_crash_log(cx);
                        }))
                        .into_any_element(),
                    );
                }
                row(title, description, controls)
            })
            .collect();
        let keep = (!updater::tester_build()).then(|| {
            let switch = self.settings_stop(
                super::render::plain_switch(
                    "report-keep-log".into(),
                    logging,
                    |_, on| set_keep_log(on),
                    cx,
                ),
                "report-keep-log",
                16.,
                cx,
            );
            row(
                "Keep a log file",
                "Tester builds always keep one. Here it starts now and on every start until it is turned off.",
                vec![switch.into_any_element()],
            )
        });
        vec![
            heading("Report a Bug"),
            intro,
            div().h(px(24.)).into_any_element(),
            div()
                .flex()
                .flex_col()
                .gap(px(24.))
                .child(version)
                .children(files)
                .children(keep)
                .into_any_element(),
        ]
    }
}

fn set_keep_log(on: bool) {
    crate::storage::set("logging.keep", serde_json::json!(on));
    if on {
        if crate::logging::tester_folder().is_none()
            && !crate::storage::is_capture_run()
            && let Some(dir) = crate::storage::data_dir()
        {
            crate::logging::start_tester_file(&dir.join("logs"));
        }
    } else {
        crate::logging::stop_tester_file();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_subtitle_formats_nightly_and_stable_dates() {
        let nightly = Version::parse("0.6.0-nightly.202612161400").unwrap();
        assert_eq!(
            version_subtitle(&nightly, true, "2026-12-10"),
            "0.6.0 nightly, 16 December"
        );
        let stable = Version::parse("0.6.0").unwrap();
        assert_eq!(
            version_subtitle(&stable, false, "2026-12-16"),
            "0.6.0 stable, 16 December"
        );
        assert_eq!(version_subtitle(&stable, false, ""), "0.6.0 stable");
    }

    #[test]
    fn updater_view_covers_every_state_and_platform() {
        let idle = updater_view_for(
            &State::NotAvailable,
            &updater::Status::default(),
            UpdatePlatform::Windows,
        );
        assert_eq!(idle.button_label, "Check for Updates");
        assert!(idle.enabled && !idle.primary);
        assert_eq!(idle.action, UpdaterAction::Check);

        let checking = updater_view_for(
            &State::NotAvailable,
            &updater::Status {
                checking: true,
                ..Default::default()
            },
            UpdatePlatform::Windows,
        );
        assert_eq!(checking.button_label, "Checking...");
        assert!(!checking.enabled);

        let downloading = updater_view_for(
            &State::Downloading {
                version: "0.7.0".to_owned(),
            },
            &updater::Status {
                progress: Some((4_200_000, 10_000_000)),
                ..Default::default()
            },
            UpdatePlatform::Windows,
        );
        assert_eq!(downloading.button_label, "Downloading 42%");
        assert!(!downloading.enabled);
        assert!(downloading.note.unwrap().contains("42%"));

        let ready = updater_view_for(
            &State::Ready {
                version: "0.7.0".to_owned(),
            },
            &updater::Status::default(),
            UpdatePlatform::Windows,
        );
        assert_eq!(ready.button_label, "Restart to Update");
        assert!(ready.primary && ready.enabled);
        assert_eq!(ready.action, UpdaterAction::Restart);

        let failed = updater_view_for(
            &State::NotAvailable,
            &updater::Status {
                error: Some("network error".to_owned()),
                ..Default::default()
            },
            UpdatePlatform::Windows,
        );
        assert_eq!(failed.button_label, "Retry");
        assert!(failed.enabled && failed.is_error);
        assert_eq!(failed.action, UpdaterAction::Check);

        let linux_pkg = updater_view_for(
            &State::NotAvailable,
            &updater::Status {
                not_installed: true,
                ..Default::default()
            },
            UpdatePlatform::Linux,
        );
        assert!(!linux_pkg.enabled);
        assert!(linux_pkg.note.unwrap().contains("AppImage"));

        let win_portable = updater_view_for(
            &State::NotAvailable,
            &updater::Status {
                not_installed: true,
                ..Default::default()
            },
            UpdatePlatform::Windows,
        );
        assert!(!win_portable.enabled);
        assert!(win_portable.note.unwrap().contains("ddrt-win-x64-setup.exe"));

        let no_updater = updater_view_for(
            &State::NotAvailable,
            &updater::Status {
                not_installed: true,
                ..Default::default()
            },
            UpdatePlatform::Unsupported,
        );
        assert!(!no_updater.enabled);
        assert!(no_updater.note.unwrap().contains("does not update itself"));
    }

    #[test]
    fn memory_formatting_uses_rounded_mb() {
        assert_eq!(format_memory_mb(214 * (1 << 20)), "214 MB");
        assert_eq!(format_memory_mb(214 * (1 << 20) + 600_000), "215 MB");
    }

    #[test]
    fn latest_crash_report_reads_tail_and_ignores_missing_or_empty() {
        let dir = std::env::temp_dir().join(format!("ddrt-crash-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(latest_crash_report(&dir), None);

        std::fs::write(dir.join("panic.log"), "   \n").unwrap();
        assert_eq!(latest_crash_report(&dir), None);

        std::fs::write(dir.join("panic.log"), "panic at main.rs:10\n").unwrap();
        assert_eq!(
            latest_crash_report(&dir).as_deref(),
            Some("panic at main.rs:10")
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
