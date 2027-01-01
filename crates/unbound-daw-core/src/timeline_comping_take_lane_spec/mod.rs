use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::fmt;

const DEFAULT_CROSSFADE_MS: f64 = 10.0;
const MIN_CROSSFADE_MS: f64 = 2.0;
const MAX_CROSSFADE_MS: f64 = 50.0;
const MAX_CROSSFADE_SLICE_RATIO: f64 = 0.5;
const MAX_EQUAL_POWER_DEV: f64 = 1e-5;
const MAX_ZERO_CROSS_RADIUS_MS: f64 = 5.0;
const MAX_VERSIONS_PER_TRACK: usize = 32;
const MAX_SLICES_PER_VERSION: usize = 2048;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapMode {
    Nearest,
    Floor,
    Ceil,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadeCurve {
    EqualPower,
    Linear,
    SCurve,
    Logarithmic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapPolicy {
    StrictExclusive,
    HigherPriorityWins,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GapBackfillPolicy {
    RejectGaps,
    FillFromFallbackLane,
    LeaveSilence,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CompingSpecError {
    InvalidSampleRate {
        value: u32,
    },
    InvalidPpq {
        value: u32,
    },
    InvalidBpm {
        value: f64,
    },
    InvalidGridTicks {
        value: u64,
    },
    InvalidSliceRange {
        slice_id: u64,
        start_tick: u64,
        end_tick: u64,
    },
    DuplicateSliceId {
        slice_id: u64,
    },
    ZeroCrossRadiusExceeded {
        slice_id: u64,
        offset_ms: f64,
        max_ms: f64,
    },
    InvalidCrossfadeDuration {
        duration_ms: f64,
        min_ms: f64,
        max_ms: f64,
    },
    CrossfadeExceedsSliceLimit {
        duration_ms: f64,
        max_allowed_ms: f64,
    },
    InsufficientHandleFrames {
        slice_id: u64,
        required: u64,
        available: u64,
    },
    EqualPowerDeviationExceeded {
        position: f64,
        deviation: f64,
        max_deviation: f64,
    },
    InvalidCrossfadePosition {
        position: f64,
    },
    InvalidCoverageRange {
        start_tick: u64,
        end_tick: u64,
    },
    SelectionOutOfBounds {
        slice_id: u64,
        start_tick: u64,
        end_tick: u64,
        range_start: u64,
        range_end: u64,
    },
    SelectionOverlapConflict {
        first_slice_id: u64,
        second_slice_id: u64,
        overlap_start: u64,
        overlap_end: u64,
    },
    UncoveredGap {
        gap_start: u64,
        gap_end: u64,
    },
    MissingFallbackLane,
    TooManyVersions {
        count: usize,
        max_count: usize,
    },
    TooManySlicesInVersion {
        version_id: u64,
        count: usize,
        max_count: usize,
    },
    DuplicateVersionId {
        version_id: u64,
    },
    ActiveVersionNotFound {
        active_version_id: u64,
    },
    ChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    InvalidSeamCount {
        expected: usize,
        actual: usize,
    },
    SeamTickMismatch {
        index: usize,
        expected_tick: u64,
        actual_tick: u64,
    },
    NonContiguousCoverage {
        index: usize,
        expected_start: u64,
        actual_start: u64,
    },
}

impl fmt::Display for CompingSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { value } => {
                write!(f, "采样率必须大于 0，当前值为 {}", value)
            }
            Self::InvalidPpq { value } => {
                write!(f, "每四分音符刻度数必须大于 0，当前值为 {}", value)
            }
            Self::InvalidBpm { value } => {
                write!(f, "速度值必须为有限正数，当前值为 {}", value)
            }
            Self::InvalidGridTicks { value } => {
                write!(f, "对齐网格刻度必须大于 0，当前值为 {}", value)
            }
            Self::InvalidSliceRange {
                slice_id,
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "切片 {} 的区间非法：起点 {} 必须小于终点 {}",
                    slice_id, start_tick, end_tick
                )
            }
            Self::DuplicateSliceId { slice_id } => {
                write!(f, "存在重复的切片编号：{}", slice_id)
            }
            Self::ZeroCrossRadiusExceeded {
                slice_id,
                offset_ms,
                max_ms,
            } => {
                write!(
                    f,
                    "切片 {} 的过零点吸附偏移 {:.3} 毫秒超出允许范围 ±{:.3} 毫秒",
                    slice_id, offset_ms, max_ms
                )
            }
            Self::InvalidCrossfadeDuration {
                duration_ms,
                min_ms,
                max_ms,
            } => {
                write!(
                    f,
                    "交叉淡化时长 {:.3} 毫秒非法，允许范围为 [{:.3}, {:.3}] 毫秒",
                    duration_ms, min_ms, max_ms
                )
            }
            Self::CrossfadeExceedsSliceLimit {
                duration_ms,
                max_allowed_ms,
            } => {
                write!(
                    f,
                    "交叉淡化时长 {:.3} 毫秒超过相邻切片最短允许上限 {:.3} 毫秒",
                    duration_ms, max_allowed_ms
                )
            }
            Self::InsufficientHandleFrames {
                slice_id,
                required,
                available,
            } => {
                write!(
                    f,
                    "切片 {} 的缓冲余量帧数不足：需要 {} 帧，实际可用 {} 帧",
                    slice_id, required, available
                )
            }
            Self::EqualPowerDeviationExceeded {
                position,
                deviation,
                max_deviation,
            } => {
                write!(
                    f,
                    "等功率交叉淡化在位置 {:.4} 处的能量偏差 {:.8} 超过阈值 {:.8}",
                    position, deviation, max_deviation
                )
            }
            Self::InvalidCrossfadePosition { position } => {
                write!(
                    f,
                    "交叉淡化归一化位置 {:.4} 必须在 [0.0, 1.0] 范围内",
                    position
                )
            }
            Self::InvalidCoverageRange {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "合成覆盖区间非法：起点 {} 必须小于终点 {}",
                    start_tick, end_tick
                )
            }
            Self::SelectionOutOfBounds {
                slice_id,
                start_tick,
                end_tick,
                range_start,
                range_end,
            } => {
                write!(
                    f,
                    "选段切片 {} 的区间 [{}, {}) 超出目标范围 [{}, {})",
                    slice_id, start_tick, end_tick, range_start, range_end
                )
            }
            Self::SelectionOverlapConflict {
                first_slice_id,
                second_slice_id,
                overlap_start,
                overlap_end,
            } => {
                write!(
                    f,
                    "活动选段切片 {} 与切片 {} 在区间 [{}, {}) 存在互斥重叠冲突",
                    first_slice_id, second_slice_id, overlap_start, overlap_end
                )
            }
            Self::UncoveredGap { gap_start, gap_end } => {
                write!(
                    f,
                    "目标时间线区间 [{}, {}) 存在未覆盖间隙",
                    gap_start, gap_end
                )
            }
            Self::MissingFallbackLane => {
                write!(f, "启用间隙回填策略时必须指定回填轨道编号")
            }
            Self::TooManyVersions { count, max_count } => {
                write!(f, "单轨合成版本数量 {} 超过上限 {}", count, max_count)
            }
            Self::TooManySlicesInVersion {
                version_id,
                count,
                max_count,
            } => {
                write!(
                    f,
                    "合成版本 {} 的切片数量 {} 超过上限 {}",
                    version_id, count, max_count
                )
            }
            Self::DuplicateVersionId { version_id } => {
                write!(f, "存在重复的合成版本编号：{}", version_id)
            }
            Self::ActiveVersionNotFound { active_version_id } => {
                write!(f, "未找到指定的活动合成版本编号：{}", active_version_id)
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "合成版本快照校验和不匹配：期望 {:#018x}，实际 {:#018x}",
                    expected, actual
                )
            }
            Self::InvalidSeamCount { expected, actual } => {
                write!(
                    f,
                    "接缝交叉淡化配置数量不匹配：期望 {} 个，实际 {} 个",
                    expected, actual
                )
            }
            Self::SeamTickMismatch {
                index,
                expected_tick,
                actual_tick,
            } => {
                write!(
                    f,
                    "第 {} 个接缝位置不匹配：期望刻度 {}，实际刻度 {}",
                    index, expected_tick, actual_tick
                )
            }
            Self::NonContiguousCoverage {
                index,
                expected_start,
                actual_start,
            } => {
                write!(
                    f,
                    "第 {} 个覆盖段不连续：期望起点 {}，实际起点 {}",
                    index, expected_start, actual_start
                )
            }
        }
    }
}

