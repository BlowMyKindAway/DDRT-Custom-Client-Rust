//! Native runtime diagnostics for DDRT (Rust + GPUI).
//!
//! Tracks real per-plugin hook execution time, slow spikes, errors, active resources,
//! frame cadence (FPS / P95 / worst / stutters > 50 ms / blocking time), blocking-frame
//! correlation, and process working-set memory trends (up to 10 minutes at 5 s intervals).

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const MAX_HEALTH_SAMPLES: usize = 120;
const HEALTH_WINDOW: Duration = Duration::from_secs(600);
const HEALTH_INTERVAL: Duration = Duration::from_secs(5);
const SLOW_FRAME_MS: f64 = 50.0;
const MIN_COLLECTION_MS: f64 = 30_000.0;
const MAX_SPANS: usize = 2048;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SortBy {
    #[default]
    Impact,
    Cpu,
    Memory,
    Calls,
    Resources,
}

impl SortBy {
    pub(crate) const ALL: &'static [Self] = &[
        Self::Impact,
        Self::Cpu,
        Self::Memory,
        Self::Calls,
        Self::Resources,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Impact => "Impact",
            Self::Cpu => "CPU time",
            Self::Memory => "Memory delta",
            Self::Calls => "Calls",
            Self::Resources => "Resources",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ImpactLevel {
    High,
    Medium,
    Low,
}

#[derive(Clone, Debug)]
pub(crate) struct SurfaceStat {
    pub calls: u64,
    pub total_us: u64,
    pub max_us: u64,
    pub slow_calls: u64,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct PluginStat {
    pub calls: u64,
    pub total_us: u64,
    pub max_us: u64,
    pub slow_calls: u64,
    pub errors: u64,
    pub mem_increase: u64,
    pub mem_decrease: u64,
    pub last_mem_delta: i64,
    pub timers: u32,
    pub listeners: u32,
    pub tasks: u32,
    pub surfaces: BTreeMap<String, SurfaceStat>,
}

impl PluginStat {
    pub(crate) fn resources(&self) -> u32 {
        self.timers
            .saturating_add(self.listeners)
            .saturating_add(self.tasks)
    }

    pub(crate) fn mem_growth(&self) -> u64 {
        self.mem_increase.saturating_sub(self.mem_decrease)
    }

