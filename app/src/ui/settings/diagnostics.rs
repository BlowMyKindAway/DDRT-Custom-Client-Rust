//! Settings -> Client Diagnostics page (5 tabs matching DDT Remastered's diagnostics layout,
//! backed by DDRT's native Rust + GPUI telemetry in `crate::diagnostics`).

use super::client_theme::solid;
use super::{color, render};
use crate::diagnostics::{self, DiagnosticsRow, ImpactItem, ImpactLevel, SortBy};
use crate::editor::{Editor, EditorEvent};
use crate::ui::{MONO, Root, editor_style, icon};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, ClipboardItem, Context, Entity, FontWeight, InteractiveElement,
    IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, div, px,
};
use std::cell::RefCell;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum DiagTab {
    #[default]
    Diagnostics,
    Analysis,
    Monitor,
    Health,
    Guide,
}

impl DiagTab {
    const ALL: &'static [Self] = &[
        Self::Diagnostics,
        Self::Analysis,
        Self::Monitor,
        Self::Health,
        Self::Guide,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Diagnostics => "Client Diagnostics",
            Self::Analysis => "Impact analysis",
            Self::Monitor => "Plugin monitor",
            Self::Health => "Client health",
            Self::Guide => "Guide",
        }
    }
}

struct DiagUiState {
    tab: DiagTab,
    sort_by: SortBy,
    show_disabled: bool,
    selected_impact: Option<String>,
    selected_monitor: Option<String>,
    search: Option<Entity<Editor>>,
    last_refresh: Instant,
    refresh_task: Option<gpui::Task<()>>,
}

impl Default for DiagUiState {
    fn default() -> Self {
        Self {
            tab: DiagTab::Diagnostics,
            sort_by: SortBy::Impact,
            show_disabled: false,
            selected_impact: None,
            selected_monitor: None,
            search: None,
            last_refresh: Instant::now(),
            refresh_task: None,
        }
    }
}

thread_local! {
    static DIAG_STATE: RefCell<DiagUiState> = RefCell::new(DiagUiState::default());
}

const GUIDE_COLUMNS: &[(&str, &str)] = &[
    (
        "Impact",
        "Combined score from per-minute CPU time, slow calls, errors, active timers, listeners, tasks, and worst observed spike.",
    ),
    (
        "CPU",
        "Total time measured native Rust plugin hooks spent running since collection started or was reset.",
    ),
    (
        "Calls",
        "How many times a measured plugin hook ran during the current collection window.",
    ),
    (
        "Slow",
        "Calls that met or exceeded the slow-call threshold (default 16 ms).",
    ),
    (
        "Resources",
        "Active timers, listeners, and background tasks registered by the plugin.",
    ),
    (
        "Hot surface",
        "The plugin hook surface consuming the most total time (for example frame, sync, send, or render).",
    ),
    (
        "Max",
        "Slowest single hook execution observed for that plugin.",
    ),
    (
        "Errors",
        "Measured hook invocations that reported an error.",
    ),
];

const GUIDE_MONITOR: &[(&str, &str)] = &[
    (
        "Extra CPU",
        "Plugin hook time divided by total elapsed collection time.",
    ),
    (
        "CPU share",
        "Share of all measured plugin hook time attributed to the selected plugin.",
    ),
    (
        "Frame cadence",
        "Foreground UI render cadence sampled every 5 seconds while DDRT is visible.",
    ),
    (
        "Blocking overlap",
        "Time where a measured plugin hook overlapped the portion of a frame past 50 ms.",
    ),
];

