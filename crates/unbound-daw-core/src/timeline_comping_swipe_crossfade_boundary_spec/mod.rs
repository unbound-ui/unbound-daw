use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_CROSSFADE_MS: f64 = 10.0;
const MIN_CROSSFADE_MS: f64 = 2.0;
const MAX_CROSSFADE_MS: f64 = 50.0;
const DEFAULT_SNAP_RADIUS_MS: f64 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum BoundaryCurveKind {
    #[default]
    EqualPower,
    Linear,
    SCurve,
    Logarithmic,
}

impl BoundaryCurveKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EqualPower => "等功率",
            Self::Linear => "线性",
            Self::SCurve => "S 型曲线",
            Self::Logarithmic => "对数",
        }
    }

    pub fn eval_gains(self, position: f64) -> Result<(f64, f64), CompingBoundaryError> {
        if !position.is_finite() || !(0.0..=1.0).contains(&position) {
            return Err(CompingBoundaryError::InvalidPosition);
        }
        let (out_gain, in_gain) = match self {
            Self::EqualPower => {
                let angle = position * core::f64::consts::FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            Self::Linear => (1.0 - position, position),
            Self::SCurve => {
                let eased = 0.5 - 0.5 * (position * core::f64::consts::PI).cos();
                (1.0 - eased, eased)
            }
            Self::Logarithmic => {
                let in_val = (1.0 + 9.0 * position).log10();
                let out_val = (1.0 + 9.0 * (1.0 - position)).log10();
                (out_val, in_val)
            }
        };
        Ok((out_gain, in_gain))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OverlapTrimPolicy {
    #[default]
    AutoCrossfade,
    TrimOutgoing,
    TrimIncoming,
    RejectOverlap,
}

impl OverlapTrimPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AutoCrossfade => "自动交叉淡化",
            Self::TrimOutgoing => "裁剪前一片段",
            Self::TrimIncoming => "裁剪后一片段",
            Self::RejectOverlap => "拒绝重叠",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwipeRegion {
    pub region_id: u64,
    pub take_lane_id: u64,
    pub start_frame: u64,
    pub end_frame: u64,
    pub source_offset_frames: u64,
    pub pre_handle_frames: u64,
    pub post_handle_frames: u64,
}

impl SwipeRegion {
    pub fn len_frames(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }

    pub fn validate(&self) -> Result<(), CompingBoundaryError> {
        if self.end_frame <= self.start_frame {
            return Err(CompingBoundaryError::InvalidRegionRange {
                region_id: self.region_id,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeRequest {
    pub duration_ms: f64,
    pub min_ms: f64,
    pub max_ms: f64,
    pub curve: BoundaryCurveKind,
    pub zero_cross_snap: bool,
    pub snap_radius_ms: f64,
    pub center_bias: f64,
}

impl Default for CrossfadeRequest {
    fn default() -> Self {
        Self {
            duration_ms: DEFAULT_CROSSFADE_MS,
            min_ms: MIN_CROSSFADE_MS,
            max_ms: MAX_CROSSFADE_MS,
            curve: BoundaryCurveKind::EqualPower,
            zero_cross_snap: true,
            snap_radius_ms: DEFAULT_SNAP_RADIUS_MS,
            center_bias: 0.0,
        }
    }
}

impl CrossfadeRequest {
    pub fn validate(&self) -> Result<(), CompingBoundaryError> {
        if !self.duration_ms.is_finite()
            || !self.min_ms.is_finite()
            || !self.max_ms.is_finite()
            || !self.snap_radius_ms.is_finite()
            || !self.center_bias.is_finite()
        {
            return Err(CompingBoundaryError::NonFiniteParameter);
        }
        if self.min_ms <= 0.0 || self.max_ms < self.min_ms || self.snap_radius_ms < 0.0 {
            return Err(CompingBoundaryError::InvalidDurationBounds);
        }
        if !(-1.0..=1.0).contains(&self.center_bias) {
            return Err(CompingBoundaryError::InvalidCenterBias);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeamCrossfadePlan {
    pub seam_id: u64,
    pub left_region_id: u64,
    pub right_region_id: u64,
    pub left_take_lane_id: u64,
    pub right_take_lane_id: u64,
    pub boundary_frame: u64,
    pub snapped_frame: u64,
    pub window_start_frame: u64,
    pub window_end_frame: u64,
    pub duration_frames: u64,
    pub duration_ms: f64,
    pub clamped_by_clip_length: bool,
    pub clamped_by_bounds: bool,
    pub curve: BoundaryCurveKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrimAdjustment {
    pub region_id: u64,
    pub old_start_frame: u64,
    pub old_end_frame: u64,
    pub new_start_frame: u64,
    pub new_end_frame: u64,
    pub source_offset_delta: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompBoundaryPlan {
    pub sample_rate_hz: u32,
    pub regions: BTreeMap<u64, SwipeRegion>,
    pub seams: BTreeMap<u64, SeamCrossfadePlan>,
    pub trims: Vec<TrimAdjustment>,
    pub active_take_lanes: BTreeSet<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompingBoundaryError {
    InvalidSampleRate,
    InvalidRegionRange {
        region_id: u64,
    },
    DuplicateRegionId(u64),
    OverlapRejected {
        left_region_id: u64,
        right_region_id: u64,
    },
    InsufficientHandle {
        region_id: u64,
        required: u64,
        available: u64,
    },
    NonFiniteParameter,
    InvalidDurationBounds,
    InvalidCenterBias,
    InvalidPosition,
    RegionNotFound(u64),
    InvalidSlideTarget,
    FrameOverflow,
}

impl fmt::Display for CompingBoundaryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => write!(f, "采样率必须大于零"),
            Self::InvalidRegionRange { region_id } => {
                write!(f, "片段 {region_id} 的起止帧范围无效")
            }
            Self::DuplicateRegionId(region_id) => {
                write!(f, "存在重复的片段编号：{region_id}")
            }
            Self::OverlapRejected {
                left_region_id,
                right_region_id,
            } => {
                write!(
                    f,
                    "片段 {left_region_id} 与片段 {right_region_id} 发生重叠且当前策略禁止重叠"
                )
            }
            Self::InsufficientHandle {
                region_id,
                required,
                available,
            } => {
                write!(
                    f,
                    "片段 {region_id} 可用余量不足（需要 {required} 帧，可用 {available} 帧）"
                )
            }
            Self::NonFiniteParameter => write!(f, "交叉淡化参数包含非有限数值"),
            Self::InvalidDurationBounds => write!(f, "交叉淡化时长上下界无效"),
            Self::InvalidCenterBias => {
                write!(f, "交叉淡化中心偏移必须位于 -1.0 至 1.0 之间")
            }
            Self::InvalidPosition => {
                write!(f, "归一化曲线位置必须位于 0.0 至 1.0 之间")
            }
            Self::RegionNotFound(region_id) => {
                write!(f, "找不到指定片段编号：{region_id}")
            }
            Self::InvalidSlideTarget => write!(f, "接缝滑移目标帧超出相邻片段安全范围"),
            Self::FrameOverflow => write!(f, "帧位置计算发生溢出"),
        }
    }
}

impl std::error::Error for CompingBoundaryError {}

pub fn default_crossfade_ms() -> f64 {
    DEFAULT_CROSSFADE_MS
}

pub fn min_crossfade_ms() -> f64 {
    MIN_CROSSFADE_MS
}

pub fn max_crossfade_ms() -> f64 {
    MAX_CROSSFADE_MS
}

pub fn ms_to_frames(duration_ms: f64, sample_rate_hz: u32) -> Result<u64, CompingBoundaryError> {
    if sample_rate_hz == 0 {
        return Err(CompingBoundaryError::InvalidSampleRate);
    }
    if !duration_ms.is_finite() || duration_ms < 0.0 {
        return Err(CompingBoundaryError::NonFiniteParameter);
    }
    let frames = (duration_ms * f64::from(sample_rate_hz) / 1000.0).round();
    if !frames.is_finite() || frames > u64::MAX as f64 {
        return Err(CompingBoundaryError::FrameOverflow);
    }
    Ok(frames as u64)
}

pub fn frames_to_ms(frames: u64, sample_rate_hz: u32) -> Result<f64, CompingBoundaryError> {
    if sample_rate_hz == 0 {
        return Err(CompingBoundaryError::InvalidSampleRate);
    }
    Ok(frames as f64 * 1000.0 / f64::from(sample_rate_hz))
}

pub fn snap_to_zero_crossing(
    boundary_frame: u64,
    candidates: &[u64],
    max_radius_frames: u64,
) -> u64 {
    let mut best_frame = boundary_frame;
    let mut best_dist = max_radius_frames.saturating_add(1);
    for &candidate in candidates {
        let dist = candidate.abs_diff(boundary_frame);
        if dist <= max_radius_frames && dist < best_dist {
            best_dist = dist;
            best_frame = candidate;
        }
    }
    best_frame
}

pub fn compute_clamped_crossfade_frames(
    request: &CrossfadeRequest,
    sample_rate_hz: u32,
    left_len_frames: u64,
    right_len_frames: u64,
) -> Result<(u64, bool, bool), CompingBoundaryError> {
    request.validate()?;
    let clamped_ms = request.duration_ms.clamp(request.min_ms, request.max_ms);
    let clamped_by_bounds = (clamped_ms - request.duration_ms).abs() > f64::EPSILON;
    let requested_frames = ms_to_frames(clamped_ms, sample_rate_hz)?;
    let left_cap = left_len_frames / 2;
    let right_cap = right_len_frames / 2;
    let max_allowed = left_cap.min(right_cap);
    if requested_frames > max_allowed {
        Ok((max_allowed, true, clamped_by_bounds))
    } else {
        Ok((requested_frames, false, clamped_by_bounds))
    }
}

pub fn resolve_swipe_overlap(
    regions: &[SwipeRegion],
    policy: OverlapTrimPolicy,
) -> Result<(Vec<SwipeRegion>, Vec<TrimAdjustment>), CompingBoundaryError> {
    let mut seen = BTreeSet::new();
    let mut ordered = Vec::with_capacity(regions.len());
    for region in regions {
        region.validate()?;
        if !seen.insert(region.region_id) {
            return Err(CompingBoundaryError::DuplicateRegionId(region.region_id));
        }
        ordered.push(*region);
    }
    ordered.sort_by_key(|r| (r.start_frame, r.region_id));

    let mut trims = Vec::new();
    if ordered.len() < 2 {
        return Ok((ordered, trims));
    }

    for idx in 1..ordered.len() {
        let prev = ordered[idx - 1];
        let curr = ordered[idx];
        if prev.end_frame <= curr.start_frame {
            continue;
        }
        match policy {
            OverlapTrimPolicy::AutoCrossfade => {}
            OverlapTrimPolicy::RejectOverlap => {
                return Err(CompingBoundaryError::OverlapRejected {
                    left_region_id: prev.region_id,
                    right_region_id: curr.region_id,
                });
            }
            OverlapTrimPolicy::TrimOutgoing => {
                if curr.start_frame <= prev.start_frame {
                    return Err(CompingBoundaryError::InvalidRegionRange {
                        region_id: prev.region_id,
                    });
                }
                let removed = prev.end_frame - curr.start_frame;
                ordered[idx - 1].end_frame = curr.start_frame;
                ordered[idx - 1].post_handle_frames =
                    prev.post_handle_frames.saturating_add(removed);
                trims.push(TrimAdjustment {
                    region_id: prev.region_id,
                    old_start_frame: prev.start_frame,
                    old_end_frame: prev.end_frame,
                    new_start_frame: prev.start_frame,
                    new_end_frame: curr.start_frame,
                    source_offset_delta: 0,
                });
            }
            OverlapTrimPolicy::TrimIncoming => {
                if prev.end_frame >= curr.end_frame {
                    return Err(CompingBoundaryError::InvalidRegionRange {
                        region_id: curr.region_id,
                    });
                }
                let delta = prev.end_frame - curr.start_frame;
                let signed_delta =
                    i64::try_from(delta).map_err(|_| CompingBoundaryError::FrameOverflow)?;
                ordered[idx].start_frame = prev.end_frame;
                ordered[idx].source_offset_frames = curr
                    .source_offset_frames
                    .checked_add(delta)
                    .ok_or(CompingBoundaryError::FrameOverflow)?;
                ordered[idx].pre_handle_frames = curr.pre_handle_frames.saturating_add(delta);
                trims.push(TrimAdjustment {
                    region_id: curr.region_id,
                    old_start_frame: curr.start_frame,
                    old_end_frame: curr.end_frame,
                    new_start_frame: prev.end_frame,
                    new_end_frame: curr.end_frame,
                    source_offset_delta: signed_delta,
                });
            }
        }
    }

    Ok((ordered, trims))
}

pub fn build_comp_boundary_plan(
    regions: &[SwipeRegion],
    sample_rate_hz: u32,
    request: &CrossfadeRequest,
    policy: OverlapTrimPolicy,
    zero_cross_candidates: &[u64],
) -> Result<CompBoundaryPlan, CompingBoundaryError> {
    if sample_rate_hz == 0 {
        return Err(CompingBoundaryError::InvalidSampleRate);
    }
    request.validate()?;
    let (resolved, trims) = resolve_swipe_overlap(regions, policy)?;
    let snap_radius_frames = ms_to_frames(request.snap_radius_ms, sample_rate_hz)?;

    let mut region_map = BTreeMap::new();
    let mut active_lanes = BTreeSet::new();
    for region in &resolved {
        region_map.insert(region.region_id, *region);
        active_lanes.insert(region.take_lane_id);
    }

    let mut seams = BTreeMap::new();
    for idx in 1..resolved.len() {
        let left = resolved[idx - 1];
        let right = resolved[idx];
        if left.take_lane_id == right.take_lane_id {
            continue;
        }
        let touches_or_overlaps = left.end_frame >= right.start_frame;
        if !touches_or_overlaps {
            continue;
        }
        let raw_boundary = if left.end_frame > right.start_frame {
            right.start_frame + (left.end_frame - right.start_frame) / 2
        } else {
            left.end_frame
        };
        let snapped = if request.zero_cross_snap {
            let candidate =
                snap_to_zero_crossing(raw_boundary, zero_cross_candidates, snap_radius_frames);
            candidate.clamp(left.start_frame, right.end_frame)
        } else {
            raw_boundary
        };
        let (duration_frames, clamped_by_clip_length, clamped_by_bounds) =
            compute_clamped_crossfade_frames(
                request,
                sample_rate_hz,
                left.len_frames(),
                right.len_frames(),
            )?;
        let bias_ratio = (request.center_bias + 1.0) * 0.5;
        let left_half = (duration_frames as f64 * (1.0 - bias_ratio)).round() as u64;
        let right_half = duration_frames.saturating_sub(left_half);
        let window_start = snapped.saturating_sub(left_half).max(left.start_frame);
        let window_end = snapped.saturating_add(right_half).min(right.end_frame);
        let actual_duration = window_end.saturating_sub(window_start);
        let duration_ms = frames_to_ms(actual_duration, sample_rate_hz)?;
        let seam_id = idx as u64;
        seams.insert(
            seam_id,
            SeamCrossfadePlan {
                seam_id,
                left_region_id: left.region_id,
                right_region_id: right.region_id,
                left_take_lane_id: left.take_lane_id,
                right_take_lane_id: right.take_lane_id,
                boundary_frame: raw_boundary,
                snapped_frame: snapped,
                window_start_frame: window_start,
                window_end_frame: window_end,
                duration_frames: actual_duration,
                duration_ms,
                clamped_by_clip_length,
                clamped_by_bounds,
                curve: request.curve,
            },
        );
    }

    Ok(CompBoundaryPlan {
        sample_rate_hz,
        regions: region_map,
        seams,
        trims,
        active_take_lanes: active_lanes,
    })
}

pub fn trim_region_edge(
    region: &mut SwipeRegion,
    new_start_frame: u64,
    new_end_frame: u64,
) -> Result<TrimAdjustment, CompingBoundaryError> {
    if new_end_frame <= new_start_frame {
        return Err(CompingBoundaryError::InvalidRegionRange {
            region_id: region.region_id,
        });
    }
    let old_start = region.start_frame;
    let old_end = region.end_frame;

    let (new_source_offset, new_pre_handle, source_offset_delta) = if new_start_frame < old_start {
        let extend = old_start - new_start_frame;
        if extend > region.pre_handle_frames {
            return Err(CompingBoundaryError::InsufficientHandle {
                region_id: region.region_id,
                required: extend,
                available: region.pre_handle_frames,
            });
        }
        let signed = i64::try_from(extend).map_err(|_| CompingBoundaryError::FrameOverflow)?;
        (
            region.source_offset_frames.saturating_sub(extend),
            region.pre_handle_frames - extend,
            -signed,
        )
    } else {
        let shrink = new_start_frame - old_start;
        let signed = i64::try_from(shrink).map_err(|_| CompingBoundaryError::FrameOverflow)?;
        (
            region
                .source_offset_frames
                .checked_add(shrink)
                .ok_or(CompingBoundaryError::FrameOverflow)?,
            region.pre_handle_frames.saturating_add(shrink),
            signed,
        )
    };

    let new_post_handle = if new_end_frame > old_end {
        let extend = new_end_frame - old_end;
        if extend > region.post_handle_frames {
            return Err(CompingBoundaryError::InsufficientHandle {
                region_id: region.region_id,
                required: extend,
                available: region.post_handle_frames,
            });
        }
        region.post_handle_frames - extend
    } else {
        let shrink = old_end - new_end_frame;
        region.post_handle_frames.saturating_add(shrink)
    };

    region.start_frame = new_start_frame;
    region.end_frame = new_end_frame;
    region.source_offset_frames = new_source_offset;
    region.pre_handle_frames = new_pre_handle;
    region.post_handle_frames = new_post_handle;

    Ok(TrimAdjustment {
        region_id: region.region_id,
        old_start_frame: old_start,
        old_end_frame: old_end,
        new_start_frame,
        new_end_frame,
        source_offset_delta,
    })
}

pub fn slide_seam_boundary(
    regions: &mut BTreeMap<u64, SwipeRegion>,
    left_id: u64,
    right_id: u64,
    new_boundary_frame: u64,
) -> Result<(TrimAdjustment, TrimAdjustment), CompingBoundaryError> {
    let mut left = *regions
        .get(&left_id)
        .ok_or(CompingBoundaryError::RegionNotFound(left_id))?;
    let mut right = *regions
        .get(&right_id)
        .ok_or(CompingBoundaryError::RegionNotFound(right_id))?;
    let left_start = left.start_frame;
    let right_end = right.end_frame;
    if new_boundary_frame <= left_start || new_boundary_frame >= right_end {
        return Err(CompingBoundaryError::InvalidSlideTarget);
    }
    let left_trim = trim_region_edge(&mut left, left_start, new_boundary_frame)?;
    let right_trim = trim_region_edge(&mut right, new_boundary_frame, right_end)?;
    regions.insert(left_id, left);
    regions.insert(right_id, right);
    Ok((left_trim, right_trim))
}

#[cfg(test)]
mod tests;