    pub(crate) fn has_measurements(&self) -> bool {
        self.calls > 0 || self.resources() > 0 || self.errors > 0
    }
}

#[derive(Clone, Debug)]
pub(crate) struct DiagnosticsRow {
    pub name: String,
    pub enabled: bool,
    pub impact: f64,
    pub total_ms: f64,
    pub max_ms: f64,
    pub calls: u64,
    pub slow_calls: u64,
    pub errors: u64,
    pub mem_growth_bytes: u64,
    pub last_mem_delta_bytes: i64,
    pub timers: u32,
    pub listeners: u32,
    pub tasks: u32,
    pub resources: u32,
    pub hot_surface: String,
    pub surfaces: Vec<(String, SurfaceStat)>,
}

#[derive(Clone, Debug)]
pub(crate) struct ImpactReason {
    pub label: &'static str,
    pub value: String,
    pub description: &'static str,
    pub level: ImpactLevel,
}

#[derive(Clone, Debug)]
pub(crate) struct ImpactItem {
    pub row: DiagnosticsRow,
    pub reasons: Vec<ImpactReason>,
    pub recommendation: &'static str,
    pub should_disable: bool,
    pub summary: &'static str,
}

#[derive(Clone, Debug)]
pub(crate) struct CauseRow {
    pub plugin: String,
    pub blocking_ms: f64,
    pub tasks: u32,
    pub longest_ms: f64,
    pub main_surface: String,
}

#[derive(Clone, Debug)]
pub(crate) struct CauseSnapshot {
    pub plugins: Vec<CauseRow>,
    pub unattributed_ms: f64,
    pub overwritten: u32,
}

#[derive(Clone, Debug)]
pub(crate) struct HealthSample {
    pub at: Instant,
    pub rss_bytes: Option<u64>,
    pub fps: Option<f64>,
    pub p95_ms: Option<f64>,
    pub worst_ms: f64,
    pub stalls: u32,
    pub long_frames: u32,
    pub blocking_ms: f64,
    pub causes: CauseSnapshot,
}

#[derive(Clone, Debug)]
pub(crate) struct MemoryTrend {
    pub growth_bytes: i64,
    pub per_minute_bytes: f64,
    pub elevated: bool,
    pub suspected: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Snapshot {
    pub elapsed_ms: f64,
    pub slow_threshold_ms: u64,
    pub current_rss_bytes: Option<u64>,
    pub total_cpu_ms: f64,
    pub total_mem_growth_bytes: u64,
    pub active_resources: u32,
    pub measured_plugins: usize,
    pub rows: Vec<DiagnosticsRow>,
    pub health_samples: Vec<HealthSample>,
    pub memory_trend: Option<MemoryTrend>,
}

struct HookSpan {
    plugin: String,
    surface: String,
    start: Instant,
    end: Instant,
}

struct CauseAccum {
    blocking_ms: f64,
    tasks: u32,
    longest_ms: f64,
    surfaces: HashMap<String, f64>,
}

struct DiagnosticsState {
    started_at: Instant,
    slow_threshold_ms: u64,
    stats: HashMap<String, PluginStat>,
    last_frame_at: Option<Instant>,
    last_sample_at: Instant,
    frame_buckets: [u32; 1001],
    frame_count: u32,
    frame_time_ms: f64,
    worst_frame_ms: f64,
    stalls: u32,
    long_frames: u32,
    blocking_ms: f64,
    health_samples: VecDeque<HealthSample>,
    spans: VecDeque<HookSpan>,
    overwritten_spans: u32,
    causes: HashMap<String, CauseAccum>,
    attributed_ms: f64,
}

impl DiagnosticsState {
    fn new() -> Self {
        let now = Instant::now();
        Self {
            started_at: now,
            slow_threshold_ms: 16,
            stats: HashMap::new(),
            last_frame_at: None,
            last_sample_at: now,
            frame_buckets: [0; 1001],
            frame_count: 0,
            frame_time_ms: 0.0,
            worst_frame_ms: 0.0,
            stalls: 0,
            long_frames: 0,
            blocking_ms: 0.0,
            health_samples: VecDeque::new(),
            spans: VecDeque::with_capacity(256),
            overwritten_spans: 0,
            causes: HashMap::new(),
            attributed_ms: 0.0,
        }
    }

    fn clear_window(&mut self) {
        self.frame_buckets.fill(0);
        self.frame_count = 0;
        self.frame_time_ms = 0.0;
        self.worst_frame_ms = 0.0;
        self.stalls = 0;
        self.long_frames = 0;
        self.blocking_ms = 0.0;
        self.causes.clear();
        self.attributed_ms = 0.0;
        self.overwritten_spans = 0;
    }

    fn reset_health(&mut self) {
        self.health_samples.clear();
        self.spans.clear();
        self.last_frame_at = None;
        self.last_sample_at = Instant::now();
        self.clear_window();
    }

