use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

const DEFAULT_FLOOR_DB: f64 = -96.0;
const DEFAULT_UNITY_NORM: f64 = 0.75;
const DEFAULT_MAX_DB: f64 = 12.0;
const DEFAULT_TAPER_EXPONENT: f64 = 2.0;
const DEFAULT_MAX_NESTING_DEPTH: usize = 8;
const TIME_QUANT_SCALE: f64 = 1_000_000.0;
const TIME_EPSILON: f64 = 1e-6;

#[derive(Debug, Clone, PartialEq)]
pub enum VcaSpecError {
    EmptyNodeId,
    EmptyDisplayName,
    DuplicateNodeId(String),
    NodeNotFound(String),
    NotAVcaMaster(String),
    NotAMemberTrack(String),
    SelfAssignmentNotAllowed(String),
    CycleDetected {
        master_id: String,
        member_id: String,
    },
    MaxNestingDepthExceeded {
        limit: usize,
        actual: usize,
    },
    NonFiniteValue {
        field: String,
    },
    InvalidFaderScale {
        detail: String,
    },
    InvalidTimeRange {
        start_beats: f64,
        end_beats: f64,
    },
    InvalidSampleStep(f64),
    EnvelopePointOutOfOrder {
        prev_beats: f64,
        next_beats: f64,
    },
    SnapshotNotFound(u64),
    SnapshotAlreadyReverted(u64),
    EmptyCoalesceTarget(String),
    ZeroMaxNestingDepth,
}

impl fmt::Display for VcaSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyNodeId => write!(f, "节点标识不能为空"),
            Self::EmptyDisplayName => write!(f, "节点显示名称不能为空"),
            Self::DuplicateNodeId(id) => write!(f, "节点标识重复：{id}"),
            Self::NodeNotFound(id) => write!(f, "未找到指定节点：{id}"),
            Self::NotAVcaMaster(id) => write!(f, "目标节点不是 VCA 主控推子：{id}"),
            Self::NotAMemberTrack(id) => write!(f, "目标节点不是成员音频轨：{id}"),
            Self::SelfAssignmentNotAllowed(id) => {
                write!(f, "不允许将 VCA 主控推子分配给自身：{id}")
            }
            Self::CycleDetected {
                master_id,
                member_id,
            } => write!(
                f,
                "检测到 VCA 嵌套拓扑环路：主控 {master_id} 与成员 {member_id} 形成循环依赖"
            ),
            Self::MaxNestingDepthExceeded { limit, actual } => write!(
                f,
                "超出 VCA 最大嵌套深度限制：上限 {limit} 层，实际 {actual} 层"
            ),
            Self::NonFiniteValue { field } => {
                write!(f, "字段 {field} 包含非有限数值")
            }
            Self::InvalidFaderScale { detail } => {
                write!(f, "推子标度参数无效：{detail}")
            }
            Self::InvalidTimeRange {
                start_beats,
                end_beats,
            } => write!(
                f,
                "时间区间无效：起始拍数 {start_beats} 不能晚于结束拍数 {end_beats}"
            ),
            Self::InvalidSampleStep(step) => {
                write!(f, "采样步长必须为正有限值：{step}")
            }
            Self::EnvelopePointOutOfOrder {
                prev_beats,
                next_beats,
            } => write!(f, "包络关键点时间顺序无效：{prev_beats} 晚于 {next_beats}"),
            Self::SnapshotNotFound(id) => {
                write!(f, "未找到编号为 {id} 的 Coalesce 可逆快照")
            }
            Self::SnapshotAlreadyReverted(id) => {
                write!(f, "编号为 {id} 的 Coalesce 快照已执行回滚")
            }
            Self::EmptyCoalesceTarget(id) => {
                write!(f, "VCA 主控 {id} 下没有可合并写回的成员音频轨")
            }
            Self::ZeroMaxNestingDepth => {
                write!(f, "最大嵌套深度限制必须大于 0")
            }
        }
    }
}

impl Error for VcaSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaderScaleSpec {
    floor_db: f64,
    unity_norm: f64,
    max_db: f64,
    taper_exponent: f64,
}

impl FaderScaleSpec {
    pub fn standard() -> Self {
        Self {
            floor_db: DEFAULT_FLOOR_DB,
            unity_norm: DEFAULT_UNITY_NORM,
            max_db: DEFAULT_MAX_DB,
            taper_exponent: DEFAULT_TAPER_EXPONENT,
        }
    }

    pub fn new(
        floor_db: f64,
        unity_norm: f64,
        max_db: f64,
        taper_exponent: f64,
    ) -> Result<Self, VcaSpecError> {
        if !floor_db.is_finite() {
            return Err(VcaSpecError::NonFiniteValue {
                field: String::from("floor_db"),
            });
        }
        if !unity_norm.is_finite() {
            return Err(VcaSpecError::NonFiniteValue {
                field: String::from("unity_norm"),
            });
        }
        if !max_db.is_finite() {
            return Err(VcaSpecError::NonFiniteValue {
                field: String::from("max_db"),
            });
        }
        if !taper_exponent.is_finite() {
            return Err(VcaSpecError::NonFiniteValue {
                field: String::from("taper_exponent"),
            });
        }
        if floor_db >= 0.0 {
            return Err(VcaSpecError::InvalidFaderScale {
                detail: String::from("静音下限分贝必须小于 0.0"),
            });
        }
        if max_db <= 0.0 {
            return Err(VcaSpecError::InvalidFaderScale {
                detail: String::from("推子上限分贝必须大于 0.0"),
            });
        }
        if unity_norm <= 0.0 || unity_norm >= 1.0 {
            return Err(VcaSpecError::InvalidFaderScale {
                detail: String::from("单位增益归一化位置必须严格位于 (0.0, 1.0) 内"),
            });
        }
        if taper_exponent <= 0.0 {
            return Err(VcaSpecError::InvalidFaderScale {
                detail: String::from("推子曲线指数必须大于 0.0"),
            });
        }
        Ok(Self {
            floor_db,
            unity_norm,
            max_db,
            taper_exponent,
        })
    }

    pub fn floor_db(&self) -> f64 {
        self.floor_db
    }

    pub fn unity_norm(&self) -> f64 {
        self.unity_norm
    }

    pub fn max_db(&self) -> f64 {
        self.max_db
    }

    pub fn taper_exponent(&self) -> f64 {
        self.taper_exponent
    }

    pub fn clamp_db(&self, db: f64) -> Result<f64, VcaSpecError> {
        if db.is_nan() || db == f64::INFINITY {
            return Err(VcaSpecError::NonFiniteValue {
                field: String::from("db"),
            });
        }
        if db == f64::NEG_INFINITY || db <= self.floor_db {
            return Ok(f64::NEG_INFINITY);
        }
        if db >= self.max_db {
            return Ok(self.max_db);
        }
        Ok(db)
    }

