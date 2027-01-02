use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FLOAT_EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WarpMarkerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarpMarkerKind {
    BoundaryAnchor,
    TransientAnchor,
    ManualAnchor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransientPreservationWindow {
    pub pre_transient_samples: u64,
    pub post_transient_samples: u64,
}

impl TransientPreservationWindow {
    pub fn new(
        pre_transient_samples: u64,
        post_transient_samples: u64,
    ) -> Result<Self, WarpMappingError> {
        if pre_transient_samples == 0 && post_transient_samples == 0 {
            return Err(WarpMappingError::InvalidPreservationWindow);
        }
        Ok(Self {
            pre_transient_samples,
            post_transient_samples,
        })
    }

    pub fn bounds_for(&self, center_sample: u64, total_samples: u64) -> (u64, u64) {
        let start = center_sample.saturating_sub(self.pre_transient_samples);
        let end = center_sample
            .saturating_add(self.post_transient_samples)
            .min(total_samples);
        (start, end)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarpMarker {
    pub id: WarpMarkerId,
    pub source_sample: u64,
    pub timeline_beat: f64,
    pub kind: WarpMarkerKind,
    pub transient_strength: f64,
    pub preservation_window: Option<TransientPreservationWindow>,
    pub locked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarpStretchLimits {
    pub min_stretch_ratio: f64,
    pub max_stretch_ratio: f64,
    pub min_segment_source_samples: u64,
    pub min_segment_beats: f64,
    pub protected_min_ratio: f64,
    pub protected_max_ratio: f64,
    pub enforce_protected_ratio: bool,
}

impl WarpStretchLimits {
    pub fn standard() -> Self {
        Self {
            min_stretch_ratio: 0.25,
            max_stretch_ratio: 4.0,
            min_segment_source_samples: 64,
            min_segment_beats: 1.0 / 256.0,
            protected_min_ratio: 0.90,
            protected_max_ratio: 1.10,
            enforce_protected_ratio: true,
        }
    }

    pub fn validate(&self) -> Result<(), WarpMappingError> {
        if !self.min_stretch_ratio.is_finite()
            || !self.max_stretch_ratio.is_finite()
            || !self.min_segment_beats.is_finite()
            || !self.protected_min_ratio.is_finite()
            || !self.protected_max_ratio.is_finite()
        {
            return Err(WarpMappingError::NonFiniteValue);
        }
        if self.min_stretch_ratio <= 0.0
            || self.max_stretch_ratio < self.min_stretch_ratio
            || self.min_segment_source_samples == 0
            || self.min_segment_beats <= 0.0
            || self.protected_min_ratio <= 0.0
            || self.protected_max_ratio < self.protected_min_ratio
            || self.protected_min_ratio < self.min_stretch_ratio
            || self.protected_max_ratio > self.max_stretch_ratio
        {
            return Err(WarpMappingError::InvalidStretchLimits);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarpSegment {
    pub start_marker_id: WarpMarkerId,
    pub end_marker_id: WarpMarkerId,
    pub source_start_sample: u64,
    pub source_end_sample: u64,
    pub timeline_start_beat: f64,
    pub timeline_end_beat: f64,
    pub stretch_ratio: f64,
    pub playback_rate: f64,
    pub effective_bpm: f64,
    pub touches_transient_window: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum QuantizeGridDivision {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    TripletQuarter,
    TripletEighth,
    TripletSixteenth,
    CustomBeats(f64),
}

impl QuantizeGridDivision {
    pub fn step_beats(&self) -> Result<f64, WarpMappingError> {
        let beats = match *self {
            Self::Whole => 4.0,
            Self::Half => 2.0,
            Self::Quarter => 1.0,
            Self::Eighth => 0.5,
            Self::Sixteenth => 0.25,
            Self::ThirtySecond => 0.125,
            Self::TripletQuarter => 2.0 / 3.0,
            Self::TripletEighth => 1.0 / 3.0,
            Self::TripletSixteenth => 1.0 / 6.0,
            Self::CustomBeats(v) => v,
        };
        if !beats.is_finite() || beats <= 0.0 {
            return Err(WarpMappingError::InvalidQuantizeGrid);
        }
        Ok(beats)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuantizeSpec {
    pub division: QuantizeGridDivision,
    pub swing_ratio: f64,
    pub strength: f64,
    pub snap_radius_beats: Option<f64>,
    pub min_transient_strength: f64,
    pub preserve_locked: bool,
    pub clamp_to_stretch_limits: bool,
}

impl QuantizeSpec {
    pub fn validate(&self) -> Result<f64, WarpMappingError> {
        let step = self.division.step_beats()?;
        if !self.swing_ratio.is_finite()
            || !self.strength.is_finite()
            || !self.min_transient_strength.is_finite()
        {
            return Err(WarpMappingError::NonFiniteValue);
        }
        if self.swing_ratio <= 0.0
            || self.swing_ratio >= 1.0
            || self.strength < 0.0
            || self.strength > 1.0
            || self.min_transient_strength < 0.0
            || self.min_transient_strength > 1.0
        {
            return Err(WarpMappingError::InvalidQuantizeGrid);
        }
        if let Some(radius) = self.snap_radius_beats {
            if !radius.is_finite() || radius < 0.0 {
                return Err(WarpMappingError::InvalidQuantizeGrid);
            }
        }
        Ok(step)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuantizeChangeRecord {
    pub id: WarpMarkerId,
    pub old_beat: f64,
    pub target_grid_beat: f64,
    pub applied_beat: f64,
    pub clamped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuantizeReport {
    pub changes: Vec<QuantizeChangeRecord>,
    pub skipped_locked: BTreeSet<WarpMarkerId>,
    pub skipped_below_threshold: BTreeSet<WarpMarkerId>,
    pub skipped_out_of_radius: BTreeSet<WarpMarkerId>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum WarpMappingError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBaseBpm {
        base_bpm: f64,
    },
    InvalidClipDuration {
        source_total_samples: u64,
    },
    InvalidStretchLimits,
    NonFiniteValue,
    DuplicateMarkerId {
        id: WarpMarkerId,
    },
    MarkerNotFound {
        id: WarpMarkerId,
    },
    MarkerLocked {
        id: WarpMarkerId,
    },
    SourceSampleOutOfRange {
        sample: u64,
        total_samples: u64,
    },
    TimelineBeatNegative {
        beat: f64,
    },
    NonMonotonicMapping {
        prev_id: WarpMarkerId,
        next_id: WarpMarkerId,
    },
    StretchRatioOutOfBounds {
        start_id: WarpMarkerId,
        end_id: WarpMarkerId,
        ratio: f64,
        min_ratio: f64,
        max_ratio: f64,
    },
    SegmentTooShort {
        start_id: WarpMarkerId,
        end_id: WarpMarkerId,
    },
    TransientWindowOverlap {
        left_id: WarpMarkerId,
        right_id: WarpMarkerId,
    },
    TransientWindowTear {
        transient_id: WarpMarkerId,
        offending_id: WarpMarkerId,
    },
    TransientWindowStretchViolation {
        transient_id: WarpMarkerId,
        ratio: f64,
        min_ratio: f64,
        max_ratio: f64,
    },
    InvalidTransientStrength {
        strength: f64,
    },
    InvalidPreservationWindow,
    InsufficientMarkers,
    InvalidQuantizeGrid,
    QueryOutOfRange,
}

impl fmt::Display for WarpMappingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率无效：{sample_rate_hz} 赫兹，必须大于 0")
            }
            Self::InvalidBaseBpm { base_bpm } => {
                write!(f, "基准速度无效：{base_bpm}，必须为大于 0 的有限数值")
            }
            Self::InvalidClipDuration {
                source_total_samples,
            } => {
                write!(f, "源音频总采样数无效：{source_total_samples}，必须大于 0")
            }
            Self::InvalidStretchLimits => {
                write!(f, "时间拉伸比上下限或瞬态保护区倍率约束配置无效")
            }
            Self::NonFiniteValue => {
                write!(f, "检测到非有限浮点数，拒绝执行弹性时间拉伸映射计算")
            }
            Self::DuplicateMarkerId { id } => {
                write!(f, "锚点标识重复：{}", id.0)
            }
            Self::MarkerNotFound { id } => {
                write!(f, "未找到指定的弹性拉伸锚点：{}", id.0)
            }
            Self::MarkerLocked { id } => {
                write!(f, "弹性拉伸锚点 {} 已锁定，禁止修改或删除", id.0)
            }
            Self::SourceSampleOutOfRange {
                sample,
                total_samples,
            } => {
                write!(
                    f,
                    "源采样位置 {sample} 超出音频片段范围 [0, {total_samples}]"
                )
            }
            Self::TimelineBeatNegative { beat } => {
                write!(f, "时间线拍位不能为负数：{beat}")
            }
            Self::NonMonotonicMapping { prev_id, next_id } => {
                write!(
                    f,
                    "锚点 {} 与 {} 之间破坏了源采样或时间线拍位的严格单调递增约束",
                    prev_id.0, next_id.0
                )
            }
            Self::StretchRatioOutOfBounds {
                start_id,
                end_id,
                ratio,
                min_ratio,
                max_ratio,
            } => {
                write!(
                    f,
                    "分段 ({} -> {}) 的拉伸比 {:.4} 超出允许范围 [{:.4}, {:.4}]",
                    start_id.0, end_id.0, ratio, min_ratio, max_ratio
                )
            }
            Self::SegmentTooShort { start_id, end_id } => {
                write!(
                    f,
                    "分段 ({} -> {}) 的源采样跨度或时间线拍位跨度低于最小阈值",
                    start_id.0, end_id.0
                )
            }
            Self::TransientWindowOverlap { left_id, right_id } => {
                write!(
                    f,
                    "瞬态锚点 {} 与 {} 的保护区发生重叠，可能造成瞬态相位撕裂",
                    left_id.0, right_id.0
                )
            }
            Self::TransientWindowTear {
                transient_id,
                offending_id,
            } => {
                write!(
                    f,
                    "锚点 {} 落入瞬态锚点 {} 的保护区内部，触发防撕裂约束拒绝",
                    offending_id.0, transient_id.0
                )
            }
            Self::TransientWindowStretchViolation {
                transient_id,
                ratio,
                min_ratio,
                max_ratio,
            } => {
                write!(
                    f,
                    "瞬态锚点 {} 保护区关联分段拉伸比 {:.4} 超出保护范围 [{:.4}, {:.4}]",
                    transient_id.0, ratio, min_ratio, max_ratio
                )
            }
            Self::InvalidTransientStrength { strength } => {
                write!(f, "瞬态强度无效：{strength}，必须位于 [0.0, 1.0] 区间内")
            }
            Self::InvalidPreservationWindow => {
                write!(f, "瞬态保护区配置无效，前保护窗与后保护窗不能同时为 0")
            }
            Self::InsufficientMarkers => {
                write!(f, "弹性时间拉伸映射至少需要两个有效锚点")
            }
            Self::InvalidQuantizeGrid => {
                write!(
                    f,
                    "量化网格参数无效，请检查分拍步长、摇摆比、吸附强度与捕获半径"
                )
            }
            Self::QueryOutOfRange => {
                write!(f, "查询位置超出当前弹性时间拉伸锚点覆盖区间")
            }
        }
    }
}

impl Error for WarpMappingError {}

pub fn snap_beat_to_grid(beat: f64, spec: &QuantizeSpec) -> Result<f64, WarpMappingError> {
    if !beat.is_finite() {
        return Err(WarpMappingError::NonFiniteValue);
    }
    if beat < 0.0 {
        return Err(WarpMappingError::TimelineBeatNegative { beat });
    }
    let step = spec.validate()?;
    let pair_span = step * 2.0;
    let pair_index = (beat / pair_span).floor();
    let base = pair_index * pair_span;
    let candidates = [base, base + pair_span * spec.swing_ratio, base + pair_span];
    let mut best_grid = candidates[0];
    let mut best_dist = (beat - best_grid).abs();
    for candidate in candidates.iter().skip(1) {
        let dist = (beat - *candidate).abs();
        if dist < best_dist - FLOAT_EPSILON {
            best_dist = dist;
            best_grid = *candidate;
        }
    }
    Ok(best_grid.max(0.0))
}

#[derive(Debug, Clone, PartialEq)]
pub struct ElasticWarpMap {
    sample_rate_hz: u32,
    base_bpm: f64,
    source_total_samples: u64,
    limits: WarpStretchLimits,
    markers_by_sample: BTreeMap<u64, WarpMarker>,
    sample_by_id: BTreeMap<WarpMarkerId, u64>,
}

impl ElasticWarpMap {
    pub fn new(
        sample_rate_hz: u32,
        base_bpm: f64,
        source_total_samples: u64,
        limits: WarpStretchLimits,
        initial_markers: Vec<WarpMarker>,
    ) -> Result<Self, WarpMappingError> {
        if sample_rate_hz == 0 {
            return Err(WarpMappingError::InvalidSampleRate { sample_rate_hz });
        }
        if !base_bpm.is_finite() || base_bpm <= 0.0 {
            return Err(WarpMappingError::InvalidBaseBpm { base_bpm });
        }
        if source_total_samples == 0 {
            return Err(WarpMappingError::InvalidClipDuration {
                source_total_samples,
            });
        }
        limits.validate()?;

        let mut map = Self {
            sample_rate_hz,
            base_bpm,
            source_total_samples,
            limits,
            markers_by_sample: BTreeMap::new(),
            sample_by_id: BTreeMap::new(),
        };

        for marker in initial_markers {
            map.validate_marker_fields(&marker)?;
            if map.sample_by_id.contains_key(&marker.id) {
                return Err(WarpMappingError::DuplicateMarkerId { id: marker.id });
            }
            if let Some(existing) = map.markers_by_sample.get(&marker.source_sample) {
                return Err(WarpMappingError::NonMonotonicMapping {
                    prev_id: existing.id,
                    next_id: marker.id,
                });
            }
            map.sample_by_id.insert(marker.id, marker.source_sample);
            map.markers_by_sample.insert(marker.source_sample, marker);
        }

        map.validate()?;
        Ok(map)
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn base_bpm(&self) -> f64 {
        self.base_bpm
    }

    pub fn source_total_samples(&self) -> u64 {
        self.source_total_samples
    }

    pub fn limits(&self) -> WarpStretchLimits {
        self.limits
    }

    pub fn markers(&self) -> Vec<WarpMarker> {
        self.markers_by_sample.values().copied().collect()
    }

    pub fn marker_by_id(&self, id: WarpMarkerId) -> Option<WarpMarker> {
        let sample = self.sample_by_id.get(&id)?;
        self.markers_by_sample.get(sample).copied()
    }

    pub fn total_timeline_beats(&self) -> Result<f64, WarpMappingError> {
        let first = self
            .markers_by_sample
            .values()
            .next()
            .ok_or(WarpMappingError::InsufficientMarkers)?;
        let last = self
            .markers_by_sample
            .values()
            .next_back()
            .ok_or(WarpMappingError::InsufficientMarkers)?;
        Ok(last.timeline_beat - first.timeline_beat)
    }

    pub fn protected_windows(&self) -> Vec<(WarpMarkerId, u64, u64)> {
        let mut windows = Vec::new();
        for marker in self.markers_by_sample.values() {
            if let Some(win) = marker.preservation_window {
                let (start, end) = win.bounds_for(marker.source_sample, self.source_total_samples);
                windows.push((marker.id, start, end));
            }
        }
        windows
    }

    pub fn is_in_transient_preservation_window(&self, source_sample: u64) -> Option<WarpMarkerId> {
        for (id, start, end) in self.protected_windows() {
            if source_sample >= start && source_sample <= end {
                return Some(id);
            }
        }
        None
    }

    pub fn add_marker(&mut self, marker: WarpMarker) -> Result<(), WarpMappingError> {
        let mut candidate = self.clone();
        candidate.validate_marker_fields(&marker)?;
        if candidate.sample_by_id.contains_key(&marker.id) {
            return Err(WarpMappingError::DuplicateMarkerId { id: marker.id });
        }
        if let Some(existing) = candidate.markers_by_sample.get(&marker.source_sample) {
            return Err(WarpMappingError::NonMonotonicMapping {
                prev_id: existing.id,
                next_id: marker.id,
            });
        }
        candidate
            .sample_by_id
            .insert(marker.id, marker.source_sample);
        candidate
            .markers_by_sample
            .insert(marker.source_sample, marker);
        candidate.validate()?;
        *self = candidate;
        Ok(())
    }

    pub fn move_marker_beat(
        &mut self,
        id: WarpMarkerId,
        new_beat: f64,
    ) -> Result<(), WarpMappingError> {
        if !new_beat.is_finite() {
            return Err(WarpMappingError::NonFiniteValue);
        }
        if new_beat < 0.0 {
            return Err(WarpMappingError::TimelineBeatNegative { beat: new_beat });
        }
        let mut candidate = self.clone();
        let sample = *candidate
            .sample_by_id
            .get(&id)
            .ok_or(WarpMappingError::MarkerNotFound { id })?;
        let marker = candidate
            .markers_by_sample
            .get_mut(&sample)
            .ok_or(WarpMappingError::MarkerNotFound { id })?;
        if marker.locked {
            return Err(WarpMappingError::MarkerLocked { id });
        }
        marker.timeline_beat = new_beat;
        candidate.validate()?;
        *self = candidate;
        Ok(())
    }

    pub fn remove_marker(&mut self, id: WarpMarkerId) -> Result<WarpMarker, WarpMappingError> {
        let mut candidate = self.clone();
        let sample = *candidate
            .sample_by_id
            .get(&id)
            .ok_or(WarpMappingError::MarkerNotFound { id })?;
        let existing = *candidate
            .markers_by_sample
            .get(&sample)
            .ok_or(WarpMappingError::MarkerNotFound { id })?;
        if existing.locked {
            return Err(WarpMappingError::MarkerLocked { id });
        }
        candidate.sample_by_id.remove(&id);
        candidate.markers_by_sample.remove(&sample);
        candidate.validate()?;
        *self = candidate;
        Ok(existing)
    }

    pub fn set_marker_locked(
        &mut self,
        id: WarpMarkerId,
        locked: bool,
    ) -> Result<(), WarpMappingError> {
        let sample = *self
            .sample_by_id
            .get(&id)
            .ok_or(WarpMappingError::MarkerNotFound { id })?;
        let marker = self
            .markers_by_sample
            .get_mut(&sample)
            .ok_or(WarpMappingError::MarkerNotFound { id })?;
        marker.locked = locked;
        Ok(())
    }

    pub fn insert_transient_guard_anchors(
        &mut self,
        transient_id: WarpMarkerId,
        pre_guard_id: WarpMarkerId,
        post_guard_id: WarpMarkerId,
    ) -> Result<(WarpMarker, WarpMarker), WarpMappingError> {
        let transient = self
            .marker_by_id(transient_id)
            .ok_or(WarpMappingError::MarkerNotFound { id: transient_id })?;
        let window = transient
            .preservation_window
            .ok_or(WarpMappingError::InvalidPreservationWindow)?;
        let (win_start, win_end) =
            window.bounds_for(transient.source_sample, self.source_total_samples);
        if win_start >= transient.source_sample || win_end <= transient.source_sample {
            return Err(WarpMappingError::InvalidPreservationWindow);
        }
        let samples_per_beat = self.nominal_samples_per_beat();
        let pre_beats = (transient.source_sample - win_start) as f64 / samples_per_beat;
        let post_beats = (win_end - transient.source_sample) as f64 / samples_per_beat;
        let pre_beat = transient.timeline_beat - pre_beats;
        let post_beat = transient.timeline_beat + post_beats;
        if pre_beat < 0.0 {
            return Err(WarpMappingError::TimelineBeatNegative { beat: pre_beat });
        }

        let pre_guard = WarpMarker {
            id: pre_guard_id,
            source_sample: win_start,
            timeline_beat: pre_beat,
            kind: WarpMarkerKind::ManualAnchor,
            transient_strength: 0.0,
            preservation_window: None,
            locked: false,
        };
        let post_guard = WarpMarker {
            id: post_guard_id,
            source_sample: win_end,
            timeline_beat: post_beat,
            kind: WarpMarkerKind::ManualAnchor,
            transient_strength: 0.0,
            preservation_window: None,
            locked: false,
        };

        let mut candidate = self.clone();
        for guard in [pre_guard, post_guard] {
            candidate.validate_marker_fields(&guard)?;
            if candidate.sample_by_id.contains_key(&guard.id) {
                return Err(WarpMappingError::DuplicateMarkerId { id: guard.id });
            }
            if let Some(existing) = candidate.markers_by_sample.get(&guard.source_sample) {
                return Err(WarpMappingError::NonMonotonicMapping {
                    prev_id: existing.id,
                    next_id: guard.id,
                });
            }
            candidate.sample_by_id.insert(guard.id, guard.source_sample);
            candidate
                .markers_by_sample
                .insert(guard.source_sample, guard);
        }
        candidate.validate()?;
        *self = candidate;
        Ok((pre_guard, post_guard))
    }

    pub fn segments(&self) -> Result<Vec<WarpSegment>, WarpMappingError> {
        let ordered = self.markers();
        if ordered.len() < 2 {
            return Err(WarpMappingError::InsufficientMarkers);
        }
        let windows = self.protected_windows();
        let samples_per_beat = self.nominal_samples_per_beat();
        let mut out = Vec::with_capacity(ordered.len() - 1);

        for pair in ordered.windows(2) {
            let left = pair[0];
            let right = pair[1];
            let delta_samples = right.source_sample.saturating_sub(left.source_sample);
            let delta_beats = right.timeline_beat - left.timeline_beat;
            if delta_samples == 0 || delta_beats <= 0.0 {
                return Err(WarpMappingError::NonMonotonicMapping {
                    prev_id: left.id,
                    next_id: right.id,
                });
            }
            let nominal_beats = delta_samples as f64 / samples_per_beat;
            let stretch_ratio = delta_beats / nominal_beats;
            let playback_rate = 1.0 / stretch_ratio;
            let effective_bpm = self.base_bpm * playback_rate;
            let touches_transient_window = windows.iter().any(|&(_, win_start, win_end)| {
                left.source_sample < win_end && right.source_sample > win_start
            });
            out.push(WarpSegment {
                start_marker_id: left.id,
                end_marker_id: right.id,
                source_start_sample: left.source_sample,
                source_end_sample: right.source_sample,
                timeline_start_beat: left.timeline_beat,
                timeline_end_beat: right.timeline_beat,
                stretch_ratio,
                playback_rate,
                effective_bpm,
                touches_transient_window,
            });
        }
        Ok(out)
    }

    pub fn validate(&self) -> Result<(), WarpMappingError> {
        let ordered = self.markers();
        if ordered.len() < 2 {
            return Err(WarpMappingError::InsufficientMarkers);
        }
        for marker in &ordered {
            self.validate_marker_fields(marker)?;
        }

        let windows = self.protected_windows();
        for pair in windows.windows(2) {
            let (left_id, _, left_end) = pair[0];
            let (right_id, right_start, _) = pair[1];
            if left_end > right_start {
                return Err(WarpMappingError::TransientWindowOverlap { left_id, right_id });
            }
        }

        for &(transient_id, win_start, win_end) in &windows {
            for marker in &ordered {
                if marker.id != transient_id
                    && marker.source_sample > win_start
                    && marker.source_sample < win_end
                {
                    return Err(WarpMappingError::TransientWindowTear {
                        transient_id,
                        offending_id: marker.id,
                    });
                }
            }
        }

        let samples_per_beat = self.nominal_samples_per_beat();
        for pair in ordered.windows(2) {
            let left = pair[0];
            let right = pair[1];
            if right.source_sample <= left.source_sample
                || right.timeline_beat <= left.timeline_beat
            {
                return Err(WarpMappingError::NonMonotonicMapping {
                    prev_id: left.id,
                    next_id: right.id,
                });
            }
            let delta_samples = right.source_sample - left.source_sample;
            let delta_beats = right.timeline_beat - left.timeline_beat;
            if delta_samples < self.limits.min_segment_source_samples
                || delta_beats + FLOAT_EPSILON < self.limits.min_segment_beats
            {
                return Err(WarpMappingError::SegmentTooShort {
                    start_id: left.id,
                    end_id: right.id,
                });
            }
            let nominal_beats = delta_samples as f64 / samples_per_beat;
            let ratio = delta_beats / nominal_beats;
            if ratio + FLOAT_EPSILON < self.limits.min_stretch_ratio
                || ratio - FLOAT_EPSILON > self.limits.max_stretch_ratio
            {
                return Err(WarpMappingError::StretchRatioOutOfBounds {
                    start_id: left.id,
                    end_id: right.id,
                    ratio,
                    min_ratio: self.limits.min_stretch_ratio,
                    max_ratio: self.limits.max_stretch_ratio,
                });
            }
            if self.limits.enforce_protected_ratio {
                for &(transient_id, win_start, win_end) in &windows {
                    if left.source_sample < win_end && right.source_sample > win_start {
                        if ratio + FLOAT_EPSILON < self.limits.protected_min_ratio
                            || ratio - FLOAT_EPSILON > self.limits.protected_max_ratio
                        {
                            return Err(WarpMappingError::TransientWindowStretchViolation {
                                transient_id,
                                ratio,
                                min_ratio: self.limits.protected_min_ratio,
                                max_ratio: self.limits.protected_max_ratio,
                            });
                        }
                    }
                }
            }
        }
        Ok(())
    }

    pub fn segment_at_source(&self, source_sample: f64) -> Result<WarpSegment, WarpMappingError> {
        if !source_sample.is_finite() {
            return Err(WarpMappingError::NonFiniteValue);
        }
        let segments = self.segments()?;
        let first = segments
            .first()
            .ok_or(WarpMappingError::InsufficientMarkers)?;
        let last = segments
            .last()
            .ok_or(WarpMappingError::InsufficientMarkers)?;
        if source_sample < first.source_start_sample as f64 - FLOAT_EPSILON
            || source_sample > last.source_end_sample as f64 + FLOAT_EPSILON
        {
            return Err(WarpMappingError::QueryOutOfRange);
        }

        let mut lo = 0usize;
        let mut hi = segments.len() - 1;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if source_sample > segments[mid].source_end_sample as f64 {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        Ok(segments[lo])
    }

    pub fn segment_at_beat(&self, timeline_beat: f64) -> Result<WarpSegment, WarpMappingError> {
        if !timeline_beat.is_finite() {
            return Err(WarpMappingError::NonFiniteValue);
        }
        let segments = self.segments()?;
        let first = segments
            .first()
            .ok_or(WarpMappingError::InsufficientMarkers)?;
        let last = segments
            .last()
            .ok_or(WarpMappingError::InsufficientMarkers)?;
        if timeline_beat < first.timeline_start_beat - FLOAT_EPSILON
            || timeline_beat > last.timeline_end_beat + FLOAT_EPSILON
        {
            return Err(WarpMappingError::QueryOutOfRange);
        }

        let mut lo = 0usize;
        let mut hi = segments.len() - 1;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if timeline_beat > segments[mid].timeline_end_beat {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        Ok(segments[lo])
    }

    pub fn map_source_to_beat(&self, source_sample: f64) -> Result<f64, WarpMappingError> {
        let seg = self.segment_at_source(source_sample)?;
        let span = (seg.source_end_sample - seg.source_start_sample) as f64;
        let ratio = ((source_sample - seg.source_start_sample as f64) / span).clamp(0.0, 1.0);
        Ok(seg.timeline_start_beat + ratio * (seg.timeline_end_beat - seg.timeline_start_beat))
    }

    pub fn map_beat_to_source(&self, timeline_beat: f64) -> Result<f64, WarpMappingError> {
        let seg = self.segment_at_beat(timeline_beat)?;
        let span = seg.timeline_end_beat - seg.timeline_start_beat;
        let ratio = ((timeline_beat - seg.timeline_start_beat) / span).clamp(0.0, 1.0);
        Ok(seg.source_start_sample as f64
            + ratio * (seg.source_end_sample - seg.source_start_sample) as f64)
    }

    pub fn stretch_ratio_at_source(&self, source_sample: f64) -> Result<f64, WarpMappingError> {
        let seg = self.segment_at_source(source_sample)?;
        Ok(seg.stretch_ratio)
    }

    pub fn playback_rate_at_beat(&self, timeline_beat: f64) -> Result<f64, WarpMappingError> {
        let seg = self.segment_at_beat(timeline_beat)?;
        Ok(seg.playback_rate)
    }

    pub fn quantize_transients(
        &mut self,
        spec: &QuantizeSpec,
    ) -> Result<QuantizeReport, WarpMappingError> {
        spec.validate()?;
        let mut candidate = self.clone();
        let ordered = candidate.markers();
        let windows = candidate.protected_windows();
        let samples_per_beat = candidate.nominal_samples_per_beat();

        let mut changes = Vec::new();
        let mut skipped_locked = BTreeSet::new();
        let mut skipped_below_threshold = BTreeSet::new();
        let mut skipped_out_of_radius = BTreeSet::new();

        for idx in 0..ordered.len() {
            let current = ordered[idx];
            if current.kind != WarpMarkerKind::TransientAnchor {
                continue;
            }
            if current.locked && spec.preserve_locked {
                skipped_locked.insert(current.id);
                continue;
            }
            if current.transient_strength + FLOAT_EPSILON < spec.min_transient_strength {
                skipped_below_threshold.insert(current.id);
                continue;
            }

            let target_grid = snap_beat_to_grid(current.timeline_beat, spec)?;
            let distance = (target_grid - current.timeline_beat).abs();
            if let Some(radius) = spec.snap_radius_beats {
                if distance > radius + FLOAT_EPSILON {
                    skipped_out_of_radius.insert(current.id);
                    continue;
                }
            }

            let desired_beat =
                current.timeline_beat + (target_grid - current.timeline_beat) * spec.strength;
            let mut applied_beat = desired_beat;
            let mut clamped = false;

            if spec.clamp_to_stretch_limits {
                let (min_allowed, max_allowed) =
                    candidate.allowed_beat_range_for_index(idx, &windows, samples_per_beat)?;
                if applied_beat < min_allowed {
                    applied_beat = min_allowed;
                    clamped = true;
                } else if applied_beat > max_allowed {
                    applied_beat = max_allowed;
                    clamped = true;
                }
            }

            if (applied_beat - current.timeline_beat).abs() > FLOAT_EPSILON {
                if let Some(entry) = candidate.markers_by_sample.get_mut(&current.source_sample) {
                    entry.timeline_beat = applied_beat;
                }
                changes.push(QuantizeChangeRecord {
                    id: current.id,
                    old_beat: current.timeline_beat,
                    target_grid_beat: target_grid,
                    applied_beat,
                    clamped,
                });
            }
        }

        candidate.validate()?;
        *self = candidate;
        Ok(QuantizeReport {
            changes,
            skipped_locked,
            skipped_below_threshold,
            skipped_out_of_radius,
        })
    }

    fn allowed_beat_range_for_index(
        &self,
        idx: usize,
        windows: &[(WarpMarkerId, u64, u64)],
        samples_per_beat: f64,
    ) -> Result<(f64, f64), WarpMappingError> {
        let ordered = self.markers();
        let current = ordered[idx];
        let mut min_beat = 0.0_f64;
        let mut max_beat = f64::INFINITY;

        if idx > 0 {
            let prev = ordered[idx - 1];
            let (seg_min_ratio, seg_max_ratio) =
                self.effective_ratio_bounds(prev.source_sample, current.source_sample, windows);
            let nominal = (current.source_sample - prev.source_sample) as f64 / samples_per_beat;
            let lower_delta = (nominal * seg_min_ratio).max(self.limits.min_segment_beats);
            let upper_delta = nominal * seg_max_ratio;
            min_beat = min_beat.max(prev.timeline_beat + lower_delta);
            max_beat = max_beat.min(prev.timeline_beat + upper_delta);
        }

        if idx + 1 < ordered.len() {
            let next = ordered[idx + 1];
            let (seg_min_ratio, seg_max_ratio) =
                self.effective_ratio_bounds(current.source_sample, next.source_sample, windows);
            let nominal = (next.source_sample - current.source_sample) as f64 / samples_per_beat;
            let lower_delta = (nominal * seg_min_ratio).max(self.limits.min_segment_beats);
            let upper_delta = nominal * seg_max_ratio;
            min_beat = min_beat.max(next.timeline_beat - upper_delta);
            max_beat = max_beat.min(next.timeline_beat - lower_delta);
        }

        if min_beat > max_beat + FLOAT_EPSILON {
            return Err(WarpMappingError::InvalidStretchLimits);
        }
        let clamped_min = min_beat.min(max_beat);
        let clamped_max = max_beat.max(clamped_min);
        Ok((clamped_min, clamped_max))
    }

    fn effective_ratio_bounds(
        &self,
        left_sample: u64,
        right_sample: u64,
        windows: &[(WarpMarkerId, u64, u64)],
    ) -> (f64, f64) {
        if self.limits.enforce_protected_ratio
            && windows
                .iter()
                .any(|&(_, win_start, win_end)| left_sample < win_end && right_sample > win_start)
        {
            (
                self.limits.protected_min_ratio,
                self.limits.protected_max_ratio,
            )
        } else {
            (self.limits.min_stretch_ratio, self.limits.max_stretch_ratio)
        }
    }

    fn nominal_samples_per_beat(&self) -> f64 {
        (self.sample_rate_hz as f64) * 60.0 / self.base_bpm
    }

    fn validate_marker_fields(&self, marker: &WarpMarker) -> Result<(), WarpMappingError> {
        if !marker.timeline_beat.is_finite() || !marker.transient_strength.is_finite() {
            return Err(WarpMappingError::NonFiniteValue);
        }
        if marker.source_sample > self.source_total_samples {
            return Err(WarpMappingError::SourceSampleOutOfRange {
                sample: marker.source_sample,
                total_samples: self.source_total_samples,
            });
        }
        if marker.timeline_beat < 0.0 {
            return Err(WarpMappingError::TimelineBeatNegative {
                beat: marker.timeline_beat,
            });
        }
        if marker.transient_strength < 0.0 || marker.transient_strength > 1.0 {
            return Err(WarpMappingError::InvalidTransientStrength {
                strength: marker.transient_strength,
            });
        }
        if let Some(win) = marker.preservation_window {
            if win.pre_transient_samples == 0 && win.post_transient_samples == 0 {
                return Err(WarpMappingError::InvalidPreservationWindow);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