    fn reset_all(&mut self) {
        let timers: HashMap<String, (u32, u32, u32)> = self
            .stats
            .iter()
            .filter(|(_, s)| s.resources() > 0)
            .map(|(k, s)| (k.clone(), (s.timers, s.listeners, s.tasks)))
            .collect();
        self.stats.clear();
        for (name, (t, l, k)) in timers {
            let entry = self.stats.entry(name).or_default();
            entry.timers = t;
            entry.listeners = l;
            entry.tasks = k;
        }
        self.started_at = Instant::now();
        self.reset_health();
    }
}

fn state() -> &'static Mutex<DiagnosticsState> {
    static STATE: OnceLock<Mutex<DiagnosticsState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(DiagnosticsState::new()))
}

fn lock() -> std::sync::MutexGuard<'static, DiagnosticsState> {
    state()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Measures a synchronous native plugin hook invocation and records timing, errors, and span data.
pub(crate) fn measure<R>(plugin: &str, surface: &str, f: impl FnOnce() -> R) -> R {
    let start = Instant::now();
    let result = f();
    let end = Instant::now();
    record_hook_span(plugin, surface, start, end, false);
    result
}

/// Records a completed hook execution span.
pub(crate) fn record_hook_span(
    plugin: &str,
    surface: &str,
    start: Instant,
    end: Instant,
    failed: bool,
) {
    let duration_us = end.saturating_duration_since(start).as_micros() as u64;
    let mut st = lock();
    let slow_us = st.slow_threshold_ms.saturating_mul(1000);
    let stat = st.stats.entry(plugin.to_owned()).or_default();
    stat.calls = stat.calls.saturating_add(1);
    stat.total_us = stat.total_us.saturating_add(duration_us);
    stat.max_us = stat.max_us.max(duration_us);
    if duration_us >= slow_us {
        stat.slow_calls = stat.slow_calls.saturating_add(1);
    }
    if failed {
        stat.errors = stat.errors.saturating_add(1);
    }
    let surf = stat
        .surfaces
        .entry(surface.to_owned())
        .or_insert(SurfaceStat {
            calls: 0,
            total_us: 0,
            max_us: 0,
            slow_calls: 0,
        });
    surf.calls = surf.calls.saturating_add(1);
    surf.total_us = surf.total_us.saturating_add(duration_us);
    surf.max_us = surf.max_us.max(duration_us);
    if duration_us >= slow_us {
        surf.slow_calls = surf.slow_calls.saturating_add(1);
    }
    if duration_us >= 1000 {
        if st.spans.len() >= MAX_SPANS {
            st.spans.pop_front();
            st.overwritten_spans = st.overwritten_spans.saturating_add(1);
        }
        st.spans.push_back(HookSpan {
            plugin: plugin.to_owned(),
            surface: surface.to_owned(),
            start,
            end,
        });
    }
}

/// Records an error against a plugin hook without timing.
pub(crate) fn record_error(plugin: &str) {
    let mut st = lock();
    let stat = st.stats.entry(plugin.to_owned()).or_default();
    stat.errors = stat.errors.saturating_add(1);
}

/// Updates active resource counts for a native plugin (timers, listeners, background tasks).
pub(crate) fn set_resources(plugin: &str, timers: u32, listeners: u32, tasks: u32) {
    let mut st = lock();
    let stat = st.stats.entry(plugin.to_owned()).or_default();
    stat.timers = timers;
    stat.listeners = listeners;
    stat.tasks = tasks;
}

/// Called once per frame from `Root::render` to track real frame cadence and health samples.
pub(crate) fn record_frame(visible: bool) {
    let now = Instant::now();
    let rss = if needs_sample(now) {
        crate::mem_report::private_working_set()
    } else {
        None
    };
    let mut st = lock();
    if !visible {
        st.last_frame_at = None;
        return;
    }
    if let Some(prev) = st.last_frame_at {
        let dt_ms = now.saturating_duration_since(prev).as_secs_f64() * 1000.0;
        // Ignore long idle gaps (> 5 s) so sleeping windows do not poison FPS averages.
        if (0.1..=5000.0).contains(&dt_ms) {
            st.frame_count = st.frame_count.saturating_add(1);
            st.frame_time_ms += dt_ms;
            st.worst_frame_ms = st.worst_frame_ms.max(dt_ms);
            let bucket = (dt_ms.round() as usize).min(1000);
            st.frame_buckets[bucket] = st.frame_buckets[bucket].saturating_add(1);
            if dt_ms > SLOW_FRAME_MS {
                st.stalls = st.stalls.saturating_add(1);
                st.long_frames = st.long_frames.saturating_add(1);
                let block = (dt_ms - SLOW_FRAME_MS).max(0.0);
                st.blocking_ms += block;
                correlate_frame_locked(&mut st, prev, now);
            }
        }
    }
    st.last_frame_at = Some(now);

    if now.saturating_duration_since(st.last_sample_at) >= HEALTH_INTERVAL {
        let sample = take_health_sample_locked(&mut st, now, rss);
        st.health_samples.push_back(sample);
        while st.health_samples.len() > MAX_HEALTH_SAMPLES {
            st.health_samples.pop_front();
        }
        while let Some(front) = st.health_samples.front() {
            if now.saturating_duration_since(front.at) > HEALTH_WINDOW {
                st.health_samples.pop_front();
            } else {
                break;
            }
        }
        st.last_sample_at = now;
        st.clear_window();
    }
}

fn needs_sample(now: Instant) -> bool {
    let st = lock();
    now.saturating_duration_since(st.last_sample_at) >= HEALTH_INTERVAL
}

fn correlate_frame_locked(st: &mut DiagnosticsState, frame_start: Instant, frame_end: Instant) {
    let block_start = frame_start + Duration::from_millis(SLOW_FRAME_MS as u64);
    if frame_end <= block_start {
        return;
    }
    let mut matched = HashSet::new();
    for span in &st.spans {
        let overlap_start = span.start.max(block_start);
        let overlap_end = span.end.min(frame_end);
        if overlap_end <= overlap_start {
            continue;
        }
        let overlap_ms = overlap_end.duration_since(overlap_start).as_secs_f64() * 1000.0;
        let span_ms = span.end.saturating_duration_since(span.start).as_secs_f64() * 1000.0;
        let entry = st.causes.entry(span.plugin.clone()).or_insert(CauseAccum {
            blocking_ms: 0.0,
            tasks: 0,
            longest_ms: 0.0,
            surfaces: HashMap::new(),
        });
        entry.blocking_ms += overlap_ms;
        entry.longest_ms = entry.longest_ms.max(span_ms);
        *entry.surfaces.entry(span.surface.clone()).or_insert(0.0) += overlap_ms;
        if matched.insert(span.plugin.clone()) {
            entry.tasks = entry.tasks.saturating_add(1);
        }
        st.attributed_ms += overlap_ms;
    }
}

fn take_health_sample_locked(
    st: &mut DiagnosticsState,
    now: Instant,
    rss_bytes: Option<u64>,
) -> HealthSample {
    let mut seen = 0u32;
    let target = (st.frame_count as f64 * 0.95).ceil() as u32;
    let mut p95 = 0.0f64;
    if st.frame_count > 0 {
        for (ms, &count) in st.frame_buckets.iter().enumerate() {
            seen = seen.saturating_add(count);
            if seen >= target {
                p95 = ms as f64;
                break;
            }
        }
    }
    let fps = (st.frame_time_ms > 0.0).then(|| st.frame_count as f64 * 1000.0 / st.frame_time_ms);
    let mut plugins: Vec<CauseRow> = st
        .causes
        .iter()
        .map(|(plugin, acc)| {
            let main_surface = acc
                .surfaces
                .iter()
                .max_by(|a, b| a.1.total_cmp(b.1))
                .map(|(k, _)| k.clone())
                .unwrap_or_else(|| "hook".to_owned());
            CauseRow {
                plugin: plugin.clone(),
                blocking_ms: acc.blocking_ms,
                tasks: acc.tasks,
                longest_ms: acc.longest_ms,
                main_surface,
            }
        })
        .collect();
    plugins.sort_by(|a, b| b.blocking_ms.total_cmp(&a.blocking_ms));
    let unattributed_ms = (st.blocking_ms - st.attributed_ms).max(0.0);
    HealthSample {
        at: now,
        rss_bytes,
        fps,
        p95_ms: (st.frame_count > 0).then_some(p95),
        worst_ms: st.worst_frame_ms,
        stalls: st.stalls,
        long_frames: st.long_frames,
        blocking_ms: st.blocking_ms,
        causes: CauseSnapshot {
            plugins,
            unattributed_ms,
            overwritten: st.overwritten_spans,
        },
    }
}

pub(crate) fn set_slow_threshold_ms(ms: u64) {
    let mut st = lock();
    st.slow_threshold_ms = ms.clamp(4, 250);
}

pub(crate) fn slow_threshold_ms() -> u64 {
    lock().slow_threshold_ms
}

pub(crate) fn reset_stats() {
    lock().reset_all();
}

pub(crate) fn reset_health() {
    lock().reset_health();
}

fn compute_memory_trend(samples: &VecDeque<HealthSample>) -> Option<MemoryTrend> {
    let mut buckets: BTreeMap<u64, (u64, usize)> = BTreeMap::new();
    let origin = samples.front()?.at;
    for sample in samples {
        let Some(rss) = sample.rss_bytes else {
            continue;
        };
        let minute = sample.at.saturating_duration_since(origin).as_secs() / 60;
        let entry = buckets.entry(minute).or_insert((u64::MAX, 0));
        entry.0 = entry.0.min(rss);
        entry.1 += 1;
    }
    let complete: Vec<(u64, u64)> = buckets
        .into_iter()
        .filter(|(_, (_, count))| *count >= 10)
        .map(|(min, (floor, _))| (min, floor))
        .collect();
    if complete.len() < 5 {
        return None;
    }
    let recent = &complete[complete.len() - 5..];
    if recent[4].0 - recent[0].0 != 4 {
        return None;
    }
    let first = recent[0].1;
    let last = recent[4].1;
    let growth = last as i64 - first as i64;
    let rising = recent.windows(2).all(|w| w[1].1 > w[0].1);
    let threshold = (16 * 1024 * 1024).max(first / 20) as i64;
    let elevated = growth > threshold;
    Some(MemoryTrend {
        growth_bytes: growth,
        per_minute_bytes: growth as f64 / 4.0,
        elevated,
        suspected: rising && elevated,
    })
}

fn per_minute(value: f64, elapsed_ms: f64) -> f64 {
    value * 60_000.0 / elapsed_ms.max(MIN_COLLECTION_MS)
}

fn compute_impact(stat: &PluginStat, elapsed_ms: f64, slow_threshold_ms: u64) -> f64 {
    let total_ms = stat.total_us as f64 / 1000.0;
    let max_ms = stat.max_us as f64 / 1000.0;
    let mem_growth = stat.mem_growth() as f64;
    let resources = stat.resources() as f64;
    per_minute(total_ms, elapsed_ms)
        + max_ms * 2.0
        + per_minute(stat.slow_calls as f64, elapsed_ms) * slow_threshold_ms as f64
        + per_minute(mem_growth, elapsed_ms) / 65_536.0
        + per_minute(stat.errors as f64, elapsed_ms) * 100.0
        + stat.timers as f64 * 120.0
        + stat.tasks as f64 * 8.0
        + stat.listeners as f64 * 5.0
        + resources
}

pub(crate) fn snapshot(show_disabled: bool, sort_by: SortBy) -> Snapshot {
    let all_plugins = crate::plugins::DEFS;
    let plugin_state = crate::plugins::snapshot();
    let current_rss_bytes = crate::mem_report::private_working_set();
    let st = lock();
    let elapsed_ms = st.started_at.elapsed().as_secs_f64() * 1000.0;
    let slow_threshold_ms = st.slow_threshold_ms;
    let mut rows_map: HashMap<String, DiagnosticsRow> = HashMap::new();

    let build_row = |name: String, enabled: bool, stat: &PluginStat| -> DiagnosticsRow {
        let mut surfaces: Vec<(String, SurfaceStat)> = stat
            .surfaces
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        surfaces.sort_by(|a, b| b.1.total_us.cmp(&a.1.total_us));
        let hot_surface = surfaces
            .first()
            .map(|(k, _)| k.clone())
            .unwrap_or_else(|| "No samples".to_owned());
        DiagnosticsRow {
            name,
            enabled,
            impact: compute_impact(stat, elapsed_ms, slow_threshold_ms),
            total_ms: stat.total_us as f64 / 1000.0,
            max_ms: stat.max_us as f64 / 1000.0,
            calls: stat.calls,
            slow_calls: stat.slow_calls,
            errors: stat.errors,
            mem_growth_bytes: stat.mem_growth(),
            last_mem_delta_bytes: stat.last_mem_delta,
            timers: stat.timers,
            listeners: stat.listeners,
            tasks: stat.tasks,
            resources: stat.resources(),
            hot_surface,
            surfaces,
        }
    };

    for (name, stat) in &st.stats {
        let enabled = plugin_state.enabled(name);
        if !show_disabled && !enabled {
            continue;
        }
        rows_map.insert(name.clone(), build_row(name.clone(), enabled, stat));
    }

    for meta in all_plugins {
        let enabled = plugin_state.enabled(meta.id);
        if !show_disabled && !enabled {
            continue;
        }
        if rows_map.contains_key(meta.id) {
            continue;
        }
        rows_map.insert(
            meta.id.to_owned(),
            build_row(meta.id.to_owned(), enabled, &PluginStat::default()),
        );
    }

    let mut rows: Vec<DiagnosticsRow> = rows_map.into_values().collect();
    rows.sort_by(|a, b| match sort_by {
        SortBy::Cpu => b.total_ms.total_cmp(&a.total_ms),
        SortBy::Memory => b.mem_growth_bytes.cmp(&a.mem_growth_bytes),
        SortBy::Calls => b.calls.cmp(&a.calls),
        SortBy::Resources => b.resources.cmp(&a.resources),
        SortBy::Impact => b.impact.total_cmp(&a.impact),
    });

    let measured_plugins = rows
        .iter()
        .filter(|r| r.calls > 0 || r.resources > 0 || r.errors > 0)
        .count();
    let total_cpu_ms = rows.iter().map(|r| r.total_ms).sum();
    let total_mem_growth_bytes = rows.iter().map(|r| r.mem_growth_bytes).sum();
    let active_resources = rows.iter().map(|r| r.resources).sum();
    let health_samples: Vec<HealthSample> = st.health_samples.iter().cloned().collect();
    let memory_trend = compute_memory_trend(&st.health_samples);

    Snapshot {
        elapsed_ms,
        slow_threshold_ms,
        current_rss_bytes,
        total_cpu_ms,
        total_mem_growth_bytes,
        active_resources,
        measured_plugins,
        rows,
        health_samples,
        memory_trend,
    }
}

pub(crate) fn impact_reasons(
    row: &DiagnosticsRow,
    elapsed_ms: f64,
    slow_threshold_ms: u64,
) -> Vec<ImpactReason> {
    let mut reasons = Vec::new();
    let cpu_per_min = per_minute(row.total_ms, elapsed_ms);
    let slow_per_min = per_minute(row.slow_calls as f64, elapsed_ms);
    let errors_per_min = per_minute(row.errors as f64, elapsed_ms);

    if cpu_per_min >= 1000.0 {
        reasons.push(ImpactReason {
            label: "High CPU",
            value: format!("{}/min", format_ms(cpu_per_min)),
            description: "Measured native hooks consistently spend substantial UI-thread time.",
            level: ImpactLevel::High,
        });
    } else if cpu_per_min >= 200.0 {
        reasons.push(ImpactReason {
            label: "Noticeable CPU",
            value: format!("{}/min", format_ms(cpu_per_min)),
            description: "Callback rate is high enough to monitor during normal use.",
            level: ImpactLevel::Medium,
        });
    }

    if row.max_ms >= 50.0 {
        reasons.push(ImpactReason {
            label: "Slow spike",
            value: format_ms(row.max_ms),
            description: "A single hook call exceeded 50 ms and may cause a visible stutter.",
            level: ImpactLevel::High,
        });
    } else if row.max_ms >= slow_threshold_ms as f64 {
        reasons.push(ImpactReason {
            label: "Spike over threshold",
            value: format_ms(row.max_ms),
            description: "At least one call exceeded the slow-call threshold.",
            level: ImpactLevel::Medium,
        });
    }

    if slow_per_min >= 10.0 {
        reasons.push(ImpactReason {
            label: "Many slow calls",
            value: format!("{:.1}/min", slow_per_min),
            description: "Slow calls repeat frequently enough to affect responsiveness.",
            level: ImpactLevel::High,
        });
    } else if slow_per_min >= 1.0 {
        reasons.push(ImpactReason {
            label: "Slow calls",
            value: format!("{:.1}/min", slow_per_min),
            description: "Some calls ran slower than the configured threshold.",
            level: ImpactLevel::Medium,
        });
    }

    if errors_per_min >= 5.0 {
        reasons.push(ImpactReason {
            label: "Repeated errors",
            value: format!("{:.1}/min", errors_per_min),
            description: "Measured hooks failed repeatedly.",
            level: ImpactLevel::High,
        });
    } else if errors_per_min >= 0.5 {
        reasons.push(ImpactReason {
            label: "Hook errors",
            value: format!("{:.1}/min", errors_per_min),
            description: "At least one measured hook reported an error.",
            level: ImpactLevel::Medium,
        });
    }

    if row.timers > 0 {
        reasons.push(ImpactReason {
            label: "Active timers",
            value: row.timers.to_string(),
            description: "Timers keep firing periodically while this module is enabled.",
            level: if row.timers >= 3 {
                ImpactLevel::High
            } else {
                ImpactLevel::Medium
            },
        });
    }

    if row.tasks > 0 {
        reasons.push(ImpactReason {
            label: "Background tasks",
            value: row.tasks.to_string(),
            description: "Asynchronous tasks are currently running for this module.",
            level: ImpactLevel::Low,
        });
    }

    if row.listeners > 0 {
        reasons.push(ImpactReason {
            label: "Active listeners",
            value: row.listeners.to_string(),
            description: "Runtime listeners are registered for this module.",
            level: if row.listeners >= 20 {
                ImpactLevel::High
            } else {
                ImpactLevel::Low
            },
        });
    }

    if reasons.is_empty() && row.impact > 0.0 {
        reasons.push(ImpactReason {
            label: "Low impact",
            value: format!("{:.0}", row.impact),
            description: "Measured samples exist, with no high-risk signals.",
            level: ImpactLevel::Low,
        });
    }

    reasons
}

pub(crate) fn build_impact_items(snap: &Snapshot) -> Vec<ImpactItem> {
    let mut items: Vec<ImpactItem> = snap
        .rows
        .iter()
        .filter(|r| r.enabled && r.impact > 0.0)
        .map(|row| {
            let reasons = impact_reasons(row, snap.elapsed_ms, snap.slow_threshold_ms);
            let high_count = reasons
                .iter()
                .filter(|r| r.level == ImpactLevel::High)
                .count();
            let (should_disable, recommendation) = if row.impact >= 2000.0 || high_count >= 2 {
                (
                    true,
                    "Temporarily disabling this plugin is recommended to compare client smoothness.",
                )
            } else if row.impact >= 500.0 || high_count == 1 {
                (
                    false,
                    "Worth watching. Disable only if you notice lag during related actions.",
                )
            } else {
                (false, "Disabling it does not appear necessary right now.")
            };
            let summary = reasons
                .first()
                .map(|r| r.description)
                .unwrap_or("Runtime samples have been collected for this plugin.");
            ImpactItem {
                row: row.clone(),
                reasons,
                recommendation,
                should_disable,
                summary,
            }
        })
        .collect();
    items.sort_by(|a, b| b.row.impact.total_cmp(&a.row.impact));
    items
}

pub(crate) fn format_ms(ms: f64) -> String {
    if ms >= 1000.0 {
        format!("{:.2}s", ms / 1000.0)
    } else if ms >= 10.0 {
        format!("{ms:.0}ms")
    } else {
        format!("{ms:.1}ms")
    }
}

pub(crate) fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    } else if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

