use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiLearnError {
    InvalidChannel(u8),
    InvalidCcNumber(u8),
    InvalidNoteNumber(u8),
    InvalidFourteenBitPair {
        msb: u8,
        lsb: u8,
    },
    InvalidRange {
        min_norm: String,
        max_norm: String,
    },
    InvalidDeadzone(String),
    InvalidValue(String),
    InvalidStepCount(u16),
    EmptyIdentifier(&'static str),
    InvalidTimeout(u64),
    InvalidRequiredHits(u16),
    InvalidMaxTargets(usize),
    InvalidSnapshotCapacity(usize),
    NonAutomatableTarget(String),
    LockedTarget(String),
    SessionNotListening,
    SessionAlreadyListening,
    SessionNotCaptured,
    BindingNotFound(u64),
    ReservedSystemCc(u8),
    ConflictRejected {
        existing_binding_id: u64,
        reason: String,
    },
    TargetLimitExceeded {
        max_targets: usize,
    },
    SnapshotNotFound(u64),
}

impl fmt::Display for MidiLearnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel(ch) => {
                write!(f, "MIDI 通道编号无效：{ch}，允许范围为 0..=15")
            }
            Self::InvalidCcNumber(cc) => {
                write!(f, "MIDI CC 控制器编号无效：{cc}，允许范围为 0..=127")
            }
            Self::InvalidNoteNumber(note) => {
                write!(f, "MIDI 音符编号无效：{note}，允许范围为 0..=127")
            }
            Self::InvalidFourteenBitPair { msb, lsb } => {
                write!(
                    f,
                    "14 位 CC 组合无效：MSB={msb}，LSB={lsb}，需满足 MSB 0..=31 且 LSB=MSB+32"
                )
            }
            Self::InvalidRange { min_norm, max_norm } => {
                write!(
                    f,
                    "映射范围无效：最小值={min_norm}，最大值={max_norm}，需为 [0.0, 1.0] 内的有限浮点数且最小值不大于最大值"
                )
            }
            Self::InvalidDeadzone(val) => {
                write!(f, "死区参数无效：{val}，需为 [0.0, 0.25] 内的有限浮点数")
            }
            Self::InvalidValue(val) => {
                write!(f, "归一化输入值无效：{val}，需为 [0.0, 1.0] 内的有限浮点数")
            }
            Self::InvalidStepCount(steps) => {
                write!(f, "阶梯曲线步数无效：{steps}，至少需要 2 步")
            }
            Self::EmptyIdentifier(field) => {
                write!(f, "标识字段不能为空：{field}")
            }
            Self::InvalidTimeout(ms) => {
                write!(f, "学习会话超时时间无效：{ms} 毫秒，需大于 0")
            }
            Self::InvalidRequiredHits(hits) => {
                write!(f, "连续命中确认次数无效：{hits}，至少需要 1 次")
            }
            Self::InvalidMaxTargets(max) => {
                write!(f, "单控制源最大绑定目标数无效：{max}，至少需要 1 个")
            }
            Self::InvalidSnapshotCapacity(cap) => {
                write!(f, "撤销快照容量无效：{cap}，至少需要 1 条")
            }
            Self::NonAutomatableTarget(name) => {
                write!(f, "目标参数不可自动化，禁止建立 MIDI 绑定：{name}")
            }
            Self::LockedTarget(name) => {
                write!(f, "目标参数已锁定，禁止修改 MIDI 绑定：{name}")
            }
            Self::SessionNotListening => {
                write!(f, "当前没有处于监听状态的 MIDI 学习会话")
            }
            Self::SessionAlreadyListening => {
                write!(f, "已有 MIDI 学习会话正在监听，请先取消或完成")
            }
            Self::SessionNotCaptured => {
                write!(f, "学习会话尚未捕获到稳定的 MIDI 控制源")
            }
            Self::BindingNotFound(id) => {
                write!(f, "未找到指定的 MIDI 绑定记录：{id}")
            }
            Self::ReservedSystemCc(cc) => {
                write!(f, "MIDI CC {cc} 属于系统保留控制器，当前策略禁止绑定")
            }
            Self::ConflictRejected {
                existing_binding_id,
                reason,
            } => {
                write!(
                    f,
                    "MIDI 绑定冲突被拒绝（冲突绑定 ID={existing_binding_id}）：{reason}"
                )
            }
            Self::TargetLimitExceeded { max_targets } => {
                write!(f, "同一 MIDI 控制源的绑定目标数量已达上限：{max_targets}")
            }
            Self::SnapshotNotFound(id) => {
                write!(f, "未找到指定的注册表回滚快照：{id}")
            }
        }
    }
}

