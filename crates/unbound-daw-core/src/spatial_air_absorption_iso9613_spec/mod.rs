use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const REFERENCE_TEMP_K: f64 = 293.15;
const TRIPLE_POINT_TEMP_K: f64 = 273.16;
const REFERENCE_PRESSURE_KPA: f64 = 101.325;
const ZERO_CELSIUS_K: f64 = 273.15;
const MIN_TEMP_C: f64 = -50.0;
const MAX_TEMP_C: f64 = 80.0;
const MIN_HUMIDITY_PCT: f64 = 0.0;
const MAX_HUMIDITY_PCT: f64 = 100.0;
const MIN_PRESSURE_KPA: f64 = 50.0;
const MAX_PRESSURE_KPA: f64 = 150.0;
const MIN_DISTANCE_M: f64 = 0.0;
const MAX_DISTANCE_M: f64 = 10000.0;
const MIN_FREQ_HZ: f64 = 20.0;
const MAX_FREQ_HZ: f64 = 24000.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384000.0;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const EPSILON_SUBNORMAL: f64 = 1e-20;

const STANDARD_OCTAVE_BANDS_HZ: [f64; 9] = [
    63.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

pub fn standard_octave_bands_hz() -> Vec<f64> {
    STANDARD_OCTAVE_BANDS_HZ.to_vec()
}

#[derive(Debug, Clone, PartialEq)]
pub enum AirAbsorptionError {
    NonFiniteInput {
        field: &'static str,
    },
    TemperatureOutOfRange {
        value_c: f64,
        min_c: f64,
        max_c: f64,
    },
    HumidityOutOfRange {
        value_pct: f64,
        min_pct: f64,
        max_pct: f64,
    },
    PressureOutOfRange {
        value_kpa: f64,
        min_kpa: f64,
        max_kpa: f64,
    },
    DistanceOutOfRange {
        value_m: f64,
        min_m: f64,
        max_m: f64,
    },
    FrequencyOutOfRange {
        value_hz: f64,
        min_hz: f64,
        max_hz: f64,
    },
    SampleRateOutOfRange {
        value_hz: f64,
        min_hz: f64,
        max_hz: f64,
    },
    EmptyBandList,
    NonIncreasingBands {
        prev_hz: f64,
        current_hz: f64,
    },
    InvalidCutoffRange {
        min_hz: f64,
        max_hz: f64,
    },
    InvalidReferenceDistance {
        value_m: f64,
    },
    InvalidRolloffFactor {
        value: f64,
    },
    InvalidAttenuationTarget {
        target_db: f64,
    },
    InvalidBandCount {
        count: usize,
    },
}

impl AirAbsorptionError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::NonFiniteInput { field } => {
                format!("参数 {} 包含非有限数值（NaN 或无穷大）", field)
            }
            Self::TemperatureOutOfRange {
                value_c,
                min_c,
                max_c,
            } => format!(
                "环境温度 {:.2} °C 超出允许范围 [{:.1}, {:.1}] °C",
                value_c, min_c, max_c
            ),
            Self::HumidityOutOfRange {
                value_pct,
                min_pct,
                max_pct,
            } => format!(
                "相对湿度 {:.2}% 超出允许范围 [{:.1}%, {:.1}%]",
                value_pct, min_pct, max_pct
            ),
            Self::PressureOutOfRange {
                value_kpa,
                min_kpa,
                max_kpa,
            } => format!(
                "大气压强 {:.3} kPa 超出允许范围 [{:.1}, {:.1}] kPa",
                value_kpa, min_kpa, max_kpa
            ),
            Self::DistanceOutOfRange {
                value_m,
                min_m,
                max_m,
            } => format!(
                "传播距离 {:.3} m 超出允许范围 [{:.1}, {:.1}] m",
                value_m, min_m, max_m
            ),
            Self::FrequencyOutOfRange {
                value_hz,
                min_hz,
                max_hz,
            } => format!(
                "频率 {:.2} Hz 超出允许范围 [{:.1}, {:.1}] Hz",
                value_hz, min_hz, max_hz
            ),
            Self::SampleRateOutOfRange {
                value_hz,
                min_hz,
                max_hz,
            } => format!(
                "采样率 {:.1} Hz 超出允许范围 [{:.1}, {:.1}] Hz",
                value_hz, min_hz, max_hz
            ),
            Self::EmptyBandList => String::from("倍频程频率列表不能为空"),
            Self::NonIncreasingBands {
                prev_hz,
                current_hz,
            } => format!(
                "倍频程频率必须严格递增：检测到前项 {:.2} Hz 不小于当前项 {:.2} Hz",
                prev_hz, current_hz
            ),
            Self::InvalidCutoffRange { min_hz, max_hz } => format!(
                "低通截止频率范围无效：下限 {:.2} Hz 必须小于上限 {:.2} Hz 且不超过奈奎斯特频率",
                min_hz, max_hz
            ),
            Self::InvalidReferenceDistance { value_m } => {
                format!("参考距离 {:.4} m 必须大于 0", value_m)
            }
            Self::InvalidRolloffFactor { value } => {
                format!("距离滚降系数 {:.3} 必须位于 [0.0, 4.0]", value)
            }
            Self::InvalidAttenuationTarget { target_db } => {
                format!(
                    "低通目标衰减量 {:.2} dB 必须大于 0 且不超过 48.0 dB",
                    target_db
                )
            }
            Self::InvalidBandCount { count } => {
                format!("倍频程数量 {} 超出上限 64", count)
            }
        }
    }
}

