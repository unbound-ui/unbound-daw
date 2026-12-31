use core::fmt;
use std::collections::BTreeSet;
use std::error::Error;

pub const SPEC_SCHEMA_VERSION: u32 = 1;
pub const DEFAULT_MIN_MARKER_SPACING_SAMPLES: u64 = 128;
pub const DEFAULT_MIN_STRETCH_RATIO: f64 = 0.25;
pub const DEFAULT_MAX_STRETCH_RATIO: f64 = 4.0;
pub const DEFAULT_SAFE_MIN_STRETCH_RATIO: f64 = 0.5;
pub const DEFAULT_SAFE_MAX_STRETCH_RATIO: f64 = 2.0;
pub const DEFAULT_WARN_MIN_STRETCH_RATIO: f64 = 0.75;
pub const DEFAULT_WARN_MAX_STRETCH_RATIO: f64 = 1.5;
pub const DEFAULT_MAX_MARKERS_PER_CLIP: usize = 8192;
pub const DEFAULT_MAX_UNDO_DEPTH: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ElasticMarkerError {
    EmptyClipRange,
    InvalidSpacingConstraint,
    InvalidStretchRatioBounds,
    InvalidMarkerLimit,
    InvalidSchemaVersion {
        expected: u32,
        actual: u32,
    },
    NonFiniteRatio,
    NonMonotonicMarkerOrder {
        index: usize,
        previous_sample: u64,
        current_sample: u64,
    },
    MarkerSpacingViolation {
        index: usize,
        gap_samples: u64,
        min_spacing_samples: u64,
    },
    MarkerOutOfClipBounds {
        index: usize,
        sample: u64,
        clip_length_samples: u64,
    },
    MarkerLimitExceeded {
        count: usize,
        max_count: usize,
    },
    DuplicateMarkerId {
        id: u64,
    },
    MarkerNotFound {
        id: u64,
    },
    AnchorLocked {
        id: u64,
    },
    MissingBoundaryAnchor,
    InvalidBoundaryAnchorPosition,
    SegmentDurationZero,
    UndoStackEmpty,
    RedoStackEmpty,
    InfeasibleTargetRange,
}

impl ElasticMarkerError {
    pub const fn static_message(&self) -> &'static str {
        match self {
            Self::EmptyClipRange => "音频片段采样长度必须大于零",
            Self::InvalidSpacingConstraint => "瞬态标记最小间距约束无效",
            Self::InvalidStretchRatioBounds => "拉伸比率安全区间上下界无效",
            Self::InvalidMarkerLimit => "瞬态标记数量上限无效",
            Self::InvalidSchemaVersion { .. } => "快照协议版本不兼容",
            Self::NonFiniteRatio => "拉伸比率必须为有限数值",
            Self::NonMonotonicMarkerOrder { .. } => "瞬态标记序列必须严格单调递增",
            Self::MarkerSpacingViolation { .. } => "相邻瞬态标记间距小于最小安全间距",
            Self::MarkerOutOfClipBounds { .. } => "瞬态标记位置超出音频片段边界",
            Self::MarkerLimitExceeded { .. } => "瞬态标记数量超过片段允许上限",
            Self::DuplicateMarkerId { .. } => "存在重复的瞬态标记编号",
            Self::MarkerNotFound { .. } => "未找到指定的瞬态标记",
            Self::AnchorLocked { .. } => "音频片段边界锚点已锁定，不允许移动或删除",
            Self::MissingBoundaryAnchor => "缺少音频片段首尾边界锚点",
            Self::InvalidBoundaryAnchorPosition => "音频片段首尾边界锚点位置无效",
            Self::SegmentDurationZero => "源区间或目标区间时长必须大于零",
            Self::UndoStackEmpty => "当前没有可撤销的历史快照",
            Self::RedoStackEmpty => "当前没有可重做的历史快照",
            Self::InfeasibleTargetRange => "目标位置无法同时满足最小间距与拉伸比率安全区间",
        }
    }
}

