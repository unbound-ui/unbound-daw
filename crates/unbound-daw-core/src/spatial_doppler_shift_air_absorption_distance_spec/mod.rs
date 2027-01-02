use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const STANDARD_TEMP_K: f64 = 293.15;
const TRIPLE_POINT_TEMP_K: f64 = 273.16;
const STANDARD_PRESSURE_KPA: f64 = 101.325;
const ZERO_CELSIUS_K: f64 = 273.15;
const ZERO_CELSIUS_SOUND_SPEED_MPS: f64 = 331.3;
const DEFAULT_TARGET_LOSS_DB: f64 = 3.0;
const DEFAULT_MIN_CUTOFF_HZ: f64 = 120.0;
const DEFAULT_MAX_CUTOFF_HZ: f64 = 20000.0;
const DEFAULT_SILENCE_FLOOR_DB: f64 = -96.0;
const EPSILON_DISTANCE_M: f64 = 1.0e-9;
const MIN_GAIN_FOR_DB: f64 = 1.0e-12;
const CUTOFF_SEARCH_ITERATIONS: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpatialPropagationError {
    NonFiniteInput {
        field: &'static str,
    },
    OutOfRange {
        field: &'static str,
        detail: &'static str,
    },
    InvalidOrder {
        detail: &'static str,
    },
    EmptyProfileId,
    ProfileNotFound {
        id: String,
    },
}

impl fmt::Display for SpatialPropagationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteInput { field } => {
                write!(f, "输入字段「{field}」必须为有限实数")
            }
            Self::OutOfRange { field, detail } => {
                write!(f, "输入字段「{field}」超出有效范围：{detail}")
            }
            Self::InvalidOrder { detail } => {
                write!(f, "参数顺序或区间无效：{detail}")
            }
            Self::EmptyProfileId => write!(f, "传播预设标识不能为空"),
            Self::ProfileNotFound { id } => {
                write!(f, "未找到指定的传播预设：{id}")
            }
        }
    }
}

impl std::error::Error for SpatialPropagationError {}

pub type PropagationResult<T> = Result<T, SpatialPropagationError>;

