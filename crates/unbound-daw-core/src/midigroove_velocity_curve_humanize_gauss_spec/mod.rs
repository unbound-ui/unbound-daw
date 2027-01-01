use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::TAU;
use std::fmt;

const MIDI1_MAX_VELOCITY: u8 = 127;
const MIDI2_MAX_VELOCITY: u16 = 65_535;
const DEFAULT_PPQ: u64 = 960;
const MAX_HUMANIZE_TICK_LIMIT: i64 = 480;
const MAX_HUMANIZE_VELOCITY_LIMIT: i16 = 64;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

pub fn default_ppq() -> u64 {
    DEFAULT_PPQ
}

pub fn midi1_max_velocity() -> u8 {
    MIDI1_MAX_VELOCITY
}

pub fn midi2_max_velocity() -> u16 {
    MIDI2_MAX_VELOCITY
}

#[derive(Debug, Clone, PartialEq)]
pub enum MidiGrooveError {
    VelocityOutOfRange {
        value: u8,
        max_allowed: u8,
    },
    InvalidVelocityRange {
        min_val: u8,
        max_val: u8,
    },
    InvalidVelocity16Range {
        min_val: u16,
        max_val: u16,
    },
    InvalidCurveParameter {
        param_name: String,
        reason: String,
    },
    NonFiniteValue {
        field_name: String,
    },
    NonMonotonicCurve {
        step_index: usize,
        previous: f64,
        current: f64,
    },
    InvalidHumanizeConfig {
        reason: String,
    },
    InvalidNoteInput {
        note_id: u64,
        reason: String,
    },
    InvalidHistogramConfig {
        buckets: usize,
    },
}

impl fmt::Display for MidiGrooveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::VelocityOutOfRange { value, max_allowed } => {
                write!(
                    f,
                    "力度值超出允许范围：当前值为 {}，最大允许值为 {}",
                    value, max_allowed
                )
            }
            Self::InvalidVelocityRange { min_val, max_val } => {
                write!(
                    f,
                    "无效的 7 位力度输出区间：下限 {} 与上限 {} 不满足合法约束",
                    min_val, max_val
                )
            }
            Self::InvalidVelocity16Range { min_val, max_val } => {
                write!(
                    f,
                    "无效的 16 位力度区间：下限 {} 大于上限 {}",
                    min_val, max_val
                )
            }
            Self::InvalidCurveParameter { param_name, reason } => {
                write!(f, "力度响应曲线参数「{}」无效：{}", param_name, reason)
            }
            Self::NonFiniteValue { field_name } => {
                write!(f, "字段「{}」包含非有限浮点数（NaN 或无穷大）", field_name)
            }
            Self::NonMonotonicCurve {
                step_index,
                previous,
                current,
            } => {
                write!(
                    f,
                    "力度曲线在采样点 {} 破坏单调性：前值 {:.6} 大于当前值 {:.6}",
                    step_index, previous, current
                )
            }
            Self::InvalidHumanizeConfig { reason } => {
                write!(f, "高斯人性化配置无效：{}", reason)
            }
            Self::InvalidNoteInput { note_id, reason } => {
                write!(f, "音符 {} 输入参数无效：{}", note_id, reason)
            }
            Self::InvalidHistogramConfig { buckets } => {
                write!(f, "直方图分桶数 {} 无效，必须在 2 到 128 之间", buckets)
            }
        }
    }
}

impl std::error::Error for MidiGrooveError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VelocityResolution {
    Midi1SevenBit,
    Midi2SixteenBit,
}

pub fn midi1_to_midi2_velocity(v7: u8) -> Result<u16, MidiGrooveError> {
    if v7 > MIDI1_MAX_VELOCITY {
        return Err(MidiGrooveError::VelocityOutOfRange {
            value: v7,
            max_allowed: MIDI1_MAX_VELOCITY,
        });
    }
    if v7 == 0 {
        return Ok(0);
    }
    let shifted = u16::from(v7) << 9;
    if v7 <= 64 {
        Ok(shifted)
    } else {
        let repeat_bits = u16::from(v7 & 0x3f);
        Ok(shifted | (repeat_bits << 3) | (repeat_bits >> 3))
    }
}

pub fn midi2_to_midi1_velocity(v16: u16) -> u8 {
    if v16 == 0 {
        return 0;
    }
    let downscaled = (v16 >> 9) as u8;
    if downscaled == 0 {
        1
    } else {
        downscaled.min(MIDI1_MAX_VELOCITY)
    }
}

pub fn midi1_to_unit_f64(v7: u8) -> Result<f64, MidiGrooveError> {
    if v7 > MIDI1_MAX_VELOCITY {
        return Err(MidiGrooveError::VelocityOutOfRange {
            value: v7,
            max_allowed: MIDI1_MAX_VELOCITY,
        });
    }
    Ok(f64::from(v7) / f64::from(MIDI1_MAX_VELOCITY))
}