pub(crate) fn format_signed_bytes(bytes: i64) -> String {
    if bytes < 0 {
        format!("-{}", format_bytes(bytes.unsigned_abs()))
    } else {
        format_bytes(bytes as u64)
    }
}

pub(crate) fn format_percent(part: f64, total: f64) -> String {
    if part <= 0.0 {
        return "0%".to_owned();
    }
    if total <= 0.0 {
        return "N/A".to_owned();
    }
    let pct = part / total * 100.0;
    if pct < 0.1 {
        "<0.1%".to_owned()
    } else if pct >= 100.0 {
        format!("{pct:.0}%")
    } else if pct >= 10.0 {
        format!("{pct:.1}%")
    } else {
        format!("{pct:.2}%")
    }
}

pub(crate) fn format_diagnostics_report(snap: &Snapshot) -> String {
    let mut lines = vec![
        "DDRT Client Diagnostics".to_owned(),
        format!("Collected for {}", format_ms(snap.elapsed_ms)),
        format!(
            "Process RAM: {}",
            snap.current_rss_bytes
                .map(format_bytes)
                .unwrap_or_else(|| "Unavailable".to_owned())
        ),
        String::new(),
        "Plugin | Impact | CPU | Calls | Slow | Errors | Resources | Hot surface | Max".to_owned(),
    ];
    for row in snap.rows.iter().take(30) {
        lines.push(format!(
            "{} | {:.0} | {} | {} | {} | {} | {} | {} | {}",
            row.name,
            row.impact,
            format_ms(row.total_ms),
            row.calls,
            row.slow_calls,
            row.errors,
            row.resources,
            row.hot_surface,
            format_ms(row.max_ms)
        ));
    }
    lines.join("\n")
}

