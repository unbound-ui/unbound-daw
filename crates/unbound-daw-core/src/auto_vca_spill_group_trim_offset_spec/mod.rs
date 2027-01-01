use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_MAX_GAIN_DB: f64 = 12.0;
const DEFAULT_SILENCE_FLOOR_DB: f64 = -144.0;
const DEFAULT_MAX_NESTING_DEPTH: usize = 16;
const DEFAULT_RETURN_TIME_TICKS: u64 = 960;
const DEFAULT_THINNING_EPSILON_DB: f64 = 0.01;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

pub fn default_max_gain_db() -> f64 {
    DEFAULT_MAX_GAIN_DB
}

pub fn default_silence_floor_db() -> f64 {
    DEFAULT_SILENCE_FLOOR_DB
}

pub fn default_max_nesting_depth() -> usize {
    DEFAULT_MAX_NESTING_DEPTH
}

pub fn default_return_time_ticks() -> u64 {
    DEFAULT_RETURN_TIME_TICKS
}

pub fn default_thinning_epsilon_db() -> f64 {
    DEFAULT_THINNING_EPSILON_DB
}

#[derive(Debug, Clone, PartialEq)]
pub enum VcaSpecError {
    EmptyId(&'static str),
    DuplicateVcaId(String),
    DuplicateTrackId(String),
    DuplicateGroupId(String),
    VcaNotFound(String),
    TrackNotFound(String),
    GroupNotFound(String),
    InvalidGainDb {
        target_id: String,
        value: f64,
    },
    InvalidConfig(String),
    CycleDetected {
        path: Vec<String>,
    },
    NestingDepthExceeded {
        vca_id: String,
        depth: usize,
        max_depth: usize,
    },
    InvalidAutomationRange {
        start_tick: u64,
        end_tick: u64,
    },
    InvalidGroupDelta(f64),
}

impl fmt::Display for VcaSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyId(kind) => write!(f, "{}标识不能为空", kind),
            Self::DuplicateVcaId(id) => write!(f, "VCA 编组标识重复：{}", id),
            Self::DuplicateTrackId(id) => write!(f, "成员轨道标识重复：{}", id),
            Self::DuplicateGroupId(id) => write!(f, "联动编组标识重复：{}", id),
            Self::VcaNotFound(id) => write!(f, "未找到指定的 VCA 编组：{}", id),
            Self::TrackNotFound(id) => write!(f, "未找到指定的成员轨道：{}", id),
            Self::GroupNotFound(id) => write!(f, "未找到指定的联动编组：{}", id),
            Self::InvalidGainDb { target_id, value } => {
                write!(
                    f,
                    "对象 {} 的分贝增益值无效（禁止 NaN 或正无穷）：{}",
                    target_id, value
                )
            }
            Self::InvalidConfig(msg) => write!(f, "VCA 规范配置无效：{}", msg),
            Self::CycleDetected { path } => {
                write!(f, "检测到 VCA 嵌套循环引用：{}", path.join(" -> "))
            }
            Self::NestingDepthExceeded {
                vca_id,
                depth,
                max_depth,
            } => write!(
                f,
                "VCA {} 的嵌套层级深度 {} 超出允许上限 {}",
                vca_id, depth, max_depth
            ),
            Self::InvalidAutomationRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "自动化写入时间区间无效：起始刻 {} 大于结束刻 {}",
                start_tick, end_tick
            ),
            Self::InvalidGroupDelta(delta) => {
                write!(f, "编组增益相对偏移量无效（禁止 NaN 或正无穷）：{}", delta)
            }
        }
    }
}

impl std::error::Error for VcaSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GainLimits {
    pub max_gain_db: f64,
    pub silence_floor_db: f64,
    pub max_nesting_depth: usize,
}

impl Default for GainLimits {
    fn default() -> Self {
        Self {
            max_gain_db: DEFAULT_MAX_GAIN_DB,
            silence_floor_db: DEFAULT_SILENCE_FLOOR_DB,
            max_nesting_depth: DEFAULT_MAX_NESTING_DEPTH,
        }
    }
}

