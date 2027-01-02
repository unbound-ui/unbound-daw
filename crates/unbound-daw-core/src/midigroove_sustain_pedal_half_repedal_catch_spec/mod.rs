use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const STANDARD_PPQ: u64 = 960;
const MIDI_CC_SUSTAIN: u8 = 64;
const MIDI_CC_SOSTENUTO: u8 = 66;
const MIDI_CC_SOFT: u8 = 67;
const MIDI_CC_ALL_SOUND_OFF: u8 = 120;
const MIDI_CC_RESET_ALL_CONTROLLERS: u8 = 121;
const MIDI_CC_ALL_NOTES_OFF: u8 = 123;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_DATA_7BIT: u8 = 127;
const MAX_MIDI_DATA_14BIT: u16 = 16_383;
const DEFAULT_UNDAMPED_REGISTER_START: u8 = 89;
const DEFAULT_MAX_VOICES: usize = 128;
const SILENCE_ENERGY_FLOOR: f64 = 0.001;
const REFERENCE_PITCH_MIDDLE_C: f64 = 60.0;

pub fn standard_ppq() -> u64 {
    STANDARD_PPQ
}

pub fn midi_cc_sustain() -> u8 {
    MIDI_CC_SUSTAIN
}

pub fn midi_cc_sostenuto() -> u8 {
    MIDI_CC_SOSTENUTO
}

pub fn midi_cc_soft() -> u8 {
    MIDI_CC_SOFT
}

pub fn default_undamped_register_start_note() -> u8 {
    DEFAULT_UNDAMPED_REGISTER_START
}

pub fn silence_energy_floor() -> f64 {
    SILENCE_ENERGY_FLOOR
}

#[derive(Debug, Clone, PartialEq)]
pub enum PedalSpecError {
    InvalidHalfPedalThresholds { lower: f64, upper: f64 },
    InvalidHysteresisMargin { margin: f64, span: f64 },
    InvalidDecayTimeMs { label: &'static str, value_ms: f64 },
    InvalidRatioRange { label: &'static str, value: f64 },
    InvalidCatchWindowMs { window_ms: f64 },
    InvalidMaxVoices { max_voices: usize },
    InvalidBinaryThreshold { threshold: u8 },
    InvalidSostenutoThresholds { release: u8, engage: u8 },
    InvalidUndampedRegisterNote { note: u8 },
    InvalidMidiChannel { channel: u8 },
    InvalidMidiPitch { pitch: u8 },
    InvalidMidiVelocity { velocity: u8 },
    InvalidMidiCc7Value { cc: u8, value: u8 },
    InvalidMidiCc14Value { cc: u8, value: u16 },
    InvalidTimeDeltaMs { delta_ms: f64 },
    NonMonotonicTimestampMs { current_ms: f64, target_ms: f64 },
}

impl fmt::Display for PedalSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidHalfPedalThresholds { lower, upper } => write!(
                f,
                "半踏板区间阈值非法：下限 {:.4} 必须小于上限 {:.4} 且均位于 [0.0, 1.0]",
                lower, upper
            ),
            Self::InvalidHysteresisMargin { margin, span } => write!(
                f,
                "踏板迟滞回差非法：{:.4} 必须为非负有限数且小于半踏区间宽度一半 {:.4}",
                margin,
                span * 0.5
            ),
            Self::InvalidDecayTimeMs { label, value_ms } => write!(
                f,
                "衰减时间参数“{}”非法：{:.4} 毫秒，必须为正有限数且满足完全阻尼小于自由延音",
                label, value_ms
            ),
            Self::InvalidRatioRange { label, value } => write!(
                f,
                "比例参数“{}”越界：{:.4}，必须位于 [0.0, 1.0] 闭区间",
                label, value
            ),
            Self::InvalidCatchWindowMs { window_ms } => write!(
                f,
                "重踏捕捉时间窗非法：{:.4} 毫秒，必须为正有限数",
                window_ms
            ),
            Self::InvalidMaxVoices { max_voices } => {
                write!(f, "最大复音数上限非法：{}，必须至少为 1", max_voices)
            }
            Self::InvalidBinaryThreshold { threshold } => {
                write!(f, "二值踏板开关阈值非法：{}，必须位于 1..=127", threshold)
            }
            Self::InvalidSostenutoThresholds { release, engage } => write!(
                f,
                "选择性延音踏板阈值非法：释放阈值 {} 必须小于等于触发阈值 {} 且均不超过 127",
                release, engage
            ),
            Self::InvalidUndampedRegisterNote { note } => {
                write!(f, "高音无止音器起始音高非法：{}，必须位于 0..=127", note)
            }
            Self::InvalidMidiChannel { channel } => {
                write!(f, "MIDI 通道编号非法：{}，必须位于 0..=15", channel)
            }
            Self::InvalidMidiPitch { pitch } => {
                write!(f, "MIDI 音高编号非法：{}，必须位于 0..=127", pitch)
            }
            Self::InvalidMidiVelocity { velocity } => {
                write!(f, "MIDI 力度值非法：{}，必须位于 0..=127", velocity)
            }
            Self::InvalidMidiCc7Value { cc, value } => write!(
                f,
                "MIDI 7位控制器 CC{} 数值非法：{}，必须位于 0..=127",
                cc, value
            ),
            Self::InvalidMidiCc14Value { cc, value } => write!(
                f,
                "MIDI 14位控制器 CC{} 数值非法：{}，必须位于 0..=16383",
                cc, value
            ),
            Self::InvalidTimeDeltaMs { delta_ms } => write!(
                f,
                "时间推进步长非法：{:.4} 毫秒，必须为非负有限数",
                delta_ms
            ),
            Self::NonMonotonicTimestampMs {
                current_ms,
                target_ms,
            } => write!(
                f,
                "时间戳逆序：目标时刻 {:.4} 毫秒早于当前时刻 {:.4} 毫秒",
                target_ms, current_ms
            ),
        }
    }
}

