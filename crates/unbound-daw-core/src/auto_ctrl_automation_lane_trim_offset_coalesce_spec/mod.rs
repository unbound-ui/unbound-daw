use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq)]
pub enum TrimOffsetCoalesceError {
    InvalidRange {
        min: f64,
        max: f64,
    },
    NonFiniteValue {
        field: String,
    },
    InvalidTimeWindow {
        start_tick: u64,
        end_tick: u64,
    },
    InvalidWeight {
        weight: f64,
    },
    InvalidMultiplicativeOffset {
        offset_value: f64,
    },
    InvalidEpsilon {
        epsilon: f64,
    },
    EmptyCoalesceBatch,
    LaneNotFound {
        lane_id: u64,
    },
    DuplicateLaneId {
        lane_id: u64,
    },
    PointNotFound {
        point_id: u64,
    },
    DuplicatePointId {
        point_id: u64,
    },
    LayerNotFound {
        layer_id: u64,
    },
    DuplicateLayerId {
        layer_id: u64,
    },
    ReadOnlyLane {
        lane_id: u64,
    },
    SnapshotMismatch {
        lane_id: u64,
        expected_lane_id: u64,
    },
    LimitExceeded {
        label: String,
        actual: usize,
        max: usize,
    },
}

impl fmt::Display for TrimOffsetCoalesceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRange { min, max } => {
                write!(f, "参数范围无效：下界 {min} 大于或等于上界 {max}")
            }
            Self::NonFiniteValue { field } => {
                write!(f, "字段 {field} 的数值必须为有限实数")
            }
            Self::InvalidTimeWindow {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "时间窗口无效：起始 tick {start_tick} 大于结束 tick {end_tick}"
                )
            }
            Self::InvalidWeight { weight } => {
                write!(f, "相对偏移层权重无效：{weight}，必须为非负有限实数")
            }
            Self::InvalidMultiplicativeOffset { offset_value } => {
                write!(f, "乘性增益偏移值无效：{offset_value}，必须大于 0")
            }
            Self::InvalidEpsilon { epsilon } => {
                write!(f, "合并容差无效：{epsilon}，必须为非负有限实数")
            }
            Self::EmptyCoalesceBatch => write!(f, "合并写回批次不能为空"),
            Self::LaneNotFound { lane_id } => {
                write!(f, "未找到编号为 {lane_id} 的自动化轨道")
            }
            Self::DuplicateLaneId { lane_id } => {
                write!(f, "自动化轨道编号 {lane_id} 已存在")
            }
            Self::PointNotFound { point_id } => {
                write!(f, "未找到编号为 {point_id} 的自动化关键点")
            }
            Self::DuplicatePointId { point_id } => {
                write!(f, "自动化关键点编号 {point_id} 已存在")
            }
            Self::LayerNotFound { layer_id } => {
                write!(f, "未找到编号为 {layer_id} 的相对偏移层")
            }
            Self::DuplicateLayerId { layer_id } => {
                write!(f, "相对偏移层编号 {layer_id} 已存在")
            }
            Self::ReadOnlyLane { lane_id } => {
                write!(f, "自动化轨道 {lane_id} 处于只读锁定状态，禁止合并写回")
            }
            Self::SnapshotMismatch {
                lane_id,
                expected_lane_id,
            } => {
                write!(
                    f,
                    "快照轨道编号 {lane_id} 与目标轨道编号 {expected_lane_id} 不匹配"
                )
            }
            Self::LimitExceeded { label, actual, max } => {
                write!(f, "{label}数量 {actual} 超出上限 {max}")
            }
        }
    }
}

impl std::error::Error for TrimOffsetCoalesceError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParameterBounds {
    pub min: f64,
    pub max: f64,
}

