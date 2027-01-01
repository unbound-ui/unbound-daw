use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const DEFAULT_MIN_FADER_DB: f64 = -96.0;
const DEFAULT_MAX_FADER_DB: f64 = 12.0;
const DEFAULT_MAX_VCA_DEPTH: usize = 8;
const DEFAULT_MAX_GROUPS: usize = 64;
const DEFAULT_MAX_DETACH_TICKS: u64 = 600;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const EPSILON_DB: f64 = 1e-6;

#[derive(Debug, Clone, PartialEq)]
pub enum VcaLockError {
    InvalidFaderRange {
        min_db: f64,
        max_db: f64,
    },
    InvalidVcaDepth {
        depth: usize,
    },
    InvalidGroupLimit {
        limit: usize,
    },
    NonFiniteGain {
        value: f64,
    },
    GainOutOfRange {
        value: f64,
        min_db: f64,
        max_db: f64,
    },
    TrackNotFound {
        track_id: u64,
    },
    DuplicateTrack {
        track_id: u64,
    },
    VcaNotFound {
        vca_id: u64,
    },
    DuplicateVca {
        vca_id: u64,
    },
    VcaCycleDetected {
        vca_id: u64,
    },
    VcaDepthExceeded {
        vca_id: u64,
        max_depth: usize,
    },
    GroupNotFound {
        group_id: u64,
    },
    DuplicateGroup {
        group_id: u64,
    },
    GroupLimitExceeded {
        limit: usize,
    },
    EmptyGroupName,
    EmptyVcaName,
    DuplicateGroupMember {
        group_id: u64,
        track_id: u64,
    },
    InvalidTransition {
        track_id: u64,
        from: LockMode,
        to: LockMode,
    },
    NotDetached {
        track_id: u64,
    },
    InvalidRampSteps {
        steps: u32,
    },
    TrackAlreadyDetached {
        track_id: u64,
    },
}

impl VcaLockError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidFaderRange { min_db, max_db } => {
                format!("推子分贝范围无效：最小值 {min_db:.2} dB 必须小于最大值 {max_db:.2} dB")
            }
            Self::InvalidVcaDepth { depth } => {
                format!("VCA 最大嵌套层级无效：{depth}，必须大于等于 1")
            }
            Self::InvalidGroupLimit { limit } => {
                format!("编组数量上限无效：{limit}，必须大于等于 1")
            }
            Self::NonFiniteGain { value } => {
                format!("增益值包含非有限浮点数：{value}")
            }
            Self::GainOutOfRange {
                value,
                min_db,
                max_db,
            } => {
                format!("增益值 {value:.2} dB 超出允许范围 [{min_db:.2}, {max_db:.2}] dB")
            }
            Self::TrackNotFound { track_id } => {
                format!("未找到指定轨道：编号 {track_id}")
            }
            Self::DuplicateTrack { track_id } => {
                format!("轨道编号已存在，禁止重复注册：{track_id}")
            }
            Self::VcaNotFound { vca_id } => {
                format!("未找到指定 VCA 节点：编号 {vca_id}")
            }
            Self::DuplicateVca { vca_id } => {
                format!("VCA 节点编号已存在，禁止重复注册：{vca_id}")
            }
            Self::VcaCycleDetected { vca_id } => {
                format!("检测到 VCA 层级循环引用：节点编号 {vca_id}")
            }
            Self::VcaDepthExceeded { vca_id, max_depth } => {
                format!("VCA 节点 {vca_id} 嵌套层级超出上限 {max_depth}")
            }
            Self::GroupNotFound { group_id } => {
                format!("未找到指定轨道编组：编号 {group_id}")
            }
            Self::DuplicateGroup { group_id } => {
                format!("轨道编组编号已存在，禁止重复创建：{group_id}")
            }
            Self::GroupLimitExceeded { limit } => {
                format!("轨道编组数量已达到上限：{limit}")
            }
            Self::EmptyGroupName => "轨道编组名称不能为空".to_string(),
            Self::EmptyVcaName => "VCA 节点名称不能为空".to_string(),
            Self::DuplicateGroupMember { group_id, track_id } => {
                format!("轨道 {track_id} 已存在于编组 {group_id} 中，禁止重复加入")
            }
            Self::InvalidTransition { track_id, from, to } => {
                format!(
                    "轨道 {track_id} 的锁定状态迁移非法：无法从{}切换至{}",
                    from.label_zh(),
                    to.label_zh()
                )
            }
            Self::NotDetached { track_id } => {
                format!("轨道 {track_id} 当前未处于临时脱离状态，无法执行回弹")
            }
            Self::InvalidRampSteps { steps } => {
                format!("平滑回弹步数无效：{steps}，必须大于等于 1")
            }
            Self::TrackAlreadyDetached { track_id } => {
                format!("轨道 {track_id} 已处于临时脱离状态，禁止重复脱离")
            }
        }
    }
}

