use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_SUPPORTED_SOURCES: usize = 128;
const MIN_REF_DISTANCE_M: f64 = 0.001;
const MAX_REF_DISTANCE_M: f64 = 10_000.0;
const MAX_FAR_DISTANCE_M: f64 = 100_000.0;
const MAX_ROLLOFF_FACTOR: f64 = 16.0;
const MIN_TEMP_C: f64 = -40.0;
const MAX_TEMP_C: f64 = 60.0;
const MIN_HUMIDITY_PCT: f64 = 1.0;
const MAX_HUMIDITY_PCT: f64 = 100.0;
const MIN_PRESSURE_KPA: f64 = 50.0;
const MAX_PRESSURE_KPA: f64 = 120.0;
const STD_PRESSURE_KPA: f64 = 101.325;
const STD_TEMP_K: f64 = 293.15;
const TRIPLE_TEMP_K: f64 = 273.16;
const MAX_AIR_SCALE: f64 = 4.0;
const MIN_FREQ_HZ: u32 = 20;
const MAX_FREQ_HZ: u32 = 24_000;
const MIN_GAIN_FLOOR_DB: f64 = -120.0;
const GAIN_EPSILON: f64 = 1e-6;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DistanceRolloffModel {
    Linear,
    Inverse,
    Exponential,
}

impl DistanceRolloffModel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性滚降",
            Self::Inverse => "反比滚降",
            Self::Exponential => "指数滚降",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DistanceAttenuationConfig {
    pub model: DistanceRolloffModel,
    pub reference_distance_m: f64,
    pub max_distance_m: f64,
    pub rolloff_factor: f64,
    pub min_gain_linear: f64,
    pub max_gain_linear: f64,
    pub clamp_distance: bool,
}

impl Default for DistanceAttenuationConfig {
    fn default() -> Self {
        Self {
            model: DistanceRolloffModel::Inverse,
            reference_distance_m: 1.0,
            max_distance_m: 50.0,
            rolloff_factor: 1.0,
            min_gain_linear: 0.0,
            max_gain_linear: 1.0,
            clamp_distance: true,
        }
    }
}

impl DistanceAttenuationConfig {
    pub fn validate(&self) -> Result<(), DistanceAirAbsError> {
        if !self.reference_distance_m.is_finite()
            || self.reference_distance_m < MIN_REF_DISTANCE_M
            || self.reference_distance_m > MAX_REF_DISTANCE_M
        {
            return Err(DistanceAirAbsError::InvalidReferenceDistance {
                value: self.reference_distance_m,
            });
        }
        if !self.max_distance_m.is_finite()
            || self.max_distance_m <= self.reference_distance_m
            || self.max_distance_m > MAX_FAR_DISTANCE_M
        {
            return Err(DistanceAirAbsError::InvalidMaxDistance {
                reference_m: self.reference_distance_m,
                max_m: self.max_distance_m,
            });
        }
        if !self.rolloff_factor.is_finite()
            || self.rolloff_factor < 0.0
            || self.rolloff_factor > MAX_ROLLOFF_FACTOR
        {
            return Err(DistanceAirAbsError::InvalidRolloffFactor {
                value: self.rolloff_factor,
            });
        }
        if !self.min_gain_linear.is_finite()
            || !self.max_gain_linear.is_finite()
            || self.min_gain_linear < 0.0
            || self.max_gain_linear > 1.0
            || self.min_gain_linear > self.max_gain_linear
        {
            return Err(DistanceAirAbsError::InvalidGainBounds {
                min_gain: self.min_gain_linear,
                max_gain: self.max_gain_linear,
            });
        }
        Ok(())
    }

