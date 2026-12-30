use serde::{Deserialize, Serialize};

use crate::timebase::{PPQ, Tick, TimeSignature};

pub const MIN_PIXELS_PER_TICK: f64 = 0.002;
pub const MAX_PIXELS_PER_TICK: f64 = 4.0;
pub const DEFAULT_MIN_GRID_SPACING_PX: f64 = 14.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridDivision {
    Bars2,
    Bar1,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    SixtyFourth,
}

impl GridDivision {
    pub const ALL: [Self; 8] = [
        Self::Bars2,
        Self::Bar1,
        Self::Half,
        Self::Quarter,
        Self::Eighth,
        Self::Sixteenth,
        Self::ThirtySecond,
        Self::SixtyFourth,
    ];

    pub const fn ticks(self, time_sig: TimeSignature, triplet: bool) -> u64 {
        let bar_ticks = time_sig.ticks_per_bar();
        let base = match self {
            Self::Bars2 => bar_ticks.saturating_mul(2),
            Self::Bar1 => bar_ticks,
            Self::Half => PPQ * 2,
            Self::Quarter => PPQ,
            Self::Eighth => PPQ / 2,
            Self::Sixteenth => PPQ / 4,
            Self::ThirtySecond => PPQ / 8,
            Self::SixtyFourth => PPQ / 16,
        };
        if triplet && !matches!(self, Self::Bars2 | Self::Bar1) {
            (base * 2) / 3
        } else {
            base
        }
    }