impl fmt::Display for VcaLockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for VcaLockError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupLinkMask {
    pub fader: bool,
    pub mute: bool,
    pub solo: bool,
    pub pan: bool,
    pub record_arm: bool,
}

impl Default for GroupLinkMask {
    fn default() -> Self {
        Self {
            fader: true,
            mute: true,
            solo: true,
            pan: false,
            record_arm: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockMode {
    Locked,
    RelativeTrim,
    TemporarilyUnlinked,
    RampingBack,
}

impl LockMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Locked => "联动锁定",
            Self::RelativeTrim => "相对微调",
            Self::TemporarilyUnlinked => "临时脱离",
            Self::RampingBack => "回弹过渡中",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetachReason {
    ManualOverride,
    SoloInspection,
    AutomationTrim,
    PhaseAudit,
}

impl DetachReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ManualOverride => "手动覆盖微调",
            Self::SoloInspection => "独奏细节检视",
            Self::AutomationTrim => "自动化局部修整",
            Self::PhaseAudit => "相位核对检查",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapBackPolicy {
    Immediate,
    AdoptCurrentAsBase,
    SmoothRamp { steps: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MuteSoloVerdict {
    Audible,
    AudibleViaSoloSafe,
    MutedBySelf,
    MutedByGroup,
    MutedByVca,
    MutedByOtherSolo,
}

impl MuteSoloVerdict {
    pub fn is_audible(self) -> bool {
        matches!(self, Self::Audible | Self::AudibleViaSoloSafe)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Audible => "正常发声",
            Self::AudibleViaSoloSafe => "独奏安全直通发声",
            Self::MutedBySelf => "单轨静音",
            Self::MutedByGroup => "编组静音",
            Self::MutedByVca => "VCA 静音",
            Self::MutedByOtherSolo => "被其他独奏屏蔽",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GroupLockConfig {
    pub min_fader_db: f64,
    pub max_fader_db: f64,
    pub max_vca_depth: usize,
    pub max_groups: usize,
    pub max_detach_ticks: u64,
    pub auto_snap_on_timeout: bool,
}

impl Default for GroupLockConfig {
    fn default() -> Self {
        Self {
            min_fader_db: DEFAULT_MIN_FADER_DB,
            max_fader_db: DEFAULT_MAX_FADER_DB,
            max_vca_depth: DEFAULT_MAX_VCA_DEPTH,
            max_groups: DEFAULT_MAX_GROUPS,
            max_detach_ticks: DEFAULT_MAX_DETACH_TICKS,
            auto_snap_on_timeout: false,
        }
    }
}

impl GroupLockConfig {
    pub fn validate(&self) -> Result<(), VcaLockError> {
        if !self.min_fader_db.is_finite()
            || !self.max_fader_db.is_finite()
            || self.min_fader_db >= self.max_fader_db
        {
            return Err(VcaLockError::InvalidFaderRange {
                min_db: self.min_fader_db,
                max_db: self.max_fader_db,
            });
        }
        if self.max_vca_depth == 0 {
            return Err(VcaLockError::InvalidVcaDepth {
                depth: self.max_vca_depth,
            });
        }
        if self.max_groups == 0 {
            return Err(VcaLockError::InvalidGroupLimit {
                limit: self.max_groups,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackState {
    pub track_id: u64,
    pub base_fader_db: f64,
    pub local_trim_db: f64,
    pub muted: bool,
    pub soloed: bool,
    pub solo_safe: bool,
    pub lock_mode: LockMode,
    pub detach_reason: Option<DetachReason>,
    pub detached_snapshot_trim_db: Option<f64>,
    pub detached_since_tick: Option<u64>,
    pub ramp_remaining_steps: u32,
    pub ramp_step_db: f64,
    pub ramp_target_trim_db: f64,
}

impl TrackState {
    pub fn new(track_id: u64, base_fader_db: f64) -> Self {
        Self {
            track_id,
            base_fader_db,
            local_trim_db: 0.0,
            muted: false,
            soloed: false,
            solo_safe: false,
            lock_mode: LockMode::Locked,
            detach_reason: None,
            detached_snapshot_trim_db: None,
            detached_since_tick: None,
            ramp_remaining_steps: 0,
            ramp_step_db: 0.0,
            ramp_target_trim_db: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VcaNode {
    pub vca_id: u64,
    pub name: String,
    pub fader_db: f64,
    pub muted: bool,
    pub soloed: bool,
    pub bypassed: bool,
    pub parent_vca_id: Option<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackGroup {
    pub group_id: u64,
    pub name: String,
    pub link_mask: GroupLinkMask,
    pub members: Vec<u64>,
    pub vca_id: Option<u64>,
    pub enabled: bool,
    pub muted: bool,
    pub soloed: bool,
    pub snap_back_policy: SnapBackPolicy,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackEvalResult {
    pub track_id: u64,
    pub base_fader_db: f64,
    pub local_trim_db: f64,
    pub vca_offset_db: f64,
    pub effective_fader_db: f64,
    pub clamped: bool,
    pub verdict: MuteSoloVerdict,
    pub lock_mode: LockMode,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LockEvent {
    Detached {
        track_id: u64,
        tick: u64,
        reason: DetachReason,
    },
    EnteredRelativeTrim {
        track_id: u64,
        tick: u64,
    },
    SnappedBack {
        track_id: u64,
        tick: u64,
        restored_trim_db: f64,
    },
    AdoptedBase {
        track_id: u64,
        tick: u64,
        new_base_db: f64,
    },
    RampStarted {
        track_id: u64,
        tick: u64,
        steps: u32,
    },
    RampCompleted {
        track_id: u64,
        tick: u64,
    },
}

pub struct TimelineVcaLockEngine {
    config: GroupLockConfig,
    tracks: BTreeMap<u64, TrackState>,
    vcas: BTreeMap<u64, VcaNode>,
    groups: BTreeMap<u64, TrackGroup>,
    current_tick: u64,
    events: Vec<LockEvent>,
}

impl TimelineVcaLockEngine {
    pub fn new(config: GroupLockConfig) -> Result<Self, VcaLockError> {
        config.validate()?;
        Ok(Self {
            config,
            tracks: BTreeMap::new(),
            vcas: BTreeMap::new(),
            groups: BTreeMap::new(),
            current_tick: 0,
            events: Vec::new(),
        })
    }

    pub fn config(&self) -> &GroupLockConfig {
        &self.config
    }

    pub fn current_tick(&self) -> u64 {
        self.current_tick
    }

    pub fn events(&self) -> &[LockEvent] {
        &self.events
    }

    pub fn track(&self, track_id: u64) -> Option<&TrackState> {
        self.tracks.get(&track_id)
    }

    pub fn vca(&self, vca_id: u64) -> Option<&VcaNode> {
        self.vcas.get(&vca_id)
    }

    pub fn group(&self, group_id: u64) -> Option<&TrackGroup> {
        self.groups.get(&group_id)
    }

    fn validate_gain(&self, value: f64) -> Result<(), VcaLockError> {
        if !value.is_finite() {
            return Err(VcaLockError::NonFiniteGain { value });
        }
        if value < self.config.min_fader_db || value > self.config.max_fader_db {
            return Err(VcaLockError::GainOutOfRange {
                value,
                min_db: self.config.min_fader_db,
                max_db: self.config.max_fader_db,
            });
        }
        Ok(())
    }

    pub fn add_track(&mut self, track_id: u64, base_fader_db: f64) -> Result<(), VcaLockError> {
        if self.tracks.contains_key(&track_id) {
            return Err(VcaLockError::DuplicateTrack { track_id });
        }
        self.validate_gain(base_fader_db)?;
        self.tracks
            .insert(track_id, TrackState::new(track_id, base_fader_db));
        Ok(())
    }

    pub fn set_track_mute_solo(
        &mut self,
        track_id: u64,
        muted: bool,
        soloed: bool,
        solo_safe: bool,
    ) -> Result<(), VcaLockError> {
        let state = self
            .tracks
            .get_mut(&track_id)
            .ok_or(VcaLockError::TrackNotFound { track_id })?;
        state.muted = muted;
        state.soloed = soloed;
        state.solo_safe = solo_safe;
        Ok(())
    }

    pub fn set_track_base_fader(
        &mut self,
        track_id: u64,
        base_fader_db: f64,
    ) -> Result<(), VcaLockError> {
        self.validate_gain(base_fader_db)?;
        let state = self
            .tracks
            .get_mut(&track_id)
            .ok_or(VcaLockError::TrackNotFound { track_id })?;
        state.base_fader_db = base_fader_db;
        Ok(())
    }

    pub fn add_vca(&mut self, node: VcaNode) -> Result<(), VcaLockError> {
        if node.name.trim().is_empty() {
            return Err(VcaLockError::EmptyVcaName);
        }
        if self.vcas.contains_key(&node.vca_id) {
            return Err(VcaLockError::DuplicateVca {
                vca_id: node.vca_id,
            });
        }
        self.validate_gain(node.fader_db)?;
        if let Some(parent_id) = node.parent_vca_id {
            if parent_id == node.vca_id {
                return Err(VcaLockError::VcaCycleDetected {
                    vca_id: node.vca_id,
                });
            }
            if !self.vcas.contains_key(&parent_id) {
                return Err(VcaLockError::VcaNotFound { vca_id: parent_id });
            }
        }
        let vca_id = node.vca_id;
        self.vcas.insert(vca_id, node);
        if let Err(err) = self.validate_vca_chain(vca_id) {
            self.vcas.remove(&vca_id);
            return Err(err);
        }
        Ok(())
    }

    pub fn set_vca_fader(&mut self, vca_id: u64, fader_db: f64) -> Result<(), VcaLockError> {
        self.validate_gain(fader_db)?;
        let node = self
            .vcas
            .get_mut(&vca_id)
            .ok_or(VcaLockError::VcaNotFound { vca_id })?;
        node.fader_db = fader_db;
        Ok(())
    }

    pub fn set_vca_mute_solo(
        &mut self,
        vca_id: u64,
        muted: bool,
        soloed: bool,
        bypassed: bool,
    ) -> Result<(), VcaLockError> {
        let node = self
            .vcas
            .get_mut(&vca_id)
            .ok_or(VcaLockError::VcaNotFound { vca_id })?;
        node.muted = muted;
        node.soloed = soloed;
        node.bypassed = bypassed;
        Ok(())
    }

    pub fn create_group(&mut self, group: TrackGroup) -> Result<(), VcaLockError> {
        if group.name.trim().is_empty() {
            return Err(VcaLockError::EmptyGroupName);
        }
        if self.groups.len() >= self.config.max_groups {
            return Err(VcaLockError::GroupLimitExceeded {
                limit: self.config.max_groups,
            });
        }
        if self.groups.contains_key(&group.group_id) {
            return Err(VcaLockError::DuplicateGroup {
                group_id: group.group_id,
            });
        }
        if let Some(vca_id) = group.vca_id
            && !self.vcas.contains_key(&vca_id)
        {
            return Err(VcaLockError::VcaNotFound { vca_id });
        }
        let mut seen = Vec::with_capacity(group.members.len());
        for &track_id in &group.members {
            if !self.tracks.contains_key(&track_id) {
                return Err(VcaLockError::TrackNotFound { track_id });
            }
            if seen.contains(&track_id) {
                return Err(VcaLockError::DuplicateGroupMember {
                    group_id: group.group_id,
                    track_id,
                });
            }
            seen.push(track_id);
        }
        if let SnapBackPolicy::SmoothRamp { steps } = group.snap_back_policy
            && steps == 0
        {
            return Err(VcaLockError::InvalidRampSteps { steps });
        }
        self.groups.insert(group.group_id, group);
        Ok(())
    }

    pub fn set_group_mute_solo(
        &mut self,
        group_id: u64,
        muted: bool,
        soloed: bool,
    ) -> Result<(), VcaLockError> {
        let group = self
            .groups
            .get_mut(&group_id)
            .ok_or(VcaLockError::GroupNotFound { group_id })?;
        group.muted = muted;
        group.soloed = soloed;
        Ok(())
    }

    pub fn detach_track(
        &mut self,
        track_id: u64,
        reason: DetachReason,
    ) -> Result<(), VcaLockError> {
        let state = self
            .tracks
            .get_mut(&track_id)
            .ok_or(VcaLockError::TrackNotFound { track_id })?;
        if state.lock_mode == LockMode::TemporarilyUnlinked {
            return Err(VcaLockError::TrackAlreadyDetached { track_id });
        }
        state.detached_snapshot_trim_db = Some(state.local_trim_db);
        state.detached_since_tick = Some(self.current_tick);
        state.detach_reason = Some(reason);
        state.ramp_remaining_steps = 0;
        state.ramp_step_db = 0.0;
        state.lock_mode = LockMode::TemporarilyUnlinked;
        self.events.push(LockEvent::Detached {
            track_id,
            tick: self.current_tick,
            reason,
        });
        Ok(())
    }

    pub fn enter_relative_trim(&mut self, track_id: u64) -> Result<(), VcaLockError> {
        let state = self
            .tracks
            .get_mut(&track_id)
            .ok_or(VcaLockError::TrackNotFound { track_id })?;
        if state.lock_mode != LockMode::Locked {
            return Err(VcaLockError::InvalidTransition {
                track_id,
                from: state.lock_mode,
                to: LockMode::RelativeTrim,
            });
        }
        state.lock_mode = LockMode::RelativeTrim;
        self.events.push(LockEvent::EnteredRelativeTrim {
            track_id,
            tick: self.current_tick,
        });
        Ok(())
    }

    pub fn apply_local_trim(&mut self, track_id: u64, delta_db: f64) -> Result<f64, VcaLockError> {
        if !delta_db.is_finite() {
            return Err(VcaLockError::NonFiniteGain { value: delta_db });
        }
        let min_db = self.config.min_fader_db;
        let max_db = self.config.max_fader_db;
        let state = self
            .tracks
            .get_mut(&track_id)
            .ok_or(VcaLockError::TrackNotFound { track_id })?;
        if state.lock_mode == LockMode::Locked {
            return Err(VcaLockError::InvalidTransition {
                track_id,
                from: LockMode::Locked,
                to: LockMode::TemporarilyUnlinked,
            });
        }
        let next = (state.local_trim_db + delta_db).clamp(min_db, max_db);
        state.local_trim_db = next;
        Ok(next)
    }

    pub fn snap_back_track(
        &mut self,
        track_id: u64,
        policy: SnapBackPolicy,
    ) -> Result<(), VcaLockError> {
        let min_db = self.config.min_fader_db;
        let max_db = self.config.max_fader_db;
        let tick = self.current_tick;
        let state = self
            .tracks
            .get_mut(&track_id)
            .ok_or(VcaLockError::TrackNotFound { track_id })?;
        if state.lock_mode != LockMode::TemporarilyUnlinked
            && state.lock_mode != LockMode::RelativeTrim
        {
            return Err(VcaLockError::NotDetached { track_id });
        }
        match policy {
            SnapBackPolicy::Immediate => {
                let restored = match state.detached_snapshot_trim_db {
                    Some(val) => val,
                    None => 0.0,
                };
                state.local_trim_db = restored;
                state.detach_reason = None;
                state.detached_snapshot_trim_db = None;
                state.detached_since_tick = None;
                state.ramp_remaining_steps = 0;
                state.ramp_step_db = 0.0;
                state.lock_mode = LockMode::Locked;
                self.events.push(LockEvent::SnappedBack {
                    track_id,
                    tick,
                    restored_trim_db: restored,
                });
            }
            SnapBackPolicy::AdoptCurrentAsBase => {
                let new_base = (state.base_fader_db + state.local_trim_db).clamp(min_db, max_db);
                state.base_fader_db = new_base;
                state.local_trim_db = 0.0;
                state.detach_reason = None;
                state.detached_snapshot_trim_db = None;
                state.detached_since_tick = None;
                state.ramp_remaining_steps = 0;
                state.ramp_step_db = 0.0;
                state.lock_mode = LockMode::Locked;
                self.events.push(LockEvent::AdoptedBase {
                    track_id,
                    tick,
                    new_base_db: new_base,
                });
            }
            SnapBackPolicy::SmoothRamp { steps } => {
                if steps == 0 {
                    return Err(VcaLockError::InvalidRampSteps { steps });
                }
                let target = match state.detached_snapshot_trim_db {
                    Some(val) => val,
                    None => 0.0,
                };
                let delta = target - state.local_trim_db;
                if delta.abs() <= EPSILON_DB {
                    state.local_trim_db = target;
                    state.detach_reason = None;
                    state.detached_snapshot_trim_db = None;
                    state.detached_since_tick = None;
                    state.lock_mode = LockMode::Locked;
                    self.events.push(LockEvent::SnappedBack {
                        track_id,
                        tick,
                        restored_trim_db: target,
                    });
                } else {
                    state.ramp_target_trim_db = target;
                    state.ramp_remaining_steps = steps;
                    state.ramp_step_db = delta / f64::from(steps);
                    state.lock_mode = LockMode::RampingBack;
                    self.events.push(LockEvent::RampStarted {
                        track_id,
                        tick,
                        steps,
                    });
                }
            }
        }
        Ok(())
    }

    pub fn relink_group(
        &mut self,
        group_id: u64,
        policy: SnapBackPolicy,
    ) -> Result<usize, VcaLockError> {
        let members = self
            .groups
            .get(&group_id)
            .ok_or(VcaLockError::GroupNotFound { group_id })?
            .members
            .clone();
        let mut affected = 0usize;
        for track_id in members {
            let mode = match self.tracks.get(&track_id) {
                Some(s) => s.lock_mode,
                None => continue,
            };
            if mode == LockMode::TemporarilyUnlinked || mode == LockMode::RelativeTrim {
                self.snap_back_track(track_id, policy)?;
                affected += 1;
            }
        }
        Ok(affected)
    }

    pub fn advance_tick(&mut self, ticks: u64) {
        for _ in 0..ticks {
            self.current_tick = self.current_tick.saturating_add(1);
            let tick = self.current_tick;
            let mut auto_snap_ids = Vec::new();
            let mut completed_ids = Vec::new();
            for (track_id, state) in &mut self.tracks {
                match state.lock_mode {
                    LockMode::RampingBack => {
                        if state.ramp_remaining_steps <= 1 {
                            state.local_trim_db = state.ramp_target_trim_db;
                            state.ramp_remaining_steps = 0;
                            state.ramp_step_db = 0.0;
                            state.detach_reason = None;
                            state.detached_snapshot_trim_db = None;
                            state.detached_since_tick = None;
                            state.lock_mode = LockMode::Locked;
                            completed_ids.push(*track_id);
                        } else {
                            state.local_trim_db += state.ramp_step_db;
                            state.ramp_remaining_steps -= 1;
                        }
                    }
                    LockMode::TemporarilyUnlinked if self.config.auto_snap_on_timeout => {
                        if let Some(since) = state.detached_since_tick
                            && tick.saturating_sub(since) >= self.config.max_detach_ticks
                        {
                            auto_snap_ids.push(*track_id);
                        }
                    }
                    _ => {}
                }
            }
            for track_id in completed_ids {
                self.events
                    .push(LockEvent::RampCompleted { track_id, tick });
            }
            for track_id in auto_snap_ids {
                let _ = self.snap_back_track(track_id, SnapBackPolicy::Immediate);
            }
        }
    }

    fn validate_vca_chain(&self, start_vca_id: u64) -> Result<(), VcaLockError> {
        let mut cursor = Some(start_vca_id);
        let mut visited = Vec::new();
        while let Some(id) = cursor {
            if visited.contains(&id) {
                return Err(VcaLockError::VcaCycleDetected { vca_id: id });
            }
            visited.push(id);
            if visited.len() > self.config.max_vca_depth {
                return Err(VcaLockError::VcaDepthExceeded {
                    vca_id: start_vca_id,
                    max_depth: self.config.max_vca_depth,
                });
            }
            cursor = self.vcas.get(&id).and_then(|n| n.parent_vca_id);
        }
        Ok(())
    }

    fn vca_chain_offset_and_flags(&self, vca_id: u64) -> (f64, bool, bool) {
        let mut cursor = Some(vca_id);
        let mut visited = Vec::new();
        let mut offset_db = 0.0;
        let mut any_muted = false;
        let mut any_soloed = false;
        while let Some(id) = cursor {
            if visited.contains(&id) {
                break;
            }
            visited.push(id);
            let Some(node) = self.vcas.get(&id) else {
                break;
            };
            if !node.bypassed {
                offset_db += node.fader_db;
                any_muted |= node.muted;
                any_soloed |= node.soloed;
            }
            cursor = node.parent_vca_id;
        }
        (offset_db, any_muted, any_soloed)
    }

    fn any_global_solo(&self) -> bool {
        if self.tracks.values().any(|t| t.soloed) {
            return true;
        }
        if self
            .groups
            .values()
            .any(|g| g.enabled && g.link_mask.solo && g.soloed)
        {
            return true;
        }
        self.vcas.values().any(|v| !v.bypassed && v.soloed)
    }

    pub fn evaluate_track(&self, track_id: u64) -> Result<TrackEvalResult, VcaLockError> {
        let state = self
            .tracks
            .get(&track_id)
            .ok_or(VcaLockError::TrackNotFound { track_id })?;
        let mut vca_offset_db = 0.0;
        let mut group_muted = false;
        let mut group_soloed = false;
        let mut vca_muted = false;
        let mut vca_soloed = false;

        let link_active = state.lock_mode != LockMode::TemporarilyUnlinked;
        if link_active {
            let mut applied_vcas = Vec::new();
            for group in self.groups.values() {
                if !group.enabled || !group.members.contains(&track_id) {
                    continue;
                }
                if group.link_mask.mute && group.muted {
                    group_muted = true;
                }
                if group.link_mask.solo && group.soloed {
                    group_soloed = true;
                }
                if let Some(vca_id) = group.vca_id
                    && !applied_vcas.contains(&vca_id)
                {
                    applied_vcas.push(vca_id);
                    let (offset, vm, vs) = self.vca_chain_offset_and_flags(vca_id);
                    if group.link_mask.fader {
                        vca_offset_db += offset;
                    }
                    if group.link_mask.mute && vm {
                        vca_muted = true;
                    }
                    if group.link_mask.solo && vs {
                        vca_soloed = true;
                    }
                }
            }
        }

        let raw_db = state.base_fader_db + state.local_trim_db + vca_offset_db;
        let clamped_db = raw_db.clamp(self.config.min_fader_db, self.config.max_fader_db);
        let clamped = (clamped_db - raw_db).abs() > EPSILON_DB;

        let verdict = self.resolve_mute_solo(
            state.muted,
            state.soloed,
            state.solo_safe,
            group_muted,
            group_soloed,
            vca_muted,
            vca_soloed,
        );

        Ok(TrackEvalResult {
            track_id,
            base_fader_db: state.base_fader_db,
            local_trim_db: state.local_trim_db,
            vca_offset_db,
            effective_fader_db: clamped_db,
            clamped,
            verdict,
            lock_mode: state.lock_mode,
        })
    }

    fn resolve_mute_solo(
        &self,
        self_muted: bool,
        self_soloed: bool,
        solo_safe: bool,
        group_muted: bool,
        group_soloed: bool,
        vca_muted: bool,
        vca_soloed: bool,
    ) -> MuteSoloVerdict {
        if self_muted {
            return MuteSoloVerdict::MutedBySelf;
        }
        let global_solo = self.any_global_solo();
        let effective_solo = self_soloed || group_soloed || vca_soloed;
        if effective_solo {
            return MuteSoloVerdict::Audible;
        }
        if global_solo {
            if solo_safe {
                return MuteSoloVerdict::AudibleViaSoloSafe;
            }
            return MuteSoloVerdict::MutedByOtherSolo;
        }
        if vca_muted {
            return MuteSoloVerdict::MutedByVca;
        }
        if group_muted {
            return MuteSoloVerdict::MutedByGroup;
        }
        MuteSoloVerdict::Audible
    }

    pub fn evaluate_all(&self) -> Vec<TrackEvalResult> {
        let mut results = Vec::with_capacity(self.tracks.len());
        for &track_id in self.tracks.keys() {
            if let Ok(res) = self.evaluate_track(track_id) {
                results.push(res);
            }
        }
        results
    }

    pub fn state_digest(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        for b in self.current_tick.to_le_bytes() {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        for res in self.evaluate_all() {
            for b in res.track_id.to_le_bytes() {
                hash ^= u64::from(b);
                hash = hash.wrapping_mul(FNV_PRIME);
            }
            for b in res.effective_fader_db.to_bits().to_le_bytes() {
                hash ^= u64::from(b);
                hash = hash.wrapping_mul(FNV_PRIME);
            }
            hash ^= u64::from(res.verdict.is_audible());
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        hash
    }
}

#[cfg(test)]
mod tests;
