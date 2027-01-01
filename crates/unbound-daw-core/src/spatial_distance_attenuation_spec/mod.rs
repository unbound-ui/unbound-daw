use std::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MAX_ROLLOFF_FACTOR: f64 = 8.0;
const MAX_AIR_ABSORPTION_RATE: f64 = 10.0;
const MIN_TEMPERATURE_C: f64 = -50.0;
const MAX_TEMPERATURE_C: f64 = 60.0;
const MIN_DB_FLOOR: f64 = -144.0;
const DB_EPSILON: f64 = 1e-7;
const DEFAULT_REF_DISTANCE_M: f64 = 1.0;
const DEFAULT_MAX_DISTANCE_M: f64 = 50.0;
const DEFAULT_MIN_CUTOFF_HZ: f64 = 800.0;
const DEFAULT_MAX_CUTOFF_HZ: f64 = 20_000.0;

#[derive(Debug, Clone, PartialEq)]
pub enum DistanceAttenuationError {
    NonFiniteInput { field: &'static str },
    NegativeDistance,
    InvalidReferenceDistance,
    InvalidMaxDistance,
    InvalidRolloffFactor,
    InvalidCutoffRange,
    InvalidSampleRate,
    InvalidAirAbsorptionRate,
    InvalidHumidity,
    InvalidTemperature,
    InvalidNearFieldBlend,
    InvalidGainFloor,
    NegativeLinearGain,
}

impl DistanceAttenuationError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteInput { .. } => "输入参数包含非法数值（NaN 或无穷大）",
            Self::NegativeDistance => "声源距离不能为负数",
            Self::InvalidReferenceDistance => "参考距离必须大于零且不超过最大距离",
            Self::InvalidMaxDistance => "最大衰减距离必须严格大于参考距离",
            Self::InvalidRolloffFactor => "衰减滚降系数必须在 0.0 至 8.0 范围内",
            Self::InvalidCutoffRange => "空气吸收截止频率范围非法（最低须为正且不高于最高）",
            Self::InvalidSampleRate => "采样率必须为有限正数（8000 Hz 至 384000 Hz）",
            Self::InvalidAirAbsorptionRate => "空气吸收系数必须在 0.0 至 10.0 范围内",
            Self::InvalidHumidity => "相对湿度必须在 0.0% 至 100.0% 范围内",
            Self::InvalidTemperature => "环境温度必须在 -50.0°C 至 60.0°C 范围内",
            Self::InvalidNearFieldBlend => "近场过渡比例必须在 0.0 至 1.0 范围内",
            Self::InvalidGainFloor => "增益下限必须在 0.0 至 1.0 范围内",
            Self::NegativeLinearGain => "线性增益不能为负数",
        }
    }
}

impl fmt::Display for DistanceAttenuationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteInput { field } => {
                write!(f, "{}：{}", self.message_zh(), field)
            }
            _ => f.write_str(self.message_zh()),
        }
    }
}

impl std::error::Error for DistanceAttenuationError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum DistanceAttenuationModel {
    None,
    Linear,
    Inverse,
    Exponential,
    #[default]
    InverseClamped,
    LogarithmicDb,
}