fn ensure_finite(value: f64, field: &'static str) -> PropagationResult<f64> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(SpatialPropagationError::NonFiniteInput { field })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> PropagationResult<Self> {
        Ok(Self {
            x: ensure_finite(x, "vec3.x")?,
            y: ensure_finite(y, "vec3.y")?,
            z: ensure_finite(z, "vec3.z")?,
        })
    }

    pub fn validate(&self, label: &'static str) -> PropagationResult<()> {
        if self.x.is_finite() && self.y.is_finite() && self.z.is_finite() {
            Ok(())
        } else {
            Err(SpatialPropagationError::NonFiniteInput { field: label })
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

    pub fn length(self) -> f64 {
        self.dot(self).sqrt()
    }

    pub fn distance_to(self, other: Self) -> f64 {
        self.sub(other).length()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AtmosphereCondition {
    pub temperature_c: f64,
    pub relative_humidity_pct: f64,
    pub pressure_kpa: f64,
}

impl AtmosphereCondition {
    pub fn new(
        temperature_c: f64,
        relative_humidity_pct: f64,
        pressure_kpa: f64,
    ) -> PropagationResult<Self> {
        let condition = Self {
            temperature_c,
            relative_humidity_pct,
            pressure_kpa,
        };
        condition.validate()?;
        Ok(condition)
    }

    pub fn standard_room() -> Self {
        Self {
            temperature_c: 20.0,
            relative_humidity_pct: 50.0,
            pressure_kpa: STANDARD_PRESSURE_KPA,
        }
    }

    pub fn validate(&self) -> PropagationResult<()> {
        let t = ensure_finite(self.temperature_c, "temperature_c")?;
        let rh = ensure_finite(self.relative_humidity_pct, "relative_humidity_pct")?;
        let p = ensure_finite(self.pressure_kpa, "pressure_kpa")?;
        if !(-50.0..=60.0).contains(&t) {
            return Err(SpatialPropagationError::OutOfRange {
                field: "temperature_c",
                detail: "环境温度必须位于 -50.0°C 至 60.0°C 之间",
            });
        }
        if !(0.0..=100.0).contains(&rh) {
            return Err(SpatialPropagationError::OutOfRange {
                field: "relative_humidity_pct",
                detail: "相对湿度必须位于 0.0% 至 100.0% 之间",
            });
        }
        if !(50.0..=120.0).contains(&p) {
            return Err(SpatialPropagationError::OutOfRange {
                field: "pressure_kpa",
                detail: "大气压强必须位于 50.0 kPa 至 120.0 kPa 之间",
            });
        }
        Ok(())
    }

    pub fn speed_of_sound_mps(&self) -> PropagationResult<f64> {
        self.validate()?;
        let kelvin = self.temperature_c + ZERO_CELSIUS_K;
        Ok(ZERO_CELSIUS_SOUND_SPEED_MPS * (kelvin / ZERO_CELSIUS_K).sqrt())
    }

    pub fn attenuation_db_per_m(&self, frequency_hz: f64) -> PropagationResult<f64> {
        self.validate()?;
        let f = ensure_finite(frequency_hz, "frequency_hz")?;
        if f < 0.0 {
            return Err(SpatialPropagationError::OutOfRange {
                field: "frequency_hz",
                detail: "频率不能为负数",
            });
        }
        if f == 0.0 {
            return Ok(0.0);
        }

        let temp_k = self.temperature_c + ZERO_CELSIUS_K;
        let t_rel = temp_k / STANDARD_TEMP_K;
        let p_rel = self.pressure_kpa / STANDARD_PRESSURE_KPA;
        let c_exp = -6.8346 * (TRIPLE_POINT_TEMP_K / temp_k).powf(1.261) + 4.6151;
        let p_sat_rel = 10.0_f64.powf(c_exp);
        let h_molar = self.relative_humidity_pct * p_sat_rel / p_rel;

        let f_ro = p_rel * (24.0 + 4.04e4 * h_molar * (0.02 + h_molar) / (0.391 + h_molar));
        let f_rn = p_rel
            * t_rel.powf(-0.5)
            * (9.0 + 280.0 * h_molar * (-4.170 * (t_rel.powf(-1.0 / 3.0) - 1.0)).exp());

        let f2 = f * f;
        let classical = 1.84e-11 * p_rel.recip() * t_rel.sqrt();
        let o2_term = 0.01275 * (-2239.1 / temp_k).exp() / (f_ro + f2 / f_ro);
        let n2_term = 0.1068 * (-3352.0 / temp_k).exp() / (f_rn + f2 / f_rn);
        let alpha = 8.686 * f2 * (classical + t_rel.powf(-2.5) * (o2_term + n2_term));
        ensure_finite(alpha, "attenuation_db_per_m")
    }

    pub fn absorption_loss_db(&self, frequency_hz: f64, distance_m: f64) -> PropagationResult<f64> {
        let d = ensure_finite(distance_m, "distance_m")?;
        if d < 0.0 {
            return Err(SpatialPropagationError::OutOfRange {
                field: "distance_m",
                detail: "传播距离不能为负数",
            });
        }
        let alpha = self.attenuation_db_per_m(frequency_hz)?;
        ensure_finite(alpha * d, "absorption_loss_db")
    }

    pub fn lowpass_cutoff_hz(
        &self,
        distance_m: f64,
        target_loss_db: f64,
        min_cutoff_hz: f64,
        max_cutoff_hz: f64,
    ) -> PropagationResult<f64> {
        self.validate()?;
        let d = ensure_finite(distance_m, "distance_m")?;
        let target = ensure_finite(target_loss_db, "target_loss_db")?;
        let f_min = ensure_finite(min_cutoff_hz, "min_cutoff_hz")?;
        let f_max = ensure_finite(max_cutoff_hz, "max_cutoff_hz")?;

        if d < 0.0 {
            return Err(SpatialPropagationError::OutOfRange {
                field: "distance_m",
                detail: "传播距离不能为负数",
            });
        }
        if target <= 0.0 {
            return Err(SpatialPropagationError::OutOfRange {
                field: "target_loss_db",
                detail: "目标衰减量必须大于 0.0 dB",
            });
        }
        if f_min <= 0.0 {
            return Err(SpatialPropagationError::OutOfRange {
                field: "min_cutoff_hz",
                detail: "最低截止频率必须大于 0.0 Hz",
            });
        }
        if f_max <= f_min {
            return Err(SpatialPropagationError::InvalidOrder {
                detail: "最高截止频率必须大于最低截止频率",
            });
        }

        if d <= EPSILON_DISTANCE_M {
            return Ok(f_max);
        }

        let loss_at_max = self.absorption_loss_db(f_max, d)?;
        if loss_at_max <= target {
            return Ok(f_max);
        }

        let loss_at_min = self.absorption_loss_db(f_min, d)?;
        if loss_at_min >= target {
            return Ok(f_min);
        }

        let mut lo = f_min;
        let mut hi = f_max;
        for _ in 0..CUTOFF_SEARCH_ITERATIONS {
            let mid = (lo * hi).sqrt();
            let loss_mid = self.absorption_loss_db(mid, d)?;
            if loss_mid > target {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        Ok((lo * hi).sqrt())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DopplerConfig {
    pub scale: f64,
    pub max_source_mach: f64,
    pub max_listener_mach: f64,
    pub min_pitch_ratio: f64,
    pub max_pitch_ratio: f64,
}

impl DopplerConfig {
    pub fn default_config() -> Self {
        Self {
            scale: 1.0,
            max_source_mach: 0.95,
            max_listener_mach: 0.95,
            min_pitch_ratio: 0.25,
            max_pitch_ratio: 4.0,
        }
    }

    pub fn validate(&self) -> PropagationResult<()> {
        let scale = ensure_finite(self.scale, "doppler.scale")?;
        let max_s = ensure_finite(self.max_source_mach, "doppler.max_source_mach")?;
        let max_l = ensure_finite(self.max_listener_mach, "doppler.max_listener_mach")?;
        let min_r = ensure_finite(self.min_pitch_ratio, "doppler.min_pitch_ratio")?;
        let max_r = ensure_finite(self.max_pitch_ratio, "doppler.max_pitch_ratio")?;

        if !(0.0..=10.0).contains(&scale) {
            return Err(SpatialPropagationError::OutOfRange {
                field: "doppler.scale",
                detail: "多普勒缩放因子必须位于 0.0 至 10.0 之间",
            });
        }
        if !(0.01..=0.99).contains(&max_s) {
            return Err(SpatialPropagationError::OutOfRange {
                field: "doppler.max_source_mach",
                detail: "声源最大马赫钳位值必须位于 0.01 至 0.99 之间",
            });
        }
        if !(0.01..=0.99).contains(&max_l) {
            return Err(SpatialPropagationError::OutOfRange {
                field: "doppler.max_listener_mach",
                detail: "听者最大马赫钳位值必须位于 0.01 至 0.99 之间",
            });
        }
        if min_r <= 0.0 {
            return Err(SpatialPropagationError::OutOfRange {
                field: "doppler.min_pitch_ratio",
                detail: "最小音高倍率必须大于 0.0",
            });
        }
        if max_r < min_r {
            return Err(SpatialPropagationError::InvalidOrder {
                detail: "最大音高倍率不能小于最小音高倍率",
            });
        }
        Ok(())
    }

    pub fn compute(
        &self,
        sound_speed_mps: f64,
        listener_pos: Vec3,
        listener_vel: Vec3,
        source_pos: Vec3,
        source_vel: Vec3,
    ) -> PropagationResult<DopplerResult> {
        self.validate()?;
        let c = ensure_finite(sound_speed_mps, "sound_speed_mps")?;
        if c <= 0.0 {
            return Err(SpatialPropagationError::OutOfRange {
                field: "sound_speed_mps",
                detail: "声速必须大于 0.0 m/s",
            });
        }
        listener_pos.validate("listener_pos")?;
        listener_vel.validate("listener_vel")?;
        source_pos.validate("source_pos")?;
        source_vel.validate("source_vel")?;

        let delta = source_pos.sub(listener_pos);
        let distance_m = delta.length();
        if distance_m <= EPSILON_DISTANCE_M {
            return Ok(DopplerResult {
                distance_m: 0.0,
                radial_listener_velocity_mps: 0.0,
                radial_source_velocity_mps: 0.0,
                raw_pitch_ratio: 1.0,
                clamped_pitch_ratio: 1.0,
                was_supersonic_clamped: false,
                was_ratio_clamped: false,
            });
        }

        let inv_dist = distance_m.recip();
        let dir = Vec3 {
            x: delta.x * inv_dist,
            y: delta.y * inv_dist,
            z: delta.z * inv_dist,
        };
        let radial_listener_velocity_mps = listener_vel.dot(dir);
        let radial_source_velocity_mps = source_vel.dot(dir);

        let scaled_l = radial_listener_velocity_mps * self.scale;
        let scaled_s = radial_source_velocity_mps * self.scale;
        let limit_l = c * self.max_listener_mach;
        let limit_s = c * self.max_source_mach;

        let clamped_l = scaled_l.clamp(-limit_l, limit_l);
        let clamped_s = scaled_s.clamp(-limit_s, limit_s);
        let was_supersonic_clamped =
            (clamped_l - scaled_l).abs() > 0.0 || (clamped_s - scaled_s).abs() > 0.0;

        let raw_pitch_ratio = (c + clamped_l) / (c + clamped_s);
        let clamped_pitch_ratio = raw_pitch_ratio.clamp(self.min_pitch_ratio, self.max_pitch_ratio);
        let was_ratio_clamped = (clamped_pitch_ratio - raw_pitch_ratio).abs() > 0.0;

        Ok(DopplerResult {
            distance_m,
            radial_listener_velocity_mps,
            radial_source_velocity_mps,
            raw_pitch_ratio,
            clamped_pitch_ratio,
            was_supersonic_clamped,
            was_ratio_clamped,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DopplerResult {
    pub distance_m: f64,
    pub radial_listener_velocity_mps: f64,
    pub radial_source_velocity_mps: f64,
    pub raw_pitch_ratio: f64,
    pub clamped_pitch_ratio: f64,
    pub was_supersonic_clamped: bool,
    pub was_ratio_clamped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DistanceModel {
    Linear,
    Inverse,
    Exponential,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DistanceAttenuationConfig {
    pub model: DistanceModel,
    pub ref_distance_m: f64,
    pub max_distance_m: f64,
    pub rolloff_factor: f64,
    pub clamp_beyond_max: bool,
    pub silence_floor_db: f64,
}

impl DistanceAttenuationConfig {
    pub fn new(
        model: DistanceModel,
        ref_distance_m: f64,
        max_distance_m: f64,
        rolloff_factor: f64,
        clamp_beyond_max: bool,
    ) -> PropagationResult<Self> {
        let config = Self {
            model,
            ref_distance_m,
            max_distance_m,
            rolloff_factor,
            clamp_beyond_max,
            silence_floor_db: DEFAULT_SILENCE_FLOOR_DB,
        };
        config.validate()?;
        Ok(config)
    }

    pub fn inverse_default() -> Self {
        Self {
            model: DistanceModel::Inverse,
            ref_distance_m: 1.0,
            max_distance_m: 100.0,
            rolloff_factor: 1.0,
            clamp_beyond_max: true,
            silence_floor_db: DEFAULT_SILENCE_FLOOR_DB,
        }
    }

    pub fn validate(&self) -> PropagationResult<()> {
        let ref_d = ensure_finite(self.ref_distance_m, "ref_distance_m")?;
        let max_d = ensure_finite(self.max_distance_m, "max_distance_m")?;
        let rolloff = ensure_finite(self.rolloff_factor, "rolloff_factor")?;
        let floor_db = ensure_finite(self.silence_floor_db, "silence_floor_db")?;

        if ref_d <= 0.0 {
            return Err(SpatialPropagationError::OutOfRange {
                field: "ref_distance_m",
                detail: "参考距离必须大于 0.0 米",
            });
        }
        if max_d <= ref_d {
            return Err(SpatialPropagationError::InvalidOrder {
                detail: "最大距离必须大于参考距离",
            });
        }
        if rolloff < 0.0 {
            return Err(SpatialPropagationError::OutOfRange {
                field: "rolloff_factor",
                detail: "滚降系数不能为负数",
            });
        }
        if floor_db >= 0.0 {
            return Err(SpatialPropagationError::OutOfRange {
                field: "silence_floor_db",
                detail: "静音底限必须小于 0.0 dB",
            });
        }
        Ok(())
    }

    pub fn evaluate(&self, distance_m: f64) -> PropagationResult<AttenuationResult> {
        self.validate()?;
        let d = ensure_finite(distance_m, "distance_m")?;
        if d < 0.0 {
            return Err(SpatialPropagationError::OutOfRange {
                field: "distance_m",
                detail: "距离不能为负数",
            });
        }

        let is_near_field = d <= self.ref_distance_m;
        let is_beyond_max = d > self.max_distance_m;
        let effective_distance_m = if is_near_field {
            self.ref_distance_m
        } else if self.clamp_beyond_max && is_beyond_max {
            self.max_distance_m
        } else {
            d
        };

        let raw_gain = if is_near_field {
            1.0
        } else {
            match self.model {
                DistanceModel::Linear => {
                    let span = self.max_distance_m - self.ref_distance_m;
                    let ratio = (effective_distance_m - self.ref_distance_m) / span;
                    (1.0 - self.rolloff_factor * ratio).clamp(0.0, 1.0)
                }
                DistanceModel::Inverse => {
                    let denom = self.ref_distance_m
                        + self.rolloff_factor * (effective_distance_m - self.ref_distance_m);
                    if denom <= 0.0 {
                        1.0
                    } else {
                        (self.ref_distance_m / denom).clamp(0.0, 1.0)
                    }
                }
                DistanceModel::Exponential => (effective_distance_m / self.ref_distance_m)
                    .powf(-self.rolloff_factor)
                    .clamp(0.0, 1.0),
            }
        };

        let gain_db = gain_to_db(raw_gain, self.silence_floor_db);
        let intensity_ratio = raw_gain * raw_gain;

        Ok(AttenuationResult {
            model: self.model,
            raw_distance_m: d,
            effective_distance_m,
            gain_linear: raw_gain,
            intensity_ratio,
            gain_db,
            is_near_field,
            is_beyond_max,
        })
    }
}

pub fn gain_to_db(gain_linear: f64, silence_floor_db: f64) -> f64 {
    if !gain_linear.is_finite() || gain_linear <= MIN_GAIN_FOR_DB {
        return silence_floor_db;
    }
    let db = 20.0 * gain_linear.log10();
    db.max(silence_floor_db)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AttenuationResult {
    pub model: DistanceModel,
    pub raw_distance_m: f64,
    pub effective_distance_m: f64,
    pub gain_linear: f64,
    pub intensity_ratio: f64,
    pub gain_db: f64,
    pub is_near_field: bool,
    pub is_beyond_max: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PropagationProfile {
    pub id: String,
    pub atmosphere: AtmosphereCondition,
    pub doppler: DopplerConfig,
    pub attenuation: DistanceAttenuationConfig,
    pub target_absorption_db: f64,
    pub min_cutoff_hz: f64,
    pub max_cutoff_hz: f64,
}

impl PropagationProfile {
    pub fn new(
        id: &str,
        atmosphere: AtmosphereCondition,
        doppler: DopplerConfig,
        attenuation: DistanceAttenuationConfig,
    ) -> PropagationResult<Self> {
        let trimmed = id.trim();
        if trimmed.is_empty() {
            return Err(SpatialPropagationError::EmptyProfileId);
        }
        atmosphere.validate()?;
        doppler.validate()?;
        attenuation.validate()?;
        Ok(Self {
            id: trimmed.to_string(),
            atmosphere,
            doppler,
            attenuation,
            target_absorption_db: DEFAULT_TARGET_LOSS_DB,
            min_cutoff_hz: DEFAULT_MIN_CUTOFF_HZ,
            max_cutoff_hz: DEFAULT_MAX_CUTOFF_HZ,
        })
    }

    pub fn evaluate_snapshot(
        &self,
        listener_pos: Vec3,
        listener_vel: Vec3,
        source_pos: Vec3,
        source_vel: Vec3,
    ) -> PropagationResult<PropagationSnapshot> {
        let sound_speed_mps = self.atmosphere.speed_of_sound_mps()?;
        let doppler = self.doppler.compute(
            sound_speed_mps,
            listener_pos,
            listener_vel,
            source_pos,
            source_vel,
        )?;
        let attenuation = self.attenuation.evaluate(doppler.distance_m)?;
        let air_cutoff_hz = self.atmosphere.lowpass_cutoff_hz(
            doppler.distance_m,
            self.target_absorption_db,
            self.min_cutoff_hz,
            self.max_cutoff_hz,
        )?;
        let absorption_at_1khz_db = self
            .atmosphere
            .absorption_loss_db(1000.0, doppler.distance_m)?;
        let absorption_at_10khz_db = self
            .atmosphere
            .absorption_loss_db(10000.0, doppler.distance_m)?;

        Ok(PropagationSnapshot {
            profile_id: self.id.clone(),
            sound_speed_mps,
            distance_m: doppler.distance_m,
            doppler,
            attenuation,
            air_cutoff_hz,
            absorption_at_1khz_db,
            absorption_at_10khz_db,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PropagationSnapshot {
    pub profile_id: String,
    pub sound_speed_mps: f64,
    pub distance_m: f64,
    pub doppler: DopplerResult,
    pub attenuation: AttenuationResult,
    pub air_cutoff_hz: f64,
    pub absorption_at_1khz_db: f64,
    pub absorption_at_10khz_db: f64,
}

#[derive(Debug, Clone, Default)]
pub struct PropagationRegistry {
    profiles: BTreeMap<String, PropagationProfile>,
}

impl PropagationRegistry {
    pub fn new() -> Self {
        Self {
            profiles: BTreeMap::new(),
        }
    }

    pub fn insert(&mut self, profile: PropagationProfile) -> PropagationResult<()> {
        if profile.id.trim().is_empty() {
            return Err(SpatialPropagationError::EmptyProfileId);
        }
        profile.atmosphere.validate()?;
        profile.doppler.validate()?;
        profile.attenuation.validate()?;
        self.profiles.insert(profile.id.clone(), profile);
        Ok(())
    }

    pub fn get(&self, id: &str) -> PropagationResult<&PropagationProfile> {
        self.profiles
            .get(id)
            .ok_or_else(|| SpatialPropagationError::ProfileNotFound { id: id.to_string() })
    }

    pub fn profile_ids(&self) -> BTreeSet<String> {
        self.profiles.keys().cloned().collect()
    }

    pub fn len(&self) -> usize {
        self.profiles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.profiles.is_empty()
    }

    pub fn with_defaults() -> PropagationResult<Self> {
        let mut registry = Self::new();
        registry.insert(PropagationProfile::new(
            "studio_nearfield",
            AtmosphereCondition::new(21.0, 48.0, STANDARD_PRESSURE_KPA)?,
            DopplerConfig {
                scale: 0.25,
                ..DopplerConfig::default_config()
            },
            DistanceAttenuationConfig::new(DistanceModel::Inverse, 1.0, 30.0, 1.0, true)?,
        )?)?;
        registry.insert(PropagationProfile::new(
            "concert_hall",
            AtmosphereCondition::new(20.0, 50.0, STANDARD_PRESSURE_KPA)?,
            DopplerConfig::default_config(),
            DistanceAttenuationConfig::new(DistanceModel::Inverse, 2.0, 80.0, 1.0, true)?,
        )?)?;
        registry.insert(PropagationProfile::new(
            "outdoor_open_air",
            AtmosphereCondition::new(15.0, 60.0, STANDARD_PRESSURE_KPA)?,
            DopplerConfig::default_config(),
            DistanceAttenuationConfig::new(DistanceModel::Exponential, 1.5, 250.0, 1.2, true)?,
        )?)?;
        registry.insert(PropagationProfile::new(
            "dry_desert",
            AtmosphereCondition::new(35.0, 15.0, 99.0)?,
            DopplerConfig::default_config(),
            DistanceAttenuationConfig::new(DistanceModel::Linear, 2.0, 200.0, 1.0, true)?,
        )?)?;
        Ok(registry)
    }
}

#[cfg(test)]
mod tests;
