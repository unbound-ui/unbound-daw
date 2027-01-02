use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_CUE_GAIN_DB: f64 = -96.0;
const MAX_CUE_GAIN_DB: f64 = 12.0;
const MIN_TALKBACK_GAIN_DB: f64 = -60.0;
const MAX_TALKBACK_GAIN_DB: f64 = 24.0;
const MIN_DIM_ATTENUATION_DB: f64 = -60.0;
const MAX_DIM_ATTENUATION_DB: f64 = 0.0;
const MIN_LATCH_THRESHOLD_MS: u32 = 80;
const MAX_LATCH_THRESHOLD_MS: u32 = 2000;
const MUTE_FLOOR_DB: f64 = -90.0;

#[derive(Debug, Clone, PartialEq)]
pub enum MatrixError {
    NonFiniteFloat {
        field: String,
    },
    InvalidGainDb {
        label: String,
        value_db: f64,
        min_db: f64,
        max_db: f64,
    },
    InvalidDimAttenuationDb {
        value_db: f64,
        min_db: f64,
        max_db: f64,
    },
    InvalidTalkbackGainDb {
        value_db: f64,
        min_db: f64,
        max_db: f64,
    },
    InvalidLatchThresholdMs {
        value_ms: u32,
        min_ms: u32,
        max_ms: u32,
    },
    EmptyTargetBusName {
        cue: CueBusId,
    },
    DuplicateTargetBus {
        cue: CueBusId,
        target: String,
    },
    TargetBusNotFound {
        cue: CueBusId,
        target: String,
    },
    TalkbackBlockedByRecordInterlock {
        reason: String,
    },
    SpeakerUnavailable {
        speaker: SpeakerSet,
    },
    SpeakerSwitchConflict {
        requested: SpeakerSet,
        current: SpeakerSet,
        reason: String,
    },
    MonoFoldConflict {
        speaker: SpeakerSet,
        mode: MonitorMode,
        reason: String,
    },
    MissingCueBus {
        cue: CueBusId,
    },
}

impl fmt::Display for MatrixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteFloat { field } => {
                write!(f, "字段 {} 必须是有限浮点数", field)
            }
            Self::InvalidGainDb {
                label,
                value_db,
                min_db,
                max_db,
            } => {
                write!(
                    f,
                    "{} 增益 {:.2} dB 超出允许范围 [{:.2}, {:.2}] dB",
                    label, value_db, min_db, max_db
                )
            }
            Self::InvalidDimAttenuationDb {
                value_db,
                min_db,
                max_db,
            } => {
                write!(
                    f,
                    "监听压低衰减量 {:.2} dB 超出允许范围 [{:.2}, {:.2}] dB",
                    value_db, min_db, max_db
                )
            }
            Self::InvalidTalkbackGainDb {
                value_db,
                min_db,
                max_db,
            } => {
                write!(
                    f,
                    "对讲麦克风增益 {:.2} dB 超出允许范围 [{:.2}, {:.2}] dB",
                    value_db, min_db, max_db
                )
            }
            Self::InvalidLatchThresholdMs {
                value_ms,
                min_ms,
                max_ms,
            } => {
                write!(
                    f,
                    "对讲锁定阈值 {} ms 超出允许范围 [{}, {}] ms",
                    value_ms, min_ms, max_ms
                )
            }
            Self::EmptyTargetBusName { cue } => {
                write!(f, "{} 的目标输出总线名称不能为空", cue)
            }
            Self::DuplicateTargetBus { cue, target } => {
                write!(f, "{} 已存在重复目标输出总线 {}", cue, target)
            }
            Self::TargetBusNotFound { cue, target } => {
                write!(f, "{} 中未找到目标输出总线 {}", cue, target)
            }
            Self::TalkbackBlockedByRecordInterlock { reason } => {
                write!(f, "录音防啸叫互锁阻止启用对讲：{}", reason)
            }
            Self::SpeakerUnavailable { speaker } => {
                write!(f, "音箱组 {} 未在可用音箱列表中启用", speaker)
            }
            Self::SpeakerSwitchConflict {
                requested,
                current,
                reason,
            } => {
                write!(
                    f,
                    "无法从音箱组 {} 切换至 {}：{}",
                    current, requested, reason
                )
            }
            Self::MonoFoldConflict {
                speaker,
                mode,
                reason,
            } => {
                write!(
                    f,
                    "音箱组 {} 与监听模式 {} 存在互斥冲突：{}",
                    speaker, mode, reason
                )
            }
            Self::MissingCueBus { cue } => {
                write!(f, "路由矩阵缺少必需的监听总线 {}", cue)
            }
        }
    }
}

