use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{self, Display, Formatter};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BeatPositionClass {
    Downbeat,
    StrongBeat,
    WeakBeat,
    OffbeatSubdivision,
    FreePosition,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VelocityKnot {
    pub input: f64,
    pub output: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum VelocityCurveMode {
    Linear,
    Exponential { gamma: f64 },
    SCurve { steepness: f64, midpoint: f64 },
    PiecewiseLinear { knots: Vec<VelocityKnot> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridSignature {
    pub ppq: u32,
    pub beats_per_bar: u8,
    pub beat_unit: u8,
    pub subdivision_per_beat: u8,
}

impl Default for GridSignature {
    fn default() -> Self {
        Self {
            ppq: 480,
            beats_per_bar: 4,
            beat_unit: 4,
            subdivision_per_beat: 2,
        }
    }
}

impl GridSignature {
    pub fn ticks_per_beat(&self) -> Result<u64, HumanizeError> {
        let valid_unit = matches!(self.beat_unit, 1 | 2 | 4 | 8 | 16);
        if self.ppq == 0 || self.ppq > 15_360 {
            return Err(HumanizeError::InvalidPpq { ppq: self.ppq });
        }
        if self.beats_per_bar == 0 || self.beats_per_bar > 32 {
            return Err(HumanizeError::InvalidBeatsPerBar {
                beats_per_bar: self.beats_per_bar,
            });
        }
        if !valid_unit {
            return Err(HumanizeError::InvalidBeatUnit {
                beat_unit: self.beat_unit,
            });
        }
        let numerator = (self.ppq as u64) * 4;
        let unit = self.beat_unit as u64;
        if numerator % unit != 0 {
            return Err(HumanizeError::IncompatibleGridResolution {
                ppq: self.ppq,
                beat_unit: self.beat_unit,
                subdivision_per_beat: self.subdivision_per_beat,
            });
        }
        Ok(numerator / unit)
    }

    pub fn ticks_per_bar(&self) -> Result<u64, HumanizeError> {
        let beat_ticks = self.ticks_per_beat()?;
        Ok(beat_ticks * (self.beats_per_bar as u64))
    }

    pub fn subdivision_ticks(&self) -> Result<u64, HumanizeError> {
        if self.subdivision_per_beat == 0 || self.subdivision_per_beat > 16 {
            return Err(HumanizeError::InvalidSubdivision {
                subdivision_per_beat: self.subdivision_per_beat,
            });
        }
        let beat_ticks = self.ticks_per_beat()?;
        let sub = self.subdivision_per_beat as u64;
        if beat_ticks % sub != 0 {
            return Err(HumanizeError::IncompatibleGridResolution {
                ppq: self.ppq,
                beat_unit: self.beat_unit,
                subdivision_per_beat: self.subdivision_per_beat,
            });
        }
        Ok(beat_ticks / sub)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MicrotimingConfig {
    pub push_pull_ticks: i64,
    pub downbeat_bias_ticks: i64,
    pub strong_beat_bias_ticks: i64,
    pub weak_beat_bias_ticks: i64,
    pub subdivision_bias_ticks: i64,
    pub swing_ratio: f64,
    pub swing_strength: f64,
    pub jitter_std_dev_ticks: f64,
    pub jitter_max_abs_ticks: u64,
    pub clamp_negative_to_zero: bool,
    pub preserve_chord_cohesion: bool,
    pub chord_window_ticks: u64,
    pub chord_spread_scale: f64,
}

impl Default for MicrotimingConfig {
    fn default() -> Self {
        Self {
            push_pull_ticks: 0,
            downbeat_bias_ticks: 0,
            strong_beat_bias_ticks: 0,
            weak_beat_bias_ticks: 0,
            subdivision_bias_ticks: 0,
            swing_ratio: 0.5,
            swing_strength: 0.0,
            jitter_std_dev_ticks: 0.0,
            jitter_max_abs_ticks: 30,
            clamp_negative_to_zero: true,
            preserve_chord_cohesion: false,
            chord_window_ticks: 12,
            chord_spread_scale: 0.35,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VelocityConfig {
    pub curve: VelocityCurveMode,
    pub accent_downbeat_delta: i16,
    pub accent_strong_beat_delta: i16,
    pub accent_weak_beat_delta: i16,
    pub accent_subdivision_delta: i16,
    pub jitter_std_dev: f64,
    pub jitter_max_abs: u8,
    pub soft_gate_threshold: u8,
    pub soft_gate_attenuation: f64,
    pub compressor_threshold: u8,
    pub compressor_ratio: f64,
    pub makeup_gain: i16,
    pub min_velocity: u8,
    pub max_velocity: u8,
}

impl Default for VelocityConfig {
    fn default() -> Self {
        Self {
            curve: VelocityCurveMode::Linear,
            accent_downbeat_delta: 0,
            accent_strong_beat_delta: 0,
            accent_weak_beat_delta: 0,
            accent_subdivision_delta: 0,
            jitter_std_dev: 0.0,
            jitter_max_abs: 12,
            soft_gate_threshold: 0,
            soft_gate_attenuation: 1.0,
            compressor_threshold: 127,
            compressor_ratio: 1.0,
            makeup_gain: 0,
            min_velocity: 1,
            max_velocity: 127,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DurationOverlapConfig {
    pub duration_scale: f64,
    pub duration_jitter_std_dev_ticks: f64,
    pub duration_jitter_max_abs_ticks: u64,
    pub min_duration_ticks: u64,
    pub prevent_same_pitch_overlap: bool,
    pub overlap_gap_ticks: u64,
    pub enable_sustain_window_correction: bool,
    pub sustain_cc64_threshold: u8,
    pub sustain_release_tail_ticks: u64,
    pub sustain_retrigger_gap_ticks: u64,
}

impl Default for DurationOverlapConfig {
    fn default() -> Self {
        Self {
            duration_scale: 1.0,
            duration_jitter_std_dev_ticks: 0.0,
            duration_jitter_max_abs_ticks: 24,
            min_duration_ticks: 1,
            prevent_same_pitch_overlap: true,
            overlap_gap_ticks: 1,
            enable_sustain_window_correction: true,
            sustain_cc64_threshold: 64,
            sustain_release_tail_ticks: 0,
            sustain_retrigger_gap_ticks: 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HumanizeConfig {
    pub seed: u64,
    pub grid: GridSignature,
    pub microtiming: MicrotimingConfig,
    pub velocity: VelocityConfig,
    pub duration_overlap: DurationOverlapConfig,
    pub channel_filter: BTreeSet<u8>,
}

impl Default for HumanizeConfig {
    fn default() -> Self {
        Self {
            seed: 0x5EED_C0DE_2027_0069,
            grid: GridSignature::default(),
            microtiming: MicrotimingConfig::default(),
            velocity: VelocityConfig::default(),
            duration_overlap: DurationOverlapConfig::default(),
            channel_filter: BTreeSet::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SustainPedalEvent {
    pub id: u64,
    pub channel: u8,
    pub tick: u64,
    pub value: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SustainWindow {
    pub channel: u8,
    pub start_tick: u64,
    pub end_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HumanizedMidiNote {
    pub original_id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub beat_class: BeatPositionClass,
    pub original_start_tick: u64,
    pub humanized_start_tick: u64,
    pub timing_offset_ticks: i64,
    pub original_duration_ticks: u64,
    pub humanized_duration_ticks: u64,
    pub original_velocity: u8,
    pub humanized_velocity: u8,
    pub clipped_for_overlap: bool,
    pub extended_by_sustain: bool,
    pub pedal_window_index: Option<usize>,
    pub bypassed_by_channel_filter: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HumanizeBatchInput {
    pub notes: Vec<MidiNoteEvent>,
    pub sustain_events: Vec<SustainPedalEvent>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HumanizeSummary {
    pub total_notes: usize,
    pub processed_notes: usize,
    pub skipped_notes: usize,
    pub mean_timing_offset_ticks: f64,
    pub max_abs_timing_offset_ticks: u64,
    pub mean_velocity_delta: f64,
    pub min_output_velocity: Option<u8>,
    pub max_output_velocity: Option<u8>,
    pub overlap_clipped_count: usize,
    pub sustain_extended_count: usize,
    pub sustain_window_count: usize,
    pub per_channel_note_counts: BTreeMap<u8, usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HumanizeBatchOutput {
    pub notes: Vec<HumanizedMidiNote>,
    pub sustain_windows: Vec<SustainWindow>,
    pub summary: HumanizeSummary,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HumanizeError {
    InvalidPpq {
        ppq: u32,
    },
    InvalidBeatsPerBar {
        beats_per_bar: u8,
    },
    InvalidBeatUnit {
        beat_unit: u8,
    },
    InvalidSubdivision {
        subdivision_per_beat: u8,
    },
    IncompatibleGridResolution {
        ppq: u32,
        beat_unit: u8,
        subdivision_per_beat: u8,
    },
    InvalidSwingRatio {
        swing_ratio: f64,
    },
    InvalidSwingStrength {
        swing_strength: f64,
    },
    InvalidTimingJitterStdDev {
        std_dev: f64,
    },
    InvalidChordSpreadScale {
        scale: f64,
    },
    InvalidExponentialGamma {
        gamma: f64,
    },
    InvalidSCurveParameters {
        steepness: f64,
        midpoint: f64,
    },
    InvalidPiecewiseCurve {
        reason: String,
    },
    InvalidVelocityJitterStdDev {
        std_dev: f64,
    },
    InvalidSoftGateParameters {
        threshold: u8,
        attenuation: f64,
    },
    InvalidCompressorParameters {
        threshold: u8,
        ratio: f64,
    },
    InvalidVelocityBounds {
        min_velocity: u8,
        max_velocity: u8,
    },
    InvalidDurationScale {
        duration_scale: f64,
    },
    InvalidDurationJitterStdDev {
        std_dev: f64,
    },
    InvalidMinDurationTicks {
        min_duration_ticks: u64,
    },
    InvalidSustainThreshold {
        threshold: u8,
    },
    InvalidChannel {
        channel: u8,
    },
    InvalidNotePitch {
        note_id: u64,
        pitch: u8,
    },
    InvalidNoteVelocity {
        note_id: u64,
        velocity: u8,
    },
    ZeroNoteDuration {
        note_id: u64,
    },
    DuplicateNoteId {
        note_id: u64,
    },
    InvalidSustainValue {
        event_id: u64,
        value: u8,
    },
    NegativeHumanizedStartTick {
        note_id: u64,
        computed_tick: i64,
    },
}

impl Display for HumanizeError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { ppq } => {
                write!(
                    f,
                    "无效的每四分音符刻度数（PPQ={}），有效范围为 1..=15360",
                    ppq
                )
            }
            Self::InvalidBeatsPerBar { beats_per_bar } => {
                write!(
                    f,
                    "无效的每小节拍数（{}），有效范围为 1..=32",
                    beats_per_bar
                )
            }
            Self::InvalidBeatUnit { beat_unit } => {
                write!(f, "无效的拍号分母（{}），仅支持 1、2、4、8、16", beat_unit)
            }
            Self::InvalidSubdivision {
                subdivision_per_beat,
            } => {
                write!(
                    f,
                    "无效的每拍细分数（{}），有效范围为 1..=16",
                    subdivision_per_beat
                )
            }
            Self::IncompatibleGridResolution {
                ppq,
                beat_unit,
                subdivision_per_beat,
            } => {
                write!(
                    f,
                    "网格分辨率无法整除：PPQ={}、拍号分母={}、每拍细分={}",
                    ppq, beat_unit, subdivision_per_beat
                )
            }
            Self::InvalidSwingRatio { swing_ratio } => {
                write!(
                    f,
                    "无效的摇摆比例（{}），有效范围为 0.25..=0.75 且必须为有限实数",
                    swing_ratio
                )
            }
            Self::InvalidSwingStrength { swing_strength } => {
                write!(
                    f,
                    "无效的摇摆强度（{}），有效范围为 0.0..=1.0 且必须为有限实数",
                    swing_strength
                )
            }
            Self::InvalidTimingJitterStdDev { std_dev } => {
                write!(
                    f,
                    "无效的微时序高斯抖动标准差（{}），必须为非负有限实数",
                    std_dev
                )
            }
            Self::InvalidChordSpreadScale { scale } => {
                write!(
                    f,
                    "无效的和弦凝聚离散比例（{}），有效范围为 0.0..=1.0 且必须为有限实数",
                    scale
                )
            }
            Self::InvalidExponentialGamma { gamma } => {
                write!(
                    f,
                    "无效的指数力度曲线参数（gamma={}），有效范围为 0.05..=20.0 且必须为有限实数",
                    gamma
                )
            }
            Self::InvalidSCurveParameters {
                steepness,
                midpoint,
            } => {
                write!(
                    f,
                    "无效的 S-Curve 力度曲线参数（陡峭度={}，中点={}），要求陡峭度在 0.1..=30.0 且中点在 0.05..=0.95",
                    steepness, midpoint
                )
            }
            Self::InvalidPiecewiseCurve { reason } => {
                write!(f, "无效的分段力度曲线配置：{}", reason)
            }
            Self::InvalidVelocityJitterStdDev { std_dev } => {
                write!(
                    f,
                    "无效的力度高斯抖动标准差（{}），必须为非负有限实数",
                    std_dev
                )
            }
            Self::InvalidSoftGateParameters {
                threshold,
                attenuation,
            } => {
                write!(
                    f,
                    "无效的软门限参数（阈值={}，衰减系数={}），要求阈值在 0..=127 且衰减系数在 0.0..=1.0",
                    threshold, attenuation
                )
            }
            Self::InvalidCompressorParameters { threshold, ratio } => {
                write!(
                    f,
                    "无效的力度动态压缩参数（阈值={}，压缩比={}），要求阈值在 1..=127 且压缩比 >= 1.0",
                    threshold, ratio
                )
            }
            Self::InvalidVelocityBounds {
                min_velocity,
                max_velocity,
            } => {
                write!(
                    f,
                    "无效的力度输出范围（下限={}，上限={}），要求 1 <= 下限 <= 上限 <= 127",
                    min_velocity, max_velocity
                )
            }
            Self::InvalidDurationScale { duration_scale } => {
                write!(
                    f,
                    "无效的时值缩放系数（{}），有效范围为 0.05..=8.0 且必须为有限实数",
                    duration_scale
                )
            }
            Self::InvalidDurationJitterStdDev { std_dev } => {
                write!(
                    f,
                    "无效的时值高斯抖动标准差（{}），必须为非负有限实数",
                    std_dev
                )
            }
            Self::InvalidMinDurationTicks { min_duration_ticks } => {
                write!(
                    f,
                    "无效的最小时值刻度数（{}），必须大于等于 1",
                    min_duration_ticks
                )
            }
            Self::InvalidSustainThreshold { threshold } => {
                write!(
                    f,
                    "无效的延音踏板 CC64 触发阈值（{}），有效范围为 1..=127",
                    threshold
                )
            }
            Self::InvalidChannel { channel } => {
                write!(f, "无效的 MIDI 通道号（{}），有效范围为 0..=15", channel)
            }
            Self::InvalidNotePitch { note_id, pitch } => {
                write!(
                    f,
                    "音符（编号={}）的音高（{}）超出范围，有效范围为 0..=127",
                    note_id, pitch
                )
            }
            Self::InvalidNoteVelocity { note_id, velocity } => {
                write!(
                    f,
                    "音符（编号={}）的力度（{}）无效，有效范围为 1..=127",
                    note_id, velocity
                )
            }
            Self::ZeroNoteDuration { note_id } => {
                write!(f, "音符（编号={}）的时值为 0，必须大于等于 1 刻度", note_id)
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "批次输入中存在重复的音符编号（{}）", note_id)
            }
            Self::InvalidSustainValue { event_id, value } => {
                write!(
                    f,
                    "延音踏板事件（编号={}）的控制值（{}）超出范围，有效范围为 0..=127",
                    event_id, value
                )
            }
            Self::NegativeHumanizedStartTick {
                note_id,
                computed_tick,
            } => {
                write!(
                    f,
                    "音符（编号={}）人性化后的起始刻度为负值（{}），且当前配置禁止裁剪归零",
                    note_id, computed_tick
                )
            }
        }
    }
}

impl Error for HumanizeError {}

#[derive(Debug, Clone, PartialEq)]
pub struct SplitMix64 {
    state: u64,
    spare_gaussian: Option<f64>,
}

impl SplitMix64 {
    pub fn from_seed(seed: u64) -> Self {
        Self {
            state: seed,
            spare_gaussian: None,
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn next_open_unit_f64(&mut self) -> f64 {
        let mantissa = (self.next_u64() >> 11) as f64;
        (mantissa + 0.5) * (1.0 / ((1u64 << 53) as f64))
    }

    pub fn next_standard_gaussian(&mut self) -> f64 {
        if let Some(spare) = self.spare_gaussian.take() {
            return spare;
        }
        let u1 = self.next_open_unit_f64();
        let u2 = self.next_open_unit_f64();
        let radius = (-2.0 * u1.ln()).sqrt();
        let angle = std::f64::consts::TAU * u2;
        let z0 = radius * angle.cos();
        let z1 = radius * angle.sin();
        self.spare_gaussian = Some(z1);
        z0
    }

    pub fn next_clamped_gaussian(&mut self, std_dev: f64, max_abs: f64) -> f64 {
        if std_dev <= 0.0 || max_abs <= 0.0 {
            return 0.0;
        }
        let raw = self.next_standard_gaussian() * std_dev;
        clamp_f64(raw, -max_abs, max_abs)
    }
}

fn clamp_f64(value: f64, low: f64, high: f64) -> f64 {
    if value < low {
        low
    } else if value > high {
        high
    } else {
        value
    }
}

fn clamp_i64(value: i64, low: i64, high: i64) -> i64 {
    if value < low {
        low
    } else if value > high {
        high
    } else {
        value
    }
}

fn mix_note_seed(base_seed: u64, channel: u8, pitch: u8, note_id: u64, salt: u64) -> u64 {
    let mut prng = SplitMix64::from_seed(
        base_seed
            ^ note_id.wrapping_mul(0xD6E8_FEB8_6659_FD93)
            ^ (((channel as u64) << 8) | (pitch as u64)).wrapping_mul(0xA5A3_564E_27F8_862D)
            ^ salt,
    );
    prng.next_u64()
}

pub fn validate_config(config: &HumanizeConfig) -> Result<(), HumanizeError> {
    let _ = config.grid.ticks_per_bar()?;
    let _ = config.grid.subdivision_ticks()?;

    let mt = &config.microtiming;
    if !mt.swing_ratio.is_finite() || mt.swing_ratio < 0.25 || mt.swing_ratio > 0.75 {
        return Err(HumanizeError::InvalidSwingRatio {
            swing_ratio: mt.swing_ratio,
        });
    }
    if !mt.swing_strength.is_finite() || mt.swing_strength < 0.0 || mt.swing_strength > 1.0 {
        return Err(HumanizeError::InvalidSwingStrength {
            swing_strength: mt.swing_strength,
        });
    }
    if !mt.jitter_std_dev_ticks.is_finite() || mt.jitter_std_dev_ticks < 0.0 {
        return Err(HumanizeError::InvalidTimingJitterStdDev {
            std_dev: mt.jitter_std_dev_ticks,
        });
    }
    if !mt.chord_spread_scale.is_finite()
        || mt.chord_spread_scale < 0.0
        || mt.chord_spread_scale > 1.0
    {
        return Err(HumanizeError::InvalidChordSpreadScale {
            scale: mt.chord_spread_scale,
        });
    }

    let vel = &config.velocity;
    validate_velocity_curve(&vel.curve)?;
    if !vel.jitter_std_dev.is_finite() || vel.jitter_std_dev < 0.0 {
        return Err(HumanizeError::InvalidVelocityJitterStdDev {
            std_dev: vel.jitter_std_dev,
        });
    }
    if vel.soft_gate_threshold > 127
        || !vel.soft_gate_attenuation.is_finite()
        || vel.soft_gate_attenuation < 0.0
        || vel.soft_gate_attenuation > 1.0
    {
        return Err(HumanizeError::InvalidSoftGateParameters {
            threshold: vel.soft_gate_threshold,
            attenuation: vel.soft_gate_attenuation,
        });
    }
    if vel.compressor_threshold == 0
        || vel.compressor_threshold > 127
        || !vel.compressor_ratio.is_finite()
        || vel.compressor_ratio < 1.0
    {
        return Err(HumanizeError::InvalidCompressorParameters {
            threshold: vel.compressor_threshold,
            ratio: vel.compressor_ratio,
        });
    }
    if vel.min_velocity == 0 || vel.max_velocity > 127 || vel.min_velocity > vel.max_velocity {
        return Err(HumanizeError::InvalidVelocityBounds {
            min_velocity: vel.min_velocity,
            max_velocity: vel.max_velocity,
        });
    }

    let dur = &config.duration_overlap;
    if !dur.duration_scale.is_finite() || dur.duration_scale < 0.05 || dur.duration_scale > 8.0 {
        return Err(HumanizeError::InvalidDurationScale {
            duration_scale: dur.duration_scale,
        });
    }
    if !dur.duration_jitter_std_dev_ticks.is_finite() || dur.duration_jitter_std_dev_ticks < 0.0 {
        return Err(HumanizeError::InvalidDurationJitterStdDev {
            std_dev: dur.duration_jitter_std_dev_ticks,
        });
    }
    if dur.min_duration_ticks == 0 {
        return Err(HumanizeError::InvalidMinDurationTicks {
            min_duration_ticks: dur.min_duration_ticks,
        });
    }
    if dur.sustain_cc64_threshold == 0 || dur.sustain_cc64_threshold > 127 {
        return Err(HumanizeError::InvalidSustainThreshold {
            threshold: dur.sustain_cc64_threshold,
        });
    }

    for &channel in &config.channel_filter {
        if channel > 15 {
            return Err(HumanizeError::InvalidChannel { channel });
        }
    }

    Ok(())
}

fn validate_velocity_curve(curve: &VelocityCurveMode) -> Result<(), HumanizeError> {
    match curve {
        VelocityCurveMode::Linear => Ok(()),
        VelocityCurveMode::Exponential { gamma } => {
            if !gamma.is_finite() || *gamma < 0.05 || *gamma > 20.0 {
                return Err(HumanizeError::InvalidExponentialGamma { gamma: *gamma });
            }
            Ok(())
        }
        VelocityCurveMode::SCurve {
            steepness,
            midpoint,
        } => {
            if !steepness.is_finite()
                || !midpoint.is_finite()
                || *steepness < 0.1
                || *steepness > 30.0
                || *midpoint < 0.05
                || *midpoint > 0.95
            {
                return Err(HumanizeError::InvalidSCurveParameters {
                    steepness: *steepness,
                    midpoint: *midpoint,
                });
            }
            Ok(())
        }
        VelocityCurveMode::PiecewiseLinear { knots } => {
            if knots.len() < 2 {
                return Err(HumanizeError::InvalidPiecewiseCurve {
                    reason: String::from("控制点数量不得少于 2 个"),
                });
            }
            let mut prev_input: Option<f64> = None;
            for knot in knots {
                if !knot.input.is_finite()
                    || !knot.output.is_finite()
                    || knot.input < 0.0
                    || knot.input > 1.0
                    || knot.output < 0.0
                    || knot.output > 1.0
                {
                    return Err(HumanizeError::InvalidPiecewiseCurve {
                        reason: String::from(
                            "控制点输入与输出坐标必须在 0.0..=1.0 范围内且为有限实数",
                        ),
                    });
                }
                if let Some(prev) = prev_input
                    && knot.input <= prev
                {
                    return Err(HumanizeError::InvalidPiecewiseCurve {
                        reason: String::from("控制点输入坐标必须严格单调递增"),
                    });
                }
                prev_input = Some(knot.input);
            }
            let first = knots[0];
            let last = knots[knots.len() - 1];
            if first.input.abs() > 1e-9 || (last.input - 1.0).abs() > 1e-9 {
                return Err(HumanizeError::InvalidPiecewiseCurve {
                    reason: String::from("首尾控制点的输入坐标必须分别为 0.0 与 1.0"),
                });
            }
            Ok(())
        }
    }
}

pub fn evaluate_velocity_curve(
    curve: &VelocityCurveMode,
    normalized_x: f64,
) -> Result<f64, HumanizeError> {
    validate_velocity_curve(curve)?;
    let x = clamp_f64(normalized_x, 0.0, 1.0);
    let y = match curve {
        VelocityCurveMode::Linear => x,
        VelocityCurveMode::Exponential { gamma } => x.powf(*gamma),
        VelocityCurveMode::SCurve {
            steepness,
            midpoint,
        } => {
            let s0 = 1.0 / (1.0 + (steepness * midpoint).exp());
            let s1 = 1.0 / (1.0 + (-steepness * (1.0 - midpoint)).exp());
            let sx = 1.0 / (1.0 + (-steepness * (x - midpoint)).exp());
            let span = s1 - s0;
            if span.abs() <= 1e-12 {
                x
            } else {
                (sx - s0) / span
            }
        }
        VelocityCurveMode::PiecewiseLinear { knots } => {
            let mut result = knots[knots.len() - 1].output;
            for window in knots.windows(2) {
                let left = window[0];
                let right = window[1];
                if x >= left.input && x <= right.input {
                    let t = (x - left.input) / (right.input - left.input);
                    result = left.output + t * (right.output - left.output);
                    break;
                }
            }
            result
        }
    };
    Ok(clamp_f64(y, 0.0, 1.0))
}

#[derive(Debug, Clone)]
pub struct MidiHumanizePipeline {
    config: HumanizeConfig,
    ticks_per_beat: u64,
    ticks_per_bar: u64,
    subdivision_ticks: u64,
}

impl MidiHumanizePipeline {
    pub fn new(config: HumanizeConfig) -> Result<Self, HumanizeError> {
        validate_config(&config)?;
        let ticks_per_beat = config.grid.ticks_per_beat()?;
        let ticks_per_bar = config.grid.ticks_per_bar()?;
        let subdivision_ticks = config.grid.subdivision_ticks()?;
        Ok(Self {
            config,
            ticks_per_beat,
            ticks_per_bar,
            subdivision_ticks,
        })
    }

    pub fn config(&self) -> &HumanizeConfig {
        &self.config
    }

    pub fn classify_beat_position(&self, tick: u64) -> BeatPositionClass {
        let tick_in_bar = tick % self.ticks_per_bar;
        if tick_in_bar == 0 {
            return BeatPositionClass::Downbeat;
        }
        let tick_in_beat = tick % self.ticks_per_beat;
        if tick_in_beat == 0 {
            let beat_index = tick_in_bar / self.ticks_per_beat;
            let beats = self.config.grid.beats_per_bar as u64;
            if beats >= 4 && beats % 2 == 0 && beat_index == beats / 2 {
                return BeatPositionClass::StrongBeat;
            }
            return BeatPositionClass::WeakBeat;
        }
        if self.config.grid.subdivision_per_beat > 1 && tick_in_beat % self.subdivision_ticks == 0 {
            return BeatPositionClass::OffbeatSubdivision;
        }
        BeatPositionClass::FreePosition
    }

    pub fn compute_deterministic_timing_shift(&self, tick: u64) -> (BeatPositionClass, i64) {
        let beat_class = self.classify_beat_position(tick);
        let mt = &self.config.microtiming;
        let beat_bias = match beat_class {
            BeatPositionClass::Downbeat => mt.downbeat_bias_ticks,
            BeatPositionClass::StrongBeat => mt.strong_beat_bias_ticks,
            BeatPositionClass::WeakBeat => mt.weak_beat_bias_ticks,
            BeatPositionClass::OffbeatSubdivision => mt.subdivision_bias_ticks,
            BeatPositionClass::FreePosition => 0,
        };
        let swing_shift = self.compute_swing_offset_ticks(tick);
        let total = mt
            .push_pull_ticks
            .saturating_add(beat_bias)
            .saturating_add(swing_shift);
        (beat_class, total)
    }

    pub fn compute_swing_offset_ticks(&self, tick: u64) -> i64 {
        let mt = &self.config.microtiming;
        if self.config.grid.subdivision_per_beat < 2 || mt.swing_strength == 0.0 {
            return 0;
        }
        let tick_in_beat = tick % self.ticks_per_beat;
        if tick_in_beat % self.subdivision_ticks != 0 {
            return 0;
        }
        let sub_index = tick_in_beat / self.subdivision_ticks;
        if sub_index % 2 == 1 {
            let delta =
                (mt.swing_ratio - 0.5) * 2.0 * (self.subdivision_ticks as f64) * mt.swing_strength;
            delta.round() as i64
        } else {
            0
        }
    }

    pub fn map_velocity(
        &self,
        velocity: u8,
        beat_class: BeatPositionClass,
        jitter_delta: f64,
    ) -> Result<u8, HumanizeError> {
        if velocity == 0 || velocity > 127 {
            return Err(HumanizeError::InvalidNoteVelocity {
                note_id: 0,
                velocity,
            });
        }
        let vel_cfg = &self.config.velocity;
        let norm_in = ((velocity - 1) as f64) / 126.0;
        let norm_out = evaluate_velocity_curve(&vel_cfg.curve, norm_in)?;
        let mut shaped = 1.0 + norm_out * 126.0;

        let accent = match beat_class {
            BeatPositionClass::Downbeat => vel_cfg.accent_downbeat_delta,
            BeatPositionClass::StrongBeat => vel_cfg.accent_strong_beat_delta,
            BeatPositionClass::WeakBeat => vel_cfg.accent_weak_beat_delta,
            BeatPositionClass::OffbeatSubdivision => vel_cfg.accent_subdivision_delta,
            BeatPositionClass::FreePosition => 0,
        };
        shaped += (accent as f64) + jitter_delta;

        if vel_cfg.soft_gate_threshold > 0 && shaped < (vel_cfg.soft_gate_threshold as f64) {
            shaped *= vel_cfg.soft_gate_attenuation;
        }

        let threshold = vel_cfg.compressor_threshold as f64;
        if shaped > threshold && vel_cfg.compressor_ratio > 1.0 {
            shaped = threshold + (shaped - threshold) / vel_cfg.compressor_ratio;
        }

        shaped += vel_cfg.makeup_gain as f64;

        let rounded = shaped.round() as i64;
        let clamped = clamp_i64(
            rounded,
            vel_cfg.min_velocity as i64,
            vel_cfg.max_velocity as i64,
        );
        Ok(clamped as u8)
    }

    pub fn compute_sustain_windows(
        &self,
        sustain_events: &[SustainPedalEvent],
        timeline_end_tick: u64,
    ) -> Result<Vec<SustainWindow>, HumanizeError> {
        let mut by_channel: BTreeMap<u8, Vec<SustainPedalEvent>> = BTreeMap::new();
        for &event in sustain_events {
            if event.channel > 15 {
                return Err(HumanizeError::InvalidChannel {
                    channel: event.channel,
                });
            }
            if event.value > 127 {
                return Err(HumanizeError::InvalidSustainValue {
                    event_id: event.id,
                    value: event.value,
                });
            }
            by_channel.entry(event.channel).or_default().push(event);
        }

        let threshold = self.config.duration_overlap.sustain_cc64_threshold;
        let mut windows = Vec::new();

        for (channel, mut events) in by_channel {
            events.sort_by_key(|e| (e.tick, e.id));
            let mut active_start: Option<u64> = None;
            for event in events {
                let pressed = event.value >= threshold;
                match (active_start, pressed) {
                    (None, true) => {
                        active_start = Some(event.tick);
                    }
                    (Some(start), false) => {
                        if event.tick >= start {
                            windows.push(SustainWindow {
                                channel,
                                start_tick: start,
                                end_tick: event.tick,
                            });
                        }
                        active_start = None;
                    }
                    _ => {}
                }
            }
            if let Some(start) = active_start {
                let end = if timeline_end_tick >= start {
                    timeline_end_tick
                } else {
                    start
                };
                windows.push(SustainWindow {
                    channel,
                    start_tick: start,
                    end_tick: end,
                });
            }
        }

        windows.sort_by_key(|w| (w.channel, w.start_tick, w.end_tick));
        Ok(windows)
    }

    pub fn process_batch(
        &self,
        input: &HumanizeBatchInput,
    ) -> Result<HumanizeBatchOutput, HumanizeError> {
        let mut seen_ids = BTreeSet::new();
        for note in &input.notes {
            if !seen_ids.insert(note.id) {
                return Err(HumanizeError::DuplicateNoteId { note_id: note.id });
            }
            if note.channel > 15 {
                return Err(HumanizeError::InvalidChannel {
                    channel: note.channel,
                });
            }
            if note.pitch > 127 {
                return Err(HumanizeError::InvalidNotePitch {
                    note_id: note.id,
                    pitch: note.pitch,
                });
            }
            if note.velocity == 0 || note.velocity > 127 {
                return Err(HumanizeError::InvalidNoteVelocity {
                    note_id: note.id,
                    velocity: note.velocity,
                });
            }
            if note.duration_ticks == 0 {
                return Err(HumanizeError::ZeroNoteDuration { note_id: note.id });
            }
        }

        let mut indexed_notes: Vec<(usize, MidiNoteEvent)> =
            input.notes.iter().copied().enumerate().collect();
        indexed_notes.sort_by_key(|&(_, n)| (n.channel, n.start_tick, n.pitch, n.id));

        let chord_base_jitters = self.compute_chord_base_jitters(&indexed_notes);

        let mut processed_pairs: Vec<(usize, HumanizedMidiNote)> =
            Vec::with_capacity(input.notes.len());
        let mut max_end_tick: u64 = 0;

        for (orig_idx, note) in indexed_notes {
            let beat_class = self.classify_beat_position(note.start_tick);
            let channel_included = self.config.channel_filter.is_empty()
                || self.config.channel_filter.contains(&note.channel);

            if !channel_included {
                let end_tick = note.start_tick.saturating_add(note.duration_ticks);
                if end_tick > max_end_tick {
                    max_end_tick = end_tick;
                }
                processed_pairs.push((
                    orig_idx,
                    HumanizedMidiNote {
                        original_id: note.id,
                        channel: note.channel,
                        pitch: note.pitch,
                        beat_class,
                        original_start_tick: note.start_tick,
                        humanized_start_tick: note.start_tick,
                        timing_offset_ticks: 0,
                        original_duration_ticks: note.duration_ticks,
                        humanized_duration_ticks: note.duration_ticks,
                        original_velocity: note.velocity,
                        humanized_velocity: note.velocity,
                        clipped_for_overlap: false,
                        extended_by_sustain: false,
                        pedal_window_index: None,
                        bypassed_by_channel_filter: true,
                    },
                ));
                continue;
            }

            let (_, deterministic_shift) = self.compute_deterministic_timing_shift(note.start_tick);
            let mut prng = SplitMix64::from_seed(mix_note_seed(
                self.config.seed,
                note.channel,
                note.pitch,
                note.id,
                0x1111_2222_3333_4444,
            ));

            let raw_timing_jitter = prng.next_clamped_gaussian(
                self.config.microtiming.jitter_std_dev_ticks,
                self.config.microtiming.jitter_max_abs_ticks as f64,
            );
            let effective_timing_jitter = if self.config.microtiming.preserve_chord_cohesion {
                let base_jitter = match chord_base_jitters.get(&note.id) {
                    Some(&val) => val,
                    None => 0.0,
                };
                let spread = raw_timing_jitter * self.config.microtiming.chord_spread_scale;
                clamp_f64(
                    base_jitter + spread,
                    -(self.config.microtiming.jitter_max_abs_ticks as f64),
                    self.config.microtiming.jitter_max_abs_ticks as f64,
                )
            } else {
                raw_timing_jitter
            };

            let jitter_ticks = effective_timing_jitter.round() as i64;
            let computed_start = (note.start_tick as i64)
                .saturating_add(deterministic_shift)
                .saturating_add(jitter_ticks);

            let humanized_start_tick = if computed_start < 0 {
                if self.config.microtiming.clamp_negative_to_zero {
                    0u64
                } else {
                    return Err(HumanizeError::NegativeHumanizedStartTick {
                        note_id: note.id,
                        computed_tick: computed_start,
                    });
                }
            } else {
                computed_start as u64
            };
            let actual_timing_offset = (humanized_start_tick as i64) - (note.start_tick as i64);

            let vel_jitter = prng.next_clamped_gaussian(
                self.config.velocity.jitter_std_dev,
                self.config.velocity.jitter_max_abs as f64,
            );
            let humanized_velocity = self.map_velocity(note.velocity, beat_class, vel_jitter)?;

            let dur_jitter = prng.next_clamped_gaussian(
                self.config.duration_overlap.duration_jitter_std_dev_ticks,
                self.config.duration_overlap.duration_jitter_max_abs_ticks as f64,
            );
            let scaled_dur = (note.duration_ticks as f64)
                * self.config.duration_overlap.duration_scale
                + dur_jitter;
            let min_dur = self.config.duration_overlap.min_duration_ticks;
            let humanized_duration_ticks = if scaled_dur.round() < (min_dur as f64) {
                min_dur
            } else {
                scaled_dur.round() as u64
            };

            let end_tick = humanized_start_tick.saturating_add(humanized_duration_ticks);
            if end_tick > max_end_tick {
                max_end_tick = end_tick;
            }

            processed_pairs.push((
                orig_idx,
                HumanizedMidiNote {
                    original_id: note.id,
                    channel: note.channel,
                    pitch: note.pitch,
                    beat_class,
                    original_start_tick: note.start_tick,
                    humanized_start_tick,
                    timing_offset_ticks: actual_timing_offset,
                    original_duration_ticks: note.duration_ticks,
                    humanized_duration_ticks,
                    original_velocity: note.velocity,
                    humanized_velocity,
                    clipped_for_overlap: false,
                    extended_by_sustain: false,
                    pedal_window_index: None,
                    bypassed_by_channel_filter: false,
                },
            ));
        }

        processed_pairs.sort_by_key(|&(orig_idx, _)| orig_idx);
        let mut notes: Vec<HumanizedMidiNote> =
            processed_pairs.into_iter().map(|(_, n)| n).collect();

        let sustain_windows = self.compute_sustain_windows(&input.sustain_events, max_end_tick)?;

        if self
            .config
            .duration_overlap
            .enable_sustain_window_correction
            && !sustain_windows.is_empty()
        {
            self.apply_sustain_window_correction(&mut notes, &sustain_windows);
        }

        if self.config.duration_overlap.prevent_same_pitch_overlap {
            self.apply_same_pitch_overlap_prevention(&mut notes);
        }

        let summary = self.build_summary(&notes, sustain_windows.len());
        Ok(HumanizeBatchOutput {
            notes,
            sustain_windows,
            summary,
        })
    }

    fn compute_chord_base_jitters(
        &self,
        sorted_notes: &[(usize, MidiNoteEvent)],
    ) -> BTreeMap<u64, f64> {
        let mut result = BTreeMap::new();
        if !self.config.microtiming.preserve_chord_cohesion {
            return result;
        }
        let window = self.config.microtiming.chord_window_ticks;
        let mut group_idx: u64 = 0;
        let mut current_channel: Option<u8> = None;
        let mut anchor_tick: u64 = 0;
        let mut current_base_jitter: f64 = 0.0;

        for &(_, note) in sorted_notes {
            let starts_new_group = match current_channel {
                None => true,
                Some(ch) => {
                    ch != note.channel || note.start_tick.saturating_sub(anchor_tick) > window
                }
            };
            if starts_new_group {
                group_idx = group_idx.wrapping_add(1);
                current_channel = Some(note.channel);
                anchor_tick = note.start_tick;
                let mut prng = SplitMix64::from_seed(mix_note_seed(
                    self.config.seed,
                    note.channel,
                    0,
                    group_idx,
                    0x5555_6666_7777_8888,
                ));
                current_base_jitter = prng.next_clamped_gaussian(
                    self.config.microtiming.jitter_std_dev_ticks,
                    self.config.microtiming.jitter_max_abs_ticks as f64,
                );
            }
            result.insert(note.id, current_base_jitter);
        }
        result
    }

    fn apply_sustain_window_correction(
        &self,
        notes: &mut [HumanizedMidiNote],
        windows: &[SustainWindow],
    ) {
        let tail = self.config.duration_overlap.sustain_release_tail_ticks;
        for note in notes.iter_mut() {
            if note.bypassed_by_channel_filter {
                continue;
            }
            let note_end = note
                .humanized_start_tick
                .saturating_add(note.humanized_duration_ticks);
            for (win_idx, window) in windows.iter().enumerate() {
                if window.channel != note.channel {
                    continue;
                }
                if note_end >= window.start_tick && note_end <= window.end_tick {
                    let target_end = window.end_tick.saturating_add(tail);
                    if target_end > note_end {
                        note.humanized_duration_ticks =
                            target_end.saturating_sub(note.humanized_start_tick);
                        note.extended_by_sustain = true;
                        note.pedal_window_index = Some(win_idx);
                    }
                    break;
                }
            }
        }
    }

    fn apply_same_pitch_overlap_prevention(&self, notes: &mut [HumanizedMidiNote]) {
        let mut groups: BTreeMap<(u8, u8), Vec<usize>> = BTreeMap::new();
        for (idx, note) in notes.iter().enumerate() {
            if note.bypassed_by_channel_filter {
                continue;
            }
            groups
                .entry((note.channel, note.pitch))
                .or_default()
                .push(idx);
        }

        let base_gap = self.config.duration_overlap.overlap_gap_ticks;
        let sustain_gap = self.config.duration_overlap.sustain_retrigger_gap_ticks;

        for (_, mut indices) in groups {
            if indices.len() < 2 {
                continue;
            }
            indices.sort_by_key(|&idx| {
                (
                    notes[idx].humanized_start_tick,
                    notes[idx].original_start_tick,
                    notes[idx].original_id,
                )
            });

            for pair_pos in 0..(indices.len() - 1) {
                let curr_idx = indices[pair_pos];
                let next_idx = indices[pair_pos + 1];

                let curr_start = notes[curr_idx].humanized_start_tick;
                let curr_dur = notes[curr_idx].humanized_duration_ticks;
                let curr_end = curr_start.saturating_add(curr_dur);
                let next_start = notes[next_idx].humanized_start_tick;

                let required_gap = if notes[curr_idx].extended_by_sustain {
                    if sustain_gap > base_gap {
                        sustain_gap
                    } else {
                        base_gap
                    }
                } else {
                    base_gap
                };

                let max_allowed_end = next_start.saturating_sub(required_gap);
                if curr_end > max_allowed_end {
                    let new_dur = if max_allowed_end > curr_start {
                        max_allowed_end - curr_start
                    } else {
                        1
                    };
                    if new_dur < notes[curr_idx].humanized_duration_ticks {
                        notes[curr_idx].humanized_duration_ticks = new_dur;
                        notes[curr_idx].clipped_for_overlap = true;
                    }
                }
            }
        }
    }

    fn build_summary(
        &self,
        notes: &[HumanizedMidiNote],
        sustain_window_count: usize,
    ) -> HumanizeSummary {
        let total_notes = notes.len();
        let mut processed_notes: usize = 0;
        let mut skipped_notes: usize = 0;
        let mut sum_timing_offset: i64 = 0;
        let mut max_abs_timing_offset_ticks: u64 = 0;
        let mut sum_velocity_delta: i64 = 0;
        let mut min_output_velocity: Option<u8> = None;
        let mut max_output_velocity: Option<u8> = None;
        let mut overlap_clipped_count: usize = 0;
        let mut sustain_extended_count: usize = 0;
        let mut per_channel_note_counts: BTreeMap<u8, usize> = BTreeMap::new();

        for note in notes {
            *per_channel_note_counts.entry(note.channel).or_insert(0) += 1;
            if note.bypassed_by_channel_filter {
                skipped_notes += 1;
                continue;
            }
            processed_notes += 1;
            sum_timing_offset = sum_timing_offset.saturating_add(note.timing_offset_ticks);
            let abs_off = note.timing_offset_ticks.unsigned_abs();
            if abs_off > max_abs_timing_offset_ticks {
                max_abs_timing_offset_ticks = abs_off;
            }
            let vel_delta = (note.humanized_velocity as i64) - (note.original_velocity as i64);
            sum_velocity_delta = sum_velocity_delta.saturating_add(vel_delta);

            min_output_velocity = Some(match min_output_velocity {
                Some(prev) => {
                    if note.humanized_velocity < prev {
                        note.humanized_velocity
                    } else {
                        prev
                    }
                }
                None => note.humanized_velocity,
            });
            max_output_velocity = Some(match max_output_velocity {
                Some(prev) => {
                    if note.humanized_velocity > prev {
                        note.humanized_velocity
                    } else {
                        prev
                    }
                }
                None => note.humanized_velocity,
            });

            if note.clipped_for_overlap {
                overlap_clipped_count += 1;
            }
            if note.extended_by_sustain {
                sustain_extended_count += 1;
            }
        }

        let mean_timing_offset_ticks = if processed_notes > 0 {
            (sum_timing_offset as f64) / (processed_notes as f64)
        } else {
            0.0
        };
        let mean_velocity_delta = if processed_notes > 0 {
            (sum_velocity_delta as f64) / (processed_notes as f64)
        } else {
            0.0
        };

        HumanizeSummary {
            total_notes,
            processed_notes,
            skipped_notes,
            mean_timing_offset_ticks,
            max_abs_timing_offset_ticks,
            mean_velocity_delta,
            min_output_velocity,
            max_output_velocity,
            overlap_clipped_count,
            sustain_extended_count,
            sustain_window_count,
            per_channel_note_counts,
        }
    }
}

#[cfg(test)]
mod tests;
