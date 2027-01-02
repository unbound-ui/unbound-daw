use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_MIN_STRETCH_RATIO: f64 = 0.25;
const DEFAULT_MAX_STRETCH_RATIO: f64 = 4.0;
const DEFAULT_MIN_INTERVAL_TICKS: u64 = 12;
const DEFAULT_MAX_MARKERS_PER_CLIP: usize = 512;
const DEFAULT_MAX_TOTAL_RATIO_DRIFT: f64 = 1e-6;
const RATIO_EPSILON: f64 = 1e-9;

pub fn default_min_stretch_ratio() -> f64 {
    DEFAULT_MIN_STRETCH_RATIO
}

pub fn default_max_stretch_ratio() -> f64 {
    DEFAULT_MAX_STRETCH_RATIO
}

pub fn default_min_interval_ticks() -> u64 {
    DEFAULT_MIN_INTERVAL_TICKS
}

pub fn default_max_markers_per_clip() -> usize {
    DEFAULT_MAX_MARKERS_PER_CLIP
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WarpClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WarpMarkerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WarpAnchorRole {
    ClipStart,
    Internal,
    ClipEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WarpClipBounds {
    pub source_start_tick: u64,
    pub source_end_tick: u64,
    pub timeline_start_tick: u64,
    pub timeline_end_tick: u64,
}

impl WarpClipBounds {
    pub fn validate(&self) -> Result<(), WarpStretchError> {
        if self.source_end_tick <= self.source_start_tick
            || self.timeline_end_tick <= self.timeline_start_tick
        {
            return Err(WarpStretchError::InvalidClipBounds);
        }
        Ok(())
    }

    pub fn source_length_ticks(&self) -> u64 {
        self.source_end_tick.saturating_sub(self.source_start_tick)
    }

    pub fn timeline_length_ticks(&self) -> u64 {
        self.timeline_end_tick
            .saturating_sub(self.timeline_start_tick)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarpStretchPolicy {
    pub min_stretch_ratio: f64,
    pub max_stretch_ratio: f64,
    pub min_interval_ticks: u64,
    pub max_markers: usize,
    pub allow_boundary_clamp: bool,
    pub enforce_end_anchors: bool,
    pub max_total_ratio_drift: f64,
}

impl Default for WarpStretchPolicy {
    fn default() -> Self {
        Self {
            min_stretch_ratio: DEFAULT_MIN_STRETCH_RATIO,
            max_stretch_ratio: DEFAULT_MAX_STRETCH_RATIO,
            min_interval_ticks: DEFAULT_MIN_INTERVAL_TICKS,
            max_markers: DEFAULT_MAX_MARKERS_PER_CLIP,
            allow_boundary_clamp: true,
            enforce_end_anchors: true,
            max_total_ratio_drift: DEFAULT_MAX_TOTAL_RATIO_DRIFT,
        }
    }
}

impl WarpStretchPolicy {
    pub fn validate(&self) -> Result<(), WarpStretchError> {
        if !self.min_stretch_ratio.is_finite()
            || !self.max_stretch_ratio.is_finite()
            || !self.max_total_ratio_drift.is_finite()
        {
            return Err(WarpStretchError::NonFiniteParameter);
        }
        if self.min_stretch_ratio <= 0.0
            || self.max_stretch_ratio < self.min_stretch_ratio
            || self.max_total_ratio_drift < 0.0
            || self.min_interval_ticks == 0
            || self.max_markers < 2
        {
            return Err(WarpStretchError::InvalidPolicyRange);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WarpMarker {
    pub id: WarpMarkerId,
    pub source_tick: u64,
    pub timeline_tick: u64,
    pub role: WarpAnchorRole,
    pub locked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarpSegmentReport {
    pub left_marker_id: WarpMarkerId,
    pub right_marker_id: WarpMarkerId,
    pub source_span_ticks: u64,
    pub timeline_span_ticks: u64,
    pub stretch_ratio: f64,
    pub within_limits: bool,
    pub clamped_ratio: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarpClampReason {
    ClippedToClipStart,
    ClippedToClipEnd,
    ShiftedForMinInterval,
    ClampedToMinStretchRatio,
    ClampedToMaxStretchRatio,
    RemovedDuringCrop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WarpBoundaryAdjustment {
    pub marker_id: WarpMarkerId,
    pub original_timeline_tick: u64,
    pub adjusted_timeline_tick: u64,
    pub reason: WarpClampReason,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WarpAuditReport {
    pub clip_id: WarpClipId,
    pub marker_count: usize,
    pub segments: Vec<WarpSegmentReport>,
    pub min_observed_ratio: f64,
    pub max_observed_ratio: f64,
    pub overall_ratio: f64,
    pub is_valid: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WarpMoveOutcome {
    pub marker_id: WarpMarkerId,
    pub requested_timeline_tick: u64,
    pub applied_timeline_tick: u64,
    pub adjustments: Vec<WarpBoundaryAdjustment>,
    pub left_ratio: Option<f64>,
    pub right_ratio: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum WarpStretchError {
    InvalidPolicyRange,
    NonFiniteParameter,
    InvalidClipBounds,
    DuplicateMarkerId(WarpMarkerId),
    MarkerLimitExceeded {
        max_markers: usize,
        actual: usize,
    },
    MarkerNotFound(WarpMarkerId),
    MarkerLocked(WarpMarkerId),
    BoundaryAnchorProtected(WarpMarkerId),
    NonMonotonicSourceOrder {
        prev_id: WarpMarkerId,
        next_id: WarpMarkerId,
    },
    NonMonotonicTimelineOrder {
        prev_id: WarpMarkerId,
        next_id: WarpMarkerId,
    },
    IntervalTooShort {
        left_id: WarpMarkerId,
        right_id: WarpMarkerId,
        min_ticks: u64,
        actual_ticks: u64,
    },
    SourceOutOfBounds {
        marker_id: WarpMarkerId,
        tick: u64,
        start: u64,
        end: u64,
    },
    TimelineOutOfBounds {
        marker_id: WarpMarkerId,
        tick: u64,
        start: u64,
        end: u64,
    },
    StretchRatioBelowMin {
        left_id: WarpMarkerId,
        right_id: WarpMarkerId,
        ratio: f64,
        min_ratio: f64,
    },
    StretchRatioAboveMax {
        left_id: WarpMarkerId,
        right_id: WarpMarkerId,
        ratio: f64,
        max_ratio: f64,
    },
    InsufficientMarkers {
        actual: usize,
    },
    MissingBoundaryAnchor,
    BoundaryCropEmpty,
    TickArithmeticOverflow,
}

impl fmt::Display for WarpStretchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicyRange => write!(
                f,
                "拉伸比限幅策略范围无效，最小比例必须大于零且不大于最大比例"
            ),
            Self::NonFiniteParameter => write!(f, "拉伸参数包含非有限数值"),
            Self::InvalidClipBounds => write!(f, "片段源区间或时间线区间起止无效"),
            Self::DuplicateMarkerId(id) => write!(f, "锚点编号重复：{}", id.0),
            Self::MarkerLimitExceeded {
                max_markers,
                actual,
            } => write!(f, "锚点数量超过上限：当前 {}，上限 {}", actual, max_markers),
            Self::MarkerNotFound(id) => write!(f, "找不到指定的 Warp 锚点：{}", id.0),
            Self::MarkerLocked(id) => write!(f, "目标 Warp 锚点已锁定，无法移动：{}", id.0),
            Self::BoundaryAnchorProtected(id) => {
                write!(f, "首尾边界锚点受保护，不可删除或越界移动：{}", id.0)
            }
            Self::NonMonotonicSourceOrder { prev_id, next_id } => {
                write!(
                    f,
                    "源时间轴锚点未保持严格单调递增：{} -> {}",
                    prev_id.0, next_id.0
                )
            }
            Self::NonMonotonicTimelineOrder { prev_id, next_id } => {
                write!(
                    f,
                    "目标时间线锚点未保持严格单调递增：{} -> {}",
                    prev_id.0, next_id.0
                )
            }
            Self::IntervalTooShort {
                left_id,
                right_id,
                min_ticks,
                actual_ticks,
            } => write!(
                f,
                "相邻锚点区间过短：{} -> {}，当前 {}，最小允许 {}",
                left_id.0, right_id.0, actual_ticks, min_ticks
            ),
            Self::SourceOutOfBounds {
                marker_id,
                tick,
                start,
                end,
            } => write!(
                f,
                "锚点源位置超出片段边界：{}，位置 {}，允许范围 {}..={}",
                marker_id.0, tick, start, end
            ),
            Self::TimelineOutOfBounds {
                marker_id,
                tick,
                start,
                end,
            } => write!(
                f,
                "锚点时间线位置超出片段边界：{}，位置 {}，允许范围 {}..={}",
                marker_id.0, tick, start, end
            ),
            Self::StretchRatioBelowMin {
                left_id,
                right_id,
                ratio,
                min_ratio,
            } => write!(
                f,
                "区间拉伸比低于最小限幅：{} -> {}，当前 {:.4}，最小允许 {:.4}",
                left_id.0, right_id.0, ratio, min_ratio
            ),
            Self::StretchRatioAboveMax {
                left_id,
                right_id,
                ratio,
                max_ratio,
            } => write!(
                f,
                "区间拉伸比超过最大限幅：{} -> {}，当前 {:.4}，最大允许 {:.4}",
                left_id.0, right_id.0, ratio, max_ratio
            ),
            Self::InsufficientMarkers { actual } => {
                write!(f, "有效 Warp 锚点数量不足：当前 {}，至少需要 2 个", actual)
            }
            Self::MissingBoundaryAnchor => write!(f, "缺少片段起始或结束边界锚点"),
            Self::BoundaryCropEmpty => write!(f, "裁剪后的时间线窗口为空或与片段无交集"),
            Self::TickArithmeticOverflow => write!(f, "时间位置计算发生溢出"),
        }
    }
}

impl std::error::Error for WarpStretchError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WarpMarkerSet {
    pub clip_id: WarpClipId,
    pub bounds: WarpClipBounds,
    pub markers: BTreeMap<WarpMarkerId, WarpMarker>,
}

impl WarpMarkerSet {
    pub fn new(clip_id: WarpClipId, bounds: WarpClipBounds) -> Result<Self, WarpStretchError> {
        bounds.validate()?;
        Ok(Self {
            clip_id,
            bounds,
            markers: BTreeMap::new(),
        })
    }

    pub fn with_default_endpoints(
        clip_id: WarpClipId,
        bounds: WarpClipBounds,
        start_id: WarpMarkerId,
        end_id: WarpMarkerId,
    ) -> Result<Self, WarpStretchError> {
        bounds.validate()?;
        if start_id == end_id {
            return Err(WarpStretchError::DuplicateMarkerId(start_id));
        }
        let mut markers = BTreeMap::new();
        markers.insert(
            start_id,
            WarpMarker {
                id: start_id,
                source_tick: bounds.source_start_tick,
                timeline_tick: bounds.timeline_start_tick,
                role: WarpAnchorRole::ClipStart,
                locked: true,
            },
        );
        markers.insert(
            end_id,
            WarpMarker {
                id: end_id,
                source_tick: bounds.source_end_tick,
                timeline_tick: bounds.timeline_end_tick,
                role: WarpAnchorRole::ClipEnd,
                locked: true,
            },
        );
        Ok(Self {
            clip_id,
            bounds,
            markers,
        })
    }

    pub fn insert_marker(
        &mut self,
        marker: WarpMarker,
        policy: &WarpStretchPolicy,
    ) -> Result<(), WarpStretchError> {
        policy.validate()?;
        if self.markers.contains_key(&marker.id) {
            return Err(WarpStretchError::DuplicateMarkerId(marker.id));
        }
        let next_count = self.markers.len().saturating_add(1);
        if next_count > policy.max_markers {
            return Err(WarpStretchError::MarkerLimitExceeded {
                max_markers: policy.max_markers,
                actual: next_count,
            });
        }
        self.check_single_bounds(&marker)?;
        let mut candidate = self.clone();
        candidate.markers.insert(marker.id, marker);
        if candidate.markers.len() >= 2 {
            let ordered = candidate.ordered_by_source();
            candidate.check_monotonic_and_ratios(&ordered, policy, false)?;
        }
        self.markers.insert(marker.id, marker);
        Ok(())
    }

    pub fn remove_marker(&mut self, id: WarpMarkerId) -> Result<WarpMarker, WarpStretchError> {
        let marker = self
            .markers
            .get(&id)
            .copied()
            .ok_or(WarpStretchError::MarkerNotFound(id))?;
        if matches!(
            marker.role,
            WarpAnchorRole::ClipStart | WarpAnchorRole::ClipEnd
        ) {
            return Err(WarpStretchError::BoundaryAnchorProtected(id));
        }
        if marker.locked {
            return Err(WarpStretchError::MarkerLocked(id));
        }
        self.markers
            .remove(&id)
            .ok_or(WarpStretchError::MarkerNotFound(id))
    }

    pub fn ordered_by_source(&self) -> Vec<WarpMarker> {
        let mut items: Vec<WarpMarker> = self.markers.values().copied().collect();
        items.sort_by_key(|m| (m.source_tick, m.id));
        items
    }

    pub fn ordered_by_timeline(&self) -> Vec<WarpMarker> {
        let mut items: Vec<WarpMarker> = self.markers.values().copied().collect();
        items.sort_by_key(|m| (m.timeline_tick, m.id));
        items
    }

    pub fn locked_ids(&self) -> BTreeSet<WarpMarkerId> {
        self.markers
            .values()
            .filter(|m| m.locked)
            .map(|m| m.id)
            .collect()
    }

    pub fn clamp_stretch_ratio(
        ratio: f64,
        policy: &WarpStretchPolicy,
    ) -> Result<f64, WarpStretchError> {
        policy.validate()?;
        if !ratio.is_finite() {
            return Err(WarpStretchError::NonFiniteParameter);
        }
        Ok(ratio.clamp(policy.min_stretch_ratio, policy.max_stretch_ratio))
    }

    pub fn validate(
        &self,
        policy: &WarpStretchPolicy,
    ) -> Result<WarpAuditReport, WarpStretchError> {
        policy.validate()?;
        self.bounds.validate()?;
        if self.markers.len() > policy.max_markers {
            return Err(WarpStretchError::MarkerLimitExceeded {
                max_markers: policy.max_markers,
                actual: self.markers.len(),
            });
        }
        if self.markers.len() < 2 {
            return Err(WarpStretchError::InsufficientMarkers {
                actual: self.markers.len(),
            });
        }
        for marker in self.markers.values() {
            self.check_single_bounds(marker)?;
        }
        let ordered = self.ordered_by_source();
        if policy.enforce_end_anchors {
            let first = ordered
                .first()
                .ok_or(WarpStretchError::MissingBoundaryAnchor)?;
            let last = ordered
                .last()
                .ok_or(WarpStretchError::MissingBoundaryAnchor)?;
            if first.role != WarpAnchorRole::ClipStart
                || first.source_tick != self.bounds.source_start_tick
                || first.timeline_tick != self.bounds.timeline_start_tick
                || last.role != WarpAnchorRole::ClipEnd
                || last.source_tick != self.bounds.source_end_tick
                || last.timeline_tick != self.bounds.timeline_end_tick
            {
                return Err(WarpStretchError::MissingBoundaryAnchor);
            }
        }
        let segments = self.check_monotonic_and_ratios(&ordered, policy, true)?;
        let mut min_observed = f64::INFINITY;
        let mut max_observed = 0.0_f64;
        for seg in &segments {
            if seg.stretch_ratio < min_observed {
                min_observed = seg.stretch_ratio;
            }
            if seg.stretch_ratio > max_observed {
                max_observed = seg.stretch_ratio;
            }
        }
        let overall_ratio =
            self.bounds.timeline_length_ticks() as f64 / self.bounds.source_length_ticks() as f64;
        Ok(WarpAuditReport {
            clip_id: self.clip_id,
            marker_count: ordered.len(),
            segments,
            min_observed_ratio: min_observed,
            max_observed_ratio: max_observed,
            overall_ratio,
            is_valid: true,
        })
    }

    pub fn detect_ratio_violations(
        &self,
        policy: &WarpStretchPolicy,
    ) -> Result<Vec<WarpSegmentReport>, WarpStretchError> {
        policy.validate()?;
        self.bounds.validate()?;
        let ordered = self.ordered_by_source();
        if ordered.len() < 2 {
            return Err(WarpStretchError::InsufficientMarkers {
                actual: ordered.len(),
            });
        }
        let mut violations = Vec::new();
        for pair in ordered.windows(2) {
            let left = pair[0];
            let right = pair[1];
            let source_span = right.source_tick.saturating_sub(left.source_tick);
            let timeline_span = right.timeline_tick.saturating_sub(left.timeline_tick);
            if source_span == 0 {
                return Err(WarpStretchError::NonMonotonicSourceOrder {
                    prev_id: left.id,
                    next_id: right.id,
                });
            }
            if right.timeline_tick <= left.timeline_tick {
                return Err(WarpStretchError::NonMonotonicTimelineOrder {
                    prev_id: left.id,
                    next_id: right.id,
                });
            }
            let ratio = timeline_span as f64 / source_span as f64;
            let clamped = ratio.clamp(policy.min_stretch_ratio, policy.max_stretch_ratio);
            let within = ratio + RATIO_EPSILON >= policy.min_stretch_ratio
                && ratio - RATIO_EPSILON <= policy.max_stretch_ratio;
            if !within {
                violations.push(WarpSegmentReport {
                    left_marker_id: left.id,
                    right_marker_id: right.id,
                    source_span_ticks: source_span,
                    timeline_span_ticks: timeline_span,
                    stretch_ratio: ratio,
                    within_limits: false,
                    clamped_ratio: clamped,
                });
            }
        }
        Ok(violations)
    }

    pub fn move_marker_timeline(
        &mut self,
        id: WarpMarkerId,
        target_tick: u64,
        policy: &WarpStretchPolicy,
    ) -> Result<WarpMoveOutcome, WarpStretchError> {
        policy.validate()?;
        let ordered = self.ordered_by_source();
        let idx = ordered
            .iter()
            .position(|m| m.id == id)
            .ok_or(WarpStretchError::MarkerNotFound(id))?;
        let current = ordered[idx];
        if current.locked {
            return Err(WarpStretchError::MarkerLocked(id));
        }
        if matches!(
            current.role,
            WarpAnchorRole::ClipStart | WarpAnchorRole::ClipEnd
        ) || idx == 0
            || idx + 1 >= ordered.len()
        {
            return Err(WarpStretchError::BoundaryAnchorProtected(id));
        }

        let left = ordered[idx - 1];
        let right = ordered[idx + 1];

        let left_src_span = current.source_tick.saturating_sub(left.source_tick);
        let right_src_span = right.source_tick.saturating_sub(current.source_tick);
        if left_src_span == 0 {
            return Err(WarpStretchError::NonMonotonicSourceOrder {
                prev_id: left.id,
                next_id: current.id,
            });
        }
        if right_src_span == 0 {
            return Err(WarpStretchError::NonMonotonicSourceOrder {
                prev_id: current.id,
                next_id: right.id,
            });
        }

        let mut applied = target_tick;
        let mut adjustments = Vec::new();

        if !policy.allow_boundary_clamp {
            if target_tick < self.bounds.timeline_start_tick
                || target_tick > self.bounds.timeline_end_tick
            {
                return Err(WarpStretchError::TimelineOutOfBounds {
                    marker_id: id,
                    tick: target_tick,
                    start: self.bounds.timeline_start_tick,
                    end: self.bounds.timeline_end_tick,
                });
            }
            if target_tick <= left.timeline_tick {
                return Err(WarpStretchError::NonMonotonicTimelineOrder {
                    prev_id: left.id,
                    next_id: id,
                });
            }
            if target_tick >= right.timeline_tick {
                return Err(WarpStretchError::NonMonotonicTimelineOrder {
                    prev_id: id,
                    next_id: right.id,
                });
            }
            let left_tl_span = target_tick.saturating_sub(left.timeline_tick);
            if left_tl_span < policy.min_interval_ticks {
                return Err(WarpStretchError::IntervalTooShort {
                    left_id: left.id,
                    right_id: id,
                    min_ticks: policy.min_interval_ticks,
                    actual_ticks: left_tl_span,
                });
            }
            let right_tl_span = right.timeline_tick.saturating_sub(target_tick);
            if right_tl_span < policy.min_interval_ticks {
                return Err(WarpStretchError::IntervalTooShort {
                    left_id: id,
                    right_id: right.id,
                    min_ticks: policy.min_interval_ticks,
                    actual_ticks: right_tl_span,
                });
            }
            let left_ratio = left_tl_span as f64 / left_src_span as f64;
            if left_ratio + RATIO_EPSILON < policy.min_stretch_ratio {
                return Err(WarpStretchError::StretchRatioBelowMin {
                    left_id: left.id,
                    right_id: id,
                    ratio: left_ratio,
                    min_ratio: policy.min_stretch_ratio,
                });
            }
            if left_ratio - RATIO_EPSILON > policy.max_stretch_ratio {
                return Err(WarpStretchError::StretchRatioAboveMax {
                    left_id: left.id,
                    right_id: id,
                    ratio: left_ratio,
                    max_ratio: policy.max_stretch_ratio,
                });
            }
            let right_ratio = right_tl_span as f64 / right_src_span as f64;
            if right_ratio + RATIO_EPSILON < policy.min_stretch_ratio {
                return Err(WarpStretchError::StretchRatioBelowMin {
                    left_id: id,
                    right_id: right.id,
                    ratio: right_ratio,
                    min_ratio: policy.min_stretch_ratio,
                });
            }
            if right_ratio - RATIO_EPSILON > policy.max_stretch_ratio {
                return Err(WarpStretchError::StretchRatioAboveMax {
                    left_id: id,
                    right_id: right.id,
                    ratio: right_ratio,
                    max_ratio: policy.max_stretch_ratio,
                });
            }
        } else {
            if applied < self.bounds.timeline_start_tick {
                adjustments.push(WarpBoundaryAdjustment {
                    marker_id: id,
                    original_timeline_tick: applied,
                    adjusted_timeline_tick: self.bounds.timeline_start_tick,
                    reason: WarpClampReason::ClippedToClipStart,
                });
                applied = self.bounds.timeline_start_tick;
            } else if applied > self.bounds.timeline_end_tick {
                adjustments.push(WarpBoundaryAdjustment {
                    marker_id: id,
                    original_timeline_tick: applied,
                    adjusted_timeline_tick: self.bounds.timeline_end_tick,
                    reason: WarpClampReason::ClippedToClipEnd,
                });
                applied = self.bounds.timeline_end_tick;
            }

            let interval_lower = left
                .timeline_tick
                .checked_add(policy.min_interval_ticks)
                .ok_or(WarpStretchError::TickArithmeticOverflow)?;
            let interval_upper = right
                .timeline_tick
                .checked_sub(policy.min_interval_ticks)
                .ok_or(WarpStretchError::TickArithmeticOverflow)?;

            if applied < interval_lower {
                adjustments.push(WarpBoundaryAdjustment {
                    marker_id: id,
                    original_timeline_tick: applied,
                    adjusted_timeline_tick: interval_lower,
                    reason: WarpClampReason::ShiftedForMinInterval,
                });
                applied = interval_lower;
            } else if applied > interval_upper {
                adjustments.push(WarpBoundaryAdjustment {
                    marker_id: id,
                    original_timeline_tick: applied,
                    adjusted_timeline_tick: interval_upper,
                    reason: WarpClampReason::ShiftedForMinInterval,
                });
                applied = interval_upper;
            }

            let left_min_span = (left_src_span as f64 * policy.min_stretch_ratio).ceil() as u64;
            let left_max_span = (left_src_span as f64 * policy.max_stretch_ratio).floor() as u64;
            let right_min_span = (right_src_span as f64 * policy.min_stretch_ratio).ceil() as u64;
            let right_max_span = (right_src_span as f64 * policy.max_stretch_ratio).floor() as u64;

            let left_min_tick = left
                .timeline_tick
                .checked_add(left_min_span)
                .ok_or(WarpStretchError::TickArithmeticOverflow)?;
            let left_max_tick = left
                .timeline_tick
                .checked_add(left_max_span)
                .ok_or(WarpStretchError::TickArithmeticOverflow)?;
            let right_min_tick = right.timeline_tick.saturating_sub(right_max_span);
            let right_max_tick = right.timeline_tick.saturating_sub(right_min_span);

            let ratio_lower = left_min_tick.max(right_min_tick).max(interval_lower);
            let ratio_upper = left_max_tick.min(right_max_tick).min(interval_upper);

            if ratio_lower > ratio_upper {
                let left_ratio =
                    applied.saturating_sub(left.timeline_tick) as f64 / left_src_span as f64;
                if left_ratio < policy.min_stretch_ratio {
                    return Err(WarpStretchError::StretchRatioBelowMin {
                        left_id: left.id,
                        right_id: id,
                        ratio: left_ratio,
                        min_ratio: policy.min_stretch_ratio,
                    });
                }
                return Err(WarpStretchError::StretchRatioAboveMax {
                    left_id: left.id,
                    right_id: id,
                    ratio: left_ratio,
                    max_ratio: policy.max_stretch_ratio,
                });
            }

            if applied < ratio_lower {
                let reason = if ratio_lower == left_min_tick {
                    WarpClampReason::ClampedToMinStretchRatio
                } else {
                    WarpClampReason::ClampedToMaxStretchRatio
                };
                adjustments.push(WarpBoundaryAdjustment {
                    marker_id: id,
                    original_timeline_tick: applied,
                    adjusted_timeline_tick: ratio_lower,
                    reason,
                });
                applied = ratio_lower;
            } else if applied > ratio_upper {
                let reason = if ratio_upper == left_max_tick {
                    WarpClampReason::ClampedToMaxStretchRatio
                } else {
                    WarpClampReason::ClampedToMinStretchRatio
                };
                adjustments.push(WarpBoundaryAdjustment {
                    marker_id: id,
                    original_timeline_tick: applied,
                    adjusted_timeline_tick: ratio_upper,
                    reason,
                });
                applied = ratio_upper;
            }
        }

        if let Some(entry) = self.markers.get_mut(&id) {
            entry.timeline_tick = applied;
        }

        let left_ratio =
            Some(applied.saturating_sub(left.timeline_tick) as f64 / left_src_span as f64);
        let right_ratio =
            Some(right.timeline_tick.saturating_sub(applied) as f64 / right_src_span as f64);

        Ok(WarpMoveOutcome {
            marker_id: id,
            requested_timeline_tick: target_tick,
            applied_timeline_tick: applied,
            adjustments,
            left_ratio,
            right_ratio,
        })
    }

    pub fn map_source_to_timeline(&self, source_tick: u64) -> Result<f64, WarpStretchError> {
        let ordered = self.ordered_by_source();
        if ordered.len() < 2 {
            return Err(WarpStretchError::InsufficientMarkers {
                actual: ordered.len(),
            });
        }
        let first = ordered[0];
        let last = ordered[ordered.len() - 1];
        if source_tick < first.source_tick || source_tick > last.source_tick {
            return Err(WarpStretchError::SourceOutOfBounds {
                marker_id: first.id,
                tick: source_tick,
                start: first.source_tick,
                end: last.source_tick,
            });
        }
        for pair in ordered.windows(2) {
            let left = pair[0];
            let right = pair[1];
            if source_tick >= left.source_tick && source_tick <= right.source_tick {
                let src_span = right.source_tick.saturating_sub(left.source_tick);
                if src_span == 0 {
                    return Err(WarpStretchError::NonMonotonicSourceOrder {
                        prev_id: left.id,
                        next_id: right.id,
                    });
                }
                let tl_span = right.timeline_tick.saturating_sub(left.timeline_tick);
                let progress =
                    source_tick.saturating_sub(left.source_tick) as f64 / src_span as f64;
                return Ok(left.timeline_tick as f64 + progress * tl_span as f64);
            }
        }
        Ok(last.timeline_tick as f64)
    }

    pub fn map_timeline_to_source(&self, timeline_tick: u64) -> Result<f64, WarpStretchError> {
        let ordered = self.ordered_by_timeline();
        if ordered.len() < 2 {
            return Err(WarpStretchError::InsufficientMarkers {
                actual: ordered.len(),
            });
        }
        let first = ordered[0];
        let last = ordered[ordered.len() - 1];
        if timeline_tick < first.timeline_tick || timeline_tick > last.timeline_tick {
            return Err(WarpStretchError::TimelineOutOfBounds {
                marker_id: first.id,
                tick: timeline_tick,
                start: first.timeline_tick,
                end: last.timeline_tick,
            });
        }
        for pair in ordered.windows(2) {
            let left = pair[0];
            let right = pair[1];
            if timeline_tick >= left.timeline_tick && timeline_tick <= right.timeline_tick {
                let tl_span = right.timeline_tick.saturating_sub(left.timeline_tick);
                if tl_span == 0 {
                    return Err(WarpStretchError::NonMonotonicTimelineOrder {
                        prev_id: left.id,
                        next_id: right.id,
                    });
                }
                let src_span = right.source_tick.saturating_sub(left.source_tick);
                let progress =
                    timeline_tick.saturating_sub(left.timeline_tick) as f64 / tl_span as f64;
                return Ok(left.source_tick as f64 + progress * src_span as f64);
            }
        }
        Ok(last.source_tick as f64)
    }

    pub fn crop_to_timeline_window(
        &self,
        crop_start: u64,
        crop_end: u64,
        new_start_id: WarpMarkerId,
        new_end_id: WarpMarkerId,
        policy: &WarpStretchPolicy,
    ) -> Result<(Self, Vec<WarpBoundaryAdjustment>), WarpStretchError> {
        policy.validate()?;
        if crop_end <= crop_start {
            return Err(WarpStretchError::BoundaryCropEmpty);
        }
        if new_start_id == new_end_id {
            return Err(WarpStretchError::DuplicateMarkerId(new_start_id));
        }

        let effective_start = crop_start.max(self.bounds.timeline_start_tick);
        let effective_end = crop_end.min(self.bounds.timeline_end_tick);
        if effective_end <= effective_start {
            return Err(WarpStretchError::BoundaryCropEmpty);
        }

        let new_src_start = self.map_timeline_to_source(effective_start)?.round() as u64;
        let new_src_end = self.map_timeline_to_source(effective_end)?.round() as u64;
        if new_src_end <= new_src_start {
            return Err(WarpStretchError::BoundaryCropEmpty);
        }

        let new_bounds = WarpClipBounds {
            source_start_tick: new_src_start,
            source_end_tick: new_src_end,
            timeline_start_tick: effective_start,
            timeline_end_tick: effective_end,
        };

        let mut cropped =
            Self::with_default_endpoints(self.clip_id, new_bounds, new_start_id, new_end_id)?;
        let mut adjustments = Vec::new();

        for marker in self.ordered_by_timeline() {
            if matches!(
                marker.role,
                WarpAnchorRole::ClipStart | WarpAnchorRole::ClipEnd
            ) {
                continue;
            }
            if marker.timeline_tick <= effective_start || marker.timeline_tick >= effective_end {
                adjustments.push(WarpBoundaryAdjustment {
                    marker_id: marker.id,
                    original_timeline_tick: marker.timeline_tick,
                    adjusted_timeline_tick: if marker.timeline_tick <= effective_start {
                        effective_start
                    } else {
                        effective_end
                    },
                    reason: WarpClampReason::RemovedDuringCrop,
                });
                continue;
            }
            let near_start =
                marker.timeline_tick.saturating_sub(effective_start) < policy.min_interval_ticks;
            let near_end =
                effective_end.saturating_sub(marker.timeline_tick) < policy.min_interval_ticks;
            let near_src_start =
                marker.source_tick.saturating_sub(new_src_start) < policy.min_interval_ticks;
            let near_src_end =
                new_src_end.saturating_sub(marker.source_tick) < policy.min_interval_ticks;
            if near_start || near_end || near_src_start || near_src_end {
                adjustments.push(WarpBoundaryAdjustment {
                    marker_id: marker.id,
                    original_timeline_tick: marker.timeline_tick,
                    adjusted_timeline_tick: if near_start || near_src_start {
                        effective_start
                    } else {
                        effective_end
                    },
                    reason: WarpClampReason::RemovedDuringCrop,
                });
                continue;
            }
            if cropped.markers.contains_key(&marker.id) {
                return Err(WarpStretchError::DuplicateMarkerId(marker.id));
            }
            cropped.markers.insert(marker.id, marker);
        }

        cropped.validate(policy)?;
        Ok((cropped, adjustments))
    }

    fn check_single_bounds(&self, marker: &WarpMarker) -> Result<(), WarpStretchError> {
        if marker.source_tick < self.bounds.source_start_tick
            || marker.source_tick > self.bounds.source_end_tick
        {
            return Err(WarpStretchError::SourceOutOfBounds {
                marker_id: marker.id,
                tick: marker.source_tick,
                start: self.bounds.source_start_tick,
                end: self.bounds.source_end_tick,
            });
        }
        if marker.timeline_tick < self.bounds.timeline_start_tick
            || marker.timeline_tick > self.bounds.timeline_end_tick
        {
            return Err(WarpStretchError::TimelineOutOfBounds {
                marker_id: marker.id,
                tick: marker.timeline_tick,
                start: self.bounds.timeline_start_tick,
                end: self.bounds.timeline_end_tick,
            });
        }
        Ok(())
    }

    fn check_monotonic_and_ratios(
        &self,
        ordered: &[WarpMarker],
        policy: &WarpStretchPolicy,
        enforce_ratios: bool,
    ) -> Result<Vec<WarpSegmentReport>, WarpStretchError> {
        let mut reports = Vec::with_capacity(ordered.len().saturating_sub(1));
        for pair in ordered.windows(2) {
            let left = pair[0];
            let right = pair[1];
            if right.source_tick <= left.source_tick {
                return Err(WarpStretchError::NonMonotonicSourceOrder {
                    prev_id: left.id,
                    next_id: right.id,
                });
            }
            if right.timeline_tick <= left.timeline_tick {
                return Err(WarpStretchError::NonMonotonicTimelineOrder {
                    prev_id: left.id,
                    next_id: right.id,
                });
            }
            let source_span = right.source_tick.saturating_sub(left.source_tick);
            let timeline_span = right.timeline_tick.saturating_sub(left.timeline_tick);
            if source_span < policy.min_interval_ticks {
                return Err(WarpStretchError::IntervalTooShort {
                    left_id: left.id,
                    right_id: right.id,
                    min_ticks: policy.min_interval_ticks,
                    actual_ticks: source_span,
                });
            }
            if timeline_span < policy.min_interval_ticks {
                return Err(WarpStretchError::IntervalTooShort {
                    left_id: left.id,
                    right_id: right.id,
                    min_ticks: policy.min_interval_ticks,
                    actual_ticks: timeline_span,
                });
            }
            let ratio = timeline_span as f64 / source_span as f64;
            if !ratio.is_finite() {
                return Err(WarpStretchError::NonFiniteParameter);
            }
            let clamped = ratio.clamp(policy.min_stretch_ratio, policy.max_stretch_ratio);
            let within = ratio + RATIO_EPSILON >= policy.min_stretch_ratio
                && ratio - RATIO_EPSILON <= policy.max_stretch_ratio;
            if enforce_ratios && !within {
                if ratio < policy.min_stretch_ratio {
                    return Err(WarpStretchError::StretchRatioBelowMin {
                        left_id: left.id,
                        right_id: right.id,
                        ratio,
                        min_ratio: policy.min_stretch_ratio,
                    });
                }
                return Err(WarpStretchError::StretchRatioAboveMax {
                    left_id: left.id,
                    right_id: right.id,
                    ratio,
                    max_ratio: policy.max_stretch_ratio,
                });
            }
            reports.push(WarpSegmentReport {
                left_marker_id: left.id,
                right_marker_id: right.id,
                source_span_ticks: source_span,
                timeline_span_ticks: timeline_span,
                stretch_ratio: ratio,
                within_limits: within,
                clamped_ratio: clamped,
            });
        }
        Ok(reports)
    }
}

#[cfg(test)]
mod tests;
