use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const REF_TEMP_KELVIN: f64 = 293.15;
const TRIPLE_POINT_KELVIN: f64 = 273.16;
const REF_PRESSURE_KPA: f64 = 101.325;
const ZERO_CELSIUS_KELVIN: f64 = 273.15;
const SPEED_OF_SOUND_REF_MPS: f64 = 343.2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AirAttenError {
    InvalidTemperatureCelsius,
    InvalidRelativeHumidity,
    InvalidStaticPressureKpa,
    InvalidDistanceMeters,
    InvalidReferenceDistance,
    InvalidRolloffFactor,
    InvalidFrequencyHz,
    InvalidBandSet,
    InvalidMaxAttenuationDb,
    InvalidLpfBounds,
    InvalidTargetAttenuationDb,
}

impl fmt::Display for AirAttenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidTemperatureCelsius => "温度必须为有限值且位于 -40.0 至 60.0 摄氏度之间",
            Self::InvalidRelativeHumidity => "相对湿度必须为有限值且位于 1.0% 至 100.0% 之间",
            Self::InvalidStaticPressureKpa => "大气静压必须为有限值且位于 50.0 至 120.0 千帕之间",
            Self::InvalidDistanceMeters => "传播距离必须为非负有限值",
            Self::InvalidReferenceDistance => "参考距离必须为正有限值",
            Self::InvalidRolloffFactor => "衰减滚降系数必须为非负有限值",
            Self::InvalidFrequencyHz => "频率必须为正有限值",
            Self::InvalidBandSet => "频带集合不能为空且所有中心频率必须大于零",
            Self::InvalidMaxAttenuationDb => "最大空气吸声衰减上限必须为正有限值",
            Self::InvalidLpfBounds => "低通截止频率边界必须为正有限值且下限不大于上限",
            Self::InvalidTargetAttenuationDb => "目标吸声衰减量必须为非负有限值",
        };
        f.write_str(msg)
    }
}