impl fmt::Display for ElasticMarkerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSchemaVersion { expected, actual } => {
                write!(
                    f,
                    "{}（期望 {}，实际 {}）",
                    self.static_message(),
                    expected,
                    actual
                )
            }
            Self::NonMonotonicMarkerOrder {
                index,
                previous_sample,
                current_sample,
            } => {
                write!(
                    f,
                    "{}（索引 {}，前一位置 {}，当前位置 {}）",
                    self.static_message(),
                    index,
                    previous_sample,
                    current_sample
                )
            }
            Self::MarkerSpacingViolation {
                index,
                gap_samples,
                min_spacing_samples,
            } => {
                write!(
                    f,
                    "{}（索引 {}，当前间距 {}，最小间距 {}）",
                    self.static_message(),
                    index,
                    gap_samples,
                    min_spacing_samples
                )
            }
            Self::MarkerOutOfClipBounds {
                index,
                sample,
                clip_length_samples,
            } => {
                write!(
                    f,
                    "{}（索引 {}，位置 {}，片段长度 {}）",
                    self.static_message(),
                    index,
                    sample,
                    clip_length_samples
                )
            }
            Self::MarkerLimitExceeded { count, max_count } => {
                write!(
                    f,
                    "{}（当前 {}，上限 {}）",
                    self.static_message(),
                    count,
                    max_count
                )
            }
            Self::DuplicateMarkerId { id } => {
                write!(f, "{}（编号 {}）", self.static_message(), id)
            }
            Self::MarkerNotFound { id } => {
                write!(f, "{}（编号 {}）", self.static_message(), id)
            }
            Self::AnchorLocked { id } => {
                write!(f, "{}（编号 {}）", self.static_message(), id)
            }
            _ => f.write_str(self.static_message()),
        }
    }
}