impl fmt::Display for AirAbsorptionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for AirAbsorptionError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3D {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3D {
    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, AirAbsorptionError> {
        ensure_finite(x, "x")?;
        ensure_finite(y, "y")?;
        ensure_finite(z, "z")?;
        Ok(Self {
            x: sanitize_scalar(x),
            y: sanitize_scalar(y),
            z: sanitize_scalar(z),
        })
    }

    pub fn validate(&self) -> Result<(), AirAbsorptionError> {
        ensure_finite(self.x, "x")?;
        ensure_finite(self.y, "y")?;
        ensure_finite(self.z, "z")?;
        Ok(())
    }

    pub fn distance_to(&self, other: &Self) -> Result<f64, AirAbsorptionError> {
        self.validate()?;
        other.validate()?;
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        let dist = (dx * dx + dy * dy + dz * dz).sqrt();
        ensure_finite(dist, "distance")?;
        Ok(sanitize_scalar(dist))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AtmospherePreset {
    Standard20C50Rh,
    DryDesert35C15Rh,
    ConcertHall22C45Rh,
    HumidStudio24C65Rh,
    ColdWinter0C30Rh,
    OutdoorRain15C90Rh,
}

impl AtmospherePreset {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Standard20C50Rh => "标准室温（20°C / 50% 湿度 / 101.325 kPa）",
            Self::DryDesert35C15Rh => "干燥高温（35°C / 15% 湿度 / 100.0 kPa）",
            Self::ConcertHall22C45Rh => "音乐厅（22°C / 45% 湿度 / 101.325 kPa）",
            Self::HumidStudio24C65Rh => "湿润录音棚（24°C / 65% 湿度 / 101.325 kPa）",
            Self::ColdWinter0C30Rh => "寒冷干燥（0°C / 30% 湿度 / 102.0 kPa）",
            Self::OutdoorRain15C90Rh => "户外阴雨（15°C / 90% 湿度 / 99.8 kPa）",
        }
    }

    pub fn params(&self) -> AtmosphereParams {
        match self {
            Self::Standard20C50Rh => AtmosphereParams {
                temperature_c: 20.0,
                relative_humidity_pct: 50.0,
                pressure_kpa: REFERENCE_PRESSURE_KPA,
            },
            Self::DryDesert35C15Rh => AtmosphereParams {
                temperature_c: 35.0,
                relative_humidity_pct: 15.0,
                pressure_kpa: 100.0,
            },
            Self::ConcertHall22C45Rh => AtmosphereParams {
                temperature_c: 22.0,
                relative_humidity_pct: 45.0,
                pressure_kpa: REFERENCE_PRESSURE_KPA,
            },
            Self::HumidStudio24C65Rh => AtmosphereParams {
                temperature_c: 24.0,
                relative_humidity_pct: 65.0,
                pressure_kpa: REFERENCE_PRESSURE_KPA,
            },
            Self::ColdWinter0C30Rh => AtmosphereParams {
                temperature_c: 0.0,
                relative_humidity_pct: 30.0,
                pressure_kpa: 102.0,
            },
            Self::OutdoorRain15C90Rh => AtmosphereParams {
                temperature_c: 15.0,
                relative_humidity_pct: 90.0,
                pressure_kpa: 99.8,
            },
        }
    }
}

impl fmt::Display for AtmospherePreset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AtmosphereParams {
    pub temperature_c: f64,
    pub relative_humidity_pct: f64,
    pub pressure_kpa: f64,
}

impl Default for AtmosphereParams {
    fn default() -> Self {
        AtmospherePreset::Standard20C50Rh.params()
    }
}

impl AtmosphereParams {
    pub fn new(
        temperature_c: f64,
        relative_humidity_pct: f64,
        pressure_kpa: f64,
    ) -> Result<Self, AirAbsorptionError> {
        let params = Self {
            temperature_c,
            relative_humidity_pct,
            pressure_kpa,
        };
        params.validate()?;
        Ok(params)
    }

