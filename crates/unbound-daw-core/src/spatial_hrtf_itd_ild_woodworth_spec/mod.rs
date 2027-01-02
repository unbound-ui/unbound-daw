use core::f64::consts::PI;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const DEFAULT_HEAD_RADIUS_METERS: f64 = 0.0875;
const MIN_HEAD_RADIUS_METERS: f64 = 0.05;
const MAX_HEAD_RADIUS_METERS: f64 = 0.14;
const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
const MIN_SPEED_OF_SOUND_MPS: f64 = 300.0;
const MAX_SPEED_OF_SOUND_MPS: f64 = 380.0;
const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const DEFAULT_MAX_ILD_DB: f64 = 20.0;
const MIN_ALLOWED_MAX_ILD_DB: f64 = 1.0;
const MAX_ALLOWED_MAX_ILD_DB: f64 = 36.0;
const DEFAULT_ITD_TOLERANCE_MICROS: f64 = 15.0;
const DEFAULT_ILD_TOLERANCE_DB: f64 = 1.0;
const MIN_FREQUENCY_HZ: f64 = 20.0;
const MAX_FREQUENCY_HZ: f64 = 24_000.0;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum HrtfWoodworthSpecError {
    InvalidHeadRadius { value: f64 },
    InvalidSpeedOfSound { value: f64 },
    InvalidSampleRate { value: u32 },
    InvalidMaxIldDb { value: f64 },
    InvalidTolerance { field: &'static str, value: f64 },
    InvalidAzimuthDeg { value: f64 },
    InvalidElevationDeg { value: f64 },
    InvalidFrequencyHz { value: f64 },
    EmptyLabel,
    DuplicateLabel { label: String },
    MissingObservation { label: String },
    NonFiniteObservation { label: String, field: &'static str },
    InvalidRingStepDeg { value: f64 },
}

impl HrtfWoodworthSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidHeadRadius { value } => {
                format!("头模半径无效（{value:.4} 米），有效范围为 0.05 至 0.14 米")
            }
            Self::InvalidSpeedOfSound { value } => {
                format!("声速参数无效（{value:.2} 米/秒），有效范围为 300.0 至 380.0 米/秒")
            }
            Self::InvalidSampleRate { value } => {
                format!("采样率无效（{value} Hz），有效范围为 8000 至 384000 Hz")
            }
            Self::InvalidMaxIldDb { value } => {
                format!("最大耳间声级差上限无效（{value:.2} dB），有效范围为 1.0 至 36.0 dB")
            }
            Self::InvalidTolerance { field, value } => {
                format!("容差参数 {field} 无效（{value:.4}），必须为非负有限数值")
            }
            Self::InvalidAzimuthDeg { value } => {
                format!("方位角无效（{value:.2}°），有效范围为 -180.0° 至 180.0°")
            }
            Self::InvalidElevationDeg { value } => {
                format!("仰角无效（{value:.2}°），有效范围为 -90.0° 至 90.0°")
            }
            Self::InvalidFrequencyHz { value } => {
                format!("测试频率无效（{value:.2} Hz），有效范围为 20.0 至 24000.0 Hz")
            }
            Self::EmptyLabel => "方位角采样点标签不能为空".to_string(),
            Self::DuplicateLabel { label } => {
                format!("存在重复的方位角采样点标签：{label}")
            }
            Self::MissingObservation { label } => {
                format!("缺少采样点对应的实测双耳数据：{label}")
            }
            Self::NonFiniteObservation { label, field } => {
                format!("采样点 {label} 的实测字段 {field} 包含非有限数值")
            }
            Self::InvalidRingStepDeg { value } => {
                format!("圆环采样步长无效（{value:.2}°），必须大于 0° 且不超过 90°")
            }
        }
    }
}

impl fmt::Display for HrtfWoodworthSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for HrtfWoodworthSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HrtfModelConfig {
    pub head_radius_meters: f64,
    pub speed_of_sound_mps: f64,
    pub sample_rate_hz: u32,
    pub max_ild_db: f64,
    pub tolerance_itd_micros: f64,
    pub tolerance_ild_db: f64,
}

