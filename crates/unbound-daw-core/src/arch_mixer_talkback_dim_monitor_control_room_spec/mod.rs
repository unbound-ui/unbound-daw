use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TalkbackMode {
    Momentary,
    Latching,
    AutoOffOnRecord,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpeakerSetId {
    MainA,
    NearfieldB,
    SmallCubeC,
}

impl SpeakerSetId {
    pub fn display_label(self) -> &'static str {
        match self {
            Self::MainA => "A",
            Self::NearfieldB => "B",
            Self::SmallCubeC => "C",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MonitorCheckMode {
    Stereo,
    Mono,
    Diff,
    LeftOnly,
    RightOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TalkbackEvent {
    Activated,
    DeactivatedManual,
    DeactivatedMomentaryRelease,
    DeactivatedAutoOffOnRecord,
    DeactivatedForced,
    BlockedDuringRecord,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControlRoomError {
    InvalidDbRange {
        field: &'static str,
        min_db: i32,
        max_db: i32,
    },
    InvalidFadeTimeMs,
    InvalidSpeakerConfig {
        speaker: SpeakerSetId,
        reason: &'static str,
    },
    SpeakerNotConfigured(SpeakerSetId),
    SpeakerDisabled(SpeakerSetId),
    DuplicateSpeakerOutput {
        output_id: String,
    },
    EmptyCueBusId,
    EmptyCueBusOutput {
        bus_id: String,
    },
    CueBusNotFound(String),
    TalkbackInputChannelEmpty,
    TalkbackBlockedDuringRecord,
    FeedbackLoopDetected {
        bus_id: String,
        output_id: String,
        reason: &'static str,
    },
    DirectControlRoomLoopback {
        output_id: String,
    },
    AcousticFeedbackRisk {
        bus_id: String,
    },
    ReferenceLufsNotFinite,
    TargetLufsNotFinite,
    LoudnessTrimOutOfRange,
    NonFiniteSample,
    InvalidChannelCount,
}

impl fmt::Display for ControlRoomError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDbRange {
                field,
                min_db,
                max_db,
            } => write!(
                f,
                "参数 {field} 的分贝值无效，必须在 [{min_db}, {max_db}] dB 范围内且为有限数值"
            ),
            Self::InvalidFadeTimeMs => {
                write!(
                    f,
                    "Dim 平滑过渡时间无效，必须在 [0, 500] 毫秒范围内且为有限数值"
                )
            }
            Self::InvalidSpeakerConfig { speaker, reason } => {
                write!(
                    f,
                    "监听音箱组 {} 配置无效：{reason}",
                    speaker.display_label()
                )
            }
            Self::SpeakerNotConfigured(speaker) => {
                write!(f, "未注册监听音箱组 {}", speaker.display_label())
            }
            Self::SpeakerDisabled(speaker) => {
                write!(
                    f,
                    "监听音箱组 {} 处于禁用状态，无法切换",
                    speaker.display_label()
                )
            }
            Self::DuplicateSpeakerOutput { output_id } => {
                write!(f, "物理输出通道 {output_id} 被多组监听音箱重复占用")
            }
            Self::EmptyCueBusId => write!(f, "Cue 耳机母线标识不能为空"),
            Self::EmptyCueBusOutput { bus_id } => {
                write!(f, "Cue 耳机母线 {bus_id} 未指定物理输出通道")
            }
            Self::CueBusNotFound(bus_id) => write!(f, "未找到指定的 Cue 耳机母线：{bus_id}"),
            Self::TalkbackInputChannelEmpty => write!(f, "对讲麦克风物理输入通道标识不能为空"),
            Self::TalkbackBlockedDuringRecord => {
                write!(f, "当前处于录音自动关闭模式且正在录音，禁止开启对讲")
            }
            Self::FeedbackLoopDetected {
                bus_id,
                output_id,
                reason,
            } => write!(
                f,
                "检测到对讲啸叫环路（Cue 母线 {bus_id}，输出 {output_id}）：{reason}"
            ),
            Self::DirectControlRoomLoopback { output_id } => {
                write!(
                    f,
                    "控制室主监听输出 {output_id} 与对讲输入通道相同，存在直连啸叫环路"
                )
            }
            Self::AcousticFeedbackRisk { bus_id } => {
                write!(
                    f,
                    "Cue 母线 {bus_id} 与控制室共享声学空间且存在开放麦克风，未启用自动 Dim 保护"
                )
            }
            Self::ReferenceLufsNotFinite => write!(f, "参考监听音箱的实测响度 LUFS 必须为有限数值"),
            Self::TargetLufsNotFinite => write!(f, "目标监听音箱的实测响度 LUFS 必须为有限数值"),
            Self::LoudnessTrimOutOfRange => {
                write!(f, "计算得到的响度齐平微调超出合法范围 [-24, 12] dB")
            }
            Self::NonFiniteSample => write!(f, "监听采样值包含非有限浮点数（NaN 或 Inf）"),
            Self::InvalidChannelCount => write!(f, "监听音箱组物理输出通道数必须为 1 至 2 个"),
        }
    }
}

impl Error for ControlRoomError {}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerSetSpec {
    pub id: SpeakerSetId,
    pub name: String,
    pub physical_outputs: Vec<String>,
    pub loudness_trim_db: f64,
    pub enabled: bool,
    pub measured_lufs: Option<f64>,
}

impl SpeakerSetSpec {
    pub fn new(
        id: SpeakerSetId,
        name: String,
        physical_outputs: Vec<String>,
        loudness_trim_db: f64,
    ) -> Result<Self, ControlRoomError> {
        let spec = Self {
            id,
            name,
            physical_outputs,
            loudness_trim_db,
            enabled: true,
            measured_lufs: None,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), ControlRoomError> {
        if self.name.trim().is_empty() {
            return Err(ControlRoomError::InvalidSpeakerConfig {
                speaker: self.id,
                reason: "音箱组名称不能为空",
            });
        }
        if self.physical_outputs.is_empty() || self.physical_outputs.len() > 2 {
            return Err(ControlRoomError::InvalidChannelCount);
        }
        let mut seen = BTreeSet::new();
        for ch in &self.physical_outputs {
            let trimmed = ch.trim();
            if trimmed.is_empty() {
                return Err(ControlRoomError::InvalidSpeakerConfig {
                    speaker: self.id,
                    reason: "物理输出通道标识不能为空",
                });
            }
            if !seen.insert(trimmed) {
                return Err(ControlRoomError::InvalidSpeakerConfig {
                    speaker: self.id,
                    reason: "组内存在重复的物理输出通道",
                });
            }
        }
        validate_db("响度齐平微调", self.loudness_trim_db, -24.0, 12.0)?;
        if let Some(lufs) = self.measured_lufs
            && !lufs.is_finite()
        {
            return Err(ControlRoomError::ReferenceLufsNotFinite);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueBusConfig {
    pub id: String,
    pub name: String,
    pub physical_output_id: String,
    pub talkback_inject_enabled: bool,
    pub talkback_level_db: f64,
    pub shares_control_room_acoustic_space: bool,
    pub has_open_mic_feed: bool,
    pub feeds_back_to_talkback: bool,
}

impl CueBusConfig {
    pub fn validate(&self) -> Result<(), ControlRoomError> {
        if self.id.trim().is_empty() {
            return Err(ControlRoomError::EmptyCueBusId);
        }
        if self.physical_output_id.trim().is_empty() {
            return Err(ControlRoomError::EmptyCueBusOutput {
                bus_id: self.id.clone(),
            });
        }
        validate_db("Cue 对讲电平", self.talkback_level_db, -60.0, 12.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueTalkbackInjection {
    pub bus_id: String,
    pub injected: bool,
    pub level_db: f64,
    pub gain_linear: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ControlRoomSnapshot {
    pub talkback_mode: TalkbackMode,
    pub talkback_active: bool,
    pub is_recording: bool,
    pub manual_dim_active: bool,
    pub auto_dim_active: bool,
    pub effective_dim_active: bool,
    pub effective_dim_db: f64,
    pub master_mute: bool,
    pub master_level_db: f64,
    pub active_speaker: SpeakerSetId,
    pub speaker_loudness_trim_db: f64,
    pub total_monitor_gain_db: f64,
    pub total_monitor_gain_linear: f64,
    pub check_mode: MonitorCheckMode,
    pub cue_injections: BTreeMap<String, CueTalkbackInjection>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ControlRoomConfig {
    pub talkback_input_channel_id: String,
    pub talkback_mode: TalkbackMode,
    pub dim_attenuation_db: f64,
    pub dim_fade_ms: f64,
    pub auto_dim_on_talkback: bool,
    pub master_level_db: f64,
    pub allow_shared_speaker_outputs: bool,
}

impl ControlRoomConfig {
    pub fn validate(&self) -> Result<(), ControlRoomError> {
        if self.talkback_input_channel_id.trim().is_empty() {
            return Err(ControlRoomError::TalkbackInputChannelEmpty);
        }
        validate_db("Dim 衰减", self.dim_attenuation_db, -60.0, 0.0)?;
        if !self.dim_fade_ms.is_finite() || self.dim_fade_ms < 0.0 || self.dim_fade_ms > 500.0 {
            return Err(ControlRoomError::InvalidFadeTimeMs);
        }
        validate_db("主监听电平", self.master_level_db, -90.0, 12.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct ControlRoomController {
    config: ControlRoomConfig,
    speakers: BTreeMap<SpeakerSetId, SpeakerSetSpec>,
    cue_buses: BTreeMap<String, CueBusConfig>,
    active_speaker: SpeakerSetId,
    talkback_active: bool,
    is_recording: bool,
    manual_dim_active: bool,
    master_mute: bool,
    check_mode: MonitorCheckMode,
    event_log: Vec<TalkbackEvent>,
}

impl ControlRoomController {
    pub fn new(
        config: ControlRoomConfig,
        speaker_list: Vec<SpeakerSetSpec>,
        cue_bus_list: Vec<CueBusConfig>,
        initial_speaker: SpeakerSetId,
    ) -> Result<Self, ControlRoomError> {
        config.validate()?;

        let mut speakers = BTreeMap::new();
        let mut used_outputs = BTreeSet::new();
        for spec in speaker_list {
            spec.validate()?;
            for out in &spec.physical_outputs {
                let normalized = out.trim();
                if normalized == config.talkback_input_channel_id.trim() {
                    return Err(ControlRoomError::DirectControlRoomLoopback {
                        output_id: normalized.to_string(),
                    });
                }
                if !config.allow_shared_speaker_outputs
                    && !used_outputs.insert(normalized.to_string())
                {
                    return Err(ControlRoomError::DuplicateSpeakerOutput {
                        output_id: normalized.to_string(),
                    });
                }
            }
            speakers.insert(spec.id, spec);
        }

        let initial_spec = speakers
            .get(&initial_speaker)
            .ok_or(ControlRoomError::SpeakerNotConfigured(initial_speaker))?;
        if !initial_spec.enabled {
            return Err(ControlRoomError::SpeakerDisabled(initial_speaker));
        }

        let mut cue_buses = BTreeMap::new();
        for bus in cue_bus_list {
            bus.validate()?;
            check_cue_feedback_loop(&config, &bus)?;
            cue_buses.insert(bus.id.clone(), bus);
        }

        Ok(Self {
            config,
            speakers,
            cue_buses,
            active_speaker: initial_speaker,
            talkback_active: false,
            is_recording: false,
            manual_dim_active: false,
            master_mute: false,
            check_mode: MonitorCheckMode::Stereo,
            event_log: Vec::new(),
        })
    }

    pub fn config(&self) -> &ControlRoomConfig {
        &self.config
    }

    pub fn active_speaker(&self) -> SpeakerSetId {
        self.active_speaker
    }

    pub fn talkback_active(&self) -> bool {
        self.talkback_active
    }

    pub fn is_recording(&self) -> bool {
        self.is_recording
    }

    pub fn check_mode(&self) -> MonitorCheckMode {
        self.check_mode
    }

    pub fn event_log(&self) -> &[TalkbackEvent] {
        &self.event_log
    }

    pub fn clear_event_log(&mut self) {
        self.event_log.clear();
    }

    pub fn set_talkback_mode(&mut self, mode: TalkbackMode) {
        self.config.talkback_mode = mode;
        if mode == TalkbackMode::AutoOffOnRecord && self.is_recording && self.talkback_active {
            self.talkback_active = false;
            self.event_log
                .push(TalkbackEvent::DeactivatedAutoOffOnRecord);
        }
    }

    pub fn set_recording(&mut self, recording: bool) {
        self.is_recording = recording;
        if recording
            && self.config.talkback_mode == TalkbackMode::AutoOffOnRecord
            && self.talkback_active
        {
            self.talkback_active = false;
            self.event_log
                .push(TalkbackEvent::DeactivatedAutoOffOnRecord);
        }
    }

    pub fn press_talkback(&mut self) -> Result<bool, ControlRoomError> {
        if self.config.talkback_mode == TalkbackMode::AutoOffOnRecord && self.is_recording {
            self.event_log.push(TalkbackEvent::BlockedDuringRecord);
            return Err(ControlRoomError::TalkbackBlockedDuringRecord);
        }

        match self.config.talkback_mode {
            TalkbackMode::Momentary => {
                self.talkback_active = true;
                self.event_log.push(TalkbackEvent::Activated);
            }
            TalkbackMode::Latching | TalkbackMode::AutoOffOnRecord => {
                if self.talkback_active {
                    self.talkback_active = false;
                    self.event_log.push(TalkbackEvent::DeactivatedManual);
                } else {
                    self.talkback_active = true;
                    self.event_log.push(TalkbackEvent::Activated);
                }
            }
        }
        Ok(self.talkback_active)
    }

    pub fn release_talkback(&mut self) -> bool {
        if self.config.talkback_mode == TalkbackMode::Momentary && self.talkback_active {
            self.talkback_active = false;
            self.event_log
                .push(TalkbackEvent::DeactivatedMomentaryRelease);
        }
        self.talkback_active
    }

    pub fn force_talkback_off(&mut self) {
        if self.talkback_active {
            self.talkback_active = false;
            self.event_log.push(TalkbackEvent::DeactivatedForced);
        }
    }

    pub fn set_manual_dim(&mut self, enabled: bool) {
        self.manual_dim_active = enabled;
    }

    pub fn set_master_mute(&mut self, muted: bool) {
        self.master_mute = muted;
    }

    pub fn set_master_level_db(&mut self, level_db: f64) -> Result<(), ControlRoomError> {
        validate_db("主监听电平", level_db, -90.0, 12.0)?;
        self.config.master_level_db = level_db;
        Ok(())
    }

    pub fn set_dim_attenuation_db(&mut self, dim_db: f64) -> Result<(), ControlRoomError> {
        validate_db("Dim 衰减", dim_db, -60.0, 0.0)?;
        self.config.dim_attenuation_db = dim_db;
        Ok(())
    }

    pub fn set_check_mode(&mut self, mode: MonitorCheckMode) {
        self.check_mode = mode;
    }

    pub fn select_speaker(&mut self, speaker: SpeakerSetId) -> Result<(), ControlRoomError> {
        let spec = self
            .speakers
            .get(&speaker)
            .ok_or(ControlRoomError::SpeakerNotConfigured(speaker))?;
        if !spec.enabled {
            return Err(ControlRoomError::SpeakerDisabled(speaker));
        }
        self.active_speaker = speaker;
        Ok(())
    }

    pub fn set_speaker_loudness_trim_db(
        &mut self,
        speaker: SpeakerSetId,
        trim_db: f64,
    ) -> Result<(), ControlRoomError> {
        validate_db("响度齐平微调", trim_db, -24.0, 12.0)?;
        let spec = self
            .speakers
            .get_mut(&speaker)
            .ok_or(ControlRoomError::SpeakerNotConfigured(speaker))?;
        spec.loudness_trim_db = trim_db;
        Ok(())
    }

    pub fn align_speaker_loudness_to(
        &mut self,
        target: SpeakerSetId,
        target_lufs: f64,
        reference_lufs: f64,
    ) -> Result<f64, ControlRoomError> {
        let trim_db = compute_loudness_trim_db(target_lufs, reference_lufs)?;
        self.set_speaker_loudness_trim_db(target, trim_db)?;
        if let Some(spec) = self.speakers.get_mut(&target) {
            spec.measured_lufs = Some(target_lufs);
        }
        Ok(trim_db)
    }

    pub fn set_cue_talkback_inject(
        &mut self,
        bus_id: &str,
        enabled: bool,
    ) -> Result<(), ControlRoomError> {
        let bus = self
            .cue_buses
            .get_mut(bus_id)
            .ok_or_else(|| ControlRoomError::CueBusNotFound(bus_id.to_string()))?;
        let mut candidate = bus.clone();
        candidate.talkback_inject_enabled = enabled;
        check_cue_feedback_loop(&self.config, &candidate)?;
        bus.talkback_inject_enabled = enabled;
        Ok(())
    }

    pub fn validate_all_cue_routes(&self) -> Result<(), ControlRoomError> {
        for bus in self.cue_buses.values() {
            bus.validate()?;
            check_cue_feedback_loop(&self.config, bus)?;
        }
        Ok(())
    }

    pub fn snapshot(&self) -> ControlRoomSnapshot {
        let auto_dim_active = self.talkback_active && self.config.auto_dim_on_talkback;
        let effective_dim_active = self.manual_dim_active || auto_dim_active;
        let effective_dim_db = if effective_dim_active {
            self.config.dim_attenuation_db
        } else {
            0.0
        };
        let speaker_loudness_trim_db = self
            .speakers
            .get(&self.active_speaker)
            .map(|s| s.loudness_trim_db)
            .unwrap_or(0.0);
        let total_monitor_gain_db =
            self.config.master_level_db + speaker_loudness_trim_db + effective_dim_db;
        let total_monitor_gain_linear = if self.master_mute {
            0.0
        } else {
            db_to_linear(total_monitor_gain_db)
        };

        let mut cue_injections = BTreeMap::new();
        for (bus_id, bus) in &self.cue_buses {
            let injected = self.talkback_active && bus.talkback_inject_enabled;
            let gain_linear = if injected {
                db_to_linear(bus.talkback_level_db)
            } else {
                0.0
            };
            cue_injections.insert(
                bus_id.clone(),
                CueTalkbackInjection {
                    bus_id: bus_id.clone(),
                    injected,
                    level_db: bus.talkback_level_db,
                    gain_linear,
                },
            );
        }

        ControlRoomSnapshot {
            talkback_mode: self.config.talkback_mode,
            talkback_active: self.talkback_active,
            is_recording: self.is_recording,
            manual_dim_active: self.manual_dim_active,
            auto_dim_active,
            effective_dim_active,
            effective_dim_db,
            master_mute: self.master_mute,
            master_level_db: self.config.master_level_db,
            active_speaker: self.active_speaker,
            speaker_loudness_trim_db,
            total_monitor_gain_db,
            total_monitor_gain_linear,
            check_mode: self.check_mode,
            cue_injections,
        }
    }

    pub fn process_monitor_sample(
        &self,
        left: f64,
        right: f64,
    ) -> Result<(f64, f64), ControlRoomError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(ControlRoomError::NonFiniteSample);
        }
        let (ml, mr) = apply_monitor_check(self.check_mode, left, right);
        let gain = self.snapshot().total_monitor_gain_linear;
        Ok((ml * gain, mr * gain))
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

pub fn compute_loudness_trim_db(
    target_lufs: f64,
    reference_lufs: f64,
) -> Result<f64, ControlRoomError> {
    if !reference_lufs.is_finite() {
        return Err(ControlRoomError::ReferenceLufsNotFinite);
    }
    if !target_lufs.is_finite() {
        return Err(ControlRoomError::TargetLufsNotFinite);
    }
    let trim_db = reference_lufs - target_lufs;
    if !(-24.0..=12.0).contains(&trim_db) {
        return Err(ControlRoomError::LoudnessTrimOutOfRange);
    }
    Ok(trim_db)
}

pub fn apply_monitor_check(mode: MonitorCheckMode, left: f64, right: f64) -> (f64, f64) {
    match mode {
        MonitorCheckMode::Stereo => (left, right),
        MonitorCheckMode::Mono => {
            let mid = (left + right) * 0.5;
            (mid, mid)
        }
        MonitorCheckMode::Diff => {
            let side = (left - right) * 0.5;
            (side, side)
        }
        MonitorCheckMode::LeftOnly => (left, left),
        MonitorCheckMode::RightOnly => (right, right),
    }
}

fn validate_db(
    field: &'static str,
    value: f64,
    min_db: f64,
    max_db: f64,
) -> Result<(), ControlRoomError> {
    if !value.is_finite() || value < min_db || value > max_db {
        return Err(ControlRoomError::InvalidDbRange {
            field,
            min_db: min_db as i32,
            max_db: max_db as i32,
        });
    }
    Ok(())
}

fn check_cue_feedback_loop(
    config: &ControlRoomConfig,
    bus: &CueBusConfig,
) -> Result<(), ControlRoomError> {
    if !bus.talkback_inject_enabled {
        return Ok(());
    }
    let input_ch = config.talkback_input_channel_id.trim();
    let out_ch = bus.physical_output_id.trim();
    if out_ch == input_ch {
        return Err(ControlRoomError::FeedbackLoopDetected {
            bus_id: bus.id.clone(),
            output_id: out_ch.to_string(),
            reason: "Cue 母线输出与对讲麦克风输入占用同一物理通道",
        });
    }
    if bus.feeds_back_to_talkback {
        return Err(ControlRoomError::FeedbackLoopDetected {
            bus_id: bus.id.clone(),
            output_id: out_ch.to_string(),
            reason: "Cue 母线信号被路由回对讲输入形成闭环",
        });
    }
    if bus.shares_control_room_acoustic_space
        && bus.has_open_mic_feed
        && !config.auto_dim_on_talkback
    {
        return Err(ControlRoomError::AcousticFeedbackRisk {
            bus_id: bus.id.clone(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
