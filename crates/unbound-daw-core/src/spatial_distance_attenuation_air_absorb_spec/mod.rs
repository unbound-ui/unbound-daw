use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_POSITIVE_DISTANCE_M: f64 = 1.0e-4;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_TEMP_CELSIUS: f64 = -40.0;
const MAX_TEMP_CELSIUS: f64 = 60.0;
const MIN_PRESSURE_KPA: f64 = 50.0;
const MAX_PRESSURE_KPA: f64 = 120.0;
const MIN_CUTOFF_HZ: f64 = 200.0;
const MAX_AIR_CUTOFF_HZ: f64 = 22_000.0;
const DENORMAL_FLOOR: f64 = 1.0e-20;
const MAX_PROFILE_COUNT: usize = 64;
const MAX_PROFILE_ID_LEN: usize = 64;
const DB_FLOOR_GAIN: f64 = 1.0e-6;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DistanceAirAbsorbError {
    NonFiniteInput { field: &'static str },
    InvalidDistance { field: &'static str },
    InvalidReferenceRange,
    InvalidRolloffFactor,
    InvalidMinGain,
    InvalidSampleRate,
    InvalidFrequency,
    InvalidHumidity,
    InvalidTemperature,
    InvalidPressure,
    InvalidAbsorptionScale,
    InvalidCurveId,
    ProfileLimitExceeded,
    ProfileNotFound,
}

impl DistanceAirAbsorbError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteInput { .. } => "输入参数包含非法数值（NaN 或无穷大）",
            Self::InvalidDistance { .. } => "距离参数必须大于零且为有限数值",
            Self::InvalidReferenceRange => "最小参考距离必须大于零且严格小于最大距离",
            Self::InvalidRolloffFactor => "衰减滚降系数必须为非负有限数值",
            Self::InvalidMinGain => "最小线性增益必须位于 0.0 与 1.0 之间",
            Self::InvalidSampleRate => "采样率必须位于 8000 Hz 至 384000 Hz 范围内",
            Self::InvalidFrequency => "频率参数必须大于零且不超过当前采样率奈奎斯特频率",
            Self::InvalidHumidity => "相对湿度必须位于 0.0 至 100.0 百分比范围内",
            Self::InvalidTemperature => "环境温度必须位于 -40.0 至 60.0 摄氏度范围内",
            Self::InvalidPressure => "大气压强必须位于 50.0 至 120.0 千帕范围内",
            Self::InvalidAbsorptionScale => "空气吸收缩放系数必须为非负有限数值",
            Self::InvalidCurveId => "衰减配置标识为空、包含非法字符或超出长度上限",
            Self::ProfileLimitExceeded => "衰减配置条目数量超出最大上限",
            Self::ProfileNotFound => "未找到指定的距离衰减配置标识",
        }
    }
}

impl fmt::Display for DistanceAirAbsorbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for DistanceAirAbsorbError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AttenuationCurveModel {
    InverseDistance,
    InverseSquarePower,
    Logarithmic,
    LinearClamped,
}

