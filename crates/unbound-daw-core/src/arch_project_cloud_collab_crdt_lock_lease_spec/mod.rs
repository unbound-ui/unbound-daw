use core::cmp::Ordering;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;

const MIN_BPM_MILLIS: u32 = 20_000;
const MAX_BPM_MILLIS: u32 = 999_000;
const MIN_GAIN_MILLIDB: i32 = -120_000;
const MAX_GAIN_MILLIDB: i32 = 24_000;
const MIN_PAN_PERMYRIAD: i16 = -10_000;
const MAX_PAN_PERMYRIAD: i16 = 10_000;
const MAX_AUTO_PPM: u32 = 1_000_000;
const FNV_OFFSET_BASIS: u64 = 14_695_981_039_346_656_037;
const FNV_PRIME: u64 = 1_099_511_628_211;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PeerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SessionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LeaseId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FencingToken(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OpId(pub PeerId, pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CollaboratorRole {
    Observer,
    Reviewer,
    Editor,
    Producer,
    Owner,
}

impl CollaboratorRole {
    pub fn authority_rank(self) -> u8 {
        match self {
            Self::Observer => 0,
            Self::Reviewer => 1,
            Self::Editor => 2,
            Self::Producer => 3,
            Self::Owner => 4,
        }
    }

    pub fn can_edit_project(self) -> bool {
        matches!(self, Self::Editor | Self::Producer | Self::Owner)
    }

    pub fn can_preempt_active_lease(self, target: Self) -> bool {
        match self {
            Self::Owner => self.authority_rank() > target.authority_rank(),
            Self::Producer => matches!(target, Self::Editor | Self::Reviewer | Self::Observer),
            _ => false,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Observer => "只读观察者",
            Self::Reviewer => "审听批注者",
            Self::Editor => "协作编辑者",
            Self::Producer => "制作人",
            Self::Owner => "工程所有者",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CollabSpecError {
    InvalidConfig(&'static str, &'static str),
    PermissionDenied {
        peer_id: PeerId,
        role: CollaboratorRole,
        action: &'static str,
    },
    ClockError(&'static str),
    LeaseConflict {
        scope: LockScope,
        holder: PeerId,
        lease_id: LeaseId,
    },
    LeaseRejected(LeaseId, &'static str),
    StaleFencingToken {
        scope: LockScope,
        provided: FencingToken,
        minimum: FencingToken,
    },
    InvalidPayload(OpId, &'static str),
    OfflineLimitReached(&'static str),
    InvalidPhaseTransition(ConnectionPhase, ConnectionPhase),
    SnapshotRequired(PeerId, &'static str),
}

impl fmt::Display for CollabSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(k, r) => write!(f, "配置项 {k} 无效：{r}"),
            Self::PermissionDenied {
                peer_id: p,
                role: r,
                action: a,
            } => {
                write!(f, "协作者 {}（{}）无权执行：{a}", p.0, r.label_zh())
            }
            Self::ClockError(m) => write!(f, "逻辑时钟校验失败：{m}"),
            Self::LeaseConflict {
                scope: s,
                holder: h,
                lease_id: l,
            } => {
                write!(f, "作用域 {s:?} 已被协作者 {} 的租约 {} 占用", h.0, l.0)
            }
            Self::LeaseRejected(l, r) => write!(f, "租约 {} 操作被拒绝：{r}", l.0),
            Self::StaleFencingToken {
                scope: s,
                provided: p,
                minimum: m,
            } => {
                write!(f, "作用域 {s:?} 隔离令牌过期：{} < {}", p.0, m.0)
            }
            Self::InvalidPayload(id, d) => write!(f, "操作（{}:{}）载荷非法：{d}", id.0.0, id.1),
            Self::OfflineLimitReached(m) => write!(f, "离线同步触发限制：{m}"),
            Self::InvalidPhaseTransition(a, b) => {
                write!(f, "同步状态迁移非法：{} -> {}", a.label_zh(), b.label_zh())
            }
            Self::SnapshotRequired(p, r) => write!(f, "协作者 {} 需先全量快照对齐：{r}", p.0),
        }
    }
}

impl Error for CollabSpecError {}

fn err_cfg(k: &'static str, r: &'static str) -> CollabSpecError {
    CollabSpecError::InvalidConfig(k, r)
}

fn err_denied(p: PeerId, r: CollaboratorRole, a: &'static str) -> CollabSpecError {
    CollabSpecError::PermissionDenied {
        peer_id: p,
        role: r,
        action: a,
    }
}

fn err_rej(id: LeaseId, r: &'static str) -> CollabSpecError {
    CollabSpecError::LeaseRejected(id, r)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HybridClock {
    pub wall_ms: u64,
    pub logical: u32,
    pub peer_id: PeerId,
}

impl HybridClock {
    pub fn new(wall_ms: u64, logical: u32, peer_id: PeerId) -> Self {
        Self {
            wall_ms,
            logical,
            peer_id,
        }
    }

    pub fn tick_local(&self, now_ms: u64) -> Result<Self, CollabSpecError> {
        if now_ms > self.wall_ms {
            return Ok(Self::new(now_ms, 0, self.peer_id));
        }
        let next = self
            .logical
            .checked_add(1)
            .ok_or(CollabSpecError::ClockError("逻辑计数器溢出"))?;
        Ok(Self::new(self.wall_ms, next, self.peer_id))
    }

    pub fn merge_remote(
        &self,
        remote: Self,
        now_ms: u64,
        max_drift_ms: u64,
    ) -> Result<Self, CollabSpecError> {
        if remote.wall_ms > now_ms.saturating_add(max_drift_ms) {
            return Err(CollabSpecError::ClockError("远端时钟漂移超限"));
        }
        let w = self.wall_ms.max(remote.wall_ms).max(now_ms);
        let l = match (w == self.wall_ms, w == remote.wall_ms) {
            (true, true) => self.logical.max(remote.logical).checked_add(1),
            (true, false) => self.logical.checked_add(1),
            (false, true) => remote.logical.checked_add(1),
            (false, false) => Some(0),
        }
        .ok_or(CollabSpecError::ClockError("逻辑计数器溢出"))?;
        Ok(Self::new(w, l, self.peer_id))
    }
}

impl Ord for HybridClock {
    fn cmp(&self, o: &Self) -> Ordering {
        (self.wall_ms, self.logical, self.peer_id).cmp(&(o.wall_ms, o.logical, o.peer_id))
    }
}

impl PartialOrd for HybridClock {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CausalOrder {
    Equal,
    Before,
    After,
    Concurrent,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VersionVector {
    entries: BTreeMap<PeerId, u64>,
}

impl VersionVector {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn seq_for(&self, peer_id: PeerId) -> u64 {
        self.entries.get(&peer_id).copied().map_or(0, |v| v)
    }

    pub fn observe(&mut self, peer_id: PeerId, seq: u64) {
        let cur = self.entries.entry(peer_id).or_insert(0);
        *cur = (*cur).max(seq);
    }

    pub fn increment(&mut self, peer_id: PeerId) -> u64 {
        let cur = self.entries.entry(peer_id).or_insert(0);
        *cur = cur.saturating_add(1);
        *cur
    }

    pub fn merge(&mut self, other: &Self) {
        for (&p, &s) in &other.entries {
            self.observe(p, s);
        }
    }

    pub fn causal_relation(&self, other: &Self) -> CausalOrder {
        let peers: BTreeSet<_> = self
            .entries
            .keys()
            .chain(other.entries.keys())
            .copied()
            .collect();
        let (mut lt, mut gt) = (false, false);
        for p in peers {
            match self.seq_for(p).cmp(&other.seq_for(p)) {
                Ordering::Less => lt = true,
                Ordering::Greater => gt = true,
                Ordering::Equal => {}
            }
        }
        match (lt, gt) {
            (false, false) => CausalOrder::Equal,
            (true, false) => CausalOrder::Before,
            (false, true) => CausalOrder::After,
            (true, true) => CausalOrder::Concurrent,
        }
    }

    pub fn missing_for_target(&self, target: &Self) -> BTreeMap<PeerId, (u64, u64)> {
        self.entries
            .iter()
            .filter_map(|(&p, &ls)| {
                let ts = target.seq_for(p);
                (ls > ts).then_some((p, (ts.saturating_add(1), ls)))
            })
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LockScope {
    ProjectTransport,
    TrackWhole(TrackId),
    TrackClips(TrackId),
    TrackAutomation(TrackId, u64),
    TrackMixerChain(TrackId),
    ClipRegion { track_id: TrackId, clip_id: ClipId },
}

impl LockScope {
    pub fn conflicts_with(self, other: Self) -> bool {
        if self == other {
            return true;
        }
        match (self, other) {
            (Self::TrackWhole(a), o) | (o, Self::TrackWhole(a)) => o.parent_track() == Some(a),
            (Self::TrackClips(a), Self::ClipRegion { track_id: b, .. })
            | (Self::ClipRegion { track_id: b, .. }, Self::TrackClips(a)) => a == b,
            _ => false,
        }
    }

    pub fn parent_track(self) -> Option<TrackId> {
        match self {
            Self::ProjectTransport => None,
            Self::TrackWhole(t)
            | Self::TrackClips(t)
            | Self::TrackAutomation(t, _)
            | Self::TrackMixerChain(t)
            | Self::ClipRegion { track_id: t, .. } => Some(t),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockMode {
    SharedIntent,
    Exclusive,
}

impl LockMode {
    pub fn is_compatible_with(self, other: Self) -> bool {
        matches!((self, other), (Self::SharedIntent, Self::SharedIntent))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeasePolicy {
    pub default_ttl_ms: u64,
    pub min_ttl_ms: u64,
    pub max_ttl_ms: u64,
    pub grace_window_ms: u64,
    pub max_renewals: u32,
    pub preempt_cooldown_ms: u64,
    pub max_leases_per_peer: usize,
}

impl Default for LeasePolicy {
    fn default() -> Self {
        Self {
            default_ttl_ms: 30_000,
            min_ttl_ms: 5_000,
            max_ttl_ms: 120_000,
            grace_window_ms: 8_000,
            max_renewals: 60,
            preempt_cooldown_ms: 3_000,
            max_leases_per_peer: 8,
        }
    }
}

impl LeasePolicy {
    pub fn validate(&self) -> Result<(), CollabSpecError> {
        if self.min_ttl_ms == 0
            || self.default_ttl_ms < self.min_ttl_ms
            || self.default_ttl_ms > self.max_ttl_ms
        {
            return Err(err_cfg("ttl_ms", "租约时长范围配置非法"));
        }
        if self.grace_window_ms == 0 || self.max_leases_per_peer == 0 {
            return Err(err_cfg("grace_window_ms", "宽限窗口与配额须大于 0"));
        }
        Ok(())
    }

    pub fn clamp_ttl(&self, req: Option<u64>) -> u64 {
        req.map_or(self.default_ttl_ms, |v| {
            v.clamp(self.min_ttl_ms, self.max_ttl_ms)
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeaseState {
    Active,
    GraceExpired,
    Released,
    Preempted,
    Revoked,
}

impl LeaseState {
    pub fn is_holding(self) -> bool {
        matches!(self, Self::Active | Self::GraceExpired)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackLease {
    pub lease_id: LeaseId,
    pub scope: LockScope,
    pub mode: LockMode,
    pub holder: PeerId,
    pub holder_role: CollaboratorRole,
    pub session_id: SessionId,
    pub fencing_token: FencingToken,
    pub acquired_at_ms: u64,
    pub expires_at_ms: u64,
    pub grace_until_ms: u64,
    pub renew_count: u32,
    pub state: LeaseState,
}

#[derive(Debug, Clone)]
pub struct LeaseManager {
    policy: LeasePolicy,
    next_lease_seq: u64,
    next_fencing_seq: u64,
    leases: BTreeMap<LeaseId, TrackLease>,
    highest_fencing: BTreeMap<LockScope, FencingToken>,
    audit_log: Vec<(u64, LeaseId, &'static str)>,
}

impl LeaseManager {
    pub fn new(policy: LeasePolicy) -> Result<Self, CollabSpecError> {
        policy.validate()?;
        Ok(Self {
            policy,
            next_lease_seq: 1,
            next_fencing_seq: 1,
            leases: BTreeMap::new(),
            highest_fencing: BTreeMap::new(),
            audit_log: Vec::new(),
        })
    }

    pub fn lease_by_id(&self, id: LeaseId) -> Option<&TrackLease> {
        self.leases.get(&id)
    }

    pub fn audit_log(&self) -> &[(u64, LeaseId, &'static str)] {
        &self.audit_log
    }

    pub fn sweep_expired(&mut self, now_ms: u64) -> Vec<LeaseId> {
        let mut revoked = Vec::new();
        for lease in self.leases.values_mut() {
            if !lease.state.is_holding() {
                continue;
            }
            if now_ms >= lease.grace_until_ms {
                lease.state = LeaseState::Revoked;
                revoked.push(lease.lease_id);
                self.audit_log
                    .push((now_ms, lease.lease_id, "租约超过宽限期已自动回收"));
            } else if now_ms >= lease.expires_at_ms && lease.state == LeaseState::Active {
                lease.state = LeaseState::GraceExpired;
                self.audit_log
                    .push((now_ms, lease.lease_id, "租约到期进入宽限窗口"));
            }
        }
        revoked
    }

    fn owned_lease_mut(
        &mut self,
        id: LeaseId,
        peer: PeerId,
        sess: SessionId,
    ) -> Result<&mut TrackLease, CollabSpecError> {
        let lease = self
            .leases
            .get_mut(&id)
            .ok_or(err_rej(id, "未找到目标租约"))?;
        if lease.holder != peer || lease.session_id != sess {
            return Err(err_rej(id, "租约持有者或会话不匹配"));
        }
        Ok(lease)
    }

    pub fn acquire_lease(
        &mut self,
        peer_id: PeerId,
        role: CollaboratorRole,
        session_id: SessionId,
        scope: LockScope,
        mode: LockMode,
        requested_ttl_ms: Option<u64>,
        now_ms: u64,
    ) -> Result<TrackLease, CollabSpecError> {
        if mode == LockMode::Exclusive && !role.can_edit_project() {
            return Err(err_denied(peer_id, role, "申请独占轨道写租约"));
        }
        self.sweep_expired(now_ms);
        let held = self
            .leases
            .values()
            .filter(|l| l.holder == peer_id && l.state.is_holding())
            .count();
        if held >= self.policy.max_leases_per_peer {
            return Err(err_rej(LeaseId(0), "超出单协作者活跃租约配额"));
        }
        for ex in self.leases.values() {
            if ex.state.is_holding()
                && ex.scope.conflicts_with(scope)
                && !ex.mode.is_compatible_with(mode)
            {
                if ex.holder == peer_id
                    && ex.session_id == session_id
                    && ex.scope == scope
                    && ex.mode == mode
                {
                    return Ok(ex.clone());
                }
                return Err(CollabSpecError::LeaseConflict {
                    scope,
                    holder: ex.holder,
                    lease_id: ex.lease_id,
                });
            }
        }
        let (lease_id, token) = (
            LeaseId(self.next_lease_seq),
            FencingToken(self.next_fencing_seq),
        );
        self.next_lease_seq = self.next_lease_seq.saturating_add(1);
        self.next_fencing_seq = self.next_fencing_seq.saturating_add(1);
        let high = self.highest_fencing.entry(scope).or_insert(FencingToken(0));
        *high = (*high).max(token);
        let exp = now_ms.saturating_add(self.policy.clamp_ttl(requested_ttl_ms));
        let lease = TrackLease {
            lease_id,
            scope,
            mode,
            holder: peer_id,
            holder_role: role,
            session_id,
            fencing_token: token,
            acquired_at_ms: now_ms,
            expires_at_ms: exp,
            grace_until_ms: exp.saturating_add(self.policy.grace_window_ms),
            renew_count: 0,
            state: LeaseState::Active,
        };
        self.leases.insert(lease_id, lease.clone());
        self.audit_log.push((now_ms, lease_id, "签发轨道租约"));
        Ok(lease)
    }

    pub fn renew_lease(
        &mut self,
        id: LeaseId,
        peer: PeerId,
        sess: SessionId,
        now_ms: u64,
        req_ttl: Option<u64>,
    ) -> Result<TrackLease, CollabSpecError> {
        self.sweep_expired(now_ms);
        let (ttl, grace, max_r) = (
            self.policy.clamp_ttl(req_ttl),
            self.policy.grace_window_ms,
            self.policy.max_renewals,
        );
        let l = self.owned_lease_mut(id, peer, sess)?;
        if !l.state.is_holding() || now_ms >= l.grace_until_ms || l.renew_count >= max_r {
            return Err(err_rej(id, "租约已失效或达到续租上限"));
        }
        l.renew_count = l.renew_count.saturating_add(1);
        l.expires_at_ms = now_ms.saturating_add(ttl);
        l.grace_until_ms = l.expires_at_ms.saturating_add(grace);
        l.state = LeaseState::Active;
        let out = l.clone();
        self.audit_log.push((now_ms, id, "续租成功"));
        Ok(out)
    }

    pub fn release_lease(
        &mut self,
        id: LeaseId,
        peer: PeerId,
        sess: SessionId,
        now_ms: u64,
    ) -> Result<TrackLease, CollabSpecError> {
        let l = self.owned_lease_mut(id, peer, sess)?;
        l.state = LeaseState::Released;
        let out = l.clone();
        self.audit_log.push((now_ms, id, "主动释放租约"));
        Ok(out)
    }

    pub fn preempt_lease(
        &mut self,
        tid: LeaseId,
        ch: PeerId,
        role: CollaboratorRole,
        sess: SessionId,
        now_ms: u64,
    ) -> Result<TrackLease, CollabSpecError> {
        self.sweep_expired(now_ms);
        if !role.can_edit_project() {
            return Err(err_denied(ch, role, "抢占轨道写租约"));
        }
        let target = self
            .leases
            .get(&tid)
            .ok_or(err_rej(tid, "未找到目标租约"))?
            .clone();
        if !target.state.is_holding() {
            return Err(err_rej(tid, "目标租约已失效"));
        }
        if target.state != LeaseState::GraceExpired {
            if !role.can_preempt_active_lease(target.holder_role) {
                return Err(err_rej(tid, "角色权限不足以抢占活跃租约"));
            }
            if now_ms.saturating_sub(target.acquired_at_ms) < self.policy.preempt_cooldown_ms {
                return Err(err_rej(tid, "目标租约尚在防抖保护期内"));
            }
        }
        if let Some(m) = self.leases.get_mut(&tid) {
            m.state = LeaseState::Preempted;
        }
        self.audit_log.push((now_ms, tid, "高权限协作者抢占租约"));
        self.acquire_lease(
            ch,
            role,
            sess,
            target.scope,
            LockMode::Exclusive,
            None,
            now_ms,
        )
    }

    pub fn invalidate_peer_leases(&mut self, peer_id: PeerId, now_ms: u64) -> Vec<LeaseId> {
        let mut ids = Vec::new();
        for l in self
            .leases
            .values_mut()
            .filter(|l| l.holder == peer_id && l.state.is_holding())
        {
            l.state = LeaseState::Revoked;
            ids.push(l.lease_id);
            self.audit_log
                .push((now_ms, l.lease_id, "协作者离线作废租约"));
        }
        ids
    }

    pub fn validate_fencing_token(
        &self,
        scope: LockScope,
        provided: FencingToken,
    ) -> Result<(), CollabSpecError> {
        let min_req = self
            .highest_fencing
            .iter()
            .filter(|&(&tr, _)| tr.conflicts_with(scope))
            .map(|(_, &tok)| tok)
            .max()
            .map_or(FencingToken(0), |t| t);
        if provided < min_req {
            return Err(CollabSpecError::StaleFencingToken {
                scope,
                provided,
                minimum: min_req,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MergePolicy {
    #[default]
    LwwHybridClock,
    PriorityRoleThenClock,
    PreserveBothAsAlternateTake,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WriteStamp {
    pub hlc: HybridClock,
    pub role: CollaboratorRole,
    pub op_id: OpId,
}

impl WriteStamp {
    pub fn compare_under(self, o: Self, policy: MergePolicy) -> Ordering {
        match policy {
            MergePolicy::LwwHybridClock | MergePolicy::PreserveBothAsAlternateTake => {
                (self.hlc, self.op_id).cmp(&(o.hlc, o.op_id))
            }
            MergePolicy::PriorityRoleThenClock => (
                self.role.authority_rank(),
                self.hlc,
                self.op_id,
            )
                .cmp(&(o.role.authority_rank(), o.hlc, o.op_id)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MixerParam {
    VolumeMillidb(i32),
    PanPermyriad(i16),
    RoutingFlags { mute: bool, solo: bool },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CrdtOpKind {
    SetProjectTempo {
        bpm_millis: u32,
        time_sig_num: u8,
        time_sig_den: u8,
    },
    UpsertClip {
        track_id: TrackId,
        clip_id: ClipId,
        start_tick: u64,
        duration_ticks: u64,
        gain_millidb: i32,
        asset_hash: u64,
    },
    DeleteClip {
        track_id: TrackId,
        clip_id: ClipId,
    },
    SetTrackMixer {
        track_id: TrackId,
        param: MixerParam,
    },
    SetAutomationPoint {
        track_id: TrackId,
        lane_id: u64,
        tick: u64,
        value_ppm: Option<u32>,
    },
    ReorderPluginSlot {
        track_id: TrackId,
        plugin_id: u64,
        order_rank: u64,
    },
}

impl CrdtOpKind {
    pub fn target_scope(&self) -> LockScope {
        match *self {
            Self::SetProjectTempo { .. } => LockScope::ProjectTransport,
            Self::UpsertClip {
                track_id, clip_id, ..
            }
            | Self::DeleteClip { track_id, clip_id } => LockScope::ClipRegion { track_id, clip_id },
            Self::SetTrackMixer { track_id, .. } | Self::ReorderPluginSlot { track_id, .. } => {
                LockScope::TrackMixerChain(track_id)
            }
            Self::SetAutomationPoint {
                track_id, lane_id, ..
            } => LockScope::TrackAutomation(track_id, lane_id),
        }
    }

    pub fn validate(&self, op_id: OpId) -> Result<(), CollabSpecError> {
        let bad = |d: &'static str| Err(CollabSpecError::InvalidPayload(op_id, d));
        match *self {
            Self::SetProjectTempo {
                bpm_millis: b,
                time_sig_num: n,
                time_sig_den: d,
            } => {
                if !(MIN_BPM_MILLIS..=MAX_BPM_MILLIS).contains(&b) {
                    return bad("工程速度超出合法区间");
                }
                if n == 0 || n > 32 || !matches!(d, 1 | 2 | 4 | 8 | 16 | 32) {
                    return bad("工程拍号非法");
                }
            }
            Self::UpsertClip {
                duration_ticks: dur,
                gain_millidb: g,
                ..
            } if dur == 0 || !(MIN_GAIN_MILLIDB..=MAX_GAIN_MILLIDB).contains(&g) => {
                return bad("片段时长或增益超出合法区间");
            }
            Self::SetTrackMixer {
                param: MixerParam::VolumeMillidb(v),
                ..
            } if !(MIN_GAIN_MILLIDB..=MAX_GAIN_MILLIDB).contains(&v) => {
                return bad("轨道音量超出安全范围");
            }
            Self::SetTrackMixer {
                param: MixerParam::PanPermyriad(p),
                ..
            } if !(MIN_PAN_PERMYRIAD..=MAX_PAN_PERMYRIAD).contains(&p) => {
                return bad("轨道声像超出万分比区间");
            }
            Self::SetAutomationPoint {
                value_ppm: Some(v), ..
            } if v > MAX_AUTO_PPM => {
                return bad("自动化节点数值超出上限");
            }
            _ => {}
        }
        Ok(())
    }

    pub fn compaction_key(&self) -> Option<CompactionKey> {
        match *self {
            Self::SetProjectTempo { .. } => Some(CompactionKey::ProjectTempo),
            Self::SetTrackMixer { track_id, param } => Some(match param {
                MixerParam::VolumeMillidb(_) => CompactionKey::TrackVolume(track_id),
                MixerParam::PanPermyriad(_) => CompactionKey::TrackPan(track_id),
                MixerParam::RoutingFlags { .. } => CompactionKey::TrackRouting(track_id),
            }),
            Self::SetAutomationPoint {
                track_id,
                lane_id,
                tick,
                ..
            } => Some(CompactionKey::AutomationPoint(track_id, lane_id, tick)),
            Self::ReorderPluginSlot {
                track_id,
                plugin_id,
                ..
            } => Some(CompactionKey::PluginSlot(track_id, plugin_id)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CompactionKey {
    ProjectTempo,
    TrackVolume(TrackId),
    TrackPan(TrackId),
    TrackRouting(TrackId),
    AutomationPoint(TrackId, u64, u64),
    PluginSlot(TrackId, u64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrdtOpEnvelope {
    pub op_id: OpId,
    pub hlc: HybridClock,
    pub author_role: CollaboratorRole,
    pub fencing_token: Option<FencingToken>,
    pub dependencies: VersionVector,
    pub kind: CrdtOpKind,
}

impl CrdtOpEnvelope {
    pub fn write_stamp(&self) -> WriteStamp {
        WriteStamp {
            hlc: self.hlc,
            role: self.author_role,
            op_id: self.op_id,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictCategory {
    ConcurrentFieldOverwrite,
    ClipTimeOverlap,
    DeletedClipMutation,
    TempoRace,
    PluginOrderTie,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictRecord {
    pub category: ConflictCategory,
    pub scope: LockScope,
    pub winning_op: OpId,
    pub superseded_op: OpId,
    pub summary_zh: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplyOutcome {
    Applied,
    AppliedWithConflict,
    SupersededByNewerState,
    ArchivedAsAlternateTake,
    DuplicateIgnored,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LwwRegister<T> {
    pub value: T,
    pub stamp: WriteStamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TempoSnapshot {
    pub bpm_millis: u32,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipRecord {
    pub track_id: TrackId,
    pub clip_id: ClipId,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub gain_millidb: i32,
    pub asset_hash: u64,
    pub stamp: WriteStamp,
}

impl ClipRecord {
    pub fn overlaps_with(&self, other: &Self) -> bool {
        let a_end = self.start_tick.saturating_add(self.duration_ticks);
        let b_end = other.start_tick.saturating_add(other.duration_ticks);
        self.track_id == other.track_id
            && self.clip_id != other.clip_id
            && self.start_tick < b_end
            && other.start_tick < a_end
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TrackMixerState {
    pub volume_millidb: Option<LwwRegister<i32>>,
    pub pan_permyriad: Option<LwwRegister<i16>>,
    pub routing_flags: Option<LwwRegister<(bool, bool)>>,
}

#[derive(Debug, Clone, Default)]
pub struct CrdtDocumentState {
    project_id: u64,
    merge_policy: MergePolicy,
    tempo: Option<LwwRegister<TempoSnapshot>>,
    clips: BTreeMap<(TrackId, ClipId), ClipRecord>,
    clip_tombstones: BTreeMap<(TrackId, ClipId), WriteStamp>,
    alternate_takes: BTreeMap<(TrackId, ClipId), ClipRecord>,
    mixers: BTreeMap<TrackId, TrackMixerState>,
    automation: BTreeMap<(TrackId, u64, u64), LwwRegister<Option<u32>>>,
    plugin_slots: BTreeMap<(TrackId, u64), LwwRegister<u64>>,
    applied_ops: BTreeSet<OpId>,
    version_vector: VersionVector,
    conflict_log: Vec<ConflictRecord>,
}

impl CrdtDocumentState {
    pub fn new(project_id: u64, merge_policy: MergePolicy) -> Self {
        Self {
            project_id,
            merge_policy,
            ..Self::default()
        }
    }

    pub fn version_vector(&self) -> &VersionVector {
        &self.version_vector
    }

    pub fn tempo(&self) -> Option<TempoSnapshot> {
        self.tempo.as_ref().map(|r| r.value)
    }

    pub fn active_clip(&self, t: TrackId, c: ClipId) -> Option<&ClipRecord> {
        self.clips.get(&(t, c))
    }

    pub fn alternate_takes(&self) -> &BTreeMap<(TrackId, ClipId), ClipRecord> {
        &self.alternate_takes
    }

    pub fn track_mixer(&self, t: TrackId) -> Option<&TrackMixerState> {
        self.mixers.get(&t)
    }

    pub fn automation_point(&self, t: TrackId, l: u64, tick: u64) -> Option<u32> {
        self.automation.get(&(t, l, tick)).and_then(|r| r.value)
    }

    pub fn ordered_plugin_chain(&self, track_id: TrackId) -> Vec<u64> {
        let mut list: Vec<_> = self
            .plugin_slots
            .iter()
            .filter_map(|(&(t, p), r)| (t == track_id).then_some((r.value, r.stamp.hlc, p)))
            .collect();
        list.sort();
        list.into_iter().map(|(_, _, p)| p).collect()
    }

    pub fn conflict_log(&self) -> &[ConflictRecord] {
        &self.conflict_log
    }

    pub fn applied_op_count(&self) -> usize {
        self.applied_ops.len()
    }

    fn log_conflict(
        &mut self,
        c: ConflictCategory,
        s: LockScope,
        w: OpId,
        sup: OpId,
        m: &'static str,
    ) {
        self.conflict_log.push(ConflictRecord {
            category: c,
            scope: s,
            winning_op: w,
            superseded_op: sup,
            summary_zh: m,
        });
    }

    fn maybe_log(
        &mut self,
        p: Option<OpId>,
        c: ConflictCategory,
        s: LockScope,
        w: OpId,
        m: &'static str,
    ) {
        if let Some(sup) = p {
            self.log_conflict(c, s, w, sup, m);
        }
    }

    pub fn apply_operation(
        &mut self,
        op: &CrdtOpEnvelope,
        guard: Option<&LeaseManager>,
    ) -> Result<ApplyOutcome, CollabSpecError> {
        use ConflictCategory as CC;
        use CrdtOpKind as Op;
        if self.applied_ops.contains(&op.op_id) {
            return Ok(ApplyOutcome::DuplicateIgnored);
        }
        if !op.author_role.can_edit_project() {
            return Err(err_denied(
                op.op_id.0,
                op.author_role,
                "合入工程 CRDT 编辑操作",
            ));
        }
        op.kind.validate(op.op_id)?;
        let sc = op.kind.target_scope();
        if let (Some(g), Some(tok)) = (guard, op.fencing_token) {
            g.validate_fencing_token(sc, tok)?;
        }
        let (st, pol) = (op.write_stamp(), self.merge_policy);
        let out = match op.kind {
            Op::SetProjectTempo {
                bpm_millis,
                time_sig_num,
                time_sig_den,
            } => {
                let v = TempoSnapshot {
                    bpm_millis,
                    time_sig_num,
                    time_sig_den,
                };
                let (r, p) = merge_lww(&mut self.tempo, v, st, pol);
                self.maybe_log(p, CC::TempoRace, sc, st.op_id, "速度已收敛");
                r
            }
            Op::UpsertClip {
                track_id,
                clip_id,
                start_tick,
                duration_ticks,
                gain_millidb,
                asset_hash,
            } => self.apply_upsert_clip(ClipRecord {
                track_id,
                clip_id,
                start_tick,
                duration_ticks,
                gain_millidb,
                asset_hash,
                stamp: st,
            }),
            Op::DeleteClip { track_id, clip_id } => self.apply_delete_clip(track_id, clip_id, st),
            Op::SetTrackMixer { track_id: t, param } => {
                let m = self.mixers.entry(t).or_default();
                let (r, p) = match param {
                    MixerParam::VolumeMillidb(v) => merge_lww(&mut m.volume_millidb, v, st, pol),
                    MixerParam::PanPermyriad(v) => merge_lww(&mut m.pan_permyriad, v, st, pol),
                    MixerParam::RoutingFlags { mute, solo } => {
                        merge_lww(&mut m.routing_flags, (mute, solo), st, pol)
                    }
                };
                self.maybe_log(
                    p,
                    CC::ConcurrentFieldOverwrite,
                    sc,
                    st.op_id,
                    "混音器并发已收敛",
                );
                r
            }
            Op::SetAutomationPoint {
                track_id: t,
                lane_id: l,
                tick,
                value_ppm: v,
            } => {
                let mut slot = self.automation.remove(&(t, l, tick));
                let (r, p) = merge_lww(&mut slot, v, st, pol);
                if let Some(reg) = slot {
                    self.automation.insert((t, l, tick), reg);
                }
                self.maybe_log(
                    p,
                    CC::ConcurrentFieldOverwrite,
                    sc,
                    st.op_id,
                    "自动化已收敛",
                );
                r
            }
            Op::ReorderPluginSlot {
                track_id: t,
                plugin_id: p,
                order_rank: rk,
            } => {
                let tie = self
                    .plugin_slots
                    .iter()
                    .any(|(&(tr, pi), r)| tr == t && pi != p && r.value == rk);
                let mut slot = self.plugin_slots.remove(&(t, p));
                let (r, prev) = merge_lww(&mut slot, rk, st, pol);
                if let Some(reg) = slot {
                    self.plugin_slots.insert((t, p), reg);
                }
                self.maybe_log(prev, CC::PluginOrderTie, sc, st.op_id, "插件排序已收敛");
                if tie && r == ApplyOutcome::Applied {
                    ApplyOutcome::AppliedWithConflict
                } else {
                    r
                }
            }
        };
        self.applied_ops.insert(op.op_id);
        self.version_vector.observe(op.op_id.0, op.op_id.1);
        self.version_vector.merge(&op.dependencies);
        Ok(out)
    }

    fn apply_upsert_clip(&mut self, cand: ClipRecord) -> ApplyOutcome {
        use ConflictCategory as CC;
        let (key, pol, st) = ((cand.track_id, cand.clip_id), self.merge_policy, cand.stamp);
        let csc = LockScope::ClipRegion {
            track_id: cand.track_id,
            clip_id: cand.clip_id,
        };
        if let Some(&tomb) = self.clip_tombstones.get(&key) {
            if st.compare_under(tomb, pol) != Ordering::Greater {
                self.log_conflict(
                    CC::DeletedClipMutation,
                    csc,
                    tomb.op_id,
                    st.op_id,
                    "片段已删除",
                );
                return ApplyOutcome::SupersededByNewerState;
            }
        }
        if self.clips.get(&key).map_or(false, |ex| {
            st.compare_under(ex.stamp, pol) != Ordering::Greater
        }) {
            return ApplyOutcome::SupersededByNewerState;
        }
        if pol == MergePolicy::PreserveBothAsAlternateTake {
            let ov: Vec<_> = self
                .clips
                .iter()
                .filter(|&(&k, ex)| k != key && ex.overlaps_with(&cand))
                .map(|(&k, _)| k)
                .collect();
            if !ov.is_empty() {
                let tsc = LockScope::TrackClips(cand.track_id);
                let loser = ov.iter().find_map(|k| {
                    let ex = self.clips.get(k)?;
                    (st.compare_under(ex.stamp, pol) != Ordering::Greater).then_some(ex.stamp.op_id)
                });
                if let Some(w) = loser {
                    self.alternate_takes.insert(key, cand);
                    self.log_conflict(CC::ClipTimeOverlap, tsc, w, st.op_id, "重叠归档为替代 Take");
                    return ApplyOutcome::ArchivedAsAlternateTake;
                }
                for ov_k in ov {
                    if let Some(dem) = self.clips.remove(&ov_k) {
                        let sup = dem.stamp.op_id;
                        self.alternate_takes.insert(ov_k, dem);
                        self.log_conflict(
                            CC::ClipTimeOverlap,
                            tsc,
                            st.op_id,
                            sup,
                            "原片段转替代 Take",
                        );
                    }
                }
                self.clips.insert(key, cand);
                return ApplyOutcome::AppliedWithConflict;
            }
        }
        match self.clips.insert(key, cand) {
            Some(prev) => {
                self.log_conflict(
                    CC::ConcurrentFieldOverwrite,
                    csc,
                    st.op_id,
                    prev.stamp.op_id,
                    "片段已收敛",
                );
                ApplyOutcome::AppliedWithConflict
            }
            None => ApplyOutcome::Applied,
        }
    }

    fn apply_delete_clip(&mut self, t: TrackId, c: ClipId, st: WriteStamp) -> ApplyOutcome {
        let (key, pol) = ((t, c), self.merge_policy);
        if self
            .clip_tombstones
            .get(&key)
            .map_or(true, |&p| st.compare_under(p, pol) == Ordering::Greater)
        {
            self.clip_tombstones.insert(key, st);
        }
        if let Some(ex) = self.clips.get(&key) {
            if st.compare_under(ex.stamp, pol) != Ordering::Less {
                let prev = ex.stamp.op_id;
                self.clips.remove(&key);
                self.alternate_takes.remove(&key);
                let sc = LockScope::ClipRegion {
                    track_id: t,
                    clip_id: c,
                };
                self.log_conflict(
                    ConflictCategory::DeletedClipMutation,
                    sc,
                    st.op_id,
                    prev,
                    "删除移除片段",
                );
                return ApplyOutcome::Applied;
            }
            return ApplyOutcome::SupersededByNewerState;
        }
        self.alternate_takes.remove(&key);
        ApplyOutcome::Applied
    }

    pub fn state_digest(&self) -> u64 {
        let mut h = FnvHasher {
            state: FNV_OFFSET_BASIS,
        };
        h.u64(self.project_id);
        if let Some(r) = &self.tempo {
            h.mix(u64::from(r.value.bpm_millis), r.stamp);
        }
        for (&(t, c), rec) in &self.clips {
            h.mix(
                t.0 ^ c.0 ^ rec.start_tick ^ rec.duration_ticks ^ rec.asset_hash,
                rec.stamp,
            );
        }
        for (&(t, c), &s) in &self.clip_tombstones {
            h.mix(t.0 ^ c.0, s);
        }
        for (&(t, c), rec) in &self.alternate_takes {
            h.mix(t.0 ^ c.0 ^ rec.asset_hash, rec.stamp);
        }
        for (&t, m) in &self.mixers {
            h.u64(t.0);
            if let Some(r) = &m.volume_millidb {
                h.mix(r.value as u64, r.stamp);
            }
            if let Some(r) = &m.pan_permyriad {
                h.mix(r.value as u64, r.stamp);
            }
            if let Some(r) = &m.routing_flags {
                h.mix((u64::from(r.value.0) << 1) | u64::from(r.value.1), r.stamp);
            }
        }
        for (&(t, l, tick), reg) in &self.automation {
            h.mix(
                t.0 ^ l ^ tick ^ reg.value.map_or(u64::MAX, u64::from),
                reg.stamp,
            );
        }
        for (&(t, pid), reg) in &self.plugin_slots {
            h.mix(t.0 ^ pid ^ reg.value, reg.stamp);
        }
        h.state
    }
}

fn merge_lww<T: Copy + Eq>(
    slot: &mut Option<LwwRegister<T>>,
    value: T,
    stamp: WriteStamp,
    policy: MergePolicy,
) -> (ApplyOutcome, Option<OpId>) {
    let Some(ex) = slot.as_mut() else {
        *slot = Some(LwwRegister { value, stamp });
        return (ApplyOutcome::Applied, None);
    };
    if stamp.compare_under(ex.stamp, policy) != Ordering::Greater {
        return (ApplyOutcome::SupersededByNewerState, None);
    }
    let (prev, diff) = (ex.stamp.op_id, ex.value != value);
    ex.value = value;
    ex.stamp = stamp;
    if diff {
        (ApplyOutcome::AppliedWithConflict, Some(prev))
    } else {
        (ApplyOutcome::Applied, None)
    }
}

struct FnvHasher {
    state: u64,
}

impl FnvHasher {
    fn u64(&mut self, v: u64) {
        for b in v.to_le_bytes() {
            self.state = (self.state ^ u64::from(b)).wrapping_mul(FNV_PRIME);
        }
    }

    fn mix(&mut self, v: u64, s: WriteStamp) {
        self.u64(v);
        self.u64(s.hlc.wall_ms ^ u64::from(s.hlc.logical));
        self.u64(s.hlc.peer_id.0 ^ s.op_id.1);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionPhase {
    OnlineSynced,
    OfflineEditing,
    ReconnectingHandshake,
    DeltaCatchUp,
    ReconcilingConflicts,
    DegradedReadOnly,
}

impl ConnectionPhase {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::OnlineSynced => "在线已同步",
            Self::OfflineEditing => "离线本地编辑",
            Self::ReconnectingHandshake => "重连握手协商",
            Self::DeltaCatchUp => "增量补丁追赶",
            Self::ReconcilingConflicts => "冲突合并对账",
            Self::DegradedReadOnly => "降级只读等待快照",
        }
    }

    pub fn can_transition_to(self, next: Self) -> bool {
        use ConnectionPhase as P;
        self == next
            || matches!(
                (self, next),
                (P::OnlineSynced, P::OfflineEditing | P::DegradedReadOnly)
                    | (
                        P::OfflineEditing,
                        P::ReconnectingHandshake | P::DegradedReadOnly
                    )
                    | (
                        P::ReconnectingHandshake,
                        P::DeltaCatchUp | P::DegradedReadOnly | P::OfflineEditing
                    )
                    | (
                        P::DeltaCatchUp,
                        P::ReconcilingConflicts | P::OnlineSynced | P::OfflineEditing
                    )
                    | (
                        P::ReconcilingConflicts,
                        P::OnlineSynced | P::DegradedReadOnly
                    )
                    | (P::DegradedReadOnly, P::OnlineSynced)
            )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OfflineSyncConfig {
    pub max_pending_ops: usize,
    pub max_offline_duration_ms: u64,
    pub sync_batch_size: usize,
    pub max_clock_drift_ms: u64,
    pub base_retry_backoff_ms: u64,
    pub max_retry_backoff_ms: u64,
}

impl Default for OfflineSyncConfig {
    fn default() -> Self {
        Self {
            max_pending_ops: 4_096,
            max_offline_duration_ms: 86_400_000,
            sync_batch_size: 128,
            max_clock_drift_ms: 5_000,
            base_retry_backoff_ms: 500,
            max_retry_backoff_ms: 30_000,
        }
    }
}

impl OfflineSyncConfig {
    pub fn validate(&self) -> Result<(), CollabSpecError> {
        if self.max_pending_ops == 0
            || self.max_offline_duration_ms == 0
            || self.sync_batch_size == 0
        {
            return Err(err_cfg(
                "offline_limits",
                "离线容量、时长与批次上限均须大于 0",
            ));
        }
        if self.base_retry_backoff_ms == 0 || self.base_retry_backoff_ms > self.max_retry_backoff_ms
        {
            return Err(err_cfg("retry_backoff_ms", "重连退避间隔配置非法"));
        }
        Ok(())
    }

    pub fn retry_backoff_ms(&self, attempt: u32) -> u64 {
        let factor = 1u64.checked_shl(attempt.min(16)).map_or(u64::MAX, |v| v);
        self.base_retry_backoff_ms
            .saturating_mul(factor)
            .min(self.max_retry_backoff_ms)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfflineOutbox {
    capacity: usize,
    pending: VecDeque<CrdtOpEnvelope>,
    compacted_count: usize,
}

impl OfflineOutbox {
    pub fn new(capacity: usize) -> Result<Self, CollabSpecError> {
        if capacity == 0 {
            return Err(err_cfg("capacity", "离线队列容量必须大于 0"));
        }
        Ok(Self {
            capacity,
            pending: VecDeque::new(),
            compacted_count: 0,
        })
    }

    pub fn enqueue(&mut self, op: CrdtOpEnvelope) -> Result<(), CollabSpecError> {
        if self.pending.len() >= self.capacity {
            return Err(CollabSpecError::OfflineLimitReached(
                "离线编辑队列已达容量上限",
            ));
        }
        self.pending.push_back(op);
        Ok(())
    }

    pub fn len(&self) -> usize {
        self.pending.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    pub fn compacted_count(&self) -> usize {
        self.compacted_count
    }

    pub fn compact_redundant_ops(&mut self) -> usize {
        let mut latest = BTreeMap::new();
        for (idx, op) in self.pending.iter().enumerate() {
            if let Some(key) = op.kind.compaction_key() {
                latest.insert(key, idx);
            }
        }
        let before = self.pending.len();
        let mut kept = VecDeque::with_capacity(before);
        for (idx, op) in self.pending.drain(..).enumerate() {
            if op
                .kind
                .compaction_key()
                .map_or(true, |k| latest.get(&k).copied() == Some(idx))
            {
                kept.push_back(op);
            }
        }
        let removed = before.saturating_sub(kept.len());
        self.compacted_count = self.compacted_count.saturating_add(removed);
        self.pending = kept;
        removed
    }

    pub fn drain_all(&mut self) -> Vec<CrdtOpEnvelope> {
        self.pending.drain(..).collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReconnectReport {
    pub final_phase: ConnectionPhase,
    pub offline_duration_ms: u64,
    pub invalidated_lease_ids: Vec<LeaseId>,
    pub remote_ops_applied: usize,
    pub local_ops_replayed: usize,
    pub post_sync_digest: u64,
}

#[derive(Debug, Clone)]
pub struct SyncSessionCoordinator {
    peer_id: PeerId,
    role: CollaboratorRole,
    config: OfflineSyncConfig,
    phase: ConnectionPhase,
    clock: HybridClock,
    offline_since_ms: Option<u64>,
    outbox: OfflineOutbox,
    op_history: Vec<CrdtOpEnvelope>,
}

impl SyncSessionCoordinator {
    pub fn new(
        peer_id: PeerId,
        role: CollaboratorRole,
        wall_ms: u64,
        config: OfflineSyncConfig,
    ) -> Result<Self, CollabSpecError> {
        config.validate()?;
        Ok(Self {
            peer_id,
            role,
            config,
            phase: ConnectionPhase::OnlineSynced,
            clock: HybridClock::new(wall_ms, 0, peer_id),
            offline_since_ms: None,
            outbox: OfflineOutbox::new(config.max_pending_ops)?,
            op_history: Vec::new(),
        })
    }

    pub fn phase(&self) -> ConnectionPhase {
        self.phase
    }

    pub fn outbox(&self) -> &OfflineOutbox {
        &self.outbox
    }

    pub fn transition_phase(&mut self, next: ConnectionPhase) -> Result<(), CollabSpecError> {
        if !self.phase.can_transition_to(next) {
            return Err(CollabSpecError::InvalidPhaseTransition(self.phase, next));
        }
        self.phase = next;
        Ok(())
    }

    pub fn enter_offline(
        &mut self,
        now_ms: u64,
        mgr: &mut LeaseManager,
    ) -> Result<Vec<LeaseId>, CollabSpecError> {
        self.transition_phase(ConnectionPhase::OfflineEditing)?;
        self.offline_since_ms = Some(now_ms);
        Ok(mgr.invalidate_peer_leases(self.peer_id, now_ms))
    }

    pub fn produce_local_op(
        &mut self,
        doc: &mut CrdtDocumentState,
        kind: CrdtOpKind,
        token: Option<FencingToken>,
        now_ms: u64,
        lease_guard: Option<&LeaseManager>,
    ) -> Result<(CrdtOpEnvelope, ApplyOutcome), CollabSpecError> {
        if self.phase == ConnectionPhase::DegradedReadOnly {
            return Err(CollabSpecError::SnapshotRequired(
                self.peer_id,
                "降级只读状态禁止本地写入",
            ));
        }
        if !self.role.can_edit_project() {
            return Err(err_denied(self.peer_id, self.role, "生成本地编辑操作"));
        }
        let next_clock = self.clock.tick_local(now_ms)?;
        let mut deps = doc.version_vector().clone();
        let seq = deps.increment(self.peer_id);
        let env = CrdtOpEnvelope {
            op_id: OpId(self.peer_id, seq),
            hlc: next_clock,
            author_role: self.role,
            fencing_token: token,
            dependencies: doc.version_vector().clone(),
            kind,
        };
        let offline = self.phase == ConnectionPhase::OfflineEditing;
        let outcome = doc.apply_operation(&env, if offline { None } else { lease_guard })?;
        self.clock = next_clock;
        self.op_history.push(env.clone());
        if offline {
            self.outbox.enqueue(env.clone())?;
        }
        Ok((env, outcome))
    }

    pub fn build_delta_for(
        &self,
        remote_vec: &VersionVector,
        local_vec: &VersionVector,
    ) -> Vec<CrdtOpEnvelope> {
        let missing = local_vec.missing_for_target(remote_vec);
        let mut ops: Vec<_> = self
            .op_history
            .iter()
            .filter(|op| {
                missing
                    .get(&op.op_id.0)
                    .map_or(false, |&(s, e)| op.op_id.1 >= s && op.op_id.1 <= e)
            })
            .cloned()
            .collect();
        ops.sort_by(|a, b| (a.hlc, a.op_id).cmp(&(b.hlc, b.op_id)));
        ops
    }

    pub fn reconcile_reconnect(
        &mut self,
        local_doc: &mut CrdtDocumentState,
        remote_doc: &mut CrdtDocumentState,
        remote_delta: &[CrdtOpEnvelope],
        mgr: &mut LeaseManager,
        now_ms: u64,
    ) -> Result<ReconnectReport, CollabSpecError> {
        let offline_ms = self
            .offline_since_ms
            .map_or(0, |s| now_ms.saturating_sub(s));
        if offline_ms > self.config.max_offline_duration_ms {
            self.phase = ConnectionPhase::DegradedReadOnly;
            return Err(CollabSpecError::OfflineLimitReached(
                "离线时长超过增量重连上限，需拉取全量快照",
            ));
        }
        self.transition_phase(ConnectionPhase::ReconnectingHandshake)?;
        let invalidated = mgr.invalidate_peer_leases(self.peer_id, now_ms);
        self.transition_phase(ConnectionPhase::DeltaCatchUp)?;
        let mut remote_applied = 0usize;
        for op in remote_delta {
            self.clock = self
                .clock
                .merge_remote(op.hlc, now_ms, self.config.max_clock_drift_ms)?;
            if local_doc.apply_operation(op, None)? != ApplyOutcome::DuplicateIgnored {
                remote_applied = remote_applied.saturating_add(1);
            }
        }
        self.transition_phase(ConnectionPhase::ReconcilingConflicts)?;
        self.outbox.compact_redundant_ops();
        let mut local_replayed = 0usize;
        for mut op in self.outbox.drain_all() {
            op.fencing_token = None;
            if remote_doc.apply_operation(&op, None)? != ApplyOutcome::DuplicateIgnored {
                local_replayed = local_replayed.saturating_add(1);
            }
        }
        self.offline_since_ms = None;
        self.transition_phase(ConnectionPhase::OnlineSynced)?;
        Ok(ReconnectReport {
            final_phase: self.phase,
            offline_duration_ms: offline_ms,
            invalidated_lease_ids: invalidated,
            remote_ops_applied: remote_applied,
            local_ops_replayed: local_replayed,
            post_sync_digest: local_doc.state_digest(),
        })
    }

    pub fn recover_from_snapshot(&mut self, now_ms: u64) -> Result<(), CollabSpecError> {
        if self.phase != ConnectionPhase::DegradedReadOnly {
            return Err(CollabSpecError::InvalidPhaseTransition(
                self.phase,
                ConnectionPhase::OnlineSynced,
            ));
        }
        self.clock = self.clock.tick_local(now_ms)?;
        self.offline_since_ms = None;
        let _ = self.outbox.drain_all();
        self.transition_phase(ConnectionPhase::OnlineSynced)
    }
}

pub fn verify_replica_convergence(replicas: &BTreeMap<PeerId, &CrdtDocumentState>) -> bool {
    let mut iter = replicas.values().map(|d| d.state_digest());
    iter.next().map_or(true, |first| iter.all(|d| d == first))
}

#[cfg(test)]
mod tests;
