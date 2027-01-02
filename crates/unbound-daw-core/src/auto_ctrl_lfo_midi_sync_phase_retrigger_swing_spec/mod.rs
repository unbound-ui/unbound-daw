use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

fn default_min_sample_rate_hz() -> u32 {
    8_000
}

fn default_max_sample_rate_hz() -> u32 {
    384_000
}

fn default_min_bpm_x100() -> u32 {
    2_000
}

fn default_max_bpm_x100() -> u32 {
    40_000
}

fn default_min_free_mhz() -> u32 {
    10
}

fn default_max_free_mhz() -> u32 {
    100_000
}

fn default_min_swing_permille() -> u16 {
    250
}

fn default_max_swing_permille() -> u16 {
    750
}

fn default_min_duty_permille() -> u16 {
    50
}

fn default_max_duty_permille() -> u16 {
    950
}

fn default_max_smooth_ms() -> u16 {
    500
}

fn default_max_voices() -> usize {
    128
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LfoSyncSpecError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidTempoBpm {
        bpm_x100: u32,
    },
    InvalidFreeRateMhz {
        rate_mhz: u32,
    },
    InvalidSwingRatio {
        swing_permille: u16,
    },
    InvalidDutyCycle {
        duty_permille: u16,
    },
    InvalidPhaseOffset {
        phase_permille: u16,
    },
    InvalidDepth {
        depth_permille: i16,
    },
    InvalidSmoothMs {
        smooth_ms: u16,
    },
    InvalidMidiNote {
        note: u8,
    },
    InvalidMidiNoteRange {
        min_note: u8,
        max_note: u8,
    },
    InvalidMidiChannel {
        channel: u8,
    },
    InvalidMidiVelocity {
        velocity: u8,
    },
    InvalidMaxVoices {
        max_voices: usize,
    },
    NonMonotonicTimestamp {
        previous_sample: u64,
        current_sample: u64,
    },
    DuplicateProfileId {
        profile_id: String,
    },
    ProfileNotFound {
        profile_id: String,
    },
    ProfileLocked {
        profile_id: String,
    },
    EmptyProfileId,
    NonFiniteValue {
        field: &'static str,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
}

impl fmt::Display for LfoSyncSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率 {sample_rate_hz} Hz 超出有效范围（8000 至 384000 Hz）"
                )
            }
            Self::InvalidTempoBpm { bpm_x100 } => {
                write!(
                    f,
                    "速度值 {:.2} BPM 超出有效范围（20.00 至 400.00 BPM）",
                    f64::from(*bpm_x100) / 100.0
                )
            }
            Self::InvalidFreeRateMhz { rate_mhz } => {
                write!(
                    f,
                    "自由频率 {:.3} Hz 超出有效范围（0.010 至 100.000 Hz）",
                    f64::from(*rate_mhz) / 1000.0
                )
            }
            Self::InvalidSwingRatio { swing_permille } => {
                write!(
                    f,
                    "摇摆比例 {:.1}% 超出有效范围（25.0% 至 75.0%）",
                    f64::from(*swing_permille) / 10.0
                )
            }
            Self::InvalidDutyCycle { duty_permille } => {
                write!(
                    f,
                    "占空比 {:.1}% 超出有效范围（5.0% 至 95.0%）",
                    f64::from(*duty_permille) / 10.0
                )
            }
            Self::InvalidPhaseOffset { phase_permille } => {
                write!(
                    f,
                    "相位偏移 {phase_permille} 千分比超出有效范围（0 至 999）"
                )
            }
            Self::InvalidDepth { depth_permille } => {
                write!(
                    f,
                    "调制深度 {depth_permille} 千分比超出有效范围（-1000 至 1000）"
                )
            }
            Self::InvalidSmoothMs { smooth_ms } => {
                write!(f, "平滑时间 {smooth_ms} ms 超出有效范围（0 至 500 ms）")
            }
            Self::InvalidMidiNote { note } => {
                write!(f, "MIDI 音符号 {note} 超出有效范围（0 至 127）")
            }
            Self::InvalidMidiNoteRange { min_note, max_note } => {
                write!(
                    f,
                    "MIDI 音符范围无效：最低音 {min_note} 大于最高音 {max_note}"
                )
            }
            Self::InvalidMidiChannel { channel } => {
                write!(f, "MIDI 通道号 {channel} 超出有效范围（0 至 15）")
            }
            Self::InvalidMidiVelocity { velocity } => {
                write!(f, "MIDI 力度值 {velocity} 超出有效范围（0 至 127）")
            }
            Self::InvalidMaxVoices { max_voices } => {
                write!(f, "最大复音监听数 {max_voices} 超出有效范围（1 至 128）")
            }
            Self::NonMonotonicTimestamp {
                previous_sample,
                current_sample,
            } => {
                write!(
                    f,
                    "采样时间戳非单调递增：上次为 {previous_sample}，当前为 {current_sample}"
                )
            }
            Self::DuplicateProfileId { profile_id } => {
                write!(f, "调制配置标识已存在：{profile_id}")
            }
            Self::ProfileNotFound { profile_id } => {
                write!(f, "未找到指定的调制配置：{profile_id}")
            }
            Self::ProfileLocked { profile_id } => {
                write!(f, "调制配置处于锁定状态，禁止修改或删除：{profile_id}")
            }
            Self::EmptyProfileId => {
                write!(f, "调制配置标识不能为空或仅包含空白字符")
            }
            Self::NonFiniteValue { field } => {
                write!(f, "字段 {field} 包含非有限浮点值")
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "计算发生数值溢出：{context}")
            }
        }
    }
}

