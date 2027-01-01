use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BeatGridDivision {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    TripletQuarter,
    TripletEighth,
    TripletSixteenth,
    DottedQuarter,
    DottedEighth,
    CustomTicks(u64),
}

impl BeatGridDivision {
    pub fn ticks_per_step(&self, ppq: u32) -> Result<u64, WarpSpecError> {
        if ppq == 0 || ppq > 96_000 {
            return Err(WarpSpecError::InvalidPpq(ppq));
        }
        let p = u64::from(ppq);
        let step = match *self {
            Self::Whole => p.checked_mul(4).ok_or(WarpSpecError::NumericOverflow)?,
            Self::Half => p.checked_mul(2).ok_or(WarpSpecError::NumericOverflow)?,
            Self::Quarter => p,
            Self::Eighth => (p / 2).max(1),
            Self::Sixteenth => (p / 4).max(1),
            Self::ThirtySecond => (p / 8).max(1),
            Self::TripletQuarter => p.checked_mul(2).ok_or(WarpSpecError::NumericOverflow)? / 3,
            Self::TripletEighth => (p / 3).max(1),
            Self::TripletSixteenth => (p / 6).max(1),
            Self::DottedQuarter => p.checked_mul(3).ok_or(WarpSpecError::NumericOverflow)? / 2,
            Self::DottedEighth => p.checked_mul(3).ok_or(WarpSpecError::NumericOverflow)? / 4,
            Self::CustomTicks(ticks) => {
                if ticks == 0 {
                    return Err(WarpSpecError::InvalidDivisionTicks(ticks));
                }
                ticks
            }
        };
        if step == 0 {
            return Err(WarpSpecError::InvalidDivisionTicks(step));
        }
        Ok(step)
    }

