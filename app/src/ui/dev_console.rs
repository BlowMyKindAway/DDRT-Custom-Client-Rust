//! Native Developer Console for DDRT (Rust + GPUI).
//!
//! Renders both as a dockable bottom drawer (`Ctrl+Shift+I`, Escape closes) and as a full page
//! inside Settings -> DDRT Settings -> Console. Backed by the redacted in-memory tracing ring
//! buffer in `crate::logging` plus a native command line (`help`, `diag`, `mem`, `plugins`,
//! `themes`, `proxy`, `motion`, `reload`, `clear`, `version`).

use super::settings::client_theme::solid;
use super::{MONO, Root, color, editor_style, icon};
use crate::editor::{Editor, EditorEvent};
use crate::logging::{self, ConsoleLevel};
use crate::ui::motion_config;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, ClipboardItem, Context, Entity, FontWeight, InteractiveElement,
    IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, div, px,
};
use std::cell::RefCell;

struct ConsoleState {
    drawer_open: bool,
    tall: bool,
    filter: Option<ConsoleLevel>,
    paused: bool,
    search: Option<Entity<Editor>>,
    input: Option<Entity<Editor>>,
    last_snapshot: Vec<logging::ConsoleEntry>,
    output_lines: Vec<(ConsoleLevel, String)>,
}

impl Default for ConsoleState {
    fn default() -> Self {
        Self {
            drawer_open: false,
            tall: false,
            filter: None,
            paused: false,
            search: None,
            input: None,
            last_snapshot: Vec::new(),
            output_lines: Vec::new(),
        }
    }
}

thread_local! {
    static STATE: RefCell<ConsoleState> = RefCell::new(ConsoleState::default());
}

pub(in crate::ui) fn is_open() -> bool {
    STATE.with(|s| s.borrow().drawer_open)
}

pub(in crate::ui) fn toggle() -> bool {
    STATE.with(|s| {
        let mut st = s.borrow_mut();
        st.drawer_open = !st.drawer_open;
        st.drawer_open
    })
}

pub(in crate::ui) fn close() -> bool {
    STATE.with(|s| {
        let mut st = s.borrow_mut();
        let was = st.drawer_open;
        st.drawer_open = false;
        was
    })
}

fn ensure_search(cx: &mut Context<Root>) -> Entity<Editor> {
    STATE.with(|s| {
        let mut st = s.borrow_mut();
        if let Some(ed) = &st.search {
            return ed.clone();
        }
        let ed = cx.new(|cx| {
            let mut e = Editor::search(editor_style(), cx);
            e.set_keeps_text(true);
            e.set_spellcheck(false);
            e.set_placeholder("Filter logs...".to_owned());
            e
        });
        cx.subscribe(&ed, |_, _, event: &EditorEvent, cx| {
            if matches!(event, EditorEvent::Edited) {
                cx.notify();
            }
        })
        .detach();
        st.search = Some(ed.clone());
        ed
    })
}

fn ensure_input(cx: &mut Context<Root>) -> Entity<Editor> {
    STATE.with(|s| {
        let mut st = s.borrow_mut();
        if let Some(ed) = &st.input {
            return ed.clone();
        }
        let ed = cx.new(|cx| {
            let mut e = Editor::new(editor_style(), cx);
            e.set_single_line(true);
            e.set_enter_inserts_newline(false);
            e.set_spellcheck(false);
            e.set_placeholder("Type a command (try: help, diag, mem, proxy, motion)".to_owned());
            e
        });
        cx.subscribe(&ed, |this, entity, event: &EditorEvent, cx| {
            if matches!(event, EditorEvent::Submit(_)) {
                let cmd = entity.read(cx).text().to_owned();
                entity.update(cx, |e, cx| {
                    e.set_text("");
                    cx.notify();
                });
                if !cmd.trim().is_empty() {
                    this.run_console_command(&cmd, cx);
                }
            }
        })
        .detach();
        st.input = Some(ed.clone());
        ed
    })
}

