use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WarpAlgorithm {
    Polyphonic,
    Rhythmic,
    Monophonic,
    Varispeed,
    XForm,
}

impl WarpAlgorithm {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Polyphonic => "复音",
            Self::Rhythmic => "节奏",
            Self::Monophonic => "单音",
            Self::Varispeed => "变速",
            Self::XForm => "高精度离线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GridDivision {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    EighthTriplet,
    SixteenthTriplet,
}

impl GridDivision {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Whole => "全音符",
            Self::Half => "二分音符",
            Self::Quarter => "四分音符",
            Self::Eighth => "八分音符",
            Self::Sixteenth => "十六分音符",
            Self::ThirtySecond => "三十二分音符",
            Self::EighthTriplet => "八分三连音",
            Self::SixteenthTriplet => "十六分三连音",
        }
    }

    pub fn ticks_per_division(self, ppq: u32) -> Result<u64, ElasticValidationError> {
        if ppq == 0 {
            return Err(ElasticValidationError::InvalidPpq { ppq });
        }
        let base = u64::from(ppq);
        let ticks = match self {
            Self::Whole => base.saturating_mul(4),
            Self::Half => base.saturating_mul(2),
            Self::Quarter => base,
            Self::Eighth => base / 2,
            Self::Sixteenth => base / 4,
            Self::ThirtySecond => base / 8,
            Self::EighthTriplet => base.saturating_mul(2) / 3,
            Self::SixteenthTriplet => base / 3,
        };
        if ticks == 0 {
            return Err(ElasticValidationError::ZeroGridTicks {
                division: self,
                ppq,
            });
        }
        Ok(ticks)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum QuantizeMode {
    Nearest,
    Floor,
    Ceil,
}

impl QuantizeMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Nearest => "最近网格",
            Self::Floor => "向前对齐",
            Self::Ceil => "向后对齐",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MarkerOrigin {
    TransientDetected,
    UserManual,
    AnchoredBoundary,
}

impl MarkerOrigin {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TransientDetected => "瞬态检测",
            Self::UserManual => "手动标记",
            Self::AnchoredBoundary => "边界锚点",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MarkerLockState {
    Unlocked,
    Pinned,
    ProtectedAnchor,
}

impl MarkerLockState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unlocked => "未锁定",
            Self::Pinned => "已固定",
            Self::ProtectedAnchor => "受保护锚点",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ElasticConflictSeverity {
    Info,
    Warning,
    Blocking,
}

impl ElasticConflictSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Blocking => "阻断",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ElasticValidationError {
    EmptyClipId,
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidTempoBpmMilli {
        tempo_bpm_milli: u32,
    },
    InvalidPpq {
        ppq: u32,
    },
    InvalidClipDuration {
        duration_samples: u64,
    },
    ZeroGridTicks {
        division: GridDivision,
        ppq: u32,
    },
    InvalidStrengthPercent {
        strength_percent: u8,
    },
    InvalidSwingPercent {
        swing_percent: u8,
    },
    InvalidTransientThreshold {
        threshold_per_mille: u16,
    },
    InvalidMinStretchRatio {
        min_ratio_milli: u32,
    },
    InvalidMaxStretchRatio {
        max_ratio_milli: u32,
    },
    StretchRatioBoundsInverted {
        min_ratio_milli: u32,
        max_ratio_milli: u32,
    },
    EmptyMarkerId,
    DuplicateMarkerId {
        marker_id: String,
    },
    MarkerNotFound {
        marker_id: String,
    },
    SourceOutOfRange {
        marker_id: String,
        source_sample: u64,
        duration_samples: u64,
    },
    TargetTickOverflow {
        marker_id: String,
    },
    NonMonotonicSourceOrder {
        prev_id: String,
        next_id: String,
    },
    NonMonotonicTargetOrder {
        prev_id: String,
        next_id: String,
    },
    AnchoredMarkerCannotRemove {
        marker_id: String,
    },
    ArithmeticOverflow,
}

impl fmt::Display for ElasticValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyClipId => write!(f, "片段标识不能为空"),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率无效：{sample_rate_hz} Hz，必须位于 8000..=384000 之间"
                )
            }
            Self::InvalidTempoBpmMilli { tempo_bpm_milli } => {
                write!(
                    f,
                    "速度值无效：{tempo_bpm_milli}（千分 BPM），必须位于 20000..=999000 之间"
                )
            }
            Self::InvalidPpq { ppq } => write!(f, "PPQ 分辨率无效：{ppq}，必须大于 0"),
            Self::InvalidClipDuration { duration_samples } => {
                write!(f, "片段采样长度无效：{duration_samples}，必须大于 0")
            }
            Self::ZeroGridTicks { division, ppq } => {
                write!(
                    f,
                    "网格精度 {} 在 PPQ={ppq} 下对应刻度为 0",
                    division.label_zh()
                )
            }
            Self::InvalidStrengthPercent { strength_percent } => {
                write!(
                    f,
                    "量化强度无效：{strength_percent}%，必须位于 0..=100 之间"
                )
            }
            Self::InvalidSwingPercent { swing_percent } => {
                write!(f, "摇摆比例无效：{swing_percent}%，必须位于 50..=75 之间")
            }
            Self::InvalidTransientThreshold {
                threshold_per_mille,
            } => {
                write!(
                    f,
                    "瞬态阈值无效：{threshold_per_mille}，必须位于 0..=1000 之间"
                )
            }
            Self::InvalidMinStretchRatio { min_ratio_milli } => {
                write!(
                    f,
                    "最小伸缩比无效：{min_ratio_milli}，必须位于 100..=1000 之间"
                )
            }
            Self::InvalidMaxStretchRatio { max_ratio_milli } => {
                write!(
                    f,
                    "最大伸缩比无效：{max_ratio_milli}，必须位于 1000..=8000 之间"
                )
            }
            Self::StretchRatioBoundsInverted {
                min_ratio_milli,
                max_ratio_milli,
            } => {
                write!(
                    f,
                    "伸缩比范围反转：最小 {min_ratio_milli} 大于最大 {max_ratio_milli}"
                )
            }
            Self::EmptyMarkerId => write!(f, "伸缩标记标识不能为空"),
            Self::DuplicateMarkerId { marker_id } => {
                write!(f, "存在重复的伸缩标记标识：{marker_id}")
            }
            Self::MarkerNotFound { marker_id } => write!(f, "未找到指定的伸缩标记：{marker_id}"),
            Self::SourceOutOfRange {
                marker_id,
                source_sample,
                duration_samples,
            } => {
                write!(
                    f,
                    "标记 {marker_id} 的源采样位置 {source_sample} 超出片段长度 {duration_samples}"
                )
            }
            Self::TargetTickOverflow { marker_id } => {
                write!(f, "标记 {marker_id} 的目标刻度计算溢出")
            }
            Self::NonMonotonicSourceOrder { prev_id, next_id } => {
                write!(f, "源采样顺序不满足严格单调递增：{prev_id} -> {next_id}")
            }
            Self::NonMonotonicTargetOrder { prev_id, next_id } => {
                write!(f, "目标刻度顺序不满足严格单调递增：{prev_id} -> {next_id}")
            }
            Self::AnchoredMarkerCannotRemove { marker_id } => {
                write!(f, "受保护边界锚点标记 {marker_id} 不允许删除")
            }
            Self::ArithmeticOverflow => write!(f, "时间换算过程中发生整数溢出"),
        }
    }
}

