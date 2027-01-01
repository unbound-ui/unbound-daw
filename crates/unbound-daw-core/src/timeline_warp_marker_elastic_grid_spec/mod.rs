use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{Display, Formatter, Result as FmtResult};

const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const DEFAULT_TICKS_PER_QUARTER: u32 = 960;
const DEFAULT_BASE_TEMPO_BPM: f64 = 120.0;
const DEFAULT_MIN_STRETCH_RATIO: f64 = 0.25;
const DEFAULT_MAX_STRETCH_RATIO: f64 = 4.0;
const DEFAULT_WARN_MIN_STRETCH_RATIO: f64 = 0.5;
const DEFAULT_WARN_MAX_STRETCH_RATIO: f64 = 2.0;
const DEFAULT_MIN_MARKER_TICK_GAP: i64 = 1;
const DEFAULT_MIN_MARKER_SAMPLE_GAP: u64 = 1;
const RATIO_EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WarpMarkerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WarpMarker {
    pub id: WarpMarkerId,
    pub source_sample: u64,
    pub timeline_tick: i64,
    pub locked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryExtrapolationPolicy {
    NominalRate,
    NearestSegmentRate,
    ClampToBoundary,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarpGridConfig {
    pub sample_rate_hz: u32,
    pub ticks_per_quarter: u32,
    pub base_tempo_bpm: f64,
    pub min_stretch_ratio: f64,
    pub max_stretch_ratio: f64,
    pub warn_min_stretch_ratio: f64,
    pub warn_max_stretch_ratio: f64,
    pub min_marker_tick_gap: i64,
    pub min_marker_sample_gap: u64,
    pub boundary_policy: BoundaryExtrapolationPolicy,
}

impl Default for WarpGridConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            ticks_per_quarter: DEFAULT_TICKS_PER_QUARTER,
            base_tempo_bpm: DEFAULT_BASE_TEMPO_BPM,
            min_stretch_ratio: DEFAULT_MIN_STRETCH_RATIO,
            max_stretch_ratio: DEFAULT_MAX_STRETCH_RATIO,
            warn_min_stretch_ratio: DEFAULT_WARN_MIN_STRETCH_RATIO,
            warn_max_stretch_ratio: DEFAULT_WARN_MAX_STRETCH_RATIO,
            min_marker_tick_gap: DEFAULT_MIN_MARKER_TICK_GAP,
            min_marker_sample_gap: DEFAULT_MIN_MARKER_SAMPLE_GAP,
            boundary_policy: BoundaryExtrapolationPolicy::NominalRate,
        }
    }
}

impl WarpGridConfig {
    pub fn validate(&self) -> Result<(), WarpSpecError> {
        if self.sample_rate_hz == 0 {
            return Err(WarpSpecError::InvalidConfig("采样率必须大于 0".to_string()));
        }
        if self.ticks_per_quarter == 0 {
            return Err(WarpSpecError::InvalidConfig(
                "每四分音符刻度数必须大于 0".to_string(),
            ));
        }
        if !self.base_tempo_bpm.is_finite() || self.base_tempo_bpm <= 0.0 {
            return Err(WarpSpecError::InvalidConfig(
                "基准速度必须为有限正数".to_string(),
            ));
        }
        if !self.min_stretch_ratio.is_finite() || self.min_stretch_ratio <= 0.0 {
            return Err(WarpSpecError::InvalidConfig(
                "最小拉伸倍率必须为有限正数".to_string(),
            ));
        }
        if !self.max_stretch_ratio.is_finite() || self.max_stretch_ratio < self.min_stretch_ratio {
            return Err(WarpSpecError::InvalidConfig(
                "最大拉伸倍率必须为有限值且不小于最小拉伸倍率".to_string(),
            ));
        }
        if !self.warn_min_stretch_ratio.is_finite()
            || self.warn_min_stretch_ratio < self.min_stretch_ratio
            || self.warn_min_stretch_ratio > self.max_stretch_ratio
        {
            return Err(WarpSpecError::InvalidConfig(
                "下限预警倍率必须位于允许拉伸倍率区间内".to_string(),
            ));
        }
        if !self.warn_max_stretch_ratio.is_finite()
            || self.warn_max_stretch_ratio < self.warn_min_stretch_ratio
            || self.warn_max_stretch_ratio > self.max_stretch_ratio
        {
            return Err(WarpSpecError::InvalidConfig(
                "上限预警倍率必须不小于下限预警倍率且不超过最大拉伸倍率".to_string(),
            ));
        }
        if self.min_marker_tick_gap < 1 {
            return Err(WarpSpecError::InvalidConfig(
                "相邻锚点最小时间轴刻度间隔必须不小于 1".to_string(),
            ));
        }
        if self.min_marker_sample_gap < 1 {
            return Err(WarpSpecError::InvalidConfig(
                "相邻锚点最小源采样点间隔必须不小于 1".to_string(),
            ));
        }
        Ok(())
    }

