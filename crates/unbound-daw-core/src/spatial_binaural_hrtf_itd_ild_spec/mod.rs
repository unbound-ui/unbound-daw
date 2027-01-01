use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

const DEFAULT_HEAD_RADIUS_M: f64 = 0.0875;
const MIN_HEAD_RADIUS_M: f64 = 0.05;
const MAX_HEAD_RADIUS_M: f64 = 0.14;

const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
const MIN_SPEED_OF_SOUND_MPS: f64 = 250.0;
const MAX_SPEED_OF_SOUND_MPS: f64 = 450.0;

const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;

const DEFAULT_LOW_CROSSOVER_HZ: f64 = 400.0;
const DEFAULT_HIGH_CROSSOVER_HZ: f64 = 4_000.0;
const DEFAULT_SHELF_SLOPE_Q: f64 = 0.707_106_781_186_547_6;
const DEFAULT_MAX_ILD_DB: f64 = 18.0;

const DEFAULT_ITD_TOLERANCE_SECONDS: f64 = 1e-6;
const DEFAULT_ILD_TOLERANCE_DB: f64 = 1e-3;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpatialHrtfError {
    InvalidHeadRadius,
    InvalidSpeedOfSound,
    InvalidSampleRate,
    InvalidAzimuth,
    InvalidElevation,
    InvalidFrequency,
    InvalidCrossoverOrder,
    InvalidShelfSlope,
    InvalidMaxIldDb,
    InvalidTolerance,
    InvalidSampleCount,
    InvalidHalfAngle,
    EmptyCrosstalkTable,
    UnsortedCrosstalkTable,
    InvalidCrosstalkGain,
    InvalidCrosstalkCutoff,
    NonFiniteValue,
}

impl SpatialHrtfError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidHeadRadius => "头模半径必须为有限值且位于 0.05 至 0.14 米之间",
            Self::InvalidSpeedOfSound => "声速必须为有限值且位于 250 至 450 米每秒之间",
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 至 384000 赫兹之间",
            Self::InvalidAzimuth => "方位角必须为有限值且位于 -180 至 180 度之间",
            Self::InvalidElevation => "仰角必须为有限值且位于 -90 至 90 度之间",
            Self::InvalidFrequency => "频率参数必须为有限正值",
            Self::InvalidCrossoverOrder => "低频分频点必须严格小于高频分频点",
            Self::InvalidShelfSlope => "搁架滤波器品质因数 Q 必须为有限值且位于 0.1 至 10.0 之间",
            Self::InvalidMaxIldDb => "最大耳间声压差衰减必须为有限值且位于 0.0 至 40.0 分贝之间",
            Self::InvalidTolerance => "对称性校验容差必须为有限非负值",
            Self::InvalidSampleCount => "校验网格采样点数必须至少为 1",
            Self::InvalidHalfAngle => "监听半角必须为有限值且位于 0 至 180 度之间",
            Self::EmptyCrosstalkTable => "双耳交叉串扰参数表不能为空",
            Self::UnsortedCrosstalkTable => "双耳交叉串扰参数表的监听半角必须严格递增",
            Self::InvalidCrosstalkGain => "交叉串扰衰减分贝值必须为有限非正值",
            Self::InvalidCrosstalkCutoff => "交叉串扰滤波截止频率必须为有限正值且满足低通大于高通",
            Self::NonFiniteValue => "建模输入包含非有限浮点数值",
        }
    }
}

impl fmt::Display for SpatialHrtfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for SpatialHrtfError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WoodworthHeadModel {
    pub head_radius_m: f64,
    pub speed_of_sound_mps: f64,
    pub sample_rate_hz: f64,
}

impl Default for WoodworthHeadModel {
    fn default() -> Self {
        Self {
            head_radius_m: DEFAULT_HEAD_RADIUS_M,
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
        }
    }
}

impl WoodworthHeadModel {
    pub fn new(
        head_radius_m: f64,
        speed_of_sound_mps: f64,
        sample_rate_hz: f64,
    ) -> Result<Self, SpatialHrtfError> {
        let model = Self {
            head_radius_m,
            speed_of_sound_mps,
            sample_rate_hz,
        };
        model.validate()?;
        Ok(model)
    }