impl Error for ElasticValidationError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WarpTimingContext {
    pub sample_rate_hz: u32,
    pub tempo_bpm_milli: u32,
    pub ppq: u32,
    pub clip_start_tick: u64,
    pub clip_duration_samples: u64,
}

impl Default for WarpTimingContext {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            tempo_bpm_milli: 120_000,
            ppq: 960,
            clip_start_tick: 0,
            clip_duration_samples: 192_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WarpMarker {
    pub marker_id: String,
    pub source_sample: u64,
    pub target_tick: u64,
    pub transient_strength_per_mille: u16,
    pub origin: MarkerOrigin,
    pub lock_state: MarkerLockState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElasticQuantizeConfig {
    pub algorithm: WarpAlgorithm,
    pub division: GridDivision,
    pub mode: QuantizeMode,
    pub strength_percent: u8,
    pub swing_percent: u8,
    pub transient_threshold_per_mille: u16,
    pub max_displacement_ticks: u64,
    pub min_stretch_ratio_milli: u32,
    pub max_stretch_ratio_milli: u32,
    pub preserve_boundary_anchors: bool,
    pub respect_locked_markers: bool,
    pub enforce_monotonic_targets: bool,
}

impl Default for ElasticQuantizeConfig {
    fn default() -> Self {
        Self {
            algorithm: WarpAlgorithm::Rhythmic,
            division: GridDivision::Sixteenth,
            mode: QuantizeMode::Nearest,
            strength_percent: 100,
            swing_percent: 50,
            transient_threshold_per_mille: 300,
            max_displacement_ticks: 0,
            min_stretch_ratio_milli: 250,
            max_stretch_ratio_milli: 4_000,
            preserve_boundary_anchors: true,
            respect_locked_markers: true,
            enforce_monotonic_targets: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WarpSegmentMetric {
    pub from_marker_id: String,
    pub to_marker_id: String,
    pub source_samples: u64,
    pub target_ticks: u64,
    pub expected_samples: u64,
    pub stretch_ratio_milli: u32,
    pub within_ratio_bounds: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WarpMarkerAdjustment {
    pub marker_id: String,
    pub original_tick: u64,
    pub grid_tick: u64,
    pub quantized_tick: u64,
    pub delta_ticks: i64,
    pub applied: bool,
    pub skip_reason_zh: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElasticDiagnostic {
    pub severity: ElasticConflictSeverity,
    pub marker_id: Option<String>,
    pub code: String,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElasticQuantizePlan {
    pub clip_id: String,
    pub algorithm: WarpAlgorithm,
    pub markers: Vec<WarpMarker>,
    pub adjustments: Vec<WarpMarkerAdjustment>,
    pub segments: Vec<WarpSegmentMetric>,
    pub diagnostics: Vec<ElasticDiagnostic>,
    pub moved_count: usize,
    pub skipped_count: usize,
    pub clamped_count: usize,
    pub blocking_count: usize,
    pub warning_count: usize,
    pub max_abs_delta_ticks: u64,
    pub by_origin_counts: BTreeMap<MarkerOrigin, usize>,
    pub by_lock_counts: BTreeMap<MarkerLockState, usize>,
    pub skipped_marker_ids: BTreeSet<String>,
}

pub fn validate_timing_context(ctx: &WarpTimingContext) -> Result<(), ElasticValidationError> {
    if ctx.sample_rate_hz < 8_000 || ctx.sample_rate_hz > 384_000 {
        return Err(ElasticValidationError::InvalidSampleRate {
            sample_rate_hz: ctx.sample_rate_hz,
        });
    }
    if ctx.tempo_bpm_milli < 20_000 || ctx.tempo_bpm_milli > 999_000 {
        return Err(ElasticValidationError::InvalidTempoBpmMilli {
            tempo_bpm_milli: ctx.tempo_bpm_milli,
        });
    }
    if ctx.ppq == 0 {
        return Err(ElasticValidationError::InvalidPpq { ppq: ctx.ppq });
    }
    if ctx.clip_duration_samples == 0 {
        return Err(ElasticValidationError::InvalidClipDuration {
            duration_samples: ctx.clip_duration_samples,
        });
    }
    Ok(())
}

pub fn validate_quantize_config(cfg: &ElasticQuantizeConfig) -> Result<(), ElasticValidationError> {
    if cfg.strength_percent > 100 {
        return Err(ElasticValidationError::InvalidStrengthPercent {
            strength_percent: cfg.strength_percent,
        });
    }
    if cfg.swing_percent < 50 || cfg.swing_percent > 75 {
        return Err(ElasticValidationError::InvalidSwingPercent {
            swing_percent: cfg.swing_percent,
        });
    }
    if cfg.transient_threshold_per_mille > 1_000 {
        return Err(ElasticValidationError::InvalidTransientThreshold {
            threshold_per_mille: cfg.transient_threshold_per_mille,
        });
    }
    if cfg.min_stretch_ratio_milli < 100 || cfg.min_stretch_ratio_milli > 1_000 {
        return Err(ElasticValidationError::InvalidMinStretchRatio {
            min_ratio_milli: cfg.min_stretch_ratio_milli,
        });
    }
    if cfg.max_stretch_ratio_milli < 1_000 || cfg.max_stretch_ratio_milli > 8_000 {
        return Err(ElasticValidationError::InvalidMaxStretchRatio {
            max_ratio_milli: cfg.max_stretch_ratio_milli,
        });
    }
    if cfg.min_stretch_ratio_milli > cfg.max_stretch_ratio_milli {
        return Err(ElasticValidationError::StretchRatioBoundsInverted {
            min_ratio_milli: cfg.min_stretch_ratio_milli,
            max_ratio_milli: cfg.max_stretch_ratio_milli,
        });
    }
    Ok(())
}

pub fn samples_to_ticks(
    ctx: &WarpTimingContext,
    samples: u64,
) -> Result<u64, ElasticValidationError> {
    validate_timing_context(ctx)?;
    let num = u128::from(samples)
        .checked_mul(u128::from(ctx.tempo_bpm_milli))
        .and_then(|v| v.checked_mul(u128::from(ctx.ppq)))
        .ok_or(ElasticValidationError::ArithmeticOverflow)?;
    let den = u128::from(ctx.sample_rate_hz)
        .checked_mul(60_000)
        .ok_or(ElasticValidationError::ArithmeticOverflow)?;
    let rounded = num
        .checked_add(den / 2)
        .ok_or(ElasticValidationError::ArithmeticOverflow)?
        / den;
    u64::try_from(rounded).map_err(|_| ElasticValidationError::ArithmeticOverflow)
}

pub fn ticks_to_samples(
    ctx: &WarpTimingContext,
    ticks: u64,
) -> Result<u64, ElasticValidationError> {
    validate_timing_context(ctx)?;
    let num = u128::from(ticks)
        .checked_mul(u128::from(ctx.sample_rate_hz))
        .and_then(|v| v.checked_mul(60_000))
        .ok_or(ElasticValidationError::ArithmeticOverflow)?;
    let den = u128::from(ctx.tempo_bpm_milli)
        .checked_mul(u128::from(ctx.ppq))
        .ok_or(ElasticValidationError::ArithmeticOverflow)?;
    let rounded = num
        .checked_add(den / 2)
        .ok_or(ElasticValidationError::ArithmeticOverflow)?
        / den;
    u64::try_from(rounded).map_err(|_| ElasticValidationError::ArithmeticOverflow)
}

pub fn validate_markers(
    ctx: &WarpTimingContext,
    markers: &[WarpMarker],
) -> Result<Vec<WarpMarker>, ElasticValidationError> {
    validate_timing_context(ctx)?;
    let mut seen_ids = BTreeSet::new();
    let mut sorted = Vec::with_capacity(markers.len());
    for marker in markers {
        if marker.marker_id.trim().is_empty() {
            return Err(ElasticValidationError::EmptyMarkerId);
        }
        if !seen_ids.insert(marker.marker_id.clone()) {
            return Err(ElasticValidationError::DuplicateMarkerId {
                marker_id: marker.marker_id.clone(),
            });
        }
        if marker.source_sample > ctx.clip_duration_samples {
            return Err(ElasticValidationError::SourceOutOfRange {
                marker_id: marker.marker_id.clone(),
                source_sample: marker.source_sample,
                duration_samples: ctx.clip_duration_samples,
            });
        }
        if marker.transient_strength_per_mille > 1_000 {
            return Err(ElasticValidationError::InvalidTransientThreshold {
                threshold_per_mille: marker.transient_strength_per_mille,
            });
        }
        sorted.push(marker.clone());
    }
    sorted.sort_by_key(|m| (m.source_sample, m.marker_id.clone()));
    for pair in sorted.windows(2) {
        if pair[1].source_sample <= pair[0].source_sample {
            return Err(ElasticValidationError::NonMonotonicSourceOrder {
                prev_id: pair[0].marker_id.clone(),
                next_id: pair[1].marker_id.clone(),
            });
        }
        if pair[1].target_tick <= pair[0].target_tick {
            return Err(ElasticValidationError::NonMonotonicTargetOrder {
                prev_id: pair[0].marker_id.clone(),
                next_id: pair[1].marker_id.clone(),
            });
        }
    }
    Ok(sorted)
}

pub fn verify_monotonic_targets(markers: &[WarpMarker]) -> Result<(), ElasticValidationError> {
    for pair in markers.windows(2) {
        if pair[1].target_tick <= pair[0].target_tick {
            return Err(ElasticValidationError::NonMonotonicTargetOrder {
                prev_id: pair[0].marker_id.clone(),
                next_id: pair[1].marker_id.clone(),
            });
        }
    }
    Ok(())
}

fn swing_pair_position(pair_index: u64, division_ticks: u64, swing_percent: u8) -> (u64, u64) {
    let pair_span = division_ticks.saturating_mul(2);
    let pair_start = pair_index.saturating_mul(pair_span);
    let odd_offset = u128::from(pair_span).saturating_mul(u128::from(swing_percent)) / 100;
    let odd_tick = pair_start.saturating_add(u64::try_from(odd_offset).unwrap_or(division_ticks));
    (pair_start, odd_tick)
}

pub fn compute_swing_grid_tick(
    ctx: &WarpTimingContext,
    cfg: &ElasticQuantizeConfig,
    tick: u64,
) -> Result<u64, ElasticValidationError> {
    validate_timing_context(ctx)?;
    validate_quantize_config(cfg)?;
    let div_ticks = cfg.division.ticks_per_division(ctx.ppq)?;
    let rel = tick.saturating_sub(ctx.clip_start_tick);
    let pair_span = div_ticks.saturating_mul(2);
    let pair_idx = rel / pair_span;
    let (p0, p1) = swing_pair_position(pair_idx, div_ticks, cfg.swing_percent);
    let (p2, _) = swing_pair_position(pair_idx.saturating_add(1), div_ticks, cfg.swing_percent);

    let (floor_rel, ceil_rel) = if rel < p1 {
        (p0, p1)
    } else if rel == p1 {
        (p1, p1)
    } else {
        (p1, p2)
    };

    let snapped_rel = match cfg.mode {
        QuantizeMode::Floor => floor_rel,
        QuantizeMode::Ceil => ceil_rel,
        QuantizeMode::Nearest => {
            let d_floor = rel.saturating_sub(floor_rel);
            let d_ceil = ceil_rel.saturating_sub(rel);
            if d_floor <= d_ceil {
                floor_rel
            } else {
                ceil_rel
            }
        }
    };
    ctx.clip_start_tick
        .checked_add(snapped_rel)
        .ok_or(ElasticValidationError::ArithmeticOverflow)
}

pub fn apply_quantize_strength(original_tick: u64, grid_tick: u64, strength_percent: u8) -> u64 {
    let diff = i128::from(grid_tick) - i128::from(original_tick);
    let weighted = (diff * i128::from(strength_percent)) / 100;
    let target = i128::from(original_tick) + weighted;
    if target <= 0 {
        0
    } else {
        u64::try_from(target).unwrap_or(u64::MAX)
    }
}

pub fn compute_segment_metrics(
    ctx: &WarpTimingContext,
    cfg: &ElasticQuantizeConfig,
    markers: &[WarpMarker],
) -> Result<Vec<WarpSegmentMetric>, ElasticValidationError> {
    validate_timing_context(ctx)?;
    validate_quantize_config(cfg)?;
    let mut metrics = Vec::new();
    for pair in markers.windows(2) {
        let source_samples = pair[1].source_sample.saturating_sub(pair[0].source_sample);
        let target_ticks = pair[1].target_tick.saturating_sub(pair[0].target_tick);
        let expected_samples = ticks_to_samples(ctx, target_ticks)?;
        let stretch_ratio_milli = if source_samples == 0 {
            0
        } else {
            let ratio =
                u128::from(expected_samples).saturating_mul(1_000) / u128::from(source_samples);
            u32::try_from(ratio).unwrap_or(u32::MAX)
        };
        let within_ratio_bounds = stretch_ratio_milli >= cfg.min_stretch_ratio_milli
            && stretch_ratio_milli <= cfg.max_stretch_ratio_milli;
        metrics.push(WarpSegmentMetric {
            from_marker_id: pair[0].marker_id.clone(),
            to_marker_id: pair[1].marker_id.clone(),
            source_samples,
            target_ticks,
            expected_samples,
            stretch_ratio_milli,
            within_ratio_bounds,
        });
    }
    Ok(metrics)
}

pub fn detect_overstretched_segments(segments: &[WarpSegmentMetric]) -> Vec<WarpSegmentMetric> {
    segments
        .iter()
        .filter(|seg| !seg.within_ratio_bounds)
        .cloned()
        .collect()
}

pub fn rollback_marker_to_source_tick(
    ctx: &WarpTimingContext,
    marker: &WarpMarker,
) -> Result<WarpMarker, ElasticValidationError> {
    let rel_tick = samples_to_ticks(ctx, marker.source_sample)?;
    let restored_tick = ctx.clip_start_tick.checked_add(rel_tick).ok_or_else(|| {
        ElasticValidationError::TargetTickOverflow {
            marker_id: marker.marker_id.clone(),
        }
    })?;
    let mut updated = marker.clone();
    updated.target_tick = restored_tick;
    Ok(updated)
}

pub fn insert_warp_marker(
    ctx: &WarpTimingContext,
    existing: &[WarpMarker],
    marker: WarpMarker,
) -> Result<Vec<WarpMarker>, ElasticValidationError> {
    let mut combined = existing.to_vec();
    combined.push(marker);
    validate_markers(ctx, &combined)
}

pub fn remove_warp_marker(
    existing: &[WarpMarker],
    marker_id: &str,
    preserve_boundary_anchors: bool,
) -> Result<Vec<WarpMarker>, ElasticValidationError> {
    let index = existing
        .iter()
        .position(|m| m.marker_id == marker_id)
        .ok_or_else(|| ElasticValidationError::MarkerNotFound {
            marker_id: marker_id.to_string(),
        })?;
    let target = &existing[index];
    if preserve_boundary_anchors
        && (target.origin == MarkerOrigin::AnchoredBoundary
            || target.lock_state == MarkerLockState::ProtectedAnchor)
    {
        return Err(ElasticValidationError::AnchoredMarkerCannotRemove {
            marker_id: marker_id.to_string(),
        });
    }
    let mut next = existing.to_vec();
    next.remove(index);
    Ok(next)
}

pub fn plan_elastic_warp_quantize(
    clip_id: &str,
    ctx: &WarpTimingContext,
    cfg: &ElasticQuantizeConfig,
    markers: &[WarpMarker],
) -> Result<ElasticQuantizePlan, ElasticValidationError> {
    if clip_id.trim().is_empty() {
        return Err(ElasticValidationError::EmptyClipId);
    }
    validate_timing_context(ctx)?;
    validate_quantize_config(cfg)?;
    let mut working = validate_markers(ctx, markers)?;
    let mut adjustments = Vec::with_capacity(working.len());
    let mut diagnostics = Vec::new();
    let mut moved_count = 0usize;
    let mut skipped_count = 0usize;
    let mut clamped_count = 0usize;
    let mut max_abs_delta_ticks = 0u64;
    let mut by_origin_counts = BTreeMap::new();
    let mut by_lock_counts = BTreeMap::new();
    let mut skipped_marker_ids = BTreeSet::new();

    for idx in 0..working.len() {
        let marker_id = working[idx].marker_id.clone();
        let original_tick = working[idx].target_tick;
        let origin = working[idx].origin;
        let lock_state = working[idx].lock_state;
        let strength = working[idx].transient_strength_per_mille;

        *by_origin_counts.entry(origin).or_insert(0) += 1;
        *by_lock_counts.entry(lock_state).or_insert(0) += 1;

        let skip_reason = if cfg.preserve_boundary_anchors
            && (origin == MarkerOrigin::AnchoredBoundary
                || lock_state == MarkerLockState::ProtectedAnchor)
        {
            Some("受保护边界锚点保持原位".to_string())
        } else if cfg.respect_locked_markers && lock_state == MarkerLockState::Pinned {
            Some("已固定标记跳过量化".to_string())
        } else if origin == MarkerOrigin::TransientDetected
            && strength < cfg.transient_threshold_per_mille
        {
            Some("瞬态强度低于阈值跳过量化".to_string())
        } else {
            None
        };

        if let Some(reason) = skip_reason {
            skipped_count += 1;
            skipped_marker_ids.insert(marker_id.clone());
            diagnostics.push(ElasticDiagnostic {
                severity: ElasticConflictSeverity::Info,
                marker_id: Some(marker_id.clone()),
                code: "MARKER_SKIPPED".to_string(),
                message_zh: format!("标记 {marker_id}：{reason}"),
            });
            adjustments.push(WarpMarkerAdjustment {
                marker_id,
                original_tick,
                grid_tick: original_tick,
                quantized_tick: original_tick,
                delta_ticks: 0,
                applied: false,
                skip_reason_zh: Some(reason),
            });
            continue;
        }

        let grid_tick = compute_swing_grid_tick(ctx, cfg, original_tick)?;
        let mut candidate = apply_quantize_strength(original_tick, grid_tick, cfg.strength_percent);

        if cfg.max_displacement_ticks > 0 {
            let max_d = i128::from(cfg.max_displacement_ticks);
            let diff = i128::from(candidate) - i128::from(original_tick);
            if diff > max_d {
                candidate = original_tick.saturating_add(cfg.max_displacement_ticks);
                clamped_count += 1;
                diagnostics.push(ElasticDiagnostic {
                    severity: ElasticConflictSeverity::Warning,
                    marker_id: Some(marker_id.clone()),
                    code: "DISPLACEMENT_CLAMPED".to_string(),
                    message_zh: format!(
                        "标记 {marker_id} 正向位移已限制为 {} 刻度",
                        cfg.max_displacement_ticks
                    ),
                });
            } else if diff < -max_d {
                candidate = original_tick.saturating_sub(cfg.max_displacement_ticks);
                clamped_count += 1;
                diagnostics.push(ElasticDiagnostic {
                    severity: ElasticConflictSeverity::Warning,
                    marker_id: Some(marker_id.clone()),
                    code: "DISPLACEMENT_CLAMPED".to_string(),
                    message_zh: format!(
                        "标记 {marker_id} 反向位移已限制为 {} 刻度",
                        cfg.max_displacement_ticks
                    ),
                });
            }
        }

        let mut mono_blocked = false;
        if cfg.enforce_monotonic_targets {
            if idx > 0 && candidate <= working[idx - 1].target_tick {
                mono_blocked = true;
            }
            if idx + 1 < working.len() && candidate >= working[idx + 1].target_tick {
                mono_blocked = true;
            }
        }

        if mono_blocked {
            skipped_count += 1;
            skipped_marker_ids.insert(marker_id.clone());
            diagnostics.push(ElasticDiagnostic {
                severity: ElasticConflictSeverity::Blocking,
                marker_id: Some(marker_id.clone()),
                code: "MONOTONIC_VIOLATION_PREVENTED".to_string(),
                message_zh: format!(
                    "标记 {marker_id} 对齐至 {candidate} 会破坏单调时序，已保留原位 {original_tick}"
                ),
            });
            adjustments.push(WarpMarkerAdjustment {
                marker_id,
                original_tick,
                grid_tick,
                quantized_tick: original_tick,
                delta_ticks: 0,
                applied: false,
                skip_reason_zh: Some("避免破坏单调时序".to_string()),
            });
            continue;
        }

        let raw_delta = i128::from(candidate) - i128::from(original_tick);
        let delta_ticks =
            i64::try_from(raw_delta).map_err(|_| ElasticValidationError::ArithmeticOverflow)?;
        let abs_delta = raw_delta.unsigned_abs();
        let abs_delta_u64 = u64::try_from(abs_delta).unwrap_or(u64::MAX);
        if abs_delta_u64 > max_abs_delta_ticks {
            max_abs_delta_ticks = abs_delta_u64;
        }
        if candidate != original_tick {
            moved_count += 1;
        }
        working[idx].target_tick = candidate;
        adjustments.push(WarpMarkerAdjustment {
            marker_id,
            original_tick,
            grid_tick,
            quantized_tick: candidate,
            delta_ticks,
            applied: true,
            skip_reason_zh: None,
        });
    }

    let segments = compute_segment_metrics(ctx, cfg, &working)?;
    for seg in &segments {
        if !seg.within_ratio_bounds {
            diagnostics.push(ElasticDiagnostic {
                severity: ElasticConflictSeverity::Warning,
                marker_id: Some(seg.to_marker_id.clone()),
                code: "STRETCH_RATIO_OUT_OF_BOUNDS".to_string(),
                message_zh: format!(
                    "分段 {} -> {} 伸缩比 {} 超出允许范围 [{}, {}]",
                    seg.from_marker_id,
                    seg.to_marker_id,
                    seg.stretch_ratio_milli,
                    cfg.min_stretch_ratio_milli,
                    cfg.max_stretch_ratio_milli
                ),
            });
        }
    }

    let blocking_count = diagnostics
        .iter()
        .filter(|d| d.severity == ElasticConflictSeverity::Blocking)
        .count();
    let warning_count = diagnostics
        .iter()
        .filter(|d| d.severity == ElasticConflictSeverity::Warning)
        .count();

    Ok(ElasticQuantizePlan {
        clip_id: clip_id.to_string(),
        algorithm: cfg.algorithm,
        markers: working,
        adjustments,
        segments,
        diagnostics,
        moved_count,
        skipped_count,
        clamped_count,
        blocking_count,
        warning_count,
        max_abs_delta_ticks,
        by_origin_counts,
        by_lock_counts,
        skipped_marker_ids,
    })
}

pub fn summarize_plan_zh(plan: &ElasticQuantizePlan) -> String {
    format!(
        "片段 {}（算法：{}）：共 {} 个标记，已移动 {}，跳过 {}，限幅 {}，警告 {}，阻断 {}，最大位移 {} 刻度",
        plan.clip_id,
        plan.algorithm.label_zh(),
        plan.markers.len(),
        plan.moved_count,
        plan.skipped_count,
        plan.clamped_count,
        plan.warning_count,
        plan.blocking_count,
        plan.max_abs_delta_ticks
    )
}

#[cfg(test)]
mod tests;