impl Error for LfoSyncSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    SawUp,
    SawDown,
    Square,
    SampleAndHold,
}

impl LfoWaveform {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Sine => "正弦波",
            Self::Triangle => "三角波",
            Self::SawUp => "上升锯齿波",
            Self::SawDown => "下降锯齿波",
            Self::Square => "方波",
            Self::SampleAndHold => "采样保持",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SyncDivision {
    Whole,
    HalfDotted,
    Half,
    HalfTriplet,
    QuarterDotted,
    Quarter,
    QuarterTriplet,
    EighthDotted,
    Eighth,
    EighthTriplet,
    SixteenthDotted,
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
}

impl SyncDivision {
    pub fn beats_ratio(self) -> (u32, u32) {
        match self {
            Self::Whole => (4, 1),
            Self::HalfDotted => (3, 1),
            Self::Half => (2, 1),
            Self::HalfTriplet => (4, 3),
            Self::QuarterDotted => (3, 2),
            Self::Quarter => (1, 1),
            Self::QuarterTriplet => (2, 3),
            Self::EighthDotted => (3, 4),
            Self::Eighth => (1, 2),
            Self::EighthTriplet => (1, 3),
            Self::SixteenthDotted => (3, 8),
            Self::Sixteenth => (1, 4),
            Self::SixteenthTriplet => (1, 6),
            Self::ThirtySecond => (1, 8),
        }
    }

    pub fn beats_per_cycle(self) -> f64 {
        let (num, den) = self.beats_ratio();
        f64::from(num) / f64::from(den)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Whole => "全音符 1/1",
            Self::HalfDotted => "附点二分 1/2D",
            Self::Half => "二分音符 1/2",
            Self::HalfTriplet => "二分三连音 1/2T",
            Self::QuarterDotted => "附点四分 1/4D",
            Self::Quarter => "四分音符 1/4",
            Self::QuarterTriplet => "四分三连音 1/4T",
            Self::EighthDotted => "附点八分 1/8D",
            Self::Eighth => "八分音符 1/8",
            Self::EighthTriplet => "八分三连音 1/8T",
            Self::SixteenthDotted => "附点十六分 1/16D",
            Self::Sixteenth => "十六分音符 1/16",
            Self::SixteenthTriplet => "十六分三连音 1/16T",
            Self::ThirtySecond => "三十二分音符 1/32",
        }
    }

    pub fn cycle_hz(self, bpm_x100: u32) -> Result<f64, LfoSyncSpecError> {
        if bpm_x100 < default_min_bpm_x100() || bpm_x100 > default_max_bpm_x100() {
            return Err(LfoSyncSpecError::InvalidTempoBpm { bpm_x100 });
        }
        let bpm = f64::from(bpm_x100) / 100.0;
        let beats_per_second = bpm / 60.0;
        let hz = beats_per_second / self.beats_per_cycle();
        if !hz.is_finite() || hz <= 0.0 {
            return Err(LfoSyncSpecError::NonFiniteValue {
                field: "分频周期频率",
            });
        }
        Ok(hz)
    }

