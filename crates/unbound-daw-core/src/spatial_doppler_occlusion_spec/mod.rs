use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
const MIN_SPEED_OF_SOUND_MPS: f64 = 50.0;
const MAX_SPEED_OF_SOUND_MPS: f64 = 2000.0;
const MIN_CUTOFF_FLOOR_HZ: f64 = 20.0;
const MAX_CUTOFF_CEIL_HZ: f64 = 24_000.0;
const DEFAULT_MIN_CUTOFF_HZ: f64 = 180.0;
const DEFAULT_MAX_CUTOFF_HZ: f64 = 20_000.0;
const DEFAULT_MAX_ATTENUATION_DB: f64 = 36.0;
const HARD_MAX_ATTENUATION_DB: f64 = 96.0;
const DEFAULT_TRANSMISSION_FLOOR: f64 = 0.02;
const DEFAULT_SMOOTHING_TIME_MS: f64 = 18.0;
const MAX_SMOOTHING_TIME_MS: f64 = 5_000.0;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const NYQUIST_SAFETY_FACTOR: f64 = 0.45;
const MAX_OBSTACLE_LAYERS: usize = 16;
const MAX_THICKNESS_METERS: f64 = 50.0;
const DEFAULT_MAX_SOURCE_SPEED_MPS: f64 = 120.0;
const DEFAULT_MAX_LISTENER_SPEED_MPS: f64 = 60.0;
const DEFAULT_MAX_RELATIVE_SPEED_MPS: f64 = 150.0;
const HARD_MAX_RELATIVE_SPEED_RATIO: f64 = 0.85;
const DEFAULT_MIN_PITCH_RATIO: f64 = 0.25;
const DEFAULT_MAX_PITCH_RATIO: f64 = 4.0;
const MIN_ALLOWED_PITCH_RATIO: f64 = 0.1;
const MAX_ALLOWED_PITCH_RATIO: f64 = 8.0;
const MAX_DOPPLER_SCALE: f64 = 2.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-20;
const MIN_DISTANCE_METERS: f64 = 1.0e-6;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpatialDopplerOcclusionError {
    NonFiniteValue {
        field: &'static str,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    OutOfRange {
        field: &'static str,
        value: String,
        min: String,
        max: String,
    },
    TooManyObstacleLayers {
        count: usize,
        max_allowed: usize,
    },
    InvalidCutoffOrder {
        min_cutoff_hz: String,
        max_cutoff_hz: String,
    },
    InvalidDopplerRatioBounds {
        min_ratio: String,
        max_ratio: String,
    },
    SpeedOfSoundOutOfRange {
        speed_of_sound_mps: String,
    },
}

impl SpatialDopplerOcclusionError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteValue { .. } => "输入参数包含非法数值（NaN 或无穷大）",
            Self::InvalidSampleRate { .. } => "采样率超出允许范围（8000 至 384000 Hz）",
            Self::OutOfRange { .. } => "输入参数超出允许范围",
            Self::TooManyObstacleLayers { .. } => "障碍物遮挡层数超出最大限制（最多 16 层）",
            Self::InvalidCutoffOrder { .. } => "最小低通截止频率必须小于或等于最大截止频率",
            Self::InvalidDopplerRatioBounds { .. } => {
                "多普勒音高比下限必须小于或等于上限且位于合法区间"
            }
            Self::SpeedOfSoundOutOfRange { .. } => "声速超出物理允许范围（50 至 2000 m/s）",
        }
    }
}

