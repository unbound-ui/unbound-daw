use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq)]
pub enum BinauralHrtfError {
    InvalidParameter { field: &'static str, detail: String },
    InvalidGrid { detail: String },
    InvalidWeights { detail: String },
    EmptyFrequencyTable,
}

impl fmt::Display for BinauralHrtfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidParameter { field, detail } => {
                write!(f, "参数校验失败（{field}）：{detail}")
            }
            Self::InvalidGrid { detail } => {
                write!(f, "方位网格规范无效：{detail}")
            }
            Self::InvalidWeights { detail } => {
                write!(f, "插值权重校验失败：{detail}")
            }
            Self::EmptyFrequencyTable => {
                write!(f, "频段表不能为空，至少需要一个有效频率点")
            }
        }
    }
}

impl std::error::Error for BinauralHrtfError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EarSide {
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HeadAcousticConfig {
    pub head_radius_m: f64,
    pub speed_of_sound_mps: f64,
    pub sample_rate_hz: u32,
    pub reference_distance_m: f64,
}

impl Default for HeadAcousticConfig {
    fn default() -> Self {
        Self {
            head_radius_m: 0.0875,
            speed_of_sound_mps: 343.2,
            sample_rate_hz: 48_000,
            reference_distance_m: 1.5,
        }
    }
}

impl HeadAcousticConfig {
    pub fn validate(&self) -> Result<(), BinauralHrtfError> {
        if !self.head_radius_m.is_finite() || !(0.05..=0.14).contains(&self.head_radius_m) {
            return Err(BinauralHrtfError::InvalidParameter {
                field: "head_radius_m",
                detail: "头半径必须为有限值且位于 0.05 米至 0.14 米之间".to_owned(),
            });
        }
        if !self.speed_of_sound_mps.is_finite()
            || !(300.0..=380.0).contains(&self.speed_of_sound_mps)
        {
            return Err(BinauralHrtfError::InvalidParameter {
                field: "speed_of_sound_mps",
                detail: "声速必须为有限值且位于 300.0 至 380.0 米每秒之间".to_owned(),
            });
        }
        if !(8_000..=384_000).contains(&self.sample_rate_hz) {
            return Err(BinauralHrtfError::InvalidParameter {
                field: "sample_rate_hz",
                detail: "采样率必须位于 8000 至 384000 赫兹之间".to_owned(),
            });
        }
        if !self.reference_distance_m.is_finite()
            || !(0.15..=50.0).contains(&self.reference_distance_m)
        {
            return Err(BinauralHrtfError::InvalidParameter {
                field: "reference_distance_m",
                detail: "参考听音距离必须为有限值且位于 0.15 米至 50.0 米之间".to_owned(),
            });
        }
        Ok(())
    }