    pub fn evaluate_gain(&self, distance_m: f64) -> Result<(f64, bool, bool), DistanceAirAbsError> {
        self.validate()?;
        if !distance_m.is_finite() || distance_m < 0.0 {
            return Err(DistanceAirAbsError::InvalidDistance { value: distance_m });
        }

        let mut near_clamped = false;
        let mut far_clamped = false;
        let d = if distance_m <= self.reference_distance_m {
            near_clamped = distance_m < self.reference_distance_m;
            self.reference_distance_m
        } else if self.clamp_distance && distance_m > self.max_distance_m {
            far_clamped = true;
            self.max_distance_m
        } else {
            distance_m
        };

        let raw_gain = if d <= self.reference_distance_m {
            1.0
        } else {
            match self.model {
                DistanceRolloffModel::Linear => {
                    let span = self.max_distance_m - self.reference_distance_m;
                    let ratio = (d - self.reference_distance_m) / span;
                    (1.0 - self.rolloff_factor * ratio).max(0.0)
                }
                DistanceRolloffModel::Inverse => {
                    let denom = self.reference_distance_m
                        + self.rolloff_factor * (d - self.reference_distance_m);
                    if denom <= 0.0 {
                        0.0
                    } else {
                        self.reference_distance_m / denom
                    }
                }
                DistanceRolloffModel::Exponential => {
                    (d / self.reference_distance_m).powf(-self.rolloff_factor)
                }
            }
        };

        let bounded = raw_gain.clamp(self.min_gain_linear, self.max_gain_linear);
        Ok((sanitize_zero(bounded), near_clamped, far_clamped))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AirAbsorptionConfig {
    pub enabled: bool,
    pub temperature_celsius: f64,
    pub relative_humidity_percent: f64,
    pub atmospheric_pressure_kpa: f64,
    pub scale_factor: f64,
    pub reference_frequencies_hz: BTreeSet<u32>,
}

impl Default for AirAbsorptionConfig {
    fn default() -> Self {
        let mut freqs = BTreeSet::new();
        freqs.insert(1_000);
        freqs.insert(2_000);
        freqs.insert(4_000);
        freqs.insert(8_000);
        freqs.insert(16_000);
        Self {
            enabled: true,
            temperature_celsius: 20.0,
            relative_humidity_percent: 50.0,
            atmospheric_pressure_kpa: STD_PRESSURE_KPA,
            scale_factor: 1.0,
            reference_frequencies_hz: freqs,
        }
    }
}

impl AirAbsorptionConfig {
    pub fn validate(&self) -> Result<(), DistanceAirAbsError> {
        if !self.temperature_celsius.is_finite()
            || self.temperature_celsius < MIN_TEMP_C
            || self.temperature_celsius > MAX_TEMP_C
        {
            return Err(DistanceAirAbsError::InvalidTemperature {
                value: self.temperature_celsius,
            });
        }
        if !self.relative_humidity_percent.is_finite()
            || self.relative_humidity_percent < MIN_HUMIDITY_PCT
            || self.relative_humidity_percent > MAX_HUMIDITY_PCT
        {
            return Err(DistanceAirAbsError::InvalidHumidity {
                value: self.relative_humidity_percent,
            });
        }
        if !self.atmospheric_pressure_kpa.is_finite()
            || self.atmospheric_pressure_kpa < MIN_PRESSURE_KPA
            || self.atmospheric_pressure_kpa > MAX_PRESSURE_KPA
        {
            return Err(DistanceAirAbsError::InvalidPressure {
                value: self.atmospheric_pressure_kpa,
            });
        }
        if !self.scale_factor.is_finite()
            || self.scale_factor < 0.0
            || self.scale_factor > MAX_AIR_SCALE
        {
            return Err(DistanceAirAbsError::InvalidAirScale {
                value: self.scale_factor,
            });
        }
        if self.reference_frequencies_hz.is_empty() {
            return Err(DistanceAirAbsError::EmptyFrequencySet);
        }
        for &freq in &self.reference_frequencies_hz {
            if !(MIN_FREQ_HZ..=MAX_FREQ_HZ).contains(&freq) {
                return Err(DistanceAirAbsError::InvalidFrequencyHz { freq_hz: freq });
            }
        }
        Ok(())
    }

    pub fn coefficient_db_per_m(&self, freq_hz: f64) -> Result<f64, DistanceAirAbsError> {
        self.validate()?;
        if !freq_hz.is_finite() || freq_hz < MIN_FREQ_HZ as f64 || freq_hz > MAX_FREQ_HZ as f64 {
            return Err(DistanceAirAbsError::InvalidFrequencyHz {
                freq_hz: freq_hz.round() as u32,
            });
        }
        if !self.enabled || self.scale_factor == 0.0 {
            return Ok(0.0);
        }

        let t_k = self.temperature_celsius + 273.15;
        let t_rel = t_k / STD_TEMP_K;
        let p_rel = self.atmospheric_pressure_kpa / STD_PRESSURE_KPA;
        let c_sat = -6.8346 * (TRIPLE_TEMP_K / t_k).powf(1.261) + 4.6151;
        let p_sat_rel = 10.0_f64.powf(c_sat);
        let h_molar = self.relative_humidity_percent * (p_sat_rel / p_rel);

        let f_r_o = p_rel * (24.0 + 4.04e4 * h_molar * ((0.02 + h_molar) / (0.391 + h_molar)));
        let f_r_n = p_rel
            * t_rel.powf(-0.5)
            * (9.0 + 280.0 * h_molar * (-4.170 * (t_rel.powf(-1.0 / 3.0) - 1.0)).exp());

        let f2 = freq_hz * freq_hz;
        let classical = 1.84e-11 * (1.0 / p_rel) * t_rel.sqrt();
        let o2_term = 0.01275 * (-2239.1 / t_k).exp() / (f_r_o + (f2 / f_r_o));
        let n2_term = 0.1068 * (-3352.0 / t_k).exp() / (f_r_n + (f2 / f_r_n));
        let vibrational = t_rel.powf(-2.5) * (o2_term + n2_term);

        let alpha = 8.686 * f2 * (classical + vibrational) * self.scale_factor;
        if !alpha.is_finite() || alpha < 0.0 {
            return Err(DistanceAirAbsError::NumericalOverflow);
        }
        Ok(sanitize_zero(alpha))
    }

    pub fn absorption_db_at_distance(
        &self,
        distance_m: f64,
        freq_hz: f64,
    ) -> Result<f64, DistanceAirAbsError> {
        if !distance_m.is_finite() || distance_m < 0.0 {
            return Err(DistanceAirAbsError::InvalidDistance { value: distance_m });
        }
        let coeff = self.coefficient_db_per_m(freq_hz)?;
        let total = coeff * distance_m;
        if !total.is_finite() {
            return Err(DistanceAirAbsError::NumericalOverflow);
        }
        Ok(sanitize_zero(total))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SourceDistanceProfile {
    pub source_id: u32,
    pub label: String,
    pub attenuation: DistanceAttenuationConfig,
    pub air_absorption_enabled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpatialDistanceEvalResult {
    pub distance_m: f64,
    pub effective_distance_m: f64,
    pub distance_gain_linear: f64,
    pub distance_attenuation_db: f64,
    pub near_field_clamped: bool,
    pub far_field_clamped: bool,
    pub air_absorption_db_by_freq_hz: BTreeMap<u32, f64>,
    pub combined_gain_by_freq_hz: BTreeMap<u32, f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpatialDistanceAirAbsSpec {
    pub default_attenuation: DistanceAttenuationConfig,
    pub air_absorption: AirAbsorptionConfig,
    pub max_source_count: usize,
    pub sources: BTreeMap<u32, SourceDistanceProfile>,
}

impl Default for SpatialDistanceAirAbsSpec {
    fn default() -> Self {
        Self {
            default_attenuation: DistanceAttenuationConfig::default(),
            air_absorption: AirAbsorptionConfig::default(),
            max_source_count: MAX_SUPPORTED_SOURCES,
            sources: BTreeMap::new(),
        }
    }
}

impl SpatialDistanceAirAbsSpec {
    pub fn validate(&self) -> Result<(), DistanceAirAbsError> {
        self.default_attenuation.validate()?;
        self.air_absorption.validate()?;
        if self.max_source_count == 0 || self.max_source_count > MAX_SUPPORTED_SOURCES {
            return Err(DistanceAirAbsError::SourceBudgetExceeded {
                requested: self.max_source_count,
                max_allowed: MAX_SUPPORTED_SOURCES,
            });
        }
        if self.sources.len() > self.max_source_count {
            return Err(DistanceAirAbsError::SourceBudgetExceeded {
                requested: self.sources.len(),
                max_allowed: self.max_source_count,
            });
        }
        for (&key_id, profile) in &self.sources {
            if key_id != profile.source_id {
                return Err(DistanceAirAbsError::SourceIdMismatch {
                    map_key: key_id,
                    profile_id: profile.source_id,
                });
            }
            if profile.label.trim().is_empty() {
                return Err(DistanceAirAbsError::EmptySourceLabel { source_id: key_id });
            }
            profile.attenuation.validate()?;
        }
        Ok(())
    }

    pub fn upsert_source(
        &mut self,
        profile: SourceDistanceProfile,
    ) -> Result<(), DistanceAirAbsError> {
        if profile.label.trim().is_empty() {
            return Err(DistanceAirAbsError::EmptySourceLabel {
                source_id: profile.source_id,
            });
        }
        profile.attenuation.validate()?;
        let is_new = !self.sources.contains_key(&profile.source_id);
        if is_new && self.sources.len() >= self.max_source_count {
            return Err(DistanceAirAbsError::SourceBudgetExceeded {
                requested: self.sources.len() + 1,
                max_allowed: self.max_source_count,
            });
        }
        self.sources.insert(profile.source_id, profile);
        Ok(())
    }

    pub fn evaluate_source(
        &self,
        source_id: u32,
        distance_m: f64,
    ) -> Result<SpatialDistanceEvalResult, DistanceAirAbsError> {
        self.validate()?;
        let profile = self
            .sources
            .get(&source_id)
            .ok_or(DistanceAirAbsError::SourceNotFound { source_id })?;
        let (gain, near_clamped, far_clamped) = profile.attenuation.evaluate_gain(distance_m)?;
        let effective_distance_m = if distance_m < profile.attenuation.reference_distance_m {
            profile.attenuation.reference_distance_m
        } else if profile.attenuation.clamp_distance
            && distance_m > profile.attenuation.max_distance_m
        {
            profile.attenuation.max_distance_m
        } else {
            distance_m
        };
        let atten_db = linear_gain_to_db(gain);

        let mut air_db_map = BTreeMap::new();
        let mut combined_map = BTreeMap::new();
        for &freq_hz in &self.air_absorption.reference_frequencies_hz {
            let air_db = if profile.air_absorption_enabled && self.air_absorption.enabled {
                self.air_absorption
                    .absorption_db_at_distance(effective_distance_m, freq_hz as f64)?
            } else {
                0.0
            };
            let air_gain = 10.0_f64.powf(-air_db / 20.0);
            let combined = (gain * air_gain).clamp(0.0, 1.0);
            air_db_map.insert(freq_hz, sanitize_zero(air_db));
            combined_map.insert(freq_hz, sanitize_zero(combined));
        }

        Ok(SpatialDistanceEvalResult {
            distance_m: sanitize_zero(distance_m),
            effective_distance_m: sanitize_zero(effective_distance_m),
            distance_gain_linear: gain,
            distance_attenuation_db: sanitize_zero(atten_db),
            near_field_clamped: near_clamped,
            far_field_clamped: far_clamped,
            air_absorption_db_by_freq_hz: air_db_map,
            combined_gain_by_freq_hz: combined_map,
        })
    }

    pub fn fingerprint_fnv1a64(&self) -> Result<u64, DistanceAirAbsError> {
        self.validate()?;
        let mut hash = FNV_OFFSET_BASIS;
        hash_attenuation(&mut hash, &self.default_attenuation);
        hash_byte(&mut hash, u8::from(self.air_absorption.enabled));
        hash_f64(&mut hash, self.air_absorption.temperature_celsius);
        hash_f64(&mut hash, self.air_absorption.relative_humidity_percent);
        hash_f64(&mut hash, self.air_absorption.atmospheric_pressure_kpa);
        hash_f64(&mut hash, self.air_absorption.scale_factor);
        for &freq in &self.air_absorption.reference_frequencies_hz {
            hash_u32(&mut hash, freq);
        }
        hash_u64(&mut hash, self.max_source_count as u64);
        for (id, profile) in &self.sources {
            hash_u32(&mut hash, *id);
            hash_bytes(&mut hash, profile.label.as_bytes());
            hash_byte(&mut hash, u8::from(profile.air_absorption_enabled));
            hash_attenuation(&mut hash, &profile.attenuation);
        }
        Ok(hash)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum DistanceAirAbsError {
    InvalidReferenceDistance {
        value: f64,
    },
    InvalidMaxDistance {
        reference_m: f64,
        max_m: f64,
    },
    InvalidRolloffFactor {
        value: f64,
    },
    InvalidGainBounds {
        min_gain: f64,
        max_gain: f64,
    },
    InvalidDistance {
        value: f64,
    },
    InvalidTemperature {
        value: f64,
    },
    InvalidHumidity {
        value: f64,
    },
    InvalidPressure {
        value: f64,
    },
    InvalidAirScale {
        value: f64,
    },
    EmptyFrequencySet,
    InvalidFrequencyHz {
        freq_hz: u32,
    },
    NumericalOverflow,
    SourceBudgetExceeded {
        requested: usize,
        max_allowed: usize,
    },
    SourceIdMismatch {
        map_key: u32,
        profile_id: u32,
    },
    EmptySourceLabel {
        source_id: u32,
    },
    SourceNotFound {
        source_id: u32,
    },
}

impl DistanceAirAbsError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidReferenceDistance { .. } => "参考距离非法，必须为有限正数且处于允许范围内",
            Self::InvalidMaxDistance { .. } => "最大衰减距离非法，必须大于参考距离且不超过上限",
            Self::InvalidRolloffFactor { .. } => "滚降系数非法，必须为有限非负数且不超过上限",
            Self::InvalidGainBounds { .. } => "增益上下界非法，必须满足 0.0 <= min <= max <= 1.0",
            Self::InvalidDistance { .. } => "声源距离非法，必须为有限非负数",
            Self::InvalidTemperature { .. } => "环境温度非法，必须在 -40°C 至 60°C 之间",
            Self::InvalidHumidity { .. } => "相对湿度非法，必须在 1% 至 100% 之间",
            Self::InvalidPressure { .. } => "大气压强非法，必须在 50 kPa 至 120 kPa 之间",
            Self::InvalidAirScale { .. } => "空气吸收缩放系数非法，必须在 0.0 至 4.0 之间",
            Self::EmptyFrequencySet => "空气吸收校验频点集合不能为空",
            Self::InvalidFrequencyHz { .. } => "校验频点非法，必须在 20 Hz 至 24000 Hz 之间",
            Self::NumericalOverflow => "空气吸收系数计算发生数值溢出或非有限结果",
            Self::SourceBudgetExceeded { .. } => "空间声源数量超出最大允许上限",
            Self::SourceIdMismatch { .. } => "声源配置表键与声源标识不一致",
            Self::EmptySourceLabel { .. } => "声源名称不能为空或仅含空白字符",
            Self::SourceNotFound { .. } => "未找到指定标识的空间声源配置",
        }
    }
}

impl fmt::Display for DistanceAirAbsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl std::error::Error for DistanceAirAbsError {}

fn sanitize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn linear_gain_to_db(gain: f64) -> f64 {
    if gain <= GAIN_EPSILON {
        MIN_GAIN_FLOOR_DB
    } else {
        (20.0 * gain.log10()).max(MIN_GAIN_FLOOR_DB)
    }
}

fn hash_byte(hash: &mut u64, byte: u8) {
    *hash ^= byte as u64;
    *hash = hash.wrapping_mul(FNV_PRIME);
}

fn hash_bytes(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        hash_byte(hash, b);
    }
}

fn hash_u32(hash: &mut u64, value: u32) {
    hash_bytes(hash, &value.to_le_bytes());
}

fn hash_u64(hash: &mut u64, value: u64) {
    hash_bytes(hash, &value.to_le_bytes());
}

fn hash_f64(hash: &mut u64, value: f64) {
    hash_u64(hash, sanitize_zero(value).to_bits());
}

fn hash_attenuation(hash: &mut u64, cfg: &DistanceAttenuationConfig) {
    let model_tag = match cfg.model {
        DistanceRolloffModel::Linear => 1_u8,
        DistanceRolloffModel::Inverse => 2_u8,
        DistanceRolloffModel::Exponential => 3_u8,
    };
    hash_byte(hash, model_tag);
    hash_f64(hash, cfg.reference_distance_m);
    hash_f64(hash, cfg.max_distance_m);
    hash_f64(hash, cfg.rolloff_factor);
    hash_f64(hash, cfg.min_gain_linear);
    hash_f64(hash, cfg.max_gain_linear);
    hash_byte(hash, u8::from(cfg.clamp_distance));
}

#[cfg(test)]
mod tests;