    pub fn validate(&self) -> Result<(), AirAbsorptionError> {
        ensure_finite(self.temperature_c, "温度")?;
        ensure_finite(self.relative_humidity_pct, "相对湿度")?;
        ensure_finite(self.pressure_kpa, "大气压强")?;
        if self.temperature_c < MIN_TEMP_C || self.temperature_c > MAX_TEMP_C {
            return Err(AirAbsorptionError::TemperatureOutOfRange {
                value_c: self.temperature_c,
                min_c: MIN_TEMP_C,
                max_c: MAX_TEMP_C,
            });
        }
        if self.relative_humidity_pct < MIN_HUMIDITY_PCT
            || self.relative_humidity_pct > MAX_HUMIDITY_PCT
        {
            return Err(AirAbsorptionError::HumidityOutOfRange {
                value_pct: self.relative_humidity_pct,
                min_pct: MIN_HUMIDITY_PCT,
                max_pct: MAX_HUMIDITY_PCT,
            });
        }
        if self.pressure_kpa < MIN_PRESSURE_KPA || self.pressure_kpa > MAX_PRESSURE_KPA {
            return Err(AirAbsorptionError::PressureOutOfRange {
                value_kpa: self.pressure_kpa,
                min_kpa: MIN_PRESSURE_KPA,
                max_kpa: MAX_PRESSURE_KPA,
            });
        }
        Ok(())
    }

    pub fn temperature_kelvin(&self) -> Result<f64, AirAbsorptionError> {
        self.validate()?;
        Ok(self.temperature_c + ZERO_CELSIUS_K)
    }

    pub fn speed_of_sound_mps(&self) -> Result<f64, AirAbsorptionError> {
        let t_k = self.temperature_kelvin()?;
        let base_c = 343.2 * (t_k / REFERENCE_TEMP_K).sqrt();
        let h = self.water_vapor_molar_pct()?;
        let humidity_corr = 1.0 + 0.0016 * h;
        Ok(sanitize_scalar(base_c * humidity_corr))
    }

    pub fn saturation_vapor_ratio(&self) -> Result<f64, AirAbsorptionError> {
        let t_k = self.temperature_kelvin()?;
        let c_val = -6.8346 * (TRIPLE_POINT_TEMP_K / t_k).powf(1.261) + 4.6151;
        let ratio = 10.0_f64.powf(c_val);
        ensure_finite(ratio, "饱和蒸气压比")?;
        Ok(sanitize_scalar(ratio))
    }

    pub fn water_vapor_molar_pct(&self) -> Result<f64, AirAbsorptionError> {
        let psat_ratio = self.saturation_vapor_ratio()?;
        let p_ratio = self.pressure_kpa / REFERENCE_PRESSURE_KPA;
        let h = self.relative_humidity_pct * psat_ratio / p_ratio;
        ensure_finite(h, "水蒸气摩尔浓度")?;
        Ok(sanitize_scalar(h))
    }

    pub fn oxygen_relaxation_hz(&self) -> Result<f64, AirAbsorptionError> {
        let h = self.water_vapor_molar_pct()?;
        let p_ratio = self.pressure_kpa / REFERENCE_PRESSURE_KPA;
        let f_ro = p_ratio * (24.0 + 4.04e4 * h * (0.02 + h) / (0.391 + h));
        ensure_finite(f_ro, "氧气弛豫频率")?;
        Ok(sanitize_scalar(f_ro))
    }

    pub fn nitrogen_relaxation_hz(&self) -> Result<f64, AirAbsorptionError> {
        let t_k = self.temperature_kelvin()?;
        let h = self.water_vapor_molar_pct()?;
        let p_ratio = self.pressure_kpa / REFERENCE_PRESSURE_KPA;
        let t_ratio = t_k / REFERENCE_TEMP_K;
        let exponent = -4.170 * (t_ratio.powf(-1.0 / 3.0) - 1.0);
        let f_rn = p_ratio * t_ratio.powf(-0.5) * (9.0 + 280.0 * h * exponent.exp());
        ensure_finite(f_rn, "氮气弛豫频率")?;
        Ok(sanitize_scalar(f_rn))
    }

