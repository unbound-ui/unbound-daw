use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET_BASIS_64: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME_64: u64 = 0x0000_0100_0000_01b3;
const LN_1000: f64 = 6.907_755_278_982_137;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_VALUE: u8 = 127;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_PPQ: u32 = 9_600;
const MIN_BPM_MILLI: u32 = 20_000;
const MAX_BPM_MILLI: u32 = 400_000;
const DEFAULT_PPQ: u32 = 960;
const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const DEFAULT_TEMPO_BPM_MILLI: u32 = 120_000;
const SILENCE_ENERGY_FLOOR: f64 = 0.0005;
const MAX_POLYPHONY_CAP: usize = 512;

pub fn default_ppq() -> u32 {
    DEFAULT_PPQ
}

pub fn default_sample_rate_hz() -> u32 {
    DEFAULT_SAMPLE_RATE_HZ
}

pub fn silence_energy_floor() -> f64 {
    SILENCE_ENERGY_FLOOR
}

#[derive(Debug, Clone, PartialEq)]
pub enum PianoPedalError {
    InvalidMidiChannel {
        channel: u8,
    },
    InvalidMidiNote {
        note: u8,
    },
    InvalidVelocity {
        velocity: u8,
    },
    InvalidCcValue {
        controller: u8,
        value: u8,
    },
    InvalidTimingParameter {
        field: &'static str,
        value: u32,
        min: u32,
        max: u32,
    },
    NonMonotonicTimestamp {
        previous_tick: u64,
        current_tick: u64,
    },
    InvalidHalfDamperThresholds {
        engage_cc: u8,
        sweet_spot_cc: u8,
        full_open_cc: u8,
    },
    InvalidSostenutoThresholds {
        release_cc: u8,
        engage_cc: u8,
    },
    InvalidParameter {
        field: &'static str,
        value: f64,
        constraint: &'static str,
    },
    InvalidPolyphonyLimit {
        max_voices: usize,
    },
    InvalidDamperlessStartNote {
        note: u8,
    },
    DecodeError {
        line_number: usize,
        detail: String,
    },
}

impl fmt::Display for PianoPedalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMidiChannel { channel } => {
                write!(f, "无效的 MIDI 通道编号：{channel}，允许范围为 0..=15")
            }
            Self::InvalidMidiNote { note } => {
                write!(f, "无效的 MIDI 音符编号：{note}，允许范围为 0..=127")
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "无效的 MIDI 力度值：{velocity}，允许范围为 0..=127")
            }
            Self::InvalidCcValue { controller, value } => write!(
                f,
                "控制器 CC{controller} 数值越界：{value}，允许范围为 0..=127"
            ),
            Self::InvalidTimingParameter {
                field,
                value,
                min,
                max,
            } => write!(
                f,
                "时间基准参数「{field}」越界：{value}，允许范围为 {min}..={max}"
            ),
            Self::NonMonotonicTimestamp {
                previous_tick,
                current_tick,
            } => write!(
                f,
                "事件时间戳发生倒退：当前刻度 {current_tick} 小于上一事件刻度 {previous_tick}"
            ),
            Self::InvalidHalfDamperThresholds {
                engage_cc,
                sweet_spot_cc,
                full_open_cc,
            } => write!(
                f,
                "半踏阈值顺序非法：起效点 {engage_cc}、半踏甜点 {sweet_spot_cc}、全开点 {full_open_cc} 需严格递增且不超过 127"
            ),
            Self::InvalidSostenutoThresholds {
                release_cc,
                engage_cc,
            } => write!(
                f,
                "选择延音踏板阈值非法：释放阈值 {release_cc} 必须小于触发阈值 {engage_cc} 且不超过 127"
            ),
            Self::InvalidParameter {
                field,
                value,
                constraint,
            } => write!(
                f,
                "物理阻尼参数「{field}」非法：{value:.4}（要求：{constraint}）"
            ),
            Self::InvalidPolyphonyLimit { max_voices } => write!(
                f,
                "最大复音数非法：{max_voices}，允许范围为 1..={MAX_POLYPHONY_CAP}"
            ),
            Self::InvalidDamperlessStartNote { note } => {
                write!(f, "无制音器高音区起始音符非法：{note}，允许范围为 72..=128")
            }
            Self::DecodeError {
                line_number,
                detail,
            } => write!(f, "配置文本第 {line_number} 行解析失败：{detail}"),
        }
    }
}

impl std::error::Error for PianoPedalError {}