    pub fn db_to_normalized(&self, db: f64) -> Result<f64, VcaSpecError> {
        let clamped = self.clamp_db(db)?;
        if clamped == f64::NEG_INFINITY {
            return Ok(0.0);
        }
        if clamped >= 0.0 {
            let ratio = clamped / self.max_db;
            return Ok((self.unity_norm + ratio * (1.0 - self.unity_norm)).clamp(0.0, 1.0));
        }
        let span = -self.floor_db;
        let linear_frac = ((clamped - self.floor_db) / span).clamp(0.0, 1.0);
        let shaped = linear_frac.powf(1.0 / self.taper_exponent);
        Ok((shaped * self.unity_norm).clamp(0.0, 1.0))
    }

    pub fn normalized_to_db(&self, norm: f64) -> Result<f64, VcaSpecError> {
        if !norm.is_finite() {
            return Err(VcaSpecError::NonFiniteValue {
                field: String::from("norm"),
            });
        }
        if norm <= 0.0 {
            return Ok(f64::NEG_INFINITY);
        }
        if norm >= 1.0 {
            return Ok(self.max_db);
        }
        if norm >= self.unity_norm {
            let ratio = (norm - self.unity_norm) / (1.0 - self.unity_norm);
            return Ok((ratio * self.max_db).min(self.max_db));
        }
        let frac = (norm / self.unity_norm).clamp(0.0, 1.0);
        let curved = frac.powf(self.taper_exponent);
        let db = self.floor_db + curved * (-self.floor_db);
        if db <= self.floor_db {
            Ok(f64::NEG_INFINITY)
        } else {
            Ok(db)
        }
    }

