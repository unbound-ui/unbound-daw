use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const SCHEMA_VERSION: &str = "spatial_room_drr_distance_cue_v1";
const SPEED_OF_SOUND_REF_MPS: f64 = 343.0;
const SABINE_CONSTANT: f64 = 0.161;
const MIN_ROOM_VOLUME_M3: f64 = 5.0;
const MAX_ROOM_VOLUME_M3: f64 = 500_000.0;
const MIN_SURFACE_AREA_M2: f64 = 15.0;
const MAX_SURFACE_AREA_M2: f64 = 200_000.0;
const MIN_RT60_SECONDS: f64 = 0.05;
const MAX_RT60_SECONDS: f64 = 20.0;
const MIN_ABSORPTION: f64 = 0.01;
const MAX_ABSORPTION: f64 = 0.99;
const MIN_DISTANCE_M: f64 = 0.05;
const MAX_DISTANCE_M: f64 = 200.0;
const MIN_EARLY_LATE_SPLIT_MS: f64 = 15.0;
const MAX_EARLY_LATE_SPLIT_MS: f64 = 150.0;
const MIN_DIRECTIVITY_Q: f64 = 0.5;
const MAX_DIRECTIVITY_Q: f64 = 32.0;
const MIN_TEMP_C: f64 = -30.0;
const MAX_TEMP_C: f64 = 60.0;
const MIN_HUMIDITY_PCT: f64 = 1.0;
const MAX_HUMIDITY_PCT: f64 = 100.0;
const MIN_PRESSURE_KPA: f64 = 50.0;
const MAX_PRESSURE_KPA: f64 = 120.0;
const REF_PRESSURE_KPA: f64 = 101.325;
const REF_TEMP_K: f64 = 293.15;
const TRIPLE_POINT_TEMP_K: f64 = 273.16;
const ZERO_CELSIUS_K: f64 = 273.15;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;
const EPSILON: f64 = 1e-12;
const PI: f64 = core::f64::consts::PI;

pub fn spec_schema_version() -> &'static str {
    SCHEMA_VERSION
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrrDistanceCueError {
    NonFiniteValue { field: &'static str },
    OutOfRange { field: &'static str },
    InvalidDistanceBounds,
    InvalidRoomGeometry,
    InvalidDrrClampBounds,
    EmptyCurveTable,
    MonotonicityViolation { distance_mm: u32 },
    InvalidPresetName,
    EnergyNormalizationFailed,
}

impl DrrDistanceCueError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteValue { .. } => "输入参数包含非法非有限数值（NaN 或无穷大）",
            Self::OutOfRange { .. } => "输入参数超出物理允许范围",
            Self::InvalidDistanceBounds => "最小聆听距离必须严格小于最大聆听距离",
            Self::InvalidRoomGeometry => "房间容积与表面积组合不符合声学几何约束",
            Self::InvalidDrrClampBounds => "直混比下限必须严格小于直混比上限",
            Self::EmptyCurveTable => "距离感知曲线采样表不能为空",
            Self::MonotonicityViolation { .. } => "距离感知直混比或空气衰减曲线违反单调性约束",
            Self::InvalidPresetName => "未找到指定的房间距离感知预设",
            Self::EnergyNormalizationFailed => "直达声与早期/晚期混响能量归一化失败",
        }
    }
}

impl fmt::Display for DrrDistanceCueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for DrrDistanceCueError {}

fn sanitize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn check_finite(value: f64, field: &'static str) -> Result<f64, DrrDistanceCueError> {
    if !value.is_finite() {
        return Err(DrrDistanceCueError::NonFiniteValue { field });
    }
    Ok(sanitize_zero(value))
}

