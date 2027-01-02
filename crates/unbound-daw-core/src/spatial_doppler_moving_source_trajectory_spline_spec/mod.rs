use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const KELVIN_OFFSET: f64 = 273.15;
const REFERENCE_TEMP_K: f64 = 293.15;
const TRIPLE_POINT_TEMP_K: f64 = 273.16;
const REFERENCE_PRESSURE_KPA: f64 = 101.325;
const MIN_TEMPERATURE_C: f64 = -60.0;
const MAX_TEMPERATURE_C: f64 = 80.0;
const MIN_HUMIDITY_PCT: f64 = 0.0;
const MAX_HUMIDITY_PCT: f64 = 100.0;
const MIN_PRESSURE_KPA: f64 = 10.0;
const MAX_PRESSURE_KPA: f64 = 250.0;
const MIN_FREQUENCY_HZ: f64 = 20.0;
const MAX_FREQUENCY_HZ: f64 = 24000.0;
const MAX_SAFE_MACH_RATIO: f64 = 0.92;
const MIN_SAFE_DISTANCE_M: f64 = 0.01;
const MAX_SCENE_DISTANCE_M: f64 = 100_000.0;
const MAX_CONTROL_POINTS: usize = 4096;
const MAX_SOURCES: usize = 512;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_DELAY_MS: f64 = 10_000.0;
const MAX_LUT_SAMPLES_PER_SEG: usize = 256;
const EPSILON_VEC: f64 = 1.0e-12;
const EPSILON_TIME: f64 = 1.0e-9;
const OCTAVE_BAND_HZ: [f64; 10] = [
    31.5, 63.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];
const MAX_ABSORPTION_DB_PER_M: f64 = 20.0;
const DEFAULT_MAX_SLEW_SAMPLES_PER_FRAME: f64 = 2.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrajectorySplineError {
    NonFiniteValue {
        field: &'static str,
    },
    OutOfRange {
        field: &'static str,
        detail: String,
    },
    InsufficientKeyframes {
        actual: usize,
        required: usize,
    },
    TooManyKeyframes {
        actual: usize,
        limit: usize,
    },
    DuplicateOrUnsortedTime {
        index: usize,
    },
    DegenerateVector {
        field: &'static str,
    },
    SupersonicVelocity {
        source_id: String,
        mach_ratio_milli: i64,
    },
    InvalidSampleRate {
        detail: String,
    },
    InvalidDelayBuffer {
        detail: String,
    },
    SourceLimitExceeded {
        limit: usize,
    },
    SourceAlreadyExists {
        source_id: String,
    },
    SourceNotFound {
        source_id: String,
    },
    EmptyIdentifier {
        field: &'static str,
    },
    InvalidTimeWindow {
        detail: String,
    },
    InvalidLutResolution {
        detail: String,
    },
}

impl fmt::Display for TrajectorySplineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteValue { field } => {
                write!(f, "字段“{field}”包含非有限浮点值（NaN 或无穷大）")
            }
            Self::OutOfRange { field, detail } => {
                write!(f, "字段“{field}”超出允许范围：{detail}")
            }
            Self::InsufficientKeyframes { actual, required } => {
                write!(
                    f,
                    "轨迹关键帧数量不足：当前 {actual} 个，至少需要 {required} 个"
                )
            }
            Self::TooManyKeyframes { actual, limit } => {
                write!(f, "轨迹关键帧数量超限：当前 {actual} 个，上限 {limit} 个")
            }
            Self::DuplicateOrUnsortedTime { index } => {
                write!(f, "关键帧时间戳未严格递增：冲突索引 {index}")
            }
            Self::DegenerateVector { field } => {
                write!(f, "矢量“{field}”长度过小或退化，无法归一化")
            }
            Self::SupersonicVelocity {
                source_id,
                mach_ratio_milli,
            } => {
                let mach = (*mach_ratio_milli as f64) / 1000.0;
                write!(
                    f,
                    "声源“{source_id}”径向速度接近或超过音速限制（马赫比 {mach:.3}）"
                )
            }
            Self::InvalidSampleRate { detail } => {
                write!(f, "采样率参数无效：{detail}")
            }
            Self::InvalidDelayBuffer { detail } => {
                write!(f, "分数延迟线缓冲区参数无效：{detail}")
            }
            Self::SourceLimitExceeded { limit } => {
                write!(f, "场景运动声源数量已达上限（{limit}）")
            }
            Self::SourceAlreadyExists { source_id } => {
                write!(f, "运动声源“{source_id}”已存在，请勿重复添加")
            }
            Self::SourceNotFound { source_id } => {
                write!(f, "未找到指定运动声源“{source_id}”")
            }
            Self::EmptyIdentifier { field } => {
                write!(f, "标识字段“{field}”不能为空或仅含空白字符")
            }
            Self::InvalidTimeWindow { detail } => {
                write!(f, "评估时间窗口无效：{detail}")
            }
            Self::InvalidLutResolution { detail } => {
                write!(f, "弧长查找表采样分辨率无效：{detail}")
            }
        }
    }
}

impl Error for TrajectorySplineError {}

fn ensure_finite(value: f64, field: &'static str) -> Result<f64, TrajectorySplineError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(TrajectorySplineError::NonFiniteValue { field })
    }
}

fn ensure_range(
    value: f64,
    min: f64,
    max: f64,
    field: &'static str,
) -> Result<f64, TrajectorySplineError> {
    let checked = ensure_finite(value, field)?;
    if checked < min || checked > max {
        Err(TrajectorySplineError::OutOfRange {
            field,
            detail: format!("当前 {checked:.4}，允许 [{min:.4}, {max:.4}]"),
        })
    } else {
        Ok(checked)
    }
}

fn ensure_non_empty_id(value: &str, field: &'static str) -> Result<String, TrajectorySplineError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        Err(TrajectorySplineError::EmptyIdentifier { field })
    } else {
        Ok(trimmed.to_string())
    }
}

fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= 1.0e-12 {
        -120.0
    } else {
        20.0 * linear.log10()
    }
}

fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        0.0
    } else if db <= -120.0 {
        0.0
    } else {
        10.0_f64.powf(db.clamp(-120.0, 48.0) / 20.0)
    }
}