impl Error for ElasticMarkerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MarkerKind {
    StartAnchor,
    Transient,
    EndAnchor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElasticMarker {
    pub id: u64,
    pub source_sample: u64,
    pub target_sample: u64,
    pub kind: MarkerKind,
    pub locked: bool,
}

impl ElasticMarker {
    pub const fn is_boundary_anchor(&self) -> bool {
        matches!(self.kind, MarkerKind::StartAnchor | MarkerKind::EndAnchor)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RatioQualityBand {
    Transparent,
    AudibleArtifact,
    ClampedToSafeBound,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RatioClampOutcome {
    pub requested_ratio: f64,
    pub applied_ratio: f64,
    pub was_clamped: bool,
    pub quality_band: RatioQualityBand,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StretchRatioPolicy {
    pub min_ratio: f64,
    pub max_ratio: f64,
    pub warn_min_ratio: f64,
    pub warn_max_ratio: f64,
}

impl StretchRatioPolicy {
    pub const fn commercial_default() -> Self {
        Self {
            min_ratio: DEFAULT_SAFE_MIN_STRETCH_RATIO,
            max_ratio: DEFAULT_SAFE_MAX_STRETCH_RATIO,
            warn_min_ratio: DEFAULT_WARN_MIN_STRETCH_RATIO,
            warn_max_ratio: DEFAULT_WARN_MAX_STRETCH_RATIO,
        }
    }

    pub const fn wide_creative() -> Self {
        Self {
            min_ratio: DEFAULT_MIN_STRETCH_RATIO,
            max_ratio: DEFAULT_MAX_STRETCH_RATIO,
            warn_min_ratio: DEFAULT_SAFE_MIN_STRETCH_RATIO,
            warn_max_ratio: DEFAULT_SAFE_MAX_STRETCH_RATIO,
        }
    }

    pub fn validate(&self) -> Result<(), ElasticMarkerError> {
        if !self.min_ratio.is_finite()
            || !self.max_ratio.is_finite()
            || !self.warn_min_ratio.is_finite()
            || !self.warn_max_ratio.is_finite()
        {
            return Err(ElasticMarkerError::NonFiniteRatio);
        }
        if self.min_ratio <= 0.0 || self.min_ratio > 1.0 || self.max_ratio < 1.0 {
            return Err(ElasticMarkerError::InvalidStretchRatioBounds);
        }
        if self.min_ratio >= self.max_ratio {
            return Err(ElasticMarkerError::InvalidStretchRatioBounds);
        }
        if self.warn_min_ratio < self.min_ratio
            || self.warn_max_ratio > self.max_ratio
            || self.warn_min_ratio > 1.0
            || self.warn_max_ratio < 1.0
        {
            return Err(ElasticMarkerError::InvalidStretchRatioBounds);
        }
        Ok(())
    }

    pub fn clamp_ratio(
        &self,
        requested_ratio: f64,
    ) -> Result<RatioClampOutcome, ElasticMarkerError> {
        self.validate()?;
        if !requested_ratio.is_finite() || requested_ratio <= 0.0 {
            return Err(ElasticMarkerError::NonFiniteRatio);
        }
        let applied_ratio = requested_ratio.clamp(self.min_ratio, self.max_ratio);
        let was_clamped = (applied_ratio - requested_ratio).abs() > f64::EPSILON;
        let quality_band = if was_clamped {
            RatioQualityBand::ClampedToSafeBound
        } else if applied_ratio < self.warn_min_ratio || applied_ratio > self.warn_max_ratio {
            RatioQualityBand::AudibleArtifact
        } else {
            RatioQualityBand::Transparent
        };
        Ok(RatioClampOutcome {
            requested_ratio,
            applied_ratio,
            was_clamped,
            quality_band,
        })
    }

    pub fn compute_segment_ratio(
        &self,
        source_span_samples: u64,
        target_span_samples: u64,
    ) -> Result<RatioClampOutcome, ElasticMarkerError> {
        if source_span_samples == 0 || target_span_samples == 0 {
            return Err(ElasticMarkerError::SegmentDurationZero);
        }
        let raw_ratio = (target_span_samples as f64) / (source_span_samples as f64);
        self.clamp_ratio(raw_ratio)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarkerConstraintConfig {
    pub min_source_spacing_samples: u64,
    pub min_target_spacing_samples: u64,
    pub max_markers_per_clip: usize,
    pub max_undo_depth: usize,
    pub stretch_policy: StretchRatioPolicy,
}

impl MarkerConstraintConfig {
    pub const fn commercial_default() -> Self {
        Self {
            min_source_spacing_samples: DEFAULT_MIN_MARKER_SPACING_SAMPLES,
            min_target_spacing_samples: DEFAULT_MIN_MARKER_SPACING_SAMPLES,
            max_markers_per_clip: DEFAULT_MAX_MARKERS_PER_CLIP,
            max_undo_depth: DEFAULT_MAX_UNDO_DEPTH,
            stretch_policy: StretchRatioPolicy::commercial_default(),
        }
    }

    pub fn validate(&self) -> Result<(), ElasticMarkerError> {
        if self.min_source_spacing_samples == 0 || self.min_target_spacing_samples == 0 {
            return Err(ElasticMarkerError::InvalidSpacingConstraint);
        }
        if self.max_markers_per_clip < 2 {
            return Err(ElasticMarkerError::InvalidMarkerLimit);
        }
        self.stretch_policy.validate()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StretchSegmentReport {
    pub start_marker_id: u64,
    pub end_marker_id: u64,
    pub source_span_samples: u64,
    pub target_span_samples: u64,
    pub applied_ratio: f64,
    pub was_clamped: bool,
    pub quality_band: RatioQualityBand,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElasticClipSnapshot {
    pub schema_version: u32,
    pub revision: u64,
    pub clip_length_samples: u64,
    pub next_marker_id: u64,
    pub markers: Vec<ElasticMarker>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ElasticMarkerSpecState {
    clip_length_samples: u64,
    config: MarkerConstraintConfig,
    markers: Vec<ElasticMarker>,
    revision: u64,
    next_marker_id: u64,
}

impl ElasticMarkerSpecState {
    pub fn new(
        clip_length_samples: u64,
        config: MarkerConstraintConfig,
    ) -> Result<Self, ElasticMarkerError> {
        config.validate()?;
        if clip_length_samples == 0 || clip_length_samples < config.min_source_spacing_samples {
            return Err(ElasticMarkerError::EmptyClipRange);
        }
        let start = ElasticMarker {
            id: 1,
            source_sample: 0,
            target_sample: 0,
            kind: MarkerKind::StartAnchor,
            locked: true,
        };
        let end = ElasticMarker {
            id: 2,
            source_sample: clip_length_samples,
            target_sample: clip_length_samples,
            kind: MarkerKind::EndAnchor,
            locked: true,
        };
        let state = Self {
            clip_length_samples,
            config,
            markers: vec![start, end],
            revision: 0,
            next_marker_id: 3,
        };
        state.validate_all()?;
        Ok(state)
    }

    pub fn markers(&self) -> &[ElasticMarker] {
        &self.markers
    }

    pub const fn revision(&self) -> u64 {
        self.revision
    }

    pub const fn clip_length_samples(&self) -> u64 {
        self.clip_length_samples
    }

    pub const fn config(&self) -> &MarkerConstraintConfig {
        &self.config
    }

    pub fn validate_all(&self) -> Result<(), ElasticMarkerError> {
        self.config.validate()?;
        validate_marker_slice(self.clip_length_samples, &self.config, &self.markers)
    }

    pub fn insert_transient(
        &mut self,
        source_sample: u64,
        target_sample: u64,
    ) -> Result<u64, ElasticMarkerError> {
        if self.markers.len() >= self.config.max_markers_per_clip {
            return Err(ElasticMarkerError::MarkerLimitExceeded {
                count: self.markers.len() + 1,
                max_count: self.config.max_markers_per_clip,
            });
        }
        if source_sample > self.clip_length_samples {
            return Err(ElasticMarkerError::MarkerOutOfClipBounds {
                index: self.markers.len(),
                sample: source_sample,
                clip_length_samples: self.clip_length_samples,
            });
        }
        let insert_idx = self
            .markers
            .partition_point(|marker| marker.source_sample <= source_sample);
        let id = self.next_marker_id;
        let candidate = ElasticMarker {
            id,
            source_sample,
            target_sample,
            kind: MarkerKind::Transient,
            locked: false,
        };
        let mut proposed = self.markers.clone();
        proposed.insert(insert_idx, candidate);
        validate_marker_slice(self.clip_length_samples, &self.config, &proposed)?;
        self.markers = proposed;
        self.next_marker_id = self.next_marker_id.saturating_add(1);
        self.revision = self.revision.saturating_add(1);
        Ok(id)
    }

    pub fn move_marker_target(
        &mut self,
        marker_id: u64,
        desired_target_sample: u64,
    ) -> Result<RatioClampOutcome, ElasticMarkerError> {
        let Some(index) = self
            .markers
            .iter()
            .position(|marker| marker.id == marker_id)
        else {
            return Err(ElasticMarkerError::MarkerNotFound { id: marker_id });
        };
        let current = self.markers[index];
        if current.locked || current.is_boundary_anchor() {
            return Err(ElasticMarkerError::AnchorLocked { id: marker_id });
        }
        if index == 0 || index + 1 >= self.markers.len() {
            return Err(ElasticMarkerError::MissingBoundaryAnchor);
        }
        let prev = self.markers[index - 1];
        let next = self.markers[index + 1];
        let (safe_min, safe_max) = compute_safe_target_bounds(prev, current, next, &self.config)?;
        let clamped_target = desired_target_sample.clamp(safe_min, safe_max);
        let left_source = current.source_sample.saturating_sub(prev.source_sample);
        let left_desired = desired_target_sample.saturating_sub(prev.target_sample);
        let left_ratio = if left_desired == 0 {
            self.config.stretch_policy.min_ratio
        } else {
            (left_desired as f64) / (left_source as f64)
        };
        let outcome = self.config.stretch_policy.clamp_ratio(left_ratio)?;
        let was_clamped = clamped_target != desired_target_sample || outcome.was_clamped;
        let quality_band = if was_clamped {
            RatioQualityBand::ClampedToSafeBound
        } else {
            outcome.quality_band
        };
        let applied_target_span = clamped_target.saturating_sub(prev.target_sample);
        let applied_ratio = (applied_target_span as f64) / (left_source as f64);

        self.markers[index].target_sample = clamped_target;
        self.revision = self.revision.saturating_add(1);
        self.validate_all()?;

        Ok(RatioClampOutcome {
            requested_ratio: left_ratio,
            applied_ratio,
            was_clamped,
            quality_band,
        })
    }

    pub fn remove_marker(&mut self, marker_id: u64) -> Result<(), ElasticMarkerError> {
        let Some(index) = self
            .markers
            .iter()
            .position(|marker| marker.id == marker_id)
        else {
            return Err(ElasticMarkerError::MarkerNotFound { id: marker_id });
        };
        let target = self.markers[index];
        if target.locked || target.is_boundary_anchor() {
            return Err(ElasticMarkerError::AnchorLocked { id: marker_id });
        }
        let mut proposed = self.markers.clone();
        proposed.remove(index);
        validate_marker_slice(self.clip_length_samples, &self.config, &proposed)?;
        self.markers = proposed;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_boundary_anchors_locked(&mut self, locked: bool) -> Result<(), ElasticMarkerError> {
        let Some(first) = self.markers.first() else {
            return Err(ElasticMarkerError::MissingBoundaryAnchor);
        };
        let Some(last) = self.markers.last() else {
            return Err(ElasticMarkerError::MissingBoundaryAnchor);
        };
        if first.kind != MarkerKind::StartAnchor || last.kind != MarkerKind::EndAnchor {
            return Err(ElasticMarkerError::MissingBoundaryAnchor);
        }
        if let Some(first_mut) = self.markers.first_mut() {
            first_mut.locked = locked;
        }
        if let Some(last_mut) = self.markers.last_mut() {
            last_mut.locked = locked;
        }
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn evaluate_segments(&self) -> Result<Vec<StretchSegmentReport>, ElasticMarkerError> {
        self.validate_all()?;
        let mut reports = Vec::with_capacity(self.markers.len().saturating_sub(1));
        for pair in self.markers.windows(2) {
            let start = pair[0];
            let end = pair[1];
            let source_span_samples = end.source_sample.saturating_sub(start.source_sample);
            let target_span_samples = end.target_sample.saturating_sub(start.target_sample);
            let outcome = self
                .config
                .stretch_policy
                .compute_segment_ratio(source_span_samples, target_span_samples)?;
            reports.push(StretchSegmentReport {
                start_marker_id: start.id,
                end_marker_id: end.id,
                source_span_samples,
                target_span_samples,
                applied_ratio: outcome.applied_ratio,
                was_clamped: outcome.was_clamped,
                quality_band: outcome.quality_band,
            });
        }
        Ok(reports)
    }

    pub fn create_snapshot(&self) -> ElasticClipSnapshot {
        ElasticClipSnapshot {
            schema_version: SPEC_SCHEMA_VERSION,
            revision: self.revision,
            clip_length_samples: self.clip_length_samples,
            next_marker_id: self.next_marker_id,
            markers: self.markers.clone(),
        }
    }

    pub fn restore_snapshot(
        &mut self,
        snapshot: &ElasticClipSnapshot,
    ) -> Result<(), ElasticMarkerError> {
        if snapshot.schema_version != SPEC_SCHEMA_VERSION {
            return Err(ElasticMarkerError::InvalidSchemaVersion {
                expected: SPEC_SCHEMA_VERSION,
                actual: snapshot.schema_version,
            });
        }
        validate_marker_slice(
            snapshot.clip_length_samples,
            &self.config,
            &snapshot.markers,
        )?;
        self.clip_length_samples = snapshot.clip_length_samples;
        self.markers = snapshot.markers.clone();
        self.revision = snapshot.revision;
        self.next_marker_id = snapshot.next_marker_id;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ElasticSnapshotHistory {
    undo_stack: Vec<ElasticClipSnapshot>,
    redo_stack: Vec<ElasticClipSnapshot>,
    max_depth: usize,
}

impl ElasticSnapshotHistory {
    pub const fn new(max_depth: usize) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_depth,
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn record_before_edit(&mut self, snapshot: ElasticClipSnapshot) {
        if self.max_depth == 0 {
            self.redo_stack.clear();
            return;
        }
        if self.undo_stack.len() >= self.max_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snapshot);
        self.redo_stack.clear();
    }

    pub fn undo(&mut self, state: &mut ElasticMarkerSpecState) -> Result<u64, ElasticMarkerError> {
        let Some(previous) = self.undo_stack.pop() else {
            return Err(ElasticMarkerError::UndoStackEmpty);
        };
        let current = state.create_snapshot();
        if let Err(err) = state.restore_snapshot(&previous) {
            self.undo_stack.push(previous);
            return Err(err);
        }
        self.redo_stack.push(current);
        Ok(state.revision())
    }

    pub fn redo(&mut self, state: &mut ElasticMarkerSpecState) -> Result<u64, ElasticMarkerError> {
        let Some(next) = self.redo_stack.pop() else {
            return Err(ElasticMarkerError::RedoStackEmpty);
        };
        let current = state.create_snapshot();
        if let Err(err) = state.restore_snapshot(&next) {
            self.redo_stack.push(next);
            return Err(err);
        }
        self.undo_stack.push(current);
        Ok(state.revision())
    }
}

fn validate_marker_slice(
    clip_length_samples: u64,
    config: &MarkerConstraintConfig,
    markers: &[ElasticMarker],
) -> Result<(), ElasticMarkerError> {
    if clip_length_samples == 0 {
        return Err(ElasticMarkerError::EmptyClipRange);
    }
    if markers.len() > config.max_markers_per_clip {
        return Err(ElasticMarkerError::MarkerLimitExceeded {
            count: markers.len(),
            max_count: config.max_markers_per_clip,
        });
    }
    let Some(first) = markers.first() else {
        return Err(ElasticMarkerError::MissingBoundaryAnchor);
    };
    let Some(last) = markers.last() else {
        return Err(ElasticMarkerError::MissingBoundaryAnchor);
    };
    if first.kind != MarkerKind::StartAnchor || last.kind != MarkerKind::EndAnchor {
        return Err(ElasticMarkerError::MissingBoundaryAnchor);
    }
    if first.source_sample != 0
        || first.target_sample != 0
        || last.source_sample != clip_length_samples
    {
        return Err(ElasticMarkerError::InvalidBoundaryAnchorPosition);
    }

    let mut seen_ids = BTreeSet::new();
    for (index, marker) in markers.iter().enumerate() {
        if !seen_ids.insert(marker.id) {
            return Err(ElasticMarkerError::DuplicateMarkerId { id: marker.id });
        }
        if marker.source_sample > clip_length_samples {
            return Err(ElasticMarkerError::MarkerOutOfClipBounds {
                index,
                sample: marker.source_sample,
                clip_length_samples,
            });
        }
        if index > 0 {
            let previous = markers[index - 1];
            if marker.source_sample <= previous.source_sample {
                return Err(ElasticMarkerError::NonMonotonicMarkerOrder {
                    index,
                    previous_sample: previous.source_sample,
                    current_sample: marker.source_sample,
                });
            }
            if marker.target_sample <= previous.target_sample {
                return Err(ElasticMarkerError::NonMonotonicMarkerOrder {
                    index,
                    previous_sample: previous.target_sample,
                    current_sample: marker.target_sample,
                });
            }
            let source_gap = marker.source_sample - previous.source_sample;
            if source_gap < config.min_source_spacing_samples {
                return Err(ElasticMarkerError::MarkerSpacingViolation {
                    index,
                    gap_samples: source_gap,
                    min_spacing_samples: config.min_source_spacing_samples,
                });
            }
            let target_gap = marker.target_sample - previous.target_sample;
            if target_gap < config.min_target_spacing_samples {
                return Err(ElasticMarkerError::MarkerSpacingViolation {
                    index,
                    gap_samples: target_gap,
                    min_spacing_samples: config.min_target_spacing_samples,
                });
            }
        }
    }
    Ok(())
}

fn compute_safe_target_bounds(
    prev: ElasticMarker,
    current: ElasticMarker,
    next: ElasticMarker,
    config: &MarkerConstraintConfig,
) -> Result<(u64, u64), ElasticMarkerError> {
    let left_source = current.source_sample.saturating_sub(prev.source_sample);
    let right_source = next.source_sample.saturating_sub(current.source_sample);
    if left_source == 0 || right_source == 0 {
        return Err(ElasticMarkerError::SegmentDurationZero);
    }
    let policy = config.stretch_policy;
    let left_min_span = ((left_source as f64) * policy.min_ratio).ceil() as u64;
    let left_max_span = ((left_source as f64) * policy.max_ratio).floor() as u64;
    let right_min_span = ((right_source as f64) * policy.min_ratio).ceil() as u64;
    let right_max_span = ((right_source as f64) * policy.max_ratio).floor() as u64;

    let min_from_left = prev
        .target_sample
        .saturating_add(left_min_span.max(config.min_target_spacing_samples));
    let max_from_left = prev.target_sample.saturating_add(left_max_span);

    let min_from_right = next.target_sample.saturating_sub(right_max_span);
    let max_from_right = next
        .target_sample
        .saturating_sub(right_min_span.max(config.min_target_spacing_samples));

    let safe_min = min_from_left.max(min_from_right);
    let safe_max = max_from_left.min(max_from_right);
    if safe_min > safe_max {
        return Err(ElasticMarkerError::InfeasibleTargetRange);
    }
    Ok((safe_min, safe_max))
}

#[cfg(test)]
mod tests;