fn check_range(
    value: f64,
    min: f64,
    max: f64,
    field: &'static str,
) -> Result<f64, DrrDistanceCueError> {
    let clean = check_finite(value, field)?;
    if clean < min || clean > max {
        return Err(DrrDistanceCueError::OutOfRange { field });
    }
    Ok(clean)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FrequencyBand {
    Hz125,
    Hz250,
    Hz500,
    Hz1000,
    Hz2000,
    Hz4000,
    Hz8000,
    Hz12000,
    Hz16000,
}

impl FrequencyBand {
    pub fn center_hz(&self) -> f64 {
        match self {
            Self::Hz125 => 125.0,
            Self::Hz250 => 250.0,
            Self::Hz500 => 500.0,
            Self::Hz1000 => 1_000.0,
            Self::Hz2000 => 2_000.0,
            Self::Hz4000 => 4_000.0,
            Self::Hz8000 => 8_000.0,
            Self::Hz12000 => 12_000.0,
            Self::Hz16000 => 16_000.0,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Hz125 => "125 赫兹",
            Self::Hz250 => "250 赫兹",
            Self::Hz500 => "500 赫兹",
            Self::Hz1000 => "1 千赫兹",
            Self::Hz2000 => "2 千赫兹",
            Self::Hz4000 => "4 千赫兹",
            Self::Hz8000 => "8 千赫兹",
            Self::Hz12000 => "12 千赫兹",
            Self::Hz16000 => "16 千赫兹",
        }
    }

    pub fn all_bands() -> [FrequencyBand; 9] {
        [
            Self::Hz125,
            Self::Hz250,
            Self::Hz500,
            Self::Hz1000,
            Self::Hz2000,
            Self::Hz4000,
            Self::Hz8000,
            Self::Hz12000,
            Self::Hz16000,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BinauralCueMode {
    Off,
    Near,
    Mid,
    Far,
}

impl BinauralCueMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Off => "关闭双耳距离线索",
            Self::Near => "近场双耳模式",
            Self::Mid => "中场双耳模式",
            Self::Far => "远场双耳模式",
        }
    }

    pub fn externalization_scale(&self) -> f64 {
        match self {
            Self::Off => 0.0,
            Self::Near => 0.45,
            Self::Mid => 0.80,
            Self::Far => 1.00,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DistancePerceptionZone {
    Intimate,
    Near,
    Mid,
    Far,
    DiffuseHorizon,
}

impl DistancePerceptionZone {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Intimate => "亲密近距区",
            Self::Near => "近场清晰区",
            Self::Mid => "中场融合区",
            Self::Far => "远场氛围区",
            Self::DiffuseHorizon => "扩散地平线区",
        }
    }

    pub fn from_ratio(distance_over_dc: f64) -> Self {
        if distance_over_dc < 0.25 {
            Self::Intimate
        } else if distance_over_dc < 0.75 {
            Self::Near
        } else if distance_over_dc < 1.50 {
            Self::Mid
        } else if distance_over_dc < 3.50 {
            Self::Far
        } else {
            Self::DiffuseHorizon
        }
    }

    pub fn recommended_binaural_mode(&self) -> BinauralCueMode {
        match self {
            Self::Intimate | Self::Near => BinauralCueMode::Near,
            Self::Mid => BinauralCueMode::Mid,
            Self::Far | Self::DiffuseHorizon => BinauralCueMode::Far,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirCondition {
    pub temperature_celsius: f64,
    pub relative_humidity_pct: f64,
    pub pressure_kpa: f64,
}

impl AirCondition {
    pub fn studio_standard() -> Self {
        Self {
            temperature_celsius: 20.0,
            relative_humidity_pct: 50.0,
            pressure_kpa: REF_PRESSURE_KPA,
        }
    }

    pub fn dry_hall() -> Self {
        Self {
            temperature_celsius: 21.0,
            relative_humidity_pct: 25.0,
            pressure_kpa: REF_PRESSURE_KPA,
        }
    }

    pub fn humid_stage() -> Self {
        Self {
            temperature_celsius: 24.0,
            relative_humidity_pct: 75.0,
            pressure_kpa: REF_PRESSURE_KPA,
        }
    }

    pub fn validate(&self) -> Result<(), DrrDistanceCueError> {
        let _ = check_range(
            self.temperature_celsius,
            MIN_TEMP_C,
            MAX_TEMP_C,
            "temperature_celsius",
        )?;
        let _ = check_range(
            self.relative_humidity_pct,
            MIN_HUMIDITY_PCT,
            MAX_HUMIDITY_PCT,
            "relative_humidity_pct",
        )?;
        let _ = check_range(
            self.pressure_kpa,
            MIN_PRESSURE_KPA,
            MAX_PRESSURE_KPA,
            "pressure_kpa",
        )?;
        Ok(())
    }

    pub fn speed_of_sound_mps(&self) -> Result<f64, DrrDistanceCueError> {
        self.validate()?;
        let t_k = self.temperature_celsius + ZERO_CELSIUS_K;
        let speed = SPEED_OF_SOUND_REF_MPS * (t_k / REF_TEMP_K).sqrt();
        Ok(speed)
    }
}

pub fn compute_air_absorption_db_per_m(
    air: &AirCondition,
    freq_hz: f64,
) -> Result<f64, DrrDistanceCueError> {
    air.validate()?;
    let f = check_range(freq_hz, 20.0, 24_000.0, "freq_hz")?;

    let t = air.temperature_celsius + ZERO_CELSIUS_K;
    let p_ratio = air.pressure_kpa / REF_PRESSURE_KPA;
    let t_ratio = t / REF_TEMP_K;

    let c_sat = -6.8346 * (TRIPLE_POINT_TEMP_K / t).powf(1.261) + 4.6151;
    let p_sat_ratio = 10.0_f64.powf(c_sat);
    let h = air.relative_humidity_pct * (p_sat_ratio / p_ratio);

    let f_ro = p_ratio * (24.0 + 4.04e4 * h * ((0.02 + h) / (0.391 + h)));
    let f_rn = p_ratio
        * t_ratio.powf(-0.5)
        * (9.0 + 280.0 * h * (-4.170 * (t_ratio.powf(-1.0 / 3.0) - 1.0)).exp());

    let f2 = f * f;
    let classic = 1.84e-11 * (1.0 / p_ratio) * t_ratio.powf(0.5);
    let oxygen = 0.01275 * (-2239.1 / t).exp() / (f_ro + f2 / f_ro);
    let nitrogen = 0.1068 * (-3352.0 / t).exp() / (f_rn + f2 / f_rn);
    let alpha = 8.686 * f2 * (classic + t_ratio.powf(-2.5) * (oxygen + nitrogen));

    Ok(sanitize_zero(alpha.max(0.0)))
}

pub fn compute_air_absorption_profile(
    air: &AirCondition,
) -> Result<BTreeMap<FrequencyBand, f64>, DrrDistanceCueError> {
    air.validate()?;
    let mut profile = BTreeMap::new();
    for band in FrequencyBand::all_bands() {
        let alpha = compute_air_absorption_db_per_m(air, band.center_hz())?;
        profile.insert(band, alpha);
    }
    Ok(profile)
}

pub fn compute_air_attenuation_db(
    air: &AirCondition,
    freq_hz: f64,
    distance_m: f64,
) -> Result<f64, DrrDistanceCueError> {
    let d = check_range(distance_m, 0.0, MAX_DISTANCE_M * 5.0, "distance_m")?;
    let alpha = compute_air_absorption_db_per_m(air, freq_hz)?;
    Ok(sanitize_zero(alpha * d))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SourceDirectivity {
    Omnidirectional,
    Cardioid,
    Supercardioid,
    Hypercardioid,
    Bidirectional,
    Custom(f64),
}

impl SourceDirectivity {
    pub fn directivity_factor_q(&self) -> Result<f64, DrrDistanceCueError> {
        match self {
            Self::Omnidirectional => Ok(1.0),
            Self::Cardioid => Ok(3.0),
            Self::Supercardioid => Ok(3.7),
            Self::Hypercardioid => Ok(4.0),
            Self::Bidirectional => Ok(3.0),
            Self::Custom(q) => {
                check_range(*q, MIN_DIRECTIVITY_Q, MAX_DIRECTIVITY_Q, "directivity_q")
            }
        }
    }

    pub fn directivity_index_db(&self) -> Result<f64, DrrDistanceCueError> {
        let q = self.directivity_factor_q()?;
        Ok(sanitize_zero(10.0 * q.log10()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomAcousticSpec {
    pub volume_m3: f64,
    pub surface_area_m2: f64,
    pub rt60_seconds: f64,
    pub mean_absorption_alpha: f64,
    pub early_late_split_ms: f64,
    pub source_listener_min_m: f64,
    pub source_listener_max_m: f64,
}

impl RoomAcousticSpec {
    pub fn validate(&self) -> Result<(), DrrDistanceCueError> {
        let v = check_range(
            self.volume_m3,
            MIN_ROOM_VOLUME_M3,
            MAX_ROOM_VOLUME_M3,
            "volume_m3",
        )?;
        let s = check_range(
            self.surface_area_m2,
            MIN_SURFACE_AREA_M2,
            MAX_SURFACE_AREA_M2,
            "surface_area_m2",
        )?;
        let _ = check_range(
            self.rt60_seconds,
            MIN_RT60_SECONDS,
            MAX_RT60_SECONDS,
            "rt60_seconds",
        )?;
        let _ = check_range(
            self.mean_absorption_alpha,
            MIN_ABSORPTION,
            MAX_ABSORPTION,
            "mean_absorption_alpha",
        )?;
        let _ = check_range(
            self.early_late_split_ms,
            MIN_EARLY_LATE_SPLIT_MS,
            MAX_EARLY_LATE_SPLIT_MS,
            "early_late_split_ms",
        )?;
        let d_min = check_range(
            self.source_listener_min_m,
            MIN_DISTANCE_M,
            MAX_DISTANCE_M,
            "source_listener_min_m",
        )?;
        let d_max = check_range(
            self.source_listener_max_m,
            MIN_DISTANCE_M,
            MAX_DISTANCE_M,
            "source_listener_max_m",
        )?;
        if d_min >= d_max {
            return Err(DrrDistanceCueError::InvalidDistanceBounds);
        }
        let min_sphere_area = (36.0 * PI * v * v).powf(1.0 / 3.0);
        if s < min_sphere_area * 0.9 {
            return Err(DrrDistanceCueError::InvalidRoomGeometry);
        }
        Ok(())
    }

    pub fn sabine_equivalent_absorption_m2(&self) -> Result<f64, DrrDistanceCueError> {
        self.validate()?;
        Ok(SABINE_CONSTANT * self.volume_m3 / self.rt60_seconds)
    }

    pub fn sabine_rt60_estimate(&self) -> Result<f64, DrrDistanceCueError> {
        self.validate()?;
        let total_a = self.surface_area_m2 * self.mean_absorption_alpha;
        if total_a <= EPSILON {
            return Err(DrrDistanceCueError::OutOfRange {
                field: "mean_absorption_alpha",
            });
        }
        Ok(SABINE_CONSTANT * self.volume_m3 / total_a)
    }

    pub fn mean_free_path_m(&self) -> Result<f64, DrrDistanceCueError> {
        self.validate()?;
        Ok(4.0 * self.volume_m3 / self.surface_area_m2)
    }

    pub fn critical_distance_m(
        &self,
        directivity: SourceDirectivity,
    ) -> Result<f64, DrrDistanceCueError> {
        self.validate()?;
        let q = directivity.directivity_factor_q()?;
        let eq_a = self.sabine_equivalent_absorption_m2()?;
        let dc = (q * eq_a / (16.0 * PI)).sqrt();
        Ok(sanitize_zero(dc))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DrrCurveLaw {
    PhysicalSabine,
    NearFieldSoftened,
    CinemaControlled,
    HyperExternalized,
}

impl DrrCurveLaw {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::PhysicalSabine => "物理赛宾衰减律",
            Self::NearFieldSoftened => "近场柔化衰减律",
            Self::CinemaControlled => "影院受控衰减律",
            Self::HyperExternalized => "增强外化衰减律",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrrCurveConfig {
    pub law: DrrCurveLaw,
    pub reference_distance_m: f64,
    pub distance_exponent: f64,
    pub drr_clamp_min_db: f64,
    pub drr_clamp_max_db: f64,
    pub early_reflection_slope: f64,
    pub late_tail_diffusion_weight: f64,
    pub air_coupling_strength: f64,
}

impl DrrCurveConfig {
    pub fn default_physical() -> Self {
        Self {
            law: DrrCurveLaw::PhysicalSabine,
            reference_distance_m: 1.0,
            distance_exponent: 1.0,
            drr_clamp_min_db: -30.0,
            drr_clamp_max_db: 30.0,
            early_reflection_slope: 0.45,
            late_tail_diffusion_weight: 0.65,
            air_coupling_strength: 1.0,
        }
    }

    pub fn validate(&self) -> Result<(), DrrDistanceCueError> {
        let _ = check_range(
            self.reference_distance_m,
            MIN_DISTANCE_M,
            25.0,
            "reference_distance_m",
        )?;
        let _ = check_range(self.distance_exponent, 0.25, 2.5, "distance_exponent")?;
        let d_min = check_range(self.drr_clamp_min_db, -60.0, 0.0, "drr_clamp_min_db")?;
        let d_max = check_range(self.drr_clamp_max_db, 0.0, 60.0, "drr_clamp_max_db")?;
        if d_min >= d_max {
            return Err(DrrDistanceCueError::InvalidDrrClampBounds);
        }
        let _ = check_range(
            self.early_reflection_slope,
            0.0,
            2.0,
            "early_reflection_slope",
        )?;
        let _ = check_range(
            self.late_tail_diffusion_weight,
            0.05,
            1.0,
            "late_tail_diffusion_weight",
        )?;
        let _ = check_range(
            self.air_coupling_strength,
            0.0,
            1.0,
            "air_coupling_strength",
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DistanceCueEvaluation {
    pub distance_m: f64,
    pub critical_distance_m: f64,
    pub distance_over_dc: f64,
    pub zone: DistancePerceptionZone,
    pub drr_raw_db: f64,
    pub drr_shaped_db: f64,
    pub direct_gain: f64,
    pub early_gain: f64,
    pub late_gain: f64,
    pub early_to_late_ratio_db: f64,
    pub predelay_ms: f64,
    pub binaural_externalization_index: f64,
    pub recommended_lpf_hz: f64,
    pub hf_tilt_db_per_octave: f64,
    pub air_loss_direct_db: BTreeMap<FrequencyBand, f64>,
    pub coupled_drr_by_band_db: BTreeMap<FrequencyBand, f64>,
}

fn shape_drr_db(raw_drr_db: f64, ratio: f64, config: &DrrCurveConfig) -> f64 {
    let shaped = match config.law {
        DrrCurveLaw::PhysicalSabine => raw_drr_db,
        DrrCurveLaw::NearFieldSoftened => {
            if ratio < 1.0 {
                let soft_ratio = (ratio * ratio + 0.04).sqrt();
                20.0 * config.distance_exponent * (1.0 / soft_ratio).log10()
            } else {
                raw_drr_db
            }
        }
        DrrCurveLaw::CinemaControlled => raw_drr_db * 0.85,
        DrrCurveLaw::HyperExternalized => raw_drr_db - 2.5 * (ratio / (ratio + 1.0)),
    };
    sanitize_zero(shaped.clamp(config.drr_clamp_min_db, config.drr_clamp_max_db))
}

fn compute_recommended_lpf_hz(loss_8k_db: f64, loss_16k_db: f64) -> f64 {
    let effective = loss_8k_db * 0.6 + loss_16k_db * 0.4;
    let cutoff = 20_000.0 * (-effective * 0.14).exp();
    cutoff.clamp(2_400.0, 20_000.0)
}

pub fn evaluate_distance_cue(
    room: &RoomAcousticSpec,
    air: &AirCondition,
    directivity: SourceDirectivity,
    config: &DrrCurveConfig,
    distance_m: f64,
) -> Result<DistanceCueEvaluation, DrrDistanceCueError> {
    room.validate()?;
    air.validate()?;
    config.validate()?;
    let d = check_range(distance_m, MIN_DISTANCE_M, MAX_DISTANCE_M, "distance_m")?;

    let dc = room.critical_distance_m(directivity)?;
    let ratio = (d / dc.max(EPSILON)).max(EPSILON);
    let zone = DistancePerceptionZone::from_ratio(ratio);

    let drr_raw_db = sanitize_zero(20.0 * config.distance_exponent * (1.0 / ratio).log10());
    let drr_shaped_db = shape_drr_db(drr_raw_db, ratio, config);

    let drr_linear_energy = 10.0_f64.powf(drr_shaped_db / 10.0);
    let direct_energy = drr_linear_energy / (1.0 + drr_linear_energy);
    let reverb_energy = (1.0 - direct_energy).max(0.0);

    let distance_progress = (ratio / (1.0 + ratio)).clamp(0.0, 1.0);
    let late_fraction =
        (config.late_tail_diffusion_weight * (0.25 + 0.75 * distance_progress)).clamp(0.05, 0.95);
    let early_fraction = (1.0 - late_fraction).max(0.0);

    let late_energy = reverb_energy * late_fraction;
    let early_energy = reverb_energy * early_fraction;

    let energy_sum = direct_energy + early_energy + late_energy;
    if (energy_sum - 1.0).abs() > 1e-9 || !energy_sum.is_finite() {
        return Err(DrrDistanceCueError::EnergyNormalizationFailed);
    }

    let direct_gain = sanitize_zero(direct_energy.sqrt());
    let early_gain = sanitize_zero(early_energy.sqrt());
    let late_gain = sanitize_zero(late_energy.sqrt());

    let early_to_late_ratio_db =
        sanitize_zero(10.0 * ((early_energy.max(EPSILON)) / (late_energy.max(EPSILON))).log10());

    let speed = air.speed_of_sound_mps()?;
    let mfp = room.mean_free_path_m()?;
    let predelay_ms = sanitize_zero((mfp / speed) * 1_000.0 * (1.0 - 0.35 * distance_progress));

    let binaural_externalization_index =
        sanitize_zero((reverb_energy * 0.75 + distance_progress * 0.25).clamp(0.0, 1.0));

    let reverb_effective_path_m =
        (d + mfp * (0.5 + config.early_reflection_slope)).min(MAX_DISTANCE_M * 4.0);
    let mut air_loss_direct_db = BTreeMap::new();
    let mut coupled_drr_by_band_db = BTreeMap::new();

    for band in FrequencyBand::all_bands() {
        let alpha = compute_air_absorption_db_per_m(air, band.center_hz())?;
        let direct_loss = sanitize_zero(alpha * d * config.air_coupling_strength);
        let reverb_loss =
            sanitize_zero(alpha * reverb_effective_path_m * config.air_coupling_strength);
        let coupled_drr = sanitize_zero(drr_shaped_db - (direct_loss - reverb_loss * 0.25));
        air_loss_direct_db.insert(band, direct_loss);
        coupled_drr_by_band_db.insert(band, coupled_drr);
    }

    let loss_1k = air_loss_direct_db
        .get(&FrequencyBand::Hz1000)
        .copied()
        .unwrap_or(0.0);
    let loss_8k = air_loss_direct_db
        .get(&FrequencyBand::Hz8000)
        .copied()
        .unwrap_or(0.0);
    let loss_16k = air_loss_direct_db
        .get(&FrequencyBand::Hz16000)
        .copied()
        .unwrap_or(0.0);

    let hf_tilt_db_per_octave = sanitize_zero(-(loss_16k - loss_1k) / 4.0);
    let recommended_lpf_hz = compute_recommended_lpf_hz(loss_8k, loss_16k);

    Ok(DistanceCueEvaluation {
        distance_m: d,
        critical_distance_m: dc,
        distance_over_dc: ratio,
        zone,
        drr_raw_db,
        drr_shaped_db,
        direct_gain,
        early_gain,
        late_gain,
        early_to_late_ratio_db,
        predelay_ms,
        binaural_externalization_index,
        recommended_lpf_hz,
        hf_tilt_db_per_octave,
        air_loss_direct_db,
        coupled_drr_by_band_db,
    })
}

fn hash_bytes(state: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *state ^= u64::from(*byte);
        *state = state.wrapping_mul(FNV1A_PRIME);
    }
}

fn hash_f64(state: &mut u64, value: f64) {
    hash_bytes(state, &sanitize_zero(value).to_bits().to_le_bytes());
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrrDistanceCueTable {
    pub schema_version: &'static str,
    pub room: RoomAcousticSpec,
    pub air: AirCondition,
    pub directivity: SourceDirectivity,
    pub config: DrrCurveConfig,
    pub samples_by_mm: BTreeMap<u32, DistanceCueEvaluation>,
}

impl DrrDistanceCueTable {
    pub fn build(
        room: RoomAcousticSpec,
        air: AirCondition,
        directivity: SourceDirectivity,
        config: DrrCurveConfig,
        distances_m: &[f64],
    ) -> Result<Self, DrrDistanceCueError> {
        room.validate()?;
        air.validate()?;
        config.validate()?;
        if distances_m.is_empty() {
            return Err(DrrDistanceCueError::EmptyCurveTable);
        }

        let mut samples_by_mm = BTreeMap::new();
        for &d in distances_m {
            let eval = evaluate_distance_cue(&room, &air, directivity, &config, d)?;
            let mm = (eval.distance_m * 1_000.0).round() as u32;
            samples_by_mm.insert(mm, eval);
        }

        Ok(Self {
            schema_version: SCHEMA_VERSION,
            room,
            air,
            directivity,
            config,
            samples_by_mm,
        })
    }

    pub fn validate_monotonicity(&self) -> Result<(), DrrDistanceCueError> {
        if self.samples_by_mm.is_empty() {
            return Err(DrrDistanceCueError::EmptyCurveTable);
        }
        let mut prev_drr: Option<f64> = None;
        let mut prev_loss_16k: Option<f64> = None;
        for (&mm, eval) in &self.samples_by_mm {
            if let Some(p) = prev_drr
                && eval.drr_shaped_db > p + 1e-9
            {
                return Err(DrrDistanceCueError::MonotonicityViolation { distance_mm: mm });
            }
            prev_drr = Some(eval.drr_shaped_db);

            let loss_16k = eval
                .air_loss_direct_db
                .get(&FrequencyBand::Hz16000)
                .copied()
                .unwrap_or(0.0);
            if let Some(pl) = prev_loss_16k
                && loss_16k + 1e-9 < pl
            {
                return Err(DrrDistanceCueError::MonotonicityViolation { distance_mm: mm });
            }
            prev_loss_16k = Some(loss_16k);
        }
        Ok(())
    }

    pub fn lookup_nearest(&self, distance_m: f64) -> Option<&DistanceCueEvaluation> {
        if !distance_m.is_finite() || distance_m < 0.0 {
            return None;
        }
        let target_mm = (distance_m * 1_000.0).round() as u32;
        let mut best: Option<(u32, &DistanceCueEvaluation)> = None;
        for (&mm, eval) in &self.samples_by_mm {
            let diff = mm.abs_diff(target_mm);
            match best {
                None => best = Some((diff, eval)),
                Some((best_diff, _)) if diff < best_diff => best = Some((diff, eval)),
                _ => {}
            }
        }
        best.map(|(_, eval)| eval)
    }

    pub fn interpolate_drr_db(&self, distance_m: f64) -> Result<f64, DrrDistanceCueError> {
        let d = check_range(distance_m, MIN_DISTANCE_M, MAX_DISTANCE_M, "distance_m")?;
        if self.samples_by_mm.is_empty() {
            return Err(DrrDistanceCueError::EmptyCurveTable);
        }
        let target_mm = (d * 1_000.0).round() as u32;
        let lower = self.samples_by_mm.range(..=target_mm).next_back();
        let upper = self.samples_by_mm.range(target_mm..).next();

        match (lower, upper) {
            (Some((_, l)), Some((_, u))) => {
                if (u.distance_m - l.distance_m).abs() <= EPSILON {
                    return Ok(l.drr_shaped_db);
                }
                let t = ((d - l.distance_m) / (u.distance_m - l.distance_m)).clamp(0.0, 1.0);
                Ok(sanitize_zero(
                    l.drr_shaped_db + (u.drr_shaped_db - l.drr_shaped_db) * t,
                ))
            }
            (Some((_, l)), None) => Ok(l.drr_shaped_db),
            (None, Some((_, u))) => Ok(u.drr_shaped_db),
            (None, None) => Err(DrrDistanceCueError::EmptyCurveTable),
        }
    }

    pub fn covered_zones(&self) -> BTreeSet<DistancePerceptionZone> {
        let mut zones = BTreeSet::new();
        for eval in self.samples_by_mm.values() {
            zones.insert(eval.zone);
        }
        zones
    }

    pub fn fnv1a_64_fingerprint(&self) -> u64 {
        let mut state = FNV1A_OFFSET_BASIS;
        hash_bytes(&mut state, self.schema_version.as_bytes());
        hash_f64(&mut state, self.room.volume_m3);
        hash_f64(&mut state, self.room.surface_area_m2);
        hash_f64(&mut state, self.room.rt60_seconds);
        hash_f64(&mut state, self.air.temperature_celsius);
        hash_f64(&mut state, self.air.relative_humidity_pct);
        hash_f64(&mut state, self.air.pressure_kpa);
        hash_f64(&mut state, self.config.reference_distance_m);
        hash_f64(&mut state, self.config.distance_exponent);
        hash_f64(&mut state, self.config.air_coupling_strength);
        for (&mm, eval) in &self.samples_by_mm {
            hash_bytes(&mut state, &mm.to_le_bytes());
            hash_f64(&mut state, eval.drr_shaped_db);
            hash_f64(&mut state, eval.direct_gain);
            hash_f64(&mut state, eval.early_gain);
            hash_f64(&mut state, eval.late_gain);
            for (&band, &loss) in &eval.air_loss_direct_db {
                hash_f64(&mut state, band.center_hz());
                hash_f64(&mut state, loss);
            }
        }
        state
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DistanceCuePreset {
    ControlRoomNearfield,
    IntimateVocalBooth,
    ScoringStageLarge,
    ConcertHallSymphonic,
    OutdoorOpenAir,
}

impl DistanceCuePreset {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::ControlRoomNearfield => "控制室近场监听",
            Self::IntimateVocalBooth => "亲密人声录音声学室",
            Self::ScoringStageLarge => "大型配乐录音棚",
            Self::ConcertHallSymphonic => "交响音乐厅",
            Self::OutdoorOpenAir => "室外开阔声场",
        }
    }

    pub fn from_slug(slug: &str) -> Result<Self, DrrDistanceCueError> {
        match slug {
            "control_room_nearfield" => Ok(Self::ControlRoomNearfield),
            "intimate_vocal_booth" => Ok(Self::IntimateVocalBooth),
            "scoring_stage_large" => Ok(Self::ScoringStageLarge),
            "concert_hall_symphonic" => Ok(Self::ConcertHallSymphonic),
            "outdoor_open_air" => Ok(Self::OutdoorOpenAir),
            _ => Err(DrrDistanceCueError::InvalidPresetName),
        }
    }

    pub fn build_spec(
        &self,
    ) -> (
        RoomAcousticSpec,
        AirCondition,
        SourceDirectivity,
        DrrCurveConfig,
    ) {
        match self {
            Self::ControlRoomNearfield => (
                RoomAcousticSpec {
                    volume_m3: 110.0,
                    surface_area_m2: 145.0,
                    rt60_seconds: 0.28,
                    mean_absorption_alpha: 0.44,
                    early_late_split_ms: 40.0,
                    source_listener_min_m: 0.5,
                    source_listener_max_m: 5.0,
                },
                AirCondition::studio_standard(),
                SourceDirectivity::Cardioid,
                DrrCurveConfig {
                    law: DrrCurveLaw::NearFieldSoftened,
                    reference_distance_m: 1.0,
                    distance_exponent: 1.0,
                    drr_clamp_min_db: -24.0,
                    drr_clamp_max_db: 24.0,
                    early_reflection_slope: 0.35,
                    late_tail_diffusion_weight: 0.55,
                    air_coupling_strength: 1.0,
                },
            ),
            Self::IntimateVocalBooth => (
                RoomAcousticSpec {
                    volume_m3: 24.0,
                    surface_area_m2: 52.0,
                    rt60_seconds: 0.16,
                    mean_absorption_alpha: 0.46,
                    early_late_split_ms: 25.0,
                    source_listener_min_m: 0.15,
                    source_listener_max_m: 3.0,
                },
                AirCondition::studio_standard(),
                SourceDirectivity::Cardioid,
                DrrCurveConfig::default_physical(),
            ),
            Self::ScoringStageLarge => (
                RoomAcousticSpec {
                    volume_m3: 3_600.0,
                    surface_area_m2: 1_550.0,
                    rt60_seconds: 1.35,
                    mean_absorption_alpha: 0.28,
                    early_late_split_ms: 65.0,
                    source_listener_min_m: 1.0,
                    source_listener_max_m: 32.0,
                },
                AirCondition::studio_standard(),
                SourceDirectivity::Omnidirectional,
                DrrCurveConfig {
                    law: DrrCurveLaw::CinemaControlled,
                    reference_distance_m: 1.5,
                    distance_exponent: 1.0,
                    drr_clamp_min_db: -28.0,
                    drr_clamp_max_db: 28.0,
                    early_reflection_slope: 0.55,
                    late_tail_diffusion_weight: 0.72,
                    air_coupling_strength: 1.0,
                },
            ),
            Self::ConcertHallSymphonic => (
                RoomAcousticSpec {
                    volume_m3: 18_500.0,
                    surface_area_m2: 4_800.0,
                    rt60_seconds: 2.05,
                    mean_absorption_alpha: 0.30,
                    early_late_split_ms: 80.0,
                    source_listener_min_m: 2.0,
                    source_listener_max_m: 48.0,
                },
                AirCondition::dry_hall(),
                SourceDirectivity::Omnidirectional,
                DrrCurveConfig {
                    law: DrrCurveLaw::HyperExternalized,
                    reference_distance_m: 2.0,
                    distance_exponent: 1.0,
                    drr_clamp_min_db: -32.0,
                    drr_clamp_max_db: 26.0,
                    early_reflection_slope: 0.65,
                    late_tail_diffusion_weight: 0.78,
                    air_coupling_strength: 1.0,
                },
            ),
            Self::OutdoorOpenAir => (
                RoomAcousticSpec {
                    volume_m3: 240_000.0,
                    surface_area_m2: 38_000.0,
                    rt60_seconds: 0.35,
                    mean_absorption_alpha: 0.90,
                    early_late_split_ms: 120.0,
                    source_listener_min_m: 1.0,
                    source_listener_max_m: 120.0,
                },
                AirCondition::humid_stage(),
                SourceDirectivity::Omnidirectional,
                DrrCurveConfig::default_physical(),
            ),
        }
    }

    pub fn all_presets() -> [DistanceCuePreset; 5] {
        [
            Self::ControlRoomNearfield,
            Self::IntimateVocalBooth,
            Self::ScoringStageLarge,
            Self::ConcertHallSymphonic,
            Self::OutdoorOpenAir,
        ]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CouplingSpecSnapshot {
    pub schema_version: &'static str,
    pub preset_label_zh: &'static str,
    pub critical_distance_m: f64,
    pub sample_count: usize,
    pub fingerprint_fnv1a: u64,
}

impl CouplingSpecSnapshot {
    pub fn from_preset(
        preset: DistanceCuePreset,
        distances_m: &[f64],
    ) -> Result<Self, DrrDistanceCueError> {
        let (room, air, directivity, config) = preset.build_spec();
        let table = DrrDistanceCueTable::build(room, air, directivity, config, distances_m)?;
        table.validate_monotonicity()?;
        let critical_distance_m = room.critical_distance_m(directivity)?;
        Ok(Self {
            schema_version: SCHEMA_VERSION,
            preset_label_zh: preset.label_zh(),
            critical_distance_m,
            sample_count: table.samples_by_mm.len(),
            fingerprint_fnv1a: table.fnv1a_64_fingerprint(),
        })
    }

    pub fn to_canonical_summary(&self) -> String {
        format!(
            "规范版本={} | 预设={} | 临界距离={:.3}米 | 采样点={} | 指纹={:016x}",
            self.schema_version,
            self.preset_label_zh,
            self.critical_distance_m,
            self.sample_count,
            self.fingerprint_fnv1a
        )
    }
}

#[cfg(test)]
mod tests;