    pub fn validate(&self) -> Result<(), SpatialHrtfError> {
        if !self.head_radius_m.is_finite()
            || !(MIN_HEAD_RADIUS_M..=MAX_HEAD_RADIUS_M).contains(&self.head_radius_m)
        {
            return Err(SpatialHrtfError::InvalidHeadRadius);
        }
        if !self.speed_of_sound_mps.is_finite()
            || !(MIN_SPEED_OF_SOUND_MPS..=MAX_SPEED_OF_SOUND_MPS).contains(&self.speed_of_sound_mps)
        {
            return Err(SpatialHrtfError::InvalidSpeedOfSound);
        }
        if !self.sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz)
        {
            return Err(SpatialHrtfError::InvalidSampleRate);
        }
        Ok(())
    }

    pub fn max_itd_seconds(&self) -> Result<f64, SpatialHrtfError> {
        self.validate()?;
        Ok((self.head_radius_m / self.speed_of_sound_mps) * (PI * 0.5 + 1.0))
    }

    pub fn acoustic_size_ka(&self, frequency_hz: f64) -> Result<f64, SpatialHrtfError> {
        self.validate()?;
        if !frequency_hz.is_finite() || frequency_hz <= 0.0 {
            return Err(SpatialHrtfError::InvalidFrequency);
        }
        Ok((2.0 * PI * frequency_hz * self.head_radius_m) / self.speed_of_sound_mps)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HrtfDirection {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
}

impl HrtfDirection {
    pub fn new(azimuth_deg: f64, elevation_deg: f64) -> Result<Self, SpatialHrtfError> {
        let dir = Self {
            azimuth_deg,
            elevation_deg,
        };
        dir.validate()?;
        Ok(dir)
    }

    pub fn validate(&self) -> Result<(), SpatialHrtfError> {
        if !self.azimuth_deg.is_finite() || !(-180.0..=180.0).contains(&self.azimuth_deg) {
            return Err(SpatialHrtfError::InvalidAzimuth);
        }
        if !self.elevation_deg.is_finite() || !(-90.0..=90.0).contains(&self.elevation_deg) {
            return Err(SpatialHrtfError::InvalidElevation);
        }
        Ok(())
    }

    pub fn mirrored_azimuth(&self) -> Self {
        let az = if self.azimuth_deg == 0.0 {
            0.0
        } else {
            -self.azimuth_deg
        };
        Self {
            azimuth_deg: az,
            elevation_deg: self.elevation_deg,
        }
    }

    pub fn lateral_angle_rad(&self) -> Result<f64, SpatialHrtfError> {
        self.validate()?;
        let az_rad = self.azimuth_deg.to_radians();
        let el_rad = self.elevation_deg.to_radians();
        let projection = (el_rad.cos() * az_rad.sin()).clamp(-1.0, 1.0);
        Ok(projection.asin())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItdEstimate {
    pub direction: HrtfDirection,
    pub lateral_angle_rad: f64,
    pub interaural_delay_seconds: f64,
    pub interaural_delay_ms: f64,
    pub interaural_delay_samples: f64,
    pub left_delay_seconds: f64,
    pub right_delay_seconds: f64,
    pub left_delay_samples: f64,
    pub right_delay_samples: f64,
}

pub fn compute_woodworth_itd(
    model: &WoodworthHeadModel,
    direction: HrtfDirection,
) -> Result<ItdEstimate, SpatialHrtfError> {
    model.validate()?;
    let lateral = direction.lateral_angle_rad()?;
    let abs_lat = lateral.abs();
    let mag_seconds = (model.head_radius_m / model.speed_of_sound_mps) * (abs_lat + abs_lat.sin());
    let signed_seconds = if lateral < 0.0 {
        -mag_seconds
    } else if lateral > 0.0 {
        mag_seconds
    } else {
        0.0
    };
    let (left_delay_seconds, right_delay_seconds) = if signed_seconds >= 0.0 {
        (signed_seconds, 0.0)
    } else {
        (0.0, -signed_seconds)
    };
    let sr = model.sample_rate_hz;
    Ok(ItdEstimate {
        direction,
        lateral_angle_rad: lateral,
        interaural_delay_seconds: signed_seconds,
        interaural_delay_ms: signed_seconds * 1_000.0,
        interaural_delay_samples: signed_seconds * sr,
        left_delay_seconds,
        right_delay_seconds,
        left_delay_samples: left_delay_seconds * sr,
        right_delay_samples: right_delay_seconds * sr,
    })
}

pub fn compute_woodworth_itd_for_azimuth(
    model: &WoodworthHeadModel,
    azimuth_deg: f64,
) -> Result<ItdEstimate, SpatialHrtfError> {
    let direction = HrtfDirection::new(azimuth_deg, 0.0)?;
    compute_woodworth_itd(model, direction)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeadShadowConfig {
    pub low_crossover_hz: f64,
    pub high_crossover_hz: f64,
    pub shelf_slope_q: f64,
    pub max_attenuation_db: f64,
}

impl Default for HeadShadowConfig {
    fn default() -> Self {
        Self {
            low_crossover_hz: DEFAULT_LOW_CROSSOVER_HZ,
            high_crossover_hz: DEFAULT_HIGH_CROSSOVER_HZ,
            shelf_slope_q: DEFAULT_SHELF_SLOPE_Q,
            max_attenuation_db: DEFAULT_MAX_ILD_DB,
        }
    }
}

impl HeadShadowConfig {
    pub fn validate(&self) -> Result<(), SpatialHrtfError> {
        if !self.low_crossover_hz.is_finite()
            || !self.high_crossover_hz.is_finite()
            || self.low_crossover_hz <= 0.0
            || self.high_crossover_hz <= 0.0
        {
            return Err(SpatialHrtfError::InvalidFrequency);
        }
        if self.low_crossover_hz >= self.high_crossover_hz {
            return Err(SpatialHrtfError::InvalidCrossoverOrder);
        }
        if !self.shelf_slope_q.is_finite() || !(0.1..=10.0).contains(&self.shelf_slope_q) {
            return Err(SpatialHrtfError::InvalidShelfSlope);
        }
        if !self.max_attenuation_db.is_finite() || !(0.0..=40.0).contains(&self.max_attenuation_db)
        {
            return Err(SpatialHrtfError::InvalidMaxIldDb);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IldShelfBandKind {
    LowShelf,
    MidTransition,
    HighShelf,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IldShelfBand {
    pub kind: IldShelfBandKind,
    pub center_hz: f64,
    pub slope_q: f64,
    pub normalized_ka: f64,
    pub left_gain_db: f64,
    pub right_gain_db: f64,
    pub left_linear_gain: f64,
    pub right_linear_gain: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IldShelfProfile {
    pub direction: HrtfDirection,
    pub lateral_angle_rad: f64,
    pub low_band: IldShelfBand,
    pub mid_band: IldShelfBand,
    pub high_band: IldShelfBand,
    pub total_ild_db: f64,
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn build_shelf_band(
    model: &WoodworthHeadModel,
    config: &HeadShadowConfig,
    kind: IldShelfBandKind,
    center_hz: f64,
    lateral_rad: f64,
) -> Result<IldShelfBand, SpatialHrtfError> {
    let ka = model.acoustic_size_ka(center_hz)?;
    let shadow_weight = (ka * ka) / (1.0 + ka * ka);
    let lateral_factor = lateral_rad.abs().sin();
    let delta_db = config.max_attenuation_db * shadow_weight * lateral_factor;
    let half_delta = delta_db * 0.5;
    let (left_gain_db, right_gain_db) = if lateral_rad > 0.0 {
        (-half_delta, half_delta)
    } else if lateral_rad < 0.0 {
        (half_delta, -half_delta)
    } else {
        (0.0, 0.0)
    };
    Ok(IldShelfBand {
        kind,
        center_hz,
        slope_q: config.shelf_slope_q,
        normalized_ka: ka,
        left_gain_db,
        right_gain_db,
        left_linear_gain: db_to_linear(left_gain_db),
        right_linear_gain: db_to_linear(right_gain_db),
    })
}

pub fn compute_ild_shelf_profile(
    model: &WoodworthHeadModel,
    config: &HeadShadowConfig,
    direction: HrtfDirection,
) -> Result<IldShelfProfile, SpatialHrtfError> {
    model.validate()?;
    config.validate()?;
    let lateral_rad = direction.lateral_angle_rad()?;
    let mid_hz = (config.low_crossover_hz * config.high_crossover_hz).sqrt();
    let low_band = build_shelf_band(
        model,
        config,
        IldShelfBandKind::LowShelf,
        config.low_crossover_hz,
        lateral_rad,
    )?;
    let mid_band = build_shelf_band(
        model,
        config,
        IldShelfBandKind::MidTransition,
        mid_hz,
        lateral_rad,
    )?;
    let high_band = build_shelf_band(
        model,
        config,
        IldShelfBandKind::HighShelf,
        config.high_crossover_hz,
        lateral_rad,
    )?;
    let total_ild_db = high_band.right_gain_db - high_band.left_gain_db;
    Ok(IldShelfProfile {
        direction,
        lateral_angle_rad: lateral_rad,
        low_band,
        mid_band,
        high_band,
        total_ild_db,
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SymmetryCheckConfig {
    pub itd_tolerance_seconds: f64,
    pub ild_tolerance_db: f64,
}

impl Default for SymmetryCheckConfig {
    fn default() -> Self {
        Self {
            itd_tolerance_seconds: DEFAULT_ITD_TOLERANCE_SECONDS,
            ild_tolerance_db: DEFAULT_ILD_TOLERANCE_DB,
        }
    }
}

impl SymmetryCheckConfig {
    pub fn validate(&self) -> Result<(), SpatialHrtfError> {
        if !self.itd_tolerance_seconds.is_finite() || self.itd_tolerance_seconds < 0.0 {
            return Err(SpatialHrtfError::InvalidTolerance);
        }
        if !self.ild_tolerance_db.is_finite() || self.ild_tolerance_db < 0.0 {
            return Err(SpatialHrtfError::InvalidTolerance);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SymmetryReport {
    pub checked_pairs: usize,
    pub max_itd_error_seconds: f64,
    pub max_ild_error_db: f64,
    pub passed: bool,
}

fn max_band_swap_error(a: &IldShelfBand, b: &IldShelfBand) -> f64 {
    let err_lr = (a.left_gain_db - b.right_gain_db).abs();
    let err_rl = (a.right_gain_db - b.left_gain_db).abs();
    err_lr.max(err_rl)
}

pub fn validate_mirror_symmetry(
    model: &WoodworthHeadModel,
    shadow_config: &HeadShadowConfig,
    check_config: &SymmetryCheckConfig,
    direction: HrtfDirection,
) -> Result<SymmetryReport, SpatialHrtfError> {
    check_config.validate()?;
    let mirrored = direction.mirrored_azimuth();
    let itd_a = compute_woodworth_itd(model, direction)?;
    let itd_b = compute_woodworth_itd(model, mirrored)?;
    let ild_a = compute_ild_shelf_profile(model, shadow_config, direction)?;
    let ild_b = compute_ild_shelf_profile(model, shadow_config, mirrored)?;

    let itd_err = (itd_a.interaural_delay_seconds + itd_b.interaural_delay_seconds)
        .abs()
        .max((itd_a.left_delay_seconds - itd_b.right_delay_seconds).abs())
        .max((itd_a.right_delay_seconds - itd_b.left_delay_seconds).abs());

    let ild_err = max_band_swap_error(&ild_a.low_band, &ild_b.low_band)
        .max(max_band_swap_error(&ild_a.mid_band, &ild_b.mid_band))
        .max(max_band_swap_error(&ild_a.high_band, &ild_b.high_band));

    let passed =
        itd_err <= check_config.itd_tolerance_seconds && ild_err <= check_config.ild_tolerance_db;

    Ok(SymmetryReport {
        checked_pairs: 1,
        max_itd_error_seconds: itd_err,
        max_ild_error_db: ild_err,
        passed,
    })
}

pub fn validate_median_plane_symmetry(
    model: &WoodworthHeadModel,
    shadow_config: &HeadShadowConfig,
    check_config: &SymmetryCheckConfig,
    elevation_deg: f64,
) -> Result<SymmetryReport, SpatialHrtfError> {
    check_config.validate()?;
    let front = HrtfDirection::new(0.0, elevation_deg)?;
    let back = HrtfDirection::new(180.0, elevation_deg)?;
    let mut max_itd_err = 0.0_f64;
    let mut max_ild_err = 0.0_f64;
    for dir in [front, back] {
        let itd = compute_woodworth_itd(model, dir)?;
        let ild = compute_ild_shelf_profile(model, shadow_config, dir)?;
        max_itd_err = max_itd_err.max(itd.interaural_delay_seconds.abs());
        max_ild_err = max_ild_err
            .max((ild.low_band.left_gain_db - ild.low_band.right_gain_db).abs())
            .max((ild.mid_band.left_gain_db - ild.mid_band.right_gain_db).abs())
            .max((ild.high_band.left_gain_db - ild.high_band.right_gain_db).abs());
    }
    let passed = max_itd_err <= check_config.itd_tolerance_seconds
        && max_ild_err <= check_config.ild_tolerance_db;
    Ok(SymmetryReport {
        checked_pairs: 2,
        max_itd_error_seconds: max_itd_err,
        max_ild_error_db: max_ild_err,
        passed,
    })
}

pub fn validate_polar_symmetry(
    model: &WoodworthHeadModel,
    shadow_config: &HeadShadowConfig,
    check_config: &SymmetryCheckConfig,
    azimuth_steps: usize,
) -> Result<SymmetryReport, SpatialHrtfError> {
    check_config.validate()?;
    if azimuth_steps == 0 {
        return Err(SpatialHrtfError::InvalidSampleCount);
    }
    let mut max_itd_err = 0.0_f64;
    let mut max_ild_err = 0.0_f64;
    let mut checked = 0usize;
    for el in [-90.0_f64, 90.0_f64] {
        for idx in 0..azimuth_steps {
            let frac = idx as f64 / azimuth_steps as f64;
            let az = -180.0 + frac * 360.0;
            let dir = HrtfDirection::new(az, el)?;
            let itd = compute_woodworth_itd(model, dir)?;
            let ild = compute_ild_shelf_profile(model, shadow_config, dir)?;
            max_itd_err = max_itd_err.max(itd.interaural_delay_seconds.abs());
            max_ild_err = max_ild_err
                .max((ild.low_band.left_gain_db - ild.low_band.right_gain_db).abs())
                .max((ild.mid_band.left_gain_db - ild.mid_band.right_gain_db).abs())
                .max((ild.high_band.left_gain_db - ild.high_band.right_gain_db).abs());
            checked += 1;
        }
    }
    let passed = max_itd_err <= check_config.itd_tolerance_seconds
        && max_ild_err <= check_config.ild_tolerance_db;
    Ok(SymmetryReport {
        checked_pairs: checked,
        max_itd_error_seconds: max_itd_err,
        max_ild_error_db: max_ild_err,
        passed,
    })
}

pub fn validate_full_symmetry_grid(
    model: &WoodworthHeadModel,
    shadow_config: &HeadShadowConfig,
    check_config: &SymmetryCheckConfig,
    azimuth_steps: usize,
    elevation_steps: usize,
) -> Result<SymmetryReport, SpatialHrtfError> {
    check_config.validate()?;
    if azimuth_steps == 0 || elevation_steps == 0 {
        return Err(SpatialHrtfError::InvalidSampleCount);
    }
    let mut max_itd_err = 0.0_f64;
    let mut max_ild_err = 0.0_f64;
    let mut checked = 0usize;
    for e_idx in 0..=elevation_steps {
        let el = -90.0 + 180.0 * (e_idx as f64 / elevation_steps as f64);
        for a_idx in 0..=azimuth_steps {
            let az = 180.0 * (a_idx as f64 / azimuth_steps as f64);
            let dir = HrtfDirection::new(az, el)?;
            let report = validate_mirror_symmetry(model, shadow_config, check_config, dir)?;
            max_itd_err = max_itd_err.max(report.max_itd_error_seconds);
            max_ild_err = max_ild_err.max(report.max_ild_error_db);
            checked += report.checked_pairs;
        }
    }
    let passed = max_itd_err <= check_config.itd_tolerance_seconds
        && max_ild_err <= check_config.ild_tolerance_db;
    Ok(SymmetryReport {
        checked_pairs: checked,
        max_itd_error_seconds: max_itd_err,
        max_ild_error_db: max_ild_err,
        passed,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrosstalkTopology {
    RecursiveShauer,
    BandLimitedAllpass,
    DualShelfFeedforward,
}

impl CrosstalkTopology {
    pub fn code(&self) -> u8 {
        match self {
            Self::RecursiveShauer => 1,
            Self::BandLimitedAllpass => 2,
            Self::DualShelfFeedforward => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrosstalkTableEntry {
    pub half_angle_deg: f64,
    pub itd_delay_ms: f64,
    pub itd_delay_samples: f64,
    pub attenuation_db: f64,
    pub linear_gain: f64,
    pub highpass_cutoff_hz: f64,
    pub lowpass_cutoff_hz: f64,
    pub invert_phase: bool,
    pub topology: CrosstalkTopology,
}

impl CrosstalkTableEntry {
    pub fn validate(&self) -> Result<(), SpatialHrtfError> {
        if !self.half_angle_deg.is_finite() || !(0.0..=180.0).contains(&self.half_angle_deg) {
            return Err(SpatialHrtfError::InvalidHalfAngle);
        }
        if !self.itd_delay_ms.is_finite()
            || !self.itd_delay_samples.is_finite()
            || self.itd_delay_ms < 0.0
            || self.itd_delay_samples < 0.0
        {
            return Err(SpatialHrtfError::NonFiniteValue);
        }
        if !self.attenuation_db.is_finite()
            || self.attenuation_db > 0.0
            || !self.linear_gain.is_finite()
            || !(0.0..=1.0).contains(&self.linear_gain)
        {
            return Err(SpatialHrtfError::InvalidCrosstalkGain);
        }
        if !self.highpass_cutoff_hz.is_finite()
            || !self.lowpass_cutoff_hz.is_finite()
            || self.highpass_cutoff_hz <= 0.0
            || self.lowpass_cutoff_hz <= self.highpass_cutoff_hz
        {
            return Err(SpatialHrtfError::InvalidCrosstalkCutoff);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BinauralCrosstalkTable {
    pub sample_rate_hz: f64,
    pub entries: Vec<CrosstalkTableEntry>,
}

impl BinauralCrosstalkTable {
    pub fn standard_for_model(model: &WoodworthHeadModel) -> Result<Self, SpatialHrtfError> {
        model.validate()?;
        let preset_angles = [15.0_f64, 30.0, 45.0, 60.0, 90.0, 120.0, 135.0, 150.0];
        let mut entries = Vec::with_capacity(preset_angles.len());
        for angle in preset_angles {
            let itd = compute_woodworth_itd_for_azimuth(model, angle)?;
            let delay_ms = itd.interaural_delay_ms.abs();
            let delay_samples = itd.interaural_delay_samples.abs();
            let attenuation_db = -3.0 - (angle / 180.0) * 9.0;
            let linear_gain = db_to_linear(attenuation_db);
            let highpass_cutoff_hz = 120.0 + (angle / 180.0) * 80.0;
            let lowpass_cutoff_hz = 7_500.0 - (angle / 180.0) * 2_500.0;
            let topology = if angle <= 30.0 {
                CrosstalkTopology::RecursiveShauer
            } else if angle <= 90.0 {
                CrosstalkTopology::DualShelfFeedforward
            } else {
                CrosstalkTopology::BandLimitedAllpass
            };
            entries.push(CrosstalkTableEntry {
                half_angle_deg: angle,
                itd_delay_ms: delay_ms,
                itd_delay_samples: delay_samples,
                attenuation_db,
                linear_gain,
                highpass_cutoff_hz,
                lowpass_cutoff_hz,
                invert_phase: true,
                topology,
            });
        }
        let table = Self {
            sample_rate_hz: model.sample_rate_hz,
            entries,
        };
        table.validate()?;
        Ok(table)
    }

    pub fn validate(&self) -> Result<(), SpatialHrtfError> {
        if !self.sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz)
        {
            return Err(SpatialHrtfError::InvalidSampleRate);
        }
        if self.entries.is_empty() {
            return Err(SpatialHrtfError::EmptyCrosstalkTable);
        }
        let mut prev_angle = -1.0_f64;
        for entry in &self.entries {
            entry.validate()?;
            if entry.half_angle_deg <= prev_angle {
                return Err(SpatialHrtfError::UnsortedCrosstalkTable);
            }
            prev_angle = entry.half_angle_deg;
        }
        Ok(())
    }

    pub fn interpolate(
        &self,
        half_angle_deg: f64,
    ) -> Result<CrosstalkTableEntry, SpatialHrtfError> {
        self.validate()?;
        if !half_angle_deg.is_finite() || !(0.0..=180.0).contains(&half_angle_deg) {
            return Err(SpatialHrtfError::InvalidHalfAngle);
        }
        let first = self.entries[0];
        if half_angle_deg <= first.half_angle_deg {
            return Ok(first);
        }
        let last = self.entries[self.entries.len() - 1];
        if half_angle_deg >= last.half_angle_deg {
            return Ok(last);
        }
        for pair in self.entries.windows(2) {
            let a = pair[0];
            let b = pair[1];
            if half_angle_deg >= a.half_angle_deg && half_angle_deg <= b.half_angle_deg {
                let span = b.half_angle_deg - a.half_angle_deg;
                let t = (half_angle_deg - a.half_angle_deg) / span;
                let attenuation_db = a.attenuation_db + (b.attenuation_db - a.attenuation_db) * t;
                let itd_delay_ms = a.itd_delay_ms + (b.itd_delay_ms - a.itd_delay_ms) * t;
                let itd_delay_samples =
                    a.itd_delay_samples + (b.itd_delay_samples - a.itd_delay_samples) * t;
                let highpass_cutoff_hz =
                    a.highpass_cutoff_hz + (b.highpass_cutoff_hz - a.highpass_cutoff_hz) * t;
                let lowpass_cutoff_hz =
                    a.lowpass_cutoff_hz + (b.lowpass_cutoff_hz - a.lowpass_cutoff_hz) * t;
                let topology = if t < 0.5 { a.topology } else { b.topology };
                let invert_phase = if t < 0.5 {
                    a.invert_phase
                } else {
                    b.invert_phase
                };
                return Ok(CrosstalkTableEntry {
                    half_angle_deg,
                    itd_delay_ms,
                    itd_delay_samples,
                    attenuation_db,
                    linear_gain: db_to_linear(attenuation_db),
                    highpass_cutoff_hz,
                    lowpass_cutoff_hz,
                    invert_phase,
                    topology,
                });
            }
        }
        Ok(last)
    }

    pub fn checksum_fnv1a64(&self) -> Result<u64, SpatialHrtfError> {
        self.validate()?;
        let mut hash = FNV_OFFSET_BASIS;
        for byte in self.sample_rate_hz.to_bits().to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        for entry in &self.entries {
            let fields = [
                entry.half_angle_deg.to_bits(),
                entry.itd_delay_ms.to_bits(),
                entry.itd_delay_samples.to_bits(),
                entry.attenuation_db.to_bits(),
                entry.linear_gain.to_bits(),
                entry.highpass_cutoff_hz.to_bits(),
                entry.lowpass_cutoff_hz.to_bits(),
            ];
            for value in fields {
                for byte in value.to_le_bytes() {
                    hash ^= u64::from(byte);
                    hash = hash.wrapping_mul(FNV_PRIME);
                }
            }
            for byte in [u8::from(entry.invert_phase), entry.topology.code()] {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(FNV_PRIME);
            }
        }
        Ok(hash)
    }
}
