use core::f64::consts::PI;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_HEAD_RADIUS_M: f64 = 0.0875;
const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const DEFAULT_NEARFIELD_RATIO_THRESHOLD: f64 = 10.0;
const DEFAULT_MIN_DISTANCE_RATIO: f64 = 1.05;
const DEFAULT_MAX_ILD_DB: f64 = 24.0;
const DEFAULT_OPEN_CUTOFF_HZ: f64 = 18_000.0;
const DEFAULT_SHADOWED_CUTOFF_HZ: f64 = 1_400.0;
const DEFAULT_NEARFIELD_CUTOFF_FLOOR_HZ: f64 = 900.0;
const DEFAULT_SYMMETRY_TOLERANCE_MS: f64 = 1e-6;
const DEFAULT_SYMMETRY_TOLERANCE_DB: f64 = 1e-6;
const DEFAULT_SYMMETRY_TOLERANCE_HZ: f64 = 1e-3;
const PROBE_FREQUENCY_HZ: f64 = 4_000.0;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_HEAD_RADIUS_M: f64 = 0.25;
const MIN_HEAD_RADIUS_M: f64 = 0.03;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BinauralEar {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NearfieldCompensationMode {
    FarFieldWoodworth,
    SphericalNearField,
    HybridDistanceRatio,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BinauralNearfieldConfig {
    pub head_radius_m: f64,
    pub speed_of_sound_mps: f64,
    pub sample_rate_hz: u32,
    pub nearfield_ratio_threshold: f64,
    pub min_distance_ratio: f64,
    pub max_ild_db: f64,
    pub open_cutoff_hz: f64,
    pub shadowed_cutoff_hz: f64,
    pub nearfield_cutoff_floor_hz: f64,
    pub symmetry_tolerance_ms: f64,
    pub symmetry_tolerance_db: f64,
    pub symmetry_tolerance_hz: f64,
    pub band_centers_hz: Vec<u32>,
    pub mode: NearfieldCompensationMode,
}

impl Default for BinauralNearfieldConfig {
    fn default() -> Self {
        Self {
            head_radius_m: DEFAULT_HEAD_RADIUS_M,
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            nearfield_ratio_threshold: DEFAULT_NEARFIELD_RATIO_THRESHOLD,
            min_distance_ratio: DEFAULT_MIN_DISTANCE_RATIO,
            max_ild_db: DEFAULT_MAX_ILD_DB,
            open_cutoff_hz: DEFAULT_OPEN_CUTOFF_HZ,
            shadowed_cutoff_hz: DEFAULT_SHADOWED_CUTOFF_HZ,
            nearfield_cutoff_floor_hz: DEFAULT_NEARFIELD_CUTOFF_FLOOR_HZ,
            symmetry_tolerance_ms: DEFAULT_SYMMETRY_TOLERANCE_MS,
            symmetry_tolerance_db: DEFAULT_SYMMETRY_TOLERANCE_DB,
            symmetry_tolerance_hz: DEFAULT_SYMMETRY_TOLERANCE_HZ,
            band_centers_hz: vec![250, 500, 1_000, 2_000, 3_000, 6_000, 10_000],
            mode: NearfieldCompensationMode::HybridDistanceRatio,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NearfieldSourcePose {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance_m: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ItdDelayResult {
    pub lateral_angle_rad: f64,
    pub woodworth_itd_ms: f64,
    pub nearfield_ratio: f64,
    pub nearfield_correction_factor: f64,
    pub effective_itd_ms: f64,
    pub effective_itd_samples: f64,
    pub left_distance_m: f64,
    pub right_distance_m: f64,
    pub left_delay_ms: f64,
    pub right_delay_ms: f64,
    pub left_delay_samples: f64,
    pub right_delay_samples: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BandIldResult {
    pub frequency_hz: u32,
    pub ka_parameter: f64,
    pub farfield_ild_db: f64,
    pub nearfield_bonus_db: f64,
    pub total_ild_db: f64,
    pub left_gain_linear: f64,
    pub right_gain_linear: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeadShadowFilterSpec {
    pub ear: BinauralEar,
    pub cutoff_hz: f64,
    pub one_pole_alpha: f64,
    pub attenuation_at_4khz_db: f64,
    pub compensation_shelf_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BinauralNearfieldFrame {
    pub pose: NearfieldSourcePose,
    pub itd: ItdDelayResult,
    pub band_ild: BTreeMap<u32, BandIldResult>,
    pub left_shadow: HeadShadowFilterSpec,
    pub right_shadow: HeadShadowFilterSpec,
    pub energy_balance_ratio: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SymmetryConservationReport {
    pub zero_azimuth_itd_delta_ms: f64,
    pub zero_azimuth_max_ild_delta_db: f64,
    pub zero_azimuth_cutoff_delta_hz: f64,
    pub mirror_itd_error_ms: f64,
    pub mirror_max_ild_error_db: f64,
    pub mirror_cutoff_error_hz: f64,
    pub violated_bands_hz: BTreeSet<u32>,
    pub is_conserved: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinauralSpecError {
    pub code: &'static str,
    pub message: String,
}

impl BinauralSpecError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for BinauralSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)
    }
}

impl std::error::Error for BinauralSpecError {}

pub fn validate_config(config: &BinauralNearfieldConfig) -> Result<(), BinauralSpecError> {
    if !config.head_radius_m.is_finite()
        || config.head_radius_m < MIN_HEAD_RADIUS_M
        || config.head_radius_m > MAX_HEAD_RADIUS_M
    {
        return Err(BinauralSpecError::new(
            "INVALID_HEAD_RADIUS",
            "头模半径必须是有限数值且位于 0.03 米至 0.25 米之间",
        ));
    }
    if !config.speed_of_sound_mps.is_finite()
        || config.speed_of_sound_mps < 200.0
        || config.speed_of_sound_mps > 500.0
    {
        return Err(BinauralSpecError::new(
            "INVALID_SPEED_OF_SOUND",
            "声速必须是有限数值且位于 200 米/秒至 500 米/秒之间",
        ));
    }
    if config.sample_rate_hz < MIN_SAMPLE_RATE_HZ || config.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(BinauralSpecError::new(
            "INVALID_SAMPLE_RATE",
            "采样率必须位于 8000 Hz 至 384000 Hz 之间",
        ));
    }
    if !config.min_distance_ratio.is_finite() || config.min_distance_ratio <= 1.0 {
        return Err(BinauralSpecError::new(
            "INVALID_MIN_DISTANCE_RATIO",
            "最小距离与头半径比值必须大于 1.0",
        ));
    }
    if !config.nearfield_ratio_threshold.is_finite()
        || config.nearfield_ratio_threshold <= config.min_distance_ratio
    {
        return Err(BinauralSpecError::new(
            "INVALID_NEARFIELD_THRESHOLD",
            "近场阈值比值必须大于最小距离与头半径比值",
        ));
    }
    if !config.max_ild_db.is_finite() || config.max_ild_db <= 0.0 || config.max_ild_db > 48.0 {
        return Err(BinauralSpecError::new(
            "INVALID_MAX_ILD",
            "最大耳间声级差上限必须位于 0 dB 以上且不超过 48 dB",
        ));
    }
    if !config.nearfield_cutoff_floor_hz.is_finite()
        || !config.shadowed_cutoff_hz.is_finite()
        || !config.open_cutoff_hz.is_finite()
        || config.nearfield_cutoff_floor_hz < 100.0
        || config.shadowed_cutoff_hz < config.nearfield_cutoff_floor_hz
        || config.open_cutoff_hz <= config.shadowed_cutoff_hz
    {
        return Err(BinauralSpecError::new(
            "INVALID_CUTOFF_RANGE",
            "头影低通截止频率必须满足 100 Hz <= 近场下限 <= 阴影截止 < 开放截止",
        ));
    }
    let nyquist = f64::from(config.sample_rate_hz) * 0.5;
    if config.open_cutoff_hz >= nyquist {
        return Err(BinauralSpecError::new(
            "CUTOFF_EXCEEDS_NYQUIST",
            "开放截止频率必须严格低于奈奎斯特频率",
        ));
    }
    if !config.symmetry_tolerance_ms.is_finite()
        || config.symmetry_tolerance_ms < 0.0
        || !config.symmetry_tolerance_db.is_finite()
        || config.symmetry_tolerance_db < 0.0
        || !config.symmetry_tolerance_hz.is_finite()
        || config.symmetry_tolerance_hz < 0.0
    {
        return Err(BinauralSpecError::new(
            "INVALID_TOLERANCE",
            "对称性守恒容差必须为非负有限数值",
        ));
    }
    if config.band_centers_hz.is_empty() {
        return Err(BinauralSpecError::new(
            "EMPTY_BAND_CENTERS",
            "耳间声级差频带中心列表不能为空",
        ));
    }
    let mut seen = BTreeSet::new();
    for &freq in &config.band_centers_hz {
        if freq == 0 || f64::from(freq) >= nyquist {
            return Err(BinauralSpecError::new(
                "INVALID_BAND_FREQUENCY",
                "频带中心频率必须大于 0 Hz 且严格低于奈奎斯特频率",
            ));
        }
        if !seen.insert(freq) {
            return Err(BinauralSpecError::new(
                "DUPLICATE_BAND_FREQUENCY",
                "频带中心频率列表不能包含重复项",
            ));
        }
    }
    Ok(())
}

pub fn validate_pose(
    config: &BinauralNearfieldConfig,
    pose: &NearfieldSourcePose,
) -> Result<(), BinauralSpecError> {
    if !pose.azimuth_deg.is_finite() || pose.azimuth_deg < -180.0 || pose.azimuth_deg > 180.0 {
        return Err(BinauralSpecError::new(
            "INVALID_AZIMUTH",
            "声源方位角必须是有限数值且位于 -180 度至 180 度之间",
        ));
    }
    if !pose.elevation_deg.is_finite() || pose.elevation_deg < -90.0 || pose.elevation_deg > 90.0 {
        return Err(BinauralSpecError::new(
            "INVALID_ELEVATION",
            "声源俯仰角必须是有限数值且位于 -90 度至 90 度之间",
        ));
    }
    let min_distance = config.head_radius_m * config.min_distance_ratio;
    if !pose.distance_m.is_finite() || pose.distance_m < min_distance {
        return Err(BinauralSpecError::new(
            "INVALID_DISTANCE",
            "声源距离必须是有限数值且不小于最小近场安全距离",
        ));
    }
    Ok(())
}

fn lateral_signed_angle_rad(azimuth_deg: f64, elevation_deg: f64) -> f64 {
    let az_rad = azimuth_deg.to_radians();
    let el_rad = elevation_deg.to_radians();
    let projected = (az_rad.sin() * el_rad.cos()).clamp(-1.0, 1.0);
    projected.asin()
}

fn compute_ear_distances(
    config: &BinauralNearfieldConfig,
    pose: &NearfieldSourcePose,
) -> (f64, f64) {
    let r = pose.distance_m;
    let a = config.head_radius_m;
    let az_rad = pose.azimuth_deg.to_radians();
    let el_rad = pose.elevation_deg.to_radians();
    let sin_lat = (az_rad.sin() * el_rad.cos()).clamp(-1.0, 1.0);
    let left_sq = (r * r + a * a + 2.0 * r * a * sin_lat).max(1e-12);
    let right_sq = (r * r + a * a - 2.0 * r * a * sin_lat).max(1e-12);
    (left_sq.sqrt(), right_sq.sqrt())
}

pub fn compute_itd_delay(
    config: &BinauralNearfieldConfig,
    pose: &NearfieldSourcePose,
) -> Result<ItdDelayResult, BinauralSpecError> {
    validate_config(config)?;
    validate_pose(config, pose)?;

    let a = config.head_radius_m;
    let c = config.speed_of_sound_mps;
    let fs = f64::from(config.sample_rate_hz);

    let lateral_angle_rad = lateral_signed_angle_rad(pose.azimuth_deg, pose.elevation_deg);
    let abs_theta = lateral_angle_rad.abs();
    let sign = if abs_theta <= 1e-15 {
        0.0
    } else if lateral_angle_rad > 0.0 {
        1.0
    } else {
        -1.0
    };

    let woodworth_itd_sec = sign * (a / c) * (abs_theta.sin() + abs_theta);
    let woodworth_itd_ms = woodworth_itd_sec * 1_000.0;

    let (left_distance_m, right_distance_m) = compute_ear_distances(config, pose);
    let nearfield_ratio = pose.distance_m / a;

    let spherical_itd_ms = ((left_distance_m - right_distance_m) / c) * 1_000.0;

    let nearfield_correction_factor = if nearfield_ratio >= config.nearfield_ratio_threshold {
        1.0
    } else {
        let span = config.nearfield_ratio_threshold - config.min_distance_ratio;
        let normalized =
            ((config.nearfield_ratio_threshold - nearfield_ratio) / span).clamp(0.0, 1.0);
        1.0 + 0.35 * normalized * normalized
    };

    let effective_itd_ms = match config.mode {
        NearfieldCompensationMode::FarFieldWoodworth => woodworth_itd_ms,
        NearfieldCompensationMode::SphericalNearField => spherical_itd_ms,
        NearfieldCompensationMode::HybridDistanceRatio => {
            if woodworth_itd_ms.abs() <= 1e-15 {
                0.0
            } else {
                let blend = if nearfield_ratio >= config.nearfield_ratio_threshold {
                    0.0
                } else {
                    let span = config.nearfield_ratio_threshold - config.min_distance_ratio;
                    ((config.nearfield_ratio_threshold - nearfield_ratio) / span).clamp(0.0, 1.0)
                };
                let boosted_woodworth = woodworth_itd_ms * nearfield_correction_factor;
                boosted_woodworth * (1.0 - 0.35 * blend) + spherical_itd_ms * (0.35 * blend)
            }
        }
    };

    let effective_itd_ms = if abs_theta <= 1e-15 {
        0.0
    } else {
        effective_itd_ms
    };

    let (left_delay_ms, right_delay_ms) = if effective_itd_ms >= 0.0 {
        (effective_itd_ms, 0.0)
    } else {
        (0.0, -effective_itd_ms)
    };

    let effective_itd_samples = (effective_itd_ms / 1_000.0) * fs;
    let left_delay_samples = (left_delay_ms / 1_000.0) * fs;
    let right_delay_samples = (right_delay_ms / 1_000.0) * fs;

    Ok(ItdDelayResult {
        lateral_angle_rad,
        woodworth_itd_ms,
        nearfield_ratio,
        nearfield_correction_factor,
        effective_itd_ms,
        effective_itd_samples,
        left_distance_m,
        right_distance_m,
        left_delay_ms,
        right_delay_ms,
        left_delay_samples,
        right_delay_samples,
    })
}

pub fn compute_band_ild(
    config: &BinauralNearfieldConfig,
    pose: &NearfieldSourcePose,
) -> Result<BTreeMap<u32, BandIldResult>, BinauralSpecError> {
    validate_config(config)?;
    validate_pose(config, pose)?;

    let a = config.head_radius_m;
    let c = config.speed_of_sound_mps;
    let lateral_angle_rad = lateral_signed_angle_rad(pose.azimuth_deg, pose.elevation_deg);
    let sin_lat = lateral_angle_rad.sin();
    let abs_sin = sin_lat.abs();
    let sign = if abs_sin <= 1e-15 {
        0.0
    } else if sin_lat > 0.0 {
        1.0
    } else {
        -1.0
    };

    let (left_distance_m, right_distance_m) = compute_ear_distances(config, pose);
    let distance_ild_db = if abs_sin <= 1e-15 {
        0.0
    } else {
        20.0 * (left_distance_m / right_distance_m).log10()
    };

    let nearfield_ratio = pose.distance_m / a;
    let nearfield_weight = if nearfield_ratio >= config.nearfield_ratio_threshold {
        0.0
    } else {
        let span = config.nearfield_ratio_threshold - config.min_distance_ratio;
        ((config.nearfield_ratio_threshold - nearfield_ratio) / span).clamp(0.0, 1.0)
    };

    let mut results = BTreeMap::new();
    for &freq in &config.band_centers_hz {
        let ka = (2.0 * PI * f64::from(freq) * a) / c;
        let diffraction_factor = ka / (ka + 1.35);
        let farfield_ild_db = sign * config.max_ild_db * abs_sin.powf(0.85) * diffraction_factor;

        let nearfield_bonus_db = match config.mode {
            NearfieldCompensationMode::FarFieldWoodworth => 0.0,
            NearfieldCompensationMode::SphericalNearField => distance_ild_db,
            NearfieldCompensationMode::HybridDistanceRatio => {
                distance_ild_db * (0.5 + 0.5 * nearfield_weight)
            }
        };

        let total_ild_db = if abs_sin <= 1e-15 {
            0.0
        } else {
            (farfield_ild_db + nearfield_bonus_db).clamp(-config.max_ild_db, config.max_ild_db)
        };

        let half_ild = total_ild_db * 0.5;
        let right_gain_linear = 10.0_f64.powf(half_ild / 20.0);
        let left_gain_linear = 10.0_f64.powf(-half_ild / 20.0);

        results.insert(
            freq,
            BandIldResult {
                frequency_hz: freq,
                ka_parameter: ka,
                farfield_ild_db,
                nearfield_bonus_db,
                total_ild_db,
                left_gain_linear,
                right_gain_linear,
            },
        );
    }

    Ok(results)
}

fn one_pole_attenuation_db(cutoff_hz: f64, probe_hz: f64) -> f64 {
    let ratio = probe_hz / cutoff_hz;
    -10.0 * (1.0 + ratio * ratio).log10()
}

pub fn compute_head_shadow_filters(
    config: &BinauralNearfieldConfig,
    pose: &NearfieldSourcePose,
) -> Result<(HeadShadowFilterSpec, HeadShadowFilterSpec), BinauralSpecError> {
    validate_config(config)?;
    validate_pose(config, pose)?;

    let fs = f64::from(config.sample_rate_hz);
    let lateral_angle_rad = lateral_signed_angle_rad(pose.azimuth_deg, pose.elevation_deg);
    let sin_lat = lateral_angle_rad.sin();
    let nearfield_ratio = pose.distance_m / config.head_radius_m;

    let nearfield_drop = if matches!(config.mode, NearfieldCompensationMode::FarFieldWoodworth)
        || nearfield_ratio >= config.nearfield_ratio_threshold
    {
        0.0
    } else {
        let span = config.nearfield_ratio_threshold - config.min_distance_ratio;
        let weight = ((config.nearfield_ratio_threshold - nearfield_ratio) / span).clamp(0.0, 1.0);
        (config.shadowed_cutoff_hz - config.nearfield_cutoff_floor_hz) * weight
    };

    let dynamic_shadow_floor =
        (config.shadowed_cutoff_hz - nearfield_drop).max(config.nearfield_cutoff_floor_hz);
    let cutoff_span = config.open_cutoff_hz - dynamic_shadow_floor;

    let left_shadow_amount = sin_lat.max(0.0);
    let right_shadow_amount = (-sin_lat).max(0.0);

    let left_cutoff_hz = (config.open_cutoff_hz - cutoff_span * left_shadow_amount)
        .clamp(dynamic_shadow_floor, config.open_cutoff_hz);
    let right_cutoff_hz = (config.open_cutoff_hz - cutoff_span * right_shadow_amount)
        .clamp(dynamic_shadow_floor, config.open_cutoff_hz);

    let build = |ear: BinauralEar, cutoff_hz: f64, shadow_amount: f64| {
        let alpha = (1.0 - (-2.0 * PI * cutoff_hz / fs).exp()).clamp(0.0, 1.0);
        let att_db = one_pole_attenuation_db(cutoff_hz, PROBE_FREQUENCY_HZ);
        let shelf_db = -6.0 * shadow_amount;
        HeadShadowFilterSpec {
            ear,
            cutoff_hz,
            one_pole_alpha: alpha,
            attenuation_at_4khz_db: att_db,
            compensation_shelf_db: shelf_db,
        }
    };

    Ok((
        build(BinauralEar::Left, left_cutoff_hz, left_shadow_amount),
        build(BinauralEar::Right, right_cutoff_hz, right_shadow_amount),
    ))
}

pub fn evaluate_nearfield_frame(
    config: &BinauralNearfieldConfig,
    pose: &NearfieldSourcePose,
) -> Result<BinauralNearfieldFrame, BinauralSpecError> {
    let itd = compute_itd_delay(config, pose)?;
    let band_ild = compute_band_ild(config, pose)?;
    let (left_shadow, right_shadow) = compute_head_shadow_filters(config, pose)?;

    let mut energy_sum = 0.0;
    for item in band_ild.values() {
        let pair_energy = item.left_gain_linear * item.left_gain_linear
            + item.right_gain_linear * item.right_gain_linear;
        energy_sum += pair_energy * 0.5;
    }
    let energy_balance_ratio = energy_sum / (band_ild.len() as f64);

    Ok(BinauralNearfieldFrame {
        pose: *pose,
        itd,
        band_ild,
        left_shadow,
        right_shadow,
        energy_balance_ratio,
    })
}

pub fn verify_symmetry_conservation(
    config: &BinauralNearfieldConfig,
    probe_azimuth_deg: f64,
    distance_m: f64,
) -> Result<SymmetryConservationReport, BinauralSpecError> {
    validate_config(config)?;
    if !probe_azimuth_deg.is_finite() || probe_azimuth_deg.abs() > 180.0 {
        return Err(BinauralSpecError::new(
            "INVALID_PROBE_AZIMUTH",
            "对称性校验探测方位角必须位于 -180 度至 180 度之间",
        ));
    }

    let zero_pose = NearfieldSourcePose {
        azimuth_deg: 0.0,
        elevation_deg: 0.0,
        distance_m,
    };
    let pos_pose = NearfieldSourcePose {
        azimuth_deg: probe_azimuth_deg.abs(),
        elevation_deg: 0.0,
        distance_m,
    };
    let neg_pose = NearfieldSourcePose {
        azimuth_deg: -probe_azimuth_deg.abs(),
        elevation_deg: 0.0,
        distance_m,
    };

    let zero_frame = evaluate_nearfield_frame(config, &zero_pose)?;
    let pos_frame = evaluate_nearfield_frame(config, &pos_pose)?;
    let neg_frame = evaluate_nearfield_frame(config, &neg_pose)?;

    let zero_azimuth_itd_delta_ms = zero_frame
        .itd
        .effective_itd_ms
        .abs()
        .max((zero_frame.itd.left_delay_ms - zero_frame.itd.right_delay_ms).abs());
    let zero_azimuth_cutoff_delta_hz =
        (zero_frame.left_shadow.cutoff_hz - zero_frame.right_shadow.cutoff_hz).abs();

    let mut zero_azimuth_max_ild_delta_db = 0.0_f64;
    let mut mirror_max_ild_error_db = 0.0_f64;
    let mut violated_bands_hz = BTreeSet::new();

    for (&freq, zero_band) in &zero_frame.band_ild {
        let zero_delta = zero_band.total_ild_db.abs();
        if zero_delta > zero_azimuth_max_ild_delta_db {
            zero_azimuth_max_ild_delta_db = zero_delta;
        }
        let pos_ild = match pos_frame.band_ild.get(&freq) {
            Some(b) => b.total_ild_db,
            None => 0.0,
        };
        let neg_ild = match neg_frame.band_ild.get(&freq) {
            Some(b) => b.total_ild_db,
            None => 0.0,
        };
        let mirror_err = (pos_ild + neg_ild).abs();
        if mirror_err > mirror_max_ild_error_db {
            mirror_max_ild_error_db = mirror_err;
        }
        if zero_delta > config.symmetry_tolerance_db || mirror_err > config.symmetry_tolerance_db {
            violated_bands_hz.insert(freq);
        }
    }

    let mirror_itd_error_ms =
        (pos_frame.itd.effective_itd_ms + neg_frame.itd.effective_itd_ms).abs();
    let mirror_cutoff_error_hz = (pos_frame.left_shadow.cutoff_hz
        - neg_frame.right_shadow.cutoff_hz)
        .abs()
        .max((pos_frame.right_shadow.cutoff_hz - neg_frame.left_shadow.cutoff_hz).abs());

    let is_conserved = zero_azimuth_itd_delta_ms <= config.symmetry_tolerance_ms
        && zero_azimuth_max_ild_delta_db <= config.symmetry_tolerance_db
        && zero_azimuth_cutoff_delta_hz <= config.symmetry_tolerance_hz
        && mirror_itd_error_ms <= config.symmetry_tolerance_ms
        && mirror_max_ild_error_db <= config.symmetry_tolerance_db
        && mirror_cutoff_error_hz <= config.symmetry_tolerance_hz
        && violated_bands_hz.is_empty();

    Ok(SymmetryConservationReport {
        zero_azimuth_itd_delta_ms,
        zero_azimuth_max_ild_delta_db,
        zero_azimuth_cutoff_delta_hz,
        mirror_itd_error_ms,
        mirror_max_ild_error_db,
        mirror_cutoff_error_hz,
        violated_bands_hz,
        is_conserved,
    })
}

#[cfg(test)]
mod tests;
