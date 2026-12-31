use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

pub const MAX_LANES_PER_SNAPSHOT: usize = 4096;
pub const MAX_POINTS_PER_LANE: usize = 16384;
pub const DEFAULT_CHANGE_THRESHOLD: f64 = 0.005;
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum SnapshotDiffError {
    EmptySnapshotId,
    EmptyLaneId,
    EmptyTrackId,
    EmptyParamGroup,
    EmptyParamKey,
    NonFiniteValue {
        lane_id: String,
        field: String,
    },
    InvalidValueRange {
        lane_id: String,
        min: f64,
        max: f64,
    },
    OutOfRangeValue {
        lane_id: String,
        value: f64,
        min: f64,
        max: f64,
    },
    NegativeThreshold {
        value: f64,
    },
    InvalidCurveTension {
        lane_id: String,
        tick: u64,
        tension_milli: i32,
    },
    SnapshotLimitExceeded {
        count: usize,
        max: usize,
    },
    PointLimitExceeded {
        lane_id: String,
        count: usize,
        max: usize,
    },
    BaseFingerprintMismatch {
        expected: u64,
        actual: u64,
    },
    ConflictDetected {
        lane_id: String,
        reason: String,
    },
    TargetLaneMissing {
        lane_id: String,
    },
    EmptyRollbackScope,
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
}

impl fmt::Display for SnapshotDiffError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySnapshotId => write!(f, "快照标识不能为空"),
            Self::EmptyLaneId => write!(f, "参数车道标识不能为空"),
            Self::EmptyTrackId => write!(f, "轨道标识不能为空"),
            Self::EmptyParamGroup => write!(f, "参数组名称不能为空"),
            Self::EmptyParamKey => write!(f, "参数键名不能为空"),
            Self::NonFiniteValue { lane_id, field } => {
                write!(f, "车道 {lane_id} 的字段 {field} 包含非有限浮点值")
            }
            Self::InvalidValueRange { lane_id, min, max } => {
                write!(
                    f,
                    "车道 {lane_id} 的值域无效：最小值 {min} 大于最大值 {max}"
                )
            }
            Self::OutOfRangeValue {
                lane_id,
                value,
                min,
                max,
            } => {
                write!(
                    f,
                    "车道 {lane_id} 的参数值 {value} 超出有效范围 [{min}, {max}]"
                )
            }
            Self::NegativeThreshold { value } => {
                write!(f, "变化阈值无效：{value}，必须为非负有限数")
            }
            Self::InvalidCurveTension {
                lane_id,
                tick,
                tension_milli,
            } => {
                write!(
                    f,
                    "车道 {lane_id} 在位置 {tick} 的曲线张力 {tension_milli} 超出 [-1000, 1000]"
                )
            }
            Self::SnapshotLimitExceeded { count, max } => {
                write!(f, "快照车道数量 {count} 超出上限 {max}")
            }
            Self::PointLimitExceeded {
                lane_id,
                count,
                max,
            } => {
                write!(f, "车道 {lane_id} 的关键帧数量 {count} 超出上限 {max}")
            }
            Self::BaseFingerprintMismatch { expected, actual } => {
                write!(
                    f,
                    "当前快照指纹不匹配：预期 {expected:016x}，实际 {actual:016x}"
                )
            }
            Self::ConflictDetected { lane_id, reason } => {
                write!(f, "车道 {lane_id} 回滚发生冲突：{reason}")
            }
            Self::TargetLaneMissing { lane_id } => {
                write!(f, "目标快照中不存在车道 {lane_id}")
            }
            Self::EmptyRollbackScope => write!(f, "回滚范围过滤集合不能为空"),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "快照采样率 {sample_rate_hz} 无效，必须大于 0")
            }
        }
    }
}

impl Error for SnapshotDiffError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fnv1a64 {
    state: u64,
}

impl Fnv1a64 {
    pub const fn new() -> Self {
        Self {
            state: FNV1A_64_OFFSET_BASIS,
        }
    }

    pub fn write_bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.state ^= u64::from(byte);
            self.state = self.state.wrapping_mul(FNV1A_64_PRIME);
        }
    }

    pub fn write_bool(&mut self, value: bool) {
        self.write_bytes(&[u8::from(value)]);
    }

    pub fn write_u32(&mut self, value: u32) {
        self.write_bytes(&value.to_le_bytes());
    }

    pub fn write_i32(&mut self, value: i32) {
        self.write_bytes(&value.to_le_bytes());
    }

    pub fn write_u64(&mut self, value: u64) {
        self.write_bytes(&value.to_le_bytes());
    }

    pub fn write_usize(&mut self, value: usize) {
        self.write_u64(value as u64);
    }

    pub fn write_str(&mut self, value: &str) {
        self.write_usize(value.len());
        self.write_bytes(value.as_bytes());
    }

    pub fn write_f64_canonical(&mut self, value: f64) {
        let normalized = if value == 0.0 { 0.0_f64 } else { value };
        self.write_bytes(&normalized.to_le_bytes());
    }

    pub const fn finish(&self) -> u64 {
        self.state
    }
}