impl Error for AirAttenError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DistanceLaw {
    InverseDistance,
    InverseDistanceClamped,
    ExponentialRolloff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AtmospherePreset {
    StandardStudio,
    DryDesert,
    HumidTropical,
    ColdWinter,
    HighAltitude,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AtmosphereParams {
    pub temperature_c: f64,
    pub relative_humidity_pct: f64,
    pub pressure_kpa: f64,
}

impl AtmosphereParams {
    pub fn from_preset(preset: AtmospherePreset) -> Self {
        match preset {
            AtmospherePreset::StandardStudio => Self {
                temperature_c: 20.0,
                relative_humidity_pct: 50.0,
                pressure_kpa: 101.325,
            },
            AtmospherePreset::DryDesert => Self {
                temperature_c: 35.0,
                relative_humidity_pct: 15.0,
                pressure_kpa: 101.325,
            },
            AtmospherePreset::HumidTropical => Self {
                temperature_c: 30.0,
                relative_humidity_pct: 85.0,
                pressure_kpa: 101.325,
            },
            AtmospherePreset::ColdWinter => Self {
                temperature_c: -5.0,
                relative_humidity_pct: 40.0,
                pressure_kpa: 101.325,
            },
            AtmospherePreset::HighAltitude => Self {
                temperature_c: 10.0,
                relative_humidity_pct: 30.0,
                pressure_kpa: 75.0,
            },
        }
    }

    pub fn validate(&self) -> Result<(), AirAttenError> {
        if !self.temperature_c.is_finite()
            || self.temperature_c < -40.0
            || self.temperature_c > 60.0
        {
            return Err(AirAttenError::InvalidTemperatureCelsius);
        }
        if !self.relative_humidity_pct.is_finite()
            || self.relative_humidity_pct < 1.0
            || self.relative_humidity_pct > 100.0
        {
            return Err(AirAttenError::InvalidRelativeHumidity);
        }
        if !self.pressure_kpa.is_finite() || self.pressure_kpa < 50.0 || self.pressure_kpa > 120.0 {
            return Err(AirAttenError::InvalidStaticPressureKpa);
        }
        Ok(())
    }

    pub fn speed_of_sound_mps(&self) -> Result<f64, AirAttenError> {
        self.validate()?;
        let t_k = self.temperature_c + ZERO_CELSIUS_KELVIN;
        Ok(SPEED_OF_SOUND_REF_MPS * (t_k / REF_TEMP_KELVIN).sqrt())
    }

    pub fn saturation_vapor_pressure_ratio(&self) -> Result<f64, AirAttenError> {
        self.validate()?;
        let t_k = self.temperature_c + ZERO_CELSIUS_KELVIN;
        let c = -6.8346 * (TRIPLE_POINT_KELVIN / t_k).powf(1.261) + 4.6151;
        Ok(10.0_f64.powf(c))
    }

    pub fn molar_concentration_water_vapor_pct(&self) -> Result<f64, AirAttenError> {
        let psat_ratio = self.saturation_vapor_pressure_ratio()?;
        let p_ratio = self.pressure_kpa / REF_PRESSURE_KPA;
        Ok(self.relative_humidity_pct * psat_ratio / p_ratio)
    }

    pub fn oxygen_relaxation_freq_hz(&self) -> Result<f64, AirAttenError> {
        let h = self.molar_concentration_water_vapor_pct()?;
        let p_ratio = self.pressure_kpa / REF_PRESSURE_KPA;
        let f_ro = p_ratio * (24.0 + 4.04e4 * h * ((0.02 + h) / (0.391 + h)));
        Ok(f_ro)
    }

    pub fn nitrogen_relaxation_freq_hz(&self) -> Result<f64, AirAttenError> {
        let h = self.molar_concentration_water_vapor_pct()?;
        let p_ratio = self.pressure_kpa / REF_PRESSURE_KPA;
        let t_k = self.temperature_c + ZERO_CELSIUS_KELVIN;
        let t_ratio = t_k / REF_TEMP_KELVIN;
        let exponent = -4.170 * (t_ratio.powf(-1.0 / 3.0) - 1.0);
        let f_rn = p_ratio * t_ratio.powf(-0.5) * (9.0 + 280.0 * h * exponent.exp());
        Ok(f_rn)
    }

    pub fn absorption_coeff_db_per_m(&self, frequency_hz: f64) -> Result<f64, AirAttenError> {
        self.validate()?;
        if !frequency_hz.is_finite() || frequency_hz <= 0.0 {
            return Err(AirAttenError::InvalidFrequencyHz);
        }
        let t_k = self.temperature_c + ZERO_CELSIUS_KELVIN;
        let t_ratio = t_k / REF_TEMP_KELVIN;
        let p_ratio = self.pressure_kpa / REF_PRESSURE_KPA;
        let f_ro = self.oxygen_relaxation_freq_hz()?;
        let f_rn = self.nitrogen_relaxation_freq_hz()?;
        let f2 = frequency_hz * frequency_hz;
        let classical = 1.84e-11 * (1.0 / p_ratio) * t_ratio.sqrt();
        let oxygen = 0.01275 * (-2239.1 / t_k).exp() / (f_ro + f2 / f_ro);
        let nitrogen = 0.1068 * (-3352.0 / t_k).exp() / (f_rn + f2 / f_rn);
        let alpha = 8.686 * f2 * (classical + t_ratio.powf(-2.5) * (oxygen + nitrogen));
        Ok(alpha.max(0.0))
    }

    pub fn band_absorption_table(
        &self,
        bands_hz: &BTreeSet<u32>,
    ) -> Result<BTreeMap<u32, f64>, AirAttenError> {
        self.validate()?;
        if bands_hz.is_empty() || bands_hz.iter().any(|&hz| hz == 0) {
            return Err(AirAttenError::InvalidBandSet);
        }
        let mut table = BTreeMap::new();
        for &hz in bands_hz {
            let alpha = self.absorption_coeff_db_per_m(f64::from(hz))?;
            table.insert(hz, alpha);
        }
        Ok(table)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DistanceAttenConfig {
    pub ref_distance_m: f64,
    pub max_distance_m: f64,
    pub rolloff_factor: f64,
    pub law: DistanceLaw,
    pub max_air_atten_db: f64,
    pub lpf_min_hz: f64,
    pub lpf_max_hz: f64,
    pub lpf_ref_freq_hz: f64,
    pub target_lpf_atten_db: f64,
}

impl DistanceAttenConfig {
    pub fn standard() -> Self {
        Self {
            ref_distance_m: 1.0,
            max_distance_m: 200.0,
            rolloff_factor: 1.0,
            law: DistanceLaw::InverseDistanceClamped,
            max_air_atten_db: 48.0,
            lpf_min_hz: 400.0,
            lpf_max_hz: 20_000.0,
            lpf_ref_freq_hz: 8_000.0,
            target_lpf_atten_db: 3.0,
        }
    }

    pub fn validate(&self) -> Result<(), AirAttenError> {
        if !self.ref_distance_m.is_finite() || self.ref_distance_m <= 0.0 {
            return Err(AirAttenError::InvalidReferenceDistance);
        }
        if !self.max_distance_m.is_finite() || self.max_distance_m < self.ref_distance_m {
            return Err(AirAttenError::InvalidDistanceMeters);
        }
        if !self.rolloff_factor.is_finite() || self.rolloff_factor < 0.0 {
            return Err(AirAttenError::InvalidRolloffFactor);
        }
        if !self.max_air_atten_db.is_finite() || self.max_air_atten_db <= 0.0 {
            return Err(AirAttenError::InvalidMaxAttenuationDb);
        }
        if !self.lpf_min_hz.is_finite()
            || !self.lpf_max_hz.is_finite()
            || self.lpf_min_hz <= 0.0
            || self.lpf_max_hz < self.lpf_min_hz
        {
            return Err(AirAttenError::InvalidLpfBounds);
        }
        if !self.lpf_ref_freq_hz.is_finite() || self.lpf_ref_freq_hz <= 0.0 {
            return Err(AirAttenError::InvalidFrequencyHz);
        }
        if !self.target_lpf_atten_db.is_finite() || self.target_lpf_atten_db < 0.0 {
            return Err(AirAttenError::InvalidTargetAttenuationDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpatialAttenResult {
    pub distance_m: f64,
    pub effective_distance_m: f64,
    pub distance_gain_linear: f64,
    pub distance_atten_db: f64,
    pub air_atten_ref_db: f64,
    pub propagation_delay_ms: f64,
    pub lpf_cutoff_hz: f64,
    pub combined_gain_at_ref_linear: f64,
    pub band_air_atten_db: BTreeMap<u32, f64>,
}

pub fn standard_octave_bands_hz() -> BTreeSet<u32> {
    let mut set = BTreeSet::new();
    for hz in [125_u32, 250, 500, 1000, 2000, 4000, 8000, 16_000] {
        set.insert(hz);
    }
    set
}

pub fn compute_distance_gain(
    distance_m: f64,
    cfg: &DistanceAttenConfig,
) -> Result<(f64, f64, f64), AirAttenError> {
    cfg.validate()?;
    if !distance_m.is_finite() || distance_m < 0.0 {
        return Err(AirAttenError::InvalidDistanceMeters);
    }
    let effective = match cfg.law {
        DistanceLaw::InverseDistance | DistanceLaw::ExponentialRolloff => {
            distance_m.max(cfg.ref_distance_m)
        }
        DistanceLaw::InverseDistanceClamped => {
            distance_m.clamp(cfg.ref_distance_m, cfg.max_distance_m)
        }
    };
    let gain = match cfg.law {
        DistanceLaw::InverseDistance | DistanceLaw::InverseDistanceClamped => {
            cfg.ref_distance_m
                / (cfg.ref_distance_m + cfg.rolloff_factor * (effective - cfg.ref_distance_m))
        }
        DistanceLaw::ExponentialRolloff => {
            (effective / cfg.ref_distance_m).powf(-cfg.rolloff_factor)
        }
    };
    let clamped_gain = gain.clamp(0.0, 1.0);
    let atten_db = if clamped_gain > 0.0 {
        -20.0 * clamped_gain.log10()
    } else {
        cfg.max_air_atten_db
    };
    Ok((effective, clamped_gain, atten_db.max(0.0)))
}

pub fn solve_lpf_cutoff_for_target_atten(
    atmosphere: &AtmosphereParams,
    distance_m: f64,
    target_atten_db: f64,
    min_hz: f64,
    max_hz: f64,
) -> Result<f64, AirAttenError> {
    atmosphere.validate()?;
    if !distance_m.is_finite() || distance_m < 0.0 {
        return Err(AirAttenError::InvalidDistanceMeters);
    }
    if !target_atten_db.is_finite() || target_atten_db < 0.0 {
        return Err(AirAttenError::InvalidTargetAttenuationDb);
    }
    if !min_hz.is_finite() || !max_hz.is_finite() || min_hz <= 0.0 || max_hz < min_hz {
        return Err(AirAttenError::InvalidLpfBounds);
    }
    if distance_m == 0.0 || target_atten_db == 0.0 {
        return Ok(max_hz);
    }
    let atten_at_min = atmosphere.absorption_coeff_db_per_m(min_hz)? * distance_m;
    if atten_at_min >= target_atten_db {
        return Ok(min_hz);
    }
    let atten_at_max = atmosphere.absorption_coeff_db_per_m(max_hz)? * distance_m;
    if atten_at_max <= target_atten_db {
        return Ok(max_hz);
    }
    let mut lo = min_hz.ln();
    let mut hi = max_hz.ln();
    for _ in 0..48 {
        let mid = 0.5 * (lo + hi);
        let mid_hz = mid.exp();
        let atten = atmosphere.absorption_coeff_db_per_m(mid_hz)? * distance_m;
        if atten < target_atten_db {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Ok((0.5 * (lo + hi)).exp().clamp(min_hz, max_hz))
}

pub fn evaluate_spatial_attenuation(
    atmosphere: &AtmosphereParams,
    distance_m: f64,
    cfg: &DistanceAttenConfig,
    bands_hz: &BTreeSet<u32>,
) -> Result<SpatialAttenResult, AirAttenError> {
    atmosphere.validate()?;
    cfg.validate()?;
    let (effective_distance_m, distance_gain_linear, distance_atten_db) =
        compute_distance_gain(distance_m, cfg)?;
    let coeffs = atmosphere.band_absorption_table(bands_hz)?;
    let mut band_air_atten_db = BTreeMap::new();
    for (hz, alpha) in coeffs {
        let raw_db = alpha * effective_distance_m;
        band_air_atten_db.insert(hz, raw_db.clamp(0.0, cfg.max_air_atten_db));
    }
    let ref_alpha = atmosphere.absorption_coeff_db_per_m(cfg.lpf_ref_freq_hz)?;
    let air_atten_ref_db = (ref_alpha * effective_distance_m).clamp(0.0, cfg.max_air_atten_db);
    let speed_mps = atmosphere.speed_of_sound_mps()?;
    let propagation_delay_ms = (distance_m / speed_mps) * 1000.0;
    let lpf_cutoff_hz = solve_lpf_cutoff_for_target_atten(
        atmosphere,
        effective_distance_m,
        cfg.target_lpf_atten_db,
        cfg.lpf_min_hz,
        cfg.lpf_max_hz,
    )?;
    let air_gain_ref = 10.0_f64.powf(-air_atten_ref_db / 20.0);
    let combined_gain_at_ref_linear = (distance_gain_linear * air_gain_ref).clamp(0.0, 1.0);
    Ok(SpatialAttenResult {
        distance_m,
        effective_distance_m,
        distance_gain_linear,
        distance_atten_db,
        air_atten_ref_db,
        propagation_delay_ms,
        lpf_cutoff_hz,
        combined_gain_at_ref_linear,
        band_air_atten_db,
    })
}

#[cfg(test)]
mod tests;
