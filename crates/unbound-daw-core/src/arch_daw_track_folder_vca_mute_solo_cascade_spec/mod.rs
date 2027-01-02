use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;
const MIN_GAIN_DB: f64 = -144.0;
const MAX_GAIN_DB: f64 = 24.0;

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VcaId(pub u64);

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackKind {
    Audio,
    Midi,
    Instrument,
    AuxBus,
    Folder,
    Vca,
    Master,
}

impl TrackKind {
    pub fn as_str_zh(self) -> &'static str {
        match self {
            Self::Audio => "音频轨",
            Self::Midi => "MIDI轨",
            Self::Instrument => "乐器轨",
            Self::AuxBus => "辅助总线",
            Self::Folder => "文件夹轨",
            Self::Vca => "VCA控制轨",
            Self::Master => "主输出轨",
        }
    }

    pub fn is_folder(self) -> bool {
        matches!(self, Self::Folder)
    }

    pub fn is_master(self) -> bool {
        matches!(self, Self::Master)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SoloMode {
    SoloInPlace,
    ExclusiveSolo,
    LatchSolo,
    Pfl,
    Afl,
}

impl SoloMode {
    pub fn is_sip_family(self) -> bool {
        matches!(
            self,
            Self::SoloInPlace | Self::ExclusiveSolo | Self::LatchSolo
        )
    }

    pub fn as_str_zh(self) -> &'static str {
        match self {
            Self::SoloInPlace => "原位独奏",
            Self::ExclusiveSolo => "独占独奏",
            Self::LatchSolo => "锁定累加独奏",
            Self::Pfl => "推子前监听",
            Self::Afl => "推子后监听",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CascadePolicy {
    pub folder_mute_cascades_down: bool,
    pub folder_solo_reveals_descendants: bool,
    pub folder_solo_propagates_up: bool,
    pub vca_mute_cascades_to_members: bool,
    pub vca_solo_cascades_to_members: bool,
    pub vca_mute_uses_or_logic: bool,
    pub vca_solo_uses_or_logic: bool,
    pub solo_safe_exempts_implicit_mute: bool,
    pub solo_overrides_own_mute: bool,
    pub master_exempt_from_implicit_mute: bool,
    pub max_hierarchy_depth: usize,
    pub max_vca_nesting_depth: usize,
    pub max_members_per_vca: usize,
}

impl CascadePolicy {
    pub fn standard_daw() -> Self {
        Self {
            folder_mute_cascades_down: true,
            folder_solo_reveals_descendants: true,
            folder_solo_propagates_up: true,
            vca_mute_cascades_to_members: true,
            vca_solo_cascades_to_members: true,
            vca_mute_uses_or_logic: true,
            vca_solo_uses_or_logic: true,
            solo_safe_exempts_implicit_mute: true,
            solo_overrides_own_mute: false,
            master_exempt_from_implicit_mute: true,
            max_hierarchy_depth: 16,
            max_vca_nesting_depth: 8,
            max_members_per_vca: 256,
        }
    }

    pub fn broadcast_console() -> Self {
        Self {
            folder_mute_cascades_down: true,
            folder_solo_reveals_descendants: true,
            folder_solo_propagates_up: true,
            vca_mute_cascades_to_members: true,
            vca_solo_cascades_to_members: true,
            vca_mute_uses_or_logic: true,
            vca_solo_uses_or_logic: true,
            solo_safe_exempts_implicit_mute: true,
            solo_overrides_own_mute: true,
            master_exempt_from_implicit_mute: true,
            max_hierarchy_depth: 12,
            max_vca_nesting_depth: 6,
            max_members_per_vca: 128,
        }
    }

    pub fn film_stem_mix() -> Self {
        Self {
            folder_mute_cascades_down: true,
            folder_solo_reveals_descendants: true,
            folder_solo_propagates_up: true,
            vca_mute_cascades_to_members: true,
            vca_solo_cascades_to_members: true,
            vca_mute_uses_or_logic: true,
            vca_solo_uses_or_logic: false,
            solo_safe_exempts_implicit_mute: true,
            solo_overrides_own_mute: false,
            master_exempt_from_implicit_mute: true,
            max_hierarchy_depth: 24,
            max_vca_nesting_depth: 10,
            max_members_per_vca: 512,
        }
    }

    pub fn validate(&self) -> Result<(), CascadeError> {
        if self.max_hierarchy_depth == 0 {
            return Err(CascadeError::InvalidPolicy(
                "轨道层级最大深度必须大于零".to_string(),
            ));
        }
        if self.max_vca_nesting_depth == 0 {
            return Err(CascadeError::InvalidPolicy(
                "VCA嵌套最大深度必须大于零".to_string(),
            ));
        }
        if self.max_members_per_vca == 0 {
            return Err(CascadeError::InvalidPolicy(
                "单个VCA最大成员数量必须大于零".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrackNode {
    pub id: TrackId,
    pub name: String,
    pub kind: TrackKind,
    pub parent_folder: Option<TrackId>,
    pub explicit_mute: bool,
    pub explicit_solo: bool,
    pub solo_safe: bool,
    pub solo_defeat: bool,
    pub dim_on_implicit_mute: bool,
    pub gain_db: f64,
    pub collapsed: bool,
}

impl TrackNode {
    pub fn new(id: TrackId, name: &str, kind: TrackKind) -> Result<Self, CascadeError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(CascadeError::EmptyName);
        }
        Ok(Self {
            id,
            name: trimmed.to_string(),
            kind,
            parent_folder: None,
            explicit_mute: false,
            explicit_solo: false,
            solo_safe: false,
            solo_defeat: false,
            dim_on_implicit_mute: false,
            gain_db: 0.0,
            collapsed: false,
        })
    }

    pub fn with_parent(mut self, parent: TrackId) -> Self {
        self.parent_folder = Some(parent);
        self
    }

    pub fn with_solo_safe(mut self, safe: bool) -> Self {
        self.solo_safe = safe;
        self
    }

    pub fn with_solo_defeat(mut self, defeat: bool) -> Self {
        self.solo_defeat = defeat;
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct VcaGroup {
    pub id: VcaId,
    pub name: String,
    pub master_track_id: Option<TrackId>,
    pub parent_vca: Option<VcaId>,
    pub explicit_mute: bool,
    pub explicit_solo: bool,
    pub solo_safe: bool,
    pub enabled: bool,
    pub gain_offset_db: f64,
    pub members: BTreeSet<TrackId>,
}

impl VcaGroup {
    pub fn new(id: VcaId, name: &str) -> Result<Self, CascadeError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(CascadeError::EmptyName);
        }
        Ok(Self {
            id,
            name: trimmed.to_string(),
            master_track_id: None,
            parent_vca: None,
            explicit_mute: false,
            explicit_solo: false,
            solo_safe: false,
            enabled: true,
            gain_offset_db: 0.0,
            members: BTreeSet::new(),
        })
    }

    pub fn with_master_track(mut self, track_id: TrackId) -> Self {
        self.master_track_id = Some(track_id);
        self
    }

    pub fn with_parent_vca(mut self, parent_vca_id: VcaId) -> Self {
        self.parent_vca = Some(parent_vca_id);
        self
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MuteReason {
    ExplicitMute,
    AncestorFolderMute(TrackId),
    VcaMute(VcaId),
    NestedVcaMute(VcaId),
    ImplicitSoloInPlace,
    SoloDefeatOverridden,
}

impl MuteReason {
    pub fn as_str_zh(self) -> &'static str {
        match self {
            Self::ExplicitMute => "轨道显式静音",
            Self::AncestorFolderMute(_) => "父级文件夹级联静音",
            Self::VcaMute(_) => "直属VCA级联静音",
            Self::NestedVcaMute(_) => "上级嵌套VCA级联静音",
            Self::ImplicitSoloInPlace => "原位独奏隐式静音",
            Self::SoloDefeatOverridden => "独奏屏蔽覆盖静音",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SoloReason {
    ExplicitSolo,
    DescendantSoloPropagation(TrackId),
    AncestorFolderSolo(TrackId),
    VcaSolo(VcaId),
    NestedVcaSolo(VcaId),
}

impl SoloReason {
    pub fn as_str_zh(self) -> &'static str {
        match self {
            Self::ExplicitSolo => "轨道显式独奏",
            Self::DescendantSoloPropagation(_) => "子轨独奏向上穿透",
            Self::AncestorFolderSolo(_) => "父级文件夹独奏放行",
            Self::VcaSolo(_) => "直属VCA级联独奏",
            Self::NestedVcaSolo(_) => "上级嵌套VCA级联独奏",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AudibilityState {
    Audible,
    AudibleSoloed,
    AudibleSoloSafe,
    MutedExplicit,
    MutedByFolder,
    MutedByVca,
    MutedImplicitSolo,
    MutedBySoloDefeat,
}

impl AudibilityState {
    pub fn is_audible(self) -> bool {
        matches!(
            self,
            Self::Audible | Self::AudibleSoloed | Self::AudibleSoloSafe
        )
    }

    pub fn as_str_zh(self) -> &'static str {
        match self {
            Self::Audible => "正常发声",
            Self::AudibleSoloed => "独奏发声",
            Self::AudibleSoloSafe => "独奏安全放行",
            Self::MutedExplicit => "显式静音",
            Self::MutedByFolder => "文件夹级联静音",
            Self::MutedByVca => "VCA级联静音",
            Self::MutedImplicitSolo => "隐式独奏静音",
            Self::MutedBySoloDefeat => "独奏屏蔽静音",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedTrackState {
    pub track_id: TrackId,
    pub effective_mute: bool,
    pub effective_solo: bool,
    pub effective_gain_offset_db: f64,
    pub mute_reasons: Vec<MuteReason>,
    pub solo_reasons: Vec<SoloReason>,
    pub audibility: AudibilityState,
    pub folder_depth: usize,
    pub owning_vcas: Vec<VcaId>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CascadeEvaluationReport {
    pub solo_mode: SoloMode,
    pub any_solo_active: bool,
    pub soloed_tracks: BTreeSet<TrackId>,
    pub soloed_vcas: BTreeSet<VcaId>,
    pub audible_count: usize,
    pub muted_count: usize,
    pub implicitly_muted_count: usize,
    pub track_states: BTreeMap<TrackId, ResolvedTrackState>,
    pub fingerprint: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HierarchyAuditIssue {
    pub code: &'static str,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HierarchyAuditReport {
    pub passed: bool,
    pub track_count: usize,
    pub folder_count: usize,
    pub vca_count: usize,
    pub max_observed_folder_depth: usize,
    pub max_observed_vca_depth: usize,
    pub issues: Vec<HierarchyAuditIssue>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MixerSnapshot {
    pub fingerprint: u64,
    pub solo_mode: SoloMode,
    pub track_states: BTreeMap<TrackId, ResolvedTrackState>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrackStateDiff {
    pub track_id: TrackId,
    pub before_audibility: Option<AudibilityState>,
    pub after_audibility: Option<AudibilityState>,
    pub before_mute: Option<bool>,
    pub after_mute: Option<bool>,
    pub before_solo: Option<bool>,
    pub after_solo: Option<bool>,
    pub gain_delta_db: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CascadeError {
    EmptyName,
    InvalidPolicy(String),
    InvalidGainDb(f64),
    DuplicateTrack(TrackId),
    TrackNotFound(TrackId),
    DuplicateVca(VcaId),
    VcaNotFound(VcaId),
    ParentNotFolder(TrackId),
    MasterTrackCannotHaveParent(TrackId),
    FolderCycleDetected {
        track_id: TrackId,
        parent_id: TrackId,
    },
    VcaCycleDetected {
        vca_id: VcaId,
        parent_vca_id: VcaId,
    },
    MaxHierarchyDepthExceeded {
        track_id: TrackId,
        depth: usize,
        limit: usize,
    },
    MaxVcaDepthExceeded {
        vca_id: VcaId,
        depth: usize,
        limit: usize,
    },
    VcaMemberLimitExceeded {
        vca_id: VcaId,
        count: usize,
        limit: usize,
    },
    VcaMasterTrackNotVcaKind(TrackId),
    VcaMasterTrackAlreadyBound {
        track_id: TrackId,
        existing_vca_id: VcaId,
    },
    SnapshotMismatch {
        expected: u64,
        actual: u64,
    },
}

impl fmt::Display for CascadeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName => write!(f, "名称不能为空或仅包含空白字符"),
            Self::InvalidPolicy(msg) => write!(f, "级联策略无效：{}", msg),
            Self::InvalidGainDb(val) => {
                write!(
                    f,
                    "增益值无效：{} dB，必须在 {} 到 {} dB 且为有限值",
                    val, MIN_GAIN_DB, MAX_GAIN_DB
                )
            }
            Self::DuplicateTrack(id) => write!(f, "轨道编号重复：{}", id.0),
            Self::TrackNotFound(id) => write!(f, "未找到指定轨道：{}", id.0),
            Self::DuplicateVca(id) => write!(f, "VCA编组编号重复：{}", id.0),
            Self::VcaNotFound(id) => write!(f, "未找到指定VCA编组：{}", id.0),
            Self::ParentNotFolder(id) => {
                write!(f, "目标父轨 {} 不是文件夹轨，禁止挂载子轨", id.0)
            }
            Self::MasterTrackCannotHaveParent(id) => {
                write!(f, "主输出轨 {} 不允许挂载到任何文件夹下", id.0)
            }
            Self::FolderCycleDetected {
                track_id,
                parent_id,
            } => write!(
                f,
                "检测到文件夹层级循环引用：轨道 {} 无法挂载到父轨 {}",
                track_id.0, parent_id.0
            ),
            Self::VcaCycleDetected {
                vca_id,
                parent_vca_id,
            } => write!(
                f,
                "检测到VCA嵌套循环引用：编组 {} 无法挂载到上级编组 {}",
                vca_id.0, parent_vca_id.0
            ),
            Self::MaxHierarchyDepthExceeded {
                track_id,
                depth,
                limit,
            } => write!(
                f,
                "轨道 {} 文件夹层级深度 {} 超出上限 {}",
                track_id.0, depth, limit
            ),
            Self::MaxVcaDepthExceeded {
                vca_id,
                depth,
                limit,
            } => write!(
                f,
                "VCA编组 {} 嵌套深度 {} 超出上限 {}",
                vca_id.0, depth, limit
            ),
            Self::VcaMemberLimitExceeded {
                vca_id,
                count,
                limit,
            } => write!(
                f,
                "VCA编组 {} 成员数量 {} 超出上限 {}",
                vca_id.0, count, limit
            ),
            Self::VcaMasterTrackNotVcaKind(id) => {
                write!(f, "轨道 {} 类型不是VCA控制轨，不能绑定为VCA主控", id.0)
            }
            Self::VcaMasterTrackAlreadyBound {
                track_id,
                existing_vca_id,
            } => write!(
                f,
                "VCA控制轨 {} 已被编组 {} 绑定",
                track_id.0, existing_vca_id.0
            ),
            Self::SnapshotMismatch { expected, actual } => write!(
                f,
                "快照指纹校验失败：期望 {:016x}，实际 {:016x}",
                expected, actual
            ),
        }
    }
}

impl std::error::Error for CascadeError {}

fn validate_gain_db(gain_db: f64) -> Result<(), CascadeError> {
    if !gain_db.is_finite() || gain_db < MIN_GAIN_DB || gain_db > MAX_GAIN_DB {
        return Err(CascadeError::InvalidGainDb(gain_db));
    }
    Ok(())
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

pub struct HierarchyMixer {
    policy: CascadePolicy,
    solo_mode: SoloMode,
    tracks: BTreeMap<TrackId, TrackNode>,
    vcas: BTreeMap<VcaId, VcaGroup>,
    last_exclusive_solo: Option<TrackId>,
}

impl HierarchyMixer {
    pub fn new(policy: CascadePolicy, solo_mode: SoloMode) -> Result<Self, CascadeError> {
        policy.validate()?;
        Ok(Self {
            policy,
            solo_mode,
            tracks: BTreeMap::new(),
            vcas: BTreeMap::new(),
            last_exclusive_solo: None,
        })
    }

    pub fn policy(&self) -> &CascadePolicy {
        &self.policy
    }

    pub fn solo_mode(&self) -> SoloMode {
        self.solo_mode
    }

    pub fn set_solo_mode(&mut self, solo_mode: SoloMode) {
        self.solo_mode = solo_mode;
    }

    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }

    pub fn vca_count(&self) -> usize {
        self.vcas.len()
    }

    pub fn track(&self, track_id: TrackId) -> Option<&TrackNode> {
        self.tracks.get(&track_id)
    }

    pub fn vca(&self, vca_id: VcaId) -> Option<&VcaGroup> {
        self.vcas.get(&vca_id)
    }

    pub fn add_track(&mut self, node: TrackNode) -> Result<(), CascadeError> {
        if node.name.trim().is_empty() {
            return Err(CascadeError::EmptyName);
        }
        validate_gain_db(node.gain_db)?;
        if self.tracks.contains_key(&node.id) {
            return Err(CascadeError::DuplicateTrack(node.id));
        }
        if let Some(parent_id) = node.parent_folder {
            if node.kind.is_master() {
                return Err(CascadeError::MasterTrackCannotHaveParent(node.id));
            }
            if parent_id == node.id {
                return Err(CascadeError::FolderCycleDetected {
                    track_id: node.id,
                    parent_id,
                });
            }
            let parent = self
                .tracks
                .get(&parent_id)
                .ok_or(CascadeError::TrackNotFound(parent_id))?;
            if !parent.kind.is_folder() {
                return Err(CascadeError::ParentNotFolder(parent_id));
            }
            let depth = self.compute_folder_depth(parent_id)? + 1;
            if depth > self.policy.max_hierarchy_depth {
                return Err(CascadeError::MaxHierarchyDepthExceeded {
                    track_id: node.id,
                    depth,
                    limit: self.policy.max_hierarchy_depth,
                });
            }
        }
        self.tracks.insert(node.id, node);
        Ok(())
    }

    pub fn remove_track(&mut self, track_id: TrackId) -> Result<TrackNode, CascadeError> {
        let removed = self
            .tracks
            .remove(&track_id)
            .ok_or(CascadeError::TrackNotFound(track_id))?;
        let child_ids: Vec<TrackId> = self
            .tracks
            .iter()
            .filter_map(|(&cid, node)| {
                if node.parent_folder == Some(track_id) {
                    Some(cid)
                } else {
                    None
                }
            })
            .collect();
        for cid in child_ids {
            if let Some(child) = self.tracks.get_mut(&cid) {
                child.parent_folder = removed.parent_folder;
            }
        }
        for group in self.vcas.values_mut() {
            group.members.remove(&track_id);
            if group.master_track_id == Some(track_id) {
                group.master_track_id = None;
            }
        }
        if self.last_exclusive_solo == Some(track_id) {
            self.last_exclusive_solo = None;
        }
        Ok(removed)
    }

    pub fn reparent_track(
        &mut self,
        track_id: TrackId,
        new_parent: Option<TrackId>,
    ) -> Result<(), CascadeError> {
        let kind = self
            .tracks
            .get(&track_id)
            .ok_or(CascadeError::TrackNotFound(track_id))?
            .kind;
        if let Some(parent_id) = new_parent {
            if kind.is_master() {
                return Err(CascadeError::MasterTrackCannotHaveParent(track_id));
            }
            if parent_id == track_id {
                return Err(CascadeError::FolderCycleDetected {
                    track_id,
                    parent_id,
                });
            }
            let parent = self
                .tracks
                .get(&parent_id)
                .ok_or(CascadeError::TrackNotFound(parent_id))?;
            if !parent.kind.is_folder() {
                return Err(CascadeError::ParentNotFolder(parent_id));
            }
            let mut cursor = Some(parent_id);
            let mut visited = BTreeSet::new();
            while let Some(cur) = cursor {
                if cur == track_id {
                    return Err(CascadeError::FolderCycleDetected {
                        track_id,
                        parent_id,
                    });
                }
                if !visited.insert(cur) {
                    return Err(CascadeError::FolderCycleDetected {
                        track_id,
                        parent_id,
                    });
                }
                cursor = self.tracks.get(&cur).and_then(|t| t.parent_folder);
            }
            let parent_depth = self.compute_folder_depth(parent_id)?;
            let subtree_height = self.compute_subtree_height(track_id)?;
            let total_depth = parent_depth + 1 + subtree_height;
            if total_depth > self.policy.max_hierarchy_depth {
                return Err(CascadeError::MaxHierarchyDepthExceeded {
                    track_id,
                    depth: total_depth,
                    limit: self.policy.max_hierarchy_depth,
                });
            }
        }
        if let Some(node) = self.tracks.get_mut(&track_id) {
            node.parent_folder = new_parent;
        }
        Ok(())
    }

    pub fn add_vca_group(&mut self, group: VcaGroup) -> Result<(), CascadeError> {
        if group.name.trim().is_empty() {
            return Err(CascadeError::EmptyName);
        }
        validate_gain_db(group.gain_offset_db)?;
        if self.vcas.contains_key(&group.id) {
            return Err(CascadeError::DuplicateVca(group.id));
        }
        if group.members.len() > self.policy.max_members_per_vca {
            return Err(CascadeError::VcaMemberLimitExceeded {
                vca_id: group.id,
                count: group.members.len(),
                limit: self.policy.max_members_per_vca,
            });
        }
        for &member_id in &group.members {
            if !self.tracks.contains_key(&member_id) {
                return Err(CascadeError::TrackNotFound(member_id));
            }
        }
        if let Some(master_tid) = group.master_track_id {
            let track = self
                .tracks
                .get(&master_tid)
                .ok_or(CascadeError::TrackNotFound(master_tid))?;
            if track.kind != TrackKind::Vca {
                return Err(CascadeError::VcaMasterTrackNotVcaKind(master_tid));
            }
            for (&existing_id, existing_vca) in &self.vcas {
                if existing_vca.master_track_id == Some(master_tid) {
                    return Err(CascadeError::VcaMasterTrackAlreadyBound {
                        track_id: master_tid,
                        existing_vca_id: existing_id,
                    });
                }
            }
        }
        if let Some(parent_vca_id) = group.parent_vca {
            if parent_vca_id == group.id {
                return Err(CascadeError::VcaCycleDetected {
                    vca_id: group.id,
                    parent_vca_id,
                });
            }
            if !self.vcas.contains_key(&parent_vca_id) {
                return Err(CascadeError::VcaNotFound(parent_vca_id));
            }
            let depth = self.compute_vca_depth(parent_vca_id)? + 1;
            if depth > self.policy.max_vca_nesting_depth {
                return Err(CascadeError::MaxVcaDepthExceeded {
                    vca_id: group.id,
                    depth,
                    limit: self.policy.max_vca_nesting_depth,
                });
            }
        }
        self.vcas.insert(group.id, group);
        Ok(())
    }

    pub fn reparent_vca(
        &mut self,
        vca_id: VcaId,
        parent_vca: Option<VcaId>,
    ) -> Result<(), CascadeError> {
        if !self.vcas.contains_key(&vca_id) {
            return Err(CascadeError::VcaNotFound(vca_id));
        }
        if let Some(parent_vca_id) = parent_vca {
            if parent_vca_id == vca_id {
                return Err(CascadeError::VcaCycleDetected {
                    vca_id,
                    parent_vca_id,
                });
            }
            if !self.vcas.contains_key(&parent_vca_id) {
                return Err(CascadeError::VcaNotFound(parent_vca_id));
            }
            let mut cursor = Some(parent_vca_id);
            let mut visited = BTreeSet::new();
            while let Some(cur) = cursor {
                if cur == vca_id || !visited.insert(cur) {
                    return Err(CascadeError::VcaCycleDetected {
                        vca_id,
                        parent_vca_id,
                    });
                }
                cursor = self.vcas.get(&cur).and_then(|v| v.parent_vca);
            }
            let parent_depth = self.compute_vca_depth(parent_vca_id)?;
            let subtree_height = self.compute_vca_subtree_height(vca_id)?;
            let total_depth = parent_depth + 1 + subtree_height;
            if total_depth > self.policy.max_vca_nesting_depth {
                return Err(CascadeError::MaxVcaDepthExceeded {
                    vca_id,
                    depth: total_depth,
                    limit: self.policy.max_vca_nesting_depth,
                });
            }
        }
        if let Some(vca) = self.vcas.get_mut(&vca_id) {
            vca.parent_vca = parent_vca;
        }
        Ok(())
    }

    pub fn assign_track_to_vca(
        &mut self,
        vca_id: VcaId,
        track_id: TrackId,
    ) -> Result<(), CascadeError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(CascadeError::TrackNotFound(track_id));
        }
        let limit = self.policy.max_members_per_vca;
        let group = self
            .vcas
            .get_mut(&vca_id)
            .ok_or(CascadeError::VcaNotFound(vca_id))?;
        if !group.members.contains(&track_id) && group.members.len() >= limit {
            return Err(CascadeError::VcaMemberLimitExceeded {
                vca_id,
                count: group.members.len() + 1,
                limit,
            });
        }
        group.members.insert(track_id);
        Ok(())
    }

    pub fn remove_track_from_vca(
        &mut self,
        vca_id: VcaId,
        track_id: TrackId,
    ) -> Result<bool, CascadeError> {
        let group = self
            .vcas
            .get_mut(&vca_id)
            .ok_or(CascadeError::VcaNotFound(vca_id))?;
        Ok(group.members.remove(&track_id))
    }

    pub fn set_track_mute(&mut self, track_id: TrackId, muted: bool) -> Result<(), CascadeError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(CascadeError::TrackNotFound(track_id))?;
        track.explicit_mute = muted;
        Ok(())
    }

    pub fn set_track_solo(&mut self, track_id: TrackId, soloed: bool) -> Result<(), CascadeError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(CascadeError::TrackNotFound(track_id));
        }
        if soloed && self.solo_mode == SoloMode::ExclusiveSolo {
            for t in self.tracks.values_mut() {
                t.explicit_solo = false;
            }
            for v in self.vcas.values_mut() {
                v.explicit_solo = false;
            }
            self.last_exclusive_solo = Some(track_id);
        }
        if let Some(track) = self.tracks.get_mut(&track_id) {
            track.explicit_solo = soloed;
        }
        if !soloed && self.last_exclusive_solo == Some(track_id) {
            self.last_exclusive_solo = None;
        }
        Ok(())
    }

    pub fn set_track_solo_safe(
        &mut self,
        track_id: TrackId,
        safe: bool,
    ) -> Result<(), CascadeError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(CascadeError::TrackNotFound(track_id))?;
        track.solo_safe = safe;
        Ok(())
    }

    pub fn set_track_solo_defeat(
        &mut self,
        track_id: TrackId,
        defeat: bool,
    ) -> Result<(), CascadeError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(CascadeError::TrackNotFound(track_id))?;
        track.solo_defeat = defeat;
        Ok(())
    }

    pub fn set_vca_mute(&mut self, vca_id: VcaId, muted: bool) -> Result<(), CascadeError> {
        let group = self
            .vcas
            .get_mut(&vca_id)
            .ok_or(CascadeError::VcaNotFound(vca_id))?;
        group.explicit_mute = muted;
        Ok(())
    }

    pub fn set_vca_solo(&mut self, vca_id: VcaId, soloed: bool) -> Result<(), CascadeError> {
        if !self.vcas.contains_key(&vca_id) {
            return Err(CascadeError::VcaNotFound(vca_id));
        }
        if soloed && self.solo_mode == SoloMode::ExclusiveSolo {
            for t in self.tracks.values_mut() {
                t.explicit_solo = false;
            }
            for v in self.vcas.values_mut() {
                v.explicit_solo = false;
            }
            self.last_exclusive_solo = None;
        }
        if let Some(group) = self.vcas.get_mut(&vca_id) {
            group.explicit_solo = soloed;
        }
        Ok(())
    }

    pub fn set_vca_gain_offset(
        &mut self,
        vca_id: VcaId,
        gain_offset_db: f64,
    ) -> Result<(), CascadeError> {
        validate_gain_db(gain_offset_db)?;
        let group = self
            .vcas
            .get_mut(&vca_id)
            .ok_or(CascadeError::VcaNotFound(vca_id))?;
        group.gain_offset_db = gain_offset_db;
        Ok(())
    }

    pub fn clear_all_solos(&mut self) {
        for track in self.tracks.values_mut() {
            track.explicit_solo = false;
        }
        for vca in self.vcas.values_mut() {
            vca.explicit_solo = false;
        }
        self.last_exclusive_solo = None;
    }

    pub fn clear_all_mutes(&mut self) {
        for track in self.tracks.values_mut() {
            track.explicit_mute = false;
        }
        for vca in self.vcas.values_mut() {
            vca.explicit_mute = false;
        }
    }

    pub fn collect_ancestors(&self, track_id: TrackId) -> Result<Vec<TrackId>, CascadeError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(CascadeError::TrackNotFound(track_id));
        }
        let mut ancestors = Vec::new();
        let mut visited = BTreeSet::new();
        visited.insert(track_id);
        let mut cursor = self.tracks.get(&track_id).and_then(|t| t.parent_folder);
        while let Some(cur) = cursor {
            if !visited.insert(cur) {
                return Err(CascadeError::FolderCycleDetected {
                    track_id,
                    parent_id: cur,
                });
            }
            ancestors.push(cur);
            cursor = self.tracks.get(&cur).and_then(|t| t.parent_folder);
        }
        Ok(ancestors)
    }

    pub fn collect_descendants(&self, folder_id: TrackId) -> Result<Vec<TrackId>, CascadeError> {
        let root = self
            .tracks
            .get(&folder_id)
            .ok_or(CascadeError::TrackNotFound(folder_id))?;
        if !root.kind.is_folder() {
            return Ok(Vec::new());
        }
        let mut descendants = Vec::new();
        let mut stack = vec![folder_id];
        let mut visited = BTreeSet::new();
        visited.insert(folder_id);
        while let Some(cur) = stack.pop() {
            let children: Vec<TrackId> = self
                .tracks
                .iter()
                .filter_map(|(&id, node)| {
                    if node.parent_folder == Some(cur) {
                        Some(id)
                    } else {
                        None
                    }
                })
                .collect();
            for child in children {
                if !visited.insert(child) {
                    return Err(CascadeError::FolderCycleDetected {
                        track_id: child,
                        parent_id: cur,
                    });
                }
                descendants.push(child);
                stack.push(child);
            }
        }
        Ok(descendants)
    }

    fn compute_folder_depth(&self, track_id: TrackId) -> Result<usize, CascadeError> {
        Ok(self.collect_ancestors(track_id)?.len())
    }

    fn compute_subtree_height(&self, track_id: TrackId) -> Result<usize, CascadeError> {
        let mut max_height = 0usize;
        let mut stack = vec![(track_id, 0usize)];
        let mut visited = BTreeSet::new();
        visited.insert(track_id);
        while let Some((cur, h)) = stack.pop() {
            if h > max_height {
                max_height = h;
            }
            let children: Vec<TrackId> = self
                .tracks
                .iter()
                .filter_map(|(&id, node)| {
                    if node.parent_folder == Some(cur) {
                        Some(id)
                    } else {
                        None
                    }
                })
                .collect();
            for child in children {
                if !visited.insert(child) {
                    return Err(CascadeError::FolderCycleDetected {
                        track_id: child,
                        parent_id: cur,
                    });
                }
                stack.push((child, h + 1));
            }
        }
        Ok(max_height)
    }

    fn compute_vca_depth(&self, vca_id: VcaId) -> Result<usize, CascadeError> {
        if !self.vcas.contains_key(&vca_id) {
            return Err(CascadeError::VcaNotFound(vca_id));
        }
        let mut depth = 0usize;
        let mut visited = BTreeSet::new();
        visited.insert(vca_id);
        let mut cursor = self.vcas.get(&vca_id).and_then(|v| v.parent_vca);
        while let Some(cur) = cursor {
            if !visited.insert(cur) {
                return Err(CascadeError::VcaCycleDetected {
                    vca_id,
                    parent_vca_id: cur,
                });
            }
            depth += 1;
            cursor = self.vcas.get(&cur).and_then(|v| v.parent_vca);
        }
        Ok(depth)
    }

    fn compute_vca_subtree_height(&self, vca_id: VcaId) -> Result<usize, CascadeError> {
        let mut max_height = 0usize;
        let mut stack = vec![(vca_id, 0usize)];
        let mut visited = BTreeSet::new();
        visited.insert(vca_id);
        while let Some((cur, h)) = stack.pop() {
            if h > max_height {
                max_height = h;
            }
            let children: Vec<VcaId> = self
                .vcas
                .iter()
                .filter_map(|(&id, vca)| {
                    if vca.parent_vca == Some(cur) {
                        Some(id)
                    } else {
                        None
                    }
                })
                .collect();
            for child in children {
                if !visited.insert(child) {
                    return Err(CascadeError::VcaCycleDetected {
                        vca_id: child,
                        parent_vca_id: cur,
                    });
                }
                stack.push((child, h + 1));
            }
        }
        Ok(max_height)
    }

    fn resolve_vca_chain_state(&self, vca_id: VcaId) -> (bool, bool, Vec<VcaId>, Vec<VcaId>, f64) {
        let mut muted_by = Vec::new();
        let mut soloed_by = Vec::new();
        let mut gain_sum = 0.0;
        let mut visited = BTreeSet::new();
        let mut cursor = Some(vca_id);
        let mut is_self = true;
        while let Some(cur) = cursor {
            if !visited.insert(cur) {
                break;
            }
            if let Some(group) = self.vcas.get(&cur) {
                if group.enabled {
                    gain_sum += group.gain_offset_db;
                    if group.explicit_mute {
                        muted_by.push(cur);
                    }
                    if group.explicit_solo {
                        soloed_by.push(cur);
                    }
                }
                cursor = group.parent_vca;
            } else {
                break;
            }
            let _ = is_self;
            is_self = false;
        }
        (
            !muted_by.is_empty(),
            !soloed_by.is_empty(),
            muted_by,
            soloed_by,
            gain_sum,
        )
    }

    pub fn evaluate(&self) -> CascadeEvaluationReport {
        let mut soloed_vcas = BTreeSet::new();
        let mut vca_resolved: BTreeMap<VcaId, (bool, bool, Vec<VcaId>, Vec<VcaId>, f64)> =
            BTreeMap::new();
        for &vid in self.vcas.keys() {
            let res = self.resolve_vca_chain_state(vid);
            if res.1 {
                soloed_vcas.insert(vid);
            }
            vca_resolved.insert(vid, res);
        }

        let mut track_vcas: BTreeMap<TrackId, Vec<VcaId>> = BTreeMap::new();
        for (&vid, group) in &self.vcas {
            if !group.enabled {
                continue;
            }
            for &tid in &group.members {
                track_vcas.entry(tid).or_default().push(vid);
            }
        }

        let mut raw_solo_tracks = BTreeSet::new();
        let mut track_solo_reasons: BTreeMap<TrackId, Vec<SoloReason>> = BTreeMap::new();
        let mut track_mute_reasons: BTreeMap<TrackId, Vec<MuteReason>> = BTreeMap::new();
        let mut track_gain_offsets: BTreeMap<TrackId, f64> = BTreeMap::new();

        for (&tid, track) in &self.tracks {
            if track.explicit_solo {
                raw_solo_tracks.insert(tid);
                track_solo_reasons
                    .entry(tid)
                    .or_default()
                    .push(SoloReason::ExplicitSolo);
            }
            if track.explicit_mute {
                track_mute_reasons
                    .entry(tid)
                    .or_default()
                    .push(MuteReason::ExplicitMute);
            }

            if let Some(owning) = track_vcas.get(&tid) {
                let mut total_gain = 0.0;
                let mut muted_vca_count = 0usize;
                let mut soloed_vca_count = 0usize;
                let mut pending_mute_reasons = Vec::new();
                let mut pending_solo_reasons = Vec::new();

                for &vid in owning {
                    if let Some((v_muted, v_soloed, m_chain, s_chain, g_offset)) =
                        vca_resolved.get(&vid)
                    {
                        total_gain += *g_offset;
                        if *v_muted {
                            muted_vca_count += 1;
                            for &mv in m_chain {
                                if mv == vid {
                                    pending_mute_reasons.push(MuteReason::VcaMute(vid));
                                } else {
                                    pending_mute_reasons.push(MuteReason::NestedVcaMute(mv));
                                }
                            }
                        }
                        if *v_soloed {
                            soloed_vca_count += 1;
                            for &sv in s_chain {
                                if sv == vid {
                                    pending_solo_reasons.push(SoloReason::VcaSolo(vid));
                                } else {
                                    pending_solo_reasons.push(SoloReason::NestedVcaSolo(sv));
                                }
                            }
                        }
                    }
                }
                track_gain_offsets.insert(tid, total_gain);

                if self.policy.vca_mute_cascades_to_members {
                    let trigger_mute = if self.policy.vca_mute_uses_or_logic {
                        muted_vca_count > 0
                    } else {
                        !owning.is_empty() && muted_vca_count == owning.len()
                    };
                    if trigger_mute {
                        track_mute_reasons
                            .entry(tid)
                            .or_default()
                            .extend(pending_mute_reasons);
                    }
                }

                if self.policy.vca_solo_cascades_to_members {
                    let trigger_solo = if self.policy.vca_solo_uses_or_logic {
                        soloed_vca_count > 0
                    } else {
                        !owning.is_empty() && soloed_vca_count == owning.len()
                    };
                    if trigger_solo {
                        raw_solo_tracks.insert(tid);
                        track_solo_reasons
                            .entry(tid)
                            .or_default()
                            .extend(pending_solo_reasons);
                    }
                }
            }
        }

        if self.policy.folder_mute_cascades_down {
            for (&tid, _) in &self.tracks {
                if let Ok(ancestors) = self.collect_ancestors(tid) {
                    for anc_id in ancestors {
                        if let Some(anc) = self.tracks.get(&anc_id) {
                            if anc.explicit_mute {
                                track_mute_reasons
                                    .entry(tid)
                                    .or_default()
                                    .push(MuteReason::AncestorFolderMute(anc_id));
                            }
                        }
                    }
                }
            }
        }

        let mut effective_solo_tracks = raw_solo_tracks.clone();

        if self.policy.folder_solo_reveals_descendants {
            for &sid in &raw_solo_tracks {
                if let Some(node) = self.tracks.get(&sid) {
                    if node.kind.is_folder() {
                        if let Ok(descendants) = self.collect_descendants(sid) {
                            for did in descendants {
                                effective_solo_tracks.insert(did);
                                track_solo_reasons
                                    .entry(did)
                                    .or_default()
                                    .push(SoloReason::AncestorFolderSolo(sid));
                            }
                        }
                    }
                }
            }
        }

        if self.policy.folder_solo_propagates_up {
            let snapshot_soloed: Vec<TrackId> = effective_solo_tracks.iter().copied().collect();
            for sid in snapshot_soloed {
                if let Ok(ancestors) = self.collect_ancestors(sid) {
                    for anc_id in ancestors {
                        effective_solo_tracks.insert(anc_id);
                        track_solo_reasons
                            .entry(anc_id)
                            .or_default()
                            .push(SoloReason::DescendantSoloPropagation(sid));
                    }
                }
            }
        }

        let any_solo_active = !effective_solo_tracks.is_empty() || !soloed_vcas.is_empty();

        let mut track_states = BTreeMap::new();
        let mut audible_count = 0usize;
        let mut muted_count = 0usize;
        let mut implicitly_muted_count = 0usize;
        let mut hash = FNV1A_OFFSET_BASIS;

        for (&tid, track) in &self.tracks {
            let mut m_reasons = track_mute_reasons.remove(&tid).unwrap_or_default();
            let s_reasons = track_solo_reasons.remove(&tid).unwrap_or_default();
            let is_soloed = effective_solo_tracks.contains(&tid);
            let owning = track_vcas.remove(&tid).unwrap_or_default();
            let gain_offset = track_gain_offsets.remove(&tid).unwrap_or(0.0);
            let folder_depth = self.compute_folder_depth(tid).unwrap_or(0);

            if track.solo_defeat && any_solo_active && !is_soloed {
                m_reasons.push(MuteReason::SoloDefeatOverridden);
            }

            let has_explicit_mute = m_reasons.contains(&MuteReason::ExplicitMute);
            let has_folder_mute = m_reasons
                .iter()
                .any(|r| matches!(r, MuteReason::AncestorFolderMute(_)));
            let has_vca_mute = m_reasons
                .iter()
                .any(|r| matches!(r, MuteReason::VcaMute(_) | MuteReason::NestedVcaMute(_)));
            let has_solo_defeat_mute = m_reasons.contains(&MuteReason::SoloDefeatOverridden);

            let is_exempt_master =
                self.policy.master_exempt_from_implicit_mute && track.kind.is_master();
            let is_exempt_safe = self.policy.solo_safe_exempts_implicit_mute && track.solo_safe;

            let mut implicit_mute = false;
            if self.solo_mode.is_sip_family()
                && any_solo_active
                && !is_soloed
                && !is_exempt_master
                && !is_exempt_safe
            {
                implicit_mute = true;
                m_reasons.push(MuteReason::ImplicitSoloInPlace);
            }

            let effective_mute = if is_soloed && self.policy.solo_overrides_own_mute {
                false
            } else {
                has_explicit_mute
                    || has_folder_mute
                    || has_vca_mute
                    || implicit_mute
                    || has_solo_defeat_mute
            };

            let audibility = if effective_mute {
                if has_explicit_mute {
                    AudibilityState::MutedExplicit
                } else if has_folder_mute {
                    AudibilityState::MutedByFolder
                } else if has_vca_mute {
                    AudibilityState::MutedByVca
                } else if has_solo_defeat_mute {
                    AudibilityState::MutedBySoloDefeat
                } else {
                    AudibilityState::MutedImplicitSolo
                }
            } else if is_soloed {
                AudibilityState::AudibleSoloed
            } else if any_solo_active && (is_exempt_safe || is_exempt_master) {
                AudibilityState::AudibleSoloSafe
            } else {
                AudibilityState::Audible
            };

            if audibility.is_audible() {
                audible_count += 1;
            } else {
                muted_count += 1;
            }
            if matches!(audibility, AudibilityState::MutedImplicitSolo) {
                implicitly_muted_count += 1;
            }

            fnv1a_update(&mut hash, &tid.0.to_le_bytes());
            fnv1a_update(&mut hash, &[u8::from(effective_mute), u8::from(is_soloed)]);
            fnv1a_update(&mut hash, &[audibility as u8]);
            fnv1a_update(&mut hash, &gain_offset.to_bits().to_le_bytes());

            track_states.insert(
                tid,
                ResolvedTrackState {
                    track_id: tid,
                    effective_mute,
                    effective_solo: is_soloed,
                    effective_gain_offset_db: gain_offset,
                    mute_reasons: m_reasons,
                    solo_reasons: s_reasons,
                    audibility,
                    folder_depth,
                    owning_vcas: owning,
                },
            );
        }

        CascadeEvaluationReport {
            solo_mode: self.solo_mode,
            any_solo_active,
            soloed_tracks: effective_solo_tracks,
            soloed_vcas,
            audible_count,
            muted_count,
            implicitly_muted_count,
            track_states,
            fingerprint: hash,
        }
    }

    pub fn audit_integrity(&self) -> HierarchyAuditReport {
        let mut issues = Vec::new();
        let mut folder_count = 0usize;
        let mut max_observed_folder_depth = 0usize;
        let mut max_observed_vca_depth = 0usize;

        for (&tid, track) in &self.tracks {
            if track.kind.is_folder() {
                folder_count += 1;
            }
            if let Some(pid) = track.parent_folder {
                if track.kind.is_master() {
                    issues.push(HierarchyAuditIssue {
                        code: "MASTER_HAS_PARENT",
                        detail: format!("主输出轨 {} 不应挂载在父轨 {} 下", tid.0, pid.0),
                    });
                }
                match self.tracks.get(&pid) {
                    None => issues.push(HierarchyAuditIssue {
                        code: "ORPHAN_TRACK",
                        detail: format!("轨道 {} 指向不存在的父轨 {}", tid.0, pid.0),
                    }),
                    Some(parent) if !parent.kind.is_folder() => {
                        issues.push(HierarchyAuditIssue {
                            code: "PARENT_NOT_FOLDER",
                            detail: format!("轨道 {} 的父轨 {} 不是文件夹轨", tid.0, pid.0),
                        });
                    }
                    Some(_) => {}
                }
            }
            match self.compute_folder_depth(tid) {
                Ok(d) => {
                    if d > max_observed_folder_depth {
                        max_observed_folder_depth = d;
                    }
                    if d > self.policy.max_hierarchy_depth {
                        issues.push(HierarchyAuditIssue {
                            code: "DEPTH_EXCEEDED",
                            detail: format!(
                                "轨道 {} 层级深度 {} 超过上限 {}",
                                tid.0, d, self.policy.max_hierarchy_depth
                            ),
                        });
                    }
                }
                Err(e) => issues.push(HierarchyAuditIssue {
                    code: "CYCLE_OR_CORRUPT",
                    detail: e.to_string(),
                }),
            }
        }

        for (&vid, group) in &self.vcas {
            if group.members.len() > self.policy.max_members_per_vca {
                issues.push(HierarchyAuditIssue {
                    code: "VCA_MEMBER_LIMIT",
                    detail: format!(
                        "VCA编组 {} 成员数 {} 超过上限 {}",
                        vid.0,
                        group.members.len(),
                        self.policy.max_members_per_vca
                    ),
                });
            }
            for &mid in &group.members {
                if !self.tracks.contains_key(&mid) {
                    issues.push(HierarchyAuditIssue {
                        code: "VCA_DANGLING_MEMBER",
                        detail: format!("VCA编组 {} 包含不存在的成员轨 {}", vid.0, mid.0),
                    });
                }
            }
            if let Some(master_tid) = group.master_track_id {
                match self.tracks.get(&master_tid) {
                    None => issues.push(HierarchyAuditIssue {
                        code: "VCA_MISSING_MASTER",
                        detail: format!("VCA编组 {} 绑定的主控轨 {} 不存在", vid.0, master_tid.0),
                    }),
                    Some(t) if t.kind != TrackKind::Vca => {
                        issues.push(HierarchyAuditIssue {
                            code: "VCA_INVALID_MASTER_KIND",
                            detail: format!(
                                "VCA编组 {} 绑定的主控轨 {} 类型错误",
                                vid.0, master_tid.0
                            ),
                        });
                    }
                    Some(_) => {}
                }
            }
            match self.compute_vca_depth(vid) {
                Ok(d) => {
                    if d > max_observed_vca_depth {
                        max_observed_vca_depth = d;
                    }
                    if d > self.policy.max_vca_nesting_depth {
                        issues.push(HierarchyAuditIssue {
                            code: "VCA_DEPTH_EXCEEDED",
                            detail: format!(
                                "VCA编组 {} 嵌套深度 {} 超过上限 {}",
                                vid.0, d, self.policy.max_vca_nesting_depth
                            ),
                        });
                    }
                }
                Err(e) => issues.push(HierarchyAuditIssue {
                    code: "VCA_CYCLE",
                    detail: e.to_string(),
                }),
            }
        }

        HierarchyAuditReport {
            passed: issues.is_empty(),
            track_count: self.tracks.len(),
            folder_count,
            vca_count: self.vcas.len(),
            max_observed_folder_depth,
            max_observed_vca_depth,
            issues,
        }
    }

    pub fn create_snapshot(&self) -> MixerSnapshot {
        let report = self.evaluate();
        MixerSnapshot {
            fingerprint: report.fingerprint,
            solo_mode: report.solo_mode,
            track_states: report.track_states,
        }
    }

    pub fn verify_snapshot(&self, snapshot: &MixerSnapshot) -> Result<(), CascadeError> {
        let current = self.evaluate();
        if current.fingerprint != snapshot.fingerprint {
            return Err(CascadeError::SnapshotMismatch {
                expected: snapshot.fingerprint,
                actual: current.fingerprint,
            });
        }
        Ok(())
    }
}

pub fn diff_snapshots(before: &MixerSnapshot, after: &MixerSnapshot) -> Vec<TrackStateDiff> {
    let mut keys = BTreeSet::new();
    for &id in before.track_states.keys() {
        keys.insert(id);
    }
    for &id in after.track_states.keys() {
        keys.insert(id);
    }
    let mut diffs = Vec::new();
    for id in keys {
        let b = before.track_states.get(&id);
        let a = after.track_states.get(&id);
        let changed = match (b, a) {
            (Some(x), Some(y)) => {
                x.audibility != y.audibility
                    || x.effective_mute != y.effective_mute
                    || x.effective_solo != y.effective_solo
                    || (x.effective_gain_offset_db - y.effective_gain_offset_db).abs() > 1e-9
            }
            (None, None) => false,
            _ => true,
        };
        if changed {
            diffs.push(TrackStateDiff {
                track_id: id,
                before_audibility: b.map(|x| x.audibility),
                after_audibility: a.map(|x| x.audibility),
                before_mute: b.map(|x| x.effective_mute),
                after_mute: a.map(|x| x.effective_mute),
                before_solo: b.map(|x| x.effective_solo),
                after_solo: a.map(|x| x.effective_solo),
                gain_delta_db: a.map_or(0.0, |x| x.effective_gain_offset_db)
                    - b.map_or(0.0, |x| x.effective_gain_offset_db),
            });
        }
    }
    diffs
}

pub fn render_summary_zh(report: &CascadeEvaluationReport) -> String {
    format!(
        "独奏模式={} 激活独奏={} 发声轨={} 静音轨={} 隐式静音={} 指纹={:016x}",
        report.solo_mode.as_str_zh(),
        if report.any_solo_active { "是" } else { "否" },
        report.audible_count,
        report.muted_count,
        report.implicitly_muted_count,
        report.fingerprint
    )
}

#[cfg(test)]
mod tests;
