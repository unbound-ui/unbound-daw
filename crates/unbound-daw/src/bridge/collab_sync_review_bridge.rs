use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const MAX_ACTIVE_PEERS: usize = 32;
pub const MAX_REVIEW_THREADS: usize = 512;
pub const DEFAULT_HEARTBEAT_TIMEOUT_MS: u64 = 15_000;
pub const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PeerRole {
    Owner,
    MixEngineer,
    MasteringEngineer,
    Reviewer,
    Observer,
}

impl PeerRole {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Owner => "主控制作人",
            Self::MixEngineer => "混音工程师",
            Self::MasteringEngineer => "母带工程师",
            Self::Reviewer => "审片评审人",
            Self::Observer => "只读旁听",
        }
    }

    #[must_use]
    pub const fn can_comment(self) -> bool {
        !matches!(self, Self::Observer)
    }

    #[must_use]
    pub const fn can_resolve(self) -> bool {
        matches!(
            self,
            Self::Owner | Self::MixEngineer | Self::MasteringEngineer | Self::Reviewer
        )
    }

    #[must_use]
    pub const fn can_apply_patch(self) -> bool {
        matches!(
            self,
            Self::Owner | Self::MixEngineer | Self::MasteringEngineer
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReviewThreadStatus {
    Open,
    ChangesRequested,
    Approved,
    Resolved,
    Archived,
}

impl ReviewThreadStatus {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Open => "待处理",
            Self::ChangesRequested => "需修改",
            Self::Approved => "已批准",
            Self::Resolved => "已解决",
            Self::Archived => "已归档",
        }
    }

    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::Open => 0,
            Self::ChangesRequested => 1,
            Self::Approved => 2,
            Self::Resolved => 3,
            Self::Archived => 4,
        }
    }

    #[must_use]
    pub const fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::Open),
            1 => Some(Self::ChangesRequested),
            2 => Some(Self::Approved),
            3 => Some(Self::Resolved),
            4 => Some(Self::Archived),
            _ => None,
        }
    }

    #[must_use]
    pub const fn can_transition_to(self, next: Self) -> bool {
        if matches!(self, Self::Archived) {
            return false;
        }
        match (self, next) {
            (
                Self::Open,
                Self::ChangesRequested | Self::Approved | Self::Resolved | Self::Archived,
            ) => true,
            (
                Self::ChangesRequested,
                Self::Open | Self::Approved | Self::Resolved | Self::Archived,
            ) => true,
            (Self::Approved, Self::ChangesRequested | Self::Resolved | Self::Archived) => true,
            (Self::Resolved, Self::Open | Self::Archived) => true,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThreadFilterTab {
    All,
    OpenOnly,
    ChangesRequested,
    Approved,
    Resolved,
}

impl ThreadFilterTab {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::All => "全部批注",
            Self::OpenOnly => "待处理",
            Self::ChangesRequested => "需修改",
            Self::Approved => "已批准",
            Self::Resolved => "已解决",
        }
    }

    #[must_use]
    pub const fn matches(self, status: ReviewThreadStatus) -> bool {
        match self {
            Self::All => !matches!(status, ReviewThreadStatus::Archived),
            Self::OpenOnly => matches!(status, ReviewThreadStatus::Open),
            Self::ChangesRequested => matches!(status, ReviewThreadStatus::ChangesRequested),
            Self::Approved => matches!(status, ReviewThreadStatus::Approved),
            Self::Resolved => matches!(status, ReviewThreadStatus::Resolved),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CausalStamp {
    pub lamport: u64,
    pub peer_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerPresenceState {
    pub peer_id: String,
    pub display_name: String,
    pub role: PeerRole,
    pub playhead_sample: u64,
    pub is_playing: bool,
    pub follow_target_peer_id: Option<String>,
    pub last_heartbeat_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowCursorSnapshot {
    pub follow_enabled: bool,
    pub target_peer_id: Option<String>,
    pub target_display_name: Option<String>,
    pub synced_playhead_sample: u64,
    pub synced_is_playing: bool,
    pub target_online: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewComment {
    pub comment_id: String,
    pub author_id: String,
    pub body_text: String,
    pub created_unix_ms: u64,
    pub causal: CausalStamp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewAnnotationThread {
    pub thread_id: String,
    pub timecode_sample: u64,
    pub track_id: Option<String>,
    pub title: String,
    pub status: ReviewThreadStatus,
    pub comments: Vec<ReviewComment>,
    pub last_causal: CausalStamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnapshotNodeDomain {
    GlobalTransport,
    TrackMetadata,
    AudioClip,
    MidiSequence,
    AutomationLane,
    MixerInsert,
    RoutingGraph,
}

impl SnapshotNodeDomain {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::GlobalTransport => "全局走带",
            Self::TrackMetadata => "轨道元数据",
            Self::AudioClip => "音频片段",
            Self::MidiSequence => "音符序列",
            Self::AutomationLane => "自动化包络",
            Self::MixerInsert => "混音插件槽",
            Self::RoutingGraph => "信号路由图",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThreeWayConflictKind {
    BothModifiedSameEntity,
    ModifyDeleteConflict,
    BothAddedDifferentContent,
}

impl ThreeWayConflictKind {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::BothModifiedSameEntity => "双方同时修改同一实体",
            Self::ModifyDeleteConflict => "修改与删除冲突",
            Self::BothAddedDifferentContent => "双方新增不同内容",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MerklePreflightStatus {
    Idle,
    VerifiedReady,
    BaseRootMismatch,
    BundleChecksumInvalid,
    ConflictsBlocked,
    RoleDenied,
}

impl MerklePreflightStatus {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "待预检",
            Self::VerifiedReady => "校验通过，可应用补丁",
            Self::BaseRootMismatch => "基线根哈希不匹配",
            Self::BundleChecksumInvalid => "补丁包校验和无效",
            Self::ConflictsBlocked => "存在未解决三方冲突",
            Self::RoleDenied => "当前角色无权应用补丁",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MerklePatchPreflight {
    pub base_snapshot_id: String,
    pub target_snapshot_id: String,
    pub base_root_hash: [u8; 32],
    pub expected_base_root_hash: [u8; 32],
    pub target_root_hash: [u8; 32],
    pub checksum_valid: bool,
    pub domain_change_counts: BTreeMap<SnapshotNodeDomain, u32>,
    pub skipped_unchanged_domains: BTreeSet<SnapshotNodeDomain>,
    pub conflict_counts: BTreeMap<ThreeWayConflictKind, u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchGateReport {
    pub status: MerklePreflightStatus,
    pub can_apply_patch: bool,
    pub total_changed_entities: u32,
    pub total_conflicts: u32,
    pub root_short_hex: String,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CollabReviewCommand {
    SelectFilter(ThreadFilterTab),
    ToggleFollowMode(bool),
    FollowPeer(String),
    SelectThread(String),
    JumpToThreadTimecode(String),
    OpenThread {
        thread_id: String,
        timecode_sample: u64,
        track_id: Option<String>,
        title: String,
        initial_body: String,
        created_unix_ms: u64,
    },
    ReplyThread {
        thread_id: String,
        comment_id: String,
        body_text: String,
        created_unix_ms: u64,
    },
    SetThreadStatus {
        thread_id: String,
        status: ReviewThreadStatus,
    },
    RequestApplyPatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CollabReviewEvent {
    FilterChanged(ThreadFilterTab),
    FollowUpdated(FollowCursorSnapshot),
    ThreadSelected(String),
    SeekRequested {
        thread_id: String,
        timecode_sample: u64,
        timecode_label: String,
    },
    ThreadOpened {
        thread_id: String,
        causal: CausalStamp,
    },
    ReplyAppended {
        thread_id: String,
        comment_id: String,
        causal: CausalStamp,
    },
    StatusChanged {
        thread_id: String,
        from: ReviewThreadStatus,
        to: ReviewThreadStatus,
        causal: CausalStamp,
    },
    PatchApplyApproved {
        target_snapshot_id: String,
        root_short_hex: String,
    },
    PatchApplyBlocked {
        status: MerklePreflightStatus,
        reason_zh: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadSummaryCounts {
    pub total_active: u32,
    pub open_count: u32,
    pub changes_requested_count: u32,
    pub approved_count: u32,
    pub resolved_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollabReviewBridgeSnapshot {
    pub local_peer_id: String,
    pub local_role_label_zh: &'static str,
    pub active_filter: ThreadFilterTab,
    pub online_peer_count: usize,
    pub follow: FollowCursorSnapshot,
    pub selected_thread_id: Option<String>,
    pub visible_thread_ids: Vec<String>,
    pub counts: ThreadSummaryCounts,
    pub patch_gate: PatchGateReport,
    pub status_summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CollabReviewError {
    EmptyIdentifier(&'static str),
    EmptyText(&'static str),
    PermissionDenied {
        role: PeerRole,
        action_zh: &'static str,
    },
    PeerNotFound(String),
    ThreadNotFound(String),
    DuplicateThread(String),
    DuplicateEventIgnored,
    CapacityExceeded {
        kind_zh: &'static str,
        max: usize,
    },
    InvalidTransition {
        from: ReviewThreadStatus,
        to: ReviewThreadStatus,
    },
    InvalidStatusCode(u8),
}

impl fmt::Display for CollabReviewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier(field) => write!(f, "标识字段不能为空：{field}"),
            Self::EmptyText(field) => write!(f, "文本内容不能为空：{field}"),
            Self::PermissionDenied { role, action_zh } => {
                write!(f, "角色「{}」无权执行操作：{action_zh}", role.label_zh())
            }
            Self::PeerNotFound(id) => write!(f, "未找到协作者：{id}"),
            Self::ThreadNotFound(id) => write!(f, "未找到批注线程：{id}"),
            Self::DuplicateThread(id) => write!(f, "批注线程已存在：{id}"),
            Self::DuplicateEventIgnored => write!(f, "检测到重复因果事件，已幂等跳过"),
            Self::CapacityExceeded { kind_zh, max } => {
                write!(f, "{kind_zh}数量已达上限（最多 {max} 项）")
            }
            Self::InvalidTransition { from, to } => {
                write!(
                    f,
                    "不允许的状态流转：{} -> {}",
                    from.label_zh(),
                    to.label_zh()
                )
            }
            Self::InvalidStatusCode(code) => write!(f, "无效的批注状态编码：{code}"),
        }
    }
}

impl std::error::Error for CollabReviewError {}

pub struct CollabReviewBridge {
    local_peer_id: String,
    local_role: PeerRole,
    sample_rate_hz: u32,
    heartbeat_timeout_ms: u64,
    lamport: u64,
    seen_stamps: BTreeSet<CausalStamp>,
    peers: BTreeMap<String, PeerPresenceState>,
    threads: BTreeMap<String, ReviewAnnotationThread>,
    active_filter: ThreadFilterTab,
    selected_thread_id: Option<String>,
    follow_enabled: bool,
    follow_target_peer_id: Option<String>,
    local_playhead_sample: u64,
    local_is_playing: bool,
    preflight: Option<MerklePatchPreflight>,
}

impl CollabReviewBridge {
    pub fn new(
        local_peer_id: &str,
        local_role: PeerRole,
        sample_rate_hz: u32,
    ) -> Result<Self, CollabReviewError> {
        let trimmed = local_peer_id.trim();
        if trimmed.is_empty() {
            return Err(CollabReviewError::EmptyIdentifier("本地协作者标识"));
        }
        let safe_sr = if sample_rate_hz == 0 {
            DEFAULT_SAMPLE_RATE_HZ
        } else {
            sample_rate_hz
        };
        Ok(Self {
            local_peer_id: trimmed.to_owned(),
            local_role,
            sample_rate_hz: safe_sr,
            heartbeat_timeout_ms: DEFAULT_HEARTBEAT_TIMEOUT_MS,
            lamport: 0,
            seen_stamps: BTreeSet::new(),
            peers: BTreeMap::new(),
            threads: BTreeMap::new(),
            active_filter: ThreadFilterTab::All,
            selected_thread_id: None,
            follow_enabled: false,
            follow_target_peer_id: None,
            local_playhead_sample: 0,
            local_is_playing: false,
            preflight: None,
        })
    }

    pub fn set_heartbeat_timeout_ms(&mut self, timeout_ms: u64) {
        self.heartbeat_timeout_ms = timeout_ms.max(1_000);
    }

    pub fn set_local_role(&mut self, role: PeerRole) {
        self.local_role = role;
    }

    pub fn set_local_transport(&mut self, playhead_sample: u64, is_playing: bool) {
        self.local_playhead_sample = playhead_sample;
        self.local_is_playing = is_playing;
    }

    pub fn upsert_peer_presence(
        &mut self,
        presence: PeerPresenceState,
    ) -> Result<(), CollabReviewError> {
        if presence.peer_id.trim().is_empty() {
            return Err(CollabReviewError::EmptyIdentifier("协作者标识"));
        }
        if !self.peers.contains_key(&presence.peer_id) && self.peers.len() >= MAX_ACTIVE_PEERS {
            return Err(CollabReviewError::CapacityExceeded {
                kind_zh: "在线协作者",
                max: MAX_ACTIVE_PEERS,
            });
        }
        if self.follow_enabled
            && self.follow_target_peer_id.as_deref() == Some(presence.peer_id.as_str())
        {
            self.local_playhead_sample = presence.playhead_sample;
            self.local_is_playing = presence.is_playing;
        }
        self.peers.insert(presence.peer_id.clone(), presence);
        Ok(())
    }

    pub fn evict_stale_peers(&mut self, now_unix_ms: u64) -> Vec<String> {
        let timeout = self.heartbeat_timeout_ms;
        let stale_ids: Vec<String> = self
            .peers
            .iter()
            .filter(|(_, p)| now_unix_ms.saturating_sub(p.last_heartbeat_ms) > timeout)
            .map(|(id, _)| id.clone())
            .collect();
        for id in &stale_ids {
            self.peers.remove(id);
            if self.follow_target_peer_id.as_deref() == Some(id.as_str()) {
                self.follow_enabled = false;
                self.follow_target_peer_id = None;
            }
        }
        stale_ids
    }

    #[must_use]
    pub fn online_peers(&self) -> Vec<&PeerPresenceState> {
        self.peers.values().collect()
    }

    #[must_use]
    pub fn follow_snapshot(&self) -> FollowCursorSnapshot {
        if let Some(target_id) = self.follow_target_peer_id.as_deref() {
            if let Some(peer) = self.peers.get(target_id) {
                return FollowCursorSnapshot {
                    follow_enabled: self.follow_enabled,
                    target_peer_id: Some(peer.peer_id.clone()),
                    target_display_name: Some(peer.display_name.clone()),
                    synced_playhead_sample: if self.follow_enabled {
                        peer.playhead_sample
                    } else {
                        self.local_playhead_sample
                    },
                    synced_is_playing: if self.follow_enabled {
                        peer.is_playing
                    } else {
                        self.local_is_playing
                    },
                    target_online: true,
                };
            }
            return FollowCursorSnapshot {
                follow_enabled: false,
                target_peer_id: Some(target_id.to_owned()),
                target_display_name: None,
                synced_playhead_sample: self.local_playhead_sample,
                synced_is_playing: self.local_is_playing,
                target_online: false,
            };
        }
        FollowCursorSnapshot {
            follow_enabled: false,
            target_peer_id: None,
            target_display_name: None,
            synced_playhead_sample: self.local_playhead_sample,
            synced_is_playing: self.local_is_playing,
            target_online: false,
        }
    }

    pub fn update_merkle_preflight(&mut self, preflight: MerklePatchPreflight) {
        self.preflight = Some(preflight);
    }

    pub fn clear_merkle_preflight(&mut self) {
        self.preflight = None;
    }

    #[must_use]
    pub fn evaluate_patch_gate(&self) -> PatchGateReport {
        let Some(pf) = self.preflight.as_ref() else {
            return PatchGateReport {
                status: MerklePreflightStatus::Idle,
                can_apply_patch: false,
                total_changed_entities: 0,
                total_conflicts: 0,
                root_short_hex: "00000000".to_owned(),
                reason_zh: "尚未执行版本快照补丁预检".to_owned(),
            };
        };

        let total_changed_entities = pf
            .domain_change_counts
            .values()
            .copied()
            .fold(0_u32, u32::saturating_add);
        let total_conflicts = pf
            .conflict_counts
            .values()
            .copied()
            .fold(0_u32, u32::saturating_add);
        let root_short_hex = short_hex(&pf.target_root_hash);

        if pf.base_root_hash != pf.expected_base_root_hash {
            return PatchGateReport {
                status: MerklePreflightStatus::BaseRootMismatch,
                can_apply_patch: false,
                total_changed_entities,
                total_conflicts,
                root_short_hex,
                reason_zh: "本地基线快照根哈希与补丁声明不一致，已拦截应用".to_owned(),
            };
        }
        if !pf.checksum_valid {
            return PatchGateReport {
                status: MerklePreflightStatus::BundleChecksumInvalid,
                can_apply_patch: false,
                total_changed_entities,
                total_conflicts,
                root_short_hex,
                reason_zh: "补丁包完整性校验失败，可能存在传输损坏".to_owned(),
            };
        }
        if total_conflicts > 0 {
            return PatchGateReport {
                status: MerklePreflightStatus::ConflictsBlocked,
                can_apply_patch: false,
                total_changed_entities,
                total_conflicts,
                root_short_hex,
                reason_zh: format!("检测到 {total_conflicts} 项三方冲突，请先裁决后再应用补丁"),
            };
        }
        if !self.local_role.can_apply_patch() {
            return PatchGateReport {
                status: MerklePreflightStatus::RoleDenied,
                can_apply_patch: false,
                total_changed_entities,
                total_conflicts,
                root_short_hex,
                reason_zh: format!("角色「{}」无权执行补丁应用操作", self.local_role.label_zh()),
            };
        }

        PatchGateReport {
            status: MerklePreflightStatus::VerifiedReady,
            can_apply_patch: true,
            total_changed_entities,
            total_conflicts: 0,
            root_short_hex,
            reason_zh: format!(
                "已通过完整性校验，包含 {total_changed_entities} 项语义变更，可安全应用"
            ),
        }
    }

    pub fn ingest_remote_reply(
        &mut self,
        thread_id: &str,
        comment: ReviewComment,
    ) -> Result<(), CollabReviewError> {
        if self.seen_stamps.contains(&comment.causal) {
            return Err(CollabReviewError::DuplicateEventIgnored);
        }
        let thread = self
            .threads
            .get_mut(thread_id)
            .ok_or_else(|| CollabReviewError::ThreadNotFound(thread_id.to_owned()))?;
        self.lamport = self.lamport.max(comment.causal.lamport);
        self.seen_stamps.insert(comment.causal.clone());
        if comment.causal > thread.last_causal {
            thread.last_causal = comment.causal.clone();
        }
        thread.comments.push(comment);
        thread.comments.sort_by(|a, b| {
            a.causal
                .cmp(&b.causal)
                .then_with(|| a.comment_id.cmp(&b.comment_id))
        });
        Ok(())
    }

    pub fn dispatch_command(
        &mut self,
        command: CollabReviewCommand,
    ) -> Result<CollabReviewEvent, CollabReviewError> {
        match command {
            CollabReviewCommand::SelectFilter(tab) => {
                self.active_filter = tab;
                Ok(CollabReviewEvent::FilterChanged(tab))
            }
            CollabReviewCommand::ToggleFollowMode(enabled) => {
                if enabled && self.follow_target_peer_id.is_none() {
                    if let Some(first_peer_id) = self.peers.keys().next().cloned() {
                        self.follow_target_peer_id = Some(first_peer_id);
                    }
                }
                self.follow_enabled = enabled && self.follow_target_peer_id.is_some();
                if self.follow_enabled {
                    if let Some(target_id) = self.follow_target_peer_id.as_deref() {
                        if let Some(peer) = self.peers.get(target_id) {
                            self.local_playhead_sample = peer.playhead_sample;
                            self.local_is_playing = peer.is_playing;
                        }
                    }
                }
                Ok(CollabReviewEvent::FollowUpdated(self.follow_snapshot()))
            }
            CollabReviewCommand::FollowPeer(peer_id) => {
                let peer = self
                    .peers
                    .get(&peer_id)
                    .ok_or_else(|| CollabReviewError::PeerNotFound(peer_id.clone()))?;
                self.follow_enabled = true;
                self.follow_target_peer_id = Some(peer_id);
                self.local_playhead_sample = peer.playhead_sample;
                self.local_is_playing = peer.is_playing;
                Ok(CollabReviewEvent::FollowUpdated(self.follow_snapshot()))
            }
            CollabReviewCommand::SelectThread(thread_id) => {
                if !self.threads.contains_key(&thread_id) {
                    return Err(CollabReviewError::ThreadNotFound(thread_id));
                }
                self.selected_thread_id = Some(thread_id.clone());
                Ok(CollabReviewEvent::ThreadSelected(thread_id))
            }
            CollabReviewCommand::JumpToThreadTimecode(thread_id) => {
                let thread = self
                    .threads
                    .get(&thread_id)
                    .ok_or_else(|| CollabReviewError::ThreadNotFound(thread_id.clone()))?;
                self.selected_thread_id = Some(thread_id.clone());
                self.follow_enabled = false;
                self.local_playhead_sample = thread.timecode_sample;
                Ok(CollabReviewEvent::SeekRequested {
                    thread_id,
                    timecode_sample: thread.timecode_sample,
                    timecode_label: format_timecode_mmss(
                        thread.timecode_sample,
                        self.sample_rate_hz,
                    ),
                })
            }
            CollabReviewCommand::OpenThread {
                thread_id,
                timecode_sample,
                track_id,
                title,
                initial_body,
                created_unix_ms,
            } => {
                if !self.local_role.can_comment() {
                    return Err(CollabReviewError::PermissionDenied {
                        role: self.local_role,
                        action_zh: "新建时间码批注",
                    });
                }
                if thread_id.trim().is_empty() {
                    return Err(CollabReviewError::EmptyIdentifier("批注线程标识"));
                }
                if title.trim().is_empty() {
                    return Err(CollabReviewError::EmptyText("批注标题"));
                }
                if initial_body.trim().is_empty() {
                    return Err(CollabReviewError::EmptyText("批注正文"));
                }
                if self.threads.contains_key(&thread_id) {
                    return Err(CollabReviewError::DuplicateThread(thread_id));
                }
                if self.threads.len() >= MAX_REVIEW_THREADS {
                    return Err(CollabReviewError::CapacityExceeded {
                        kind_zh: "批注线程",
                        max: MAX_REVIEW_THREADS,
                    });
                }
                let causal = self.next_causal_stamp();
                let comment = ReviewComment {
                    comment_id: format!("{thread_id}-c1"),
                    author_id: self.local_peer_id.clone(),
                    body_text: initial_body,
                    created_unix_ms,
                    causal: causal.clone(),
                };
                let thread = ReviewAnnotationThread {
                    thread_id: thread_id.clone(),
                    timecode_sample,
                    track_id,
                    title,
                    status: ReviewThreadStatus::Open,
                    comments: vec![comment],
                    last_causal: causal.clone(),
                };
                self.threads.insert(thread_id.clone(), thread);
                self.selected_thread_id = Some(thread_id.clone());
                Ok(CollabReviewEvent::ThreadOpened { thread_id, causal })
            }
            CollabReviewCommand::ReplyThread {
                thread_id,
                comment_id,
                body_text,
                created_unix_ms,
            } => {
                if !self.local_role.can_comment() {
                    return Err(CollabReviewError::PermissionDenied {
                        role: self.local_role,
                        action_zh: "回复批注线程",
                    });
                }
                if comment_id.trim().is_empty() {
                    return Err(CollabReviewError::EmptyIdentifier("回复标识"));
                }
                if body_text.trim().is_empty() {
                    return Err(CollabReviewError::EmptyText("回复正文"));
                }
                if !self.threads.contains_key(&thread_id) {
                    return Err(CollabReviewError::ThreadNotFound(thread_id));
                }
                let causal = self.next_causal_stamp();
                if let Some(thread) = self.threads.get_mut(&thread_id) {
                    thread.last_causal = causal.clone();
                    thread.comments.push(ReviewComment {
                        comment_id: comment_id.clone(),
                        author_id: self.local_peer_id.clone(),
                        body_text,
                        created_unix_ms,
                        causal: causal.clone(),
                    });
                    thread.comments.sort_by(|a, b| {
                        a.causal
                            .cmp(&b.causal)
                            .then_with(|| a.comment_id.cmp(&b.comment_id))
                    });
                }
                Ok(CollabReviewEvent::ReplyAppended {
                    thread_id,
                    comment_id,
                    causal,
                })
            }
            CollabReviewCommand::SetThreadStatus { thread_id, status } => {
                if !self.local_role.can_resolve() {
                    return Err(CollabReviewError::PermissionDenied {
                        role: self.local_role,
                        action_zh: "变更批注决议状态",
                    });
                }
                let from = self
                    .threads
                    .get(&thread_id)
                    .map(|t| t.status)
                    .ok_or_else(|| CollabReviewError::ThreadNotFound(thread_id.clone()))?;
                if !from.can_transition_to(status) {
                    return Err(CollabReviewError::InvalidTransition { from, to: status });
                }
                let causal = self.next_causal_stamp();
                if let Some(thread) = self.threads.get_mut(&thread_id) {
                    thread.status = status;
                    thread.last_causal = causal.clone();
                }
                Ok(CollabReviewEvent::StatusChanged {
                    thread_id,
                    from,
                    to: status,
                    causal,
                })
            }
            CollabReviewCommand::RequestApplyPatch => {
                let report = self.evaluate_patch_gate();
                if report.can_apply_patch {
                    let target_snapshot_id = self
                        .preflight
                        .as_ref()
                        .map(|pf| pf.target_snapshot_id.clone())
                        .unwrap_or_default();
                    Ok(CollabReviewEvent::PatchApplyApproved {
                        target_snapshot_id,
                        root_short_hex: report.root_short_hex,
                    })
                } else {
                    Ok(CollabReviewEvent::PatchApplyBlocked {
                        status: report.status,
                        reason_zh: report.reason_zh,
                    })
                }
            }
        }
    }

    pub fn dispatch_status_code(
        &mut self,
        thread_id: &str,
        status_code: u8,
    ) -> Result<CollabReviewEvent, CollabReviewError> {
        let status = ReviewThreadStatus::from_code(status_code)
            .ok_or(CollabReviewError::InvalidStatusCode(status_code))?;
        self.dispatch_command(CollabReviewCommand::SetThreadStatus {
            thread_id: thread_id.to_owned(),
            status,
        })
    }

    #[must_use]
    pub fn filtered_threads(&self) -> Vec<&ReviewAnnotationThread> {
        let mut items: Vec<&ReviewAnnotationThread> = self
            .threads
            .values()
            .filter(|t| self.active_filter.matches(t.status))
            .collect();
        items.sort_by(|a, b| {
            a.timecode_sample
                .cmp(&b.timecode_sample)
                .then_with(|| a.thread_id.cmp(&b.thread_id))
        });
        items
    }

    #[must_use]
    pub fn thread_by_id(&self, thread_id: &str) -> Option<&ReviewAnnotationThread> {
        self.threads.get(thread_id)
    }

    #[must_use]
    pub fn summary_counts(&self) -> ThreadSummaryCounts {
        let mut total_active = 0_u32;
        let mut open_count = 0_u32;
        let mut changes_requested_count = 0_u32;
        let mut approved_count = 0_u32;
        let mut resolved_count = 0_u32;
        for thread in self.threads.values() {
            match thread.status {
                ReviewThreadStatus::Open => {
                    total_active = total_active.saturating_add(1);
                    open_count = open_count.saturating_add(1);
                }
                ReviewThreadStatus::ChangesRequested => {
                    total_active = total_active.saturating_add(1);
                    changes_requested_count = changes_requested_count.saturating_add(1);
                }
                ReviewThreadStatus::Approved => {
                    total_active = total_active.saturating_add(1);
                    approved_count = approved_count.saturating_add(1);
                }
                ReviewThreadStatus::Resolved => {
                    total_active = total_active.saturating_add(1);
                    resolved_count = resolved_count.saturating_add(1);
                }
                ReviewThreadStatus::Archived => {}
            }
        }
        ThreadSummaryCounts {
            total_active,
            open_count,
            changes_requested_count,
            approved_count,
            resolved_count,
        }
    }

    #[must_use]
    pub fn snapshot(&self) -> CollabReviewBridgeSnapshot {
        let follow = self.follow_snapshot();
        let counts = self.summary_counts();
        let patch_gate = self.evaluate_patch_gate();
        let visible_thread_ids: Vec<String> = self
            .filtered_threads()
            .into_iter()
            .map(|t| t.thread_id.clone())
            .collect();
        let online_peer_count = self.peers.len();
        let status_summary_zh = format!(
            "在线 {} 人 · 活跃批注 {} 条（待处理 {} / 需修改 {} / 已批准 {}）· 补丁门禁：{}",
            online_peer_count,
            counts.total_active,
            counts.open_count,
            counts.changes_requested_count,
            counts.approved_count,
            patch_gate.status.label_zh()
        );
        CollabReviewBridgeSnapshot {
            local_peer_id: self.local_peer_id.clone(),
            local_role_label_zh: self.local_role.label_zh(),
            active_filter: self.active_filter,
            online_peer_count,
            follow,
            selected_thread_id: self.selected_thread_id.clone(),
            visible_thread_ids,
            counts,
            patch_gate,
            status_summary_zh,
        }
    }

    fn next_causal_stamp(&mut self) -> CausalStamp {
        self.lamport = self.lamport.saturating_add(1);
        let stamp = CausalStamp {
            lamport: self.lamport,
            peer_id: self.local_peer_id.clone(),
        };
        self.seen_stamps.insert(stamp.clone());
        stamp
    }
}

#[must_use]
pub fn format_timecode_mmss(sample_pos: u64, sample_rate_hz: u32) -> String {
    let sr = u64::from(sample_rate_hz.max(1));
    let total_secs = sample_pos / sr;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    let ms = ((sample_pos % sr) * 1000) / sr;
    format!("{mins:02}:{secs:02}.{ms:03}")
}

#[must_use]
pub fn short_hex(hash: &[u8; 32]) -> String {
    format!(
        "{:02x}{:02x}{:02x}{:02x}",
        hash[0], hash[1], hash[2], hash[3]
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_peer(
        id: &str,
        name: &str,
        role: PeerRole,
        playhead: u64,
        hb: u64,
    ) -> PeerPresenceState {
        PeerPresenceState {
            peer_id: id.to_owned(),
            display_name: name.to_owned(),
            role,
            playhead_sample: playhead,
            is_playing: true,
            follow_target_peer_id: None,
            last_heartbeat_ms: hb,
        }
    }

    fn valid_preflight() -> MerklePatchPreflight {
        let mut domain_change_counts = BTreeMap::new();
        domain_change_counts.insert(SnapshotNodeDomain::MidiSequence, 3);
        domain_change_counts.insert(SnapshotNodeDomain::MixerInsert, 1);
        let mut skipped_unchanged_domains = BTreeSet::new();
        skipped_unchanged_domains.insert(SnapshotNodeDomain::GlobalTransport);
        skipped_unchanged_domains.insert(SnapshotNodeDomain::TrackMetadata);
        skipped_unchanged_domains.insert(SnapshotNodeDomain::AudioClip);
        skipped_unchanged_domains.insert(SnapshotNodeDomain::AutomationLane);
        skipped_unchanged_domains.insert(SnapshotNodeDomain::RoutingGraph);
        MerklePatchPreflight {
            base_snapshot_id: "snap-base-01".to_owned(),
            target_snapshot_id: "snap-target-02".to_owned(),
            base_root_hash: [0x11; 32],
            expected_base_root_hash: [0x11; 32],
            target_root_hash: [0xab; 32],
            checksum_valid: true,
            domain_change_counts,
            skipped_unchanged_domains,
            conflict_counts: BTreeMap::new(),
        }
    }

    #[test]
    fn presence_follow_cursor_sync_tracks_online_peer() -> Result<(), CollabReviewError> {
        let mut bridge = CollabReviewBridge::new("peer-local", PeerRole::Owner, 48_000)?;
        bridge.upsert_peer_presence(sample_peer(
            "peer-mix",
            "林致远",
            PeerRole::MixEngineer,
            96_000,
            1_000,
        ))?;
        let event =
            bridge.dispatch_command(CollabReviewCommand::FollowPeer("peer-mix".to_owned()))?;
        assert!(matches!(event, CollabReviewEvent::FollowUpdated(_)));
        let follow = bridge.follow_snapshot();
        assert!(follow.follow_enabled);
        assert!(follow.target_online);
        assert_eq!(follow.target_display_name.as_deref(), Some("林致远"));
        assert_eq!(follow.synced_playhead_sample, 96_000);
        assert!(follow.synced_is_playing);

        bridge.upsert_peer_presence(sample_peer(
            "peer-mix",
            "林致远",
            PeerRole::MixEngineer,
            144_000,
            2_000,
        ))?;
        assert_eq!(bridge.follow_snapshot().synced_playhead_sample, 144_000);
        Ok(())
    }

    #[test]
    fn stale_peer_eviction_clears_follow_target() -> Result<(), CollabReviewError> {
        let mut bridge = CollabReviewBridge::new("peer-local", PeerRole::Owner, 48_000)?;
        bridge.set_heartbeat_timeout_ms(5_000);
        bridge.upsert_peer_presence(sample_peer(
            "peer-a",
            "陈晓",
            PeerRole::Reviewer,
            12_000,
            1_000,
        ))?;
        bridge.upsert_peer_presence(sample_peer(
            "peer-b",
            "周明",
            PeerRole::MixEngineer,
            24_000,
            9_000,
        ))?;
        bridge.dispatch_command(CollabReviewCommand::FollowPeer("peer-a".to_owned()))?;

        let evicted = bridge.evict_stale_peers(10_000);
        assert_eq!(evicted, vec!["peer-a".to_owned()]);
        assert_eq!(bridge.online_peers().len(), 1);
        assert!(!bridge.follow_snapshot().follow_enabled);
        Ok(())
    }

    #[test]
    fn peer_capacity_limit_is_enforced() -> Result<(), CollabReviewError> {
        let mut bridge = CollabReviewBridge::new("peer-local", PeerRole::Owner, 48_000)?;
        for idx in 0..MAX_ACTIVE_PEERS {
            bridge.upsert_peer_presence(sample_peer(
                &format!("peer-{idx:02}"),
                "协作者",
                PeerRole::Reviewer,
                idx as u64,
                1_000,
            ))?;
        }
        let err = bridge.upsert_peer_presence(sample_peer(
            "peer-overflow",
            "超限成员",
            PeerRole::Observer,
            0,
            1_000,
        ));
        assert!(matches!(
            err,
            Err(CollabReviewError::CapacityExceeded {
                kind_zh: "在线协作者",
                max: MAX_ACTIVE_PEERS
            })
        ));
        Ok(())
    }

    #[test]
    fn thread_open_filter_and_timecode_seek_work() -> Result<(), CollabReviewError> {
        let mut bridge = CollabReviewBridge::new("peer-local", PeerRole::MixEngineer, 48_000)?;
        bridge.dispatch_command(CollabReviewCommand::OpenThread {
            thread_id: "t-late".to_owned(),
            timecode_sample: 48_000 * 12,
            track_id: Some("trk-vocal".to_owned()),
            title: "副歌人声齿音偏亮".to_owned(),
            initial_body: "建议在 6.5 千赫兹处适度收敛。".to_owned(),
            created_unix_ms: 1_000,
        })?;
        bridge.dispatch_command(CollabReviewCommand::OpenThread {
            thread_id: "t-early".to_owned(),
            timecode_sample: 48_000 * 3,
            track_id: Some("trk-bass".to_owned()),
            title: "贝斯低频起音略糊".to_owned(),
            initial_body: "检查侧链释放时间是否过长。".to_owned(),
            created_unix_ms: 2_000,
        })?;
        bridge.dispatch_command(CollabReviewCommand::SetThreadStatus {
            thread_id: "t-early".to_owned(),
            status: ReviewThreadStatus::ChangesRequested,
        })?;

        let all_ids: Vec<&str> = bridge
            .filtered_threads()
            .into_iter()
            .map(|t| t.thread_id.as_str())
            .collect();
        assert_eq!(all_ids, vec!["t-early", "t-late"]);

        bridge.dispatch_command(CollabReviewCommand::SelectFilter(
            ThreadFilterTab::ChangesRequested,
        ))?;
        let filtered_ids: Vec<&str> = bridge
            .filtered_threads()
            .into_iter()
            .map(|t| t.thread_id.as_str())
            .collect();
        assert_eq!(filtered_ids, vec!["t-early"]);

        let seek = bridge.dispatch_command(CollabReviewCommand::JumpToThreadTimecode(
            "t-late".to_owned(),
        ))?;
        assert_eq!(
            seek,
            CollabReviewEvent::SeekRequested {
                thread_id: "t-late".to_owned(),
                timecode_sample: 48_000 * 12,
                timecode_label: "00:12.000".to_owned(),
            }
        );
        Ok(())
    }

    #[test]
    fn thread_reply_causal_ordering_and_deduplication() -> Result<(), CollabReviewError> {
        let mut bridge = CollabReviewBridge::new("peer-local", PeerRole::Owner, 48_000)?;
        bridge.dispatch_command(CollabReviewCommand::OpenThread {
            thread_id: "t-1".to_owned(),
            timecode_sample: 48_000,
            track_id: None,
            title: "鼓组底鼓力度".to_owned(),
            initial_body: "前奏底鼓偏轻。".to_owned(),
            created_unix_ms: 100,
        })?;
        let reply_late = ReviewComment {
            comment_id: "c-late".to_owned(),
            author_id: "peer-b".to_owned(),
            body_text: "已确认提升 2 分贝。".to_owned(),
            created_unix_ms: 300,
            causal: CausalStamp {
                lamport: 5,
                peer_id: "peer-b".to_owned(),
            },
        };
        let reply_mid = ReviewComment {
            comment_id: "c-mid".to_owned(),
            author_id: "peer-a".to_owned(),
            body_text: "同意微调并重听副歌衔接。".to_owned(),
            created_unix_ms: 200,
            causal: CausalStamp {
                lamport: 3,
                peer_id: "peer-a".to_owned(),
            },
        };
        bridge.ingest_remote_reply("t-1", reply_late.clone())?;
        bridge.ingest_remote_reply("t-1", reply_mid)?;
        let dup = bridge.ingest_remote_reply("t-1", reply_late);
        assert_eq!(dup, Err(CollabReviewError::DuplicateEventIgnored));

        let thread = bridge.thread_by_id("t-1");
        assert!(thread.is_some());
        if let Some(t) = thread {
            let ids: Vec<&str> = t.comments.iter().map(|c| c.comment_id.as_str()).collect();
            assert_eq!(ids, vec!["t-1-c1", "c-mid", "c-late"]);
        }
        Ok(())
    }

    #[test]
    fn observer_cannot_open_reply_or_resolve_threads() -> Result<(), CollabReviewError> {
        let mut bridge = CollabReviewBridge::new("peer-obs", PeerRole::Observer, 48_000)?;
        let open_err = bridge.dispatch_command(CollabReviewCommand::OpenThread {
            thread_id: "t-obs".to_owned(),
            timecode_sample: 0,
            track_id: None,
            title: "无权新建".to_owned(),
            initial_body: "应被拦截".to_owned(),
            created_unix_ms: 1,
        });
        assert!(matches!(
            open_err,
            Err(CollabReviewError::PermissionDenied {
                role: PeerRole::Observer,
                ..
            })
        ));

        let status_err = bridge.dispatch_status_code("t-obs", ReviewThreadStatus::Resolved.code());
        assert!(matches!(
            status_err,
            Err(CollabReviewError::PermissionDenied {
                role: PeerRole::Observer,
                ..
            })
        ));
        Ok(())
    }

    #[test]
    fn archived_thread_blocks_further_transitions() -> Result<(), CollabReviewError> {
        let mut bridge =
            CollabReviewBridge::new("peer-local", PeerRole::MasteringEngineer, 48_000)?;
        bridge.dispatch_command(CollabReviewCommand::OpenThread {
            thread_id: "t-arch".to_owned(),
            timecode_sample: 1000,
            track_id: None,
            title: "母带响度核验".to_owned(),
            initial_body: "响度符合交付标准。".to_owned(),
            created_unix_ms: 10,
        })?;
        bridge.dispatch_status_code("t-arch", ReviewThreadStatus::Approved.code())?;
        bridge.dispatch_status_code("t-arch", ReviewThreadStatus::Archived.code())?;

        let invalid = bridge.dispatch_status_code("t-arch", ReviewThreadStatus::Open.code());
        assert_eq!(
            invalid,
            Err(CollabReviewError::InvalidTransition {
                from: ReviewThreadStatus::Archived,
                to: ReviewThreadStatus::Open,
            })
        );
        Ok(())
    }

    #[test]
    fn invalid_status_code_returns_error() -> Result<(), CollabReviewError> {
        let mut bridge = CollabReviewBridge::new("peer-local", PeerRole::Owner, 48_000)?;
        let err = bridge.dispatch_status_code("t-any", 99);
        assert_eq!(err, Err(CollabReviewError::InvalidStatusCode(99)));
        Ok(())
    }

    #[test]
    fn merkle_preflight_gate_approves_clean_patch() -> Result<(), CollabReviewError> {
        let mut bridge = CollabReviewBridge::new("peer-local", PeerRole::MixEngineer, 48_000)?;
        bridge.update_merkle_preflight(valid_preflight());
        let gate = bridge.evaluate_patch_gate();
        assert_eq!(gate.status, MerklePreflightStatus::VerifiedReady);
        assert!(gate.can_apply_patch);
        assert_eq!(gate.total_changed_entities, 4);
        assert_eq!(gate.total_conflicts, 0);
        assert_eq!(gate.root_short_hex, "abababab");

        let ev = bridge.dispatch_command(CollabReviewCommand::RequestApplyPatch)?;
        assert_eq!(
            ev,
            CollabReviewEvent::PatchApplyApproved {
                target_snapshot_id: "snap-target-02".to_owned(),
                root_short_hex: "abababab".to_owned(),
            }
        );
        Ok(())
    }

    #[test]
    fn merkle_preflight_gate_blocks_mismatch_corrupt_and_conflict() -> Result<(), CollabReviewError>
    {
        let mut bridge = CollabReviewBridge::new("peer-local", PeerRole::Owner, 48_000)?;

        let mut mismatch = valid_preflight();
        mismatch.base_root_hash = [0x22; 32];
        bridge.update_merkle_preflight(mismatch);
        assert_eq!(
            bridge.evaluate_patch_gate().status,
            MerklePreflightStatus::BaseRootMismatch
        );

        let mut corrupt = valid_preflight();
        corrupt.checksum_valid = false;
        bridge.update_merkle_preflight(corrupt);
        assert_eq!(
            bridge.evaluate_patch_gate().status,
            MerklePreflightStatus::BundleChecksumInvalid
        );

        let mut conflicted = valid_preflight();
        conflicted
            .conflict_counts
            .insert(ThreeWayConflictKind::BothModifiedSameEntity, 2);
        bridge.update_merkle_preflight(conflicted);
        let ev = bridge.dispatch_command(CollabReviewCommand::RequestApplyPatch)?;
        assert!(matches!(
            ev,
            CollabReviewEvent::PatchApplyBlocked {
                status: MerklePreflightStatus::ConflictsBlocked,
                ..
            }
        ));
        Ok(())
    }

    #[test]
    fn merkle_preflight_gate_blocks_reviewer_role() -> Result<(), CollabReviewError> {
        let mut bridge = CollabReviewBridge::new("peer-rev", PeerRole::Reviewer, 48_000)?;
        bridge.update_merkle_preflight(valid_preflight());
        let gate = bridge.evaluate_patch_gate();
        assert_eq!(gate.status, MerklePreflightStatus::RoleDenied);
        assert!(!gate.can_apply_patch);
        Ok(())
    }

    #[test]
    fn snapshot_summary_contains_chinese_copy_and_counts() -> Result<(), CollabReviewError> {
        let mut bridge = CollabReviewBridge::new("peer-local", PeerRole::Owner, 48_000)?;
        bridge.upsert_peer_presence(sample_peer(
            "peer-1",
            "苏晴",
            PeerRole::MasteringEngineer,
            48_000,
            1_000,
        ))?;
        bridge.dispatch_command(CollabReviewCommand::OpenThread {
            thread_id: "t-s1".to_owned(),
            timecode_sample: 24_000,
            track_id: Some("trk-master".to_owned()),
            title: "总输出峰值裕量".to_owned(),
            initial_body: "保留至少 1.0 分贝真实峰值余量。".to_owned(),
            created_unix_ms: 500,
        })?;
        bridge.update_merkle_preflight(valid_preflight());
        let snap = bridge.snapshot();
        assert_eq!(snap.online_peer_count, 1);
        assert_eq!(snap.counts.total_active, 1);
        assert_eq!(snap.counts.open_count, 1);
        assert!(snap.status_summary_zh.contains("在线 1 人"));
        assert!(snap.status_summary_zh.contains("活跃批注 1 条"));
        assert!(snap.status_summary_zh.contains("校验通过"));
        assert_eq!(
            format_timecode_mmss(48_000 * 65 + 24_000, 48_000),
            "01:05.500"
        );
        Ok(())
    }
}