    pub fn label_zh(&self) -> &'static str {
        match *self {
            Self::Whole => "全音符",
            Self::Half => "二分音符",
            Self::Quarter => "四分音符",
            Self::Eighth => "八分音符",
            Self::Sixteenth => "十六分音符",
            Self::ThirtySecond => "三十二分音符",
            Self::TripletQuarter => "四分三连音",
            Self::TripletEighth => "八分三连音",
            Self::TripletSixteenth => "十六分三连音",
            Self::DottedQuarter => "附点四分音符",
            Self::DottedEighth => "附点八分音符",
            Self::CustomTicks(_) => "自定义刻度",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GridSnapMode {
    Off,
    Absolute,
    RelativeOffset,
    ElasticMagnetic,
}

impl GridSnapMode {
    pub fn label_zh(&self) -> &'static str {
        match *self {
            Self::Off => "关闭吸附",
            Self::Absolute => "绝对网格吸附",
            Self::RelativeOffset => "相对偏移吸附",
            Self::ElasticMagnetic => "弹性磁吸",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WarpAnchorKind {
    Transient,
    UserPinned,
    Downbeat,
    TempoBoundary,
    MarkerLocked,
}

impl WarpAnchorKind {
    pub fn is_locked(&self) -> bool {
        matches!(*self, Self::TempoBoundary | Self::MarkerLocked)
    }

    pub fn label_zh(&self) -> &'static str {
        match *self {
            Self::Transient => "瞬态锚点",
            Self::UserPinned => "手动固定锚点",
            Self::Downbeat => "强拍锚点",
            Self::TempoBoundary => "速度边界锚点",
            Self::MarkerLocked => "标记锁定锚点",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElasticWarpPolicy {
    pub snap_strength_bps: u16,
    pub magnetic_radius_ticks: u64,
    pub pull_curve_bps: u16,
    pub min_anchor_gap_ticks: u64,
    pub min_anchor_gap_frames: u64,
    pub min_stretch_ratio_bps: u32,
    pub max_stretch_ratio_bps: u32,
    pub preserve_locked_anchors: bool,
}

impl Default for ElasticWarpPolicy {
    fn default() -> Self {
        Self {
            snap_strength_bps: 8_000,
            magnetic_radius_ticks: 180,
            pull_curve_bps: 6_000,
            min_anchor_gap_ticks: 120,
            min_anchor_gap_frames: 64,
            min_stretch_ratio_bps: 2_500,
            max_stretch_ratio_bps: 40_000,
            preserve_locked_anchors: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BeatGridConfig {
    pub ppq: u32,
    pub sample_rate_hz: u32,
    pub base_tempo_milli_bpm: u32,
    pub beats_per_bar: u8,
    pub division: BeatGridDivision,
    pub snap_mode: GridSnapMode,
    pub grid_offset_ticks: i64,
}

impl Default for BeatGridConfig {
    fn default() -> Self {
        Self {
            ppq: 960,
            sample_rate_hz: 48_000,
            base_tempo_milli_bpm: 120_000,
            beats_per_bar: 4,
            division: BeatGridDivision::Sixteenth,
            snap_mode: GridSnapMode::ElasticMagnetic,
            grid_offset_ticks: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WarpAnchor {
    pub id: u64,
    pub tick: u64,
    pub frame: u64,
    pub kind: WarpAnchorKind,
    pub locked: bool,
    pub label: String,
}

impl WarpAnchor {
    pub fn effective_locked(&self) -> bool {
        self.locked || self.kind.is_locked()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WarpSegment {
    pub start_anchor_id: u64,
    pub end_anchor_id: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_frame: u64,
    pub end_frame: u64,
    pub derived_tempo_milli_bpm: u32,
    pub stretch_ratio_bps: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapCandidate {
    pub grid_tick: u64,
    pub distance_ticks: u64,
    pub pull_weight_bps: u16,
    pub is_downbeat: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapResult {
    pub input_tick: u64,
    pub snapped_tick: u64,
    pub delta_ticks: i64,
    pub applied_mode: GridSnapMode,
    pub engaged: bool,
    pub candidate: Option<SnapCandidate>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WarpTimelinePlan {
    pub config: BeatGridConfig,
    pub policy: ElasticWarpPolicy,
    pub anchors: Vec<WarpAnchor>,
    pub segments: Vec<WarpSegment>,
    pub kind_counts: BTreeMap<String, usize>,
    pub digest_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WarpSpecError {
    InvalidPpq(u32),
    InvalidSampleRate(u32),
    InvalidTempo(u32),
    InvalidBeatsPerBar(u8),
    InvalidDivisionTicks(u64),
    InvalidSnapStrength(u16),
    InvalidPullCurve(u16),
    InvalidMagneticRadius(u64),
    InvalidMinGap,
    InvalidStretchBounds {
        min_bps: u32,
        max_bps: u32,
    },
    InvalidAnchorId(u64),
    DuplicateAnchorId(u64),
    AnchorNotFound(u64),
    LockedAnchorMutation(u64),
    InsufficientAnchors(usize),
    NonMonotonicTick {
        anchor_id: u64,
        previous: u64,
        current: u64,
    },
    NonMonotonicFrame {
        anchor_id: u64,
        previous: u64,
        current: u64,
    },
    GapBelowMinimum {
        anchor_id: u64,
        gap: u64,
        minimum: u64,
    },
    StretchRatioOutOfBounds {
        start_anchor_id: u64,
        end_anchor_id: u64,
        ratio_bps: u32,
        min_bps: u32,
        max_bps: u32,
    },
    NumericOverflow,
    NonFiniteValue,
    PositionOutOfRange,
}

impl WarpSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidPpq(v) => format!("无效的每拍刻度值：{v}，允许范围为 1 至 96000"),
            Self::InvalidSampleRate(v) => {
                format!("无效的采样率：{v} Hz，允许范围为 1 至 384000")
            }
            Self::InvalidTempo(v) => {
                format!("无效的速度值：{v} 毫拍每分，允许范围为 1 至 999000")
            }
            Self::InvalidBeatsPerBar(v) => format!("无效的每小节拍数：{v}，允许范围为 1 至 32"),
            Self::InvalidDivisionTicks(v) => format!("无效的网格分度刻度：{v}，必须大于 0"),
            Self::InvalidSnapStrength(v) => {
                format!("无效的吸附强度：{v} 基点，允许范围为 0 至 10000")
            }
            Self::InvalidPullCurve(v) => {
                format!("无效的磁吸曲线系数：{v} 基点，允许范围为 0 至 10000")
            }
            Self::InvalidMagneticRadius(v) => format!("无效的磁吸半径：{v} 刻度，必须大于 0"),
            Self::InvalidMinGap => "最小锚点间隔刻度与帧数必须大于 0".to_string(),
            Self::InvalidStretchBounds { min_bps, max_bps } => {
                format!("无效的伸缩倍率范围：最小 {min_bps} 基点，最大 {max_bps} 基点")
            }
            Self::InvalidAnchorId(id) => format!("无效的锚点编号：{id}，必须大于 0"),
            Self::DuplicateAnchorId(id) => format!("存在重复的锚点编号：{id}"),
            Self::AnchorNotFound(id) => format!("未找到指定锚点：{id}"),
            Self::LockedAnchorMutation(id) => format!("锚点 {id} 处于锁定状态，禁止修改或移除"),
            Self::InsufficientAnchors(count) => {
                format!("锚点数量不足：当前 {count} 个，至少需要 2 个")
            }
            Self::NonMonotonicTick {
                anchor_id,
                previous,
                current,
            } => {
                format!("锚点 {anchor_id} 的刻度未严格递增：前值为 {previous}，当前值为 {current}")
            }
            Self::NonMonotonicFrame {
                anchor_id,
                previous,
                current,
            } => format!(
                "锚点 {anchor_id} 的帧位置未严格递增：前值为 {previous}，当前值为 {current}"
            ),
            Self::GapBelowMinimum {
                anchor_id,
                gap,
                minimum,
            } => format!("锚点 {anchor_id} 与前驱间隔过小：当前 {gap}，最小要求 {minimum}"),
            Self::StretchRatioOutOfBounds {
                start_anchor_id,
                end_anchor_id,
                ratio_bps,
                min_bps,
                max_bps,
            } => format!(
                "区间 {start_anchor_id}->{end_anchor_id} 的伸缩倍率 {ratio_bps} 基点超出允许范围 [{min_bps}, {max_bps}]"
            ),
            Self::NumericOverflow => "数值计算发生溢出".to_string(),
            Self::NonFiniteValue => "输入浮点数值不是有限数".to_string(),
            Self::PositionOutOfRange => "查询位置超出变速锚点区间范围".to_string(),
        }
    }
}

impl fmt::Display for WarpSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for WarpSpecError {}

pub fn validate_grid_config(config: &BeatGridConfig) -> Result<(), WarpSpecError> {
    if config.ppq == 0 || config.ppq > 96_000 {
        return Err(WarpSpecError::InvalidPpq(config.ppq));
    }
    if config.sample_rate_hz == 0 || config.sample_rate_hz > 384_000 {
        return Err(WarpSpecError::InvalidSampleRate(config.sample_rate_hz));
    }
    if config.base_tempo_milli_bpm == 0 || config.base_tempo_milli_bpm > 999_000 {
        return Err(WarpSpecError::InvalidTempo(config.base_tempo_milli_bpm));
    }
    if config.beats_per_bar == 0 || config.beats_per_bar > 32 {
        return Err(WarpSpecError::InvalidBeatsPerBar(config.beats_per_bar));
    }
    let _ = config.division.ticks_per_step(config.ppq)?;
    Ok(())
}

pub fn validate_warp_policy(policy: &ElasticWarpPolicy) -> Result<(), WarpSpecError> {
    if policy.snap_strength_bps > 10_000 {
        return Err(WarpSpecError::InvalidSnapStrength(policy.snap_strength_bps));
    }
    if policy.pull_curve_bps > 10_000 {
        return Err(WarpSpecError::InvalidPullCurve(policy.pull_curve_bps));
    }
    if policy.magnetic_radius_ticks == 0 {
        return Err(WarpSpecError::InvalidMagneticRadius(
            policy.magnetic_radius_ticks,
        ));
    }
    if policy.min_anchor_gap_ticks == 0 || policy.min_anchor_gap_frames == 0 {
        return Err(WarpSpecError::InvalidMinGap);
    }
    if policy.min_stretch_ratio_bps == 0
        || policy.max_stretch_ratio_bps < policy.min_stretch_ratio_bps
    {
        return Err(WarpSpecError::InvalidStretchBounds {
            min_bps: policy.min_stretch_ratio_bps,
            max_bps: policy.max_stretch_ratio_bps,
        });
    }
    Ok(())
}

pub fn ticks_per_bar(config: &BeatGridConfig) -> Result<u64, WarpSpecError> {
    validate_grid_config(config)?;
    u64::from(config.ppq)
        .checked_mul(u64::from(config.beats_per_bar))
        .ok_or(WarpSpecError::NumericOverflow)
}

pub fn ticks_to_frames_at_tempo(
    ticks: u64,
    ppq: u32,
    sample_rate_hz: u32,
    tempo_milli_bpm: u32,
) -> Result<u64, WarpSpecError> {
    if ppq == 0 || ppq > 96_000 {
        return Err(WarpSpecError::InvalidPpq(ppq));
    }
    if sample_rate_hz == 0 || sample_rate_hz > 384_000 {
        return Err(WarpSpecError::InvalidSampleRate(sample_rate_hz));
    }
    if tempo_milli_bpm == 0 || tempo_milli_bpm > 999_000 {
        return Err(WarpSpecError::InvalidTempo(tempo_milli_bpm));
    }
    let numer = u128::from(ticks)
        .checked_mul(u128::from(sample_rate_hz))
        .and_then(|v| v.checked_mul(60_000))
        .ok_or(WarpSpecError::NumericOverflow)?;
    let denom = u128::from(ppq)
        .checked_mul(u128::from(tempo_milli_bpm))
        .ok_or(WarpSpecError::NumericOverflow)?;
    let rounded = (numer
        .checked_add(denom / 2)
        .ok_or(WarpSpecError::NumericOverflow)?)
        / denom;
    u64::try_from(rounded).map_err(|_| WarpSpecError::NumericOverflow)
}

pub fn frames_to_ticks_at_tempo(
    frames: u64,
    ppq: u32,
    sample_rate_hz: u32,
    tempo_milli_bpm: u32,
) -> Result<u64, WarpSpecError> {
    if ppq == 0 || ppq > 96_000 {
        return Err(WarpSpecError::InvalidPpq(ppq));
    }
    if sample_rate_hz == 0 || sample_rate_hz > 384_000 {
        return Err(WarpSpecError::InvalidSampleRate(sample_rate_hz));
    }
    if tempo_milli_bpm == 0 || tempo_milli_bpm > 999_000 {
        return Err(WarpSpecError::InvalidTempo(tempo_milli_bpm));
    }
    let numer = u128::from(frames)
        .checked_mul(u128::from(ppq))
        .and_then(|v| v.checked_mul(u128::from(tempo_milli_bpm)))
        .ok_or(WarpSpecError::NumericOverflow)?;
    let denom = u128::from(sample_rate_hz)
        .checked_mul(60_000)
        .ok_or(WarpSpecError::NumericOverflow)?;
    let rounded = (numer
        .checked_add(denom / 2)
        .ok_or(WarpSpecError::NumericOverflow)?)
        / denom;
    u64::try_from(rounded).map_err(|_| WarpSpecError::NumericOverflow)
}

pub fn ticks_to_beats_f64(ticks: u64, ppq: u32) -> Result<f64, WarpSpecError> {
    if ppq == 0 || ppq > 96_000 {
        return Err(WarpSpecError::InvalidPpq(ppq));
    }
    let beats = (ticks as f64) / f64::from(ppq);
    if !beats.is_finite() {
        return Err(WarpSpecError::NonFiniteValue);
    }
    Ok(beats)
}

pub fn beats_to_ticks_f64(beats: f64, ppq: u32) -> Result<u64, WarpSpecError> {
    if ppq == 0 || ppq > 96_000 {
        return Err(WarpSpecError::InvalidPpq(ppq));
    }
    if !beats.is_finite() || beats < 0.0 {
        return Err(WarpSpecError::NonFiniteValue);
    }
    let raw = (beats * f64::from(ppq)).round();
    if !raw.is_finite() || raw > (u64::MAX as f64) {
        return Err(WarpSpecError::NumericOverflow);
    }
    Ok(raw as u64)
}

pub fn nearest_grid_tick(
    input_tick: u64,
    config: &BeatGridConfig,
) -> Result<(u64, u64, bool), WarpSpecError> {
    validate_grid_config(config)?;
    let step = config.division.ticks_per_step(config.ppq)?;
    let bar_ticks = ticks_per_bar(config)?;
    let shifted = i128::from(input_tick)
        .checked_sub(i128::from(config.grid_offset_ticks))
        .ok_or(WarpSpecError::NumericOverflow)?;
    let step_i = i128::from(step);
    let q = shifted.div_euclid(step_i);
    let lower_shifted = q
        .checked_mul(step_i)
        .ok_or(WarpSpecError::NumericOverflow)?;
    let upper_shifted = lower_shifted
        .checked_add(step_i)
        .ok_or(WarpSpecError::NumericOverflow)?;
    let lower_raw = lower_shifted
        .checked_add(i128::from(config.grid_offset_ticks))
        .ok_or(WarpSpecError::NumericOverflow)?;
    let upper_raw = upper_shifted
        .checked_add(i128::from(config.grid_offset_ticks))
        .ok_or(WarpSpecError::NumericOverflow)?;
    let lower = u64::try_from(lower_raw.max(0)).map_err(|_| WarpSpecError::NumericOverflow)?;
    let upper = u64::try_from(upper_raw.max(0)).map_err(|_| WarpSpecError::NumericOverflow)?;
    let dist_lower = input_tick.abs_diff(lower);
    let dist_upper = input_tick.abs_diff(upper);
    let (grid_tick, distance) = if dist_lower <= dist_upper {
        (lower, dist_lower)
    } else {
        (upper, dist_upper)
    };
    let rel = i128::from(grid_tick) - i128::from(config.grid_offset_ticks);
    let is_downbeat = rel >= 0 && (rel.rem_euclid(i128::from(bar_ticks)) == 0);
    Ok((grid_tick, distance, is_downbeat))
}

fn compute_elastic_pull_bps(distance_ticks: u64, policy: &ElasticWarpPolicy) -> u16 {
    if distance_ticks > policy.magnetic_radius_ticks || policy.snap_strength_bps == 0 {
        return 0;
    }
    let radius = policy.magnetic_radius_ticks as f64;
    let norm = 1.0 - (distance_ticks as f64 / radius);
    let exponent = 0.5 + (1.0 - f64::from(policy.pull_curve_bps) / 10_000.0) * 1.5;
    let curved = norm.clamp(0.0, 1.0).powf(exponent);
    let combined = curved * (f64::from(policy.snap_strength_bps) / 10_000.0);
    (combined * 10_000.0).round().clamp(0.0, 10_000.0) as u16
}

fn apply_pull(input_tick: u64, target_tick: u64, pull_bps: u16) -> Result<u64, WarpSpecError> {
    if pull_bps == 0 {
        return Ok(input_tick);
    }
    if pull_bps >= 10_000 {
        return Ok(target_tick);
    }
    let diff = i128::from(target_tick) - i128::from(input_tick);
    let delta = (diff * i128::from(pull_bps)) / 10_000;
    let out = i128::from(input_tick)
        .checked_add(delta)
        .ok_or(WarpSpecError::NumericOverflow)?;
    u64::try_from(out.max(0)).map_err(|_| WarpSpecError::NumericOverflow)
}

pub fn snap_tick(
    input_tick: u64,
    relative_anchor_tick: u64,
    config: &BeatGridConfig,
    policy: &ElasticWarpPolicy,
) -> Result<SnapResult, WarpSpecError> {
    validate_grid_config(config)?;
    validate_warp_policy(policy)?;
    let (grid_tick, distance, is_downbeat) = nearest_grid_tick(input_tick, config)?;
    let (snapped_tick, engaged, pull_bps, chosen_grid) = match config.snap_mode {
        GridSnapMode::Off => (input_tick, false, 0, grid_tick),
        GridSnapMode::Absolute => {
            let out = apply_pull(input_tick, grid_tick, policy.snap_strength_bps)?;
            (out, out != input_tick, policy.snap_strength_bps, grid_tick)
        }
        GridSnapMode::RelativeOffset => {
            let step = config.division.ticks_per_step(config.ppq)?;
            let offset_mod = i128::from(relative_anchor_tick)
                .checked_sub(i128::from(config.grid_offset_ticks))
                .ok_or(WarpSpecError::NumericOverflow)?
                .rem_euclid(i128::from(step));
            let mut rel_cfg = *config;
            rel_cfg.grid_offset_ticks = i64::try_from(
                i128::from(config.grid_offset_ticks)
                    .checked_add(offset_mod)
                    .ok_or(WarpSpecError::NumericOverflow)?,
            )
            .map_err(|_| WarpSpecError::NumericOverflow)?;
            let (rel_target, _, _) = nearest_grid_tick(input_tick, &rel_cfg)?;
            let out = apply_pull(input_tick, rel_target, policy.snap_strength_bps)?;
            (out, out != input_tick, policy.snap_strength_bps, rel_target)
        }
        GridSnapMode::ElasticMagnetic => {
            let pull = compute_elastic_pull_bps(distance, policy);
            let out = apply_pull(input_tick, grid_tick, pull)?;
            (out, pull > 0, pull, grid_tick)
        }
    };
    let delta_i128 = i128::from(snapped_tick) - i128::from(input_tick);
    let delta_ticks = i64::try_from(delta_i128).map_err(|_| WarpSpecError::NumericOverflow)?;
    let candidate = if config.snap_mode == GridSnapMode::Off {
        None
    } else {
        Some(SnapCandidate {
            grid_tick: chosen_grid,
            distance_ticks: input_tick.abs_diff(chosen_grid),
            pull_weight_bps: pull_bps,
            is_downbeat,
        })
    };
    Ok(SnapResult {
        input_tick,
        snapped_tick,
        delta_ticks,
        applied_mode: config.snap_mode,
        engaged,
        candidate,
    })
}

pub fn validate_anchors(
    anchors: &[WarpAnchor],
    config: &BeatGridConfig,
    policy: &ElasticWarpPolicy,
) -> Result<Vec<WarpSegment>, WarpSpecError> {
    validate_grid_config(config)?;
    validate_warp_policy(policy)?;
    if anchors.len() < 2 {
        return Err(WarpSpecError::InsufficientAnchors(anchors.len()));
    }
    let mut seen_ids = BTreeSet::new();
    let mut segments = Vec::with_capacity(anchors.len() - 1);
    for (idx, anchor) in anchors.iter().enumerate() {
        if anchor.id == 0 {
            return Err(WarpSpecError::InvalidAnchorId(anchor.id));
        }
        if !seen_ids.insert(anchor.id) {
            return Err(WarpSpecError::DuplicateAnchorId(anchor.id));
        }
        if idx > 0 {
            let prev = &anchors[idx - 1];
            if anchor.tick <= prev.tick {
                return Err(WarpSpecError::NonMonotonicTick {
                    anchor_id: anchor.id,
                    previous: prev.tick,
                    current: anchor.tick,
                });
            }
            if anchor.frame <= prev.frame {
                return Err(WarpSpecError::NonMonotonicFrame {
                    anchor_id: anchor.id,
                    previous: prev.frame,
                    current: anchor.frame,
                });
            }
            let tick_gap = anchor.tick - prev.tick;
            if tick_gap < policy.min_anchor_gap_ticks {
                return Err(WarpSpecError::GapBelowMinimum {
                    anchor_id: anchor.id,
                    gap: tick_gap,
                    minimum: policy.min_anchor_gap_ticks,
                });
            }
            let frame_gap = anchor.frame - prev.frame;
            if frame_gap < policy.min_anchor_gap_frames {
                return Err(WarpSpecError::GapBelowMinimum {
                    anchor_id: anchor.id,
                    gap: frame_gap,
                    minimum: policy.min_anchor_gap_frames,
                });
            }
            let expected_frames = ticks_to_frames_at_tempo(
                tick_gap,
                config.ppq,
                config.sample_rate_hz,
                config.base_tempo_milli_bpm,
            )?;
            if expected_frames == 0 {
                return Err(WarpSpecError::InvalidMinGap);
            }
            let ratio_u128 = (u128::from(frame_gap)
                .checked_mul(10_000)
                .ok_or(WarpSpecError::NumericOverflow)?
                .checked_add(u128::from(expected_frames) / 2)
                .ok_or(WarpSpecError::NumericOverflow)?)
                / u128::from(expected_frames);
            let stretch_ratio_bps =
                u32::try_from(ratio_u128).map_err(|_| WarpSpecError::NumericOverflow)?;
            if stretch_ratio_bps < policy.min_stretch_ratio_bps
                || stretch_ratio_bps > policy.max_stretch_ratio_bps
            {
                return Err(WarpSpecError::StretchRatioOutOfBounds {
                    start_anchor_id: prev.id,
                    end_anchor_id: anchor.id,
                    ratio_bps: stretch_ratio_bps,
                    min_bps: policy.min_stretch_ratio_bps,
                    max_bps: policy.max_stretch_ratio_bps,
                });
            }
            let tempo_numer = u128::from(tick_gap)
                .checked_mul(u128::from(config.sample_rate_hz))
                .and_then(|v| v.checked_mul(60_000))
                .ok_or(WarpSpecError::NumericOverflow)?;
            let tempo_denom = u128::from(frame_gap)
                .checked_mul(u128::from(config.ppq))
                .ok_or(WarpSpecError::NumericOverflow)?;
            let tempo_u128 = (tempo_numer
                .checked_add(tempo_denom / 2)
                .ok_or(WarpSpecError::NumericOverflow)?)
                / tempo_denom;
            let derived_tempo_milli_bpm =
                u32::try_from(tempo_u128).map_err(|_| WarpSpecError::NumericOverflow)?;
            segments.push(WarpSegment {
                start_anchor_id: prev.id,
                end_anchor_id: anchor.id,
                start_tick: prev.tick,
                end_tick: anchor.tick,
                start_frame: prev.frame,
                end_frame: anchor.frame,
                derived_tempo_milli_bpm,
                stretch_ratio_bps,
            });
        }
    }
    Ok(segments)
}

fn fnv1a_update(state: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *state ^= u64::from(byte);
        *state = state.wrapping_mul(0x0000_0100_0000_01B3);
    }
}

pub fn compute_plan_digest(
    config: &BeatGridConfig,
    policy: &ElasticWarpPolicy,
    anchors: &[WarpAnchor],
    segments: &[WarpSegment],
) -> String {
    let mut hash: u64 = 0xCBF2_9CE4_8422_2325;
    fnv1a_update(&mut hash, &config.ppq.to_le_bytes());
    fnv1a_update(&mut hash, &config.sample_rate_hz.to_le_bytes());
    fnv1a_update(&mut hash, &config.base_tempo_milli_bpm.to_le_bytes());
    fnv1a_update(&mut hash, &[config.beats_per_bar]);
    fnv1a_update(&mut hash, config.division.label_zh().as_bytes());
    fnv1a_update(&mut hash, config.snap_mode.label_zh().as_bytes());
    fnv1a_update(&mut hash, &config.grid_offset_ticks.to_le_bytes());
    fnv1a_update(&mut hash, &policy.snap_strength_bps.to_le_bytes());
    fnv1a_update(&mut hash, &policy.magnetic_radius_ticks.to_le_bytes());
    fnv1a_update(&mut hash, &policy.pull_curve_bps.to_le_bytes());
    fnv1a_update(&mut hash, &policy.min_anchor_gap_ticks.to_le_bytes());
    fnv1a_update(&mut hash, &policy.min_anchor_gap_frames.to_le_bytes());
    fnv1a_update(&mut hash, &policy.min_stretch_ratio_bps.to_le_bytes());
    fnv1a_update(&mut hash, &policy.max_stretch_ratio_bps.to_le_bytes());
    fnv1a_update(&mut hash, &[u8::from(policy.preserve_locked_anchors)]);
    for anchor in anchors {
        fnv1a_update(&mut hash, &anchor.id.to_le_bytes());
        fnv1a_update(&mut hash, &anchor.tick.to_le_bytes());
        fnv1a_update(&mut hash, &anchor.frame.to_le_bytes());
        fnv1a_update(&mut hash, anchor.kind.label_zh().as_bytes());
        fnv1a_update(&mut hash, &[u8::from(anchor.locked)]);
        fnv1a_update(&mut hash, anchor.label.as_bytes());
    }
    for seg in segments {
        fnv1a_update(&mut hash, &seg.start_anchor_id.to_le_bytes());
        fnv1a_update(&mut hash, &seg.end_anchor_id.to_le_bytes());
        fnv1a_update(&mut hash, &seg.derived_tempo_milli_bpm.to_le_bytes());
        fnv1a_update(&mut hash, &seg.stretch_ratio_bps.to_le_bytes());
    }
    format!("{hash:016x}")
}

pub fn build_warp_plan(
    config: &BeatGridConfig,
    policy: &ElasticWarpPolicy,
    anchors: &[WarpAnchor],
) -> Result<WarpTimelinePlan, WarpSpecError> {
    let segments = validate_anchors(anchors, config, policy)?;
    let mut kind_counts = BTreeMap::new();
    for anchor in anchors {
        *kind_counts
            .entry(anchor.kind.label_zh().to_string())
            .or_insert(0) += 1;
    }
    let digest_hex = compute_plan_digest(config, policy, anchors, &segments);
    Ok(WarpTimelinePlan {
        config: *config,
        policy: *policy,
        anchors: anchors.to_vec(),
        segments,
        kind_counts,
        digest_hex,
    })
}

pub fn insert_warp_anchor(
    plan: &WarpTimelinePlan,
    anchor: WarpAnchor,
) -> Result<WarpTimelinePlan, WarpSpecError> {
    let mut next = plan.anchors.clone();
    let pos = next.partition_point(|a| a.tick < anchor.tick);
    next.insert(pos, anchor);
    build_warp_plan(&plan.config, &plan.policy, &next)
}

pub fn move_warp_anchor(
    plan: &WarpTimelinePlan,
    anchor_id: u64,
    new_tick: u64,
    new_frame: u64,
) -> Result<WarpTimelinePlan, WarpSpecError> {
    let mut next = plan.anchors.clone();
    let target = next
        .iter_mut()
        .find(|a| a.id == anchor_id)
        .ok_or(WarpSpecError::AnchorNotFound(anchor_id))?;
    if plan.policy.preserve_locked_anchors && target.effective_locked() {
        return Err(WarpSpecError::LockedAnchorMutation(anchor_id));
    }
    target.tick = new_tick;
    target.frame = new_frame;
    build_warp_plan(&plan.config, &plan.policy, &next)
}

pub fn remove_warp_anchor(
    plan: &WarpTimelinePlan,
    anchor_id: u64,
) -> Result<WarpTimelinePlan, WarpSpecError> {
    let idx = plan
        .anchors
        .iter()
        .position(|a| a.id == anchor_id)
        .ok_or(WarpSpecError::AnchorNotFound(anchor_id))?;
    if plan.policy.preserve_locked_anchors && plan.anchors[idx].effective_locked() {
        return Err(WarpSpecError::LockedAnchorMutation(anchor_id));
    }
    let mut next = plan.anchors.clone();
    next.remove(idx);
    build_warp_plan(&plan.config, &plan.policy, &next)
}

pub fn set_anchor_pinned(
    plan: &WarpTimelinePlan,
    anchor_id: u64,
    pinned: bool,
) -> Result<WarpTimelinePlan, WarpSpecError> {
    let mut next = plan.anchors.clone();
    let target = next
        .iter_mut()
        .find(|a| a.id == anchor_id)
        .ok_or(WarpSpecError::AnchorNotFound(anchor_id))?;
    if plan.policy.preserve_locked_anchors && target.kind.is_locked() && !pinned {
        return Err(WarpSpecError::LockedAnchorMutation(anchor_id));
    }
    target.locked = pinned;
    build_warp_plan(&plan.config, &plan.policy, &next)
}

pub fn map_tick_to_frame(plan: &WarpTimelinePlan, tick: u64) -> Result<u64, WarpSpecError> {
    let first = plan
        .anchors
        .first()
        .ok_or(WarpSpecError::InsufficientAnchors(0))?;
    let last = plan
        .anchors
        .last()
        .ok_or(WarpSpecError::InsufficientAnchors(0))?;
    if tick < first.tick || tick > last.tick {
        return Err(WarpSpecError::PositionOutOfRange);
    }
    if tick == first.tick {
        return Ok(first.frame);
    }
    if tick == last.tick {
        return Ok(last.frame);
    }
    for seg in &plan.segments {
        if tick >= seg.start_tick && tick <= seg.end_tick {
            let tick_span = u128::from(seg.end_tick - seg.start_tick);
            let frame_span = u128::from(seg.end_frame - seg.start_frame);
            let offset = u128::from(tick - seg.start_tick);
            let scaled = (offset
                .checked_mul(frame_span)
                .ok_or(WarpSpecError::NumericOverflow)?
                .checked_add(tick_span / 2)
                .ok_or(WarpSpecError::NumericOverflow)?)
                / tick_span;
            let frame = u128::from(seg.start_frame)
                .checked_add(scaled)
                .ok_or(WarpSpecError::NumericOverflow)?;
            return u64::try_from(frame).map_err(|_| WarpSpecError::NumericOverflow);
        }
    }
    Err(WarpSpecError::PositionOutOfRange)
}

pub fn map_frame_to_tick(plan: &WarpTimelinePlan, frame: u64) -> Result<u64, WarpSpecError> {
    let first = plan
        .anchors
        .first()
        .ok_or(WarpSpecError::InsufficientAnchors(0))?;
    let last = plan
        .anchors
        .last()
        .ok_or(WarpSpecError::InsufficientAnchors(0))?;
    if frame < first.frame || frame > last.frame {
        return Err(WarpSpecError::PositionOutOfRange);
    }
    if frame == first.frame {
        return Ok(first.tick);
    }
    if frame == last.frame {
        return Ok(last.tick);
    }
    for seg in &plan.segments {
        if frame >= seg.start_frame && frame <= seg.end_frame {
            let tick_span = u128::from(seg.end_tick - seg.start_tick);
            let frame_span = u128::from(seg.end_frame - seg.start_frame);
            let offset = u128::from(frame - seg.start_frame);
            let scaled = (offset
                .checked_mul(tick_span)
                .ok_or(WarpSpecError::NumericOverflow)?
                .checked_add(frame_span / 2)
                .ok_or(WarpSpecError::NumericOverflow)?)
                / frame_span;
            let tick = u128::from(seg.start_tick)
                .checked_add(scaled)
                .ok_or(WarpSpecError::NumericOverflow)?;
            return u64::try_from(tick).map_err(|_| WarpSpecError::NumericOverflow);
        }
    }
    Err(WarpSpecError::PositionOutOfRange)
}

#[cfg(test)]
mod tests;