pub(crate) fn format_impact_report(snap: &Snapshot, items: &[ImpactItem]) -> String {
    let mut lines = vec![
        "DDRT Impact Analysis".to_owned(),
        format!("Collected for {}", format_ms(snap.elapsed_ms)),
        String::new(),
        "Plugin | Impact | Recommendation | Signals | Hot surface".to_owned(),
    ];
    for item in items {
        let signals = if item.reasons.is_empty() {
            "No signals".to_owned()
        } else {
            item.reasons
                .iter()
                .map(|r| format!("{}: {}", r.label, r.value))
                .collect::<Vec<_>>()
                .join(", ")
        };
        lines.push(format!(
            "{} | {:.0} | {} | {} | {}",
            item.row.name, item.row.impact, item.recommendation, signals, item.row.hot_surface
        ));
    }
    lines.join("\n")
}

pub(crate) fn format_monitor_report(snap: &Snapshot, selected: &DiagnosticsRow) -> String {
    let mut lines = vec![
        "DDRT Plugin Monitor".to_owned(),
        format!("Collected for {}", format_ms(snap.elapsed_ms)),
        format!("Plugin: {}", selected.name),
        format!(
            "Status: {}",
            if selected.enabled {
                "Enabled"
            } else {
                "Disabled"
            }
        ),
        String::new(),
        "Metric | Value".to_owned(),
        format!("Impact | {:.0}", selected.impact),
        format!(
            "Extra CPU | {}",
            format_percent(selected.total_ms, snap.elapsed_ms)
        ),
        format!(
            "CPU share | {}",
            format_percent(selected.total_ms, snap.total_cpu_ms)
        ),
        format!(
            "Max call | {}",
            format_ms(selected.max_ms)
        ),
        format!("Slow calls | {}", selected.slow_calls),
        format!("Errors | {}", selected.errors),
        format!("Resources | {}", selected.resources),
        String::new(),
        "Most expensive surfaces".to_owned(),
    ];
    if selected.surfaces.is_empty() {
        lines.push("No measured surface yet.".to_owned());
    } else {
        for (surface, stat) in selected.surfaces.iter().take(6) {
            lines.push(format!(
                "{surface} | {} | {} calls | {} max",
                format_ms(stat.total_us as f64 / 1000.0),
                stat.calls,
                format_ms(stat.max_us as f64 / 1000.0)
            ));
        }
    }
    lines.join("\n")
}