fn format_clock(time_ms: u64) -> String {
    let secs = (time_ms / 1000) % 86_400;
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    let ms = time_ms % 1000;
    format!("{h:02}:{m:02}:{s:02}.{ms:03}")
}

fn level_color(level: ConsoleLevel) -> gpui::Rgba {
    match level {
        ConsoleLevel::Error => gpui::rgba(0xf28b_8eff),
        ConsoleLevel::Warn => gpui::rgba(0xf6c9_6bff),
        ConsoleLevel::Info => color("--text-default"),
        ConsoleLevel::Debug => color("--text-muted"),
    }
}

fn chip(
    id: impl Into<SharedString>,
    label: &'static str,
    active: bool,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id.into())
        .cursor_pointer()
        .h(px(26.))
        .px(px(9.))
        .rounded(px(6.))
        .flex()
        .items_center()
        .text_size(px(11.))
        .font_weight(FontWeight(if active { 600. } else { 500. }))
        .when(active, |d| {
            d.bg(color("--background-mod-strong"))
                .text_color(color("--text-strong"))
        })
        .when(!active, |d| {
            d.text_color(color("--text-muted"))
                .hover(|h| h.bg(color("--background-mod-subtle")))
        })
        .child(label)
}

fn execute_command(raw: &str) -> Vec<(ConsoleLevel, String)> {
    let trimmed = raw.trim();
    let mut parts = trimmed.split_whitespace();
    let cmd = parts.next().unwrap_or("").to_ascii_lowercase();
    let arg = parts.collect::<Vec<_>>().join(" ");
    match cmd.as_str() {
        "help" | "?" => vec![(
            ConsoleLevel::Info,
            "Commands: help, version, mem, diag, plugins [filter], themes, proxy, motion [preset], reload, debug [on|off], clear"
                .to_owned(),
        )],
        "version" => vec![(
            ConsoleLevel::Info,
            format!(
                "DDRT {} ({})",
                env!("CARGO_PKG_VERSION"),
                if cfg!(target_os = "windows") {
                    "windows"
                } else {
                    std::env::consts::OS
                }
            ),
        )],
        "mem" => {
            let rss = crate::mem_report::private_working_set()
                .map(crate::diagnostics::format_bytes)
                .unwrap_or_else(|| "Unavailable".to_owned());
            vec![(ConsoleLevel::Info, format!("Private working set: {rss}"))]
        }
        "diag" => {
            let snap = crate::diagnostics::snapshot(false, crate::diagnostics::SortBy::Impact);
            let mut out = vec![(
                ConsoleLevel::Info,
                format!(
                    "Measured: {} plugins | Hook CPU: {} | Active resources: {} | Health samples: {}",
                    snap.measured_plugins,
                    crate::diagnostics::format_ms(snap.total_cpu_ms),
                    snap.active_resources,
                    snap.health_samples.len()
                ),
            )];
            for row in snap.rows.iter().take(5) {
                if row.calls > 0 || row.resources > 0 {
                    out.push((
                        ConsoleLevel::Info,
                        format!(
                            "  {} | impact {:.0} | {} | {} calls | {} res",
                            row.name,
                            row.impact,
                            crate::diagnostics::format_ms(row.total_ms),
                            row.calls,
                            row.resources
                        ),
                    ));
                }
            }
            out
        }
        "plugins" => {
            let q = arg.to_ascii_lowercase();
            let plugin_state = crate::plugins::snapshot();
            let matches: Vec<&str> = crate::plugins::DEFS
                .iter()
                .filter(|p| plugin_state.enabled(p.id))
                .filter(|p| q.is_empty() || p.id.to_ascii_lowercase().contains(&q))
                .map(|p| p.id)
                .collect();
            vec![(
                ConsoleLevel::Info,
                format!(
                    "{} enabled plugin(s) matching '{}': {}",
                    matches.len(),
                    if q.is_empty() { "*" } else { &q },
                    if matches.is_empty() {
                        "none".to_owned()
                    } else {
                        matches.into_iter().take(20).collect::<Vec<_>>().join(", ")
                    }
                ),
            )]
        }
        "themes" => {
            let cfg = crate::themes::config_snapshot();
            let local = crate::themes::local_themes_snapshot();
            vec![(
                ConsoleLevel::Info,
                format!(
                    "Custom themes: {} | Installed: {} | Enabled files: {} | QuickCSS: {} | Backdrop: {}",
                    if cfg.enabled { "ON" } else { "OFF" },
                    local.len(),
                    cfg.enabled_files.len(),
                    if cfg.quick_css_enabled { "ON" } else { "OFF" },
                    if crate::themes::has_backdrop() {
                        "active"
                    } else {
                        "none"
                    }
                ),
            )]
        }
        "proxy" => {
            let http = std::env::var("HTTP_PROXY").unwrap_or_else(|_| "(unset)".to_owned());
            let https = std::env::var("HTTPS_PROXY").unwrap_or_else(|_| "(unset)".to_owned());
            let all = std::env::var("ALL_PROXY").unwrap_or_else(|_| "(unset)".to_owned());
            vec![(
                ConsoleLevel::Info,
                format!("HTTP_PROXY={http} | HTTPS_PROXY={https} | ALL_PROXY={all}"),
            )]
        }
        "motion" => {
            if arg.is_empty() {
                let cfg = motion_config::get();
                vec![(
                    ConsoleLevel::Info,
                    format!(
                        "Motion: {} | Preset: {} | Speed: {:.2}x | Stiffness: {:.0} | Damping: {:.0} | Settings: {}",
                        if cfg.enabled { "ON" } else { "OFF" },
                        cfg.preset.label(),
                        cfg.speed_multiplier,
                        cfg.spring_stiffness,
                        cfg.spring_damping,
                        motion_config::MotionConfig::TOTAL_SETTINGS
                    ),
                )]
            } else {
                let picked = match arg.to_ascii_lowercase().as_str() {
                    "discord" => Some(motion_config::MotionPreset::Discord),
                    "snappy" => Some(motion_config::MotionPreset::Snappy),
                    "smooth" => Some(motion_config::MotionPreset::Smooth),
                    "crisp" => Some(motion_config::MotionPreset::Crisp),
                    "elastic" => Some(motion_config::MotionPreset::Elastic),
                    "instant" | "off" => Some(motion_config::MotionPreset::Instant),
                    _ => None,
                };
                if let Some(preset) = picked {
                    let cfg = motion_config::apply_preset(preset);
                    vec![(
                        ConsoleLevel::Info,
                        format!("Applied motion preset: {}", cfg.preset.label()),
                    )]
                } else {
                    vec![(
                        ConsoleLevel::Warn,
                        "Unknown preset. Use: discord | snappy | smooth | crisp | elastic | instant"
                            .to_owned(),
                    )]
                }
            }
        }
        "reload" => {
            crate::themes::reload_all_local();
            vec![(
                ConsoleLevel::Info,
                "Reloaded local theme stylesheets and cleared failed URLs.".to_owned(),
            )]
        }
        "debug" => {
            let next = match arg.to_ascii_lowercase().as_str() {
                "on" | "true" | "1" => true,
                "off" | "false" | "0" => false,
                _ => !logging::console_debug_enabled(),
            };
            logging::console_set_debug(next);
            vec![(
                ConsoleLevel::Info,
                format!("Debug capture {}", if next { "enabled" } else { "disabled" }),
            )]
        }
        "clear" => {
            logging::console_clear();
            STATE.with(|s| {
                let mut st = s.borrow_mut();
                st.last_snapshot.clear();
                st.output_lines.clear();
            });
            Vec::new()
        }
        _ => vec![(
            ConsoleLevel::Warn,
            format!("Unknown command '{cmd}'. Type 'help' for available commands."),
        )],
    }
}

