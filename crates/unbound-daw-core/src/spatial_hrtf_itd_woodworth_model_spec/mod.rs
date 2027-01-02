use core::f64::consts::PI;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_HEAD_CIRCUMFERENCE_M: f64 = 0.35;
const MAX_HEAD_CIRCUMFERENCE_M: f64 = 0.72;
const DEFAULT_HEAD_CIRCUMFERENCE_M: f64 = 0.56;

const MIN_SPEED_OF_SOUND_MPS: f64 = 290.0;
const MAX_SPEED_OF_SOUND_MPS: f64 = 380.0;
const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;

const MIN_DELAY_SAMPLES_BUDGET: usize = 1;
const MAX_DELAY_SAMPLES_BUDGET: usize = 4_096;
const DEFAULT_DELAY_SAMPLES_BUDGET: usize = 128;

const MIN_AZIMUTH_DEG: f64 = -180.0;
const MAX_AZIMUTH_DEG: f64 = 180.0;
const MIN_ELEVATION_DEG: f64 = -90.0;
const MAX_ELEVATION_DEG: f64 = 90.0;

const MAX_SWEEP_COUNT: usize = 1_024;
const SUBNORMAL_THRESHOLD: f64 = 1.0e-12;
const FNV1A64_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A64_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EarSide {
    Left,
    Right,
    Center,
}