    pub fn cycle_samples(
        self,
        bpm_x100: u32,
        sample_rate_hz: u32,
    ) -> Result<f64, LfoSyncSpecError> {
        validate_sample_rate(sample_rate_hz)?;
        let hz = self.cycle_hz(bpm_x100)?;
        let samples = f64::from(sample_rate_hz) / hz;
        if !samples.is_finite() || samples <= 0.0 {
            return Err(LfoSyncSpecError::NonFiniteValue {
                field: "分频周期采样数",
            });
        }
        Ok(samples)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoRateMode {
    FreeHz {
        rate_mhz: u32,
    },
    TempoSync {
        division: SyncDivision,
        bpm_x100: u32,
    },
}

impl LfoRateMode {
    pub fn validate(self) -> Result<(), LfoSyncSpecError> {
        match self {
            Self::FreeHz { rate_mhz } => {
                if rate_mhz < default_min_free_mhz() || rate_mhz > default_max_free_mhz() {
                    return Err(LfoSyncSpecError::InvalidFreeRateMhz { rate_mhz });
                }
                Ok(())
            }
            Self::TempoSync { bpm_x100, .. } => {
                if bpm_x100 < default_min_bpm_x100() || bpm_x100 > default_max_bpm_x100() {
                    return Err(LfoSyncSpecError::InvalidTempoBpm { bpm_x100 });
                }
                Ok(())
            }
        }
    }

    pub fn cycle_hz(self) -> Result<f64, LfoSyncSpecError> {
        self.validate()?;
        match self {
            Self::FreeHz { rate_mhz } => Ok(f64::from(rate_mhz) / 1000.0),
            Self::TempoSync { division, bpm_x100 } => division.cycle_hz(bpm_x100),
        }
    }

    pub fn is_tempo_sync(self) -> bool {
        matches!(self, Self::TempoSync { .. })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoPolarity {
    Bipolar,
    Unipolar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetriggerMode {
    FreeRun,
    FirstNoteOnly,
    EveryNoteOn,
    DownbeatAligned,
    PolarityAlternate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwingDutySpec {
    pub swing_permille: u16,
    pub duty_permille: u16,
}

impl SwingDutySpec {
    pub fn straight() -> Self {
        Self {
            swing_permille: 500,
            duty_permille: 500,
        }
    }

    pub fn validate(self) -> Result<(), LfoSyncSpecError> {
        if self.swing_permille < default_min_swing_permille()
            || self.swing_permille > default_max_swing_permille()
        {
            return Err(LfoSyncSpecError::InvalidSwingRatio {
                swing_permille: self.swing_permille,
            });
        }
        if self.duty_permille < default_min_duty_permille()
            || self.duty_permille > default_max_duty_permille()
        {
            return Err(LfoSyncSpecError::InvalidDutyCycle {
                duty_permille: self.duty_permille,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNoteRetriggerPolicy {
    pub mode: RetriggerMode,
    pub channel_filter: Option<u8>,
    pub min_note: u8,
    pub max_note: u8,
    pub min_velocity: u8,
    pub max_held_voices: usize,
}

impl MidiNoteRetriggerPolicy {
    pub fn default_legato() -> Self {
        Self {
            mode: RetriggerMode::FirstNoteOnly,
            channel_filter: None,
            min_note: 0,
            max_note: 127,
            min_velocity: 1,
            max_held_voices: 32,
        }
    }

    pub fn validate(self) -> Result<(), LfoSyncSpecError> {
        if let Some(ch) = self.channel_filter
            && ch > 15
        {
            return Err(LfoSyncSpecError::InvalidMidiChannel { channel: ch });
        }
        if self.min_note > 127 {
            return Err(LfoSyncSpecError::InvalidMidiNote {
                note: self.min_note,
            });
        }
        if self.max_note > 127 {
            return Err(LfoSyncSpecError::InvalidMidiNote {
                note: self.max_note,
            });
        }
        if self.min_note > self.max_note {
            return Err(LfoSyncSpecError::InvalidMidiNoteRange {
                min_note: self.min_note,
                max_note: self.max_note,
            });
        }
        if self.min_velocity > 127 {
            return Err(LfoSyncSpecError::InvalidMidiVelocity {
                velocity: self.min_velocity,
            });
        }
        if self.max_held_voices == 0 || self.max_held_voices > default_max_voices() {
            return Err(LfoSyncSpecError::InvalidMaxVoices {
                max_voices: self.max_held_voices,
            });
        }
        Ok(())
    }

    pub fn matches_note_on(
        self,
        channel: u8,
        note: u8,
        velocity: u8,
    ) -> Result<bool, LfoSyncSpecError> {
        if channel > 15 {
            return Err(LfoSyncSpecError::InvalidMidiChannel { channel });
        }
        if note > 127 {
            return Err(LfoSyncSpecError::InvalidMidiNote { note });
        }
        if velocity > 127 {
            return Err(LfoSyncSpecError::InvalidMidiVelocity { velocity });
        }
        if let Some(target_channel) = self.channel_filter
            && target_channel != channel
        {
            return Ok(false);
        }
        Ok(note >= self.min_note && note <= self.max_note && velocity >= self.min_velocity)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LfoSpecConfig {
    pub sample_rate_hz: u32,
    pub waveform: LfoWaveform,
    pub rate_mode: LfoRateMode,
    pub swing_duty: SwingDutySpec,
    pub retrigger: MidiNoteRetriggerPolicy,
    pub polarity: LfoPolarity,
    pub phase_offset_permille: u16,
    pub depth_permille: i16,
    pub smooth_ms: u16,
}

impl LfoSpecConfig {
    pub fn default_synced_quarter(sample_rate_hz: u32, bpm_x100: u32) -> Self {
        Self {
            sample_rate_hz,
            waveform: LfoWaveform::Sine,
            rate_mode: LfoRateMode::TempoSync {
                division: SyncDivision::Quarter,
                bpm_x100,
            },
            swing_duty: SwingDutySpec::straight(),
            retrigger: MidiNoteRetriggerPolicy::default_legato(),
            polarity: LfoPolarity::Bipolar,
            phase_offset_permille: 0,
            depth_permille: 1000,
            smooth_ms: 5,
        }
    }

    pub fn validate(&self) -> Result<(), LfoSyncSpecError> {
        validate_sample_rate(self.sample_rate_hz)?;
        self.rate_mode.validate()?;
        self.swing_duty.validate()?;
        self.retrigger.validate()?;
        if self.phase_offset_permille >= 1000 {
            return Err(LfoSyncSpecError::InvalidPhaseOffset {
                phase_permille: self.phase_offset_permille,
            });
        }
        if self.depth_permille < -1000 || self.depth_permille > 1000 {
            return Err(LfoSyncSpecError::InvalidDepth {
                depth_permille: self.depth_permille,
            });
        }
        if self.smooth_ms > default_max_smooth_ms() {
            return Err(LfoSyncSpecError::InvalidSmoothMs {
                smooth_ms: self.smooth_ms,
            });
        }
        Ok(())
    }

    pub fn phase_offset_01(&self) -> f64 {
        f64::from(self.phase_offset_permille) / 1000.0
    }

    pub fn depth_factor(&self) -> f64 {
        f64::from(self.depth_permille) / 1000.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LfoSampleFrame {
    pub sample_index: u64,
    pub raw_phase: f64,
    pub swung_phase: f64,
    pub waveform_value: f64,
    pub modulation_output: f64,
    pub smoothed_output: f64,
    pub wrapped_cycle: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LfoAuditEventKind {
    RetriggerApplied { channel: u8, note: u8, velocity: u8 },
    RetriggerSuppressedLegato { channel: u8, note: u8 },
    RetriggerIgnoredFilter { channel: u8, note: u8 },
    NoteReleased { channel: u8, note: u8 },
    BeatGridSynced,
    VoiceLimitClamped { dropped_note: u8 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LfoAuditEvent {
    pub sample_index: u64,
    pub kind: LfoAuditEventKind,
}

#[derive(Debug, Clone)]
pub struct LfoEngine {
    config: LfoSpecConfig,
    phase: f64,
    last_sample_index: Option<u64>,
    smoothed_output: f64,
    hold_value: f64,
    prng_state: u64,
    polarity_toggle: bool,
    held_notes: BTreeSet<(u8, u8)>,
    audit_log: Vec<LfoAuditEvent>,
}

impl LfoEngine {
    pub fn new(config: LfoSpecConfig, seed: u64) -> Result<Self, LfoSyncSpecError> {
        config.validate()?;
        let initial_phase = normalize_phase_01(config.phase_offset_01())?;
        let mut prng_state = if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        };
        let hold_value = next_bipolar_sample(&mut prng_state);
        Ok(Self {
            config,
            phase: initial_phase,
            last_sample_index: None,
            smoothed_output: 0.0,
            hold_value,
            prng_state,
            polarity_toggle: false,
            held_notes: BTreeSet::new(),
            audit_log: Vec::new(),
        })
    }

    pub fn config(&self) -> &LfoSpecConfig {
        &self.config
    }

    pub fn phase(&self) -> f64 {
        self.phase
    }

    pub fn held_note_count(&self) -> usize {
        self.held_notes.len()
    }

    pub fn audit_events(&self) -> &[LfoAuditEvent] {
        &self.audit_log
    }

    pub fn clear_audit_events(&mut self) {
        self.audit_log.clear();
    }

    pub fn set_tempo_bpm(&mut self, bpm_x100: u32) -> Result<(), LfoSyncSpecError> {
        if let LfoRateMode::TempoSync { division, .. } = self.config.rate_mode {
            let next_mode = LfoRateMode::TempoSync { division, bpm_x100 };
            next_mode.validate()?;
            self.config.rate_mode = next_mode;
        }
        Ok(())
    }

    pub fn sync_host_beat(&mut self, beat_position: f64) -> Result<(), LfoSyncSpecError> {
        if !beat_position.is_finite() {
            return Err(LfoSyncSpecError::NonFiniteValue {
                field: "宿主拍位置",
            });
        }
        if let LfoRateMode::TempoSync { division, .. } = self.config.rate_mode {
            let cycles = beat_position / division.beats_per_cycle();
            self.phase = normalize_phase_01(cycles + self.config.phase_offset_01())?;
            self.audit_log.push(LfoAuditEvent {
                sample_index: self.last_sample_index.unwrap_or_default(),
                kind: LfoAuditEventKind::BeatGridSynced,
            });
        }
        Ok(())
    }

    pub fn process_note_on(
        &mut self,
        sample_index: u64,
        channel: u8,
        note: u8,
        velocity: u8,
        host_beat: Option<f64>,
    ) -> Result<bool, LfoSyncSpecError> {
        self.check_monotonic(sample_index)?;
        if velocity == 0 {
            self.process_note_off(sample_index, channel, note)?;
            return Ok(false);
        }
        let matched = self
            .config
            .retrigger
            .matches_note_on(channel, note, velocity)?;
        if !matched {
            self.audit_log.push(LfoAuditEvent {
                sample_index,
                kind: LfoAuditEventKind::RetriggerIgnoredFilter { channel, note },
            });
            return Ok(false);
        }

        let was_empty = self.held_notes.is_empty();
        self.held_notes.insert((channel, note));
        if self.held_notes.len() > self.config.retrigger.max_held_voices
            && let Some(oldest) = self.held_notes.pop_first()
        {
            self.audit_log.push(LfoAuditEvent {
                sample_index,
                kind: LfoAuditEventKind::VoiceLimitClamped {
                    dropped_note: oldest.1,
                },
            });
        }

        let should_reset = match self.config.retrigger.mode {
            RetriggerMode::FreeRun => false,
            RetriggerMode::FirstNoteOnly => was_empty,
            RetriggerMode::EveryNoteOn => true,
            RetriggerMode::DownbeatAligned => true,
            RetriggerMode::PolarityAlternate => true,
        };

        if !should_reset {
            self.audit_log.push(LfoAuditEvent {
                sample_index,
                kind: LfoAuditEventKind::RetriggerSuppressedLegato { channel, note },
            });
            return Ok(false);
        }

        match self.config.retrigger.mode {
            RetriggerMode::DownbeatAligned => {
                let beat = host_beat.unwrap_or(0.0);
                if !beat.is_finite() {
                    return Err(LfoSyncSpecError::NonFiniteValue {
                        field: "重触发宿主拍位置",
                    });
                }
                let base_cycles = match self.config.rate_mode {
                    LfoRateMode::TempoSync { division, .. } => beat / division.beats_per_cycle(),
                    LfoRateMode::FreeHz { .. } => 0.0,
                };
                self.phase = normalize_phase_01(base_cycles + self.config.phase_offset_01())?;
            }
            RetriggerMode::PolarityAlternate => {
                let offset = if self.polarity_toggle {
                    self.config.phase_offset_01() + 0.5
                } else {
                    self.config.phase_offset_01()
                };
                self.polarity_toggle = !self.polarity_toggle;
                self.phase = normalize_phase_01(offset)?;
            }
            RetriggerMode::FirstNoteOnly | RetriggerMode::EveryNoteOn => {
                self.phase = normalize_phase_01(self.config.phase_offset_01())?;
            }
            RetriggerMode::FreeRun => {}
        }

        if self.config.waveform == LfoWaveform::SampleAndHold {
            self.hold_value = next_bipolar_sample(&mut self.prng_state);
        }

        self.audit_log.push(LfoAuditEvent {
            sample_index,
            kind: LfoAuditEventKind::RetriggerApplied {
                channel,
                note,
                velocity,
            },
        });
        Ok(true)
    }

    pub fn process_note_off(
        &mut self,
        sample_index: u64,
        channel: u8,
        note: u8,
    ) -> Result<bool, LfoSyncSpecError> {
        self.check_monotonic(sample_index)?;
        if channel > 15 {
            return Err(LfoSyncSpecError::InvalidMidiChannel { channel });
        }
        if note > 127 {
            return Err(LfoSyncSpecError::InvalidMidiNote { note });
        }
        let removed = self.held_notes.remove(&(channel, note));
        if removed {
            self.audit_log.push(LfoAuditEvent {
                sample_index,
                kind: LfoAuditEventKind::NoteReleased { channel, note },
            });
        }
        Ok(removed)
    }

    pub fn advance_to(&mut self, sample_index: u64) -> Result<LfoSampleFrame, LfoSyncSpecError> {
        self.check_monotonic(sample_index)?;
        let delta_samples = match self.last_sample_index {
            Some(prev) => {
                sample_index
                    .checked_sub(prev)
                    .ok_or(LfoSyncSpecError::ArithmeticOverflow {
                        context: "采样增量计算",
                    })?
            }
            None => 0,
        };
        self.last_sample_index = Some(sample_index);

        let hz = self.config.rate_mode.cycle_hz()?;
        let sr = f64::from(self.config.sample_rate_hz);
        let phase_inc = (delta_samples as f64) * hz / sr;
        let next_raw = self.phase + phase_inc;
        let wrapped_cycle = next_raw >= 1.0;
        self.phase = normalize_phase_01(next_raw)?;

        if wrapped_cycle && self.config.waveform == LfoWaveform::SampleAndHold {
            self.hold_value = next_bipolar_sample(&mut self.prng_state);
        }

        let swung_phase = warp_phase_with_swing(self.phase, self.config.swing_duty.swing_permille)?;
        let waveform_value = evaluate_waveform(
            self.config.waveform,
            swung_phase,
            self.config.swing_duty.duty_permille,
            self.hold_value,
        )?;
        let modulation_output = apply_polarity_and_depth(
            waveform_value,
            self.config.polarity,
            self.config.depth_factor(),
        );

        let smooth_alpha = smoothing_alpha(
            self.config.smooth_ms,
            self.config.sample_rate_hz,
            delta_samples,
        );
        self.smoothed_output += (modulation_output - self.smoothed_output) * smooth_alpha;

        Ok(LfoSampleFrame {
            sample_index,
            raw_phase: self.phase,
            swung_phase,
            waveform_value,
            modulation_output,
            smoothed_output: self.smoothed_output,
            wrapped_cycle,
        })
    }

    fn check_monotonic(&self, current_sample: u64) -> Result<(), LfoSyncSpecError> {
        if let Some(previous_sample) = self.last_sample_index
            && current_sample < previous_sample
        {
            return Err(LfoSyncSpecError::NonMonotonicTimestamp {
                previous_sample,
                current_sample,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistrySummary {
    pub total_profiles: usize,
    pub locked_profiles: usize,
    pub tempo_sync_profiles: usize,
    pub free_hz_profiles: usize,
}

#[derive(Debug, Clone, Default)]
pub struct LfoProfileRegistry {
    profiles: BTreeMap<String, LfoSpecConfig>,
    locked_ids: BTreeSet<String>,
}

impl LfoProfileRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(
        &mut self,
        profile_id: &str,
        config: LfoSpecConfig,
    ) -> Result<(), LfoSyncSpecError> {
        let key = normalize_profile_id(profile_id)?;
        config.validate()?;
        if self.profiles.contains_key(&key) {
            return Err(LfoSyncSpecError::DuplicateProfileId { profile_id: key });
        }
        self.profiles.insert(key, config);
        Ok(())
    }

    pub fn get(&self, profile_id: &str) -> Result<&LfoSpecConfig, LfoSyncSpecError> {
        let key = normalize_profile_id(profile_id)?;
        self.profiles
            .get(&key)
            .ok_or(LfoSyncSpecError::ProfileNotFound { profile_id: key })
    }

    pub fn update(
        &mut self,
        profile_id: &str,
        config: LfoSpecConfig,
    ) -> Result<(), LfoSyncSpecError> {
        let key = normalize_profile_id(profile_id)?;
        config.validate()?;
        if !self.profiles.contains_key(&key) {
            return Err(LfoSyncSpecError::ProfileNotFound { profile_id: key });
        }
        if self.locked_ids.contains(&key) {
            return Err(LfoSyncSpecError::ProfileLocked { profile_id: key });
        }
        self.profiles.insert(key, config);
        Ok(())
    }

    pub fn remove(&mut self, profile_id: &str) -> Result<LfoSpecConfig, LfoSyncSpecError> {
        let key = normalize_profile_id(profile_id)?;
        if !self.profiles.contains_key(&key) {
            return Err(LfoSyncSpecError::ProfileNotFound { profile_id: key });
        }
        if self.locked_ids.contains(&key) {
            return Err(LfoSyncSpecError::ProfileLocked { profile_id: key });
        }
        self.profiles
            .remove(&key)
            .ok_or(LfoSyncSpecError::ProfileNotFound { profile_id: key })
    }

    pub fn lock(&mut self, profile_id: &str) -> Result<(), LfoSyncSpecError> {
        let key = normalize_profile_id(profile_id)?;
        if !self.profiles.contains_key(&key) {
            return Err(LfoSyncSpecError::ProfileNotFound { profile_id: key });
        }
        self.locked_ids.insert(key);
        Ok(())
    }

    pub fn unlock(&mut self, profile_id: &str) -> Result<(), LfoSyncSpecError> {
        let key = normalize_profile_id(profile_id)?;
        if !self.profiles.contains_key(&key) {
            return Err(LfoSyncSpecError::ProfileNotFound { profile_id: key });
        }
        self.locked_ids.remove(&key);
        Ok(())
    }

    pub fn summary(&self) -> RegistrySummary {
        let mut tempo_sync_profiles = 0usize;
        let mut free_hz_profiles = 0usize;
        for config in self.profiles.values() {
            if config.rate_mode.is_tempo_sync() {
                tempo_sync_profiles += 1;
            } else {
                free_hz_profiles += 1;
            }
        }
        RegistrySummary {
            total_profiles: self.profiles.len(),
            locked_profiles: self.locked_ids.len(),
            tempo_sync_profiles,
            free_hz_profiles,
        }
    }
}

pub fn warp_phase_with_swing(
    raw_phase_01: f64,
    swing_permille: u16,
) -> Result<f64, LfoSyncSpecError> {
    if swing_permille < default_min_swing_permille()
        || swing_permille > default_max_swing_permille()
    {
        return Err(LfoSyncSpecError::InvalidSwingRatio { swing_permille });
    }
    let p = normalize_phase_01(raw_phase_01)?;
    let s = f64::from(swing_permille) / 1000.0;
    let warped = if p < s {
        0.5 * (p / s)
    } else {
        0.5 + 0.5 * ((p - s) / (1.0 - s))
    };
    Ok(warped.clamp(0.0, 1.0))
}

pub fn inverse_warp_phase(
    warped_phase_01: f64,
    swing_permille: u16,
) -> Result<f64, LfoSyncSpecError> {
    if swing_permille < default_min_swing_permille()
        || swing_permille > default_max_swing_permille()
    {
        return Err(LfoSyncSpecError::InvalidSwingRatio { swing_permille });
    }
    let w = normalize_phase_01(warped_phase_01)?;
    let s = f64::from(swing_permille) / 1000.0;
    let raw = if w < 0.5 {
        w * 2.0 * s
    } else {
        s + (w - 0.5) * 2.0 * (1.0 - s)
    };
    Ok(raw.clamp(0.0, 1.0))
}

pub fn evaluate_waveform(
    waveform: LfoWaveform,
    phase_01: f64,
    duty_permille: u16,
    hold_value: f64,
) -> Result<f64, LfoSyncSpecError> {
    if duty_permille < default_min_duty_permille() || duty_permille > default_max_duty_permille() {
        return Err(LfoSyncSpecError::InvalidDutyCycle { duty_permille });
    }
    if !hold_value.is_finite() {
        return Err(LfoSyncSpecError::NonFiniteValue {
            field: "采样保持值",
        });
    }
    let p = normalize_phase_01(phase_01)?;
    let duty = f64::from(duty_permille) / 1000.0;
    let value = match waveform {
        LfoWaveform::Sine => {
            let shaped = warp_duty(p, duty);
            (shaped * core::f64::consts::TAU).sin()
        }
        LfoWaveform::Triangle => {
            let shaped = warp_duty(p, duty);
            if shaped < 0.25 {
                shaped * 4.0
            } else if shaped < 0.75 {
                2.0 - shaped * 4.0
            } else {
                shaped * 4.0 - 4.0
            }
        }
        LfoWaveform::SawUp => {
            let shaped = warp_duty(p, duty);
            shaped * 2.0 - 1.0
        }
        LfoWaveform::SawDown => {
            let shaped = warp_duty(p, duty);
            1.0 - shaped * 2.0
        }
        LfoWaveform::Square => {
            if p < duty {
                1.0
            } else {
                -1.0
            }
        }
        LfoWaveform::SampleAndHold => hold_value.clamp(-1.0, 1.0),
    };
    Ok(value.clamp(-1.0, 1.0))
}

fn warp_duty(phase_01: f64, duty_01: f64) -> f64 {
    if phase_01 < duty_01 {
        0.5 * (phase_01 / duty_01)
    } else {
        0.5 + 0.5 * ((phase_01 - duty_01) / (1.0 - duty_01))
    }
}

fn apply_polarity_and_depth(value: f64, polarity: LfoPolarity, depth: f64) -> f64 {
    let base = match polarity {
        LfoPolarity::Bipolar => value,
        LfoPolarity::Unipolar => (value + 1.0) * 0.5,
    };
    (base * depth).clamp(-1.0, 1.0)
}

fn smoothing_alpha(smooth_ms: u16, sample_rate_hz: u32, delta_samples: u64) -> f64 {
    if smooth_ms == 0 || delta_samples == 0 {
        return 1.0;
    }
    let tau_samples = (f64::from(smooth_ms) / 1000.0) * f64::from(sample_rate_hz);
    if tau_samples <= 0.0 || !tau_samples.is_finite() {
        return 1.0;
    }
    (1.0 - (-(delta_samples as f64) / tau_samples).exp()).clamp(0.0, 1.0)
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), LfoSyncSpecError> {
    if sample_rate_hz < default_min_sample_rate_hz()
        || sample_rate_hz > default_max_sample_rate_hz()
    {
        return Err(LfoSyncSpecError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

fn normalize_phase_01(phase: f64) -> Result<f64, LfoSyncSpecError> {
    if !phase.is_finite() {
        return Err(LfoSyncSpecError::NonFiniteValue { field: "相位" });
    }
    let mut wrapped = phase.rem_euclid(1.0);
    if wrapped >= 1.0 || wrapped == -0.0 {
        wrapped = 0.0;
    }
    Ok(wrapped)
}

fn normalize_profile_id(raw: &str) -> Result<String, LfoSyncSpecError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(LfoSyncSpecError::EmptyProfileId);
    }
    Ok(trimmed.to_string())
}

fn next_bipolar_sample(state: &mut u64) -> f64 {
    let mut x = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    *state = x;
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x = x ^ (x >> 31);
    let unit = (x >> 11) as f64 / ((1u64 << 53) as f64);
    (unit * 2.0 - 1.0).clamp(-1.0, 1.0)
}

#[cfg(test)]
mod tests;