impl std::error::Error for PedalSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PedalMode {
    ContinuousHalfPedal,
    BinarySwitch { threshold: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HalfPedalCurve {
    Linear,
    Quadratic,
    SCurve,
    Logarithmic,
}

impl HalfPedalCurve {
    pub fn evaluate(self, normalized: f64) -> f64 {
        let t = clamp_unit(normalized);
        match self {
            Self::Linear => t,
            Self::Quadratic => t * t,
            Self::SCurve => t * t * (3.0 - 2.0 * t),
            Self::Logarithmic => {
                let k = 9.0_f64;
                (1.0 + k * t).ln() / (1.0 + k).ln()
            }
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性曲线",
            Self::Quadratic => "二次平缓曲线",
            Self::SCurve => "S形平滑曲线",
            Self::Logarithmic => "对数灵敏曲线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DamperZone {
    FullyDamped,
    HalfPedalPartial,
    FullySustained,
    UndampedRegister,
}

impl DamperZone {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FullyDamped => "完全阻尼区",
            Self::HalfPedalPartial => "半踏部分阻尼区",
            Self::FullySustained => "完全抬起延音区",
            Self::UndampedRegister => "高音无止音器区",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HalfPedalSpec {
    pub mode: PedalMode,
    pub half_pedal_lower: f64,
    pub half_pedal_upper: f64,
    pub hysteresis_margin: f64,
    pub curve: HalfPedalCurve,
    pub full_damp_decay_ms: f64,
    pub full_sustain_decay_ms: f64,
    pub half_pedal_brightness_damp_ratio: f64,
    pub invert_polarity: bool,
    pub model_undamped_high_register: bool,
    pub undamped_register_start_note: u8,
}

impl Default for HalfPedalSpec {
    fn default() -> Self {
        Self {
            mode: PedalMode::ContinuousHalfPedal,
            half_pedal_lower: 0.25,
            half_pedal_upper: 0.78,
            hysteresis_margin: 0.03,
            curve: HalfPedalCurve::SCurve,
            full_damp_decay_ms: 45.0,
            full_sustain_decay_ms: 6_500.0,
            half_pedal_brightness_damp_ratio: 0.55,
            invert_polarity: false,
            model_undamped_high_register: true,
            undamped_register_start_note: DEFAULT_UNDAMPED_REGISTER_START,
        }
    }
}

impl HalfPedalSpec {
    pub fn validate(&self) -> Result<(), PedalSpecError> {
        if let PedalMode::BinarySwitch { threshold } = self.mode {
            if threshold == 0 || threshold > MAX_MIDI_DATA_7BIT {
                return Err(PedalSpecError::InvalidBinaryThreshold { threshold });
            }
        }
        if !self.half_pedal_lower.is_finite()
            || !self.half_pedal_upper.is_finite()
            || self.half_pedal_lower < 0.0
            || self.half_pedal_upper > 1.0
            || self.half_pedal_lower >= self.half_pedal_upper
        {
            return Err(PedalSpecError::InvalidHalfPedalThresholds {
                lower: self.half_pedal_lower,
                upper: self.half_pedal_upper,
            });
        }
        let span = self.half_pedal_upper - self.half_pedal_lower;
        if !self.hysteresis_margin.is_finite()
            || self.hysteresis_margin < 0.0
            || self.hysteresis_margin >= span * 0.5
        {
            return Err(PedalSpecError::InvalidHysteresisMargin {
                margin: self.hysteresis_margin,
                span,
            });
        }
        if !self.full_damp_decay_ms.is_finite() || self.full_damp_decay_ms <= 0.0 {
            return Err(PedalSpecError::InvalidDecayTimeMs {
                label: "完全阻尼衰减时间",
                value_ms: self.full_damp_decay_ms,
            });
        }
        if !self.full_sustain_decay_ms.is_finite()
            || self.full_sustain_decay_ms <= self.full_damp_decay_ms
        {
            return Err(PedalSpecError::InvalidDecayTimeMs {
                label: "完全延音衰减时间",
                value_ms: self.full_sustain_decay_ms,
            });
        }
        if !self.half_pedal_brightness_damp_ratio.is_finite()
            || !(0.0..=1.0).contains(&self.half_pedal_brightness_damp_ratio)
        {
            return Err(PedalSpecError::InvalidRatioRange {
                label: "半踏高频亮度阻尼比",
                value: self.half_pedal_brightness_damp_ratio,
            });
        }
        if self.undamped_register_start_note > MAX_MIDI_DATA_7BIT {
            return Err(PedalSpecError::InvalidUndampedRegisterNote {
                note: self.undamped_register_start_note,
            });
        }
        Ok(())
    }

    pub fn normalize_cc7(&self, value: u8) -> Result<f64, PedalSpecError> {
        if value > MAX_MIDI_DATA_7BIT {
            return Err(PedalSpecError::InvalidMidiCc7Value {
                cc: MIDI_CC_SUSTAIN,
                value,
            });
        }
        let raw = f64::from(value) / f64::from(MAX_MIDI_DATA_7BIT);
        Ok(self.apply_polarity_and_mode(raw))
    }

    pub fn normalize_cc14(&self, value: u16) -> Result<f64, PedalSpecError> {
        if value > MAX_MIDI_DATA_14BIT {
            return Err(PedalSpecError::InvalidMidiCc14Value {
                cc: MIDI_CC_SUSTAIN,
                value,
            });
        }
        let raw = f64::from(value) / f64::from(MAX_MIDI_DATA_14BIT);
        Ok(self.apply_polarity_and_mode(raw))
    }

    fn apply_polarity_and_mode(&self, raw: f64) -> f64 {
        let oriented = if self.invert_polarity { 1.0 - raw } else { raw };
        match self.mode {
            PedalMode::ContinuousHalfPedal => clamp_unit(oriented),
            PedalMode::BinarySwitch { threshold } => {
                let threshold_norm = f64::from(threshold) / f64::from(MAX_MIDI_DATA_7BIT);
                if oriented >= threshold_norm { 1.0 } else { 0.0 }
            }
        }
    }

    pub fn classify_zone(&self, depth: f64, previous: DamperZone) -> DamperZone {
        let d = clamp_unit(depth);
        let h = self.hysteresis_margin;
        match previous {
            DamperZone::FullyDamped => {
                if d >= self.half_pedal_upper {
                    DamperZone::FullySustained
                } else if d >= self.half_pedal_lower + h {
                    DamperZone::HalfPedalPartial
                } else {
                    DamperZone::FullyDamped
                }
            }
            DamperZone::HalfPedalPartial => {
                if d >= self.half_pedal_upper + h {
                    DamperZone::FullySustained
                } else if d <= (self.half_pedal_lower - h).max(0.0) {
                    DamperZone::FullyDamped
                } else {
                    DamperZone::HalfPedalPartial
                }
            }
            DamperZone::FullySustained => {
                if d < self.half_pedal_lower {
                    DamperZone::FullyDamped
                } else if d <= (self.half_pedal_upper - h).max(self.half_pedal_lower) {
                    DamperZone::HalfPedalPartial
                } else {
                    DamperZone::FullySustained
                }
            }
            DamperZone::UndampedRegister => {
                if d >= self.half_pedal_upper {
                    DamperZone::FullySustained
                } else if d >= self.half_pedal_lower {
                    DamperZone::HalfPedalPartial
                } else {
                    DamperZone::FullyDamped
                }
            }
        }
    }

    pub fn half_pedal_lift_factor(&self, depth: f64) -> f64 {
        let d = clamp_unit(depth);
        if d <= self.half_pedal_lower {
            return 0.0;
        }
        if d >= self.half_pedal_upper {
            return 1.0;
        }
        let span = self.half_pedal_upper - self.half_pedal_lower;
        let normalized = (d - self.half_pedal_lower) / span;
        self.curve.evaluate(normalized)
    }

    pub fn effective_decay_ms(&self, depth: f64, pitch: u8) -> f64 {
        let lift = self.half_pedal_lift_factor(depth);
        let pitch_scale = pitch_register_decay_scale(pitch);
        let sustained_tau = self.full_sustain_decay_ms * pitch_scale;
        let damped_tau = self.full_damp_decay_ms * (0.75 + 0.25 * pitch_scale);
        let log_min = damped_tau.ln();
        let log_max = sustained_tau.ln();
        (log_min + lift * (log_max - log_min)).exp()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RepedalCatchSpec {
    pub repedal_enabled: bool,
    pub catch_engage_threshold: f64,
    pub min_catch_energy: f64,
    pub max_catch_window_ms: f64,
    pub catch_damping_loss: f64,
    pub catch_brightness_loss: f64,
}

impl Default for RepedalCatchSpec {
    fn default() -> Self {
        Self {
            repedal_enabled: true,
            catch_engage_threshold: 0.30,
            min_catch_energy: 0.08,
            max_catch_window_ms: 450.0,
            catch_damping_loss: 0.18,
            catch_brightness_loss: 0.28,
        }
    }
}

impl RepedalCatchSpec {
    pub fn validate(&self) -> Result<(), PedalSpecError> {
        if !self.catch_engage_threshold.is_finite()
            || !(0.0..=1.0).contains(&self.catch_engage_threshold)
        {
            return Err(PedalSpecError::InvalidRatioRange {
                label: "重踏捕捉触发深度阈值",
                value: self.catch_engage_threshold,
            });
        }
        if !self.min_catch_energy.is_finite() || !(0.0..=1.0).contains(&self.min_catch_energy) {
            return Err(PedalSpecError::InvalidRatioRange {
                label: "重踏捕捉最低残余能量",
                value: self.min_catch_energy,
            });
        }
        if !self.max_catch_window_ms.is_finite() || self.max_catch_window_ms <= 0.0 {
            return Err(PedalSpecError::InvalidCatchWindowMs {
                window_ms: self.max_catch_window_ms,
            });
        }
        if !self.catch_damping_loss.is_finite() || !(0.0..=1.0).contains(&self.catch_damping_loss) {
            return Err(PedalSpecError::InvalidRatioRange {
                label: "重踏捕捉能量损耗比",
                value: self.catch_damping_loss,
            });
        }
        if !self.catch_brightness_loss.is_finite()
            || !(0.0..=1.0).contains(&self.catch_brightness_loss)
        {
            return Err(PedalSpecError::InvalidRatioRange {
                label: "重踏捕捉高频亮度损耗比",
                value: self.catch_brightness_loss,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SostenutoLatchPolicy {
    KeyDownOnly,
    KeyDownOrGraceWindowMs(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SostenutoRetriggerPolicy {
    KeepLatched,
    ReleaseLatchOnRetrigger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SostenutoSpec {
    pub enabled: bool,
    pub engage_threshold: u8,
    pub release_threshold: u8,
    pub latch_policy: SostenutoLatchPolicy,
    pub retrigger_policy: SostenutoRetriggerPolicy,
    pub capture_sustain_only_voices: bool,
}

impl Default for SostenutoSpec {
    fn default() -> Self {
        Self {
            enabled: true,
            engage_threshold: 64,
            release_threshold: 48,
            latch_policy: SostenutoLatchPolicy::KeyDownOnly,
            retrigger_policy: SostenutoRetriggerPolicy::KeepLatched,
            capture_sustain_only_voices: false,
        }
    }
}

impl SostenutoSpec {
    pub fn validate(&self) -> Result<(), PedalSpecError> {
        if self.engage_threshold > MAX_MIDI_DATA_7BIT
            || self.release_threshold > MAX_MIDI_DATA_7BIT
            || self.release_threshold > self.engage_threshold
        {
            return Err(PedalSpecError::InvalidSostenutoThresholds {
                release: self.release_threshold,
                engage: self.engage_threshold,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SamePitchPolicy {
    DampPrevious,
    LayerPolyphonic,
    StealLowestEnergy,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SustainPedalEngineSpec {
    pub half_pedal: HalfPedalSpec,
    pub repedal: RepedalCatchSpec,
    pub sostenuto: SostenutoSpec,
    pub same_pitch_policy: SamePitchPolicy,
    pub max_voices: usize,
}

impl Default for SustainPedalEngineSpec {
    fn default() -> Self {
        Self {
            half_pedal: HalfPedalSpec::default(),
            repedal: RepedalCatchSpec::default(),
            sostenuto: SostenutoSpec::default(),
            same_pitch_policy: SamePitchPolicy::LayerPolyphonic,
            max_voices: DEFAULT_MAX_VOICES,
        }
    }
}

impl SustainPedalEngineSpec {
    pub fn validate(&self) -> Result<(), PedalSpecError> {
        self.half_pedal.validate()?;
        self.repedal.validate()?;
        self.sostenuto.validate()?;
        if self.max_voices == 0 {
            return Err(PedalSpecError::InvalidMaxVoices {
                max_voices: self.max_voices,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VoicePhase {
    KeyHeld,
    SustainedFull,
    SustainedHalfPedal,
    SostenutoHeld,
    DampingCatchable,
    UndampedRingOut,
    Stopped,
}

impl VoicePhase {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::KeyHeld => "按键保持",
            Self::SustainedFull => "全踏延音",
            Self::SustainedHalfPedal => "半踏部分延音",
            Self::SostenutoHeld => "选择性延音锁定",
            Self::DampingCatchable => "阻尼衰减可重踏捕捉",
            Self::UndampedRingOut => "高音无止音自然余振",
            Self::Stopped => "已静默终止",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VoiceState {
    pub voice_id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub note_on_tick: u64,
    pub note_on_ms: f64,
    pub key_held: bool,
    pub key_released_ms: Option<f64>,
    pub sostenuto_latched: bool,
    pub phase: VoicePhase,
    pub energy: f64,
    pub brightness: f64,
    pub damping_started_ms: Option<f64>,
    pub repedal_catch_count: u32,
    pub effective_decay_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CatchOutcome {
    Caught,
    MissedDecayed,
    MissedWindowExpired,
    DisabledByPolicy,
}

impl CatchOutcome {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Caught => "重踏捕捉成功",
            Self::MissedDecayed => "残余能量不足未捕捉",
            Self::MissedWindowExpired => "超出捕捉时间窗未捕捉",
            Self::DisabledByPolicy => "策略已禁用重踏捕捉",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RepedalCatchRecord {
    pub timestamp_ms: f64,
    pub voice_id: u64,
    pub pitch: u8,
    pub energy_before: f64,
    pub energy_after: f64,
    pub damping_elapsed_ms: f64,
    pub outcome: CatchOutcome,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PedalTransitionRecord {
    pub timestamp_ms: f64,
    pub from_zone: DamperZone,
    pub to_zone: DamperZone,
    pub pedal_depth: f64,
    pub affected_voices: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PedalMidiEvent {
    NoteOn {
        timestamp_ms: f64,
        tick: u64,
        channel: u8,
        pitch: u8,
        velocity: u8,
    },
    NoteOff {
        timestamp_ms: f64,
        tick: u64,
        channel: u8,
        pitch: u8,
    },
    SustainCc7 {
        timestamp_ms: f64,
        channel: u8,
        value: u8,
    },
    SustainCc14 {
        timestamp_ms: f64,
        channel: u8,
        value: u16,
    },
    SostenutoCc7 {
        timestamp_ms: f64,
        channel: u8,
        value: u8,
    },
    SoftCc7 {
        timestamp_ms: f64,
        channel: u8,
        value: u8,
    },
    ControlChange {
        timestamp_ms: f64,
        channel: u8,
        controller: u8,
        value: u8,
    },
}

impl PedalMidiEvent {
    pub fn timestamp_ms(&self) -> f64 {
        match *self {
            Self::NoteOn { timestamp_ms, .. }
            | Self::NoteOff { timestamp_ms, .. }
            | Self::SustainCc7 { timestamp_ms, .. }
            | Self::SustainCc14 { timestamp_ms, .. }
            | Self::SostenutoCc7 { timestamp_ms, .. }
            | Self::SoftCc7 { timestamp_ms, .. }
            | Self::ControlChange { timestamp_ms, .. } => timestamp_ms,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PedalEngineSnapshot {
    pub current_ms: f64,
    pub sustain_depth: f64,
    pub damper_zone: DamperZone,
    pub sostenuto_down: bool,
    pub soft_depth: f64,
    pub sympathetic_resonance_ratio: f64,
    pub active_voice_count: usize,
    pub key_held_count: usize,
    pub sustained_full_count: usize,
    pub sustained_half_pedal_count: usize,
    pub sostenuto_held_count: usize,
    pub damping_catchable_count: usize,
    pub undamped_ring_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PedalAuditReport {
    pub total_notes_triggered: u64,
    pub total_voices_stolen: u64,
    pub total_repedal_catches_succeeded: u64,
    pub total_repedal_catches_missed: u64,
    pub total_sostenuto_latches: u64,
    pub total_half_pedal_entries: u64,
    pub total_zone_transitions: u64,
    pub active_snapshot: PedalEngineSnapshot,
}

impl PedalAuditReport {
    pub fn format_diagnostic_summary(&self) -> String {
        format!(
            "钢琴踏板状态诊断：当前时刻 {:.1} 毫秒，延音深度 {:.1}%（{}），选择性延音{}，共鸣抬升系数 {:.1}%；活跃复音 {}（按键 {} / 全踏 {} / 半踏 {} / 选择性延音 {} / 可捕捉阻尼 {} / 高音余振 {}）；累计触发 {} 音符、重踏捕捉成功 {} 次、未捕捉 {} 次、选择性锁定 {} 次、进入半踏区 {} 次、复音抢占 {} 次。",
            self.active_snapshot.current_ms,
            self.active_snapshot.sustain_depth * 100.0,
            self.active_snapshot.damper_zone.label_zh(),
            if self.active_snapshot.sostenuto_down {
                "已踩下"
            } else {
                "已抬起"
            },
            self.active_snapshot.sympathetic_resonance_ratio * 100.0,
            self.active_snapshot.active_voice_count,
            self.active_snapshot.key_held_count,
            self.active_snapshot.sustained_full_count,
            self.active_snapshot.sustained_half_pedal_count,
            self.active_snapshot.sostenuto_held_count,
            self.active_snapshot.damping_catchable_count,
            self.active_snapshot.undamped_ring_count,
            self.total_notes_triggered,
            self.total_repedal_catches_succeeded,
            self.total_repedal_catches_missed,
            self.total_sostenuto_latches,
            self.total_half_pedal_entries,
            self.total_voices_stolen,
        )
    }
}

#[derive(Debug, Clone)]
pub struct SustainPedalEngine {
    spec: SustainPedalEngineSpec,
    current_ms: f64,
    next_voice_id: u64,
    sustain_depth: f64,
    damper_zone: DamperZone,
    sostenuto_down: bool,
    soft_depth: f64,
    voices: BTreeMap<u64, VoiceState>,
    pitch_index: BTreeMap<u8, BTreeSet<u64>>,
    catch_records: Vec<RepedalCatchRecord>,
    zone_transitions: Vec<PedalTransitionRecord>,
    total_notes_triggered: u64,
    total_voices_stolen: u64,
    total_repedal_catches_succeeded: u64,
    total_repedal_catches_missed: u64,
    total_sostenuto_latches: u64,
    total_half_pedal_entries: u64,
}

impl SustainPedalEngine {
    pub fn new(spec: SustainPedalEngineSpec) -> Result<Self, PedalSpecError> {
        spec.validate()?;
        Ok(Self {
            spec,
            current_ms: 0.0,
            next_voice_id: 1,
            sustain_depth: 0.0,
            damper_zone: DamperZone::FullyDamped,
            sostenuto_down: false,
            soft_depth: 0.0,
            voices: BTreeMap::new(),
            pitch_index: BTreeMap::new(),
            catch_records: Vec::new(),
            zone_transitions: Vec::new(),
            total_notes_triggered: 0,
            total_voices_stolen: 0,
            total_repedal_catches_succeeded: 0,
            total_repedal_catches_missed: 0,
            total_sostenuto_latches: 0,
            total_half_pedal_entries: 0,
        })
    }

    pub fn spec(&self) -> &SustainPedalEngineSpec {
        &self.spec
    }

    pub fn current_ms(&self) -> f64 {
        self.current_ms
    }

    pub fn sustain_depth(&self) -> f64 {
        self.sustain_depth
    }

    pub fn damper_zone(&self) -> DamperZone {
        self.damper_zone
    }

    pub fn sostenuto_down(&self) -> bool {
        self.sostenuto_down
    }

    pub fn soft_depth(&self) -> f64 {
        self.soft_depth
    }

    pub fn active_voices(&self) -> &BTreeMap<u64, VoiceState> {
        &self.voices
    }

    pub fn voices_for_pitch(&self, pitch: u8) -> Vec<VoiceState> {
        let mut out = Vec::new();
        if let Some(ids) = self.pitch_index.get(&pitch) {
            for id in ids {
                if let Some(voice) = self.voices.get(id) {
                    out.push(voice.clone());
                }
            }
        }
        out
    }

    pub fn catch_records(&self) -> &[RepedalCatchRecord] {
        &self.catch_records
    }

    pub fn zone_transitions(&self) -> &[PedalTransitionRecord] {
        &self.zone_transitions
    }

    pub fn advance_time_ms(&mut self, delta_ms: f64) -> Result<(), PedalSpecError> {
        if !delta_ms.is_finite() || delta_ms < 0.0 {
            return Err(PedalSpecError::InvalidTimeDeltaMs { delta_ms });
        }
        if delta_ms == 0.0 {
            return Ok(());
        }
        self.current_ms += delta_ms;
        let mut stopped_ids = Vec::new();
        let half_bright_ratio = self.spec.half_pedal.half_pedal_brightness_damp_ratio;
        let lift = self
            .spec
            .half_pedal
            .half_pedal_lift_factor(self.sustain_depth);
        for (voice_id, voice) in &mut self.voices {
            let decay_tau = voice.effective_decay_ms.max(1.0);
            let decay_factor = (-delta_ms / decay_tau).exp();
            voice.energy *= decay_factor;
            let brightness_tau = match voice.phase {
                VoicePhase::SustainedHalfPedal => {
                    let bright_scale = (1.0 - half_bright_ratio * (1.0 - lift)).max(0.15);
                    (decay_tau * bright_scale).max(1.0)
                }
                VoicePhase::DampingCatchable => (decay_tau * 0.65).max(1.0),
                _ => (decay_tau * 0.90).max(1.0),
            };
            voice.brightness *= (-delta_ms / brightness_tau).exp();
            if voice.energy < SILENCE_ENERGY_FLOOR {
                voice.energy = 0.0;
                voice.brightness = 0.0;
                voice.phase = VoicePhase::Stopped;
                stopped_ids.push(*voice_id);
            }
        }
        for id in stopped_ids {
            self.remove_voice_by_id(id);
        }
        Ok(())
    }

    pub fn advance_to_ms(&mut self, target_ms: f64) -> Result<(), PedalSpecError> {
        if !target_ms.is_finite() || target_ms < 0.0 {
            return Err(PedalSpecError::InvalidTimeDeltaMs {
                delta_ms: target_ms,
            });
        }
        if target_ms < self.current_ms {
            return Err(PedalSpecError::NonMonotonicTimestampMs {
                current_ms: self.current_ms,
                target_ms,
            });
        }
        let delta = target_ms - self.current_ms;
        self.advance_time_ms(delta)
    }

    pub fn note_on(
        &mut self,
        tick: u64,
        channel: u8,
        pitch: u8,
        velocity: u8,
    ) -> Result<Option<u64>, PedalSpecError> {
        validate_channel(channel)?;
        validate_pitch(pitch)?;
        if velocity > MAX_MIDI_DATA_7BIT {
            return Err(PedalSpecError::InvalidMidiVelocity { velocity });
        }
        if velocity == 0 {
            self.note_off(channel, pitch)?;
            return Ok(None);
        }
        self.apply_same_pitch_policy(channel, pitch);
        self.enforce_voice_budget();

        let voice_id = self.next_voice_id;
        self.next_voice_id = self.next_voice_id.saturating_add(1);
        self.total_notes_triggered = self.total_notes_triggered.saturating_add(1);

        let vel_norm = f64::from(velocity) / f64::from(MAX_MIDI_DATA_7BIT);
        let soft_scale = 1.0 - 0.25 * self.soft_depth;
        let initial_energy = clamp_unit(vel_norm * soft_scale);
        let initial_brightness =
            clamp_unit((0.35 + 0.65 * vel_norm) * (1.0 - 0.30 * self.soft_depth));
        let pitch_scale = pitch_register_decay_scale(pitch);
        let held_decay_ms = self.spec.half_pedal.full_sustain_decay_ms * pitch_scale;

        let voice = VoiceState {
            voice_id,
            channel,
            pitch,
            velocity,
            note_on_tick: tick,
            note_on_ms: self.current_ms,
            key_held: true,
            key_released_ms: None,
            sostenuto_latched: false,
            phase: VoicePhase::KeyHeld,
            energy: initial_energy,
            brightness: initial_brightness,
            damping_started_ms: None,
            repedal_catch_count: 0,
            effective_decay_ms: held_decay_ms,
        };
        self.voices.insert(voice_id, voice);
        self.pitch_index.entry(pitch).or_default().insert(voice_id);
        Ok(Some(voice_id))
    }

    pub fn note_off(&mut self, channel: u8, pitch: u8) -> Result<usize, PedalSpecError> {
        validate_channel(channel)?;
        validate_pitch(pitch)?;
        let candidate_ids: Vec<u64> = match self.pitch_index.get(&pitch) {
            Some(ids) => ids.iter().copied().collect(),
            None => return Ok(0),
        };
        let mut released_count = 0usize;
        for id in candidate_ids {
            let should_update = match self.voices.get(&id) {
                Some(voice) => voice.channel == channel && voice.key_held,
                None => false,
            };
            if should_update {
                released_count += 1;
                self.release_key_for_voice(id);
            }
        }
        Ok(released_count)
    }

    pub fn set_sustain_cc7(&mut self, channel: u8, value: u8) -> Result<(), PedalSpecError> {
        validate_channel(channel)?;
        let depth = self.spec.half_pedal.normalize_cc7(value)?;
        self.apply_sustain_depth(channel, depth);
        Ok(())
    }

    pub fn set_sustain_cc14(&mut self, channel: u8, value: u16) -> Result<(), PedalSpecError> {
        validate_channel(channel)?;
        let depth = self.spec.half_pedal.normalize_cc14(value)?;
        self.apply_sustain_depth(channel, depth);
        Ok(())
    }

    pub fn set_sostenuto_cc7(&mut self, channel: u8, value: u8) -> Result<(), PedalSpecError> {
        validate_channel(channel)?;
        if value > MAX_MIDI_DATA_7BIT {
            return Err(PedalSpecError::InvalidMidiCc7Value {
                cc: MIDI_CC_SOSTENUTO,
                value,
            });
        }
        if !self.spec.sostenuto.enabled {
            return Ok(());
        }
        let was_down = self.sostenuto_down;
        if !was_down && value >= self.spec.sostenuto.engage_threshold {
            self.sostenuto_down = true;
            self.engage_sostenuto(channel);
        } else if was_down && value <= self.spec.sostenuto.release_threshold {
            self.sostenuto_down = false;
            self.release_sostenuto(channel);
        }
        Ok(())
    }

    pub fn set_soft_cc7(&mut self, channel: u8, value: u8) -> Result<(), PedalSpecError> {
        validate_channel(channel)?;
        if value > MAX_MIDI_DATA_7BIT {
            return Err(PedalSpecError::InvalidMidiCc7Value {
                cc: MIDI_CC_SOFT,
                value,
            });
        }
        self.soft_depth = f64::from(value) / f64::from(MAX_MIDI_DATA_7BIT);
        Ok(())
    }

    pub fn process_control_change(
        &mut self,
        channel: u8,
        controller: u8,
        value: u8,
    ) -> Result<(), PedalSpecError> {
        validate_channel(channel)?;
        if controller > MAX_MIDI_DATA_7BIT || value > MAX_MIDI_DATA_7BIT {
            return Err(PedalSpecError::InvalidMidiCc7Value {
                cc: controller,
                value,
            });
        }
        match controller {
            MIDI_CC_SUSTAIN => self.set_sustain_cc7(channel, value),
            MIDI_CC_SOSTENUTO => self.set_sostenuto_cc7(channel, value),
            MIDI_CC_SOFT => self.set_soft_cc7(channel, value),
            MIDI_CC_ALL_SOUND_OFF => {
                self.all_sound_off(channel);
                Ok(())
            }
            MIDI_CC_RESET_ALL_CONTROLLERS => {
                self.reset_all_controllers(channel);
                Ok(())
            }
            MIDI_CC_ALL_NOTES_OFF => {
                self.all_notes_off(channel);
                Ok(())
            }
            _ => Ok(()),
        }
    }

    pub fn process_event(&mut self, event: PedalMidiEvent) -> Result<(), PedalSpecError> {
        self.advance_to_ms(event.timestamp_ms())?;
        match event {
            PedalMidiEvent::NoteOn {
                tick,
                channel,
                pitch,
                velocity,
                ..
            } => {
                let _ = self.note_on(tick, channel, pitch, velocity)?;
                Ok(())
            }
            PedalMidiEvent::NoteOff { channel, pitch, .. } => {
                let _ = self.note_off(channel, pitch)?;
                Ok(())
            }
            PedalMidiEvent::SustainCc7 { channel, value, .. } => {
                self.set_sustain_cc7(channel, value)
            }
            PedalMidiEvent::SustainCc14 { channel, value, .. } => {
                self.set_sustain_cc14(channel, value)
            }
            PedalMidiEvent::SostenutoCc7 { channel, value, .. } => {
                self.set_sostenuto_cc7(channel, value)
            }
            PedalMidiEvent::SoftCc7 { channel, value, .. } => self.set_soft_cc7(channel, value),
            PedalMidiEvent::ControlChange {
                channel,
                controller,
                value,
                ..
            } => self.process_control_change(channel, controller, value),
        }
    }

    pub fn process_timeline(
        &mut self,
        events: &[PedalMidiEvent],
    ) -> Result<PedalAuditReport, PedalSpecError> {
        for event in events {
            self.process_event(*event)?;
        }
        Ok(self.audit_report())
    }

    pub fn snapshot(&self) -> PedalEngineSnapshot {
        let mut key_held_count = 0usize;
        let mut sustained_full_count = 0usize;
        let mut sustained_half_pedal_count = 0usize;
        let mut sostenuto_held_count = 0usize;
        let mut damping_catchable_count = 0usize;
        let mut undamped_ring_count = 0usize;

        for voice in self.voices.values() {
            match voice.phase {
                VoicePhase::KeyHeld => key_held_count += 1,
                VoicePhase::SustainedFull => sustained_full_count += 1,
                VoicePhase::SustainedHalfPedal => sustained_half_pedal_count += 1,
                VoicePhase::SostenutoHeld => sostenuto_held_count += 1,
                VoicePhase::DampingCatchable => damping_catchable_count += 1,
                VoicePhase::UndampedRingOut => undamped_ring_count += 1,
                VoicePhase::Stopped => {}
            }
        }

        let sympathetic_resonance_ratio = self
            .spec
            .half_pedal
            .half_pedal_lift_factor(self.sustain_depth);

        PedalEngineSnapshot {
            current_ms: self.current_ms,
            sustain_depth: self.sustain_depth,
            damper_zone: self.damper_zone,
            sostenuto_down: self.sostenuto_down,
            soft_depth: self.soft_depth,
            sympathetic_resonance_ratio,
            active_voice_count: self.voices.len(),
            key_held_count,
            sustained_full_count,
            sustained_half_pedal_count,
            sostenuto_held_count,
            damping_catchable_count,
            undamped_ring_count,
        }
    }

    pub fn audit_report(&self) -> PedalAuditReport {
        PedalAuditReport {
            total_notes_triggered: self.total_notes_triggered,
            total_voices_stolen: self.total_voices_stolen,
            total_repedal_catches_succeeded: self.total_repedal_catches_succeeded,
            total_repedal_catches_missed: self.total_repedal_catches_missed,
            total_sostenuto_latches: self.total_sostenuto_latches,
            total_half_pedal_entries: self.total_half_pedal_entries,
            total_zone_transitions: self.zone_transitions.len() as u64,
            active_snapshot: self.snapshot(),
        }
    }

    fn is_undamped_pitch(&self, pitch: u8) -> bool {
        self.spec.half_pedal.model_undamped_high_register
            && pitch >= self.spec.half_pedal.undamped_register_start_note
    }

    fn apply_same_pitch_policy(&mut self, channel: u8, pitch: u8) {
        let existing_ids: Vec<u64> = match self.pitch_index.get(&pitch) {
            Some(ids) => ids.iter().copied().collect(),
            None => return,
        };
        let mut channel_ids = Vec::new();
        for id in existing_ids {
            if let Some(voice) = self.voices.get(&id) {
                if voice.channel == channel {
                    channel_ids.push(id);
                }
            }
        }
        if channel_ids.is_empty() {
            return;
        }
        if self.spec.sostenuto.retrigger_policy == SostenutoRetriggerPolicy::ReleaseLatchOnRetrigger
        {
            for id in &channel_ids {
                if let Some(voice) = self.voices.get_mut(id) {
                    voice.sostenuto_latched = false;
                }
            }
        }
        match self.spec.same_pitch_policy {
            SamePitchPolicy::LayerPolyphonic => {}
            SamePitchPolicy::DampPrevious => {
                for id in channel_ids {
                    if let Some(voice) = self.voices.get_mut(&id) {
                        if !voice.sostenuto_latched {
                            voice.key_held = false;
                            voice.phase = VoicePhase::DampingCatchable;
                            voice.damping_started_ms = Some(self.current_ms);
                            voice.effective_decay_ms = self.spec.half_pedal.full_damp_decay_ms;
                        }
                    }
                }
            }
            SamePitchPolicy::StealLowestEnergy => {
                let mut target_id: Option<u64> = None;
                let mut min_energy = f64::INFINITY;
                for id in channel_ids {
                    if let Some(voice) = self.voices.get(&id) {
                        if voice.energy < min_energy {
                            min_energy = voice.energy;
                            target_id = Some(id);
                        }
                    }
                }
                if let Some(id) = target_id {
                    self.remove_voice_by_id(id);
                    self.total_voices_stolen = self.total_voices_stolen.saturating_add(1);
                }
            }
        }
    }

    fn enforce_voice_budget(&mut self) {
        while self.voices.len() >= self.spec.max_voices {
            let mut victim_id: Option<u64> = None;
            let mut victim_rank = (3u8, f64::INFINITY, u64::MAX);
            for (id, voice) in &self.voices {
                let priority = match voice.phase {
                    VoicePhase::DampingCatchable => 0u8,
                    VoicePhase::SustainedHalfPedal
                    | VoicePhase::SustainedFull
                    | VoicePhase::UndampedRingOut => 1u8,
                    VoicePhase::SostenutoHeld => 2u8,
                    VoicePhase::KeyHeld | VoicePhase::Stopped => 3u8,
                };
                let candidate = (priority, voice.energy, *id);
                if candidate.0 < victim_rank.0
                    || (candidate.0 == victim_rank.0 && candidate.1 < victim_rank.1)
                    || (candidate.0 == victim_rank.0
                        && candidate.1 == victim_rank.1
                        && candidate.2 < victim_rank.2)
                {
                    victim_rank = candidate;
                    victim_id = Some(*id);
                }
            }
            match victim_id {
                Some(id) => {
                    self.remove_voice_by_id(id);
                    self.total_voices_stolen = self.total_voices_stolen.saturating_add(1);
                }
                None => break,
            }
        }
    }

    fn release_key_for_voice(&mut self, voice_id: u64) {
        let now = self.current_ms;
        let damper_zone = self.damper_zone;
        let sustain_depth = self.sustain_depth;
        let pitch = match self.voices.get(&voice_id) {
            Some(v) => v.pitch,
            None => return,
        };
        let undamped = self.is_undamped_pitch(pitch);
        let pitch_scale = pitch_register_decay_scale(pitch);
        let sustained_tau = self.spec.half_pedal.full_sustain_decay_ms * pitch_scale;
        let eff_tau = self
            .spec
            .half_pedal
            .effective_decay_ms(sustain_depth, pitch);

        if let Some(voice) = self.voices.get_mut(&voice_id) {
            voice.key_held = false;
            voice.key_released_ms = Some(now);
            if undamped {
                voice.phase = VoicePhase::UndampedRingOut;
                voice.damping_started_ms = None;
                voice.effective_decay_ms = sustained_tau;
            } else if voice.sostenuto_latched {
                voice.phase = VoicePhase::SostenutoHeld;
                voice.damping_started_ms = None;
                voice.effective_decay_ms = sustained_tau;
            } else {
                match damper_zone {
                    DamperZone::FullySustained => {
                        voice.phase = VoicePhase::SustainedFull;
                        voice.damping_started_ms = None;
                        voice.effective_decay_ms = eff_tau;
                    }
                    DamperZone::HalfPedalPartial => {
                        voice.phase = VoicePhase::SustainedHalfPedal;
                        voice.damping_started_ms = None;
                        voice.effective_decay_ms = eff_tau;
                    }
                    DamperZone::FullyDamped | DamperZone::UndampedRegister => {
                        voice.phase = VoicePhase::DampingCatchable;
                        voice.damping_started_ms = Some(now);
                        voice.effective_decay_ms = eff_tau;
                    }
                }
            }
        }
    }

    fn apply_sustain_depth(&mut self, channel: u8, new_depth: f64) {
        let prev_zone = self.damper_zone;
        let prev_depth = self.sustain_depth;
        let next_zone = self.spec.half_pedal.classify_zone(new_depth, prev_zone);
        self.sustain_depth = new_depth;
        self.damper_zone = next_zone;

        let zone_changed = next_zone != prev_zone;
        if zone_changed && next_zone == DamperZone::HalfPedalPartial {
            self.total_half_pedal_entries = self.total_half_pedal_entries.saturating_add(1);
        }

        let is_pressing_upward = new_depth > prev_depth
            && new_depth >= self.spec.repedal.catch_engage_threshold
            && matches!(
                next_zone,
                DamperZone::HalfPedalPartial | DamperZone::FullySustained
            );

        let voice_ids: Vec<u64> = self.voices.keys().copied().collect();
        let mut affected_voices = 0usize;

        for id in voice_ids {
            let (v_channel, pitch, key_held, sostenuto_latched, phase) = match self.voices.get(&id)
            {
                Some(v) => (v.channel, v.pitch, v.key_held, v.sostenuto_latched, v.phase),
                None => continue,
            };
            if v_channel != channel || key_held || sostenuto_latched {
                continue;
            }
            if self.is_undamped_pitch(pitch) {
                continue;
            }

            affected_voices += 1;
            let eff_tau = self.spec.half_pedal.effective_decay_ms(new_depth, pitch);

            if phase == VoicePhase::DampingCatchable && is_pressing_upward {
                self.attempt_repedal_catch(id, next_zone, eff_tau);
            } else if let Some(voice) = self.voices.get_mut(&id) {
                match next_zone {
                    DamperZone::FullySustained => {
                        if voice.phase == VoicePhase::SustainedHalfPedal
                            || voice.phase == VoicePhase::SustainedFull
                        {
                            voice.phase = VoicePhase::SustainedFull;
                            voice.damping_started_ms = None;
                            voice.effective_decay_ms = eff_tau;
                        }
                    }
                    DamperZone::HalfPedalPartial => {
                        if voice.phase == VoicePhase::SustainedFull
                            || voice.phase == VoicePhase::SustainedHalfPedal
                        {
                            voice.phase = VoicePhase::SustainedHalfPedal;
                            voice.damping_started_ms = None;
                            voice.effective_decay_ms = eff_tau;
                        }
                    }
                    DamperZone::FullyDamped | DamperZone::UndampedRegister => {
                        if voice.phase == VoicePhase::SustainedFull
                            || voice.phase == VoicePhase::SustainedHalfPedal
                        {
                            voice.phase = VoicePhase::DampingCatchable;
                            voice.damping_started_ms = Some(self.current_ms);
                            voice.effective_decay_ms = eff_tau;
                        } else if voice.phase == VoicePhase::DampingCatchable {
                            voice.effective_decay_ms = eff_tau;
                        }
                    }
                }
            }
        }

        if zone_changed {
            self.zone_transitions.push(PedalTransitionRecord {
                timestamp_ms: self.current_ms,
                from_zone: prev_zone,
                to_zone: next_zone,
                pedal_depth: new_depth,
                affected_voices,
            });
        }
    }

    fn attempt_repedal_catch(&mut self, voice_id: u64, next_zone: DamperZone, eff_tau: f64) {
        let now = self.current_ms;
        let repedal = self.spec.repedal;
        let (pitch, energy_before, damping_started) = match self.voices.get(&voice_id) {
            Some(v) => (v.pitch, v.energy, v.damping_started_ms),
            None => return,
        };
        let elapsed = match damping_started {
            Some(start) => (now - start).max(0.0),
            None => 0.0,
        };

        if !repedal.repedal_enabled {
            self.total_repedal_catches_missed = self.total_repedal_catches_missed.saturating_add(1);
            self.catch_records.push(RepedalCatchRecord {
                timestamp_ms: now,
                voice_id,
                pitch,
                energy_before,
                energy_after: energy_before,
                damping_elapsed_ms: elapsed,
                outcome: CatchOutcome::DisabledByPolicy,
            });
            return;
        }

        if elapsed > repedal.max_catch_window_ms {
            self.total_repedal_catches_missed = self.total_repedal_catches_missed.saturating_add(1);
            self.catch_records.push(RepedalCatchRecord {
                timestamp_ms: now,
                voice_id,
                pitch,
                energy_before,
                energy_after: energy_before,
                damping_elapsed_ms: elapsed,
                outcome: CatchOutcome::MissedWindowExpired,
            });
            return;
        }

        if energy_before < repedal.min_catch_energy {
            self.total_repedal_catches_missed = self.total_repedal_catches_missed.saturating_add(1);
            self.catch_records.push(RepedalCatchRecord {
                timestamp_ms: now,
                voice_id,
                pitch,
                energy_before,
                energy_after: energy_before,
                damping_elapsed_ms: elapsed,
                outcome: CatchOutcome::MissedDecayed,
            });
            return;
        }

        let energy_after = clamp_unit(energy_before * (1.0 - repedal.catch_damping_loss));
        if let Some(voice) = self.voices.get_mut(&voice_id) {
            voice.energy = energy_after;
            voice.brightness = clamp_unit(voice.brightness * (1.0 - repedal.catch_brightness_loss));
            voice.damping_started_ms = None;
            voice.repedal_catch_count = voice.repedal_catch_count.saturating_add(1);
            voice.effective_decay_ms = eff_tau;
            voice.phase = match next_zone {
                DamperZone::FullySustained => VoicePhase::SustainedFull,
                _ => VoicePhase::SustainedHalfPedal,
            };
        }
        self.total_repedal_catches_succeeded =
            self.total_repedal_catches_succeeded.saturating_add(1);
        self.catch_records.push(RepedalCatchRecord {
            timestamp_ms: now,
            voice_id,
            pitch,
            energy_before,
            energy_after,
            damping_elapsed_ms: elapsed,
            outcome: CatchOutcome::Caught,
        });
    }

    fn engage_sostenuto(&mut self, channel: u8) {
        let now = self.current_ms;
        let policy = self.spec.sostenuto.latch_policy;
        let capture_sustain_only = self.spec.sostenuto.capture_sustain_only_voices;
        for voice in self.voices.values_mut() {
            if voice.channel != channel {
                continue;
            }
            let eligible_by_key = if voice.key_held {
                true
            } else {
                match policy {
                    SostenutoLatchPolicy::KeyDownOnly => false,
                    SostenutoLatchPolicy::KeyDownOrGraceWindowMs(grace_ms) => {
                        match voice.key_released_ms {
                            Some(rel_ms) => (now - rel_ms) <= f64::from(grace_ms),
                            None => false,
                        }
                    }
                }
            };
            let eligible_by_sustain = capture_sustain_only
                && matches!(
                    voice.phase,
                    VoicePhase::SustainedFull | VoicePhase::SustainedHalfPedal
                );
            if eligible_by_key || eligible_by_sustain {
                if !voice.sostenuto_latched {
                    voice.sostenuto_latched = true;
                    self.total_sostenuto_latches = self.total_sostenuto_latches.saturating_add(1);
                    if !voice.key_held {
                        let pitch_scale = pitch_register_decay_scale(voice.pitch);
                        voice.phase = VoicePhase::SostenutoHeld;
                        voice.damping_started_ms = None;
                        voice.effective_decay_ms =
                            self.spec.half_pedal.full_sustain_decay_ms * pitch_scale;
                    }
                }
            }
        }
    }

    fn release_sostenuto(&mut self, channel: u8) {
        let now = self.current_ms;
        let damper_zone = self.damper_zone;
        let sustain_depth = self.sustain_depth;
        let ids: Vec<u64> = self.voices.keys().copied().collect();
        for id in ids {
            let (v_channel, pitch, key_held, latched) = match self.voices.get(&id) {
                Some(v) => (v.channel, v.pitch, v.key_held, v.sostenuto_latched),
                None => continue,
            };
            if v_channel != channel || !latched {
                continue;
            }
            let undamped = self.is_undamped_pitch(pitch);
            let eff_tau = self
                .spec
                .half_pedal
                .effective_decay_ms(sustain_depth, pitch);
            let pitch_scale = pitch_register_decay_scale(pitch);
            let sustained_tau = self.spec.half_pedal.full_sustain_decay_ms * pitch_scale;
            if let Some(voice) = self.voices.get_mut(&id) {
                voice.sostenuto_latched = false;
                if key_held {
                    voice.phase = VoicePhase::KeyHeld;
                    voice.effective_decay_ms = sustained_tau;
                } else if undamped {
                    voice.phase = VoicePhase::UndampedRingOut;
                    voice.effective_decay_ms = sustained_tau;
                } else {
                    match damper_zone {
                        DamperZone::FullySustained => {
                            voice.phase = VoicePhase::SustainedFull;
                            voice.damping_started_ms = None;
                            voice.effective_decay_ms = eff_tau;
                        }
                        DamperZone::HalfPedalPartial => {
                            voice.phase = VoicePhase::SustainedHalfPedal;
                            voice.damping_started_ms = None;
                            voice.effective_decay_ms = eff_tau;
                        }
                        DamperZone::FullyDamped | DamperZone::UndampedRegister => {
                            voice.phase = VoicePhase::DampingCatchable;
                            voice.damping_started_ms = Some(now);
                            voice.effective_decay_ms = eff_tau;
                        }
                    }
                }
            }
        }
    }

    fn all_notes_off(&mut self, channel: u8) {
        let ids: Vec<u64> = self
            .voices
            .iter()
            .filter_map(|(id, v)| {
                if v.channel == channel && v.key_held {
                    Some(*id)
                } else {
                    None
                }
            })
            .collect();
        for id in ids {
            self.release_key_for_voice(id);
        }
    }

    fn all_sound_off(&mut self, channel: u8) {
        let ids: Vec<u64> = self
            .voices
            .iter()
            .filter_map(|(id, v)| {
                if v.channel == channel {
                    Some(*id)
                } else {
                    None
                }
            })
            .collect();
        for id in ids {
            self.remove_voice_by_id(id);
        }
    }

    fn reset_all_controllers(&mut self, channel: u8) {
        self.soft_depth = 0.0;
        if self.sostenuto_down {
            self.sostenuto_down = false;
            self.release_sostenuto(channel);
        }
        self.apply_sustain_depth(channel, 0.0);
    }

    fn remove_voice_by_id(&mut self, voice_id: u64) {
        if let Some(removed) = self.voices.remove(&voice_id) {
            let mut empty_pitch = false;
            if let Some(set) = self.pitch_index.get_mut(&removed.pitch) {
                set.remove(&voice_id);
                empty_pitch = set.is_empty();
            }
            if empty_pitch {
                self.pitch_index.remove(&removed.pitch);
            }
        }
    }
}

fn clamp_unit(value: f64) -> f64 {
    if value < 0.0 {
        0.0
    } else if value > 1.0 {
        1.0
    } else {
        value
    }
}

fn pitch_register_decay_scale(pitch: u8) -> f64 {
    let semitone_offset = f64::from(pitch) - REFERENCE_PITCH_MIDDLE_C;
    let raw = (-semitone_offset / 36.0).exp();
    raw.clamp(0.28, 2.20)
}

fn validate_channel(channel: u8) -> Result<(), PedalSpecError> {
    if channel > MAX_MIDI_CHANNEL {
        return Err(PedalSpecError::InvalidMidiChannel { channel });
    }
    Ok(())
}

fn validate_pitch(pitch: u8) -> Result<(), PedalSpecError> {
    if pitch > MAX_MIDI_DATA_7BIT {
        return Err(PedalSpecError::InvalidMidiPitch { pitch });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