    pub const fn label_zh(self, triplet: bool) -> &'static str {
        match (self, triplet) {
            (Self::Bars2, _) => "2 小节",
            (Self::Bar1, _) => "1 小节",
            (Self::Half, false) => "1/2 拍网",
            (Self::Half, true) => "1/2 三连音",
            (Self::Quarter, false) => "1/4 拍",
            (Self::Quarter, true) => "1/4 三连音",
            (Self::Eighth, false) => "1/8 拍",
            (Self::Eighth, true) => "1/8 三连音",
            (Self::Sixteenth, false) => "1/16 拍",
            (Self::Sixteenth, true) => "1/16 三连音",
            (Self::ThirtySecond, false) => "1/32 拍",
            (Self::ThirtySecond, true) => "1/32 三连音",
            (Self::SixtyFourth, false) => "1/64 拍",
            (Self::SixtyFourth, true) => "1/64 三连音",
        }
    }

    pub const fn short_label(self, triplet: bool) -> &'static str {
        match (self, triplet) {
            (Self::Bars2, _) => "2小节",
            (Self::Bar1, _) => "1小节",
            (Self::Half, false) => "1/2",
            (Self::Half, true) => "1/2T",
            (Self::Quarter, false) => "1/4",
            (Self::Quarter, true) => "1/4T",
            (Self::Eighth, false) => "1/8",
            (Self::Eighth, true) => "1/8T",
            (Self::Sixteenth, false) => "1/16",
            (Self::Sixteenth, true) => "1/16T",
            (Self::ThirtySecond, false) => "1/32",
            (Self::ThirtySecond, true) => "1/32T",
            (Self::SixtyFourth, false) => "1/64",
            (Self::SixtyFourth, true) => "1/64T",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdaptiveDensityPreset {
    UltraWide,
    Wide,
    #[default]
    Standard,
    Fine,
    UltraFine,
}

impl AdaptiveDensityPreset {
    pub const ALL: [Self; 5] = [
        Self::UltraWide,
        Self::Wide,
        Self::Standard,
        Self::Fine,
        Self::UltraFine,
    ];

    pub const fn min_spacing_px(self) -> f64 {
        match self {
            Self::UltraWide => 48.0,
            Self::Wide => 32.0,
            Self::Standard => 22.0,
            Self::Fine => 16.0,
            Self::UltraFine => DEFAULT_MIN_GRID_SPACING_PX,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::UltraWide => "极宽",
            Self::Wide => "宽",
            Self::Standard => "标准",
            Self::Fine => "细",
            Self::UltraFine => "极细",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridMode {
    Adaptive(AdaptiveDensityPreset),
    Fixed(GridDivision),
}

impl Default for GridMode {
    fn default() -> Self {
        Self::Adaptive(AdaptiveDensityPreset::Standard)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SnapMode {
    #[default]
    Absolute,
    Relative,
    Off,
}

impl SnapMode {
    pub const ALL: [Self; 3] = [Self::Absolute, Self::Relative, Self::Off];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Absolute => "绝对吸附",
            Self::Relative => "相对吸附",
            Self::Off => "关闭吸附",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Absolute => Self::Relative,
            Self::Relative => Self::Off,
            Self::Off => Self::Absolute,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AdaptiveGridConfig {
    pub mode: GridMode,
    pub snap_mode: SnapMode,
    pub triplet: bool,
    pub min_readable_px: f64,
}

impl Default for AdaptiveGridConfig {
    fn default() -> Self {
        Self {
            mode: GridMode::Adaptive(AdaptiveDensityPreset::Standard),
            snap_mode: SnapMode::Absolute,
            triplet: false,
            min_readable_px: DEFAULT_MIN_GRID_SPACING_PX,
        }
    }
}

impl AdaptiveGridConfig {
    pub fn effective_min_spacing_px(&self) -> f64 {
        let floor = if self.min_readable_px.is_finite() {
            self.min_readable_px.max(DEFAULT_MIN_GRID_SPACING_PX)
        } else {
            DEFAULT_MIN_GRID_SPACING_PX
        };
        match self.mode {
            GridMode::Adaptive(preset) => floor.max(preset.min_spacing_px()),
            GridMode::Fixed(_) => floor,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ResolvedGrid {
    pub division: GridDivision,
    pub step_ticks: u64,
    pub spacing_px: f64,
    pub triplet: bool,
    pub is_adaptive: bool,
}

pub fn clamp_pixels_per_tick(pixels_per_tick: f64) -> f64 {
    if pixels_per_tick.is_finite() {
        pixels_per_tick.clamp(MIN_PIXELS_PER_TICK, MAX_PIXELS_PER_TICK)
    } else {
        MIN_PIXELS_PER_TICK
    }
}

pub fn compute_adaptive_grid(
    pixels_per_tick: f64,
    time_sig: TimeSignature,
    config: &AdaptiveGridConfig,
) -> ResolvedGrid {
    let ppt = clamp_pixels_per_tick(pixels_per_tick);
    match config.mode {
        GridMode::Fixed(division) => {
            let step_ticks = division.ticks(time_sig, config.triplet).max(1);
            ResolvedGrid {
                division,
                step_ticks,
                spacing_px: (step_ticks as f64) * ppt,
                triplet: config.triplet,
                is_adaptive: false,
            }
        }
        GridMode::Adaptive(_) => {
            let min_px = config.effective_min_spacing_px();
            let mut chosen = GridDivision::Bars2;
            let mut chosen_ticks = chosen.ticks(time_sig, config.triplet).max(1);
            let mut chosen_spacing = (chosen_ticks as f64) * ppt;

            for division in GridDivision::ALL {
                let ticks = division.ticks(time_sig, config.triplet).max(1);
                let spacing = (ticks as f64) * ppt;
                if spacing >= min_px {
                    chosen = division;
                    chosen_ticks = ticks;
                    chosen_spacing = spacing;
                }
            }

            ResolvedGrid {
                division: chosen,
                step_ticks: chosen_ticks,
                spacing_px: chosen_spacing,
                triplet: config.triplet,
                is_adaptive: true,
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapEvalResult {
    pub snapped_tick: Tick,
    pub delta_ticks: i64,
    pub preserved_offset_ticks: i64,
    pub bypassed: bool,
}

fn round_div_nearest_u64(value: u64, step: u64) -> u64 {
    if step == 0 {
        return value;
    }
    let rem = value % step;
    let base = value - rem;
    if rem.saturating_mul(2) >= step {
        base.saturating_add(step)
    } else {
        base
    }
}

fn round_div_nearest_i128(value: i128, step: i128) -> i128 {
    if step <= 0 {
        return value;
    }
    if value >= 0 {
        let rem = value % step;
        let base = value - rem;
        if rem * 2 >= step { base + step } else { base }
    } else {
        let abs_val = -value;
        let rem = abs_val % step;
        let base = abs_val - rem;
        if rem * 2 >= step {
            -(base + step)
        } else {
            -base
        }
    }
}

pub fn evaluate_snap(
    origin_tick: Tick,
    target_tick: Tick,
    step_ticks: u64,
    snap_mode: SnapMode,
    bypass_snap: bool,
) -> SnapEvalResult {
    let raw_delta = (target_tick.get() as i128) - (origin_tick.get() as i128);
    if bypass_snap || snap_mode == SnapMode::Off || step_ticks == 0 {
        let preserved = if step_ticks > 0 {
            (target_tick.get() % step_ticks) as i64
        } else {
            0
        };
        return SnapEvalResult {
            snapped_tick: target_tick,
            delta_ticks: raw_delta.clamp(i64::MIN as i128, i64::MAX as i128) as i64,
            preserved_offset_ticks: preserved,
            bypassed: true,
        };
    }

    match snap_mode {
        SnapMode::Absolute => {
            let snapped = round_div_nearest_u64(target_tick.get(), step_ticks);
            let delta = (snapped as i128) - (origin_tick.get() as i128);
            SnapEvalResult {
                snapped_tick: Tick::new(snapped),
                delta_ticks: delta.clamp(i64::MIN as i128, i64::MAX as i128) as i64,
                preserved_offset_ticks: 0,
                bypassed: false,
            }
        }
        SnapMode::Relative => {
            let step_i128 = step_ticks as i128;
            let origin_offset = (origin_tick.get() % step_ticks) as i64;
            let snapped_delta = round_div_nearest_i128(raw_delta, step_i128);
            let mut candidate = (origin_tick.get() as i128) + snapped_delta;
            if candidate < origin_offset as i128 {
                candidate = origin_offset as i128;
            }
            let snapped_u64 = candidate.clamp(0, u64::MAX as i128) as u64;
            let final_delta = (snapped_u64 as i128) - (origin_tick.get() as i128);
            SnapEvalResult {
                snapped_tick: Tick::new(snapped_u64),
                delta_ticks: final_delta.clamp(i64::MIN as i128, i64::MAX as i128) as i64,
                preserved_offset_ticks: (snapped_u64 % step_ticks) as i64,
                bypassed: false,
            }
        }
        SnapMode::Off => SnapEvalResult {
            snapped_tick: target_tick,
            delta_ticks: raw_delta.clamp(i64::MIN as i128, i64::MAX as i128) as i64,
            preserved_offset_ticks: 0,
            bypassed: true,
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridLineKind {
    Bar,
    Beat,
    Subdivision,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GridLineSpec {
    pub tick: Tick,
    pub x_px: f64,
    pub kind: GridLineKind,
    pub bar_number: u64,
    pub beat_number: u8,
}

pub fn generate_visible_grid_lines(
    scroll_x_ticks: f64,
    viewport_width_px: f64,
    pixels_per_tick: f64,
    time_sig: TimeSignature,
    resolved: &ResolvedGrid,
) -> Vec<GridLineSpec> {
    let width = viewport_width_px.max(0.0);
    if width <= 0.0 || resolved.step_ticks == 0 {
        return Vec::new();
    }
    let ppt = clamp_pixels_per_tick(pixels_per_tick);
    let scroll = if scroll_x_ticks.is_finite() {
        scroll_x_ticks.max(0.0)
    } else {
        0.0
    };
    let step = resolved.step_ticks;
    let first_tick = ((scroll / step as f64).floor() as u64).saturating_mul(step);
    let visible_ticks = (width / ppt).ceil() as u64;
    let end_tick = (scroll as u64)
        .saturating_add(visible_ticks)
        .saturating_add(step);
    let bar_ticks = time_sig.ticks_per_bar().max(1);
    let beat_ticks = time_sig.ticks_per_beat().max(1);

    let mut lines = Vec::new();
    let mut current = first_tick;
    let max_lines = 512usize;
    while current <= end_tick && lines.len() < max_lines {
        let x_px = (current as f64 - scroll) * ppt;
        if x_px >= -1.0 && x_px <= width + 1.0 {
            let kind = if current.is_multiple_of(bar_ticks) {
                GridLineKind::Bar
            } else if current.is_multiple_of(beat_ticks) {
                GridLineKind::Beat
            } else {
                GridLineKind::Subdivision
            };
            let bbt = time_sig.tick_to_bar_beat_tick(Tick::new(current));
            lines.push(GridLineSpec {
                tick: Tick::new(current),
                x_px,
                kind,
                bar_number: bbt.bar,
                beat_number: bbt.beat,
            });
        }
        match current.checked_add(step) {
            Some(next) if next > current => current = next,
            _ => break,
        }
    }
    lines
}
