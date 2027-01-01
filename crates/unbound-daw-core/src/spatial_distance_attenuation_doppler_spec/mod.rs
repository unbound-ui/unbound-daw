use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum SpatialAttenuationError {
    NonFiniteParameter {
        field: &'static str,
    },
    InvalidDistanceRange {
        ref_distance: f64,
        max_distance: f64,
    },
    NegativeRolloffFactor {
        rolloff_factor: f64,
    },
    InvalidGainRange {
        min_gain: f64,
        max_gain: f64,
    },
    NegativeDistance {
        distance_meters: f64,
    },
    TemperatureOutOfRange {
        temperature_celsius: f64,
    },
    HumidityOutOfRange {
        relative_humidity_percent: f64,
    },
    PressureOutOfRange {
        pressure_kpa: f64,
    },
    InvalidFrequency {
        frequency_hz: f64,
    },
    InvalidCutoffRange {
        min_cutoff_hz: f64,
        max_cutoff_hz: f64,
    },
    InvalidSpeedOfSound {
        speed_of_sound_mps: f64,
    },
    NegativeDopplerFactor {
        doppler_factor: f64,
    },
    InvalidMachLimit {
        max_mach_ratio: f64,
    },
    InvalidPitchRatioRange {
        min_ratio: f64,
        max_ratio: f64,
    },
    InvalidSampleRate {
        sample_rate_hz: f64,
    },
    InvalidMaxDelay {
        max_delay_seconds: f64,
    },
    InvalidSlewRate {
        max_slew_samples_per_sample: f64,
    },
    ZeroBlockFrames,
    EmptyDiagnosticBands,
}

impl fmt::Display for SpatialAttenuationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteParameter { field } => {
                write!(f, "参数「{field}」必须为有限实数")
            }
            Self::InvalidDistanceRange {
                ref_distance,
                max_distance,
            } => {
                write!(
                    f,
                    "距离范围无效：参考距离 {ref_distance} 必须大于 0，且最大距离 {max_distance} 不能小于参考距离"
                )
            }
            Self::NegativeRolloffFactor { rolloff_factor } => {
                write!(f, "滚降系数不能为负数，当前值为 {rolloff_factor}")
            }
            Self::InvalidGainRange { min_gain, max_gain } => {
                write!(
                    f,
                    "增益范围无效：最小增益 {min_gain} 与最大增益 {max_gain} 需满足 0 <= 最小增益 <= 最大增益"
                )
            }
            Self::NegativeDistance { distance_meters } => {
                write!(f, "传播距离不能为负数，当前值为 {distance_meters} 米")
            }
            Self::TemperatureOutOfRange {
                temperature_celsius,
            } => {
                write!(
                    f,
                    "环境温度超出支持范围 [-40, 60] 摄氏度，当前值为 {temperature_celsius}"
                )
            }
            Self::HumidityOutOfRange {
                relative_humidity_percent,
            } => {
                write!(
                    f,
                    "相对湿度超出支持范围 [0, 100]%，当前值为 {relative_humidity_percent}"
                )
            }
            Self::PressureOutOfRange { pressure_kpa } => {
                write!(
                    f,
                    "大气压强超出支持范围 [50, 120] 千帕，当前值为 {pressure_kpa}"
                )
            }
            Self::InvalidFrequency { frequency_hz } => {
                write!(f, "频率必须为大于 0 的有限值，当前值为 {frequency_hz} 赫兹")
            }
            Self::InvalidCutoffRange {
                min_cutoff_hz,
                max_cutoff_hz,
            } => {
                write!(
                    f,
                    "截止频率范围无效：下限 {min_cutoff_hz} 赫兹需大于 0 且小于上限 {max_cutoff_hz} 赫兹"
                )
            }
            Self::InvalidSpeedOfSound { speed_of_sound_mps } => {
                write!(
                    f,
                    "声速必须为大于 0 的有限值，当前值为 {speed_of_sound_mps} 米每秒"
                )
            }
            Self::NegativeDopplerFactor { doppler_factor } => {
                write!(f, "多普勒系数不能为负数，当前值为 {doppler_factor}")
            }
            Self::InvalidMachLimit { max_mach_ratio } => {
                write!(
                    f,
                    "马赫数上限必须在 (0, 0.999] 区间内，当前值为 {max_mach_ratio}"
                )
            }
            Self::InvalidPitchRatioRange {
                min_ratio,
                max_ratio,
            } => {
                write!(
                    f,
                    "变调比率范围无效：最小值 {min_ratio} 需大于 0 且不大于最大值 {max_ratio}"
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率必须为大于 0 的有限值，当前值为 {sample_rate_hz} 赫兹"
                )
            }
            Self::InvalidMaxDelay { max_delay_seconds } => {
                write!(
                    f,
                    "最大传播延迟必须为大于 0 的有限值，当前值为 {max_delay_seconds} 秒"
                )
            }
            Self::InvalidSlewRate {
                max_slew_samples_per_sample,
            } => {
                write!(
                    f,
                    "延迟斜率上限必须在 (0, 1) 区间内，当前值为 {max_slew_samples_per_sample}"
                )
            }
            Self::ZeroBlockFrames => write!(f, "处理块采样帧数必须大于 0"),
            Self::EmptyDiagnosticBands => write!(f, "诊断频点集合不能为空"),
        }
    }
}