    pub fn max_itd_seconds(&self) -> Result<f64, BinauralHrtfError> {
        self.validate()?;
        Ok((self.head_radius_m / self.speed_of_sound_mps) * (PI * 0.5 + 1.0))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct WoodworthItdResult {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub lateral_angle_deg: f64,
    pub itd_seconds: f64,
    pub itd_us: f64,
    pub itd_samples: f64,
    pub max_itd_us: f64,
    pub near_ear: EarSide,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IldBandEntry {
    pub frequency_hz: f64,
    pub normalized_ka: f64,
    pub ild_db: f64,
    pub left_gain_db: f64,
    pub right_gain_db: f64,
    pub head_shadow_attenuation_db: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IldTable {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub lateral_angle_deg: f64,
    pub distance_m: f64,
    pub bands: Vec<IldBandEntry>,
    pub broadband_ild_db: f64,
    pub peak_ild_db: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum GridInterpolationMode {
    Bilinear,
    Trilinear,
    PoleCollapsed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FrontBackAmbiguityZone {
    Clear,
    ConeOfConfusionBoundary,
    MedianPlaneAmbiguity,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HrtfGridSpec {
    pub azimuth_nodes_deg: Vec<f64>,
    pub elevation_nodes_deg: Vec<f64>,
    pub distance_nodes_m: Vec<f64>,
    pub pole_guard_deg: f64,
    pub cone_of_confusion_tolerance_deg: f64,
    pub weight_sum_tolerance: f64,
}

impl Default for HrtfGridSpec {
    fn default() -> Self {
        let mut azimuth_nodes_deg = Vec::with_capacity(24);
        let mut az = -180.0;
        while az < 180.0 {
            azimuth_nodes_deg.push(az);
            az += 15.0;
        }
        let mut elevation_nodes_deg = Vec::with_capacity(13);
        let mut el = -90.0;
        while el <= 90.0 {
            elevation_nodes_deg.push(el);
            el += 15.0;
        }
        Self {
            azimuth_nodes_deg,
            elevation_nodes_deg,
            distance_nodes_m: vec![0.5, 1.5, 3.0],
            pole_guard_deg: 85.0,
            cone_of_confusion_tolerance_deg: 12.0,
            weight_sum_tolerance: 1e-6,
        }
    }
}

impl HrtfGridSpec {
    pub fn validate(&self) -> Result<(), BinauralHrtfError> {
        if self.azimuth_nodes_deg.len() < 2 {
            return Err(BinauralHrtfError::InvalidGrid {
                detail: "方位角网格节点数至少为 2".to_owned(),
            });
        }
        for pair in self.azimuth_nodes_deg.windows(2) {
            if !pair[0].is_finite()
                || !pair[1].is_finite()
                || !(-180.0..=180.0).contains(&pair[0])
                || !(-180.0..=180.0).contains(&pair[1])
            {
                return Err(BinauralHrtfError::InvalidGrid {
                    detail: "方位角网格节点必须为有限值且位于 [-180, 180] 度范围内".to_owned(),
                });
            }
            if pair[1] <= pair[0] {
                return Err(BinauralHrtfError::InvalidGrid {
                    detail: "方位角网格节点必须严格递增".to_owned(),
                });
            }
        }
        if self.elevation_nodes_deg.len() < 2 {
            return Err(BinauralHrtfError::InvalidGrid {
                detail: "仰角网格节点数至少为 2".to_owned(),
            });
        }
        for pair in self.elevation_nodes_deg.windows(2) {
            if !pair[0].is_finite()
                || !pair[1].is_finite()
                || !(-90.0..=90.0).contains(&pair[0])
                || !(-90.0..=90.0).contains(&pair[1])
            {
                return Err(BinauralHrtfError::InvalidGrid {
                    detail: "仰角网格节点必须为有限值且位于 [-90, 90] 度范围内".to_owned(),
                });
            }
            if pair[1] <= pair[0] {
                return Err(BinauralHrtfError::InvalidGrid {
                    detail: "仰角网格节点必须严格递增".to_owned(),
                });
            }
        }
        if self.distance_nodes_m.is_empty() {
            return Err(BinauralHrtfError::InvalidGrid {
                detail: "距离网格节点数至少为 1".to_owned(),
            });
        }
        for (idx, &d) in self.distance_nodes_m.iter().enumerate() {
            if !d.is_finite() || d <= 0.0 {
                return Err(BinauralHrtfError::InvalidGrid {
                    detail: "距离网格节点必须为正有限值".to_owned(),
                });
            }
            if idx > 0 && d <= self.distance_nodes_m[idx - 1] {
                return Err(BinauralHrtfError::InvalidGrid {
                    detail: "距离网格节点必须严格递增".to_owned(),
                });
            }
        }
        if !self.pole_guard_deg.is_finite() || !(70.0..=89.5).contains(&self.pole_guard_deg) {
            return Err(BinauralHrtfError::InvalidGrid {
                detail: "极点保护阈值必须位于 70.0 至 89.5 度之间".to_owned(),
            });
        }
        if !self.cone_of_confusion_tolerance_deg.is_finite()
            || !(1.0..=30.0).contains(&self.cone_of_confusion_tolerance_deg)
        {
            return Err(BinauralHrtfError::InvalidGrid {
                detail: "前后混淆区容差角必须位于 1.0 至 30.0 度之间".to_owned(),
            });
        }
        if !self.weight_sum_tolerance.is_finite()
            || !(1e-9..=1e-2).contains(&self.weight_sum_tolerance)
        {
            return Err(BinauralHrtfError::InvalidGrid {
                detail: "插值权重和容差必须位于 1e-9 至 1e-2 之间".to_owned(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GridNodeWeight {
    pub azimuth_index: usize,
    pub elevation_index: usize,
    pub distance_index: usize,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance_m: f64,
    pub weight: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HrtfGridLookupResult {
    pub normalized_azimuth_deg: f64,
    pub clamped_elevation_deg: f64,
    pub clamped_distance_m: f64,
    pub mode: GridInterpolationMode,
    pub pole_singularity_guarded: bool,
    pub front_back_zone: FrontBackAmbiguityZone,
    pub lateral_angle_deg: f64,
    pub mirror_azimuth_deg: f64,
    pub weights: Vec<GridNodeWeight>,
    pub weight_sum: f64,
    pub weights_valid: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossfeedPreset {
    Bypass,
    Bauer,
    Linkwitz,
    JanMeier,
    Custom,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CrossfeedSpec {
    pub preset: CrossfeedPreset,
    pub lowpass_cutoff_hz: f64,
    pub crossfeed_level_db: f64,
    pub crossfeed_delay_us: f64,
    pub high_shelf_boost_db: f64,
    pub auto_loudness_compensation: bool,
}

impl CrossfeedSpec {
    pub fn from_preset(preset: CrossfeedPreset) -> Self {
        match preset {
            CrossfeedPreset::Bypass => Self {
                preset,
                lowpass_cutoff_hz: 700.0,
                crossfeed_level_db: -120.0,
                crossfeed_delay_us: 0.0,
                high_shelf_boost_db: 0.0,
                auto_loudness_compensation: false,
            },
            CrossfeedPreset::Bauer => Self {
                preset,
                lowpass_cutoff_hz: 700.0,
                crossfeed_level_db: -4.5,
                crossfeed_delay_us: 260.0,
                high_shelf_boost_db: 1.5,
                auto_loudness_compensation: true,
            },
            CrossfeedPreset::Linkwitz => Self {
                preset,
                lowpass_cutoff_hz: 700.0,
                crossfeed_level_db: -6.0,
                crossfeed_delay_us: 300.0,
                high_shelf_boost_db: 1.0,
                auto_loudness_compensation: true,
            },
            CrossfeedPreset::JanMeier => Self {
                preset,
                lowpass_cutoff_hz: 650.0,
                crossfeed_level_db: -9.5,
                crossfeed_delay_us: 220.0,
                high_shelf_boost_db: 0.5,
                auto_loudness_compensation: true,
            },
            CrossfeedPreset::Custom => Self {
                preset,
                lowpass_cutoff_hz: 700.0,
                crossfeed_level_db: -6.0,
                crossfeed_delay_us: 250.0,
                high_shelf_boost_db: 1.0,
                auto_loudness_compensation: true,
            },
        }
    }

    pub fn validate(&self) -> Result<(), BinauralHrtfError> {
        if !self.lowpass_cutoff_hz.is_finite()
            || !(150.0..=2500.0).contains(&self.lowpass_cutoff_hz)
        {
            return Err(BinauralHrtfError::InvalidParameter {
                field: "lowpass_cutoff_hz",
                detail: "交叉馈送低通截止频率必须位于 150.0 至 2500.0 赫兹之间".to_owned(),
            });
        }
        if self.preset != CrossfeedPreset::Bypass
            && (!self.crossfeed_level_db.is_finite()
                || !(-24.0..=-1.0).contains(&self.crossfeed_level_db))
        {
            return Err(BinauralHrtfError::InvalidParameter {
                field: "crossfeed_level_db",
                detail: "启用交叉馈送时串扰电平必须位于 -24.0 至 -1.0 分贝之间".to_owned(),
            });
        }
        if !self.crossfeed_delay_us.is_finite()
            || !(0.0..=1000.0).contains(&self.crossfeed_delay_us)
        {
            return Err(BinauralHrtfError::InvalidParameter {
                field: "crossfeed_delay_us",
                detail: "交叉馈送延迟必须位于 0.0 至 1000.0 微秒之间".to_owned(),
            });
        }
        if !self.high_shelf_boost_db.is_finite()
            || !(-3.0..=6.0).contains(&self.high_shelf_boost_db)
        {
            return Err(BinauralHrtfError::InvalidParameter {
                field: "high_shelf_boost_db",
                detail: "直达通路高频补偿必须位于 -3.0 至 6.0 分贝之间".to_owned(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CrossfeedMatrix2x2 {
    pub preset: CrossfeedPreset,
    pub lowpass_cutoff_hz: f64,
    pub crossfeed_delay_us: f64,
    pub direct_gain: f64,
    pub cross_low_gain: f64,
    pub cross_high_gain_8khz: f64,
    pub loudness_compensation_db: f64,
    pub loudness_compensation_linear: f64,
    pub compensated_direct_gain: f64,
    pub compensated_cross_low_gain: f64,
    pub low_freq_mono_sum_db: f64,
    pub estimated_bass_buildup_db: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CrossfeedFrequencyResponse {
    pub frequency_hz: f64,
    pub direct_magnitude_linear: f64,
    pub cross_magnitude_linear: f64,
    pub cross_phase_rad: f64,
    pub stereo_separation_db: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MonoCompatibilityLevel {
    Excellent,
    Good,
    Caution,
    PhaseCancellationRisk,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BinauralFrequencyPoint {
    pub frequency_hz: f64,
    pub left_magnitude_db: f64,
    pub right_magnitude_db: f64,
    pub ild_db: f64,
    pub inter_ear_phase_deg: f64,
    pub mono_sum_gain_db: f64,
    pub band_correlation: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MonoCompatibilityAssessment {
    pub broadband_correlation: f64,
    pub min_band_correlation: f64,
    pub worst_cancellation_db: f64,
    pub worst_cancellation_freq_hz: f64,
    pub mono_folddown_loss_db: f64,
    pub comb_notch_count: usize,
    pub compatibility_level: MonoCompatibilityLevel,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BinauralAuditConfig {
    pub head: HeadAcousticConfig,
    pub grid: HrtfGridSpec,
    pub crossfeed: CrossfeedSpec,
    pub audit_frequencies_hz: Vec<f64>,
    pub min_acceptable_correlation: f64,
    pub max_acceptable_cancellation_db: f64,
}

impl Default for BinauralAuditConfig {
    fn default() -> Self {
        Self {
            head: HeadAcousticConfig::default(),
            grid: HrtfGridSpec::default(),
            crossfeed: CrossfeedSpec::from_preset(CrossfeedPreset::Linkwitz),
            audit_frequencies_hz: default_ild_frequencies_hz(),
            min_acceptable_correlation: 0.2,
            max_acceptable_cancellation_db: 12.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BinauralAuditReport {
    pub source_azimuth_deg: f64,
    pub source_elevation_deg: f64,
    pub source_distance_m: f64,
    pub itd: WoodworthItdResult,
    pub ild_table: IldTable,
    pub grid_lookup: HrtfGridLookupResult,
    pub crossfeed_matrix: CrossfeedMatrix2x2,
    pub mono_compatibility: MonoCompatibilityAssessment,
    pub frequency_response: Vec<BinauralFrequencyPoint>,
    pub band_mono_sum_db: BTreeMap<u32, f64>,
    pub warning_codes: BTreeSet<String>,
    pub audit_passed: bool,
    pub fingerprint_hex: String,
}

pub fn default_ild_frequencies_hz() -> Vec<f64> {
    vec![125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 12000.0]
}

pub fn normalize_azimuth_deg(azimuth_deg: f64) -> Result<f64, BinauralHrtfError> {
    if !azimuth_deg.is_finite() {
        return Err(BinauralHrtfError::InvalidParameter {
            field: "azimuth_deg",
            detail: "方位角必须为有限数值".to_owned(),
        });
    }
    let mut normalized = ((azimuth_deg + 180.0).rem_euclid(360.0)) - 180.0;
    if (normalized + 180.0).abs() < 1e-12 && azimuth_deg > 0.0 {
        normalized = 180.0;
    }
    if normalized.abs() < 1e-12 {
        normalized = 0.0;
    }
    Ok(normalized)
}

fn validate_elevation_deg(elevation_deg: f64) -> Result<f64, BinauralHrtfError> {
    if !elevation_deg.is_finite() || !(-90.0..=90.0).contains(&elevation_deg) {
        return Err(BinauralHrtfError::InvalidParameter {
            field: "elevation_deg",
            detail: "仰角必须为有限数值且位于 -90.0 至 90.0 度之间".to_owned(),
        });
    }
    Ok(if elevation_deg.abs() < 1e-12 {
        0.0
    } else {
        elevation_deg
    })
}

fn validate_distance_m(distance_m: f64) -> Result<f64, BinauralHrtfError> {
    if !distance_m.is_finite() || distance_m <= 0.0 {
        return Err(BinauralHrtfError::InvalidParameter {
            field: "distance_m",
            detail: "声源距离必须为正有限数值".to_owned(),
        });
    }
    Ok(distance_m)
}

pub fn compute_lateral_angle_deg(
    azimuth_deg: f64,
    elevation_deg: f64,
) -> Result<f64, BinauralHrtfError> {
    let az = normalize_azimuth_deg(azimuth_deg)?;
    let el = validate_elevation_deg(elevation_deg)?;
    let sin_lat = (el.to_radians().cos() * az.to_radians().sin()).clamp(-1.0, 1.0);
    let lateral_deg = sin_lat.asin().to_degrees();
    Ok(if lateral_deg.abs() < 1e-12 {
        0.0
    } else {
        lateral_deg
    })
}

pub fn compute_woodworth_itd(
    azimuth_deg: f64,
    elevation_deg: f64,
    config: &HeadAcousticConfig,
) -> Result<WoodworthItdResult, BinauralHrtfError> {
    config.validate()?;
    let az = normalize_azimuth_deg(azimuth_deg)?;
    let el = validate_elevation_deg(elevation_deg)?;
    let lateral_deg = compute_lateral_angle_deg(az, el)?;
    let lateral_rad = lateral_deg.to_radians();
    let itd_seconds =
        (config.head_radius_m / config.speed_of_sound_mps) * (lateral_rad + lateral_rad.sin());
    let itd_us = itd_seconds * 1_000_000.0;
    let itd_samples = itd_seconds * f64::from(config.sample_rate_hz);
    let max_itd_us = config.max_itd_seconds()? * 1_000_000.0;
    let near_ear = if itd_us > 0.5 {
        EarSide::Right
    } else if itd_us < -0.5 {
        EarSide::Left
    } else {
        EarSide::Center
    };
    Ok(WoodworthItdResult {
        azimuth_deg: az,
        elevation_deg: el,
        lateral_angle_deg: lateral_deg,
        itd_seconds,
        itd_us,
        itd_samples,
        max_itd_us,
        near_ear,
    })
}

pub fn compute_ild_table(
    azimuth_deg: f64,
    elevation_deg: f64,
    distance_m: f64,
    frequencies_hz: &[f64],
    config: &HeadAcousticConfig,
) -> Result<IldTable, BinauralHrtfError> {
    config.validate()?;
    if frequencies_hz.is_empty() {
        return Err(BinauralHrtfError::EmptyFrequencyTable);
    }
    let az = normalize_azimuth_deg(azimuth_deg)?;
    let el = validate_elevation_deg(elevation_deg)?;
    let dist = validate_distance_m(distance_m)?;
    let lateral_deg = compute_lateral_angle_deg(az, el)?;
    let sin_lat = lateral_deg.to_radians().sin();
    let nyquist = f64::from(config.sample_rate_hz) * 0.5;

    let proximity_weight = (1.0 - (dist / config.reference_distance_m).clamp(0.0, 1.0)).max(0.0);
    let d_near = (dist - config.head_radius_m * sin_lat.abs()).max(0.05);
    let d_far = dist + config.head_radius_m * sin_lat.abs();
    let proximity_db = 20.0 * (d_far / d_near).log10() * proximity_weight;

    let mut bands = Vec::with_capacity(frequencies_hz.len());
    let mut sum_ild = 0.0;
    let mut peak_ild = 0.0_f64;

    for &freq in frequencies_hz {
        if !freq.is_finite() || freq <= 0.0 || freq > nyquist {
            return Err(BinauralHrtfError::InvalidParameter {
                field: "frequencies_hz",
                detail: "频率点必须为正有限值且不超过奈奎斯特频率".to_owned(),
            });
        }
        let ka = 2.0 * PI * freq * config.head_radius_m / config.speed_of_sound_mps;
        let diffraction = (ka * ka) / (1.0 + ka * ka);
        let max_shadow_db = 18.0 * diffraction + 2.5 * (ka / (1.0 + ka));
        let signed_prox = if sin_lat > 0.0 {
            proximity_db
        } else if sin_lat < 0.0 {
            -proximity_db
        } else {
            0.0
        };
        let ild_db = sin_lat * max_shadow_db + signed_prox;
        let left_gain_db = -0.5 * ild_db;
        let right_gain_db = 0.5 * ild_db;
        let head_shadow_attenuation_db = ild_db.abs();
        sum_ild += ild_db;
        if head_shadow_attenuation_db > peak_ild {
            peak_ild = head_shadow_attenuation_db;
        }
        bands.push(IldBandEntry {
            frequency_hz: freq,
            normalized_ka: ka,
            ild_db,
            left_gain_db,
            right_gain_db,
            head_shadow_attenuation_db,
        });
    }

    let broadband_ild_db = sum_ild / (bands.len() as f64);
    Ok(IldTable {
        azimuth_deg: az,
        elevation_deg: el,
        lateral_angle_deg: lateral_deg,
        distance_m: dist,
        bands,
        broadband_ild_db,
        peak_ild_db: peak_ild,
    })
}

fn find_linear_bracket(nodes: &[f64], value: f64) -> (usize, usize, f64, f64) {
    let last = nodes.len() - 1;
    if value <= nodes[0] {
        return (0, 0, 0.0, nodes[0]);
    }
    if value >= nodes[last] {
        return (last, last, 0.0, nodes[last]);
    }
    for i in 0..last {
        if value >= nodes[i] && value <= nodes[i + 1] {
            let span = nodes[i + 1] - nodes[i];
            let t = if span > 0.0 {
                ((value - nodes[i]) / span).clamp(0.0, 1.0)
            } else {
                0.0
            };
            return (i, i + 1, t, value);
        }
    }
    (last, last, 0.0, nodes[last])
}

fn find_azimuth_bracket(nodes: &[f64], az: f64) -> (usize, usize, f64) {
    let n = nodes.len();
    for i in 0..(n - 1) {
        if az >= nodes[i] && az <= nodes[i + 1] {
            let span = nodes[i + 1] - nodes[i];
            let t = if span > 0.0 {
                ((az - nodes[i]) / span).clamp(0.0, 1.0)
            } else {
                0.0
            };
            return (i, i + 1, t);
        }
    }
    let seam_span = (nodes[0] + 360.0) - nodes[n - 1];
    if seam_span <= 1e-12 {
        return (n - 1, 0, 0.0);
    }
    let offset = if az >= nodes[n - 1] {
        az - nodes[n - 1]
    } else {
        (az + 360.0) - nodes[n - 1]
    };
    let t = (offset / seam_span).clamp(0.0, 1.0);
    (n - 1, 0, t)
}

pub fn validate_interpolation_weights(
    weights: &[GridNodeWeight],
    tolerance: f64,
) -> Result<f64, BinauralHrtfError> {
    if weights.is_empty() {
        return Err(BinauralHrtfError::InvalidWeights {
            detail: "插值权重列表不能为空".to_owned(),
        });
    }
    if !tolerance.is_finite() || tolerance <= 0.0 {
        return Err(BinauralHrtfError::InvalidWeights {
            detail: "权重校验容差必须为正有限值".to_owned(),
        });
    }
    let mut sum = 0.0;
    for entry in weights {
        if !entry.weight.is_finite() {
            return Err(BinauralHrtfError::InvalidWeights {
                detail: "检测到非有限插值权重".to_owned(),
            });
        }
        if entry.weight < -tolerance || entry.weight > 1.0 + tolerance {
            return Err(BinauralHrtfError::InvalidWeights {
                detail: "单个节点插值权重超出 [0, 1] 合法区间".to_owned(),
            });
        }
        sum += entry.weight;
    }
    if (sum - 1.0).abs() > tolerance {
        return Err(BinauralHrtfError::InvalidWeights {
            detail: format!("插值权重总和 {sum:.8} 偏离 1.0 超出容差 {tolerance:.2e}"),
        });
    }
    Ok(sum)
}

pub fn lookup_hrtf_grid(
    azimuth_deg: f64,
    elevation_deg: f64,
    distance_m: f64,
    grid: &HrtfGridSpec,
) -> Result<HrtfGridLookupResult, BinauralHrtfError> {
    grid.validate()?;
    let az = normalize_azimuth_deg(azimuth_deg)?;
    let el = validate_elevation_deg(elevation_deg)?;
    let dist = validate_distance_m(distance_m)?;
    let lateral_angle_deg = compute_lateral_angle_deg(az, el)?;

    let mirror_raw = if az >= 0.0 { 180.0 - az } else { -180.0 - az };
    let mirror_azimuth_deg = normalize_azimuth_deg(mirror_raw)?;

    let pole_singularity_guarded = el.abs() >= grid.pole_guard_deg;
    let front_back_zone = if pole_singularity_guarded
        || az.abs() <= grid.cone_of_confusion_tolerance_deg
        || (180.0 - az.abs()) <= grid.cone_of_confusion_tolerance_deg
    {
        FrontBackAmbiguityZone::MedianPlaneAmbiguity
    } else if (az.abs() - 90.0).abs() <= grid.cone_of_confusion_tolerance_deg {
        FrontBackAmbiguityZone::Clear
    } else {
        FrontBackAmbiguityZone::ConeOfConfusionBoundary
    };

    let (d0, d1, td, clamped_distance_m) = find_linear_bracket(&grid.distance_nodes_m, dist);
    let (e0, e1, te, clamped_elevation_deg) = find_linear_bracket(&grid.elevation_nodes_deg, el);

    let (mode, weights) = if pole_singularity_guarded {
        let pole_el_idx = if el >= 0.0 {
            grid.elevation_nodes_deg.len() - 1
        } else {
            0
        };
        let mut pole_weights = Vec::new();
        if d0 == d1 {
            pole_weights.push(GridNodeWeight {
                azimuth_index: 0,
                elevation_index: pole_el_idx,
                distance_index: d0,
                azimuth_deg: grid.azimuth_nodes_deg[0],
                elevation_deg: grid.elevation_nodes_deg[pole_el_idx],
                distance_m: grid.distance_nodes_m[d0],
                weight: 1.0,
            });
        } else {
            pole_weights.push(GridNodeWeight {
                azimuth_index: 0,
                elevation_index: pole_el_idx,
                distance_index: d0,
                azimuth_deg: grid.azimuth_nodes_deg[0],
                elevation_deg: grid.elevation_nodes_deg[pole_el_idx],
                distance_m: grid.distance_nodes_m[d0],
                weight: 1.0 - td,
            });
            pole_weights.push(GridNodeWeight {
                azimuth_index: 0,
                elevation_index: pole_el_idx,
                distance_index: d1,
                azimuth_deg: grid.azimuth_nodes_deg[0],
                elevation_deg: grid.elevation_nodes_deg[pole_el_idx],
                distance_m: grid.distance_nodes_m[d1],
                weight: td,
            });
        }
        (GridInterpolationMode::PoleCollapsed, pole_weights)
    } else {
        let (a0, a1, ta) = find_azimuth_bracket(&grid.azimuth_nodes_deg, az);
        let az_pairs = [(a0, 1.0 - ta), (a1, ta)];
        let el_pairs = if e0 == e1 {
            vec![(e0, 1.0)]
        } else {
            vec![(e0, 1.0 - te), (e1, te)]
        };
        let dist_pairs = if grid.distance_nodes_m.len() == 1 || d0 == d1 {
            vec![(d0, 1.0)]
        } else {
            vec![(d0, 1.0 - td), (d1, td)]
        };
        let mode = if grid.distance_nodes_m.len() >= 2 {
            GridInterpolationMode::Trilinear
        } else {
            GridInterpolationMode::Bilinear
        };
        let mut combined: BTreeMap<(usize, usize, usize), f64> = BTreeMap::new();
        for &(ai, wa) in &az_pairs {
            for &(ei, we) in &el_pairs {
                for &(di, wd) in &dist_pairs {
                    let w = wa * we * wd;
                    if w > 0.0 {
                        *combined.entry((ai, ei, di)).or_insert(0.0) += w;
                    }
                }
            }
        }
        let mut node_weights = Vec::with_capacity(combined.len());
        for ((ai, ei, di), weight) in combined {
            node_weights.push(GridNodeWeight {
                azimuth_index: ai,
                elevation_index: ei,
                distance_index: di,
                azimuth_deg: grid.azimuth_nodes_deg[ai],
                elevation_deg: grid.elevation_nodes_deg[ei],
                distance_m: grid.distance_nodes_m[di],
                weight,
            });
        }
        (mode, node_weights)
    };

    let weight_sum = validate_interpolation_weights(&weights, grid.weight_sum_tolerance)?;
    Ok(HrtfGridLookupResult {
        normalized_azimuth_deg: az,
        clamped_elevation_deg,
        clamped_distance_m,
        mode,
        pole_singularity_guarded,
        front_back_zone,
        lateral_angle_deg,
        mirror_azimuth_deg,
        weights,
        weight_sum,
        weights_valid: true,
    })
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn linear_to_db(linear: f64) -> f64 {
    20.0 * linear.max(1e-12).log10()
}

pub fn build_crossfeed_matrix(
    spec: &CrossfeedSpec,
) -> Result<CrossfeedMatrix2x2, BinauralHrtfError> {
    spec.validate()?;
    if spec.preset == CrossfeedPreset::Bypass {
        return Ok(CrossfeedMatrix2x2 {
            preset: spec.preset,
            lowpass_cutoff_hz: spec.lowpass_cutoff_hz,
            crossfeed_delay_us: 0.0,
            direct_gain: 1.0,
            cross_low_gain: 0.0,
            cross_high_gain_8khz: 0.0,
            loudness_compensation_db: 0.0,
            loudness_compensation_linear: 1.0,
            compensated_direct_gain: 1.0,
            compensated_cross_low_gain: 0.0,
            low_freq_mono_sum_db: 0.0,
            estimated_bass_buildup_db: 0.0,
        });
    }
    let direct_gain = 1.0;
    let cross_low_gain = db_to_linear(spec.crossfeed_level_db);
    let ratio_8k = 8000.0 / spec.lowpass_cutoff_hz;
    let cross_high_gain_8khz = cross_low_gain / (1.0 + ratio_8k * ratio_8k).sqrt();
    let estimated_bass_buildup_db = linear_to_db(direct_gain + cross_low_gain);
    let energy_rms = (direct_gain * direct_gain + cross_low_gain * cross_low_gain).sqrt();
    let loudness_compensation_linear = if spec.auto_loudness_compensation {
        1.0 / energy_rms
    } else {
        1.0
    };
    let loudness_compensation_db = linear_to_db(loudness_compensation_linear);
    let compensated_direct_gain = direct_gain * loudness_compensation_linear;
    let compensated_cross_low_gain = cross_low_gain * loudness_compensation_linear;
    let low_freq_mono_sum_db = linear_to_db(compensated_direct_gain + compensated_cross_low_gain);

    Ok(CrossfeedMatrix2x2 {
        preset: spec.preset,
        lowpass_cutoff_hz: spec.lowpass_cutoff_hz,
        crossfeed_delay_us: spec.crossfeed_delay_us,
        direct_gain,
        cross_low_gain,
        cross_high_gain_8khz,
        loudness_compensation_db,
        loudness_compensation_linear,
        compensated_direct_gain,
        compensated_cross_low_gain,
        low_freq_mono_sum_db,
        estimated_bass_buildup_db,
    })
}

pub fn evaluate_crossfeed_frequency(
    spec: &CrossfeedSpec,
    frequency_hz: f64,
) -> Result<CrossfeedFrequencyResponse, BinauralHrtfError> {
    spec.validate()?;
    if !frequency_hz.is_finite() || frequency_hz <= 0.0 {
        return Err(BinauralHrtfError::InvalidParameter {
            field: "frequency_hz",
            detail: "评估频率必须为正有限值".to_owned(),
        });
    }
    let matrix = build_crossfeed_matrix(spec)?;
    if spec.preset == CrossfeedPreset::Bypass {
        return Ok(CrossfeedFrequencyResponse {
            frequency_hz,
            direct_magnitude_linear: 1.0,
            cross_magnitude_linear: 0.0,
            cross_phase_rad: 0.0,
            stereo_separation_db: 120.0,
        });
    }
    let ratio = frequency_hz / spec.lowpass_cutoff_hz;
    let lp_mag = 1.0 / (1.0 + ratio * ratio).sqrt();
    let shelf_blend = (ratio * ratio) / (1.0 + ratio * ratio);
    let shelf_linear = db_to_linear(spec.high_shelf_boost_db * shelf_blend);
    let direct_magnitude_linear = matrix.compensated_direct_gain * shelf_linear;
    let cross_magnitude_linear = matrix.compensated_cross_low_gain * lp_mag;
    let delay_s = spec.crossfeed_delay_us * 1e-6;
    let cross_phase_rad = -ratio.atan() - 2.0 * PI * frequency_hz * delay_s;
    let stereo_separation_db =
        linear_to_db(direct_magnitude_linear / cross_magnitude_linear.max(1e-6));
    Ok(CrossfeedFrequencyResponse {
        frequency_hz,
        direct_magnitude_linear,
        cross_magnitude_linear,
        cross_phase_rad,
        stereo_separation_db,
    })
}

#[derive(Clone, Copy)]
struct Complex {
    re: f64,
    im: f64,
}

impl Complex {
    fn from_polar(mag: f64, phase_rad: f64) -> Self {
        Self {
            re: mag * phase_rad.cos(),
            im: mag * phase_rad.sin(),
        }
    }

    fn add(self, other: Self) -> Self {
        Self {
            re: self.re + other.re,
            im: self.im + other.im,
        }
    }

    fn mul(self, other: Self) -> Self {
        Self {
            re: self.re * other.re - self.im * other.im,
            im: self.re * other.im + self.im * other.re,
        }
    }

    fn mag(self) -> f64 {
        (self.re * self.re + self.im * self.im).sqrt()
    }

    fn arg(self) -> f64 {
        self.im.atan2(self.re)
    }
}

fn wrap_phase_deg(deg: f64) -> f64 {
    let mut wrapped = ((deg + 180.0).rem_euclid(360.0)) - 180.0;
    if wrapped.abs() < 1e-12 {
        wrapped = 0.0;
    }
    wrapped
}

pub fn evaluate_mono_compatibility(
    points: &[BinauralFrequencyPoint],
) -> Result<MonoCompatibilityAssessment, BinauralHrtfError> {
    if points.is_empty() {
        return Err(BinauralHrtfError::EmptyFrequencyTable);
    }
    let mut corr_sum = 0.0;
    let mut min_corr = f64::INFINITY;
    let mut worst_cancel_db = f64::INFINITY;
    let mut worst_cancel_freq = points[0].frequency_hz;
    let mut comb_notch_count = 0usize;
    let mut stereo_power_sum = 0.0;
    let mut mono_power_sum = 0.0;

    for pt in points {
        if !pt.frequency_hz.is_finite()
            || !pt.band_correlation.is_finite()
            || !pt.mono_sum_gain_db.is_finite()
        {
            return Err(BinauralHrtfError::InvalidParameter {
                field: "points",
                detail: "双耳频响点包含非有限数值".to_owned(),
            });
        }
        corr_sum += pt.band_correlation;
        if pt.band_correlation < min_corr {
            min_corr = pt.band_correlation;
        }
        if pt.mono_sum_gain_db < worst_cancel_db {
            worst_cancel_db = pt.mono_sum_gain_db;
            worst_cancel_freq = pt.frequency_hz;
        }
        if pt.mono_sum_gain_db <= -6.0 || pt.band_correlation < 0.0 {
            comb_notch_count += 1;
        }
        let l_lin = db_to_linear(pt.left_magnitude_db);
        let r_lin = db_to_linear(pt.right_magnitude_db);
        let mono_lin = db_to_linear(pt.mono_sum_gain_db);
        stereo_power_sum += 0.5 * (l_lin * l_lin + r_lin * r_lin);
        mono_power_sum += mono_lin * mono_lin;
    }

    let broadband_correlation = (corr_sum / (points.len() as f64)).clamp(-1.0, 1.0);
    let stereo_rms = (stereo_power_sum / (points.len() as f64)).sqrt();
    let mono_rms = (mono_power_sum / (points.len() as f64)).sqrt();
    let mono_folddown_loss_db = (linear_to_db(stereo_rms) - linear_to_db(mono_rms)).max(0.0);

    let compatibility_level = if broadband_correlation >= 0.75 && worst_cancel_db > -3.0 {
        MonoCompatibilityLevel::Excellent
    } else if broadband_correlation >= 0.45 && worst_cancel_db > -6.0 {
        MonoCompatibilityLevel::Good
    } else if broadband_correlation >= 0.15 && worst_cancel_db > -12.0 {
        MonoCompatibilityLevel::Caution
    } else {
        MonoCompatibilityLevel::PhaseCancellationRisk
    };

    Ok(MonoCompatibilityAssessment {
        broadband_correlation,
        min_band_correlation: min_corr.clamp(-1.0, 1.0),
        worst_cancellation_db: worst_cancel_db,
        worst_cancellation_freq_hz: worst_cancel_freq,
        mono_folddown_loss_db,
        comb_notch_count,
        compatibility_level,
    })
}

fn compute_audit_fingerprint(
    az: f64,
    el: f64,
    dist: f64,
    itd_us: f64,
    corr: f64,
    points: &[BinauralFrequencyPoint],
    warnings: &BTreeSet<String>,
) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    let prime: u64 = 0x100000001b3;
    let mut feed_i64 = |val: i64| {
        for b in val.to_le_bytes() {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(prime);
        }
    };
    feed_i64((az * 1000.0).round() as i64);
    feed_i64((el * 1000.0).round() as i64);
    feed_i64((dist * 1000.0).round() as i64);
    feed_i64((itd_us * 100.0).round() as i64);
    feed_i64((corr * 10000.0).round() as i64);
    for pt in points {
        feed_i64((pt.frequency_hz * 10.0).round() as i64);
        feed_i64((pt.left_magnitude_db * 100.0).round() as i64);
        feed_i64((pt.right_magnitude_db * 100.0).round() as i64);
        feed_i64((pt.mono_sum_gain_db * 100.0).round() as i64);
    }
    for code in warnings {
        for b in code.as_bytes() {
            hash ^= u64::from(*b);
            hash = hash.wrapping_mul(prime);
        }
    }
    format!("{hash:016x}")
}

pub fn run_binaural_hrtf_audit(
    azimuth_deg: f64,
    elevation_deg: f64,
    distance_m: f64,
    config: &BinauralAuditConfig,
) -> Result<BinauralAuditReport, BinauralHrtfError> {
    if !config.min_acceptable_correlation.is_finite()
        || !(-1.0..=1.0).contains(&config.min_acceptable_correlation)
    {
        return Err(BinauralHrtfError::InvalidParameter {
            field: "min_acceptable_correlation",
            detail: "最低可接受相关系数必须位于 -1.0 至 1.0 之间".to_owned(),
        });
    }
    if !config.max_acceptable_cancellation_db.is_finite()
        || !(0.5..=40.0).contains(&config.max_acceptable_cancellation_db)
    {
        return Err(BinauralHrtfError::InvalidParameter {
            field: "max_acceptable_cancellation_db",
            detail: "最大可接受单声道抵消深度必须位于 0.5 至 40.0 分贝之间".to_owned(),
        });
    }

    let itd = compute_woodworth_itd(azimuth_deg, elevation_deg, &config.head)?;
    let ild_table = compute_ild_table(
        azimuth_deg,
        elevation_deg,
        distance_m,
        &config.audit_frequencies_hz,
        &config.head,
    )?;
    let grid_lookup = lookup_hrtf_grid(azimuth_deg, elevation_deg, distance_m, &config.grid)?;
    let crossfeed_matrix = build_crossfeed_matrix(&config.crossfeed)?;

    let mut frequency_response = Vec::with_capacity(ild_table.bands.len());
    let mut band_mono_sum_db = BTreeMap::new();

    for band in &ild_table.bands {
        let cf_resp = evaluate_crossfeed_frequency(&config.crossfeed, band.frequency_hz)?;
        let g_l = db_to_linear(band.left_gain_db);
        let g_r = db_to_linear(band.right_gain_db);
        let (phase_l, phase_r) = if itd.itd_seconds >= 0.0 {
            (-2.0 * PI * band.frequency_hz * itd.itd_seconds, 0.0)
        } else {
            (0.0, -2.0 * PI * band.frequency_hz * (-itd.itd_seconds))
        };
        let x_l = Complex::from_polar(g_l, phase_l);
        let x_r = Complex::from_polar(g_r, phase_r);
        let h_dir = Complex::from_polar(cf_resp.direct_magnitude_linear, 0.0);
        let h_cross = Complex::from_polar(cf_resp.cross_magnitude_linear, cf_resp.cross_phase_rad);

        let y_l = h_dir.mul(x_l).add(h_cross.mul(x_r));
        let y_r = h_dir.mul(x_r).add(h_cross.mul(x_l));

        let mag_l = y_l.mag();
        let mag_r = y_r.mag();
        let left_magnitude_db = linear_to_db(mag_l);
        let right_magnitude_db = linear_to_db(mag_r);
        let ild_db = right_magnitude_db - left_magnitude_db;
        let inter_ear_phase_deg = wrap_phase_deg((y_r.arg() - y_l.arg()).to_degrees());

        let mono_sum = Complex {
            re: 0.5 * (y_l.re + y_r.re),
            im: 0.5 * (y_l.im + y_r.im),
        };
        let mono_sum_gain_db = linear_to_db(mono_sum.mag());
        let denom = (mag_l * mag_r).max(1e-12);
        let band_correlation = ((y_l.re * y_r.re + y_l.im * y_r.im) / denom).clamp(-1.0, 1.0);

        band_mono_sum_db.insert(band.frequency_hz.round() as u32, mono_sum_gain_db);
        frequency_response.push(BinauralFrequencyPoint {
            frequency_hz: band.frequency_hz,
            left_magnitude_db,
            right_magnitude_db,
            ild_db,
            inter_ear_phase_deg,
            mono_sum_gain_db,
            band_correlation,
        });
    }

    let mono_compatibility = evaluate_mono_compatibility(&frequency_response)?;
    let mut warning_codes = BTreeSet::new();
    if grid_lookup.pole_singularity_guarded {
        warning_codes.insert("POLE_SINGULARITY_GUARDED".to_owned());
    }
    if grid_lookup.front_back_zone != FrontBackAmbiguityZone::Clear {
        warning_codes.insert("FRONT_BACK_CONFUSION_ZONE".to_owned());
    }
    if mono_compatibility.broadband_correlation < config.min_acceptable_correlation {
        warning_codes.insert("LOW_MONO_CORRELATION".to_owned());
    }
    if mono_compatibility.worst_cancellation_db < -config.max_acceptable_cancellation_db {
        warning_codes.insert("EXCESSIVE_COMB_CANCELLATION".to_owned());
    }
    if !config.crossfeed.auto_loudness_compensation
        && crossfeed_matrix.estimated_bass_buildup_db > 1.5
    {
        warning_codes.insert("UNCOMPENSATED_CROSSFEED_BASS_BUILDUP".to_owned());
    }

    let audit_passed = mono_compatibility.broadband_correlation
        >= config.min_acceptable_correlation
        && mono_compatibility.worst_cancellation_db >= -config.max_acceptable_cancellation_db
        && grid_lookup.weights_valid;

    let fingerprint_hex = compute_audit_fingerprint(
        itd.azimuth_deg,
        itd.elevation_deg,
        ild_table.distance_m,
        itd.itd_us,
        mono_compatibility.broadband_correlation,
        &frequency_response,
        &warning_codes,
    );

    Ok(BinauralAuditReport {
        source_azimuth_deg: itd.azimuth_deg,
        source_elevation_deg: itd.elevation_deg,
        source_distance_m: ild_table.distance_m,
        itd,
        ild_table,
        grid_lookup,
        crossfeed_matrix,
        mono_compatibility,
        frequency_response,
        band_mono_sum_db,
        warning_codes,
        audit_passed,
        fingerprint_hex,
    })
}
