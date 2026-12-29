//! Persistent 74-setting Rust animation configuration for DDRT.
//!
//! Cached once per frame inside `motion::begin_frame` so widgets read plain values
//! with zero mutex contention. Every field maps to a real transition or spring parameter.

use serde::{Deserialize, Serialize};
use std::sync::{Mutex, OnceLock};

pub const STORAGE_KEY: &str = "motion_config";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MotionPreset {
    #[default]
    Discord,
    Snappy,
    Smooth,
    Crisp,
    Elastic,
    Instant,
}

impl MotionPreset {
    pub const ALL: &'static [Self] = &[
        Self::Discord,
        Self::Snappy,
        Self::Smooth,
        Self::Crisp,
        Self::Elastic,
        Self::Instant,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Discord => "Discord",
            Self::Snappy => "Snappy",
            Self::Smooth => "Smooth",
            Self::Crisp => "Crisp",
            Self::Elastic => "Elastic",
            Self::Instant => "Instant",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Discord => "Stock spring and bezier timings.",
            Self::Snappy => "Fast, high-tension response for rapid navigation.",
            Self::Smooth => "Relaxed curves with soft deceleration.",
            Self::Crisp => "Minimal travel, tight springs, zero overshoot.",
            Self::Elastic => "Lively spring bounce on modals and pills.",
            Self::Instant => "Disable motion transitions completely.",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MotionEase {
    #[default]
    Default,
    EaseOut,
    OutQuad,
    OutCubic,
    EaseInOut,
    Linear,
}

impl MotionEase {
    pub const ALL: &'static [Self] = &[
        Self::Default,
        Self::EaseOut,
        Self::OutQuad,
        Self::OutCubic,
        Self::EaseInOut,
        Self::Linear,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "Per-component",
            Self::EaseOut => "Ease out",
            Self::OutQuad => "Quad out",
            Self::OutCubic => "Cubic out",
            Self::EaseInOut => "Ease in-out",
            Self::Linear => "Linear",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionSection {
    Engine,
    Navigation,
    Chat,
    Micro,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MotionConfig {
    // Engine & Global (12)
    pub enabled: bool,
    pub preset: MotionPreset,
    pub respect_os_reduced: bool,
    pub speed_multiplier: f32,
    pub default_easing: MotionEase,
    pub spring_stiffness: f32,
    pub spring_damping: f32,
    pub spring_mass: f32,
    pub global_delay_ms: f32,
    pub reverse_shortcuts: bool,
    pub inactive_window_freeze: bool,
    pub high_refresh_hint: bool,

    // Navigation, Modals & Overlays (18)
    pub modal_enabled: bool,
    pub modal_enter_ms: f32,
    pub modal_exit_ms: f32,
    pub modal_scale_from: f32,
    pub modal_scrim_opacity: f32,
    pub modal_delay_ms: f32,
    pub legacy_modal_scale_from: f32,
    pub legacy_modal_ms: f32,
    pub layer_enabled: bool,
    pub layer_scale_from: f32,
    pub layer_tension: f32,
    pub layer_friction: f32,
    pub popout_enabled: bool,
    pub popout_fade_ms: f32,
    pub popout_scale_ms: f32,
    pub popout_translate_ms: f32,
    pub popout_translate_px: f32,
    pub popout_delay_ms: f32,

    // Chat, Messages & Media (20)
    pub channel_switch_fade: bool,
    pub channel_switch_ms: f32,
    pub server_switch_fade: bool,
    pub server_switch_ms: f32,
    pub message_enter_enabled: bool,
    pub message_enter_ms: f32,
    pub message_enter_offset_px: f32,
    pub reply_highlight_enabled: bool,
    pub reply_highlight_ms: f32,
    pub reaction_pop_enabled: bool,
    pub reaction_pop_scale: f32,
    pub typing_pulse_enabled: bool,
    pub typing_speed: f32,
    pub edit_fade_ms: f32,
    pub hover_bar_enabled: bool,
    pub hover_bar_ms: f32,
    pub picker_pop_ms: f32,
    pub lightbox_zoom_ms: f32,
    pub spoiler_reveal_ms: f32,
    pub embed_reveal_ms: f32,

    // Sidebar, Scroll & Micro-Interactions (24)
    pub scroll_spring_enabled: bool,
    pub scroll_tension: f32,
    pub scroll_friction: f32,
    pub scroll_mass: f32,
    pub scroll_wheel_smoothing: bool,
    pub scroll_wheel_ms: f32,
    pub guild_pill_enabled: bool,
    pub guild_pill_ms: f32,
    pub guild_icon_morph: bool,
    pub guild_icon_ms: f32,
    pub badge_pop_enabled: bool,
    pub badge_pop_ms: f32,
    pub channel_hover_enabled: bool,
    pub channel_hover_ms: f32,
    pub button_press_scale: f32,
    pub button_hover_ms: f32,
    pub switch_spring_enabled: bool,
    pub switch_thumb_ms: f32,
    pub focus_ring_enabled: bool,
    pub focus_ring_ms: f32,
    pub voice_ring_enabled: bool,
    pub voice_ring_ms: f32,
    pub member_list_slide_ms: f32,
    pub toast_slide_ms: f32,
}

impl Default for MotionConfig {
    fn default() -> Self {
        Self {
            // Engine (12)
            enabled: true,
            preset: MotionPreset::Discord,
            respect_os_reduced: true,
            speed_multiplier: 1.0,
            default_easing: MotionEase::Default,
            spring_stiffness: 400.0,
            spring_damping: 32.0,
            spring_mass: 1.0,
            global_delay_ms: 0.0,
            reverse_shortcuts: true,
            inactive_window_freeze: false,
            high_refresh_hint: true,

            // Navigation, Modals & Overlays (18)
            modal_enabled: true,
            modal_enter_ms: 200.0,
            modal_exit_ms: 140.0,
            modal_scale_from: 0.90,
            modal_scrim_opacity: 1.0,
            modal_delay_ms: 64.0,
            legacy_modal_scale_from: 0.70,
            legacy_modal_ms: 200.0,
            layer_enabled: true,
            layer_scale_from: 1.10,
            layer_tension: 100.0,
            layer_friction: 10.0,
            popout_enabled: true,
            popout_fade_ms: 80.0,
            popout_scale_ms: 120.0,
            popout_translate_ms: 200.0,
            popout_translate_px: 10.0,
            popout_delay_ms: 10.0,

            // Chat, Messages & Media (20)
            channel_switch_fade: true,
            channel_switch_ms: 140.0,
            server_switch_fade: true,
            server_switch_ms: 160.0,
            message_enter_enabled: true,
            message_enter_ms: 300.0,
            message_enter_offset_px: 0.0,
            reply_highlight_enabled: true,
            reply_highlight_ms: 600.0,
            reaction_pop_enabled: true,
            reaction_pop_scale: 1.0,
            typing_pulse_enabled: true,
            typing_speed: 1.0,
            edit_fade_ms: 140.0,
            hover_bar_enabled: true,
            hover_bar_ms: 400.0,
            picker_pop_ms: 100.0,
            lightbox_zoom_ms: 300.0,
            spoiler_reveal_ms: 150.0,
            embed_reveal_ms: 160.0,

            // Sidebar, Scroll & Micro-Interactions (24)
            scroll_spring_enabled: true,
            scroll_tension: 200.0,
            scroll_friction: 35.0,
            scroll_mass: 2.0,
            scroll_wheel_smoothing: true,
            scroll_wheel_ms: 52.0,
            guild_pill_enabled: true,
            guild_pill_ms: 200.0,
            guild_icon_morph: true,
            guild_icon_ms: 150.0,
            badge_pop_enabled: true,
            badge_pop_ms: 120.0,
            channel_hover_enabled: true,
            channel_hover_ms: 100.0,
            button_press_scale: 0.96,
            button_hover_ms: 150.0,
            switch_spring_enabled: true,
            switch_thumb_ms: 300.0,
            focus_ring_enabled: true,
            focus_ring_ms: 120.0,
            voice_ring_enabled: true,
            voice_ring_ms: 50.0,
            member_list_slide_ms: 290.0,
            toast_slide_ms: 300.0,
        }
    }
}

impl MotionConfig {
    pub const TOTAL_SETTINGS: usize = 74;

    pub fn clamped(mut self) -> Self {
        self.speed_multiplier = self.speed_multiplier.clamp(0.25, 2.5);
        self.spring_stiffness = self.spring_stiffness.clamp(80.0, 900.0);
        self.spring_damping = self.spring_damping.clamp(8.0, 80.0);
        self.spring_mass = self.spring_mass.clamp(0.5, 3.0);
        self.global_delay_ms = self.global_delay_ms.clamp(0.0, 150.0);

        self.modal_enter_ms = self.modal_enter_ms.clamp(40.0, 600.0);
        self.modal_exit_ms = self.modal_exit_ms.clamp(40.0, 450.0);
        self.modal_scale_from = self.modal_scale_from.clamp(0.70, 1.0);
        self.modal_scrim_opacity = self.modal_scrim_opacity.clamp(0.0, 1.0);
        self.modal_delay_ms = self.modal_delay_ms.clamp(0.0, 160.0);
        self.legacy_modal_scale_from = self.legacy_modal_scale_from.clamp(0.60, 1.0);
        self.legacy_modal_ms = self.legacy_modal_ms.clamp(40.0, 500.0);
        self.layer_scale_from = self.layer_scale_from.clamp(1.0, 1.20);
        self.layer_tension = self.layer_tension.clamp(40.0, 400.0);
        self.layer_friction = self.layer_friction.clamp(5.0, 50.0);
        self.popout_fade_ms = self.popout_fade_ms.clamp(20.0, 300.0);
        self.popout_scale_ms = self.popout_scale_ms.clamp(30.0, 360.0);
        self.popout_translate_ms = self.popout_translate_ms.clamp(40.0, 420.0);
        self.popout_translate_px = self.popout_translate_px.clamp(0.0, 32.0);
        self.popout_delay_ms = self.popout_delay_ms.clamp(0.0, 80.0);

        self.channel_switch_ms = self.channel_switch_ms.clamp(40.0, 450.0);
        self.server_switch_ms = self.server_switch_ms.clamp(40.0, 450.0);
        self.message_enter_ms = self.message_enter_ms.clamp(40.0, 450.0);
        self.message_enter_offset_px = self.message_enter_offset_px.clamp(0.0, 24.0);
        self.reply_highlight_ms = self.reply_highlight_ms.clamp(120.0, 1500.0);
        self.reaction_pop_scale = self.reaction_pop_scale.clamp(1.0, 1.40);
        self.typing_speed = self.typing_speed.clamp(0.5, 2.0);
        self.edit_fade_ms = self.edit_fade_ms.clamp(40.0, 350.0);
        self.hover_bar_ms = self.hover_bar_ms.clamp(30.0, 600.0);
        self.picker_pop_ms = self.picker_pop_ms.clamp(40.0, 400.0);
        self.lightbox_zoom_ms = self.lightbox_zoom_ms.clamp(60.0, 450.0);
        self.spoiler_reveal_ms = self.spoiler_reveal_ms.clamp(40.0, 400.0);
        self.embed_reveal_ms = self.embed_reveal_ms.clamp(40.0, 450.0);

        self.scroll_tension = self.scroll_tension.clamp(80.0, 600.0);
        self.scroll_friction = self.scroll_friction.clamp(12.0, 80.0);
        self.scroll_mass = self.scroll_mass.clamp(0.5, 4.0);
        self.scroll_wheel_ms = self.scroll_wheel_ms.clamp(10.0, 200.0);
        self.guild_pill_ms = self.guild_pill_ms.clamp(40.0, 350.0);
        self.guild_icon_ms = self.guild_icon_ms.clamp(40.0, 350.0);
        self.badge_pop_ms = self.badge_pop_ms.clamp(40.0, 400.0);
        self.channel_hover_ms = self.channel_hover_ms.clamp(20.0, 250.0);
        self.button_press_scale = self.button_press_scale.clamp(0.88, 1.0);
        self.button_hover_ms = self.button_hover_ms.clamp(20.0, 250.0);
        self.switch_thumb_ms = self.switch_thumb_ms.clamp(40.0, 450.0);
        self.focus_ring_ms = self.focus_ring_ms.clamp(30.0, 300.0);
        self.voice_ring_ms = self.voice_ring_ms.clamp(15.0, 350.0);
        self.member_list_slide_ms = self.member_list_slide_ms.clamp(40.0, 450.0);
        self.toast_slide_ms = self.toast_slide_ms.clamp(60.0, 500.0);
        self
    }

    pub fn from_preset(preset: MotionPreset) -> Self {
        let mut cfg = Self::default();
        cfg.preset = preset;
        match preset {
            MotionPreset::Discord => {}
            MotionPreset::Snappy => {
                cfg.speed_multiplier = 1.45;
                cfg.default_easing = MotionEase::OutCubic;
                cfg.spring_stiffness = 620.0;
                cfg.spring_damping = 40.0;
                cfg.modal_delay_ms = 20.0;
                cfg.modal_scale_from = 0.94;
                cfg.layer_tension = 220.0;
                cfg.layer_friction = 18.0;
                cfg.layer_scale_from = 1.04;
                cfg.popout_delay_ms = 0.0;
                cfg.popout_translate_px = 6.0;
                cfg.scroll_tension = 360.0;
                cfg.scroll_friction = 42.0;
                cfg.scroll_mass = 1.2;
                cfg.button_press_scale = 0.95;
            }
            MotionPreset::Smooth => {
                cfg.speed_multiplier = 0.80;
                cfg.default_easing = MotionEase::EaseOut;
                cfg.spring_stiffness = 280.0;
                cfg.spring_damping = 30.0;
                cfg.modal_scale_from = 0.92;
                cfg.modal_delay_ms = 40.0;
                cfg.layer_tension = 85.0;
                cfg.layer_friction = 11.0;
                cfg.layer_scale_from = 1.06;
                cfg.popout_translate_px = 14.0;
                cfg.message_enter_offset_px = 10.0;
                cfg.scroll_tension = 150.0;
                cfg.scroll_friction = 28.0;
                cfg.scroll_mass = 2.2;
            }
            MotionPreset::Crisp => {
                cfg.speed_multiplier = 1.75;
                cfg.default_easing = MotionEase::OutQuad;
                cfg.spring_stiffness = 780.0;
                cfg.spring_damping = 56.0;
                cfg.modal_delay_ms = 0.0;
                cfg.modal_scale_from = 0.97;
                cfg.legacy_modal_scale_from = 0.95;
                cfg.layer_scale_from = 1.02;
                cfg.layer_tension = 280.0;
                cfg.layer_friction = 28.0;
                cfg.popout_delay_ms = 0.0;
                cfg.popout_translate_px = 4.0;
                cfg.message_enter_offset_px = 3.0;
                cfg.reaction_pop_scale = 1.06;
                cfg.scroll_tension = 420.0;
                cfg.scroll_friction = 52.0;
                cfg.scroll_mass = 1.0;
            }
            MotionPreset::Elastic => {
                cfg.speed_multiplier = 1.05;
                cfg.default_easing = MotionEase::OutCubic;
                cfg.spring_stiffness = 380.0;
                cfg.spring_damping = 18.0;
                cfg.spring_mass = 0.9;
                cfg.modal_scale_from = 0.85;
                cfg.modal_delay_ms = 16.0;
                cfg.layer_scale_from = 1.12;
                cfg.layer_tension = 160.0;
                cfg.layer_friction = 9.0;
                cfg.popout_translate_px = 16.0;
                cfg.reaction_pop_scale = 1.28;
                cfg.badge_pop_ms = 260.0;
                cfg.button_press_scale = 0.92;
                cfg.scroll_tension = 240.0;
                cfg.scroll_friction = 24.0;
                cfg.scroll_mass = 1.4;
            }
            MotionPreset::Instant => {
                cfg.enabled = false;
                cfg.speed_multiplier = 2.5;
                cfg.modal_delay_ms = 0.0;
                cfg.popout_delay_ms = 0.0;
                cfg.scroll_spring_enabled = false;
                cfg.scroll_wheel_smoothing = false;
                cfg.typing_pulse_enabled = false;
            }
        }
        cfg.clamped()
    }

    pub fn reset_section(&mut self, section: MotionSection) {
        let def = Self::default();
        match section {
            MotionSection::Engine => {
                self.enabled = def.enabled;
                self.preset = def.preset;
                self.respect_os_reduced = def.respect_os_reduced;
                self.speed_multiplier = def.speed_multiplier;
                self.default_easing = def.default_easing;
                self.spring_stiffness = def.spring_stiffness;
                self.spring_damping = def.spring_damping;
                self.spring_mass = def.spring_mass;
                self.global_delay_ms = def.global_delay_ms;
                self.reverse_shortcuts = def.reverse_shortcuts;
                self.inactive_window_freeze = def.inactive_window_freeze;
                self.high_refresh_hint = def.high_refresh_hint;
            }
            MotionSection::Navigation => {
                self.modal_enabled = def.modal_enabled;
                self.modal_enter_ms = def.modal_enter_ms;
                self.modal_exit_ms = def.modal_exit_ms;
                self.modal_scale_from = def.modal_scale_from;
                self.modal_scrim_opacity = def.modal_scrim_opacity;
                self.modal_delay_ms = def.modal_delay_ms;
                self.legacy_modal_scale_from = def.legacy_modal_scale_from;
                self.legacy_modal_ms = def.legacy_modal_ms;
                self.layer_enabled = def.layer_enabled;
                self.layer_scale_from = def.layer_scale_from;
                self.layer_tension = def.layer_tension;
                self.layer_friction = def.layer_friction;
                self.popout_enabled = def.popout_enabled;
                self.popout_fade_ms = def.popout_fade_ms;
                self.popout_scale_ms = def.popout_scale_ms;
                self.popout_translate_ms = def.popout_translate_ms;
                self.popout_translate_px = def.popout_translate_px;
                self.popout_delay_ms = def.popout_delay_ms;
            }
            MotionSection::Chat => {
                self.channel_switch_fade = def.channel_switch_fade;
                self.channel_switch_ms = def.channel_switch_ms;
                self.server_switch_fade = def.server_switch_fade;
                self.server_switch_ms = def.server_switch_ms;
                self.message_enter_enabled = def.message_enter_enabled;
                self.message_enter_ms = def.message_enter_ms;
                self.message_enter_offset_px = def.message_enter_offset_px;
                self.reply_highlight_enabled = def.reply_highlight_enabled;
                self.reply_highlight_ms = def.reply_highlight_ms;
                self.reaction_pop_enabled = def.reaction_pop_enabled;
                self.reaction_pop_scale = def.reaction_pop_scale;
                self.typing_pulse_enabled = def.typing_pulse_enabled;
                self.typing_speed = def.typing_speed;
                self.edit_fade_ms = def.edit_fade_ms;
                self.hover_bar_enabled = def.hover_bar_enabled;
                self.hover_bar_ms = def.hover_bar_ms;
                self.picker_pop_ms = def.picker_pop_ms;
                self.lightbox_zoom_ms = def.lightbox_zoom_ms;
                self.spoiler_reveal_ms = def.spoiler_reveal_ms;
                self.embed_reveal_ms = def.embed_reveal_ms;
            }
            MotionSection::Micro => {
                self.scroll_spring_enabled = def.scroll_spring_enabled;
                self.scroll_tension = def.scroll_tension;
                self.scroll_friction = def.scroll_friction;
                self.scroll_mass = def.scroll_mass;
                self.scroll_wheel_smoothing = def.scroll_wheel_smoothing;
                self.scroll_wheel_ms = def.scroll_wheel_ms;
                self.guild_pill_enabled = def.guild_pill_enabled;
                self.guild_pill_ms = def.guild_pill_ms;
                self.guild_icon_morph = def.guild_icon_morph;
                self.guild_icon_ms = def.guild_icon_ms;
                self.badge_pop_enabled = def.badge_pop_enabled;
                self.badge_pop_ms = def.badge_pop_ms;
                self.channel_hover_enabled = def.channel_hover_enabled;
                self.channel_hover_ms = def.channel_hover_ms;
                self.button_press_scale = def.button_press_scale;
                self.button_hover_ms = def.button_hover_ms;
                self.switch_spring_enabled = def.switch_spring_enabled;
                self.switch_thumb_ms = def.switch_thumb_ms;
                self.focus_ring_enabled = def.focus_ring_enabled;
                self.focus_ring_ms = def.focus_ring_ms;
                self.voice_ring_enabled = def.voice_ring_enabled;
                self.voice_ring_ms = def.voice_ring_ms;
                self.member_list_slide_ms = def.member_list_slide_ms;
                self.toast_slide_ms = def.toast_slide_ms;
            }
        }
    }

    /// Scales a base millisecond duration by the global speed multiplier.
    pub fn scale_ms(&self, base_ms: f64) -> f64 {
        if !self.enabled {
            return 0.0;
        }
        (base_ms / f64::from(self.speed_multiplier.max(0.25))).max(0.0)
    }

    pub fn export_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn import_json(raw: &str) -> Result<Self, String> {
        let parsed: Self = serde_json::from_str(raw.trim()).map_err(|e| e.to_string())?;
        Ok(parsed.clamped())
    }
}

struct Store {
    loaded: bool,
    config: MotionConfig,
}

fn store() -> &'static Mutex<Store> {
    static STORE: OnceLock<Mutex<Store>> = OnceLock::new();
    STORE.get_or_init(|| {
        Mutex::new(Store {
            loaded: false,
            config: MotionConfig::default(),
        })
    })
}

fn load_locked(st: &mut Store) {
    if st.loaded {
        return;
    }
    st.loaded = true;
    if let Some(val) = crate::storage::get(STORAGE_KEY)
        && let Ok(cfg) = serde_json::from_value::<MotionConfig>(val)
    {
        st.config = cfg.clamped();
    }
}

pub fn get() -> MotionConfig {
    let mut st = store()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    load_locked(&mut st);
    st.config.clone()
}

pub fn update(f: impl FnOnce(&mut MotionConfig)) -> MotionConfig {
    let mut st = store()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    load_locked(&mut st);
    f(&mut st.config);
    st.config = st.config.clone().clamped();
    if let Ok(val) = serde_json::to_value(&st.config) {
        crate::storage::set(STORAGE_KEY, val);
    }
    st.config.clone()
}

pub fn apply_preset(preset: MotionPreset) -> MotionConfig {
    update(|cfg| *cfg = MotionConfig::from_preset(preset))
}

pub fn reset_all() -> MotionConfig {
    update(|cfg| *cfg = MotionConfig::default())
}

pub fn reset_section(section: MotionSection) -> MotionConfig {
    update(|cfg| cfg.reset_section(section))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_and_json_roundtrip_clamp_safely() {
        let snappy = MotionConfig::from_preset(MotionPreset::Snappy);
        assert!(snappy.speed_multiplier > 1.0);
        let json = snappy.export_json();
        let back = MotionConfig::import_json(&json).expect("valid json");
        assert_eq!(back, snappy);

        let instant = MotionConfig::from_preset(MotionPreset::Instant);
        assert!(!instant.enabled);
        assert_eq!(instant.scale_ms(200.0), 0.0);

        let bad = MotionConfig::import_json(r#"{"speed_multiplier": 99.0, "spring_stiffness": -5}"#)
            .expect("clamps");
        assert_eq!(bad.speed_multiplier, 2.5);
        assert_eq!(bad.spring_stiffness, 80.0);
    }

    #[test]
    fn section_reset_restores_defaults_only_for_target_section() {
        let mut cfg = MotionConfig::from_preset(MotionPreset::Elastic);
        let modal_enter = cfg.modal_enter_ms;
        cfg.reset_section(MotionSection::Engine);
        assert_eq!(cfg.spring_stiffness, MotionConfig::default().spring_stiffness);
        assert_eq!(cfg.modal_enter_ms, modal_enter);
    }
}