fn clamp_01(t: f64) -> f64 {
    t.clamp(0.0, 1.0)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub fn zero() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    pub fn validate(self, field: &'static str) -> Result<Self, TrajectorySplineError> {
        ensure_finite(self.x, field)?;
        ensure_finite(self.y, field)?;
        ensure_finite(self.z, field)?;
        Ok(self)
    }

    pub fn add(self, other: Self) -> Self {
        Self {
            x: self.x + other.x,
            y: self.y + other.y,
            z: self.z + other.z,
        }
    }

    pub fn sub(self, other: Self) -> Self {
        Self {
            x: self.x - other.x,
            y: self.y - other.y,
            z: self.z - other.z,
        }
    }

    pub fn scale(self, s: f64) -> Self {
        Self {
            x: self.x * s,
            y: self.y * s,
            z: self.z * s,
        }
    }

    pub fn negate(self) -> Self {
        Self {
            x: -self.x,
            y: -self.y,
            z: -self.z,
        }
    }

    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn cross(self, other: Self) -> Self {
        Self {
            x: self.y * other.z - self.z * other.y,
            y: self.z * other.x - self.x * other.z,
            z: self.x * other.y - self.y * other.x,
        }
    }

    pub fn norm_sq(self) -> f64 {
        self.dot(self)
    }

    pub fn norm(self) -> f64 {
        self.norm_sq().sqrt()
    }

    pub fn distance_to(self, other: Self) -> f64 {
        self.sub(other).norm()
    }

    pub fn normalize(self, field: &'static str) -> Result<Self, TrajectorySplineError> {
        self.validate(field)?;
        let len = self.norm();
        if len <= EPSILON_VEC {
            Err(TrajectorySplineError::DegenerateVector { field })
        } else {
            Ok(self.scale(1.0 / len))
        }
    }

    pub fn normalize_or_zero(self) -> Self {
        let len = self.norm();
        if len <= EPSILON_VEC || !len.is_finite() {
            Self::zero()
        } else {
            self.scale(1.0 / len)
        }
    }

    pub fn lerp(self, other: Self, t: f64) -> Self {
        self.scale(1.0 - t).add(other.scale(t))
    }

    pub fn project_onto(self, axis: Self) -> Self {
        let denom = axis.norm_sq();
        if denom <= EPSILON_VEC {
            Self::zero()
        } else {
            axis.scale(self.dot(axis) / denom)
        }
    }

    pub fn clamp_magnitude(self, max_len: f64) -> Self {
        if !max_len.is_finite() || max_len <= 0.0 {
            return Self::zero();
        }
        let len = self.norm();
        if len > max_len && len > EPSILON_VEC {
            self.scale(max_len / len)
        } else {
            self
        }
    }

    pub fn angle_between(self, other: Self) -> Result<f64, TrajectorySplineError> {
        let a = self.normalize("angle_a")?;
        let b = other.normalize("angle_b")?;
        Ok(a.dot(b).clamp(-1.0, 1.0).acos())
    }

    pub fn approx_eq(self, other: Self, tol: f64) -> bool {
        (self.x - other.x).abs() <= tol
            && (self.y - other.y).abs() <= tol
            && (self.z - other.z).abs() <= tol
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb3 {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb3 {
    pub fn from_point(p: Vec3) -> Self {
        Self { min: p, max: p }
    }

    pub fn expand_point(&mut self, p: Vec3) {
        self.min.x = self.min.x.min(p.x);
        self.min.y = self.min.y.min(p.y);
        self.min.z = self.min.z.min(p.z);
        self.max.x = self.max.x.max(p.x);
        self.max.y = self.max.y.max(p.y);
        self.max.z = self.max.z.max(p.z);
    }

    pub fn size(self) -> Vec3 {
        self.max.sub(self.min)
    }

    pub fn center(self) -> Vec3 {
        self.min.lerp(self.max, 0.5)
    }

    pub fn diagonal_length(self) -> f64 {
        self.size().norm()
    }

    pub fn contains(self, p: Vec3) -> bool {
        p.x >= self.min.x
            && p.x <= self.max.x
            && p.y >= self.min.y
            && p.y <= self.max.y
            && p.z >= self.min.z
            && p.z <= self.max.z
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ListenerBasis {
    pub position: Vec3,
    pub forward: Vec3,
    pub up: Vec3,
    pub right: Vec3,
    pub velocity: Vec3,
}

impl ListenerBasis {
    pub fn origin_default() -> Self {
        Self {
            position: Vec3::zero(),
            forward: Vec3::new(0.0, 0.0, -1.0),
            up: Vec3::new(0.0, 1.0, 0.0),
            right: Vec3::new(1.0, 0.0, 0.0),
            velocity: Vec3::zero(),
        }
    }

    pub fn from_look_at(
        position: Vec3,
        forward: Vec3,
        up_hint: Vec3,
        velocity: Vec3,
    ) -> Result<Self, TrajectorySplineError> {
        position.validate("listener_position")?;
        velocity.validate("listener_velocity")?;
        let fwd = forward.normalize("listener_forward")?;
        let up_n = up_hint.normalize("listener_up")?;
        let right = fwd.cross(up_n).normalize("listener_right")?;
        let up = right.cross(fwd).normalize("listener_ortho_up")?;
        Ok(Self {
            position,
            forward: fwd,
            up,
            right,
            velocity,
        })
    }

    pub fn world_to_local(self, world_point: Vec3) -> Vec3 {
        let rel = world_point.sub(self.position);
        Vec3::new(rel.dot(self.right), rel.dot(self.up), rel.dot(self.forward))
    }

    pub fn azimuth_elevation_distance(self, source_position: Vec3) -> (f64, f64, f64) {
        let rel = source_position.sub(self.position);
        let distance = rel.norm();
        if distance <= EPSILON_VEC {
            return (0.0, 0.0, 0.0);
        }
        let local = self.world_to_local(source_position);
        let azimuth_deg = local.x.atan2(local.z).to_degrees();
        let elev_sin = (local.y / distance).clamp(-1.0, 1.0);
        let elevation_deg = elev_sin.asin().to_degrees();
        (azimuth_deg, elevation_deg, distance)
    }

    pub fn radial_speeds(self, source_position: Vec3, source_velocity: Vec3) -> (f64, f64, f64) {
        let to_listener = self.position.sub(source_position);
        let distance = to_listener.norm();
        if distance <= EPSILON_VEC {
            return (0.0, 0.0, 0.0);
        }
        let dir_s_to_l = to_listener.scale(1.0 / distance);
        let source_toward_listener = source_velocity.dot(dir_s_to_l);
        let listener_toward_source = self.velocity.dot(dir_s_to_l.negate());
        (source_toward_listener, listener_toward_source, distance)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtmospherePreset {
    StudioDry,
    ConcertHall,
    OutdoorStandard,
    HumidTropical,
    ColdDryMountain,
    ArenaLarge,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AtmosphereConfig {
    pub temperature_c: f64,
    pub relative_humidity_pct: f64,
    pub pressure_kpa: f64,
}

impl Default for AtmosphereConfig {
    fn default() -> Self {
        Self::from_preset(AtmospherePreset::OutdoorStandard)
    }
}

impl AtmosphereConfig {
    pub fn new(
        temperature_c: f64,
        relative_humidity_pct: f64,
        pressure_kpa: f64,
    ) -> Result<Self, TrajectorySplineError> {
        let cfg = Self {
            temperature_c,
            relative_humidity_pct,
            pressure_kpa,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn from_preset(preset: AtmospherePreset) -> Self {
        match preset {
            AtmospherePreset::StudioDry => Self {
                temperature_c: 21.0,
                relative_humidity_pct: 42.0,
                pressure_kpa: 101.325,
            },
            AtmospherePreset::ConcertHall => Self {
                temperature_c: 20.0,
                relative_humidity_pct: 50.0,
                pressure_kpa: 101.325,
            },
            AtmospherePreset::OutdoorStandard => Self {
                temperature_c: 20.0,
                relative_humidity_pct: 50.0,
                pressure_kpa: 101.325,
            },
            AtmospherePreset::HumidTropical => Self {
                temperature_c: 30.0,
                relative_humidity_pct: 85.0,
                pressure_kpa: 100.8,
            },
            AtmospherePreset::ColdDryMountain => Self {
                temperature_c: -5.0,
                relative_humidity_pct: 20.0,
                pressure_kpa: 79.5,
            },
            AtmospherePreset::ArenaLarge => Self {
                temperature_c: 22.0,
                relative_humidity_pct: 55.0,
                pressure_kpa: 101.2,
            },
        }
    }

    pub fn validate(self) -> Result<(), TrajectorySplineError> {
        ensure_range(
            self.temperature_c,
            MIN_TEMPERATURE_C,
            MAX_TEMPERATURE_C,
            "temperature_c",
        )?;
        ensure_range(
            self.relative_humidity_pct,
            MIN_HUMIDITY_PCT,
            MAX_HUMIDITY_PCT,
            "relative_humidity_pct",
        )?;
        ensure_range(
            self.pressure_kpa,
            MIN_PRESSURE_KPA,
            MAX_PRESSURE_KPA,
            "pressure_kpa",
        )?;
        Ok(())
    }

    pub fn temperature_kelvin(self) -> f64 {
        self.temperature_c + KELVIN_OFFSET
    }

    pub fn molar_concentration_water_pct(self) -> f64 {
        let t_k = self.temperature_kelvin();
        let c_sat = -6.8346 * (TRIPLE_POINT_TEMP_K / t_k).powf(1.261) + 4.6151;
        let psat_ratio = 10.0_f64.powf(c_sat);
        let p_ratio = self.pressure_kpa / REFERENCE_PRESSURE_KPA;
        self.relative_humidity_pct * psat_ratio / p_ratio.max(0.05)
    }

    pub fn speed_of_sound_mps(self) -> f64 {
        let dry = 331.3 * (1.0 + self.temperature_c / KELVIN_OFFSET).max(0.2).sqrt();
        let h_frac = (self.molar_concentration_water_pct() / 100.0).clamp(0.0, 0.2);
        let humid_factor = 1.0 + 0.16 * h_frac;
        (dry * humid_factor).max(250.0)
    }

    pub fn iso9613_alpha_db_per_meter(self, frequency_hz: f64) -> f64 {
        let f = frequency_hz.clamp(MIN_FREQUENCY_HZ, MAX_FREQUENCY_HZ);
        let t_k = self.temperature_kelvin();
        let t_ratio = t_k / REFERENCE_TEMP_K;
        let p_ratio = (self.pressure_kpa / REFERENCE_PRESSURE_KPA).max(0.05);
        let h = self.molar_concentration_water_pct().max(0.0001);

        let f_ro = p_ratio * (24.0 + 4.04e4 * h * ((0.02 + h) / (0.391 + h)));
        let f_rn = p_ratio
            * t_ratio.powf(-0.5)
            * (9.0 + 280.0 * h * (-4.170 * (t_ratio.powf(-1.0 / 3.0) - 1.0)).exp());

        let f2 = f * f;
        let classical = 1.84e-11 * (1.0 / p_ratio) * t_ratio.sqrt();
        let vib_o = 0.01275 * (-2239.1 / t_k).exp() / (f_ro + f2 / f_ro);
        let vib_n = 0.1068 * (-3352.0 / t_k).exp() / (f_rn + f2 / f_rn);
        let relax = t_ratio.powf(-2.5) * (vib_o + vib_n);

        let alpha = 8.686 * f2 * (classical + relax);
        if alpha.is_finite() {
            alpha.clamp(0.0, MAX_ABSORPTION_DB_PER_M)
        } else {
            0.0
        }
    }

    pub fn air_absorption_db(self, distance_m: f64, frequency_hz: f64) -> f64 {
        if !distance_m.is_finite() || distance_m <= 0.0 {
            return 0.0;
        }
        -(self.iso9613_alpha_db_per_meter(frequency_hz) * distance_m).min(120.0)
    }

    pub fn air_absorption_linear_gain(self, distance_m: f64, frequency_hz: f64) -> f64 {
        db_to_linear(self.air_absorption_db(distance_m, frequency_hz))
    }

    pub fn evaluate_octave_bands(self, distance_m: f64) -> MultiBandAirAbsorption {
        let mut band_db = [0.0; 10];
        let mut band_linear = [1.0; 10];
        let mut weighted_sum = 0.0;
        for (i, freq) in OCTAVE_BAND_HZ.iter().enumerate() {
            let db = self.air_absorption_db(distance_m, *freq);
            band_db[i] = db;
            band_linear[i] = db_to_linear(db);
            weighted_sum += db;
        }
        let average_db = weighted_sum / (OCTAVE_BAND_HZ.len() as f64);
        let approx_lpf_hz = self.estimate_lowpass_cutoff_hz(distance_m);
        MultiBandAirAbsorption {
            distance_m: distance_m.max(0.0),
            frequencies_hz: OCTAVE_BAND_HZ,
            attenuation_db: band_db,
            linear_gains: band_linear,
            average_attenuation_db: average_db,
            estimated_lpf_cutoff_hz: approx_lpf_hz,
        }
    }

    pub fn estimate_lowpass_cutoff_hz(self, distance_m: f64) -> f64 {
        if !distance_m.is_finite() || distance_m <= 0.0 {
            return MAX_FREQUENCY_HZ;
        }
        let mut lo = MIN_FREQUENCY_HZ;
        let mut hi = MAX_FREQUENCY_HZ;
        if self.air_absorption_db(distance_m, hi) >= -3.0 {
            return MAX_FREQUENCY_HZ;
        }
        if self.air_absorption_db(distance_m, lo) <= -3.0 {
            return MIN_FREQUENCY_HZ;
        }
        for _ in 0..24 {
            let mid = 0.5 * (lo + hi);
            if self.air_absorption_db(distance_m, mid) > -3.0 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        0.5 * (lo + hi)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MultiBandAirAbsorption {
    pub distance_m: f64,
    pub frequencies_hz: [f64; 10],
    pub attenuation_db: [f64; 10],
    pub linear_gains: [f64; 10],
    pub average_attenuation_db: f64,
    pub estimated_lpf_cutoff_hz: f64,
}

impl MultiBandAirAbsorption {
    pub fn band_db(&self, band_index: usize) -> Option<f64> {
        self.attenuation_db.get(band_index).copied()
    }

    pub fn hf_to_lf_tilt_db(&self) -> f64 {
        self.attenuation_db[9] - self.attenuation_db[1]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplineKind {
    Linear,
    CatmullRomUniform,
    CatmullRomCentripetal,
    CatmullRomChordal,
    HermiteCubic,
    NaturalCubic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopMode {
    Clamp,
    Repeat,
    PingPong,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrajectoryKeyframe {
    pub time_sec: f64,
    pub position: Vec3,
    pub tangent_in: Option<Vec3>,
    pub tangent_out: Option<Vec3>,
    pub gain_db: f64,
    pub label: String,
}

impl TrajectoryKeyframe {
    pub fn simple(time_sec: f64, position: Vec3) -> Self {
        Self {
            time_sec,
            position,
            tangent_in: None,
            tangent_out: None,
            gain_db: 0.0,
            label: String::new(),
        }
    }

    pub fn with_tangents(
        time_sec: f64,
        position: Vec3,
        tangent_in: Vec3,
        tangent_out: Vec3,
        gain_db: f64,
        label: impl Into<String>,
    ) -> Self {
        Self {
            time_sec,
            position,
            tangent_in: Some(tangent_in),
            tangent_out: Some(tangent_out),
            gain_db,
            label: label.into(),
        }
    }

    pub fn validate(&self) -> Result<(), TrajectorySplineError> {
        ensure_finite(self.time_sec, "keyframe.time_sec")?;
        self.position.validate("keyframe.position")?;
        if let Some(tin) = self.tangent_in {
            tin.validate("keyframe.tangent_in")?;
        }
        if let Some(tout) = self.tangent_out {
            tout.validate("keyframe.tangent_out")?;
        }
        ensure_range(self.gain_db, -120.0, 48.0, "keyframe.gain_db")?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrajectorySample {
    pub time_sec: f64,
    pub arc_length_m: f64,
    pub position: Vec3,
    pub velocity: Vec3,
    pub acceleration: Vec3,
    pub curvature: f64,
    pub gain_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArcLengthEntry {
    pub time_sec: f64,
    pub arc_length_m: f64,
    pub position: Vec3,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArcLengthTable {
    entries: Vec<ArcLengthEntry>,
    total_length_m: f64,
}

impl ArcLengthTable {
    pub fn total_length_m(&self) -> f64 {
        self.total_length_m
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    pub fn entries(&self) -> &[ArcLengthEntry] {
        &self.entries
    }

    pub fn time_at_distance(&self, distance_m: f64) -> Result<f64, TrajectorySplineError> {
        ensure_finite(distance_m, "arc_distance_m")?;
        if self.entries.is_empty() {
            return Err(TrajectorySplineError::InsufficientKeyframes {
                actual: 0,
                required: 2,
            });
        }
        if distance_m <= 0.0 || self.total_length_m <= EPSILON_VEC {
            return Ok(self.entries[0].time_sec);
        }
        if distance_m >= self.total_length_m {
            return Ok(self.entries[self.entries.len() - 1].time_sec);
        }
        let mut lo = 0usize;
        let mut hi = self.entries.len() - 1;
        while lo + 1 < hi {
            let mid = (lo + hi) / 2;
            if self.entries[mid].arc_length_m < distance_m {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let a = &self.entries[lo];
        let b = &self.entries[hi];
        let span = (b.arc_length_m - a.arc_length_m).max(EPSILON_VEC);
        let u = clamp_01((distance_m - a.arc_length_m) / span);
        Ok(a.time_sec + (b.time_sec - a.time_sec) * u)
    }

    pub fn distance_at_time(&self, time_sec: f64) -> Result<f64, TrajectorySplineError> {
        ensure_finite(time_sec, "time_sec")?;
        if self.entries.is_empty() {
            return Err(TrajectorySplineError::InsufficientKeyframes {
                actual: 0,
                required: 2,
            });
        }
        if time_sec <= self.entries[0].time_sec {
            return Ok(0.0);
        }
        let last = &self.entries[self.entries.len() - 1];
        if time_sec >= last.time_sec {
            return Ok(last.arc_length_m);
        }
        let mut lo = 0usize;
        let mut hi = self.entries.len() - 1;
        while lo + 1 < hi {
            let mid = (lo + hi) / 2;
            if self.entries[mid].time_sec < time_sec {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let a = &self.entries[lo];
        let b = &self.entries[hi];
        let span = (b.time_sec - a.time_sec).max(EPSILON_TIME);
        let u = clamp_01((time_sec - a.time_sec) / span);
        Ok(a.arc_length_m + (b.arc_length_m - a.arc_length_m) * u)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SupersonicWarning {
    pub time_sec: f64,
    pub speed_mps: f64,
    pub mach_ratio: f64,
}

#[derive(Debug, Clone, PartialEq)]
struct NaturalCubicAxis {
    a: Vec<f64>,
    b: Vec<f64>,
    c: Vec<f64>,
    d: Vec<f64>,
}

fn solve_natural_cubic_1d(ts: &[f64], ys: &[f64]) -> NaturalCubicAxis {
    let n = ts.len();
    if n < 2 {
        return NaturalCubicAxis {
            a: ys.to_vec(),
            b: vec![0.0; n],
            c: vec![0.0; n],
            d: vec![0.0; n],
        };
    }
    let segs = n - 1;
    let mut h = vec![0.0; segs];
    for i in 0..segs {
        h[i] = (ts[i + 1] - ts[i]).max(EPSILON_TIME);
    }
    let mut alpha = vec![0.0; n];
    for i in 1..segs {
        alpha[i] = (3.0 / h[i]) * (ys[i + 1] - ys[i]) - (3.0 / h[i - 1]) * (ys[i] - ys[i - 1]);
    }
    let mut l = vec![1.0; n];
    let mut mu = vec![0.0; n];
    let mut z = vec![0.0; n];
    for i in 1..segs {
        l[i] = 2.0 * (ts[i + 1] - ts[i - 1]) - h[i - 1] * mu[i - 1];
        if l[i].abs() <= EPSILON_VEC {
            l[i] = EPSILON_VEC;
        }
        mu[i] = h[i] / l[i];
        z[i] = (alpha[i] - h[i - 1] * z[i - 1]) / l[i];
    }
    let mut c = vec![0.0; n];
    let mut b = vec![0.0; segs];
    let mut d = vec![0.0; segs];
    for j in (0..segs).rev() {
        c[j] = z[j] - mu[j] * c[j + 1];
        b[j] = (ys[j + 1] - ys[j]) / h[j] - h[j] * (c[j + 1] + 2.0 * c[j]) / 3.0;
        d[j] = (c[j + 1] - c[j]) / (3.0 * h[j]);
    }
    NaturalCubicAxis {
        a: ys[..segs].to_vec(),
        b,
        c: c[..segs].to_vec(),
        d,
    }
}

#[derive(Debug, Clone, PartialEq)]
struct NaturalCubicCoeffs {
    x: NaturalCubicAxis,
    y: NaturalCubicAxis,
    z: NaturalCubicAxis,
}

impl NaturalCubicCoeffs {
    fn from_keyframes(keyframes: &[TrajectoryKeyframe]) -> Self {
        let ts: Vec<f64> = keyframes.iter().map(|k| k.time_sec).collect();
        let xs: Vec<f64> = keyframes.iter().map(|k| k.position.x).collect();
        let ys: Vec<f64> = keyframes.iter().map(|k| k.position.y).collect();
        let zs: Vec<f64> = keyframes.iter().map(|k| k.position.z).collect();
        Self {
            x: solve_natural_cubic_1d(&ts, &xs),
            y: solve_natural_cubic_1d(&ts, &ys),
            z: solve_natural_cubic_1d(&ts, &zs),
        }
    }

    fn eval_pos(&self, seg: usize, dt: f64) -> Vec3 {
        let dt2 = dt * dt;
        let dt3 = dt2 * dt;
        Vec3::new(
            self.x.a[seg] + self.x.b[seg] * dt + self.x.c[seg] * dt2 + self.x.d[seg] * dt3,
            self.y.a[seg] + self.y.b[seg] * dt + self.y.c[seg] * dt2 + self.y.d[seg] * dt3,
            self.z.a[seg] + self.z.b[seg] * dt + self.z.c[seg] * dt2 + self.z.d[seg] * dt3,
        )
    }

    fn eval_vel(&self, seg: usize, dt: f64) -> Vec3 {
        let dt2 = dt * dt;
        Vec3::new(
            self.x.b[seg] + 2.0 * self.x.c[seg] * dt + 3.0 * self.x.d[seg] * dt2,
            self.y.b[seg] + 2.0 * self.y.c[seg] * dt + 3.0 * self.y.d[seg] * dt2,
            self.z.b[seg] + 2.0 * self.z.c[seg] * dt + 3.0 * self.z.d[seg] * dt2,
        )
    }

    fn eval_acc(&self, seg: usize, dt: f64) -> Vec3 {
        Vec3::new(
            2.0 * self.x.c[seg] + 6.0 * self.x.d[seg] * dt,
            2.0 * self.y.c[seg] + 6.0 * self.y.d[seg] * dt,
            2.0 * self.z.c[seg] + 6.0 * self.z.d[seg] * dt,
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrajectorySpline {
    kind: SplineKind,
    loop_mode: LoopMode,
    tension: f64,
    keyframes: Vec<TrajectoryKeyframe>,
    natural_cache: Option<NaturalCubicCoeffs>,
}

impl TrajectorySpline {
    pub fn new(
        kind: SplineKind,
        loop_mode: LoopMode,
        tension: f64,
        keyframes: Vec<TrajectoryKeyframe>,
    ) -> Result<Self, TrajectorySplineError> {
        let tension = ensure_range(tension, 0.0, 1.0, "tension")?;
        if keyframes.len() < 2 {
            return Err(TrajectorySplineError::InsufficientKeyframes {
                actual: keyframes.len(),
                required: 2,
            });
        }
        if keyframes.len() > MAX_CONTROL_POINTS {
            return Err(TrajectorySplineError::TooManyKeyframes {
                actual: keyframes.len(),
                limit: MAX_CONTROL_POINTS,
            });
        }
        for (i, kf) in keyframes.iter().enumerate() {
            kf.validate()?;
            if i > 0 && kf.time_sec <= keyframes[i - 1].time_sec + EPSILON_TIME {
                return Err(TrajectorySplineError::DuplicateOrUnsortedTime { index: i });
            }
        }
        let natural_cache = if kind == SplineKind::NaturalCubic {
            Some(NaturalCubicCoeffs::from_keyframes(&keyframes))
        } else {
            None
        };
        Ok(Self {
            kind,
            loop_mode,
            tension,
            keyframes,
            natural_cache,
        })
    }

    pub fn kind(&self) -> SplineKind {
        self.kind
    }

    pub fn loop_mode(&self) -> LoopMode {
        self.loop_mode
    }

    pub fn tension(&self) -> f64 {
        self.tension
    }

    pub fn keyframes(&self) -> &[TrajectoryKeyframe] {
        &self.keyframes
    }

    pub fn start_time_sec(&self) -> f64 {
        self.keyframes[0].time_sec
    }

    pub fn end_time_sec(&self) -> f64 {
        self.keyframes[self.keyframes.len() - 1].time_sec
    }

    pub fn duration_sec(&self) -> f64 {
        (self.end_time_sec() - self.start_time_sec()).max(0.0)
    }

    pub fn segment_count(&self) -> usize {
        self.keyframes.len() - 1
    }

    pub fn map_time(&self, time_sec: f64) -> Result<(f64, f64), TrajectorySplineError> {
        ensure_finite(time_sec, "time_sec")?;
        let t0 = self.start_time_sec();
        let t1 = self.end_time_sec();
        let dur = t1 - t0;
        if dur <= EPSILON_TIME {
            return Ok((t0, 0.0));
        }
        match self.loop_mode {
            LoopMode::Clamp => {
                if time_sec < t0 {
                    Ok((t0, 0.0))
                } else if time_sec > t1 {
                    Ok((t1, 0.0))
                } else {
                    Ok((time_sec, 1.0))
                }
            }
            LoopMode::Repeat => {
                let rel = (time_sec - t0).rem_euclid(dur);
                Ok((t0 + rel, 1.0))
            }
            LoopMode::PingPong => {
                let period = 2.0 * dur;
                let rel = (time_sec - t0).rem_euclid(period);
                if rel <= dur {
                    Ok((t0 + rel, 1.0))
                } else {
                    Ok((t1 - (rel - dur), -1.0))
                }
            }
        }
    }

    fn find_segment(&self, t: f64) -> (usize, f64, f64) {
        let last = self.keyframes.len() - 1;
        if t <= self.keyframes[0].time_sec {
            let dt = (self.keyframes[1].time_sec - self.keyframes[0].time_sec).max(EPSILON_TIME);
            return (0, 0.0, dt);
        }
        if t >= self.keyframes[last].time_sec {
            let dt = (self.keyframes[last].time_sec - self.keyframes[last - 1].time_sec)
                .max(EPSILON_TIME);
            return (last - 1, 1.0, dt);
        }
        let mut lo = 0usize;
        let mut hi = last;
        while lo + 1 < hi {
            let mid = (lo + hi) / 2;
            if self.keyframes[mid].time_sec <= t {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let dt = (self.keyframes[lo + 1].time_sec - self.keyframes[lo].time_sec).max(EPSILON_TIME);
        let u = clamp_01((t - self.keyframes[lo].time_sec) / dt);
        (lo, u, dt)
    }

    fn catmull_rom_neighbors(&self, seg: usize) -> (Vec3, Vec3, Vec3, Vec3) {
        let last = self.keyframes.len() - 1;
        let p1 = self.keyframes[seg].position;
        let p2 = self.keyframes[seg + 1].position;
        let p0 = if seg == 0 {
            p1.scale(2.0).sub(p2)
        } else {
            self.keyframes[seg - 1].position
        };
        let p3 = if seg + 1 == last {
            p2.scale(2.0).sub(p1)
        } else {
            self.keyframes[seg + 2].position
        };
        (p0, p1, p2, p3)
    }

    fn evaluate_barry_goldman(&self, seg: usize, u: f64, alpha: f64) -> Vec3 {
        let (p0, p1, p2, p3) = self.catmull_rom_neighbors(seg);
        let d01 = p0.distance_to(p1).powf(alpha).max(1.0e-6);
        let d12 = p1.distance_to(p2).powf(alpha).max(1.0e-6);
        let d23 = p2.distance_to(p3).powf(alpha).max(1.0e-6);

        let t0 = 0.0;
        let t1 = t0 + d01;
        let t2 = t1 + d12;
        let t3 = t2 + d23;
        let t = t1 + u * (t2 - t1);

        let a1 = p0
            .scale((t1 - t) / (t1 - t0))
            .add(p1.scale((t - t0) / (t1 - t0)));
        let a2 = p1
            .scale((t2 - t) / (t2 - t1))
            .add(p2.scale((t - t1) / (t2 - t1)));
        let a3 = p2
            .scale((t3 - t) / (t3 - t2))
            .add(p3.scale((t - t2) / (t3 - t2)));

        let b1 = a1
            .scale((t2 - t) / (t2 - t0))
            .add(a2.scale((t - t0) / (t2 - t0)));
        let b2 = a2
            .scale((t3 - t) / (t3 - t1))
            .add(a3.scale((t - t1) / (t3 - t1)));

        b1.scale((t2 - t) / (t2 - t1))
            .add(b2.scale((t - t1) / (t2 - t1)))
    }

    fn evaluate_hermite_segment(&self, seg: usize, u: f64, dt: f64) -> (Vec3, Vec3, Vec3) {
        let k1 = &self.keyframes[seg];
        let k2 = &self.keyframes[seg + 1];
        let p1 = k1.position;
        let p2 = k2.position;
        let default_chord = p2.sub(p1).scale(1.0 / dt);
        let m1 = k1.tangent_out.unwrap_or(default_chord).scale(dt);
        let m2 = k2.tangent_in.unwrap_or(default_chord).scale(dt);

        let u2 = u * u;
        let u3 = u2 * u;

        let h00 = 2.0 * u3 - 3.0 * u2 + 1.0;
        let h10 = u3 - 2.0 * u2 + u;
        let h01 = -2.0 * u3 + 3.0 * u2;
        let h11 = u3 - u2;
        let pos = p1
            .scale(h00)
            .add(m1.scale(h10))
            .add(p2.scale(h01))
            .add(m2.scale(h11));

        let dh00 = 6.0 * u2 - 6.0 * u;
        let dh10 = 3.0 * u2 - 4.0 * u + 1.0;
        let dh01 = -6.0 * u2 + 6.0 * u;
        let dh11 = 3.0 * u2 - 2.0 * u;
        let vel = p1
            .scale(dh00)
            .add(m1.scale(dh10))
            .add(p2.scale(dh01))
            .add(m2.scale(dh11))
            .scale(1.0 / dt);

        let ddh00 = 12.0 * u - 6.0;
        let ddh10 = 6.0 * u - 4.0;
        let ddh01 = -12.0 * u + 6.0;
        let ddh11 = 6.0 * u - 2.0;
        let acc = p1
            .scale(ddh00)
            .add(m1.scale(ddh10))
            .add(p2.scale(ddh01))
            .add(m2.scale(ddh11))
            .scale(1.0 / (dt * dt));

        (pos, vel, acc)
    }

    fn evaluate_uniform_cr_segment(&self, seg: usize, u: f64, dt: f64) -> (Vec3, Vec3, Vec3) {
        let (p0, p1, p2, p3) = self.catmull_rom_neighbors(seg);
        let s = 0.5 * (1.0 - self.tension);
        let m1 = p2.sub(p0).scale(s);
        let m2 = p3.sub(p1).scale(s);
        let u2 = u * u;
        let u3 = u2 * u;

        let h00 = 2.0 * u3 - 3.0 * u2 + 1.0;
        let h10 = u3 - 2.0 * u2 + u;
        let h01 = -2.0 * u3 + 3.0 * u2;
        let h11 = u3 - u2;
        let pos = p1
            .scale(h00)
            .add(m1.scale(h10))
            .add(p2.scale(h01))
            .add(m2.scale(h11));

        let dh00 = 6.0 * u2 - 6.0 * u;
        let dh10 = 3.0 * u2 - 4.0 * u + 1.0;
        let dh01 = -6.0 * u2 + 6.0 * u;
        let dh11 = 3.0 * u2 - 2.0 * u;
        let vel = p1
            .scale(dh00)
            .add(m1.scale(dh10))
            .add(p2.scale(dh01))
            .add(m2.scale(dh11))
            .scale(1.0 / dt);

        let ddh00 = 12.0 * u - 6.0;
        let ddh10 = 6.0 * u - 4.0;
        let ddh01 = -12.0 * u + 6.0;
        let ddh11 = 6.0 * u - 2.0;
        let acc = p1
            .scale(ddh00)
            .add(m1.scale(ddh10))
            .add(p2.scale(ddh01))
            .add(m2.scale(ddh11))
            .scale(1.0 / (dt * dt));

        (pos, vel, acc)
    }

    fn evaluate_raw_kinematics(&self, mapped_t: f64, dir_sign: f64) -> (Vec3, Vec3, Vec3) {
        let (seg, u, dt) = self.find_segment(mapped_t);
        if dir_sign == 0.0 {
            let p = self.keyframes[if u < 0.5 { seg } else { seg + 1 }].position;
            return (p, Vec3::zero(), Vec3::zero());
        }
        let (pos, vel, acc) = match self.kind {
            SplineKind::Linear => {
                let p1 = self.keyframes[seg].position;
                let p2 = self.keyframes[seg + 1].position;
                (p1.lerp(p2, u), p2.sub(p1).scale(1.0 / dt), Vec3::zero())
            }
            SplineKind::CatmullRomUniform => self.evaluate_uniform_cr_segment(seg, u, dt),
            SplineKind::CatmullRomCentripetal | SplineKind::CatmullRomChordal => {
                let alpha = if self.kind == SplineKind::CatmullRomCentripetal {
                    0.5
                } else {
                    1.0
                };
                let eps = 1.0e-4;
                let p_c = self.evaluate_barry_goldman(seg, u, alpha);
                let u_lo = (u - eps).max(0.0);
                let u_hi = (u + eps).min(1.0);
                let span_u = (u_hi - u_lo).max(1.0e-8);
                let p_lo = self.evaluate_barry_goldman(seg, u_lo, alpha);
                let p_hi = self.evaluate_barry_goldman(seg, u_hi, alpha);
                let vel = p_hi.sub(p_lo).scale(1.0 / (span_u * dt));
                let acc = if u_lo > 0.0 && u_hi < 1.0 {
                    p_hi.add(p_lo)
                        .sub(p_c.scale(2.0))
                        .scale(1.0 / ((eps * dt) * (eps * dt)))
                } else if u_lo <= 0.0 {
                    let p_1 = self.evaluate_barry_goldman(seg, (u + eps).min(1.0), alpha);
                    let p_2 = self.evaluate_barry_goldman(seg, (u + 2.0 * eps).min(1.0), alpha);
                    p_2.sub(p_1.scale(2.0))
                        .add(p_c)
                        .scale(1.0 / ((eps * dt) * (eps * dt)))
                } else {
                    let p_1 = self.evaluate_barry_goldman(seg, (u - eps).max(0.0), alpha);
                    let p_2 = self.evaluate_barry_goldman(seg, (u - 2.0 * eps).max(0.0), alpha);
                    p_c.sub(p_1.scale(2.0))
                        .add(p_2)
                        .scale(1.0 / ((eps * dt) * (eps * dt)))
                };
                (p_c, vel, acc)
            }
            SplineKind::HermiteCubic => self.evaluate_hermite_segment(seg, u, dt),
            SplineKind::NaturalCubic => match &self.natural_cache {
                Some(cache) => {
                    let local_dt = mapped_t - self.keyframes[seg].time_sec;
                    (
                        cache.eval_pos(seg, local_dt),
                        cache.eval_vel(seg, local_dt),
                        cache.eval_acc(seg, local_dt),
                    )
                }
                None => self.evaluate_uniform_cr_segment(seg, u, dt),
            },
        };
        (pos, vel.scale(dir_sign), acc)
    }

    pub fn evaluate_position(&self, time_sec: f64) -> Result<Vec3, TrajectorySplineError> {
        let (mapped_t, dir_sign) = self.map_time(time_sec)?;
        let (pos, _, _) = self.evaluate_raw_kinematics(mapped_t, dir_sign);
        Ok(pos)
    }

    pub fn evaluate_velocity(&self, time_sec: f64) -> Result<Vec3, TrajectorySplineError> {
        let (mapped_t, dir_sign) = self.map_time(time_sec)?;
        let (_, vel, _) = self.evaluate_raw_kinematics(mapped_t, dir_sign);
        Ok(vel)
    }

    pub fn evaluate_acceleration(&self, time_sec: f64) -> Result<Vec3, TrajectorySplineError> {
        let (mapped_t, dir_sign) = self.map_time(time_sec)?;
        let (_, _, acc) = self.evaluate_raw_kinematics(mapped_t, dir_sign);
        Ok(acc)
    }

    pub fn evaluate_curvature(&self, time_sec: f64) -> Result<f64, TrajectorySplineError> {
        let (mapped_t, dir_sign) = self.map_time(time_sec)?;
        let (_, vel, acc) = self.evaluate_raw_kinematics(mapped_t, dir_sign);
        let speed = vel.norm();
        if speed <= EPSILON_VEC {
            return Ok(0.0);
        }
        let cross_norm = vel.cross(acc).norm();
        Ok(cross_norm / (speed * speed * speed))
    }

    pub fn evaluate_gain_db(&self, time_sec: f64) -> Result<f64, TrajectorySplineError> {
        let (mapped_t, _) = self.map_time(time_sec)?;
        let (seg, u, _) = self.find_segment(mapped_t);
        let g1 = self.keyframes[seg].gain_db;
        let g2 = self.keyframes[seg + 1].gain_db;
        Ok(g1 + (g2 - g1) * u)
    }

    pub fn evaluate_sample(
        &self,
        time_sec: f64,
    ) -> Result<TrajectorySample, TrajectorySplineError> {
        let (mapped_t, dir_sign) = self.map_time(time_sec)?;
        let (pos, vel, acc) = self.evaluate_raw_kinematics(mapped_t, dir_sign);
        let speed = vel.norm();
        let curvature = if speed <= EPSILON_VEC {
            0.0
        } else {
            vel.cross(acc).norm() / (speed * speed * speed)
        };
        let (seg, u, _) = self.find_segment(mapped_t);
        let gain_db = self.keyframes[seg].gain_db
            + (self.keyframes[seg + 1].gain_db - self.keyframes[seg].gain_db) * u;
        Ok(TrajectorySample {
            time_sec,
            arc_length_m: 0.0,
            position: pos,
            velocity: vel,
            acceleration: acc,
            curvature,
            gain_db,
        })
    }

    pub fn build_arc_length_lut(
        &self,
        samples_per_segment: usize,
    ) -> Result<ArcLengthTable, TrajectorySplineError> {
        if samples_per_segment == 0 || samples_per_segment > MAX_LUT_SAMPLES_PER_SEG {
            return Err(TrajectorySplineError::InvalidLutResolution {
                detail: format!(
                    "每段采样数 {samples_per_segment}，允许 [1, {MAX_LUT_SAMPLES_PER_SEG}]"
                ),
            });
        }
        let segs = self.segment_count();
        let mut entries = Vec::with_capacity(segs * samples_per_segment + 1);
        let mut total = 0.0;
        let mut prev_pos = self.keyframes[0].position;
        entries.push(ArcLengthEntry {
            time_sec: self.keyframes[0].time_sec,
            arc_length_m: 0.0,
            position: prev_pos,
        });
        for seg in 0..segs {
            let t0 = self.keyframes[seg].time_sec;
            let t1 = self.keyframes[seg + 1].time_sec;
            for step in 1..=samples_per_segment {
                let u = (step as f64) / (samples_per_segment as f64);
                let t = t0 + (t1 - t0) * u;
                let (pos, _, _) = self.evaluate_raw_kinematics(t, 1.0);
                total += prev_pos.distance_to(pos);
                prev_pos = pos;
                entries.push(ArcLengthEntry {
                    time_sec: t,
                    arc_length_m: total,
                    position: pos,
                });
            }
        }
        Ok(ArcLengthTable {
            entries,
            total_length_m: total,
        })
    }

    pub fn evaluate_at_arc_length(
        &self,
        distance_m: f64,
        lut: &ArcLengthTable,
    ) -> Result<TrajectorySample, TrajectorySplineError> {
        let t = lut.time_at_distance(distance_m)?;
        let mut sample = self.evaluate_sample(t)?;
        sample.arc_length_m = distance_m.clamp(0.0, lut.total_length_m());
        Ok(sample)
    }

    pub fn sample_uniform_time(
        &self,
        step_sec: f64,
    ) -> Result<Vec<TrajectorySample>, TrajectorySplineError> {
        let step = ensure_range(step_sec, 1.0e-4, 3600.0, "step_sec")?;
        let t0 = self.start_time_sec();
        let t1 = self.end_time_sec();
        let mut out = Vec::new();
        let mut t = t0;
        let mut arc = 0.0;
        let mut prev_pos: Option<Vec3> = None;
        while t <= t1 + EPSILON_TIME {
            let eval_t = t.min(t1);
            let mut s = self.evaluate_sample(eval_t)?;
            if let Some(p) = prev_pos {
                arc += p.distance_to(s.position);
            }
            s.arc_length_m = arc;
            prev_pos = Some(s.position);
            out.push(s);
            if eval_t >= t1 {
                break;
            }
            t += step;
        }
        Ok(out)
    }

    pub fn bounding_box(&self, samples_per_segment: usize) -> Result<Aabb3, TrajectorySplineError> {
        let lut = self.build_arc_length_lut(samples_per_segment)?;
        let mut aabb = Aabb3::from_point(lut.entries[0].position);
        for e in &lut.entries[1..] {
            aabb.expand_point(e.position);
        }
        Ok(aabb)
    }

    pub fn max_speed_mps(&self, samples_per_segment: usize) -> Result<f64, TrajectorySplineError> {
        if samples_per_segment == 0 || samples_per_segment > MAX_LUT_SAMPLES_PER_SEG {
            return Err(TrajectorySplineError::InvalidLutResolution {
                detail: format!(
                    "每段采样数 {samples_per_segment}，允许 [1, {MAX_LUT_SAMPLES_PER_SEG}]"
                ),
            });
        }
        let mut max_speed = 0.0_f64;
        for seg in 0..self.segment_count() {
            let t0 = self.keyframes[seg].time_sec;
            let t1 = self.keyframes[seg + 1].time_sec;
            for step in 0..=samples_per_segment {
                let u = (step as f64) / (samples_per_segment as f64);
                let t = t0 + (t1 - t0) * u;
                let (_, vel, _) = self.evaluate_raw_kinematics(t, 1.0);
                max_speed = max_speed.max(vel.norm());
            }
        }
        Ok(max_speed)
    }

    pub fn check_supersonic_segments(
        &self,
        speed_of_sound_mps: f64,
        max_mach_ratio: f64,
        samples_per_segment: usize,
    ) -> Result<Vec<SupersonicWarning>, TrajectorySplineError> {
        let c = ensure_range(speed_of_sound_mps, 200.0, 1000.0, "speed_of_sound_mps")?;
        let limit = ensure_range(max_mach_ratio, 0.05, MAX_SAFE_MACH_RATIO, "max_mach_ratio")?;
        if samples_per_segment == 0 || samples_per_segment > MAX_LUT_SAMPLES_PER_SEG {
            return Err(TrajectorySplineError::InvalidLutResolution {
                detail: format!(
                    "每段采样数 {samples_per_segment}，允许 [1, {MAX_LUT_SAMPLES_PER_SEG}]"
                ),
            });
        }
        let mut warnings = Vec::new();
        for seg in 0..self.segment_count() {
            let t0 = self.keyframes[seg].time_sec;
            let t1 = self.keyframes[seg + 1].time_sec;
            for step in 0..samples_per_segment {
                let u = (step as f64) / (samples_per_segment as f64);
                let t = t0 + (t1 - t0) * u;
                let (_, vel, _) = self.evaluate_raw_kinematics(t, 1.0);
                let speed = vel.norm();
                let mach = speed / c;
                if mach >= limit {
                    warnings.push(SupersonicWarning {
                        time_sec: t,
                        speed_mps: speed,
                        mach_ratio: mach,
                    });
                }
            }
        }
        Ok(warnings)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DistanceAttenuationCurve {
    None,
    Inverse,
    InverseClamped,
    Linear,
    Exponential,
    CustomPower { exponent: f64 },
}

impl DistanceAttenuationCurve {
    pub fn compute_linear_gain(
        self,
        distance_m: f64,
        ref_dist_m: f64,
        max_dist_m: f64,
        rolloff: f64,
    ) -> f64 {
        let ref_d = ref_dist_m.max(MIN_SAFE_DISTANCE_M);
        let max_d = max_dist_m.max(ref_d + MIN_SAFE_DISTANCE_M);
        let d = distance_m.max(0.0);
        let r = rolloff.max(0.0);
        let gain = match self {
            Self::None => 1.0,
            Self::Inverse => {
                let eff = d.max(ref_d);
                ref_d / (ref_d + r * (eff - ref_d))
            }
            Self::InverseClamped => {
                let clamped = d.clamp(ref_d, max_d);
                ref_d / (ref_d + r * (clamped - ref_d))
            }
            Self::Linear => {
                let clamped = d.clamp(ref_d, max_d);
                1.0 - r * (clamped - ref_d) / (max_d - ref_d)
            }
            Self::Exponential => {
                let clamped = d.max(ref_d);
                (clamped / ref_d).powf(-r)
            }
            Self::CustomPower { exponent } => {
                let clamped = d.max(ref_d);
                let exp = exponent.clamp(0.0, 8.0);
                (ref_d / clamped).powf(exp * r.max(0.0))
            }
        };
        gain.clamp(0.0, 4.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DopplerConfig {
    pub enabled: bool,
    pub doppler_factor: f64,
    pub max_mach_ratio: f64,
    pub smoothing_coeff: f64,
    pub min_distance_m: f64,
    pub max_distance_m: f64,
    pub reference_distance_m: f64,
    pub rolloff_factor: f64,
    pub max_delay_ms: f64,
    pub pitch_ratio_min: f64,
    pub pitch_ratio_max: f64,
    pub attenuation_curve: DistanceAttenuationCurve,
    pub max_delay_slew_samples: f64,
}

impl Default for DopplerConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            doppler_factor: 1.0,
            max_mach_ratio: 0.85,
            smoothing_coeff: 0.15,
            min_distance_m: 0.5,
            max_distance_m: 2000.0,
            reference_distance_m: 1.0,
            rolloff_factor: 1.0,
            max_delay_ms: 4000.0,
            pitch_ratio_min: 0.25,
            pitch_ratio_max: 4.0,
            attenuation_curve: DistanceAttenuationCurve::InverseClamped,
            max_delay_slew_samples: DEFAULT_MAX_SLEW_SAMPLES_PER_FRAME,
        }
    }
}

impl DopplerConfig {
    pub fn validate(&self) -> Result<(), TrajectorySplineError> {
        ensure_range(self.doppler_factor, 0.0, 4.0, "doppler_factor")?;
        ensure_range(
            self.max_mach_ratio,
            0.05,
            MAX_SAFE_MACH_RATIO,
            "max_mach_ratio",
        )?;
        ensure_range(self.smoothing_coeff, 0.0, 1.0, "smoothing_coeff")?;
        ensure_range(
            self.min_distance_m,
            MIN_SAFE_DISTANCE_M,
            MAX_SCENE_DISTANCE_M,
            "min_distance_m",
        )?;
        ensure_range(
            self.max_distance_m,
            self.min_distance_m,
            MAX_SCENE_DISTANCE_M,
            "max_distance_m",
        )?;
        ensure_range(
            self.reference_distance_m,
            MIN_SAFE_DISTANCE_M,
            MAX_SCENE_DISTANCE_M,
            "reference_distance_m",
        )?;
        ensure_range(self.rolloff_factor, 0.0, 8.0, "rolloff_factor")?;
        ensure_range(self.max_delay_ms, 1.0, MAX_DELAY_MS, "max_delay_ms")?;
        ensure_range(self.pitch_ratio_min, 0.05, 1.0, "pitch_ratio_min")?;
        ensure_range(self.pitch_ratio_max, 1.0, 16.0, "pitch_ratio_max")?;
        ensure_range(
            self.max_delay_slew_samples,
            0.01,
            512.0,
            "max_delay_slew_samples",
        )?;
        if let DistanceAttenuationCurve::CustomPower { exponent } = self.attenuation_curve {
            ensure_range(exponent, 0.0, 8.0, "attenuation_curve.exponent")?;
        }
        Ok(())
    }

    pub fn compute_raw_doppler_ratio(
        &self,
        source_radial_mps: f64,
        listener_radial_mps: f64,
        speed_of_sound_mps: f64,
    ) -> (f64, bool) {
        if !self.enabled || self.doppler_factor <= 0.0 {
            return (1.0, false);
        }
        let c = speed_of_sound_mps.max(200.0);
        let max_v = c * self.max_mach_ratio.clamp(0.05, MAX_SAFE_MACH_RATIO);
        let clamped_s = source_radial_mps.clamp(-max_v, max_v);
        let clamped_l = listener_radial_mps.clamp(-max_v, max_v);
        let was_clamped = (clamped_s - source_radial_mps).abs() > EPSILON_VEC
            || (clamped_l - listener_radial_mps).abs() > EPSILON_VEC;

        let num = (c + clamped_l * self.doppler_factor).max(c * 0.05);
        let den = (c - clamped_s * self.doppler_factor).max(c * 0.05);
        let ratio = num / den;
        if ratio.is_finite() {
            (ratio, was_clamped)
        } else {
            (1.0, true)
        }
    }

    pub fn compute_clamped_pitch_ratio(
        &self,
        source_radial_mps: f64,
        listener_radial_mps: f64,
        speed_of_sound_mps: f64,
    ) -> (f64, f64, bool) {
        let (raw, speed_clamped) = self.compute_raw_doppler_ratio(
            source_radial_mps,
            listener_radial_mps,
            speed_of_sound_mps,
        );
        let clamped = raw.clamp(self.pitch_ratio_min, self.pitch_ratio_max);
        let ratio_clamped = speed_clamped || (clamped - raw).abs() > EPSILON_VEC;
        (raw, clamped, ratio_clamped)
    }

    pub fn propagation_delay_sec(distance_m: f64, speed_of_sound_mps: f64) -> f64 {
        let c = speed_of_sound_mps.max(200.0);
        distance_m.max(0.0) / c
    }

    pub fn ratio_to_semitones(pitch_ratio: f64) -> f64 {
        if !pitch_ratio.is_finite() || pitch_ratio <= 1.0e-9 {
            0.0
        } else {
            12.0 * pitch_ratio.log2()
        }
    }

    pub fn ratio_to_cents(pitch_ratio: f64) -> f64 {
        Self::ratio_to_semitones(pitch_ratio) * 100.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DopplerState {
    pub initialized: bool,
    pub smoothed_delay_samples: f64,
    pub smoothed_pitch_ratio: f64,
    pub smoothed_radial_speed_mps: f64,
    pub clamped_frame_count: u64,
    pub slew_limited_frame_count: u64,
}

impl Default for DopplerState {
    fn default() -> Self {
        Self {
            initialized: false,
            smoothed_delay_samples: 0.0,
            smoothed_pitch_ratio: 1.0,
            smoothed_radial_speed_mps: 0.0,
            clamped_frame_count: 0,
            slew_limited_frame_count: 0,
        }
    }
}

impl DopplerState {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn advance(
        &mut self,
        target_delay_samples: f64,
        target_pitch_ratio: f64,
        radial_speed_mps: f64,
        cfg: &DopplerConfig,
        was_clamped: bool,
    ) {
        if !self.initialized {
            self.smoothed_delay_samples = target_delay_samples;
            self.smoothed_pitch_ratio = target_pitch_ratio;
            self.smoothed_radial_speed_mps = radial_speed_mps;
            self.initialized = true;
        } else {
            let alpha = cfg.smoothing_coeff.clamp(0.0, 1.0);
            let mut next_delay = self.smoothed_delay_samples
                + alpha * (target_delay_samples - self.smoothed_delay_samples);
            let delta = next_delay - self.smoothed_delay_samples;
            if delta.abs() > cfg.max_delay_slew_samples {
                next_delay =
                    self.smoothed_delay_samples + delta.signum() * cfg.max_delay_slew_samples;
                self.slew_limited_frame_count = self.slew_limited_frame_count.saturating_add(1);
            }
            self.smoothed_delay_samples = next_delay.max(0.0);
            self.smoothed_pitch_ratio += alpha * (target_pitch_ratio - self.smoothed_pitch_ratio);
            self.smoothed_radial_speed_mps +=
                alpha * (radial_speed_mps - self.smoothed_radial_speed_mps);
        }
        if was_clamped {
            self.clamped_frame_count = self.clamped_frame_count.saturating_add(1);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DopplerEvaluation {
    pub source_id: String,
    pub time_sec: f64,
    pub position: Vec3,
    pub velocity: Vec3,
    pub distance_m: f64,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub source_radial_speed_mps: f64,
    pub listener_radial_speed_mps: f64,
    pub relative_speed_mps: f64,
    pub mach_ratio: f64,
    pub propagation_delay_sec: f64,
    pub propagation_delay_samples: f64,
    pub raw_pitch_ratio: f64,
    pub pitch_ratio: f64,
    pub pitch_shift_semitones: f64,
    pub pitch_shift_cents: f64,
    pub distance_gain_linear: f64,
    pub distance_gain_db: f64,
    pub trajectory_gain_db: f64,
    pub air_absorption: MultiBandAirAbsorption,
    pub total_gain_db: f64,
    pub total_gain_linear: f64,
    pub ratio_clamped: bool,
    pub delay_overflow: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DelayInterpolationMode {
    Nearest,
    Linear,
    CubicHermite,
    Lagrange4,
    AllpassThiran,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FractionalDelayLine {
    buffer: Vec<f64>,
    write_pos: usize,
    sample_rate_hz: f64,
    mode: DelayInterpolationMode,
    thiran_prev_in: f64,
    thiran_prev_out: f64,
    peak_abs_output: f64,
}

impl FractionalDelayLine {
    pub fn new(
        max_delay_ms: f64,
        sample_rate_hz: f64,
        mode: DelayInterpolationMode,
    ) -> Result<Self, TrajectorySplineError> {
        let sr = ensure_range(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            "sample_rate_hz",
        )?;
        let ms = ensure_range(max_delay_ms, 0.5, MAX_DELAY_MS, "max_delay_ms")?;
        let raw_samples = (sr * ms / 1000.0).ceil() as usize;
        let capacity = raw_samples.max(8) + 8;
        Ok(Self {
            buffer: vec![0.0; capacity],
            write_pos: 0,
            sample_rate_hz: sr,
            mode,
            thiran_prev_in: 0.0,
            thiran_prev_out: 0.0,
            peak_abs_output: 0.0,
        })
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn capacity_samples(&self) -> usize {
        self.buffer.len()
    }

    pub fn max_delay_samples(&self) -> usize {
        self.buffer.len().saturating_sub(8)
    }

    pub fn mode(&self) -> DelayInterpolationMode {
        self.mode
    }

    pub fn peak_abs_output(&self) -> f64 {
        self.peak_abs_output
    }

    pub fn clear(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
        self.thiran_prev_in = 0.0;
        self.thiran_prev_out = 0.0;
        self.peak_abs_output = 0.0;
    }

    pub fn push(&mut self, sample: f64) {
        let safe = if sample.is_finite() { sample } else { 0.0 };
        self.buffer[self.write_pos] = safe;
        self.write_pos = (self.write_pos + 1) % self.buffer.len();
    }

    fn read_integer_back(&self, offset: isize) -> f64 {
        let len = self.buffer.len() as isize;
        let mut idx = (self.write_pos as isize - 1 - offset) % len;
        if idx < 0 {
            idx += len;
        }
        self.buffer[idx as usize]
    }

    pub fn read_at_delay_samples(&mut self, delay_samples: f64) -> f64 {
        let max_d = self.max_delay_samples() as f64;
        let d = delay_samples.clamp(0.0, max_d);
        let int_part = d.floor() as isize;
        let frac = d - d.floor();
        let out = match self.mode {
            DelayInterpolationMode::Nearest => {
                let idx = d.round() as isize;
                self.read_integer_back(idx)
            }
            DelayInterpolationMode::Linear => {
                let y0 = self.read_integer_back(int_part);
                let y1 = self.read_integer_back(int_part + 1);
                y0 + frac * (y1 - y0)
            }
            DelayInterpolationMode::CubicHermite => {
                let ym1 = self.read_integer_back(int_part - 1);
                let y0 = self.read_integer_back(int_part);
                let y1 = self.read_integer_back(int_part + 1);
                let y2 = self.read_integer_back(int_part + 2);
                let c0 = y0;
                let c1 = 0.5 * (y1 - ym1);
                let c2 = ym1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
                let c3 = 0.5 * (y2 - ym1) + 1.5 * (y0 - y1);
                ((c3 * frac + c2) * frac + c1) * frac + c0
            }
            DelayInterpolationMode::Lagrange4 => {
                let y0 = self.read_integer_back(int_part - 1);
                let y1 = self.read_integer_back(int_part);
                let y2 = self.read_integer_back(int_part + 1);
                let y3 = self.read_integer_back(int_part + 2);
                let x = frac + 1.0;
                let l0 = (x - 1.0) * (x - 2.0) * (x - 3.0) / -6.0;
                let l1 = x * (x - 2.0) * (x - 3.0) / 2.0;
                let l2 = x * (x - 1.0) * (x - 3.0) / -2.0;
                let l3 = x * (x - 1.0) * (x - 2.0) / 6.0;
                y0 * l0 + y1 * l1 + y2 * l2 + y3 * l3
            }
            DelayInterpolationMode::AllpassThiran => {
                let eta = (frac + 0.001).clamp(0.001, 0.999);
                let coeff = (1.0 - eta) / (1.0 + eta);
                let x = self.read_integer_back(int_part);
                let y = coeff * x + self.thiran_prev_in - coeff * self.thiran_prev_out;
                self.thiran_prev_in = x;
                self.thiran_prev_out = if y.is_finite() { y } else { 0.0 };
                self.thiran_prev_out
            }
        };
        let safe = if out.is_finite() { out } else { 0.0 };
        self.peak_abs_output = self.peak_abs_output.max(safe.abs());
        safe
    }

    pub fn process_sample(&mut self, input: f64, delay_samples: f64) -> f64 {
        self.push(input);
        self.read_at_delay_samples(delay_samples)
    }
}

#[derive(Debug, Clone, PartialEq)]
struct OnePoleLowpass {
    z1: f64,
}

impl OnePoleLowpass {
    fn new() -> Self {
        Self { z1: 0.0 }
    }

    fn process(&mut self, input: f64, cutoff_hz: f64, sample_rate_hz: f64) -> f64 {
        let fc = cutoff_hz.clamp(MIN_FREQUENCY_HZ, sample_rate_hz * 0.45);
        let x = (-2.0 * std::f64::consts::PI * fc / sample_rate_hz).exp();
        let out = (1.0 - x) * input + x * self.z1;
        self.z1 = if out.is_finite() { out } else { 0.0 };
        self.z1
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MovingSourceEntry {
    pub source_id: String,
    pub display_name: String,
    pub spline: TrajectorySpline,
    pub doppler: DopplerConfig,
    pub state: DopplerState,
    pub muted: bool,
    pub solo: bool,
    pub tags: BTreeSet<String>,
}

impl MovingSourceEntry {
    pub fn new(
        source_id: impl Into<String>,
        display_name: impl Into<String>,
        spline: TrajectorySpline,
        doppler: DopplerConfig,
    ) -> Result<Self, TrajectorySplineError> {
        let raw_id = source_id.into();
        let id = ensure_non_empty_id(&raw_id, "source_id")?;
        doppler.validate()?;
        Ok(Self {
            source_id: id,
            display_name: display_name.into(),
            spline,
            doppler,
            state: DopplerState::default(),
            muted: false,
            solo: false,
            tags: BTreeSet::new(),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneFrameSnapshot {
    pub time_sec: f64,
    pub speed_of_sound_mps: f64,
    pub active_count: usize,
    pub solo_mode_active: bool,
    pub evaluations: BTreeMap<String, DopplerEvaluation>,
    pub closest_source_id: Option<String>,
    pub loudest_source_id: Option<String>,
    pub max_mach_source_id: Option<String>,
    pub max_mach_ratio: f64,
    pub overflow_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineReport {
    pub start_time_sec: f64,
    pub end_time_sec: f64,
    pub step_sec: f64,
    pub frame_count: usize,
    pub min_distance_m: f64,
    pub max_distance_m: f64,
    pub max_delay_ms: f64,
    pub min_pitch_ratio: f64,
    pub max_pitch_ratio: f64,
    pub peak_mach_ratio: f64,
    pub total_clamped_frames: usize,
    pub total_overflow_frames: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrajectoryAuditReport {
    pub source_id: String,
    pub sample_count: usize,
    pub total_arc_length_m: f64,
    pub max_speed_mps: f64,
    pub max_acceleration_mps2: f64,
    pub max_curvature: f64,
    pub min_distance_to_listener_m: f64,
    pub max_delay_ms: f64,
    pub supersonic_warnings: Vec<SupersonicWarning>,
    pub near_field_warning_count: usize,
    pub delay_overflow_count: usize,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SourceComparisonSummary {
    pub source_a: String,
    pub source_b: String,
    pub arc_length_diff_m: f64,
    pub max_speed_diff_mps: f64,
    pub max_pitch_ratio_diff: f64,
    pub avg_air_absorption_diff_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MovingSourceScene {
    pub atmosphere: AtmosphereConfig,
    pub listener_static: ListenerBasis,
    pub listener_spline: Option<TrajectorySpline>,
    pub sample_rate_hz: f64,
    pub sources: BTreeMap<String, MovingSourceEntry>,
}

impl MovingSourceScene {
    pub fn new(
        atmosphere: AtmosphereConfig,
        listener_static: ListenerBasis,
        sample_rate_hz: f64,
    ) -> Result<Self, TrajectorySplineError> {
        atmosphere.validate()?;
        let sr = ensure_range(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            "sample_rate_hz",
        )?;
        Ok(Self {
            atmosphere,
            listener_static,
            listener_spline: None,
            sample_rate_hz: sr,
            sources: BTreeMap::new(),
        })
    }

    pub fn set_listener_spline(&mut self, spline: Option<TrajectorySpline>) {
        self.listener_spline = spline;
    }

    pub fn resolve_listener(&self, time_sec: f64) -> Result<ListenerBasis, TrajectorySplineError> {
        match &self.listener_spline {
            None => Ok(self.listener_static),
            Some(spline) => {
                let sample = spline.evaluate_sample(time_sec)?;
                let forward = if sample.velocity.norm() > EPSILON_VEC {
                    sample.velocity.normalize_or_zero()
                } else {
                    self.listener_static.forward
                };
                let up_hint = if forward.cross(self.listener_static.up).norm() > 1.0e-3 {
                    self.listener_static.up
                } else {
                    Vec3::new(0.0, 0.0, 1.0)
                };
                ListenerBasis::from_look_at(sample.position, forward, up_hint, sample.velocity)
            }
        }
    }

    pub fn add_source(&mut self, entry: MovingSourceEntry) -> Result<(), TrajectorySplineError> {
        if self.sources.len() >= MAX_SOURCES {
            return Err(TrajectorySplineError::SourceLimitExceeded { limit: MAX_SOURCES });
        }
        if self.sources.contains_key(&entry.source_id) {
            return Err(TrajectorySplineError::SourceAlreadyExists {
                source_id: entry.source_id,
            });
        }
        self.sources.insert(entry.source_id.clone(), entry);
        Ok(())
    }

    pub fn remove_source(
        &mut self,
        source_id: &str,
    ) -> Result<MovingSourceEntry, TrajectorySplineError> {
        self.sources
            .remove(source_id)
            .ok_or_else(|| TrajectorySplineError::SourceNotFound {
                source_id: source_id.to_string(),
            })
    }

    pub fn set_source_muted(
        &mut self,
        source_id: &str,
        muted: bool,
    ) -> Result<(), TrajectorySplineError> {
        let entry = self.sources.get_mut(source_id).ok_or_else(|| {
            TrajectorySplineError::SourceNotFound {
                source_id: source_id.to_string(),
            }
        })?;
        entry.muted = muted;
        Ok(())
    }

    pub fn set_source_solo(
        &mut self,
        source_id: &str,
        solo: bool,
    ) -> Result<(), TrajectorySplineError> {
        let entry = self.sources.get_mut(source_id).ok_or_else(|| {
            TrajectorySplineError::SourceNotFound {
                source_id: source_id.to_string(),
            }
        })?;
        entry.solo = solo;
        Ok(())
    }

    pub fn tag_source(&mut self, source_id: &str, tag: &str) -> Result<(), TrajectorySplineError> {
        let clean_tag = ensure_non_empty_id(tag, "tag")?;
        let entry = self.sources.get_mut(source_id).ok_or_else(|| {
            TrajectorySplineError::SourceNotFound {
                source_id: source_id.to_string(),
            }
        })?;
        entry.tags.insert(clean_tag);
        Ok(())
    }

    pub fn sources_with_tag(&self, tag: &str) -> Vec<String> {
        self.sources
            .values()
            .filter(|e| e.tags.contains(tag))
            .map(|e| e.source_id.clone())
            .collect()
    }

    pub fn evaluate_source(
        &self,
        source_id: &str,
        time_sec: f64,
    ) -> Result<DopplerEvaluation, TrajectorySplineError> {
        let entry =
            self.sources
                .get(source_id)
                .ok_or_else(|| TrajectorySplineError::SourceNotFound {
                    source_id: source_id.to_string(),
                })?;
        let listener = self.resolve_listener(time_sec)?;
        let c = self.atmosphere.speed_of_sound_mps();
        let sample = entry.spline.evaluate_sample(time_sec)?;
        let (azimuth_deg, elevation_deg, raw_dist) =
            listener.azimuth_elevation_distance(sample.position);
        let eff_dist = raw_dist.max(entry.doppler.min_distance_m);
        let (src_rad, lst_rad, _) = listener.radial_speeds(sample.position, sample.velocity);
        let rel_speed = sample.velocity.sub(listener.velocity).norm();
        let mach_ratio = rel_speed / c;

        let delay_sec = DopplerConfig::propagation_delay_sec(eff_dist, c);
        let delay_ms = delay_sec * 1000.0;
        let delay_overflow = delay_ms > entry.doppler.max_delay_ms;
        let delay_samples = delay_sec * self.sample_rate_hz;

        let (raw_pitch_ratio, pitch_ratio, ratio_clamped) = entry
            .doppler
            .compute_clamped_pitch_ratio(src_rad, lst_rad, c);
        let semitones = DopplerConfig::ratio_to_semitones(pitch_ratio);
        let cents = semitones * 100.0;

        let dist_gain_lin = entry.doppler.attenuation_curve.compute_linear_gain(
            eff_dist,
            entry.doppler.reference_distance_m,
            entry.doppler.max_distance_m,
            entry.doppler.rolloff_factor,
        );
        let dist_gain_db = linear_to_db(dist_gain_lin);
        let air_absorption = self.atmosphere.evaluate_octave_bands(eff_dist);
        let total_gain_db = dist_gain_db + sample.gain_db + air_absorption.average_attenuation_db;
        let total_gain_linear = db_to_linear(total_gain_db);

        Ok(DopplerEvaluation {
            source_id: entry.source_id.clone(),
            time_sec,
            position: sample.position,
            velocity: sample.velocity,
            distance_m: eff_dist,
            azimuth_deg,
            elevation_deg,
            source_radial_speed_mps: src_rad,
            listener_radial_speed_mps: lst_rad,
            relative_speed_mps: rel_speed,
            mach_ratio,
            propagation_delay_sec: delay_sec,
            propagation_delay_samples: delay_samples,
            raw_pitch_ratio,
            pitch_ratio,
            pitch_shift_semitones: semitones,
            pitch_shift_cents: cents,
            distance_gain_linear: dist_gain_lin,
            distance_gain_db: dist_gain_db,
            trajectory_gain_db: sample.gain_db,
            air_absorption,
            total_gain_db,
            total_gain_linear,
            ratio_clamped,
            delay_overflow,
        })
    }

    pub fn evaluate_frame(
        &self,
        time_sec: f64,
    ) -> Result<SceneFrameSnapshot, TrajectorySplineError> {
        ensure_finite(time_sec, "time_sec")?;
        let solo_mode = self.sources.values().any(|s| s.solo);
        let mut evaluations = BTreeMap::new();
        let mut closest_id: Option<String> = None;
        let mut closest_dist = f64::INFINITY;
        let mut loudest_id: Option<String> = None;
        let mut loudest_db = f64::NEG_INFINITY;
        let mut max_mach_id: Option<String> = None;
        let mut max_mach = 0.0_f64;
        let mut overflow_count = 0usize;

        for (id, entry) in &self.sources {
            let active = if solo_mode { entry.solo } else { !entry.muted };
            if !active {
                continue;
            }
            let eval = self.evaluate_source(id, time_sec)?;
            if eval.distance_m < closest_dist {
                closest_dist = eval.distance_m;
                closest_id = Some(id.clone());
            }
            if eval.total_gain_db > loudest_db {
                loudest_db = eval.total_gain_db;
                loudest_id = Some(id.clone());
            }
            if eval.mach_ratio >= max_mach {
                max_mach = eval.mach_ratio;
                max_mach_id = Some(id.clone());
            }
            if eval.delay_overflow {
                overflow_count += 1;
            }
            evaluations.insert(id.clone(), eval);
        }

        Ok(SceneFrameSnapshot {
            time_sec,
            speed_of_sound_mps: self.atmosphere.speed_of_sound_mps(),
            active_count: evaluations.len(),
            solo_mode_active: solo_mode,
            evaluations,
            closest_source_id: closest_id,
            loudest_source_id: loudest_id,
            max_mach_source_id: max_mach_id,
            max_mach_ratio: max_mach,
            overflow_count,
        })
    }

    pub fn evaluate_timeline(
        &self,
        start_time_sec: f64,
        end_time_sec: f64,
        step_sec: f64,
    ) -> Result<TimelineReport, TrajectorySplineError> {
        let start = ensure_finite(start_time_sec, "start_time_sec")?;
        let end = ensure_finite(end_time_sec, "end_time_sec")?;
        let step = ensure_range(step_sec, 1.0e-4, 3600.0, "step_sec")?;
        if end < start {
            return Err(TrajectorySplineError::InvalidTimeWindow {
                detail: format!("结束时间 {end:.4} 小于起始时间 {start:.4}"),
            });
        }
        let mut frame_count = 0usize;
        let mut min_dist = f64::INFINITY;
        let mut max_dist = 0.0_f64;
        let mut max_delay_ms = 0.0_f64;
        let mut min_pitch = f64::INFINITY;
        let mut max_pitch = 0.0_f64;
        let mut peak_mach = 0.0_f64;
        let mut clamped_frames = 0usize;
        let mut overflow_frames = 0usize;

        let mut t = start;
        loop {
            let eval_t = t.min(end);
            let snap = self.evaluate_frame(eval_t)?;
            frame_count += 1;
            for eval in snap.evaluations.values() {
                min_dist = min_dist.min(eval.distance_m);
                max_dist = max_dist.max(eval.distance_m);
                max_delay_ms = max_delay_ms.max(eval.propagation_delay_sec * 1000.0);
                min_pitch = min_pitch.min(eval.pitch_ratio);
                max_pitch = max_pitch.max(eval.pitch_ratio);
                peak_mach = peak_mach.max(eval.mach_ratio);
                if eval.ratio_clamped {
                    clamped_frames += 1;
                }
                if eval.delay_overflow {
                    overflow_frames += 1;
                }
            }
            if eval_t >= end {
                break;
            }
            t += step;
        }

        if !min_dist.is_finite() {
            min_dist = 0.0;
        }
        if !min_pitch.is_finite() {
            min_pitch = 1.0;
        }

        Ok(TimelineReport {
            start_time_sec: start,
            end_time_sec: end,
            step_sec: step,
            frame_count,
            min_distance_m: min_dist,
            max_distance_m: max_dist,
            max_delay_ms,
            min_pitch_ratio: min_pitch,
            max_pitch_ratio: max_pitch,
            peak_mach_ratio: peak_mach,
            total_clamped_frames: clamped_frames,
            total_overflow_frames: overflow_frames,
        })
    }

    pub fn render_mono_doppler_block(
        &mut self,
        source_id: &str,
        input_samples: &[f64],
        start_time_sec: f64,
        interp_mode: DelayInterpolationMode,
    ) -> Result<Vec<f64>, TrajectorySplineError> {
        ensure_finite(start_time_sec, "start_time_sec")?;
        let max_delay_ms = self
            .sources
            .get(source_id)
            .ok_or_else(|| TrajectorySplineError::SourceNotFound {
                source_id: source_id.to_string(),
            })?
            .doppler
            .max_delay_ms;

        let mut delay_line =
            FractionalDelayLine::new(max_delay_ms, self.sample_rate_hz, interp_mode)?;
        let mut lpf = OnePoleLowpass::new();
        let mut output = Vec::with_capacity(input_samples.len());
        let dt = 1.0 / self.sample_rate_hz;

        for (i, sample_in) in input_samples.iter().enumerate() {
            let t = start_time_sec + (i as f64) * dt;
            let eval = self.evaluate_source(source_id, t)?;
            let entry = self.sources.get_mut(source_id).ok_or_else(|| {
                TrajectorySplineError::SourceNotFound {
                    source_id: source_id.to_string(),
                }
            })?;
            entry.state.advance(
                eval.propagation_delay_samples,
                eval.pitch_ratio,
                eval.source_radial_speed_mps,
                &entry.doppler,
                eval.ratio_clamped,
            );
            let smoothed_delay = entry.state.smoothed_delay_samples;
            let delayed = delay_line.process_sample(*sample_in, smoothed_delay);
            let filtered = lpf.process(
                delayed,
                eval.air_absorption.estimated_lpf_cutoff_hz,
                self.sample_rate_hz,
            );
            output.push(filtered * eval.total_gain_linear);
        }

        Ok(output)
    }

    pub fn audit_source(
        &self,
        source_id: &str,
        samples_per_segment: usize,
    ) -> Result<TrajectoryAuditReport, TrajectorySplineError> {
        let entry =
            self.sources
                .get(source_id)
                .ok_or_else(|| TrajectorySplineError::SourceNotFound {
                    source_id: source_id.to_string(),
                })?;
        let lut = entry.spline.build_arc_length_lut(samples_per_segment)?;
        let c = self.atmosphere.speed_of_sound_mps();
        let supersonic_warnings = entry.spline.check_supersonic_segments(
            c,
            entry.doppler.max_mach_ratio,
            samples_per_segment,
        )?;
        let mut max_speed = 0.0_f64;
        let mut max_acc = 0.0_f64;
        let mut max_curv = 0.0_f64;
        let mut min_dist = f64::INFINITY;
        let mut max_delay_ms = 0.0_f64;
        let mut near_field_count = 0usize;
        let mut overflow_count = 0usize;

        for e in lut.entries() {
            let s = entry.spline.evaluate_sample(e.time_sec)?;
            let lst = self.resolve_listener(e.time_sec)?;
            let dist = lst.position.distance_to(s.position);
            max_speed = max_speed.max(s.velocity.norm());
            max_acc = max_acc.max(s.acceleration.norm());
            max_curv = max_curv.max(s.curvature);
            min_dist = min_dist.min(dist);
            if dist < entry.doppler.min_distance_m {
                near_field_count += 1;
            }
            let delay_ms = DopplerConfig::propagation_delay_sec(dist, c) * 1000.0;
            max_delay_ms = max_delay_ms.max(delay_ms);
            if delay_ms > entry.doppler.max_delay_ms {
                overflow_count += 1;
            }
        }
        if !min_dist.is_finite() {
            min_dist = 0.0;
        }
        let passed = supersonic_warnings.is_empty() && overflow_count == 0;
        Ok(TrajectoryAuditReport {
            source_id: entry.source_id.clone(),
            sample_count: lut.entry_count(),
            total_arc_length_m: lut.total_length_m(),
            max_speed_mps: max_speed,
            max_acceleration_mps2: max_acc,
            max_curvature: max_curv,
            min_distance_to_listener_m: min_dist,
            max_delay_ms,
            supersonic_warnings,
            near_field_warning_count: near_field_count,
            delay_overflow_count: overflow_count,
            passed,
        })
    }

    pub fn compare_sources(
        &self,
        source_a: &str,
        source_b: &str,
        time_sec: f64,
        samples_per_segment: usize,
    ) -> Result<SourceComparisonSummary, TrajectorySplineError> {
        let a_entry =
            self.sources
                .get(source_a)
                .ok_or_else(|| TrajectorySplineError::SourceNotFound {
                    source_id: source_a.to_string(),
                })?;
        let b_entry =
            self.sources
                .get(source_b)
                .ok_or_else(|| TrajectorySplineError::SourceNotFound {
                    source_id: source_b.to_string(),
                })?;
        let lut_a = a_entry.spline.build_arc_length_lut(samples_per_segment)?;
        let lut_b = b_entry.spline.build_arc_length_lut(samples_per_segment)?;
        let max_v_a = a_entry.spline.max_speed_mps(samples_per_segment)?;
        let max_v_b = b_entry.spline.max_speed_mps(samples_per_segment)?;
        let eval_a = self.evaluate_source(source_a, time_sec)?;
        let eval_b = self.evaluate_source(source_b, time_sec)?;
        Ok(SourceComparisonSummary {
            source_a: source_a.to_string(),
            source_b: source_b.to_string(),
            arc_length_diff_m: (lut_a.total_length_m() - lut_b.total_length_m()).abs(),
            max_speed_diff_mps: (max_v_a - max_v_b).abs(),
            max_pitch_ratio_diff: (eval_a.pitch_ratio - eval_b.pitch_ratio).abs(),
            avg_air_absorption_diff_db: (eval_a.air_absorption.average_attenuation_db
                - eval_b.air_absorption.average_attenuation_db)
                .abs(),
        })
    }

    pub fn to_canonical_summary(&self, time_sec: f64) -> Result<String, TrajectorySplineError> {
        let snap = self.evaluate_frame(time_sec)?;
        let mut lines = Vec::new();
        lines.push(format!(
            "scene_time_sec={:.4} speed_of_sound_mps={:.2} active_sources={} solo_mode={}",
            snap.time_sec, snap.speed_of_sound_mps, snap.active_count, snap.solo_mode_active
        ));
        for (id, eval) in &snap.evaluations {
            lines.push(format!(
                "source={} dist_m={:.3} az_deg={:.2} el_deg={:.2} delay_ms={:.3} pitch_ratio={:.4} total_db={:.2}",
                id,
                eval.distance_m,
                eval.azimuth_deg,
                eval.elevation_deg,
                eval.propagation_delay_sec * 1000.0,
                eval.pitch_ratio,
                eval.total_gain_db
            ));
        }
        Ok(lines.join("\n"))
    }
}

pub fn create_passby_spline(
    start_x: f64,
    end_x: f64,
    offset_z: f64,
    height_y: f64,
    duration_sec: f64,
) -> Result<TrajectorySpline, TrajectorySplineError> {
    let dur = ensure_range(duration_sec, 0.1, 3600.0, "duration_sec")?;
    let kfs = vec![
        TrajectoryKeyframe::simple(0.0, Vec3::new(start_x, height_y, offset_z)),
        TrajectoryKeyframe::simple(
            dur * 0.5,
            Vec3::new(0.5 * (start_x + end_x), height_y, offset_z),
        ),
        TrajectoryKeyframe::simple(dur, Vec3::new(end_x, height_y, offset_z)),
    ];
    TrajectorySpline::new(SplineKind::Linear, LoopMode::Clamp, 0.0, kfs)
}

pub fn create_circular_orbit_spline(
    center: Vec3,
    radius_m: f64,
    period_sec: f64,
    segments: usize,
) -> Result<TrajectorySpline, TrajectorySplineError> {
    center.validate("center")?;
    let r = ensure_range(radius_m, 0.1, 10_000.0, "radius_m")?;
    let period = ensure_range(period_sec, 0.2, 3600.0, "period_sec")?;
    let segs = segments.clamp(4, 128);
    let mut kfs = Vec::with_capacity(segs + 1);
    for i in 0..=segs {
        let u = (i as f64) / (segs as f64);
        let angle = u * 2.0 * std::f64::consts::PI;
        let pos = Vec3::new(
            center.x + r * angle.cos(),
            center.y,
            center.z + r * angle.sin(),
        );
        kfs.push(TrajectoryKeyframe::simple(u * period, pos));
    }
    TrajectorySpline::new(
        SplineKind::CatmullRomCentripetal,
        LoopMode::Repeat,
        0.5,
        kfs,
    )
}

pub fn create_figure_eight_spline(
    center: Vec3,
    width_m: f64,
    depth_m: f64,
    period_sec: f64,
    segments: usize,
) -> Result<TrajectorySpline, TrajectorySplineError> {
    center.validate("center")?;
    let w = ensure_range(width_m, 0.2, 10_000.0, "width_m")?;
    let d = ensure_range(depth_m, 0.2, 10_000.0, "depth_m")?;
    let period = ensure_range(period_sec, 0.2, 3600.0, "period_sec")?;
    let segs = segments.clamp(8, 128);
    let mut kfs = Vec::with_capacity(segs + 1);
    for i in 0..=segs {
        let u = (i as f64) / (segs as f64);
        let angle = u * 2.0 * std::f64::consts::PI;
        let pos = Vec3::new(
            center.x + w * angle.sin(),
            center.y,
            center.z + d * (2.0 * angle).sin() * 0.5,
        );
        kfs.push(TrajectoryKeyframe::simple(u * period, pos));
    }
    TrajectorySpline::new(SplineKind::CatmullRomUniform, LoopMode::Repeat, 0.0, kfs)
}

pub fn create_vertical_dive_spline(
    horizontal_x: f64,
    offset_z: f64,
    top_y: f64,
    bottom_y: f64,
    duration_sec: f64,
) -> Result<TrajectorySpline, TrajectorySplineError> {
    let dur = ensure_range(duration_sec, 0.2, 3600.0, "duration_sec")?;
    let kfs = vec![
        TrajectoryKeyframe::simple(0.0, Vec3::new(horizontal_x, top_y, offset_z)),
        TrajectoryKeyframe::simple(
            dur * 0.5,
            Vec3::new(horizontal_x, 0.5 * (top_y + bottom_y), offset_z * 0.5),
        ),
        TrajectoryKeyframe::simple(dur, Vec3::new(horizontal_x, bottom_y, offset_z)),
    ];
    TrajectorySpline::new(SplineKind::NaturalCubic, LoopMode::Clamp, 0.0, kfs)
}

pub fn create_passby_scene(
    speed_mps: f64,
    lateral_distance_m: f64,
    sample_rate_hz: f64,
) -> Result<MovingSourceScene, TrajectorySplineError> {
    let v = ensure_range(speed_mps, 1.0, 280.0, "speed_mps")?;
    let lat = ensure_range(lateral_distance_m, 0.5, 1000.0, "lateral_distance_m")?;
    let dur = 10.0;
    let half_span = v * dur * 0.5;
    let spline = create_passby_spline(-half_span, half_span, -lat, 0.0, dur)?;
    let mut scene = MovingSourceScene::new(
        AtmosphereConfig::from_preset(AtmospherePreset::OutdoorStandard),
        ListenerBasis::origin_default(),
        sample_rate_hz,
    )?;
    let entry = MovingSourceEntry::new(
        "passby_01",
        "高速掠过声源",
        spline,
        DopplerConfig::default(),
    )?;
    scene.add_source(entry)?;
    Ok(scene)
}

pub fn create_orbit_demo_scene(
    radius_m: f64,
    period_sec: f64,
    sample_rate_hz: f64,
) -> Result<MovingSourceScene, TrajectorySplineError> {
    let orbit = create_circular_orbit_spline(Vec3::zero(), radius_m, period_sec, 16)?;
    let figure =
        create_figure_eight_spline(Vec3::new(0.0, 1.5, 0.0), radius_m, radius_m, period_sec, 24)?;
    let mut scene = MovingSourceScene::new(
        AtmosphereConfig::from_preset(AtmospherePreset::ConcertHall),
        ListenerBasis::origin_default(),
        sample_rate_hz,
    )?;
    scene.add_source(MovingSourceEntry::new(
        "orbit_01",
        "圆周环绕声源",
        orbit,
        DopplerConfig::default(),
    )?)?;
    scene.add_source(MovingSourceEntry::new(
        "figure8_01",
        "八字轨迹声源",
        figure,
        DopplerConfig::default(),
    )?)?;
    Ok(scene)
}

#[cfg(test)]
mod tests;
