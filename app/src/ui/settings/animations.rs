//! Settings -> Animations page: 74 real Rust motion settings backed by `crate::ui::motion_config`
//! and `crate::ui::motion` with live interactive curve/spring preview, presets, search, and JSON
//! import/export.

use super::client_theme::solid;
use super::{color, render};
use crate::editor::{Editor, EditorEvent};
use crate::ui::motion_config::{self, MotionConfig, MotionEase, MotionPreset, MotionSection};
use crate::ui::{MONO, Root, editor_style, icon, motion};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, ClipboardItem, Context, Entity, FontWeight, InteractiveElement,
    IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, div, px,
};
use std::cell::RefCell;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum AnimTab {
    #[default]
    Engine,
    Navigation,
    Chat,
    Micro,
    Presets,
}

impl AnimTab {
    const ALL: &'static [Self] = &[
        Self::Engine,
        Self::Navigation,
        Self::Chat,
        Self::Micro,
        Self::Presets,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Engine => "Engine (12)",
            Self::Navigation => "Modals & Nav (18)",
            Self::Chat => "Chat & Media (20)",
            Self::Micro => "Micro & Scroll (24)",
            Self::Presets => "Presets & JSON",
        }
    }

    fn section(self) -> Option<MotionSection> {
        match self {
            Self::Engine => Some(MotionSection::Engine),
            Self::Navigation => Some(MotionSection::Navigation),
            Self::Chat => Some(MotionSection::Chat),
            Self::Micro => Some(MotionSection::Micro),
            Self::Presets => None,
        }
    }
}

struct AnimUiState {
    tab: AnimTab,
    search: Option<Entity<Editor>>,
    import_box: Option<Entity<Editor>>,
    preview_seq: u64,
    preview_at_end: bool,
}

impl Default for AnimUiState {
    fn default() -> Self {
        Self {
            tab: AnimTab::Engine,
            search: None,
            import_box: None,
            preview_seq: 1,
            preview_at_end: false,
        }
    }
}

thread_local! {
    static ANIM_STATE: RefCell<AnimUiState> = RefCell::new(AnimUiState::default());
}

fn ensure_search(cx: &mut Context<Root>) -> Entity<Editor> {
    ANIM_STATE.with(|s| {
        let mut st = s.borrow_mut();
        if let Some(ed) = &st.search {
            return ed.clone();
        }
        let ed = cx.new(|cx| {
            let mut e = Editor::search(editor_style(), cx);
            e.set_keeps_text(true);
            e.set_spellcheck(false);
            e.set_placeholder("Search 74 animation settings...".to_owned());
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

fn ensure_import_box(cx: &mut Context<Root>) -> Entity<Editor> {
    ANIM_STATE.with(|s| {
        let mut st = s.borrow_mut();
        if let Some(ed) = &st.import_box {
            return ed.clone();
        }
        let ed = cx.new(|cx| {
            let mut e = Editor::new(editor_style(), cx);
            e.set_single_line(false);
            e.set_enter_inserts_newline(true);
            e.set_spellcheck(false);
            e.set_placeholder("Paste exported motion JSON here...".to_owned());
            e
        });
        st.import_box = Some(ed.clone());
        ed
    })
}

fn trigger_preview() {
    ANIM_STATE.with(|s| {
        let mut st = s.borrow_mut();
        st.preview_seq = st.preview_seq.wrapping_add(1);
        st.preview_at_end = !st.preview_at_end;
    });
}

fn chip(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    active: bool,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id.into())
        .cursor_pointer()
        .h(px(30.))
        .px(px(11.))
        .rounded(px(6.))
        .flex()
        .items_center()
        .text_size(px(12.))
        .font_weight(FontWeight(if active { 600. } else { 500. }))
        .when(active, |d| {
            d.bg(color("--background-mod-strong"))
                .text_color(color("--text-strong"))
        })
        .when(!active, |d| {
            d.text_color(color("--text-muted"))
                .hover(|h| h.bg(color("--background-mod-subtle")))
        })
        .child(label.into())
}

fn btn(
    id: impl Into<SharedString>,
    label: &'static str,
    primary: bool,
) -> gpui::Stateful<gpui::Div> {
    let (bg, hover, fg) = if primary {
        (
            "--control-primary-background-default",
            "--control-primary-background-hover",
            "--control-primary-text-default",
        )
    } else {
        (
            "--control-secondary-background-default",
            "--control-secondary-background-hover",
            "--control-secondary-text-default",
        )
    };
    div()
        .id(id.into())
        .cursor_pointer()
        .h(px(32.))
        .px(px(12.))
        .rounded(px(6.))
        .bg(color(bg))
        .text_color(color(fg))
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(12.))
        .font_weight(FontWeight(500.))
        .hover(move |s| s.bg(color(hover)))
        .child(label)
}

fn toggle_row(
    id: &'static str,
    label: &'static str,
    desc: &'static str,
    value: bool,
    query: &str,
    on_change: impl Fn(bool) + 'static,
    cx: &mut Context<Root>,
) -> Option<AnyElement> {
    if !matches_filter(label, desc, query) {
        return None;
    }
    let switch = render::plugin_switch(
        id.into(),
        value,
        move |_, on| {
            on_change(on);
            trigger_preview();
        },
        cx,
    );
    Some(
        div()
            .px(px(12.))
            .py(px(10.))
            .border_b_1()
            .border_color(color("--border-faint"))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight(600.))
                            .text_color(color("--text-strong"))
                            .child(label),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(color("--text-muted"))
                            .child(desc),
                    ),
            )
            .child(switch)
            .into_any_element(),
    )
}