    pub fn acoustic_snapshot(&self) -> Result<AcousticAtmosphereSnapshot, AirAbsorptionError> {
        let temperature_k = self.temperature_kelvin()?;
        let speed_of_sound_mps = self.speed_of_sound_mps()?;
        let saturation_vapor_ratio = self.saturation_vapor_ratio()?;
        let water_vapor_molar_pct = self.water_vapor_molar_pct()?;
        let oxygen_relaxation_hz = self.oxygen_relaxation_hz()?;
        let nitrogen_relaxation_hz = self.nitrogen_relaxation_hz()?;
        let mut hash = FNV1A_OFFSET_BASIS;
        hash = fnv1a_mix_f64(hash, self.temperature_c);
        hash = fnv1a_mix_f64(hash, self.relative_humidity_pct);
        hash = fnv1a_mix_f64(hash, self.pressure_kpa);
        hash = fnv1a_mix_f64(hash, speed_of_sound_mps);
        hash = fnv1a_mix_f64(hash, oxygen_relaxation_hz);
        hash = fnv1a_mix_f64(hash, nitrogen_relaxation_hz);
        Ok(AcousticAtmosphereSnapshot {
            temperature_c: self.temperature_c,
            temperature_k,
            relative_humidity_pct: self.relative_humidity_pct,
            pressure_kpa: self.pressure_kpa,
            speed_of_sound_mps,
            saturation_vapor_ratio,
            water_vapor_molar_pct,
            oxygen_relaxation_hz,
            nitrogen_relaxation_hz,
            digest: hash,
        })
    }