impl fmt::Display for SpatialDopplerOcclusionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteValue { field } => {
                write!(f, "字段“{field}”包含非法数值（NaN 或无穷大）")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率 {sample_rate_hz} Hz 无效，允许范围为 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz"
                )
            }
            Self::OutOfRange {
                field,
                value,
                min,
                max,
            } => {
                write!(
                    f,
                    "字段“{field}”数值 {value} 超出范围（允许 {min} 至 {max}）"
                )
            }
            Self::TooManyObstacleLayers { count, max_allowed } => {
                write!(f, "障碍物层数 {count} 超出上限 {max_allowed}")
            }
            Self::InvalidCutoffOrder {
                min_cutoff_hz,
                max_cutoff_hz,
            } => {
                write!(
                    f,
                    "截止频率顺序非法：最低 {min_cutoff_hz} Hz 大于最高 {max_cutoff_hz} Hz"
                )
            }
            Self::InvalidDopplerRatioBounds {
                min_ratio,
                max_ratio,
            } => {
                write!(
                    f,
                    "多普勒音高比区间非法：下限 {min_ratio} 大于上限 {max_ratio}"
                )
            }
            Self::SpeedOfSoundOutOfRange { speed_of_sound_mps } => {
                write!(
                    f,
                    "声速 {speed_of_sound_mps} m/s 超出允许范围（{MIN_SPEED_OF_SOUND_MPS} 至 {MAX_SPEED_OF_SOUND_MPS} m/s）"
                )
            }
        }
    }
}

impl Error for SpatialDopplerOcclusionError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ObstacleMaterial {
    Air,
    Curtain,
    Glass,
    Wood,
    Drywall,
    Brick,
    Concrete,
    Steel,
}

