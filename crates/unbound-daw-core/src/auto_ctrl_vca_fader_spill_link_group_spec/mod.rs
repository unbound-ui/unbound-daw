use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;
const MIN_GAIN_DB: f64 = -144.0;
const MAX_GAIN_DB: f64 = 24.0;
const SILENCE_DB: f64 = -120.0;
const MAX_DEPTH: usize = 8;
const DEFAULT_THIN_DB: f64 = 0.01;
const EPS_DB: f64 = 1e-6;
pub type VcaResult<T> = Result<T, VcaSpillSpecError>;
type ErrSpec = VcaSpillSpecError;
pub fn gain_db_bounds() -> (f64, f64) {
    (MIN_GAIN_DB, MAX_GAIN_DB)
}
pub fn silence_threshold_db() -> f64 {
    SILENCE_DB
}
pub fn max_vca_nesting_depth() -> usize {
    MAX_DEPTH
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct TrackId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct VcaGroupId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct SendSlotId(pub u32);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct LinkGroupId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct CoalesceJobId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct SnapshotId(pub u64);
#[derive(Debug, Clone, PartialEq)]
pub enum VcaSpillSpecError {
    DuplicateEntity(&'static str, u64),
    EntityNotFound(&'static str, u64),
    InvalidInput(&'static str),
    VcaCycleDetected(VcaGroupId, VcaGroupId),
    NestingDepthExceeded(VcaGroupId, usize),
    VcaLocked(VcaGroupId),
    SpillStackEmpty,
    InvalidCoalesceTransition(CoalesceJobId, CoalescePhase, CoalescePhase),
    CoalescePreconditionFailed(&'static str),
}
impl fmt::Display for VcaSpillSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateEntity(k, id) => write!(f, "{} {} 已存在，禁止重复注册", k, id),
            Self::EntityNotFound(k, id) => write!(f, "未找到编号为 {} 的{}", id, k),
            Self::InvalidInput(m) => write!(f, "输入参数无效：{}", m),
            Self::VcaCycleDetected(p, c) => write!(
                f,
                "禁止将 VCA {} 挂载至父级 VCA {}，将导致循环依赖",
                c.0, p.0
            ),
            Self::NestingDepthExceeded(v, d) => write!(f, "VCA {} 嵌套深度超过上限 {}", v.0, d),
            Self::VcaLocked(id) => write!(f, "VCA 编组 {} 已锁定，禁止修改推子或烘焙", id.0),
            Self::SpillStackEmpty => write!(f, "当前未处于 Spill 展开视图，无法执行上层回退"),
            Self::InvalidCoalesceTransition(j, c, a) => {
                write!(f, "烘焙任务 {} 处于 {:?} 状态，禁止迁移至 {:?}", j.0, c, a)
            }
            Self::CoalescePreconditionFailed(m) => write!(f, "自动化烘焙前置校验失败：{}", m),
        }
    }
}
impl Error for VcaSpillSpecError {}
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GainDb(f64);
impl GainDb {
    pub fn new(db: f64) -> VcaResult<Self> {
        if !db.is_finite() || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&db) {
            return Err(ErrSpec::InvalidInput("增益值必须为允许范围内的有限浮点数"));
        }
        Ok(Self(db))
    }
    pub fn unity() -> Self {
        Self(0.0)
    }
    pub fn silence() -> Self {
        Self(MIN_GAIN_DB)
    }
    pub fn value(self) -> f64 {
        self.0
    }
    pub fn is_silence(self) -> bool {
        self.0 <= SILENCE_DB
    }
    pub fn to_linear(self) -> f64 {
        if self.is_silence() {
            0.0
        } else {
            10.0_f64.powf(self.0 / 20.0)
        }
    }
    pub fn from_linear(lin: f64) -> VcaResult<Self> {
        if !lin.is_finite() || lin < 0.0 {
            return Err(ErrSpec::InvalidInput("线性增益必须为非负有限数"));
        }
        Ok(if lin == 0.0 {
            Self::silence()
        } else {
            Self((20.0 * lin.log10()).clamp(MIN_GAIN_DB, MAX_GAIN_DB))
        })
    }
    pub fn add_clamped(self, delta: f64) -> VcaResult<(Self, bool)> {
        if !delta.is_finite() {
            return Err(ErrSpec::InvalidInput("增益偏移量必须为有限数"));
        }
        if self.is_silence() {
            return Ok((Self::silence(), false));
        }
        let raw = self.0 + delta;
        let c = raw.clamp(MIN_GAIN_DB, MAX_GAIN_DB);
        Ok((Self(c), (raw - c).abs() > f64::EPSILON))
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SendTapPoint {
    PreFader,
    #[default]
    PostFader,
    PostPan,
}
impl SendTapPoint {
    pub fn is_post_fader(self) -> bool {
        matches!(self, Self::PostFader | Self::PostPan)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SoloMode {
    #[default]
    SoloInPlace,
    AfterFaderListen,
    PreFaderListen,
    ExclusiveSolo,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VcaDiamondSummingPolicy {
    #[default]
    DeduplicateAncestors,
    SumAllPaths,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MuteSoloConflictPolicy {
    #[default]
    MuteWins,
    SoloOverridesVcaMute,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FaderLinkMode {
    #[default]
    RelativeDb,
    AbsoluteMatch,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SpillMasterPlacement {
    #[default]
    LeftEdge,
    RightEdge,
    Hidden,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SpillMemberOrdering {
    #[default]
    NestedHierarchy,
    FaderLevelDesc,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoalesceResetMode {
    ResetVcaToUnityKeepLinks,
    ResetVcaAndDetachMembers,
    ResetVcaAndRemoveGroup,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CoalescePhase {
    #[default]
    Planned,
    Simulated,
    Committed,
    RolledBack,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeRangeTicks {
    pub start_tick: u64,
    pub end_tick: u64,
}
impl TimeRangeTicks {
    pub fn new(start_tick: u64, end_tick: u64) -> VcaResult<Self> {
        if start_tick > end_tick {
            return Err(ErrSpec::InvalidInput("无效时间区间：起始刻度大于结束刻度"));
        }
        Ok(Self {
            start_tick,
            end_tick,
        })
    }
    pub fn contains(self, tick: u64) -> bool {
        tick >= self.start_tick && tick <= self.end_tick
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub tick: u64,
    pub value_db: GainDb,
}
impl AutomationPoint {
    pub fn new(tick: u64, value_db: GainDb) -> Self {
        Self { tick, value_db }
    }
}
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AutomationLane {
    points: BTreeMap<u64, AutomationPoint>,
}
impl AutomationLane {
    pub fn upsert_point(&mut self, pt: AutomationPoint) {
        self.points.insert(pt.tick, pt);
    }
    pub fn sample_at(&self, tick: u64, fb: GainDb) -> GainDb {
        if let Some(p) = self.points.get(&tick) {
            return p.value_db;
        }
        match (
            self.points.range(..tick).next_back(),
            self.points.range(tick..).next(),
        ) {
            (None, None) => fb,
            (Some((_, p)), None) => p.value_db,
            (None, Some((_, n))) => n.value_db,
            (Some((_, p)), Some((_, n))) => lerp_gain(*p, *n, tick),
        }
    }
    fn sample_or(&self, tick: Option<u64>, fb: GainDb) -> GainDb {
        match tick {
            Some(t) if !self.points.is_empty() => self.sample_at(t, fb),
            _ => fb,
        }
    }
    pub fn collect_ticks(&self, range: Option<TimeRangeTicks>) -> BTreeSet<u64> {
        let mut out: BTreeSet<u64> = self
            .points
            .keys()
            .copied()
            .filter(|t| range.is_none_or(|r| r.contains(*t)))
            .collect();
        if let Some(r) = range {
            out.extend([r.start_tick, r.end_tick]);
        }
        out
    }
    pub fn set_range_constant(&mut self, range: Option<TimeRangeTicks>, val: GainDb) {
        let Some(r) = range else {
            self.points.values_mut().for_each(|p| p.value_db = val);
            return;
        };
        let b = self.sample_at(r.start_tick, val);
        let a = self.sample_at(r.end_tick, val);
        self.points.retain(|t, _| !r.contains(*t));
        if r.start_tick > 0 && (b.value() - val.value()).abs() > EPS_DB {
            self.upsert_point(AutomationPoint::new(r.start_tick - 1, b));
        }
        self.upsert_point(AutomationPoint::new(r.start_tick, val));
        self.upsert_point(AutomationPoint::new(r.end_tick, val));
        if r.end_tick < u64::MAX && (a.value() - val.value()).abs() > EPS_DB {
            self.upsert_point(AutomationPoint::new(r.end_tick + 1, a));
        }
    }
    pub fn thin_points(&mut self, tol: f64) -> VcaResult<usize> {
        if !tol.is_finite() || tol < 0.0 {
            return Err(ErrSpec::InvalidInput("抽稀容差必须为非负有限值"));
        }
        if self.points.len() <= 2 {
            return Ok(0);
        }
        let ord: Vec<_> = self.points.values().copied().collect();
        let (mut kept, mut rm) = (vec![ord[0]], 0usize);
        for w in ord.windows(3) {
            let dup = kept.last().is_some_and(|&p| {
                (lerp_gain(p, w[2], w[1].tick).value() - w[1].value_db.value()).abs() <= tol
            });
            if dup {
                rm += 1;
            } else {
                kept.push(w[1]);
            }
        }
        kept.extend(ord.last().copied());
        self.points = kept.into_iter().map(|p| (p.tick, p)).collect();
        Ok(rm)
    }
}
fn lerp_gain(a: AutomationPoint, b: AutomationPoint, tick: u64) -> GainDb {
    if b.tick <= a.tick {
        return a.value_db;
    }
    let r = ((tick - a.tick) as f64 / (b.tick - a.tick) as f64).clamp(0.0, 1.0);
    GainDb(
        (a.value_db.value() + (b.value_db.value() - a.value_db.value()) * r)
            .clamp(MIN_GAIN_DB, MAX_GAIN_DB),
    )
}
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TrackSendSlot {
    pub send_id: SendSlotId,
    pub level_db: GainDb,
    pub tap_point: SendTapPoint,
    pub follow_vca_fader: bool,
    pub follow_vca_mute: bool,
    pub muted: bool,
    pub automation_lane: AutomationLane,
}
impl TrackSendSlot {
    pub fn new(
        send_id: SendSlotId,
        dest: impl Into<String>,
        level_db: GainDb,
        tap_point: SendTapPoint,
    ) -> VcaResult<Self> {
        let _ = check_name(dest, "发送目标总线名称不能为空")?;
        let f = tap_point.is_post_fader();
        Ok(Self {
            send_id,
            level_db,
            tap_point,
            follow_vca_fader: f,
            follow_vca_mute: f,
            ..Default::default()
        })
    }
}
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ChannelStripNode {
    pub base_fader_db: GainDb,
    pub local_mute: bool,
    pub local_solo: bool,
    pub solo_safe: bool,
    pub volume_lane: AutomationLane,
    pub sends: BTreeMap<SendSlotId, TrackSendSlot>,
    pub member_of_vcas: BTreeSet<VcaGroupId>,
    pub link_groups: BTreeSet<LinkGroupId>,
}
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VcaMasterNode {
    pub fader_db: GainDb,
    pub mute: bool,
    pub solo: bool,
    pub locked: bool,
    pub volume_lane: AutomationLane,
    pub parent_vcas: BTreeSet<VcaGroupId>,
    pub child_vcas: BTreeSet<VcaGroupId>,
    pub member_tracks: BTreeSet<TrackId>,
}
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FaderLinkGroup {
    pub mode: FaderLinkMode,
    pub link_mute: bool,
    pub member_tracks: BTreeSet<TrackId>,
    pub clutched_tracks: BTreeSet<TrackId>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VcaSpecConfig {
    pub solo_mode: SoloMode,
    pub diamond_policy: VcaDiamondSummingPolicy,
    pub mute_solo_conflict: MuteSoloConflictPolicy,
    pub max_nesting_depth: usize,
}
impl Default for VcaSpecConfig {
    fn default() -> Self {
        Self {
            solo_mode: SoloMode::SoloInPlace,
            diamond_policy: VcaDiamondSummingPolicy::DeduplicateAncestors,
            mute_solo_conflict: MuteSoloConflictPolicy::MuteWins,
            max_nesting_depth: MAX_DEPTH,
        }
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct EffectiveSendState {
    pub effective_level_db: GainDb,
    pub effective_muted: bool,
    pub saturated: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub struct EffectiveTrackGainReport {
    pub total_vca_offset_db: f64,
    pub effective_fader_db: GainDb,
    pub forced_silence_by_vca: bool,
    pub saturated: bool,
    pub vca_contributions: BTreeMap<VcaGroupId, f64>,
    pub send_states: BTreeMap<SendSlotId, EffectiveSendState>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EffectiveMuteState {
    Audible,
    LocalMuted,
    VcaMuted { source_vcas: BTreeSet<VcaGroupId> },
    LocalAndVcaMuted { source_vcas: BTreeSet<VcaGroupId> },
    ImplicitSoloMuted,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EffectiveSoloState {
    None,
    LocalSolo,
    VcaCascadedSolo { source_vcas: BTreeSet<VcaGroupId> },
    LocalAndVcaSolo { source_vcas: BTreeSet<VcaGroupId> },
    SoloSafeProtected,
}
impl EffectiveSoloState {
    pub fn is_soloed(&self) -> bool {
        matches!(
            self,
            Self::LocalSolo | Self::VcaCascadedSolo { .. } | Self::LocalAndVcaSolo { .. }
        )
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct EffectiveChannelState {
    pub gain_report: EffectiveTrackGainReport,
    pub mute_state: EffectiveMuteState,
    pub solo_state: EffectiveSoloState,
    pub audible: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub struct MixBusArbitrationSnapshot {
    pub any_solo_active: bool,
    pub audible_track_count: usize,
    pub muted_track_count: usize,
    pub soloed_track_count: usize,
    pub channels: BTreeMap<TrackId, EffectiveChannelState>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpillViewState {
    Overview,
    SingleVcaSpill {
        active_vca: VcaGroupId,
    },
    NestedDrillDown {
        stack: Vec<VcaGroupId>,
    },
    PinnedComparison {
        active_vca: VcaGroupId,
        pinned_count: usize,
    },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpillSlotKind {
    SpillMasterVca,
    NestedChildVca,
    MemberTrack,
    PinnedReferenceTrack,
    OverviewTrack,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpillStripSlot {
    pub kind: SpillSlotKind,
    pub entity_id: u64,
    pub indent_level: usize,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpillConsoleLayout {
    pub state: SpillViewState,
    pub visible_slots: Vec<SpillStripSlot>,
    pub hidden_track_count: usize,
    pub drill_breadcrumb: Vec<VcaGroupId>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct CoalesceRequest {
    pub target_vca: VcaGroupId,
    pub range: Option<TimeRangeTicks>,
    pub include_nested_members: bool,
    pub coalesce_post_fader_sends: bool,
    pub thin_tolerance_db: f64,
    pub reset_mode: CoalesceResetMode,
}
impl CoalesceRequest {
    pub fn full_range(target_vca: VcaGroupId, reset_mode: CoalesceResetMode) -> Self {
        Self {
            target_vca,
            range: None,
            include_nested_members: true,
            coalesce_post_fader_sends: true,
            thin_tolerance_db: DEFAULT_THIN_DB,
            reset_mode,
        }
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct CoalesceReport {
    pub snapshot_id: Option<SnapshotId>,
    pub baked_track_count: usize,
    pub baked_send_count: usize,
    pub total_thinned_points: usize,
    pub total_saturated_points: usize,
    pub max_abs_error_db: f64,
    pub lossless_verified: bool,
}
pub type CoalesceSimulationReport = CoalesceReport;
pub type CoalesceAuditReport = CoalesceReport;
#[derive(Debug, Clone, PartialEq)]
pub struct CoalesceJobRecord {
    pub request: CoalesceRequest,
    pub phase: CoalescePhase,
    pub target_members: BTreeSet<TrackId>,
    rollback_snapshot: Option<(
        BTreeMap<TrackId, ChannelStripNode>,
        BTreeMap<VcaGroupId, VcaMasterNode>,
    )>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineSummaryMetrics {
    pub track_count: usize,
    pub vca_count: usize,
    pub link_group_count: usize,
    pub committed_coalesce_jobs: usize,
    pub spill_active: bool,
}
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VcaSpillLinkGroupEngine {
    config: VcaSpecConfig,
    tracks: BTreeMap<TrackId, ChannelStripNode>,
    vcas: BTreeMap<VcaGroupId, VcaMasterNode>,
    link_groups: BTreeMap<LinkGroupId, FaderLinkGroup>,
    drill_stack: Vec<VcaGroupId>,
    pinned_tracks: BTreeSet<TrackId>,
    spill_placement: SpillMasterPlacement,
    spill_ordering: SpillMemberOrdering,
    spill_include_nested: bool,
    coalesce_jobs: BTreeMap<CoalesceJobId, CoalesceJobRecord>,
    next_job_seq: u64,
    next_snapshot_seq: u64,
}

impl VcaSpillLinkGroupEngine {
    pub fn new() -> Self {
        Self::with_config(VcaSpecConfig::default())
    }
    pub fn with_config(config: VcaSpecConfig) -> Self {
        Self {
            config,
            spill_include_nested: true,
            next_job_seq: 1,
            next_snapshot_seq: 1,
            ..Default::default()
        }
    }
    pub fn config(&self) -> VcaSpecConfig {
        self.config
    }
    pub fn update_config(&mut self, cfg: VcaSpecConfig) {
        self.config = cfg;
    }
    pub fn track(&self, id: TrackId) -> Option<&ChannelStripNode> {
        self.tracks.get(&id)
    }
    pub fn vca(&self, id: VcaGroupId) -> Option<&VcaMasterNode> {
        self.vcas.get(&id)
    }
    pub fn coalesce_job(&self, id: CoalesceJobId) -> Option<&CoalesceJobRecord> {
        self.coalesce_jobs.get(&id)
    }
    pub fn summary_metrics(&self) -> EngineSummaryMetrics {
        let jobs = self
            .coalesce_jobs
            .values()
            .filter(|j| matches!(j.phase, CoalescePhase::Committed))
            .count();
        EngineSummaryMetrics {
            track_count: self.tracks.len(),
            vca_count: self.vcas.len(),
            link_group_count: self.link_groups.len(),
            committed_coalesce_jobs: jobs,
            spill_active: !self.drill_stack.is_empty(),
        }
    }
    fn trk(&self, id: TrackId) -> VcaResult<&ChannelStripNode> {
        self.tracks.get(&id).ok_or(nf("轨道", id.0))
    }
    fn trk_m(&mut self, id: TrackId) -> VcaResult<&mut ChannelStripNode> {
        self.tracks.get_mut(&id).ok_or(nf("轨道", id.0))
    }
    fn vca_r(&self, id: VcaGroupId) -> VcaResult<&VcaMasterNode> {
        self.vcas.get(&id).ok_or(nf("VCA 编组", id.0))
    }
    fn vca_m(&mut self, id: VcaGroupId) -> VcaResult<&mut VcaMasterNode> {
        let v = self.vcas.get_mut(&id).ok_or(nf("VCA 编组", id.0))?;
        if v.locked {
            return Err(ErrSpec::VcaLocked(id));
        }
        Ok(v)
    }
    fn lg_m(&mut self, id: LinkGroupId) -> VcaResult<&mut FaderLinkGroup> {
        self.link_groups
            .get_mut(&id)
            .ok_or(nf("推子联动编组", id.0))
    }
    fn clear_solos(&mut self) {
        self.tracks.values_mut().for_each(|t| t.local_solo = false);
        self.vcas.values_mut().for_each(|v| v.solo = false);
    }
    pub fn register_track(
        &mut self,
        id: TrackId,
        name: impl Into<String>,
        base_fader_db: GainDb,
    ) -> VcaResult<()> {
        if self.tracks.contains_key(&id) {
            return Err(ErrSpec::DuplicateEntity("轨道", id.0));
        }
        check_name(name, "轨道名称不能为空")?;
        self.tracks.insert(
            id,
            ChannelStripNode {
                base_fader_db,
                ..Default::default()
            },
        );
        Ok(())
    }
    pub fn register_vca(&mut self, id: VcaGroupId, name: impl Into<String>) -> VcaResult<()> {
        if self.vcas.contains_key(&id) {
            return Err(ErrSpec::DuplicateEntity("VCA 编组", id.0));
        }
        check_name(name, "VCA 编组名称不能为空")?;
        self.vcas.insert(id, VcaMasterNode::default());
        Ok(())
    }
    pub fn remove_vca(&mut self, id: VcaGroupId) -> VcaResult<()> {
        let v = self.vca_m(id)?;
        if !v.child_vcas.is_empty() || !v.member_tracks.is_empty() {
            return Err(ErrSpec::InvalidInput(
                "VCA 编组仍存在子编组或成员轨道，无法移除",
            ));
        }
        for pid in v.parent_vcas.clone() {
            if let Some(p) = self.vcas.get_mut(&pid) {
                p.child_vcas.remove(&id);
            }
        }
        self.vcas.remove(&id);
        if self.drill_stack.contains(&id) {
            self.drill_stack.clear();
        }
        Ok(())
    }
    pub fn add_track_send(&mut self, tid: TrackId, slot: TrackSendSlot) -> VcaResult<()> {
        let t = self.trk_m(tid)?;
        if t.sends.contains_key(&slot.send_id) {
            return Err(ErrSpec::DuplicateEntity(
                "发送槽",
                u64::from(slot.send_id.0),
            ));
        }
        t.sends.insert(slot.send_id, slot);
        Ok(())
    }
    pub fn set_track_mute(&mut self, tid: TrackId, muted: bool) -> VcaResult<()> {
        let gs = {
            let t = self.trk_m(tid)?;
            t.local_mute = muted;
            t.link_groups.clone()
        };
        let peers: Vec<_> = gs
            .into_iter()
            .filter_map(|gid| self.link_groups.get(&gid))
            .filter(|g| g.link_mute && !g.clutched_tracks.contains(&tid))
            .flat_map(|g| {
                g.member_tracks
                    .iter()
                    .copied()
                    .filter(|id| *id != tid && !g.clutched_tracks.contains(id))
            })
            .collect();
        for m in peers {
            if let Some(t) = self.tracks.get_mut(&m) {
                t.local_mute = muted;
            }
        }
        Ok(())
    }
    pub fn set_track_solo(&mut self, tid: TrackId, solo: bool) -> VcaResult<()> {
        let _ = self.trk(tid)?;
        if solo && matches!(self.config.solo_mode, SoloMode::ExclusiveSolo) {
            self.clear_solos();
        }
        self.trk_m(tid)?.local_solo = solo;
        Ok(())
    }
    pub fn set_track_solo_safe(&mut self, tid: TrackId, v: bool) -> VcaResult<()> {
        self.trk_m(tid)?.solo_safe = v;
        Ok(())
    }
    pub fn upsert_track_automation_point(
        &mut self,
        tid: TrackId,
        pt: AutomationPoint,
    ) -> VcaResult<()> {
        self.trk_m(tid)?.volume_lane.upsert_point(pt);
        Ok(())
    }
    pub fn set_vca_fader(&mut self, vid: VcaGroupId, f: GainDb) -> VcaResult<()> {
        self.vca_m(vid)?.fader_db = f;
        Ok(())
    }
    pub fn set_vca_mute(&mut self, vid: VcaGroupId, m: bool) -> VcaResult<()> {
        self.vca_m(vid)?.mute = m;
        Ok(())
    }
    pub fn upsert_vca_automation_point(
        &mut self,
        vid: VcaGroupId,
        pt: AutomationPoint,
    ) -> VcaResult<()> {
        self.vca_m(vid)?.volume_lane.upsert_point(pt);
        Ok(())
    }
    pub fn set_vca_solo(&mut self, vid: VcaGroupId, solo: bool) -> VcaResult<()> {
        let _ = self.vca_m(vid)?;
        if solo && matches!(self.config.solo_mode, SoloMode::ExclusiveSolo) {
            self.clear_solos();
        }
        self.vca_m(vid)?.solo = solo;
        Ok(())
    }
    pub fn set_vca_locked(&mut self, vid: VcaGroupId, locked: bool) -> VcaResult<()> {
        self.vcas.get_mut(&vid).ok_or(nf("VCA 编组", vid.0))?.locked = locked;
        Ok(())
    }
    pub fn assign_track_to_vca(&mut self, tid: TrackId, vid: VcaGroupId) -> VcaResult<()> {
        let _ = self.trk(tid)?;
        self.vca_m(vid)?.member_tracks.insert(tid);
        self.trk_m(tid)?.member_of_vcas.insert(vid);
        Ok(())
    }
    pub fn attach_child_vca(&mut self, p: VcaGroupId, c: VcaGroupId) -> VcaResult<()> {
        let _ = self.vca_m(p)?;
        let _ = self.vca_m(c)?;
        if p == c || self.is_ancestor(c, p) {
            return Err(ErrSpec::VcaCycleDetected(p, c));
        }
        if self.dag_span(p, true) + 1 + self.dag_span(c, false) > self.config.max_nesting_depth {
            return Err(ErrSpec::NestingDepthExceeded(
                c,
                self.config.max_nesting_depth,
            ));
        }
        self.vca_m(p)?.child_vcas.insert(c);
        self.vca_m(c)?.parent_vcas.insert(p);
        Ok(())
    }
    fn is_ancestor(&self, cand: VcaGroupId, node: VcaGroupId) -> bool {
        let (mut st, mut seen) = (vec![node], BTreeSet::new());
        while let Some(u) = st.pop() {
            if u == cand {
                return true;
            }
            if seen.insert(u)
                && let Some(v) = self.vcas.get(&u)
            {
                st.extend(&v.parent_vcas);
            }
        }
        false
    }
    fn dag_span(&self, vid: VcaGroupId, up: bool) -> usize {
        let (mut st, mut best, mut mx) = (vec![(vid, 0usize)], BTreeMap::new(), 0usize);
        while let Some((u, d)) = st.pop() {
            if best.get(&u).is_some_and(|&p| p >= d) {
                continue;
            }
            best.insert(u, d);
            mx = mx.max(d);
            if let Some(v) = self.vcas.get(&u) {
                st.extend(
                    (if up { &v.parent_vcas } else { &v.child_vcas })
                        .iter()
                        .map(|&n| (n, d + 1)),
                );
            }
        }
        mx
    }
    pub fn vca_nesting_depth(&self, vid: VcaGroupId) -> VcaResult<usize> {
        let _ = self.vca_r(vid)?;
        Ok(self.dag_span(vid, true))
    }
    pub fn collect_effective_member_tracks(
        &self,
        vid: VcaGroupId,
        nested: bool,
    ) -> VcaResult<BTreeSet<TrackId>> {
        let root = self.vca_r(vid)?;
        let (mut out, mut st, mut seen) = (root.member_tracks.clone(), Vec::new(), BTreeSet::new());
        if nested {
            st.extend(&root.child_vcas);
        }
        while let Some(u) = st.pop() {
            if seen.insert(u)
                && let Some(v) = self.vcas.get(&u)
            {
                out.extend(&v.member_tracks);
                st.extend(&v.child_vcas);
            }
        }
        Ok(out)
    }
    pub fn topological_vca_order(&self) -> Vec<VcaGroupId> {
        let mut deg: BTreeMap<_, _> = self
            .vcas
            .iter()
            .map(|(&id, v)| (id, v.parent_vcas.len()))
            .collect();
        let mut q: BTreeSet<_> = deg
            .iter()
            .filter_map(|(&id, &d)| (d == 0).then_some(id))
            .collect();
        let mut out = Vec::with_capacity(self.vcas.len());
        while let Some(u) = q.pop_first() {
            out.push(u);
            for &c in self.vcas.get(&u).into_iter().flat_map(|v| &v.child_vcas) {
                if let Some(d) = deg.get_mut(&c) {
                    *d = d.saturating_sub(1);
                    if *d == 0 {
                        q.insert(c);
                    }
                }
            }
        }
        out
    }
    fn vca_weights(&self, t: &ChannelStripNode) -> BTreeMap<VcaGroupId, usize> {
        let (mut w, mut st): (BTreeMap<_, usize>, Vec<_>) =
            (BTreeMap::new(), t.member_of_vcas.iter().copied().collect());
        let dedup = matches!(
            self.config.diamond_policy,
            VcaDiamondSummingPolicy::DeduplicateAncestors
        );
        while let Some(u) = st.pop() {
            if dedup && w.contains_key(&u) {
                continue;
            }
            *w.entry(u).or_insert(0) += 1;
            if let Some(v) = self.vcas.get(&u) {
                st.extend(&v.parent_vcas);
            }
        }
        w
    }
    pub fn compute_track_effective_gain(
        &self,
        tid: TrackId,
    ) -> VcaResult<EffectiveTrackGainReport> {
        self.compute_track_effective_gain_at(tid, None)
    }
    pub fn compute_track_effective_gain_at(
        &self,
        tid: TrackId,
        tick: Option<u64>,
    ) -> VcaResult<EffectiveTrackGainReport> {
        let t = self.trk(tid)?;
        let local = t.volume_lane.sample_or(tick, t.base_fader_db);
        let (mut contrib, mut off, mut sil, mut vmute) = (BTreeMap::new(), 0.0, false, false);
        for (vid, m) in self.vca_weights(t) {
            if let Some(v) = self.vcas.get(&vid) {
                vmute |= v.mute;
                let g = v.volume_lane.sample_or(tick, v.fader_db);
                sil |= g.is_silence();
                let sc = g.value() * (m as f64);
                contrib.insert(vid, sc);
                off += sc;
            }
        }
        let (eff, sat) = if sil {
            (GainDb::silence(), false)
        } else {
            local.add_clamped(off)?
        };
        let mut sends = BTreeMap::new();
        for (&sid, s) in &t.sends {
            let raw = s.automation_lane.sample_or(tick, s.level_db);
            let post = s.tap_point.is_post_fader();
            let muted = s.muted || (post && s.follow_vca_mute && (t.local_mute || vmute || sil));
            let (lvl, ssat) = match (post && s.follow_vca_fader, sil) {
                (true, true) => (GainDb::silence(), false),
                (true, false) => raw.add_clamped(off)?,
                (false, _) => (raw, false),
            };
            sends.insert(
                sid,
                EffectiveSendState {
                    effective_level_db: lvl,
                    effective_muted: muted,
                    saturated: ssat,
                },
            );
        }
        Ok(EffectiveTrackGainReport {
            total_vca_offset_db: off,
            effective_fader_db: eff,
            forced_silence_by_vca: sil,
            saturated: sat,
            vca_contributions: contrib,
            send_states: sends,
        })
    }
    pub fn evaluate_mix_bus_arbitration(&self) -> VcaResult<MixBusArbitrationSnapshot> {
        let any_solo =
            self.tracks.values().any(|t| t.local_solo) || self.vcas.values().any(|v| v.solo);
        let sip = any_solo
            && matches!(
                self.config.solo_mode,
                SoloMode::SoloInPlace | SoloMode::ExclusiveSolo
            );
        let (mut ch, mut aud_n, mut mut_n, mut sol_n) = (BTreeMap::new(), 0, 0, 0);
        for (&tid, t) in &self.tracks {
            let rep = self.compute_track_effective_gain(tid)?;
            let (mut sv, mut mv) = (BTreeSet::new(), BTreeSet::new());
            for vid in self.vca_weights(t).into_keys() {
                if let Some(v) = self.vcas.get(&vid) {
                    if v.solo {
                        sv.insert(vid);
                    }
                    if v.mute {
                        mv.insert(vid);
                    }
                }
            }
            let solo_state = match (t.local_solo, !sv.is_empty()) {
                (true, true) => EffectiveSoloState::LocalAndVcaSolo { source_vcas: sv },
                (true, false) => EffectiveSoloState::LocalSolo,
                (false, true) => EffectiveSoloState::VcaCascadedSolo { source_vcas: sv },
                (false, false) if t.solo_safe => EffectiveSoloState::SoloSafeProtected,
                (false, false) => EffectiveSoloState::None,
            };
            let soloed = solo_state.is_soloed();
            sol_n += usize::from(soloed);
            let ovr = soloed
                && matches!(
                    self.config.mute_solo_conflict,
                    MuteSoloConflictPolicy::SoloOverridesVcaMute
                );
            let mute_state = match (t.local_mute, !mv.is_empty() && !ovr) {
                (true, true) => EffectiveMuteState::LocalAndVcaMuted { source_vcas: mv },
                (true, false) => EffectiveMuteState::LocalMuted,
                (false, true) => EffectiveMuteState::VcaMuted { source_vcas: mv },
                (false, false) if sip && !soloed && !t.solo_safe => {
                    EffectiveMuteState::ImplicitSoloMuted
                }
                (false, false) => EffectiveMuteState::Audible,
            };
            let audible = matches!(mute_state, EffectiveMuteState::Audible)
                && !rep.effective_fader_db.is_silence();
            aud_n += usize::from(audible);
            mut_n += usize::from(!audible);
            ch.insert(
                tid,
                EffectiveChannelState {
                    gain_report: rep,
                    mute_state,
                    solo_state,
                    audible,
                },
            );
        }
        Ok(MixBusArbitrationSnapshot {
            any_solo_active: any_solo,
            audible_track_count: aud_n,
            muted_track_count: mut_n,
            soloed_track_count: sol_n,
            channels: ch,
        })
    }
    pub fn create_link_group(
        &mut self,
        gid: LinkGroupId,
        name: impl Into<String>,
        mode: FaderLinkMode,
        link_mute: bool,
        _link_solo: bool,
    ) -> VcaResult<()> {
        if self.link_groups.contains_key(&gid) {
            return Err(ErrSpec::DuplicateEntity("推子联动编组", gid.0));
        }
        check_name(name, "推子联动编组名称不能为空")?;
        self.link_groups.insert(
            gid,
            FaderLinkGroup {
                mode,
                link_mute,
                ..Default::default()
            },
        );
        Ok(())
    }
    pub fn add_track_to_link_group(&mut self, gid: LinkGroupId, tid: TrackId) -> VcaResult<()> {
        let _ = self.trk(tid)?;
        self.lg_m(gid)?.member_tracks.insert(tid);
        self.trk_m(tid)?.link_groups.insert(gid);
        Ok(())
    }
    pub fn set_link_clutch(
        &mut self,
        gid: LinkGroupId,
        tid: TrackId,
        clutched: bool,
    ) -> VcaResult<()> {
        let g = self.lg_m(gid)?;
        if !g.member_tracks.contains(&tid) {
            return Err(ErrSpec::InvalidInput("轨道不属于指定推子联动编组"));
        }
        if clutched {
            g.clutched_tracks.insert(tid);
        } else {
            g.clutched_tracks.remove(&tid);
        }
        Ok(())
    }
    pub fn move_linked_track_fader(
        &mut self,
        gid: LinkGroupId,
        drv: TrackId,
        delta: f64,
    ) -> VcaResult<BTreeMap<TrackId, GainDb>> {
        let g = self
            .link_groups
            .get(&gid)
            .ok_or(nf("推子联动编组", gid.0))?;
        if !g.member_tracks.contains(&drv) {
            return Err(ErrSpec::InvalidInput("主控轨道不属于指定联动编组"));
        }
        let (new_d, mode) = (self.trk(drv)?.base_fader_db.add_clamped(delta)?.0, g.mode);
        let peers: Vec<_> = if !g.clutched_tracks.contains(&drv) {
            g.member_tracks
                .iter()
                .copied()
                .filter(|id| *id != drv && !g.clutched_tracks.contains(id))
                .collect()
        } else {
            Vec::new()
        };
        self.trk_m(drv)?.base_fader_db = new_d;
        let mut out = BTreeMap::from([(drv, new_d)]);
        for mid in peers {
            if let Some(m) = self.tracks.get_mut(&mid) {
                let next = match mode {
                    FaderLinkMode::RelativeDb => m.base_fader_db.add_clamped(delta)?.0,
                    FaderLinkMode::AbsoluteMatch => new_d,
                };
                m.base_fader_db = next;
                out.insert(mid, next);
            }
        }
        Ok(out)
    }
    pub fn configure_spill(
        &mut self,
        placement: SpillMasterPlacement,
        ordering: SpillMemberOrdering,
        nested: bool,
    ) {
        (
            self.spill_placement,
            self.spill_ordering,
            self.spill_include_nested,
        ) = (placement, ordering, nested);
    }
    pub fn spill_vca(&mut self, vid: VcaGroupId) -> VcaResult<SpillConsoleLayout> {
        let _ = self.vca_r(vid)?;
        self.drill_stack = vec![vid];
        self.build_spill_layout()
    }
    pub fn pop_spill_level(&mut self) -> VcaResult<SpillConsoleLayout> {
        if self.drill_stack.pop().is_none() {
            return Err(ErrSpec::SpillStackEmpty);
        }
        self.build_spill_layout()
    }
    pub fn exit_spill(&mut self) -> VcaResult<SpillConsoleLayout> {
        self.drill_stack.clear();
        self.build_spill_layout()
    }
    pub fn drill_into_child_vca(&mut self, child: VcaGroupId) -> VcaResult<SpillConsoleLayout> {
        let &curr = self.drill_stack.last().ok_or(ErrSpec::SpillStackEmpty)?;
        if !self.vca_r(curr)?.child_vcas.contains(&child) {
            return Err(ErrSpec::InvalidInput(
                "目标 VCA 不是当前展开 VCA 的直属子编组",
            ));
        }
        self.drill_stack.push(child);
        self.build_spill_layout()
    }
    pub fn set_spill_pin(&mut self, tid: TrackId, pinned: bool) -> VcaResult<()> {
        let _ = self.trk(tid)?;
        if pinned {
            self.pinned_tracks.insert(tid);
        } else {
            self.pinned_tracks.remove(&tid);
        }
        Ok(())
    }
    pub fn build_spill_layout(&self) -> VcaResult<SpillConsoleLayout> {
        let state = match self.drill_stack.as_slice() {
            [] => SpillViewState::Overview,
            [a] if self.pinned_tracks.is_empty() => {
                SpillViewState::SingleVcaSpill { active_vca: *a }
            }
            [a] => SpillViewState::PinnedComparison {
                active_vca: *a,
                pinned_count: self.pinned_tracks.len(),
            },
            _ => SpillViewState::NestedDrillDown {
                stack: self.drill_stack.clone(),
            },
        };
        let Some(&act) = self.drill_stack.last() else {
            let visible_slots = self
                .vcas
                .keys()
                .map(|id| slot(SpillSlotKind::SpillMasterVca, id.0, 0))
                .chain(
                    self.tracks
                        .keys()
                        .map(|id| slot(SpillSlotKind::OverviewTrack, id.0, 0)),
                )
                .collect();
            return Ok(SpillConsoleLayout {
                state,
                visible_slots,
                hidden_track_count: 0,
                drill_breadcrumb: Vec::new(),
            });
        };
        let _ = self.vca_r(act)?;
        let (mut slots, mut vis) = (Vec::new(), BTreeSet::new());
        let master = slot(SpillSlotKind::SpillMasterVca, act.0, 0);
        if matches!(self.spill_placement, SpillMasterPlacement::LeftEdge) {
            slots.push(master.clone());
        }
        if matches!(self.spill_ordering, SpillMemberOrdering::NestedHierarchy) {
            let (mut st, mut seen) = (vec![(act, 0usize)], BTreeSet::new());
            while let Some((vid, d)) = st.pop() {
                if !seen.insert(vid) {
                    continue;
                }
                let Some(n) = self.vcas.get(&vid) else {
                    continue;
                };
                if d > 0 {
                    slots.push(slot(SpillSlotKind::NestedChildVca, vid.0, d));
                }
                for &tid in &n.member_tracks {
                    if vis.insert(tid) {
                        slots.push(slot(SpillSlotKind::MemberTrack, tid.0, d + 1));
                    }
                }
                if self.spill_include_nested {
                    st.extend(n.child_vcas.iter().rev().map(|&c| (c, d + 1)));
                }
            }
        } else {
            let mut ord: Vec<_> = self
                .collect_effective_member_tracks(act, self.spill_include_nested)?
                .into_iter()
                .filter_map(|id| self.tracks.get(&id).map(|t| (id, t.base_fader_db.value())))
                .collect();
            ord.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            for (tid, _) in ord {
                if vis.insert(tid) {
                    slots.push(slot(SpillSlotKind::MemberTrack, tid.0, 1));
                }
            }
        }
        for &pid in &self.pinned_tracks {
            if vis.insert(pid) {
                slots.push(slot(SpillSlotKind::PinnedReferenceTrack, pid.0, 0));
            }
        }
        if matches!(self.spill_placement, SpillMasterPlacement::RightEdge) {
            slots.push(master);
        }
        Ok(SpillConsoleLayout {
            state,
            visible_slots: slots,
            hidden_track_count: self.tracks.len().saturating_sub(vis.len()),
            drill_breadcrumb: self.drill_stack.clone(),
        })
    }
    pub fn plan_coalesce(&mut self, req: CoalesceRequest) -> VcaResult<CoalesceJobId> {
        if !req.thin_tolerance_db.is_finite() || req.thin_tolerance_db < 0.0 {
            return Err(ErrSpec::InvalidInput("抽稀容差必须为非负有限值"));
        }
        let vca = self.vca_r(req.target_vca)?;
        if vca.locked {
            return Err(ErrSpec::VcaLocked(req.target_vca));
        }
        if matches!(req.reset_mode, CoalesceResetMode::ResetVcaAndRemoveGroup)
            && (req.range.is_some() || !vca.child_vcas.is_empty())
        {
            return Err(ErrSpec::CoalescePreconditionFailed(
                "局部区间烘焙或存在子编组时禁止同步移除 VCA",
            ));
        }
        let target_members =
            self.collect_effective_member_tracks(req.target_vca, req.include_nested_members)?;
        if target_members.is_empty() {
            return Err(ErrSpec::CoalescePreconditionFailed(
                "目标 VCA 无可烘焙成员轨道",
            ));
        }
        let jid = CoalesceJobId(self.next_job_seq);
        self.next_job_seq += 1;
        self.coalesce_jobs.insert(
            jid,
            CoalesceJobRecord {
                request: req,
                phase: CoalescePhase::Planned,
                target_members,
                rollback_snapshot: None,
            },
        );
        Ok(jid)
    }
    fn require_job(
        &self,
        jid: CoalesceJobId,
        att: CoalescePhase,
        pre: bool,
    ) -> VcaResult<&CoalesceJobRecord> {
        let r = self.coalesce_jobs.get(&jid).ok_or(nf("烘焙任务", jid.0))?;
        let ok = if pre {
            matches!(r.phase, CoalescePhase::Planned | CoalescePhase::Simulated)
        } else {
            matches!(r.phase, CoalescePhase::Committed)
        };
        if !ok {
            return Err(ErrSpec::InvalidCoalesceTransition(jid, r.phase, att));
        }
        Ok(r)
    }
    pub fn simulate_coalesce(&mut self, jid: CoalesceJobId) -> VcaResult<CoalesceSimulationReport> {
        let rec = self.require_job(jid, CoalescePhase::Simulated, true)?;
        let (_, rep) = self.compute_coalesce_plan(&rec.request, &rec.target_members)?;
        if let Some(r) = self.coalesce_jobs.get_mut(&jid) {
            r.phase = CoalescePhase::Simulated;
        }
        Ok(rep)
    }
    pub fn commit_coalesce(&mut self, jid: CoalesceJobId) -> VcaResult<CoalesceAuditReport> {
        let (req, mem) = {
            let r = self.require_job(jid, CoalescePhase::Committed, true)?;
            (r.request.clone(), r.target_members.clone())
        };
        let _ = self.vca_m(req.target_vca)?;
        let (upd, mut rep) = self.compute_coalesce_plan(&req, &mem)?;
        let sid = SnapshotId(self.next_snapshot_seq);
        self.next_snapshot_seq += 1;
        let snap = (self.tracks.clone(), self.vcas.clone());
        self.tracks.extend(upd);
        if let Some(v) = self.vcas.get_mut(&req.target_vca) {
            if req.range.is_none() {
                v.fader_db = GainDb::unity();
            }
            v.volume_lane.set_range_constant(req.range, GainDb::unity());
        }
        if !matches!(req.reset_mode, CoalesceResetMode::ResetVcaToUnityKeepLinks) {
            for &tid in &mem {
                if let Some(t) = self.tracks.get_mut(&tid) {
                    t.member_of_vcas.remove(&req.target_vca);
                }
            }
            if let Some(v) = self.vcas.get_mut(&req.target_vca) {
                v.member_tracks.retain(|id| !mem.contains(id));
            }
            if matches!(req.reset_mode, CoalesceResetMode::ResetVcaAndRemoveGroup) {
                self.remove_vca(req.target_vca)?;
            }
        }
        if let Some(r) = self.coalesce_jobs.get_mut(&jid) {
            r.phase = CoalescePhase::Committed;
            r.rollback_snapshot = Some(snap);
        }
        rep.snapshot_id = Some(sid);
        Ok(rep)
    }
    pub fn rollback_coalesce(&mut self, jid: CoalesceJobId) -> VcaResult<()> {
        let (t, v) = self
            .require_job(jid, CoalescePhase::RolledBack, false)?
            .rollback_snapshot
            .clone()
            .ok_or(nf("回滚快照", jid.0))?;
        (self.tracks, self.vcas) = (t, v);
        if let Some(r) = self.coalesce_jobs.get_mut(&jid) {
            r.phase = CoalescePhase::RolledBack;
        }
        Ok(())
    }
    fn compute_coalesce_plan(
        &self,
        req: &CoalesceRequest,
        mem: &BTreeSet<TrackId>,
    ) -> VcaResult<(BTreeMap<TrackId, ChannelStripNode>, CoalesceReport)> {
        let vca = self.vca_r(req.target_vca)?;
        let (mut upd, mut sends, mut thin, mut sat, mut err) = (BTreeMap::new(), 0, 0, 0, 0.0_f64);
        let ticks = vca.volume_lane.collect_ticks(req.range);
        for &tid in mem {
            let orig = self.trk(tid)?;
            let Some(&m) = self.vca_weights(orig).get(&req.target_vca) else {
                continue;
            };
            let mut next = orig.clone();
            let (th, s, e) = bake(
                &mut next.base_fader_db,
                &mut next.volume_lane,
                vca,
                &ticks,
                m as f64,
                req.range,
                req.thin_tolerance_db,
            )?;
            (thin, sat, err) = (thin + th, sat + s, err.max(e));
            if req.coalesce_post_fader_sends {
                for sm in next
                    .sends
                    .values_mut()
                    .filter(|s| s.tap_point.is_post_fader() && s.follow_vca_fader)
                {
                    let (_, ss, se) = bake(
                        &mut sm.level_db,
                        &mut sm.automation_lane,
                        vca,
                        &ticks,
                        m as f64,
                        req.range,
                        0.0,
                    )?;
                    (sat, err, sends) = (sat + ss, err.max(se), sends + 1);
                }
            }
            upd.insert(tid, next);
        }
        let n = upd.len();
        Ok((
            upd,
            CoalesceReport {
                snapshot_id: None,
                baked_track_count: n,
                baked_send_count: sends,
                total_thinned_points: thin,
                total_saturated_points: sat,
                max_abs_error_db: err,
                lossless_verified: sat == 0 && err <= EPS_DB,
            },
        ))
    }
}

fn nf(k: &'static str, id: u64) -> ErrSpec {
    ErrSpec::EntityNotFound(k, id)
}
fn check_name(name: impl Into<String>, msg: &'static str) -> VcaResult<()> {
    if name.into().trim().is_empty() {
        Err(ErrSpec::InvalidInput(msg))
    } else {
        Ok(())
    }
}
fn slot(kind: SpillSlotKind, entity_id: u64, indent_level: usize) -> SpillStripSlot {
    SpillStripSlot {
        kind,
        entity_id,
        indent_level,
    }
}
fn bake(
    base: &mut GainDb,
    lane: &mut AutomationLane,
    vca: &VcaMasterNode,
    v_ticks: &BTreeSet<u64>,
    mult: f64,
    range: Option<TimeRangeTicks>,
    tol: f64,
) -> VcaResult<(usize, usize, f64)> {
    let orig_base = *base;
    let (new_b, bsat) = match (range.is_some(), vca.fader_db.is_silence()) {
        (true, _) => (orig_base, false),
        (false, true) => (GainDb::silence(), false),
        (false, false) => orig_base.add_clamped(vca.fader_db.value() * mult)?,
    };
    *base = new_b;
    let mut ticks = lane.collect_ticks(range);
    ticks.extend(v_ticks);
    if ticks.is_empty() {
        return Ok((0, usize::from(bsat), 0.0));
    }
    let (mut pts, mut sat, mut err) = (Vec::with_capacity(ticks.len()), usize::from(bsat), 0.0_f64);
    for tick in ticks {
        let vt = vca.volume_lane.sample_or(Some(tick), vca.fader_db);
        let mt = lane.sample_at(tick, orig_base);
        let (bk, s) = if vt.is_silence() {
            (GainDb::silence(), false)
        } else {
            mt.add_clamped(vt.value() * mult)?
        };
        if s {
            sat += 1;
        } else if !vt.is_silence() && !mt.is_silence() {
            err = err.max((bk.value() - (mt.value() + vt.value() * mult)).abs());
        }
        pts.push(AutomationPoint::new(tick, bk));
    }
    if let Some(r) = range {
        lane.points.retain(|t, _| !r.contains(*t));
    }
    pts.into_iter().for_each(|pt| lane.upsert_point(pt));
    Ok((if tol > 0.0 { lane.thin_points(tol)? } else { 0 }, sat, err))
}

#[cfg(test)]
mod tests;