impl EarSide {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Left => "左耳",
            Self::Right => "右耳",
            Self::Center => "居中对称",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InterpolationMode {
    NearestTap,
    Linear,
    LagrangeCubic,
    ThiranAllpass,
}

impl InterpolationMode {
    pub fn stencil_overhead_samples(self) -> usize {
        match self {
            Self::NearestTap => 1,
            Self::Linear => 2,
            Self::LagrangeCubic => 4,
            Self::ThiranAllpass => 2,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::NearestTap => "nearest_tap",
            Self::Linear => "linear",
            Self::LagrangeCubic => "lagrange_cubic",
            Self::ThiranAllpass => "thiran_allpass",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ItdModelError {
    NonFiniteInput {
        field: String,
    },
    HeadCircumferenceOutOfRange {
        value_m: f64,
        min_m: f64,
        max_m: f64,
    },
    SpeedOfSoundOutOfRange {
        value_mps: f64,
        min_mps: f64,
        max_mps: f64,
    },
    SampleRateOutOfRange {
        value_hz: f64,
        min_hz: f64,
        max_hz: f64,
    },
    AngleOutOfRange {
        field: String,
        value_deg: f64,
        min_deg: f64,
        max_deg: f64,
    },
    MaxDelaySamplesInvalid {
        value: usize,
        min: usize,
        max: usize,
    },
    DelayBudgetExceeded {
        required_samples: usize,
        max_delay_samples: usize,
    },
    EmptySweepPlan,
    BatchLimitExceeded {
        count: usize,
        max: usize,
    },
    InvalidProfileId {
        profile_id: String,
    },
    DuplicateProfileId {
        profile_id: String,
    },
    UnknownProfileId {
        profile_id: String,
    },
}

impl ItdModelError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::NonFiniteInput { field } => {
                format!("参数 {field} 包含非有限数值（NaN 或无穷大），无法执行双耳时间差建模")
            }
            Self::HeadCircumferenceOutOfRange {
                value_m,
                min_m,
                max_m,
            } => format!("头围 {value_m:.4} 米超出有效物理域 [{min_m:.2}, {max_m:.2}] 米"),
            Self::SpeedOfSoundOutOfRange {
                value_mps,
                min_mps,
                max_mps,
            } => format!(
                "声速 {value_mps:.2} 米每秒超出有效空气传播域 [{min_mps:.1}, {max_mps:.1}] 米每秒"
            ),
            Self::SampleRateOutOfRange {
                value_hz,
                min_hz,
                max_hz,
            } => format!("采样率 {value_hz:.1} 赫兹超出允许范围 [{min_hz:.0}, {max_hz:.0}] 赫兹"),
            Self::AngleOutOfRange {
                field,
                value_deg,
                min_deg,
                max_deg,
            } => format!(
                "角度参数 {field}={value_deg:.3} 度超出有效范围 [{min_deg:.1}, {max_deg:.1}] 度"
            ),
            Self::MaxDelaySamplesInvalid { value, min, max } => {
                format!("最大延时缓冲预算 {value} 采样超出允许范围 [{min}, {max}] 采样")
            }
            Self::DelayBudgetExceeded {
                required_samples,
                max_delay_samples,
            } => format!(
                "所需历史延时缓冲 {required_samples} 采样超出预算上限 {max_delay_samples} 采样"
            ),
            Self::EmptySweepPlan => "方位角扫描列表为空，至少需要一个有效角度".to_string(),
            Self::BatchLimitExceeded { count, max } => {
                format!("扫描采样点数量 {count} 超出单批上限 {max}")
            }
            Self::InvalidProfileId { profile_id } => {
                format!("头模档案标识 \"{profile_id}\" 非法，仅允许非空标识且不含首尾空白")
            }
            Self::DuplicateProfileId { profile_id } => {
                format!("头模档案标识 \"{profile_id}\" 已存在，禁止重复注册")
            }
            Self::UnknownProfileId { profile_id } => {
                format!("未找到指定的头模档案标识 \"{profile_id}\"")
            }
        }
    }
}

impl fmt::Display for ItdModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for ItdModelError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WoodworthHeadSpec {
    pub head_circumference_m: f64,
    pub speed_of_sound_mps: f64,
    pub sample_rate_hz: f64,
    pub max_delay_samples: usize,
    pub interpolation_mode: InterpolationMode,
}

impl WoodworthHeadSpec {
    pub fn new(
        head_circumference_m: f64,
        speed_of_sound_mps: f64,
        sample_rate_hz: f64,
        max_delay_samples: usize,
        interpolation_mode: InterpolationMode,
    ) -> Result<Self, ItdModelError> {
        let spec = Self {
            head_circumference_m,
            speed_of_sound_mps,
            sample_rate_hz,
            max_delay_samples,
            interpolation_mode,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn standard_adult_48k() -> Self {
        Self {
            head_circumference_m: DEFAULT_HEAD_CIRCUMFERENCE_M,
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            max_delay_samples: DEFAULT_DELAY_SAMPLES_BUDGET,
            interpolation_mode: InterpolationMode::LagrangeCubic,
        }
    }

    pub fn validate(&self) -> Result<(), ItdModelError> {
        ensure_finite("头围", self.head_circumference_m)?;
        if !(MIN_HEAD_CIRCUMFERENCE_M..=MAX_HEAD_CIRCUMFERENCE_M)
            .contains(&self.head_circumference_m)
        {
            return Err(ItdModelError::HeadCircumferenceOutOfRange {
                value_m: self.head_circumference_m,
                min_m: MIN_HEAD_CIRCUMFERENCE_M,
                max_m: MAX_HEAD_CIRCUMFERENCE_M,
            });
        }

        ensure_finite("声速", self.speed_of_sound_mps)?;
        if !(MIN_SPEED_OF_SOUND_MPS..=MAX_SPEED_OF_SOUND_MPS).contains(&self.speed_of_sound_mps) {
            return Err(ItdModelError::SpeedOfSoundOutOfRange {
                value_mps: self.speed_of_sound_mps,
                min_mps: MIN_SPEED_OF_SOUND_MPS,
                max_mps: MAX_SPEED_OF_SOUND_MPS,
            });
        }

        ensure_finite("采样率", self.sample_rate_hz)?;
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(ItdModelError::SampleRateOutOfRange {
                value_hz: self.sample_rate_hz,
                min_hz: MIN_SAMPLE_RATE_HZ,
                max_hz: MAX_SAMPLE_RATE_HZ,
            });
        }

        if !(MIN_DELAY_SAMPLES_BUDGET..=MAX_DELAY_SAMPLES_BUDGET).contains(&self.max_delay_samples)
        {
            return Err(ItdModelError::MaxDelaySamplesInvalid {
                value: self.max_delay_samples,
                min: MIN_DELAY_SAMPLES_BUDGET,
                max: MAX_DELAY_SAMPLES_BUDGET,
            });
        }

        Ok(())
    }

    pub fn head_radius_m(&self) -> Result<f64, ItdModelError> {
        self.validate()?;
        Ok(self.head_circumference_m / (2.0 * PI))
    }

    pub fn max_theoretical_itd_seconds(&self) -> Result<f64, ItdModelError> {
        let radius_m = self.head_radius_m()?;
        Ok((radius_m / self.speed_of_sound_mps) * (1.0 + PI * 0.5))
    }

    pub fn max_theoretical_delay_samples(&self) -> Result<f64, ItdModelError> {
        let max_itd_s = self.max_theoretical_itd_seconds()?;
        Ok(max_itd_s * self.sample_rate_hz)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SourceDirection {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
}

impl SourceDirection {
    pub fn new(azimuth_deg: f64, elevation_deg: f64) -> Result<Self, ItdModelError> {
        let dir = Self {
            azimuth_deg,
            elevation_deg,
        };
        dir.validate()?;
        Ok(dir)
    }

    pub fn validate(&self) -> Result<(), ItdModelError> {
        ensure_finite("方位角", self.azimuth_deg)?;
        if !(MIN_AZIMUTH_DEG..=MAX_AZIMUTH_DEG).contains(&self.azimuth_deg) {
            return Err(ItdModelError::AngleOutOfRange {
                field: "方位角".to_string(),
                value_deg: self.azimuth_deg,
                min_deg: MIN_AZIMUTH_DEG,
                max_deg: MAX_AZIMUTH_DEG,
            });
        }

        ensure_finite("仰角", self.elevation_deg)?;
        if !(MIN_ELEVATION_DEG..=MAX_ELEVATION_DEG).contains(&self.elevation_deg) {
            return Err(ItdModelError::AngleOutOfRange {
                field: "仰角".to_string(),
                value_deg: self.elevation_deg,
                min_deg: MIN_ELEVATION_DEG,
                max_deg: MAX_ELEVATION_DEG,
            });
        }

        Ok(())
    }

    pub fn effective_lateral_rad(&self) -> Result<f64, ItdModelError> {
        self.validate()?;
        let az_rad = self.azimuth_deg.to_radians();
        let el_rad = self.elevation_deg.to_radians();
        let sin_gamma = (az_rad.sin() * el_rad.cos()).clamp(-1.0, 1.0);
        Ok(flush_subnormal(sin_gamma.asin()))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FractionalDelayTap {
    pub integer_samples: usize,
    pub fractional_part: f64,
    pub total_delay_samples: f64,
    pub required_history_samples: usize,
    pub interpolation_weights: Vec<f64>,
    pub allpass_coeff: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WoodworthItdResult {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub effective_lateral_rad: f64,
    pub effective_lateral_deg: f64,
    pub signed_itd_seconds: f64,
    pub abs_itd_seconds: f64,
    pub abs_itd_microseconds: f64,
    pub signed_delay_samples: f64,
    pub leading_ear: EarSide,
    pub delayed_ear: EarSide,
    pub left_ear_delay: FractionalDelayTap,
    pub right_ear_delay: FractionalDelayTap,
}

pub fn compute_woodworth_itd(
    spec: &WoodworthHeadSpec,
    direction: &SourceDirection,
) -> Result<WoodworthItdResult, ItdModelError> {
    spec.validate()?;
    direction.validate()?;

    let radius_m = spec.head_circumference_m / (2.0 * PI);
    let gamma = direction.effective_lateral_rad()?;
    let raw_itd_s = (radius_m / spec.speed_of_sound_mps) * (gamma.sin() + gamma);
    let signed_itd_seconds = flush_subnormal(raw_itd_s);
    let abs_itd_seconds = signed_itd_seconds.abs();
    let abs_itd_microseconds = abs_itd_seconds * 1.0e6;
    let signed_delay_samples = flush_subnormal(signed_itd_seconds * spec.sample_rate_hz);
    let abs_delay_samples = signed_delay_samples.abs();

    let (leading_ear, delayed_ear) = if signed_itd_seconds > 0.0 {
        (EarSide::Right, EarSide::Left)
    } else if signed_itd_seconds < 0.0 {
        (EarSide::Left, EarSide::Right)
    } else {
        (EarSide::Center, EarSide::Center)
    };

    let (left_delay_val, right_delay_val) = if signed_delay_samples > 0.0 {
        (abs_delay_samples, 0.0)
    } else if signed_delay_samples < 0.0 {
        (0.0, abs_delay_samples)
    } else {
        (0.0, 0.0)
    };

    let left_ear_delay = build_fractional_delay_tap(
        left_delay_val,
        spec.interpolation_mode,
        spec.max_delay_samples,
    )?;
    let right_ear_delay = build_fractional_delay_tap(
        right_delay_val,
        spec.interpolation_mode,
        spec.max_delay_samples,
    )?;

    Ok(WoodworthItdResult {
        azimuth_deg: direction.azimuth_deg,
        elevation_deg: direction.elevation_deg,
        effective_lateral_rad: gamma,
        effective_lateral_deg: flush_subnormal(gamma.to_degrees()),
        signed_itd_seconds,
        abs_itd_seconds,
        abs_itd_microseconds,
        signed_delay_samples,
        leading_ear,
        delayed_ear,
        left_ear_delay,
        right_ear_delay,
    })
}

pub fn build_fractional_delay_tap(
    total_delay_samples: f64,
    mode: InterpolationMode,
    max_delay_samples: usize,
) -> Result<FractionalDelayTap, ItdModelError> {
    ensure_finite("总延时采样数", total_delay_samples)?;
    if !(MIN_DELAY_SAMPLES_BUDGET..=MAX_DELAY_SAMPLES_BUDGET).contains(&max_delay_samples) {
        return Err(ItdModelError::MaxDelaySamplesInvalid {
            value: max_delay_samples,
            min: MIN_DELAY_SAMPLES_BUDGET,
            max: MAX_DELAY_SAMPLES_BUDGET,
        });
    }

    let clamped = if total_delay_samples < 0.0 {
        0.0
    } else {
        flush_subnormal(total_delay_samples)
    };
    let int_part = clamped.floor() as usize;
    let frac = flush_subnormal(clamped - int_part as f64).clamp(0.0, 1.0 - f64::EPSILON);
    let required_history_samples = int_part.saturating_add(mode.stencil_overhead_samples());

    if required_history_samples > max_delay_samples {
        return Err(ItdModelError::DelayBudgetExceeded {
            required_samples: required_history_samples,
            max_delay_samples,
        });
    }

    let (interpolation_weights, allpass_coeff) = match mode {
        InterpolationMode::NearestTap => {
            if frac < 0.5 {
                (vec![1.0], None)
            } else {
                (vec![0.0, 1.0], None)
            }
        }
        InterpolationMode::Linear => (vec![1.0 - frac, frac], None),
        InterpolationMode::LagrangeCubic => {
            let d = frac;
            let w0 = -d * (d - 1.0) * (d - 2.0) / 6.0;
            let w1 = (d + 1.0) * (d - 1.0) * (d - 2.0) / 2.0;
            let w2 = -(d + 1.0) * d * (d - 2.0) / 2.0;
            let w3 = (d + 1.0) * d * (d - 1.0) / 6.0;
            (
                vec![
                    flush_subnormal(w0),
                    flush_subnormal(w1),
                    flush_subnormal(w2),
                    flush_subnormal(w3),
                ],
                None,
            )
        }
        InterpolationMode::ThiranAllpass => {
            let eta = (1.0 - frac) / (1.0 + frac);
            (vec![1.0 - frac, frac], Some(flush_subnormal(eta)))
        }
    };

    Ok(FractionalDelayTap {
        integer_samples: int_part,
        fractional_part: frac,
        total_delay_samples: clamped,
        required_history_samples,
        interpolation_weights,
        allpass_coeff,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct WoodworthProfileRegistry {
    profiles: BTreeMap<String, WoodworthHeadSpec>,
    tags: BTreeSet<String>,
}

impl WoodworthProfileRegistry {
    pub fn new() -> Self {
        Self {
            profiles: BTreeMap::new(),
            tags: BTreeSet::new(),
        }
    }

    pub fn with_standard_presets() -> Result<Self, ItdModelError> {
        let mut registry = Self::new();
        registry.register(
            "adult_average_48k".to_string(),
            WoodworthHeadSpec::standard_adult_48k(),
            "标准成人",
        )?;
        registry.register(
            "adult_small_44k1".to_string(),
            WoodworthHeadSpec::new(0.52, 343.0, 44_100.0, 128, InterpolationMode::LagrangeCubic)?,
            "偏小头围",
        )?;
        registry.register(
            "adult_large_96k".to_string(),
            WoodworthHeadSpec::new(0.61, 343.0, 96_000.0, 256, InterpolationMode::ThiranAllpass)?,
            "偏大头围",
        )?;
        registry.register(
            "cold_air_studio_48k".to_string(),
            WoodworthHeadSpec::new(0.56, 331.3, 48_000.0, 128, InterpolationMode::Linear)?,
            "低温声速",
        )?;
        Ok(registry)
    }

    pub fn register(
        &mut self,
        profile_id: String,
        spec: WoodworthHeadSpec,
        tag: &str,
    ) -> Result<(), ItdModelError> {
        if profile_id.is_empty() || profile_id.trim() != profile_id {
            return Err(ItdModelError::InvalidProfileId { profile_id });
        }
        spec.validate()?;
        if self.profiles.contains_key(&profile_id) {
            return Err(ItdModelError::DuplicateProfileId { profile_id });
        }
        self.profiles.insert(profile_id, spec);
        if !tag.trim().is_empty() {
            self.tags.insert(tag.trim().to_string());
        }
        Ok(())
    }

    pub fn get(&self, profile_id: &str) -> Result<&WoodworthHeadSpec, ItdModelError> {
        self.profiles
            .get(profile_id)
            .ok_or_else(|| ItdModelError::UnknownProfileId {
                profile_id: profile_id.to_string(),
            })
    }

    pub fn profile_ids(&self) -> Vec<String> {
        self.profiles.keys().cloned().collect()
    }

    pub fn tags(&self) -> Vec<String> {
        self.tags.iter().cloned().collect()
    }
}

impl Default for WoodworthProfileRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ItdSweepReport {
    pub profile_id: String,
    pub sample_count: usize,
    pub max_abs_itd_microseconds: f64,
    pub max_required_history_samples: usize,
    pub entries: Vec<WoodworthItdResult>,
    pub fingerprint_fnv1a64: u64,
}

impl ItdSweepReport {
    pub fn fingerprint_hex(&self) -> String {
        format!("{:016x}", self.fingerprint_fnv1a64)
    }
}

pub fn evaluate_azimuth_sweep(
    spec: &WoodworthHeadSpec,
    profile_id: &str,
    elevation_deg: f64,
    azimuths_deg: &[f64],
) -> Result<ItdSweepReport, ItdModelError> {
    if profile_id.is_empty() || profile_id.trim() != profile_id {
        return Err(ItdModelError::InvalidProfileId {
            profile_id: profile_id.to_string(),
        });
    }
    spec.validate()?;
    if azimuths_deg.is_empty() {
        return Err(ItdModelError::EmptySweepPlan);
    }
    if azimuths_deg.len() > MAX_SWEEP_COUNT {
        return Err(ItdModelError::BatchLimitExceeded {
            count: azimuths_deg.len(),
            max: MAX_SWEEP_COUNT,
        });
    }

    let mut entries = Vec::with_capacity(azimuths_deg.len());
    let mut max_abs_itd_microseconds = 0.0_f64;
    let mut max_required_history_samples = 0_usize;

    let mut hash = FNV1A64_OFFSET;
    fnv1a64_update(&mut hash, profile_id.as_bytes());
    fnv1a64_f64(&mut hash, spec.head_circumference_m);
    fnv1a64_f64(&mut hash, spec.speed_of_sound_mps);
    fnv1a64_f64(&mut hash, spec.sample_rate_hz);
    fnv1a64_update(&mut hash, spec.interpolation_mode.code().as_bytes());

    for &az_deg in azimuths_deg {
        let dir = SourceDirection::new(az_deg, elevation_deg)?;
        let item = compute_woodworth_itd(spec, &dir)?;
        if item.abs_itd_microseconds > max_abs_itd_microseconds {
            max_abs_itd_microseconds = item.abs_itd_microseconds;
        }
        let max_hist = item
            .left_ear_delay
            .required_history_samples
            .max(item.right_ear_delay.required_history_samples);
        if max_hist > max_required_history_samples {
            max_required_history_samples = max_hist;
        }
        fnv1a64_f64(&mut hash, item.azimuth_deg);
        fnv1a64_f64(&mut hash, item.elevation_deg);
        fnv1a64_f64(&mut hash, item.signed_itd_seconds);
        fnv1a64_f64(&mut hash, item.signed_delay_samples);
        entries.push(item);
    }

    Ok(ItdSweepReport {
        profile_id: profile_id.to_string(),
        sample_count: entries.len(),
        max_abs_itd_microseconds,
        max_required_history_samples,
        entries,
        fingerprint_fnv1a64: hash,
    })
}

fn ensure_finite(field: &str, value: f64) -> Result<(), ItdModelError> {
    if !value.is_finite() {
        return Err(ItdModelError::NonFiniteInput {
            field: field.to_string(),
        });
    }
    Ok(())
}

fn flush_subnormal(value: f64) -> f64 {
    if value.abs() < SUBNORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

fn fnv1a64_update(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV1A64_PRIME);
    }
}

fn fnv1a64_f64(hash: &mut u64, value: f64) {
    let quantized = (value * 1.0e9).round() as i64;
    fnv1a64_update(hash, &quantized.to_le_bytes());
}

#[cfg(test)]
mod tests;
