use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_DIM_DB: f64 = -60.0;
const MAX_DIM_DB: f64 = -3.0;
const MIN_MONO_COMP_DB: f64 = -6.0;
const MAX_MONO_COMP_DB: f64 = 0.0;
const MIN_MASTER_DB: f64 = -120.0;
const MAX_CEILING_DB: f64 = 24.0;
const MIN_REF_DB: f64 = -40.0;
const MAX_REF_DB: f64 = 0.0;
const MIN_TRIM_DB: f64 = -24.0;
const MAX_TRIM_DB: f64 = 12.0;
const MIN_TALKBACK_GAIN_DB: f64 = -24.0;
const MAX_TALKBACK_GAIN_DB: f64 = 18.0;
const MIN_DUCK_DB: f64 = -48.0;
const MAX_DUCK_DB: f64 = 0.0;
const DEFAULT_DIM_DB: f64 = -20.0;
const DEFAULT_TB_DIM_DB: f64 = -24.0;
const DEFAULT_MONO_COMP_DB: f64 = -3.0;
const DEFAULT_MAX_OUTPUT_GAIN_DB: f64 = 12.0;
const DEFAULT_REF_LEVEL_DB: f64 = -18.0;
const DEFAULT_MAX_CUE_TARGETS: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum MonitorSource {
    MainMix,
    ExternalStereo(String),
    CueMonitor(String),
    SoloBus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MonoFoldMode {
    Stereo,
    SumMono,
    LeftOnly,
    RightOnly,
    MidOnly,
    SideOnly,
    PhaseInvertRight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DimTrigger {
    Manual,
    TalkbackAuto,
    ExternalGpio,
    CalibrationOverride,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TalkbackMode {
    Off,
    Momentary,
    Latching,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RoutingPriority {
    NormalMonitor,
    MonoFold,
    ManualDim,
    TalkbackAutoDim,
    CalibrationDim,
    EmergencyMute,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ControlRoomError {
    EmptyIdentifier {
        field: &'static str,
    },
    DuplicateIdentifier {
        field: &'static str,
        id: String,
    },
    UnknownCueBus {
        id: String,
    },
    UnknownSpeaker {
        id: String,
    },
    NonFiniteValue {
        field: &'static str,
        value: f64,
    },
    OutOfRangeDb {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    ExceedsMaxCueTargets {
        count: usize,
        max: usize,
    },
    ZeroMaxCueTargets,
    GainExceedsCeiling {
        effective_db: f64,
        ceiling_db: f64,
    },
}

impl fmt::Display for ControlRoomError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "字段“{field}”的标识符不能为空")
            }
            Self::DuplicateIdentifier { field, id } => {
                write!(f, "字段“{field}”存在重复标识符：{id}")
            }
            Self::UnknownCueBus { id } => {
                write!(f, "未注册的监听返送总线：{id}")
            }
            Self::UnknownSpeaker { id } => {
                write!(f, "未注册的监听扬声器输出：{id}")
            }
            Self::NonFiniteValue { field, value } => {
                write!(f, "字段“{field}”必须是有限数值，当前为：{value}")
            }
            Self::OutOfRangeDb {
                field,
                value,
                min,
                max,
            } => {
                write!(
                    f,
                    "字段“{field}”的电平值 {value:.2} dB 超出允许范围 [{min:.2}, {max:.2}] dB"
                )
            }
            Self::ExceedsMaxCueTargets { count, max } => {
                write!(f, "对讲目标总线数量 {count} 超过上限 {max}")
            }
            Self::ZeroMaxCueTargets => {
                write!(f, "最大对讲目标总线数量必须大于 0")
            }
            Self::GainExceedsCeiling {
                effective_db,
                ceiling_db,
            } => {
                write!(
                    f,
                    "有效监听增益 {effective_db:.2} dB 超过安全上限 {ceiling_db:.2} dB"
                )
            }
        }
    }
}

impl Error for ControlRoomError {}

#[derive(Debug, Clone, PartialEq)]
pub struct ControlRoomConfig {
    pub default_dim_attenuation_db: f64,
    pub talkback_dim_attenuation_db: f64,
    pub external_gpio_dim_db: f64,
    pub calibration_dim_db: f64,
    pub mono_sum_compensation_db: f64,
    pub max_output_gain_db: f64,
    pub reference_level_db: f64,
    pub talkback_auto_dim_enabled: bool,
    pub allow_slate_during_playback: bool,
    pub max_cue_targets: usize,
}

impl Default for ControlRoomConfig {
    fn default() -> Self {
        Self {
            default_dim_attenuation_db: DEFAULT_DIM_DB,
            talkback_dim_attenuation_db: DEFAULT_TB_DIM_DB,
            external_gpio_dim_db: DEFAULT_DIM_DB,
            calibration_dim_db: DEFAULT_REF_LEVEL_DB,
            mono_sum_compensation_db: DEFAULT_MONO_COMP_DB,
            max_output_gain_db: DEFAULT_MAX_OUTPUT_GAIN_DB,
            reference_level_db: DEFAULT_REF_LEVEL_DB,
            talkback_auto_dim_enabled: true,
            allow_slate_during_playback: false,
            max_cue_targets: DEFAULT_MAX_CUE_TARGETS,
        }
    }
}

impl ControlRoomConfig {
    pub fn validate(&self) -> Result<(), ControlRoomError> {
        check_db_range(
            "default_dim_attenuation_db",
            self.default_dim_attenuation_db,
            MIN_DIM_DB,
            MAX_DIM_DB,
        )?;
        check_db_range(
            "talkback_dim_attenuation_db",
            self.talkback_dim_attenuation_db,
            MIN_DIM_DB,
            MAX_DIM_DB,
        )?;
        check_db_range(
            "external_gpio_dim_db",
            self.external_gpio_dim_db,
            MIN_DIM_DB,
            MAX_DIM_DB,
        )?;
        check_db_range(
            "calibration_dim_db",
            self.calibration_dim_db,
            MIN_DIM_DB,
            MAX_DIM_DB,
        )?;
        check_db_range(
            "mono_sum_compensation_db",
            self.mono_sum_compensation_db,
            MIN_MONO_COMP_DB,
            MAX_MONO_COMP_DB,
        )?;
        check_db_range(
            "max_output_gain_db",
            self.max_output_gain_db,
            0.0,
            MAX_CEILING_DB,
        )?;
        check_db_range(
            "reference_level_db",
            self.reference_level_db,
            MIN_REF_DB,
            MAX_REF_DB,
        )?;
        if self.max_cue_targets == 0 {
            return Err(ControlRoomError::ZeroMaxCueTargets);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueBusConfig {
    pub id: String,
    pub label: String,
    pub talkback_receive_enabled: bool,
    pub talkback_duck_db: f64,
}

impl CueBusConfig {
    pub fn validate(&self) -> Result<(), ControlRoomError> {
        check_non_empty("cue_bus.id", &self.id)?;
        check_non_empty("cue_bus.label", &self.label)?;
        check_db_range(
            "cue_bus.talkback_duck_db",
            self.talkback_duck_db,
            MIN_DUCK_DB,
            MAX_DUCK_DB,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerOutputState {
    pub id: String,
    pub label: String,
    pub calibrated_trim_db: f64,
    pub muted: bool,
    pub polarity_inverted: bool,
    pub active: bool,
}

impl SpeakerOutputState {
    pub fn validate(&self) -> Result<(), ControlRoomError> {
        check_non_empty("speaker.id", &self.id)?;
        check_non_empty("speaker.label", &self.label)?;
        check_db_range(
            "speaker.calibrated_trim_db",
            self.calibrated_trim_db,
            MIN_TRIM_DB,
            MAX_TRIM_DB,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TalkbackState {
    pub mode: TalkbackMode,
    pub mic_gain_db: f64,
    pub targets: BTreeSet<String>,
    pub slate_enabled: bool,
    pub transport_recording: bool,
    pub transport_playing: bool,
}

impl Default for TalkbackState {
    fn default() -> Self {
        Self {
            mode: TalkbackMode::Off,
            mic_gain_db: 0.0,
            targets: BTreeSet::new(),
            slate_enabled: false,
            transport_recording: false,
            transport_playing: false,
        }
    }
}

impl TalkbackState {
    pub fn is_active(&self) -> bool {
        !matches!(self.mode, TalkbackMode::Off)
    }

    pub fn validate(&self, max_targets: usize) -> Result<(), ControlRoomError> {
        check_db_range(
            "talkback.mic_gain_db",
            self.mic_gain_db,
            MIN_TALKBACK_GAIN_DB,
            MAX_TALKBACK_GAIN_DB,
        )?;
        if self.targets.len() > max_targets {
            return Err(ControlRoomError::ExceedsMaxCueTargets {
                count: self.targets.len(),
                max: max_targets,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoMatrix {
    pub ll: f64,
    pub lr: f64,
    pub rl: f64,
    pub rr: f64,
}

impl StereoMatrix {
    pub fn for_mode(mode: MonoFoldMode, mono_sum_compensation_db: f64) -> Self {
        let sum_coeff = db_to_linear(mono_sum_compensation_db);
        match mode {
            MonoFoldMode::Stereo => Self {
                ll: 1.0,
                lr: 0.0,
                rl: 0.0,
                rr: 1.0,
            },
            MonoFoldMode::SumMono => Self {
                ll: sum_coeff,
                lr: sum_coeff,
                rl: sum_coeff,
                rr: sum_coeff,
            },
            MonoFoldMode::LeftOnly => Self {
                ll: 1.0,
                lr: 0.0,
                rl: 1.0,
                rr: 0.0,
            },
            MonoFoldMode::RightOnly => Self {
                ll: 0.0,
                lr: 1.0,
                rl: 0.0,
                rr: 1.0,
            },
            MonoFoldMode::MidOnly => Self {
                ll: 0.5,
                lr: 0.5,
                rl: 0.5,
                rr: 0.5,
            },
            MonoFoldMode::SideOnly => Self {
                ll: 0.5,
                lr: -0.5,
                rl: -0.5,
                rr: 0.5,
            },
            MonoFoldMode::PhaseInvertRight => Self {
                ll: 1.0,
                lr: 0.0,
                rl: 0.0,
                rr: -1.0,
            },
        }
    }

    pub fn apply(&self, left: f64, right: f64) -> (f64, f64) {
        (
            self.ll * left + self.lr * right,
            self.rl * left + self.rr * right,
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueTalkbackRoute {
    pub bus_id: String,
    pub talkback_enabled: bool,
    pub program_duck_db: f64,
    pub program_duck_linear: f64,
    pub talkback_gain_linear: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ControlRoomRoutingDecision {
    pub priority: RoutingPriority,
    pub effective_source: MonitorSource,
    pub effective_monitor_gain_db: f64,
    pub effective_monitor_linear: f64,
    pub effective_dim_db: f64,
    pub effective_dim_active: bool,
    pub active_dim_triggers: BTreeSet<DimTrigger>,
    pub mono_matrix: StereoMatrix,
    pub speaker_gains_linear: BTreeMap<String, f64>,
    pub cue_talkback_routes: BTreeMap<String, CueTalkbackRoute>,
    pub slate_active: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ControlRoomState {
    pub config: ControlRoomConfig,
    pub active_source: MonitorSource,
    pub mono_mode: MonoFoldMode,
    pub master_volume_db: f64,
    pub master_muted: bool,
    pub dim_triggers: BTreeSet<DimTrigger>,
    pub talkback: TalkbackState,
    pub cue_buses: BTreeMap<String, CueBusConfig>,
    pub speakers: BTreeMap<String, SpeakerOutputState>,
}

impl Default for ControlRoomState {
    fn default() -> Self {
        Self {
            config: ControlRoomConfig::default(),
            active_source: MonitorSource::MainMix,
            mono_mode: MonoFoldMode::Stereo,
            master_volume_db: DEFAULT_REF_LEVEL_DB,
            master_muted: false,
            dim_triggers: BTreeSet::new(),
            talkback: TalkbackState::default(),
            cue_buses: BTreeMap::new(),
            speakers: BTreeMap::new(),
        }
    }
}

impl ControlRoomState {
    pub fn new(config: ControlRoomConfig) -> Result<Self, ControlRoomError> {
        config.validate()?;
        Ok(Self {
            master_volume_db: config.reference_level_db,
            config,
            ..Self::default()
        })
    }

    pub fn validate(&self) -> Result<(), ControlRoomError> {
        self.config.validate()?;
        check_db_range(
            "master_volume_db",
            self.master_volume_db,
            MIN_MASTER_DB,
            self.config.max_output_gain_db,
        )?;
        self.talkback.validate(self.config.max_cue_targets)?;
        for bus in self.cue_buses.values() {
            bus.validate()?;
        }
        for target_id in &self.talkback.targets {
            if !self.cue_buses.contains_key(target_id) {
                return Err(ControlRoomError::UnknownCueBus {
                    id: target_id.clone(),
                });
            }
        }
        for speaker in self.speakers.values() {
            speaker.validate()?;
        }
        if let MonitorSource::CueMonitor(cue_id) = &self.active_source
            && !self.cue_buses.contains_key(cue_id)
        {
            return Err(ControlRoomError::UnknownCueBus { id: cue_id.clone() });
        }
        if let MonitorSource::ExternalStereo(ext_id) = &self.active_source {
            check_non_empty("active_source.external_stereo", ext_id)?;
        }
        Ok(())
    }

    pub fn register_cue_bus(&mut self, bus: CueBusConfig) -> Result<(), ControlRoomError> {
        bus.validate()?;
        if self.cue_buses.contains_key(&bus.id) {
            return Err(ControlRoomError::DuplicateIdentifier {
                field: "cue_buses",
                id: bus.id,
            });
        }
        self.cue_buses.insert(bus.id.clone(), bus);
        Ok(())
    }

    pub fn register_speaker(
        &mut self,
        speaker: SpeakerOutputState,
    ) -> Result<(), ControlRoomError> {
        speaker.validate()?;
        if self.speakers.contains_key(&speaker.id) {
            return Err(ControlRoomError::DuplicateIdentifier {
                field: "speakers",
                id: speaker.id,
            });
        }
        self.speakers.insert(speaker.id.clone(), speaker);
        Ok(())
    }

    pub fn set_active_source(&mut self, source: MonitorSource) -> Result<(), ControlRoomError> {
        match &source {
            MonitorSource::CueMonitor(id) if !self.cue_buses.contains_key(id) => {
                return Err(ControlRoomError::UnknownCueBus { id: id.clone() });
            }
            MonitorSource::ExternalStereo(id) => {
                check_non_empty("active_source.external_stereo", id)?;
            }
            _ => {}
        }
        self.active_source = source;
        Ok(())
    }

    pub fn set_master_volume_db(&mut self, db: f64) -> Result<(), ControlRoomError> {
        check_db_range(
            "master_volume_db",
            db,
            MIN_MASTER_DB,
            self.config.max_output_gain_db,
        )?;
        self.master_volume_db = db;
        Ok(())
    }

    pub fn set_master_muted(&mut self, muted: bool) {
        self.master_muted = muted;
    }

    pub fn set_mono_mode(&mut self, mode: MonoFoldMode) {
        self.mono_mode = mode;
    }

    pub fn set_dim_trigger(&mut self, trigger: DimTrigger, active: bool) {
        if active {
            self.dim_triggers.insert(trigger);
        } else {
            self.dim_triggers.remove(&trigger);
        }
    }

    pub fn set_talkback_mode(&mut self, mode: TalkbackMode) {
        self.talkback.mode = mode;
    }

    pub fn set_talkback_mic_gain_db(&mut self, gain_db: f64) -> Result<(), ControlRoomError> {
        check_db_range(
            "talkback.mic_gain_db",
            gain_db,
            MIN_TALKBACK_GAIN_DB,
            MAX_TALKBACK_GAIN_DB,
        )?;
        self.talkback.mic_gain_db = gain_db;
        Ok(())
    }

    pub fn set_talkback_targets(
        &mut self,
        targets: BTreeSet<String>,
    ) -> Result<(), ControlRoomError> {
        if targets.len() > self.config.max_cue_targets {
            return Err(ControlRoomError::ExceedsMaxCueTargets {
                count: targets.len(),
                max: self.config.max_cue_targets,
            });
        }
        for id in &targets {
            if !self.cue_buses.contains_key(id) {
                return Err(ControlRoomError::UnknownCueBus { id: id.clone() });
            }
        }
        self.talkback.targets = targets;
        Ok(())
    }

    pub fn set_slate_enabled(&mut self, enabled: bool) {
        self.talkback.slate_enabled = enabled;
    }

    pub fn set_transport_state(&mut self, playing: bool, recording: bool) {
        self.talkback.transport_playing = playing;
        self.talkback.transport_recording = recording;
    }

    pub fn set_speaker_muted(&mut self, id: &str, muted: bool) -> Result<(), ControlRoomError> {
        let speaker = self
            .speakers
            .get_mut(id)
            .ok_or_else(|| ControlRoomError::UnknownSpeaker { id: id.to_string() })?;
        speaker.muted = muted;
        Ok(())
    }

    pub fn set_speaker_active(&mut self, id: &str, active: bool) -> Result<(), ControlRoomError> {
        let speaker = self
            .speakers
            .get_mut(id)
            .ok_or_else(|| ControlRoomError::UnknownSpeaker { id: id.to_string() })?;
        speaker.active = active;
        Ok(())
    }

    pub fn resolve_routing(&self) -> Result<ControlRoomRoutingDecision, ControlRoomError> {
        self.validate()?;

        let mut active_dim_triggers = self.dim_triggers.clone();
        let talkback_active = self.talkback.is_active();
        if talkback_active && self.config.talkback_auto_dim_enabled {
            active_dim_triggers.insert(DimTrigger::TalkbackAuto);
        }

        let effective_dim_active = !active_dim_triggers.is_empty();
        let effective_dim_db = if effective_dim_active {
            active_dim_triggers
                .iter()
                .map(|trigger| self.dim_db_for_trigger(*trigger))
                .fold(0.0_f64, f64::min)
        } else {
            0.0
        };

        let priority = self.resolve_priority(&active_dim_triggers);
        let mut warnings = Vec::new();

        let slate_active = if talkback_active && self.talkback.slate_enabled {
            if self.talkback.transport_playing && !self.config.allow_slate_during_playback {
                warnings.push("回放期间已阻止 Slate 对讲写入主总线".to_string());
                false
            } else {
                if self.talkback.transport_recording {
                    warnings.push("录音期间 Slate 对讲已激活，请确认录制安全".to_string());
                }
                true
            }
        } else {
            false
        };

        let effective_monitor_gain_db = if self.master_muted {
            MIN_MASTER_DB
        } else {
            self.master_volume_db + effective_dim_db
        };

        let effective_monitor_linear = if self.master_muted {
            0.0
        } else {
            db_to_linear(effective_monitor_gain_db)
        };

        let mut speaker_gains_linear = BTreeMap::new();
        for (id, speaker) in &self.speakers {
            if !speaker.active || speaker.muted || self.master_muted {
                speaker_gains_linear.insert(id.clone(), 0.0);
                continue;
            }
            let combined_db = effective_monitor_gain_db + speaker.calibrated_trim_db;
            if combined_db > self.config.max_output_gain_db {
                return Err(ControlRoomError::GainExceedsCeiling {
                    effective_db: combined_db,
                    ceiling_db: self.config.max_output_gain_db,
                });
            }
            let sign = if speaker.polarity_inverted { -1.0 } else { 1.0 };
            speaker_gains_linear.insert(id.clone(), sign * db_to_linear(combined_db));
        }

        let talkback_linear = db_to_linear(self.talkback.mic_gain_db);
        let mut cue_talkback_routes = BTreeMap::new();
        for (id, bus) in &self.cue_buses {
            let targeted = talkback_active
                && bus.talkback_receive_enabled
                && self.talkback.targets.contains(id);
            let program_duck_db = if targeted { bus.talkback_duck_db } else { 0.0 };
            cue_talkback_routes.insert(
                id.clone(),
                CueTalkbackRoute {
                    bus_id: id.clone(),
                    talkback_enabled: targeted,
                    program_duck_db,
                    program_duck_linear: db_to_linear(program_duck_db),
                    talkback_gain_linear: if targeted { talkback_linear } else { 0.0 },
                },
            );
        }

        if talkback_active && self.talkback.targets.is_empty() && !slate_active {
            warnings.push("对讲已开启但未选择任何有效的返送目标".to_string());
        }

        if !matches!(self.mono_mode, MonoFoldMode::Stereo)
            && self.active_source == MonitorSource::SoloBus
        {
            warnings.push("当前正在 Solo 总线上执行单声道核查".to_string());
        }

        let mono_matrix =
            StereoMatrix::for_mode(self.mono_mode, self.config.mono_sum_compensation_db);

        Ok(ControlRoomRoutingDecision {
            priority,
            effective_source: self.active_source.clone(),
            effective_monitor_gain_db,
            effective_monitor_linear,
            effective_dim_db,
            effective_dim_active,
            active_dim_triggers,
            mono_matrix,
            speaker_gains_linear,
            cue_talkback_routes,
            slate_active,
            warnings,
        })
    }

    pub fn apply_monitor_frame(
        &self,
        left: f64,
        right: f64,
    ) -> Result<(f64, f64), ControlRoomError> {
        if !left.is_finite() {
            return Err(ControlRoomError::NonFiniteValue {
                field: "frame.left",
                value: left,
            });
        }
        if !right.is_finite() {
            return Err(ControlRoomError::NonFiniteValue {
                field: "frame.right",
                value: right,
            });
        }
        let decision = self.resolve_routing()?;
        let (folded_l, folded_r) = decision.mono_matrix.apply(left, right);
        Ok((
            folded_l * decision.effective_monitor_linear,
            folded_r * decision.effective_monitor_linear,
        ))
    }

    fn dim_db_for_trigger(&self, trigger: DimTrigger) -> f64 {
        match trigger {
            DimTrigger::Manual => self.config.default_dim_attenuation_db,
            DimTrigger::TalkbackAuto => self.config.talkback_dim_attenuation_db,
            DimTrigger::ExternalGpio => self.config.external_gpio_dim_db,
            DimTrigger::CalibrationOverride => self.config.calibration_dim_db,
        }
    }

    fn resolve_priority(&self, active_dim_triggers: &BTreeSet<DimTrigger>) -> RoutingPriority {
        if self.master_muted {
            return RoutingPriority::EmergencyMute;
        }
        if active_dim_triggers.contains(&DimTrigger::CalibrationOverride) {
            return RoutingPriority::CalibrationDim;
        }
        if active_dim_triggers.contains(&DimTrigger::TalkbackAuto) {
            return RoutingPriority::TalkbackAutoDim;
        }
        if active_dim_triggers.contains(&DimTrigger::Manual)
            || active_dim_triggers.contains(&DimTrigger::ExternalGpio)
        {
            return RoutingPriority::ManualDim;
        }
        if !matches!(self.mono_mode, MonoFoldMode::Stereo) {
            return RoutingPriority::MonoFold;
        }
        RoutingPriority::NormalMonitor
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn check_non_empty(field: &'static str, value: &str) -> Result<(), ControlRoomError> {
    if value.trim().is_empty() {
        return Err(ControlRoomError::EmptyIdentifier { field });
    }
    Ok(())
}

fn check_db_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), ControlRoomError> {
    if !value.is_finite() {
        return Err(ControlRoomError::NonFiniteValue { field, value });
    }
    if value < min || value > max {
        return Err(ControlRoomError::OutOfRangeDb {
            field,
            value,
            min,
            max,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