    pub fn db_to_linear_gain(&self, db: f64) -> Result<f64, VcaSpecError> {
        let clamped = self.clamp_db(db)?;
        if clamped == f64::NEG_INFINITY {
            return Ok(0.0);
        }
        Ok(10.0_f64.powf(clamped / 20.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterpolationCurve {
    Linear,
    StepHold,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub time_beats: f64,
    pub value_db: f64,
    pub curve: InterpolationCurve,
}

impl AutomationPoint {
    pub fn new(
        time_beats: f64,
        value_db: f64,
        curve: InterpolationCurve,
    ) -> Result<Self, VcaSpecError> {
        if !time_beats.is_finite() || time_beats < 0.0 {
            return Err(VcaSpecError::NonFiniteValue {
                field: String::from("time_beats"),
            });
        }
        if value_db.is_nan() || value_db == f64::INFINITY {
            return Err(VcaSpecError::NonFiniteValue {
                field: String::from("value_db"),
            });
        }
        Ok(Self {
            time_beats,
            value_db,
            curve,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationEnvelope {
    default_db: f64,
    points: Vec<AutomationPoint>,
}

impl AutomationEnvelope {
    pub fn new(default_db: f64) -> Result<Self, VcaSpecError> {
        if default_db.is_nan() || default_db == f64::INFINITY {
            return Err(VcaSpecError::NonFiniteValue {
                field: String::from("default_db"),
            });
        }
        Ok(Self {
            default_db,
            points: Vec::new(),
        })
    }

    pub fn from_points(
        default_db: f64,
        points: Vec<AutomationPoint>,
    ) -> Result<Self, VcaSpecError> {
        let mut env = Self::new(default_db)?;
        let mut prev_time: Option<f64> = None;
        for pt in points {
            let validated = AutomationPoint::new(pt.time_beats, pt.value_db, pt.curve)?;
            if let Some(prev) = prev_time {
                if validated.time_beats + TIME_EPSILON < prev {
                    return Err(VcaSpecError::EnvelopePointOutOfOrder {
                        prev_beats: prev,
                        next_beats: validated.time_beats,
                    });
                }
            }
            prev_time = Some(validated.time_beats);
            env.upsert_point(validated)?;
        }
        Ok(env)
    }

    pub fn default_db(&self) -> f64 {
        self.default_db
    }

    pub fn points(&self) -> &[AutomationPoint] {
        &self.points
    }

    pub fn upsert_point(&mut self, point: AutomationPoint) -> Result<(), VcaSpecError> {
        let validated = AutomationPoint::new(point.time_beats, point.value_db, point.curve)?;
        for existing in &mut self.points {
            if (existing.time_beats - validated.time_beats).abs() <= TIME_EPSILON {
                *existing = validated;
                return Ok(());
            }
        }
        let insert_idx = self
            .points
            .partition_point(|p| p.time_beats < validated.time_beats);
        self.points.insert(insert_idx, validated);
        Ok(())
    }

    pub fn clear_range(&mut self, start_beats: f64, end_beats: f64) -> Result<(), VcaSpecError> {
        validate_time_range(start_beats, end_beats)?;
        self.points.retain(|p| {
            p.time_beats < start_beats - TIME_EPSILON || p.time_beats > end_beats + TIME_EPSILON
        });
        Ok(())
    }

    pub fn evaluate_db(&self, time_beats: f64) -> Result<f64, VcaSpecError> {
        if !time_beats.is_finite() || time_beats < 0.0 {
            return Err(VcaSpecError::NonFiniteValue {
                field: String::from("time_beats"),
            });
        }
        if self.points.is_empty() {
            return Ok(self.default_db);
        }
        if time_beats <= self.points[0].time_beats + TIME_EPSILON {
            return Ok(self.points[0].value_db);
        }
        let last_idx = self.points.len() - 1;
        if time_beats >= self.points[last_idx].time_beats - TIME_EPSILON {
            return Ok(self.points[last_idx].value_db);
        }
        let right_idx = self.points.partition_point(|p| p.time_beats < time_beats);
        if right_idx == 0 {
            return Ok(self.points[0].value_db);
        }
        let left = self.points[right_idx - 1];
        let right = self.points[right_idx];
        if (right.time_beats - time_beats).abs() <= TIME_EPSILON {
            return Ok(right.value_db);
        }
        match left.curve {
            InterpolationCurve::StepHold => Ok(left.value_db),
            InterpolationCurve::Linear => {
                if left.value_db == f64::NEG_INFINITY || right.value_db == f64::NEG_INFINITY {
                    return Ok(f64::NEG_INFINITY);
                }
                let span = right.time_beats - left.time_beats;
                if span <= TIME_EPSILON {
                    return Ok(right.value_db);
                }
                let frac = ((time_beats - left.time_beats) / span).clamp(0.0, 1.0);
                Ok(left.value_db + frac * (right.value_db - left.value_db))
            }
        }
    }

    pub fn keyframe_times_in_range(
        &self,
        start_beats: f64,
        end_beats: f64,
    ) -> Result<BTreeSet<u64>, VcaSpecError> {
        validate_time_range(start_beats, end_beats)?;
        let mut out = BTreeSet::new();
        for pt in &self.points {
            if pt.time_beats >= start_beats - TIME_EPSILON
                && pt.time_beats <= end_beats + TIME_EPSILON
            {
                out.insert(quantize_beats(pt.time_beats));
            }
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VcaNodeKind {
    AudioTrack,
    VcaMaster,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoloState {
    Off,
    Soloed,
    SoloSafe,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackNode {
    pub id: String,
    pub name: String,
    pub kind: VcaNodeKind,
    pub order_index: usize,
    pub base_fader_db: f64,
    pub muted: bool,
    pub solo: SoloState,
    pub automation: AutomationEnvelope,
    pub trim_offset_db: f64,
    pub trim_envelope: AutomationEnvelope,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectiveTrackState {
    pub track_id: String,
    pub own_db: f64,
    pub vca_contribution_db: f64,
    pub trim_contribution_db: f64,
    pub preview_delta_db: f64,
    pub effective_db: f64,
    pub effective_norm: f64,
    pub effective_linear_gain: f64,
    pub effective_muted: bool,
    pub effectively_soloed: bool,
    pub muted_by_other_solo: bool,
    pub contributing_vcas: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpillSortOrder {
    TrackOrder,
    MasterFirstThenName,
    EffectiveGainDesc,
    VcaHierarchyDepth,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpillViewState {
    pub active_master_id: Option<String>,
    pub expanded_nested_vcas: BTreeSet<String>,
    pub include_nested_descendants: bool,
    pub show_master_strip: bool,
    pub sort_order: SpillSortOrder,
}

impl SpillViewState {
    pub fn collapsed() -> Self {
        Self {
            active_master_id: None,
            expanded_nested_vcas: BTreeSet::new(),
            include_nested_descendants: false,
            show_master_strip: true,
            sort_order: SpillSortOrder::TrackOrder,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpillEntry {
    pub node_id: String,
    pub name: String,
    pub kind: VcaNodeKind,
    pub hierarchy_depth: usize,
    pub is_spilled_master: bool,
    pub is_expanded_nested_vca: bool,
    pub effective_db: f64,
    pub effective_muted: bool,
    pub effectively_soloed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpillViewSnapshot {
    pub is_spilled: bool,
    pub active_master_id: Option<String>,
    pub visible_entries: Vec<SpillEntry>,
    pub hidden_node_ids: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrimMode {
    AdditiveDb,
    ReplaceRange,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrimRangeSpec {
    pub start_beats: f64,
    pub end_beats: f64,
    pub delta_db: f64,
    pub mode: TrimMode,
}

impl TrimRangeSpec {
    pub fn new(
        start_beats: f64,
        end_beats: f64,
        delta_db: f64,
        mode: TrimMode,
    ) -> Result<Self, VcaSpecError> {
        validate_time_range(start_beats, end_beats)?;
        if !delta_db.is_finite() {
            return Err(VcaSpecError::NonFiniteValue {
                field: String::from("delta_db"),
            });
        }
        Ok(Self {
            start_beats,
            end_beats,
            delta_db,
            mode,
        })
    }

    pub fn contains_time(&self, time_beats: f64) -> bool {
        time_beats >= self.start_beats - TIME_EPSILON && time_beats <= self.end_beats + TIME_EPSILON
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrimPreviewSpec {
    pub target_id: String,
    pub range: TrimRangeSpec,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrimTrackSample {
    pub time_beats: f64,
    pub before_db: f64,
    pub after_db: f64,
    pub delta_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrimPreviewResult {
    pub target_id: String,
    pub affected_tracks: BTreeMap<String, Vec<TrimTrackSample>>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoalesceOptions {
    pub start_beats: f64,
    pub end_beats: f64,
    pub sample_step_beats: f64,
    pub include_nested_audio_tracks: bool,
    pub reset_vca_to_unity: bool,
    pub clear_vca_mute: bool,
    pub unassign_members_after_coalesce: bool,
}

impl CoalesceOptions {
    pub fn new(
        start_beats: f64,
        end_beats: f64,
        sample_step_beats: f64,
    ) -> Result<Self, VcaSpecError> {
        validate_time_range(start_beats, end_beats)?;
        if !sample_step_beats.is_finite() || sample_step_beats <= 0.0 {
            return Err(VcaSpecError::InvalidSampleStep(sample_step_beats));
        }
        Ok(Self {
            start_beats,
            end_beats,
            sample_step_beats,
            include_nested_audio_tracks: true,
            reset_vca_to_unity: true,
            clear_vca_mute: false,
            unassign_members_after_coalesce: false,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoalesceSnapshot {
    pub snapshot_id: u64,
    pub master_id: String,
    pub master_base_fader_db: f64,
    pub master_trim_offset_db: f64,
    pub master_muted: bool,
    pub master_automation: AutomationEnvelope,
    pub master_trim_envelope: AutomationEnvelope,
    pub original_member_envelopes: BTreeMap<String, AutomationEnvelope>,
    pub original_direct_members: BTreeSet<String>,
    pub reverted: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoalesceAuditRecord {
    pub snapshot_id: u64,
    pub master_id: String,
    pub start_beats: f64,
    pub end_beats: f64,
    pub affected_track_ids: Vec<String>,
    pub baked_point_count: usize,
    pub max_abs_delta_db: f64,
    pub vca_reset_to_unity: bool,
    pub reverted: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoalesceResult {
    pub snapshot_id: u64,
    pub audit: CoalesceAuditRecord,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VcaGraphSummary {
    pub total_nodes: usize,
    pub vca_master_count: usize,
    pub audio_track_count: usize,
    pub total_assignments: usize,
    pub max_nesting_depth: usize,
    pub active_spill_master: Option<String>,
    pub coalesce_count: usize,
    pub reverted_coalesce_count: usize,
    pub active_solo_count: usize,
    pub muted_node_count: usize,
}

#[derive(Debug, Clone)]
pub struct VcaGraph {
    scale: FaderScaleSpec,
    max_nesting_depth: usize,
    nodes: BTreeMap<String, TrackNode>,
    master_to_members: BTreeMap<String, BTreeSet<String>>,
    member_to_masters: BTreeMap<String, BTreeSet<String>>,
    spill_state: SpillViewState,
    snapshots: BTreeMap<u64, CoalesceSnapshot>,
    audit_log: Vec<CoalesceAuditRecord>,
    next_snapshot_id: u64,
}

impl VcaGraph {
    pub fn new(scale: FaderScaleSpec, max_nesting_depth: usize) -> Result<Self, VcaSpecError> {
        if max_nesting_depth == 0 {
            return Err(VcaSpecError::ZeroMaxNestingDepth);
        }
        Ok(Self {
            scale,
            max_nesting_depth,
            nodes: BTreeMap::new(),
            master_to_members: BTreeMap::new(),
            member_to_masters: BTreeMap::new(),
            spill_state: SpillViewState::collapsed(),
            snapshots: BTreeMap::new(),
            audit_log: Vec::new(),
            next_snapshot_id: 1,
        })
    }

    pub fn standard() -> Self {
        Self {
            scale: FaderScaleSpec::standard(),
            max_nesting_depth: DEFAULT_MAX_NESTING_DEPTH,
            nodes: BTreeMap::new(),
            master_to_members: BTreeMap::new(),
            member_to_masters: BTreeMap::new(),
            spill_state: SpillViewState::collapsed(),
            snapshots: BTreeMap::new(),
            audit_log: Vec::new(),
            next_snapshot_id: 1,
        }
    }

    pub fn scale(&self) -> FaderScaleSpec {
        self.scale
    }

    pub fn max_nesting_depth_limit(&self) -> usize {
        self.max_nesting_depth
    }

    pub fn add_audio_track(
        &mut self,
        id: impl Into<String>,
        name: impl Into<String>,
        base_fader_db: f64,
    ) -> Result<(), VcaSpecError> {
        self.add_node(
            id.into(),
            name.into(),
            VcaNodeKind::AudioTrack,
            base_fader_db,
        )
    }

    pub fn add_vca_master(
        &mut self,
        id: impl Into<String>,
        name: impl Into<String>,
        base_fader_db: f64,
    ) -> Result<(), VcaSpecError> {
        self.add_node(
            id.into(),
            name.into(),
            VcaNodeKind::VcaMaster,
            base_fader_db,
        )
    }

    fn add_node(
        &mut self,
        id: String,
        name: String,
        kind: VcaNodeKind,
        base_fader_db: f64,
    ) -> Result<(), VcaSpecError> {
        if id.trim().is_empty() {
            return Err(VcaSpecError::EmptyNodeId);
        }
        if name.trim().is_empty() {
            return Err(VcaSpecError::EmptyDisplayName);
        }
        if self.nodes.contains_key(&id) {
            return Err(VcaSpecError::DuplicateNodeId(id));
        }
        let clamped_db = self.scale.clamp_db(base_fader_db)?;
        let order_index = self.nodes.len();
        let node = TrackNode {
            id: id.clone(),
            name,
            kind,
            order_index,
            base_fader_db: clamped_db,
            muted: false,
            solo: SoloState::Off,
            automation: AutomationEnvelope::new(clamped_db)?,
            trim_offset_db: 0.0,
            trim_envelope: AutomationEnvelope::new(0.0)?,
        };
        self.nodes.insert(id, node);
        Ok(())
    }

    pub fn node(&self, id: &str) -> Result<&TrackNode, VcaSpecError> {
        match self.nodes.get(id) {
            Some(node) => Ok(node),
            None => Err(VcaSpecError::NodeNotFound(String::from(id))),
        }
    }

    pub fn set_node_automation(
        &mut self,
        id: &str,
        envelope: AutomationEnvelope,
    ) -> Result<(), VcaSpecError> {
        match self.nodes.get_mut(id) {
            Some(node) => {
                node.automation = envelope;
                Ok(())
            }
            None => Err(VcaSpecError::NodeNotFound(String::from(id))),
        }
    }

    pub fn set_node_trim_offset(
        &mut self,
        id: &str,
        trim_offset_db: f64,
    ) -> Result<(), VcaSpecError> {
        if !trim_offset_db.is_finite() {
            return Err(VcaSpecError::NonFiniteValue {
                field: String::from("trim_offset_db"),
            });
        }
        match self.nodes.get_mut(id) {
            Some(node) => {
                node.trim_offset_db = trim_offset_db;
                Ok(())
            }
            None => Err(VcaSpecError::NodeNotFound(String::from(id))),
        }
    }

    pub fn set_node_mute(&mut self, id: &str, muted: bool) -> Result<(), VcaSpecError> {
        match self.nodes.get_mut(id) {
            Some(node) => {
                node.muted = muted;
                Ok(())
            }
            None => Err(VcaSpecError::NodeNotFound(String::from(id))),
        }
    }

    pub fn set_node_solo(&mut self, id: &str, solo: SoloState) -> Result<(), VcaSpecError> {
        match self.nodes.get_mut(id) {
            Some(node) => {
                node.solo = solo;
                Ok(())
            }
            None => Err(VcaSpecError::NodeNotFound(String::from(id))),
        }
    }

    pub fn assign_member(&mut self, master_id: &str, member_id: &str) -> Result<(), VcaSpecError> {
        let master = self.node(master_id)?;
        if master.kind != VcaNodeKind::VcaMaster {
            return Err(VcaSpecError::NotAVcaMaster(String::from(master_id)));
        }
        let _ = self.node(member_id)?;
        if master_id == member_id {
            return Err(VcaSpecError::SelfAssignmentNotAllowed(String::from(
                master_id,
            )));
        }
        if let Some(members) = self.master_to_members.get(master_id) {
            if members.contains(member_id) {
                return Ok(());
            }
        }
        if self.is_reachable(member_id, master_id) {
            return Err(VcaSpecError::CycleDetected {
                master_id: String::from(master_id),
                member_id: String::from(member_id),
            });
        }
        self.master_to_members
            .entry(String::from(master_id))
            .or_default()
            .insert(String::from(member_id));
        self.member_to_masters
            .entry(String::from(member_id))
            .or_default()
            .insert(String::from(master_id));

        let depth = self.max_dag_depth();
        if depth > self.max_nesting_depth {
            self.remove_edge(master_id, member_id);
            return Err(VcaSpecError::MaxNestingDepthExceeded {
                limit: self.max_nesting_depth,
                actual: depth,
            });
        }
        Ok(())
    }

    pub fn unassign_member(
        &mut self,
        master_id: &str,
        member_id: &str,
    ) -> Result<bool, VcaSpecError> {
        let master = self.node(master_id)?;
        if master.kind != VcaNodeKind::VcaMaster {
            return Err(VcaSpecError::NotAVcaMaster(String::from(master_id)));
        }
        let _ = self.node(member_id)?;
        Ok(self.remove_edge(master_id, member_id))
    }

    fn remove_edge(&mut self, master_id: &str, member_id: &str) -> bool {
        let mut removed = false;
        if let Some(members) = self.master_to_members.get_mut(master_id) {
            if members.remove(member_id) {
                removed = true;
            }
        }
        if let Some(masters) = self.member_to_masters.get_mut(member_id) {
            masters.remove(master_id);
        }
        removed
    }

    fn is_reachable(&self, start_id: &str, target_id: &str) -> bool {
        let mut visited = BTreeSet::new();
        let mut queue = VecDeque::new();
        queue.push_back(String::from(start_id));
        while let Some(curr) = queue.pop_front() {
            if curr == target_id {
                return true;
            }
            if !visited.insert(curr.clone()) {
                continue;
            }
            if let Some(children) = self.master_to_members.get(&curr) {
                for child in children {
                    if !visited.contains(child) {
                        queue.push_back(child.clone());
                    }
                }
            }
        }
        false
    }

    pub fn topological_order(&self) -> Result<Vec<String>, VcaSpecError> {
        let mut in_degree: BTreeMap<String, usize> = BTreeMap::new();
        for id in self.nodes.keys() {
            in_degree.insert(id.clone(), 0);
        }
        for members in self.master_to_members.values() {
            for member in members {
                if let Some(deg) = in_degree.get_mut(member) {
                    *deg += 1;
                }
            }
        }
        let mut ready: BTreeSet<String> = BTreeSet::new();
        for (id, deg) in &in_degree {
            if *deg == 0 {
                ready.insert(id.clone());
            }
        }
        let mut order = Vec::with_capacity(self.nodes.len());
        while let Some(curr) = ready.pop_first() {
            order.push(curr.clone());
            if let Some(members) = self.master_to_members.get(&curr) {
                for member in members {
                    if let Some(deg) = in_degree.get_mut(member) {
                        *deg -= 1;
                        if *deg == 0 {
                            ready.insert(member.clone());
                        }
                    }
                }
            }
        }
        if order.len() != self.nodes.len() {
            return Err(VcaSpecError::CycleDetected {
                master_id: String::from("未知"),
                member_id: String::from("未知"),
            });
        }
        Ok(order)
    }

    pub fn max_dag_depth(&self) -> usize {
        let order = match self.topological_order() {
            Ok(v) => v,
            Err(_) => return 0,
        };
        let mut depth_map: BTreeMap<String, usize> = BTreeMap::new();
        let mut max_depth = 0usize;
        for id in &order {
            let curr_depth = match depth_map.get(id) {
                Some(d) => *d,
                None => 0,
            };
            if let Some(members) = self.master_to_members.get(id) {
                for member in members {
                    let candidate = curr_depth + 1;
                    let entry = depth_map.entry(member.clone()).or_insert(0);
                    if candidate > *entry {
                        *entry = candidate;
                    }
                    if candidate > max_depth {
                        max_depth = candidate;
                    }
                }
            }
        }
        max_depth
    }

    pub fn ancestors_of(&self, node_id: &str) -> Result<BTreeSet<String>, VcaSpecError> {
        let _ = self.node(node_id)?;
        let mut ancestors = BTreeSet::new();
        let mut queue = VecDeque::new();
        if let Some(parents) = self.member_to_masters.get(node_id) {
            for p in parents {
                queue.push_back(p.clone());
            }
        }
        while let Some(curr) = queue.pop_front() {
            if !ancestors.insert(curr.clone()) {
                continue;
            }
            if let Some(parents) = self.member_to_masters.get(&curr) {
                for p in parents {
                    if !ancestors.contains(p) {
                        queue.push_back(p.clone());
                    }
                }
            }
        }
        Ok(ancestors)
    }

    pub fn descendants_of(&self, master_id: &str) -> Result<BTreeSet<String>, VcaSpecError> {
        let master = self.node(master_id)?;
        if master.kind != VcaNodeKind::VcaMaster {
            return Err(VcaSpecError::NotAVcaMaster(String::from(master_id)));
        }
        let mut descendants = BTreeSet::new();
        let mut queue = VecDeque::new();
        if let Some(children) = self.master_to_members.get(master_id) {
            for c in children {
                queue.push_back(c.clone());
            }
        }
        while let Some(curr) = queue.pop_front() {
            if !descendants.insert(curr.clone()) {
                continue;
            }
            if let Some(children) = self.master_to_members.get(&curr) {
                for c in children {
                    if !descendants.contains(c) {
                        queue.push_back(c.clone());
                    }
                }
            }
        }
        Ok(descendants)
    }

    fn has_any_solo(&self) -> bool {
        self.nodes.values().any(|n| n.solo == SoloState::Soloed)
    }

    fn evaluate_node_trim_and_preview(
        node: &TrackNode,
        time_beats: f64,
        preview: Option<&TrimPreviewSpec>,
    ) -> Result<(f64, f64), VcaSpecError> {
        let base_trim = node.trim_offset_db + node.trim_envelope.evaluate_db(time_beats)?;
        let preview_delta = match preview {
            Some(spec) if spec.target_id == node.id && spec.range.contains_time(time_beats) => {
                match spec.range.mode {
                    TrimMode::AdditiveDb => spec.range.delta_db,
                    TrimMode::ReplaceRange => spec.range.delta_db - base_trim,
                }
            }
            _ => 0.0,
        };
        Ok((base_trim, preview_delta))
    }

    pub fn evaluate_track_at(
        &self,
        track_id: &str,
        time_beats: f64,
        preview: Option<&TrimPreviewSpec>,
    ) -> Result<EffectiveTrackState, VcaSpecError> {
        let node = self.node(track_id)?;
        let own_db = node.automation.evaluate_db(time_beats)?;
        let (own_trim, own_preview) =
            Self::evaluate_node_trim_and_preview(node, time_beats, preview)?;

        let ancestors = self.ancestors_of(track_id)?;
        let mut vca_sum_db = 0.0;
        let mut vca_has_neg_inf = false;
        let mut trim_sum_db = own_trim;
        let mut preview_sum_db = own_preview;
        let mut any_ancestor_muted = false;
        let mut any_ancestor_soloed = false;
        let mut contributing_vcas = Vec::new();

        for anc_id in &ancestors {
            let anc = self.node(anc_id)?;
            contributing_vcas.push(anc_id.clone());
            if anc.muted {
                any_ancestor_muted = true;
            }
            if anc.solo == SoloState::Soloed {
                any_ancestor_soloed = true;
            }
            let anc_auto_db = anc.automation.evaluate_db(time_beats)?;
            if anc_auto_db == f64::NEG_INFINITY || anc_auto_db <= self.scale.floor_db() {
                vca_has_neg_inf = true;
            } else {
                vca_sum_db += anc_auto_db;
            }
            let (anc_trim, anc_preview) =
                Self::evaluate_node_trim_and_preview(anc, time_beats, preview)?;
            trim_sum_db += anc_trim;
            preview_sum_db += anc_preview;
        }

        let raw_effective_db =
            if own_db == f64::NEG_INFINITY || own_db <= self.scale.floor_db() || vca_has_neg_inf {
                f64::NEG_INFINITY
            } else {
                own_db + vca_sum_db + trim_sum_db + preview_sum_db
            };
        let effective_db = self.scale.clamp_db(raw_effective_db)?;
        let effective_norm = self.scale.db_to_normalized(effective_db)?;
        let effective_linear_gain = self.scale.db_to_linear_gain(effective_db)?;

        let effectively_soloed = node.solo == SoloState::Soloed || any_ancestor_soloed;
        let muted_by_other_solo =
            self.has_any_solo() && !effectively_soloed && node.solo != SoloState::SoloSafe;
        let effective_muted = node.muted || any_ancestor_muted || muted_by_other_solo;

        Ok(EffectiveTrackState {
            track_id: String::from(track_id),
            own_db,
            vca_contribution_db: if vca_has_neg_inf {
                f64::NEG_INFINITY
            } else {
                vca_sum_db
            },
            trim_contribution_db: trim_sum_db,
            preview_delta_db: preview_sum_db,
            effective_db,
            effective_norm,
            effective_linear_gain,
            effective_muted,
            effectively_soloed,
            muted_by_other_solo,
            contributing_vcas,
        })
    }

    pub fn spill_state(&self) -> &SpillViewState {
        &self.spill_state
    }

    pub fn open_spill(&mut self, master_id: &str) -> Result<(), VcaSpecError> {
        let master = self.node(master_id)?;
        if master.kind != VcaNodeKind::VcaMaster {
            return Err(VcaSpecError::NotAVcaMaster(String::from(master_id)));
        }
        self.spill_state.active_master_id = Some(String::from(master_id));
        self.spill_state.expanded_nested_vcas.clear();
        Ok(())
    }

    pub fn close_spill(&mut self) {
        self.spill_state.active_master_id = None;
        self.spill_state.expanded_nested_vcas.clear();
    }

    pub fn toggle_spill(&mut self, master_id: &str) -> Result<bool, VcaSpecError> {
        let master = self.node(master_id)?;
        if master.kind != VcaNodeKind::VcaMaster {
            return Err(VcaSpecError::NotAVcaMaster(String::from(master_id)));
        }
        let is_same = match &self.spill_state.active_master_id {
            Some(active) => active == master_id,
            None => false,
        };
        if is_same {
            self.close_spill();
            Ok(false)
        } else {
            self.open_spill(master_id)?;
            Ok(true)
        }
    }

    pub fn toggle_nested_vca_expand(&mut self, vca_id: &str) -> Result<bool, VcaSpecError> {
        let node = self.node(vca_id)?;
        if node.kind != VcaNodeKind::VcaMaster {
            return Err(VcaSpecError::NotAVcaMaster(String::from(vca_id)));
        }
        if self.spill_state.expanded_nested_vcas.contains(vca_id) {
            self.spill_state.expanded_nested_vcas.remove(vca_id);
            Ok(false)
        } else {
            self.spill_state
                .expanded_nested_vcas
                .insert(String::from(vca_id));
            Ok(true)
        }
    }

    pub fn set_spill_options(
        &mut self,
        include_nested_descendants: bool,
        show_master_strip: bool,
        sort_order: SpillSortOrder,
    ) {
        self.spill_state.include_nested_descendants = include_nested_descendants;
        self.spill_state.show_master_strip = show_master_strip;
        self.spill_state.sort_order = sort_order;
    }

    pub fn build_spill_view(&self, time_beats: f64) -> Result<SpillViewSnapshot, VcaSpecError> {
        let mut visible_depth: BTreeMap<String, usize> = BTreeMap::new();
        let active_master = self.spill_state.active_master_id.clone();

        match &active_master {
            None => {
                for id in self.nodes.keys() {
                    visible_depth.insert(id.clone(), 0);
                }
            }
            Some(master_id) => {
                let _ = self.node(master_id)?;
                if self.spill_state.show_master_strip {
                    visible_depth.insert(master_id.clone(), 0);
                }
                let mut queue: VecDeque<(String, usize)> = VecDeque::new();
                if let Some(children) = self.master_to_members.get(master_id) {
                    for child in children {
                        queue.push_back((child.clone(), 1));
                    }
                }
                while let Some((curr_id, depth)) = queue.pop_front() {
                    let should_insert = match visible_depth.get(&curr_id) {
                        Some(existing) => depth < *existing,
                        None => true,
                    };
                    if should_insert {
                        visible_depth.insert(curr_id.clone(), depth);
                    }
                    let node = self.node(&curr_id)?;
                    let expand_this = node.kind == VcaNodeKind::VcaMaster
                        && (self.spill_state.include_nested_descendants
                            || self.spill_state.expanded_nested_vcas.contains(&curr_id));
                    if expand_this {
                        if let Some(children) = self.master_to_members.get(&curr_id) {
                            for child in children {
                                queue.push_back((child.clone(), depth + 1));
                            }
                        }
                    }
                }
            }
        }

        let mut visible_entries = Vec::with_capacity(visible_depth.len());
        let mut hidden_node_ids = Vec::new();
        for (id, node) in &self.nodes {
            match visible_depth.get(id) {
                Some(depth) => {
                    let eff = self.evaluate_track_at(id, time_beats, None)?;
                    let is_spilled_master = match &active_master {
                        Some(m) => m == id,
                        None => false,
                    };
                    visible_entries.push(SpillEntry {
                        node_id: id.clone(),
                        name: node.name.clone(),
                        kind: node.kind,
                        hierarchy_depth: *depth,
                        is_spilled_master,
                        is_expanded_nested_vca: self.spill_state.expanded_nested_vcas.contains(id),
                        effective_db: eff.effective_db,
                        effective_muted: eff.effective_muted,
                        effectively_soloed: eff.effectively_soloed,
                    });
                }
                None => hidden_node_ids.push(id.clone()),
            }
        }

        let nodes_ref = &self.nodes;
        let sort_order = self.spill_state.sort_order;
        visible_entries.sort_by(|a, b| {
            let ord_a = match nodes_ref.get(&a.node_id) {
                Some(n) => n.order_index,
                None => usize::MAX,
            };
            let ord_b = match nodes_ref.get(&b.node_id) {
                Some(n) => n.order_index,
                None => usize::MAX,
            };
            match sort_order {
                SpillSortOrder::TrackOrder => {
                    ord_a.cmp(&ord_b).then_with(|| a.node_id.cmp(&b.node_id))
                }
                SpillSortOrder::MasterFirstThenName => b
                    .is_spilled_master
                    .cmp(&a.is_spilled_master)
                    .then_with(|| a.name.cmp(&b.name))
                    .then_with(|| a.node_id.cmp(&b.node_id)),
                SpillSortOrder::EffectiveGainDesc => b
                    .effective_db
                    .total_cmp(&a.effective_db)
                    .then_with(|| ord_a.cmp(&ord_b)),
                SpillSortOrder::VcaHierarchyDepth => a
                    .hierarchy_depth
                    .cmp(&b.hierarchy_depth)
                    .then_with(|| ord_a.cmp(&ord_b)),
            }
        });

        Ok(SpillViewSnapshot {
            is_spilled: active_master.is_some(),
            active_master_id: active_master,
            visible_entries,
            hidden_node_ids,
        })
    }

    pub fn preview_trim(
        &self,
        spec: &TrimPreviewSpec,
        sample_times: &[f64],
    ) -> Result<TrimPreviewResult, VcaSpecError> {
        let target = self.node(&spec.target_id)?;
        let mut target_audio_ids = BTreeSet::new();
        match target.kind {
            VcaNodeKind::AudioTrack => {
                target_audio_ids.insert(spec.target_id.clone());
            }
            VcaNodeKind::VcaMaster => {
                for desc_id in self.descendants_of(&spec.target_id)? {
                    let desc = self.node(&desc_id)?;
                    if desc.kind == VcaNodeKind::AudioTrack {
                        target_audio_ids.insert(desc_id);
                    }
                }
            }
        }

        let mut affected_tracks = BTreeMap::new();
        for track_id in target_audio_ids {
            let mut samples = Vec::with_capacity(sample_times.len());
            for &t in sample_times {
                let before = self.evaluate_track_at(&track_id, t, None)?;
                let after = self.evaluate_track_at(&track_id, t, Some(spec))?;
                let delta_db = if before.effective_db == f64::NEG_INFINITY
                    || after.effective_db == f64::NEG_INFINITY
                {
                    0.0
                } else {
                    after.effective_db - before.effective_db
                };
                samples.push(TrimTrackSample {
                    time_beats: t,
                    before_db: before.effective_db,
                    after_db: after.effective_db,
                    delta_db,
                });
            }
            affected_tracks.insert(track_id, samples);
        }

        Ok(TrimPreviewResult {
            target_id: spec.target_id.clone(),
            affected_tracks,
        })
    }

    pub fn commit_trim(&mut self, spec: &TrimPreviewSpec) -> Result<usize, VcaSpecError> {
        let target_node = match self.nodes.get_mut(&spec.target_id) {
            Some(n) => n,
            None => return Err(VcaSpecError::NodeNotFound(spec.target_id.clone())),
        };
        let start = spec.range.start_beats;
        let end = spec.range.end_beats;

        let before_start_val = target_node.trim_envelope.evaluate_db(start)?;
        let after_end_val = target_node.trim_envelope.evaluate_db(end)?;
        let mut grid = target_node
            .trim_envelope
            .keyframe_times_in_range(start, end)?;
        grid.insert(quantize_beats(start));
        grid.insert(quantize_beats(end));

        let mut new_points = Vec::with_capacity(grid.len());
        for qt in grid {
            let t = dequantize_beats(qt);
            let old_val = target_node.trim_envelope.evaluate_db(t)?;
            let updated_val = match spec.range.mode {
                TrimMode::AdditiveDb => old_val + spec.range.delta_db,
                TrimMode::ReplaceRange => spec.range.delta_db - target_node.trim_offset_db,
            };
            new_points.push(AutomationPoint::new(
                t,
                updated_val,
                InterpolationCurve::Linear,
            )?);
        }

        if start > TIME_EPSILON {
            let guard_before = (start - 0.001).max(0.0);
            if guard_before < start - TIME_EPSILON {
                target_node
                    .trim_envelope
                    .upsert_point(AutomationPoint::new(
                        guard_before,
                        before_start_val,
                        InterpolationCurve::StepHold,
                    )?)?;
            }
        }
        let guard_after = end + 0.001;
        target_node
            .trim_envelope
            .upsert_point(AutomationPoint::new(
                guard_after,
                after_end_val,
                InterpolationCurve::Linear,
            )?)?;

        let count = new_points.len();
        for pt in new_points {
            target_node.trim_envelope.upsert_point(pt)?;
        }
        Ok(count)
    }

    pub fn coalesce_vca(
        &mut self,
        master_id: &str,
        options: &CoalesceOptions,
    ) -> Result<CoalesceResult, VcaSpecError> {
        let master = self.node(master_id)?.clone();
        if master.kind != VcaNodeKind::VcaMaster {
            return Err(VcaSpecError::NotAVcaMaster(String::from(master_id)));
        }
        validate_time_range(options.start_beats, options.end_beats)?;
        if !options.sample_step_beats.is_finite() || options.sample_step_beats <= 0.0 {
            return Err(VcaSpecError::InvalidSampleStep(options.sample_step_beats));
        }

        let target_tracks =
            self.collect_coalesce_tracks(master_id, options.include_nested_audio_tracks)?;
        if target_tracks.is_empty() {
            return Err(VcaSpecError::EmptyCoalesceTarget(String::from(master_id)));
        }

        let direct_members = match self.master_to_members.get(master_id) {
            Some(set) => set.clone(),
            None => BTreeSet::new(),
        };

        let mut original_member_envelopes = BTreeMap::new();
        for track_id in &target_tracks {
            let track = self.node(track_id)?;
            original_member_envelopes.insert(track_id.clone(), track.automation.clone());
        }

        let mut base_grid = BTreeSet::new();
        let mut cursor = options.start_beats;
        while cursor < options.end_beats - TIME_EPSILON {
            base_grid.insert(quantize_beats(cursor));
            cursor += options.sample_step_beats;
        }
        base_grid.insert(quantize_beats(options.end_beats));
        for qt in master
            .automation
            .keyframe_times_in_range(options.start_beats, options.end_beats)?
        {
            base_grid.insert(qt);
        }
        for qt in master
            .trim_envelope
            .keyframe_times_in_range(options.start_beats, options.end_beats)?
        {
            base_grid.insert(qt);
        }

        let mut baked_point_count = 0usize;
        let mut max_abs_delta_db = 0.0_f64;
        let mut baked_envelopes: BTreeMap<String, AutomationEnvelope> = BTreeMap::new();

        for track_id in &target_tracks {
            let track = self.node(track_id)?;
            let mut track_grid = base_grid.clone();
            for qt in track
                .automation
                .keyframe_times_in_range(options.start_beats, options.end_beats)?
            {
                track_grid.insert(qt);
            }

            let mut updated_env = track.automation.clone();
            updated_env.clear_range(options.start_beats, options.end_beats)?;

            for qt in track_grid {
                let t = dequantize_beats(qt);
                let orig_db = track.automation.evaluate_db(t)?;
                let vca_auto_db = master.automation.evaluate_db(t)?;
                let vca_trim_db = master.trim_offset_db + master.trim_envelope.evaluate_db(t)?;

                let baked_raw = if orig_db == f64::NEG_INFINITY
                    || orig_db <= self.scale.floor_db()
                    || vca_auto_db == f64::NEG_INFINITY
                    || vca_auto_db <= self.scale.floor_db()
                {
                    f64::NEG_INFINITY
                } else {
                    orig_db + vca_auto_db + vca_trim_db
                };
                let baked_db = self.scale.clamp_db(baked_raw)?;

                if orig_db.is_finite() && baked_db.is_finite() {
                    let abs_diff = (baked_db - orig_db).abs();
                    if abs_diff > max_abs_delta_db {
                        max_abs_delta_db = abs_diff;
                    }
                }
                updated_env.upsert_point(AutomationPoint::new(
                    t,
                    baked_db,
                    InterpolationCurve::Linear,
                )?)?;
                baked_point_count += 1;
            }
            baked_envelopes.insert(track_id.clone(), updated_env);
        }

        let snapshot_id = self.next_snapshot_id;
        self.next_snapshot_id += 1;

        let snapshot = CoalesceSnapshot {
            snapshot_id,
            master_id: String::from(master_id),
            master_base_fader_db: master.base_fader_db,
            master_trim_offset_db: master.trim_offset_db,
            master_muted: master.muted,
            master_automation: master.automation,
            master_trim_envelope: master.trim_envelope,
            original_member_envelopes,
            original_direct_members: direct_members.clone(),
            reverted: false,
        };

        for (track_id, env) in baked_envelopes {
            if let Some(track) = self.nodes.get_mut(&track_id) {
                track.automation = env;
            }
        }

        if let Some(master_mut) = self.nodes.get_mut(master_id) {
            if options.reset_vca_to_unity {
                master_mut.base_fader_db = 0.0;
                master_mut.trim_offset_db = 0.0;
                master_mut.automation = AutomationEnvelope::new(0.0)?;
                master_mut.trim_envelope = AutomationEnvelope::new(0.0)?;
            }
            if options.clear_vca_mute {
                master_mut.muted = false;
            }
        }

        if options.unassign_members_after_coalesce {
            for member_id in &direct_members {
                self.remove_edge(master_id, member_id);
            }
        }

        let audit = CoalesceAuditRecord {
            snapshot_id,
            master_id: String::from(master_id),
            start_beats: options.start_beats,
            end_beats: options.end_beats,
            affected_track_ids: target_tracks,
            baked_point_count,
            max_abs_delta_db,
            vca_reset_to_unity: options.reset_vca_to_unity,
            reverted: false,
        };

        self.snapshots.insert(snapshot_id, snapshot);
        self.audit_log.push(audit.clone());

        Ok(CoalesceResult { snapshot_id, audit })
    }

    fn collect_coalesce_tracks(
        &self,
        master_id: &str,
        include_nested_audio_tracks: bool,
    ) -> Result<Vec<String>, VcaSpecError> {
        let mut tracks = BTreeSet::new();
        if include_nested_audio_tracks {
            for desc_id in self.descendants_of(master_id)? {
                let node = self.node(&desc_id)?;
                if node.kind == VcaNodeKind::AudioTrack {
                    tracks.insert(desc_id);
                }
            }
        } else if let Some(children) = self.master_to_members.get(master_id) {
            for child_id in children {
                let node = self.node(child_id)?;
                if node.kind == VcaNodeKind::AudioTrack {
                    tracks.insert(child_id.clone());
                }
            }
        }
        Ok(tracks.into_iter().collect())
    }

    pub fn revert_coalesce(
        &mut self,
        snapshot_id: u64,
    ) -> Result<CoalesceAuditRecord, VcaSpecError> {
        let snapshot = match self.snapshots.get(&snapshot_id) {
            Some(s) => s.clone(),
            None => return Err(VcaSpecError::SnapshotNotFound(snapshot_id)),
        };
        if snapshot.reverted {
            return Err(VcaSpecError::SnapshotAlreadyReverted(snapshot_id));
        }

        if let Some(master) = self.nodes.get_mut(&snapshot.master_id) {
            master.base_fader_db = snapshot.master_base_fader_db;
            master.trim_offset_db = snapshot.master_trim_offset_db;
            master.muted = snapshot.master_muted;
            master.automation = snapshot.master_automation;
            master.trim_envelope = snapshot.master_trim_envelope;
        }
        for (track_id, orig_env) in snapshot.original_member_envelopes {
            if let Some(track) = self.nodes.get_mut(&track_id) {
                track.automation = orig_env;
            }
        }
        for member_id in &snapshot.original_direct_members {
            self.master_to_members
                .entry(snapshot.master_id.clone())
                .or_default()
                .insert(member_id.clone());
            self.member_to_masters
                .entry(member_id.clone())
                .or_default()
                .insert(snapshot.master_id.clone());
        }

        if let Some(stored) = self.snapshots.get_mut(&snapshot_id) {
            stored.reverted = true;
        }
        for record in &mut self.audit_log {
            if record.snapshot_id == snapshot_id {
                record.reverted = true;
                return Ok(record.clone());
            }
        }
        Err(VcaSpecError::SnapshotNotFound(snapshot_id))
    }

    pub fn audit_log(&self) -> &[CoalesceAuditRecord] {
        &self.audit_log
    }

    pub fn snapshot(&self, snapshot_id: u64) -> Option<&CoalesceSnapshot> {
        self.snapshots.get(&snapshot_id)
    }

    pub fn summarize(&self) -> VcaGraphSummary {
        let mut vca_master_count = 0usize;
        let mut audio_track_count = 0usize;
        let mut active_solo_count = 0usize;
        let mut muted_node_count = 0usize;

        for node in self.nodes.values() {
            match node.kind {
                VcaNodeKind::VcaMaster => vca_master_count += 1,
                VcaNodeKind::AudioTrack => audio_track_count += 1,
            }
            if node.solo == SoloState::Soloed {
                active_solo_count += 1;
            }
            if node.muted {
                muted_node_count += 1;
            }
        }

        let mut total_assignments = 0usize;
        for members in self.master_to_members.values() {
            total_assignments += members.len();
        }

        let reverted_coalesce_count = self.audit_log.iter().filter(|r| r.reverted).count();

        VcaGraphSummary {
            total_nodes: self.nodes.len(),
            vca_master_count,
            audio_track_count,
            total_assignments,
            max_nesting_depth: self.max_dag_depth(),
            active_spill_master: self.spill_state.active_master_id.clone(),
            coalesce_count: self.audit_log.len(),
            reverted_coalesce_count,
            active_solo_count,
            muted_node_count,
        }
    }
}

fn validate_time_range(start_beats: f64, end_beats: f64) -> Result<(), VcaSpecError> {
    if !start_beats.is_finite() || start_beats < 0.0 {
        return Err(VcaSpecError::NonFiniteValue {
            field: String::from("start_beats"),
        });
    }
    if !end_beats.is_finite() || end_beats < 0.0 {
        return Err(VcaSpecError::NonFiniteValue {
            field: String::from("end_beats"),
        });
    }
    if start_beats > end_beats + TIME_EPSILON {
        return Err(VcaSpecError::InvalidTimeRange {
            start_beats,
            end_beats,
        });
    }
    Ok(())
}

fn quantize_beats(time_beats: f64) -> u64 {
    (time_beats * TIME_QUANT_SCALE).round().max(0.0) as u64
}

fn dequantize_beats(quantized: u64) -> f64 {
    (quantized as f64) / TIME_QUANT_SCALE
}

#[cfg(test)]
mod tests;
