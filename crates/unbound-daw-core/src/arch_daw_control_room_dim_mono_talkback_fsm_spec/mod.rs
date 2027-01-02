use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum ControlRoomError {
    EmptySpeakerGroupId,
    DuplicateSpeakerGroup { group_id: String },
    SpeakerGroupNotFound { group_id: String },
    EmptyGroupLabel,
    InvalidTrimDb { value_db: f64 },
    InvalidDimAttenuationDb { value_db: f64 },
    InvalidTalkbackDimDb { value_db: f64 },
    InvalidMasterGainDb { value_db: f64 },
    InvalidReferenceLevelDb { value_db: f64 },
    GroupDisabled { group_id: String },
    SpeakerGroupCapExceeded { limit: usize },
    DualCompareLimitExceeded,
    NoActiveSpeakerGroup,
    TalkbackAlreadyActive,
    TalkbackNotActive,
    TalkbackBlockedByMute,
    CueSendNotFound { cue_id: String },
    DuplicateCueSend { cue_id: String },
    EmptyCueId,
    InvalidFadeMs { value_ms: u32 },
    InvalidSnapshotId,
    SnapshotNotFound { snapshot_id: String },
    RevisionConflict { expected: u64, actual: u64 },
    HistoryEmpty,
}

impl fmt::Display for ControlRoomError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySpeakerGroupId => write!(f, "监听音箱组标识不能为空"),
            Self::DuplicateSpeakerGroup { group_id } => {
                write!(f, "监听音箱组标识重复：{group_id}")
            }
            Self::SpeakerGroupNotFound { group_id } => {
                write!(f, "未找到指定监听音箱组：{group_id}")
            }
            Self::EmptyGroupLabel => write!(f, "监听音箱组名称不能为空"),
            Self::InvalidTrimDb { value_db } => {
                write!(f, "音箱组校准微调值超出范围 [-24.0, 24.0] dB：{value_db}")
            }
            Self::InvalidDimAttenuationDb { value_db } => {
                write!(f, "Dim 衰减值超出范围 [-40.0, -3.0] dB：{value_db}")
            }
            Self::InvalidTalkbackDimDb { value_db } => {
                write!(f, "对讲联动衰减值超出范围 [-40.0, -6.0] dB：{value_db}")
            }
            Self::InvalidMasterGainDb { value_db } => {
                write!(f, "主监听增益超出范围 [-96.0, 12.0] dB：{value_db}")
            }
            Self::InvalidReferenceLevelDb { value_db } => {
                write!(f, "参考电平超出范围 [-48.0, 0.0] dB：{value_db}")
            }
            Self::GroupDisabled { group_id } => {
                write!(f, "监听音箱组已被禁用，无法激活：{group_id}")
            }
            Self::SpeakerGroupCapExceeded { limit } => {
                write!(f, "监听音箱组数量超出上限：{limit}")
            }
            Self::DualCompareLimitExceeded => {
                write!(f, "双组对比模式最多同时激活 2 个监听音箱组")
            }
            Self::NoActiveSpeakerGroup => write!(f, "当前没有已激活的监听音箱组"),
            Self::TalkbackAlreadyActive => write!(f, "对讲当前已处于开启状态"),
            Self::TalkbackNotActive => write!(f, "对讲当前未开启"),
            Self::TalkbackBlockedByMute => {
                write!(f, "监听处于静音状态且禁止静音期间对讲")
            }
            Self::CueSendNotFound { cue_id } => write!(f, "未找到指定返听通道：{cue_id}"),
            Self::DuplicateCueSend { cue_id } => write!(f, "返听通道标识重复：{cue_id}"),
            Self::EmptyCueId => write!(f, "返听通道标识不能为空"),
            Self::InvalidFadeMs { value_ms } => {
                write!(f, "渐变时长超出范围 [0, 500] ms：{value_ms}")
            }
            Self::InvalidSnapshotId => write!(f, "快照标识不能为空"),
            Self::SnapshotNotFound { snapshot_id } => {
                write!(f, "未找到指定控制室快照：{snapshot_id}")
            }
            Self::RevisionConflict { expected, actual } => {
                write!(f, "状态版本号冲突：期望 {expected}，实际 {actual}")
            }
            Self::HistoryEmpty => write!(f, "没有可回滚的历史状态"),
        }
    }
}