impl Error for MatrixError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CueBusId {
    A,
    B,
    C,
    D,
}

impl CueBusId {
    pub fn all() -> [Self; 4] {
        [Self::A, Self::B, Self::C, Self::D]
    }

    pub fn index(self) -> usize {
        match self {
            Self::A => 0,
            Self::B => 1,
            Self::C => 2,
            Self::D => 3,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::A => "Cue A",
            Self::B => "Cue B",
            Self::C => "Cue C",
            Self::D => "Cue D",
        }
    }
}

impl fmt::Display for CueBusId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TalkbackMode {
    Momentary,
    Latching,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TalkbackState {
    Idle,
    MomentaryActive,
    LatchedActive,
    RecordAutoMuted,
}

impl TalkbackState {
    pub fn is_active(self) -> bool {
        matches!(self, Self::MomentaryActive | Self::LatchedActive)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TalkbackTrigger {
    Press,
    Release,
    ToggleLatch,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransportState {
    Stopped,
    Playing,
    Recording,
    RecordPaused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpeakerSet {
    MainA,
    AltB,
    NearfieldC,
    MonoReference,
}

impl fmt::Display for SpeakerSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::MainA => "主监听 A",
            Self::AltB => "交替音箱 B",
            Self::NearfieldC => "近场监听 C",
            Self::MonoReference => "单声道参考音箱",
        };
        f.write_str(name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MonitorMode {
    StereoNormal,
    MonoSum,
    MonoLeft,
    MonoRight,
}

impl MonitorMode {
    pub fn is_mono_fold(self) -> bool {
        matches!(self, Self::MonoSum | Self::MonoLeft | Self::MonoRight)
    }
}

impl fmt::Display for MonitorMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::StereoNormal => "立体声正常监听",
            Self::MonoSum => "单声道折叠合声",
            Self::MonoLeft => "单声道左声道监听",
            Self::MonoRight => "单声道右声道监听",
        };
        f.write_str(name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DimReason {
    None,
    ManualDim,
    RecordSlateDim,
    TalkbackActive,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueSendRoute {
    pub cue: CueBusId,
    pub enabled: bool,
    pub send_gain_db: f64,
    pub pre_fader: bool,
    pub talkback_receive: bool,
    pub dim_on_talkback: bool,
    pub target_outputs: BTreeSet<String>,
}

impl CueSendRoute {
    pub fn new(cue: CueBusId, target_output: &str) -> Result<Self, MatrixError> {
        let trimmed = target_output.trim();
        if trimmed.is_empty() {
            return Err(MatrixError::EmptyTargetBusName { cue });
        }
        let mut target_outputs = BTreeSet::new();
        target_outputs.insert(trimmed.to_string());
        Ok(Self {
            cue,
            enabled: true,
            send_gain_db: 0.0,
            pre_fader: true,
            talkback_receive: true,
            dim_on_talkback: true,
            target_outputs,
        })
    }

    pub fn validate(&self) -> Result<(), MatrixError> {
        validate_finite("cue_send_gain_db", self.send_gain_db)?;
        if !(MIN_CUE_GAIN_DB..=MAX_CUE_GAIN_DB).contains(&self.send_gain_db) {
            return Err(MatrixError::InvalidGainDb {
                label: self.cue.label().to_string(),
                value_db: self.send_gain_db,
                min_db: MIN_CUE_GAIN_DB,
                max_db: MAX_CUE_GAIN_DB,
            });
        }
        for name in &self.target_outputs {
            if name.trim().is_empty() {
                return Err(MatrixError::EmptyTargetBusName { cue: self.cue });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DimAttenuationConfig {
    pub enabled: bool,
    pub attenuation_db: f64,
    pub cue_dim_db: f64,
    pub apply_to_control_room: bool,
    pub apply_to_cue_on_talkback: bool,
}

impl Default for DimAttenuationConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            attenuation_db: -20.0,
            cue_dim_db: -12.0,
            apply_to_control_room: true,
            apply_to_cue_on_talkback: true,
        }
    }
}

impl DimAttenuationConfig {
    pub fn validate(&self) -> Result<(), MatrixError> {
        validate_finite("dim_attenuation_db", self.attenuation_db)?;
        if !(MIN_DIM_ATTENUATION_DB..=MAX_DIM_ATTENUATION_DB).contains(&self.attenuation_db) {
            return Err(MatrixError::InvalidDimAttenuationDb {
                value_db: self.attenuation_db,
                min_db: MIN_DIM_ATTENUATION_DB,
                max_db: MAX_DIM_ATTENUATION_DB,
            });
        }
        validate_finite("cue_dim_db", self.cue_dim_db)?;
        if !(MIN_DIM_ATTENUATION_DB..=MAX_DIM_ATTENUATION_DB).contains(&self.cue_dim_db) {
            return Err(MatrixError::InvalidDimAttenuationDb {
                value_db: self.cue_dim_db,
                min_db: MIN_DIM_ATTENUATION_DB,
                max_db: MAX_DIM_ATTENUATION_DB,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TalkbackConfig {
    pub mode: TalkbackMode,
    pub mic_gain_db: f64,
    pub latch_hold_threshold_ms: u32,
    pub auto_mute_on_record: bool,
    pub allow_manual_override_in_record: bool,
    pub auto_dim_control_room: bool,
    pub targets: BTreeSet<CueBusId>,
}

impl Default for TalkbackConfig {
    fn default() -> Self {
        let mut targets = BTreeSet::new();
        targets.insert(CueBusId::A);
        targets.insert(CueBusId::B);
        targets.insert(CueBusId::C);
        targets.insert(CueBusId::D);
        Self {
            mode: TalkbackMode::Momentary,
            mic_gain_db: 0.0,
            latch_hold_threshold_ms: 250,
            auto_mute_on_record: true,
            allow_manual_override_in_record: false,
            auto_dim_control_room: true,
            targets,
        }
    }
}

impl TalkbackConfig {
    pub fn validate(&self) -> Result<(), MatrixError> {
        validate_finite("talkback_mic_gain_db", self.mic_gain_db)?;
        if !(MIN_TALKBACK_GAIN_DB..=MAX_TALKBACK_GAIN_DB).contains(&self.mic_gain_db) {
            return Err(MatrixError::InvalidTalkbackGainDb {
                value_db: self.mic_gain_db,
                min_db: MIN_TALKBACK_GAIN_DB,
                max_db: MAX_TALKBACK_GAIN_DB,
            });
        }
        if !(MIN_LATCH_THRESHOLD_MS..=MAX_LATCH_THRESHOLD_MS)
            .contains(&self.latch_hold_threshold_ms)
        {
            return Err(MatrixError::InvalidLatchThresholdMs {
                value_ms: self.latch_hold_threshold_ms,
                min_ms: MIN_LATCH_THRESHOLD_MS,
                max_ms: MAX_LATCH_THRESHOLD_MS,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerSwitchConfig {
    pub active_speaker: SpeakerSet,
    pub available_speakers: BTreeSet<SpeakerSet>,
    pub monitor_mode: MonitorMode,
    pub exclusive_alt_switching: bool,
    pub disallow_mono_on_alt_b: bool,
    pub dim_preserved_on_switch: bool,
}

impl Default for SpeakerSwitchConfig {
    fn default() -> Self {
        let mut available_speakers = BTreeSet::new();
        available_speakers.insert(SpeakerSet::MainA);
        available_speakers.insert(SpeakerSet::AltB);
        available_speakers.insert(SpeakerSet::NearfieldC);
        available_speakers.insert(SpeakerSet::MonoReference);
        Self {
            active_speaker: SpeakerSet::MainA,
            available_speakers,
            monitor_mode: MonitorMode::StereoNormal,
            exclusive_alt_switching: true,
            disallow_mono_on_alt_b: true,
            dim_preserved_on_switch: true,
        }
    }
}

impl SpeakerSwitchConfig {
    pub fn validate(&self) -> Result<(), MatrixError> {
        if !self.available_speakers.contains(&self.active_speaker) {
            return Err(MatrixError::SpeakerUnavailable {
                speaker: self.active_speaker,
            });
        }
        if self.disallow_mono_on_alt_b
            && self.active_speaker == SpeakerSet::AltB
            && self.monitor_mode.is_mono_fold()
        {
            return Err(MatrixError::MonoFoldConflict {
                speaker: self.active_speaker,
                mode: self.monitor_mode,
                reason: "交替音箱 B 已配置为禁止单声道折叠监听".to_string(),
            });
        }
        if self.active_speaker == SpeakerSet::MonoReference
            && self.monitor_mode == MonitorMode::StereoNormal
        {
            return Err(MatrixError::MonoFoldConflict {
                speaker: self.active_speaker,
                mode: self.monitor_mode,
                reason: "单声道参考音箱必须配合单声道折叠模式使用".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueEffectiveOutput {
    pub cue: CueBusId,
    pub active: bool,
    pub program_gain_db: f64,
    pub program_gain_linear: f64,
    pub talkback_fed: bool,
    pub talkback_gain_db: f64,
    pub talkback_gain_linear: f64,
    pub dimmed: bool,
    pub target_outputs: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixSnapshot {
    pub talkback_state: TalkbackState,
    pub transport: TransportState,
    pub control_room_dim_active: bool,
    pub control_room_dim_reason: DimReason,
    pub control_room_gain_db: f64,
    pub control_room_gain_linear: f64,
    pub active_speaker: SpeakerSet,
    pub monitor_mode: MonitorMode,
    pub mono_fold_applied: bool,
    pub record_interlock_engaged: bool,
    pub cue_outputs: BTreeMap<CueBusId, CueEffectiveOutput>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TalkbackDimMatrix {
    pub talkback: TalkbackConfig,
    pub dim: DimAttenuationConfig,
    pub cues: BTreeMap<CueBusId, CueSendRoute>,
    pub speakers: SpeakerSwitchConfig,
    pub transport: TransportState,
    pub talkback_state: TalkbackState,
    pub manual_dim_active: bool,
    pub slate_active: bool,
}

impl TalkbackDimMatrix {
    pub fn default_studio() -> Result<Self, MatrixError> {
        let mut cues = BTreeMap::new();
        let default_targets = [
            (CueBusId::A, "HP-Out-1-2"),
            (CueBusId::B, "HP-Out-3-4"),
            (CueBusId::C, "HP-Out-5-6"),
            (CueBusId::D, "HP-Out-7-8"),
        ];
        for (cue, target) in default_targets {
            cues.insert(cue, CueSendRoute::new(cue, target)?);
        }
        let matrix = Self {
            talkback: TalkbackConfig::default(),
            dim: DimAttenuationConfig::default(),
            cues,
            speakers: SpeakerSwitchConfig::default(),
            transport: TransportState::Stopped,
            talkback_state: TalkbackState::Idle,
            manual_dim_active: false,
            slate_active: false,
        };
        matrix.validate()?;
        Ok(matrix)
    }

    pub fn validate(&self) -> Result<(), MatrixError> {
        self.talkback.validate()?;
        self.dim.validate()?;
        self.speakers.validate()?;
        for cue in CueBusId::all() {
            let route = self
                .cues
                .get(&cue)
                .ok_or(MatrixError::MissingCueBus { cue })?;
            route.validate()?;
        }
        Ok(())
    }

    pub fn set_talkback_mode(&mut self, mode: TalkbackMode) {
        if self.talkback.mode != mode {
            self.talkback.mode = mode;
            if self.talkback_state.is_active() {
                self.talkback_state = TalkbackState::Idle;
            }
        }
    }

    pub fn is_record_interlock_engaged(&self) -> bool {
        self.transport == TransportState::Recording
            && self.talkback.auto_mute_on_record
            && !self.talkback.allow_manual_override_in_record
    }

    pub fn set_transport(&mut self, state: TransportState) {
        let previous = self.transport;
        self.transport = state;
        if state == TransportState::Recording
            && self.talkback.auto_mute_on_record
            && !self.talkback.allow_manual_override_in_record
        {
            if self.talkback_state.is_active() {
                self.talkback_state = TalkbackState::RecordAutoMuted;
            }
        } else if previous == TransportState::Recording
            && state != TransportState::Recording
            && self.talkback_state == TalkbackState::RecordAutoMuted
        {
            self.talkback_state = TalkbackState::Idle;
        }
    }

    pub fn apply_talkback_trigger(
        &mut self,
        trigger: TalkbackTrigger,
        hold_duration_ms: u32,
    ) -> Result<TalkbackState, MatrixError> {
        match trigger {
            TalkbackTrigger::Cancel => {
                self.talkback_state = TalkbackState::Idle;
                return Ok(self.talkback_state);
            }
            TalkbackTrigger::Release => {
                if self.talkback_state == TalkbackState::MomentaryActive {
                    self.talkback_state = TalkbackState::Idle;
                }
                return Ok(self.talkback_state);
            }
            TalkbackTrigger::Press | TalkbackTrigger::ToggleLatch => {}
        }

        if self.is_record_interlock_engaged() {
            self.talkback_state = TalkbackState::RecordAutoMuted;
            return Err(MatrixError::TalkbackBlockedByRecordInterlock {
                reason: "当前处于录音走带状态且已开启自动静音防啸叫保护".to_string(),
            });
        }

        let next = match (self.talkback.mode, trigger) {
            (TalkbackMode::Momentary, TalkbackTrigger::Press) => TalkbackState::MomentaryActive,
            (TalkbackMode::Momentary, TalkbackTrigger::ToggleLatch) => {
                if self.talkback_state == TalkbackState::LatchedActive {
                    TalkbackState::Idle
                } else {
                    TalkbackState::LatchedActive
                }
            }
            (TalkbackMode::Latching, TalkbackTrigger::Press) => {
                if hold_duration_ms >= self.talkback.latch_hold_threshold_ms {
                    TalkbackState::MomentaryActive
                } else if self.talkback_state == TalkbackState::LatchedActive {
                    TalkbackState::Idle
                } else {
                    TalkbackState::LatchedActive
                }
            }
            (TalkbackMode::Latching, TalkbackTrigger::ToggleLatch) => {
                if self.talkback_state == TalkbackState::LatchedActive {
                    TalkbackState::Idle
                } else {
                    TalkbackState::LatchedActive
                }
            }
            (_, TalkbackTrigger::Release) | (_, TalkbackTrigger::Cancel) => TalkbackState::Idle,
        };
        self.talkback_state = next;
        Ok(self.talkback_state)
    }

    pub fn set_manual_dim(&mut self, active: bool) {
        self.manual_dim_active = active;
    }

    pub fn set_slate_active(&mut self, active: bool) {
        self.slate_active = active;
    }

    pub fn set_cue_send_gain(&mut self, cue: CueBusId, gain_db: f64) -> Result<(), MatrixError> {
        validate_finite("cue_send_gain_db", gain_db)?;
        if !(MIN_CUE_GAIN_DB..=MAX_CUE_GAIN_DB).contains(&gain_db) {
            return Err(MatrixError::InvalidGainDb {
                label: cue.label().to_string(),
                value_db: gain_db,
                min_db: MIN_CUE_GAIN_DB,
                max_db: MAX_CUE_GAIN_DB,
            });
        }
        let route = self
            .cues
            .get_mut(&cue)
            .ok_or(MatrixError::MissingCueBus { cue })?;
        route.send_gain_db = gain_db;
        Ok(())
    }

    pub fn set_cue_enabled(&mut self, cue: CueBusId, enabled: bool) -> Result<(), MatrixError> {
        let route = self
            .cues
            .get_mut(&cue)
            .ok_or(MatrixError::MissingCueBus { cue })?;
        route.enabled = enabled;
        Ok(())
    }

    pub fn set_cue_talkback_receive(
        &mut self,
        cue: CueBusId,
        receive: bool,
    ) -> Result<(), MatrixError> {
        let route = self
            .cues
            .get_mut(&cue)
            .ok_or(MatrixError::MissingCueBus { cue })?;
        route.talkback_receive = receive;
        Ok(())
    }

    pub fn add_cue_target(&mut self, cue: CueBusId, target: &str) -> Result<(), MatrixError> {
        let trimmed = target.trim();
        if trimmed.is_empty() {
            return Err(MatrixError::EmptyTargetBusName { cue });
        }
        let route = self
            .cues
            .get_mut(&cue)
            .ok_or(MatrixError::MissingCueBus { cue })?;
        if !route.target_outputs.insert(trimmed.to_string()) {
            return Err(MatrixError::DuplicateTargetBus {
                cue,
                target: trimmed.to_string(),
            });
        }
        Ok(())
    }

    pub fn remove_cue_target(&mut self, cue: CueBusId, target: &str) -> Result<(), MatrixError> {
        let trimmed = target.trim();
        let route = self
            .cues
            .get_mut(&cue)
            .ok_or(MatrixError::MissingCueBus { cue })?;
        if !route.target_outputs.remove(trimmed) {
            return Err(MatrixError::TargetBusNotFound {
                cue,
                target: trimmed.to_string(),
            });
        }
        Ok(())
    }

    pub fn switch_speaker(&mut self, target: SpeakerSet) -> Result<(), MatrixError> {
        if !self.speakers.available_speakers.contains(&target) {
            return Err(MatrixError::SpeakerUnavailable { speaker: target });
        }
        if self.speakers.exclusive_alt_switching
            && target == self.speakers.active_speaker
            && target != SpeakerSet::MainA
        {
            return Err(MatrixError::SpeakerSwitchConflict {
                requested: target,
                current: self.speakers.active_speaker,
                reason: "当前已处于该交替音箱组，互斥切换不允许重复激活".to_string(),
            });
        }
        if self.speakers.disallow_mono_on_alt_b
            && target == SpeakerSet::AltB
            && self.speakers.monitor_mode.is_mono_fold()
        {
            return Err(MatrixError::MonoFoldConflict {
                speaker: target,
                mode: self.speakers.monitor_mode,
                reason: "请先切换回立体声正常监听再启用交替音箱 B".to_string(),
            });
        }
        if target == SpeakerSet::MonoReference {
            self.speakers.monitor_mode = MonitorMode::MonoSum;
        } else if self.speakers.active_speaker == SpeakerSet::MonoReference
            && self.speakers.monitor_mode == MonitorMode::MonoSum
        {
            self.speakers.monitor_mode = MonitorMode::StereoNormal;
        }
        self.speakers.active_speaker = target;
        if !self.speakers.dim_preserved_on_switch {
            self.manual_dim_active = false;
        }
        Ok(())
    }

    pub fn set_monitor_mode(&mut self, mode: MonitorMode) -> Result<(), MatrixError> {
        if self.speakers.disallow_mono_on_alt_b
            && self.speakers.active_speaker == SpeakerSet::AltB
            && mode.is_mono_fold()
        {
            return Err(MatrixError::MonoFoldConflict {
                speaker: self.speakers.active_speaker,
                mode,
                reason: "交替音箱 B 禁止与单声道折叠模式同时启用".to_string(),
            });
        }
        if self.speakers.active_speaker == SpeakerSet::MonoReference
            && mode == MonitorMode::StereoNormal
        {
            return Err(MatrixError::MonoFoldConflict {
                speaker: self.speakers.active_speaker,
                mode,
                reason: "单声道参考音箱不支持立体声正常监听模式".to_string(),
            });
        }
        self.speakers.monitor_mode = mode;
        Ok(())
    }

    pub fn active_dim_reason(&self) -> DimReason {
        if !self.dim.enabled {
            return DimReason::None;
        }
        if self.talkback_state.is_active() && self.talkback.auto_dim_control_room {
            DimReason::TalkbackActive
        } else if self.slate_active {
            DimReason::RecordSlateDim
        } else if self.manual_dim_active {
            DimReason::ManualDim
        } else {
            DimReason::None
        }
    }

    pub fn evaluate_snapshot(&self) -> Result<MatrixSnapshot, MatrixError> {
        self.validate()?;
        let dim_reason = self.active_dim_reason();
        let control_room_dim_active =
            self.dim.apply_to_control_room && !matches!(dim_reason, DimReason::None);
        let control_room_gain_db = if control_room_dim_active {
            self.dim.attenuation_db
        } else {
            0.0
        };
        let control_room_gain_linear = db_to_linear(control_room_gain_db);
        let talkback_live = self.talkback_state.is_active();
        let mut cue_outputs = BTreeMap::new();

        for cue in CueBusId::all() {
            let route = self
                .cues
                .get(&cue)
                .ok_or(MatrixError::MissingCueBus { cue })?;
            let talkback_fed = talkback_live
                && route.enabled
                && route.talkback_receive
                && self.talkback.targets.contains(&cue);
            let dimmed = talkback_fed
                && self.dim.enabled
                && self.dim.apply_to_cue_on_talkback
                && route.dim_on_talkback;
            let program_gain_db = if !route.enabled {
                MIN_CUE_GAIN_DB
            } else if dimmed {
                (route.send_gain_db + self.dim.cue_dim_db).clamp(MIN_CUE_GAIN_DB, MAX_CUE_GAIN_DB)
            } else {
                route.send_gain_db
            };
            let talkback_gain_db = if talkback_fed {
                self.talkback.mic_gain_db
            } else {
                MIN_CUE_GAIN_DB
            };
            cue_outputs.insert(
                cue,
                CueEffectiveOutput {
                    cue,
                    active: route.enabled,
                    program_gain_db,
                    program_gain_linear: db_to_linear(program_gain_db),
                    talkback_fed,
                    talkback_gain_db,
                    talkback_gain_linear: db_to_linear(talkback_gain_db),
                    dimmed,
                    target_outputs: route.target_outputs.clone(),
                },
            );
        }

        Ok(MatrixSnapshot {
            talkback_state: self.talkback_state,
            transport: self.transport,
            control_room_dim_active,
            control_room_dim_reason: dim_reason,
            control_room_gain_db,
            control_room_gain_linear,
            active_speaker: self.speakers.active_speaker,
            monitor_mode: self.speakers.monitor_mode,
            mono_fold_applied: self.speakers.monitor_mode.is_mono_fold(),
            record_interlock_engaged: self.is_record_interlock_engaged(),
            cue_outputs,
        })
    }

    pub fn routing_table(&self) -> BTreeMap<CueBusId, BTreeSet<String>> {
        let mut table = BTreeMap::new();
        for (cue, route) in &self.cues {
            if route.enabled {
                table.insert(*cue, route.target_outputs.clone());
            }
        }
        table
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= MUTE_FLOOR_DB {
        0.0
    } else {
        10.0_f64.powf(db / 20.0)
    }
}

fn validate_finite(field: &str, value: f64) -> Result<(), MatrixError> {
    if !value.is_finite() {
        return Err(MatrixError::NonFiniteFloat {
            field: field.to_string(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