impl ObstacleMaterial {
    pub fn all() -> [Self; 8] {
        [
            Self::Air,
            Self::Curtain,
            Self::Glass,
            Self::Wood,
            Self::Drywall,
            Self::Brick,
            Self::Concrete,
            Self::Steel,
        ]
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Air => "空气",
            Self::Curtain => "厚帘",
            Self::Glass => "玻璃",
            Self::Wood => "木材",
            Self::Drywall => "石膏板",
            Self::Brick => "砖墙",
            Self::Concrete => "混凝土",
            Self::Steel => "钢板",
        }
    }

    pub fn optical_density_per_meter(self) -> f64 {
        match self {
            Self::Air => 0.0,
            Self::Curtain => 0.9,
            Self::Glass => 1.8,
            Self::Wood => 2.4,
            Self::Drywall => 2.8,
            Self::Brick => 4.2,
            Self::Concrete => 5.5,
            Self::Steel => 7.0,
        }
    }

    pub fn attenuation_db_per_unit(self) -> f64 {
        match self {
            Self::Air => 0.0,
            Self::Curtain => 2.5,
            Self::Glass => 6.0,
            Self::Wood => 8.0,
            Self::Drywall => 9.5,
            Self::Brick => 14.0,
            Self::Concrete => 18.0,
            Self::Steel => 22.0,
        }
    }

    pub fn occlusion_contribution(self, thickness_meters: f64) -> f64 {
        let clamped_thickness = sanitize_zero(thickness_meters.clamp(0.0, MAX_THICKNESS_METERS));
        if clamped_thickness == 0.0 || matches!(self, Self::Air) {
            return 0.0;
        }
        let attenuation_units = clamped_thickness * self.optical_density_per_meter();
        (1.0 - (-attenuation_units).exp()).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObstacleLayer {
    pub material: ObstacleMaterial,
    pub thickness_meters: f64,
    pub coverage: f64,
}

impl ObstacleLayer {
    pub fn new(material: ObstacleMaterial, thickness_meters: f64, coverage: f64) -> Self {
        Self {
            material,
            thickness_meters,
            coverage,
        }
    }

    pub fn validate(&self) -> Result<(), SpatialDopplerOcclusionError> {
        ensure_finite(self.thickness_meters, "thickness_meters")?;
        ensure_finite(self.coverage, "coverage")?;
        ensure_in_range(
            self.thickness_meters,
            0.0,
            MAX_THICKNESS_METERS,
            "thickness_meters",
        )?;
        ensure_in_range(self.coverage, 0.0, 1.0, "coverage")?;
        Ok(())
    }

    pub fn effective_transmission(&self) -> f64 {
        let raw_occ = self.material.occlusion_contribution(self.thickness_meters);
        let effective_occ = (raw_occ * self.coverage).clamp(0.0, 1.0);
        (1.0 - effective_occ).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OcclusionSpec {
    pub min_cutoff_hz: f64,
    pub max_cutoff_hz: f64,
    pub max_attenuation_db: f64,
    pub transmission_floor: f64,
    pub smoothing_time_ms: f64,
}

impl Default for OcclusionSpec {
    fn default() -> Self {
        Self {
            min_cutoff_hz: DEFAULT_MIN_CUTOFF_HZ,
            max_cutoff_hz: DEFAULT_MAX_CUTOFF_HZ,
            max_attenuation_db: DEFAULT_MAX_ATTENUATION_DB,
            transmission_floor: DEFAULT_TRANSMISSION_FLOOR,
            smoothing_time_ms: DEFAULT_SMOOTHING_TIME_MS,
        }
    }
}

impl OcclusionSpec {
    pub fn validate(&self, sample_rate_hz: u32) -> Result<f64, SpatialDopplerOcclusionError> {
        ensure_sample_rate(sample_rate_hz)?;
        ensure_finite(self.min_cutoff_hz, "min_cutoff_hz")?;
        ensure_finite(self.max_cutoff_hz, "max_cutoff_hz")?;
        ensure_finite(self.max_attenuation_db, "max_attenuation_db")?;
        ensure_finite(self.transmission_floor, "transmission_floor")?;
        ensure_finite(self.smoothing_time_ms, "smoothing_time_ms")?;

        ensure_in_range(
            self.min_cutoff_hz,
            MIN_CUTOFF_FLOOR_HZ,
            MAX_CUTOFF_CEIL_HZ,
            "min_cutoff_hz",
        )?;
        ensure_in_range(
            self.max_cutoff_hz,
            MIN_CUTOFF_FLOOR_HZ,
            MAX_CUTOFF_CEIL_HZ,
            "max_cutoff_hz",
        )?;
        if self.min_cutoff_hz > self.max_cutoff_hz {
            return Err(SpatialDopplerOcclusionError::InvalidCutoffOrder {
                min_cutoff_hz: format!("{:.2}", self.min_cutoff_hz),
                max_cutoff_hz: format!("{:.2}", self.max_cutoff_hz),
            });
        }
        ensure_in_range(
            self.max_attenuation_db,
            0.0,
            HARD_MAX_ATTENUATION_DB,
            "max_attenuation_db",
        )?;
        ensure_in_range(self.transmission_floor, 0.0, 1.0, "transmission_floor")?;
        ensure_in_range(
            self.smoothing_time_ms,
            0.0,
            MAX_SMOOTHING_TIME_MS,
            "smoothing_time_ms",
        )?;

        let nyquist_cap = (sample_rate_hz as f64) * NYQUIST_SAFETY_FACTOR;
        Ok(nyquist_cap)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OcclusionEvaluation {
    pub occlusion_factor: f64,
    pub effective_transmission: f64,
    pub lowpass_cutoff_hz: f64,
    pub attenuation_db: f64,
    pub gain_linear: f64,
    pub layer_count: usize,
    pub smoothing_coeff: f64,
    pub is_fully_occluded: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn zero() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }

    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    pub fn ensure_finite(self, prefix: &'static str) -> Result<(), SpatialDopplerOcclusionError> {
        if !self.is_finite() {
            return Err(SpatialDopplerOcclusionError::NonFiniteValue { field: prefix });
        }
        Ok(())
    }

    pub fn sub(self, rhs: Self) -> Self {
        Self {
            x: self.x - rhs.x,
            y: self.y - rhs.y,
            z: self.z - rhs.z,
        }
    }

    pub fn dot(self, rhs: Self) -> f64 {
        self.x * rhs.x + self.y * rhs.y + self.z * rhs.z
    }

    pub fn length(self) -> f64 {
        self.dot(self).max(0.0).sqrt()
    }

    pub fn scale(self, factor: f64) -> Self {
        Self {
            x: sanitize_zero(self.x * factor),
            y: sanitize_zero(self.y * factor),
            z: sanitize_zero(self.z * factor),
        }
    }

    pub fn clamp_magnitude(self, max_magnitude: f64) -> (Self, f64, f64, bool) {
        let raw_mag = sanitize_zero(self.length());
        let cap = max_magnitude.max(0.0);
        if raw_mag <= cap || raw_mag <= MIN_DISTANCE_METERS {
            let clean = Self {
                x: sanitize_zero(self.x),
                y: sanitize_zero(self.y),
                z: sanitize_zero(self.z),
            };
            return (clean, raw_mag, raw_mag, false);
        }
        let ratio = cap / raw_mag;
        (self.scale(ratio), raw_mag, cap, true)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DopplerSpec {
    pub speed_of_sound_mps: f64,
    pub doppler_scale: f64,
    pub max_source_speed_mps: f64,
    pub max_listener_speed_mps: f64,
    pub max_relative_speed_mps: f64,
    pub min_pitch_ratio: f64,
    pub max_pitch_ratio: f64,
    pub smoothing_time_ms: f64,
}

impl Default for DopplerSpec {
    fn default() -> Self {
        Self {
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            doppler_scale: 1.0,
            max_source_speed_mps: DEFAULT_MAX_SOURCE_SPEED_MPS,
            max_listener_speed_mps: DEFAULT_MAX_LISTENER_SPEED_MPS,
            max_relative_speed_mps: DEFAULT_MAX_RELATIVE_SPEED_MPS,
            min_pitch_ratio: DEFAULT_MIN_PITCH_RATIO,
            max_pitch_ratio: DEFAULT_MAX_PITCH_RATIO,
            smoothing_time_ms: DEFAULT_SMOOTHING_TIME_MS,
        }
    }
}

impl DopplerSpec {
    pub fn validate(&self) -> Result<(), SpatialDopplerOcclusionError> {
        ensure_finite(self.speed_of_sound_mps, "speed_of_sound_mps")?;
        if self.speed_of_sound_mps < MIN_SPEED_OF_SOUND_MPS
            || self.speed_of_sound_mps > MAX_SPEED_OF_SOUND_MPS
        {
            return Err(SpatialDopplerOcclusionError::SpeedOfSoundOutOfRange {
                speed_of_sound_mps: format!("{:.2}", self.speed_of_sound_mps),
            });
        }

        ensure_finite(self.doppler_scale, "doppler_scale")?;
        ensure_in_range(self.doppler_scale, 0.0, MAX_DOPPLER_SCALE, "doppler_scale")?;

        let mach_limit = self.speed_of_sound_mps * HARD_MAX_RELATIVE_SPEED_RATIO;
        ensure_finite(self.max_source_speed_mps, "max_source_speed_mps")?;
        ensure_in_range(
            self.max_source_speed_mps,
            0.0,
            mach_limit,
            "max_source_speed_mps",
        )?;

        ensure_finite(self.max_listener_speed_mps, "max_listener_speed_mps")?;
        ensure_in_range(
            self.max_listener_speed_mps,
            0.0,
            mach_limit,
            "max_listener_speed_mps",
        )?;

        ensure_finite(self.max_relative_speed_mps, "max_relative_speed_mps")?;
        ensure_in_range(
            self.max_relative_speed_mps,
            0.0,
            mach_limit,
            "max_relative_speed_mps",
        )?;

        ensure_finite(self.min_pitch_ratio, "min_pitch_ratio")?;
        ensure_finite(self.max_pitch_ratio, "max_pitch_ratio")?;
        if self.min_pitch_ratio < MIN_ALLOWED_PITCH_RATIO
            || self.max_pitch_ratio > MAX_ALLOWED_PITCH_RATIO
            || self.min_pitch_ratio > self.max_pitch_ratio
        {
            return Err(SpatialDopplerOcclusionError::InvalidDopplerRatioBounds {
                min_ratio: format!("{:.3}", self.min_pitch_ratio),
                max_ratio: format!("{:.3}", self.max_pitch_ratio),
            });
        }

        ensure_finite(self.smoothing_time_ms, "smoothing_time_ms")?;
        ensure_in_range(
            self.smoothing_time_ms,
            0.0,
            MAX_SMOOTHING_TIME_MS,
            "smoothing_time_ms",
        )?;

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DopplerEvaluation {
    pub raw_source_speed_mps: f64,
    pub raw_listener_speed_mps: f64,
    pub clamped_source_speed_mps: f64,
    pub clamped_listener_speed_mps: f64,
    pub raw_relative_radial_speed_mps: f64,
    pub clamped_relative_radial_speed_mps: f64,
    pub pitch_ratio: f64,
    pub delay_rate_samples_per_sample: f64,
    pub velocity_clamped: bool,
    pub ratio_clamped: bool,
    pub smoothing_coeff: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CombinedSpatialState {
    pub occlusion: OcclusionEvaluation,
    pub doppler: DopplerEvaluation,
    pub material_layer_counts: BTreeMap<ObstacleMaterial, usize>,
    pub fingerprint_fnv1a64: u64,
}

pub fn default_speed_of_sound_mps() -> f64 {
    DEFAULT_SPEED_OF_SOUND_MPS
}

pub fn max_obstacle_layers() -> usize {
    MAX_OBSTACLE_LAYERS
}

pub fn sanitize_zero(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

pub fn db_to_linear_gain(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    let linear = 10.0_f64.powf(db / 20.0);
    sanitize_zero(linear)
}

pub fn smoothing_coeff_for_ms(
    smoothing_time_ms: f64,
    sample_rate_hz: u32,
) -> Result<f64, SpatialDopplerOcclusionError> {
    ensure_sample_rate(sample_rate_hz)?;
    ensure_finite(smoothing_time_ms, "smoothing_time_ms")?;
    ensure_in_range(
        smoothing_time_ms,
        0.0,
        MAX_SMOOTHING_TIME_MS,
        "smoothing_time_ms",
    )?;
    if smoothing_time_ms <= 0.0 {
        return Ok(1.0);
    }
    let tau_seconds = smoothing_time_ms * 0.001;
    let coeff = 1.0 - (-1.0 / (tau_seconds * (sample_rate_hz as f64))).exp();
    Ok(coeff.clamp(0.0, 1.0))
}

pub fn cutoff_for_occlusion(occlusion_factor: f64, min_cutoff_hz: f64, max_cutoff_hz: f64) -> f64 {
    let occ = occlusion_factor.clamp(0.0, 1.0);
    let low = min_cutoff_hz.max(MIN_CUTOFF_FLOOR_HZ);
    let high = max_cutoff_hz.max(low);
    if high == low {
        return low;
    }
    let ratio = low / high;
    (high * ratio.powf(occ)).clamp(low, high)
}

pub fn evaluate_occlusion_factor(
    occlusion_factor: f64,
    spec: &OcclusionSpec,
    sample_rate_hz: u32,
) -> Result<OcclusionEvaluation, SpatialDopplerOcclusionError> {
    let nyquist_cap = spec.validate(sample_rate_hz)?;
    ensure_finite(occlusion_factor, "occlusion_factor")?;
    ensure_in_range(occlusion_factor, 0.0, 1.0, "occlusion_factor")?;

    let effective_max_cutoff = spec.max_cutoff_hz.min(nyquist_cap);
    let effective_min_cutoff = spec.min_cutoff_hz.min(effective_max_cutoff);
    let occ = sanitize_zero(occlusion_factor);
    let effective_transmission = (1.0 - occ).max(spec.transmission_floor).clamp(0.0, 1.0);
    let lowpass_cutoff_hz = cutoff_for_occlusion(occ, effective_min_cutoff, effective_max_cutoff);
    let attenuation_db = sanitize_zero(-occ * spec.max_attenuation_db);
    let gain_linear = db_to_linear_gain(attenuation_db).clamp(0.0, 1.0);
    let smoothing_coeff = smoothing_coeff_for_ms(spec.smoothing_time_ms, sample_rate_hz)?;

    Ok(OcclusionEvaluation {
        occlusion_factor: occ,
        effective_transmission,
        lowpass_cutoff_hz,
        attenuation_db,
        gain_linear,
        layer_count: usize::from(occ > 0.0),
        smoothing_coeff,
        is_fully_occluded: occ >= 0.999,
    })
}

pub fn evaluate_occlusion(
    layers: &[ObstacleLayer],
    spec: &OcclusionSpec,
    sample_rate_hz: u32,
) -> Result<OcclusionEvaluation, SpatialDopplerOcclusionError> {
    if layers.len() > MAX_OBSTACLE_LAYERS {
        return Err(SpatialDopplerOcclusionError::TooManyObstacleLayers {
            count: layers.len(),
            max_allowed: MAX_OBSTACLE_LAYERS,
        });
    }
    let nyquist_cap = spec.validate(sample_rate_hz)?;
    let mut combined_transmission = 1.0_f64;
    let mut weighted_db_loss = 0.0_f64;

    for layer in layers {
        layer.validate()?;
        combined_transmission *= layer.effective_transmission();
        let layer_db =
            layer.material.attenuation_db_per_unit() * layer.thickness_meters * layer.coverage;
        weighted_db_loss += layer_db;
    }

    let clamped_transmission = combined_transmission
        .max(spec.transmission_floor)
        .clamp(0.0, 1.0);
    let raw_occlusion = (1.0 - combined_transmission).clamp(0.0, 1.0);
    let occ = sanitize_zero(raw_occlusion);
    let effective_max_cutoff = spec.max_cutoff_hz.min(nyquist_cap);
    let effective_min_cutoff = spec.min_cutoff_hz.min(effective_max_cutoff);
    let lowpass_cutoff_hz = cutoff_for_occlusion(occ, effective_min_cutoff, effective_max_cutoff);
    let attenuation_db = sanitize_zero(-weighted_db_loss.clamp(0.0, spec.max_attenuation_db));
    let gain_linear = db_to_linear_gain(attenuation_db).clamp(0.0, 1.0);
    let smoothing_coeff = smoothing_coeff_for_ms(spec.smoothing_time_ms, sample_rate_hz)?;

    Ok(OcclusionEvaluation {
        occlusion_factor: occ,
        effective_transmission: clamped_transmission,
        lowpass_cutoff_hz,
        attenuation_db,
        gain_linear,
        layer_count: layers.len(),
        smoothing_coeff,
        is_fully_occluded: occ >= 0.999,
    })
}

pub fn evaluate_doppler(
    source_pos: Vec3,
    source_vel: Vec3,
    listener_pos: Vec3,
    listener_vel: Vec3,
    spec: &DopplerSpec,
    sample_rate_hz: u32,
) -> Result<DopplerEvaluation, SpatialDopplerOcclusionError> {
    ensure_sample_rate(sample_rate_hz)?;
    spec.validate()?;
    source_pos.ensure_finite("source_pos")?;
    source_vel.ensure_finite("source_vel")?;
    listener_pos.ensure_finite("listener_pos")?;
    listener_vel.ensure_finite("listener_vel")?;

    let (clamped_src_vel, raw_src_speed, clamped_src_speed, src_clamped) =
        source_vel.clamp_magnitude(spec.max_source_speed_mps);
    let (clamped_lst_vel, raw_lst_speed, clamped_lst_speed, lst_clamped) =
        listener_vel.clamp_magnitude(spec.max_listener_speed_mps);

    let delta = source_pos.sub(listener_pos);
    let distance = delta.length();
    let smoothing_coeff = smoothing_coeff_for_ms(spec.smoothing_time_ms, sample_rate_hz)?;

    if distance <= MIN_DISTANCE_METERS || spec.doppler_scale == 0.0 {
        return Ok(DopplerEvaluation {
            raw_source_speed_mps: raw_src_speed,
            raw_listener_speed_mps: raw_lst_speed,
            clamped_source_speed_mps: clamped_src_speed,
            clamped_listener_speed_mps: clamped_lst_speed,
            raw_relative_radial_speed_mps: 0.0,
            clamped_relative_radial_speed_mps: 0.0,
            pitch_ratio: 1.0,
            delay_rate_samples_per_sample: 0.0,
            velocity_clamped: src_clamped || lst_clamped,
            ratio_clamped: false,
            smoothing_coeff,
        });
    }

    let unit_dir = delta.scale(1.0 / distance);
    let raw_rel_vel = source_vel.sub(listener_vel);
    let raw_radial_speed = sanitize_zero(raw_rel_vel.dot(unit_dir));

    let scaled_src_radial = clamped_src_vel.dot(unit_dir) * spec.doppler_scale;
    let scaled_lst_radial = clamped_lst_vel.dot(unit_dir) * spec.doppler_scale;
    let rel_radial = sanitize_zero(scaled_src_radial - scaled_lst_radial);

    let rel_cap = spec
        .max_relative_speed_mps
        .min(spec.speed_of_sound_mps * HARD_MAX_RELATIVE_SPEED_RATIO);
    let rel_clamped_flag = rel_radial.abs() > rel_cap;
    let clamped_rel_radial = sanitize_zero(rel_radial.clamp(-rel_cap, rel_cap));

    let c = spec.speed_of_sound_mps;
    let numerator = (c - scaled_lst_radial).clamp(c * 0.05, c * 1.95);
    let denominator = (c - scaled_lst_radial + clamped_rel_radial).clamp(c * 0.05, c * 1.95);
    let raw_ratio = numerator / denominator;
    let ratio_clamped = raw_ratio < spec.min_pitch_ratio || raw_ratio > spec.max_pitch_ratio;
    let pitch_ratio = raw_ratio.clamp(spec.min_pitch_ratio, spec.max_pitch_ratio);
    let delay_rate_samples_per_sample = sanitize_zero(1.0 - pitch_ratio);

    Ok(DopplerEvaluation {
        raw_source_speed_mps: raw_src_speed,
        raw_listener_speed_mps: raw_lst_speed,
        clamped_source_speed_mps: clamped_src_speed,
        clamped_listener_speed_mps: clamped_lst_speed,
        raw_relative_radial_speed_mps: raw_radial_speed,
        clamped_relative_radial_speed_mps: clamped_rel_radial,
        pitch_ratio,
        delay_rate_samples_per_sample,
        velocity_clamped: src_clamped || lst_clamped || rel_clamped_flag,
        ratio_clamped,
        smoothing_coeff,
    })
}

pub fn evaluate_combined(
    layers: &[ObstacleLayer],
    source_pos: Vec3,
    source_vel: Vec3,
    listener_pos: Vec3,
    listener_vel: Vec3,
    occlusion_spec: &OcclusionSpec,
    doppler_spec: &DopplerSpec,
    sample_rate_hz: u32,
) -> Result<CombinedSpatialState, SpatialDopplerOcclusionError> {
    let occlusion = evaluate_occlusion(layers, occlusion_spec, sample_rate_hz)?;
    let doppler = evaluate_doppler(
        source_pos,
        source_vel,
        listener_pos,
        listener_vel,
        doppler_spec,
        sample_rate_hz,
    )?;

    let mut material_layer_counts = BTreeMap::new();
    for layer in layers {
        *material_layer_counts.entry(layer.material).or_insert(0) += 1;
    }

    let mut hash = FNV1A_OFFSET_BASIS;
    hash = fnv1a_64_update(hash, &sample_rate_hz.to_le_bytes());
    hash = fnv1a_64_update(hash, &occlusion.occlusion_factor.to_bits().to_le_bytes());
    hash = fnv1a_64_update(hash, &occlusion.lowpass_cutoff_hz.to_bits().to_le_bytes());
    hash = fnv1a_64_update(hash, &occlusion.attenuation_db.to_bits().to_le_bytes());
    hash = fnv1a_64_update(hash, &doppler.pitch_ratio.to_bits().to_le_bytes());
    hash = fnv1a_64_update(
        hash,
        &doppler
            .clamped_relative_radial_speed_mps
            .to_bits()
            .to_le_bytes(),
    );
    for (material, count) in &material_layer_counts {
        hash = fnv1a_64_update(hash, &(*material as u8).to_le_bytes());
        hash = fnv1a_64_update(hash, &(*count as u64).to_le_bytes());
    }

    Ok(CombinedSpatialState {
        occlusion,
        doppler,
        material_layer_counts,
        fingerprint_fnv1a64: hash,
    })
}

pub fn fnv1a_64_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn ensure_sample_rate(sample_rate_hz: u32) -> Result<(), SpatialDopplerOcclusionError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(SpatialDopplerOcclusionError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

fn ensure_finite(value: f64, field: &'static str) -> Result<(), SpatialDopplerOcclusionError> {
    if !value.is_finite() {
        return Err(SpatialDopplerOcclusionError::NonFiniteValue { field });
    }
    Ok(())
}

fn ensure_in_range(
    value: f64,
    min: f64,
    max: f64,
    field: &'static str,
) -> Result<(), SpatialDopplerOcclusionError> {
    if value < min || value > max {
        return Err(SpatialDopplerOcclusionError::OutOfRange {
            field,
            value: format!("{value:.4}"),
            min: format!("{min:.4}"),
            max: format!("{max:.4}"),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