impl HrtfModelConfig {
    pub fn default_standard() -> Self {
        Self {
            head_radius_meters: DEFAULT_HEAD_RADIUS_METERS,
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            max_ild_db: DEFAULT_MAX_ILD_DB,
            tolerance_itd_micros: DEFAULT_ITD_TOLERANCE_MICROS,
            tolerance_ild_db: DEFAULT_ILD_TOLERANCE_DB,
        }
    }

    pub fn validate(&self) -> Result<(), HrtfWoodworthSpecError> {
        if !self.head_radius_meters.is_finite()
            || self.head_radius_meters < MIN_HEAD_RADIUS_METERS
            || self.head_radius_meters > MAX_HEAD_RADIUS_METERS
        {
            return Err(HrtfWoodworthSpecError::InvalidHeadRadius {
                value: self.head_radius_meters,
            });
        }
        if !self.speed_of_sound_mps.is_finite()
            || self.speed_of_sound_mps < MIN_SPEED_OF_SOUND_MPS
            || self.speed_of_sound_mps > MAX_SPEED_OF_SOUND_MPS
        {
            return Err(HrtfWoodworthSpecError::InvalidSpeedOfSound {
                value: self.speed_of_sound_mps,
            });
        }
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(HrtfWoodworthSpecError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if !self.max_ild_db.is_finite()
            || self.max_ild_db < MIN_ALLOWED_MAX_ILD_DB
            || self.max_ild_db > MAX_ALLOWED_MAX_ILD_DB
        {
            return Err(HrtfWoodworthSpecError::InvalidMaxIldDb {
                value: self.max_ild_db,
            });
        }
        if !self.tolerance_itd_micros.is_finite() || self.tolerance_itd_micros < 0.0 {
            return Err(HrtfWoodworthSpecError::InvalidTolerance {
                field: "tolerance_itd_micros",
                value: self.tolerance_itd_micros,
            });
        }
        if !self.tolerance_ild_db.is_finite() || self.tolerance_ild_db < 0.0 {
            return Err(HrtfWoodworthSpecError::InvalidTolerance {
                field: "tolerance_ild_db",
                value: self.tolerance_ild_db,
            });
        }
        Ok(())
    }

    pub fn characteristic_frequency_hz(&self) -> Result<f64, HrtfWoodworthSpecError> {
        self.validate()?;
        Ok(self.speed_of_sound_mps / (2.0 * PI * self.head_radius_meters))
    }

    pub fn max_theoretical_itd_seconds(&self) -> Result<f64, HrtfWoodworthSpecError> {
        self.validate()?;
        Ok((self.head_radius_meters / self.speed_of_sound_mps) * (PI * 0.5 + 1.0))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AzimuthPointSpec {
    pub label: String,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub frequency_hz: f64,
}

impl AzimuthPointSpec {
    pub fn validate(&self) -> Result<(), HrtfWoodworthSpecError> {
        if self.label.trim().is_empty() {
            return Err(HrtfWoodworthSpecError::EmptyLabel);
        }
        if !self.azimuth_deg.is_finite() || self.azimuth_deg < -180.0 || self.azimuth_deg > 180.0 {
            return Err(HrtfWoodworthSpecError::InvalidAzimuthDeg {
                value: self.azimuth_deg,
            });
        }
        if !self.elevation_deg.is_finite()
            || self.elevation_deg < -90.0
            || self.elevation_deg > 90.0
        {
            return Err(HrtfWoodworthSpecError::InvalidElevationDeg {
                value: self.elevation_deg,
            });
        }
        if !self.frequency_hz.is_finite()
            || self.frequency_hz < MIN_FREQUENCY_HZ
            || self.frequency_hz > MAX_FREQUENCY_HZ
        {
            return Err(HrtfWoodworthSpecError::InvalidFrequencyHz {
                value: self.frequency_hz,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WoodworthItdEstimate {
    pub lateral_angle_rad: f64,
    pub itd_seconds: f64,
    pub itd_micros: f64,
    pub itd_samples: f64,
    pub left_delay_samples: f64,
    pub right_delay_samples: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SimplifiedIldEstimate {
    pub normalized_freq: f64,
    pub freq_weight: f64,
    pub ild_db: f64,
    pub left_gain_db: f64,
    pub right_gain_db: f64,
    pub left_gain_linear: f64,
    pub right_gain_linear: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AzimuthCueEvaluation {
    pub label: String,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub frequency_hz: f64,
    pub itd: WoodworthItdEstimate,
    pub ild: SimplifiedIldEstimate,
    pub is_rear_hemisphere: bool,
    pub cone_of_confusion_key: i32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AzimuthCueObservation {
    pub itd_micros: f64,
    pub ild_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AzimuthSpecCheckResult {
    pub label: String,
    pub expected_itd_micros: f64,
    pub observed_itd_micros: f64,
    pub itd_error_micros: f64,
    pub expected_ild_db: f64,
    pub observed_ild_db: f64,
    pub ild_error_db: f64,
    pub itd_within_tolerance: bool,
    pub ild_within_tolerance: bool,
    pub passed: bool,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HrtfSpecReport {
    pub checks: BTreeMap<String, AzimuthSpecCheckResult>,
    pub passed_count: usize,
    pub failed_count: usize,
    pub all_passed: bool,
    pub max_abs_itd_micros: f64,
    pub max_abs_ild_db: f64,
    pub cone_groups: BTreeMap<i32, BTreeSet<String>>,
    pub fingerprint_fnv1a64: u64,
}

pub fn normalize_signed_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn effective_lateral_sine(azimuth_deg: f64, elevation_deg: f64) -> f64 {
    let az_rad = azimuth_deg.to_radians();
    let el_rad = elevation_deg.to_radians();
    normalize_signed_zero((az_rad.sin() * el_rad.cos()).clamp(-1.0, 1.0))
}

fn cone_key_from_lateral_rad(lateral_angle_rad: f64) -> i32 {
    let deg = lateral_angle_rad.to_degrees();
    normalize_signed_zero(deg).round() as i32
}

pub fn compute_woodworth_itd(
    config: &HrtfModelConfig,
    azimuth_deg: f64,
    elevation_deg: f64,
) -> Result<WoodworthItdEstimate, HrtfWoodworthSpecError> {
    config.validate()?;
    if !azimuth_deg.is_finite() || !(-180.0..=180.0).contains(&azimuth_deg) {
        return Err(HrtfWoodworthSpecError::InvalidAzimuthDeg { value: azimuth_deg });
    }
    if !elevation_deg.is_finite() || !(-90.0..=90.0).contains(&elevation_deg) {
        return Err(HrtfWoodworthSpecError::InvalidElevationDeg {
            value: elevation_deg,
        });
    }
    let lateral_sin = effective_lateral_sine(azimuth_deg, elevation_deg);
    let lateral_angle_rad = normalize_signed_zero(lateral_sin.asin());
    let raw_itd =
        (config.head_radius_meters / config.speed_of_sound_mps) * (lateral_angle_rad + lateral_sin);
    let itd_seconds = normalize_signed_zero(raw_itd);
    let itd_micros = normalize_signed_zero(itd_seconds * 1_000_000.0);
    let itd_samples = normalize_signed_zero(itd_seconds * f64::from(config.sample_rate_hz));
    let left_delay_samples = if itd_samples >= 0.0 {
        normalize_signed_zero(itd_samples)
    } else {
        0.0
    };
    let right_delay_samples = if itd_samples < 0.0 {
        normalize_signed_zero(-itd_samples)
    } else {
        0.0
    };
    Ok(WoodworthItdEstimate {
        lateral_angle_rad,
        itd_seconds,
        itd_micros,
        itd_samples,
        left_delay_samples,
        right_delay_samples,
    })
}

pub fn compute_simplified_ild(
    config: &HrtfModelConfig,
    azimuth_deg: f64,
    elevation_deg: f64,
    frequency_hz: f64,
) -> Result<SimplifiedIldEstimate, HrtfWoodworthSpecError> {
    config.validate()?;
    if !azimuth_deg.is_finite() || !(-180.0..=180.0).contains(&azimuth_deg) {
        return Err(HrtfWoodworthSpecError::InvalidAzimuthDeg { value: azimuth_deg });
    }
    if !elevation_deg.is_finite() || !(-90.0..=90.0).contains(&elevation_deg) {
        return Err(HrtfWoodworthSpecError::InvalidElevationDeg {
            value: elevation_deg,
        });
    }
    if !frequency_hz.is_finite() || !(MIN_FREQUENCY_HZ..=MAX_FREQUENCY_HZ).contains(&frequency_hz) {
        return Err(HrtfWoodworthSpecError::InvalidFrequencyHz {
            value: frequency_hz,
        });
    }
    let f0 = config.characteristic_frequency_hz()?;
    let normalized_freq = frequency_hz / f0;
    let freq_sq = normalized_freq * normalized_freq;
    let freq_weight = normalize_signed_zero(freq_sq / (1.0 + freq_sq));
    let lateral_sin = effective_lateral_sine(azimuth_deg, elevation_deg);
    let ild_db = normalize_signed_zero(config.max_ild_db * lateral_sin * freq_weight);
    let right_gain_db = normalize_signed_zero(ild_db * 0.5);
    let left_gain_db = normalize_signed_zero(-ild_db * 0.5);
    let right_gain_linear = 10.0_f64.powf(right_gain_db / 20.0);
    let left_gain_linear = 10.0_f64.powf(left_gain_db / 20.0);
    Ok(SimplifiedIldEstimate {
        normalized_freq,
        freq_weight,
        ild_db,
        left_gain_db,
        right_gain_db,
        left_gain_linear,
        right_gain_linear,
    })
}

pub fn evaluate_azimuth_point(
    config: &HrtfModelConfig,
    spec: &AzimuthPointSpec,
) -> Result<AzimuthCueEvaluation, HrtfWoodworthSpecError> {
    spec.validate()?;
    let itd = compute_woodworth_itd(config, spec.azimuth_deg, spec.elevation_deg)?;
    let ild = compute_simplified_ild(
        config,
        spec.azimuth_deg,
        spec.elevation_deg,
        spec.frequency_hz,
    )?;
    let is_rear_hemisphere = spec.azimuth_deg.abs() > 90.0;
    let cone_of_confusion_key = cone_key_from_lateral_rad(itd.lateral_angle_rad);
    Ok(AzimuthCueEvaluation {
        label: spec.label.clone(),
        azimuth_deg: normalize_signed_zero(spec.azimuth_deg),
        elevation_deg: normalize_signed_zero(spec.elevation_deg),
        frequency_hz: spec.frequency_hz,
        itd,
        ild,
        is_rear_hemisphere,
        cone_of_confusion_key,
    })
}

pub fn build_azimuth_ring_evaluations(
    config: &HrtfModelConfig,
    step_deg: f64,
    elevation_deg: f64,
    frequency_hz: f64,
) -> Result<Vec<AzimuthCueEvaluation>, HrtfWoodworthSpecError> {
    config.validate()?;
    if !step_deg.is_finite() || step_deg <= 0.0 || step_deg > 90.0 {
        return Err(HrtfWoodworthSpecError::InvalidRingStepDeg { value: step_deg });
    }
    let mut results = Vec::new();
    let steps = (360.0 / step_deg).floor() as usize;
    for idx in 0..steps {
        let mut az = -180.0 + (idx as f64) * step_deg;
        if az >= 180.0 {
            break;
        }
        az = normalize_signed_zero(az);
        let spec = AzimuthPointSpec {
            label: format!("az_{az:+.1}_el_{elevation_deg:+.1}"),
            azimuth_deg: az,
            elevation_deg,
            frequency_hz,
        };
        results.push(evaluate_azimuth_point(config, &spec)?);
    }
    Ok(results)
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

pub fn verify_observation_batch(
    config: &HrtfModelConfig,
    specs: &[AzimuthPointSpec],
    observations: &BTreeMap<String, AzimuthCueObservation>,
) -> Result<HrtfSpecReport, HrtfWoodworthSpecError> {
    config.validate()?;
    let mut seen_labels = BTreeSet::new();
    let mut checks = BTreeMap::new();
    let mut cone_groups: BTreeMap<i32, BTreeSet<String>> = BTreeMap::new();
    let mut passed_count = 0usize;
    let mut failed_count = 0usize;
    let mut max_abs_itd_micros = 0.0_f64;
    let mut max_abs_ild_db = 0.0_f64;

    for spec in specs {
        spec.validate()?;
        if !seen_labels.insert(spec.label.clone()) {
            return Err(HrtfWoodworthSpecError::DuplicateLabel {
                label: spec.label.clone(),
            });
        }
        let Some(obs) = observations.get(&spec.label) else {
            return Err(HrtfWoodworthSpecError::MissingObservation {
                label: spec.label.clone(),
            });
        };
        if !obs.itd_micros.is_finite() {
            return Err(HrtfWoodworthSpecError::NonFiniteObservation {
                label: spec.label.clone(),
                field: "itd_micros",
            });
        }
        if !obs.ild_db.is_finite() {
            return Err(HrtfWoodworthSpecError::NonFiniteObservation {
                label: spec.label.clone(),
                field: "ild_db",
            });
        }
        let eval = evaluate_azimuth_point(config, spec)?;
        cone_groups
            .entry(eval.cone_of_confusion_key)
            .or_default()
            .insert(eval.label.clone());

        let itd_error_micros = normalize_signed_zero(obs.itd_micros - eval.itd.itd_micros);
        let ild_error_db = normalize_signed_zero(obs.ild_db - eval.ild.ild_db);
        let itd_within_tolerance = itd_error_micros.abs() <= config.tolerance_itd_micros;
        let ild_within_tolerance = ild_error_db.abs() <= config.tolerance_ild_db;
        let passed = itd_within_tolerance && ild_within_tolerance;

        if passed {
            passed_count += 1;
        } else {
            failed_count += 1;
        }
        if eval.itd.itd_micros.abs() > max_abs_itd_micros {
            max_abs_itd_micros = eval.itd.itd_micros.abs();
        }
        if eval.ild.ild_db.abs() > max_abs_ild_db {
            max_abs_ild_db = eval.ild.ild_db.abs();
        }

        let summary_zh = if passed {
            format!(
                "采样点 {} 校验通过：ITD 误差 {:.2} 微秒，ILD 误差 {:.2} dB",
                eval.label, itd_error_micros, ild_error_db
            )
        } else {
            format!(
                "采样点 {} 校验超差：ITD 误差 {:.2} 微秒（上限 {:.2}），ILD 误差 {:.2} dB（上限 {:.2}）",
                eval.label,
                itd_error_micros,
                config.tolerance_itd_micros,
                ild_error_db,
                config.tolerance_ild_db
            )
        };

        checks.insert(
            eval.label.clone(),
            AzimuthSpecCheckResult {
                label: eval.label,
                expected_itd_micros: eval.itd.itd_micros,
                observed_itd_micros: normalize_signed_zero(obs.itd_micros),
                itd_error_micros,
                expected_ild_db: eval.ild.ild_db,
                observed_ild_db: normalize_signed_zero(obs.ild_db),
                ild_error_db,
                itd_within_tolerance,
                ild_within_tolerance,
                passed,
                summary_zh,
            },
        );
    }

    let mut hash = FNV1A_OFFSET_BASIS;
    fnv1a_update(&mut hash, &config.head_radius_meters.to_le_bytes());
    fnv1a_update(&mut hash, &config.speed_of_sound_mps.to_le_bytes());
    fnv1a_update(&mut hash, &config.sample_rate_hz.to_le_bytes());
    fnv1a_update(&mut hash, &config.max_ild_db.to_le_bytes());
    for (label, item) in &checks {
        fnv1a_update(&mut hash, label.as_bytes());
        fnv1a_update(&mut hash, &item.expected_itd_micros.to_le_bytes());
        fnv1a_update(&mut hash, &item.observed_itd_micros.to_le_bytes());
        fnv1a_update(&mut hash, &item.expected_ild_db.to_le_bytes());
        fnv1a_update(&mut hash, &item.observed_ild_db.to_le_bytes());
        fnv1a_update(&mut hash, &[u8::from(item.passed)]);
    }

    Ok(HrtfSpecReport {
        checks,
        passed_count,
        failed_count,
        all_passed: failed_count == 0,
        max_abs_itd_micros,
        max_abs_ild_db,
        cone_groups,
        fingerprint_fnv1a64: hash,
    })
}

#[cfg(test)]
mod tests;