impl std::error::Error for MidiLearnError {}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MidiDeviceFilter {
    AnyDevice,
    DeviceId(String),
}

impl MidiDeviceFilter {
    pub fn validate(&self) -> Result<(), MidiLearnError> {
        match self {
            Self::AnyDevice => Ok(()),
            Self::DeviceId(id) => {
                if id.trim().is_empty() {
                    Err(MidiLearnError::EmptyIdentifier("device_id"))
                } else {
                    Ok(())
                }
            }
        }
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::AnyDevice, _) | (_, Self::AnyDevice) => true,
            (Self::DeviceId(a), Self::DeviceId(b)) => a == b,
        }
    }

    pub fn matches_device(&self, device_id: &str) -> bool {
        match self {
            Self::AnyDevice => true,
            Self::DeviceId(expected) => expected == device_id,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MidiChannelFilter {
    Omni,
    Channel(u8),
}

impl MidiChannelFilter {
    pub fn validate(self) -> Result<(), MidiLearnError> {
        match self {
            Self::Omni => Ok(()),
            Self::Channel(ch) => {
                if ch <= 15 {
                    Ok(())
                } else {
                    Err(MidiLearnError::InvalidChannel(ch))
                }
            }
        }
    }

    pub fn overlaps(self, other: Self) -> bool {
        match (self, other) {
            (Self::Omni, _) | (_, Self::Omni) => true,
            (Self::Channel(a), Self::Channel(b)) => a == b,
        }
    }

    pub fn matches_channel(self, channel: u8) -> bool {
        match self {
            Self::Omni => channel <= 15,
            Self::Channel(expected) => expected == channel,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MidiControlKind {
    Cc(u8),
    Cc14Bit { msb: u8, lsb: u8 },
    PitchBend,
    ChannelPressure,
    NoteToggle(u8),
}

impl MidiControlKind {
    pub fn validate(self) -> Result<(), MidiLearnError> {
        match self {
            Self::Cc(cc) => {
                if cc <= 127 {
                    Ok(())
                } else {
                    Err(MidiLearnError::InvalidCcNumber(cc))
                }
            }
            Self::Cc14Bit { msb, lsb } => {
                if msb <= 31 && lsb == msb.saturating_add(32) {
                    Ok(())
                } else {
                    Err(MidiLearnError::InvalidFourteenBitPair { msb, lsb })
                }
            }
            Self::PitchBend | Self::ChannelPressure => Ok(()),
            Self::NoteToggle(note) => {
                if note <= 127 {
                    Ok(())
                } else {
                    Err(MidiLearnError::InvalidNoteNumber(note))
                }
            }
        }
    }

    pub fn reserved_system_cc(self) -> Option<u8> {
        match self {
            Self::Cc(cc) if matches!(cc, 0 | 32 | 64 | 120 | 121 | 123) => Some(cc),
            Self::Cc14Bit { msb: 0, lsb: 32 } => Some(0),
            _ => None,
        }
    }

    pub fn overlaps_fourteen_bit(self, other: Self) -> bool {
        match (self, other) {
            (Self::Cc14Bit { msb, lsb }, Self::Cc(cc))
            | (Self::Cc(cc), Self::Cc14Bit { msb, lsb }) => cc == msb || cc == lsb,
            _ => false,
        }
    }

    pub fn overlaps(self, other: Self) -> bool {
        self == other || self.overlaps_fourteen_bit(other)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiSourceKey {
    pub device: MidiDeviceFilter,
    pub channel: MidiChannelFilter,
    pub control: MidiControlKind,
}

impl MidiSourceKey {
    pub fn validate(&self) -> Result<(), MidiLearnError> {
        self.device.validate()?;
        self.channel.validate()?;
        self.control.validate()?;
        Ok(())
    }

    pub fn matches_event(&self, device_id: &str, channel: u8, control: MidiControlKind) -> bool {
        self.device.matches_device(device_id)
            && self.channel.matches_channel(channel)
            && self.control.overlaps(control)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PluginTarget {
    pub track_id: u64,
    pub plugin_id: u64,
    pub param_id: u64,
    pub param_name: String,
    pub is_automatable: bool,
    pub is_locked: bool,
}

impl PluginTarget {
    pub fn validate(&self) -> Result<(), MidiLearnError> {
        if self.param_name.trim().is_empty() {
            return Err(MidiLearnError::EmptyIdentifier("param_name"));
        }
        if !self.is_automatable {
            return Err(MidiLearnError::NonAutomatableTarget(
                self.param_name.clone(),
            ));
        }
        if self.is_locked {
            return Err(MidiLearnError::LockedTarget(self.param_name.clone()));
        }
        Ok(())
    }

    pub fn target_tuple(&self) -> (u64, u64, u64) {
        (self.track_id, self.plugin_id, self.param_id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BindingScope {
    Global,
    Project,
    SelectedTrackOnly,
    Track { track_id: u64 },
    PluginInstance { plugin_id: u64 },
}

impl BindingScope {
    pub fn specificity_rank(self) -> u8 {
        match self {
            Self::Global => 1,
            Self::Project => 2,
            Self::SelectedTrackOnly => 3,
            Self::Track { .. } => 4,
            Self::PluginInstance { .. } => 5,
        }
    }

    pub fn is_active(
        self,
        target: &PluginTarget,
        active_track_id: Option<u64>,
        focused_plugin_id: Option<u64>,
    ) -> bool {
        match self {
            Self::Global | Self::Project => true,
            Self::SelectedTrackOnly => active_track_id == Some(target.track_id),
            Self::Track { track_id } => active_track_id == Some(track_id),
            Self::PluginInstance { plugin_id } => focused_plugin_id == Some(plugin_id),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValuePickupMode {
    Jump,
    PickupTakeover,
    ValueScaling,
    RelativeTwosComplement,
    RelativeBinaryOffset,
    RelativeSignedBit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseCurve {
    Linear,
    Logarithmic,
    Exponential,
    Stepped { steps: u16 },
}

impl ResponseCurve {
    pub fn validate(self) -> Result<(), MidiLearnError> {
        match self {
            Self::Stepped { steps } if steps < 2 => Err(MidiLearnError::InvalidStepCount(steps)),
            _ => Ok(()),
        }
    }

    pub fn apply(self, norm: f64) -> f64 {
        let clamped = norm.clamp(0.0, 1.0);
        match self {
            Self::Linear => clamped,
            Self::Logarithmic => (1.0 + 9.0 * clamped).log10(),
            Self::Exponential => clamped * clamped,
            Self::Stepped { steps } => {
                let denom = f64::from(steps.saturating_sub(1));
                if denom <= 0.0 {
                    clamped
                } else {
                    (clamped * denom).round() / denom
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BindingRange {
    pub min_norm: f64,
    pub max_norm: f64,
    pub inverted: bool,
    pub deadzone: f64,
}

impl BindingRange {
    pub fn full() -> Self {
        Self {
            min_norm: 0.0,
            max_norm: 1.0,
            inverted: false,
            deadzone: 0.0,
        }
    }

    pub fn validate(self) -> Result<(), MidiLearnError> {
        if !self.min_norm.is_finite()
            || !self.max_norm.is_finite()
            || self.min_norm < 0.0
            || self.max_norm > 1.0
            || self.min_norm > self.max_norm
        {
            return Err(MidiLearnError::InvalidRange {
                min_norm: format!("{:.6}", self.min_norm),
                max_norm: format!("{:.6}", self.max_norm),
            });
        }
        if !self.deadzone.is_finite() || self.deadzone < 0.0 || self.deadzone > 0.25 {
            return Err(MidiLearnError::InvalidDeadzone(format!(
                "{:.6}",
                self.deadzone
            )));
        }
        Ok(())
    }

    pub fn map_value(self, input_norm: f64, curve: ResponseCurve) -> Result<f64, MidiLearnError> {
        if !input_norm.is_finite() || !(0.0..=1.0).contains(&input_norm) {
            return Err(MidiLearnError::InvalidValue(format!("{input_norm:.6}")));
        }
        self.validate()?;
        curve.validate()?;
        let shaped_input = if self.deadzone > 0.0 {
            if input_norm <= self.deadzone {
                0.0
            } else if input_norm >= 1.0 - self.deadzone {
                1.0
            } else {
                (input_norm - self.deadzone) / (1.0 - 2.0 * self.deadzone)
            }
        } else {
            input_norm
        };
        let oriented = if self.inverted {
            1.0 - shaped_input
        } else {
            shaped_input
        };
        let curved = curve.apply(oriented);
        let mapped = self.min_norm + (self.max_norm - self.min_norm) * curved;
        Ok(mapped.clamp(self.min_norm, self.max_norm))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiBinding {
    pub binding_id: u64,
    pub source: MidiSourceKey,
    pub target: PluginTarget,
    pub scope: BindingScope,
    pub pickup_mode: ValuePickupMode,
    pub curve: ResponseCurve,
    pub range: BindingRange,
    pub priority: u16,
    pub revision: u64,
    pub enabled: bool,
}

impl MidiBinding {
    pub fn validate(&self) -> Result<(), MidiLearnError> {
        self.source.validate()?;
        self.target.validate()?;
        self.curve.validate()?;
        self.range.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictKind {
    ExactSourceCollision,
    OmniChannelOverlap,
    DeviceWildcardOverlap,
    Cc14BitOverlap,
    TargetAlreadyBound,
    ReservedSystemCc,
}

impl ConflictKind {
    pub fn description_zh(self) -> &'static str {
        match self {
            Self::ExactSourceCollision => "完全相同的 MIDI 控制源重复绑定",
            Self::OmniChannelOverlap => "全通道 Omni 与指定 MIDI 通道发生重叠",
            Self::DeviceWildcardOverlap => "通配设备与具体 MIDI 设备发生重叠",
            Self::Cc14BitOverlap => "14 位组合 CC 与 7 位 CC 编号重叠",
            Self::TargetAlreadyBound => "目标插件参数已存在其他 MIDI 控制源绑定",
            Self::ReservedSystemCc => "命中系统保留 MIDI CC 控制器",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindingConflict {
    pub kind: ConflictKind,
    pub existing_binding_id: u64,
    pub incoming_binding_id: u64,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictResolutionPolicy {
    RejectNew,
    OverwriteExisting,
    AllowSharedMultiTarget,
    ScopePriorityOverride { prefer_newest_on_tie: bool },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArbitrationConfig {
    pub policy: ConflictResolutionPolicy,
    pub allow_reserved_system_cc: bool,
    pub allow_multi_source_per_target: bool,
    pub max_targets_per_source: usize,
    pub max_snapshots: usize,
}

impl ArbitrationConfig {
    pub fn strict() -> Self {
        Self {
            policy: ConflictResolutionPolicy::RejectNew,
            allow_reserved_system_cc: false,
            allow_multi_source_per_target: false,
            max_targets_per_source: 8,
            max_snapshots: 64,
        }
    }

    pub fn validate(&self) -> Result<(), MidiLearnError> {
        if self.max_targets_per_source == 0 {
            return Err(MidiLearnError::InvalidMaxTargets(
                self.max_targets_per_source,
            ));
        }
        if self.max_snapshots == 0 {
            return Err(MidiLearnError::InvalidSnapshotCapacity(self.max_snapshots));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArbitrationOutcome {
    Registered {
        binding_id: u64,
        displaced_ids: BTreeSet<u64>,
        shared_with_ids: BTreeSet<u64>,
        conflicts: Vec<BindingConflict>,
    },
    KeptExisting {
        kept_binding_ids: BTreeSet<u64>,
        conflicts: Vec<BindingConflict>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct IncomingMidiEvent {
    pub device_id: String,
    pub channel: u8,
    pub control: MidiControlKind,
    pub value_norm: f64,
    pub timestamp_ms: u64,
}

impl IncomingMidiEvent {
    pub fn validate(&self) -> Result<(), MidiLearnError> {
        if self.device_id.trim().is_empty() {
            return Err(MidiLearnError::EmptyIdentifier("device_id"));
        }
        if self.channel > 15 {
            return Err(MidiLearnError::InvalidChannel(self.channel));
        }
        self.control.validate()?;
        if !self.value_norm.is_finite() || !(0.0..=1.0).contains(&self.value_norm) {
            return Err(MidiLearnError::InvalidValue(format!(
                "{:.6}",
                self.value_norm
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterUpdate {
    pub binding_id: u64,
    pub track_id: u64,
    pub plugin_id: u64,
    pub param_id: u64,
    pub normalized_value: f64,
    pub scope: BindingScope,
    pub pickup_mode: ValuePickupMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub sequence: u64,
    pub action: String,
    pub binding_id: u64,
    pub affected_ids: BTreeSet<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RegistrySnapshot {
    pub snapshot_id: u64,
    pub revision: u64,
    pub bindings: BTreeMap<u64, MidiBinding>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LearnSessionConfig {
    pub timeout_ms: u64,
    pub min_delta: f64,
    pub required_hits: u16,
    pub continuous_mode: bool,
}

impl LearnSessionConfig {
    pub fn standard() -> Self {
        Self {
            timeout_ms: 15_000,
            min_delta: 0.02,
            required_hits: 2,
            continuous_mode: false,
        }
    }

    pub fn validate(&self) -> Result<(), MidiLearnError> {
        if self.timeout_ms == 0 {
            return Err(MidiLearnError::InvalidTimeout(self.timeout_ms));
        }
        if !self.min_delta.is_finite() || self.min_delta < 0.0 || self.min_delta > 0.5 {
            return Err(MidiLearnError::InvalidDeadzone(format!(
                "{:.6}",
                self.min_delta
            )));
        }
        if self.required_hits == 0 {
            return Err(MidiLearnError::InvalidRequiredHits(self.required_hits));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum LearnSessionState {
    Idle,
    Listening {
        target: PluginTarget,
        armed_at_ms: u64,
        candidate_source: Option<MidiSourceKey>,
        last_value_norm: Option<f64>,
        hit_count: u16,
    },
    Captured {
        target: PluginTarget,
        source: MidiSourceKey,
        hit_count: u16,
    },
    TimedOut {
        target: PluginTarget,
        timed_out_at_ms: u64,
    },
    Cancelled {
        target: PluginTarget,
    },
}

#[derive(Debug, Clone)]
pub struct MidiLearnSession {
    config: LearnSessionConfig,
    state: LearnSessionState,
}

impl MidiLearnSession {
    pub fn new(config: LearnSessionConfig) -> Result<Self, MidiLearnError> {
        config.validate()?;
        Ok(Self {
            config,
            state: LearnSessionState::Idle,
        })
    }

    pub fn state(&self) -> &LearnSessionState {
        &self.state
    }

    pub fn arm(&mut self, target: PluginTarget, now_ms: u64) -> Result<(), MidiLearnError> {
        target.validate()?;
        if matches!(self.state, LearnSessionState::Listening { .. }) {
            return Err(MidiLearnError::SessionAlreadyListening);
        }
        self.state = LearnSessionState::Listening {
            target,
            armed_at_ms: now_ms,
            candidate_source: None,
            last_value_norm: None,
            hit_count: 0,
        };
        Ok(())
    }

    pub fn cancel(&mut self) {
        if let LearnSessionState::Listening { target, .. }
        | LearnSessionState::Captured { target, .. } = &self.state
        {
            self.state = LearnSessionState::Cancelled {
                target: target.clone(),
            };
        }
    }

    pub fn poll_timeout(&mut self, now_ms: u64) -> bool {
        if let LearnSessionState::Listening {
            target,
            armed_at_ms,
            ..
        } = &self.state
        {
            if now_ms.saturating_sub(*armed_at_ms) >= self.config.timeout_ms {
                self.state = LearnSessionState::TimedOut {
                    target: target.clone(),
                    timed_out_at_ms: now_ms,
                };
                return true;
            }
        }
        false
    }

    pub fn feed_event(&mut self, event: &IncomingMidiEvent) -> Result<bool, MidiLearnError> {
        event.validate()?;
        if self.poll_timeout(event.timestamp_ms) {
            return Ok(false);
        }
        let LearnSessionState::Listening {
            target,
            armed_at_ms,
            candidate_source,
            last_value_norm,
            hit_count,
        } = &mut self.state
        else {
            return Err(MidiLearnError::SessionNotListening);
        };
        let key = MidiSourceKey {
            device: MidiDeviceFilter::DeviceId(event.device_id.clone()),
            channel: MidiChannelFilter::Channel(event.channel),
            control: event.control,
        };
        if let Some(prev_key) = candidate_source
            && prev_key == &key
        {
            let delta = last_value_norm
                .map(|prev| (event.value_norm - prev).abs())
                .unwrap_or(1.0);
            if delta < self.config.min_delta {
                return Ok(false);
            }
            *hit_count = hit_count.saturating_add(1);
            *last_value_norm = Some(event.value_norm);
        } else {
            *candidate_source = Some(key.clone());
            *last_value_norm = Some(event.value_norm);
            *hit_count = 1;
        }
        let reached = *hit_count >= self.config.required_hits;
        if reached {
            let captured_target = target.clone();
            let hits = *hit_count;
            let _ = *armed_at_ms;
            self.state = LearnSessionState::Captured {
                target: captured_target,
                source: key,
                hit_count: hits,
            };
        }
        Ok(reached)
    }

    pub fn commit_into(
        &mut self,
        registry: &mut MidiLearnRegistry,
        scope: BindingScope,
        pickup_mode: ValuePickupMode,
        curve: ResponseCurve,
        range: BindingRange,
        priority: u16,
    ) -> Result<ArbitrationOutcome, MidiLearnError> {
        let LearnSessionState::Captured { target, source, .. } = &self.state else {
            return Err(MidiLearnError::SessionNotCaptured);
        };
        let binding = MidiBinding {
            binding_id: 0,
            source: source.clone(),
            target: target.clone(),
            scope,
            pickup_mode,
            curve,
            range,
            priority,
            revision: 0,
            enabled: true,
        };
        let outcome = registry.register_binding(binding)?;
        if !self.config.continuous_mode {
            self.state = LearnSessionState::Idle;
        }
        Ok(outcome)
    }
}

#[derive(Debug, Clone)]
pub struct MidiLearnRegistry {
    config: ArbitrationConfig,
    bindings: BTreeMap<u64, MidiBinding>,
    next_binding_id: u64,
    next_revision: u64,
    next_snapshot_id: u64,
    next_audit_seq: u64,
    snapshots: BTreeMap<u64, RegistrySnapshot>,
    audit_log: Vec<AuditEntry>,
}

impl MidiLearnRegistry {
    pub fn new(config: ArbitrationConfig) -> Result<Self, MidiLearnError> {
        config.validate()?;
        Ok(Self {
            config,
            bindings: BTreeMap::new(),
            next_binding_id: 1,
            next_revision: 1,
            next_snapshot_id: 1,
            next_audit_seq: 1,
            snapshots: BTreeMap::new(),
            audit_log: Vec::new(),
        })
    }

    pub fn len(&self) -> usize {
        self.bindings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bindings.is_empty()
    }

    pub fn get_binding(&self, binding_id: u64) -> Option<&MidiBinding> {
        self.bindings.get(&binding_id)
    }

    pub fn audit_log(&self) -> &[AuditEntry] {
        &self.audit_log
    }

    pub fn snapshots(&self) -> &BTreeMap<u64, RegistrySnapshot> {
        &self.snapshots
    }

    pub fn create_snapshot(&mut self) -> u64 {
        let id = self.next_snapshot_id;
        self.next_snapshot_id = self.next_snapshot_id.saturating_add(1);
        let snap = RegistrySnapshot {
            snapshot_id: id,
            revision: self.next_revision,
            bindings: self.bindings.clone(),
        };
        self.snapshots.insert(id, snap);
        while self.snapshots.len() > self.config.max_snapshots {
            if let Some(oldest_id) = self.snapshots.keys().next().copied() {
                self.snapshots.remove(&oldest_id);
            } else {
                break;
            }
        }
        id
    }

    pub fn restore_snapshot(&mut self, snapshot_id: u64) -> Result<(), MidiLearnError> {
        let snap = self
            .snapshots
            .get(&snapshot_id)
            .cloned()
            .ok_or(MidiLearnError::SnapshotNotFound(snapshot_id))?;
        self.bindings = snap.bindings;
        self.next_revision = self.next_revision.saturating_add(1);
        self.record_audit("恢复注册表快照", snapshot_id, BTreeSet::new());
        Ok(())
    }

    pub fn detect_conflicts_for(&self, candidate: &MidiBinding) -> Vec<BindingConflict> {
        let mut conflicts = Vec::new();
        if let Some(cc) = candidate.source.control.reserved_system_cc()
            && !self.config.allow_reserved_system_cc
        {
            conflicts.push(BindingConflict {
                kind: ConflictKind::ReservedSystemCc,
                existing_binding_id: 0,
                incoming_binding_id: candidate.binding_id,
                detail: format!("MIDI CC {cc} 属于系统保留控制器"),
            });
        }
        for existing in self.bindings.values() {
            if !existing.enabled || existing.binding_id == candidate.binding_id {
                continue;
            }
            if existing.target.target_tuple() == candidate.target.target_tuple() {
                conflicts.push(BindingConflict {
                    kind: ConflictKind::TargetAlreadyBound,
                    existing_binding_id: existing.binding_id,
                    incoming_binding_id: candidate.binding_id,
                    detail: format!(
                        "目标参数 {} 已绑定到记录 {}",
                        existing.target.param_name, existing.binding_id
                    ),
                });
            }
            let device_overlap = existing.source.device.overlaps(&candidate.source.device);
            let channel_overlap = existing.source.channel.overlaps(candidate.source.channel);
            let control_overlap = existing.source.control.overlaps(candidate.source.control);
            if !(device_overlap && channel_overlap && control_overlap) {
                continue;
            }
            let kind = if existing
                .source
                .control
                .overlaps_fourteen_bit(candidate.source.control)
            {
                ConflictKind::Cc14BitOverlap
            } else if existing.source.device != candidate.source.device {
                ConflictKind::DeviceWildcardOverlap
            } else if existing.source.channel != candidate.source.channel {
                ConflictKind::OmniChannelOverlap
            } else {
                ConflictKind::ExactSourceCollision
            };
            conflicts.push(BindingConflict {
                kind,
                existing_binding_id: existing.binding_id,
                incoming_binding_id: candidate.binding_id,
                detail: kind.description_zh().to_string(),
            });
        }
        conflicts
    }

    pub fn register_binding(
        &mut self,
        mut candidate: MidiBinding,
    ) -> Result<ArbitrationOutcome, MidiLearnError> {
        candidate.validate()?;
        if let Some(cc) = candidate.source.control.reserved_system_cc()
            && !self.config.allow_reserved_system_cc
        {
            return Err(MidiLearnError::ReservedSystemCc(cc));
        }
        let assigned_id = if candidate.binding_id == 0 {
            let id = self.next_binding_id;
            self.next_binding_id = self.next_binding_id.saturating_add(1);
            id
        } else {
            self.next_binding_id = self
                .next_binding_id
                .max(candidate.binding_id.saturating_add(1));
            candidate.binding_id
        };
        candidate.binding_id = assigned_id;
        let conflicts = self.detect_conflicts_for(&candidate);
        let source_conflicts: Vec<BindingConflict> = conflicts
            .iter()
            .filter(|c| {
                !matches!(
                    c.kind,
                    ConflictKind::TargetAlreadyBound | ConflictKind::ReservedSystemCc
                )
            })
            .cloned()
            .collect();
        let target_conflicts: Vec<BindingConflict> = conflicts
            .iter()
            .filter(|c| c.kind == ConflictKind::TargetAlreadyBound)
            .cloned()
            .collect();

        if !target_conflicts.is_empty() && !self.config.allow_multi_source_per_target {
            if matches!(self.config.policy, ConflictResolutionPolicy::RejectNew) {
                let first = &target_conflicts[0];
                return Err(MidiLearnError::ConflictRejected {
                    existing_binding_id: first.existing_binding_id,
                    reason: first.detail.clone(),
                });
            }
        }

        let mut displaced_ids = BTreeSet::new();
        let mut shared_with_ids = BTreeSet::new();

        if !source_conflicts.is_empty() {
            match self.config.policy {
                ConflictResolutionPolicy::RejectNew => {
                    let first = &source_conflicts[0];
                    return Err(MidiLearnError::ConflictRejected {
                        existing_binding_id: first.existing_binding_id,
                        reason: first.detail.clone(),
                    });
                }
                ConflictResolutionPolicy::OverwriteExisting => {
                    let _ = self.create_snapshot();
                    for conflict in &source_conflicts {
                        displaced_ids.insert(conflict.existing_binding_id);
                    }
                    if !self.config.allow_multi_source_per_target {
                        for conflict in &target_conflicts {
                            displaced_ids.insert(conflict.existing_binding_id);
                        }
                    }
                }
                ConflictResolutionPolicy::AllowSharedMultiTarget => {
                    let distinct_existing: BTreeSet<u64> = source_conflicts
                        .iter()
                        .map(|c| c.existing_binding_id)
                        .collect();
                    if distinct_existing.len().saturating_add(1)
                        > self.config.max_targets_per_source
                    {
                        return Err(MidiLearnError::TargetLimitExceeded {
                            max_targets: self.config.max_targets_per_source,
                        });
                    }
                    shared_with_ids = distinct_existing;
                }
                ConflictResolutionPolicy::ScopePriorityOverride {
                    prefer_newest_on_tie,
                } => {
                    let mut kept_ids = BTreeSet::new();
                    for conflict in &source_conflicts {
                        if let Some(existing) = self.bindings.get(&conflict.existing_binding_id) {
                            let new_key = (candidate.scope.specificity_rank(), candidate.priority);
                            let old_key = (existing.scope.specificity_rank(), existing.priority);
                            let new_wins = if new_key == old_key {
                                prefer_newest_on_tie
                            } else {
                                new_key > old_key
                            };
                            if new_wins {
                                displaced_ids.insert(existing.binding_id);
                            } else {
                                kept_ids.insert(existing.binding_id);
                            }
                        }
                    }
                    if !kept_ids.is_empty() {
                        self.record_audit(
                            "仲裁保留既有高优先级绑定",
                            assigned_id,
                            kept_ids.clone(),
                        );
                        return Ok(ArbitrationOutcome::KeptExisting {
                            kept_binding_ids: kept_ids,
                            conflicts,
                        });
                    }
                    if !displaced_ids.is_empty() {
                        let _ = self.create_snapshot();
                    }
                }
            }
        } else if !target_conflicts.is_empty()
            && !self.config.allow_multi_source_per_target
            && matches!(
                self.config.policy,
                ConflictResolutionPolicy::OverwriteExisting
                    | ConflictResolutionPolicy::ScopePriorityOverride { .. }
            )
        {
            let _ = self.create_snapshot();
            for conflict in &target_conflicts {
                displaced_ids.insert(conflict.existing_binding_id);
            }
        }

        for id in &displaced_ids {
            self.bindings.remove(id);
        }

        candidate.revision = self.next_revision;
        self.next_revision = self.next_revision.saturating_add(1);
        self.bindings.insert(assigned_id, candidate);
        self.record_audit("注册 MIDI 绑定", assigned_id, displaced_ids.clone());

        Ok(ArbitrationOutcome::Registered {
            binding_id: assigned_id,
            displaced_ids,
            shared_with_ids,
            conflicts,
        })
    }

    pub fn remove_binding(&mut self, binding_id: u64) -> Result<MidiBinding, MidiLearnError> {
        let removed = self
            .bindings
            .remove(&binding_id)
            .ok_or(MidiLearnError::BindingNotFound(binding_id))?;
        self.next_revision = self.next_revision.saturating_add(1);
        self.record_audit("移除 MIDI 绑定", binding_id, BTreeSet::new());
        Ok(removed)
    }

    pub fn clear_plugin_bindings(&mut self, plugin_id: u64) -> BTreeSet<u64> {
        let to_remove: BTreeSet<u64> = self
            .bindings
            .iter()
            .filter(|(_, b)| b.target.plugin_id == plugin_id)
            .map(|(id, _)| *id)
            .collect();
        for id in &to_remove {
            self.bindings.remove(id);
        }
        if !to_remove.is_empty() {
            self.next_revision = self.next_revision.saturating_add(1);
            self.record_audit("清理插件 MIDI 绑定", plugin_id, to_remove.clone());
        }
        to_remove
    }

    pub fn evaluate_event(
        &self,
        event: &IncomingMidiEvent,
        active_track_id: Option<u64>,
        focused_plugin_id: Option<u64>,
    ) -> Result<Vec<ParameterUpdate>, MidiLearnError> {
        event.validate()?;
        let mut updates = Vec::new();
        for binding in self.bindings.values() {
            if !binding.enabled {
                continue;
            }
            if !binding
                .source
                .matches_event(&event.device_id, event.channel, event.control)
            {
                continue;
            }
            if !binding
                .scope
                .is_active(&binding.target, active_track_id, focused_plugin_id)
            {
                continue;
            }
            let normalized_value = binding.range.map_value(event.value_norm, binding.curve)?;
            updates.push(ParameterUpdate {
                binding_id: binding.binding_id,
                track_id: binding.target.track_id,
                plugin_id: binding.target.plugin_id,
                param_id: binding.target.param_id,
                normalized_value,
                scope: binding.scope,
                pickup_mode: binding.pickup_mode,
            });
        }
        updates.sort_by_key(|u| (std::cmp::Reverse(u.scope.specificity_rank()), u.binding_id));
        Ok(updates)
    }

    pub fn fnv1a_fingerprint(&self) -> String {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let feed_byte = |h: &mut u64, b: u8| {
            *h ^= u64::from(b);
            *h = h.wrapping_mul(0x0100_0000_01b3);
        };
        let feed_u64 = |h: &mut u64, v: u64| {
            for b in v.to_le_bytes() {
                feed_byte(h, b);
            }
        };
        for binding in self.bindings.values() {
            feed_u64(&mut hash, binding.binding_id);
            feed_u64(&mut hash, binding.target.track_id);
            feed_u64(&mut hash, binding.target.plugin_id);
            feed_u64(&mut hash, binding.target.param_id);
            feed_byte(&mut hash, binding.scope.specificity_rank());
            feed_u64(&mut hash, u64::from(binding.priority));
            feed_byte(&mut hash, u8::from(binding.enabled));
            match &binding.source.device {
                MidiDeviceFilter::AnyDevice => feed_byte(&mut hash, 0),
                MidiDeviceFilter::DeviceId(id) => {
                    feed_byte(&mut hash, 1);
                    for b in id.as_bytes() {
                        feed_byte(&mut hash, *b);
                    }
                }
            }
            match binding.source.channel {
                MidiChannelFilter::Omni => feed_byte(&mut hash, 0xff),
                MidiChannelFilter::Channel(ch) => feed_byte(&mut hash, ch),
            }
            match binding.source.control {
                MidiControlKind::Cc(cc) => {
                    feed_byte(&mut hash, 1);
                    feed_byte(&mut hash, cc);
                }
                MidiControlKind::Cc14Bit { msb, lsb } => {
                    feed_byte(&mut hash, 2);
                    feed_byte(&mut hash, msb);
                    feed_byte(&mut hash, lsb);
                }
                MidiControlKind::PitchBend => feed_byte(&mut hash, 3),
                MidiControlKind::ChannelPressure => feed_byte(&mut hash, 4),
                MidiControlKind::NoteToggle(note) => {
                    feed_byte(&mut hash, 5);
                    feed_byte(&mut hash, note);
                }
            }
        }
        format!("midi-learn-v1:{hash:016x}")
    }

    fn record_audit(&mut self, action: &str, binding_id: u64, affected_ids: BTreeSet<u64>) {
        let seq = self.next_audit_seq;
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        self.audit_log.push(AuditEntry {
            sequence: seq,
            action: action.to_string(),
            binding_id,
            affected_ids,
        });
    }
}

#[cfg(test)]
mod tests;