fn diag_search(cx: &mut Context<Root>) -> Entity<Editor> {
    DIAG_STATE.with(|s| {
        let mut st = s.borrow_mut();
        if let Some(ed) = &st.search {
            return ed.clone();
        }
        let ed = cx.new(|cx| {
            let mut e = Editor::search(editor_style(), cx);
            e.set_keeps_text(true);
            e.set_spellcheck(false);
            e.set_tab_stop(true, cx);
            e.set_placeholder("Type a plugin name...".to_owned());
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

fn ensure_refresh_loop(cx: &mut Context<Root>) {
    let should_start = DIAG_STATE.with(|s| {
        let st = s.borrow();
        st.refresh_task.is_none() || st.last_refresh.elapsed() >= Duration::from_secs(3)
    });
    if !should_start {
        return;
    }
    let task = cx.spawn(async move |this, cx| {
        cx.background_executor().timer(Duration::from_secs(1)).await;
        let _ = this.update(cx, |root, cx| {
            let on_page = root
                .settings
                .as_ref()
                .is_some_and(|open| open.page == super::Page::Diagnostics);
            DIAG_STATE.with(|s| {
                let mut st = s.borrow_mut();
                st.refresh_task = None;
                st.last_refresh = Instant::now();
            });
            if on_page {
                cx.notify();
            }
        });
    });
    DIAG_STATE.with(|s| s.borrow_mut().refresh_task = Some(task));
}

fn metric_card(label: &'static str, value: String, detail: String) -> AnyElement {
    div()
        .flex_1()
        .min_w(px(136.))
        .p(px(12.))
        .rounded(px(8.))
        .bg(solid("--background-surface-high"))
        .border_1()
        .border_color(color("--border-subtle"))
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .text_size(px(12.))
                .font_weight(FontWeight(500.))
                .text_color(color("--text-muted"))
                .child(label),
        )
        .child(
            div()
                .text_size(px(20.))
                .font_weight(FontWeight(700.))
                .text_color(color("--text-strong"))
                .child(value),
        )
        .child(
            div()
                .text_size(px(11.))
                .text_color(color("--text-muted"))
                .truncate()
                .child(detail),
        )
        .into_any_element()
}

fn action_btn(
    id: impl Into<SharedString>,
    label: &'static str,
    symbol: Option<&'static str>,
) -> gpui::Stateful<gpui::Div> {
    let id: SharedString = id.into();
    crate::ui::keyboard::inset_ring_when_focused(div().id(id))
        .focusable()
        .tab_index(0)
        .cursor_pointer()
        .h(px(34.))
        .px(px(12.))
        .rounded(px(8.))
        .bg(color("--control-secondary-background-default"))
        .border_1()
        .border_color(color("--border-subtle"))
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(13.))
        .font_weight(FontWeight(500.))
        .text_color(color("--control-secondary-text-default"))
        .hover(|s| s.bg(color("--control-secondary-background-hover")))
        .when_some(symbol, |d, glyph| {
            d.child(icon(glyph, 15., "--control-secondary-text-default"))
        })
        .child(label)
}

fn impact_badge(impact: f64) -> AnyElement {
    let (bg, fg) = if impact >= 2000.0 {
        (0xda37_3c33, 0xf28b_8eff)
    } else if impact >= 500.0 {
        (0xf0b2_3233, 0xf6c9_6bff)
    } else if impact > 0.0 {
        (0x23a5_5a33, 0x57d6_8aff)
    } else {
        (0x8084_8e26, 0x949b_a4ff)
    };
    div()
        .px(px(10.))
        .py(px(2.))
        .rounded(px(999.))
        .bg(gpui::rgba(bg))
        .text_size(px(12.))
        .font_weight(FontWeight(600.))
        .text_color(gpui::rgba(fg))
        .child(format!("{impact:.0}"))
        .into_any_element()
}

fn level_pill(label: &'static str, value: &str, level: ImpactLevel) -> AnyElement {
    let (bg, fg) = match level {
        ImpactLevel::High => (0xda37_3c33, 0xf28b_8eff),
        ImpactLevel::Medium => (0xf0b2_3233, 0xf6c9_6bff),
        ImpactLevel::Low => (0x23a5_5a2b, 0x57d6_8aff),
    };
    div()
        .px(px(8.))
        .py(px(2.))
        .rounded(px(4.))
        .bg(gpui::rgba(bg))
        .flex()
        .items_center()
        .gap(px(5.))
        .text_size(px(11.))
        .font_weight(FontWeight(600.))
        .text_color(gpui::rgba(fg))
        .child(label)
        .child(div().text_color(color("--text-strong")).child(value.to_owned()))
        .into_any_element()
}

fn matches_query(name: &str, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    let lower = name.to_ascii_lowercase();
    query.split_whitespace().all(|part| lower.contains(part))
}

fn search_bar(editor: Entity<Editor>, shown: usize, total: usize) -> AnyElement {
    let count_text = if shown == total {
        format!("{total} plugins")
    } else {
        format!("{shown} of {total} plugins")
    };
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .h(px(38.))
                .px(px(11.))
                .rounded(px(8.))
                .bg(solid("--input-background-default"))
                .border_1()
                .border_color(color("--input-border-default"))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(icon("search", 16., "--text-subtle"))
                .child(div().flex_1().min_w(px(0.)).overflow_hidden().child(editor)),
        )
        .child(
            div()
                .flex()
                .justify_end()
                .text_size(px(11.))
                .text_color(color("--text-muted"))
                .child(count_text),
        )
        .into_any_element()
}

impl Root {
    pub(super) fn diagnostics_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        ensure_refresh_loop(cx);
        let (tab, sort_by, show_disabled, selected_impact, selected_monitor) = DIAG_STATE.with(|s| {
            let st = s.borrow();
            (
                st.tab,
                st.sort_by,
                st.show_disabled,
                st.selected_impact.clone(),
                st.selected_monitor.clone(),
            )
        });
        let search_ed = diag_search(cx);
        let query = search_ed.read(cx).text().trim().to_ascii_lowercase();
        let snap = diagnostics::snapshot(show_disabled, sort_by);

        let tabs = div()
            .flex()
            .items_center()
            .gap(px(18.))
            .border_b_1()
            .border_color(color("--border-subtle"))
            .mb(px(14.))
            .children(DiagTab::ALL.iter().copied().map(|t| {
                let active = t == tab;
                div()
                    .id(SharedString::from(format!("diag-tab-{t:?}")))
                    .cursor_pointer()
                    .pb(px(9.))
                    .border_b_2()
                    .border_color(if active {
                        color("--background-brand")
                    } else {
                        gpui::rgba(0)
                    })
                    .text_size(px(13.))
                    .font_weight(FontWeight(if active { 600. } else { 500. }))
                    .text_color(if active {
                        color("--text-strong")
                    } else {
                        color("--text-muted")
                    })
                    .hover(|s| s.text_color(color("--text-strong")))
                    .child(t.label())
                    .on_click(cx.listener(move |_, _, _, cx| {
                        DIAG_STATE.with(|s| s.borrow_mut().tab = t);
                        cx.notify();
                    }))
            }));

        let body = match tab {
            DiagTab::Diagnostics => self.diag_overview_tab(&snap, search_ed, &query, sort_by, show_disabled, cx),
            DiagTab::Analysis => self.diag_analysis_tab(&snap, search_ed, &query, selected_impact, cx),
            DiagTab::Monitor => self.diag_monitor_tab(&snap, search_ed, &query, selected_monitor, cx),
            DiagTab::Health => self.diag_health_tab(&snap, cx),
            DiagTab::Guide => self.diag_guide_tab(),
        };

        div()
            .flex()
            .flex_col()
            .min_w(px(0.))
            .w_full()
            .child(tabs)
            .child(body)
            .into_any_element()
    }

    fn diag_overview_tab(
        &self,
        snap: &diagnostics::Snapshot,
        search_ed: Entity<Editor>,
        query: &str,
        sort_by: SortBy,
        show_disabled: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let filtered: Vec<&DiagnosticsRow> = snap
            .rows
            .iter()
            .filter(|r| matches_query(&r.name, query))
            .collect();
        let report_text = diagnostics::format_diagnostics_report(snap);

        let header = div()
            .flex()
            .items_start()
            .justify_between()
            .gap(px(12.))
            .flex_wrap()
            .child(
                div()
                    .flex_1()
                    .min_w(px(220.))
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(
                        div()
                            .text_size(px(20.))
                            .font_weight(FontWeight(700.))
                            .text_color(color("--text-strong"))
                            .child("Client diagnostics"),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(color("--text-muted"))
                            .child("CPU is measured as native Rust hook time. Memory uses OS private working set."),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(action_btn("diag-copy", "Copy report", Some("clips_copy")).on_click(
                        cx.listener(move |this, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(report_text.clone()));
                            this.show_success_toast("Copied diagnostics report".to_owned(), cx);
                            cx.notify();
                        }),
                    ))
                    .child(action_btn("diag-reset", "Reset", Some("mod_refresh")).on_click(
                        cx.listener(|this, _, _, cx| {
                            diagnostics::reset_stats();
                            this.show_success_toast("Diagnostics reset".to_owned(), cx);
                            cx.notify();
                        }),
                    )),
            );

        let metrics = div()
            .flex()
            .flex_wrap()
            .gap(px(10.))
            .child(metric_card(
                "Process RAM",
                snap.current_rss_bytes
                    .map(diagnostics::format_bytes)
                    .unwrap_or_else(|| "Unavailable".to_owned()),
                "Private working set".to_owned(),
            ))
            .child(metric_card(
                "Measured plugins",
                snap.measured_plugins.to_string(),
                format!("{} of {} shown", filtered.len(), snap.rows.len()),
            ))
            .child(metric_card(
                "Hook time",
                diagnostics::format_ms(snap.total_cpu_ms),
                format!("Collected for {}", diagnostics::format_ms(snap.elapsed_ms)),
            ))
            .child(metric_card(
                "Active resources",
                snap.active_resources.to_string(),
                "Timers, listeners, and tasks".to_owned(),
            ));

        let controls = div()
            .flex()
            .items_center()
            .justify_between()
            .flex_wrap()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap(px(4.))
                    .children(SortBy::ALL.iter().copied().map(|s| {
                        let active = s == sort_by;
                        div()
                            .id(SharedString::from(format!("diag-sort-{s:?}")))
                            .cursor_pointer()
                            .h(px(28.))
                            .px(px(10.))
                            .rounded(px(6.))
                            .flex()
                            .items_center()
                            .text_size(px(12.))
                            .font_weight(FontWeight(500.))
                            .when(active, |d| {
                                d.bg(color("--background-mod-strong"))
                                    .text_color(color("--text-strong"))
                            })
                            .when(!active, |d| {
                                d.text_color(color("--text-muted"))
                                    .hover(|h| h.bg(color("--background-mod-subtle")))
                            })
                            .child(s.label())
                            .on_click(cx.listener(move |_, _, _, cx| {
                                DIAG_STATE.with(|st| st.borrow_mut().sort_by = s);
                                cx.notify();
                            }))
                    })),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(color("--text-muted"))
                            .child("Show disabled"),
                    )
                    .child(render::plugin_switch(
                        "diag-show-disabled".into(),
                        show_disabled,
                        |_, on| {
                            DIAG_STATE.with(|st| st.borrow_mut().show_disabled = on);
                        },
                        cx,
                    )),
            );

        let table_head = div()
            .px(px(10.))
            .py(px(8.))
            .border_b_1()
            .border_color(color("--border-subtle"))
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(11.))
            .font_weight(FontWeight(600.))
            .text_color(color("--text-muted"))
            .child(div().flex_1().min_w(px(140.)).child("Plugin"))
            .child(div().w(px(66.)).child("Impact"))
            .child(div().w(px(66.)).child("CPU"))
            .child(div().w(px(54.)).child("Calls"))
            .child(div().w(px(48.)).child("Slow"))
            .child(div().w(px(72.)).child("Resources"))
            .child(div().w(px(96.)).child("Hot surface"))
            .child(div().w(px(58.)).child("Max"));

        let mut table = div()
            .rounded(px(8.))
            .border_1()
            .border_color(color("--border-subtle"))
            .bg(solid("--background-base-lower"))
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(table_head);

        for row in filtered.iter().take(80) {
            let status = if !row.enabled {
                "Disabled"
            } else if row.calls > 0 || row.resources > 0 {
                "Measured"
            } else {
                "Idle"
            };
            let sub = if row.errors > 0 {
                format!("{status} · {} errors", row.errors)
            } else {
                status.to_owned()
            };
            table = table.child(
                div()
                    .px(px(10.))
                    .py(px(8.))
                    .border_b_1()
                    .border_color(color("--border-faint"))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .hover(|s| s.bg(color("--background-mod-subtle")))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(140.))
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight(600.))
                                    .text_color(color("--text-strong"))
                                    .truncate()
                                    .child(row.name.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(color("--text-muted"))
                                    .child(sub),
                            ),
                    )
                    .child(div().w(px(66.)).child(impact_badge(row.impact)))
                    .child(
                        div()
                            .w(px(66.))
                            .text_size(px(12.))
                            .font_family(MONO)
                            .text_color(color("--text-default"))
                            .child(diagnostics::format_ms(row.total_ms)),
                    )
                    .child(
                        div()
                            .w(px(54.))
                            .text_size(px(12.))
                            .font_family(MONO)
                            .text_color(color("--text-default"))
                            .child(row.calls.to_string()),
                    )
                    .child(
                        div()
                            .w(px(48.))
                            .text_size(px(12.))
                            .font_family(MONO)
                            .text_color(color("--text-default"))
                            .child(row.slow_calls.to_string()),
                    )
                    .child(
                        div()
                            .w(px(72.))
                            .text_size(px(12.))
                            .font_family(MONO)
                            .text_color(color("--text-default"))
                            .child(row.resources.to_string()),
                    )
                    .child(
                        div()
                            .w(px(96.))
                            .text_size(px(12.))
                            .text_color(color("--text-muted"))
                            .truncate()
                            .child(row.hot_surface.clone()),
                    )
                    .child(
                        div()
                            .w(px(58.))
                            .text_size(px(12.))
                            .font_family(MONO)
                            .text_color(color("--text-default"))
                            .child(diagnostics::format_ms(row.max_ms)),
                    ),
            );
        }

        if filtered.is_empty() {
            table = table.child(
                div()
                    .p(px(20.))
                    .text_size(px(13.))
                    .text_color(color("--text-muted"))
                    .child("No plugin matches that search."),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(header)
            .child(metrics)
            .child(search_bar(search_ed, filtered.len(), snap.rows.len()))
            .child(controls)
            .child(table)
            .into_any_element()
    }

    fn diag_analysis_tab(
        &self,
        snap: &diagnostics::Snapshot,
        search_ed: Entity<Editor>,
        query: &str,
        selected: Option<String>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let items: Vec<ImpactItem> = diagnostics::build_impact_items(snap);
        let filtered: Vec<&ImpactItem> = items
            .iter()
            .filter(|i| matches_query(&i.row.name, query))
            .collect();
        let review_count = items.iter().filter(|i| i.should_disable).count();
        let high_count = items
            .iter()
            .filter(|i| i.reasons.iter().any(|r| r.level == ImpactLevel::High))
            .count();
        let report_text = diagnostics::format_impact_report(snap, &items);

        let header = div()
            .flex()
            .items_start()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(
                        div()
                            .text_size(px(20.))
                            .font_weight(FontWeight(700.))
                            .text_color(color("--text-strong"))
                            .child("Impact analysis"),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(color("--text-muted"))
                            .child("Interprets measured signals and flags plugins that may cause lag."),
                    ),
            )
            .child(action_btn("diag-impact-copy", "Copy report", Some("clips_copy")).on_click(
                cx.listener(move |this, _, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(report_text.clone()));
                    this.show_success_toast("Copied impact analysis report".to_owned(), cx);
                    cx.notify();
                }),
            ));

        let metrics = div()
            .flex()
            .flex_wrap()
            .gap(px(10.))
            .child(metric_card(
                "Needs review",
                review_count.to_string(),
                "Strong disable recommendation".to_owned(),
            ))
            .child(metric_card(
                "High signals",
                high_count.to_string(),
                "Plugins with high-risk signals".to_owned(),
            ))
            .child(metric_card(
                "Measured candidates",
                items.len().to_string(),
                "Enabled plugins with samples".to_owned(),
            ))
            .child(metric_card(
                "Highest impact",
                items
                    .first()
                    .map(|i| format!("{:.0}", i.row.impact))
                    .unwrap_or_else(|| "0".to_owned()),
                items
                    .first()
                    .map(|i| i.row.name.clone())
                    .unwrap_or_else(|| "No samples yet".to_owned()),
            ));

        let mut list = div().flex().flex_col().gap(px(10.));
        if filtered.is_empty() {
            list = list.child(
                div()
                    .p(px(20.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(color("--border-subtle"))
                    .bg(solid("--background-surface-high"))
                    .text_size(px(13.))
                    .text_color(color("--text-muted"))
                    .child("No suspicious plugins yet. Use DDRT normally and check back here."),
            );
        } else {
            for item in filtered.iter().take(40) {
                let is_open = selected.as_deref() == Some(item.row.name.as_str());
                let name_toggle = item.row.name.clone();
                let name_disable = item.row.name.clone();
                let mut card = div()
                    .p(px(14.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(if is_open {
                        color("--background-brand")
                    } else {
                        color("--border-subtle")
                    })
                    .bg(solid("--background-surface-high"))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(12.))
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .text_size(px(14.))
                                            .font_weight(FontWeight(600.))
                                            .text_color(color("--text-strong"))
                                            .child(item.row.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .text_color(color("--text-muted"))
                                            .child(item.summary),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(impact_badge(item.row.impact))
                                    .child(
                                        action_btn(
                                            format!("diag-impact-detail-{}", item.row.name),
                                            if is_open { "Hide" } else { "Details" },
                                            None,
                                        )
                                        .on_click(cx.listener(move |_, _, _, cx| {
                                            DIAG_STATE.with(|s| {
                                                let mut st = s.borrow_mut();
                                                st.selected_impact = if is_open {
                                                    None
                                                } else {
                                                    Some(name_toggle.clone())
                                                };
                                            });
                                            cx.notify();
                                        })),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_wrap()
                            .gap(px(6.))
                            .children(
                                item.reasons
                                    .iter()
                                    .take(4)
                                    .map(|r| level_pill(r.label, &r.value, r.level)),
                            ),
                    );

                if is_open {
                    card = card
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(color("--text-default"))
                                .child(item.recommendation),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(4.))
                                .pt(px(6.))
                                .border_t_1()
                                .border_color(color("--border-faint"))
                                .children(item.row.surfaces.iter().take(6).map(|(surf, stat)| {
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .text_size(px(12.))
                                        .text_color(color("--text-muted"))
                                        .child(surf.clone())
                                        .child(format!(
                                            "{} · {} calls · {} max",
                                            diagnostics::format_ms(stat.total_us as f64 / 1000.0),
                                            stat.calls,
                                            diagnostics::format_ms(stat.max_us as f64 / 1000.0)
                                        ))
                                })),
                        )
                        .child(
                            div().flex().justify_end().pt(px(4.)).child(
                                action_btn(
                                    format!("diag-impact-disable-{}", item.row.name),
                                    "Disable plugin",
                                    None,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    crate::plugins::update(|state| {
                                        state.set_enabled(&name_disable, false);
                                    });
                                    this.show_success_toast(
                                        format!("Disabled {name_disable}"),
                                        cx,
                                    );
                                    cx.notify();
                                })),
                            ),
                        );
                }
                list = list.child(card);
            }
        }

        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(header)
            .child(metrics)
            .child(search_bar(search_ed, filtered.len(), items.len()))
            .child(list)
            .into_any_element()
    }

    fn diag_monitor_tab(
        &self,
        snap: &diagnostics::Snapshot,
        search_ed: Entity<Editor>,
        query: &str,
        selected_name: Option<String>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let matching: Vec<&DiagnosticsRow> = snap
            .rows
            .iter()
            .filter(|r| matches_query(&r.name, query))
            .collect();
        let selected = selected_name
            .as_deref()
            .and_then(|name| matching.iter().copied().find(|r| r.name == name))
            .or_else(|| matching.first().copied());

        let report_text = selected
            .map(|r| diagnostics::format_monitor_report(snap, r))
            .unwrap_or_default();

        let header = div()
            .flex()
            .items_start()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(
                        div()
                            .text_size(px(20.))
                            .font_weight(FontWeight(700.))
                            .text_color(color("--text-strong"))
                            .child("Plugin monitor"),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(color("--text-muted"))
                            .child("Compare one plugin's measured CPU share, spikes, and active resources."),
                    ),
            )
            .when(selected.is_some(), |d| {
                d.child(action_btn("diag-mon-copy", "Copy report", Some("clips_copy")).on_click(
                    cx.listener(move |this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(report_text.clone()));
                        this.show_success_toast("Copied plugin monitor report".to_owned(), cx);
                        cx.notify();
                    }),
                ))
            });

        let mut picker = div().w(px(230.)).flex_none().flex().flex_col().gap(px(6.));
        for row in matching.iter().take(16) {
            let active = selected.is_some_and(|s| s.name == row.name);
            let name_pick = row.name.clone();
            picker = picker.child(
                div()
                    .id(SharedString::from(format!("diag-mon-{}", row.name)))
                    .cursor_pointer()
                    .p(px(10.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(if active {
                        color("--background-brand")
                    } else {
                        color("--border-subtle")
                    })
                    .bg(if active {
                        solid("--background-mod-strong")
                    } else {
                        solid("--background-surface-high")
                    })
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .text_size(px(12.))
                            .font_weight(FontWeight(600.))
                            .text_color(color("--text-strong"))
                            .truncate()
                            .child(row.name.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_family(MONO)
                            .text_color(color("--text-muted"))
                            .child(diagnostics::format_percent(row.total_ms, snap.total_cpu_ms)),
                    )
                    .on_click(cx.listener(move |_, _, _, cx| {
                        DIAG_STATE.with(|s| s.borrow_mut().selected_monitor = Some(name_pick.clone()));
                        cx.notify();
                    })),
            );
        }

        let detail = if let Some(row) = selected {
            let reasons =
                diagnostics::impact_reasons(row, snap.elapsed_ms, snap.slow_threshold_ms);
            div()
                .flex_1()
                .min_w(px(260.))
                .p(px(14.))
                .rounded(px(8.))
                .border_1()
                .border_color(color("--border-subtle"))
                .bg(solid("--background-surface-high"))
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(16.))
                                .font_weight(FontWeight(700.))
                                .text_color(color("--text-strong"))
                                .child(row.name.clone()),
                        )
                        .child(impact_badge(row.impact)),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(8.))
                        .child(metric_card(
                            "Extra CPU",
                            diagnostics::format_percent(row.total_ms, snap.elapsed_ms),
                            format!("{} since reset", diagnostics::format_ms(row.total_ms)),
                        ))
                        .child(metric_card(
                            "CPU share",
                            diagnostics::format_percent(row.total_ms, snap.total_cpu_ms),
                            "Of measured hook time".to_owned(),
                        ))
                        .child(metric_card(
                            "Max call",
                            diagnostics::format_ms(row.max_ms),
                            format!("{} slow calls", row.slow_calls),
                        ))
                        .child(metric_card(
                            "Resources",
                            row.resources.to_string(),
                            format!("{} timers, {} listeners", row.timers, row.listeners),
                        )),
                )
                .when(!reasons.is_empty(), |d| {
                    d.child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(6.))
                            .children(
                                reasons
                                    .iter()
                                    .map(|r| level_pill(r.label, &r.value, r.level)),
                            ),
                    )
                })
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .pt(px(6.))
                        .border_t_1()
                        .border_color(color("--border-faint"))
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(FontWeight(600.))
                                .text_color(color("--text-strong"))
                                .child("Most expensive surfaces"),
                        )
                        .when(row.surfaces.is_empty(), |d| {
                            d.child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(color("--text-muted"))
                                    .child("No measured surface yet."),
                            )
                        })
                        .children(row.surfaces.iter().take(6).map(|(surf, stat)| {
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .text_size(px(12.))
                                .text_color(color("--text-muted"))
                                .child(surf.clone())
                                .child(format!(
                                    "{} · {} calls · {} max",
                                    diagnostics::format_ms(stat.total_us as f64 / 1000.0),
                                    stat.calls,
                                    diagnostics::format_ms(stat.max_us as f64 / 1000.0)
                                ))
                        })),
                )
                .into_any_element()
        } else {
            div()
                .flex_1()
                .p(px(20.))
                .rounded(px(8.))
                .border_1()
                .border_color(color("--border-subtle"))
                .bg(solid("--background-surface-high"))
                .text_size(px(13.))
                .text_color(color("--text-muted"))
                .child("No plugin selected.")
                .into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(header)
            .child(search_bar(search_ed, matching.len(), snap.rows.len()))
            .child(div().flex().gap(px(12.)).flex_wrap().child(picker).child(detail))
            .into_any_element()
    }

    fn diag_health_tab(&self, snap: &diagnostics::Snapshot, cx: &mut Context<Self>) -> AnyElement {
        let latest = snap.health_samples.last();
        let trend = snap.memory_trend.as_ref();
        let status = match (snap.current_rss_bytes, trend) {
            (None, _) => "Memory data unavailable",
            (_, None) => "Collecting baseline",
            (_, Some(t)) if t.suspected => "Possible memory leak",
            (_, Some(t)) if t.elevated => "Elevated memory growth",
            _ => "No persistent growth signal",
        };
        let report_text = diagnostics::format_health_report(snap);

        let header = div()
            .flex()
            .items_start()
            .justify_between()
            .gap(px(12.))
            .flex_wrap()
            .child(
                div()
                    .flex_1()
                    .min_w(px(220.))
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(
                        div()
                            .text_size(px(20.))
                            .font_weight(FontWeight(700.))
                            .text_color(color("--text-strong"))
                            .child("Client health"),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(color("--text-muted"))
                            .child("Process memory trends and foreground UI responsiveness. Samples update every 5 seconds (10 minute history)."),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(action_btn("diag-health-copy", "Copy health report", Some("clips_copy")).on_click(
                        cx.listener(move |this, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(report_text.clone()));
                            this.show_success_toast("Copied client health report".to_owned(), cx);
                            cx.notify();
                        }),
                    ))
                    .child(action_btn("diag-health-reset", "Reset health", Some("mod_refresh")).on_click(
                        cx.listener(|this, _, _, cx| {
                            diagnostics::reset_health();
                            this.show_success_toast("Health history reset".to_owned(), cx);
                            cx.notify();
                        }),
                    )),
            );

        let mem_cards = div()
            .flex()
            .flex_wrap()
            .gap(px(10.))
            .child(metric_card(
                "Process RAM",
                snap.current_rss_bytes
                    .map(diagnostics::format_bytes)
                    .unwrap_or_else(|| "Unavailable".to_owned()),
                "Private working set".to_owned(),
            ))
            .child(metric_card(
                "Baseline growth",
                trend
                    .map(|t| diagnostics::format_signed_bytes(t.growth_bytes))
                    .unwrap_or_else(|| "Collecting".to_owned()),
                "5-minute minimum delta".to_owned(),
            ))
            .child(metric_card(
                "Growth rate",
                trend
                    .map(|t| format!("{}/min", diagnostics::format_signed_bytes(t.per_minute_bytes.round() as i64)))
                    .unwrap_or_else(|| "Collecting".to_owned()),
                status.to_owned(),
            ));

        let smooth_cards = div()
            .flex()
            .flex_wrap()
            .gap(px(10.))
            .child(metric_card(
                "Frame cadence",
                latest
                    .and_then(|s| s.fps)
                    .map(|f| format!("{f:.1} FPS"))
                    .unwrap_or_else(|| "Collecting".to_owned()),
                "Foreground UI render cadence".to_owned(),
            ))
            .child(metric_card(
                "Frame time P95",
                latest
                    .and_then(|s| s.p95_ms)
                    .map(diagnostics::format_ms)
                    .unwrap_or_else(|| "Collecting".to_owned()),
                "95th percentile frame interval".to_owned(),
            ))
            .child(metric_card(
                "Worst frame",
                latest
                    .map(|s| diagnostics::format_ms(s.worst_ms))
                    .unwrap_or_else(|| "Collecting".to_owned()),
                "Longest interval in latest sample".to_owned(),
            ))
            .child(metric_card(
                "Stutters",
                latest.map(|s| s.stalls.to_string()).unwrap_or_else(|| "0".to_owned()),
                "Frames above 50 ms".to_owned(),
            ))
            .child(metric_card(
                "Blocking time",
                latest
                    .map(|s| diagnostics::format_ms(s.blocking_ms))
                    .unwrap_or_else(|| "0ms".to_owned()),
                "Sum over 50 ms threshold".to_owned(),
            ));

        let causes_card = div()
            .p(px(14.))
            .rounded(px(8.))
            .border_1()
            .border_color(color("--border-subtle"))
            .bg(solid("--background-surface-high"))
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight(600.))
                    .text_color(color("--text-strong"))
                    .child("What caused the blocking?"),
            )
            .child(match latest {
                None => div()
                    .text_size(px(12.))
                    .text_color(color("--text-muted"))
                    .child("Collecting the first 5-second sample.")
                    .into_any_element(),
                Some(sample) if sample.causes.plugins.is_empty() => div()
                    .text_size(px(12.))
                    .text_color(color("--text-muted"))
                    .child(if sample.blocking_ms > 0.0 {
                        format!(
                            "{} unattributed out of {} blocking (outside measured hooks).",
                            diagnostics::format_ms(sample.causes.unattributed_ms),
                            diagnostics::format_ms(sample.blocking_ms)
                        )
                    } else {
                        "No blocking observed in the latest sample.".to_owned()
                    })
                    .into_any_element(),
                Some(sample) => div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(color("--text-muted"))
                            .child(format!(
                                "{} unattributed out of {} blocking.",
                                diagnostics::format_ms(sample.causes.unattributed_ms),
                                diagnostics::format_ms(sample.blocking_ms)
                            )),
                    )
                    .children(sample.causes.plugins.iter().take(8).map(|c| {
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_size(px(12.))
                            .text_color(color("--text-default"))
                            .child(format!("{} ({})", c.plugin, c.main_surface))
                            .child(format!(
                                "{} · {} tasks · {} max",
                                diagnostics::format_ms(c.blocking_ms),
                                c.tasks,
                                diagnostics::format_ms(c.longest_ms)
                            ))
                    }))
                    .into_any_element(),
            });

        let now = Instant::now();
        let mut history = div()
            .rounded(px(8.))
            .border_1()
            .border_color(color("--border-subtle"))
            .bg(solid("--background-base-lower"))
            .flex()
            .flex_col()
            .child(
                div()
                    .px(px(10.))
                    .py(px(8.))
                    .border_b_1()
                    .border_color(color("--border-subtle"))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(11.))
                    .font_weight(FontWeight(600.))
                    .text_color(color("--text-muted"))
                    .child(div().w(px(64.)).child("Age"))
                    .child(div().flex_1().child("RAM"))
                    .child(div().w(px(80.)).child("FPS"))
                    .child(div().w(px(80.)).child("P95"))
                    .child(div().w(px(72.)).child("Stutters")),
            );
        for sample in snap.health_samples.iter().rev().take(12) {
            let age = now.saturating_duration_since(sample.at).as_secs();
            history = history.child(
                div()
                    .px(px(10.))
                    .py(px(7.))
                    .border_b_1()
                    .border_color(color("--border-faint"))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(12.))
                    .font_family(MONO)
                    .text_color(color("--text-default"))
                    .child(div().w(px(64.)).child(format!("{age} s")))
                    .child(
                        div()
                            .flex_1()
                            .child(
                                sample
                                    .rss_bytes
                                    .map(diagnostics::format_bytes)
                                    .unwrap_or_else(|| "N/A".to_owned()),
                            ),
                    )
                    .child(
                        div()
                            .w(px(80.))
                            .child(
                                sample
                                    .fps
                                    .map(|f| format!("{f:.1}"))
                                    .unwrap_or_else(|| "Collecting".to_owned()),
                            ),
                    )
                    .child(
                        div()
                            .w(px(80.))
                            .child(
                                sample
                                    .p95_ms
                                    .map(diagnostics::format_ms)
                                    .unwrap_or_else(|| "Collecting".to_owned()),
                            ),
                    )
                    .child(div().w(px(72.)).child(sample.stalls.to_string())),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(header)
            .child(mem_cards)
            .child(smooth_cards)
            .child(causes_card)
            .child(history)
            .into_any_element()
    }

    fn diag_guide_tab(&self) -> AnyElement {
        let grid = |items: &[(&'static str, &'static str)]| {
            div()
                .flex()
                .flex_wrap()
                .gap(px(10.))
                .children(items.iter().map(|(label, desc)| {
                    div()
                        .w(px(260.))
                        .flex_1()
                        .min_w(px(220.))
                        .p(px(12.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(color("--border-subtle"))
                        .bg(solid("--background-surface-high"))
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(FontWeight(600.))
                                .text_color(color("--text-strong"))
                                .child(*label),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(color("--text-muted"))
                                .child(*desc),
                        )
                }))
        };

        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(20.))
                            .font_weight(FontWeight(700.))
                            .text_color(color("--text-strong"))
                            .child("Guide"),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(color("--text-muted"))
                            .child("How to read DDRT's native Rust + GPUI diagnostics without digging through code."),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight(600.))
                            .text_color(color("--text-strong"))
                            .child("Columns"),
                    )
                    .child(grid(GUIDE_COLUMNS)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight(600.))
                            .text_color(color("--text-strong"))
                            .child("Health & monitor metrics"),
                    )
                    .child(grid(GUIDE_MONITOR)),
            )
            .child(
                div()
                    .p(px(12.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(color("--border-subtle"))
                    .bg(solid("--background-surface-high"))
                    .text_size(px(12.))
                    .text_color(color("--text-muted"))
                    .child("DDRT runs natively in Rust with GPUI rather than Chromium. Memory figures show the OS private working set, and hook times measure instrumented native plugin callbacks."),
            )
            .into_any_element()
    }
}