pub(crate) fn format_health_report(snap: &Snapshot) -> String {
    let mut lines = vec![
        "DDRT Client Health".to_owned(),
        format!("Samples: {}", snap.health_samples.len()),
        format!(
            "Process RAM: {}",
            snap.current_rss_bytes
                .map(format_bytes)
                .unwrap_or_else(|| "Unavailable".to_owned())
        ),
        String::new(),
        "Age(s) | RAM | FPS | P95(ms) | Worst(ms) | Stutters | Blocking(ms)".to_owned(),
    ];
    let now = Instant::now();
    for sample in snap.health_samples.iter().rev().take(20) {
        let age = now.saturating_duration_since(sample.at).as_secs();
        lines.push(format!(
            "{age} | {} | {} | {} | {:.1} | {} | {:.1}",
            sample
                .rss_bytes
                .map(format_bytes)
                .unwrap_or_else(|| "N/A".to_owned()),
            sample
                .fps
                .map(|f| format!("{f:.1}"))
                .unwrap_or_else(|| "Collecting".to_owned()),
            sample
                .p95_ms
                .map(|p| format!("{p:.1}"))
                .unwrap_or_else(|| "Collecting".to_owned()),
            sample.worst_ms,
            sample.stalls,
            sample.blocking_ms
        ));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_hooks_resources_and_builds_reports() {
        reset_stats();
        let t0 = Instant::now();
        record_hook_span("TestDiagPlugin", "render", t0, t0 + Duration::from_millis(22), false);
        set_resources("TestDiagPlugin", 1, 2, 0);
        let snap = snapshot(true, SortBy::Impact);
        let row = snap
            .rows
            .iter()
            .find(|r| r.name == "TestDiagPlugin")
            .expect("row present");
        assert_eq!(row.calls, 1);
        assert_eq!(row.slow_calls, 1);
        assert_eq!(row.resources, 3);
        assert_eq!(row.hot_surface, "render");
        let report = format_diagnostics_report(&snap);
        assert!(report.contains("TestDiagPlugin"));
        reset_stats();
    }
}