impl AttenuationCurveModel {
    pub fn code_id(self) -> u8 {
        match self {
            Self::InverseDistance => 1,
            Self::InverseSquarePower => 2,
            Self::Logarithmic => 3,
            Self::LinearClamped => 4,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InverseDistance => "反比例距离衰减",
            Self::InverseSquarePower => "反平方幂律衰减",
            Self::Logarithmic => "对数距离衰减",
            Self::LinearClamped => "线性钳位衰减",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DistanceClampMode {
    ClampBoth,
    ClampMinOnly,
    RefFloorOnly,
}

impl DistanceClampMode {
    pub fn code_id(self) -> u8 {
        match self {
            Self::ClampBoth => 1,
            Self::ClampMinOnly => 2,
            Self::RefFloorOnly => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirAtmosphereConfig {
    pub temperature_celsius: f64,
    pub relative_humidity_pct: f64,
    pub pressure_kpa: f64,
    pub absorption_scale: f64,
}

impl Default for AirAtmosphereConfig {
    fn default() -> Self {
        Self {
            temperature_celsius: 20.0,
            relative_humidity_pct: 50.0,
            pressure_kpa: 101.325,
            absorption_scale: 1.0,
        }
    }
}

impl AirAtmosphereConfig {
    pub fn validate(&self) -> Result<(), DistanceAirAbsorbError> {
        let temp = sanitize_f64(self.temperature_celsius, "temperature_celsius")?;
        if !(MIN_TEMP_CELSIUS..=MAX_TEMP_CELSIUS).contains(&temp) {
            return Err(DistanceAirAbsorbError::InvalidTemperature);
        }
        let hum = sanitize_f64(self.relative_humidity_pct, "relative_humidity_pct")?;
        if !(0.0..=100.0).contains(&hum) {
            return Err(DistanceAirAbsorbError::InvalidHumidity);
        }
        let pres = sanitize_f64(self.pressure_kpa, "pressure_kpa")?;
        if !(MIN_PRESSURE_KPA..=MAX_PRESSURE_KPA).contains(&pres) {
            return Err(DistanceAirAbsorbError::InvalidPressure);
        }
        let scale = sanitize_f64(self.absorption_scale, "absorption_scale")?;
        if scale < 0.0 {
            return Err(DistanceAirAbsorbError::InvalidAbsorptionScale);
        }
        Ok(())
    }

    pub fn speed_of_sound_mps(&self) -> Result<f64, DistanceAirAbsorbError> {
        self.validate()?;
        Ok(331.3 + 0.606 * self.temperature_celsius)
    }

    pub fn absorption_coeff_db_per_m(
        &self,
        frequency_hz: f64,
    ) -> Result<f64, DistanceAirAbsorbError> {
        self.validate()?;
        let freq = sanitize_f64(frequency_hz, "frequency_hz")?;
        if freq <= 0.0 {
            return Err(DistanceAirAbsorbError::InvalidFrequency);
        }
        let t_k = self.temperature_celsius + 273.15;
        let t0 = 293.15;
        let tr = t_k / t0;
        let pr = self.pressure_kpa / 101.325;
        let h_molar = (self.relative_humidity_pct * 0.01)
            * (10.0_f64.powf(4.6151 - 6.8346 * (273.16 / t_k).powf(1.261)))
            / pr;
        let h = h_molar.max(1.0e-4);
        let f_ro = pr * (24.0 + 4.04e4 * h * ((0.02 + h) / (0.391 + h)));
        let f_rn =
            pr * tr.powf(-0.5) * (9.0 + 280.0 * h * (-4.170 * (tr.powf(-1.0 / 3.0) - 1.0)).exp());
        let f2 = freq * freq;
        let classical = 1.84e-11 * (1.0 / pr) * tr.sqrt();
        let oxygen = 0.01275 * (-2239.1 / t_k).exp() / (f_ro + f2 / f_ro);
        let nitrogen = 0.1068 * (-3352.0 / t_k).exp() / (f_rn + f2 / f_rn);
        let relax = tr.powf(-2.5) * (oxygen + nitrogen);
        let alpha = 8.686 * f2 * (classical + relax) * self.absorption_scale;
        Ok(sanitize_zero(alpha.max(0.0)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnePoleAirFilterSpec {
    pub cutoff_hz: f64,
    pub sample_rate_hz: f64,
    pub coeff_a1: f64,
    pub coeff_b0: f64,
    pub excess_distance_m: f64,
    pub attenuation_db_at_8khz: f64,
}

impl OnePoleAirFilterSpec {
    pub fn from_distance_and_atmosphere(
        distance_m: f64,
        reference_distance_m: f64,
        sample_rate_hz: f64,
        atmosphere: AirAtmosphereConfig,
    ) -> Result<Self, DistanceAirAbsorbError> {
        let dist = sanitize_f64(distance_m, "distance_m")?;
        if dist <= 0.0 {
            return Err(DistanceAirAbsorbError::InvalidDistance {
                field: "distance_m",
            });
        }
        let ref_dist = sanitize_f64(reference_distance_m, "reference_distance_m")?;
        if ref_dist <= 0.0 {
            return Err(DistanceAirAbsorbError::InvalidDistance {
                field: "reference_distance_m",
            });
        }
        let sr = sanitize_f64(sample_rate_hz, "sample_rate_hz")?;
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sr) {
            return Err(DistanceAirAbsorbError::InvalidSampleRate);
        }
        atmosphere.validate()?;
        let excess_m = sanitize_zero((dist - ref_dist).max(0.0));
        let coeff_8k = atmosphere.absorption_coeff_db_per_m(8_000.0)?;
        let atten_8k_db = sanitize_zero(excess_m * coeff_8k);
        let nyquist = sr * 0.5;
        let max_cutoff = MAX_AIR_CUTOFF_HZ.min(nyquist * 0.92);
        let cutoff_hz = if excess_m <= 0.0 || atten_8k_db <= 0.0 {
            max_cutoff
        } else {
            let ratio = 10.0_f64.powf(-atten_8k_db / 20.0);
            let mapped = MIN_CUTOFF_HZ + (max_cutoff - MIN_CUTOFF_HZ) * ratio.clamp(0.0, 1.0);
            mapped.clamp(MIN_CUTOFF_HZ, max_cutoff)
        };
        let omega = 2.0 * core::f64::consts::PI * cutoff_hz / sr;
        let coeff_a1 = (-omega).exp().clamp(0.0, 0.999_999);
        let coeff_b0 = 1.0 - coeff_a1;
        Ok(Self {
            cutoff_hz: sanitize_zero(cutoff_hz),
            sample_rate_hz: sr,
            coeff_a1: sanitize_zero(coeff_a1),
            coeff_b0: sanitize_zero(coeff_b0),
            excess_distance_m: excess_m,
            attenuation_db_at_8khz: atten_8k_db,
        })
    }

    pub fn magnitude_response_at(&self, freq_hz: f64) -> Result<f64, DistanceAirAbsorbError> {
        let freq = sanitize_f64(freq_hz, "freq_hz")?;
        if freq <= 0.0 || freq > self.sample_rate_hz * 0.5 {
            return Err(DistanceAirAbsorbError::InvalidFrequency);
        }
        let w = 2.0 * core::f64::consts::PI * freq / self.sample_rate_hz;
        let denom_re = 1.0 - self.coeff_a1 * w.cos();
        let denom_im = self.coeff_a1 * w.sin();
        let mag = self.coeff_b0 / (denom_re * denom_re + denom_im * denom_im).sqrt();
        Ok(sanitize_zero(mag.clamp(0.0, 1.0)))
    }

    pub fn process_sample(&self, input: f64, prev_output: f64) -> f64 {
        let x = if input.is_finite() { input } else { 0.0 };
        let y_prev = if prev_output.is_finite() {
            prev_output
        } else {
            0.0
        };
        let y = self.coeff_b0 * x + self.coeff_a1 * y_prev;
        flush_denormal(y)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DistanceAttenuationConfig {
    pub model: AttenuationCurveModel,
    pub clamp_mode: DistanceClampMode,
    pub min_reference_m: f64,
    pub max_distance_m: f64,
    pub rolloff_factor: f64,
    pub min_gain_linear: f64,
}

impl Default for DistanceAttenuationConfig {
    fn default() -> Self {
        Self {
            model: AttenuationCurveModel::InverseDistance,
            clamp_mode: DistanceClampMode::ClampBoth,
            min_reference_m: 1.0,
            max_distance_m: 100.0,
            rolloff_factor: 1.0,
            min_gain_linear: 0.0,
        }
    }
}

impl DistanceAttenuationConfig {
    pub fn validate(&self) -> Result<(), DistanceAirAbsorbError> {
        let min_ref = sanitize_f64(self.min_reference_m, "min_reference_m")?;
        let max_dist = sanitize_f64(self.max_distance_m, "max_distance_m")?;
        if min_ref <= 0.0 || max_dist <= min_ref {
            return Err(DistanceAirAbsorbError::InvalidReferenceRange);
        }
        let rolloff = sanitize_f64(self.rolloff_factor, "rolloff_factor")?;
        if rolloff < 0.0 {
            return Err(DistanceAirAbsorbError::InvalidRolloffFactor);
        }
        let min_gain = sanitize_f64(self.min_gain_linear, "min_gain_linear")?;
        if !(0.0..=1.0).contains(&min_gain) {
            return Err(DistanceAirAbsorbError::InvalidMinGain);
        }
        Ok(())
    }

    pub fn clamp_distance(&self, distance_m: f64) -> Result<f64, DistanceAirAbsorbError> {
        self.validate()?;
        let dist = sanitize_f64(distance_m, "distance_m")?;
        if dist < 0.0 {
            return Err(DistanceAirAbsorbError::InvalidDistance {
                field: "distance_m",
            });
        }
        let clamped = match self.clamp_mode {
            DistanceClampMode::ClampBoth => dist.clamp(self.min_reference_m, self.max_distance_m),
            DistanceClampMode::ClampMinOnly => dist.max(self.min_reference_m),
            DistanceClampMode::RefFloorOnly => dist.max(MIN_POSITIVE_DISTANCE_M),
        };
        Ok(sanitize_zero(clamped))
    }

    pub fn evaluate_gain_linear(&self, distance_m: f64) -> Result<f64, DistanceAirAbsorbError> {
        let d = self.clamp_distance(distance_m)?;
        let d_ref = self.min_reference_m;
        let d_max = self.max_distance_m;
        let r = self.rolloff_factor;
        let raw_gain = match self.model {
            AttenuationCurveModel::InverseDistance => {
                if d <= d_ref {
                    1.0
                } else {
                    d_ref / (d_ref + r * (d - d_ref))
                }
            }
            AttenuationCurveModel::InverseSquarePower => {
                if d <= d_ref {
                    1.0
                } else {
                    (d_ref / d).powf(r)
                }
            }
            AttenuationCurveModel::Logarithmic => {
                if d <= d_ref {
                    1.0
                } else {
                    let num = (d / d_ref).ln();
                    let den = (d_max / d_ref).ln();
                    1.0 - r * (num / den)
                }
            }
            AttenuationCurveModel::LinearClamped => {
                if d <= d_ref {
                    1.0
                } else {
                    1.0 - r * ((d - d_ref) / (d_max - d_ref))
                }
            }
        };
        let clamped = raw_gain.clamp(self.min_gain_linear, 1.0);
        Ok(sanitize_zero(clamped))
    }

    pub fn evaluate_gain_db(&self, distance_m: f64) -> Result<f64, DistanceAirAbsorbError> {
        let g = self.evaluate_gain_linear(distance_m)?;
        Ok(gain_linear_to_db(g))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialDistanceEvaluation {
    pub raw_distance_m: f64,
    pub clamped_distance_m: f64,
    pub gain_linear: f64,
    pub gain_db: f64,
    pub propagation_delay_ms: f64,
    pub air_absorption_4khz_db: f64,
    pub air_absorption_8khz_db: f64,
    pub air_filter: OnePoleAirFilterSpec,
}

pub fn evaluate_spatial_distance(
    raw_distance_m: f64,
    config: &DistanceAttenuationConfig,
    atmosphere: AirAtmosphereConfig,
    sample_rate_hz: f64,
) -> Result<SpatialDistanceEvaluation, DistanceAirAbsorbError> {
    let raw = sanitize_f64(raw_distance_m, "raw_distance_m")?;
    let clamped = config.clamp_distance(raw)?;
    let gain_linear = config.evaluate_gain_linear(raw)?;
    let gain_db = gain_linear_to_db(gain_linear);
    let sound_speed = atmosphere.speed_of_sound_mps()?;
    let delay_ms = sanitize_zero((clamped / sound_speed) * 1_000.0);
    let excess_m = (clamped - config.min_reference_m).max(0.0);
    let absorb_4k = sanitize_zero(excess_m * atmosphere.absorption_coeff_db_per_m(4_000.0)?);
    let absorb_8k = sanitize_zero(excess_m * atmosphere.absorption_coeff_db_per_m(8_000.0)?);
    let air_filter = OnePoleAirFilterSpec::from_distance_and_atmosphere(
        clamped,
        config.min_reference_m,
        sample_rate_hz,
        atmosphere,
    )?;
    Ok(SpatialDistanceEvaluation {
        raw_distance_m: raw,
        clamped_distance_m: clamped,
        gain_linear,
        gain_db,
        propagation_delay_ms: delay_ms,
        air_absorption_4khz_db: absorb_4k,
        air_absorption_8khz_db: absorb_8k,
        air_filter,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpatialDistanceProfileCatalog {
    profiles: BTreeMap<String, DistanceAttenuationConfig>,
    tags: BTreeSet<String>,
}

impl Default for SpatialDistanceProfileCatalog {
    fn default() -> Self {
        Self::new()
    }
}

impl SpatialDistanceProfileCatalog {
    pub fn new() -> Self {
        Self {
            profiles: BTreeMap::new(),
            tags: BTreeSet::new(),
        }
    }

    pub fn register(
        &mut self,
        id: &str,
        config: DistanceAttenuationConfig,
    ) -> Result<(), DistanceAirAbsorbError> {
        validate_curve_id(id)?;
        config.validate()?;
        if !self.profiles.contains_key(id) && self.profiles.len() >= MAX_PROFILE_COUNT {
            return Err(DistanceAirAbsorbError::ProfileLimitExceeded);
        }
        let owned = id.to_owned();
        self.profiles.insert(owned.clone(), config);
        self.tags.insert(owned);
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&DistanceAttenuationConfig> {
        self.profiles.get(id)
    }

    pub fn ids(&self) -> &BTreeSet<String> {
        &self.tags
    }

    pub fn evaluate_profile(
        &self,
        id: &str,
        distance_m: f64,
        atmosphere: AirAtmosphereConfig,
        sample_rate_hz: f64,
    ) -> Result<SpatialDistanceEvaluation, DistanceAirAbsorbError> {
        let Some(cfg) = self.profiles.get(id) else {
            return Err(DistanceAirAbsorbError::ProfileNotFound);
        };
        evaluate_spatial_distance(distance_m, cfg, atmosphere, sample_rate_hz)
    }

    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        for (id, cfg) in &self.profiles {
            hash = fnv1a_update(hash, id.as_bytes());
            hash = fnv1a_update(hash, &[cfg.model.code_id(), cfg.clamp_mode.code_id()]);
            hash = fnv1a_update(hash, &cfg.min_reference_m.to_bits().to_le_bytes());
            hash = fnv1a_update(hash, &cfg.max_distance_m.to_bits().to_le_bytes());
            hash = fnv1a_update(hash, &cfg.rolloff_factor.to_bits().to_le_bytes());
            hash = fnv1a_update(hash, &cfg.min_gain_linear.to_bits().to_le_bytes());
        }
        hash
    }
}

fn validate_curve_id(id: &str) -> Result<(), DistanceAirAbsorbError> {
    if id.is_empty() || id.len() > MAX_PROFILE_ID_LEN {
        return Err(DistanceAirAbsorbError::InvalidCurveId);
    }
    if !id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(DistanceAirAbsorbError::InvalidCurveId);
    }
    Ok(())
}

fn sanitize_f64(value: f64, field: &'static str) -> Result<f64, DistanceAirAbsorbError> {
    if !value.is_finite() {
        return Err(DistanceAirAbsorbError::NonFiniteInput { field });
    }
    Ok(sanitize_zero(value))
}

fn sanitize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn flush_denormal(value: f64) -> f64 {
    if value.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

fn gain_linear_to_db(gain_linear: f64) -> f64 {
    let safe = gain_linear.max(DB_FLOOR_GAIN);
    sanitize_zero(20.0 * safe.log10())
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