impl Error for CompingSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimelineClockSpec {
    pub sample_rate_hz: u32,
    pub ppq: u32,
    pub bpm: f64,
}

impl TimelineClockSpec {
    pub fn validate(&self) -> Result<(), CompingSpecError> {
        if self.sample_rate_hz == 0 {
            return Err(CompingSpecError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if self.ppq == 0 {
            return Err(CompingSpecError::InvalidPpq { value: self.ppq });
        }
        if !self.bpm.is_finite() || self.bpm <= 0.0 {
            return Err(CompingSpecError::InvalidBpm { value: self.bpm });
        }
        Ok(())
    }

    pub fn ticks_to_ms(&self, ticks: u64) -> Result<f64, CompingSpecError> {
        self.validate()?;
        let ms_per_beat = 60_000.0 / self.bpm;
        Ok((ticks as f64) * ms_per_beat / (self.ppq as f64))
    }

    pub fn ms_to_frames(&self, ms: f64) -> Result<u64, CompingSpecError> {
        self.validate()?;
        if !ms.is_finite() || ms < 0.0 {
            return Err(CompingSpecError::InvalidCrossfadeDuration {
                duration_ms: ms,
                min_ms: MIN_CROSSFADE_MS,
                max_ms: MAX_CROSSFADE_MS,
            });
        }
        Ok(((ms / 1000.0) * (self.sample_rate_hz as f64)).round() as u64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TakeSlice {
    pub slice_id: u64,
    pub lane_id: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub source_offset_frames: u64,
    pub pre_handle_frames: u64,
    pub post_handle_frames: u64,
    pub zero_cross_offset_ms: f64,
    pub priority: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SliceAlignmentSpec {
    pub grid_ticks: u64,
    pub snap_mode: SnapMode,
    pub max_zero_cross_radius_ms: f64,
}

impl Default for SliceAlignmentSpec {
    fn default() -> Self {
        Self {
            grid_ticks: 120,
            snap_mode: SnapMode::Nearest,
            max_zero_cross_radius_ms: MAX_ZERO_CROSS_RADIUS_MS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AlignedSlice {
    pub slice_id: u64,
    pub lane_id: u64,
    pub original_start_tick: u64,
    pub original_end_tick: u64,
    pub aligned_start_tick: u64,
    pub aligned_end_tick: u64,
    pub source_offset_frames: u64,
    pub pre_handle_frames: u64,
    pub post_handle_frames: u64,
    pub zero_cross_offset_ms: f64,
    pub priority: u32,
}

fn snap_tick(tick: u64, grid_ticks: u64, mode: SnapMode) -> u64 {
    let rem = tick % grid_ticks;
    if rem == 0 {
        return tick;
    }
    match mode {
        SnapMode::Floor => tick - rem,
        SnapMode::Ceil => tick.saturating_add(grid_ticks - rem),
        SnapMode::Nearest => {
            if rem * 2 >= grid_ticks {
                tick.saturating_add(grid_ticks - rem)
            } else {
                tick - rem
            }
        }
    }
}

pub fn align_slice_boundaries(
    slice: &TakeSlice,
    spec: &SliceAlignmentSpec,
) -> Result<AlignedSlice, CompingSpecError> {
    if spec.grid_ticks == 0 {
        return Err(CompingSpecError::InvalidGridTicks {
            value: spec.grid_ticks,
        });
    }
    if slice.start_tick >= slice.end_tick {
        return Err(CompingSpecError::InvalidSliceRange {
            slice_id: slice.slice_id,
            start_tick: slice.start_tick,
            end_tick: slice.end_tick,
        });
    }
    if !slice.zero_cross_offset_ms.is_finite()
        || slice.zero_cross_offset_ms.abs() > spec.max_zero_cross_radius_ms
    {
        return Err(CompingSpecError::ZeroCrossRadiusExceeded {
            slice_id: slice.slice_id,
            offset_ms: slice.zero_cross_offset_ms,
            max_ms: spec.max_zero_cross_radius_ms,
        });
    }

    let aligned_start = snap_tick(slice.start_tick, spec.grid_ticks, spec.snap_mode);
    let mut aligned_end = snap_tick(slice.end_tick, spec.grid_ticks, spec.snap_mode);
    if aligned_end <= aligned_start {
        aligned_end = aligned_start.saturating_add(spec.grid_ticks);
    }

    Ok(AlignedSlice {
        slice_id: slice.slice_id,
        lane_id: slice.lane_id,
        original_start_tick: slice.start_tick,
        original_end_tick: slice.end_tick,
        aligned_start_tick: aligned_start,
        aligned_end_tick: aligned_end,
        source_offset_frames: slice.source_offset_frames,
        pre_handle_frames: slice.pre_handle_frames,
        post_handle_frames: slice.post_handle_frames,
        zero_cross_offset_ms: slice.zero_cross_offset_ms,
        priority: slice.priority,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeSpec {
    pub seam_tick: u64,
    pub duration_ms: f64,
    pub curve: CrossfadeCurve,
    pub require_handles: bool,
}

impl Default for CrossfadeSpec {
    fn default() -> Self {
        Self {
            seam_tick: 0,
            duration_ms: DEFAULT_CROSSFADE_MS,
            curve: CrossfadeCurve::EqualPower,
            require_handles: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeGains {
    pub fade_out: f64,
    pub fade_in: f64,
}

pub fn clamp_crossfade_duration_ms(requested_ms: f64, shorter_slice_ms: f64) -> f64 {
    let base = if requested_ms.is_finite() {
        requested_ms.clamp(MIN_CROSSFADE_MS, MAX_CROSSFADE_MS)
    } else {
        DEFAULT_CROSSFADE_MS
    };
    let slice_cap = (shorter_slice_ms * MAX_CROSSFADE_SLICE_RATIO).max(0.0);
    base.min(slice_cap)
}

pub fn evaluate_equal_power_gains(position: f64) -> Result<CrossfadeGains, CompingSpecError> {
    if !position.is_finite() || !(0.0..=1.0).contains(&position) {
        return Err(CompingSpecError::InvalidCrossfadePosition { position });
    }
    let angle = position * FRAC_PI_2;
    let fade_out = angle.cos();
    let fade_in = angle.sin();
    let energy = fade_out * fade_out + fade_in * fade_in;
    let deviation = (energy - 1.0).abs();
    if deviation > MAX_EQUAL_POWER_DEV {
        return Err(CompingSpecError::EqualPowerDeviationExceeded {
            position,
            deviation,
            max_deviation: MAX_EQUAL_POWER_DEV,
        });
    }
    Ok(CrossfadeGains { fade_out, fade_in })
}

pub fn validate_crossfade(
    left: &TakeSlice,
    right: &TakeSlice,
    crossfade: &CrossfadeSpec,
    clock: &TimelineClockSpec,
) -> Result<u64, CompingSpecError> {
    clock.validate()?;
    if left.start_tick >= left.end_tick {
        return Err(CompingSpecError::InvalidSliceRange {
            slice_id: left.slice_id,
            start_tick: left.start_tick,
            end_tick: left.end_tick,
        });
    }
    if right.start_tick >= right.end_tick {
        return Err(CompingSpecError::InvalidSliceRange {
            slice_id: right.slice_id,
            start_tick: right.start_tick,
            end_tick: right.end_tick,
        });
    }
    if !crossfade.duration_ms.is_finite()
        || crossfade.duration_ms < MIN_CROSSFADE_MS
        || crossfade.duration_ms > MAX_CROSSFADE_MS
    {
        return Err(CompingSpecError::InvalidCrossfadeDuration {
            duration_ms: crossfade.duration_ms,
            min_ms: MIN_CROSSFADE_MS,
            max_ms: MAX_CROSSFADE_MS,
        });
    }

    let left_ms = clock.ticks_to_ms(left.end_tick - left.start_tick)?;
    let right_ms = clock.ticks_to_ms(right.end_tick - right.start_tick)?;
    let max_allowed_ms = left_ms.min(right_ms) * MAX_CROSSFADE_SLICE_RATIO;
    if crossfade.duration_ms > max_allowed_ms + 1e-9 {
        return Err(CompingSpecError::CrossfadeExceedsSliceLimit {
            duration_ms: crossfade.duration_ms,
            max_allowed_ms,
        });
    }

    let fade_frames = clock.ms_to_frames(crossfade.duration_ms)?;
    let half_frames = fade_frames / 2;
    if crossfade.require_handles {
        if left.post_handle_frames < half_frames {
            return Err(CompingSpecError::InsufficientHandleFrames {
                slice_id: left.slice_id,
                required: half_frames,
                available: left.post_handle_frames,
            });
        }
        if right.pre_handle_frames < half_frames {
            return Err(CompingSpecError::InsufficientHandleFrames {
                slice_id: right.slice_id,
                required: half_frames,
                available: right.pre_handle_frames,
            });
        }
    }

    if crossfade.curve == CrossfadeCurve::EqualPower {
        for step in 0..=8 {
            let pos = (step as f64) / 8.0;
            let _ = evaluate_equal_power_gains(pos)?;
        }
    }

    Ok(fade_frames)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SegmentOrigin {
    ActiveSelection,
    FallbackBackfill,
    SilenceGap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoverageSegment {
    pub start_tick: u64,
    pub end_tick: u64,
    pub lane_id: Option<u64>,
    pub slice_id: Option<u64>,
    pub origin: SegmentOrigin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompCoveragePlan {
    pub range_start_tick: u64,
    pub range_end_tick: u64,
    pub segments: Vec<CoverageSegment>,
    pub backfilled_gap_count: usize,
    pub silence_gap_count: usize,
}

pub fn resolve_comp_coverage(
    range_start_tick: u64,
    range_end_tick: u64,
    selections: &[TakeSlice],
    overlap_policy: OverlapPolicy,
    gap_policy: GapBackfillPolicy,
    fallback_lane_id: Option<u64>,
) -> Result<CompCoveragePlan, CompingSpecError> {
    if range_start_tick >= range_end_tick {
        return Err(CompingSpecError::InvalidCoverageRange {
            start_tick: range_start_tick,
            end_tick: range_end_tick,
        });
    }
    if gap_policy == GapBackfillPolicy::FillFromFallbackLane && fallback_lane_id.is_none() {
        return Err(CompingSpecError::MissingFallbackLane);
    }

    let mut seen_ids = BTreeSet::new();
    let mut ordered = Vec::with_capacity(selections.len());
    for sel in selections {
        if !seen_ids.insert(sel.slice_id) {
            return Err(CompingSpecError::DuplicateSliceId {
                slice_id: sel.slice_id,
            });
        }
        if sel.start_tick >= sel.end_tick {
            return Err(CompingSpecError::InvalidSliceRange {
                slice_id: sel.slice_id,
                start_tick: sel.start_tick,
                end_tick: sel.end_tick,
            });
        }
        if sel.start_tick < range_start_tick || sel.end_tick > range_end_tick {
            return Err(CompingSpecError::SelectionOutOfBounds {
                slice_id: sel.slice_id,
                start_tick: sel.start_tick,
                end_tick: sel.end_tick,
                range_start: range_start_tick,
                range_end: range_end_tick,
            });
        }
        ordered.push(*sel);
    }

    ordered.sort_by_key(|s| (s.start_tick, s.end_tick, s.lane_id, s.slice_id));

    if overlap_policy == OverlapPolicy::StrictExclusive {
        for pair in ordered.windows(2) {
            if pair[0].end_tick > pair[1].start_tick {
                let overlap_start = pair[1].start_tick;
                let overlap_end = pair[0].end_tick.min(pair[1].end_tick);
                return Err(CompingSpecError::SelectionOverlapConflict {
                    first_slice_id: pair[0].slice_id,
                    second_slice_id: pair[1].slice_id,
                    overlap_start,
                    overlap_end,
                });
            }
        }
    }

    let mut boundaries = BTreeSet::new();
    boundaries.insert(range_start_tick);
    boundaries.insert(range_end_tick);
    for sel in &ordered {
        boundaries.insert(sel.start_tick);
        boundaries.insert(sel.end_tick);
    }

    let ticks: Vec<u64> = boundaries.into_iter().collect();
    let mut raw_segments: Vec<CoverageSegment> = Vec::new();
    let mut backfilled_gap_count = 0usize;
    let mut silence_gap_count = 0usize;

    for pair in ticks.windows(2) {
        let seg_start = pair[0];
        let seg_end = pair[1];
        if seg_start >= seg_end {
            continue;
        }

        let winner = ordered
            .iter()
            .filter(|s| s.start_tick <= seg_start && s.end_tick >= seg_end)
            .max_by_key(|s| (s.priority, s.lane_id, s.slice_id));

        if let Some(sel) = winner {
            raw_segments.push(CoverageSegment {
                start_tick: seg_start,
                end_tick: seg_end,
                lane_id: Some(sel.lane_id),
                slice_id: Some(sel.slice_id),
                origin: SegmentOrigin::ActiveSelection,
            });
        } else {
            match gap_policy {
                GapBackfillPolicy::RejectGaps => {
                    return Err(CompingSpecError::UncoveredGap {
                        gap_start: seg_start,
                        gap_end: seg_end,
                    });
                }
                GapBackfillPolicy::FillFromFallbackLane => {
                    backfilled_gap_count += 1;
                    raw_segments.push(CoverageSegment {
                        start_tick: seg_start,
                        end_tick: seg_end,
                        lane_id: fallback_lane_id,
                        slice_id: None,
                        origin: SegmentOrigin::FallbackBackfill,
                    });
                }
                GapBackfillPolicy::LeaveSilence => {
                    silence_gap_count += 1;
                    raw_segments.push(CoverageSegment {
                        start_tick: seg_start,
                        end_tick: seg_end,
                        lane_id: None,
                        slice_id: None,
                        origin: SegmentOrigin::SilenceGap,
                    });
                }
            }
        }
    }

    let mut merged: Vec<CoverageSegment> = Vec::with_capacity(raw_segments.len());
    for seg in raw_segments {
        if let Some(last) = merged.last_mut()
            && last.end_tick == seg.start_tick
            && last.lane_id == seg.lane_id
            && last.slice_id == seg.slice_id
            && last.origin == seg.origin
        {
            last.end_tick = seg.end_tick;
            continue;
        }
        merged.push(seg);
    }

    Ok(CompCoveragePlan {
        range_start_tick,
        range_end_tick,
        segments: merged,
        backfilled_gap_count,
        silence_gap_count,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompVersionSnapshot {
    pub track_id: u64,
    pub version_id: u64,
    pub clock: TimelineClockSpec,
    pub range_start_tick: u64,
    pub range_end_tick: u64,
    pub segments: Vec<CoverageSegment>,
    pub seam_crossfades: Vec<CrossfadeSpec>,
    pub expected_checksum: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompVersionSet {
    pub track_id: u64,
    pub active_version_id: u64,
    pub versions: Vec<CompVersionSnapshot>,
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn curve_code(curve: CrossfadeCurve) -> u8 {
    match curve {
        CrossfadeCurve::EqualPower => 1,
        CrossfadeCurve::Linear => 2,
        CrossfadeCurve::SCurve => 3,
        CrossfadeCurve::Logarithmic => 4,
    }
}

fn origin_code(origin: SegmentOrigin) -> u8 {
    match origin {
        SegmentOrigin::ActiveSelection => 1,
        SegmentOrigin::FallbackBackfill => 2,
        SegmentOrigin::SilenceGap => 3,
    }
}

pub fn compute_snapshot_checksum(snapshot: &CompVersionSnapshot) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    fnv1a_update(&mut hash, &snapshot.track_id.to_le_bytes());
    fnv1a_update(&mut hash, &snapshot.version_id.to_le_bytes());
    fnv1a_update(&mut hash, &snapshot.clock.sample_rate_hz.to_le_bytes());
    fnv1a_update(&mut hash, &snapshot.clock.ppq.to_le_bytes());
    fnv1a_update(&mut hash, &snapshot.clock.bpm.to_bits().to_le_bytes());
    fnv1a_update(&mut hash, &snapshot.range_start_tick.to_le_bytes());
    fnv1a_update(&mut hash, &snapshot.range_end_tick.to_le_bytes());
    fnv1a_update(&mut hash, &(snapshot.segments.len() as u64).to_le_bytes());
    for seg in &snapshot.segments {
        fnv1a_update(&mut hash, &seg.start_tick.to_le_bytes());
        fnv1a_update(&mut hash, &seg.end_tick.to_le_bytes());
        fnv1a_update(&mut hash, &[origin_code(seg.origin)]);
        match seg.lane_id {
            Some(id) => {
                fnv1a_update(&mut hash, &[1]);
                fnv1a_update(&mut hash, &id.to_le_bytes());
            }
            None => fnv1a_update(&mut hash, &[0]),
        }
        match seg.slice_id {
            Some(id) => {
                fnv1a_update(&mut hash, &[1]);
                fnv1a_update(&mut hash, &id.to_le_bytes());
            }
            None => fnv1a_update(&mut hash, &[0]),
        }
    }
    fnv1a_update(
        &mut hash,
        &(snapshot.seam_crossfades.len() as u64).to_le_bytes(),
    );
    for cf in &snapshot.seam_crossfades {
        fnv1a_update(&mut hash, &cf.seam_tick.to_le_bytes());
        fnv1a_update(&mut hash, &cf.duration_ms.to_bits().to_le_bytes());
        fnv1a_update(&mut hash, &[curve_code(cf.curve)]);
        fnv1a_update(&mut hash, &[u8::from(cf.require_handles)]);
    }
    hash
}

pub fn validate_comp_snapshot(snapshot: &CompVersionSnapshot) -> Result<u64, CompingSpecError> {
    snapshot.clock.validate()?;
    if snapshot.range_start_tick >= snapshot.range_end_tick {
        return Err(CompingSpecError::InvalidCoverageRange {
            start_tick: snapshot.range_start_tick,
            end_tick: snapshot.range_end_tick,
        });
    }
    if snapshot.segments.len() > MAX_SLICES_PER_VERSION {
        return Err(CompingSpecError::TooManySlicesInVersion {
            version_id: snapshot.version_id,
            count: snapshot.segments.len(),
            max_count: MAX_SLICES_PER_VERSION,
        });
    }

    let mut expected_cursor = snapshot.range_start_tick;
    for (idx, seg) in snapshot.segments.iter().enumerate() {
        if seg.start_tick != expected_cursor {
            return Err(CompingSpecError::NonContiguousCoverage {
                index: idx,
                expected_start: expected_cursor,
                actual_start: seg.start_tick,
            });
        }
        if seg.start_tick >= seg.end_tick {
            return Err(CompingSpecError::InvalidCoverageRange {
                start_tick: seg.start_tick,
                end_tick: seg.end_tick,
            });
        }
        expected_cursor = seg.end_tick;
    }
    if expected_cursor != snapshot.range_end_tick {
        return Err(CompingSpecError::UncoveredGap {
            gap_start: expected_cursor,
            gap_end: snapshot.range_end_tick,
        });
    }

    let expected_seams = snapshot.segments.len().saturating_sub(1);
    if snapshot.seam_crossfades.len() != expected_seams {
        return Err(CompingSpecError::InvalidSeamCount {
            expected: expected_seams,
            actual: snapshot.seam_crossfades.len(),
        });
    }
    for (idx, cf) in snapshot.seam_crossfades.iter().enumerate() {
        let seam_tick = snapshot.segments[idx].end_tick;
        if cf.seam_tick != seam_tick {
            return Err(CompingSpecError::SeamTickMismatch {
                index: idx,
                expected_tick: seam_tick,
                actual_tick: cf.seam_tick,
            });
        }
        if !cf.duration_ms.is_finite()
            || cf.duration_ms < MIN_CROSSFADE_MS
            || cf.duration_ms > MAX_CROSSFADE_MS
        {
            return Err(CompingSpecError::InvalidCrossfadeDuration {
                duration_ms: cf.duration_ms,
                min_ms: MIN_CROSSFADE_MS,
                max_ms: MAX_CROSSFADE_MS,
            });
        }
    }

    let actual_checksum = compute_snapshot_checksum(snapshot);
    if actual_checksum != snapshot.expected_checksum {
        return Err(CompingSpecError::ChecksumMismatch {
            expected: snapshot.expected_checksum,
            actual: actual_checksum,
        });
    }

    Ok(actual_checksum)
}

pub fn validate_version_set(set: &CompVersionSet) -> Result<BTreeMap<u64, u64>, CompingSpecError> {
    if set.versions.len() > MAX_VERSIONS_PER_TRACK {
        return Err(CompingSpecError::TooManyVersions {
            count: set.versions.len(),
            max_count: MAX_VERSIONS_PER_TRACK,
        });
    }
    let mut checksums = BTreeMap::new();
    for version in &set.versions {
        if checksums.contains_key(&version.version_id) {
            return Err(CompingSpecError::DuplicateVersionId {
                version_id: version.version_id,
            });
        }
        let sum = validate_comp_snapshot(version)?;
        checksums.insert(version.version_id, sum);
    }
    if !checksums.contains_key(&set.active_version_id) {
        return Err(CompingSpecError::ActiveVersionNotFound {
            active_version_id: set.active_version_id,
        });
    }
    Ok(checksums)
}

#[cfg(test)]
mod tests;