impl ParameterBounds {
    pub fn new(min: f64, max: f64) -> Result<Self, TrimOffsetCoalesceError> {
        if !min.is_finite() {
            return Err(TrimOffsetCoalesceError::NonFiniteValue {
                field: String::from("参数下界"),
            });
        }
        if !max.is_finite() {
            return Err(TrimOffsetCoalesceError::NonFiniteValue {
                field: String::from("参数上界"),
            });
        }
        if min >= max {
            return Err(TrimOffsetCoalesceError::InvalidRange { min, max });
        }
        Ok(Self { min, max })
    }

    pub fn span(&self) -> f64 {
        self.max - self.min
    }

    pub fn contains(&self, value: f64) -> bool {
        value.is_finite() && value >= self.min && value <= self.max
    }

    pub fn clamp_with_overflow(&self, value: f64) -> (f64, bool, bool, f64) {
        if value < self.min {
            (self.min, true, false, value - self.min)
        } else if value > self.max {
            (self.max, false, true, value - self.max)
        } else {
            (value, false, false, 0.0)
        }
    }

    pub fn normalize(&self, value: f64) -> Result<f64, TrimOffsetCoalesceError> {
        if !value.is_finite() {
            return Err(TrimOffsetCoalesceError::NonFiniteValue {
                field: String::from("待归一化参数值"),
            });
        }
        let clamped = value.clamp(self.min, self.max);
        Ok((clamped - self.min) / self.span())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub point_id: u64,
    pub tick: u64,
    pub base_value: f64,
}

impl AutomationPoint {
    pub fn new(point_id: u64, tick: u64, base_value: f64) -> Result<Self, TrimOffsetCoalesceError> {
        if !base_value.is_finite() {
            return Err(TrimOffsetCoalesceError::NonFiniteValue {
                field: String::from("关键点基础值"),
            });
        }
        Ok(Self {
            point_id,
            tick,
            base_value,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OffsetCombineMode {
    Additive,
    RelativeScale,
    MultiplicativeGain,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrimOffsetLayer {
    pub layer_id: u64,
    pub name: String,
    pub priority: i32,
    pub enabled: bool,
    pub weight: f64,
    pub mode: OffsetCombineMode,
    pub start_tick: u64,
    pub end_tick: u64,
    pub offset_value: f64,
    pub edge_fade_ticks: u64,
}

impl TrimOffsetLayer {
    pub fn new(
        layer_id: u64,
        name: String,
        priority: i32,
        mode: OffsetCombineMode,
        start_tick: u64,
        end_tick: u64,
        offset_value: f64,
        weight: f64,
        edge_fade_ticks: u64,
    ) -> Result<Self, TrimOffsetCoalesceError> {
        if start_tick > end_tick {
            return Err(TrimOffsetCoalesceError::InvalidTimeWindow {
                start_tick,
                end_tick,
            });
        }
        if !offset_value.is_finite() {
            return Err(TrimOffsetCoalesceError::NonFiniteValue {
                field: String::from("偏移量"),
            });
        }
        if !weight.is_finite() || weight < 0.0 {
            return Err(TrimOffsetCoalesceError::InvalidWeight { weight });
        }
        if mode == OffsetCombineMode::MultiplicativeGain && offset_value <= 0.0 {
            return Err(TrimOffsetCoalesceError::InvalidMultiplicativeOffset { offset_value });
        }
        Ok(Self {
            layer_id,
            name,
            priority,
            enabled: true,
            weight,
            mode,
            start_tick,
            end_tick,
            offset_value,
            edge_fade_ticks,
        })
    }

    pub fn effective_weight_at(&self, tick: u64) -> f64 {
        if !self.enabled || tick < self.start_tick || tick > self.end_tick {
            return 0.0;
        }
        if self.edge_fade_ticks == 0 || self.start_tick == self.end_tick {
            return self.weight;
        }
        let span = self.end_tick - self.start_tick;
        let max_fade = span / 2;
        let fade = self.edge_fade_ticks.min(max_fade);
        if fade == 0 {
            return self.weight;
        }
        let dist_start = tick - self.start_tick;
        let dist_end = self.end_tick - tick;
        let ramp = dist_start.min(dist_end);
        if ramp >= fade {
            self.weight
        } else {
            self.weight * (ramp as f64 / fade as f64)
        }
    }

    pub fn apply_to(&self, value: f64, tick: u64) -> Result<(f64, bool), TrimOffsetCoalesceError> {
        let w = self.effective_weight_at(tick);
        if w == 0.0 {
            return Ok((value, false));
        }
        let next = match self.mode {
            OffsetCombineMode::Additive => value + self.offset_value * w,
            OffsetCombineMode::RelativeScale => value * (1.0 + self.offset_value * w),
            OffsetCombineMode::MultiplicativeGain => value * self.offset_value.powf(w),
        };
        if !next.is_finite() {
            return Err(TrimOffsetCoalesceError::NonFiniteValue {
                field: String::from("偏移叠加结果"),
            });
        }
        Ok((next, true))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClampStrategy {
    HardClamp,
    SaturateWithReport,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectiveSample {
    pub point_id: u64,
    pub tick: u64,
    pub base_value: f64,
    pub raw_combined_value: f64,
    pub clamped_value: f64,
    pub was_clamped_low: bool,
    pub was_clamped_high: bool,
    pub overflow_delta: f64,
    pub applied_layer_ids: Vec<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoalescePolicy {
    pub preserve_disabled_layers: bool,
    pub clear_applied_layers: bool,
    pub merge_adjacent_same_value: bool,
    pub value_epsilon: f64,
    pub clamp_strategy: ClampStrategy,
}

impl Default for CoalescePolicy {
    fn default() -> Self {
        Self {
            preserve_disabled_layers: true,
            clear_applied_layers: true,
            merge_adjacent_same_value: false,
            value_epsilon: 1e-6,
            clamp_strategy: ClampStrategy::SaturateWithReport,
        }
    }
}

impl CoalescePolicy {
    pub fn validate(&self) -> Result<(), TrimOffsetCoalesceError> {
        if !self.value_epsilon.is_finite() || self.value_epsilon < 0.0 {
            return Err(TrimOffsetCoalesceError::InvalidEpsilon {
                epsilon: self.value_epsilon,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoalesceSummary {
    pub lane_id: u64,
    pub processed_points: usize,
    pub modified_points: usize,
    pub clamped_low_count: usize,
    pub clamped_high_count: usize,
    pub max_abs_overflow: f64,
    pub applied_layer_ids: BTreeSet<u64>,
    pub remaining_layer_count: usize,
    pub deduplicated_points: usize,
    pub checksum: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaneSnapshot {
    pub lane_id: u64,
    pub points: BTreeMap<u64, AutomationPoint>,
    pub layers: BTreeMap<u64, TrimOffsetLayer>,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoalesceResult {
    pub summary: CoalesceSummary,
    pub snapshot: LaneSnapshot,
    pub samples: Vec<EffectiveSample>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationLane {
    pub lane_id: u64,
    pub name: String,
    pub bounds: ParameterBounds,
    pub locked: bool,
    pub revision: u64,
    pub points: BTreeMap<u64, AutomationPoint>,
    pub layers: BTreeMap<u64, TrimOffsetLayer>,
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(1_099_511_628_211);
    }
}

fn compute_samples_checksum(lane_id: u64, samples: &[EffectiveSample]) -> u64 {
    let mut hash: u64 = 14_695_981_039_346_656_037;
    fnv1a_update(&mut hash, &lane_id.to_le_bytes());
    for s in samples {
        fnv1a_update(&mut hash, &s.point_id.to_le_bytes());
        fnv1a_update(&mut hash, &s.tick.to_le_bytes());
        fnv1a_update(&mut hash, &s.clamped_value.to_bits().to_le_bytes());
        fnv1a_update(&mut hash, &[u8::from(s.was_clamped_low)]);
        fnv1a_update(&mut hash, &[u8::from(s.was_clamped_high)]);
    }
    hash
}

impl AutomationLane {
    pub fn new(lane_id: u64, name: String, bounds: ParameterBounds) -> Self {
        Self {
            lane_id,
            name,
            bounds,
            locked: false,
            revision: 0,
            points: BTreeMap::new(),
            layers: BTreeMap::new(),
        }
    }

    pub fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
    }

    pub fn snapshot(&self) -> LaneSnapshot {
        LaneSnapshot {
            lane_id: self.lane_id,
            points: self.points.clone(),
            layers: self.layers.clone(),
            revision: self.revision,
        }
    }

    pub fn restore_snapshot(
        &mut self,
        snapshot: &LaneSnapshot,
    ) -> Result<(), TrimOffsetCoalesceError> {
        if snapshot.lane_id != self.lane_id {
            return Err(TrimOffsetCoalesceError::SnapshotMismatch {
                lane_id: snapshot.lane_id,
                expected_lane_id: self.lane_id,
            });
        }
        self.points = snapshot.points.clone();
        self.layers = snapshot.layers.clone();
        self.revision = snapshot.revision;
        Ok(())
    }

    pub fn insert_point(&mut self, point: AutomationPoint) -> Result<(), TrimOffsetCoalesceError> {
        if self.points.contains_key(&point.point_id) {
            return Err(TrimOffsetCoalesceError::DuplicatePointId {
                point_id: point.point_id,
            });
        }
        if !point.base_value.is_finite() {
            return Err(TrimOffsetCoalesceError::NonFiniteValue {
                field: String::from("关键点基础值"),
            });
        }
        self.points.insert(point.point_id, point);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn remove_point(
        &mut self,
        point_id: u64,
    ) -> Result<AutomationPoint, TrimOffsetCoalesceError> {
        let removed = self
            .points
            .remove(&point_id)
            .ok_or(TrimOffsetCoalesceError::PointNotFound { point_id })?;
        self.revision = self.revision.saturating_add(1);
        Ok(removed)
    }

    pub fn add_layer(&mut self, layer: TrimOffsetLayer) -> Result<(), TrimOffsetCoalesceError> {
        if self.layers.contains_key(&layer.layer_id) {
            return Err(TrimOffsetCoalesceError::DuplicateLayerId {
                layer_id: layer.layer_id,
            });
        }
        self.layers.insert(layer.layer_id, layer);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn remove_layer(
        &mut self,
        layer_id: u64,
    ) -> Result<TrimOffsetLayer, TrimOffsetCoalesceError> {
        let removed = self
            .layers
            .remove(&layer_id)
            .ok_or(TrimOffsetCoalesceError::LayerNotFound { layer_id })?;
        self.revision = self.revision.saturating_add(1);
        Ok(removed)
    }

    pub fn set_layer_enabled(
        &mut self,
        layer_id: u64,
        enabled: bool,
    ) -> Result<(), TrimOffsetCoalesceError> {
        let layer = self
            .layers
            .get_mut(&layer_id)
            .ok_or(TrimOffsetCoalesceError::LayerNotFound { layer_id })?;
        layer.enabled = enabled;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    fn ordered_layers(&self) -> Vec<&TrimOffsetLayer> {
        let mut ordered: Vec<&TrimOffsetLayer> = self.layers.values().collect();
        ordered.sort_by_key(|l| (l.priority, l.layer_id));
        ordered
    }

    pub fn evaluate_point(
        &self,
        point_id: u64,
    ) -> Result<EffectiveSample, TrimOffsetCoalesceError> {
        let point = self
            .points
            .get(&point_id)
            .ok_or(TrimOffsetCoalesceError::PointNotFound { point_id })?;
        let ordered = self.ordered_layers();
        self.evaluate_raw_point(point, &ordered)
    }

    fn evaluate_raw_point(
        &self,
        point: &AutomationPoint,
        ordered_layers: &[&TrimOffsetLayer],
    ) -> Result<EffectiveSample, TrimOffsetCoalesceError> {
        let mut current = point.base_value;
        let mut applied_layer_ids = Vec::new();
        for layer in ordered_layers {
            let (next, applied) = layer.apply_to(current, point.tick)?;
            if applied {
                current = next;
                applied_layer_ids.push(layer.layer_id);
            }
        }
        let (clamped_value, was_clamped_low, was_clamped_high, overflow_delta) =
            self.bounds.clamp_with_overflow(current);
        Ok(EffectiveSample {
            point_id: point.point_id,
            tick: point.tick,
            base_value: point.base_value,
            raw_combined_value: current,
            clamped_value,
            was_clamped_low,
            was_clamped_high,
            overflow_delta,
            applied_layer_ids,
        })
    }

    pub fn evaluate_all(&self) -> Result<Vec<EffectiveSample>, TrimOffsetCoalesceError> {
        let ordered = self.ordered_layers();
        let mut points_sorted: Vec<&AutomationPoint> = self.points.values().collect();
        points_sorted.sort_by_key(|p| (p.tick, p.point_id));
        let mut samples = Vec::with_capacity(points_sorted.len());
        for point in points_sorted {
            samples.push(self.evaluate_raw_point(point, &ordered)?);
        }
        Ok(samples)
    }

    pub fn preview_coalesce(
        &self,
        policy: &CoalescePolicy,
    ) -> Result<(CoalesceSummary, Vec<EffectiveSample>), TrimOffsetCoalesceError> {
        policy.validate()?;
        let samples = self.evaluate_all()?;
        let mut modified_points = 0usize;
        let mut clamped_low_count = 0usize;
        let mut clamped_high_count = 0usize;
        let mut max_abs_overflow = 0.0f64;
        let mut applied_layer_ids = BTreeSet::new();
        for sample in &samples {
            if (sample.clamped_value - sample.base_value).abs() > policy.value_epsilon {
                modified_points += 1;
            }
            if sample.was_clamped_low {
                clamped_low_count += 1;
            }
            if sample.was_clamped_high {
                clamped_high_count += 1;
            }
            let abs_ov = sample.overflow_delta.abs();
            if abs_ov > max_abs_overflow {
                max_abs_overflow = abs_ov;
            }
            for &id in &sample.applied_layer_ids {
                applied_layer_ids.insert(id);
            }
        }
        let remaining_layer_count = if policy.clear_applied_layers {
            if policy.preserve_disabled_layers {
                self.layers
                    .values()
                    .filter(|l| !l.enabled || !applied_layer_ids.contains(&l.layer_id))
                    .count()
            } else {
                self.layers
                    .values()
                    .filter(|l| !applied_layer_ids.contains(&l.layer_id))
                    .count()
            }
        } else {
            self.layers.len()
        };
        let deduplicated_points = if policy.merge_adjacent_same_value && samples.len() >= 3 {
            let mut count = 0usize;
            for i in 1..(samples.len() - 1) {
                let prev = samples[i - 1].clamped_value;
                let curr = samples[i].clamped_value;
                let next = samples[i + 1].clamped_value;
                if (curr - prev).abs() <= policy.value_epsilon
                    && (next - curr).abs() <= policy.value_epsilon
                {
                    count += 1;
                }
            }
            count
        } else {
            0usize
        };
        let checksum = compute_samples_checksum(self.lane_id, &samples);
        let summary = CoalesceSummary {
            lane_id: self.lane_id,
            processed_points: samples.len(),
            modified_points,
            clamped_low_count,
            clamped_high_count,
            max_abs_overflow,
            applied_layer_ids,
            remaining_layer_count,
            deduplicated_points,
            checksum,
        };
        Ok((summary, samples))
    }

    pub fn coalesce(
        &mut self,
        policy: &CoalescePolicy,
    ) -> Result<CoalesceResult, TrimOffsetCoalesceError> {
        if self.locked {
            return Err(TrimOffsetCoalesceError::ReadOnlyLane {
                lane_id: self.lane_id,
            });
        }
        let snapshot = self.snapshot();
        let (summary, samples) = self.preview_coalesce(policy)?;

        let mut remove_ids = BTreeSet::new();
        if policy.merge_adjacent_same_value && samples.len() >= 3 {
            for i in 1..(samples.len() - 1) {
                let prev = samples[i - 1].clamped_value;
                let curr = samples[i].clamped_value;
                let next = samples[i + 1].clamped_value;
                if (curr - prev).abs() <= policy.value_epsilon
                    && (next - curr).abs() <= policy.value_epsilon
                {
                    remove_ids.insert(samples[i].point_id);
                }
            }
        }

        for sample in &samples {
            if remove_ids.contains(&sample.point_id) {
                self.points.remove(&sample.point_id);
            } else if let Some(point) = self.points.get_mut(&sample.point_id) {
                point.base_value = sample.clamped_value;
            }
        }

        if policy.clear_applied_layers {
            let applied = &summary.applied_layer_ids;
            let preserve_disabled = policy.preserve_disabled_layers;
            self.layers.retain(|id, layer| {
                if !layer.enabled {
                    preserve_disabled
                } else {
                    !applied.contains(id)
                }
            });
        }

        self.revision = self.revision.saturating_add(1);
        Ok(CoalesceResult {
            summary,
            snapshot,
            samples,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoalesceBatchReport {
    pub lane_results: BTreeMap<u64, CoalesceSummary>,
    pub total_modified_points: usize,
    pub total_clamped_low: usize,
    pub total_clamped_high: usize,
    pub batch_checksum: u64,
}

#[derive(Debug, Clone)]
pub struct TrimOffsetCoalesceEngine {
    pub max_lanes: usize,
    pub max_points_per_lane: usize,
    pub max_layers_per_lane: usize,
    pub lanes: BTreeMap<u64, AutomationLane>,
    history: BTreeMap<u64, Vec<LaneSnapshot>>,
}

impl TrimOffsetCoalesceEngine {
    pub fn new(max_lanes: usize, max_points_per_lane: usize, max_layers_per_lane: usize) -> Self {
        Self {
            max_lanes,
            max_points_per_lane,
            max_layers_per_lane,
            lanes: BTreeMap::new(),
            history: BTreeMap::new(),
        }
    }

    pub fn register_lane(&mut self, lane: AutomationLane) -> Result<(), TrimOffsetCoalesceError> {
        if self.lanes.contains_key(&lane.lane_id) {
            return Err(TrimOffsetCoalesceError::DuplicateLaneId {
                lane_id: lane.lane_id,
            });
        }
        if self.lanes.len() >= self.max_lanes {
            return Err(TrimOffsetCoalesceError::LimitExceeded {
                label: String::from("自动化轨道"),
                actual: self.lanes.len() + 1,
                max: self.max_lanes,
            });
        }
        if lane.points.len() > self.max_points_per_lane {
            return Err(TrimOffsetCoalesceError::LimitExceeded {
                label: String::from("单轨关键点"),
                actual: lane.points.len(),
                max: self.max_points_per_lane,
            });
        }
        if lane.layers.len() > self.max_layers_per_lane {
            return Err(TrimOffsetCoalesceError::LimitExceeded {
                label: String::from("单轨偏移层"),
                actual: lane.layers.len(),
                max: self.max_layers_per_lane,
            });
        }
        self.lanes.insert(lane.lane_id, lane);
        Ok(())
    }

    pub fn lane(&self, lane_id: u64) -> Result<&AutomationLane, TrimOffsetCoalesceError> {
        self.lanes
            .get(&lane_id)
            .ok_or(TrimOffsetCoalesceError::LaneNotFound { lane_id })
    }

    pub fn lane_mut(
        &mut self,
        lane_id: u64,
    ) -> Result<&mut AutomationLane, TrimOffsetCoalesceError> {
        self.lanes
            .get_mut(&lane_id)
            .ok_or(TrimOffsetCoalesceError::LaneNotFound { lane_id })
    }

    pub fn add_point(
        &mut self,
        lane_id: u64,
        point: AutomationPoint,
    ) -> Result<(), TrimOffsetCoalesceError> {
        let max_pts = self.max_points_per_lane;
        let lane = self.lane_mut(lane_id)?;
        if lane.points.len() >= max_pts {
            return Err(TrimOffsetCoalesceError::LimitExceeded {
                label: String::from("单轨关键点"),
                actual: lane.points.len() + 1,
                max: max_pts,
            });
        }
        lane.insert_point(point)
    }

    pub fn add_layer(
        &mut self,
        lane_id: u64,
        layer: TrimOffsetLayer,
    ) -> Result<(), TrimOffsetCoalesceError> {
        let max_layers = self.max_layers_per_lane;
        let lane = self.lane_mut(lane_id)?;
        if lane.layers.len() >= max_layers {
            return Err(TrimOffsetCoalesceError::LimitExceeded {
                label: String::from("单轨偏移层"),
                actual: lane.layers.len() + 1,
                max: max_layers,
            });
        }
        lane.add_layer(layer)
    }

    pub fn evaluate_lane(
        &self,
        lane_id: u64,
    ) -> Result<Vec<EffectiveSample>, TrimOffsetCoalesceError> {
        self.lane(lane_id)?.evaluate_all()
    }

    pub fn coalesce_lane(
        &mut self,
        lane_id: u64,
        policy: &CoalescePolicy,
    ) -> Result<CoalesceResult, TrimOffsetCoalesceError> {
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(TrimOffsetCoalesceError::LaneNotFound { lane_id })?;
        let result = lane.coalesce(policy)?;
        self.history
            .entry(lane_id)
            .or_default()
            .push(result.snapshot.clone());
        Ok(result)
    }

    pub fn coalesce_batch(
        &mut self,
        lane_ids: &[u64],
        policy: &CoalescePolicy,
    ) -> Result<CoalesceBatchReport, TrimOffsetCoalesceError> {
        if lane_ids.is_empty() {
            return Err(TrimOffsetCoalesceError::EmptyCoalesceBatch);
        }
        policy.validate()?;
        let unique_ids: BTreeSet<u64> = lane_ids.iter().copied().collect();
        for &lane_id in &unique_ids {
            let lane = self.lane(lane_id)?;
            if lane.locked {
                return Err(TrimOffsetCoalesceError::ReadOnlyLane { lane_id });
            }
        }
        let mut lane_results = BTreeMap::new();
        let mut total_modified_points = 0usize;
        let mut total_clamped_low = 0usize;
        let mut total_clamped_high = 0usize;
        let mut batch_hash: u64 = 14_695_981_039_346_656_037;
        for lane_id in unique_ids {
            let result = self.coalesce_lane(lane_id, policy)?;
            total_modified_points += result.summary.modified_points;
            total_clamped_low += result.summary.clamped_low_count;
            total_clamped_high += result.summary.clamped_high_count;
            fnv1a_update(&mut batch_hash, &result.summary.checksum.to_le_bytes());
            lane_results.insert(lane_id, result.summary);
        }
        Ok(CoalesceBatchReport {
            lane_results,
            total_modified_points,
            total_clamped_low,
            total_clamped_high,
            batch_checksum: batch_hash,
        })
    }

    pub fn undo_last_coalesce(&mut self, lane_id: u64) -> Result<bool, TrimOffsetCoalesceError> {
        let Some(stack) = self.history.get_mut(&lane_id) else {
            return Ok(false);
        };
        let Some(snapshot) = stack.pop() else {
            return Ok(false);
        };
        let lane = self.lane_mut(lane_id)?;
        lane.restore_snapshot(&snapshot)?;
        Ok(true)
    }

    pub fn point_count_total(&self) -> usize {
        self.lanes.values().map(|l| l.points.len()).sum()
    }

    pub fn layer_count_total(&self) -> usize {
        self.lanes.values().map(|l| l.layers.len()).sum()
    }
}

#[cfg(test)]
mod tests;