impl Default for Fnv1a64 {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CurveShape {
    Step,
    Linear,
    Exponential { tension_milli: i32 },
    SCurve,
}

impl CurveShape {
    fn hash_into(&self, hasher: &mut Fnv1a64) {
        match self {
            Self::Step => hasher.write_u32(0),
            Self::Linear => hasher.write_u32(1),
            Self::Exponential { tension_milli } => {
                hasher.write_u32(2);
                hasher.write_i32(*tension_milli);
            }
            Self::SCurve => hasher.write_u32(3),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPointEntry {
    pub tick: u64,
    pub value: f64,
    pub curve: CurveShape,
}

impl AutomationPointEntry {
    pub const fn new(tick: u64, value: f64, curve: CurveShape) -> Self {
        Self { tick, value, curve }
    }

    fn hash_into(&self, hasher: &mut Fnv1a64) {
        hasher.write_u64(self.tick);
        hasher.write_f64_canonical(self.value);
        self.curve.hash_into(hasher);
    }

    fn semantically_eq(&self, other: &Self) -> bool {
        self.tick == other.tick
            && canonical_f64_bits(self.value) == canonical_f64_bits(other.value)
            && self.curve == other.curve
    }
}

fn canonical_f64_bits(value: f64) -> u64 {
    if value == 0.0 {
        0.0_f64.to_bits()
    } else {
        value.to_bits()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationLaneSnapshot {
    pub lane_id: String,
    pub track_id: String,
    pub param_group: String,
    pub param_key: String,
    pub enabled: bool,
    pub locked: bool,
    pub min_value: f64,
    pub max_value: f64,
    pub points: BTreeMap<u64, AutomationPointEntry>,
}

impl AutomationLaneSnapshot {
    pub fn new(
        lane_id: impl Into<String>,
        track_id: impl Into<String>,
        param_group: impl Into<String>,
        param_key: impl Into<String>,
        min_value: f64,
        max_value: f64,
    ) -> Result<Self, SnapshotDiffError> {
        let lane = Self {
            lane_id: lane_id.into(),
            track_id: track_id.into(),
            param_group: param_group.into(),
            param_key: param_key.into(),
            enabled: true,
            locked: false,
            min_value,
            max_value,
            points: BTreeMap::new(),
        };
        lane.validate()?;
        Ok(lane)
    }

    pub fn insert_point(&mut self, point: AutomationPointEntry) -> Result<(), SnapshotDiffError> {
        if !point.value.is_finite() {
            return Err(SnapshotDiffError::NonFiniteValue {
                lane_id: self.lane_id.clone(),
                field: "point.value".to_owned(),
            });
        }
        if point.value < self.min_value || point.value > self.max_value {
            return Err(SnapshotDiffError::OutOfRangeValue {
                lane_id: self.lane_id.clone(),
                value: point.value,
                min: self.min_value,
                max: self.max_value,
            });
        }
        if let CurveShape::Exponential { tension_milli } = point.curve
            && !(-1000..=1000).contains(&tension_milli)
        {
            return Err(SnapshotDiffError::InvalidCurveTension {
                lane_id: self.lane_id.clone(),
                tick: point.tick,
                tension_milli,
            });
        }
        let next_len = if self.points.contains_key(&point.tick) {
            self.points.len()
        } else {
            self.points.len() + 1
        };
        if next_len > MAX_POINTS_PER_LANE {
            return Err(SnapshotDiffError::PointLimitExceeded {
                lane_id: self.lane_id.clone(),
                count: next_len,
                max: MAX_POINTS_PER_LANE,
            });
        }
        self.points.insert(point.tick, point);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), SnapshotDiffError> {
        if self.lane_id.trim().is_empty() {
            return Err(SnapshotDiffError::EmptyLaneId);
        }
        if self.track_id.trim().is_empty() {
            return Err(SnapshotDiffError::EmptyTrackId);
        }
        if self.param_group.trim().is_empty() {
            return Err(SnapshotDiffError::EmptyParamGroup);
        }
        if self.param_key.trim().is_empty() {
            return Err(SnapshotDiffError::EmptyParamKey);
        }
        if !self.min_value.is_finite() {
            return Err(SnapshotDiffError::NonFiniteValue {
                lane_id: self.lane_id.clone(),
                field: "min_value".to_owned(),
            });
        }
        if !self.max_value.is_finite() {
            return Err(SnapshotDiffError::NonFiniteValue {
                lane_id: self.lane_id.clone(),
                field: "max_value".to_owned(),
            });
        }
        if self.min_value > self.max_value {
            return Err(SnapshotDiffError::InvalidValueRange {
                lane_id: self.lane_id.clone(),
                min: self.min_value,
                max: self.max_value,
            });
        }
        if self.points.len() > MAX_POINTS_PER_LANE {
            return Err(SnapshotDiffError::PointLimitExceeded {
                lane_id: self.lane_id.clone(),
                count: self.points.len(),
                max: MAX_POINTS_PER_LANE,
            });
        }
        for (&tick, point) in &self.points {
            if !point.value.is_finite() {
                return Err(SnapshotDiffError::NonFiniteValue {
                    lane_id: self.lane_id.clone(),
                    field: "point.value".to_owned(),
                });
            }
            if point.value < self.min_value || point.value > self.max_value {
                return Err(SnapshotDiffError::OutOfRangeValue {
                    lane_id: self.lane_id.clone(),
                    value: point.value,
                    min: self.min_value,
                    max: self.max_value,
                });
            }
            if let CurveShape::Exponential { tension_milli } = point.curve
                && !(-1000..=1000).contains(&tension_milli)
            {
                return Err(SnapshotDiffError::InvalidCurveTension {
                    lane_id: self.lane_id.clone(),
                    tick,
                    tension_milli,
                });
            }
        }
        Ok(())
    }

    pub fn fingerprint(&self) -> u64 {
        let mut hasher = Fnv1a64::new();
        self.hash_into(&mut hasher);
        hasher.finish()
    }

    fn hash_into(&self, hasher: &mut Fnv1a64) {
        hasher.write_str(&self.lane_id);
        hasher.write_str(&self.track_id);
        hasher.write_str(&self.param_group);
        hasher.write_str(&self.param_key);
        hasher.write_bool(self.enabled);
        hasher.write_bool(self.locked);
        hasher.write_f64_canonical(self.min_value);
        hasher.write_f64_canonical(self.max_value);
        hasher.write_usize(self.points.len());
        for (&tick, point) in &self.points {
            hasher.write_u64(tick);
            point.hash_into(hasher);
        }
    }

    fn metadata_eq(&self, other: &Self) -> bool {
        self.track_id == other.track_id
            && self.param_group == other.param_group
            && self.param_key == other.param_key
            && canonical_f64_bits(self.min_value) == canonical_f64_bits(other.min_value)
            && canonical_f64_bits(self.max_value) == canonical_f64_bits(other.max_value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationSnapshot {
    pub snapshot_id: String,
    pub revision: u64,
    pub sample_rate_hz: u32,
    pub lanes: BTreeMap<String, AutomationLaneSnapshot>,
}

impl AutomationSnapshot {
    pub fn new(
        snapshot_id: impl Into<String>,
        revision: u64,
        sample_rate_hz: u32,
    ) -> Result<Self, SnapshotDiffError> {
        let snapshot = Self {
            snapshot_id: snapshot_id.into(),
            revision,
            sample_rate_hz,
            lanes: BTreeMap::new(),
        };
        snapshot.validate()?;
        Ok(snapshot)
    }

    pub fn insert_lane(&mut self, lane: AutomationLaneSnapshot) -> Result<(), SnapshotDiffError> {
        lane.validate()?;
        let next_len = if self.lanes.contains_key(&lane.lane_id) {
            self.lanes.len()
        } else {
            self.lanes.len() + 1
        };
        if next_len > MAX_LANES_PER_SNAPSHOT {
            return Err(SnapshotDiffError::SnapshotLimitExceeded {
                count: next_len,
                max: MAX_LANES_PER_SNAPSHOT,
            });
        }
        self.lanes.insert(lane.lane_id.clone(), lane);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), SnapshotDiffError> {
        if self.snapshot_id.trim().is_empty() {
            return Err(SnapshotDiffError::EmptySnapshotId);
        }
        if self.sample_rate_hz == 0 {
            return Err(SnapshotDiffError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.lanes.len() > MAX_LANES_PER_SNAPSHOT {
            return Err(SnapshotDiffError::SnapshotLimitExceeded {
                count: self.lanes.len(),
                max: MAX_LANES_PER_SNAPSHOT,
            });
        }
        for lane in self.lanes.values() {
            lane.validate()?;
        }
        Ok(())
    }

    pub fn fingerprint(&self) -> u64 {
        let mut hasher = Fnv1a64::new();
        hasher.write_u32(self.sample_rate_hz);
        hasher.write_usize(self.lanes.len());
        for (lane_id, lane) in &self.lanes {
            hasher.write_str(lane_id);
            lane.hash_into(&mut hasher);
        }
        hasher.finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiffConfig {
    pub value_threshold: f64,
    pub include_unchanged: bool,
    pub ignore_disabled_lanes: bool,
}

impl DiffConfig {
    pub fn new(value_threshold: f64) -> Result<Self, SnapshotDiffError> {
        if !value_threshold.is_finite() || value_threshold < 0.0 {
            return Err(SnapshotDiffError::NegativeThreshold {
                value: value_threshold,
            });
        }
        Ok(Self {
            value_threshold,
            include_unchanged: false,
            ignore_disabled_lanes: false,
        })
    }
}

impl Default for DiffConfig {
    fn default() -> Self {
        Self {
            value_threshold: DEFAULT_CHANGE_THRESHOLD,
            include_unchanged: false,
            ignore_disabled_lanes: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PointChangeKind {
    Added,
    Removed,
    Modified,
    OverThreshold,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointDiffEntry {
    pub tick: u64,
    pub kind: PointChangeKind,
    pub before: Option<AutomationPointEntry>,
    pub after: Option<AutomationPointEntry>,
    pub delta: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LaneChangeKind {
    Added,
    Removed,
    Modified,
    OverThreshold,
    Unchanged,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaneDiffEntry {
    pub lane_id: String,
    pub track_id: String,
    pub param_group: String,
    pub param_key: String,
    pub kind: LaneChangeKind,
    pub metadata_changed: bool,
    pub enabled_changed: bool,
    pub locked_changed: bool,
    pub max_abs_delta: f64,
    pub over_threshold_count: usize,
    pub point_diffs: BTreeMap<u64, PointDiffEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SnapshotDiffSummary {
    pub added_lanes: usize,
    pub removed_lanes: usize,
    pub modified_lanes: usize,
    pub over_threshold_lanes: usize,
    pub unchanged_lanes: usize,
    pub total_point_added: usize,
    pub total_point_removed: usize,
    pub total_point_modified: usize,
    pub total_point_over_threshold: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotDiffReport {
    pub base_snapshot_id: String,
    pub target_snapshot_id: String,
    pub base_fingerprint: u64,
    pub target_fingerprint: u64,
    pub value_threshold: f64,
    pub summary: SnapshotDiffSummary,
    pub lanes: BTreeMap<String, LaneDiffEntry>,
    pub diff_fingerprint: u64,
}

fn diff_lane_pair(
    base: &AutomationLaneSnapshot,
    target: &AutomationLaneSnapshot,
    threshold: f64,
) -> LaneDiffEntry {
    let mut all_ticks = BTreeSet::new();
    for &tick in base.points.keys() {
        all_ticks.insert(tick);
    }
    for &tick in target.points.keys() {
        all_ticks.insert(tick);
    }

    let mut point_diffs = BTreeMap::new();
    let mut max_abs_delta = 0.0_f64;
    let mut over_threshold_count = 0usize;

    for tick in all_ticks {
        match (base.points.get(&tick), target.points.get(&tick)) {
            (None, Some(after)) => {
                point_diffs.insert(
                    tick,
                    PointDiffEntry {
                        tick,
                        kind: PointChangeKind::Added,
                        before: None,
                        after: Some(*after),
                        delta: None,
                    },
                );
            }
            (Some(before), None) => {
                point_diffs.insert(
                    tick,
                    PointDiffEntry {
                        tick,
                        kind: PointChangeKind::Removed,
                        before: Some(*before),
                        after: None,
                        delta: None,
                    },
                );
            }
            (Some(before), Some(after)) => {
                if !before.semantically_eq(after) {
                    let delta = after.value - before.value;
                    let abs_delta = delta.abs();
                    if abs_delta > max_abs_delta {
                        max_abs_delta = abs_delta;
                    }
                    let kind = if abs_delta > threshold {
                        over_threshold_count += 1;
                        PointChangeKind::OverThreshold
                    } else {
                        PointChangeKind::Modified
                    };
                    point_diffs.insert(
                        tick,
                        PointDiffEntry {
                            tick,
                            kind,
                            before: Some(*before),
                            after: Some(*after),
                            delta: Some(delta),
                        },
                    );
                }
            }
            (None, None) => {}
        }
    }

    let metadata_changed = !base.metadata_eq(target);
    let enabled_changed = base.enabled != target.enabled;
    let locked_changed = base.locked != target.locked;

    let kind = if over_threshold_count > 0 {
        LaneChangeKind::OverThreshold
    } else if !point_diffs.is_empty() || metadata_changed || enabled_changed || locked_changed {
        LaneChangeKind::Modified
    } else {
        LaneChangeKind::Unchanged
    };

    LaneDiffEntry {
        lane_id: target.lane_id.clone(),
        track_id: target.track_id.clone(),
        param_group: target.param_group.clone(),
        param_key: target.param_key.clone(),
        kind,
        metadata_changed,
        enabled_changed,
        locked_changed,
        max_abs_delta,
        over_threshold_count,
        point_diffs,
    }
}

fn lane_added_entry(lane: &AutomationLaneSnapshot) -> LaneDiffEntry {
    let mut point_diffs = BTreeMap::new();
    for (&tick, point) in &lane.points {
        point_diffs.insert(
            tick,
            PointDiffEntry {
                tick,
                kind: PointChangeKind::Added,
                before: None,
                after: Some(*point),
                delta: None,
            },
        );
    }
    LaneDiffEntry {
        lane_id: lane.lane_id.clone(),
        track_id: lane.track_id.clone(),
        param_group: lane.param_group.clone(),
        param_key: lane.param_key.clone(),
        kind: LaneChangeKind::Added,
        metadata_changed: true,
        enabled_changed: false,
        locked_changed: false,
        max_abs_delta: 0.0,
        over_threshold_count: 0,
        point_diffs,
    }
}

fn lane_removed_entry(lane: &AutomationLaneSnapshot) -> LaneDiffEntry {
    let mut point_diffs = BTreeMap::new();
    for (&tick, point) in &lane.points {
        point_diffs.insert(
            tick,
            PointDiffEntry {
                tick,
                kind: PointChangeKind::Removed,
                before: Some(*point),
                after: None,
                delta: None,
            },
        );
    }
    LaneDiffEntry {
        lane_id: lane.lane_id.clone(),
        track_id: lane.track_id.clone(),
        param_group: lane.param_group.clone(),
        param_key: lane.param_key.clone(),
        kind: LaneChangeKind::Removed,
        metadata_changed: true,
        enabled_changed: false,
        locked_changed: false,
        max_abs_delta: 0.0,
        over_threshold_count: 0,
        point_diffs,
    }
}

fn hash_diff_report(report: &SnapshotDiffReport) -> u64 {
    let mut hasher = Fnv1a64::new();
    hasher.write_u64(report.base_fingerprint);
    hasher.write_u64(report.target_fingerprint);
    hasher.write_f64_canonical(report.value_threshold);
    hasher.write_usize(report.lanes.len());
    for (lane_id, entry) in &report.lanes {
        hasher.write_str(lane_id);
        hasher.write_u32(match entry.kind {
            LaneChangeKind::Added => 0,
            LaneChangeKind::Removed => 1,
            LaneChangeKind::Modified => 2,
            LaneChangeKind::OverThreshold => 3,
            LaneChangeKind::Unchanged => 4,
        });
        hasher.write_bool(entry.metadata_changed);
        hasher.write_bool(entry.enabled_changed);
        hasher.write_bool(entry.locked_changed);
        hasher.write_f64_canonical(entry.max_abs_delta);
        hasher.write_usize(entry.over_threshold_count);
        hasher.write_usize(entry.point_diffs.len());
        for (&tick, pd) in &entry.point_diffs {
            hasher.write_u64(tick);
            hasher.write_u32(match pd.kind {
                PointChangeKind::Added => 0,
                PointChangeKind::Removed => 1,
                PointChangeKind::Modified => 2,
                PointChangeKind::OverThreshold => 3,
            });
            match pd.before {
                Some(p) => {
                    hasher.write_bool(true);
                    p.hash_into(&mut hasher);
                }
                None => hasher.write_bool(false),
            }
            match pd.after {
                Some(p) => {
                    hasher.write_bool(true);
                    p.hash_into(&mut hasher);
                }
                None => hasher.write_bool(false),
            }
        }
    }
    hasher.finish()
}

pub fn compute_snapshot_diff(
    base: &AutomationSnapshot,
    target: &AutomationSnapshot,
    config: &DiffConfig,
) -> Result<SnapshotDiffReport, SnapshotDiffError> {
    base.validate()?;
    target.validate()?;
    if !config.value_threshold.is_finite() || config.value_threshold < 0.0 {
        return Err(SnapshotDiffError::NegativeThreshold {
            value: config.value_threshold,
        });
    }

    let mut all_lane_ids = BTreeSet::new();
    for lane_id in base.lanes.keys() {
        all_lane_ids.insert(lane_id.clone());
    }
    for lane_id in target.lanes.keys() {
        all_lane_ids.insert(lane_id.clone());
    }

    let mut summary = SnapshotDiffSummary::default();
    let mut lanes = BTreeMap::new();

    for lane_id in all_lane_ids {
        let base_lane = base.lanes.get(&lane_id);
        let target_lane = target.lanes.get(&lane_id);

        if config.ignore_disabled_lanes {
            let base_disabled = base_lane.is_none_or(|l| !l.enabled);
            let target_disabled = target_lane.is_none_or(|l| !l.enabled);
            if base_disabled && target_disabled {
                continue;
            }
        }

        let entry = match (base_lane, target_lane) {
            (None, Some(after)) => lane_added_entry(after),
            (Some(before), None) => lane_removed_entry(before),
            (Some(before), Some(after)) => diff_lane_pair(before, after, config.value_threshold),
            (None, None) => continue,
        };

        match entry.kind {
            LaneChangeKind::Added => summary.added_lanes += 1,
            LaneChangeKind::Removed => summary.removed_lanes += 1,
            LaneChangeKind::Modified => summary.modified_lanes += 1,
            LaneChangeKind::OverThreshold => summary.over_threshold_lanes += 1,
            LaneChangeKind::Unchanged => summary.unchanged_lanes += 1,
        }

        for pd in entry.point_diffs.values() {
            match pd.kind {
                PointChangeKind::Added => summary.total_point_added += 1,
                PointChangeKind::Removed => summary.total_point_removed += 1,
                PointChangeKind::Modified => summary.total_point_modified += 1,
                PointChangeKind::OverThreshold => summary.total_point_over_threshold += 1,
            }
        }

        if entry.kind != LaneChangeKind::Unchanged || config.include_unchanged {
            lanes.insert(lane_id, entry);
        }
    }

    let mut report = SnapshotDiffReport {
        base_snapshot_id: base.snapshot_id.clone(),
        target_snapshot_id: target.snapshot_id.clone(),
        base_fingerprint: base.fingerprint(),
        target_fingerprint: target.fingerprint(),
        value_threshold: config.value_threshold,
        summary,
        lanes,
        diff_fingerprint: 0,
    };
    report.diff_fingerprint = hash_diff_report(&report);
    Ok(report)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RollbackScope {
    Global,
    Tracks {
        track_ids: BTreeSet<String>,
    },
    ParamGroups {
        param_groups: BTreeSet<String>,
    },
    TracksAndParamGroups {
        track_ids: BTreeSet<String>,
        param_groups: BTreeSet<String>,
    },
    Lanes {
        lane_ids: BTreeSet<String>,
    },
}

impl RollbackScope {
    fn validate(&self) -> Result<(), SnapshotDiffError> {
        match self {
            Self::Global => Ok(()),
            Self::Tracks { track_ids } if track_ids.is_empty() => {
                Err(SnapshotDiffError::EmptyRollbackScope)
            }
            Self::ParamGroups { param_groups } if param_groups.is_empty() => {
                Err(SnapshotDiffError::EmptyRollbackScope)
            }
            Self::TracksAndParamGroups {
                track_ids,
                param_groups,
            } if track_ids.is_empty() || param_groups.is_empty() => {
                Err(SnapshotDiffError::EmptyRollbackScope)
            }
            Self::Lanes { lane_ids } if lane_ids.is_empty() => {
                Err(SnapshotDiffError::EmptyRollbackScope)
            }
            _ => Ok(()),
        }
    }

    fn matches(&self, lane: &AutomationLaneSnapshot) -> bool {
        match self {
            Self::Global => true,
            Self::Tracks { track_ids } => track_ids.contains(&lane.track_id),
            Self::ParamGroups { param_groups } => param_groups.contains(&lane.param_group),
            Self::TracksAndParamGroups {
                track_ids,
                param_groups,
            } => track_ids.contains(&lane.track_id) && param_groups.contains(&lane.param_group),
            Self::Lanes { lane_ids } => lane_ids.contains(&lane.lane_id),
        }
    }

    fn hash_into(&self, hasher: &mut Fnv1a64) {
        match self {
            Self::Global => hasher.write_u32(0),
            Self::Tracks { track_ids } => {
                hasher.write_u32(1);
                hasher.write_usize(track_ids.len());
                for id in track_ids {
                    hasher.write_str(id);
                }
            }
            Self::ParamGroups { param_groups } => {
                hasher.write_u32(2);
                hasher.write_usize(param_groups.len());
                for group in param_groups {
                    hasher.write_str(group);
                }
            }
            Self::TracksAndParamGroups {
                track_ids,
                param_groups,
            } => {
                hasher.write_u32(3);
                hasher.write_usize(track_ids.len());
                for id in track_ids {
                    hasher.write_str(id);
                }
                hasher.write_usize(param_groups.len());
                for group in param_groups {
                    hasher.write_str(group);
                }
            }
            Self::Lanes { lane_ids } => {
                hasher.write_u32(4);
                hasher.write_usize(lane_ids.len());
                for id in lane_ids {
                    hasher.write_str(id);
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictPolicy {
    StrictAbort,
    SkipConflicted,
    ForceOverride,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RollbackActionKind {
    RestoreLane,
    RemoveAddedLane,
    NoChange,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackAction {
    pub lane_id: String,
    pub track_id: String,
    pub param_group: String,
    pub action: RollbackActionKind,
    pub target_fingerprint: Option<u64>,
    pub current_fingerprint: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackConflict {
    pub lane_id: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackPlan {
    pub restore_to_snapshot_id: String,
    pub expected_current_fingerprint: u64,
    pub target_snapshot_fingerprint: u64,
    pub predicted_result_fingerprint: u64,
    pub scope: RollbackScope,
    pub policy: ConflictPolicy,
    pub actions: BTreeMap<String, RollbackAction>,
    pub skipped_conflicts: BTreeMap<String, RollbackConflict>,
    pub plan_fingerprint: u64,
}

fn detect_lane_conflict(
    lane_id: &str,
    target_lane: Option<&AutomationLaneSnapshot>,
    current_lane: Option<&AutomationLaneSnapshot>,
    baseline_lane: Option<&AutomationLaneSnapshot>,
) -> Option<String> {
    if let Some(current) = current_lane
        && current.locked
    {
        return Some(format!("车道 {lane_id} 处于锁定状态"));
    }
    if let Some(baseline) = baseline_lane {
        let base_fp = baseline.fingerprint();
        let curr_fp = current_lane.map(AutomationLaneSnapshot::fingerprint);
        if curr_fp != Some(base_fp) {
            return Some(format!("车道 {lane_id} 存在并发修改"));
        }
    } else if target_lane.is_none() && current_lane.is_some() {
        return None;
    }
    None
}

fn hash_rollback_plan(plan: &RollbackPlan) -> u64 {
    let mut hasher = Fnv1a64::new();
    hasher.write_str(&plan.restore_to_snapshot_id);
    hasher.write_u64(plan.expected_current_fingerprint);
    hasher.write_u64(plan.target_snapshot_fingerprint);
    hasher.write_u64(plan.predicted_result_fingerprint);
    plan.scope.hash_into(&mut hasher);
    hasher.write_u32(match plan.policy {
        ConflictPolicy::StrictAbort => 0,
        ConflictPolicy::SkipConflicted => 1,
        ConflictPolicy::ForceOverride => 2,
    });
    hasher.write_usize(plan.actions.len());
    for (lane_id, action) in &plan.actions {
        hasher.write_str(lane_id);
        hasher.write_u32(match action.action {
            RollbackActionKind::RestoreLane => 0,
            RollbackActionKind::RemoveAddedLane => 1,
            RollbackActionKind::NoChange => 2,
        });
        match action.target_fingerprint {
            Some(fp) => {
                hasher.write_bool(true);
                hasher.write_u64(fp);
            }
            None => hasher.write_bool(false),
        }
        match action.current_fingerprint {
            Some(fp) => {
                hasher.write_bool(true);
                hasher.write_u64(fp);
            }
            None => hasher.write_bool(false),
        }
    }
    hasher.write_usize(plan.skipped_conflicts.len());
    for (lane_id, conflict) in &plan.skipped_conflicts {
        hasher.write_str(lane_id);
        hasher.write_str(&conflict.reason);
    }
    hasher.finish()
}

pub fn plan_rollback(
    target_snapshot: &AutomationSnapshot,
    current_snapshot: &AutomationSnapshot,
    baseline_snapshot: Option<&AutomationSnapshot>,
    scope: &RollbackScope,
    policy: ConflictPolicy,
    expected_current_fingerprint: Option<u64>,
) -> Result<RollbackPlan, SnapshotDiffError> {
    target_snapshot.validate()?;
    current_snapshot.validate()?;
    if let Some(baseline) = baseline_snapshot {
        baseline.validate()?;
    }
    scope.validate()?;

    let current_fp = current_snapshot.fingerprint();
    if let Some(expected) = expected_current_fingerprint
        && expected != current_fp
    {
        return Err(SnapshotDiffError::BaseFingerprintMismatch {
            expected,
            actual: current_fp,
        });
    }

    let mut all_lane_ids = BTreeSet::new();
    for lane_id in target_snapshot.lanes.keys() {
        all_lane_ids.insert(lane_id.clone());
    }
    for lane_id in current_snapshot.lanes.keys() {
        all_lane_ids.insert(lane_id.clone());
    }

    let mut actions = BTreeMap::new();
    let mut skipped_conflicts = BTreeMap::new();
    let mut predicted = current_snapshot.clone();

    for lane_id in all_lane_ids {
        let target_lane = target_snapshot.lanes.get(&lane_id);
        let current_lane = current_snapshot.lanes.get(&lane_id);
        let baseline_lane = baseline_snapshot.and_then(|s| s.lanes.get(&lane_id));

        let in_scope = target_lane.is_some_and(|l| scope.matches(l))
            || current_lane.is_some_and(|l| scope.matches(l));
        if !in_scope {
            continue;
        }

        let target_fp = target_lane.map(AutomationLaneSnapshot::fingerprint);
        let curr_fp = current_lane.map(AutomationLaneSnapshot::fingerprint);

        if target_fp == curr_fp {
            if let Some(lane) = current_lane.or(target_lane) {
                actions.insert(
                    lane_id.clone(),
                    RollbackAction {
                        lane_id,
                        track_id: lane.track_id.clone(),
                        param_group: lane.param_group.clone(),
                        action: RollbackActionKind::NoChange,
                        target_fingerprint: target_fp,
                        current_fingerprint: curr_fp,
                    },
                );
            }
            continue;
        }

        let conflict_reason =
            detect_lane_conflict(&lane_id, target_lane, current_lane, baseline_lane);
        if let Some(reason) = conflict_reason {
            match policy {
                ConflictPolicy::StrictAbort => {
                    return Err(SnapshotDiffError::ConflictDetected { lane_id, reason });
                }
                ConflictPolicy::SkipConflicted => {
                    skipped_conflicts.insert(lane_id.clone(), RollbackConflict { lane_id, reason });
                    continue;
                }
                ConflictPolicy::ForceOverride => {}
            }
        }

        match (target_lane, current_lane) {
            (Some(target), _) => {
                predicted.lanes.insert(lane_id.clone(), target.clone());
                actions.insert(
                    lane_id.clone(),
                    RollbackAction {
                        lane_id,
                        track_id: target.track_id.clone(),
                        param_group: target.param_group.clone(),
                        action: RollbackActionKind::RestoreLane,
                        target_fingerprint: target_fp,
                        current_fingerprint: curr_fp,
                    },
                );
            }
            (None, Some(current)) => {
                predicted.lanes.remove(&lane_id);
                actions.insert(
                    lane_id.clone(),
                    RollbackAction {
                        lane_id,
                        track_id: current.track_id.clone(),
                        param_group: current.param_group.clone(),
                        action: RollbackActionKind::RemoveAddedLane,
                        target_fingerprint: None,
                        current_fingerprint: curr_fp,
                    },
                );
            }
            (None, None) => {}
        }
    }

    let predicted_fp = predicted.fingerprint();
    let mut plan = RollbackPlan {
        restore_to_snapshot_id: target_snapshot.snapshot_id.clone(),
        expected_current_fingerprint: current_fp,
        target_snapshot_fingerprint: target_snapshot.fingerprint(),
        predicted_result_fingerprint: predicted_fp,
        scope: scope.clone(),
        policy,
        actions,
        skipped_conflicts,
        plan_fingerprint: 0,
    };
    plan.plan_fingerprint = hash_rollback_plan(&plan);
    Ok(plan)
}

pub fn apply_rollback_plan(
    target_snapshot: &AutomationSnapshot,
    current_snapshot: &AutomationSnapshot,
    plan: &RollbackPlan,
) -> Result<AutomationSnapshot, SnapshotDiffError> {
    target_snapshot.validate()?;
    current_snapshot.validate()?;

    let actual_fp = current_snapshot.fingerprint();
    if actual_fp != plan.expected_current_fingerprint {
        return Err(SnapshotDiffError::BaseFingerprintMismatch {
            expected: plan.expected_current_fingerprint,
            actual: actual_fp,
        });
    }

    let mut result = current_snapshot.clone();
    for (lane_id, action) in &plan.actions {
        match action.action {
            RollbackActionKind::RestoreLane => {
                let lane = target_snapshot.lanes.get(lane_id).ok_or_else(|| {
                    SnapshotDiffError::TargetLaneMissing {
                        lane_id: lane_id.clone(),
                    }
                })?;
                result.lanes.insert(lane_id.clone(), lane.clone());
            }
            RollbackActionKind::RemoveAddedLane => {
                result.lanes.remove(lane_id);
            }
            RollbackActionKind::NoChange => {}
        }
    }

    result.revision = current_snapshot.revision.saturating_add(1);
    Ok(result)
}

#[cfg(test)]
mod tests;
