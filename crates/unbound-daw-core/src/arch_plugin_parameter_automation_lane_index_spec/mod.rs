use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TimeUnit {
    Tick,
    Sample,
}

impl fmt::Display for TimeUnit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tick => write!(f, "脉冲刻度"),
            Self::Sample => write!(f, "采样点"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeRange {
    pub start: u64,
    pub end: u64,
}

impl TimeRange {
    pub fn new(start: u64, end: u64) -> Result<Self, AutomationIndexError> {
        if start > end {
            return Err(AutomationIndexError::InvalidTimeRange { start, end });
        }
        Ok(Self { start, end })
    }

    pub fn span(&self) -> u64 {
        self.end.saturating_sub(self.start)
    }

    pub fn overlaps_or_adjacent(&self, other: &Self) -> bool {
        self.start <= other.end && other.start <= self.end
    }

    pub fn merge(&self, other: &Self) -> Self {
        Self {
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PluginParamKey {
    pub track_id: u32,
    pub plugin_slot: u16,
    pub parameter_id: u32,
}

impl PluginParamKey {
    pub fn new(track_id: u32, plugin_slot: u16, parameter_id: u32) -> Self {
        Self {
            track_id,
            plugin_slot,
            parameter_id,
        }
    }
}

impl fmt::Display for PluginParamKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "轨道{}-插件槽位{}-参数{}",
            self.track_id, self.plugin_slot, self.parameter_id
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurveKind {
    Step,
    Linear,
    Exponential { tension_milli: i32 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub time: u64,
    pub value: f64,
    pub curve: CurveKind,
}

impl AutomationPoint {
    pub fn new(time: u64, value: f64, curve: CurveKind) -> Self {
        Self { time, value, curve }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvelopeSegment {
    pub start_time: u64,
    pub end_time: u64,
    pub start_value: f64,
    pub end_value: f64,
    pub curve: CurveKind,
}

impl EnvelopeSegment {
    pub fn evaluate(&self, time: u64) -> f64 {
        if time <= self.start_time || self.end_time <= self.start_time {
            return self.start_value;
        }
        if time >= self.end_time {
            return self.end_value;
        }
        let span = (self.end_time - self.start_time) as f64;
        let ratio = ((time - self.start_time) as f64 / span).clamp(0.0, 1.0);
        match self.curve {
            CurveKind::Step => self.start_value,
            CurveKind::Linear => self.start_value + (self.end_value - self.start_value) * ratio,
            CurveKind::Exponential { tension_milli } => {
                if tension_milli == 0 {
                    self.start_value + (self.end_value - self.start_value) * ratio
                } else {
                    let k = (tension_milli as f64) / 200.0;
                    let denom = k.exp() - 1.0;
                    if denom.abs() < 1e-12 || !denom.is_finite() {
                        self.start_value + (self.end_value - self.start_value) * ratio
                    } else {
                        let curved = ((k * ratio).exp() - 1.0) / denom;
                        self.start_value + (self.end_value - self.start_value) * curved
                    }
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SegmentBoundaryKind {
    DefaultFallback,
    BeforeFirstPoint,
    ExactPoint,
    InterpolatedSegment,
    AfterLastPoint,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SampleEvalResult {
    pub time: u64,
    pub value: f64,
    pub source_chunk_id: Option<u64>,
    pub binary_search_steps: usize,
    pub boundary_kind: SegmentBoundaryKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RangeQueryReport {
    pub range: TimeRange,
    pub points_in_range: Vec<AutomationPoint>,
    pub active_segments: Vec<EnvelopeSegment>,
    pub touched_chunk_ids: Vec<u64>,
    pub binary_search_steps: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChunkIndexConfig {
    pub time_unit: TimeUnit,
    pub chunk_span: u64,
    pub default_value: f64,
    pub min_value: f64,
    pub max_value: f64,
    pub max_tension_milli: i32,
    pub epsilon_value: f64,
}

impl ChunkIndexConfig {
    pub fn validate(&self) -> Result<(), AutomationIndexError> {
        if self.chunk_span == 0 {
            return Err(AutomationIndexError::InvalidConfig(
                "稀疏分块时间跨度必须大于零".to_string(),
            ));
        }
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || self.min_value >= self.max_value
        {
            return Err(AutomationIndexError::InvalidConfig(
                "参数最小与最大值必须为有限数且最小值严格小于最大值".to_string(),
            ));
        }
        if !self.default_value.is_finite()
            || self.default_value < self.min_value
            || self.default_value > self.max_value
        {
            return Err(AutomationIndexError::InvalidConfig(
                "默认参数值必须位于有效取值区间内".to_string(),
            ));
        }
        if self.max_tension_milli <= 0 || self.max_tension_milli > 2000 {
            return Err(AutomationIndexError::InvalidConfig(
                "指数曲率张力上限必须位于1至2000毫单位之间".to_string(),
            ));
        }
        if !self.epsilon_value.is_finite() || self.epsilon_value < 0.0 {
            return Err(AutomationIndexError::InvalidConfig(
                "剪枝容差必须为非负有限数".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SparseChunkSummary {
    pub chunk_id: u64,
    pub first_point_index: usize,
    pub point_count: usize,
    pub min_time: u64,
    pub max_time: u64,
    pub min_value: f64,
    pub max_value: f64,
    pub carry_in_point_index: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordWriteMode {
    Touch,
    Latch,
    Write,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecordPassRequest {
    pub mode: RecordWriteMode,
    pub time_unit: TimeUnit,
    pub window_start: u64,
    pub window_end: u64,
    pub latch_end: Option<u64>,
    pub samples: Vec<AutomationPoint>,
    pub prune_redundant: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordPassAudit {
    pub mode: RecordWriteMode,
    pub effective_range: TimeRange,
    pub removed_point_count: usize,
    pub inserted_point_count: usize,
    pub pruned_redundant_count: usize,
    pub marked_dirty_chunks: Vec<u64>,
    pub return_anchor_restored: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RebuildStrategy {
    NoOp,
    IncrementalDirtyChunks,
    FullRebuild,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirtyRebuildAudit {
    pub key: PluginParamKey,
    pub strategy: RebuildStrategy,
    pub rebuilt_chunk_count: usize,
    pub removed_chunk_count: usize,
    pub carry_in_relinked_count: usize,
    pub scanned_point_count: usize,
    pub dirty_range_count: usize,
    pub synced_revision: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IndexHealthAudit {
    pub key: PluginParamKey,
    pub is_healthy: bool,
    pub is_synced: bool,
    pub total_points: usize,
    pub active_chunk_count: usize,
    pub pending_dirty_chunks: usize,
    pub sparse_density_ratio: f64,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GlobalIndexAuditReport {
    pub total_lanes: usize,
    pub healthy_lanes: usize,
    pub dirty_lanes: usize,
    pub total_points: usize,
    pub total_sparse_chunks: usize,
    pub lane_audits: BTreeMap<PluginParamKey, IndexHealthAudit>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AutomationIndexError {
    InvalidConfig(String),
    LaneAlreadyExists(PluginParamKey),
    LaneNotFound(PluginParamKey),
    InvalidTimeRange {
        start: u64,
        end: u64,
    },
    InvalidPointValue {
        time: u64,
        value: f64,
        min_value: f64,
        max_value: f64,
    },
    InvalidCurveTension {
        tension_milli: i32,
        max_tension_milli: i32,
    },
    NonMonotonicInput {
        previous_time: u64,
        current_time: u64,
    },
    EmptyRecordSamples,
    SampleOutsideWindow {
        sample_time: u64,
        window_start: u64,
        window_end: u64,
    },
    IndexOutOfSync {
        key: PluginParamKey,
        lane_revision: u64,
        index_revision: u64,
    },
    TimeUnitMismatch {
        lane_unit: TimeUnit,
        request_unit: TimeUnit,
    },
}

impl fmt::Display for AutomationIndexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(detail) => write!(f, "自动化通道索引配置无效：{}", detail),
            Self::LaneAlreadyExists(key) => write!(f, "参数自动化通道已存在：{}", key),
            Self::LaneNotFound(key) => write!(f, "未找到指定的参数自动化通道：{}", key),
            Self::InvalidTimeRange { start, end } => {
                write!(f, "无效时间区间：起始时间 {} 大于结束时间 {}", start, end)
            }
            Self::InvalidPointValue {
                time,
                value,
                min_value,
                max_value,
            } => write!(
                f,
                "时间点 {} 的参数值 {} 超出允许范围 [{}, {}] 或非有限数",
                time, value, min_value, max_value
            ),
            Self::InvalidCurveTension {
                tension_milli,
                max_tension_milli,
            } => write!(
                f,
                "指数曲率张力 {} 超出允许绝对值上限 {}",
                tension_milli, max_tension_milli
            ),
            Self::NonMonotonicInput {
                previous_time,
                current_time,
            } => write!(
                f,
                "控制点时间序列未保持单调递增：前一点 {}，当前点 {}",
                previous_time, current_time
            ),
            Self::EmptyRecordSamples => write!(f, "录制覆盖写请求未提供任何采样控制点"),
            Self::SampleOutsideWindow {
                sample_time,
                window_start,
                window_end,
            } => write!(
                f,
                "录制采样时间 {} 超出录制窗口 [{}, {}]",
                sample_time, window_start, window_end
            ),
            Self::IndexOutOfSync {
                key,
                lane_revision,
                index_revision,
            } => write!(
                f,
                "通道 {} 稀疏索引尚未同步：数据版本 {}，索引版本 {}",
                key, lane_revision, index_revision
            ),
            Self::TimeUnitMismatch {
                lane_unit,
                request_unit,
            } => write!(
                f,
                "时间单位不匹配：通道使用{}，请求使用{}",
                lane_unit, request_unit
            ),
        }
    }
}

impl std::error::Error for AutomationIndexError {}

#[derive(Debug, Clone)]
pub struct AutomationLane {
    key: PluginParamKey,
    config: ChunkIndexConfig,
    points: Vec<AutomationPoint>,
    chunk_directory: Vec<SparseChunkSummary>,
    dirty_chunks: BTreeSet<u64>,
    dirty_ranges: Vec<TimeRange>,
    revision: u64,
    index_revision: u64,
}

impl AutomationLane {
    pub fn new(
        key: PluginParamKey,
        config: ChunkIndexConfig,
    ) -> Result<Self, AutomationIndexError> {
        config.validate()?;
        Ok(Self {
            key,
            config,
            points: Vec::new(),
            chunk_directory: Vec::new(),
            dirty_chunks: BTreeSet::new(),
            dirty_ranges: Vec::new(),
            revision: 0,
            index_revision: 0,
        })
    }

    pub fn key(&self) -> PluginParamKey {
        self.key
    }

    pub fn config(&self) -> ChunkIndexConfig {
        self.config
    }

    pub fn points(&self) -> &[AutomationPoint] {
        &self.points
    }

    pub fn chunk_directory(&self) -> &[SparseChunkSummary] {
        &self.chunk_directory
    }

    pub fn dirty_chunks(&self) -> &BTreeSet<u64> {
        &self.dirty_chunks
    }

    pub fn dirty_ranges(&self) -> &[TimeRange] {
        &self.dirty_ranges
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn index_revision(&self) -> u64 {
        self.index_revision
    }

    pub fn is_synced(&self) -> bool {
        self.revision == self.index_revision && self.dirty_chunks.is_empty()
    }

    pub fn chunk_id_for_time(&self, time: u64) -> u64 {
        time / self.config.chunk_span
    }

    fn validate_point(&self, point: AutomationPoint) -> Result<(), AutomationIndexError> {
        if !point.value.is_finite()
            || point.value < self.config.min_value
            || point.value > self.config.max_value
        {
            return Err(AutomationIndexError::InvalidPointValue {
                time: point.time,
                value: point.value,
                min_value: self.config.min_value,
                max_value: self.config.max_value,
            });
        }
        if let CurveKind::Exponential { tension_milli } = point.curve {
            let abs_tension = tension_milli.saturating_abs();
            if abs_tension > self.config.max_tension_milli {
                return Err(AutomationIndexError::InvalidCurveTension {
                    tension_milli,
                    max_tension_milli: self.config.max_tension_milli,
                });
            }
        }
        Ok(())
    }

    fn mark_dirty_range(&mut self, range: TimeRange) {
        let start_chunk = self.chunk_id_for_time(range.start);
        let end_chunk = self.chunk_id_for_time(range.end);
        for cid in start_chunk..=end_chunk {
            self.dirty_chunks.insert(cid);
        }
        self.dirty_ranges.push(range);
        self.dirty_ranges.sort_by_key(|r| (r.start, r.end));
        let mut merged: Vec<TimeRange> = Vec::with_capacity(self.dirty_ranges.len());
        for item in self.dirty_ranges.drain(..) {
            if let Some(last) = merged.last_mut() {
                if last.overlaps_or_adjacent(&item) {
                    *last = last.merge(&item);
                    continue;
                }
            }
            merged.push(item);
        }
        self.dirty_ranges = merged;
    }

    pub fn upsert_point(&mut self, point: AutomationPoint) -> Result<(), AutomationIndexError> {
        self.validate_point(point)?;
        match self.points.binary_search_by_key(&point.time, |p| p.time) {
            Ok(idx) => {
                self.points[idx] = point;
            }
            Err(idx) => {
                self.points.insert(idx, point);
            }
        }
        let cid = self.chunk_id_for_time(point.time);
        self.dirty_chunks.insert(cid);
        self.mark_dirty_range(TimeRange {
            start: point.time,
            end: point.time,
        });
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn upsert_points(
        &mut self,
        points: &[AutomationPoint],
    ) -> Result<usize, AutomationIndexError> {
        if points.is_empty() {
            return Ok(0);
        }
        for (idx, pt) in points.iter().enumerate() {
            self.validate_point(*pt)?;
            if idx > 0 && pt.time < points[idx - 1].time {
                return Err(AutomationIndexError::NonMonotonicInput {
                    previous_time: points[idx - 1].time,
                    current_time: pt.time,
                });
            }
        }
        for pt in points {
            match self.points.binary_search_by_key(&pt.time, |p| p.time) {
                Ok(pos) => self.points[pos] = *pt,
                Err(pos) => self.points.insert(pos, *pt),
            }
            let cid = self.chunk_id_for_time(pt.time);
            self.dirty_chunks.insert(cid);
        }
        if let (Some(first), Some(last)) = (points.first(), points.last()) {
            self.mark_dirty_range(TimeRange {
                start: first.time,
                end: last.time,
            });
        }
        self.revision = self.revision.saturating_add(1);
        Ok(points.len())
    }

    pub fn remove_range(&mut self, range: TimeRange) -> Result<usize, AutomationIndexError> {
        let start_idx = self.points.partition_point(|p| p.time < range.start);
        let end_idx = self.points.partition_point(|p| p.time <= range.end);
        let removed_count = end_idx.saturating_sub(start_idx);
        if removed_count == 0 {
            return Ok(0);
        }
        let mut affected_chunks = BTreeSet::new();
        for pt in &self.points[start_idx..end_idx] {
            affected_chunks.insert(self.chunk_id_for_time(pt.time));
        }
        self.points.drain(start_idx..end_idx);
        for cid in affected_chunks {
            self.dirty_chunks.insert(cid);
        }
        self.mark_dirty_range(range);
        self.revision = self.revision.saturating_add(1);
        Ok(removed_count)
    }

    fn eval_points_direct(&self, time: u64) -> f64 {
        if self.points.is_empty() {
            return self.config.default_value;
        }
        match self.points.binary_search_by_key(&time, |p| p.time) {
            Ok(idx) => self.points[idx].value,
            Err(0) => self.points[0].value,
            Err(idx) if idx >= self.points.len() => self.points[self.points.len() - 1].value,
            Err(idx) => {
                let left = self.points[idx - 1];
                let right = self.points[idx];
                let seg = EnvelopeSegment {
                    start_time: left.time,
                    end_time: right.time,
                    start_value: left.value,
                    end_value: right.value,
                    curve: left.curve,
                };
                seg.evaluate(time)
            }
        }
    }

    fn prune_samples(&self, samples: &[AutomationPoint]) -> (Vec<AutomationPoint>, usize) {
        if samples.len() <= 2 {
            return (samples.to_vec(), 0);
        }
        let mut kept: Vec<AutomationPoint> = Vec::with_capacity(samples.len());
        kept.push(samples[0]);
        let mut pruned = 0usize;
        let eps = self.config.epsilon_value;
        for idx in 1..(samples.len() - 1) {
            let prev = kept[kept.len() - 1];
            let curr = samples[idx];
            let next = samples[idx + 1];
            let removable = if prev.curve == curr.curve {
                match prev.curve {
                    CurveKind::Step => (curr.value - prev.value).abs() <= eps,
                    CurveKind::Linear => {
                        let seg = EnvelopeSegment {
                            start_time: prev.time,
                            end_time: next.time,
                            start_value: prev.value,
                            end_value: next.value,
                            curve: CurveKind::Linear,
                        };
                        (seg.evaluate(curr.time) - curr.value).abs() <= eps
                    }
                    CurveKind::Exponential { .. } => false,
                }
            } else {
                false
            };
            if removable {
                pruned = pruned.saturating_add(1);
            } else {
                kept.push(curr);
            }
        }
        kept.push(samples[samples.len() - 1]);
        (kept, pruned)
    }

    pub fn apply_record_pass(
        &mut self,
        request: &RecordPassRequest,
    ) -> Result<RecordPassAudit, AutomationIndexError> {
        if request.time_unit != self.config.time_unit {
            return Err(AutomationIndexError::TimeUnitMismatch {
                lane_unit: self.config.time_unit,
                request_unit: request.time_unit,
            });
        }
        if request.window_start > request.window_end {
            return Err(AutomationIndexError::InvalidTimeRange {
                start: request.window_start,
                end: request.window_end,
            });
        }
        if request.samples.is_empty() {
            return Err(AutomationIndexError::EmptyRecordSamples);
        }
        let effective_end = match request.mode {
            RecordWriteMode::Touch | RecordWriteMode::Write => request.window_end,
            RecordWriteMode::Latch => {
                let target_end = request.latch_end.unwrap_or(request.window_end);
                if target_end < request.window_end {
                    return Err(AutomationIndexError::InvalidTimeRange {
                        start: request.window_end,
                        end: target_end,
                    });
                }
                target_end
            }
        };

        let mut dedup_samples: Vec<AutomationPoint> = Vec::with_capacity(request.samples.len());
        for (idx, pt) in request.samples.iter().enumerate() {
            self.validate_point(*pt)?;
            if pt.time < request.window_start || pt.time > request.window_end {
                return Err(AutomationIndexError::SampleOutsideWindow {
                    sample_time: pt.time,
                    window_start: request.window_start,
                    window_end: request.window_end,
                });
            }
            if idx > 0 && pt.time < request.samples[idx - 1].time {
                return Err(AutomationIndexError::NonMonotonicInput {
                    previous_time: request.samples[idx - 1].time,
                    current_time: pt.time,
                });
            }
            if let Some(last) = dedup_samples.last_mut() {
                if last.time == pt.time {
                    *last = *pt;
                    continue;
                }
            }
            dedup_samples.push(*pt);
        }

        let had_existing_points = !self.points.is_empty();
        let has_tail_after_window = self
            .points
            .last()
            .is_some_and(|last| last.time > effective_end);
        let original_exit_value = self.eval_points_direct(effective_end);

        let remove_start = self
            .points
            .partition_point(|p| p.time < request.window_start);
        let remove_end = self.points.partition_point(|p| p.time <= effective_end);
        let removed_point_count = remove_end.saturating_sub(remove_start);

        let mut dirty_set = BTreeSet::new();
        for pt in &self.points[remove_start..remove_end] {
            dirty_set.insert(self.chunk_id_for_time(pt.time));
        }

        let (mut staged, pruned_redundant_count) = if request.prune_redundant {
            self.prune_samples(&dedup_samples)
        } else {
            (dedup_samples, 0)
        };

        if request.mode == RecordWriteMode::Latch {
            if let Some(last_written) = staged.last().copied() {
                if effective_end > last_written.time {
                    staged.push(AutomationPoint::new(
                        effective_end,
                        last_written.value,
                        CurveKind::Step,
                    ));
                }
            }
        }

        let mut return_anchor_restored = false;
        if matches!(
            request.mode,
            RecordWriteMode::Touch | RecordWriteMode::Latch
        ) && had_existing_points
            && has_tail_after_window
            && effective_end < u64::MAX
        {
            let anchor_time = effective_end.saturating_add(1);
            let next_existing_at_anchor = self
                .points
                .get(remove_end)
                .is_some_and(|p| p.time == anchor_time);
            let last_written_val = staged
                .last()
                .map(|p| p.value)
                .unwrap_or(self.config.default_value);
            if !next_existing_at_anchor
                && (last_written_val - original_exit_value).abs() > self.config.epsilon_value
            {
                staged.push(AutomationPoint::new(
                    anchor_time,
                    original_exit_value,
                    CurveKind::Linear,
                ));
                return_anchor_restored = true;
            }
        }

        let inserted_point_count = staged.len();
        for pt in &staged {
            dirty_set.insert(self.chunk_id_for_time(pt.time));
        }

        let mut rebuilt_points =
            Vec::with_capacity(self.points.len() - removed_point_count + inserted_point_count);
        rebuilt_points.extend_from_slice(&self.points[..remove_start]);
        rebuilt_points.extend_from_slice(&staged);
        rebuilt_points.extend_from_slice(&self.points[remove_end..]);
        self.points = rebuilt_points;

        let mark_end = if return_anchor_restored {
            effective_end.saturating_add(1)
        } else {
            effective_end
        };
        for cid in &dirty_set {
            self.dirty_chunks.insert(*cid);
        }
        self.mark_dirty_range(TimeRange {
            start: request.window_start,
            end: mark_end,
        });
        self.revision = self.revision.saturating_add(1);

        Ok(RecordPassAudit {
            mode: request.mode,
            effective_range: TimeRange {
                start: request.window_start,
                end: effective_end,
            },
            removed_point_count,
            inserted_point_count,
            pruned_redundant_count,
            marked_dirty_chunks: dirty_set.into_iter().collect(),
            return_anchor_restored,
        })
    }

    fn build_chunk_summary(
        &self,
        chunk_id: u64,
        start_idx: usize,
        end_idx: usize,
    ) -> SparseChunkSummary {
        let slice = &self.points[start_idx..end_idx];
        let mut min_val = slice[0].value;
        let mut max_val = slice[0].value;
        for pt in &slice[1..] {
            if pt.value < min_val {
                min_val = pt.value;
            }
            if pt.value > max_val {
                max_val = pt.value;
            }
        }
        SparseChunkSummary {
            chunk_id,
            first_point_index: start_idx,
            point_count: end_idx - start_idx,
            min_time: slice[0].time,
            max_time: slice[slice.len() - 1].time,
            min_value: min_val,
            max_value: max_val,
            carry_in_point_index: if start_idx > 0 {
                Some(start_idx - 1)
            } else {
                None
            },
        }
    }

    pub fn rebuild_dirty_chunks(&mut self, force_full: bool) -> DirtyRebuildAudit {
        let dirty_range_count = self.dirty_ranges.len();
        if !force_full && self.dirty_chunks.is_empty() && self.index_revision == self.revision {
            return DirtyRebuildAudit {
                key: self.key,
                strategy: RebuildStrategy::NoOp,
                rebuilt_chunk_count: 0,
                removed_chunk_count: 0,
                carry_in_relinked_count: 0,
                scanned_point_count: 0,
                dirty_range_count: 0,
                synced_revision: self.index_revision,
            };
        }

        let should_full = force_full
            || self.chunk_directory.is_empty()
            || self.points.is_empty()
            || self.dirty_chunks.len().saturating_mul(2) > self.chunk_directory.len();

        if should_full {
            let old_chunk_count = self.chunk_directory.len();
            self.chunk_directory.clear();
            let mut idx = 0usize;
            while idx < self.points.len() {
                let cid = self.chunk_id_for_time(self.points[idx].time);
                let mut end = idx + 1;
                while end < self.points.len()
                    && self.chunk_id_for_time(self.points[end].time) == cid
                {
                    end += 1;
                }
                let summary = self.build_chunk_summary(cid, idx, end);
                self.chunk_directory.push(summary);
                idx = end;
            }
            let new_count = self.chunk_directory.len();
            let removed_chunk_count = old_chunk_count.saturating_sub(new_count);
            let scanned_point_count = self.points.len();
            self.dirty_chunks.clear();
            self.dirty_ranges.clear();
            self.index_revision = self.revision;
            return DirtyRebuildAudit {
                key: self.key,
                strategy: RebuildStrategy::FullRebuild,
                rebuilt_chunk_count: new_count,
                removed_chunk_count,
                carry_in_relinked_count: new_count.saturating_sub(1),
                scanned_point_count,
                dirty_range_count,
                synced_revision: self.index_revision,
            };
        }

        let mut rebuilt_chunk_count = 0usize;
        let mut removed_chunk_count = 0usize;
        let mut scanned_point_count = 0usize;
        let dirty_list: Vec<u64> = self.dirty_chunks.iter().copied().collect();

        for cid in dirty_list {
            let chunk_start_time = cid.saturating_mul(self.config.chunk_span);
            let chunk_end_time = cid.saturating_add(1).saturating_mul(self.config.chunk_span);
            let start_idx = self.points.partition_point(|p| p.time < chunk_start_time);
            let end_idx = self.points.partition_point(|p| p.time < chunk_end_time);
            scanned_point_count = scanned_point_count.saturating_add(end_idx - start_idx);

            match self
                .chunk_directory
                .binary_search_by_key(&cid, |c| c.chunk_id)
            {
                Ok(dir_idx) => {
                    if start_idx == end_idx {
                        self.chunk_directory.remove(dir_idx);
                        removed_chunk_count = removed_chunk_count.saturating_add(1);
                    } else {
                        self.chunk_directory[dir_idx] =
                            self.build_chunk_summary(cid, start_idx, end_idx);
                        rebuilt_chunk_count = rebuilt_chunk_count.saturating_add(1);
                    }
                }
                Err(dir_idx) => {
                    if start_idx < end_idx {
                        let summary = self.build_chunk_summary(cid, start_idx, end_idx);
                        self.chunk_directory.insert(dir_idx, summary);
                        rebuilt_chunk_count = rebuilt_chunk_count.saturating_add(1);
                    }
                }
            }
        }

        let mut running_offset = 0usize;
        let mut carry_in_relinked_count = 0usize;
        for summary in &mut self.chunk_directory {
            let target_carry = if running_offset > 0 {
                Some(running_offset - 1)
            } else {
                None
            };
            if summary.first_point_index != running_offset
                || summary.carry_in_point_index != target_carry
            {
                summary.first_point_index = running_offset;
                summary.carry_in_point_index = target_carry;
                carry_in_relinked_count = carry_in_relinked_count.saturating_add(1);
            }
            running_offset = running_offset.saturating_add(summary.point_count);
        }

        self.dirty_chunks.clear();
        self.dirty_ranges.clear();
        self.index_revision = self.revision;

        DirtyRebuildAudit {
            key: self.key,
            strategy: RebuildStrategy::IncrementalDirtyChunks,
            rebuilt_chunk_count,
            removed_chunk_count,
            carry_in_relinked_count,
            scanned_point_count,
            dirty_range_count,
            synced_revision: self.index_revision,
        }
    }

    fn ensure_synced(&self) -> Result<(), AutomationIndexError> {
        if !self.is_synced() {
            return Err(AutomationIndexError::IndexOutOfSync {
                key: self.key,
                lane_revision: self.revision,
                index_revision: self.index_revision,
            });
        }
        Ok(())
    }

    fn binary_search_chunks(&self, target_chunk: u64) -> (Result<usize, usize>, usize) {
        let mut low = 0usize;
        let mut high = self.chunk_directory.len();
        let mut steps = 0usize;
        while low < high {
            steps += 1;
            let mid = low + (high - low) / 2;
            let mid_cid = self.chunk_directory[mid].chunk_id;
            if mid_cid == target_chunk {
                return (Ok(mid), steps);
            } else if mid_cid < target_chunk {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        (Err(low), steps)
    }

    fn binary_search_points_in_slice(
        &self,
        start_idx: usize,
        end_idx: usize,
        target_time: u64,
    ) -> (Result<usize, usize>, usize) {
        let mut low = start_idx;
        let mut high = end_idx;
        let mut steps = 0usize;
        while low < high {
            steps += 1;
            let mid = low + (high - low) / 2;
            let mid_time = self.points[mid].time;
            if mid_time == target_time {
                return (Ok(mid), steps);
            } else if mid_time < target_time {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        (Err(low), steps)
    }

    pub fn evaluate_at(&self, time: u64) -> Result<SampleEvalResult, AutomationIndexError> {
        self.ensure_synced()?;
        if self.points.is_empty() {
            return Ok(SampleEvalResult {
                time,
                value: self.config.default_value,
                source_chunk_id: None,
                binary_search_steps: 0,
                boundary_kind: SegmentBoundaryKind::DefaultFallback,
            });
        }

        let target_cid = self.chunk_id_for_time(time);
        let (chunk_res, chunk_steps) = self.binary_search_chunks(target_cid);

        match chunk_res {
            Ok(dir_idx) => {
                let summary = self.chunk_directory[dir_idx];
                let slice_start = summary.first_point_index;
                let slice_end = slice_start + summary.point_count;
                let (pt_res, pt_steps) =
                    self.binary_search_points_in_slice(slice_start, slice_end, time);
                let total_steps = chunk_steps + pt_steps;

                match pt_res {
                    Ok(exact_idx) => Ok(SampleEvalResult {
                        time,
                        value: self.points[exact_idx].value,
                        source_chunk_id: Some(summary.chunk_id),
                        binary_search_steps: total_steps,
                        boundary_kind: SegmentBoundaryKind::ExactPoint,
                    }),
                    Err(insert_idx) => {
                        if insert_idx == slice_start {
                            if let Some(carry_idx) = summary.carry_in_point_index {
                                let left = self.points[carry_idx];
                                let right = self.points[slice_start];
                                let seg = EnvelopeSegment {
                                    start_time: left.time,
                                    end_time: right.time,
                                    start_value: left.value,
                                    end_value: right.value,
                                    curve: left.curve,
                                };
                                Ok(SampleEvalResult {
                                    time,
                                    value: seg.evaluate(time),
                                    source_chunk_id: Some(summary.chunk_id),
                                    binary_search_steps: total_steps,
                                    boundary_kind: SegmentBoundaryKind::InterpolatedSegment,
                                })
                            } else {
                                Ok(SampleEvalResult {
                                    time,
                                    value: self.points[slice_start].value,
                                    source_chunk_id: Some(summary.chunk_id),
                                    binary_search_steps: total_steps,
                                    boundary_kind: SegmentBoundaryKind::BeforeFirstPoint,
                                })
                            }
                        } else if insert_idx == slice_end {
                            if dir_idx + 1 < self.chunk_directory.len() {
                                let left = self.points[slice_end - 1];
                                let next_summary = self.chunk_directory[dir_idx + 1];
                                let right = self.points[next_summary.first_point_index];
                                let seg = EnvelopeSegment {
                                    start_time: left.time,
                                    end_time: right.time,
                                    start_value: left.value,
                                    end_value: right.value,
                                    curve: left.curve,
                                };
                                Ok(SampleEvalResult {
                                    time,
                                    value: seg.evaluate(time),
                                    source_chunk_id: Some(summary.chunk_id),
                                    binary_search_steps: total_steps,
                                    boundary_kind: SegmentBoundaryKind::InterpolatedSegment,
                                })
                            } else {
                                Ok(SampleEvalResult {
                                    time,
                                    value: self.points[slice_end - 1].value,
                                    source_chunk_id: Some(summary.chunk_id),
                                    binary_search_steps: total_steps,
                                    boundary_kind: SegmentBoundaryKind::AfterLastPoint,
                                })
                            }
                        } else {
                            let left = self.points[insert_idx - 1];
                            let right = self.points[insert_idx];
                            let seg = EnvelopeSegment {
                                start_time: left.time,
                                end_time: right.time,
                                start_value: left.value,
                                end_value: right.value,
                                curve: left.curve,
                            };
                            Ok(SampleEvalResult {
                                time,
                                value: seg.evaluate(time),
                                source_chunk_id: Some(summary.chunk_id),
                                binary_search_steps: total_steps,
                                boundary_kind: SegmentBoundaryKind::InterpolatedSegment,
                            })
                        }
                    }
                }
            }
            Err(insert_dir_idx) => {
                if insert_dir_idx == 0 {
                    let first_chunk = self.chunk_directory[0];
                    Ok(SampleEvalResult {
                        time,
                        value: self.points[first_chunk.first_point_index].value,
                        source_chunk_id: Some(first_chunk.chunk_id),
                        binary_search_steps: chunk_steps,
                        boundary_kind: SegmentBoundaryKind::BeforeFirstPoint,
                    })
                } else if insert_dir_idx >= self.chunk_directory.len() {
                    let last_chunk = self.chunk_directory[self.chunk_directory.len() - 1];
                    let last_pt_idx = last_chunk.first_point_index + last_chunk.point_count - 1;
                    Ok(SampleEvalResult {
                        time,
                        value: self.points[last_pt_idx].value,
                        source_chunk_id: Some(last_chunk.chunk_id),
                        binary_search_steps: chunk_steps,
                        boundary_kind: SegmentBoundaryKind::AfterLastPoint,
                    })
                } else {
                    let left_chunk = self.chunk_directory[insert_dir_idx - 1];
                    let right_chunk = self.chunk_directory[insert_dir_idx];
                    let left_pt =
                        self.points[left_chunk.first_point_index + left_chunk.point_count - 1];
                    let right_pt = self.points[right_chunk.first_point_index];
                    let seg = EnvelopeSegment {
                        start_time: left_pt.time,
                        end_time: right_pt.time,
                        start_value: left_pt.value,
                        end_value: right_pt.value,
                        curve: left_pt.curve,
                    };
                    Ok(SampleEvalResult {
                        time,
                        value: seg.evaluate(time),
                        source_chunk_id: Some(left_chunk.chunk_id),
                        binary_search_steps: chunk_steps,
                        boundary_kind: SegmentBoundaryKind::InterpolatedSegment,
                    })
                }
            }
        }
    }

    pub fn evaluate_batch(
        &self,
        times: &[u64],
    ) -> Result<Vec<SampleEvalResult>, AutomationIndexError> {
        self.ensure_synced()?;
        let mut results = Vec::with_capacity(times.len());
        for &t in times {
            results.push(self.evaluate_at(t)?);
        }
        Ok(results)
    }

    pub fn query_range(&self, range: TimeRange) -> Result<RangeQueryReport, AutomationIndexError> {
        self.ensure_synced()?;
        if self.points.is_empty() {
            return Ok(RangeQueryReport {
                range,
                points_in_range: Vec::new(),
                active_segments: Vec::new(),
                touched_chunk_ids: Vec::new(),
                binary_search_steps: 0,
            });
        }

        let start_cid = self.chunk_id_for_time(range.start);
        let end_cid = self.chunk_id_for_time(range.end);
        let (start_chunk_res, s_steps) = self.binary_search_chunks(start_cid);
        let (end_chunk_res, e_steps) = self.binary_search_chunks(end_cid);
        let mut total_steps = s_steps + e_steps;

        let dir_start = match start_chunk_res {
            Ok(i) | Err(i) => i,
        };
        let dir_end = match end_chunk_res {
            Ok(i) => i + 1,
            Err(i) => i,
        };

        let touched_chunk_ids: Vec<u64> = if dir_start < dir_end {
            self.chunk_directory[dir_start..dir_end]
                .iter()
                .filter(|c| c.min_time <= range.end && c.max_time >= range.start)
                .map(|c| c.chunk_id)
                .collect()
        } else {
            Vec::new()
        };

        let lo_bound = if dir_start < self.chunk_directory.len() {
            let chunk = self.chunk_directory[dir_start];
            let (pt_res, steps) = self.binary_search_points_in_slice(
                chunk.first_point_index,
                chunk.first_point_index + chunk.point_count,
                range.start,
            );
            total_steps += steps;
            match pt_res {
                Ok(i) | Err(i) => i,
            }
        } else {
            self.points.len()
        };

        let hi_bound = if dir_end > 0 {
            let last_chunk = self.chunk_directory[dir_end - 1];
            let (pt_res, steps) = self.binary_search_points_in_slice(
                last_chunk.first_point_index,
                last_chunk.first_point_index + last_chunk.point_count,
                range.end,
            );
            total_steps += steps;
            match pt_res {
                Ok(i) => i + 1,
                Err(i) => i,
            }
        } else {
            0
        };

        let points_in_range = if lo_bound < hi_bound {
            self.points[lo_bound..hi_bound].to_vec()
        } else {
            Vec::new()
        };

        let seg_start = lo_bound.saturating_sub(1);
        let seg_end = hi_bound.min(self.points.len().saturating_sub(1));
        let mut active_segments = Vec::new();
        if self.points.len() >= 2 && seg_start < self.points.len() - 1 {
            let upper = if hi_bound < self.points.len() {
                hi_bound
            } else {
                seg_end
            };
            for i in seg_start..upper {
                if i + 1 < self.points.len() {
                    let left = self.points[i];
                    let right = self.points[i + 1];
                    if left.time <= range.end && right.time >= range.start {
                        active_segments.push(EnvelopeSegment {
                            start_time: left.time,
                            end_time: right.time,
                            start_value: left.value,
                            end_value: right.value,
                            curve: left.curve,
                        });
                    }
                }
            }
        }

        Ok(RangeQueryReport {
            range,
            points_in_range,
            active_segments,
            touched_chunk_ids,
            binary_search_steps: total_steps,
        })
    }

    pub fn audit_health(&self) -> IndexHealthAudit {
        let mut diagnostics = Vec::new();
        let synced = self.is_synced();
        if !synced {
            diagnostics.push(format!(
                "索引未同步：数据版本 {}，索引版本 {}，待重建脏分块 {} 个",
                self.revision,
                self.index_revision,
                self.dirty_chunks.len()
            ));
        }

        for idx in 1..self.points.len() {
            if self.points[idx].time <= self.points[idx - 1].time {
                diagnostics.push(format!(
                    "控制点序列非严格递增：索引 {} 时间 {} 不大于前一点 {}",
                    idx,
                    self.points[idx].time,
                    self.points[idx - 1].time
                ));
            }
        }

        if synced {
            let mut offset = 0usize;
            for (dir_idx, summary) in self.chunk_directory.iter().enumerate() {
                if dir_idx > 0 && summary.chunk_id <= self.chunk_directory[dir_idx - 1].chunk_id {
                    diagnostics.push(format!(
                        "稀疏分块目录编号未严格递增：目录位 {} 分块 {}",
                        dir_idx, summary.chunk_id
                    ));
                }
                if summary.first_point_index != offset {
                    diagnostics.push(format!(
                        "分块 {} 起始偏移漂移：记录 {}，应为 {}",
                        summary.chunk_id, summary.first_point_index, offset
                    ));
                }
                let target_carry = if offset > 0 { Some(offset - 1) } else { None };
                if summary.carry_in_point_index != target_carry {
                    diagnostics.push(format!("分块 {} 跨块衔接索引异常", summary.chunk_id));
                }
                offset = offset.saturating_add(summary.point_count);
            }
            if offset != self.points.len() {
                diagnostics.push(format!(
                    "分块总点数 {} 与轨道实际点数 {} 不一致",
                    offset,
                    self.points.len()
                ));
            }
        }

        let sparse_density_ratio = if let (Some(first), Some(last)) =
            (self.chunk_directory.first(), self.chunk_directory.last())
        {
            let span_chunks = last
                .chunk_id
                .saturating_sub(first.chunk_id)
                .saturating_add(1);
            (self.chunk_directory.len() as f64) / (span_chunks as f64)
        } else {
            0.0
        };

        let is_healthy = diagnostics.is_empty();
        IndexHealthAudit {
            key: self.key,
            is_healthy,
            is_synced: synced,
            total_points: self.points.len(),
            active_chunk_count: self.chunk_directory.len(),
            pending_dirty_chunks: self.dirty_chunks.len(),
            sparse_density_ratio,
            diagnostics,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct MultiPluginAutomationIndex {
    lanes: BTreeMap<PluginParamKey, AutomationLane>,
}

impl MultiPluginAutomationIndex {
    pub fn new() -> Self {
        Self {
            lanes: BTreeMap::new(),
        }
    }

    pub fn register_lane(
        &mut self,
        key: PluginParamKey,
        config: ChunkIndexConfig,
    ) -> Result<(), AutomationIndexError> {
        if self.lanes.contains_key(&key) {
            return Err(AutomationIndexError::LaneAlreadyExists(key));
        }
        let lane = AutomationLane::new(key, config)?;
        self.lanes.insert(key, lane);
        Ok(())
    }

    pub fn remove_lane(
        &mut self,
        key: PluginParamKey,
    ) -> Result<AutomationLane, AutomationIndexError> {
        self.lanes
            .remove(&key)
            .ok_or(AutomationIndexError::LaneNotFound(key))
    }

    pub fn lane(&self, key: PluginParamKey) -> Result<&AutomationLane, AutomationIndexError> {
        self.lanes
            .get(&key)
            .ok_or(AutomationIndexError::LaneNotFound(key))
    }

    pub fn lane_mut(
        &mut self,
        key: PluginParamKey,
    ) -> Result<&mut AutomationLane, AutomationIndexError> {
        self.lanes
            .get_mut(&key)
            .ok_or(AutomationIndexError::LaneNotFound(key))
    }

    pub fn lane_keys(&self) -> Vec<PluginParamKey> {
        self.lanes.keys().copied().collect()
    }

    pub fn keys_for_plugin(&self, track_id: u32, plugin_slot: u16) -> Vec<PluginParamKey> {
        let start = PluginParamKey::new(track_id, plugin_slot, 0);
        let end = PluginParamKey::new(track_id, plugin_slot, u32::MAX);
        self.lanes.range(start..=end).map(|(k, _)| *k).collect()
    }

    pub fn evaluate_plugin_snapshot(
        &self,
        track_id: u32,
        plugin_slot: u16,
        time: u64,
    ) -> Result<BTreeMap<u32, SampleEvalResult>, AutomationIndexError> {
        let keys = self.keys_for_plugin(track_id, plugin_slot);
        let mut snapshot = BTreeMap::new();
        for key in keys {
            if let Some(lane) = self.lanes.get(&key) {
                let eval = lane.evaluate_at(time)?;
                snapshot.insert(key.parameter_id, eval);
            }
        }
        Ok(snapshot)
    }

    pub fn rebuild_all_dirty_lanes(&mut self, force_full: bool) -> Vec<DirtyRebuildAudit> {
        let mut audits = Vec::new();
        for lane in self.lanes.values_mut() {
            if force_full || !lane.is_synced() {
                audits.push(lane.rebuild_dirty_chunks(force_full));
            }
        }
        audits
    }

    pub fn audit_all(&self) -> GlobalIndexAuditReport {
        let mut lane_audits = BTreeMap::new();
        let mut healthy_lanes = 0usize;
        let mut dirty_lanes = 0usize;
        let mut total_points = 0usize;
        let mut total_sparse_chunks = 0usize;

        for (key, lane) in &self.lanes {
            let audit = lane.audit_health();
            if audit.is_healthy {
                healthy_lanes += 1;
            }
            if !audit.is_synced {
                dirty_lanes += 1;
            }
            total_points += audit.total_points;
            total_sparse_chunks += audit.active_chunk_count;
            lane_audits.insert(*key, audit);
        }

        GlobalIndexAuditReport {
            total_lanes: self.lanes.len(),
            healthy_lanes,
            dirty_lanes,
            total_points,
            total_sparse_chunks,
            lane_audits,
        }
    }
}

#[cfg(test)]
mod tests;