fn check_f64_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
    constraint: &'static str,
) -> Result<(), PianoPedalError> {
    if !value.is_finite() || value < min || value > max {
        return Err(PianoPedalError::InvalidParameter {
            field,
            value,
            constraint,
        });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HalfDamperCurveKind {
    Linear,
    Logarithmic,
    Exponential,
    SmoothSCurve,
    ConcertGrandPiecewise,
}

impl HalfDamperCurveKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Logarithmic => "logarithmic",
            Self::Exponential => "exponential",
            Self::SmoothSCurve => "smooth_s_curve",
            Self::ConcertGrandPiecewise => "concert_grand_piecewise",
        }
    }

    pub fn from_str_tag(tag: &str) -> Option<Self> {
        match tag {
            "linear" => Some(Self::Linear),
            "logarithmic" => Some(Self::Logarithmic),
            "exponential" => Some(Self::Exponential),
            "smooth_s_curve" => Some(Self::SmoothSCurve),
            "concert_grand_piecewise" => Some(Self::ConcertGrandPiecewise),
            _ => None,
        }
    }

    pub fn chinese_label(self) -> &'static str {
        match self {
            Self::Linear => "线性阻尼曲线",
            Self::Logarithmic => "对数阻尼曲线",
            Self::Exponential => "指数阻尼曲线",
            Self::SmoothSCurve => "平滑 S 型阻尼曲线",
            Self::ConcertGrandPiecewise => "音乐会三角琴分段阻尼曲线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DamperZone {
    FullDamped,
    HalfPedalFriction,
    FullOpen,
    DamperlessRegister,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PedalDirection {
    Stationary,
    Depressing,
    Releasing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VoiceArbitrationPolicy {
    LowestResidualEnergy,
    OldestDamperSustained,
    OldestAny,
    ProtectBassAndSostenuto,
}

impl VoiceArbitrationPolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LowestResidualEnergy => "lowest_residual_energy",
            Self::OldestDamperSustained => "oldest_damper_sustained",
            Self::OldestAny => "oldest_any",
            Self::ProtectBassAndSostenuto => "protect_bass_and_sostenuto",
        }
    }

    pub fn from_str_tag(tag: &str) -> Option<Self> {
        match tag {
            "lowest_residual_energy" => Some(Self::LowestResidualEnergy),
            "oldest_damper_sustained" => Some(Self::OldestDamperSustained),
            "oldest_any" => Some(Self::OldestAny),
            "protect_bass_and_sostenuto" => Some(Self::ProtectBassAndSostenuto),
            _ => None,
        }
    }

    pub fn chinese_label(self) -> &'static str {
        match self {
            Self::LowestResidualEnergy => "优先回收最低残余弦振能量声部",
            Self::OldestDamperSustained => "优先回收最早的延音踏板保持声部",
            Self::OldestAny => "按最早起音顺序回收声部",
            Self::ProtectBassAndSostenuto => "保护低音区与选择延音声部后回收",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HalfDamperProfile {
    pub engage_threshold_cc: u8,
    pub half_pedal_sweet_spot_cc: u8,
    pub full_open_threshold_cc: u8,
    pub curve_kind: HalfDamperCurveKind,
    pub curve_exponent: f64,
    pub hysteresis_cc: u8,
    pub damperless_start_note: u8,
    pub full_damped_decay_ms: f64,
    pub half_pedaled_decay_ms: f64,
    pub free_string_decay_ms: f64,
    pub bass_decay_scale: f64,
    pub treble_decay_scale: f64,
}

impl HalfDamperProfile {
    pub fn concert_grand() -> Self {
        Self {
            engage_threshold_cc: 14,
            half_pedal_sweet_spot_cc: 64,
            full_open_threshold_cc: 112,
            curve_kind: HalfDamperCurveKind::ConcertGrandPiecewise,
            curve_exponent: 1.35,
            hysteresis_cc: 2,
            damperless_start_note: 92,
            full_damped_decay_ms: 36.0,
            half_pedaled_decay_ms: 460.0,
            free_string_decay_ms: 7200.0,
            bass_decay_scale: 1.7,
            treble_decay_scale: 0.48,
        }
    }

    pub fn upright_studio() -> Self {
        let mut p = Self::concert_grand();
        p.engage_threshold_cc = 18;
        p.half_pedal_sweet_spot_cc = 68;
        p.full_open_threshold_cc = 110;
        p.curve_kind = HalfDamperCurveKind::SmoothSCurve;
        p.curve_exponent = 1.15;
        p.hysteresis_cc = 3;
        p.damperless_start_note = 90;
        p.full_damped_decay_ms = 44.0;
        p.half_pedaled_decay_ms = 340.0;
        p.free_string_decay_ms = 5200.0;
        p.bass_decay_scale = 1.45;
        p.treble_decay_scale = 0.55;
        p
    }

    pub fn validate(&self) -> Result<(), PianoPedalError> {
        if self.engage_threshold_cc > MAX_MIDI_VALUE
            || self.half_pedal_sweet_spot_cc > MAX_MIDI_VALUE
            || self.full_open_threshold_cc > MAX_MIDI_VALUE
            || self.engage_threshold_cc >= self.half_pedal_sweet_spot_cc
            || self.half_pedal_sweet_spot_cc >= self.full_open_threshold_cc
        {
            return Err(PianoPedalError::InvalidHalfDamperThresholds {
                engage_cc: self.engage_threshold_cc,
                sweet_spot_cc: self.half_pedal_sweet_spot_cc,
                full_open_cc: self.full_open_threshold_cc,
            });
        }
        check_f64_range(
            "curve_exponent",
            self.curve_exponent,
            0.25,
            4.0,
            "范围 0.25..=4.0",
        )?;
        if self.hysteresis_cc > 16 {
            return Err(PianoPedalError::InvalidCcValue {
                controller: 64,
                value: self.hysteresis_cc,
            });
        }
        if self.damperless_start_note < 72 || self.damperless_start_note > 128 {
            return Err(PianoPedalError::InvalidDamperlessStartNote {
                note: self.damperless_start_note,
            });
        }
        check_f64_range(
            "full_damped_decay_ms",
            self.full_damped_decay_ms,
            1.0,
            1000.0,
            "范围 1.0..=1000.0 ms",
        )?;
        check_f64_range(
            "half_pedaled_decay_ms",
            self.half_pedaled_decay_ms,
            self.full_damped_decay_ms + 1.0,
            10_000.0,
            "必须大于全阻尼衰减时间",
        )?;
        check_f64_range(
            "free_string_decay_ms",
            self.free_string_decay_ms,
            self.half_pedaled_decay_ms + 1.0,
            60_000.0,
            "必须大于半踏衰减时间",
        )?;
        check_f64_range(
            "bass_decay_scale",
            self.bass_decay_scale,
            0.1,
            4.0,
            "范围 0.1..=4.0",
        )?;
        check_f64_range(
            "treble_decay_scale",
            self.treble_decay_scale,
            0.1,
            4.0,
            "范围 0.1..=4.0",
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RePedalConfig {
    pub enabled: bool,
    pub catch_window_ms: f64,
    pub min_residual_energy: f64,
    pub energy_retention_ratio: f64,
    pub hf_loss_per_recatch: f64,
    pub max_recatch_count: u8,
}

impl RePedalConfig {
    pub fn concert_grand() -> Self {
        Self {
            enabled: true,
            catch_window_ms: 180.0,
            min_residual_energy: 0.015,
            energy_retention_ratio: 0.88,
            hf_loss_per_recatch: 0.14,
            max_recatch_count: 6,
        }
    }

    pub fn validate(&self) -> Result<(), PianoPedalError> {
        check_f64_range(
            "catch_window_ms",
            self.catch_window_ms,
            1.0,
            2000.0,
            "范围 1.0..=2000.0 ms",
        )?;
        check_f64_range(
            "min_residual_energy",
            self.min_residual_energy,
            0.0001,
            0.99,
            "范围 0.0001..=0.99",
        )?;
        check_f64_range(
            "energy_retention_ratio",
            self.energy_retention_ratio,
            0.05,
            1.0,
            "范围 0.05..=1.0",
        )?;
        check_f64_range(
            "hf_loss_per_recatch",
            self.hf_loss_per_recatch,
            0.0,
            0.75,
            "范围 0.0..=0.75",
        )?;
        if self.max_recatch_count == 0 || self.max_recatch_count > 32 {
            return Err(PianoPedalError::InvalidParameter {
                field: "max_recatch_count",
                value: f64::from(self.max_recatch_count),
                constraint: "范围 1..=32",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SostenutoConfig {
    pub enabled: bool,
    pub engage_threshold_cc: u8,
    pub release_threshold_cc: u8,
    pub capture_damper_held_notes: bool,
    pub allow_retrigger_inside_sostenuto: bool,
    pub sostenuto_release_decay_ms: f64,
}

impl SostenutoConfig {
    pub fn concert_grand() -> Self {
        Self {
            enabled: true,
            engage_threshold_cc: 64,
            release_threshold_cc: 52,
            capture_damper_held_notes: false,
            allow_retrigger_inside_sostenuto: true,
            sostenuto_release_decay_ms: 48.0,
        }
    }

    pub fn validate(&self) -> Result<(), PianoPedalError> {
        if self.engage_threshold_cc > MAX_MIDI_VALUE
            || self.release_threshold_cc > MAX_MIDI_VALUE
            || self.release_threshold_cc >= self.engage_threshold_cc
        {
            return Err(PianoPedalError::InvalidSostenutoThresholds {
                release_cc: self.release_threshold_cc,
                engage_cc: self.engage_threshold_cc,
            });
        }
        check_f64_range(
            "sostenuto_release_decay_ms",
            self.sostenuto_release_decay_ms,
            1.0,
            5000.0,
            "范围 1.0..=5000.0 ms",
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct UnaCordaConfig {
    pub enabled: bool,
    pub continuous_cc67: bool,
    pub engage_threshold_cc: u8,
    pub level_attenuation_db: f64,
    pub brightness_tilt: f64,
    pub attack_softening_ms: f64,
    pub sympathetic_coupling_boost: f64,
}

impl UnaCordaConfig {
    pub fn concert_grand() -> Self {
        Self {
            enabled: true,
            continuous_cc67: true,
            engage_threshold_cc: 64,
            level_attenuation_db: -4.5,
            brightness_tilt: 0.34,
            attack_softening_ms: 4.2,
            sympathetic_coupling_boost: 0.18,
        }
    }

    pub fn validate(&self) -> Result<(), PianoPedalError> {
        if self.engage_threshold_cc == 0 || self.engage_threshold_cc > MAX_MIDI_VALUE {
            return Err(PianoPedalError::InvalidCcValue {
                controller: 67,
                value: self.engage_threshold_cc,
            });
        }
        check_f64_range(
            "level_attenuation_db",
            self.level_attenuation_db,
            -18.0,
            0.0,
            "范围 -18.0..=0.0 dB",
        )?;
        check_f64_range(
            "brightness_tilt",
            self.brightness_tilt,
            0.0,
            0.9,
            "范围 0.0..=0.9",
        )?;
        check_f64_range(
            "attack_softening_ms",
            self.attack_softening_ms,
            0.0,
            40.0,
            "范围 0.0..=40.0 ms",
        )?;
        check_f64_range(
            "sympathetic_coupling_boost",
            self.sympathetic_coupling_boost,
            0.0,
            1.0,
            "范围 0.0..=1.0",
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PianoPedalSpecConfig {
    pub ppq: u32,
    pub sample_rate_hz: u32,
    pub tempo_bpm_milli: u32,
    pub max_polyphony: usize,
    pub sympathetic_resonance_gain: f64,
    pub half_damper: HalfDamperProfile,
    pub re_pedal: RePedalConfig,
    pub sostenuto: SostenutoConfig,
    pub una_corda: UnaCordaConfig,
    pub arbitration: VoiceArbitrationPolicy,
}

impl PianoPedalSpecConfig {
    pub fn concert_grand() -> Self {
        Self {
            ppq: DEFAULT_PPQ,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            tempo_bpm_milli: DEFAULT_TEMPO_BPM_MILLI,
            max_polyphony: 64,
            sympathetic_resonance_gain: 0.24,
            half_damper: HalfDamperProfile::concert_grand(),
            re_pedal: RePedalConfig::concert_grand(),
            sostenuto: SostenutoConfig::concert_grand(),
            una_corda: UnaCordaConfig::concert_grand(),
            arbitration: VoiceArbitrationPolicy::ProtectBassAndSostenuto,
        }
    }

    pub fn upright_studio() -> Self {
        let mut cfg = Self::concert_grand();
        cfg.max_polyphony = 48;
        cfg.sympathetic_resonance_gain = 0.16;
        cfg.half_damper = HalfDamperProfile::upright_studio();
        cfg.re_pedal.catch_window_ms = 140.0;
        cfg.re_pedal.max_recatch_count = 4;
        cfg.sostenuto.enabled = false;
        cfg.una_corda.continuous_cc67 = false;
        cfg.una_corda.level_attenuation_db = -3.2;
        cfg.arbitration = VoiceArbitrationPolicy::OldestDamperSustained;
        cfg
    }

    pub fn validate(&self) -> Result<(), PianoPedalError> {
        if self.ppq == 0 || self.ppq > MAX_PPQ {
            return Err(PianoPedalError::InvalidTimingParameter {
                field: "ppq",
                value: self.ppq,
                min: 1,
                max: MAX_PPQ,
            });
        }
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(PianoPedalError::InvalidTimingParameter {
                field: "sample_rate_hz",
                value: self.sample_rate_hz,
                min: MIN_SAMPLE_RATE_HZ,
                max: MAX_SAMPLE_RATE_HZ,
            });
        }
        if self.tempo_bpm_milli < MIN_BPM_MILLI || self.tempo_bpm_milli > MAX_BPM_MILLI {
            return Err(PianoPedalError::InvalidTimingParameter {
                field: "tempo_bpm_milli",
                value: self.tempo_bpm_milli,
                min: MIN_BPM_MILLI,
                max: MAX_BPM_MILLI,
            });
        }
        if self.max_polyphony == 0 || self.max_polyphony > MAX_POLYPHONY_CAP {
            return Err(PianoPedalError::InvalidPolyphonyLimit {
                max_voices: self.max_polyphony,
            });
        }
        check_f64_range(
            "sympathetic_resonance_gain",
            self.sympathetic_resonance_gain,
            0.0,
            1.0,
            "范围 0.0..=1.0",
        )?;
        self.half_damper.validate()?;
        self.re_pedal.validate()?;
        self.sostenuto.validate()?;
        self.una_corda.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DamperEvaluation {
    pub normalized_lift: f64,
    pub zone: DamperZone,
    pub effective_decay_ms: f64,
    pub damping_rate_per_ms: f64,
    pub hf_damping_multiplier: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnaCordaEvaluation {
    pub shift_amount: f64,
    pub gain_linear: f64,
    pub brightness_factor: f64,
    pub attack_extension_ms: f64,
    pub coupled_resonance_factor: f64,
}

pub fn tick_delta_to_ms(delta_ticks: u64, ppq: u32, tempo_bpm_milli: u32) -> f64 {
    if delta_ticks == 0 || ppq == 0 || tempo_bpm_milli == 0 {
        return 0.0;
    }
    let numerator = u128::from(delta_ticks) * 60_000_000_u128;
    let denominator = u128::from(ppq) * u128::from(tempo_bpm_milli);
    (numerator as f64) / (denominator as f64)
}

pub fn register_decay_scale(profile: &HalfDamperProfile, note: u8) -> f64 {
    let ratio = (f64::from(note.clamp(21, 108)) - 21.0) / 87.0;
    profile.bass_decay_scale + (profile.treble_decay_scale - profile.bass_decay_scale) * ratio
}

pub fn shape_half_damper_lift(profile: &HalfDamperProfile, raw_fraction: f64) -> f64 {
    let t = raw_fraction.clamp(0.0, 1.0);
    match profile.curve_kind {
        HalfDamperCurveKind::Linear => t,
        HalfDamperCurveKind::Exponential => t.powf(profile.curve_exponent),
        HalfDamperCurveKind::Logarithmic => {
            let k = 1.0 + 8.0 * profile.curve_exponent;
            (1.0 + k * t).ln() / (1.0 + k).ln()
        }
        HalfDamperCurveKind::SmoothSCurve => {
            let s = t * t * (3.0 - 2.0 * t);
            s.powf(profile.curve_exponent.clamp(0.5, 2.5))
        }
        HalfDamperCurveKind::ConcertGrandPiecewise => {
            let span =
                f64::from(profile.full_open_threshold_cc - profile.engage_threshold_cc).max(1.0);
            let sweet = (f64::from(profile.half_pedal_sweet_spot_cc - profile.engage_threshold_cc)
                / span)
                .clamp(0.15, 0.85);
            if t <= sweet {
                0.42 * (t / sweet).powf(profile.curve_exponent)
            } else {
                let local = (t - sweet) / (1.0 - sweet);
                0.42 + 0.58 * (1.0 - (1.0 - local).powf(1.0 / profile.curve_exponent.max(0.5)))
            }
        }
    }
}

pub fn evaluate_half_damper(
    profile: &HalfDamperProfile,
    note: u8,
    effective_cc64: u8,
) -> DamperEvaluation {
    let reg = register_decay_scale(profile, note);
    if note >= profile.damperless_start_note {
        let decay_ms = profile.free_string_decay_ms * reg;
        return DamperEvaluation {
            normalized_lift: 1.0,
            zone: DamperZone::DamperlessRegister,
            effective_decay_ms: decay_ms,
            damping_rate_per_ms: LN_1000 / decay_ms,
            hf_damping_multiplier: 1.08,
        };
    }
    if effective_cc64 <= profile.engage_threshold_cc {
        let decay_ms = profile.full_damped_decay_ms * reg.clamp(0.65, 1.35);
        return DamperEvaluation {
            normalized_lift: 0.0,
            zone: DamperZone::FullDamped,
            effective_decay_ms: decay_ms,
            damping_rate_per_ms: LN_1000 / decay_ms,
            hf_damping_multiplier: 2.6,
        };
    }
    if effective_cc64 >= profile.full_open_threshold_cc {
        let decay_ms = profile.free_string_decay_ms * reg;
        return DamperEvaluation {
            normalized_lift: 1.0,
            zone: DamperZone::FullOpen,
            effective_decay_ms: decay_ms,
            damping_rate_per_ms: LN_1000 / decay_ms,
            hf_damping_multiplier: 1.12,
        };
    }
    let span = f64::from(profile.full_open_threshold_cc - profile.engage_threshold_cc);
    let lift = shape_half_damper_lift(
        profile,
        f64::from(effective_cc64 - profile.engage_threshold_cc) / span,
    );
    let (a, b, u) = if lift <= 0.5 {
        (
            profile.full_damped_decay_ms,
            profile.half_pedaled_decay_ms,
            lift * 2.0,
        )
    } else {
        (
            profile.half_pedaled_decay_ms,
            profile.free_string_decay_ms,
            (lift - 0.5) * 2.0,
        )
    };
    let effective_decay_ms = (a.ln() + (b.ln() - a.ln()) * u).exp() * reg;
    DamperEvaluation {
        normalized_lift: lift,
        zone: DamperZone::HalfPedalFriction,
        effective_decay_ms,
        damping_rate_per_ms: LN_1000 / effective_decay_ms,
        hf_damping_multiplier: 2.4 - 1.25 * lift,
    }
}

pub fn evaluate_una_corda(config: &UnaCordaConfig, cc67: u8) -> UnaCordaEvaluation {
    if !config.enabled {
        return UnaCordaEvaluation {
            shift_amount: 0.0,
            gain_linear: 1.0,
            brightness_factor: 1.0,
            attack_extension_ms: 0.0,
            coupled_resonance_factor: 1.0,
        };
    }
    let shift = if config.continuous_cc67 {
        f64::from(cc67.min(MAX_MIDI_VALUE)) / f64::from(MAX_MIDI_VALUE)
    } else if cc67 >= config.engage_threshold_cc {
        1.0
    } else {
        0.0
    };
    UnaCordaEvaluation {
        shift_amount: shift,
        gain_linear: 10.0_f64.powf((config.level_attenuation_db * shift) / 20.0),
        brightness_factor: (1.0 - config.brightness_tilt * shift).clamp(0.1, 1.0),
        attack_extension_ms: config.attack_softening_ms * shift,
        coupled_resonance_factor: 1.0 + config.sympathetic_coupling_boost * shift,
    }
}

pub fn advance_string_energy(
    energy: f64,
    brightness: f64,
    dt_ms: f64,
    damping_rate_per_ms: f64,
    hf_mult: f64,
) -> (f64, f64) {
    if dt_ms <= 0.0 || energy <= 0.0 {
        return (energy.max(0.0), brightness.clamp(0.0, 1.0));
    }
    let next_e = (energy * (-damping_rate_per_ms * dt_ms).exp()).clamp(0.0, 1.0);
    let next_b =
        (brightness * (-damping_rate_per_ms * hf_mult * 0.35 * dt_ms).exp()).clamp(0.0, 1.0);
    (next_e, next_b)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiPedalEventKind {
    NoteOn {
        channel: u8,
        note: u8,
        velocity: u8,
    },
    NoteOff {
        channel: u8,
        note: u8,
        release_velocity: u8,
    },
    DamperPedalCc64 {
        channel: u8,
        value: u8,
    },
    SostenutoPedalCc66 {
        channel: u8,
        value: u8,
    },
    UnaCordaPedalCc67 {
        channel: u8,
        value: u8,
    },
    AllSoundOffCc120 {
        channel: u8,
    },
    ResetAllControllersCc121 {
        channel: u8,
    },
    AllNotesOffCc123 {
        channel: u8,
    },
}

impl MidiPedalEventKind {
    pub fn channel(&self) -> u8 {
        match *self {
            Self::NoteOn { channel, .. }
            | Self::NoteOff { channel, .. }
            | Self::DamperPedalCc64 { channel, .. }
            | Self::SostenutoPedalCc66 { channel, .. }
            | Self::UnaCordaPedalCc67 { channel, .. }
            | Self::AllSoundOffCc120 { channel }
            | Self::ResetAllControllersCc121 { channel }
            | Self::AllNotesOffCc123 { channel } => channel,
        }
    }

    pub fn validate(&self) -> Result<(), PianoPedalError> {
        let ch = self.channel();
        if ch > MAX_MIDI_CHANNEL {
            return Err(PianoPedalError::InvalidMidiChannel { channel: ch });
        }
        match *self {
            Self::NoteOn { note, velocity, .. } => {
                if note > MAX_MIDI_VALUE {
                    return Err(PianoPedalError::InvalidMidiNote { note });
                }
                if velocity > MAX_MIDI_VALUE {
                    return Err(PianoPedalError::InvalidVelocity { velocity });
                }
            }
            Self::NoteOff {
                note,
                release_velocity,
                ..
            } => {
                if note > MAX_MIDI_VALUE {
                    return Err(PianoPedalError::InvalidMidiNote { note });
                }
                if release_velocity > MAX_MIDI_VALUE {
                    return Err(PianoPedalError::InvalidVelocity {
                        velocity: release_velocity,
                    });
                }
            }
            Self::DamperPedalCc64 { value, .. } if value > MAX_MIDI_VALUE => {
                return Err(PianoPedalError::InvalidCcValue {
                    controller: 64,
                    value,
                });
            }
            Self::SostenutoPedalCc66 { value, .. } if value > MAX_MIDI_VALUE => {
                return Err(PianoPedalError::InvalidCcValue {
                    controller: 66,
                    value,
                });
            }
            Self::UnaCordaPedalCc67 { value, .. } if value > MAX_MIDI_VALUE => {
                return Err(PianoPedalError::InvalidCcValue {
                    controller: 67,
                    value,
                });
            }
            _ => {}
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimedPedalEvent {
    pub tick: u64,
    pub sequence: u32,
    pub kind: MidiPedalEventKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VoiceHoldState {
    KeyHeld,
    SostenutoLatched,
    DamperSustained,
    HalfPedalDecaying,
    DamperReleasing,
    DamperlessFreeDecay,
    ReleasedSilent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VoiceArbitrationReason {
    KeyPressTrigger,
    SameNoteRetrigger,
    DamperOpenHold,
    HalfPedalPartialHold,
    RePedalRecatch,
    SostenutoSnapshotCapture,
    SostenutoReleaseArbitration,
    DamperDropRelease,
    DamperlessRegisterBypass,
    PolyphonySteal,
    NaturalSilenceTermination,
    ChannelReset,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VoiceTransitionRecord {
    pub tick: u64,
    pub voice_id: u64,
    pub channel: u8,
    pub note: u8,
    pub from_state: Option<VoiceHoldState>,
    pub to_state: VoiceHoldState,
    pub reason: VoiceArbitrationReason,
    pub residual_energy: f64,
    pub brightness: f64,
    pub effective_decay_ms: f64,
}

impl VoiceTransitionRecord {
    fn from_voice(
        tick: u64,
        v: &ActivePianoVoice,
        from_state: Option<VoiceHoldState>,
        to_state: VoiceHoldState,
        reason: VoiceArbitrationReason,
        effective_decay_ms: f64,
    ) -> Self {
        Self {
            tick,
            voice_id: v.voice_id,
            channel: v.channel,
            note: v.note,
            from_state,
            to_state,
            reason,
            residual_energy: v.energy,
            brightness: v.brightness,
            effective_decay_ms,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActivePianoVoice {
    pub voice_id: u64,
    pub channel: u8,
    pub note: u8,
    pub onset_tick: u64,
    pub velocity: u8,
    pub key_down: bool,
    pub sostenuto_captured: bool,
    pub hold_state: VoiceHoldState,
    pub energy: f64,
    pub brightness: f64,
    pub una_corda_gain: f64,
    pub una_corda_attack_ms: f64,
    pub damper_release_started_tick: Option<u64>,
    pub recatch_count: u8,
    pub last_updated_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SostenutoSnapshot {
    pub engaged: bool,
    pub captured_tick: Option<u64>,
    pub captured_voice_ids: BTreeSet<u64>,
    pub captured_notes: BTreeSet<(u8, u8)>,
}

impl SostenutoSnapshot {
    fn empty() -> Self {
        Self {
            engaged: false,
            captured_tick: None,
            captured_voice_ids: BTreeSet::new(),
            captured_notes: BTreeSet::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelPedalState {
    pub channel: u8,
    pub raw_cc64: u8,
    pub effective_cc64: u8,
    pub cc64_direction: PedalDirection,
    pub raw_cc66: u8,
    pub sostenuto: SostenutoSnapshot,
    pub raw_cc67: u8,
    pub una_corda_eval: UnaCordaEvaluation,
}

impl ChannelPedalState {
    fn new(channel: u8, una_cfg: &UnaCordaConfig) -> Self {
        Self {
            channel,
            raw_cc64: 0,
            effective_cc64: 0,
            cc64_direction: PedalDirection::Stationary,
            raw_cc66: 0,
            sostenuto: SostenutoSnapshot::empty(),
            raw_cc67: 0,
            una_corda_eval: evaluate_una_corda(una_cfg, 0),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PedalSimulationSummary {
    pub processed_events: usize,
    pub final_tick: u64,
    pub active_voice_count: usize,
    pub transition_count: usize,
    pub recatch_event_count: u64,
    pub sostenuto_capture_count: u64,
    pub stolen_voice_count: u64,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PedalDiagnosticReport {
    pub current_tick: u64,
    pub active_voices: usize,
    pub state_counts: BTreeMap<VoiceHoldState, usize>,
    pub recatch_event_count: u64,
    pub sostenuto_capture_count: u64,
    pub stolen_voice_count: u64,
    pub fingerprint_fnv1a64: u64,
    pub chinese_summary: String,
}

#[derive(Debug, Clone)]
pub struct PianoPedalStateMachine {
    config: PianoPedalSpecConfig,
    current_tick: u64,
    next_voice_id: u64,
    channels: BTreeMap<u8, ChannelPedalState>,
    voices: BTreeMap<u64, ActivePianoVoice>,
    transitions: Vec<VoiceTransitionRecord>,
    stolen_voice_count: u64,
    recatch_event_count: u64,
    sostenuto_capture_count: u64,
}

impl PianoPedalStateMachine {
    pub fn new(config: PianoPedalSpecConfig) -> Result<Self, PianoPedalError> {
        config.validate()?;
        Ok(Self {
            config,
            current_tick: 0,
            next_voice_id: 1,
            channels: BTreeMap::new(),
            voices: BTreeMap::new(),
            transitions: Vec::new(),
            stolen_voice_count: 0,
            recatch_event_count: 0,
            sostenuto_capture_count: 0,
        })
    }

    pub fn active_voices(&self) -> &BTreeMap<u64, ActivePianoVoice> {
        &self.voices
    }

    pub fn transitions(&self) -> &[VoiceTransitionRecord] {
        &self.transitions
    }

    pub fn channel_state(&self, channel: u8) -> Option<&ChannelPedalState> {
        self.channels.get(&channel)
    }

    fn ensure_channel_state(&mut self, channel: u8) -> &mut ChannelPedalState {
        let una_cfg = self.config.una_corda.clone();
        self.channels
            .entry(channel)
            .or_insert_with(|| ChannelPedalState::new(channel, &una_cfg))
    }

    fn effective_cc64(&self, channel: u8) -> u8 {
        self.channels.get(&channel).map_or(0, |s| s.effective_cc64)
    }

    fn voice_decay_profile(&self, voice: &ActivePianoVoice) -> (f64, f64, f64) {
        let reg = register_decay_scale(&self.config.half_damper, voice.note);
        match voice.hold_state {
            VoiceHoldState::KeyHeld
            | VoiceHoldState::SostenutoLatched
            | VoiceHoldState::DamperSustained
            | VoiceHoldState::DamperlessFreeDecay => {
                let d = self.config.half_damper.free_string_decay_ms * reg;
                (d, LN_1000 / d, 1.1)
            }
            VoiceHoldState::HalfPedalDecaying => {
                let eval = evaluate_half_damper(
                    &self.config.half_damper,
                    voice.note,
                    self.effective_cc64(voice.channel),
                );
                (
                    eval.effective_decay_ms,
                    eval.damping_rate_per_ms,
                    eval.hf_damping_multiplier,
                )
            }
            VoiceHoldState::DamperReleasing => {
                let d = self.config.half_damper.full_damped_decay_ms * reg.clamp(0.65, 1.35);
                (d, LN_1000 / d, 2.6)
            }
            VoiceHoldState::ReleasedSilent => (1.0, LN_1000, 3.0),
        }
    }

    pub fn advance_to_tick(
        &mut self,
        target_tick: u64,
    ) -> Result<Vec<VoiceTransitionRecord>, PianoPedalError> {
        if target_tick < self.current_tick {
            return Err(PianoPedalError::NonMonotonicTimestamp {
                previous_tick: self.current_tick,
                current_tick: target_tick,
            });
        }
        let delta = target_tick - self.current_tick;
        if delta == 0 {
            return Ok(Vec::new());
        }
        let dt_ms = tick_delta_to_ms(delta, self.config.ppq, self.config.tempo_bpm_milli);
        let mut emitted = Vec::new();
        let mut silent_ids = Vec::new();
        let voice_ids: Vec<u64> = self.voices.keys().copied().collect();
        for vid in voice_ids {
            let Some(decay) = self.voices.get(&vid).map(|v| self.voice_decay_profile(v)) else {
                continue;
            };
            if let Some(voice) = self.voices.get_mut(&vid) {
                let (e, b) =
                    advance_string_energy(voice.energy, voice.brightness, dt_ms, decay.1, decay.2);
                voice.energy = e;
                voice.brightness = b;
                voice.last_updated_tick = target_tick;
                if voice.energy <= SILENCE_ENERGY_FLOOR && !voice.key_down {
                    let prev = voice.hold_state;
                    voice.hold_state = VoiceHoldState::ReleasedSilent;
                    emitted.push(VoiceTransitionRecord::from_voice(
                        target_tick,
                        voice,
                        Some(prev),
                        VoiceHoldState::ReleasedSilent,
                        VoiceArbitrationReason::NaturalSilenceTermination,
                        decay.0,
                    ));
                    silent_ids.push(vid);
                }
            }
        }
        for vid in silent_ids {
            self.voices.remove(&vid);
            for ch_state in self.channels.values_mut() {
                ch_state.sostenuto.captured_voice_ids.remove(&vid);
            }
        }
        self.current_tick = target_tick;
        self.transitions.extend(emitted.iter().cloned());
        Ok(emitted)
    }

    fn select_victim_voice_id(&self) -> Option<u64> {
        let rank = |s: VoiceHoldState| -> u8 {
            match s {
                VoiceHoldState::DamperReleasing | VoiceHoldState::ReleasedSilent => 0,
                VoiceHoldState::HalfPedalDecaying => 1,
                VoiceHoldState::DamperSustained => 2,
                VoiceHoldState::DamperlessFreeDecay => 3,
                VoiceHoldState::SostenutoLatched => 6,
                VoiceHoldState::KeyHeld => 8,
            }
        };
        match self.config.arbitration {
            VoiceArbitrationPolicy::LowestResidualEnergy => self
                .voices
                .values()
                .min_by(|a, b| {
                    a.energy
                        .total_cmp(&b.energy)
                        .then_with(|| a.onset_tick.cmp(&b.onset_tick))
                        .then_with(|| a.voice_id.cmp(&b.voice_id))
                })
                .map(|v| v.voice_id),
            VoiceArbitrationPolicy::OldestAny => self
                .voices
                .values()
                .min_by(|a, b| {
                    a.onset_tick
                        .cmp(&b.onset_tick)
                        .then_with(|| a.voice_id.cmp(&b.voice_id))
                })
                .map(|v| v.voice_id),
            VoiceArbitrationPolicy::OldestDamperSustained => self
                .voices
                .values()
                .min_by(|a, b| {
                    rank(a.hold_state)
                        .cmp(&rank(b.hold_state))
                        .then_with(|| a.onset_tick.cmp(&b.onset_tick))
                        .then_with(|| a.voice_id.cmp(&b.voice_id))
                })
                .map(|v| v.voice_id),
            VoiceArbitrationPolicy::ProtectBassAndSostenuto => self
                .voices
                .values()
                .min_by(|a, b| {
                    (rank(a.hold_state) + u8::from(a.note < 48) * 2)
                        .cmp(&(rank(b.hold_state) + u8::from(b.note < 48) * 2))
                        .then_with(|| a.energy.total_cmp(&b.energy))
                        .then_with(|| a.onset_tick.cmp(&b.onset_tick))
                        .then_with(|| a.voice_id.cmp(&b.voice_id))
                })
                .map(|v| v.voice_id),
        }
    }

    fn resolve_released_state(
        &self,
        note: u8,
        sostenuto_captured: bool,
        cc64: u8,
    ) -> (VoiceHoldState, VoiceArbitrationReason, f64) {
        let eval = evaluate_half_damper(&self.config.half_damper, note, cc64);
        if note >= self.config.half_damper.damperless_start_note {
            return (
                VoiceHoldState::DamperlessFreeDecay,
                VoiceArbitrationReason::DamperlessRegisterBypass,
                eval.effective_decay_ms,
            );
        }
        if sostenuto_captured {
            let decay = self.config.half_damper.free_string_decay_ms
                * register_decay_scale(&self.config.half_damper, note);
            return (
                VoiceHoldState::SostenutoLatched,
                VoiceArbitrationReason::SostenutoSnapshotCapture,
                decay,
            );
        }
        match eval.zone {
            DamperZone::FullOpen => (
                VoiceHoldState::DamperSustained,
                VoiceArbitrationReason::DamperOpenHold,
                eval.effective_decay_ms,
            ),
            DamperZone::HalfPedalFriction => (
                VoiceHoldState::HalfPedalDecaying,
                VoiceArbitrationReason::HalfPedalPartialHold,
                eval.effective_decay_ms,
            ),
            DamperZone::FullDamped => (
                VoiceHoldState::DamperReleasing,
                VoiceArbitrationReason::DamperDropRelease,
                eval.effective_decay_ms,
            ),
            DamperZone::DamperlessRegister => (
                VoiceHoldState::DamperlessFreeDecay,
                VoiceArbitrationReason::DamperlessRegisterBypass,
                eval.effective_decay_ms,
            ),
        }
    }

    fn handle_note_on(
        &mut self,
        tick: u64,
        channel: u8,
        note: u8,
        velocity: u8,
    ) -> Vec<VoiceTransitionRecord> {
        if velocity == 0 {
            return self.handle_note_off(tick, channel, note);
        }
        let mut emitted = Vec::new();
        let una = self.ensure_channel_state(channel).una_corda_eval;
        let vel_norm = f64::from(velocity) / f64::from(MAX_MIDI_VALUE);
        let init_e = vel_norm.powf(0.85).clamp(0.05, 1.0) * una.gain_linear;
        let init_b = ((0.35 + 0.65 * vel_norm) * una.brightness_factor).clamp(0.05, 1.0);
        let free_decay = self.config.half_damper.free_string_decay_ms
            * register_decay_scale(&self.config.half_damper, note);

        let existing = self
            .voices
            .values()
            .filter(|v| v.channel == channel && v.note == note)
            .max_by_key(|v| v.voice_id)
            .map(|v| v.voice_id);
        if let Some(vid) = existing
            && let Some(v) = self.voices.get_mut(&vid)
        {
            let prev = v.hold_state;
            v.velocity = velocity;
            v.key_down = true;
            v.sostenuto_captured =
                v.sostenuto_captured && self.config.sostenuto.allow_retrigger_inside_sostenuto;
            v.hold_state = VoiceHoldState::KeyHeld;
            v.energy = (v.energy * 0.25 + init_e).min(1.0);
            v.brightness = init_b;
            v.una_corda_gain = una.gain_linear;
            v.una_corda_attack_ms = una.attack_extension_ms;
            v.damper_release_started_tick = None;
            v.last_updated_tick = tick;
            emitted.push(VoiceTransitionRecord::from_voice(
                tick,
                v,
                Some(prev),
                VoiceHoldState::KeyHeld,
                VoiceArbitrationReason::SameNoteRetrigger,
                free_decay,
            ));
            return emitted;
        }

        if self.voices.len() >= self.config.max_polyphony
            && let Some(victim_id) = self.select_victim_voice_id()
            && let Some(victim) = self.voices.remove(&victim_id)
        {
            self.stolen_voice_count += 1;
            for ch in self.channels.values_mut() {
                ch.sostenuto.captured_voice_ids.remove(&victim_id);
            }
            emitted.push(VoiceTransitionRecord::from_voice(
                tick,
                &victim,
                Some(victim.hold_state),
                VoiceHoldState::ReleasedSilent,
                VoiceArbitrationReason::PolyphonySteal,
                0.0,
            ));
        }

        let voice_id = self.next_voice_id;
        self.next_voice_id += 1;
        let voice = ActivePianoVoice {
            voice_id,
            channel,
            note,
            onset_tick: tick,
            velocity,
            key_down: true,
            sostenuto_captured: false,
            hold_state: VoiceHoldState::KeyHeld,
            energy: init_e,
            brightness: init_b,
            una_corda_gain: una.gain_linear,
            una_corda_attack_ms: una.attack_extension_ms,
            damper_release_started_tick: None,
            recatch_count: 0,
            last_updated_tick: tick,
        };
        emitted.push(VoiceTransitionRecord::from_voice(
            tick,
            &voice,
            None,
            VoiceHoldState::KeyHeld,
            VoiceArbitrationReason::KeyPressTrigger,
            free_decay,
        ));
        self.voices.insert(voice_id, voice);
        emitted
    }

    fn handle_note_off(&mut self, tick: u64, channel: u8, note: u8) -> Vec<VoiceTransitionRecord> {
        let mut emitted = Vec::new();
        let cc64 = self.effective_cc64(channel);
        let ids: Vec<u64> = self
            .voices
            .values()
            .filter(|v| v.channel == channel && v.note == note && v.key_down)
            .map(|v| v.voice_id)
            .collect();
        for vid in ids {
            let Some(sost) = self.voices.get(&vid).map(|v| v.sostenuto_captured) else {
                continue;
            };
            let (next_state, reason, decay_ms) = self.resolve_released_state(note, sost, cc64);
            if let Some(v) = self.voices.get_mut(&vid) {
                let prev = v.hold_state;
                v.key_down = false;
                v.hold_state = next_state;
                v.last_updated_tick = tick;
                v.damper_release_started_tick = if next_state == VoiceHoldState::DamperReleasing {
                    Some(tick)
                } else {
                    None
                };
                emitted.push(VoiceTransitionRecord::from_voice(
                    tick,
                    v,
                    Some(prev),
                    next_state,
                    reason,
                    decay_ms,
                ));
            }
        }
        emitted
    }

    fn handle_damper_cc64(
        &mut self,
        tick: u64,
        channel: u8,
        value: u8,
    ) -> Vec<VoiceTransitionRecord> {
        let mut emitted = Vec::new();
        let hyst = self.config.half_damper.hysteresis_cc;
        let (prev_eff, new_eff) = {
            let ch = self.ensure_channel_state(channel);
            let prev_raw = ch.raw_cc64;
            let prev_eff = ch.effective_cc64;
            ch.raw_cc64 = value;
            ch.cc64_direction = if value > prev_raw {
                PedalDirection::Depressing
            } else if value < prev_raw {
                PedalDirection::Releasing
            } else {
                PedalDirection::Stationary
            };
            if value.abs_diff(prev_eff) >= hyst || value == 0 || value == MAX_MIDI_VALUE {
                ch.effective_cc64 = value;
            }
            (prev_eff, ch.effective_cc64)
        };
        if prev_eff == new_eff {
            return emitted;
        }
        let ids: Vec<u64> = self
            .voices
            .values()
            .filter(|v| {
                v.channel == channel
                    && !v.key_down
                    && !v.sostenuto_captured
                    && v.note < self.config.half_damper.damperless_start_note
            })
            .map(|v| v.voice_id)
            .collect();
        for vid in ids {
            if let Some(v) = self.voices.get_mut(&vid) {
                let prev = v.hold_state;
                let eval = evaluate_half_damper(&self.config.half_damper, v.note, new_eff);
                match eval.zone {
                    DamperZone::FullDamped if prev != VoiceHoldState::DamperReleasing => {
                        v.hold_state = VoiceHoldState::DamperReleasing;
                        v.damper_release_started_tick = Some(tick);
                        v.last_updated_tick = tick;
                        emitted.push(VoiceTransitionRecord::from_voice(
                            tick,
                            v,
                            Some(prev),
                            VoiceHoldState::DamperReleasing,
                            VoiceArbitrationReason::DamperDropRelease,
                            eval.effective_decay_ms,
                        ));
                    }
                    DamperZone::HalfPedalFriction | DamperZone::FullOpen => {
                        let target = if eval.zone == DamperZone::FullOpen {
                            VoiceHoldState::DamperSustained
                        } else {
                            VoiceHoldState::HalfPedalDecaying
                        };
                        if prev == VoiceHoldState::DamperReleasing {
                            if self.config.re_pedal.enabled {
                                let elapsed = v.damper_release_started_tick.map_or(0.0, |st| {
                                    tick_delta_to_ms(
                                        tick.saturating_sub(st),
                                        self.config.ppq,
                                        self.config.tempo_bpm_milli,
                                    )
                                });
                                if elapsed <= self.config.re_pedal.catch_window_ms
                                    && v.energy >= self.config.re_pedal.min_residual_energy
                                    && v.recatch_count < self.config.re_pedal.max_recatch_count
                                {
                                    v.energy = (v.energy
                                        * self.config.re_pedal.energy_retention_ratio)
                                        .clamp(0.0, 1.0);
                                    v.brightness = (v.brightness
                                        * (1.0 - self.config.re_pedal.hf_loss_per_recatch))
                                        .clamp(0.05, 1.0);
                                    v.recatch_count += 1;
                                    v.hold_state = target;
                                    v.damper_release_started_tick = None;
                                    v.last_updated_tick = tick;
                                    self.recatch_event_count += 1;
                                    emitted.push(VoiceTransitionRecord::from_voice(
                                        tick,
                                        v,
                                        Some(prev),
                                        target,
                                        VoiceArbitrationReason::RePedalRecatch,
                                        eval.effective_decay_ms,
                                    ));
                                }
                            }
                        } else if prev != target {
                            v.hold_state = target;
                            v.last_updated_tick = tick;
                            let reason = if target == VoiceHoldState::DamperSustained {
                                VoiceArbitrationReason::DamperOpenHold
                            } else {
                                VoiceArbitrationReason::HalfPedalPartialHold
                            };
                            emitted.push(VoiceTransitionRecord::from_voice(
                                tick,
                                v,
                                Some(prev),
                                target,
                                reason,
                                eval.effective_decay_ms,
                            ));
                        }
                    }
                    _ => {}
                }
            }
        }
        emitted
    }

    fn handle_sostenuto_cc66(
        &mut self,
        tick: u64,
        channel: u8,
        value: u8,
    ) -> Vec<VoiceTransitionRecord> {
        let mut emitted = Vec::new();
        if !self.config.sostenuto.enabled {
            self.ensure_channel_state(channel).raw_cc66 = value;
            return emitted;
        }
        let was_engaged = {
            let ch = self.ensure_channel_state(channel);
            ch.raw_cc66 = value;
            ch.sostenuto.engaged
        };
        if !was_engaged && value >= self.config.sostenuto.engage_threshold_cc {
            let mut captured_ids = BTreeSet::new();
            let mut captured_notes = BTreeSet::new();
            let cap_damper = self.config.sostenuto.capture_damper_held_notes;
            let ids: Vec<u64> = self
                .voices
                .values()
                .filter(|v| {
                    v.channel == channel
                        && (v.key_down
                            || (cap_damper
                                && matches!(
                                    v.hold_state,
                                    VoiceHoldState::DamperSustained
                                        | VoiceHoldState::HalfPedalDecaying
                                )))
                })
                .map(|v| v.voice_id)
                .collect();
            for vid in ids {
                if let Some(v) = self.voices.get_mut(&vid) {
                    let prev = v.hold_state;
                    v.sostenuto_captured = true;
                    captured_ids.insert(vid);
                    captured_notes.insert((v.channel, v.note));
                    let next = if v.key_down {
                        VoiceHoldState::KeyHeld
                    } else {
                        VoiceHoldState::SostenutoLatched
                    };
                    v.hold_state = next;
                    v.damper_release_started_tick = None;
                    v.last_updated_tick = tick;
                    let decay = self.config.half_damper.free_string_decay_ms
                        * register_decay_scale(&self.config.half_damper, v.note);
                    emitted.push(VoiceTransitionRecord::from_voice(
                        tick,
                        v,
                        Some(prev),
                        next,
                        VoiceArbitrationReason::SostenutoSnapshotCapture,
                        decay,
                    ));
                }
            }
            if !captured_ids.is_empty() {
                self.sostenuto_capture_count += 1;
            }
            self.ensure_channel_state(channel).sostenuto = SostenutoSnapshot {
                engaged: true,
                captured_tick: Some(tick),
                captured_voice_ids: captured_ids,
                captured_notes,
            };
        } else if was_engaged && value <= self.config.sostenuto.release_threshold_cc {
            let captured_ids: Vec<u64> = {
                let ch = self.ensure_channel_state(channel);
                let ids = ch.sostenuto.captured_voice_ids.iter().copied().collect();
                ch.sostenuto = SostenutoSnapshot::empty();
                ids
            };
            let cc64 = self.effective_cc64(channel);
            for vid in captured_ids {
                let Some((note, key_down)) = self.voices.get(&vid).map(|v| (v.note, v.key_down))
                else {
                    continue;
                };
                if key_down {
                    if let Some(v) = self.voices.get_mut(&vid) {
                        v.sostenuto_captured = false;
                    }
                    continue;
                }
                let (next, _, eval_decay) = self.resolve_released_state(note, false, cc64);
                let decay = if next == VoiceHoldState::DamperReleasing {
                    self.config.sostenuto.sostenuto_release_decay_ms
                } else {
                    eval_decay
                };
                if let Some(v) = self.voices.get_mut(&vid) {
                    let prev = v.hold_state;
                    v.sostenuto_captured = false;
                    v.hold_state = next;
                    v.last_updated_tick = tick;
                    v.damper_release_started_tick = if next == VoiceHoldState::DamperReleasing {
                        Some(tick)
                    } else {
                        None
                    };
                    emitted.push(VoiceTransitionRecord::from_voice(
                        tick,
                        v,
                        Some(prev),
                        next,
                        VoiceArbitrationReason::SostenutoReleaseArbitration,
                        decay,
                    ));
                }
            }
        }
        emitted
    }

    fn handle_channel_reset(
        &mut self,
        tick: u64,
        channel: u8,
        immediate_silence: bool,
        reset_controllers: bool,
    ) -> Vec<VoiceTransitionRecord> {
        let mut emitted = Vec::new();
        if reset_controllers {
            let una_cfg = self.config.una_corda.clone();
            *self.ensure_channel_state(channel) = ChannelPedalState::new(channel, &una_cfg);
        }
        let cc64 = self.effective_cc64(channel);
        let ids: Vec<u64> = self
            .voices
            .values()
            .filter(|v| v.channel == channel)
            .map(|v| v.voice_id)
            .collect();
        for vid in ids {
            if immediate_silence {
                if let Some(mut v) = self.voices.remove(&vid) {
                    let prev = v.hold_state;
                    v.energy = 0.0;
                    emitted.push(VoiceTransitionRecord::from_voice(
                        tick,
                        &v,
                        Some(prev),
                        VoiceHoldState::ReleasedSilent,
                        VoiceArbitrationReason::ChannelReset,
                        0.0,
                    ));
                }
            } else if let Some((note, sost)) = self
                .voices
                .get(&vid)
                .map(|v| (v.note, v.sostenuto_captured && !reset_controllers))
            {
                let (next, _, decay) = self.resolve_released_state(note, sost, cc64);
                if let Some(v) = self.voices.get_mut(&vid) {
                    let prev = v.hold_state;
                    v.key_down = false;
                    v.sostenuto_captured = sost;
                    if next != prev {
                        v.hold_state = next;
                        v.last_updated_tick = tick;
                        if next == VoiceHoldState::DamperReleasing {
                            v.damper_release_started_tick = Some(tick);
                        }
                        emitted.push(VoiceTransitionRecord::from_voice(
                            tick,
                            v,
                            Some(prev),
                            next,
                            VoiceArbitrationReason::ChannelReset,
                            decay,
                        ));
                    }
                }
            }
        }
        emitted
    }

    pub fn process_event(
        &mut self,
        event: &TimedPedalEvent,
    ) -> Result<Vec<VoiceTransitionRecord>, PianoPedalError> {
        event.kind.validate()?;
        let mut all_records = self.advance_to_tick(event.tick)?;
        let action_records = match event.kind {
            MidiPedalEventKind::NoteOn {
                channel,
                note,
                velocity,
            } => self.handle_note_on(event.tick, channel, note, velocity),
            MidiPedalEventKind::NoteOff { channel, note, .. } => {
                self.handle_note_off(event.tick, channel, note)
            }
            MidiPedalEventKind::DamperPedalCc64 { channel, value } => {
                self.handle_damper_cc64(event.tick, channel, value)
            }
            MidiPedalEventKind::SostenutoPedalCc66 { channel, value } => {
                self.handle_sostenuto_cc66(event.tick, channel, value)
            }
            MidiPedalEventKind::UnaCordaPedalCc67 { channel, value } => {
                let eval = evaluate_una_corda(&self.config.una_corda, value);
                let ch = self.ensure_channel_state(channel);
                ch.raw_cc67 = value;
                ch.una_corda_eval = eval;
                Vec::new()
            }
            MidiPedalEventKind::AllSoundOffCc120 { channel } => {
                self.handle_channel_reset(event.tick, channel, true, false)
            }
            MidiPedalEventKind::ResetAllControllersCc121 { channel } => {
                self.handle_channel_reset(event.tick, channel, false, true)
            }
            MidiPedalEventKind::AllNotesOffCc123 { channel } => {
                self.handle_channel_reset(event.tick, channel, false, false)
            }
        };
        self.transitions.extend(action_records.iter().cloned());
        all_records.extend(action_records);
        Ok(all_records)
    }

    pub fn process_batch(
        &mut self,
        events: &[TimedPedalEvent],
    ) -> Result<PedalSimulationSummary, PianoPedalError> {
        let mut ordered: Vec<&TimedPedalEvent> = events.iter().collect();
        ordered.sort_by_key(|ev| (ev.tick, ev.sequence));
        for ev in &ordered {
            let _ = self.process_event(ev)?;
        }
        Ok(PedalSimulationSummary {
            processed_events: ordered.len(),
            final_tick: self.current_tick,
            active_voice_count: self.voices.len(),
            transition_count: self.transitions.len(),
            recatch_event_count: self.recatch_event_count,
            sostenuto_capture_count: self.sostenuto_capture_count,
            stolen_voice_count: self.stolen_voice_count,
            fingerprint_fnv1a64: self.snapshot_fingerprint_fnv1a64(),
        })
    }

    pub fn sympathetic_resonance_level(&self, channel: u8) -> f64 {
        let Some(ch) = self.channels.get(&channel) else {
            return 0.0;
        };
        let eval = evaluate_half_damper(&self.config.half_damper, 60, ch.effective_cc64);
        let energy_sum: f64 = self
            .voices
            .values()
            .filter(|v| v.channel == channel)
            .map(|v| v.energy)
            .sum();
        let coupled = energy_sum
            * eval.normalized_lift
            * self.config.sympathetic_resonance_gain
            * ch.una_corda_eval.coupled_resonance_factor;
        (1.0 - (-coupled).exp()).clamp(0.0, 1.0)
    }

    pub fn snapshot_fingerprint_fnv1a64(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS_64;
        for val in [
            self.current_tick,
            self.next_voice_id,
            self.stolen_voice_count,
            self.recatch_event_count,
            self.sostenuto_capture_count,
        ] {
            fnv_mix_u64(&mut h, val);
        }
        for (ch, s) in &self.channels {
            for b in [
                *ch,
                s.raw_cc64,
                s.effective_cc64,
                s.raw_cc66,
                u8::from(s.sostenuto.engaged),
                s.raw_cc67,
            ] {
                fnv_mix_u8(&mut h, b);
            }
            for vid in &s.sostenuto.captured_voice_ids {
                fnv_mix_u64(&mut h, *vid);
            }
        }
        for (vid, v) in &self.voices {
            fnv_mix_u64(&mut h, *vid);
            for b in [
                v.channel,
                v.note,
                v.velocity,
                u8::from(v.key_down),
                u8::from(v.sostenuto_captured),
                v.hold_state as u8,
                v.recatch_count,
            ] {
                fnv_mix_u8(&mut h, b);
            }
            fnv_mix_u64(&mut h, (v.energy * 1_000_000.0).round() as u64);
            fnv_mix_u64(&mut h, (v.brightness * 1_000_000.0).round() as u64);
        }
        h
    }

    pub fn build_diagnostic_report(&self) -> PedalDiagnosticReport {
        let mut state_counts = BTreeMap::new();
        for v in self.voices.values() {
            *state_counts.entry(v.hold_state).or_insert(0) += 1;
        }
        let fp = self.snapshot_fingerprint_fnv1a64();
        let chinese_summary = format!(
            "钢琴踏板物理阻尼状态机诊断：当前刻度 {}，活跃声部 {} 个，曲线「{}」，仲裁策略「{}」，复踩重捕 {} 次，选择延音捕获 {} 次，复音回收 {} 次，状态指纹 0x{fp:016x}",
            self.current_tick,
            self.voices.len(),
            self.config.half_damper.curve_kind.chinese_label(),
            self.config.arbitration.chinese_label(),
            self.recatch_event_count,
            self.sostenuto_capture_count,
            self.stolen_voice_count,
        );
        PedalDiagnosticReport {
            current_tick: self.current_tick,
            active_voices: self.voices.len(),
            state_counts,
            recatch_event_count: self.recatch_event_count,
            sostenuto_capture_count: self.sostenuto_capture_count,
            stolen_voice_count: self.stolen_voice_count,
            fingerprint_fnv1a64: fp,
            chinese_summary,
        }
    }
}

fn fnv_mix_u8(hash: &mut u64, byte: u8) {
    *hash ^= u64::from(byte);
    *hash = hash.wrapping_mul(FNV_PRIME_64);
}

fn fnv_mix_u64(hash: &mut u64, value: u64) {
    for b in value.to_le_bytes() {
        fnv_mix_u8(hash, b);
    }
}

pub fn encode_config_text(config: &PianoPedalSpecConfig) -> Result<String, PianoPedalError> {
    config.validate()?;
    let hd = &config.half_damper;
    let rp = &config.re_pedal;
    let so = &config.sostenuto;
    let uc = &config.una_corda;
    let lines = [
        format!("ppq={}", config.ppq),
        format!("sample_rate_hz={}", config.sample_rate_hz),
        format!("tempo_bpm_milli={}", config.tempo_bpm_milli),
        format!("max_polyphony={}", config.max_polyphony),
        format!(
            "sympathetic_resonance_gain={:.6}",
            config.sympathetic_resonance_gain
        ),
        format!("arbitration={}", config.arbitration.as_str()),
        format!("hd.engage={}", hd.engage_threshold_cc),
        format!("hd.sweet={}", hd.half_pedal_sweet_spot_cc),
        format!("hd.full_open={}", hd.full_open_threshold_cc),
        format!("hd.curve={}", hd.curve_kind.as_str()),
        format!("hd.exp={:.6}", hd.curve_exponent),
        format!("hd.hyst={}", hd.hysteresis_cc),
        format!("hd.damperless={}", hd.damperless_start_note),
        format!("hd.full_ms={:.6}", hd.full_damped_decay_ms),
        format!("hd.half_ms={:.6}", hd.half_pedaled_decay_ms),
        format!("hd.free_ms={:.6}", hd.free_string_decay_ms),
        format!("rp.enabled={}", rp.enabled),
        format!("rp.window_ms={:.6}", rp.catch_window_ms),
        format!("rp.retention={:.6}", rp.energy_retention_ratio),
        format!("so.enabled={}", so.enabled),
        format!("so.engage={}", so.engage_threshold_cc),
        format!("so.release={}", so.release_threshold_cc),
        format!("uc.enabled={}", uc.enabled),
        format!("uc.continuous={}", uc.continuous_cc67),
        format!("uc.atten_db={:.6}", uc.level_attenuation_db),
    ];
    Ok(lines.join("\n"))
}

fn parse_field<T: core::str::FromStr>(
    line_number: usize,
    key: &str,
    raw: &str,
) -> Result<T, PianoPedalError> {
    raw.parse::<T>().map_err(|_| PianoPedalError::DecodeError {
        line_number,
        detail: format!("字段「{key}」数值格式非法：{raw}"),
    })
}

pub fn decode_config_text(text: &str) -> Result<PianoPedalSpecConfig, PianoPedalError> {
    let mut cfg = PianoPedalSpecConfig::concert_grand();
    let mut seen = BTreeSet::new();
    for (idx, raw_line) in text.lines().enumerate() {
        let ln = idx + 1;
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some((k, v)) = trimmed.split_once('=') else {
            return Err(PianoPedalError::DecodeError {
                line_number: ln,
                detail: String::from("缺少等号分隔符"),
            });
        };
        let (key, val) = (k.trim(), v.trim());
        if !seen.insert(key.to_string()) {
            return Err(PianoPedalError::DecodeError {
                line_number: ln,
                detail: format!("重复出现的配置字段：{key}"),
            });
        }
        match key {
            "ppq" => cfg.ppq = parse_field(ln, key, val)?,
            "sample_rate_hz" => cfg.sample_rate_hz = parse_field(ln, key, val)?,
            "tempo_bpm_milli" => cfg.tempo_bpm_milli = parse_field(ln, key, val)?,
            "max_polyphony" => cfg.max_polyphony = parse_field(ln, key, val)?,
            "sympathetic_resonance_gain" => {
                cfg.sympathetic_resonance_gain = parse_field(ln, key, val)?
            }
            "arbitration" => {
                cfg.arbitration = VoiceArbitrationPolicy::from_str_tag(val).ok_or_else(|| {
                    PianoPedalError::DecodeError {
                        line_number: ln,
                        detail: format!("未知的声部仲裁策略：{val}"),
                    }
                })?
            }
            "hd.engage" => cfg.half_damper.engage_threshold_cc = parse_field(ln, key, val)?,
            "hd.sweet" => cfg.half_damper.half_pedal_sweet_spot_cc = parse_field(ln, key, val)?,
            "hd.full_open" => cfg.half_damper.full_open_threshold_cc = parse_field(ln, key, val)?,
            "hd.curve" => {
                cfg.half_damper.curve_kind =
                    HalfDamperCurveKind::from_str_tag(val).ok_or_else(|| {
                        PianoPedalError::DecodeError {
                            line_number: ln,
                            detail: format!("未知的半踏阻尼曲线类型：{val}"),
                        }
                    })?
            }
            "hd.exp" => cfg.half_damper.curve_exponent = parse_field(ln, key, val)?,
            "hd.hyst" => cfg.half_damper.hysteresis_cc = parse_field(ln, key, val)?,
            "hd.damperless" => cfg.half_damper.damperless_start_note = parse_field(ln, key, val)?,
            "hd.full_ms" => cfg.half_damper.full_damped_decay_ms = parse_field(ln, key, val)?,
            "hd.half_ms" => cfg.half_damper.half_pedaled_decay_ms = parse_field(ln, key, val)?,
            "hd.free_ms" => cfg.half_damper.free_string_decay_ms = parse_field(ln, key, val)?,
            "rp.enabled" => cfg.re_pedal.enabled = parse_field(ln, key, val)?,
            "rp.window_ms" => cfg.re_pedal.catch_window_ms = parse_field(ln, key, val)?,
            "rp.retention" => cfg.re_pedal.energy_retention_ratio = parse_field(ln, key, val)?,
            "so.enabled" => cfg.sostenuto.enabled = parse_field(ln, key, val)?,
            "so.engage" => cfg.sostenuto.engage_threshold_cc = parse_field(ln, key, val)?,
            "so.release" => cfg.sostenuto.release_threshold_cc = parse_field(ln, key, val)?,
            "uc.enabled" => cfg.una_corda.enabled = parse_field(ln, key, val)?,
            "uc.continuous" => cfg.una_corda.continuous_cc67 = parse_field(ln, key, val)?,
            "uc.atten_db" => cfg.una_corda.level_attenuation_db = parse_field(ln, key, val)?,
            _ => {
                return Err(PianoPedalError::DecodeError {
                    line_number: ln,
                    detail: format!("未识别的配置字段：{key}"),
                });
            }
        }
    }
    cfg.validate()?;
    Ok(cfg)
}

#[cfg(test)]
mod tests;