impl DistanceAttenuationModel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无衰减",
            Self::Linear => "线性衰减",
            Self::Inverse => "反比距离衰减",
            Self::Exponential => "指数幂律衰减",
            Self::InverseClamped => "钳制反比衰减",
            Self::LogarithmicDb => "对数倍距分贝衰减",
        }
    }

    pub fn default_rolloff(self) -> f64 {
        match self {
            Self::None => 0.0,
            Self::Linear => 1.0,
            Self::Inverse => 1.0,
            Self::Exponential => 1.5,
            Self::InverseClamped => 1.0,
            Self::LogarithmicDb => 6.0,
        }
    }

    pub fn is_clamped_at_max(self) -> bool {
        matches!(
            self,
            Self::Linear | Self::InverseClamped | Self::LogarithmicDb
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DistanceZone {
    NearField,
    MidField,
    FarField,
}

impl DistanceZone {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NearField => "近场",
            Self::MidField => "中场",
            Self::FarField => "远场",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum AirMediumPreset {
    #[default]
    StudioControlRoom,
    ConcertHall,
    OutdoorDry,
    OutdoorHumid,
    ColdHall,
}

impl AirMediumPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StudioControlRoom => "控制室标准空气",
            Self::ConcertHall => "音乐厅温湿空气",
            Self::OutdoorDry => "户外干燥空气",
            Self::OutdoorHumid => "户外潮湿空气",
            Self::ColdHall => "低温大厅空气",
        }
    }

    pub fn conditions(self) -> AirConditions {
        match self {
            Self::StudioControlRoom => AirConditions {
                temperature_c: 22.0,
                relative_humidity_pct: 45.0,
                absorption_rate: 0.25,
            },
            Self::ConcertHall => AirConditions {
                temperature_c: 20.0,
                relative_humidity_pct: 50.0,
                absorption_rate: 0.35,
            },
            Self::OutdoorDry => AirConditions {
                temperature_c: 25.0,
                relative_humidity_pct: 20.0,
                absorption_rate: 0.70,
            },
            Self::OutdoorHumid => AirConditions {
                temperature_c: 24.0,
                relative_humidity_pct: 80.0,
                absorption_rate: 0.45,
            },
            Self::ColdHall => AirConditions {
                temperature_c: 10.0,
                relative_humidity_pct: 40.0,
                absorption_rate: 0.55,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirConditions {
    pub temperature_c: f64,
    pub relative_humidity_pct: f64,
    pub absorption_rate: f64,
}

impl Default for AirConditions {
    fn default() -> Self {
        AirMediumPreset::StudioControlRoom.conditions()
    }
}

impl AirConditions {
    pub fn new(
        temperature_c: f64,
        relative_humidity_pct: f64,
        absorption_rate: f64,
    ) -> Result<Self, DistanceAttenuationError> {
        let cond = Self {
            temperature_c: sanitize_zero(temperature_c),
            relative_humidity_pct: sanitize_zero(relative_humidity_pct),
            absorption_rate: sanitize_zero(absorption_rate),
        };
        cond.validate()?;
        Ok(cond)
    }

    pub fn validate(&self) -> Result<(), DistanceAttenuationError> {
        ensure_finite(self.temperature_c, "temperature_c")?;
        ensure_finite(self.relative_humidity_pct, "relative_humidity_pct")?;
        ensure_finite(self.absorption_rate, "absorption_rate")?;
        if !(MIN_TEMPERATURE_C..=MAX_TEMPERATURE_C).contains(&self.temperature_c) {
            return Err(DistanceAttenuationError::InvalidTemperature);
        }
        if !(0.0..=100.0).contains(&self.relative_humidity_pct) {
            return Err(DistanceAttenuationError::InvalidHumidity);
        }
        if !(0.0..=MAX_AIR_ABSORPTION_RATE).contains(&self.absorption_rate) {
            return Err(DistanceAttenuationError::InvalidAirAbsorptionRate);
        }
        Ok(())
    }

    pub fn effective_absorption_coeff(&self) -> f64 {
        let temp_delta = (20.0 - self.temperature_c) / 40.0;
        let humidity_norm = self.relative_humidity_pct / 100.0;
        let dryness_factor = 1.0 + (1.0 - humidity_norm) * 0.45;
        let thermal_factor = (1.0 + temp_delta * 0.2).clamp(0.75, 1.35);
        sanitize_zero((self.absorption_rate * dryness_factor * thermal_factor).max(0.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DistanceAttenuationSpec {
    pub model: DistanceAttenuationModel,
    pub ref_distance_m: f64,
    pub max_distance_m: f64,
    pub rolloff_factor: f64,
    pub gain_floor: f64,
    pub min_cutoff_hz: f64,
    pub max_cutoff_hz: f64,
    pub air_conditions: AirConditions,
    pub near_field_blend: f64,
}

impl Default for DistanceAttenuationSpec {
    fn default() -> Self {
        Self {
            model: DistanceAttenuationModel::InverseClamped,
            ref_distance_m: DEFAULT_REF_DISTANCE_M,
            max_distance_m: DEFAULT_MAX_DISTANCE_M,
            rolloff_factor: DistanceAttenuationModel::InverseClamped.default_rolloff(),
            gain_floor: 0.0,
            min_cutoff_hz: DEFAULT_MIN_CUTOFF_HZ,
            max_cutoff_hz: DEFAULT_MAX_CUTOFF_HZ,
            air_conditions: AirConditions::default(),
            near_field_blend: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DistanceAttenuationResult {
    pub distance_m: f64,
    pub normalized_distance: f64,
    pub zone: DistanceZone,
    pub gain_linear: f64,
    pub gain_db: f64,
    pub air_cutoff_hz: f64,
    pub lpf_alpha: f64,
    pub air_send_wet: f64,
}

impl DistanceAttenuationSpec {
    pub fn validate(&self) -> Result<(), DistanceAttenuationError> {
        ensure_finite(self.ref_distance_m, "ref_distance_m")?;
        ensure_finite(self.max_distance_m, "max_distance_m")?;
        ensure_finite(self.rolloff_factor, "rolloff_factor")?;
        ensure_finite(self.gain_floor, "gain_floor")?;
        ensure_finite(self.min_cutoff_hz, "min_cutoff_hz")?;
        ensure_finite(self.max_cutoff_hz, "max_cutoff_hz")?;
        ensure_finite(self.near_field_blend, "near_field_blend")?;
        if self.ref_distance_m <= 0.0 || self.ref_distance_m > self.max_distance_m {
            return Err(DistanceAttenuationError::InvalidReferenceDistance);
        }
        if self.max_distance_m <= self.ref_distance_m {
            return Err(DistanceAttenuationError::InvalidMaxDistance);
        }
        if !(0.0..=MAX_ROLLOFF_FACTOR).contains(&self.rolloff_factor) {
            return Err(DistanceAttenuationError::InvalidRolloffFactor);
        }
        if !(0.0..=1.0).contains(&self.gain_floor) {
            return Err(DistanceAttenuationError::InvalidGainFloor);
        }
        if self.min_cutoff_hz <= 0.0 || self.min_cutoff_hz > self.max_cutoff_hz {
            return Err(DistanceAttenuationError::InvalidCutoffRange);
        }
        if !(0.0..=1.0).contains(&self.near_field_blend) {
            return Err(DistanceAttenuationError::InvalidNearFieldBlend);
        }
        self.air_conditions.validate()?;
        Ok(())
    }

    pub fn classify_zone(&self, distance_m: f64) -> Result<DistanceZone, DistanceAttenuationError> {
        self.validate()?;
        validate_distance(distance_m)?;
        if distance_m <= self.ref_distance_m {
            Ok(DistanceZone::NearField)
        } else if distance_m < self.max_distance_m {
            Ok(DistanceZone::MidField)
        } else {
            Ok(DistanceZone::FarField)
        }
    }

    pub fn normalized_distance(&self, distance_m: f64) -> Result<f64, DistanceAttenuationError> {
        self.validate()?;
        validate_distance(distance_m)?;
        let span = self.max_distance_m - self.ref_distance_m;
        let t = ((distance_m - self.ref_distance_m) / span).clamp(0.0, 1.0);
        Ok(sanitize_zero(t))
    }

    pub fn evaluate_gain(&self, distance_m: f64) -> Result<f64, DistanceAttenuationError> {
        self.validate()?;
        validate_distance(distance_m)?;
        let raw_gain = match self.model {
            DistanceAttenuationModel::None => 1.0,
            DistanceAttenuationModel::Linear => {
                let t = ((distance_m - self.ref_distance_m)
                    / (self.max_distance_m - self.ref_distance_m))
                    .clamp(0.0, 1.0);
                1.0 - self.rolloff_factor * t
            }
            DistanceAttenuationModel::Inverse => {
                let d = distance_m.max(self.ref_distance_m);
                self.ref_distance_m
                    / (self.ref_distance_m + self.rolloff_factor * (d - self.ref_distance_m))
            }
            DistanceAttenuationModel::InverseClamped => {
                let d = distance_m.clamp(self.ref_distance_m, self.max_distance_m);
                self.ref_distance_m
                    / (self.ref_distance_m + self.rolloff_factor * (d - self.ref_distance_m))
            }
            DistanceAttenuationModel::Exponential => {
                let d = distance_m.max(self.ref_distance_m);
                (d / self.ref_distance_m).powf(-self.rolloff_factor)
            }
            DistanceAttenuationModel::LogarithmicDb => {
                let d = distance_m.clamp(self.ref_distance_m, self.max_distance_m);
                let doublings = (d / self.ref_distance_m).log2().max(0.0);
                let db_drop = -self.rolloff_factor * doublings;
                10.0_f64.powf(db_drop / 20.0)
            }
        };
        let blended = if distance_m < self.ref_distance_m && self.near_field_blend > 0.0 {
            let proximity = 1.0 - (distance_m / self.ref_distance_m).clamp(0.0, 1.0);
            raw_gain + (1.0 - raw_gain) * proximity * self.near_field_blend
        } else {
            raw_gain
        };
        let clamped = blended.clamp(self.gain_floor, 1.0);
        Ok(sanitize_zero(clamped))
    }

    pub fn evaluate_gain_db(&self, distance_m: f64) -> Result<f64, DistanceAttenuationError> {
        let gain = self.evaluate_gain(distance_m)?;
        linear_gain_to_db(gain)
    }

    pub fn evaluate_air_cutoff_hz(&self, distance_m: f64) -> Result<f64, DistanceAttenuationError> {
        self.validate()?;
        compute_cutoff_from_distance(
            distance_m,
            self.ref_distance_m,
            self.max_distance_m,
            self.min_cutoff_hz,
            self.max_cutoff_hz,
            self.air_conditions,
        )
    }

    pub fn effective_max_cutoff_for_sample_rate(
        &self,
        sample_rate_hz: f64,
    ) -> Result<f64, DistanceAttenuationError> {
        self.validate()?;
        validate_sample_rate(sample_rate_hz)?;
        let nyquist_safe = sample_rate_hz * 0.45;
        Ok(sanitize_zero(self.max_cutoff_hz.min(nyquist_safe)))
    }

    pub fn evaluate_lpf_coeff(
        &self,
        distance_m: f64,
        sample_rate_hz: f64,
    ) -> Result<f64, DistanceAttenuationError> {
        let cutoff = self.evaluate_air_cutoff_hz(distance_m)?;
        one_pole_lpf_coeff(cutoff, sample_rate_hz)
    }

    pub fn evaluate_profile(
        &self,
        distance_m: f64,
        sample_rate_hz: f64,
    ) -> Result<DistanceAttenuationResult, DistanceAttenuationError> {
        self.validate()?;
        validate_distance(distance_m)?;
        validate_sample_rate(sample_rate_hz)?;
        let norm = self.normalized_distance(distance_m)?;
        let zone = self.classify_zone(distance_m)?;
        let gain_linear = self.evaluate_gain(distance_m)?;
        let gain_db = linear_gain_to_db(gain_linear)?;
        let raw_cutoff = self.evaluate_air_cutoff_hz(distance_m)?;
        let max_safe = self.effective_max_cutoff_for_sample_rate(sample_rate_hz)?;
        let air_cutoff_hz = raw_cutoff.clamp(self.min_cutoff_hz.min(max_safe), max_safe);
        let lpf_alpha = one_pole_lpf_coeff(air_cutoff_hz, sample_rate_hz)?;
        let air_send_wet = sanitize_zero(norm.sqrt().clamp(0.0, 1.0));
        Ok(DistanceAttenuationResult {
            distance_m: sanitize_zero(distance_m),
            normalized_distance: norm,
            zone,
            gain_linear,
            gain_db,
            air_cutoff_hz: sanitize_zero(air_cutoff_hz),
            lpf_alpha,
            air_send_wet,
        })
    }

    pub fn evaluate_curve(
        &self,
        distances_m: &[f64],
        sample_rate_hz: f64,
    ) -> Result<Vec<DistanceAttenuationResult>, DistanceAttenuationError> {
        self.validate()?;
        validate_sample_rate(sample_rate_hz)?;
        let mut results = Vec::with_capacity(distances_m.len());
        for &distance_m in distances_m {
            results.push(self.evaluate_profile(distance_m, sample_rate_hz)?);
        }
        Ok(results)
    }
}

pub fn sanitize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

pub fn linear_gain_to_db(gain: f64) -> Result<f64, DistanceAttenuationError> {
    ensure_finite(gain, "gain")?;
    if gain < 0.0 {
        return Err(DistanceAttenuationError::NegativeLinearGain);
    }
    if gain <= DB_EPSILON {
        return Ok(MIN_DB_FLOOR);
    }
    Ok(sanitize_zero((20.0 * gain.log10()).max(MIN_DB_FLOOR)))
}

pub fn db_to_linear_gain(db: f64) -> Result<f64, DistanceAttenuationError> {
    ensure_finite(db, "db")?;
    if db <= MIN_DB_FLOOR {
        return Ok(0.0);
    }
    Ok(sanitize_zero(10.0_f64.powf(db / 20.0)))
}

pub fn compute_cutoff_from_distance(
    distance_m: f64,
    ref_distance_m: f64,
    max_distance_m: f64,
    min_cutoff_hz: f64,
    max_cutoff_hz: f64,
    air_conditions: AirConditions,
) -> Result<f64, DistanceAttenuationError> {
    validate_distance(distance_m)?;
    ensure_finite(ref_distance_m, "ref_distance_m")?;
    ensure_finite(max_distance_m, "max_distance_m")?;
    ensure_finite(min_cutoff_hz, "min_cutoff_hz")?;
    ensure_finite(max_cutoff_hz, "max_cutoff_hz")?;
    air_conditions.validate()?;
    if ref_distance_m <= 0.0 || ref_distance_m > max_distance_m {
        return Err(DistanceAttenuationError::InvalidReferenceDistance);
    }
    if max_distance_m <= ref_distance_m {
        return Err(DistanceAttenuationError::InvalidMaxDistance);
    }
    if min_cutoff_hz <= 0.0 || min_cutoff_hz > max_cutoff_hz {
        return Err(DistanceAttenuationError::InvalidCutoffRange);
    }
    if distance_m <= ref_distance_m {
        return Ok(sanitize_zero(max_cutoff_hz));
    }
    let ratio = ((distance_m - ref_distance_m) / (max_distance_m - ref_distance_m)).clamp(0.0, 1.0);
    let eff = air_conditions.effective_absorption_coeff();
    let decay = (-eff * ratio * 3.0).exp();
    let log_min = min_cutoff_hz.ln();
    let log_max = max_cutoff_hz.ln();
    let cutoff = (log_min + (log_max - log_min) * decay).exp();
    Ok(sanitize_zero(cutoff.clamp(min_cutoff_hz, max_cutoff_hz)))
}

pub fn one_pole_lpf_coeff(
    cutoff_hz: f64,
    sample_rate_hz: f64,
) -> Result<f64, DistanceAttenuationError> {
    ensure_finite(cutoff_hz, "cutoff_hz")?;
    validate_sample_rate(sample_rate_hz)?;
    if cutoff_hz <= 0.0 {
        return Err(DistanceAttenuationError::InvalidCutoffRange);
    }
    let nyquist_safe = sample_rate_hz * 0.49;
    let clamped = cutoff_hz.min(nyquist_safe);
    let omega = 2.0 * std::f64::consts::PI * clamped / sample_rate_hz;
    let alpha = 1.0 - (-omega).exp();
    Ok(sanitize_zero(alpha.clamp(0.0, 1.0)))
}

pub fn distance_to_propagation_delay_ms(
    distance_m: f64,
    temperature_c: f64,
) -> Result<f64, DistanceAttenuationError> {
    validate_distance(distance_m)?;
    ensure_finite(temperature_c, "temperature_c")?;
    if !(MIN_TEMPERATURE_C..=MAX_TEMPERATURE_C).contains(&temperature_c) {
        return Err(DistanceAttenuationError::InvalidTemperature);
    }
    let speed_of_sound_mps = 331.3 + 0.606 * temperature_c;
    let delay_ms = (distance_m / speed_of_sound_mps) * 1_000.0;
    Ok(sanitize_zero(delay_ms))
}

fn ensure_finite(value: f64, field: &'static str) -> Result<(), DistanceAttenuationError> {
    if !value.is_finite() {
        return Err(DistanceAttenuationError::NonFiniteInput { field });
    }
    Ok(())
}

fn validate_distance(distance_m: f64) -> Result<(), DistanceAttenuationError> {
    ensure_finite(distance_m, "distance_m")?;
    if distance_m < 0.0 {
        return Err(DistanceAttenuationError::NegativeDistance);
    }
    Ok(())
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), DistanceAttenuationError> {
    ensure_finite(sample_rate_hz, "sample_rate_hz")?;
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(DistanceAttenuationError::InvalidSampleRate);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