impl Error for SpatialAttenuationError {}

fn require_finite(value: f64, field: &'static str) -> Result<f64, SpatialAttenuationError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(SpatialAttenuationError::NonFiniteParameter { field })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, SpatialAttenuationError> {
        let _ = require_finite(x, "x")?;
        let _ = require_finite(y, "y")?;
        let _ = require_finite(z, "z")?;
        Ok(Self { x, y, z })
    }

    pub fn zero() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }

    pub fn validate(&self, field: &'static str) -> Result<(), SpatialAttenuationError> {
        if self.x.is_finite() && self.y.is_finite() && self.z.is_finite() {
            Ok(())
        } else {
            Err(SpatialAttenuationError::NonFiniteParameter { field })
        }
    }

    pub fn sub(self, other: Self) -> Self {
        Self {
            x: self.x - other.x,
            y: self.y - other.y,
            z: self.z - other.z,
        }
    }

    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn norm(self) -> f64 {
        self.dot(self).sqrt()
    }

    pub fn distance_to(self, other: Self) -> f64 {
        self.sub(other).norm()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DistanceAttenuationModel {
    InverseDistance,
    InverseDistanceClamped,
    LinearDistanceClamped,
    ExponentialDistanceClamped,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DistanceAttenuationConfig {
    pub model: DistanceAttenuationModel,
    pub ref_distance_meters: f64,
    pub max_distance_meters: f64,
    pub rolloff_factor: f64,
    pub min_gain: f64,
    pub max_gain: f64,
}

impl Default for DistanceAttenuationConfig {
    fn default() -> Self {
        Self {
            model: DistanceAttenuationModel::InverseDistanceClamped,
            ref_distance_meters: 1.0,
            max_distance_meters: 100.0,
            rolloff_factor: 1.0,
            min_gain: 0.0,
            max_gain: 1.0,
        }
    }
}

impl DistanceAttenuationConfig {
    pub fn validate(&self) -> Result<(), SpatialAttenuationError> {
        let ref_d = require_finite(self.ref_distance_meters, "ref_distance_meters")?;
        let max_d = require_finite(self.max_distance_meters, "max_distance_meters")?;
        let rolloff = require_finite(self.rolloff_factor, "rolloff_factor")?;
        let min_g = require_finite(self.min_gain, "min_gain")?;
        let max_g = require_finite(self.max_gain, "max_gain")?;

        if ref_d <= 0.0 || max_d < ref_d {
            return Err(SpatialAttenuationError::InvalidDistanceRange {
                ref_distance: ref_d,
                max_distance: max_d,
            });
        }
        if rolloff < 0.0 {
            return Err(SpatialAttenuationError::NegativeRolloffFactor {
                rolloff_factor: rolloff,
            });
        }
        if min_g < 0.0 || max_g < min_g {
            return Err(SpatialAttenuationError::InvalidGainRange {
                min_gain: min_g,
                max_gain: max_g,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DistanceAttenuationResult {
    pub effective_distance_meters: f64,
    pub linear_gain: f64,
    pub gain_db: f64,
    pub clamped_by_gain_bounds: bool,
}

fn gain_to_db_floored(linear_gain: f64) -> f64 {
    if linear_gain <= 1e-6 {
        -120.0
    } else {
        20.0 * linear_gain.log10()
    }
}

pub fn evaluate_distance_attenuation(
    config: &DistanceAttenuationConfig,
    distance_meters: f64,
) -> Result<DistanceAttenuationResult, SpatialAttenuationError> {
    config.validate()?;
    let dist = require_finite(distance_meters, "distance_meters")?;
    if dist < 0.0 {
        return Err(SpatialAttenuationError::NegativeDistance {
            distance_meters: dist,
        });
    }

    let ref_d = config.ref_distance_meters;
    let max_d = config.max_distance_meters;
    let rolloff = config.rolloff_factor;

    let (effective_d, raw_gain) = match config.model {
        DistanceAttenuationModel::InverseDistance => {
            let eff = dist.max(ref_d);
            let denom = ref_d + rolloff * (eff - ref_d);
            (eff, ref_d / denom)
        }
        DistanceAttenuationModel::InverseDistanceClamped => {
            let eff = dist.clamp(ref_d, max_d);
            let denom = ref_d + rolloff * (eff - ref_d);
            (eff, ref_d / denom)
        }
        DistanceAttenuationModel::LinearDistanceClamped => {
            let eff = dist.clamp(ref_d, max_d);
            let gain = if (max_d - ref_d).abs() <= 1e-12 {
                1.0
            } else {
                (1.0 - rolloff * (eff - ref_d) / (max_d - ref_d)).clamp(0.0, 1.0)
            };
            (eff, gain)
        }
        DistanceAttenuationModel::ExponentialDistanceClamped => {
            let eff = dist.clamp(ref_d, max_d);
            let gain = (eff / ref_d).powf(-rolloff);
            (eff, gain)
        }
    };

    let clamped_gain = raw_gain.clamp(config.min_gain, config.max_gain);
    let clamped_by_gain_bounds = (clamped_gain - raw_gain).abs() > 1e-12;

    Ok(DistanceAttenuationResult {
        effective_distance_meters: effective_d,
        linear_gain: clamped_gain,
        gain_db: gain_to_db_floored(clamped_gain),
        clamped_by_gain_bounds,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirAbsorptionConfig {
    pub temperature_celsius: f64,
    pub relative_humidity_percent: f64,
    pub atmospheric_pressure_kpa: f64,
    pub min_cutoff_hz: f64,
    pub max_cutoff_hz: f64,
}

impl Default for AirAbsorptionConfig {
    fn default() -> Self {
        Self {
            temperature_celsius: 20.0,
            relative_humidity_percent: 50.0,
            atmospheric_pressure_kpa: 101.325,
            min_cutoff_hz: 20.0,
            max_cutoff_hz: 24_000.0,
        }
    }
}

impl AirAbsorptionConfig {
    pub fn validate(&self) -> Result<(), SpatialAttenuationError> {
        let temp = require_finite(self.temperature_celsius, "temperature_celsius")?;
        let rh = require_finite(self.relative_humidity_percent, "relative_humidity_percent")?;
        let pressure = require_finite(self.atmospheric_pressure_kpa, "atmospheric_pressure_kpa")?;
        let min_c = require_finite(self.min_cutoff_hz, "min_cutoff_hz")?;
        let max_c = require_finite(self.max_cutoff_hz, "max_cutoff_hz")?;

        if !(-40.0..=60.0).contains(&temp) {
            return Err(SpatialAttenuationError::TemperatureOutOfRange {
                temperature_celsius: temp,
            });
        }
        if !(0.0..=100.0).contains(&rh) {
            return Err(SpatialAttenuationError::HumidityOutOfRange {
                relative_humidity_percent: rh,
            });
        }
        if !(50.0..=120.0).contains(&pressure) {
            return Err(SpatialAttenuationError::PressureOutOfRange {
                pressure_kpa: pressure,
            });
        }
        if min_c <= 0.0 || max_c <= min_c {
            return Err(SpatialAttenuationError::InvalidCutoffRange {
                min_cutoff_hz: min_c,
                max_cutoff_hz: max_c,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AirAbsorptionEstimate {
    pub speed_of_sound_mps: f64,
    pub oxygen_relaxation_hz: f64,
    pub nitrogen_relaxation_hz: f64,
    pub cutoff_3db_hz: f64,
    pub high_shelf_slope_db_per_octave: f64,
    pub band_attenuation_db: BTreeMap<u32, f64>,
}

pub fn default_diagnostic_bands_hz() -> BTreeSet<u32> {
    let mut bands = BTreeSet::new();
    for hz in [500_u32, 1_000, 2_000, 4_000, 8_000, 16_000] {
        bands.insert(hz);
    }
    bands
}

pub fn speed_of_sound_from_temperature(
    temperature_celsius: f64,
) -> Result<f64, SpatialAttenuationError> {
    let temp = require_finite(temperature_celsius, "temperature_celsius")?;
    if !(-40.0..=60.0).contains(&temp) {
        return Err(SpatialAttenuationError::TemperatureOutOfRange {
            temperature_celsius: temp,
        });
    }
    Ok(331.3 * (1.0 + temp / 273.15).sqrt())
}

struct Iso9613Atmosphere {
    t_kelvin: f64,
    t_ratio: f64,
    p_ratio: f64,
    f_ro: f64,
    f_rn: f64,
}

impl Iso9613Atmosphere {
    fn from_config(config: &AirAbsorptionConfig) -> Self {
        let t_kelvin = config.temperature_celsius + 273.15;
        let t_0 = 293.15;
        let t_01 = 273.16;
        let p_r = 101.325;
        let p_ratio = config.atmospheric_pressure_kpa / p_r;
        let t_ratio = t_kelvin / t_0;

        let c_sat = -6.8346 * (t_01 / t_kelvin).powf(1.261) + 4.6151;
        let p_sat_ratio = 10.0_f64.powf(c_sat);
        let h = config.relative_humidity_percent * p_sat_ratio / p_ratio;

        let f_ro = p_ratio * (24.0 + 4.04e4 * h * (0.02 + h) / (0.391 + h));
        let f_rn = p_ratio
            * t_ratio.powf(-0.5)
            * (9.0 + 280.0 * h * (-4.170 * (t_ratio.powf(-1.0 / 3.0) - 1.0)).exp());

        Self {
            t_kelvin,
            t_ratio,
            p_ratio,
            f_ro,
            f_rn,
        }
    }

    fn alpha_db_per_meter(&self, frequency_hz: f64) -> f64 {
        let f2 = frequency_hz * frequency_hz;
        let classical = 1.84e-11 * (1.0 / self.p_ratio) * self.t_ratio.sqrt();
        let o2_term = 0.01275 * (-2239.1 / self.t_kelvin).exp() / (self.f_ro + f2 / self.f_ro);
        let n2_term = 0.1068 * (-3352.0 / self.t_kelvin).exp() / (self.f_rn + f2 / self.f_rn);
        8.686 * f2 * (classical + self.t_ratio.powf(-2.5) * (o2_term + n2_term))
    }
}

pub fn iso9613_attenuation_db_per_meter(
    config: &AirAbsorptionConfig,
    frequency_hz: f64,
) -> Result<f64, SpatialAttenuationError> {
    config.validate()?;
    let freq = require_finite(frequency_hz, "frequency_hz")?;
    if freq <= 0.0 {
        return Err(SpatialAttenuationError::InvalidFrequency { frequency_hz: freq });
    }
    let atm = Iso9613Atmosphere::from_config(config);
    Ok(atm.alpha_db_per_meter(freq))
}

pub fn estimate_air_absorption(
    config: &AirAbsorptionConfig,
    distance_meters: f64,
    diagnostic_bands_hz: &BTreeSet<u32>,
) -> Result<AirAbsorptionEstimate, SpatialAttenuationError> {
    config.validate()?;
    let dist = require_finite(distance_meters, "distance_meters")?;
    if dist < 0.0 {
        return Err(SpatialAttenuationError::NegativeDistance {
            distance_meters: dist,
        });
    }
    if diagnostic_bands_hz.is_empty() {
        return Err(SpatialAttenuationError::EmptyDiagnosticBands);
    }

    let atm = Iso9613Atmosphere::from_config(config);
    let speed = speed_of_sound_from_temperature(config.temperature_celsius)?;

    let mut band_attenuation_db = BTreeMap::new();
    for &hz in diagnostic_bands_hz {
        if hz == 0 {
            return Err(SpatialAttenuationError::InvalidFrequency { frequency_hz: 0.0 });
        }
        let atten = atm.alpha_db_per_meter(f64::from(hz)) * dist;
        band_attenuation_db.insert(hz, atten);
    }

    let target_db = 3.0;
    let cutoff_3db_hz = if dist <= 1e-12 {
        config.max_cutoff_hz
    } else if atm.alpha_db_per_meter(config.min_cutoff_hz) * dist >= target_db {
        config.min_cutoff_hz
    } else if atm.alpha_db_per_meter(config.max_cutoff_hz) * dist <= target_db {
        config.max_cutoff_hz
    } else {
        let mut lo = config.min_cutoff_hz;
        let mut hi = config.max_cutoff_hz;
        for _ in 0..48 {
            let mid = 0.5 * (lo + hi);
            if atm.alpha_db_per_meter(mid) * dist >= target_db {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        0.5 * (lo + hi)
    };

    let slope_anchor_lo = (cutoff_3db_hz * 0.5).max(config.min_cutoff_hz);
    let slope_anchor_hi = (slope_anchor_lo * 2.0).min(config.max_cutoff_hz);
    let octaves = (slope_anchor_hi / slope_anchor_lo).log2();
    let high_shelf_slope_db_per_octave = if octaves <= 1e-12 || dist <= 1e-12 {
        0.0
    } else {
        let db_lo = atm.alpha_db_per_meter(slope_anchor_lo) * dist;
        let db_hi = atm.alpha_db_per_meter(slope_anchor_hi) * dist;
        (db_hi - db_lo) / octaves
    };

    Ok(AirAbsorptionEstimate {
        speed_of_sound_mps: speed,
        oxygen_relaxation_hz: atm.f_ro,
        nitrogen_relaxation_hz: atm.f_rn,
        cutoff_3db_hz,
        high_shelf_slope_db_per_octave,
        band_attenuation_db,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialKinematics {
    pub source_position: Vec3,
    pub source_velocity: Vec3,
    pub listener_position: Vec3,
    pub listener_velocity: Vec3,
}

impl SpatialKinematics {
    pub fn validate(&self) -> Result<(), SpatialAttenuationError> {
        self.source_position.validate("source_position")?;
        self.source_velocity.validate("source_velocity")?;
        self.listener_position.validate("listener_position")?;
        self.listener_velocity.validate("listener_velocity")?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DopplerConfig {
    pub speed_of_sound_mps: f64,
    pub doppler_factor: f64,
    pub max_mach_ratio: f64,
    pub min_pitch_ratio: f64,
    pub max_pitch_ratio: f64,
}

impl Default for DopplerConfig {
    fn default() -> Self {
        Self {
            speed_of_sound_mps: 343.2,
            doppler_factor: 1.0,
            max_mach_ratio: 0.95,
            min_pitch_ratio: 0.25,
            max_pitch_ratio: 4.0,
        }
    }
}

impl DopplerConfig {
    pub fn validate(&self) -> Result<(), SpatialAttenuationError> {
        let c = require_finite(self.speed_of_sound_mps, "speed_of_sound_mps")?;
        let factor = require_finite(self.doppler_factor, "doppler_factor")?;
        let max_mach = require_finite(self.max_mach_ratio, "max_mach_ratio")?;
        let min_r = require_finite(self.min_pitch_ratio, "min_pitch_ratio")?;
        let max_r = require_finite(self.max_pitch_ratio, "max_pitch_ratio")?;

        if c <= 0.0 {
            return Err(SpatialAttenuationError::InvalidSpeedOfSound {
                speed_of_sound_mps: c,
            });
        }
        if factor < 0.0 {
            return Err(SpatialAttenuationError::NegativeDopplerFactor {
                doppler_factor: factor,
            });
        }
        if max_mach <= 0.0 || max_mach > 0.999 {
            return Err(SpatialAttenuationError::InvalidMachLimit {
                max_mach_ratio: max_mach,
            });
        }
        if min_r <= 0.0 || max_r < min_r {
            return Err(SpatialAttenuationError::InvalidPitchRatioRange {
                min_ratio: min_r,
                max_ratio: max_r,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DopplerEvaluation {
    pub distance_meters: f64,
    pub source_radial_velocity_mps: f64,
    pub listener_radial_velocity_mps: f64,
    pub relative_closing_speed_mps: f64,
    pub raw_pitch_ratio: f64,
    pub pitch_ratio: f64,
    pub semitone_shift: f64,
    pub mach_singularity_clamped: bool,
    pub pitch_ratio_clamped: bool,
}

pub fn evaluate_doppler(
    kinematics: &SpatialKinematics,
    config: &DopplerConfig,
) -> Result<DopplerEvaluation, SpatialAttenuationError> {
    kinematics.validate()?;
    config.validate()?;

    let delta = kinematics.source_position.sub(kinematics.listener_position);
    let distance = delta.norm();

    if distance <= 1e-9 {
        let clamped = 1.0_f64.clamp(config.min_pitch_ratio, config.max_pitch_ratio);
        return Ok(DopplerEvaluation {
            distance_meters: 0.0,
            source_radial_velocity_mps: 0.0,
            listener_radial_velocity_mps: 0.0,
            relative_closing_speed_mps: 0.0,
            raw_pitch_ratio: 1.0,
            pitch_ratio: clamped,
            semitone_shift: 12.0 * clamped.log2(),
            mach_singularity_clamped: false,
            pitch_ratio_clamped: (clamped - 1.0).abs() > 1e-12,
        });
    }

    let unit_dir = Vec3 {
        x: delta.x / distance,
        y: delta.y / distance,
        z: delta.z / distance,
    };

    let v_source_radial = kinematics.source_velocity.dot(unit_dir);
    let v_listener_radial = kinematics.listener_velocity.dot(unit_dir);
    let relative_closing_speed = v_listener_radial - v_source_radial;

    let c = config.speed_of_sound_mps;
    let max_eff_speed = c * config.max_mach_ratio;
    let raw_vs = config.doppler_factor * v_source_radial;
    let raw_vl = config.doppler_factor * v_listener_radial;

    let clamped_vs = raw_vs.clamp(-max_eff_speed, max_eff_speed);
    let clamped_vl = raw_vl.clamp(-max_eff_speed, max_eff_speed);
    let mach_singularity_clamped =
        (clamped_vs - raw_vs).abs() > 1e-12 || (clamped_vl - raw_vl).abs() > 1e-12;

    let raw_pitch_ratio = (c + clamped_vl) / (c + clamped_vs);
    let pitch_ratio = raw_pitch_ratio.clamp(config.min_pitch_ratio, config.max_pitch_ratio);
    let pitch_ratio_clamped = (pitch_ratio - raw_pitch_ratio).abs() > 1e-12;

    Ok(DopplerEvaluation {
        distance_meters: distance,
        source_radial_velocity_mps: v_source_radial,
        listener_radial_velocity_mps: v_listener_radial,
        relative_closing_speed_mps: relative_closing_speed,
        raw_pitch_ratio,
        pitch_ratio,
        semitone_shift: 12.0 * pitch_ratio.log2(),
        mach_singularity_clamped,
        pitch_ratio_clamped,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PropagationDelayConfig {
    pub sample_rate_hz: f64,
    pub speed_of_sound_mps: f64,
    pub max_delay_seconds: f64,
    pub max_slew_samples_per_sample: f64,
}

impl Default for PropagationDelayConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            speed_of_sound_mps: 343.2,
            max_delay_seconds: 2.0,
            max_slew_samples_per_sample: 0.05,
        }
    }
}

impl PropagationDelayConfig {
    pub fn validate(&self) -> Result<(), SpatialAttenuationError> {
        let sr = require_finite(self.sample_rate_hz, "sample_rate_hz")?;
        let c = require_finite(self.speed_of_sound_mps, "speed_of_sound_mps")?;
        let max_d = require_finite(self.max_delay_seconds, "max_delay_seconds")?;
        let slew = require_finite(
            self.max_slew_samples_per_sample,
            "max_slew_samples_per_sample",
        )?;

        if sr <= 0.0 {
            return Err(SpatialAttenuationError::InvalidSampleRate { sample_rate_hz: sr });
        }
        if c <= 0.0 {
            return Err(SpatialAttenuationError::InvalidSpeedOfSound {
                speed_of_sound_mps: c,
            });
        }
        if max_d <= 0.0 {
            return Err(SpatialAttenuationError::InvalidMaxDelay {
                max_delay_seconds: max_d,
            });
        }
        if slew <= 0.0 || slew >= 1.0 {
            return Err(SpatialAttenuationError::InvalidSlewRate {
                max_slew_samples_per_sample: slew,
            });
        }
        Ok(())
    }

    pub fn max_delay_samples(&self) -> f64 {
        self.sample_rate_hz * self.max_delay_seconds
    }

    pub fn target_delay_samples(
        &self,
        distance_meters: f64,
    ) -> Result<(f64, bool), SpatialAttenuationError> {
        self.validate()?;
        let dist = require_finite(distance_meters, "distance_meters")?;
        if dist < 0.0 {
            return Err(SpatialAttenuationError::NegativeDistance {
                distance_meters: dist,
            });
        }
        let raw_samples = (dist / self.speed_of_sound_mps) * self.sample_rate_hz;
        let max_samples = self.max_delay_samples();
        let clamped = raw_samples.clamp(0.0, max_samples);
        Ok((clamped, raw_samples > max_samples))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DelayStepReport {
    pub target_delay_samples: f64,
    pub previous_delay_samples: f64,
    pub applied_delay_samples: f64,
    pub applied_delta_samples: f64,
    pub effective_slew_per_sample: f64,
    pub implied_pitch_ratio: f64,
    pub target_clamped_to_max: bool,
    pub slew_limited: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DelaySlewLimiter {
    config: PropagationDelayConfig,
    current_delay_samples: f64,
}

impl DelaySlewLimiter {
    pub fn new(
        config: PropagationDelayConfig,
        initial_distance_meters: f64,
    ) -> Result<Self, SpatialAttenuationError> {
        let (initial_samples, _) = config.target_delay_samples(initial_distance_meters)?;
        Ok(Self {
            config,
            current_delay_samples: initial_samples,
        })
    }

    pub fn current_delay_samples(&self) -> f64 {
        self.current_delay_samples
    }

    pub fn max_delay_samples(&self) -> f64 {
        self.config.max_delay_samples()
    }

    pub fn step_distance(
        &mut self,
        distance_meters: f64,
        block_frames: usize,
    ) -> Result<DelayStepReport, SpatialAttenuationError> {
        if block_frames == 0 {
            return Err(SpatialAttenuationError::ZeroBlockFrames);
        }
        let (target_delay_samples, target_clamped_to_max) =
            self.config.target_delay_samples(distance_meters)?;
        let previous_delay_samples = self.current_delay_samples;
        let frames_f64 = block_frames as f64;
        let max_step = self.config.max_slew_samples_per_sample * frames_f64;
        let raw_delta = target_delay_samples - previous_delay_samples;
        let applied_delta_samples = raw_delta.clamp(-max_step, max_step);
        let applied_delay_samples =
            (previous_delay_samples + applied_delta_samples).clamp(0.0, self.max_delay_samples());
        let actual_delta = applied_delay_samples - previous_delay_samples;
        let effective_slew_per_sample = actual_delta / frames_f64;
        let slew_limited = (actual_delta - raw_delta).abs() > 1e-12;

        self.current_delay_samples = applied_delay_samples;

        Ok(DelayStepReport {
            target_delay_samples,
            previous_delay_samples,
            applied_delay_samples,
            applied_delta_samples: actual_delta,
            effective_slew_per_sample,
            implied_pitch_ratio: 1.0 - effective_slew_per_sample,
            target_clamped_to_max,
            slew_limited,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SpatialDistanceDopplerSpec {
    pub attenuation: DistanceAttenuationConfig,
    pub air_absorption: AirAbsorptionConfig,
    pub doppler: DopplerConfig,
    pub delay: PropagationDelayConfig,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpatialFrameSnapshot {
    pub attenuation: DistanceAttenuationResult,
    pub air_absorption: AirAbsorptionEstimate,
    pub doppler: DopplerEvaluation,
    pub target_delay_samples: f64,
    pub delay_clamped_to_max: bool,
}

pub fn evaluate_spatial_frame(
    spec: &SpatialDistanceDopplerSpec,
    kinematics: &SpatialKinematics,
) -> Result<SpatialFrameSnapshot, SpatialAttenuationError> {
    let doppler = evaluate_doppler(kinematics, &spec.doppler)?;
    let attenuation = evaluate_distance_attenuation(&spec.attenuation, doppler.distance_meters)?;
    let bands = default_diagnostic_bands_hz();
    let air_absorption =
        estimate_air_absorption(&spec.air_absorption, doppler.distance_meters, &bands)?;
    let (target_delay_samples, delay_clamped_to_max) =
        spec.delay.target_delay_samples(doppler.distance_meters)?;

    Ok(SpatialFrameSnapshot {
        attenuation,
        air_absorption,
        doppler,
        target_delay_samples,
        delay_clamped_to_max,
    })
}

#[cfg(test)]
mod tests;