#[allow(clippy::too_many_arguments)]
fn slider_row(
    id: &'static str,
    label: &'static str,
    desc: &'static str,
    value: f32,
    min: f32,
    max: f32,
    step: f32,
    unit: &'static str,
    query: &str,
    apply: impl Fn(&mut MotionConfig, f32) + Copy + 'static,
    cx: &mut Context<Root>,
) -> Option<AnyElement> {
    if !matches_filter(label, desc, query) {
        return None;
    }
    let ratio = ((value - min) / (max - min).max(0.001)).clamp(0.0, 1.0);
    let formatted = if step < 0.1 {
        format!("{value:.2}{unit}")
    } else if step < 1.0 {
        format!("{value:.1}{unit}")
    } else {
        format!("{value:.0}{unit}")
    };
    let dec_val = (value - step).clamp(min, max);
    let inc_val = (value + step).clamp(min, max);

    Some(
        div()
            .px(px(12.))
            .py(px(10.))
            .border_b_1()
            .border_color(color("--border-faint"))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .flex_wrap()
            .child(
                div()
                    .flex_1()
                    .min_w(px(190.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight(600.))
                            .text_color(color("--text-strong"))
                            .child(label),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(color("--text-muted"))
                            .child(desc),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .flex_none()
                    .child(
                        div()
                            .id(SharedString::from(format!("{id}-dec")))
                            .cursor_pointer()
                            .size(px(26.))
                            .rounded(px(5.))
                            .bg(color("--control-secondary-background-default"))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(14.))
                            .text_color(color("--text-strong"))
                            .hover(|h| h.bg(color("--control-secondary-background-hover")))
                            .child("-")
                            .on_click(cx.listener(move |_, _, _, cx| {
                                motion_config::update(|cfg| apply(cfg, dec_val));
                                trigger_preview();
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .w(px(110.))
                            .h(px(6.))
                            .rounded(px(3.))
                            .bg(color("--background-mod-strong"))
                            .overflow_hidden()
                            .child(
                                div()
                                    .h_full()
                                    .w(px(110. * ratio))
                                    .rounded(px(3.))
                                    .bg(color("--background-brand")),
                            ),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("{id}-inc")))
                            .cursor_pointer()
                            .size(px(26.))
                            .rounded(px(5.))
                            .bg(color("--control-secondary-background-default"))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(14.))
                            .text_color(color("--text-strong"))
                            .hover(|h| h.bg(color("--control-secondary-background-hover")))
                            .child("+")
                            .on_click(cx.listener(move |_, _, _, cx| {
                                motion_config::update(|cfg| apply(cfg, inc_val));
                                trigger_preview();
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .w(px(62.))
                            .text_size(px(12.))
                            .font_family(MONO)
                            .text_color(color("--text-default"))
                            .child(formatted),
                    ),
            )
            .into_any_element(),
    )
}

fn matches_filter(label: &str, desc: &str, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    let l = label.to_ascii_lowercase();
    let d = desc.to_ascii_lowercase();
    query
        .split_whitespace()
        .all(|part| l.contains(part) || d.contains(part))
}

fn card(rows: Vec<AnyElement>) -> AnyElement {
    if rows.is_empty() {
        return div()
            .p(px(16.))
            .rounded(px(8.))
            .border_1()
            .border_color(color("--border-subtle"))
            .bg(solid("--background-surface-high"))
            .text_size(px(12.))
            .text_color(color("--text-muted"))
            .child("No settings match that search in this section.")
            .into_any_element();
    }
    div()
        .rounded(px(8.))
        .border_1()
        .border_color(color("--border-subtle"))
        .bg(solid("--background-base-lower"))
        .overflow_hidden()
        .flex()
        .flex_col()
        .children(rows)
        .into_any_element()
}

impl Root {
    pub(super) fn animations_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let cfg = motion_config::get();
        let (tab, preview_seq, preview_at_end) = ANIM_STATE.with(|s| {
            let st = s.borrow();
            (st.tab, st.preview_seq, st.preview_at_end)
        });
        let search_ed = ensure_search(cx);
        let query = search_ed.read(cx).text().trim().to_ascii_lowercase();

        // Live preview reacts on demand (Replay / setting edit / preset pick), never loops.
        let target_pos = if preview_at_end { 1.0_f32 } else { 0.0_f32 };
        let spring_cfg = motion::SpringConfig::new(
            f64::from(cfg.spring_stiffness),
            f64::from(cfg.spring_damping),
        )
        .mass(f64::from(cfg.spring_mass));
        let preview_p = if !cfg.enabled {
            target_pos
        } else {
            motion::spring_value(motion::key(&("anim-preview", preview_seq / 1000)), target_pos, spring_cfg)
                .clamp(0.0, 1.0)
        };
        let preview_track_w = 240.0_f32;
        let dot_x = preview_p * (preview_track_w - 24.0);

        let header = div()
            .flex()
            .items_start()
            .justify_between()
            .flex_wrap()
            .gap(px(12.))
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
                            .child("Animations"),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(color("--text-muted"))
                            .child(format!(
                                "{} native Rust motion settings driving GPUI springs and curves.",
                                MotionConfig::TOTAL_SETTINGS
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(btn("anim-replay", "Replay", false).on_click(cx.listener(
                        |_, _, _, cx| {
                            trigger_preview();
                            cx.notify();
                        },
                    )))
                    .child(btn("anim-reset-all", "Reset all", false).on_click(cx.listener(
                        |this, _, _, cx| {
                            motion_config::reset_all();
                            trigger_preview();
                            this.show_success_toast("Reset all 74 animation settings".to_owned(), cx);
                            cx.notify();
                        },
                    ))),
            );

        let preview = div()
            .p(px(12.))
            .rounded(px(8.))
            .border_1()
            .border_color(color("--border-subtle"))
            .bg(solid("--background-surface-high"))
            .flex()
            .items_center()
            .justify_between()
            .flex_wrap()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight(600.))
                            .text_color(color("--text-strong"))
                            .child(format!(
                                "Live preview  |  Preset: {}  |  {:.2}x",
                                cfg.preset.label(),
                                cfg.speed_multiplier
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(color("--text-muted"))
                            .child(format!(
                                "Stiffness {:.0}  |  Damping {:.0}  |  Mass {:.1}",
                                cfg.spring_stiffness, cfg.spring_damping, cfg.spring_mass
                            )),
                    ),
            )
            .child(
                div()
                    .w(px(preview_track_w))
                    .h(px(26.))
                    .rounded(px(6.))
                    .bg(color("--background-base-lowest"))
                    .border_1()
                    .border_color(color("--border-faint"))
                    .flex()
                    .items_center()
                    .px(px(2.))
                    .child(
                        div()
                            .ml(px(dot_x))
                            .w(px(20.))
                            .h(px(20.))
                            .rounded(px(5.))
                            .bg(color("--background-brand")),
                    ),
            );

        let preset_bar = div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(px(6.))
            .children(MotionPreset::ALL.iter().copied().map(|preset| {
                let active = cfg.preset == preset;
                chip(format!("anim-preset-{preset:?}"), preset.label(), active).on_click(
                    cx.listener(move |_, _, _, cx| {
                        motion_config::apply_preset(preset);
                        trigger_preview();
                        cx.notify();
                    }),
                )
            }));

        let tabs = div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(px(14.))
            .border_b_1()
            .border_color(color("--border-subtle"))
            .children(AnimTab::ALL.iter().copied().map(|t| {
                let active = t == tab;
                div()
                    .id(SharedString::from(format!("anim-tab-{t:?}")))
                    .cursor_pointer()
                    .pb(px(8.))
                    .border_b_2()
                    .border_color(if active {
                        color("--background-brand")
                    } else {
                        gpui::rgba(0)
                    })
                    .text_size(px(12.))
                    .font_weight(FontWeight(if active { 600. } else { 500. }))
                    .text_color(if active {
                        color("--text-strong")
                    } else {
                        color("--text-muted")
                    })
                    .hover(|s| s.text_color(color("--text-strong")))
                    .child(t.label())
                    .on_click(cx.listener(move |_, _, _, cx| {
                        ANIM_STATE.with(|s| s.borrow_mut().tab = t);
                        cx.notify();
                    }))
            }));

        let search_bar = div()
            .h(px(36.))
            .px(px(10.))
            .rounded(px(8.))
            .bg(solid("--input-background-default"))
            .border_1()
            .border_color(color("--input-border-default"))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(icon("search", 16., "--text-subtle"))
            .child(div().flex_1().min_w(px(0.)).overflow_hidden().child(search_ed));

        let body = if !query.is_empty() {
            let mut all = Vec::new();
            all.extend(self.anim_engine_rows(&cfg, &query, cx));
            all.extend(self.anim_nav_rows(&cfg, &query, cx));
            all.extend(self.anim_chat_rows(&cfg, &query, cx));
            all.extend(self.anim_micro_rows(&cfg, &query, cx));
            card(all)
        } else {
            match tab {
                AnimTab::Engine => card(self.anim_engine_rows(&cfg, "", cx)),
                AnimTab::Navigation => card(self.anim_nav_rows(&cfg, "", cx)),
                AnimTab::Chat => card(self.anim_chat_rows(&cfg, "", cx)),
                AnimTab::Micro => card(self.anim_micro_rows(&cfg, "", cx)),
                AnimTab::Presets => self.anim_presets_tab(&cfg, cx),
            }
        };

        let section_reset = tab.section().map(|sec| {
            div().flex().justify_end().child(
                btn("anim-reset-section", "Reset section", false).on_click(cx.listener(
                    move |this, _, _, cx| {
                        motion_config::reset_section(sec);
                        trigger_preview();
                        this.show_success_toast("Section reset to defaults".to_owned(), cx);
                        cx.notify();
                    },
                )),
            )
        });

        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .min_w(px(0.))
            .w_full()
            .child(header)
            .child(preview)
            .child(preset_bar)
            .child(search_bar)
            .child(tabs)
            .child(body)
            .children(section_reset)
            .into_any_element()
    }

    fn anim_engine_rows(&self, cfg: &MotionConfig, q: &str, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut out = Vec::new();
        out.extend(toggle_row("am-enabled", "Enable animations", "Master switch for all native Rust transitions and springs.", cfg.enabled, q, |v| { motion_config::update(|c| c.enabled = v); }, cx));
        if matches_filter("Motion preset", "Select a tuned timing profile.", q) {
            out.push(
                div()
                    .px(px(12.))
                    .py(px(10.))
                    .border_b_1()
                    .border_color(color("--border-faint"))
                    .flex()
                    .items_center()
                    .justify_between()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(div().text_size(px(13.)).font_weight(FontWeight(600.)).text_color(color("--text-strong")).child("Default preset"))
                            .child(div().text_size(px(12.)).text_color(color("--text-muted")).child(cfg.preset.description())),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_family(MONO)
                            .text_color(color("--text-default"))
                            .child(cfg.preset.label()),
                    )
                    .into_any_element(),
            );
        }
        out.extend(toggle_row("am-os-reduced", "Respect OS reduced motion", "Follow Windows accessibility reduced-motion state.", cfg.respect_os_reduced, q, |v| { motion_config::update(|c| c.respect_os_reduced = v); }, cx));
        out.extend(slider_row("am-speed", "Global speed multiplier", "Scale all transition durations (higher is faster).", cfg.speed_multiplier, 0.25, 2.5, 0.05, "x", q, |c, v| c.speed_multiplier = v, cx));
        if matches_filter("Default easing curve", "Override component bezier curve globally.", q) {
            out.push(
                div()
                    .px(px(12.))
                    .py(px(10.))
                    .border_b_1()
                    .border_color(color("--border-faint"))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(div().text_size(px(13.)).font_weight(FontWeight(600.)).text_color(color("--text-strong")).child("Default easing curve"))
                            .child(div().text_size(px(12.)).text_color(color("--text-muted")).child("Keep per-component curves or force one curve everywhere.")),
                    )
                    .child(
                        div().flex().flex_wrap().gap(px(6.)).children(
                            MotionEase::ALL.iter().copied().map(|ease| {
                                chip(format!("am-ease-{ease:?}"), ease.label(), cfg.default_easing == ease).on_click(
                                    cx.listener(move |_, _, _, cx| {
                                        motion_config::update(|c| c.default_easing = ease);
                                        trigger_preview();
                                        cx.notify();
                                    }),
                                )
                            }),
                        ),
                    )
                    .into_any_element(),
            );
        }
        out.extend(slider_row("am-stiff", "Base spring stiffness", "Tension driving default springs.", cfg.spring_stiffness, 80.0, 900.0, 20.0, "", q, |c, v| c.spring_stiffness = v, cx));
        out.extend(slider_row("am-damp", "Base spring damping", "Friction controlling spring overshoot.", cfg.spring_damping, 8.0, 80.0, 2.0, "", q, |c, v| c.spring_damping = v, cx));
        out.extend(slider_row("am-mass", "Base spring mass", "Inertia of spring-driven elements.", cfg.spring_mass, 0.5, 3.0, 0.1, "", q, |c, v| c.spring_mass = v, cx));
        out.extend(slider_row("am-gdelay", "Global start delay", "Extra lead delay added before transitions.", cfg.global_delay_ms, 0.0, 150.0, 5.0, "ms", q, |c, v| c.global_delay_ms = v, cx));
        out.extend(toggle_row("am-rev", "Fast reversal shortcuts", "Scale return duration when reversing mid-flight.", cfg.reverse_shortcuts, q, |v| { motion_config::update(|c| c.reverse_shortcuts = v); }, cx));
        out.extend(toggle_row("am-freeze", "Freeze when unfocused", "Pause active transitions while DDRT is in background.", cfg.inactive_window_freeze, q, |v| { motion_config::update(|c| c.inactive_window_freeze = v); }, cx));
        out.extend(toggle_row("am-hr", "High-refresh pacing hint", "Request continuous frame pacing during active springs.", cfg.high_refresh_hint, q, |v| { motion_config::update(|c| c.high_refresh_hint = v); }, cx));
        out
    }

    fn anim_nav_rows(&self, cfg: &MotionConfig, q: &str, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut out = Vec::new();
        out.extend(toggle_row("am-modal-on", "Modal animations", "Animate dialogs opening and closing.", cfg.modal_enabled, q, |v| { motion_config::update(|c| c.modal_enabled = v); }, cx));
        out.extend(slider_row("am-modal-in", "Modal enter duration", "Dialog entrance timing.", cfg.modal_enter_ms, 40.0, 600.0, 10.0, "ms", q, |c, v| c.modal_enter_ms = v, cx));
        out.extend(slider_row("am-modal-out", "Modal exit duration", "Dialog closing timing.", cfg.modal_exit_ms, 40.0, 450.0, 10.0, "ms", q, |c, v| c.modal_exit_ms = v, cx));
        out.extend(slider_row("am-modal-scale", "Modal starting scale", "Scale factor when a modal enters.", cfg.modal_scale_from, 0.70, 1.0, 0.02, "x", q, |c, v| c.modal_scale_from = v, cx));
        out.extend(slider_row("am-modal-scrim", "Modal backdrop dim", "Multiplier on dark scrim behind dialogs.", cfg.modal_scrim_opacity, 0.0, 1.0, 0.05, "x", q, |c, v| c.modal_scrim_opacity = v, cx));
        out.extend(slider_row("am-modal-delay", "Modal body wait delay", "Delay after scrim fade before dialog enters.", cfg.modal_delay_ms, 0.0, 160.0, 8.0, "ms", q, |c, v| c.modal_delay_ms = v, cx));
        out.extend(slider_row("am-leg-scale", "Legacy modal starting scale", "Scale factor on older dialog roots.", cfg.legacy_modal_scale_from, 0.60, 1.0, 0.02, "x", q, |c, v| c.legacy_modal_scale_from = v, cx));
        out.extend(slider_row("am-leg-ms", "Legacy modal duration", "Duration of older dialog transitions.", cfg.legacy_modal_ms, 40.0, 500.0, 10.0, "ms", q, |c, v| c.legacy_modal_ms = v, cx));
        out.extend(toggle_row("am-layer-on", "Settings layer transitions", "Animate full-window overlays like Settings.", cfg.layer_enabled, q, |v| { motion_config::update(|c| c.layer_enabled = v); }, cx));
        out.extend(slider_row("am-layer-scale", "Settings layer starting scale", "Zoom factor on Settings open/close.", cfg.layer_scale_from, 1.0, 1.20, 0.01, "x", q, |c, v| c.layer_scale_from = v, cx));
        out.extend(slider_row("am-layer-t", "Layer spring tension", "Tension for full-window layer zoom.", cfg.layer_tension, 40.0, 400.0, 10.0, "", q, |c, v| c.layer_tension = v, cx));
        out.extend(slider_row("am-layer-f", "Layer spring friction", "Damping for full-window layer zoom.", cfg.layer_friction, 5.0, 50.0, 1.0, "", q, |c, v| c.layer_friction = v, cx));
        out.extend(toggle_row("am-pop-on", "Popout & menu animations", "Animate context menus, tooltips, and popouts.", cfg.popout_enabled, q, |v| { motion_config::update(|c| c.popout_enabled = v); }, cx));
        out.extend(slider_row("am-pop-fade", "Popout fade duration", "Fade-only popout duration.", cfg.popout_fade_ms, 20.0, 300.0, 10.0, "ms", q, |c, v| c.popout_fade_ms = v, cx));
        out.extend(slider_row("am-pop-scale", "Popout scale duration", "Scale-in popout duration.", cfg.popout_scale_ms, 30.0, 360.0, 10.0, "ms", q, |c, v| c.popout_scale_ms = v, cx));
        out.extend(slider_row("am-pop-trans", "Popout slide duration", "Slide-in popout duration.", cfg.popout_translate_ms, 40.0, 420.0, 10.0, "ms", q, |c, v| c.popout_translate_ms = v, cx));
        out.extend(slider_row("am-pop-px", "Popout slide distance", "Pixel travel for sliding popouts.", cfg.popout_translate_px, 0.0, 32.0, 2.0, "px", q, |c, v| c.popout_translate_px = v, cx));
        out.extend(slider_row("am-pop-delay", "Popout entrance delay", "Wait time before popout begins animating.", cfg.popout_delay_ms, 0.0, 80.0, 5.0, "ms", q, |c, v| c.popout_delay_ms = v, cx));
        out
    }

    fn anim_chat_rows(&self, cfg: &MotionConfig, q: &str, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut out = Vec::new();
        out.extend(toggle_row("am-ch-fade", "Channel switch fade", "Crossfade chat content when switching channels.", cfg.channel_switch_fade, q, |v| { motion_config::update(|c| c.channel_switch_fade = v); }, cx));
        out.extend(slider_row("am-ch-ms", "Channel switch duration", "Fade timing when switching channels.", cfg.channel_switch_ms, 40.0, 450.0, 10.0, "ms", q, |c, v| c.channel_switch_ms = v, cx));
        out.extend(toggle_row("am-srv-fade", "Server switch fade", "Transition channel sidebar on server change.", cfg.server_switch_fade, q, |v| { motion_config::update(|c| c.server_switch_fade = v); }, cx));
        out.extend(slider_row("am-srv-ms", "Server switch duration", "Transition timing when switching servers.", cfg.server_switch_ms, 40.0, 450.0, 10.0, "ms", q, |c, v| c.server_switch_ms = v, cx));
        out.extend(toggle_row("am-msg-on", "New message entrance", "Ease newly arrived messages into the feed.", cfg.message_enter_enabled, q, |v| { motion_config::update(|c| c.message_enter_enabled = v); }, cx));
        out.extend(slider_row("am-msg-ms", "Message enter duration", "Entrance speed for new messages.", cfg.message_enter_ms, 40.0, 450.0, 10.0, "ms", q, |c, v| c.message_enter_ms = v, cx));
        out.extend(slider_row("am-msg-px", "Message vertical offset", "Slide distance on message entrance.", cfg.message_enter_offset_px, 0.0, 24.0, 1.0, "px", q, |c, v| c.message_enter_offset_px = v, cx));
        out.extend(toggle_row("am-rep-on", "Reply highlight flash", "Fade highlight after jumping to a replied message.", cfg.reply_highlight_enabled, q, |v| { motion_config::update(|c| c.reply_highlight_enabled = v); }, cx));
        out.extend(slider_row("am-rep-ms", "Reply highlight duration", "How long the jump highlight fades out.", cfg.reply_highlight_ms, 120.0, 1500.0, 40.0, "ms", q, |c, v| c.reply_highlight_ms = v, cx));
        out.extend(toggle_row("am-react-on", "Reaction pop feedback", "Scale pop when adding or clicking reactions.", cfg.reaction_pop_enabled, q, |v| { motion_config::update(|c| c.reaction_pop_enabled = v); }, cx));
        out.extend(slider_row("am-react-sc", "Reaction pop scale", "Peak scale multiplier on reaction click.", cfg.reaction_pop_scale, 1.0, 1.40, 0.02, "x", q, |c, v| c.reaction_pop_scale = v, cx));
        out.extend(toggle_row("am-type-on", "Typing indicator animation", "Animate typing dots in chat.", cfg.typing_pulse_enabled, q, |v| { motion_config::update(|c| c.typing_pulse_enabled = v); }, cx));
        out.extend(slider_row("am-type-spd", "Typing indicator speed", "Playback rate for typing dots.", cfg.typing_speed, 0.5, 2.0, 0.1, "x", q, |c, v| c.typing_speed = v, cx));
        out.extend(slider_row("am-edit-ms", "Edit crossfade duration", "Fade between view and edit box.", cfg.edit_fade_ms, 40.0, 350.0, 10.0, "ms", q, |c, v| c.edit_fade_ms = v, cx));
        out.extend(toggle_row("am-hbar-on", "Message hover bar fade", "Fade action toolbar on message hover.", cfg.hover_bar_enabled, q, |v| { motion_config::update(|c| c.hover_bar_enabled = v); }, cx));
        out.extend(slider_row("am-hbar-ms", "Hover bar fade duration", "Speed of message action bar reveal.", cfg.hover_bar_ms, 30.0, 600.0, 10.0, "ms", q, |c, v| c.hover_bar_ms = v, cx));
        out.extend(slider_row("am-pick-ms", "Emoji & GIF picker pop", "Entrance timing for expression pickers.", cfg.picker_pop_ms, 40.0, 400.0, 10.0, "ms", q, |c, v| c.picker_pop_ms = v, cx));
        out.extend(slider_row("am-light-ms", "Lightbox zoom duration", "Zoom-in timing for full-size images.", cfg.lightbox_zoom_ms, 60.0, 450.0, 10.0, "ms", q, |c, v| c.lightbox_zoom_ms = v, cx));
        out.extend(slider_row("am-spoil-ms", "Spoiler reveal duration", "Fade timing when revealing spoilers.", cfg.spoiler_reveal_ms, 40.0, 400.0, 10.0, "ms", q, |c, v| c.spoiler_reveal_ms = v, cx));
        out.extend(slider_row("am-emb-ms", "Embed reveal duration", "Fade-in timing for message embeds.", cfg.embed_reveal_ms, 40.0, 450.0, 10.0, "ms", q, |c, v| c.embed_reveal_ms = v, cx));
        out
    }

    fn anim_micro_rows(&self, cfg: &MotionConfig, q: &str, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut out = Vec::new();
        out.extend(toggle_row("am-scr-on", "Scroll spring physics", "Use spring physics for programmatic scroll jumps.", cfg.scroll_spring_enabled, q, |v| { motion_config::update(|c| c.scroll_spring_enabled = v); }, cx));
        out.extend(slider_row("am-scr-t", "Scroll spring tension", "Stiffness of scroll-into-view motion.", cfg.scroll_tension, 80.0, 600.0, 20.0, "", q, |c, v| c.scroll_tension = v, cx));
        out.extend(slider_row("am-scr-f", "Scroll spring friction", "Damping of scroll-into-view motion.", cfg.scroll_friction, 12.0, 80.0, 2.0, "", q, |c, v| c.scroll_friction = v, cx));
        out.extend(slider_row("am-scr-m", "Scroll spring mass", "Momentum weight of scroll spring.", cfg.scroll_mass, 0.5, 4.0, 0.1, "", q, |c, v| c.scroll_mass = v, cx));
        out.extend(toggle_row("am-whl-on", "Smooth wheel glide", "Interpolate mouse wheel scroll steps.", cfg.scroll_wheel_smoothing, q, |v| { motion_config::update(|c| c.scroll_wheel_smoothing = v); }, cx));
        out.extend(slider_row("am-whl-ms", "Wheel glide duration", "Smoothing time constant per wheel notch.", cfg.scroll_wheel_ms, 10.0, 200.0, 4.0, "ms", q, |c, v| c.scroll_wheel_ms = v, cx));
        out.extend(toggle_row("am-pill-on", "Server rail pill morph", "Animate height of the active/unread server pill.", cfg.guild_pill_enabled, q, |v| { motion_config::update(|c| c.guild_pill_enabled = v); }, cx));
        out.extend(slider_row("am-pill-ms", "Server pill duration", "Morph speed of the left-rail pill.", cfg.guild_pill_ms, 40.0, 350.0, 10.0, "ms", q, |c, v| c.guild_pill_ms = v, cx));
        out.extend(toggle_row("am-gico-on", "Server icon corner morph", "Round-to-squircle hover morph on rail icons.", cfg.guild_icon_morph, q, |v| { motion_config::update(|c| c.guild_icon_morph = v); }, cx));
        out.extend(slider_row("am-gico-ms", "Server icon morph duration", "Radius transition timing on rail icons.", cfg.guild_icon_ms, 40.0, 350.0, 10.0, "ms", q, |c, v| c.guild_icon_ms = v, cx));
        out.extend(toggle_row("am-bdg-on", "Unread badge pop", "Subtle scale reveal when badge counts change.", cfg.badge_pop_enabled, q, |v| { motion_config::update(|c| c.badge_pop_enabled = v); }, cx));
        out.extend(slider_row("am-bdg-ms", "Unread badge duration", "Pop duration for mention/unread badges.", cfg.badge_pop_ms, 40.0, 400.0, 10.0, "ms", q, |c, v| c.badge_pop_ms = v, cx));
        out.extend(toggle_row("am-chhov-on", "Channel row hover fade", "Smooth hover highlight across sidebar rows.", cfg.channel_hover_enabled, q, |v| { motion_config::update(|c| c.channel_hover_enabled = v); }, cx));
        out.extend(slider_row("am-chhov-ms", "Channel hover duration", "Highlight transition timing on channel rows.", cfg.channel_hover_ms, 20.0, 250.0, 10.0, "ms", q, |c, v| c.channel_hover_ms = v, cx));
        out.extend(slider_row("am-btn-sc", "Button press scale", "Tactile scale-down while holding primary buttons.", cfg.button_press_scale, 0.88, 1.0, 0.01, "x", q, |c, v| c.button_press_scale = v, cx));
        out.extend(slider_row("am-btn-ms", "Button hover duration", "Background color fade on button hover.", cfg.button_hover_ms, 20.0, 250.0, 10.0, "ms", q, |c, v| c.button_hover_ms = v, cx));
        out.extend(toggle_row("am-sw-on", "Toggle switch spring", "Spring slide for on/off switches.", cfg.switch_spring_enabled, q, |v| { motion_config::update(|c| c.switch_spring_enabled = v); }, cx));
        out.extend(slider_row("am-sw-ms", "Toggle thumb duration", "Thumb travel speed when toggling switches.", cfg.switch_thumb_ms, 40.0, 450.0, 10.0, "ms", q, |c, v| c.switch_thumb_ms = v, cx));
        out.extend(toggle_row("am-foc-on", "Focus ring transition", "Fade keyboard focus rings smoothly.", cfg.focus_ring_enabled, q, |v| { motion_config::update(|c| c.focus_ring_enabled = v); }, cx));
        out.extend(slider_row("am-foc-ms", "Focus ring duration", "Entrance speed of keyboard focus outlines.", cfg.focus_ring_ms, 30.0, 300.0, 10.0, "ms", q, |c, v| c.focus_ring_ms = v, cx));
        out.extend(toggle_row("am-vox-on", "Voice speaking ring", "Smooth glow ring fade when speakers talk.", cfg.voice_ring_enabled, q, |v| { motion_config::update(|c| c.voice_ring_enabled = v); }, cx));
        out.extend(slider_row("am-vox-ms", "Speaking ring duration", "Fade timing for active voice speaker rings.", cfg.voice_ring_ms, 15.0, 350.0, 10.0, "ms", q, |c, v| c.voice_ring_ms = v, cx));
        out.extend(slider_row("am-mem-ms", "Member list slide duration", "Transition speed when toggling member sidebar.", cfg.member_list_slide_ms, 40.0, 450.0, 10.0, "ms", q, |c, v| c.member_list_slide_ms = v, cx));
        out.extend(slider_row("am-tst-ms", "Toast slide duration", "Entrance/exit speed for notification toasts.", cfg.toast_slide_ms, 60.0, 500.0, 10.0, "ms", q, |c, v| c.toast_slide_ms = v, cx));
        out
    }

    fn anim_presets_tab(&self, cfg: &MotionConfig, cx: &mut Context<Self>) -> AnyElement {
        let import_ed = ensure_import_box(cx);
        let export_json = cfg.export_json();
        let import_handle = import_ed.clone();

        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .p(px(14.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(color("--border-subtle"))
                    .bg(solid("--background-surface-high"))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight(600.))
                            .text_color(color("--text-strong"))
                            .child("Export current motion config"),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(color("--text-muted"))
                            .child("Copy all 74 tuned settings as JSON to share or back up."),
                    )
                    .child(div().flex().gap(px(8.)).child(
                        btn("anim-export", "Copy JSON", true).on_click(cx.listener(
                            move |this, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(export_json.clone()));
                                this.show_success_toast("Copied motion config JSON".to_owned(), cx);
                                cx.notify();
                            },
                        )),
                    )),
            )
            .child(
                div()
                    .p(px(14.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(color("--border-subtle"))
                    .bg(solid("--background-surface-high"))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight(600.))
                            .text_color(color("--text-strong"))
                            .child("Import motion config"),
                    )
                    .child(
                        div()
                            .p(px(10.))
                            .min_h(px(120.))
                            .rounded(px(6.))
                            .bg(solid("--input-background-default"))
                            .border_1()
                            .border_color(color("--input-border-default"))
                            .font_family(MONO)
                            .text_size(px(12.))
                            .child(import_ed),
                    )
                    .child(div().flex().gap(px(8.)).child(
                        btn("anim-import", "Apply JSON", false).on_click(cx.listener(
                            move |this, _, _, cx| {
                                let raw = import_handle.read(cx).text().to_owned();
                                match MotionConfig::import_json(&raw) {
                                    Ok(parsed) => {
                                        motion_config::update(|c| *c = parsed);
                                        trigger_preview();
                                        this.show_success_toast(
                                            "Imported motion config".to_owned(),
                                            cx,
                                        );
                                    }
                                    Err(err) => {
                                        this.put_app_toast(
                                            format!("Invalid motion JSON: {err}"),
                                            false,
                                            cx,
                                        );
                                    }
                                }
                                cx.notify();
                            },
                        )),
                    )),
            )
            .into_any_element()
    }
}