impl GainLimits {
    pub fn validate(&self) -> Result<(), VcaSpecError> {
        if !self.max_gain_db.is_finite() || self.max_gain_db < 0.0 || self.max_gain_db > 48.0 {
            return Err(VcaSpecError::InvalidConfig(format!(
                "增益上限必须为有限值且位于 [0.0, 48.0] dB，当前值：{}",
                self.max_gain_db
            )));
        }
        if !self.silence_floor_db.is_finite() || self.silence_floor_db >= 0.0 {
            return Err(VcaSpecError::InvalidConfig(format!(
                "静音下限阈值必须为有限负数 dB，当前值：{}",
                self.silence_floor_db
            )));
        }
        if self.max_nesting_depth == 0 {
            return Err(VcaSpecError::InvalidConfig(
                "最大 VCA 嵌套层级必须大于等于 1".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MuteSoloPriorityPolicy {
    SelfMuteAlwaysWins,
    SoloOverridesVcaMute,
    VcaMuteAlwaysWins,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudibilityState {
    Audible,
    AudibleViaSolo,
    AudibleViaVcaSolo,
    AudibleViaSoloSafe,
    MutedBySelf,
    MutedByVca,
    MutedByGroup,
    MutedByOtherSolo,
}

impl AudibilityState {
    pub fn is_audible(self) -> bool {
        matches!(
            self,
            Self::Audible
                | Self::AudibleViaSolo
                | Self::AudibleViaVcaSolo
                | Self::AudibleViaSoloSafe
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Audible => "正常发声",
            Self::AudibleViaSolo => "轨道独奏发声",
            Self::AudibleViaVcaSolo => "VCA 独奏发声",
            Self::AudibleViaSoloSafe => "独奏保护发声",
            Self::MutedBySelf => "轨道自身静音",
            Self::MutedByVca => "VCA 级联静音",
            Self::MutedByGroup => "编组联动静音",
            Self::MutedByOtherSolo => "被其他独奏抑制",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpillOrderPolicy {
    TopologicalBreadthFirst,
    DepthFirstHierarchy,
    TrackOrderOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpillEntityKind {
    MasterVca,
    NestedVca,
    MemberTrack,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GroupLinkMode {
    RelativeDb,
    ScaledDb { ratio: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutomationWriteMode {
    Read,
    Touch,
    Latch,
    WriteAbsolute,
    TrimRelative,
    TrimTouch,
    TrimLatch,
}

impl AutomationWriteMode {
    pub fn is_trim_mode(self) -> bool {
        matches!(self, Self::TrimRelative | Self::TrimTouch | Self::TrimLatch)
    }

    pub fn is_touch_return_mode(self) -> bool {
        matches!(self, Self::Touch | Self::TrimTouch)
    }

    pub fn is_latch_mode(self) -> bool {
        matches!(self, Self::Latch | Self::TrimLatch)
    }
}

fn validate_gain_value(target_id: &str, value: f64) -> Result<f64, VcaSpecError> {
    if value.is_nan() || value == f64::INFINITY {
        return Err(VcaSpecError::InvalidGainDb {
            target_id: target_id.to_string(),
            value,
        });
    }
    Ok(value)
}

pub fn normalize_db(db: f64, limits: GainLimits) -> (f64, bool, bool) {
    if db.is_infinite() && db.is_sign_negative() {
        return (f64::NEG_INFINITY, false, true);
    }
    if db <= limits.silence_floor_db {
        return (f64::NEG_INFINITY, false, true);
    }
    if db > limits.max_gain_db {
        return (limits.max_gain_db, true, false);
    }
    (db, false, false)
}

pub fn sum_db_with_clamp(base_db: f64, deltas_db: &[f64], limits: GainLimits) -> (f64, bool, bool) {
    if (base_db.is_infinite() && base_db.is_sign_negative()) || base_db <= limits.silence_floor_db {
        return (f64::NEG_INFINITY, false, true);
    }
    let mut total = base_db;
    for &delta in deltas_db {
        if (delta.is_infinite() && delta.is_sign_negative()) || delta <= limits.silence_floor_db {
            return (f64::NEG_INFINITY, false, true);
        }
        total += delta;
    }
    normalize_db(total, limits)
}

pub fn db_to_linear(db: f64, silence_floor_db: f64) -> f64 {
    if db.is_nan() || (db.is_infinite() && db.is_sign_negative()) || db <= silence_floor_db {
        return 0.0;
    }
    10.0_f64.powf(db / 20.0)
}

pub fn linear_to_db(linear: f64, silence_floor_db: f64) -> f64 {
    if !linear.is_finite() || linear <= 0.0 {
        return f64::NEG_INFINITY;
    }
    let db = 20.0 * linear.log10();
    if db <= silence_floor_db {
        f64::NEG_INFINITY
    } else {
        db
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AutomationCurve {
    pub points: BTreeMap<u64, f64>,
}

impl AutomationCurve {
    pub fn new() -> Self {
        Self {
            points: BTreeMap::new(),
        }
    }

    pub fn set_point(
        &mut self,
        target_id: &str,
        tick: u64,
        value_db: f64,
    ) -> Result<(), VcaSpecError> {
        let valid = validate_gain_value(target_id, value_db)?;
        self.points.insert(tick, valid);
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn len(&self) -> usize {
        self.points.len()
    }

    pub fn evaluate_at(&self, tick: u64, fallback_db: f64) -> f64 {
        if self.points.is_empty() {
            return fallback_db;
        }
        if let Some(&exact) = self.points.get(&tick) {
            return exact;
        }
        let prev = self.points.range(..tick).next_back();
        let next = self.points.range((tick.saturating_add(1))..).next();
        match (prev, next) {
            (None, Some((_, &v))) => v,
            (Some((_, &v)), None) => v,
            (Some((&t0, &v0)), Some((&t1, &v1))) => {
                if v0.is_infinite() && v1.is_infinite() {
                    return f64::NEG_INFINITY;
                }
                if v0.is_infinite() {
                    return f64::NEG_INFINITY;
                }
                if v1.is_infinite() {
                    return v0;
                }
                if t1 <= t0 {
                    return v0;
                }
                let ratio = (tick - t0) as f64 / (t1 - t0) as f64;
                v0 + (v1 - v0) * ratio
            }
            (None, None) => fallback_db,
        }
    }

    pub fn overwrite_range(
        &mut self,
        target_id: &str,
        start_tick: u64,
        end_tick: u64,
        value_db: f64,
    ) -> Result<(), VcaSpecError> {
        if start_tick > end_tick {
            return Err(VcaSpecError::InvalidAutomationRange {
                start_tick,
                end_tick,
            });
        }
        let valid = validate_gain_value(target_id, value_db)?;
        let remove_ticks: Vec<u64> = self
            .points
            .range(start_tick..=end_tick)
            .map(|(&t, _)| t)
            .collect();
        for t in remove_ticks {
            self.points.remove(&t);
        }
        self.points.insert(start_tick, valid);
        self.points.insert(end_tick, valid);
        Ok(())
    }

    pub fn thin_redundant_points(&mut self, epsilon_db: f64) -> usize {
        if self.points.len() <= 2 || !epsilon_db.is_finite() || epsilon_db < 0.0 {
            return 0;
        }
        let entries: Vec<(u64, f64)> = self.points.iter().map(|(&t, &v)| (t, v)).collect();
        let mut kept: Vec<(u64, f64)> = Vec::with_capacity(entries.len());
        kept.push(entries[0]);
        for idx in 1..(entries.len() - 1) {
            let (t_prev, v_prev) = kept[kept.len() - 1];
            let (t_cur, v_cur) = entries[idx];
            let (t_next, v_next) = entries[idx + 1];
            if v_prev.is_infinite() || v_cur.is_infinite() || v_next.is_infinite() {
                if !(v_prev.is_infinite() && v_cur.is_infinite() && v_next.is_infinite()) {
                    kept.push((t_cur, v_cur));
                }
                continue;
            }
            let span = (t_next - t_prev) as f64;
            if span <= 0.0 {
                kept.push((t_cur, v_cur));
                continue;
            }
            let ratio = (t_cur - t_prev) as f64 / span;
            let interp = v_prev + (v_next - v_prev) * ratio;
            if (v_cur - interp).abs() > epsilon_db {
                kept.push((t_cur, v_cur));
            }
        }
        kept.push(entries[entries.len() - 1]);
        let removed = entries.len().saturating_sub(kept.len());
        self.points = kept.into_iter().collect();
        removed
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrimWriteSession {
    pub mode: AutomationWriteMode,
    pub fader_touched: bool,
    pub current_trim_db: f64,
    pub active_value_db: f64,
    pub return_time_ticks: u64,
    pub active_since_tick: Option<u64>,
    pub latched: bool,
    pub trim_lane: AutomationCurve,
}

impl Default for TrimWriteSession {
    fn default() -> Self {
        Self {
            mode: AutomationWriteMode::Read,
            fader_touched: false,
            current_trim_db: 0.0,
            active_value_db: 0.0,
            return_time_ticks: DEFAULT_RETURN_TIME_TICKS,
            active_since_tick: None,
            latched: false,
            trim_lane: AutomationCurve::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VcaMasterNode {
    pub id: String,
    pub label: String,
    pub fader_db: f64,
    pub muted: bool,
    pub soloed: bool,
    pub parent_vcas: BTreeSet<String>,
    pub automation: AutomationCurve,
    pub trim_session: TrimWriteSession,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MemberTrackNode {
    pub id: String,
    pub label: String,
    pub console_order: u32,
    pub base_fader_db: f64,
    pub muted: bool,
    pub soloed: bool,
    pub solo_safe: bool,
    pub assigned_vcas: BTreeSet<String>,
    pub automation: AutomationCurve,
    pub trim_session: TrimWriteSession,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkGroupNode {
    pub id: String,
    pub label: String,
    pub mode: GroupLinkMode,
    pub enabled: bool,
    pub link_gain: bool,
    pub link_mute: bool,
    pub link_solo: bool,
    pub member_tracks: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvaluatedTrackState {
    pub track_id: String,
    pub base_fader_db: f64,
    pub vca_contribution_db: f64,
    pub trim_offset_db: f64,
    pub unclamped_db: f64,
    pub effective_gain_db: f64,
    pub effective_linear_gain: f64,
    pub clamped_high: bool,
    pub silenced_by_neg_inf: bool,
    pub audibility: AudibilityState,
    pub contributing_vcas: Vec<String>,
    pub max_vca_depth: usize,
    pub diamond_converged: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpillSlot {
    pub slot_index: usize,
    pub entity_id: String,
    pub label: String,
    pub kind: SpillEntityKind,
    pub depth: usize,
    pub parent_vca_id: Option<String>,
    pub effective_gain_db: f64,
    pub audibility: AudibilityState,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VcaSpillView {
    pub root_vca_id: String,
    pub order_policy: SpillOrderPolicy,
    pub include_nested_vcas: bool,
    pub include_master_anchor: bool,
    pub hide_muted_members: bool,
    pub slots: Vec<SpillSlot>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackCoalesceResult {
    pub track_id: String,
    pub merged_point_count: usize,
    pub thinned_point_count: usize,
    pub clamped_high_points: usize,
    pub neg_inf_points: usize,
    pub max_abs_delta_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoalesceReport {
    pub source_vca_id: String,
    pub affected_tracks: Vec<TrackCoalesceResult>,
    pub vca_reset_to_unity: bool,
    pub trim_lanes_cleared: usize,
    pub unity_invariance_verified: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VcaDiagnosticsSummary {
    pub vca_count: usize,
    pub track_count: usize,
    pub group_count: usize,
    pub max_nesting_depth: usize,
    pub diamond_converged_track_count: usize,
    pub clamped_high_track_count: usize,
    pub neg_inf_silenced_track_count: usize,
    pub audible_track_count: usize,
    pub muted_track_count: usize,
    pub active_trim_session_count: usize,
    pub messages: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VcaSystemSnapshot {
    pub topological_vca_order: Vec<String>,
    pub tracks: BTreeMap<String, EvaluatedTrackState>,
    pub active_spill: Option<VcaSpillView>,
    pub diagnostics: VcaDiagnosticsSummary,
    pub state_hash: u64,
}

#[derive(Debug, Clone)]
pub struct VcaSpillGroupTrimEngine {
    limits: GainLimits,
    priority_policy: MuteSoloPriorityPolicy,
    vcas: BTreeMap<String, VcaMasterNode>,
    tracks: BTreeMap<String, MemberTrackNode>,
    groups: BTreeMap<String, LinkGroupNode>,
    active_spill: Option<VcaSpillView>,
}

impl VcaSpillGroupTrimEngine {
    pub fn new(
        limits: GainLimits,
        priority_policy: MuteSoloPriorityPolicy,
    ) -> Result<Self, VcaSpecError> {
        limits.validate()?;
        Ok(Self {
            limits,
            priority_policy,
            vcas: BTreeMap::new(),
            tracks: BTreeMap::new(),
            groups: BTreeMap::new(),
            active_spill: None,
        })
    }

    pub fn limits(&self) -> GainLimits {
        self.limits
    }

    pub fn priority_policy(&self) -> MuteSoloPriorityPolicy {
        self.priority_policy
    }

    pub fn set_priority_policy(&mut self, policy: MuteSoloPriorityPolicy) {
        self.priority_policy = policy;
    }

    pub fn add_vca(
        &mut self,
        id: impl Into<String>,
        label: impl Into<String>,
        fader_db: f64,
    ) -> Result<(), VcaSpecError> {
        let id = id.into();
        if id.trim().is_empty() {
            return Err(VcaSpecError::EmptyId("VCA 编组"));
        }
        if self.vcas.contains_key(&id) {
            return Err(VcaSpecError::DuplicateVcaId(id));
        }
        let valid = validate_gain_value(&id, fader_db)?;
        let (clamped, _, _) = normalize_db(valid, self.limits);
        self.vcas.insert(
            id.clone(),
            VcaMasterNode {
                id,
                label: label.into(),
                fader_db: clamped,
                muted: false,
                soloed: false,
                parent_vcas: BTreeSet::new(),
                automation: AutomationCurve::new(),
                trim_session: TrimWriteSession::default(),
            },
        );
        Ok(())
    }

    pub fn add_track(
        &mut self,
        id: impl Into<String>,
        label: impl Into<String>,
        console_order: u32,
        base_fader_db: f64,
    ) -> Result<(), VcaSpecError> {
        let id = id.into();
        if id.trim().is_empty() {
            return Err(VcaSpecError::EmptyId("成员轨道"));
        }
        if self.tracks.contains_key(&id) {
            return Err(VcaSpecError::DuplicateTrackId(id));
        }
        let valid = validate_gain_value(&id, base_fader_db)?;
        let (clamped, _, _) = normalize_db(valid, self.limits);
        self.tracks.insert(
            id.clone(),
            MemberTrackNode {
                id,
                label: label.into(),
                console_order,
                base_fader_db: clamped,
                muted: false,
                soloed: false,
                solo_safe: false,
                assigned_vcas: BTreeSet::new(),
                automation: AutomationCurve::new(),
                trim_session: TrimWriteSession::default(),
            },
        );
        Ok(())
    }

    pub fn add_link_group(
        &mut self,
        id: impl Into<String>,
        label: impl Into<String>,
        mode: GroupLinkMode,
        link_gain: bool,
        link_mute: bool,
        link_solo: bool,
        member_tracks: BTreeSet<String>,
    ) -> Result<(), VcaSpecError> {
        let id = id.into();
        if id.trim().is_empty() {
            return Err(VcaSpecError::EmptyId("联动编组"));
        }
        if self.groups.contains_key(&id) {
            return Err(VcaSpecError::DuplicateGroupId(id));
        }
        if let GroupLinkMode::ScaledDb { ratio } = mode {
            if !ratio.is_finite() || ratio <= 0.0 || ratio > 4.0 {
                return Err(VcaSpecError::InvalidConfig(format!(
                    "编组缩放比例必须位于 (0.0, 4.0] 区间，当前值：{}",
                    ratio
                )));
            }
        }
        for track_id in &member_tracks {
            if !self.tracks.contains_key(track_id) {
                return Err(VcaSpecError::TrackNotFound(track_id.clone()));
            }
        }
        self.groups.insert(
            id.clone(),
            LinkGroupNode {
                id,
                label: label.into(),
                mode,
                enabled: true,
                link_gain,
                link_mute,
                link_solo,
                member_tracks,
            },
        );
        Ok(())
    }

    pub fn assign_vca_parent(
        &mut self,
        child_vca_id: &str,
        parent_vca_id: &str,
    ) -> Result<(), VcaSpecError> {
        if !self.vcas.contains_key(child_vca_id) {
            return Err(VcaSpecError::VcaNotFound(child_vca_id.to_string()));
        }
        if !self.vcas.contains_key(parent_vca_id) {
            return Err(VcaSpecError::VcaNotFound(parent_vca_id.to_string()));
        }
        if child_vca_id == parent_vca_id {
            return Err(VcaSpecError::CycleDetected {
                path: vec![child_vca_id.to_string(), parent_vca_id.to_string()],
            });
        }
        let inserted = match self.vcas.get_mut(child_vca_id) {
            Some(node) => node.parent_vcas.insert(parent_vca_id.to_string()),
            None => return Err(VcaSpecError::VcaNotFound(child_vca_id.to_string())),
        };
        if let Err(err) = self.validate_dag() {
            if inserted {
                if let Some(node) = self.vcas.get_mut(child_vca_id) {
                    node.parent_vcas.remove(parent_vca_id);
                }
            }
            return Err(err);
        }
        Ok(())
    }

    pub fn assign_track_to_vca(
        &mut self,
        track_id: &str,
        vca_id: &str,
    ) -> Result<(), VcaSpecError> {
        if !self.vcas.contains_key(vca_id) {
            return Err(VcaSpecError::VcaNotFound(vca_id.to_string()));
        }
        let track = self
            .tracks
            .get_mut(track_id)
            .ok_or_else(|| VcaSpecError::TrackNotFound(track_id.to_string()))?;
        track.assigned_vcas.insert(vca_id.to_string());
        Ok(())
    }

    pub fn set_vca_fader_db(&mut self, vca_id: &str, fader_db: f64) -> Result<f64, VcaSpecError> {
        let valid = validate_gain_value(vca_id, fader_db)?;
        let (clamped, _, _) = normalize_db(valid, self.limits);
        let vca = self
            .vcas
            .get_mut(vca_id)
            .ok_or_else(|| VcaSpecError::VcaNotFound(vca_id.to_string()))?;
        vca.fader_db = clamped;
        Ok(clamped)
    }

    pub fn set_track_base_fader_db(
        &mut self,
        track_id: &str,
        base_fader_db: f64,
    ) -> Result<f64, VcaSpecError> {
        let valid = validate_gain_value(track_id, base_fader_db)?;
        let (clamped, _, _) = normalize_db(valid, self.limits);
        let track = self
            .tracks
            .get_mut(track_id)
            .ok_or_else(|| VcaSpecError::TrackNotFound(track_id.to_string()))?;
        track.base_fader_db = clamped;
        Ok(clamped)
    }

    pub fn set_vca_mute(&mut self, vca_id: &str, muted: bool) -> Result<(), VcaSpecError> {
        let vca = self
            .vcas
            .get_mut(vca_id)
            .ok_or_else(|| VcaSpecError::VcaNotFound(vca_id.to_string()))?;
        vca.muted = muted;
        Ok(())
    }

    pub fn set_vca_solo(&mut self, vca_id: &str, soloed: bool) -> Result<(), VcaSpecError> {
        let vca = self
            .vcas
            .get_mut(vca_id)
            .ok_or_else(|| VcaSpecError::VcaNotFound(vca_id.to_string()))?;
        vca.soloed = soloed;
        Ok(())
    }

    pub fn set_track_mute(&mut self, track_id: &str, muted: bool) -> Result<(), VcaSpecError> {
        let track = self
            .tracks
            .get_mut(track_id)
            .ok_or_else(|| VcaSpecError::TrackNotFound(track_id.to_string()))?;
        track.muted = muted;
        Ok(())
    }

    pub fn set_track_solo(&mut self, track_id: &str, soloed: bool) -> Result<(), VcaSpecError> {
        let track = self
            .tracks
            .get_mut(track_id)
            .ok_or_else(|| VcaSpecError::TrackNotFound(track_id.to_string()))?;
        track.soloed = soloed;
        Ok(())
    }

    pub fn set_track_solo_safe(
        &mut self,
        track_id: &str,
        solo_safe: bool,
    ) -> Result<(), VcaSpecError> {
        let track = self
            .tracks
            .get_mut(track_id)
            .ok_or_else(|| VcaSpecError::TrackNotFound(track_id.to_string()))?;
        track.solo_safe = solo_safe;
        Ok(())
    }

    pub fn set_group_enabled(&mut self, group_id: &str, enabled: bool) -> Result<(), VcaSpecError> {
        let group = self
            .groups
            .get_mut(group_id)
            .ok_or_else(|| VcaSpecError::GroupNotFound(group_id.to_string()))?;
        group.enabled = enabled;
        Ok(())
    }

    pub fn apply_group_gain_delta(
        &mut self,
        group_id: &str,
        delta_db: f64,
    ) -> Result<BTreeMap<String, f64>, VcaSpecError> {
        if delta_db.is_nan() || delta_db == f64::INFINITY {
            return Err(VcaSpecError::InvalidGroupDelta(delta_db));
        }
        let group = self
            .groups
            .get(group_id)
            .ok_or_else(|| VcaSpecError::GroupNotFound(group_id.to_string()))?
            .clone();
        let mut updated = BTreeMap::new();
        if !group.enabled || !group.link_gain {
            return Ok(updated);
        }
        let applied_delta = match group.mode {
            GroupLinkMode::RelativeDb => delta_db,
            GroupLinkMode::ScaledDb { ratio } => {
                if delta_db.is_infinite() {
                    f64::NEG_INFINITY
                } else {
                    delta_db * ratio
                }
            }
        };
        for track_id in &group.member_tracks {
            let track = self
                .tracks
                .get_mut(track_id)
                .ok_or_else(|| VcaSpecError::TrackNotFound(track_id.clone()))?;
            let (next_db, _, _) =
                sum_db_with_clamp(track.base_fader_db, &[applied_delta], self.limits);
            track.base_fader_db = next_db;
            updated.insert(track_id.clone(), next_db);
        }
        Ok(updated)
    }

    pub fn apply_group_mute(&mut self, group_id: &str, muted: bool) -> Result<usize, VcaSpecError> {
        let group = self
            .groups
            .get(group_id)
            .ok_or_else(|| VcaSpecError::GroupNotFound(group_id.to_string()))?
            .clone();
        if !group.enabled || !group.link_mute {
            return Ok(0);
        }
        let mut count = 0usize;
        for track_id in &group.member_tracks {
            let track = self
                .tracks
                .get_mut(track_id)
                .ok_or_else(|| VcaSpecError::TrackNotFound(track_id.clone()))?;
            track.muted = muted;
            count += 1;
        }
        Ok(count)
    }

    pub fn apply_group_solo(
        &mut self,
        group_id: &str,
        soloed: bool,
    ) -> Result<usize, VcaSpecError> {
        let group = self
            .groups
            .get(group_id)
            .ok_or_else(|| VcaSpecError::GroupNotFound(group_id.to_string()))?
            .clone();
        if !group.enabled || !group.link_solo {
            return Ok(0);
        }
        let mut count = 0usize;
        for track_id in &group.member_tracks {
            let track = self
                .tracks
                .get_mut(track_id)
                .ok_or_else(|| VcaSpecError::TrackNotFound(track_id.clone()))?;
            track.soloed = soloed;
            count += 1;
        }
        Ok(count)
    }

    pub fn validate_dag(&self) -> Result<Vec<String>, VcaSpecError> {
        for vca in self.vcas.values() {
            for parent_id in &vca.parent_vcas {
                if !self.vcas.contains_key(parent_id) {
                    return Err(VcaSpecError::VcaNotFound(parent_id.clone()));
                }
            }
        }
        let mut color: BTreeMap<String, u8> = BTreeMap::new();
        let mut stack_path: Vec<String> = Vec::new();
        for vca_id in self.vcas.keys() {
            if color.get(vca_id).copied().unwrap_or(0) == 0 {
                self.dfs_detect_cycle(vca_id, &mut color, &mut stack_path)?;
            }
        }

        let mut indegree: BTreeMap<String, usize> = BTreeMap::new();
        let mut children_map: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (id, vca) in &self.vcas {
            indegree.insert(id.clone(), vca.parent_vcas.len());
            for parent in &vca.parent_vcas {
                children_map
                    .entry(parent.clone())
                    .or_default()
                    .insert(id.clone());
            }
        }

        let mut ready: BTreeSet<String> = indegree
            .iter()
            .filter_map(|(id, &deg)| if deg == 0 { Some(id.clone()) } else { None })
            .collect();
        let mut topo_order: Vec<String> = Vec::with_capacity(self.vcas.len());
        let mut depth_map: BTreeMap<String, usize> = BTreeMap::new();

        while let Some(current) = ready.pop_first() {
            let cur_depth = depth_map.get(&current).copied().unwrap_or(1);
            if cur_depth > self.limits.max_nesting_depth {
                return Err(VcaSpecError::NestingDepthExceeded {
                    vca_id: current,
                    depth: cur_depth,
                    max_depth: self.limits.max_nesting_depth,
                });
            }
            topo_order.push(current.clone());
            if let Some(children) = children_map.get(&current) {
                for child in children {
                    let next_depth = cur_depth.saturating_add(1);
                    let entry = depth_map.entry(child.clone()).or_insert(1);
                    if next_depth > *entry {
                        *entry = next_depth;
                    }
                    if let Some(deg) = indegree.get_mut(child) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            ready.insert(child.clone());
                        }
                    }
                }
            }
        }

        if topo_order.len() != self.vcas.len() {
            let leftover: Vec<String> = self
                .vcas
                .keys()
                .filter(|id| !topo_order.contains(id))
                .cloned()
                .collect();
            return Err(VcaSpecError::CycleDetected { path: leftover });
        }

        Ok(topo_order)
    }

    fn dfs_detect_cycle(
        &self,
        current: &str,
        color: &mut BTreeMap<String, u8>,
        path: &mut Vec<String>,
    ) -> Result<(), VcaSpecError> {
        color.insert(current.to_string(), 1);
        path.push(current.to_string());
        if let Some(vca) = self.vcas.get(current) {
            for parent_id in &vca.parent_vcas {
                match color.get(parent_id).copied().unwrap_or(0) {
                    1 => {
                        let start_idx = path.iter().position(|p| p == parent_id).unwrap_or(0);
                        let mut cycle = path[start_idx..].to_vec();
                        cycle.push(parent_id.clone());
                        return Err(VcaSpecError::CycleDetected { path: cycle });
                    }
                    0 => {
                        self.dfs_detect_cycle(parent_id, color, path)?;
                    }
                    _ => {}
                }
            }
        }
        path.pop();
        color.insert(current.to_string(), 2);
        Ok(())
    }

    fn collect_track_ancestors(
        &self,
        track: &MemberTrackNode,
    ) -> Result<(BTreeSet<String>, usize, bool), VcaSpecError> {
        let mut visited: BTreeSet<String> = BTreeSet::new();
        let mut diamond = false;
        let mut max_depth = 0usize;
        let mut frontier: Vec<(String, usize)> = Vec::new();
        for vca_id in &track.assigned_vcas {
            if !self.vcas.contains_key(vca_id) {
                return Err(VcaSpecError::VcaNotFound(vca_id.clone()));
            }
            frontier.push((vca_id.clone(), 1));
        }
        while let Some((vca_id, depth)) = frontier.pop() {
            if depth > max_depth {
                max_depth = depth;
            }
            if !visited.insert(vca_id.clone()) {
                diamond = true;
                continue;
            }
            if let Some(vca) = self.vcas.get(&vca_id) {
                for parent_id in &vca.parent_vcas {
                    frontier.push((parent_id.clone(), depth.saturating_add(1)));
                }
            }
        }
        Ok((visited, max_depth, diamond))
    }

    fn any_solo_active(&self) -> bool {
        self.tracks.values().any(|t| t.soloed) || self.vcas.values().any(|v| v.soloed)
    }

    fn is_track_muted_by_group(&self, track_id: &str) -> bool {
        for group in self.groups.values() {
            if group.enabled && group.link_mute && group.member_tracks.contains(track_id) {
                let any_other_muted = group.member_tracks.iter().any(|other_id| {
                    other_id != track_id
                        && self.tracks.get(other_id).map(|t| t.muted).unwrap_or(false)
                });
                if any_other_muted {
                    return true;
                }
            }
        }
        false
    }

    pub fn evaluate_track(&self, track_id: &str) -> Result<EvaluatedTrackState, VcaSpecError> {
        let _ = self.validate_dag()?;
        let track = self
            .tracks
            .get(track_id)
            .ok_or_else(|| VcaSpecError::TrackNotFound(track_id.to_string()))?;
        let (ancestors, max_vca_depth, diamond_converged) = self.collect_track_ancestors(track)?;

        let mut vca_deltas: Vec<f64> = Vec::with_capacity(ancestors.len() + 1);
        let mut vca_sum_db = 0.0;
        let mut vca_neg_inf = false;
        let mut vca_muted = false;
        let mut vca_soloed = false;

        for vca_id in &ancestors {
            if let Some(vca) = self.vcas.get(vca_id) {
                if vca.muted {
                    vca_muted = true;
                }
                if vca.soloed {
                    vca_soloed = true;
                }
                let effective_vca_db =
                    if vca.fader_db.is_infinite() || vca.fader_db <= self.limits.silence_floor_db {
                        f64::NEG_INFINITY
                    } else {
                        vca.fader_db + vca.trim_session.current_trim_db
                    };
                vca_deltas.push(effective_vca_db);
                if effective_vca_db.is_infinite()
                    || effective_vca_db <= self.limits.silence_floor_db
                {
                    vca_neg_inf = true;
                } else {
                    vca_sum_db += effective_vca_db;
                }
            }
        }

        let vca_contribution_db = if vca_neg_inf {
            f64::NEG_INFINITY
        } else {
            vca_sum_db
        };

        let trim_offset_db = track.trim_session.current_trim_db;
        vca_deltas.push(trim_offset_db);

        let unclamped_db = if track.base_fader_db.is_infinite()
            || vca_contribution_db.is_infinite()
            || trim_offset_db.is_infinite()
        {
            f64::NEG_INFINITY
        } else {
            track.base_fader_db + vca_contribution_db + trim_offset_db
        };

        let (effective_gain_db, clamped_high, silenced_by_neg_inf) =
            sum_db_with_clamp(track.base_fader_db, &vca_deltas, self.limits);

        let any_solo = self.any_solo_active();
        let group_muted = self.is_track_muted_by_group(track_id);
        let audibility = self.resolve_audibility(
            track.muted,
            track.soloed,
            track.solo_safe,
            vca_muted,
            vca_soloed,
            group_muted,
            any_solo,
        );

        let effective_linear_gain = if audibility.is_audible() {
            db_to_linear(effective_gain_db, self.limits.silence_floor_db)
        } else {
            0.0
        };

        Ok(EvaluatedTrackState {
            track_id: track.id.clone(),
            base_fader_db: track.base_fader_db,
            vca_contribution_db,
            trim_offset_db,
            unclamped_db,
            effective_gain_db,
            effective_linear_gain,
            clamped_high,
            silenced_by_neg_inf,
            audibility,
            contributing_vcas: ancestors.into_iter().collect(),
            max_vca_depth,
            diamond_converged,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn resolve_audibility(
        &self,
        track_muted: bool,
        track_soloed: bool,
        track_solo_safe: bool,
        vca_muted: bool,
        vca_soloed: bool,
        group_muted: bool,
        any_solo_in_mixer: bool,
    ) -> AudibilityState {
        match self.priority_policy {
            MuteSoloPriorityPolicy::SelfMuteAlwaysWins => {
                if track_muted {
                    return AudibilityState::MutedBySelf;
                }
                if any_solo_in_mixer {
                    if track_soloed {
                        return if vca_muted {
                            AudibilityState::MutedByVca
                        } else {
                            AudibilityState::AudibleViaSolo
                        };
                    }
                    if vca_soloed {
                        return if vca_muted {
                            AudibilityState::MutedByVca
                        } else {
                            AudibilityState::AudibleViaVcaSolo
                        };
                    }
                    if track_solo_safe {
                        return if vca_muted {
                            AudibilityState::MutedByVca
                        } else {
                            AudibilityState::AudibleViaSoloSafe
                        };
                    }
                    return AudibilityState::MutedByOtherSolo;
                }
                if vca_muted {
                    return AudibilityState::MutedByVca;
                }
                if group_muted {
                    return AudibilityState::MutedByGroup;
                }
                AudibilityState::Audible
            }
            MuteSoloPriorityPolicy::SoloOverridesVcaMute => {
                if track_muted {
                    return AudibilityState::MutedBySelf;
                }
                if any_solo_in_mixer {
                    if track_soloed {
                        return AudibilityState::AudibleViaSolo;
                    }
                    if vca_soloed {
                        return AudibilityState::AudibleViaVcaSolo;
                    }
                    if track_solo_safe {
                        return AudibilityState::AudibleViaSoloSafe;
                    }
                    return AudibilityState::MutedByOtherSolo;
                }
                if vca_muted {
                    return AudibilityState::MutedByVca;
                }
                if group_muted {
                    return AudibilityState::MutedByGroup;
                }
                AudibilityState::Audible
            }
            MuteSoloPriorityPolicy::VcaMuteAlwaysWins => {
                if vca_muted {
                    return AudibilityState::MutedByVca;
                }
                if track_muted {
                    return AudibilityState::MutedBySelf;
                }
                if any_solo_in_mixer {
                    if track_soloed {
                        return AudibilityState::AudibleViaSolo;
                    }
                    if vca_soloed {
                        return AudibilityState::AudibleViaVcaSolo;
                    }
                    if track_solo_safe {
                        return AudibilityState::AudibleViaSoloSafe;
                    }
                    return AudibilityState::MutedByOtherSolo;
                }
                if group_muted {
                    return AudibilityState::MutedByGroup;
                }
                AudibilityState::Audible
            }
        }
    }

    pub fn build_spill_view(
        &self,
        root_vca_id: &str,
        order_policy: SpillOrderPolicy,
        include_nested_vcas: bool,
        include_master_anchor: bool,
        hide_muted_members: bool,
    ) -> Result<VcaSpillView, VcaSpecError> {
        let _ = self.validate_dag()?;
        let root_vca = self
            .vcas
            .get(root_vca_id)
            .ok_or_else(|| VcaSpecError::VcaNotFound(root_vca_id.to_string()))?;

        let mut children_vcas: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (id, vca) in &self.vcas {
            for parent in &vca.parent_vcas {
                children_vcas
                    .entry(parent.clone())
                    .or_default()
                    .push(id.clone());
            }
        }

        let mut direct_tracks_by_vca: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for track in self.tracks.values() {
            for vca_id in &track.assigned_vcas {
                direct_tracks_by_vca
                    .entry(vca_id.clone())
                    .or_default()
                    .push(track.id.clone());
            }
        }
        for track_list in direct_tracks_by_vca.values_mut() {
            track_list.sort_by(|a, b| {
                let oa = self.tracks.get(a).map(|t| t.console_order).unwrap_or(0);
                let ob = self.tracks.get(b).map(|t| t.console_order).unwrap_or(0);
                oa.cmp(&ob).then_with(|| a.cmp(b))
            });
        }

        let mut slots: Vec<SpillSlot> = Vec::new();
        let mut emitted_vcas: BTreeSet<String> = BTreeSet::new();
        let mut emitted_tracks: BTreeSet<String> = BTreeSet::new();

        if include_master_anchor {
            emitted_vcas.insert(root_vca.id.clone());
            slots.push(SpillSlot {
                slot_index: 0,
                entity_id: root_vca.id.clone(),
                label: root_vca.label.clone(),
                kind: SpillEntityKind::MasterVca,
                depth: 0,
                parent_vca_id: None,
                effective_gain_db: root_vca.fader_db,
                audibility: if root_vca.muted {
                    AudibilityState::MutedByVca
                } else if root_vca.soloed {
                    AudibilityState::AudibleViaVcaSolo
                } else {
                    AudibilityState::Audible
                },
            });
        }

        match order_policy {
            SpillOrderPolicy::TopologicalBreadthFirst => {
                let mut queue: Vec<(String, usize, Option<String>)> =
                    vec![(root_vca_id.to_string(), 0, None)];
                let mut cursor = 0usize;
                let mut visited_vca: BTreeSet<String> = BTreeSet::new();
                visited_vca.insert(root_vca_id.to_string());

                while cursor < queue.len() {
                    let (cur_vca_id, depth, parent_id) = queue[cursor].clone();
                    cursor += 1;
                    if depth > 0 && include_nested_vcas && emitted_vcas.insert(cur_vca_id.clone()) {
                        if let Some(vca) = self.vcas.get(&cur_vca_id) {
                            slots.push(SpillSlot {
                                slot_index: 0,
                                entity_id: vca.id.clone(),
                                label: vca.label.clone(),
                                kind: SpillEntityKind::NestedVca,
                                depth,
                                parent_vca_id: parent_id.clone(),
                                effective_gain_db: vca.fader_db,
                                audibility: if vca.muted {
                                    AudibilityState::MutedByVca
                                } else if vca.soloed {
                                    AudibilityState::AudibleViaVcaSolo
                                } else {
                                    AudibilityState::Audible
                                },
                            });
                        }
                    }
                    if let Some(tlist) = direct_tracks_by_vca.get(&cur_vca_id) {
                        for track_id in tlist {
                            if emitted_tracks.insert(track_id.clone()) {
                                let eval = self.evaluate_track(track_id)?;
                                if hide_muted_members && !eval.audibility.is_audible() {
                                    continue;
                                }
                                let label = self
                                    .tracks
                                    .get(track_id)
                                    .map(|t| t.label.clone())
                                    .unwrap_or_default();
                                slots.push(SpillSlot {
                                    slot_index: 0,
                                    entity_id: track_id.clone(),
                                    label,
                                    kind: SpillEntityKind::MemberTrack,
                                    depth: depth.saturating_add(1),
                                    parent_vca_id: Some(cur_vca_id.clone()),
                                    effective_gain_db: eval.effective_gain_db,
                                    audibility: eval.audibility,
                                });
                            }
                        }
                    }
                    if let Some(children) = children_vcas.get(&cur_vca_id) {
                        for child_id in children {
                            if visited_vca.insert(child_id.clone()) {
                                queue.push((
                                    child_id.clone(),
                                    depth.saturating_add(1),
                                    Some(cur_vca_id.clone()),
                                ));
                            }
                        }
                    }
                }
            }
            SpillOrderPolicy::DepthFirstHierarchy => {
                let mut stack: Vec<(String, usize, Option<String>)> =
                    vec![(root_vca_id.to_string(), 0, None)];
                let mut visited_vca: BTreeSet<String> = BTreeSet::new();
                while let Some((cur_vca_id, depth, parent_id)) = stack.pop() {
                    if !visited_vca.insert(cur_vca_id.clone()) {
                        continue;
                    }
                    if depth > 0 && include_nested_vcas && emitted_vcas.insert(cur_vca_id.clone()) {
                        if let Some(vca) = self.vcas.get(&cur_vca_id) {
                            slots.push(SpillSlot {
                                slot_index: 0,
                                entity_id: vca.id.clone(),
                                label: vca.label.clone(),
                                kind: SpillEntityKind::NestedVca,
                                depth,
                                parent_vca_id: parent_id.clone(),
                                effective_gain_db: vca.fader_db,
                                audibility: if vca.muted {
                                    AudibilityState::MutedByVca
                                } else if vca.soloed {
                                    AudibilityState::AudibleViaVcaSolo
                                } else {
                                    AudibilityState::Audible
                                },
                            });
                        }
                    }
                    if let Some(tlist) = direct_tracks_by_vca.get(&cur_vca_id) {
                        for track_id in tlist {
                            if emitted_tracks.insert(track_id.clone()) {
                                let eval = self.evaluate_track(track_id)?;
                                if hide_muted_members && !eval.audibility.is_audible() {
                                    continue;
                                }
                                let label = self
                                    .tracks
                                    .get(track_id)
                                    .map(|t| t.label.clone())
                                    .unwrap_or_default();
                                slots.push(SpillSlot {
                                    slot_index: 0,
                                    entity_id: track_id.clone(),
                                    label,
                                    kind: SpillEntityKind::MemberTrack,
                                    depth: depth.saturating_add(1),
                                    parent_vca_id: Some(cur_vca_id.clone()),
                                    effective_gain_db: eval.effective_gain_db,
                                    audibility: eval.audibility,
                                });
                            }
                        }
                    }
                    if let Some(children) = children_vcas.get(&cur_vca_id) {
                        for child_id in children.iter().rev() {
                            stack.push((
                                child_id.clone(),
                                depth.saturating_add(1),
                                Some(cur_vca_id.clone()),
                            ));
                        }
                    }
                }
            }
            SpillOrderPolicy::TrackOrderOnly => {
                let mut descendant_vcas: BTreeSet<String> = BTreeSet::new();
                let mut stack: Vec<String> = vec![root_vca_id.to_string()];
                while let Some(cur) = stack.pop() {
                    if descendant_vcas.insert(cur.clone()) {
                        if let Some(children) = children_vcas.get(&cur) {
                            for child in children {
                                stack.push(child.clone());
                            }
                        }
                    }
                }
                let mut matching_tracks: Vec<&MemberTrackNode> = self
                    .tracks
                    .values()
                    .filter(|t| t.assigned_vcas.iter().any(|v| descendant_vcas.contains(v)))
                    .collect();
                matching_tracks.sort_by(|a, b| {
                    a.console_order
                        .cmp(&b.console_order)
                        .then_with(|| a.id.cmp(&b.id))
                });
                for track in matching_tracks {
                    let eval = self.evaluate_track(&track.id)?;
                    if hide_muted_members && !eval.audibility.is_audible() {
                        continue;
                    }
                    slots.push(SpillSlot {
                        slot_index: 0,
                        entity_id: track.id.clone(),
                        label: track.label.clone(),
                        kind: SpillEntityKind::MemberTrack,
                        depth: eval.max_vca_depth,
                        parent_vca_id: track.assigned_vcas.iter().next().cloned(),
                        effective_gain_db: eval.effective_gain_db,
                        audibility: eval.audibility,
                    });
                }
            }
        }

        for (idx, slot) in slots.iter_mut().enumerate() {
            slot.slot_index = idx;
        }

        Ok(VcaSpillView {
            root_vca_id: root_vca_id.to_string(),
            order_policy,
            include_nested_vcas,
            include_master_anchor,
            hide_muted_members,
            slots,
        })
    }

    pub fn activate_spill(
        &mut self,
        root_vca_id: &str,
        order_policy: SpillOrderPolicy,
        include_nested_vcas: bool,
        include_master_anchor: bool,
        hide_muted_members: bool,
    ) -> Result<VcaSpillView, VcaSpecError> {
        let view = self.build_spill_view(
            root_vca_id,
            order_policy,
            include_nested_vcas,
            include_master_anchor,
            hide_muted_members,
        )?;
        self.active_spill = Some(view.clone());
        Ok(view)
    }

    pub fn clear_spill(&mut self) {
        self.active_spill = None;
    }

    pub fn set_vca_automation_point(
        &mut self,
        vca_id: &str,
        tick: u64,
        value_db: f64,
    ) -> Result<(), VcaSpecError> {
        let valid = validate_gain_value(vca_id, value_db)?;
        let (clamped, _, _) = normalize_db(valid, self.limits);
        let vca = self
            .vcas
            .get_mut(vca_id)
            .ok_or_else(|| VcaSpecError::VcaNotFound(vca_id.to_string()))?;
        vca.automation.set_point(vca_id, tick, clamped)
    }

    pub fn set_track_automation_point(
        &mut self,
        track_id: &str,
        tick: u64,
        value_db: f64,
    ) -> Result<(), VcaSpecError> {
        let valid = validate_gain_value(track_id, value_db)?;
        let (clamped, _, _) = normalize_db(valid, self.limits);
        let track = self
            .tracks
            .get_mut(track_id)
            .ok_or_else(|| VcaSpecError::TrackNotFound(track_id.to_string()))?;
        track.automation.set_point(track_id, tick, clamped)
    }

    pub fn set_track_return_time_ticks(
        &mut self,
        track_id: &str,
        return_time_ticks: u64,
    ) -> Result<(), VcaSpecError> {
        let track = self
            .tracks
            .get_mut(track_id)
            .ok_or_else(|| VcaSpecError::TrackNotFound(track_id.to_string()))?;
        track.trim_session.return_time_ticks = return_time_ticks;
        Ok(())
    }

    pub fn set_track_write_mode(
        &mut self,
        track_id: &str,
        new_mode: AutomationWriteMode,
        at_tick: u64,
    ) -> Result<(), VcaSpecError> {
        let limits = self.limits;
        let track = self
            .tracks
            .get_mut(track_id)
            .ok_or_else(|| VcaSpecError::TrackNotFound(track_id.to_string()))?;
        let old_mode = track.trim_session.mode;
        if old_mode.is_trim_mode() && !new_mode.is_trim_mode() {
            let base_at_tick = track.automation.evaluate_at(at_tick, track.base_fader_db);
            let trim_at_tick = track
                .trim_session
                .trim_lane
                .evaluate_at(at_tick, track.trim_session.current_trim_db);
            let (baked_db, _, _) = sum_db_with_clamp(base_at_tick, &[trim_at_tick], limits);
            if new_mode == AutomationWriteMode::WriteAbsolute {
                track.automation.set_point(track_id, at_tick, baked_db)?;
                track.trim_session.active_value_db = baked_db;
            }
            track.trim_session.current_trim_db = 0.0;
            track.trim_session.latched = false;
            track.trim_session.fader_touched = false;
            track.trim_session.active_since_tick = None;
        } else if !old_mode.is_trim_mode() && new_mode.is_trim_mode() {
            track.trim_session.current_trim_db = 0.0;
            track.trim_session.latched = false;
            track.trim_session.fader_touched = false;
            track.trim_session.active_since_tick = None;
        }
        track.trim_session.mode = new_mode;
        Ok(())
    }

    pub fn touch_track_fader(
        &mut self,
        track_id: &str,
        tick: u64,
        value_or_offset_db: f64,
    ) -> Result<(), VcaSpecError> {
        let valid = validate_gain_value(track_id, value_or_offset_db)?;
        let limits = self.limits;
        let track = self
            .tracks
            .get_mut(track_id)
            .ok_or_else(|| VcaSpecError::TrackNotFound(track_id.to_string()))?;
        let mode = track.trim_session.mode;
        if mode == AutomationWriteMode::Read {
            return Ok(());
        }
        track.trim_session.fader_touched = true;
        track.trim_session.active_since_tick = Some(tick);
        if mode.is_trim_mode() {
            let (clamped_offset, _, _) = normalize_db(valid, limits);
            track.trim_session.current_trim_db = clamped_offset;
            track
                .trim_session
                .trim_lane
                .set_point(track_id, tick, clamped_offset)?;
            if mode.is_latch_mode() {
                track.trim_session.latched = true;
            }
        } else {
            let (clamped_abs, _, _) = normalize_db(valid, limits);
            track.trim_session.active_value_db = clamped_abs;
            track.automation.set_point(track_id, tick, clamped_abs)?;
            if mode.is_latch_mode() {
                track.trim_session.latched = true;
            }
        }
        Ok(())
    }

    pub fn move_track_fader(
        &mut self,
        track_id: &str,
        tick: u64,
        value_or_offset_db: f64,
    ) -> Result<(), VcaSpecError> {
        let valid = validate_gain_value(track_id, value_or_offset_db)?;
        let limits = self.limits;
        let track = self
            .tracks
            .get_mut(track_id)
            .ok_or_else(|| VcaSpecError::TrackNotFound(track_id.to_string()))?;
        let mode = track.trim_session.mode;
        if mode == AutomationWriteMode::Read {
            return Ok(());
        }
        if !track.trim_session.fader_touched
            && !track.trim_session.latched
            && mode != AutomationWriteMode::WriteAbsolute
            && mode != AutomationWriteMode::TrimRelative
        {
            return Ok(());
        }
        let (clamped, _, _) = normalize_db(valid, limits);
        if mode.is_trim_mode() {
            track.trim_session.current_trim_db = clamped;
            track
                .trim_session
                .trim_lane
                .set_point(track_id, tick, clamped)?;
        } else {
            track.trim_session.active_value_db = clamped;
            track.automation.set_point(track_id, tick, clamped)?;
        }
        Ok(())
    }

    pub fn release_track_fader(&mut self, track_id: &str, tick: u64) -> Result<bool, VcaSpecError> {
        let track = self
            .tracks
            .get_mut(track_id)
            .ok_or_else(|| VcaSpecError::TrackNotFound(track_id.to_string()))?;
        let mode = track.trim_session.mode;
        track.trim_session.fader_touched = false;

        if mode.is_touch_return_mode() {
            let return_end = tick.saturating_add(track.trim_session.return_time_ticks);
            if mode.is_trim_mode() {
                let cur = track.trim_session.current_trim_db;
                track
                    .trim_session
                    .trim_lane
                    .set_point(track_id, tick, cur)?;
                track
                    .trim_session
                    .trim_lane
                    .set_point(track_id, return_end, 0.0)?;
                track.trim_session.current_trim_db = 0.0;
            } else {
                let cur = track.trim_session.active_value_db;
                let base_target = track
                    .automation
                    .evaluate_at(return_end, track.base_fader_db);
                track.automation.set_point(track_id, tick, cur)?;
                track
                    .automation
                    .set_point(track_id, return_end, base_target)?;
            }
            track.trim_session.active_since_tick = None;
            track.trim_session.latched = false;
            return Ok(true);
        }

        Ok(false)
    }

    pub fn punch_out_track(&mut self, track_id: &str, stop_tick: u64) -> Result<(), VcaSpecError> {
        let track = self
            .tracks
            .get_mut(track_id)
            .ok_or_else(|| VcaSpecError::TrackNotFound(track_id.to_string()))?;
        let mode = track.trim_session.mode;
        if mode.is_latch_mode() && track.trim_session.latched {
            let return_end = stop_tick.saturating_add(track.trim_session.return_time_ticks);
            if mode.is_trim_mode() {
                let cur = track.trim_session.current_trim_db;
                track
                    .trim_session
                    .trim_lane
                    .set_point(track_id, stop_tick, cur)?;
                track
                    .trim_session
                    .trim_lane
                    .set_point(track_id, return_end, 0.0)?;
                track.trim_session.current_trim_db = 0.0;
            } else {
                let cur = track.trim_session.active_value_db;
                let base_target = track
                    .automation
                    .evaluate_at(return_end, track.base_fader_db);
                track.automation.set_point(track_id, stop_tick, cur)?;
                track
                    .automation
                    .set_point(track_id, return_end, base_target)?;
            }
        }
        track.trim_session.latched = false;
        track.trim_session.fader_touched = false;
        track.trim_session.active_since_tick = None;
        Ok(())
    }

    pub fn coalesce_vca_to_members(
        &mut self,
        vca_id: &str,
        reset_vca_to_unity: bool,
        thinning_epsilon_db: f64,
    ) -> Result<CoalesceReport, VcaSpecError> {
        let _ = self.validate_dag()?;
        if !self.vcas.contains_key(vca_id) {
            return Err(VcaSpecError::VcaNotFound(vca_id.to_string()));
        }
        if !thinning_epsilon_db.is_finite() || thinning_epsilon_db < 0.0 {
            return Err(VcaSpecError::InvalidConfig(format!(
                "自动化抽稀容差必须为非负有限值，当前值：{}",
                thinning_epsilon_db
            )));
        }

        let vca_snapshot = self
            .vcas
            .get(vca_id)
            .ok_or_else(|| VcaSpecError::VcaNotFound(vca_id.to_string()))?
            .clone();

        let mut target_track_ids: Vec<String> = Vec::new();
        for (tid, track) in &self.tracks {
            let (ancestors, _, _) = self.collect_track_ancestors(track)?;
            if ancestors.contains(vca_id) {
                target_track_ids.push(tid.clone());
            }
        }

        let mut affected_tracks: Vec<TrackCoalesceResult> =
            Vec::with_capacity(target_track_ids.len());
        let mut trim_lanes_cleared = 0usize;
        let mut unity_invariance_verified = true;

        for tid in &target_track_ids {
            let track = self
                .tracks
                .get(tid)
                .ok_or_else(|| VcaSpecError::TrackNotFound(tid.clone()))?;

            let mut union_ticks: BTreeSet<u64> = BTreeSet::new();
            for &t in track.automation.points.keys() {
                union_ticks.insert(t);
            }
            for &t in vca_snapshot.automation.points.keys() {
                union_ticks.insert(t);
            }
            for &t in vca_snapshot.trim_session.trim_lane.points.keys() {
                union_ticks.insert(t);
            }
            for &t in track.trim_session.trim_lane.points.keys() {
                union_ticks.insert(t);
            }
            if union_ticks.is_empty() {
                union_ticks.insert(0);
            }

            let mut merged_curve = AutomationCurve::new();
            let mut clamped_high_points = 0usize;
            let mut neg_inf_points = 0usize;
            let mut max_abs_delta_db = 0.0_f64;

            for &tick in &union_ticks {
                let base_val = track.automation.evaluate_at(tick, track.base_fader_db);
                let vca_val = vca_snapshot
                    .automation
                    .evaluate_at(tick, vca_snapshot.fader_db);
                let vca_trim_val = vca_snapshot
                    .trim_session
                    .trim_lane
                    .evaluate_at(tick, vca_snapshot.trim_session.current_trim_db);
                let track_trim_val = track
                    .trim_session
                    .trim_lane
                    .evaluate_at(tick, track.trim_session.current_trim_db);

                let (merged_val, clamped_high, neg_inf) = sum_db_with_clamp(
                    base_val,
                    &[vca_val, vca_trim_val, track_trim_val],
                    self.limits,
                );
                if clamped_high {
                    clamped_high_points += 1;
                }
                if neg_inf {
                    neg_inf_points += 1;
                }
                if base_val.is_finite() && merged_val.is_finite() {
                    let delta = (merged_val - base_val).abs();
                    if delta > max_abs_delta_db {
                        max_abs_delta_db = delta;
                    }
                }
                merged_curve.set_point(tid, tick, merged_val)?;
            }

            let before_sample_tick = *union_ticks.iter().next().unwrap_or(&0);
            let expected_after = merged_curve.evaluate_at(before_sample_tick, track.base_fader_db);

            let thinned_point_count = merged_curve.thin_redundant_points(thinning_epsilon_db);
            let merged_point_count = merged_curve.len();

            let actual_after = merged_curve.evaluate_at(before_sample_tick, track.base_fader_db);
            if expected_after.is_finite() && actual_after.is_finite() {
                if (expected_after - actual_after).abs() > thinning_epsilon_db.max(1e-6) {
                    unity_invariance_verified = false;
                }
            } else if expected_after.is_infinite() != actual_after.is_infinite() {
                unity_invariance_verified = false;
            }

            let (new_base_fader, _, _) = sum_db_with_clamp(
                track.base_fader_db,
                &[
                    vca_snapshot.fader_db,
                    vca_snapshot.trim_session.current_trim_db,
                    track.trim_session.current_trim_db,
                ],
                self.limits,
            );

            if let Some(track_mut) = self.tracks.get_mut(tid) {
                if !track_mut.trim_session.trim_lane.is_empty()
                    || track_mut.trim_session.current_trim_db.abs() > 0.0
                {
                    trim_lanes_cleared += 1;
                }
                track_mut.automation = merged_curve;
                track_mut.base_fader_db = new_base_fader;
                track_mut.trim_session.trim_lane = AutomationCurve::new();
                track_mut.trim_session.current_trim_db = 0.0;
                track_mut.trim_session.latched = false;
                track_mut.trim_session.fader_touched = false;
            }

            affected_tracks.push(TrackCoalesceResult {
                track_id: tid.clone(),
                merged_point_count,
                thinned_point_count,
                clamped_high_points,
                neg_inf_points,
                max_abs_delta_db,
            });
        }

        if reset_vca_to_unity {
            if let Some(vca_mut) = self.vcas.get_mut(vca_id) {
                if !vca_mut.trim_session.trim_lane.is_empty()
                    || vca_mut.trim_session.current_trim_db.abs() > 0.0
                {
                    trim_lanes_cleared += 1;
                }
                vca_mut.fader_db = 0.0;
                vca_mut.automation = AutomationCurve::new();
                vca_mut.trim_session.trim_lane = AutomationCurve::new();
                vca_mut.trim_session.current_trim_db = 0.0;
                vca_mut.trim_session.latched = false;
                vca_mut.trim_session.fader_touched = false;
            }
        }

        Ok(CoalesceReport {
            source_vca_id: vca_id.to_string(),
            affected_tracks,
            vca_reset_to_unity: reset_vca_to_unity,
            trim_lanes_cleared,
            unity_invariance_verified,
        })
    }

    pub fn track_automation(&self, track_id: &str) -> Result<&AutomationCurve, VcaSpecError> {
        self.tracks
            .get(track_id)
            .map(|t| &t.automation)
            .ok_or_else(|| VcaSpecError::TrackNotFound(track_id.to_string()))
    }

    pub fn track_trim_lane(&self, track_id: &str) -> Result<&AutomationCurve, VcaSpecError> {
        self.tracks
            .get(track_id)
            .map(|t| &t.trim_session.trim_lane)
            .ok_or_else(|| VcaSpecError::TrackNotFound(track_id.to_string()))
    }

    pub fn vca_fader_db(&self, vca_id: &str) -> Result<f64, VcaSpecError> {
        self.vcas
            .get(vca_id)
            .map(|v| v.fader_db)
            .ok_or_else(|| VcaSpecError::VcaNotFound(vca_id.to_string()))
    }

    pub fn snapshot(&self) -> Result<VcaSystemSnapshot, VcaSpecError> {
        let topological_vca_order = self.validate_dag()?;
        let mut evaluated_tracks: BTreeMap<String, EvaluatedTrackState> = BTreeMap::new();

        let mut max_nesting_depth = 0usize;
        let mut diamond_converged_track_count = 0usize;
        let mut clamped_high_track_count = 0usize;
        let mut neg_inf_silenced_track_count = 0usize;
        let mut audible_track_count = 0usize;
        let mut muted_track_count = 0usize;
        let mut active_trim_session_count = 0usize;
        let mut messages: Vec<String> = Vec::new();

        for (tid, track) in &self.tracks {
            let eval = self.evaluate_track(tid)?;
            if eval.max_vca_depth > max_nesting_depth {
                max_nesting_depth = eval.max_vca_depth;
            }
            if eval.diamond_converged {
                diamond_converged_track_count += 1;
                messages.push(format!(
                    "轨道 {} 存在菱形多路径 VCA 汇聚，已按唯一祖先集合去重叠加增益",
                    tid
                ));
            }
            if eval.clamped_high {
                clamped_high_track_count += 1;
                messages.push(format!(
                    "轨道 {} 叠加后增益 {:.2} dB 超出上限，已钳位至 {:.2} dB",
                    tid, eval.unclamped_db, eval.effective_gain_db
                ));
            }
            if eval.silenced_by_neg_inf {
                neg_inf_silenced_track_count += 1;
            }
            if eval.audibility.is_audible() {
                audible_track_count += 1;
            } else {
                muted_track_count += 1;
            }
            if track.trim_session.mode.is_trim_mode()
                || !track.trim_session.trim_lane.is_empty()
                || track.trim_session.current_trim_db.abs() > 0.0
            {
                active_trim_session_count += 1;
            }
            evaluated_tracks.insert(tid.clone(), eval);
        }

        let refreshed_spill = match &self.active_spill {
            Some(prev) => Some(self.build_spill_view(
                &prev.root_vca_id,
                prev.order_policy,
                prev.include_nested_vcas,
                prev.include_master_anchor,
                prev.hide_muted_members,
            )?),
            None => None,
        };

        let diagnostics = VcaDiagnosticsSummary {
            vca_count: self.vcas.len(),
            track_count: self.tracks.len(),
            group_count: self.groups.len(),
            max_nesting_depth,
            diamond_converged_track_count,
            clamped_high_track_count,
            neg_inf_silenced_track_count,
            audible_track_count,
            muted_track_count,
            active_trim_session_count,
            messages,
        };

        let state_hash = compute_snapshot_hash(
            &topological_vca_order,
            &evaluated_tracks,
            refreshed_spill.as_ref(),
            &diagnostics,
        );

        Ok(VcaSystemSnapshot {
            topological_vca_order,
            tracks: evaluated_tracks,
            active_spill: refreshed_spill,
            diagnostics,
            state_hash,
        })
    }
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn fnv1a_f64(hash: &mut u64, value: f64) {
    let bits = if value == 0.0 {
        0.0_f64.to_bits()
    } else {
        value.to_bits()
    };
    fnv1a_update(hash, &bits.to_le_bytes());
}

fn compute_snapshot_hash(
    topo_order: &[String],
    tracks: &BTreeMap<String, EvaluatedTrackState>,
    spill: Option<&VcaSpillView>,
    diag: &VcaDiagnosticsSummary,
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for id in topo_order {
        fnv1a_update(&mut hash, id.as_bytes());
        fnv1a_update(&mut hash, b"|");
    }
    for (tid, st) in tracks {
        fnv1a_update(&mut hash, tid.as_bytes());
        fnv1a_f64(&mut hash, st.base_fader_db);
        fnv1a_f64(&mut hash, st.vca_contribution_db);
        fnv1a_f64(&mut hash, st.trim_offset_db);
        fnv1a_f64(&mut hash, st.effective_gain_db);
        fnv1a_update(&mut hash, &[u8::from(st.clamped_high)]);
        fnv1a_update(&mut hash, &[u8::from(st.silenced_by_neg_inf)]);
        fnv1a_update(&mut hash, st.audibility.label_zh().as_bytes());
        for vca in &st.contributing_vcas {
            fnv1a_update(&mut hash, vca.as_bytes());
        }
    }
    if let Some(sp) = spill {
        fnv1a_update(&mut hash, sp.root_vca_id.as_bytes());
        for slot in &sp.slots {
            fnv1a_update(&mut hash, &slot.slot_index.to_le_bytes());
            fnv1a_update(&mut hash, slot.entity_id.as_bytes());
            fnv1a_f64(&mut hash, slot.effective_gain_db);
        }
    }
    fnv1a_update(&mut hash, &diag.vca_count.to_le_bytes());
    fnv1a_update(&mut hash, &diag.track_count.to_le_bytes());
    fnv1a_update(&mut hash, &diag.max_nesting_depth.to_le_bytes());
    hash
}

#[cfg(test)]
mod tests;