    pub fn nominal_ticks_per_sample(&self) -> f64 {
        (self.base_tempo_bpm / 60.0) * (self.ticks_per_quarter as f64)
            / (self.sample_rate_hz as f64)
    }

    pub fn nominal_samples_per_tick(&self) -> f64 {
        1.0 / self.nominal_ticks_per_sample()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StretchSeverity {
    Normal,
    WarningLow,
    WarningHigh,
    ClampedLow,
    ClampedHigh,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarpSegmentAnalysis {
    pub left_marker_id: WarpMarkerId,
    pub right_marker_id: WarpMarkerId,
    pub source_delta_samples: u64,
    pub timeline_delta_ticks: i64,
    pub raw_stretch_ratio: f64,
    pub effective_stretch_ratio: f64,
    pub severity: StretchSeverity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarpDragMode {
    Single,
    RippleAfter,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WarpDragPreview {
    pub marker_id: WarpMarkerId,
    pub requested_tick: i64,
    pub applied_tick: i64,
    pub delta_tick: i64,
    pub clamped_by_collision: bool,
    pub clamped_by_stretch_limit: bool,
    pub affected_marker_ids: BTreeSet<WarpMarkerId>,
    pub warnings: Vec<WarpSegmentAnalysis>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientCandidate {
    pub source_sample: u64,
    pub strength: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientSnapPolicy {
    pub grid_step_ticks: i64,
    pub max_snap_distance_ticks: i64,
    pub min_transient_strength: f64,
    pub snap_strength: f64,
    pub respect_stretch_limits: bool,
}

impl TransientSnapPolicy {
    pub fn validate(&self) -> Result<(), WarpSpecError> {
        if self.grid_step_ticks <= 0 {
            return Err(WarpSpecError::InvalidSnapPolicy(
                "吸附网格步长必须大于 0".to_string(),
            ));
        }
        if self.max_snap_distance_ticks < 0 {
            return Err(WarpSpecError::InvalidSnapPolicy(
                "最大吸附距离不能为负数".to_string(),
            ));
        }
        if !self.min_transient_strength.is_finite()
            || self.min_transient_strength < 0.0
            || self.min_transient_strength > 1.0
        {
            return Err(WarpSpecError::InvalidSnapPolicy(
                "最小瞬态强度阈值必须位于 0.0 到 1.0 之间".to_string(),
            ));
        }
        if !self.snap_strength.is_finite() || self.snap_strength < 0.0 || self.snap_strength > 1.0 {
            return Err(WarpSpecError::InvalidSnapPolicy(
                "吸附强度必须位于 0.0 到 1.0 之间".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransientSnapResult {
    pub source_sample: u64,
    pub original_tick: i64,
    pub nearest_grid_tick: i64,
    pub snapped_tick: i64,
    pub delta_ticks: i64,
    pub snapped: bool,
    pub clamped_by_constraints: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum WarpSpecError {
    InvalidConfig(String),
    EmptyMarkers,
    DuplicateMarkerId(WarpMarkerId),
    NonMonotonicSourceSample {
        prev_sample: u64,
        next_sample: u64,
        min_gap: u64,
    },
    NonMonotonicTimelineTick {
        prev_tick: i64,
        next_tick: i64,
        min_gap: i64,
    },
    MarkerNotFound(WarpMarkerId),
    MarkerLocked(WarpMarkerId),
    CannotRemoveLastMarker(WarpMarkerId),
    StretchRatioOutOfBounds {
        left_id: WarpMarkerId,
        right_id: WarpMarkerId,
        ratio: f64,
        min_ratio: f64,
        max_ratio: f64,
    },
    InvalidQueryValue(String),
    InvalidTransient(String),
    InvalidSnapPolicy(String),
    NumericOverflow(String),
}

impl Display for WarpSpecError {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        match self {
            Self::InvalidConfig(msg) => write!(f, "弹性网格配置无效：{}", msg),
            Self::EmptyMarkers => write!(f, "弹性音频锚点列表不能为空"),
            Self::DuplicateMarkerId(id) => write!(f, "存在重复的锚点编号：{}", id.0),
            Self::NonMonotonicSourceSample {
                prev_sample,
                next_sample,
                min_gap,
            } => write!(
                f,
                "源采样点未严格单调递增：前值 {}，后值 {}，要求最小间隔 {}",
                prev_sample, next_sample, min_gap
            ),
            Self::NonMonotonicTimelineTick {
                prev_tick,
                next_tick,
                min_gap,
            } => write!(
                f,
                "时间轴刻度未严格单调递增：前值 {}，后值 {}，要求最小间隔 {}",
                prev_tick, next_tick, min_gap
            ),
            Self::MarkerNotFound(id) => write!(f, "未找到指定锚点编号：{}", id.0),
            Self::MarkerLocked(id) => write!(f, "锚点 {} 已锁定，禁止修改或删除", id.0),
            Self::CannotRemoveLastMarker(id) => {
                write!(f, "锚点 {} 为最后一个锚点，不能删除", id.0)
            }
            Self::StretchRatioOutOfBounds {
                left_id,
                right_id,
                ratio,
                min_ratio,
                max_ratio,
            } => write!(
                f,
                "锚点 {} 到 {} 区间拉伸倍率 {:.4} 超出允许范围 [{:.4}, {:.4}]",
                left_id.0, right_id.0, ratio, min_ratio, max_ratio
            ),
            Self::InvalidQueryValue(msg) => write!(f, "查询坐标无效：{}", msg),
            Self::InvalidTransient(msg) => write!(f, "瞬态候选点无效：{}", msg),
            Self::InvalidSnapPolicy(msg) => write!(f, "瞬态吸附策略无效：{}", msg),
            Self::NumericOverflow(msg) => write!(f, "数值计算溢出：{}", msg),
        }
    }
}

impl Error for WarpSpecError {}

#[derive(Debug, Clone, PartialEq)]
pub struct WarpGridMap {
    config: WarpGridConfig,
    markers: Vec<WarpMarker>,
    id_index: BTreeMap<WarpMarkerId, usize>,
}

impl WarpGridMap {
    pub fn new(config: WarpGridConfig, markers: Vec<WarpMarker>) -> Result<Self, WarpSpecError> {
        config.validate()?;
        if markers.is_empty() {
            return Err(WarpSpecError::EmptyMarkers);
        }

        let mut id_index = BTreeMap::new();
        for (idx, marker) in markers.iter().enumerate() {
            if id_index.insert(marker.id, idx).is_some() {
                return Err(WarpSpecError::DuplicateMarkerId(marker.id));
            }
            if idx > 0 {
                let prev = markers[idx - 1];
                let sample_diff = marker.source_sample.checked_sub(prev.source_sample);
                match sample_diff {
                    Some(diff) if diff >= config.min_marker_sample_gap => {}
                    _ => {
                        return Err(WarpSpecError::NonMonotonicSourceSample {
                            prev_sample: prev.source_sample,
                            next_sample: marker.source_sample,
                            min_gap: config.min_marker_sample_gap,
                        });
                    }
                }
                let tick_diff = marker.timeline_tick.checked_sub(prev.timeline_tick);
                match tick_diff {
                    Some(diff) if diff >= config.min_marker_tick_gap => {}
                    _ => {
                        return Err(WarpSpecError::NonMonotonicTimelineTick {
                            prev_tick: prev.timeline_tick,
                            next_tick: marker.timeline_tick,
                            min_gap: config.min_marker_tick_gap,
                        });
                    }
                }
            }
        }

        Ok(Self {
            config,
            markers,
            id_index,
        })
    }

    pub fn config(&self) -> &WarpGridConfig {
        &self.config
    }

    pub fn markers(&self) -> &[WarpMarker] {
        &self.markers
    }

    pub fn marker_by_id(&self, id: WarpMarkerId) -> Option<&WarpMarker> {
        self.id_index.get(&id).map(|idx| &self.markers[*idx])
    }

    pub fn set_marker_locked(
        &mut self,
        id: WarpMarkerId,
        locked: bool,
    ) -> Result<(), WarpSpecError> {
        let Some(&idx) = self.id_index.get(&id) else {
            return Err(WarpSpecError::MarkerNotFound(id));
        };
        self.markers[idx].locked = locked;
        Ok(())
    }

    pub fn analyze_segments(&self) -> Vec<WarpSegmentAnalysis> {
        analyze_marker_slice(&self.config, &self.markers)
    }

    pub fn warnings(&self) -> Vec<WarpSegmentAnalysis> {
        self.analyze_segments()
            .into_iter()
            .filter(|seg| seg.severity != StretchSeverity::Normal)
            .collect()
    }

    pub fn validate_strict_stretch_bounds(
        &self,
    ) -> Result<Vec<WarpSegmentAnalysis>, WarpSpecError> {
        let segments = self.analyze_segments();
        for seg in &segments {
            if matches!(
                seg.severity,
                StretchSeverity::ClampedLow | StretchSeverity::ClampedHigh
            ) {
                return Err(WarpSpecError::StretchRatioOutOfBounds {
                    left_id: seg.left_marker_id,
                    right_id: seg.right_marker_id,
                    ratio: seg.raw_stretch_ratio,
                    min_ratio: self.config.min_stretch_ratio,
                    max_ratio: self.config.max_stretch_ratio,
                });
            }
        }
        Ok(segments)
    }

    pub fn source_sample_to_timeline_tick(&self, source_sample: f64) -> Result<f64, WarpSpecError> {
        if !source_sample.is_finite() || source_sample < 0.0 {
            return Err(WarpSpecError::InvalidQueryValue(
                "源采样点查询值必须为非负有限数".to_string(),
            ));
        }

        let first = self.markers[0];
        let last = self.markers[self.markers.len() - 1];

        if source_sample <= first.source_sample as f64 {
            return Ok(match self.config.boundary_policy {
                BoundaryExtrapolationPolicy::ClampToBoundary => first.timeline_tick as f64,
                BoundaryExtrapolationPolicy::NominalRate => {
                    let delta_samples = source_sample - first.source_sample as f64;
                    first.timeline_tick as f64
                        + delta_samples * self.config.nominal_ticks_per_sample()
                }
                BoundaryExtrapolationPolicy::NearestSegmentRate => {
                    let rate = self.first_segment_ticks_per_sample();
                    let delta_samples = source_sample - first.source_sample as f64;
                    first.timeline_tick as f64 + delta_samples * rate
                }
            });
        }

        if source_sample >= last.source_sample as f64 {
            return Ok(match self.config.boundary_policy {
                BoundaryExtrapolationPolicy::ClampToBoundary => last.timeline_tick as f64,
                BoundaryExtrapolationPolicy::NominalRate => {
                    let delta_samples = source_sample - last.source_sample as f64;
                    last.timeline_tick as f64
                        + delta_samples * self.config.nominal_ticks_per_sample()
                }
                BoundaryExtrapolationPolicy::NearestSegmentRate => {
                    let rate = self.last_segment_ticks_per_sample();
                    let delta_samples = source_sample - last.source_sample as f64;
                    last.timeline_tick as f64 + delta_samples * rate
                }
            });
        }

        let pos = self
            .markers
            .partition_point(|m| (m.source_sample as f64) <= source_sample);
        let left = self.markers[pos - 1];
        let right = self.markers[pos];
        let sample_span = (right.source_sample - left.source_sample) as f64;
        let tick_span = (right.timeline_tick - left.timeline_tick) as f64;
        let t = (source_sample - left.source_sample as f64) / sample_span;
        Ok(left.timeline_tick as f64 + t * tick_span)
    }

    pub fn timeline_tick_to_source_sample(&self, timeline_tick: f64) -> Result<f64, WarpSpecError> {
        if !timeline_tick.is_finite() {
            return Err(WarpSpecError::InvalidQueryValue(
                "时间轴刻度查询值必须为有限数".to_string(),
            ));
        }

        let first = self.markers[0];
        let last = self.markers[self.markers.len() - 1];

        if timeline_tick <= first.timeline_tick as f64 {
            let result = match self.config.boundary_policy {
                BoundaryExtrapolationPolicy::ClampToBoundary => first.source_sample as f64,
                BoundaryExtrapolationPolicy::NominalRate => {
                    let delta_ticks = timeline_tick - first.timeline_tick as f64;
                    first.source_sample as f64
                        + delta_ticks * self.config.nominal_samples_per_tick()
                }
                BoundaryExtrapolationPolicy::NearestSegmentRate => {
                    let rate = 1.0 / self.first_segment_ticks_per_sample();
                    let delta_ticks = timeline_tick - first.timeline_tick as f64;
                    first.source_sample as f64 + delta_ticks * rate
                }
            };
            return Ok(result.max(0.0));
        }

        if timeline_tick >= last.timeline_tick as f64 {
            let result = match self.config.boundary_policy {
                BoundaryExtrapolationPolicy::ClampToBoundary => last.source_sample as f64,
                BoundaryExtrapolationPolicy::NominalRate => {
                    let delta_ticks = timeline_tick - last.timeline_tick as f64;
                    last.source_sample as f64 + delta_ticks * self.config.nominal_samples_per_tick()
                }
                BoundaryExtrapolationPolicy::NearestSegmentRate => {
                    let rate = 1.0 / self.last_segment_ticks_per_sample();
                    let delta_ticks = timeline_tick - last.timeline_tick as f64;
                    last.source_sample as f64 + delta_ticks * rate
                }
            };
            return Ok(result.max(0.0));
        }

        let pos = self
            .markers
            .partition_point(|m| (m.timeline_tick as f64) <= timeline_tick);
        let left = self.markers[pos - 1];
        let right = self.markers[pos];
        let tick_span = (right.timeline_tick - left.timeline_tick) as f64;
        let sample_span = (right.source_sample - left.source_sample) as f64;
        let t = (timeline_tick - left.timeline_tick as f64) / tick_span;
        Ok(left.source_sample as f64 + t * sample_span)
    }

    pub fn allowed_tick_range_for_drag(
        &self,
        id: WarpMarkerId,
        mode: WarpDragMode,
    ) -> Result<(i64, i64), WarpSpecError> {
        let Some(&idx) = self.id_index.get(&id) else {
            return Err(WarpSpecError::MarkerNotFound(id));
        };
        let bounds = self.compute_drag_bounds(idx, mode);
        Ok((bounds.final_min, bounds.final_max))
    }

    pub fn preview_drag_marker(
        &self,
        id: WarpMarkerId,
        requested_tick: i64,
        mode: WarpDragMode,
    ) -> Result<WarpDragPreview, WarpSpecError> {
        let (preview, _) = self.plan_drag(id, requested_tick, mode)?;
        Ok(preview)
    }

    pub fn apply_drag_marker(
        &mut self,
        id: WarpMarkerId,
        requested_tick: i64,
        mode: WarpDragMode,
    ) -> Result<WarpDragPreview, WarpSpecError> {
        let (preview, updated_markers) = self.plan_drag(id, requested_tick, mode)?;
        self.markers = updated_markers;
        Ok(preview)
    }

    pub fn insert_marker(&mut self, marker: WarpMarker) -> Result<usize, WarpSpecError> {
        if self.id_index.contains_key(&marker.id) {
            return Err(WarpSpecError::DuplicateMarkerId(marker.id));
        }

        let pos = self
            .markers
            .partition_point(|m| m.source_sample < marker.source_sample);

        if pos > 0 {
            let prev = self.markers[pos - 1];
            match marker.source_sample.checked_sub(prev.source_sample) {
                Some(diff) if diff >= self.config.min_marker_sample_gap => {}
                _ => {
                    return Err(WarpSpecError::NonMonotonicSourceSample {
                        prev_sample: prev.source_sample,
                        next_sample: marker.source_sample,
                        min_gap: self.config.min_marker_sample_gap,
                    });
                }
            }
            match marker.timeline_tick.checked_sub(prev.timeline_tick) {
                Some(diff) if diff >= self.config.min_marker_tick_gap => {}
                _ => {
                    return Err(WarpSpecError::NonMonotonicTimelineTick {
                        prev_tick: prev.timeline_tick,
                        next_tick: marker.timeline_tick,
                        min_gap: self.config.min_marker_tick_gap,
                    });
                }
            }
        }

        if pos < self.markers.len() {
            let next = self.markers[pos];
            match next.source_sample.checked_sub(marker.source_sample) {
                Some(diff) if diff >= self.config.min_marker_sample_gap => {}
                _ => {
                    return Err(WarpSpecError::NonMonotonicSourceSample {
                        prev_sample: marker.source_sample,
                        next_sample: next.source_sample,
                        min_gap: self.config.min_marker_sample_gap,
                    });
                }
            }
            match next.timeline_tick.checked_sub(marker.timeline_tick) {
                Some(diff) if diff >= self.config.min_marker_tick_gap => {}
                _ => {
                    return Err(WarpSpecError::NonMonotonicTimelineTick {
                        prev_tick: marker.timeline_tick,
                        next_tick: next.timeline_tick,
                        min_gap: self.config.min_marker_tick_gap,
                    });
                }
            }
        }

        self.markers.insert(pos, marker);
        self.rebuild_index();
        Ok(pos)
    }

    pub fn remove_marker(&mut self, id: WarpMarkerId) -> Result<WarpMarker, WarpSpecError> {
        let Some(&idx) = self.id_index.get(&id) else {
            return Err(WarpSpecError::MarkerNotFound(id));
        };
        if self.markers.len() <= 1 {
            return Err(WarpSpecError::CannotRemoveLastMarker(id));
        }
        if self.markers[idx].locked {
            return Err(WarpSpecError::MarkerLocked(id));
        }
        let removed = self.markers.remove(idx);
        self.rebuild_index();
        Ok(removed)
    }

    pub fn snap_transients_to_grid(
        &self,
        transients: &[TransientCandidate],
        policy: &TransientSnapPolicy,
    ) -> Result<Vec<TransientSnapResult>, WarpSpecError> {
        policy.validate()?;

        let mut results = Vec::with_capacity(transients.len());
        let mut prev_accepted: Option<(u64, i64)> = None;

        for candidate in transients {
            if !candidate.strength.is_finite()
                || candidate.strength < 0.0
                || candidate.strength > 1.0
            {
                return Err(WarpSpecError::InvalidTransient(
                    "瞬态强度必须位于 0.0 到 1.0 之间".to_string(),
                ));
            }
            if let Some((prev_sample, _)) = prev_accepted {
                if candidate.source_sample <= prev_sample {
                    return Err(WarpSpecError::InvalidTransient(
                        "瞬态候选点源采样位置必须严格递增".to_string(),
                    ));
                }
            }

            let mapped = self.source_sample_to_timeline_tick(candidate.source_sample as f64)?;
            let original_tick = mapped.round() as i64;
            let nearest_grid_tick = nearest_grid_line(original_tick, policy.grid_step_ticks)?;
            let dist = nearest_grid_tick
                .checked_sub(original_tick)
                .ok_or_else(|| WarpSpecError::NumericOverflow("网格距离计算溢出".to_string()))?;

            let eligible = candidate.strength >= policy.min_transient_strength
                && dist.abs() <= policy.max_snap_distance_ticks
                && policy.snap_strength > 0.0;

            let mut target_tick = if eligible {
                let blended = (dist as f64 * policy.snap_strength).round() as i64;
                original_tick
                    .checked_add(blended)
                    .ok_or_else(|| WarpSpecError::NumericOverflow("吸附刻度叠加溢出".to_string()))?
            } else {
                original_tick
            };

            let mut clamped_by_constraints = false;
            if let Some((prev_sample, prev_tick)) = prev_accepted {
                let min_tick = prev_tick.saturating_add(self.config.min_marker_tick_gap);
                if target_tick < min_tick {
                    target_tick = min_tick;
                    clamped_by_constraints = true;
                }
                if policy.respect_stretch_limits {
                    let sample_delta = candidate.source_sample - prev_sample;
                    let nominal = (sample_delta as f64) * self.config.nominal_ticks_per_sample();
                    let min_stretch_delta = (nominal * self.config.min_stretch_ratio).ceil() as i64;
                    let max_stretch_delta =
                        (nominal * self.config.max_stretch_ratio).floor() as i64;
                    let lo = prev_tick
                        .saturating_add(min_stretch_delta.max(self.config.min_marker_tick_gap));
                    let hi = prev_tick
                        .saturating_add(max_stretch_delta.max(self.config.min_marker_tick_gap));
                    if lo <= hi {
                        if target_tick < lo {
                            target_tick = lo;
                            clamped_by_constraints = true;
                        } else if target_tick > hi {
                            target_tick = hi;
                            clamped_by_constraints = true;
                        }
                    }
                }
            }

            let delta_ticks = target_tick.saturating_sub(original_tick);
            let snapped = eligible && target_tick != original_tick;

            prev_accepted = Some((candidate.source_sample, target_tick));
            results.push(TransientSnapResult {
                source_sample: candidate.source_sample,
                original_tick,
                nearest_grid_tick,
                snapped_tick: target_tick,
                delta_ticks,
                snapped,
                clamped_by_constraints,
            });
        }

        Ok(results)
    }

    pub fn quantize_transients_as_markers(
        &mut self,
        transients: &[TransientCandidate],
        policy: &TransientSnapPolicy,
        starting_id: u64,
    ) -> Result<Vec<WarpMarkerId>, WarpSpecError> {
        let snapped_list = self.snap_transients_to_grid(transients, policy)?;
        let mut inserted_ids = Vec::new();
        let mut next_id = starting_id;

        for item in snapped_list {
            if !item.snapped {
                continue;
            }
            while self.id_index.contains_key(&WarpMarkerId(next_id)) {
                next_id = next_id.checked_add(1).ok_or_else(|| {
                    WarpSpecError::NumericOverflow("锚点编号分配溢出".to_string())
                })?;
            }
            let marker = WarpMarker {
                id: WarpMarkerId(next_id),
                source_sample: item.source_sample,
                timeline_tick: item.snapped_tick,
                locked: false,
            };
            if self.insert_marker(marker).is_ok() {
                inserted_ids.push(marker.id);
                next_id = next_id.checked_add(1).ok_or_else(|| {
                    WarpSpecError::NumericOverflow("锚点编号递增溢出".to_string())
                })?;
            }
        }

        Ok(inserted_ids)
    }

    fn rebuild_index(&mut self) {
        self.id_index.clear();
        for (idx, marker) in self.markers.iter().enumerate() {
            self.id_index.insert(marker.id, idx);
        }
    }

    fn first_segment_ticks_per_sample(&self) -> f64 {
        if self.markers.len() < 2 {
            return self.config.nominal_ticks_per_sample();
        }
        let left = self.markers[0];
        let right = self.markers[1];
        (right.timeline_tick - left.timeline_tick) as f64
            / (right.source_sample - left.source_sample) as f64
    }

    fn last_segment_ticks_per_sample(&self) -> f64 {
        let len = self.markers.len();
        if len < 2 {
            return self.config.nominal_ticks_per_sample();
        }
        let left = self.markers[len - 2];
        let right = self.markers[len - 1];
        (right.timeline_tick - left.timeline_tick) as f64
            / (right.source_sample - left.source_sample) as f64
    }

    fn compute_drag_bounds(&self, idx: usize, mode: WarpDragMode) -> DragBounds {
        let current_tick = self.markers[idx].timeline_tick;
        let nominal_tps = self.config.nominal_ticks_per_sample();

        let mut collision_min = i64::MIN / 2;
        let mut collision_max = i64::MAX / 2;
        let mut stretch_min = i64::MIN / 2;
        let mut stretch_max = i64::MAX / 2;

        if idx > 0 {
            let left = self.markers[idx - 1];
            collision_min = left
                .timeline_tick
                .saturating_add(self.config.min_marker_tick_gap);
            let sample_delta = (self.markers[idx].source_sample - left.source_sample) as f64;
            let nominal_ticks = sample_delta * nominal_tps;
            let min_delta = (nominal_ticks * self.config.min_stretch_ratio).ceil() as i64;
            let max_delta = (nominal_ticks * self.config.max_stretch_ratio).floor() as i64;
            let s_min = left
                .timeline_tick
                .saturating_add(min_delta.max(self.config.min_marker_tick_gap));
            let s_max = left
                .timeline_tick
                .saturating_add(max_delta.max(self.config.min_marker_tick_gap));
            if s_min <= s_max {
                stretch_min = stretch_min.max(s_min);
                stretch_max = stretch_max.min(s_max);
            }
        }

        if mode == WarpDragMode::Single && idx + 1 < self.markers.len() {
            let right = self.markers[idx + 1];
            collision_max = right
                .timeline_tick
                .saturating_sub(self.config.min_marker_tick_gap);
            let sample_delta = (right.source_sample - self.markers[idx].source_sample) as f64;
            let nominal_ticks = sample_delta * nominal_tps;
            let min_delta = (nominal_ticks * self.config.min_stretch_ratio).ceil() as i64;
            let max_delta = (nominal_ticks * self.config.max_stretch_ratio).floor() as i64;
            let r_max = right
                .timeline_tick
                .saturating_sub(min_delta.max(self.config.min_marker_tick_gap));
            let r_min = right
                .timeline_tick
                .saturating_sub(max_delta.max(self.config.min_marker_tick_gap));
            if r_min <= r_max {
                stretch_min = stretch_min.max(r_min);
                stretch_max = stretch_max.min(r_max);
            }
        }

        let mut final_min = collision_min.max(stretch_min);
        let mut final_max = collision_max.min(stretch_max);
        if final_min > final_max {
            final_min = current_tick;
            final_max = current_tick;
        }

        DragBounds {
            collision_min,
            collision_max,
            stretch_min,
            stretch_max,
            final_min,
            final_max,
        }
    }

    fn plan_drag(
        &self,
        id: WarpMarkerId,
        requested_tick: i64,
        mode: WarpDragMode,
    ) -> Result<(WarpDragPreview, Vec<WarpMarker>), WarpSpecError> {
        let Some(&idx) = self.id_index.get(&id) else {
            return Err(WarpSpecError::MarkerNotFound(id));
        };
        if self.markers[idx].locked {
            return Err(WarpSpecError::MarkerLocked(id));
        }

        if mode == WarpDragMode::RippleAfter {
            for marker in &self.markers[idx..] {
                if marker.locked {
                    return Err(WarpSpecError::MarkerLocked(marker.id));
                }
            }
        }

        let bounds = self.compute_drag_bounds(idx, mode);
        let applied_tick = requested_tick.clamp(bounds.final_min, bounds.final_max);
        let clamped_by_collision =
            requested_tick < bounds.collision_min || requested_tick > bounds.collision_max;
        let clamped_by_stretch_limit = !clamped_by_collision
            && (requested_tick < bounds.stretch_min || requested_tick > bounds.stretch_max);

        let delta_tick = applied_tick
            .checked_sub(self.markers[idx].timeline_tick)
            .ok_or_else(|| WarpSpecError::NumericOverflow("拖拽位移计算溢出".to_string()))?;

        let mut updated = self.markers.clone();
        let mut affected_marker_ids = BTreeSet::new();

        match mode {
            WarpDragMode::Single => {
                updated[idx].timeline_tick = applied_tick;
                affected_marker_ids.insert(updated[idx].id);
            }
            WarpDragMode::RippleAfter => {
                for marker in &mut updated[idx..] {
                    marker.timeline_tick = marker
                        .timeline_tick
                        .checked_add(delta_tick)
                        .ok_or_else(|| {
                            WarpSpecError::NumericOverflow("连锁位移计算溢出".to_string())
                        })?;
                    affected_marker_ids.insert(marker.id);
                }
            }
        }

        let warnings = analyze_marker_slice(&self.config, &updated)
            .into_iter()
            .filter(|seg| seg.severity != StretchSeverity::Normal)
            .collect();

        let preview = WarpDragPreview {
            marker_id: id,
            requested_tick,
            applied_tick,
            delta_tick,
            clamped_by_collision,
            clamped_by_stretch_limit,
            affected_marker_ids,
            warnings,
        };

        Ok((preview, updated))
    }
}

#[derive(Debug, Clone, Copy)]
struct DragBounds {
    collision_min: i64,
    collision_max: i64,
    stretch_min: i64,
    stretch_max: i64,
    final_min: i64,
    final_max: i64,
}

fn analyze_marker_slice(
    config: &WarpGridConfig,
    markers: &[WarpMarker],
) -> Vec<WarpSegmentAnalysis> {
    if markers.len() < 2 {
        return Vec::new();
    }
    let nominal_tps = config.nominal_ticks_per_sample();
    let mut result = Vec::with_capacity(markers.len() - 1);

    for pair in markers.windows(2) {
        let left = pair[0];
        let right = pair[1];
        let source_delta_samples = right.source_sample - left.source_sample;
        let timeline_delta_ticks = right.timeline_tick - left.timeline_tick;
        let nominal_ticks = (source_delta_samples as f64) * nominal_tps;
        let raw_stretch_ratio = (timeline_delta_ticks as f64) / nominal_ticks;
        let effective_stretch_ratio =
            raw_stretch_ratio.clamp(config.min_stretch_ratio, config.max_stretch_ratio);

        let severity = if raw_stretch_ratio + RATIO_EPSILON < config.min_stretch_ratio {
            StretchSeverity::ClampedLow
        } else if raw_stretch_ratio - RATIO_EPSILON > config.max_stretch_ratio {
            StretchSeverity::ClampedHigh
        } else if raw_stretch_ratio + RATIO_EPSILON < config.warn_min_stretch_ratio {
            StretchSeverity::WarningLow
        } else if raw_stretch_ratio - RATIO_EPSILON > config.warn_max_stretch_ratio {
            StretchSeverity::WarningHigh
        } else {
            StretchSeverity::Normal
        };

        result.push(WarpSegmentAnalysis {
            left_marker_id: left.id,
            right_marker_id: right.id,
            source_delta_samples,
            timeline_delta_ticks,
            raw_stretch_ratio,
            effective_stretch_ratio,
            severity,
        });
    }

    result
}

fn nearest_grid_line(tick: i64, step: i64) -> Result<i64, WarpSpecError> {
    let rem = tick.rem_euclid(step);
    let lower = tick
        .checked_sub(rem)
        .ok_or_else(|| WarpSpecError::NumericOverflow("下界网格计算溢出".to_string()))?;
    let upper = lower
        .checked_add(step)
        .ok_or_else(|| WarpSpecError::NumericOverflow("上界网格计算溢出".to_string()))?;
    let dist_lower = rem;
    let dist_upper = step - rem;
    if dist_lower <= dist_upper {
        Ok(lower)
    } else {
        Ok(upper)
    }
}

#[cfg(test)]
mod tests;