impl Root {
    fn run_console_command(&mut self, cmd: &str, cx: &mut Context<Self>) {
        logging::push_console_entry(ConsoleLevel::Info, "console", format!("> {cmd}"));
        let results = execute_command(cmd);
        for (level, line) in results {
            logging::push_console_entry(level, "console", line);
        }
        cx.notify();
    }

    pub(in crate::ui) fn dev_console_drawer(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !is_open() {
            return None;
        }
        let tall = STATE.with(|s| s.borrow().tall);
        let height = if tall { 480. } else { 290. };
        Some(
            div()
                .id("ddrt-dev-console-drawer")
                .occlude()
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .h(px(height))
                .bg(solid("--background-base-lowest"))
                .border_t_1()
                .border_color(color("--border-strong"))
                .flex()
                .flex_col()
                .child(self.dev_console_body(true, cx))
                .into_any_element(),
        )
    }

    pub(in crate::ui) fn dev_console_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .h(px(560.))
            .min_w(px(0.))
            .w_full()
            .rounded(px(8.))
            .border_1()
            .border_color(color("--border-subtle"))
            .bg(solid("--background-base-lowest"))
            .overflow_hidden()
            .child(self.dev_console_body(false, cx))
            .into_any_element()
    }

    fn dev_console_body(&mut self, is_drawer: bool, cx: &mut Context<Self>) -> AnyElement {
        let search_ed = ensure_search(cx);
        let input_ed = ensure_input(cx);
        let query = search_ed.read(cx).text().to_owned();
        let (filter, paused, tall) = STATE.with(|s| {
            let st = s.borrow();
            (st.filter, st.paused, st.tall)
        });
        let entries = if paused {
            STATE.with(|s| s.borrow().last_snapshot.clone())
        } else {
            let snap = logging::console_entries(filter, &query);
            STATE.with(|s| s.borrow_mut().last_snapshot = snap.clone());
            snap
        };
        let debug_on = logging::console_debug_enabled();
        let copy_text = entries
            .iter()
            .map(|e| {
                format!(
                    "{} [{}] {}: {}",
                    format_clock(e.time_ms),
                    e.level.label(),
                    e.target,
                    e.message
                )
            })
            .collect::<Vec<_>>()
            .join("\n");

        let toolbar = div()
            .px(px(10.))
            .py(px(7.))
            .border_b_1()
            .border_color(color("--border-subtle"))
            .flex()
            .items_center()
            .justify_between()
            .flex_wrap()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(
                        div()
                            .mr(px(6.))
                            .text_size(px(12.))
                            .font_weight(FontWeight(700.))
                            .text_color(color("--text-strong"))
                            .child("Console"),
                    )
                    .child(chip("con-lvl-all", "All", filter.is_none()).on_click(cx.listener(
                        |_, _, _, cx| {
                            STATE.with(|s| s.borrow_mut().filter = None);
                            cx.notify();
                        },
                    )))
                    .child(
                        chip(
                            "con-lvl-debug",
                            "Debug",
                            filter == Some(ConsoleLevel::Debug),
                        )
                        .on_click(cx.listener(|_, _, _, cx| {
                            STATE.with(|s| s.borrow_mut().filter = Some(ConsoleLevel::Debug));
                            cx.notify();
                        })),
                    )
                    .child(
                        chip("con-lvl-info", "Info", filter == Some(ConsoleLevel::Info)).on_click(
                            cx.listener(|_, _, _, cx| {
                                STATE.with(|s| s.borrow_mut().filter = Some(ConsoleLevel::Info));
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        chip("con-lvl-warn", "Warn", filter == Some(ConsoleLevel::Warn)).on_click(
                            cx.listener(|_, _, _, cx| {
                                STATE.with(|s| s.borrow_mut().filter = Some(ConsoleLevel::Warn));
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        chip(
                            "con-lvl-err",
                            "Error",
                            filter == Some(ConsoleLevel::Error),
                        )
                        .on_click(cx.listener(|_, _, _, cx| {
                            STATE.with(|s| s.borrow_mut().filter = Some(ConsoleLevel::Error));
                            cx.notify();
                        })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .w(px(160.))
                            .h(px(26.))
                            .px(px(8.))
                            .rounded(px(6.))
                            .bg(solid("--input-background-default"))
                            .border_1()
                            .border_color(color("--input-border-default"))
                            .flex()
                            .items_center()
                            .child(search_ed),
                    )
                    .child(
                        chip("con-debug-cap", "Capture debug", debug_on).on_click(cx.listener(
                            move |_, _, _, cx| {
                                logging::console_set_debug(!debug_on);
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        chip("con-pause", if paused { "Resume" } else { "Pause" }, paused)
                            .on_click(cx.listener(|_, _, _, cx| {
                                STATE.with(|s| {
                                    let mut st = s.borrow_mut();
                                    st.paused = !st.paused;
                                });
                                cx.notify();
                            })),
                    )
                    .child(chip("con-copy", "Copy", false).on_click(cx.listener(
                        move |this, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(copy_text.clone()));
                            this.show_success_toast("Copied console output".to_owned(), cx);
                            cx.notify();
                        },
                    )))
                    .child(chip("con-clear", "Clear", false).on_click(cx.listener(
                        |_, _, _, cx| {
                            logging::console_clear();
                            STATE.with(|s| s.borrow_mut().last_snapshot.clear());
                            cx.notify();
                        },
                    )))
                    .when(is_drawer, |d| {
                        d.child(
                            chip("con-height", if tall { "Compact" } else { "Expand" }, tall)
                                .on_click(cx.listener(|_, _, _, cx| {
                                    STATE.with(|s| {
                                        let mut st = s.borrow_mut();
                                        st.tall = !st.tall;
                                    });
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .id("con-close")
                                .cursor_pointer()
                                .size(px(26.))
                                .rounded(px(6.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .hover(|h| h.bg(color("--background-mod-subtle")))
                                .child(icon("close", 15., "--text-muted"))
                                .on_click(cx.listener(|_, _, _, cx| {
                                    close();
                                    cx.notify();
                                })),
                        )
                    }),
            );

        let mut list = div()
            .id("con-scroll-body")
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll()
            .p(px(8.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .font_family(MONO)
            .text_size(px(11.5));

        if entries.is_empty() {
            list = list.child(
                div()
                    .p(px(10.))
                    .text_color(color("--text-muted"))
                    .child("No log entries match the current filter. Type 'help' below for native commands."),
            );
        } else {
            let start = entries.len().saturating_sub(250);
            for entry in &entries[start..] {
                list = list.child(
                    div()
                        .flex()
                        .items_start()
                        .gap(px(8.))
                        .px(px(6.))
                        .py(px(2.))
                        .rounded(px(3.))
                        .hover(|h| h.bg(color("--background-mod-subtle")))
                        .child(
                            div()
                                .flex_none()
                                .w(px(82.))
                                .text_color(color("--text-muted"))
                                .child(format_clock(entry.time_ms)),
                        )
                        .child(
                            div()
                                .flex_none()
                                .w(px(40.))
                                .font_weight(FontWeight(600.))
                                .text_color(level_color(entry.level))
                                .child(entry.level.label()),
                        )
                        .child(
                            div()
                                .flex_none()
                                .w(px(130.))
                                .text_color(color("--text-muted"))
                                .truncate()
                                .child(entry.target.clone()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .text_color(level_color(entry.level))
                                .child(entry.message.clone()),
                        ),
                );
            }
        }

        let prompt_bar = div()
            .px(px(10.))
            .py(px(7.))
            .border_t_1()
            .border_color(color("--border-subtle"))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .font_family(MONO)
                    .font_weight(FontWeight(700.))
                    .text_size(px(13.))
                    .text_color(color("--background-brand"))
                    .child(">"),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .font_family(MONO)
                    .text_size(px(12.))
                    .child(input_ed),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(color("--text-muted"))
                    .child(format!("{} buffered", logging::console_count())),
            );

        div()
            .size_full()
            .flex()
            .flex_col()
            .min_h(px(0.))
            .child(toolbar)
            .child(list)
            .child(prompt_bar)
            .into_any_element()
    }
}