impl std::error::Error for ControlRoomError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MonoFoldMode {
    Stereo,
    MonoSum,
    MonoLeft,
    MonoRight,
    SideOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MonoSumLaw {
    Minus3Db,
    Minus6Db,
}

impl MonoSumLaw {
    pub fn linear_factor(self) -> f64 {
        match self {
            Self::Minus3Db => db_to_linear(-3.0),
            Self::Minus6Db => 0.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelPolarity {
    Normal,
    Inverted,
}

impl ChannelPolarity {
    pub fn sign(self) -> f64 {
        match self {
            Self::Normal => 1.0,
            Self::Inverted => -1.0,
        }
    }

    pub fn toggled(self) -> Self {
        match self {
            Self::Normal => Self::Inverted,
            Self::Inverted => Self::Normal,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerGroupRole {
    Main,
    Nearfield,
    Midfield,
    Cube,
    SubwooferPaired,
    Headphones,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TalkbackMode {
    Inactive,
    Momentary,
    Latched,
    AutoStop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MonitorOutputState {
    Normal,
    Dimmed,
    Muted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InterlockPolicy {
    ExclusiveSingle,
    AllowDualCompare,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerGroupConfig {
    pub group_id: String,
    pub label: String,
    pub role: SpeakerGroupRole,
    pub trim_db: f64,
    pub enabled: bool,
    pub has_subwoofer_bypass: bool,
    pub supports_mono_fold: bool,
    pub supports_phase_invert: bool,
    pub preferred_mono_law: MonoSumLaw,
}

impl SpeakerGroupConfig {
    pub fn new(
        group_id: impl Into<String>,
        label: impl Into<String>,
        role: SpeakerGroupRole,
    ) -> Self {
        Self {
            group_id: group_id.into(),
            label: label.into(),
            role,
            trim_db: 0.0,
            enabled: true,
            has_subwoofer_bypass: role == SpeakerGroupRole::SubwooferPaired,
            supports_mono_fold: true,
            supports_phase_invert: true,
            preferred_mono_law: MonoSumLaw::Minus3Db,
        }
    }

    pub fn validate(&self) -> Result<(), ControlRoomError> {
        if self.group_id.trim().is_empty() {
            return Err(ControlRoomError::EmptySpeakerGroupId);
        }
        if self.label.trim().is_empty() {
            return Err(ControlRoomError::EmptyGroupLabel);
        }
        if !self.trim_db.is_finite() || !(-24.0..=24.0).contains(&self.trim_db) {
            return Err(ControlRoomError::InvalidTrimDb {
                value_db: self.trim_db,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueSendRoute {
    pub cue_id: String,
    pub label: String,
    pub talkback_enabled: bool,
    pub dim_on_talkback: bool,
}

impl CueSendRoute {
    pub fn new(cue_id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            cue_id: cue_id.into(),
            label: label.into(),
            talkback_enabled: true,
            dim_on_talkback: true,
        }
    }

    pub fn validate(&self) -> Result<(), ControlRoomError> {
        if self.cue_id.trim().is_empty() {
            return Err(ControlRoomError::EmptyCueId);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PolarityState {
    pub left: ChannelPolarity,
    pub right: ChannelPolarity,
    pub swap_left_right: bool,
}

impl Default for PolarityState {
    fn default() -> Self {
        Self {
            left: ChannelPolarity::Normal,
            right: ChannelPolarity::Normal,
            swap_left_right: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectiveGainMatrix {
    pub ll: f64,
    pub lr: f64,
    pub rl: f64,
    pub rr: f64,
    pub effective_db: f64,
    pub effective_linear: f64,
    pub output_state: MonitorOutputState,
    pub is_audible: bool,
    pub subwoofer_active: bool,
    pub talkback_engaged: bool,
    pub talkback_routed_cues: BTreeSet<String>,
}

impl EffectiveGainMatrix {
    pub fn process_stereo_frame(&self, left: f32, right: f32) -> (f32, f32) {
        let l = f64::from(left);
        let r = f64::from(right);
        let out_l = (self.ll * l + self.lr * r) as f32;
        let out_r = (self.rl * l + self.rr * r) as f32;
        (out_l, out_r)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ControlRoomConfig {
    pub master_gain_db: f64,
    pub reference_level_db: f64,
    pub dim_attenuation_db: f64,
    pub talkback_dim_db: f64,
    pub fade_ms: u32,
    pub interlock_policy: InterlockPolicy,
    pub auto_dim_on_talkback: bool,
    pub allow_talkback_while_muted: bool,
    pub reset_mono_on_group_switch: bool,
    pub max_speaker_groups: usize,
    pub max_history: usize,
}

impl Default for ControlRoomConfig {
    fn default() -> Self {
        Self {
            master_gain_db: -12.0,
            reference_level_db: -18.0,
            dim_attenuation_db: -20.0,
            talkback_dim_db: -18.0,
            fade_ms: 15,
            interlock_policy: InterlockPolicy::ExclusiveSingle,
            auto_dim_on_talkback: true,
            allow_talkback_while_muted: true,
            reset_mono_on_group_switch: false,
            max_speaker_groups: 8,
            max_history: 64,
        }
    }
}

impl ControlRoomConfig {
    pub fn validate(&self) -> Result<(), ControlRoomError> {
        validate_master_gain_db(self.master_gain_db)?;
        validate_reference_level_db(self.reference_level_db)?;
        validate_dim_attenuation_db(self.dim_attenuation_db)?;
        validate_talkback_dim_db(self.talkback_dim_db)?;
        if self.fade_ms > 500 {
            return Err(ControlRoomError::InvalidFadeMs {
                value_ms: self.fade_ms,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransitionKind {
    GroupRegistered,
    GroupEnabledChanged,
    GroupSwitched,
    GroupToggled,
    InterlockPolicyChanged,
    DimChanged,
    MuteChanged,
    SoloChannelChanged,
    MonoChanged,
    PolarityChanged,
    SwapChanged,
    TalkbackChanged,
    TransportStateChanged,
    MasterGainChanged,
    ReferenceLevelChanged,
    SubwooferBypassChanged,
    CueRouteChanged,
    SnapshotSaved,
    SnapshotRecalled,
    RolledBack,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlRoomTransitionEvent {
    pub revision: u64,
    pub kind: TransitionKind,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ControlRoomSnapshot {
    pub snapshot_id: String,
    pub revision: u64,
    pub active_group_ids: BTreeSet<String>,
    pub previous_group_id: Option<String>,
    pub master_gain_db: f64,
    pub reference_active: bool,
    pub dim_latched: bool,
    pub mute_cut: bool,
    pub solo_left: bool,
    pub solo_right: bool,
    pub mono_mode: MonoFoldMode,
    pub mono_law: MonoSumLaw,
    pub polarity: PolarityState,
    pub talkback_mode: TalkbackMode,
    pub subwoofer_bypassed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ControlRoomFsm {
    config: ControlRoomConfig,
    groups: BTreeMap<String, SpeakerGroupConfig>,
    cues: BTreeMap<String, CueSendRoute>,
    active_group_ids: BTreeSet<String>,
    previous_group_id: Option<String>,
    reference_active: bool,
    dim_latched: bool,
    mute_cut: bool,
    solo_left: bool,
    solo_right: bool,
    mono_mode: MonoFoldMode,
    mono_law: MonoSumLaw,
    polarity: PolarityState,
    talkback_mode: TalkbackMode,
    subwoofer_bypassed: bool,
    transport_playing: bool,
    revision: u64,
    snapshots: BTreeMap<String, ControlRoomSnapshot>,
    history: Vec<ControlRoomSnapshot>,
    events: Vec<ControlRoomTransitionEvent>,
}

impl ControlRoomFsm {
    pub fn new(config: ControlRoomConfig) -> Result<Self, ControlRoomError> {
        config.validate()?;
        Ok(Self {
            config,
            groups: BTreeMap::new(),
            cues: BTreeMap::new(),
            active_group_ids: BTreeSet::new(),
            previous_group_id: None,
            reference_active: false,
            dim_latched: false,
            mute_cut: false,
            solo_left: false,
            solo_right: false,
            mono_mode: MonoFoldMode::Stereo,
            mono_law: MonoSumLaw::Minus3Db,
            polarity: PolarityState::default(),
            talkback_mode: TalkbackMode::Inactive,
            subwoofer_bypassed: false,
            transport_playing: false,
            revision: 0,
            snapshots: BTreeMap::new(),
            history: Vec::new(),
            events: Vec::new(),
        })
    }

    pub fn config(&self) -> &ControlRoomConfig {
        &self.config
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn active_group_ids(&self) -> &BTreeSet<String> {
        &self.active_group_ids
    }

    pub fn previous_group_id(&self) -> Option<&str> {
        self.previous_group_id.as_deref()
    }

    pub fn groups(&self) -> &BTreeMap<String, SpeakerGroupConfig> {
        &self.groups
    }

    pub fn cues(&self) -> &BTreeMap<String, CueSendRoute> {
        &self.cues
    }

    pub fn events(&self) -> &[ControlRoomTransitionEvent] {
        &self.events
    }

    pub fn snapshots(&self) -> &BTreeMap<String, ControlRoomSnapshot> {
        &self.snapshots
    }

    pub fn is_dim_latched(&self) -> bool {
        self.dim_latched
    }

    pub fn is_muted(&self) -> bool {
        self.mute_cut
    }

    pub fn is_reference_active(&self) -> bool {
        self.reference_active
    }

    pub fn mono_mode(&self) -> MonoFoldMode {
        self.mono_mode
    }

    pub fn mono_law(&self) -> MonoSumLaw {
        self.mono_law
    }

    pub fn polarity(&self) -> PolarityState {
        self.polarity
    }

    pub fn talkback_mode(&self) -> TalkbackMode {
        self.talkback_mode
    }

    pub fn is_subwoofer_bypassed(&self) -> bool {
        self.subwoofer_bypassed
    }

    pub fn is_transport_playing(&self) -> bool {
        self.transport_playing
    }

    pub fn is_talkback_engaged(&self) -> bool {
        match self.talkback_mode {
            TalkbackMode::Inactive => false,
            TalkbackMode::Momentary | TalkbackMode::Latched => true,
            TalkbackMode::AutoStop => !self.transport_playing,
        }
    }

    pub fn register_speaker_group(
        &mut self,
        group: SpeakerGroupConfig,
    ) -> Result<(), ControlRoomError> {
        group.validate()?;
        if self.groups.len() >= self.config.max_speaker_groups {
            return Err(ControlRoomError::SpeakerGroupCapExceeded {
                limit: self.config.max_speaker_groups,
            });
        }
        if self.groups.contains_key(&group.group_id) {
            return Err(ControlRoomError::DuplicateSpeakerGroup {
                group_id: group.group_id,
            });
        }
        let id = group.group_id.clone();
        self.push_history();
        self.groups.insert(id.clone(), group);
        if self.active_group_ids.is_empty() && self.groups.get(&id).is_some_and(|g| g.enabled) {
            self.active_group_ids.insert(id.clone());
        }
        self.record_event(TransitionKind::GroupRegistered, format!("注册音箱组 {id}"));
        Ok(())
    }

    pub fn set_group_enabled(
        &mut self,
        group_id: &str,
        enabled: bool,
    ) -> Result<(), ControlRoomError> {
        let Some(group) = self.groups.get_mut(group_id) else {
            return Err(ControlRoomError::SpeakerGroupNotFound {
                group_id: group_id.to_string(),
            });
        };
        if group.enabled == enabled {
            return Ok(());
        }
        self.push_history();
        if let Some(target) = self.groups.get_mut(group_id) {
            target.enabled = enabled;
        }
        if !enabled && self.active_group_ids.remove(group_id) {
            self.previous_group_id = Some(group_id.to_string());
        }
        self.record_event(
            TransitionKind::GroupEnabledChanged,
            format!("音箱组 {group_id} 启用状态变更为 {enabled}"),
        );
        Ok(())
    }

    pub fn set_interlock_policy(&mut self, policy: InterlockPolicy) {
        if self.config.interlock_policy == policy {
            return;
        }
        self.push_history();
        self.config.interlock_policy = policy;
        if policy == InterlockPolicy::ExclusiveSingle && self.active_group_ids.len() > 1 {
            let keep = self.active_group_ids.iter().next().cloned();
            self.active_group_ids.clear();
            if let Some(id) = keep {
                self.active_group_ids.insert(id);
            }
        }
        self.record_event(
            TransitionKind::InterlockPolicyChanged,
            format!("互锁策略切换为 {policy:?}"),
        );
    }

    pub fn switch_speaker_group(&mut self, group_id: &str) -> Result<(), ControlRoomError> {
        let group =
            self.groups
                .get(group_id)
                .ok_or_else(|| ControlRoomError::SpeakerGroupNotFound {
                    group_id: group_id.to_string(),
                })?;
        if !group.enabled {
            return Err(ControlRoomError::GroupDisabled {
                group_id: group_id.to_string(),
            });
        }
        if self.active_group_ids.len() == 1 && self.active_group_ids.contains(group_id) {
            return Ok(());
        }
        let preferred_law = group.preferred_mono_law;
        self.push_history();
        if let Some(old_first) = self.active_group_ids.iter().next().cloned()
            && old_first != group_id
        {
            self.previous_group_id = Some(old_first);
        }
        self.active_group_ids.clear();
        self.active_group_ids.insert(group_id.to_string());
        self.mono_law = preferred_law;
        if self.config.reset_mono_on_group_switch {
            self.mono_mode = MonoFoldMode::Stereo;
        }
        self.record_event(
            TransitionKind::GroupSwitched,
            format!("切换至音箱组 {group_id}"),
        );
        Ok(())
    }

    pub fn toggle_group_for_compare(&mut self, group_id: &str) -> Result<(), ControlRoomError> {
        let group =
            self.groups
                .get(group_id)
                .ok_or_else(|| ControlRoomError::SpeakerGroupNotFound {
                    group_id: group_id.to_string(),
                })?;
        if !group.enabled {
            return Err(ControlRoomError::GroupDisabled {
                group_id: group_id.to_string(),
            });
        }
        if self.config.interlock_policy == InterlockPolicy::ExclusiveSingle {
            return self.switch_speaker_group(group_id);
        }
        if self.active_group_ids.contains(group_id) {
            if self.active_group_ids.len() <= 1 {
                return Err(ControlRoomError::NoActiveSpeakerGroup);
            }
            self.push_history();
            self.active_group_ids.remove(group_id);
            self.previous_group_id = Some(group_id.to_string());
            self.record_event(
                TransitionKind::GroupToggled,
                format!("双组对比移除音箱组 {group_id}"),
            );
            return Ok(());
        }
        if self.active_group_ids.len() >= 2 {
            return Err(ControlRoomError::DualCompareLimitExceeded);
        }
        self.push_history();
        self.active_group_ids.insert(group_id.to_string());
        self.record_event(
            TransitionKind::GroupToggled,
            format!("双组对比加入音箱组 {group_id}"),
        );
        Ok(())
    }

    pub fn toggle_previous_group(&mut self) -> Result<String, ControlRoomError> {
        let prev = self
            .previous_group_id
            .clone()
            .ok_or(ControlRoomError::NoActiveSpeakerGroup)?;
        self.switch_speaker_group(&prev)?;
        Ok(prev)
    }

    pub fn set_master_gain_db(&mut self, gain_db: f64) -> Result<(), ControlRoomError> {
        validate_master_gain_db(gain_db)?;
        self.push_history();
        self.config.master_gain_db = gain_db;
        self.reference_active = false;
        self.record_event(
            TransitionKind::MasterGainChanged,
            format!("主监听增益调整为 {gain_db:.1} dB"),
        );
        Ok(())
    }

    pub fn set_reference_level_active(&mut self, active: bool) {
        if self.reference_active == active {
            return;
        }
        self.push_history();
        self.reference_active = active;
        self.record_event(
            TransitionKind::ReferenceLevelChanged,
            format!("参考电平模式切换为 {active}"),
        );
    }

    pub fn set_dim(&mut self, dimmed: bool) {
        if self.dim_latched == dimmed {
            return;
        }
        self.push_history();
        self.dim_latched = dimmed;
        self.record_event(
            TransitionKind::DimChanged,
            format!("手动 Dim 状态切换为 {dimmed}"),
        );
    }

    pub fn toggle_dim(&mut self) -> bool {
        let next = !self.dim_latched;
        self.set_dim(next);
        next
    }

    pub fn set_mute(&mut self, muted: bool) {
        if self.mute_cut == muted {
            return;
        }
        self.push_history();
        self.mute_cut = muted;
        if muted && !self.config.allow_talkback_while_muted && self.is_talkback_engaged() {
            self.talkback_mode = TalkbackMode::Inactive;
        }
        self.record_event(
            TransitionKind::MuteChanged,
            format!("监听静音状态切换为 {muted}"),
        );
    }

    pub fn set_solo_channels(&mut self, solo_left: bool, solo_right: bool) {
        if self.solo_left == solo_left && self.solo_right == solo_right {
            return;
        }
        self.push_history();
        self.solo_left = solo_left;
        self.solo_right = solo_right;
        self.record_event(
            TransitionKind::SoloChannelChanged,
            format!("声道独奏状态 L={solo_left}, R={solo_right}"),
        );
    }

    pub fn set_mono_mode(&mut self, mode: MonoFoldMode) {
        if self.mono_mode == mode {
            return;
        }
        self.push_history();
        self.mono_mode = mode;
        self.record_event(
            TransitionKind::MonoChanged,
            format!("单声道模式切换为 {mode:?}"),
        );
    }

    pub fn set_mono_law(&mut self, law: MonoSumLaw) {
        if self.mono_law == law {
            return;
        }
        self.push_history();
        self.mono_law = law;
        self.record_event(
            TransitionKind::MonoChanged,
            format!("单声道求和律切换为 {law:?}"),
        );
    }

    pub fn toggle_left_polarity(&mut self) -> ChannelPolarity {
        self.push_history();
        self.polarity.left = self.polarity.left.toggled();
        self.record_event(
            TransitionKind::PolarityChanged,
            format!("左声道极性切换为 {:?}", self.polarity.left),
        );
        self.polarity.left
    }

    pub fn toggle_right_polarity(&mut self) -> ChannelPolarity {
        self.push_history();
        self.polarity.right = self.polarity.right.toggled();
        self.record_event(
            TransitionKind::PolarityChanged,
            format!("右声道极性切换为 {:?}", self.polarity.right),
        );
        self.polarity.right
    }

    pub fn set_swap_left_right(&mut self, swap: bool) {
        if self.polarity.swap_left_right == swap {
            return;
        }
        self.push_history();
        self.polarity.swap_left_right = swap;
        self.record_event(
            TransitionKind::SwapChanged,
            format!("左右声道互换状态切换为 {swap}"),
        );
    }

    pub fn set_subwoofer_bypass(&mut self, bypassed: bool) {
        if self.subwoofer_bypassed == bypassed {
            return;
        }
        self.push_history();
        self.subwoofer_bypassed = bypassed;
        self.record_event(
            TransitionKind::SubwooferBypassChanged,
            format!("低音炮旁通状态切换为 {bypassed}"),
        );
    }

    pub fn press_momentary_talkback(&mut self) -> Result<(), ControlRoomError> {
        if self.mute_cut && !self.config.allow_talkback_while_muted {
            return Err(ControlRoomError::TalkbackBlockedByMute);
        }
        if self.talkback_mode == TalkbackMode::Momentary {
            return Err(ControlRoomError::TalkbackAlreadyActive);
        }
        self.push_history();
        self.talkback_mode = TalkbackMode::Momentary;
        self.record_event(TransitionKind::TalkbackChanged, "按下点动对讲".to_string());
        Ok(())
    }

    pub fn release_momentary_talkback(&mut self) -> Result<(), ControlRoomError> {
        if self.talkback_mode != TalkbackMode::Momentary {
            return Err(ControlRoomError::TalkbackNotActive);
        }
        self.push_history();
        self.talkback_mode = TalkbackMode::Inactive;
        self.record_event(TransitionKind::TalkbackChanged, "松开点动对讲".to_string());
        Ok(())
    }

    pub fn set_talkback_mode(&mut self, mode: TalkbackMode) -> Result<(), ControlRoomError> {
        if matches!(mode, TalkbackMode::Momentary | TalkbackMode::Latched)
            && self.mute_cut
            && !self.config.allow_talkback_while_muted
        {
            return Err(ControlRoomError::TalkbackBlockedByMute);
        }
        if self.talkback_mode == mode {
            return Ok(());
        }
        self.push_history();
        self.talkback_mode = mode;
        self.record_event(
            TransitionKind::TalkbackChanged,
            format!("对讲模式切换为 {mode:?}"),
        );
        Ok(())
    }

    pub fn set_transport_playing(&mut self, playing: bool) {
        if self.transport_playing == playing {
            return;
        }
        self.push_history();
        self.transport_playing = playing;
        self.record_event(
            TransitionKind::TransportStateChanged,
            format!("播放走带状态变更为 {playing}"),
        );
    }

    pub fn register_cue_send(&mut self, cue: CueSendRoute) -> Result<(), ControlRoomError> {
        cue.validate()?;
        if self.cues.contains_key(&cue.cue_id) {
            return Err(ControlRoomError::DuplicateCueSend { cue_id: cue.cue_id });
        }
        let id = cue.cue_id.clone();
        self.push_history();
        self.cues.insert(id.clone(), cue);
        self.record_event(
            TransitionKind::CueRouteChanged,
            format!("注册返听通道 {id}"),
        );
        Ok(())
    }

    pub fn set_cue_talkback_enabled(
        &mut self,
        cue_id: &str,
        enabled: bool,
    ) -> Result<(), ControlRoomError> {
        let Some(cue) = self.cues.get_mut(cue_id) else {
            return Err(ControlRoomError::CueSendNotFound {
                cue_id: cue_id.to_string(),
            });
        };
        if cue.talkback_enabled == enabled {
            return Ok(());
        }
        self.push_history();
        if let Some(target) = self.cues.get_mut(cue_id) {
            target.talkback_enabled = enabled;
        }
        self.record_event(
            TransitionKind::CueRouteChanged,
            format!("返听通道 {cue_id} 对讲路由变更为 {enabled}"),
        );
        Ok(())
    }

    pub fn effective_dim_db(&self) -> f64 {
        let mut dim_db = 0.0_f64;
        if self.dim_latched {
            dim_db = dim_db.min(self.config.dim_attenuation_db);
        }
        if self.is_talkback_engaged() && self.config.auto_dim_on_talkback {
            dim_db = dim_db.min(self.config.talkback_dim_db);
        }
        dim_db
    }

    pub fn effective_gain_matrix(&self) -> EffectiveGainMatrix {
        let talkback_engaged = self.is_talkback_engaged();
        let talkback_routed_cues = if talkback_engaged {
            self.cues
                .iter()
                .filter(|(_, route)| route.talkback_enabled)
                .map(|(id, _)| id.clone())
                .collect()
        } else {
            BTreeSet::new()
        };

        let active_group = self
            .active_group_ids
            .iter()
            .next()
            .and_then(|id| self.groups.get(id));

        let Some(primary_group) = active_group else {
            return EffectiveGainMatrix {
                ll: 0.0,
                lr: 0.0,
                rl: 0.0,
                rr: 0.0,
                effective_db: -96.0,
                effective_linear: 0.0,
                output_state: MonitorOutputState::Muted,
                is_audible: false,
                subwoofer_active: false,
                talkback_engaged,
                talkback_routed_cues,
            };
        };

        let subwoofer_active =
            primary_group.role == SpeakerGroupRole::SubwooferPaired && !self.subwoofer_bypassed;

        if self.mute_cut {
            return EffectiveGainMatrix {
                ll: 0.0,
                lr: 0.0,
                rl: 0.0,
                rr: 0.0,
                effective_db: -96.0,
                effective_linear: 0.0,
                output_state: MonitorOutputState::Muted,
                is_audible: false,
                subwoofer_active,
                talkback_engaged,
                talkback_routed_cues,
            };
        }

        let base_db = if self.reference_active {
            self.config.reference_level_db
        } else {
            self.config.master_gain_db
        };
        let dim_db = self.effective_dim_db();
        let effective_db = (base_db + primary_group.trim_db + dim_db).clamp(-96.0, 24.0);
        let effective_linear = db_to_linear(effective_db);
        let output_state = if dim_db < 0.0 {
            MonitorOutputState::Dimmed
        } else {
            MonitorOutputState::Normal
        };

        let mono_mode = if primary_group.supports_mono_fold {
            self.mono_mode
        } else {
            MonoFoldMode::Stereo
        };

        let (mut ll, mut lr, mut rl, mut rr) = match mono_mode {
            MonoFoldMode::Stereo => (1.0, 0.0, 0.0, 1.0),
            MonoFoldMode::MonoSum => {
                let k = self.mono_law.linear_factor();
                (k, k, k, k)
            }
            MonoFoldMode::MonoLeft => (1.0, 0.0, 1.0, 0.0),
            MonoFoldMode::MonoRight => (0.0, 1.0, 0.0, 1.0),
            MonoFoldMode::SideOnly => {
                let k = 0.5;
                (k, -k, -k, k)
            }
        };

        if self.polarity.swap_left_right {
            std::mem::swap(&mut ll, &mut lr);
            std::mem::swap(&mut rl, &mut rr);
        }

        if primary_group.supports_phase_invert {
            let sign_l = self.polarity.left.sign();
            let sign_r = self.polarity.right.sign();
            ll *= sign_l;
            lr *= sign_l;
            rl *= sign_r;
            rr *= sign_r;
        }

        let (mute_l, mute_r) = match (self.solo_left, self.solo_right) {
            (true, false) => (1.0, 0.0),
            (false, true) => (0.0, 1.0),
            _ => (1.0, 1.0),
        };

        ll *= mute_l * effective_linear;
        lr *= mute_l * effective_linear;
        rl *= mute_r * effective_linear;
        rr *= mute_r * effective_linear;

        EffectiveGainMatrix {
            ll,
            lr,
            rl,
            rr,
            effective_db,
            effective_linear,
            output_state,
            is_audible: effective_linear > 0.0 && (mute_l > 0.0 || mute_r > 0.0),
            subwoofer_active,
            talkback_engaged,
            talkback_routed_cues,
        }
    }

    pub fn save_snapshot(
        &mut self,
        snapshot_id: &str,
    ) -> Result<ControlRoomSnapshot, ControlRoomError> {
        if snapshot_id.trim().is_empty() {
            return Err(ControlRoomError::InvalidSnapshotId);
        }
        let snap = self.capture_snapshot(snapshot_id);
        self.snapshots.insert(snapshot_id.to_string(), snap.clone());
        self.record_event(
            TransitionKind::SnapshotSaved,
            format!("保存控制室快照 {snapshot_id}"),
        );
        Ok(snap)
    }

    pub fn recall_snapshot(
        &mut self,
        snapshot_id: &str,
        expected_revision: u64,
    ) -> Result<(), ControlRoomError> {
        if self.revision != expected_revision {
            return Err(ControlRoomError::RevisionConflict {
                expected: expected_revision,
                actual: self.revision,
            });
        }
        let snap = self.snapshots.get(snapshot_id).cloned().ok_or_else(|| {
            ControlRoomError::SnapshotNotFound {
                snapshot_id: snapshot_id.to_string(),
            }
        })?;
        self.push_history();
        self.apply_snapshot(&snap);
        self.record_event(
            TransitionKind::SnapshotRecalled,
            format!("召回控制室快照 {snapshot_id}"),
        );
        Ok(())
    }

    pub fn rollback_last(&mut self) -> Result<u64, ControlRoomError> {
        let snap = self.history.pop().ok_or(ControlRoomError::HistoryEmpty)?;
        self.apply_snapshot(&snap);
        self.record_event(
            TransitionKind::RolledBack,
            format!("回滚至历史状态 revision={}", snap.revision),
        );
        Ok(self.revision)
    }

    fn capture_snapshot(&self, snapshot_id: &str) -> ControlRoomSnapshot {
        ControlRoomSnapshot {
            snapshot_id: snapshot_id.to_string(),
            revision: self.revision,
            active_group_ids: self.active_group_ids.clone(),
            previous_group_id: self.previous_group_id.clone(),
            master_gain_db: self.config.master_gain_db,
            reference_active: self.reference_active,
            dim_latched: self.dim_latched,
            mute_cut: self.mute_cut,
            solo_left: self.solo_left,
            solo_right: self.solo_right,
            mono_mode: self.mono_mode,
            mono_law: self.mono_law,
            polarity: self.polarity,
            talkback_mode: self.talkback_mode,
            subwoofer_bypassed: self.subwoofer_bypassed,
        }
    }

    fn apply_snapshot(&mut self, snap: &ControlRoomSnapshot) {
        self.active_group_ids = snap
            .active_group_ids
            .iter()
            .filter(|id| self.groups.get(*id).is_some_and(|g| g.enabled))
            .cloned()
            .collect();
        self.previous_group_id = snap.previous_group_id.clone();
        self.config.master_gain_db = snap.master_gain_db;
        self.reference_active = snap.reference_active;
        self.dim_latched = snap.dim_latched;
        self.mute_cut = snap.mute_cut;
        self.solo_left = snap.solo_left;
        self.solo_right = snap.solo_right;
        self.mono_mode = snap.mono_mode;
        self.mono_law = snap.mono_law;
        self.polarity = snap.polarity;
        self.talkback_mode = snap.talkback_mode;
        self.subwoofer_bypassed = snap.subwoofer_bypassed;
    }

    fn push_history(&mut self) {
        if self.config.max_history == 0 {
            return;
        }
        let snap = self.capture_snapshot("history");
        if self.history.len() >= self.config.max_history {
            self.history.remove(0);
        }
        self.history.push(snap);
    }

    fn record_event(&mut self, kind: TransitionKind, detail: String) {
        self.revision += 1;
        self.events.push(ControlRoomTransitionEvent {
            revision: self.revision,
            kind,
            detail,
        });
    }
}

fn validate_master_gain_db(value_db: f64) -> Result<(), ControlRoomError> {
    if !value_db.is_finite() || !(-96.0..=12.0).contains(&value_db) {
        return Err(ControlRoomError::InvalidMasterGainDb { value_db });
    }
    Ok(())
}

fn validate_reference_level_db(value_db: f64) -> Result<(), ControlRoomError> {
    if !value_db.is_finite() || !(-48.0..=0.0).contains(&value_db) {
        return Err(ControlRoomError::InvalidReferenceLevelDb { value_db });
    }
    Ok(())
}

fn validate_dim_attenuation_db(value_db: f64) -> Result<(), ControlRoomError> {
    if !value_db.is_finite() || !(-40.0..=-3.0).contains(&value_db) {
        return Err(ControlRoomError::InvalidDimAttenuationDb { value_db });
    }
    Ok(())
}

fn validate_talkback_dim_db(value_db: f64) -> Result<(), ControlRoomError> {
    if !value_db.is_finite() || !(-40.0..=-6.0).contains(&value_db) {
        return Err(ControlRoomError::InvalidTalkbackDimDb { value_db });
    }
    Ok(())
}

fn db_to_linear(db: f64) -> f64 {
    if db <= -96.0 {
        0.0
    } else {
        10.0_f64.powf(db / 20.0)
    }
}

#[cfg(test)]
mod tests;