    pub fn absorption_db_per_m(&self, frequency_hz: f64) -> Result<f64, AirAbsorptionError> {
        validate_frequency(frequency_hz)?;
        let t_k = self.temperature_kelvin()?;
        let t_ratio = t_k / REFERENCE_TEMP_K;
        let p_ratio = self.pressure_kpa / REFERENCE_PRESSURE_KPA;
        let f_ro = self.oxygen_relaxation_hz()?;
        let f_rn = self.nitrogen_relaxation_hz()?;
        let f2 = frequency_hz * frequency_hz;
        let classical = 1.84e-11 * (1.0 / p_ratio) * t_ratio.powf(0.5);
        let vib_o = 0.01275 * (-2239.1 / t_k).exp() / (f_ro + f2 / f_ro);
        let vib_n = 0.1068 * (-3352.0 / t_k).exp() / (f_rn + f2 / f_rn);
        let vib_sum = t_ratio.powf(-2.5) * (vib_o + vib_n);
        let alpha = 8.686 * f2 * (classical + vib_sum);
        ensure_finite(alpha, "吸收系数")?;
        Ok(sanitize_scalar(alpha.max(0.0)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AcousticAtmosphereSnapshot {
    pub temperature_c: f64,
    pub temperature_k: f64,
    pub relative_humidity_pct: f64,
    pub pressure_kpa: f64,
    pub speed_of_sound_mps: f64,
    pub saturation_vapor_ratio: f64,
    pub water_vapor_molar_pct: f64,
    pub oxygen_relaxation_hz: f64,
    pub nitrogen_relaxation_hz: f64,
    pub digest: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AttenuationSeverity {
    Negligible,
    Mild,
    Moderate,
    Strong,
    Extreme,
}

impl AttenuationSeverity {
    pub fn from_db(attenuation_db: f64) -> Self {
        if attenuation_db < 0.5 {
            Self::Negligible
        } else if attenuation_db < 3.0 {
            Self::Mild
        } else if attenuation_db < 9.0 {
            Self::Moderate
        } else if attenuation_db < 18.0 {
            Self::Strong
        } else {
            Self::Extreme
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Negligible => "可忽略",
            Self::Mild => "轻度衰减",
            Self::Moderate => "中度衰减",
            Self::Strong => "强衰减",
            Self::Extreme => "极强衰减",
        }
    }
}

impl fmt::Display for AttenuationSeverity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OctaveBandAttenuation {
    pub frequency_hz: f64,
    pub absorption_db_per_m: f64,
    pub total_attenuation_db: f64,
    pub linear_gain: f64,
    pub severity: AttenuationSeverity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FilterMappingPolicy {
    Matched3DbPoint,
    WeightedHighBand,
    ConservativeFloor,
}

impl FilterMappingPolicy {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Matched3DbPoint => "匹配目标衰减点",
            Self::WeightedHighBand => "高频加权平滑",
            Self::ConservativeFloor => "保守下限保护",
        }
    }
}

impl fmt::Display for FilterMappingPolicy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LowpassMappingConfig {
    pub sample_rate_hz: f64,
    pub min_cutoff_hz: f64,
    pub max_cutoff_hz: f64,
    pub reference_freq_hz: f64,
    pub target_db_drop: f64,
    pub policy: FilterMappingPolicy,
}

impl LowpassMappingConfig {
    pub fn default_48k() -> Self {
        Self {
            sample_rate_hz: 48000.0,
            min_cutoff_hz: 250.0,
            max_cutoff_hz: 20000.0,
            reference_freq_hz: 1000.0,
            target_db_drop: 3.0,
            policy: FilterMappingPolicy::Matched3DbPoint,
        }
    }

    pub fn validate(&self) -> Result<(), AirAbsorptionError> {
        ensure_finite(self.sample_rate_hz, "采样率")?;
        ensure_finite(self.min_cutoff_hz, "最低截止频率")?;
        ensure_finite(self.max_cutoff_hz, "最高截止频率")?;
        ensure_finite(self.reference_freq_hz, "参考频率")?;
        ensure_finite(self.target_db_drop, "目标衰减量")?;
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(AirAbsorptionError::SampleRateOutOfRange {
                value_hz: self.sample_rate_hz,
                min_hz: MIN_SAMPLE_RATE_HZ,
                max_hz: MAX_SAMPLE_RATE_HZ,
            });
        }
        let nyquist = self.sample_rate_hz * 0.5;
        if self.min_cutoff_hz < MIN_FREQ_HZ
            || self.max_cutoff_hz <= self.min_cutoff_hz
            || self.max_cutoff_hz > nyquist
        {
            return Err(AirAbsorptionError::InvalidCutoffRange {
                min_hz: self.min_cutoff_hz,
                max_hz: self.max_cutoff_hz,
            });
        }
        validate_frequency(self.reference_freq_hz)?;
        if self.target_db_drop <= 0.0 || self.target_db_drop > 48.0 {
            return Err(AirAbsorptionError::InvalidAttenuationTarget {
                target_db: self.target_db_drop,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DistanceAttenuationConfig {
    pub reference_distance_m: f64,
    pub rolloff_factor: f64,
    pub max_distance_m: f64,
    pub include_geometric_spreading: bool,
}

impl DistanceAttenuationConfig {
    pub fn default_inverse() -> Self {
        Self {
            reference_distance_m: 1.0,
            rolloff_factor: 1.0,
            max_distance_m: MAX_DISTANCE_M,
            include_geometric_spreading: true,
        }
    }

    pub fn validate(&self) -> Result<(), AirAbsorptionError> {
        ensure_finite(self.reference_distance_m, "参考距离")?;
        ensure_finite(self.rolloff_factor, "滚降系数")?;
        ensure_finite(self.max_distance_m, "最大距离")?;
        if self.reference_distance_m <= 0.0 {
            return Err(AirAbsorptionError::InvalidReferenceDistance {
                value_m: self.reference_distance_m,
            });
        }
        if self.rolloff_factor < 0.0 || self.rolloff_factor > 4.0 {
            return Err(AirAbsorptionError::InvalidRolloffFactor {
                value: self.rolloff_factor,
            });
        }
        if self.max_distance_m <= self.reference_distance_m || self.max_distance_m > MAX_DISTANCE_M
        {
            return Err(AirAbsorptionError::DistanceOutOfRange {
                value_m: self.max_distance_m,
                min_m: self.reference_distance_m,
                max_m: MAX_DISTANCE_M,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LowpassFilterCoeffs {
    pub cutoff_hz: f64,
    pub normalized_omega: f64,
    pub one_pole_alpha: f64,
    pub nyquist_hz: f64,
    pub clamped_low: bool,
    pub clamped_high: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticStatus {
    Healthy,
    Warning,
    ExtremeCondition,
}

impl DiagnosticStatus {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Healthy => "正常",
            Self::Warning => "存在边界告警",
            Self::ExtremeCondition => "极端声学条件",
        }
    }
}

impl fmt::Display for DiagnosticStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticWarning {
    ExtremeTemperature,
    NearZeroHumidity,
    HighAltitudePressure,
    LongDistanceAttenuation,
    LowpassClampedToFloor,
    FrequencyAboveNyquist,
    CoincidentSourceListener,
}

impl DiagnosticWarning {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::ExtremeTemperature => "环境温度处于极端区间（低于 -10°C 或高于 45°C）",
            Self::NearZeroHumidity => "相对湿度接近零（低于 5%），高频吸收与弛豫模型灵敏度升高",
            Self::HighAltitudePressure => "大气压强低于 80 kPa，处于高海拔稀疏空气状态",
            Self::LongDistanceAttenuation => "传播距离超过 500 m，建议结合地面反射与大气折射模型",
            Self::LowpassClampedToFloor => "映射后的低通截止频率触及下限钳位",
            Self::FrequencyAboveNyquist => "部分倍频程中心频率高于当前采样率奈奎斯特频率",
            Self::CoincidentSourceListener => "声源与听者几乎重合（距离低于参考距离的 5%）",
        }
    }
}

impl fmt::Display for DiagnosticWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PropagationDiagnostics {
    pub status: DiagnosticStatus,
    pub warnings: Vec<DiagnosticWarning>,
    pub dominant_band_hz: f64,
    pub high_band_tilt_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PropagationReport {
    pub distance_m: f64,
    pub atmosphere: AcousticAtmosphereSnapshot,
    pub geometric_loss_db: f64,
    pub air_loss_ref_db: f64,
    pub total_gain_linear: f64,
    pub bands: Vec<OctaveBandAttenuation>,
    pub lowpass: LowpassFilterCoeffs,
    pub severity_counts: BTreeMap<String, usize>,
    pub diagnostics: PropagationDiagnostics,
    pub digest: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AbsorptionLookupEntry {
    pub distance_m: f64,
    pub cutoff_hz: f64,
    pub high_band_loss_db: f64,
    pub overall_gain_linear: f64,
}

pub fn validate_band_list(bands_hz: &[f64]) -> Result<(), AirAbsorptionError> {
    if bands_hz.is_empty() {
        return Err(AirAbsorptionError::EmptyBandList);
    }
    if bands_hz.len() > 64 {
        return Err(AirAbsorptionError::InvalidBandCount {
            count: bands_hz.len(),
        });
    }
    let mut prev = 0.0;
    for (idx, &freq) in bands_hz.iter().enumerate() {
        validate_frequency(freq)?;
        if idx > 0 && freq <= prev {
            return Err(AirAbsorptionError::NonIncreasingBands {
                prev_hz: prev,
                current_hz: freq,
            });
        }
        prev = freq;
    }
    Ok(())
}

pub fn db_to_linear_gain(loss_db: f64) -> f64 {
    if !loss_db.is_finite() {
        return 0.0;
    }
    let gain = 10.0_f64.powf(-loss_db / 20.0);
    if !gain.is_finite() {
        return 0.0;
    }
    sanitize_scalar(gain.clamp(0.0, 1.0))
}

pub fn evaluate_octave_bands(
    atmosphere: &AtmosphereParams,
    distance_m: f64,
    bands_hz: &[f64],
) -> Result<Vec<OctaveBandAttenuation>, AirAbsorptionError> {
    atmosphere.validate()?;
    validate_distance(distance_m)?;
    validate_band_list(bands_hz)?;
    let mut out = Vec::with_capacity(bands_hz.len());
    for &freq in bands_hz {
        let alpha = atmosphere.absorption_db_per_m(freq)?;
        let total_db = sanitize_scalar((alpha * distance_m).max(0.0));
        let gain = db_to_linear_gain(total_db);
        out.push(OctaveBandAttenuation {
            frequency_hz: freq,
            absorption_db_per_m: alpha,
            total_attenuation_db: total_db,
            linear_gain: gain,
            severity: AttenuationSeverity::from_db(total_db),
        });
    }
    Ok(out)
}

pub fn solve_lowpass_cutoff_hz(
    atmosphere: &AtmosphereParams,
    distance_m: f64,
    config: &LowpassMappingConfig,
) -> Result<LowpassFilterCoeffs, AirAbsorptionError> {
    atmosphere.validate()?;
    validate_distance(distance_m)?;
    config.validate()?;
    let nyquist = config.sample_rate_hz * 0.5;
    if distance_m <= EPSILON_SUBNORMAL {
        return build_lowpass_coeffs(config.max_cutoff_hz, config.sample_rate_hz, false, true);
    }
    let target = config.target_db_drop;
    let mut low = config.min_cutoff_hz;
    let mut high = config.max_cutoff_hz;
    let loss_at_low = atmosphere.absorption_db_per_m(low)? * distance_m;
    let loss_at_high = atmosphere.absorption_db_per_m(high)? * distance_m;
    let (raw_cutoff, clamped_low, clamped_high) = if loss_at_low >= target {
        (low, true, false)
    } else if loss_at_high <= target {
        (high, false, true)
    } else {
        for _ in 0..48 {
            let mid = (low + high) * 0.5;
            let loss_mid = atmosphere.absorption_db_per_m(mid)? * distance_m;
            if loss_mid > target {
                high = mid;
            } else {
                low = mid;
            }
        }
        ((low + high) * 0.5, false, false)
    };
    let adjusted = match config.policy {
        FilterMappingPolicy::Matched3DbPoint => raw_cutoff,
        FilterMappingPolicy::WeightedHighBand => {
            let ref_loss = atmosphere.absorption_db_per_m(4000.0)? * distance_m;
            let bias = (1.0 - (ref_loss / 60.0)).clamp(0.75, 1.0);
            raw_cutoff * bias
        }
        FilterMappingPolicy::ConservativeFloor => raw_cutoff.max(config.min_cutoff_hz * 1.25),
    };
    let final_hz = adjusted.clamp(config.min_cutoff_hz, config.max_cutoff_hz.min(nyquist));
    let final_clamped_low = clamped_low || final_hz <= config.min_cutoff_hz + EPSILON_SUBNORMAL;
    let final_clamped_high = clamped_high || final_hz >= config.max_cutoff_hz - EPSILON_SUBNORMAL;
    build_lowpass_coeffs(
        final_hz,
        config.sample_rate_hz,
        final_clamped_low,
        final_clamped_high,
    )
}

pub fn evaluate_propagation(
    atmosphere: &AtmosphereParams,
    distance_m: f64,
    bands_hz: &[f64],
    distance_cfg: &DistanceAttenuationConfig,
    lowpass_cfg: &LowpassMappingConfig,
) -> Result<PropagationReport, AirAbsorptionError> {
    let snapshot = atmosphere.acoustic_snapshot()?;
    validate_distance(distance_m)?;
    distance_cfg.validate()?;
    lowpass_cfg.validate()?;
    let clamped_distance = distance_m.min(distance_cfg.max_distance_m);
    let bands = evaluate_octave_bands(atmosphere, clamped_distance, bands_hz)?;
    let geometric_loss_db = if distance_cfg.include_geometric_spreading {
        let effective_d = clamped_distance.max(distance_cfg.reference_distance_m);
        let ratio = effective_d / distance_cfg.reference_distance_m;
        sanitize_scalar((20.0 * distance_cfg.rolloff_factor * ratio.log10()).max(0.0))
    } else {
        0.0
    };
    let air_loss_ref_db = sanitize_scalar(
        (atmosphere.absorption_db_per_m(lowpass_cfg.reference_freq_hz)? * clamped_distance)
            .max(0.0),
    );
    let total_gain_linear = db_to_linear_gain(geometric_loss_db + air_loss_ref_db);
    let lowpass = solve_lowpass_cutoff_hz(atmosphere, clamped_distance, lowpass_cfg)?;
    let mut severity_counts = BTreeMap::new();
    let mut dominant_band_hz = 0.0;
    let mut max_loss = -1.0;
    for band in &bands {
        let key = String::from(band.severity.label_zh());
        let counter = severity_counts.entry(key).or_insert(0);
        *counter += 1;
        if band.total_attenuation_db > max_loss {
            max_loss = band.total_attenuation_db;
            dominant_band_hz = band.frequency_hz;
        }
    }
    let first_loss = match bands.first() {
        Some(entry) => entry.total_attenuation_db,
        None => 0.0,
    };
    let last_loss = match bands.last() {
        Some(entry) => entry.total_attenuation_db,
        None => 0.0,
    };
    let high_band_tilt_db = sanitize_scalar((last_loss - first_loss).max(0.0));
    let mut warning_set = BTreeSet::new();
    if atmosphere.temperature_c < -10.0 || atmosphere.temperature_c > 45.0 {
        warning_set.insert(DiagnosticWarning::ExtremeTemperature);
    }
    if atmosphere.relative_humidity_pct < 5.0 {
        warning_set.insert(DiagnosticWarning::NearZeroHumidity);
    }
    if atmosphere.pressure_kpa < 80.0 {
        warning_set.insert(DiagnosticWarning::HighAltitudePressure);
    }
    if clamped_distance > 500.0 {
        warning_set.insert(DiagnosticWarning::LongDistanceAttenuation);
    }
    if lowpass.clamped_low {
        warning_set.insert(DiagnosticWarning::LowpassClampedToFloor);
    }
    if clamped_distance < distance_cfg.reference_distance_m * 0.05 {
        warning_set.insert(DiagnosticWarning::CoincidentSourceListener);
    }
    let nyquist = lowpass_cfg.sample_rate_hz * 0.5;
    if bands.iter().any(|b| b.frequency_hz > nyquist) {
        warning_set.insert(DiagnosticWarning::FrequencyAboveNyquist);
    }
    let warnings: Vec<DiagnosticWarning> = warning_set.into_iter().collect();
    let status = if warnings.iter().any(|w| {
        matches!(
            w,
            DiagnosticWarning::ExtremeTemperature | DiagnosticWarning::HighAltitudePressure
        )
    }) {
        DiagnosticStatus::ExtremeCondition
    } else if !warnings.is_empty() {
        DiagnosticStatus::Warning
    } else {
        DiagnosticStatus::Healthy
    };
    let diagnostics = PropagationDiagnostics {
        status,
        warnings,
        dominant_band_hz,
        high_band_tilt_db,
    };
    let mut digest = snapshot.digest;
    digest = fnv1a_mix_f64(digest, clamped_distance);
    digest = fnv1a_mix_f64(digest, geometric_loss_db);
    digest = fnv1a_mix_f64(digest, air_loss_ref_db);
    digest = fnv1a_mix_f64(digest, lowpass.cutoff_hz);
    for band in &bands {
        digest = fnv1a_mix_f64(digest, band.frequency_hz);
        digest = fnv1a_mix_f64(digest, band.total_attenuation_db);
    }
    Ok(PropagationReport {
        distance_m: clamped_distance,
        atmosphere: snapshot,
        geometric_loss_db,
        air_loss_ref_db,
        total_gain_linear,
        bands,
        lowpass,
        severity_counts,
        diagnostics,
        digest,
    })
}

pub fn evaluate_propagation_3d(
    source: &Vec3D,
    listener: &Vec3D,
    atmosphere: &AtmosphereParams,
    bands_hz: &[f64],
    distance_cfg: &DistanceAttenuationConfig,
    lowpass_cfg: &LowpassMappingConfig,
) -> Result<PropagationReport, AirAbsorptionError> {
    let dist = source.distance_to(listener)?;
    evaluate_propagation(atmosphere, dist, bands_hz, distance_cfg, lowpass_cfg)
}

pub fn build_distance_lut(
    atmosphere: &AtmosphereParams,
    distances_m: &[f64],
    distance_cfg: &DistanceAttenuationConfig,
    lowpass_cfg: &LowpassMappingConfig,
) -> Result<Vec<AbsorptionLookupEntry>, AirAbsorptionError> {
    atmosphere.validate()?;
    distance_cfg.validate()?;
    lowpass_cfg.validate()?;
    let mut entries = Vec::with_capacity(distances_m.len());
    for &dist in distances_m {
        validate_distance(dist)?;
        let lowpass = solve_lowpass_cutoff_hz(atmosphere, dist, lowpass_cfg)?;
        let high_band_loss_db =
            sanitize_scalar((atmosphere.absorption_db_per_m(8000.0)? * dist).max(0.0));
        let geo_loss = if distance_cfg.include_geometric_spreading {
            let eff = dist.max(distance_cfg.reference_distance_m);
            sanitize_scalar(
                (20.0
                    * distance_cfg.rolloff_factor
                    * (eff / distance_cfg.reference_distance_m).log10())
                .max(0.0),
            )
        } else {
            0.0
        };
        let ref_air = sanitize_scalar(
            (atmosphere.absorption_db_per_m(lowpass_cfg.reference_freq_hz)? * dist).max(0.0),
        );
        entries.push(AbsorptionLookupEntry {
            distance_m: dist,
            cutoff_hz: lowpass.cutoff_hz,
            high_band_loss_db,
            overall_gain_linear: db_to_linear_gain(geo_loss + ref_air),
        });
    }
    Ok(entries)
}

fn build_lowpass_coeffs(
    cutoff_hz: f64,
    sample_rate_hz: f64,
    clamped_low: bool,
    clamped_high: bool,
) -> Result<LowpassFilterCoeffs, AirAbsorptionError> {
    let nyquist = sample_rate_hz * 0.5;
    let omega = 2.0 * std::f64::consts::PI * cutoff_hz / sample_rate_hz;
    let alpha = (1.0 - (-omega).exp()).clamp(0.0, 1.0);
    ensure_finite(omega, "归一化角频率")?;
    ensure_finite(alpha, "一阶低通系数")?;
    Ok(LowpassFilterCoeffs {
        cutoff_hz: sanitize_scalar(cutoff_hz),
        normalized_omega: sanitize_scalar(omega),
        one_pole_alpha: sanitize_scalar(alpha),
        nyquist_hz: nyquist,
        clamped_low,
        clamped_high,
    })
}

fn validate_distance(distance_m: f64) -> Result<(), AirAbsorptionError> {
    ensure_finite(distance_m, "传播距离")?;
    if distance_m < MIN_DISTANCE_M || distance_m > MAX_DISTANCE_M {
        return Err(AirAbsorptionError::DistanceOutOfRange {
            value_m: distance_m,
            min_m: MIN_DISTANCE_M,
            max_m: MAX_DISTANCE_M,
        });
    }
    Ok(())
}

fn validate_frequency(freq_hz: f64) -> Result<(), AirAbsorptionError> {
    ensure_finite(freq_hz, "频率")?;
    if freq_hz < MIN_FREQ_HZ || freq_hz > MAX_FREQ_HZ {
        return Err(AirAbsorptionError::FrequencyOutOfRange {
            value_hz: freq_hz,
            min_hz: MIN_FREQ_HZ,
            max_hz: MAX_FREQ_HZ,
        });
    }
    Ok(())
}

fn ensure_finite(value: f64, field: &'static str) -> Result<(), AirAbsorptionError> {
    if !value.is_finite() {
        return Err(AirAbsorptionError::NonFiniteInput { field });
    }
    Ok(())
}

fn sanitize_scalar(value: f64) -> f64 {
    if value == 0.0 || value.abs() < EPSILON_SUBNORMAL {
        0.0
    } else {
        value
    }
}

fn fnv1a_mix_f64(mut hash: u64, value: f64) -> u64 {
    let normalized = sanitize_scalar(value);
    for byte in normalized.to_bits().to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}
