use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_GROUP_SLOTS: u8 = 64;
const MAX_SUSPEND_STACK_DEPTH: usize = 32;
const DEFAULT_MIN_FADER_DB: f64 = -144.0;
const DEFAULT_MAX_FADER_DB: f64 = 12.0;
const DEFAULT_UNITY_DB: f64 = 0.0;
const DB_EPSILON: f64 = 1e-9;
pub fn max_group_slots() -> u8 {
    MAX_GROUP_SLOTS
}
pub fn max_suspend_stack_depth() -> usize {
    MAX_SUSPEND_STACK_DEPTH
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct TrackId(pub u32);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GroupId(pub u32);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u32);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SuspendToken(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GroupSlot(u8);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GroupPriority(pub u16);
impl GroupSlot {
    pub fn new(slot: u8) -> Result<Self, MatrixError> {
        if slot >= MAX_GROUP_SLOTS {
            return Err(MatrixError::GroupSlotOutOfRange {
                slot,
                limit: MAX_GROUP_SLOTS,
            });
        }
        Ok(Self(slot))
    }
    pub fn index(self) -> u8 {
        self.0
    }
    pub fn bit(self) -> u64 {
        1u64 << self.0
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GroupMask(u64);
impl GroupMask {
    pub fn empty() -> Self {
        Self(0)
    }
    pub fn raw(self) -> u64 {
        self.0
    }
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
    pub fn count(self) -> u32 {
        self.0.count_ones()
    }
    pub fn contains(self, slot: GroupSlot) -> bool {
        (self.0 & slot.bit()) != 0
    }
    pub fn insert(&mut self, slot: GroupSlot) {
        self.0 |= slot.bit();
    }
    pub fn remove(&mut self, slot: GroupSlot) {
        self.0 &= !slot.bit();
    }
    pub fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
    pub fn intersection(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }
    pub fn difference(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }
    pub fn lowest_slot(self) -> Option<GroupSlot> {
        (self.0 != 0).then(|| GroupSlot(self.0.trailing_zeros() as u8))
    }
    pub fn slots(self) -> Vec<GroupSlot> {
        (0..MAX_GROUP_SLOTS)
            .filter(|&i| (self.0 & (1u64 << i)) != 0)
            .map(GroupSlot)
            .collect()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LinkAttribute {
    VolumeFader,
    Mute,
    Solo,
    RecordArm,
    ClipSelection,
    ClipEditOffset,
    PhaseLock,
    Pan,
    InputMonitor,
    AutomationMode,
}

impl LinkAttribute {
    pub fn bit(self) -> u32 {
        1u32 << (self as u32)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LinkAttributeMask(u32);
impl LinkAttributeMask {
    pub fn from_attr(attr: LinkAttribute) -> Self {
        Self(attr.bit())
    }
    pub fn from_attrs(attrs: &[LinkAttribute]) -> Self {
        Self(attrs.iter().fold(0u32, |acc, a| acc | a.bit()))
    }
    pub fn full() -> Self {
        Self((1u32 << 10) - 1)
    }
    pub fn contains(self, attr: LinkAttribute) -> bool {
        (self.0 & attr.bit()) != 0
    }
    pub fn with(self, attr: LinkAttribute) -> Self {
        Self(self.0 | attr.bit())
    }
    pub fn without(self, attr: LinkAttribute) -> Self {
        Self(self.0 & !attr.bit())
    }
    pub fn count(self) -> u32 {
        self.0.count_ones()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupDomain {
    EditOnly,
    MixOnly,
    EditAndMix,
    MasterControl,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaderLinkMode {
    RelativeDbOffset,
    ProportionalTaper,
    AbsoluteMatch,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClampRecoveryPolicy {
    ShadowVirtualAnchor,
    ImmediateStepClamp,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToggleLinkBehavior {
    AbsoluteMirror,
    RelativeInvert,
    LeaderOnly,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseLockMode {
    Disabled,
    ClampGroupToSafestDelta,
    RejectOnBoundary,
}

type FollowMap = BTreeMap<TrackId, GroupId>;
type Conflicts = Vec<IntersectionConflictRecord>;
type AutoMap = BTreeMap<TrackId, AutomationWriteMode>;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConflictResolutionPolicy {
    #[default]
    HighestPriorityWins,
    MostSpecificGroupWins,
    LeaderPrimaryGroupWins,
    RejectAmbiguousIntersection,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AutomationWriteMode {
    #[default]
    Read,
    Touch,
    Latch,
    Write,
    Trim,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaderBounds {
    pub min_db: f64,
    pub max_db: f64,
    pub unity_db: f64,
}

impl Default for FaderBounds {
    fn default() -> Self {
        Self {
            min_db: DEFAULT_MIN_FADER_DB,
            max_db: DEFAULT_MAX_FADER_DB,
            unity_db: DEFAULT_UNITY_DB,
        }
    }
}

impl FaderBounds {
    pub fn new(min_db: f64, max_db: f64, unity_db: f64) -> Result<Self, MatrixError> {
        let valid = min_db.is_finite()
            && max_db.is_finite()
            && unity_db.is_finite()
            && min_db < max_db
            && unity_db >= min_db
            && unity_db <= max_db;
        if !valid {
            return Err(MatrixError::InvalidFaderBounds(min_db, max_db, unity_db));
        }
        Ok(Self {
            min_db,
            max_db,
            unity_db,
        })
    }
    pub fn clamp(&self, db: f64) -> f64 {
        db.clamp(self.min_db, self.max_db)
    }
    fn db_to_taper(&self, db: f64) -> f64 {
        ((self.clamp(db) - self.min_db) / (self.max_db - self.min_db))
            .clamp(0.0, 1.0)
            .powf(1.5)
    }
    fn taper_to_db(&self, taper: f64) -> f64 {
        self.clamp(
            self.min_db + taper.clamp(0.0, 1.0).powf(2.0 / 3.0) * (self.max_db - self.min_db),
        )
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct GroupLinkPolicy {
    pub domain: GroupDomain,
    pub priority: GroupPriority,
    pub enabled_attrs: LinkAttributeMask,
    pub fader_mode: FaderLinkMode,
    pub clamp_recovery: ClampRecoveryPolicy,
    pub toggle_behavior: ToggleLinkBehavior,
    pub phase_lock_mode: PhaseLockMode,
    pub phase_tolerance_samples: u64,
    pub follow_global_suspend: bool,
}

impl GroupLinkPolicy {
    fn preset(
        domain: GroupDomain,
        priority: u16,
        attrs: &[LinkAttribute],
        phase_lock: bool,
    ) -> Self {
        Self {
            domain,
            priority: GroupPriority(priority),
            enabled_attrs: LinkAttributeMask::from_attrs(attrs),
            fader_mode: FaderLinkMode::RelativeDbOffset,
            clamp_recovery: ClampRecoveryPolicy::ShadowVirtualAnchor,
            toggle_behavior: ToggleLinkBehavior::AbsoluteMirror,
            phase_lock_mode: if phase_lock {
                PhaseLockMode::ClampGroupToSafestDelta
            } else {
                PhaseLockMode::Disabled
            },
            phase_tolerance_samples: 0,
            follow_global_suspend: true,
        }
    }
    pub fn mix_group(priority: u16) -> Self {
        use LinkAttribute::*;
        Self::preset(
            GroupDomain::MixOnly,
            priority,
            &[VolumeFader, Mute, Solo, RecordArm, Pan, InputMonitor],
            false,
        )
    }
    pub fn edit_group(priority: u16, phase_lock: bool) -> Self {
        use LinkAttribute::*;
        let attrs: &[LinkAttribute] = if phase_lock {
            &[ClipSelection, ClipEditOffset, PhaseLock]
        } else {
            &[ClipSelection, ClipEditOffset]
        };
        Self::preset(GroupDomain::EditOnly, priority, attrs, phase_lock)
    }
    pub fn edit_and_mix_phase_locked(priority: u16) -> Self {
        use LinkAttribute::*;
        let a = [
            VolumeFader,
            Mute,
            Solo,
            RecordArm,
            ClipSelection,
            ClipEditOffset,
            PhaseLock,
        ];
        Self::preset(GroupDomain::EditAndMix, priority, &a, true)
    }
    fn allows_attribute(&self, attr: LinkAttribute) -> bool {
        let edit = matches!(
            attr,
            LinkAttribute::ClipSelection | LinkAttribute::ClipEditOffset | LinkAttribute::PhaseLock
        );
        self.enabled_attrs.contains(attr)
            && match self.domain {
                GroupDomain::EditOnly => edit,
                GroupDomain::MixOnly => !edit,
                GroupDomain::EditAndMix | GroupDomain::MasterControl => true,
            }
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct TrackGroupDef {
    pub id: GroupId,
    pub slot: GroupSlot,
    pub name: String,
    pub enabled: bool,
    pub policy: GroupLinkPolicy,
    pub members: BTreeSet<TrackId>,
}
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TrackChannelState {
    pub id: TrackId,
    pub name: String,
    pub fader_db: f64,
    pub mute: bool,
    pub solo: bool,
    pub solo_safe: bool,
    pub record_arm: bool,
    pub input_monitor: bool,
    pub automation_mode: AutomationWriteMode,
    pub group_mask: GroupMask,
    pub primary_group: Option<GroupId>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipSpan {
    pub clip_id: ClipId,
    pub track_id: TrackId,
    pub start_samples: i64,
    pub length_samples: u64,
    pub source_offset_samples: u64,
    pub selected: bool,
}

impl ClipSpan {
    pub fn new(
        clip_id: ClipId,
        track_id: TrackId,
        start: i64,
        len: u64,
    ) -> Result<Self, MatrixError> {
        if start < 0 || len == 0 {
            return Err(MatrixError::InvalidClipGeometry(clip_id, start, len));
        }
        Ok(Self {
            clip_id,
            track_id,
            start_samples: start,
            length_samples: len,
            source_offset_samples: 0,
            selected: false,
        })
    }
    fn end_samples(&self) -> i64 {
        self.start_samples
            .saturating_add(self.length_samples as i64)
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SuspendScope {
    GlobalAllGroups,
    SingleGroup(GroupId),
    TrackTemporaryBypass(TrackId),
    AttributeMask(LinkAttributeMask),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuspendReason {
    UserClutchShortcut,
    AltFineTrimGesture,
    AutomationTrimPass,
    SoloAuditInspection,
    ExternalControllerTouch,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuspendFrame {
    pub token: SuspendToken,
    pub scope: SuspendScope,
    pub reason: SuspendReason,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuspensionEvaluation {
    pub suspended: bool,
    pub blocking_tokens: Vec<SuspendToken>,
    pub bypassed_by_global_ignore: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntersectionConflictRecord {
    pub leader_track: TrackId,
    pub follower_track: TrackId,
    pub attribute: LinkAttribute,
    pub candidate_groups: Vec<GroupId>,
    pub winning_group: GroupId,
    pub policy_mismatch_detected: bool,
}
#[derive(Debug, Clone, PartialEq)]
struct FaderAnchorEntry {
    winning_group: Option<GroupId>,
    fader_mode: FaderLinkMode,
    clamp_recovery: ClampRecoveryPolicy,
    anchor_db: f64,
    anchor_taper: f64,
    was_clamped: bool,
}
#[derive(Debug, Clone, PartialEq)]
struct FaderGestureSession {
    session_id: u64,
    leader_track: TrackId,
    leader_anchor_db: f64,
    leader_virtual_db: f64,
    leader_anchor_taper: f64,
    entries: BTreeMap<TrackId, FaderAnchorEntry>,
    conflicts: Vec<IntersectionConflictRecord>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct FaderTrackStepResult {
    pub winning_group: Option<GroupId>,
    pub new_db: f64,
    pub virtual_db: f64,
    pub clamped_ceiling: bool,
    pub clamped_floor: bool,
    pub recovered_from_clamp: bool,
    pub residual_overflow_db: f64,
    pub residual_underflow_db: f64,
}
#[derive(Debug, Clone, PartialEq)]
pub struct FaderGestureStepReport {
    pub applied_leader_db: f64,
    pub results: BTreeMap<TrackId, FaderTrackStepResult>,
    pub conflicts: Vec<IntersectionConflictRecord>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BooleanTargetAttribute {
    Mute,
    Solo,
    RecordArm,
    InputMonitor,
}

impl BooleanTargetAttribute {
    fn as_link_attr(self) -> LinkAttribute {
        match self {
            Self::Mute => LinkAttribute::Mute,
            Self::Solo => LinkAttribute::Solo,
            Self::RecordArm => LinkAttribute::RecordArm,
            Self::InputMonitor => LinkAttribute::InputMonitor,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToggleTrackOutcome {
    pub winning_group: Option<GroupId>,
    pub new_value: bool,
    pub skipped_solo_safe: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TogglePropagationReport {
    pub outcomes: BTreeMap<TrackId, ToggleTrackOutcome>,
    pub conflicts: Vec<IntersectionConflictRecord>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipEditOperation {
    SetSelection { selected: bool },
    MoveDelta { delta_samples: i64 },
    TrimHead { delta_samples: i64 },
    TrimTail { delta_samples: i64 },
    SlipContent { delta_samples: i64 },
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipEditTrackOutcome {
    pub new_start_samples: i64,
    pub new_length_samples: u64,
    pub new_source_offset_samples: u64,
    pub new_selected: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipEditSyncReport {
    pub effective_delta_samples: i64,
    pub clamped_for_phase_lock: bool,
    pub outcomes: BTreeMap<ClipId, ClipEditTrackOutcome>,
    pub conflicts: Vec<IntersectionConflictRecord>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhaseAlignmentAudit {
    pub max_skew_samples: u64,
    pub within_tolerance: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatrixHealthReport {
    pub track_count: usize,
    pub group_count: usize,
    pub suspended_group_count: usize,
    pub phase_locked_group_count: usize,
    pub suspend_stack_depth: usize,
    pub active_fader_gesture: bool,
    pub invariant_violations: Vec<String>,
}
#[derive(Debug, Clone, PartialEq)]
pub enum MatrixError {
    GroupSlotOutOfRange {
        slot: u8,
        limit: u8,
    },
    GroupSlotAlreadyOccupied(GroupSlot, GroupId),
    DuplicateEntity(&'static str, u32),
    EntityNotFound(&'static str, u32),
    TrackNotMemberOfGroup(TrackId, GroupId),
    InvalidFaderBounds(f64, f64, f64),
    NonFiniteNumericValue(&'static str),
    InvalidClipGeometry(ClipId, i64, u64),
    SuspendStackOverflow {
        limit: usize,
    },
    SuspendTokenNotFound(SuspendToken),
    FaderGestureAlreadyActive(u64),
    FaderGestureNotActive,
    FaderGestureSessionMismatch {
        active_id: u64,
        actual_id: u64,
    },
    AmbiguousGroupIntersection {
        leader_track: TrackId,
        follower_track: TrackId,
        attribute: LinkAttribute,
        candidates: Vec<GroupId>,
    },
    PhaseLockBoundaryRejected {
        group_id: GroupId,
        blocking_clip: ClipId,
        blocking_track: TrackId,
        requested_delta: i64,
    },
}

impl fmt::Display for MatrixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GroupSlotOutOfRange { slot, limit } => {
                write!(f, "编组槽位 {} 越界，上限 {}", slot, limit)
            }
            Self::GroupSlotAlreadyOccupied(s, g) => {
                write!(f, "编组槽位 {} 已被 {:?} 占用", s.index(), g)
            }
            Self::DuplicateEntity(k, id) => write!(f, "{} {} 已存在，禁止重复注册", k, id),
            Self::EntityNotFound(k, id) => write!(f, "未找到目标{} {}", k, id),
            Self::TrackNotMemberOfGroup(t, g) => write!(f, "轨道 {:?} 不属于编组 {:?}", t, g),
            Self::InvalidFaderBounds(lo, hi, u) => {
                write!(f, "推子电平边界非法：[{}, {}]，基准 {}", lo, hi, u)
            }
            Self::NonFiniteNumericValue(field) => write!(f, "字段「{}」包含非有限浮点数值", field),
            Self::InvalidClipGeometry(c, s, l) => {
                write!(f, "片段 {:?} 几何非法：起点 {} 长度 {}", c, s, l)
            }
            Self::SuspendStackOverflow { limit } => {
                write!(f, "临时暂停栈深度已达上限 {} 层", limit)
            }
            Self::SuspendTokenNotFound(tok) => write!(f, "未找到临时暂停令牌 {:?}", tok),
            Self::FaderGestureAlreadyActive(id) => write!(f, "已有活动推子手势会话 {}", id),
            Self::FaderGestureNotActive => write!(f, "当前不存在活动推子手势会话"),
            Self::FaderGestureSessionMismatch {
                active_id: a,
                actual_id: b,
            } => write!(f, "推子手势会话不匹配：活动 {}，传入 {}", a, b),
            Self::AmbiguousGroupIntersection {
                leader_track: l,
                follower_track: fl,
                attribute: a,
                candidates: c,
            } => write!(f, "多组交集冲突：{:?}->{:?} {:?} {:?}", l, fl, a, c),
            Self::PhaseLockBoundaryRejected {
                group_id: g,
                blocking_clip: c,
                blocking_track: t,
                requested_delta: d,
            } => write!(f, "相位锁定拒止：{:?}/{:?}/{:?} 偏移 {}", g, t, c, d),
        }
    }
}

impl std::error::Error for MatrixError {}
#[derive(Debug, Clone, Default)]
pub struct TrackGroupEditLinkMatrix {
    fader_bounds: FaderBounds,
    conflict_policy: ConflictResolutionPolicy,
    min_clip_samples: u64,
    tracks: BTreeMap<TrackId, TrackChannelState>,
    groups: BTreeMap<GroupId, TrackGroupDef>,
    slot_owners: BTreeMap<GroupSlot, GroupId>,
    clips: BTreeMap<ClipId, ClipSpan>,
    suspend_stack: Vec<SuspendFrame>,
    next_suspend_token: u64,
    next_gesture_session: u64,
    active_gesture: Option<FaderGestureSession>,
}

impl TrackGroupEditLinkMatrix {
    pub fn new(fader_bounds: FaderBounds, conflict_policy: ConflictResolutionPolicy) -> Self {
        Self {
            fader_bounds,
            conflict_policy,
            min_clip_samples: 1,
            next_suspend_token: 1,
            next_gesture_session: 1,
            ..Self::default()
        }
    }
    pub fn with_defaults() -> Self {
        Self::new(FaderBounds::default(), ConflictResolutionPolicy::default())
    }
    fn track_ref(&self, id: TrackId) -> Result<&TrackChannelState, MatrixError> {
        self.tracks
            .get(&id)
            .ok_or(MatrixError::EntityNotFound("轨道", id.0))
    }
    fn track_mut(&mut self, id: TrackId) -> Result<&mut TrackChannelState, MatrixError> {
        self.tracks
            .get_mut(&id)
            .ok_or(MatrixError::EntityNotFound("轨道", id.0))
    }
    fn group_ref(&self, id: GroupId) -> Result<&TrackGroupDef, MatrixError> {
        self.groups
            .get(&id)
            .ok_or(MatrixError::EntityNotFound("编组", id.0))
    }
    fn group_mut(&mut self, id: GroupId) -> Result<&mut TrackGroupDef, MatrixError> {
        self.groups
            .get_mut(&id)
            .ok_or(MatrixError::EntityNotFound("编组", id.0))
    }
    pub fn set_conflict_policy(&mut self, policy: ConflictResolutionPolicy) {
        self.conflict_policy = policy;
    }
    pub fn set_min_clip_samples(&mut self, min_samples: u64) {
        self.min_clip_samples = min_samples.max(1);
    }
    pub fn track(&self, id: TrackId) -> Option<&TrackChannelState> {
        self.tracks.get(&id)
    }
    pub fn group(&self, id: GroupId) -> Option<&TrackGroupDef> {
        self.groups.get(&id)
    }
    pub fn clip(&self, clip_id: ClipId) -> Option<&ClipSpan> {
        self.clips.get(&clip_id)
    }
    pub fn register_track(
        &mut self,
        id: TrackId,
        name: String,
        fader_db: f64,
    ) -> Result<(), MatrixError> {
        if self.tracks.contains_key(&id) {
            return Err(MatrixError::DuplicateEntity("轨道", id.0));
        }
        if !fader_db.is_finite() {
            return Err(MatrixError::NonFiniteNumericValue("轨道初始推子电平(dB)"));
        }
        let state = TrackChannelState {
            id,
            name,
            fader_db: self.fader_bounds.clamp(fader_db),
            ..TrackChannelState::default()
        };
        self.tracks.insert(id, state);
        Ok(())
    }
    pub fn set_track_solo_safe(&mut self, id: TrackId, solo_safe: bool) -> Result<(), MatrixError> {
        self.track_mut(id)?.solo_safe = solo_safe;
        Ok(())
    }
    pub fn set_track_primary_group(
        &mut self,
        tid: TrackId,
        pg: Option<GroupId>,
    ) -> Result<(), MatrixError> {
        if let Some(gid) = pg
            && !self.group_ref(gid)?.members.contains(&tid)
        {
            return Err(MatrixError::TrackNotMemberOfGroup(tid, gid));
        }
        self.track_mut(tid)?.primary_group = pg;
        Ok(())
    }
    pub fn register_group(
        &mut self,
        id: GroupId,
        slot: GroupSlot,
        name: String,
        policy: GroupLinkPolicy,
    ) -> Result<(), MatrixError> {
        if self.groups.contains_key(&id) {
            return Err(MatrixError::DuplicateEntity("编组", id.0));
        }
        if let Some(&old) = self.slot_owners.get(&slot) {
            return Err(MatrixError::GroupSlotAlreadyOccupied(slot, old));
        }
        self.slot_owners.insert(slot, id);
        self.groups.insert(
            id,
            TrackGroupDef {
                id,
                slot,
                name,
                enabled: true,
                policy,
                members: BTreeSet::new(),
            },
        );
        Ok(())
    }
    pub fn set_group_enabled(&mut self, id: GroupId, enabled: bool) -> Result<(), MatrixError> {
        self.group_mut(id)?.enabled = enabled;
        Ok(())
    }
    pub fn update_group_policy(
        &mut self,
        id: GroupId,
        policy: GroupLinkPolicy,
    ) -> Result<(), MatrixError> {
        self.group_mut(id)?.policy = policy;
        Ok(())
    }
    pub fn assign_track_to_group(&mut self, tid: TrackId, gid: GroupId) -> Result<(), MatrixError> {
        let slot = self.group_ref(gid)?.slot;
        self.track_mut(tid)?.group_mask.insert(slot);
        self.group_mut(gid)?.members.insert(tid);
        Ok(())
    }
    pub fn remove_track_from_group(
        &mut self,
        tid: TrackId,
        gid: GroupId,
    ) -> Result<(), MatrixError> {
        let slot = self.group_ref(gid)?.slot;
        let track = self.track_mut(tid)?;
        track.group_mask.remove(slot);
        if track.primary_group == Some(gid) {
            track.primary_group = None;
        }
        self.group_mut(gid)?.members.remove(&tid);
        Ok(())
    }
    pub fn shared_groups(&self, a: TrackId, b: TrackId) -> Result<Vec<GroupId>, MatrixError> {
        let mask = self
            .track_ref(a)?
            .group_mask
            .intersection(self.track_ref(b)?.group_mask);
        let mut ids: Vec<GroupId> = mask
            .slots()
            .into_iter()
            .filter_map(|s| self.slot_owners.get(&s).copied())
            .collect();
        ids.sort();
        Ok(ids)
    }
    pub fn register_clip(&mut self, clip: ClipSpan) -> Result<(), MatrixError> {
        let _ = self.track_ref(clip.track_id)?;
        if self.clips.contains_key(&clip.clip_id) {
            return Err(MatrixError::DuplicateEntity("剪辑片段", clip.clip_id.0));
        }
        self.clips.insert(clip.clip_id, clip);
        Ok(())
    }
    pub fn push_suspend(
        &mut self,
        scope: SuspendScope,
        reason: SuspendReason,
    ) -> Result<SuspendToken, MatrixError> {
        if self.suspend_stack.len() >= MAX_SUSPEND_STACK_DEPTH {
            return Err(MatrixError::SuspendStackOverflow {
                limit: MAX_SUSPEND_STACK_DEPTH,
            });
        }
        match &scope {
            SuspendScope::SingleGroup(g) => {
                let _ = self.group_ref(*g)?;
            }
            SuspendScope::TrackTemporaryBypass(t) => {
                let _ = self.track_ref(*t)?;
            }
            _ => {}
        }
        let token = SuspendToken(self.next_suspend_token);
        self.next_suspend_token = self.next_suspend_token.saturating_add(1);
        self.suspend_stack.push(SuspendFrame {
            token,
            scope,
            reason,
        });
        Ok(token)
    }
    pub fn pop_latest_suspend(&mut self) -> Option<SuspendFrame> {
        self.suspend_stack.pop()
    }
    pub fn release_suspend_token(&mut self, token: SuspendToken) -> Result<(), MatrixError> {
        let pos = self
            .suspend_stack
            .iter()
            .position(|f| f.token == token)
            .ok_or(MatrixError::SuspendTokenNotFound(token))?;
        self.suspend_stack.remove(pos);
        Ok(())
    }
    pub fn clear_all_suspends(&mut self) -> usize {
        let n = self.suspend_stack.len();
        self.suspend_stack.clear();
        n
    }
    pub fn evaluate_suspension(
        &self,
        gid: GroupId,
        tid: TrackId,
        attr: LinkAttribute,
    ) -> Result<SuspensionEvaluation, MatrixError> {
        let group = self.group_ref(gid)?;
        let _ = self.track_ref(tid)?;
        let mut blocking_tokens = Vec::new();
        let mut bypassed_by_global_ignore = false;
        for f in &self.suspend_stack {
            match &f.scope {
                SuspendScope::GlobalAllGroups if group.policy.follow_global_suspend => {
                    blocking_tokens.push(f.token)
                }
                SuspendScope::GlobalAllGroups => bypassed_by_global_ignore = true,
                SuspendScope::SingleGroup(g) if *g == gid => blocking_tokens.push(f.token),
                SuspendScope::TrackTemporaryBypass(t) if *t == tid => blocking_tokens.push(f.token),
                SuspendScope::AttributeMask(m) if m.contains(attr) => blocking_tokens.push(f.token),
                _ => {}
            }
        }
        Ok(SuspensionEvaluation {
            suspended: !blocking_tokens.is_empty(),
            blocking_tokens,
            bypassed_by_global_ignore,
        })
    }
    fn has_policy_mismatch(&self, gids: &[GroupId], attr: LinkAttribute) -> bool {
        let Some(p0) = gids
            .first()
            .and_then(|g| self.groups.get(g))
            .map(|g| &g.policy)
        else {
            return false;
        };
        gids[1..]
            .iter()
            .filter_map(|id| self.groups.get(id))
            .any(|g| {
                let p = &g.policy;
                match attr {
                    LinkAttribute::VolumeFader => {
                        p.fader_mode != p0.fader_mode || p.clamp_recovery != p0.clamp_recovery
                    }
                    LinkAttribute::Mute
                    | LinkAttribute::Solo
                    | LinkAttribute::RecordArm
                    | LinkAttribute::InputMonitor => p.toggle_behavior != p0.toggle_behavior,
                    LinkAttribute::ClipEditOffset | LinkAttribute::PhaseLock => {
                        p.phase_lock_mode != p0.phase_lock_mode
                            || p.phase_tolerance_samples != p0.phase_tolerance_samples
                    }
                    _ => false,
                }
            })
    }
    fn group_rank_key(&self, gid: GroupId, primary: Option<GroupId>) -> (u8, u16, usize, u8) {
        let Some(g) = self.groups.get(&gid) else {
            return (0, 0, 0, 0);
        };
        let (rm, rs, pr) = (
            usize::MAX - g.members.len(),
            u8::MAX - g.slot.index(),
            g.policy.priority.0,
        );
        match self.conflict_policy {
            ConflictResolutionPolicy::MostSpecificGroupWins => (
                0,
                u16::MAX - g.members.len().min(u16::MAX as usize) as u16,
                pr as usize,
                rs,
            ),
            ConflictResolutionPolicy::LeaderPrimaryGroupWins => {
                (u8::from(primary == Some(gid)), pr, rm, rs)
            }
            _ => (0, pr, rm, rs),
        }
    }
    fn resolve_followers(
        &self,
        lid: TrackId,
        attr: LinkAttribute,
    ) -> Result<(FollowMap, Conflicts), MatrixError> {
        let leader = self.track_ref(lid)?;
        let mut per_follower: BTreeMap<TrackId, Vec<GroupId>> = BTreeMap::new();
        for slot in leader.group_mask.slots() {
            let Some(g) = self
                .slot_owners
                .get(&slot)
                .and_then(|id| self.groups.get(id))
            else {
                continue;
            };
            if !g.enabled
                || !g.policy.allows_attribute(attr)
                || self.evaluate_suspension(g.id, lid, attr)?.suspended
            {
                continue;
            }
            for &m in &g.members {
                if m != lid && !self.evaluate_suspension(g.id, m, attr)?.suspended {
                    per_follower.entry(m).or_default().push(g.id);
                }
            }
        }
        let (mut winners, mut conflicts) = (BTreeMap::new(), Vec::new());
        for (fid, mut cands) in per_follower {
            cands.sort();
            cands.dedup();
            if cands.len() == 1 {
                winners.insert(fid, cands[0]);
                continue;
            }
            if self.conflict_policy == ConflictResolutionPolicy::RejectAmbiguousIntersection {
                return Err(MatrixError::AmbiguousGroupIntersection {
                    leader_track: lid,
                    follower_track: fid,
                    attribute: attr,
                    candidates: cands,
                });
            }
            let mismatch = self.has_policy_mismatch(&cands, attr);
            let win = cands
                .iter()
                .copied()
                .max_by_key(|&c| self.group_rank_key(c, leader.primary_group))
                .map_or(cands[0], |x| x);
            winners.insert(fid, win);
            conflicts.push(IntersectionConflictRecord {
                leader_track: lid,
                follower_track: fid,
                attribute: attr,
                candidate_groups: cands,
                winning_group: win,
                policy_mismatch_detected: mismatch,
            });
        }
        Ok((winners, conflicts))
    }
    fn take_session(&mut self, sid: u64) -> Result<FaderGestureSession, MatrixError> {
        let s = self
            .active_gesture
            .take()
            .ok_or(MatrixError::FaderGestureNotActive)?;
        if s.session_id != sid {
            let active_id = s.session_id;
            self.active_gesture = Some(s);
            return Err(MatrixError::FaderGestureSessionMismatch {
                active_id,
                actual_id: sid,
            });
        }
        Ok(s)
    }
    pub fn begin_fader_gesture(&mut self, leader_track: TrackId) -> Result<u64, MatrixError> {
        if let Some(a) = &self.active_gesture {
            return Err(MatrixError::FaderGestureAlreadyActive(a.session_id));
        }
        let leader_db = self.track_ref(leader_track)?.fader_db;
        let (followers, conflicts) =
            self.resolve_followers(leader_track, LinkAttribute::VolumeFader)?;
        let mut entries = BTreeMap::new();
        for (fid, gid) in followers {
            let (Some(t), Some(g)) = (self.tracks.get(&fid), self.groups.get(&gid)) else {
                continue;
            };
            entries.insert(
                fid,
                FaderAnchorEntry {
                    winning_group: Some(gid),
                    fader_mode: g.policy.fader_mode,
                    clamp_recovery: g.policy.clamp_recovery,
                    anchor_db: t.fader_db,
                    anchor_taper: self.fader_bounds.db_to_taper(t.fader_db),
                    was_clamped: false,
                },
            );
        }
        let sid = self.next_gesture_session;
        self.next_gesture_session = self.next_gesture_session.saturating_add(1);
        self.active_gesture = Some(FaderGestureSession {
            session_id: sid,
            leader_track,
            leader_anchor_db: leader_db,
            leader_virtual_db: leader_db,
            leader_anchor_taper: self.fader_bounds.db_to_taper(leader_db),
            entries,
            conflicts,
        });
        Ok(sid)
    }
    fn fader_step_result(
        b: &FaderBounds,
        group: Option<GroupId>,
        vdb: f64,
        was_clamped: bool,
    ) -> (FaderTrackStepResult, bool) {
        let new_db = b.clamp(vdb);
        let hi = vdb > b.max_db + DB_EPSILON;
        let lo = vdb < b.min_db - DB_EPSILON;
        let clamped = hi || lo;
        (
            FaderTrackStepResult {
                winning_group: group,
                new_db,
                virtual_db: vdb,
                clamped_ceiling: hi,
                clamped_floor: lo,
                recovered_from_clamp: was_clamped && !clamped,
                residual_overflow_db: (vdb - b.max_db).max(0.0),
                residual_underflow_db: (b.min_db - vdb).max(0.0),
            },
            clamped,
        )
    }
    pub fn step_fader_gesture(
        &mut self,
        sid: u64,
        delta_db: f64,
    ) -> Result<FaderGestureStepReport, MatrixError> {
        if !delta_db.is_finite() {
            return Err(MatrixError::NonFiniteNumericValue("主导轨推子增量(dB)"));
        }
        let mut s = self.take_session(sid)?;
        let b = self.fader_bounds;
        let lid = s.leader_track;
        let _ = self.track_ref(lid)?;
        s.leader_virtual_db += delta_db;
        let applied_leader_db = b.clamp(s.leader_virtual_db);
        let taper_d = b.db_to_taper(applied_leader_db) - s.leader_anchor_taper;
        let total_d = s.leader_virtual_db - s.leader_anchor_db;
        if let Some(t) = self.tracks.get_mut(&lid) {
            t.fader_db = applied_leader_db;
        }
        let mut results = BTreeMap::new();
        results.insert(
            lid,
            Self::fader_step_result(&b, None, s.leader_virtual_db, false).0,
        );
        for (fid, e) in &mut s.entries {
            let Some(t) = self.tracks.get_mut(fid) else {
                continue;
            };
            let vdb = match e.fader_mode {
                FaderLinkMode::RelativeDbOffset => match e.clamp_recovery {
                    ClampRecoveryPolicy::ShadowVirtualAnchor => e.anchor_db + total_d,
                    ClampRecoveryPolicy::ImmediateStepClamp => t.fader_db + delta_db,
                },
                FaderLinkMode::ProportionalTaper => {
                    let nt = e.anchor_taper + taper_d;
                    if nt > 1.0 {
                        b.max_db + (nt - 1.0) * 12.0
                    } else if nt < 0.0 {
                        b.min_db + nt * 12.0
                    } else {
                        b.taper_to_db(nt)
                    }
                }
                FaderLinkMode::AbsoluteMatch => applied_leader_db,
            };
            let (res, now_clamped) =
                Self::fader_step_result(&b, e.winning_group, vdb, e.was_clamped);
            t.fader_db = res.new_db;
            e.was_clamped = now_clamped;
            results.insert(*fid, res);
        }
        let conflicts = s.conflicts.clone();
        self.active_gesture = Some(s);
        Ok(FaderGestureStepReport {
            applied_leader_db,
            results,
            conflicts,
        })
    }
    pub fn commit_fader_gesture(&mut self, sid: u64) -> Result<(), MatrixError> {
        let _ = self.take_session(sid)?;
        Ok(())
    }
    pub fn rollback_fader_gesture(&mut self, sid: u64) -> Result<(), MatrixError> {
        let s = self.take_session(sid)?;
        if let Some(t) = self.tracks.get_mut(&s.leader_track) {
            t.fader_db = s.leader_anchor_db;
        }
        for (fid, e) in s.entries {
            if let Some(t) = self.tracks.get_mut(&fid) {
                t.fader_db = e.anchor_db;
            }
        }
        Ok(())
    }
    pub fn apply_fader_delta_once(
        &mut self,
        leader: TrackId,
        delta_db: f64,
    ) -> Result<FaderGestureStepReport, MatrixError> {
        let sid = self.begin_fader_gesture(leader)?;
        match self.step_fader_gesture(sid, delta_db) {
            Ok(rep) => {
                self.commit_fader_gesture(sid)?;
                Ok(rep)
            }
            Err(err) => {
                let _ = self.rollback_fader_gesture(sid);
                Err(err)
            }
        }
    }
    fn bool_attr_mut(t: &mut TrackChannelState, attr: BooleanTargetAttribute) -> &mut bool {
        match attr {
            BooleanTargetAttribute::Mute => &mut t.mute,
            BooleanTargetAttribute::Solo => &mut t.solo,
            BooleanTargetAttribute::RecordArm => &mut t.record_arm,
            BooleanTargetAttribute::InputMonitor => &mut t.input_monitor,
        }
    }
    pub fn propagate_boolean_toggle(
        &mut self,
        leader_id: TrackId,
        attr: BooleanTargetAttribute,
        val: bool,
    ) -> Result<TogglePropagationReport, MatrixError> {
        let (followers, conflicts) = self.resolve_followers(leader_id, attr.as_link_attr())?;
        let slot = Self::bool_attr_mut(self.track_mut(leader_id)?, attr);
        let toggled = *slot != val;
        *slot = val;
        let mut outcomes = BTreeMap::new();
        outcomes.insert(
            leader_id,
            ToggleTrackOutcome {
                winning_group: None,
                new_value: val,
                skipped_solo_safe: false,
            },
        );
        for (fid, gid) in followers {
            let (Some(beh), Some(t)) = (
                self.groups.get(&gid).map(|g| g.policy.toggle_behavior),
                self.tracks.get_mut(&fid),
            ) else {
                continue;
            };
            let protected = t.solo_safe
                && matches!(
                    attr,
                    BooleanTargetAttribute::Mute | BooleanTargetAttribute::Solo
                );
            let field = Self::bool_attr_mut(t, attr);
            let prev = *field;
            let next = if protected {
                prev
            } else {
                match beh {
                    ToggleLinkBehavior::AbsoluteMirror => val,
                    ToggleLinkBehavior::RelativeInvert => prev ^ toggled,
                    ToggleLinkBehavior::LeaderOnly => prev,
                }
            };
            *field = next;
            outcomes.insert(
                fid,
                ToggleTrackOutcome {
                    winning_group: Some(gid),
                    new_value: next,
                    skipped_solo_safe: protected,
                },
            );
        }
        Ok(TogglePropagationReport {
            outcomes,
            conflicts,
        })
    }
    pub fn propagate_automation_mode(
        &mut self,
        lid: TrackId,
        mode: AutomationWriteMode,
    ) -> Result<(AutoMap, Conflicts), MatrixError> {
        let (followers, conflicts) = self.resolve_followers(lid, LinkAttribute::AutomationMode)?;
        let mut applied = BTreeMap::new();
        for tid in core::iter::once(lid).chain(followers.into_keys()) {
            if let Some(t) = self.tracks.get_mut(&tid) {
                t.automation_mode = mode;
                applied.insert(tid, mode);
            }
        }
        Ok((applied, conflicts))
    }
    fn allowed_delta_range(min_len: u64, c: &ClipSpan, op: ClipEditOperation) -> (i64, i64) {
        let shrink = c.length_samples.saturating_sub(min_len) as i64;
        match op {
            ClipEditOperation::SetSelection { .. } => (0, 0),
            ClipEditOperation::MoveDelta { .. } => (-c.start_samples, i64::MAX / 4),
            ClipEditOperation::TrimHead { .. } => (
                -(c.start_samples.min(c.source_offset_samples as i64)),
                shrink,
            ),
            ClipEditOperation::TrimTail { .. } => (-shrink, i64::MAX / 4),
            ClipEditOperation::SlipContent { .. } => {
                (-(c.source_offset_samples as i64), i64::MAX / 4)
            }
        }
    }
    fn mutate_clip(c: &mut ClipSpan, op: ClipEditOperation, d: i64) {
        let shift = |base: u64, delta: i64, floor: u64| -> u64 {
            if delta >= 0 {
                base.saturating_add(delta as u64)
            } else {
                base.saturating_sub(delta.unsigned_abs()).max(floor)
            }
        };
        match op {
            ClipEditOperation::SetSelection { selected } => c.selected = selected,
            ClipEditOperation::MoveDelta { .. } => {
                c.start_samples = c.start_samples.saturating_add(d).max(0);
            }
            ClipEditOperation::TrimHead { .. } => {
                c.start_samples = c.start_samples.saturating_add(d).max(0);
                c.length_samples = shift(c.length_samples, -d, 1);
                c.source_offset_samples = shift(c.source_offset_samples, d, 0);
            }
            ClipEditOperation::TrimTail { .. } => {
                c.length_samples = shift(c.length_samples, d, 1);
            }
            ClipEditOperation::SlipContent { .. } => {
                c.source_offset_samples = shift(c.source_offset_samples, d, 0);
            }
        }
    }
    pub fn apply_clip_edit_sync(
        &mut self,
        leader_clip: ClipId,
        op: ClipEditOperation,
    ) -> Result<ClipEditSyncReport, MatrixError> {
        let lspan = self
            .clips
            .get(&leader_clip)
            .ok_or(MatrixError::EntityNotFound("剪辑片段", leader_clip.0))?
            .clone();
        let (attr, req) = match op {
            ClipEditOperation::SetSelection { .. } => (LinkAttribute::ClipSelection, 0),
            ClipEditOperation::MoveDelta { delta_samples: d }
            | ClipEditOperation::TrimHead { delta_samples: d }
            | ClipEditOperation::TrimTail { delta_samples: d }
            | ClipEditOperation::SlipContent { delta_samples: d } => {
                (LinkAttribute::ClipEditOffset, d)
            }
        };
        let (followers, conflicts) = self.resolve_followers(lspan.track_id, attr)?;
        let mut best_pl: Option<(GroupId, GroupPriority, PhaseLockMode)> = None;
        for &gid in followers.values() {
            let Some(g) = self.groups.get(&gid) else {
                continue;
            };
            if g.policy.phase_lock_mode == PhaseLockMode::Disabled
                || !g.policy.allows_attribute(LinkAttribute::PhaseLock)
                || self
                    .evaluate_suspension(gid, lspan.track_id, LinkAttribute::PhaseLock)?
                    .suspended
            {
                continue;
            }
            if best_pl.is_none_or(|(_, p, _)| g.policy.priority > p) {
                best_pl = Some((gid, g.policy.priority, g.policy.phase_lock_mode));
            }
        }
        let (pl_gid, pl_mode) =
            best_pl.map_or((None, PhaseLockMode::Disabled), |(g, _, m)| (Some(g), m));
        let min_len = self.min_clip_samples;
        let mut targets = vec![leader_clip];
        for (cid, c) in &self.clips {
            if *cid != leader_clip
                && followers.contains_key(&c.track_id)
                && c.end_samples() > lspan.start_samples
                && c.start_samples < lspan.end_samples()
            {
                targets.push(*cid);
            }
        }
        let (mut lo_all, mut hi_all) = Self::allowed_delta_range(min_len, &lspan, op);
        if pl_mode != PhaseLockMode::Disabled {
            for cid in &targets {
                let Some(c) = self.clips.get(cid) else {
                    continue;
                };
                let (lo, hi) = Self::allowed_delta_range(min_len, c, op);
                if pl_mode == PhaseLockMode::RejectOnBoundary
                    && (req < lo || req > hi)
                    && let Some(gid) = pl_gid
                {
                    return Err(MatrixError::PhaseLockBoundaryRejected {
                        group_id: gid,
                        blocking_clip: *cid,
                        blocking_track: c.track_id,
                        requested_delta: req,
                    });
                }
                lo_all = lo_all.max(lo);
                hi_all = hi_all.min(hi);
            }
        }
        let eff = if lo_all <= hi_all {
            req.clamp(lo_all, hi_all)
        } else {
            0
        };
        let clamped = pl_mode != PhaseLockMode::Disabled && eff != req;
        let mut outcomes = BTreeMap::new();
        for cid in targets {
            let Some(c) = self.clips.get_mut(&cid) else {
                continue;
            };
            let applied = if pl_mode != PhaseLockMode::Disabled {
                eff
            } else {
                let (lo, hi) = Self::allowed_delta_range(min_len, c, op);
                req.clamp(lo, hi)
            };
            Self::mutate_clip(c, op, applied);
            outcomes.insert(
                cid,
                ClipEditTrackOutcome {
                    new_start_samples: c.start_samples,
                    new_length_samples: c.length_samples,
                    new_source_offset_samples: c.source_offset_samples,
                    new_selected: c.selected,
                },
            );
        }
        Ok(ClipEditSyncReport {
            effective_delta_samples: eff,
            clamped_for_phase_lock: clamped,
            outcomes,
            conflicts,
        })
    }
    pub fn audit_group_phase_alignment(
        &self,
        gid: GroupId,
    ) -> Result<PhaseAlignmentAudit, MatrixError> {
        let g = self.group_ref(gid)?;
        let (mut lo, mut hi, mut found) = (i64::MAX, i64::MIN, false);
        for c in self
            .clips
            .values()
            .filter(|c| g.members.contains(&c.track_id))
        {
            lo = lo.min(c.start_samples);
            hi = hi.max(c.start_samples);
            found = true;
        }
        let skew = if found { hi.abs_diff(lo) } else { 0 };
        Ok(PhaseAlignmentAudit {
            max_skew_samples: skew,
            within_tolerance: skew <= g.policy.phase_tolerance_samples,
        })
    }
    pub fn verify_health(&self) -> MatrixHealthReport {
        let mut violations = Vec::new();
        for (s, gid) in &self.slot_owners {
            if self.groups.get(gid).is_none_or(|g| g.slot != *s) {
                violations.push(format!("槽位 {} 与编组 {:?} 映射不一致", s.index(), gid));
            }
        }
        for (gid, g) in &self.groups {
            for tid in &g.members {
                if self
                    .tracks
                    .get(tid)
                    .is_none_or(|t| !t.group_mask.contains(g.slot))
                {
                    violations.push(format!("编组 {:?} 成员轨道 {:?} 位掩码未同步", gid, tid));
                }
            }
        }
        for (tid, t) in &self.tracks {
            for s in t.group_mask.slots() {
                if !self
                    .slot_owners
                    .get(&s)
                    .and_then(|g| self.groups.get(g))
                    .is_some_and(|g| g.members.contains(tid))
                {
                    violations.push(format!("轨道 {:?} 位掩码槽位 {} 悬空", tid, s.index()));
                }
            }
            if let Some(pg) = t.primary_group
                && !self
                    .groups
                    .get(&pg)
                    .is_some_and(|g| g.members.contains(tid))
            {
                violations.push(format!("轨道 {:?} 主控编组 {:?} 不在归属集合内", tid, pg));
            }
        }
        let phase_locked = self
            .groups
            .values()
            .filter(|g| g.policy.phase_lock_mode != PhaseLockMode::Disabled)
            .count();
        let suspended = self
            .groups
            .iter()
            .filter(|(gid, g)| {
                !g.enabled
                    || self.suspend_stack.iter().any(|f| match &f.scope {
                        SuspendScope::GlobalAllGroups => g.policy.follow_global_suspend,
                        SuspendScope::SingleGroup(t) => t == *gid,
                        _ => false,
                    })
            })
            .count();
        MatrixHealthReport {
            track_count: self.tracks.len(),
            group_count: self.groups.len(),
            suspended_group_count: suspended,
            phase_locked_group_count: phase_locked,
            suspend_stack_depth: self.suspend_stack.len(),
            active_fader_gesture: self.active_gesture.is_some(),
            invariant_violations: violations,
        }
    }
}

#[cfg(test)]
mod tests;