pub fn unit_f64_to_midi1(unit: f64, preserve_nonzero: bool) -> Result<u8, MidiGrooveError> {
    if !unit.is_finite() {
        return Err(MidiGrooveError::NonFiniteValue {
            field_name: String::from("归一化力度"),
        });
    }
    let clamped = unit.clamp(0.0, 1.0);
    let rounded = (clamped * f64::from(MIDI1_MAX_VELOCITY)).round() as u8;
    let bounded = rounded.min(MIDI1_MAX_VELOCITY);
    if preserve_nonzero && clamped > 0.0 && bounded == 0 {
        Ok(1)
    } else {
        Ok(bounded)
    }
}

pub fn midi2_to_unit_f64(v16: u16) -> f64 {
    f64::from(v16) / f64::from(MIDI2_MAX_VELOCITY)
}

pub fn unit_f64_to_midi2(unit: f64, preserve_nonzero: bool) -> Result<u16, MidiGrooveError> {
    if !unit.is_finite() {
        return Err(MidiGrooveError::NonFiniteValue {
            field_name: String::from("归一化 16 位力度"),
        });
    }
    let clamped = unit.clamp(0.0, 1.0);
    let rounded = (clamped * f64::from(MIDI2_MAX_VELOCITY)).round() as u16;
    if preserve_nonzero && clamped > 0.0 && rounded == 0 {
        Ok(1)
    } else {
        Ok(rounded)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum VelocityCurveKind {
    Linear {
        slope: f64,
        offset: f64,
    },
    Gamma {
        gamma: f64,
    },
    SCurve {
        steepness: f64,
        midpoint: f64,
    },
    Logarithmic {
        strength: f64,
    },
    Exponential {
        strength: f64,
    },
    Fixed {
        velocity_7bit: u8,
    },
    Compander {
        threshold: f64,
        ratio: f64,
        knee_width: f64,
        makeup_gain: f64,
        gate_floor: f64,
        gate_attenuation: f64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct VelocityCurveConfig {
    pub kind: VelocityCurveKind,
    pub min_output_7bit: u8,
    pub max_output_7bit: u8,
    pub preserve_zero_as_note_off: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonotonicityReport {
    pub is_monotonic_7bit: bool,
    pub is_strictly_increasing_7bit: bool,
    pub is_monotonic_16bit: bool,
    pub plateau_steps_7bit: usize,
    pub min_mapped_7bit: u8,
    pub max_mapped_7bit: u8,
    pub sampled_16bit_points: usize,
}

impl Default for VelocityCurveConfig {
    fn default() -> Self {
        Self {
            kind: VelocityCurveKind::Linear {
                slope: 1.0,
                offset: 0.0,
            },
            min_output_7bit: 1,
            max_output_7bit: MIDI1_MAX_VELOCITY,
            preserve_zero_as_note_off: true,
        }
    }
}

impl VelocityCurveConfig {
    pub fn validate(&self) -> Result<(), MidiGrooveError> {
        if self.min_output_7bit == 0
            || self.max_output_7bit > MIDI1_MAX_VELOCITY
            || self.min_output_7bit > self.max_output_7bit
        {
            return Err(MidiGrooveError::InvalidVelocityRange {
                min_val: self.min_output_7bit,
                max_val: self.max_output_7bit,
            });
        }
        match self.kind {
            VelocityCurveKind::Linear { slope, offset } => {
                require_finite("线性斜率", slope)?;
                require_finite("线性偏移", offset)?;
                if !(0.01..=10.0).contains(&slope) {
                    return Err(MidiGrooveError::InvalidCurveParameter {
                        param_name: String::from("slope"),
                        reason: String::from("斜率必须在 0.01 到 10.0 之间"),
                    });
                }
                if !(-1.0..=1.0).contains(&offset) {
                    return Err(MidiGrooveError::InvalidCurveParameter {
                        param_name: String::from("offset"),
                        reason: String::from("偏移量必须在 -1.0 到 1.0 之间"),
                    });
                }
            }
            VelocityCurveKind::Gamma { gamma } => {
                require_finite("伽马指数", gamma)?;
                if !(0.1..=10.0).contains(&gamma) {
                    return Err(MidiGrooveError::InvalidCurveParameter {
                        param_name: String::from("gamma"),
                        reason: String::from("伽马指数必须在 0.1 到 10.0 之间"),
                    });
                }
            }
            VelocityCurveKind::SCurve {
                steepness,
                midpoint,
            } => {
                require_finite("S 曲线陡度", steepness)?;
                require_finite("S 曲线中点", midpoint)?;
                if !(0.1..=20.0).contains(&steepness) {
                    return Err(MidiGrooveError::InvalidCurveParameter {
                        param_name: String::from("steepness"),
                        reason: String::from("陡度必须在 0.1 到 20.0 之间"),
                    });
                }
                if !(0.05..=0.95).contains(&midpoint) {
                    return Err(MidiGrooveError::InvalidCurveParameter {
                        param_name: String::from("midpoint"),
                        reason: String::from("中点必须在 0.05 到 0.95 之间"),
                    });
                }
            }
            VelocityCurveKind::Logarithmic { strength } => {
                require_finite("对数曲率强度", strength)?;
                if !(0.01..=100.0).contains(&strength) {
                    return Err(MidiGrooveError::InvalidCurveParameter {
                        param_name: String::from("strength"),
                        reason: String::from("对数强度必须在 0.01 到 100.0 之间"),
                    });
                }
            }
            VelocityCurveKind::Exponential { strength } => {
                require_finite("指数曲率强度", strength)?;
                if !(0.01..=20.0).contains(&strength) {
                    return Err(MidiGrooveError::InvalidCurveParameter {
                        param_name: String::from("strength"),
                        reason: String::from("指数强度必须在 0.01 到 20.0 之间"),
                    });
                }
            }
            VelocityCurveKind::Fixed { velocity_7bit } => {
                if velocity_7bit == 0 || velocity_7bit > MIDI1_MAX_VELOCITY {
                    return Err(MidiGrooveError::InvalidCurveParameter {
                        param_name: String::from("velocity_7bit"),
                        reason: String::from("固定力度必须在 1 到 127 之间"),
                    });
                }
            }
            VelocityCurveKind::Compander {
                threshold,
                ratio,
                knee_width,
                makeup_gain,
                gate_floor,
                gate_attenuation,
            } => {
                require_finite("压缩门限", threshold)?;
                require_finite("压缩比率", ratio)?;
                require_finite("软拐点宽度", knee_width)?;
                require_finite("补偿增益", makeup_gain)?;
                require_finite("噪声门限", gate_floor)?;
                require_finite("门限衰减系数", gate_attenuation)?;
                if !(0.05..=0.95).contains(&threshold) {
                    return Err(MidiGrooveError::InvalidCurveParameter {
                        param_name: String::from("threshold"),
                        reason: String::from("门限必须在 0.05 到 0.95 之间"),
                    });
                }
                if !(0.1..=20.0).contains(&ratio) {
                    return Err(MidiGrooveError::InvalidCurveParameter {
                        param_name: String::from("ratio"),
                        reason: String::from("压缩或扩展比率必须在 0.1 到 20.0 之间"),
                    });
                }
                if !(0.0..=0.5).contains(&knee_width) {
                    return Err(MidiGrooveError::InvalidCurveParameter {
                        param_name: String::from("knee_width"),
                        reason: String::from("软拐点宽度必须在 0.0 到 0.5 之间"),
                    });
                }
                if !(0.1..=4.0).contains(&makeup_gain) {
                    return Err(MidiGrooveError::InvalidCurveParameter {
                        param_name: String::from("makeup_gain"),
                        reason: String::from("补偿增益必须在 0.1 到 4.0 之间"),
                    });
                }
                if !(0.0..=0.5).contains(&gate_floor) || gate_floor >= threshold {
                    return Err(MidiGrooveError::InvalidCurveParameter {
                        param_name: String::from("gate_floor"),
                        reason: String::from("门限底噪必须在 0.0 到 0.5 之间且小于压缩门限"),
                    });
                }
                if !(0.0..=1.0).contains(&gate_attenuation) {
                    return Err(MidiGrooveError::InvalidCurveParameter {
                        param_name: String::from("gate_attenuation"),
                        reason: String::from("门限衰减系数必须在 0.0 到 1.0 之间"),
                    });
                }
            }
        }
        Ok(())
    }

    pub fn evaluate_unit(&self, input_unit: f64) -> Result<f64, MidiGrooveError> {
        self.validate()?;
        require_finite("输入归一化力度", input_unit)?;
        let x = input_unit.clamp(0.0, 1.0);
        let raw = match self.kind {
            VelocityCurveKind::Linear { slope, offset } => (slope * x + offset).clamp(0.0, 1.0),
            VelocityCurveKind::Gamma { gamma } => x.powf(gamma).clamp(0.0, 1.0),
            VelocityCurveKind::SCurve {
                steepness,
                midpoint,
            } => {
                let s0 = logistic(0.0, steepness, midpoint);
                let s1 = logistic(1.0, steepness, midpoint);
                let sx = logistic(x, steepness, midpoint);
                let span = s1 - s0;
                if span.abs() <= f64::EPSILON {
                    x
                } else {
                    ((sx - s0) / span).clamp(0.0, 1.0)
                }
            }
            VelocityCurveKind::Logarithmic { strength } => {
                let denom = (1.0 + strength).ln();
                if denom.abs() <= f64::EPSILON {
                    x
                } else {
                    ((1.0 + strength * x).ln() / denom).clamp(0.0, 1.0)
                }
            }
            VelocityCurveKind::Exponential { strength } => {
                let denom = strength.exp() - 1.0;
                if denom.abs() <= f64::EPSILON {
                    x
                } else {
                    (((strength * x).exp() - 1.0) / denom).clamp(0.0, 1.0)
                }
            }
            VelocityCurveKind::Fixed { velocity_7bit } => {
                f64::from(velocity_7bit) / f64::from(MIDI1_MAX_VELOCITY)
            }
            VelocityCurveKind::Compander {
                threshold,
                ratio,
                knee_width,
                makeup_gain,
                gate_floor,
                gate_attenuation,
            } => {
                let gated = if gate_floor > 0.0 && x < gate_floor {
                    x * gate_attenuation
                } else {
                    x
                };
                let half_knee = knee_width * 0.5;
                let shaped = if gated <= threshold - half_knee {
                    gated
                } else if gated >= threshold + half_knee {
                    threshold + (gated - threshold) / ratio
                } else {
                    let delta = gated - (threshold - half_knee);
                    gated + (1.0 / ratio - 1.0) * (delta * delta) / (2.0 * knee_width)
                };
                (shaped * makeup_gain).clamp(0.0, 1.0)
            }
        };
        Ok(raw)
    }

    pub fn map_velocity_7bit(&self, input: u8) -> Result<u8, MidiGrooveError> {
        self.validate()?;
        if input > MIDI1_MAX_VELOCITY {
            return Err(MidiGrooveError::VelocityOutOfRange {
                value: input,
                max_allowed: MIDI1_MAX_VELOCITY,
            });
        }
        if input == 0 && self.preserve_zero_as_note_off {
            return Ok(0);
        }
        let unit_in = midi1_to_unit_f64(input)?;
        let unit_out = self.evaluate_unit(unit_in)?;
        let min_u = f64::from(self.min_output_7bit);
        let max_u = f64::from(self.max_output_7bit);
        let scaled = min_u + (max_u - min_u) * unit_out;
        let clamped = scaled.round().clamp(min_u, max_u) as u8;
        Ok(clamped)
    }

    pub fn map_velocity_16bit(&self, input: u16) -> Result<u16, MidiGrooveError> {
        self.validate()?;
        if input == 0 && self.preserve_zero_as_note_off {
            return Ok(0);
        }
        let unit_in = midi2_to_unit_f64(input);
        let unit_out = self.evaluate_unit(unit_in)?;
        let min_v16 = midi1_to_midi2_velocity(self.min_output_7bit)?;
        let max_v16 = midi1_to_midi2_velocity(self.max_output_7bit)?;
        if min_v16 > max_v16 {
            return Err(MidiGrooveError::InvalidVelocity16Range {
                min_val: min_v16,
                max_val: max_v16,
            });
        }
        let min_f = f64::from(min_v16);
        let max_f = f64::from(max_v16);
        let scaled = min_f + (max_f - min_f) * unit_out;
        Ok(scaled.round().clamp(min_f, max_f) as u16)
    }

    pub fn build_lut_7bit(&self) -> Result<[u8; 128], MidiGrooveError> {
        self.validate()?;
        let mut lut = [0_u8; 128];
        for (idx, slot) in lut.iter_mut().enumerate() {
            *slot = self.map_velocity_7bit(idx as u8)?;
        }
        Ok(lut)
    }

    pub fn verify_monotonicity(&self) -> Result<MonotonicityReport, MidiGrooveError> {
        let lut = self.build_lut_7bit()?;
        let mut is_strictly_increasing_7bit = true;
        let mut plateau_steps_7bit = 0_usize;
        for idx in 1..lut.len() {
            if lut[idx] < lut[idx - 1] {
                return Err(MidiGrooveError::NonMonotonicCurve {
                    step_index: idx,
                    previous: f64::from(lut[idx - 1]),
                    current: f64::from(lut[idx]),
                });
            }
            if lut[idx] == lut[idx - 1] {
                is_strictly_increasing_7bit = false;
                plateau_steps_7bit += 1;
            }
        }

        let sampled_16bit_points = 257_usize;
        let mut prev_16 = self.map_velocity_16bit(0)?;
        for step in 1..sampled_16bit_points {
            let v16 = if step + 1 == sampled_16bit_points {
                MIDI2_MAX_VELOCITY
            } else {
                ((step as u32 * u32::from(MIDI2_MAX_VELOCITY)) / (sampled_16bit_points as u32 - 1))
                    as u16
            };
            let cur_16 = self.map_velocity_16bit(v16)?;
            if cur_16 < prev_16 {
                return Err(MidiGrooveError::NonMonotonicCurve {
                    step_index: step,
                    previous: f64::from(prev_16),
                    current: f64::from(cur_16),
                });
            }
            prev_16 = cur_16;
        }

        let min_mapped_7bit = lut[1];
        let max_mapped_7bit = lut[127];

        Ok(MonotonicityReport {
            is_monotonic_7bit: true,
            is_strictly_increasing_7bit,
            is_monotonic_16bit: true,
            plateau_steps_7bit,
            min_mapped_7bit,
            max_mapped_7bit,
            sampled_16bit_points,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrngAlgorithm {
    SplitMix64,
    Xorshift64Star,
}

#[derive(Debug, Clone)]
pub struct DeterministicPrng {
    state: u64,
    algorithm: PrngAlgorithm,
    cached_normal: Option<f64>,
}

impl DeterministicPrng {
    pub fn new(seed: u64, stream_tag: u64, algorithm: PrngAlgorithm) -> Self {
        let mixed = splitmix64_hash(seed ^ splitmix64_hash(stream_tag));
        let safe_state = if mixed == 0 {
            0x9e37_79b9_7f4a_7c15
        } else {
            mixed
        };
        Self {
            state: safe_state,
            algorithm,
            cached_normal: None,
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        match self.algorithm {
            PrngAlgorithm::SplitMix64 => {
                self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
                splitmix64_mix(self.state)
            }
            PrngAlgorithm::Xorshift64Star => {
                let mut x = self.state;
                x ^= x >> 12;
                x ^= x << 25;
                x ^= x >> 27;
                self.state = if x == 0 { 0x9e37_79b9_7f4a_7c15 } else { x };
                self.state.wrapping_mul(0x2545_f491_4f6c_dd1d)
            }
        }
    }

    pub fn next_unit_open_closed(&mut self) -> f64 {
        let bits = self.next_u64() >> 11;
        let denom = (1_u64 << 53) as f64;
        ((bits as f64) + 1.0) / denom
    }

    pub fn next_standard_normal(&mut self) -> f64 {
        if let Some(cached) = self.cached_normal.take() {
            return cached;
        }
        let u1 = self.next_unit_open_closed().clamp(f64::MIN_POSITIVE, 1.0);
        let u2 = self.next_unit_open_closed();
        let radius = (-2.0 * u1.ln()).sqrt();
        let theta = TAU * u2;
        let z0 = radius * theta.cos();
        let z1 = radius * theta.sin();
        self.cached_normal = Some(z1);
        z0
    }

    pub fn next_clamped_normal(&mut self, sigma: f64, max_abs: f64) -> f64 {
        if sigma <= 0.0 || max_abs <= 0.0 {
            return 0.0;
        }
        let sample = self.next_standard_normal() * sigma;
        sample.clamp(-max_abs, max_abs)
    }
}

pub fn derive_note_seed(master_seed: u64, note_id: u64, channel_tag: u64) -> u64 {
    let a = splitmix64_hash(master_seed ^ note_id.wrapping_mul(0xbf58_476d_1ce4_e5b9));
    splitmix64_hash(a ^ channel_tag.wrapping_mul(0x94d0_49bb_1331_11eb))
}

#[derive(Debug, Clone, PartialEq)]
pub struct GaussianHumanizeConfig {
    pub seed: u64,
    pub algorithm: PrngAlgorithm,
    pub tick_sigma: f64,
    pub tick_clamp: i64,
    pub duration_ratio_sigma: f64,
    pub duration_ratio_min: f64,
    pub duration_ratio_max: f64,
    pub velocity_sigma: f64,
    pub velocity_clamp: i16,
    pub velocity_min_7bit: u8,
    pub velocity_max_7bit: u8,
    pub preserve_zero_velocity: bool,
    pub allow_negative_start_tick: bool,
    pub min_duration_ticks: u64,
    pub histogram_buckets: usize,
}

impl Default for GaussianHumanizeConfig {
    fn default() -> Self {
        Self {
            seed: 2027_0077,
            algorithm: PrngAlgorithm::SplitMix64,
            tick_sigma: 8.0,
            tick_clamp: 30,
            duration_ratio_sigma: 0.05,
            duration_ratio_min: 0.75,
            duration_ratio_max: 1.25,
            velocity_sigma: 4.5,
            velocity_clamp: 16,
            velocity_min_7bit: 1,
            velocity_max_7bit: MIDI1_MAX_VELOCITY,
            preserve_zero_velocity: true,
            allow_negative_start_tick: false,
            min_duration_ticks: 1,
            histogram_buckets: 16,
        }
    }
}

impl GaussianHumanizeConfig {
    pub fn validate(&self) -> Result<(), MidiGrooveError> {
        require_finite("时序标准差", self.tick_sigma)?;
        require_finite("时值比例标准差", self.duration_ratio_sigma)?;
        require_finite("时值比例下限", self.duration_ratio_min)?;
        require_finite("时值比例上限", self.duration_ratio_max)?;
        require_finite("力度标准差", self.velocity_sigma)?;

        if self.tick_sigma < 0.0 || self.tick_sigma > 240.0 {
            return Err(MidiGrooveError::InvalidHumanizeConfig {
                reason: String::from("时序高斯标准差必须在 0.0 到 240.0 之间"),
            });
        }
        if self.tick_clamp < 0 || self.tick_clamp > MAX_HUMANIZE_TICK_LIMIT {
            return Err(MidiGrooveError::InvalidHumanizeConfig {
                reason: format!(
                    "时序钳位上限必须在 0 到 {} tick 之间",
                    MAX_HUMANIZE_TICK_LIMIT
                ),
            });
        }
        if self.duration_ratio_sigma < 0.0 || self.duration_ratio_sigma > 1.0 {
            return Err(MidiGrooveError::InvalidHumanizeConfig {
                reason: String::from("时值比例标准差必须在 0.0 到 1.0 之间"),
            });
        }
        if self.duration_ratio_min < 0.05
            || self.duration_ratio_max > 4.0
            || self.duration_ratio_min > self.duration_ratio_max
        {
            return Err(MidiGrooveError::InvalidHumanizeConfig {
                reason: String::from("时值比例区间必须在 0.05 到 4.0 之间且下限不大于上限"),
            });
        }
        if self.velocity_sigma < 0.0 || self.velocity_sigma > 64.0 {
            return Err(MidiGrooveError::InvalidHumanizeConfig {
                reason: String::from("力度高斯标准差必须在 0.0 到 64.0 之间"),
            });
        }
        if self.velocity_clamp < 0 || self.velocity_clamp > MAX_HUMANIZE_VELOCITY_LIMIT {
            return Err(MidiGrooveError::InvalidHumanizeConfig {
                reason: format!(
                    "力度抖动钳位上限必须在 0 到 {} 之间",
                    MAX_HUMANIZE_VELOCITY_LIMIT
                ),
            });
        }
        if self.velocity_min_7bit == 0
            || self.velocity_max_7bit > MIDI1_MAX_VELOCITY
            || self.velocity_min_7bit > self.velocity_max_7bit
        {
            return Err(MidiGrooveError::InvalidVelocityRange {
                min_val: self.velocity_min_7bit,
                max_val: self.velocity_max_7bit,
            });
        }
        if self.min_duration_ticks == 0 {
            return Err(MidiGrooveError::InvalidHumanizeConfig {
                reason: String::from("最小时值必须至少为 1 tick"),
            });
        }
        if !(2..=128).contains(&self.histogram_buckets) {
            return Err(MidiGrooveError::InvalidHistogramConfig {
                buckets: self.histogram_buckets,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub note_id: u64,
    pub start_tick: i64,
    pub duration_ticks: u64,
    pub pitch: u8,
    pub velocity_7bit: u8,
    pub velocity_16bit: Option<u16>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HumanizedNoteEvent {
    pub note_id: u64,
    pub pitch: u8,
    pub original_start_tick: i64,
    pub humanized_start_tick: i64,
    pub tick_offset: i64,
    pub original_duration_ticks: u64,
    pub humanized_duration_ticks: u64,
    pub duration_ratio_applied: f64,
    pub original_velocity_7bit: u8,
    pub curved_velocity_7bit: u8,
    pub humanized_velocity_7bit: u8,
    pub humanized_velocity_16bit: u16,
    pub velocity_offset: i16,
    pub boundary_clamped: bool,
    pub zero_velocity_preserved: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DistributionStats {
    pub sample_count: usize,
    pub mean: f64,
    pub std_dev: f64,
    pub min_val: f64,
    pub max_val: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistogramSnapshot {
    pub bucket_count: usize,
    pub velocity_buckets: BTreeMap<u8, usize>,
    pub tick_offset_buckets: BTreeMap<i32, usize>,
    pub duration_ratio_buckets: BTreeMap<i32, usize>,
    pub active_bucket_indices: BTreeSet<u8>,
    pub checksum_fnv1a: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiagnosticReport {
    pub total_notes: usize,
    pub zero_velocity_preserved_count: usize,
    pub boundary_clamped_count: usize,
    pub tick_floor_clamped_count: usize,
    pub velocity_stats: DistributionStats,
    pub tick_offset_stats: DistributionStats,
    pub duration_ratio_stats: DistributionStats,
    pub monotonicity: MonotonicityReport,
    pub histogram: HistogramSnapshot,
    pub summary_zh: String,
    pub warnings_zh: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProcessingOutcome {
    pub events: Vec<HumanizedNoteEvent>,
    pub report: DiagnosticReport,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiGrooveProcessor {
    pub curve: VelocityCurveConfig,
    pub humanize: GaussianHumanizeConfig,
    pub resolution: VelocityResolution,
}

impl MidiGrooveProcessor {
    pub fn new(
        curve: VelocityCurveConfig,
        humanize: GaussianHumanizeConfig,
        resolution: VelocityResolution,
    ) -> Result<Self, MidiGrooveError> {
        curve.validate()?;
        humanize.validate()?;
        Ok(Self {
            curve,
            humanize,
            resolution,
        })
    }

    pub fn process_batch(
        &self,
        notes: &[MidiNoteEvent],
    ) -> Result<ProcessingOutcome, MidiGrooveError> {
        self.curve.validate()?;
        self.humanize.validate()?;
        let monotonicity = self.curve.verify_monotonicity()?;

        let mut events = Vec::with_capacity(notes.len());
        let mut velocity_samples = Vec::with_capacity(notes.len());
        let mut tick_offset_samples = Vec::with_capacity(notes.len());
        let mut duration_ratio_samples = Vec::with_capacity(notes.len());

        let mut zero_velocity_preserved_count = 0_usize;
        let mut boundary_clamped_count = 0_usize;
        let mut tick_floor_clamped_count = 0_usize;

        for note in notes {
            validate_note(note)?;
            let note_seed =
                derive_note_seed(self.humanize.seed, note.note_id, u64::from(note.pitch));
            let mut prng = DeterministicPrng::new(note_seed, 0x51a7_c0de, self.humanize.algorithm);

            let raw_tick_delta = prng
                .next_clamped_normal(self.humanize.tick_sigma, self.humanize.tick_clamp as f64)
                .round() as i64;
            let proposed_start = note.start_tick.saturating_add(raw_tick_delta);
            let humanized_start_tick =
                if !self.humanize.allow_negative_start_tick && proposed_start < 0 {
                    tick_floor_clamped_count += 1;
                    0
                } else {
                    proposed_start
                };
            let applied_tick_offset = humanized_start_tick - note.start_tick;

            let ratio_max_dev = (self.humanize.duration_ratio_max - 1.0)
                .abs()
                .max((1.0 - self.humanize.duration_ratio_min).abs());
            let ratio_delta =
                prng.next_clamped_normal(self.humanize.duration_ratio_sigma, ratio_max_dev);
            let duration_ratio_applied = (1.0 + ratio_delta).clamp(
                self.humanize.duration_ratio_min,
                self.humanize.duration_ratio_max,
            );
            let scaled_dur = ((note.duration_ticks as f64) * duration_ratio_applied).round() as u64;
            let humanized_duration_ticks = scaled_dur.max(self.humanize.min_duration_ticks);

            let raw_vel_delta = prng
                .next_clamped_normal(
                    self.humanize.velocity_sigma,
                    f64::from(self.humanize.velocity_clamp),
                )
                .round() as i16;

            let is_zero_in = match self.resolution {
                VelocityResolution::Midi1SevenBit => note.velocity_7bit == 0,
                VelocityResolution::Midi2SixteenBit => match note.velocity_16bit {
                    Some(v16) => v16 == 0,
                    None => note.velocity_7bit == 0,
                },
            };

            let (
                curved_velocity_7bit,
                humanized_velocity_7bit,
                humanized_velocity_16bit,
                applied_vel_offset,
                boundary_clamped,
                zero_velocity_preserved,
            ) = if is_zero_in && self.humanize.preserve_zero_velocity {
                zero_velocity_preserved_count += 1;
                (0, 0, 0, 0, false, true)
            } else {
                match self.resolution {
                    VelocityResolution::Midi1SevenBit => {
                        let curved7 = self.curve.map_velocity_7bit(note.velocity_7bit)?;
                        let proposed = i16::from(curved7) + raw_vel_delta;
                        let min_i = i16::from(self.humanize.velocity_min_7bit);
                        let max_i = i16::from(self.humanize.velocity_max_7bit);
                        let clamped_flag = proposed < min_i || proposed > max_i;
                        if clamped_flag {
                            boundary_clamped_count += 1;
                        }
                        let final7 = proposed.clamp(min_i, max_i) as u8;
                        let final16 = midi1_to_midi2_velocity(final7)?;
                        (
                            curved7,
                            final7,
                            final16,
                            i16::from(final7) - i16::from(curved7),
                            clamped_flag,
                            false,
                        )
                    }
                    VelocityResolution::Midi2SixteenBit => {
                        let input16 = match note.velocity_16bit {
                            Some(v16) => v16,
                            None => midi1_to_midi2_velocity(note.velocity_7bit)?,
                        };
                        let curved16 = self.curve.map_velocity_16bit(input16)?;
                        let curved7 = midi2_to_midi1_velocity(curved16);
                        let delta16 = i32::from(raw_vel_delta) * 512;
                        let proposed16 = i32::from(curved16) + delta16;
                        let min16 =
                            i32::from(midi1_to_midi2_velocity(self.humanize.velocity_min_7bit)?);
                        let max16 =
                            i32::from(midi1_to_midi2_velocity(self.humanize.velocity_max_7bit)?);
                        let clamped_flag = proposed16 < min16 || proposed16 > max16;
                        if clamped_flag {
                            boundary_clamped_count += 1;
                        }
                        let final16 = proposed16.clamp(min16, max16) as u16;
                        let final7 = midi2_to_midi1_velocity(final16);
                        (
                            curved7,
                            final7,
                            final16,
                            i16::from(final7) - i16::from(curved7),
                            clamped_flag,
                            false,
                        )
                    }
                }
            };

            velocity_samples.push(f64::from(humanized_velocity_7bit));
            tick_offset_samples.push(applied_tick_offset as f64);
            duration_ratio_samples.push(duration_ratio_applied);

            events.push(HumanizedNoteEvent {
                note_id: note.note_id,
                pitch: note.pitch,
                original_start_tick: note.start_tick,
                humanized_start_tick,
                tick_offset: applied_tick_offset,
                original_duration_ticks: note.duration_ticks,
                humanized_duration_ticks,
                duration_ratio_applied,
                original_velocity_7bit: note.velocity_7bit,
                curved_velocity_7bit,
                humanized_velocity_7bit,
                humanized_velocity_16bit,
                velocity_offset: applied_vel_offset,
                boundary_clamped,
                zero_velocity_preserved,
            });
        }

        let velocity_stats = compute_distribution_stats(&velocity_samples);
        let tick_offset_stats = compute_distribution_stats(&tick_offset_samples);
        let duration_ratio_stats = compute_distribution_stats(&duration_ratio_samples);
        let histogram = build_histogram_snapshot(&events, self.humanize.histogram_buckets);

        let mut warnings_zh = Vec::new();
        if !events.is_empty() && boundary_clamped_count * 4 >= events.len() {
            warnings_zh.push(format!(
                "力度边界钳位比例偏高：{}/{} 个音符触发上下限保护，建议调小力度标准差或放宽输出区间",
                boundary_clamped_count,
                events.len()
            ));
        }
        if tick_floor_clamped_count > 0 {
            warnings_zh.push(format!(
                "共有 {} 个音符因起始偏移为负被钳位至 0 tick，请检查小节首拍前置偏移设置",
                tick_floor_clamped_count
            ));
        }
        if monotonicity.plateau_steps_7bit > 64 {
            warnings_zh.push(format!(
                "当前力度响应曲线存在 {} 处 7 位平台步阶，动态层次可能被压缩",
                monotonicity.plateau_steps_7bit
            ));
        }

        let summary_zh = format!(
            "已完成 {} 个音符的力度曲线映射与高斯人性化处理：均值力度 {:.2}（标准差 {:.2}），时序均值偏移 {:.2} tick，边界钳位 {} 次，零力度保护 {} 次，直方图校验和 0x{:016x}",
            events.len(),
            velocity_stats.mean,
            velocity_stats.std_dev,
            tick_offset_stats.mean,
            boundary_clamped_count,
            zero_velocity_preserved_count,
            histogram.checksum_fnv1a
        );

        let report = DiagnosticReport {
            total_notes: events.len(),
            zero_velocity_preserved_count,
            boundary_clamped_count,
            tick_floor_clamped_count,
            velocity_stats,
            tick_offset_stats,
            duration_ratio_stats,
            monotonicity,
            histogram,
            summary_zh,
            warnings_zh,
        };

        Ok(ProcessingOutcome { events, report })
    }
}

fn require_finite(field_name: &str, value: f64) -> Result<(), MidiGrooveError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(MidiGrooveError::NonFiniteValue {
            field_name: String::from(field_name),
        })
    }
}

fn logistic(x: f64, steepness: f64, midpoint: f64) -> f64 {
    1.0 / (1.0 + (-steepness * (x - midpoint)).exp())
}

fn splitmix64_mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

fn splitmix64_hash(input: u64) -> u64 {
    splitmix64_mix(input.wrapping_add(0x9e37_79b9_7f4a_7c15))
}

fn validate_note(note: &MidiNoteEvent) -> Result<(), MidiGrooveError> {
    if note.pitch > MIDI1_MAX_VELOCITY {
        return Err(MidiGrooveError::InvalidNoteInput {
            note_id: note.note_id,
            reason: format!("音高 {} 超出 0..=127 合法范围", note.pitch),
        });
    }
    if note.velocity_7bit > MIDI1_MAX_VELOCITY {
        return Err(MidiGrooveError::InvalidNoteInput {
            note_id: note.note_id,
            reason: format!("7 位力度 {} 超出 0..=127 合法范围", note.velocity_7bit),
        });
    }
    if note.duration_ticks == 0 {
        return Err(MidiGrooveError::InvalidNoteInput {
            note_id: note.note_id,
            reason: String::from("原始音符时值必须大于 0 tick"),
        });
    }
    Ok(())
}

fn compute_distribution_stats(samples: &[f64]) -> DistributionStats {
    if samples.is_empty() {
        return DistributionStats {
            sample_count: 0,
            mean: 0.0,
            std_dev: 0.0,
            min_val: 0.0,
            max_val: 0.0,
        };
    }
    let count = samples.len() as f64;
    let mut sum = 0.0_f64;
    let mut min_val = samples[0];
    let mut max_val = samples[0];
    for &v in samples {
        sum += v;
        if v < min_val {
            min_val = v;
        }
        if v > max_val {
            max_val = v;
        }
    }
    let mean = sum / count;
    let mut var_sum = 0.0_f64;
    for &v in samples {
        let d = v - mean;
        var_sum += d * d;
    }
    let std_dev = (var_sum / count).sqrt();
    DistributionStats {
        sample_count: samples.len(),
        mean,
        std_dev,
        min_val,
        max_val,
    }
}

fn build_histogram_snapshot(
    events: &[HumanizedNoteEvent],
    bucket_count: usize,
) -> HistogramSnapshot {
    let mut velocity_buckets: BTreeMap<u8, usize> = BTreeMap::new();
    let mut tick_offset_buckets: BTreeMap<i32, usize> = BTreeMap::new();
    let mut duration_ratio_buckets: BTreeMap<i32, usize> = BTreeMap::new();
    let mut active_bucket_indices: BTreeSet<u8> = BTreeSet::new();

    for ev in events {
        let vel_bin = ((usize::from(ev.humanized_velocity_7bit) * bucket_count) / 128)
            .min(bucket_count - 1) as u8;
        *velocity_buckets.entry(vel_bin).or_insert(0) += 1;
        active_bucket_indices.insert(vel_bin);

        let tick_bin = (ev.tick_offset / 5) as i32;
        *tick_offset_buckets.entry(tick_bin).or_insert(0) += 1;

        let ratio_bin = (ev.duration_ratio_applied * 20.0).round() as i32;
        *duration_ratio_buckets.entry(ratio_bin).or_insert(0) += 1;
    }

    let mut hash = FNV1A_OFFSET_BASIS;
    hash = fnv1a_u64(hash, bucket_count as u64);
    for (&k, &v) in &velocity_buckets {
        hash = fnv1a_u64(hash, u64::from(k));
        hash = fnv1a_u64(hash, v as u64);
    }
    for (&k, &v) in &tick_offset_buckets {
        hash = fnv1a_u64(hash, (k as i64) as u64);
        hash = fnv1a_u64(hash, v as u64);
    }
    for (&k, &v) in &duration_ratio_buckets {
        hash = fnv1a_u64(hash, (k as i64) as u64);
        hash = fnv1a_u64(hash, v as u64);
    }

    HistogramSnapshot {
        bucket_count,
        velocity_buckets,
        tick_offset_buckets,
        duration_ratio_buckets,
        active_bucket_indices,
        checksum_fnv1a: hash,
    }
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
