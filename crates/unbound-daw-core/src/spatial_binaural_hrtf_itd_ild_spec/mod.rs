use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

const DEFAULT_HEAD_RADIUS_M: f64 = 0.0875;
const MIN_HEAD_RADIUS_M: f64 = 0.05;
const MAX_HEAD_RADIUS_M: f64 = 0.15;
const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
const MIN_SPEED_OF_SOUND_MPS: f64 = 300.0;
const MAX_SPEED_OF_SOUND_MPS: f64 = 400.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const DEFAULT_MAX_ILD_DB: f64 = 18.0;
const MAX_ALLOWED_ILD_DB: f64 = 24.0;
const DEFAULT_HEAD_SHADOW_KNEE_HZ: f64 = 1_000.0;
const MIN_HEAD_SHADOW_KNEE_HZ: f64 = 200.0;
const MAX_HEAD_SHADOW_KNEE_HZ: f64 = 6_000.0;
const DEFAULT_ELEVATION_ROLLOFF_EXPONENT: f64 = 1.0;
const MIN_ELEVATION_ROLLOFF_EXPONENT: f64 = 0.25;
const MAX_ELEVATION_ROLLOFF_EXPONENT: f64 = 4.0;
const DEFAULT_NEAR_EAR_BOOST_DB: f64 = 1.5;
const MAX_NEAR_EAR_BOOST_DB: f64 = 6.0;
const MIN_FREQUENCY_HZ: f64 = 20.0;
const MAX_FREQUENCY_HZ: f64 = 24_000.0;
const BASE_PINNA_NOTCH_HZ: f64 = 7_500.0;
const PINNA_ELEVATION_SHIFT_HZ: f64 = 2_500.0;
const MIN_GRID_STEP_DEG: f64 = 1.0;
const MAX_GRID_STEP_DEG: f64 = 90.0;
const DIRECTION_EPSILON: f64 = 1e-12;

fn sanitize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn validate_finite(field: &'static str, value: f64) -> Result<f64, BinauralHrtfSpecError> {
    if !value.is_finite() {
        return Err(BinauralHrtfSpecError::NonFiniteValue { field });
    }
    Ok(sanitize_zero(value))
}

fn validate_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<f64, BinauralHrtfSpecError> {
    let clean = validate_finite(field, value)?;
    if clean < min || clean > max {
        return Err(BinauralHrtfSpecError::OutOfRange {
            field,
            min,
            max,
            actual: clean,
        });
    }
    Ok(clean)
}

fn bilerp(v00: f64, v10: f64, v01: f64, v11: f64, u: f64, v: f64) -> f64 {
    let w00 = (1.0 - u) * (1.0 - v);
    let w10 = u * (1.0 - v);
    let w01 = (1.0 - u) * v;
    let w11 = u * v;
    sanitize_zero(w00 * v00 + w10 * v10 + w01 * v01 + w11 * v11)
}

#[derive(Debug, Clone, PartialEq)]
pub enum BinauralHrtfSpecError {
    NonFiniteValue {
        field: &'static str,
    },
    OutOfRange {
        field: &'static str,
        min: f64,
        max: f64,
        actual: f64,
    },
    ZeroLengthDirectionVector,
    EmptyGrid,
    DuplicateGridCoordinate {
        azimuth_millideg: i32,
        elevation_millideg: i32,
    },
    IncompleteGridCell {
        azimuth_millideg: i32,
        elevation_millideg: i32,
    },
    InvalidDelaySampleLimit {
        max_delay_samples: usize,
    },
    EmptyFrequencyBands,
}

impl BinauralHrtfSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::NonFiniteValue { field } => {
                format!("双耳 HRTF 参数「{field}」包含非法非有限数值")
            }
            Self::OutOfRange {
                field,
                min,
                max,
                actual,
            } => format!("双耳 HRTF 参数「{field}」超出允许范围 [{min}, {max}]，当前值为 {actual}"),
            Self::ZeroLengthDirectionVector => {
                String::from("笛卡尔方向向量长度为零，无法归一化为球面坐标")
            }
            Self::EmptyGrid => String::from("球面 HRTF 查询网格不能为空"),
            Self::DuplicateGridCoordinate {
                azimuth_millideg,
                elevation_millideg,
            } => format!(
                "球面 HRTF 网格存在重复采样点（方位角 {azimuth_millideg} 毫度，仰角 {elevation_millideg} 毫度）"
            ),
            Self::IncompleteGridCell {
                azimuth_millideg,
                elevation_millideg,
            } => format!(
                "双线性插值网格单元缺失角点（方位角 {azimuth_millideg} 毫度，仰角 {elevation_millideg} 毫度）"
            ),
            Self::InvalidDelaySampleLimit { max_delay_samples } => {
                format!("最大延迟采样预算无效（当前值 {max_delay_samples}），必须大于零")
            }
            Self::EmptyFrequencyBands => String::from("ILD 衰减曲线评估频点列表不能为空"),
        }
    }
}

impl fmt::Display for BinauralHrtfSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for BinauralHrtfSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalDirection {
    azimuth_deg: f64,
    elevation_deg: f64,
}

impl SphericalDirection {
    pub fn new(azimuth_deg: f64, elevation_deg: f64) -> Result<Self, BinauralHrtfSpecError> {
        let az_raw = validate_finite("azimuth_deg", azimuth_deg)?;
        let el_raw = validate_finite("elevation_deg", elevation_deg)?;

        let mut el = (el_raw + 180.0).rem_euclid(360.0) - 180.0;
        let mut az = az_raw;
        if el > 90.0 {
            el = 180.0 - el;
            az += 180.0;
        } else if el < -90.0 {
            el = -180.0 - el;
            az += 180.0;
        }

        let mut az_norm = (az + 180.0).rem_euclid(360.0) - 180.0;
        if az_norm >= 180.0 || az_norm < -180.0 {
            az_norm = -180.0;
        }

        Ok(Self {
            azimuth_deg: sanitize_zero(az_norm),
            elevation_deg: sanitize_zero(el.clamp(-90.0, 90.0)),
        })
    }

    pub fn from_cartesian(x: f64, y: f64, z: f64) -> Result<Self, BinauralHrtfSpecError> {
        let cx = validate_finite("x", x)?;
        let cy = validate_finite("y", y)?;
        let cz = validate_finite("z", z)?;
        let norm = (cx * cx + cy * cy + cz * cz).sqrt();
        if !norm.is_finite() || norm <= DIRECTION_EPSILON {
            return Err(BinauralHrtfSpecError::ZeroLengthDirectionVector);
        }
        let azimuth_deg = cx.atan2(cy).to_degrees();
        let elevation_deg = (cz / norm).clamp(-1.0, 1.0).asin().to_degrees();
        Self::new(azimuth_deg, elevation_deg)
    }

    pub fn azimuth_deg(&self) -> f64 {
        self.azimuth_deg
    }

    pub fn azimuth_unsigned_deg(&self) -> f64 {
        let wrapped = self.azimuth_deg.rem_euclid(360.0);
        if wrapped >= 360.0 {
            0.0
        } else {
            sanitize_zero(wrapped)
        }
    }

    pub fn elevation_deg(&self) -> f64 {
        self.elevation_deg
    }

    pub fn lateral_angle_rad(&self) -> f64 {
        let az = self.azimuth_deg.to_radians();
        let el = self.elevation_deg.to_radians();
        let sin_lat = (el.cos() * az.sin()).clamp(-1.0, 1.0);
        sanitize_zero(sin_lat.asin())
    }

    pub fn to_unit_cartesian(&self) -> [f64; 3] {
        let az = self.azimuth_deg.to_radians();
        let el = self.elevation_deg.to_radians();
        let cos_el = el.cos();
        [
            sanitize_zero(cos_el * az.sin()),
            sanitize_zero(cos_el * az.cos()),
            sanitize_zero(el.sin()),
        ]
    }

    pub fn angular_distance_deg(&self, other: &Self) -> f64 {
        let a = self.to_unit_cartesian();
        let b = other.to_unit_cartesian();
        let dot = (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).clamp(-1.0, 1.0);
        sanitize_zero(dot.acos().to_degrees())
    }

    pub fn quantized_millideg(&self) -> (i32, i32) {
        let mut az_m = (self.azimuth_unsigned_deg() * 1000.0).round() as i32;
        if az_m >= 360_000 {
            az_m -= 360_000;
        } else if az_m < 0 {
            az_m += 360_000;
        }
        let el_m = ((self.elevation_deg * 1000.0).round() as i32).clamp(-90_000, 90_000);
        (az_m, el_m)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadGeometryModel {
    head_radius_m: f64,
    speed_of_sound_mps: f64,
}

impl Default for HeadGeometryModel {
    fn default() -> Self {
        Self {
            head_radius_m: DEFAULT_HEAD_RADIUS_M,
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
        }
    }
}

impl HeadGeometryModel {
    pub fn new(head_radius_m: f64, speed_of_sound_mps: f64) -> Result<Self, BinauralHrtfSpecError> {
        let radius = validate_range(
            "head_radius_m",
            head_radius_m,
            MIN_HEAD_RADIUS_M,
            MAX_HEAD_RADIUS_M,
        )?;
        let speed = validate_range(
            "speed_of_sound_mps",
            speed_of_sound_mps,
            MIN_SPEED_OF_SOUND_MPS,
            MAX_SPEED_OF_SOUND_MPS,
        )?;
        Ok(Self {
            head_radius_m: radius,
            speed_of_sound_mps: speed,
        })
    }

    pub fn head_radius_m(&self) -> f64 {
        self.head_radius_m
    }

    pub fn speed_of_sound_mps(&self) -> f64 {
        self.speed_of_sound_mps
    }

    pub fn max_itd_seconds(&self) -> f64 {
        (self.head_radius_m / self.speed_of_sound_mps) * (1.0 + PI * 0.5)
    }

    pub fn woodworth_itd_seconds(&self, direction: SphericalDirection) -> f64 {
        let theta = direction.lateral_angle_rad();
        sanitize_zero((self.head_radius_m / self.speed_of_sound_mps) * (theta + theta.sin()))
    }

    pub fn compute_itd(
        &self,
        direction: SphericalDirection,
        sample_rate_hz: f64,
    ) -> Result<ItdEstimate, BinauralHrtfSpecError> {
        let sr = validate_range(
            "sample_rate_hz",
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
        )?;
        let itd_seconds = self.woodworth_itd_seconds(direction);
        let itd_microseconds = sanitize_zero(itd_seconds * 1_000_000.0);
        let itd_samples = sanitize_zero(itd_seconds * sr);
        let left_delay_samples = if itd_samples > 0.0 { itd_samples } else { 0.0 };
        let right_delay_samples = if itd_samples < 0.0 { -itd_samples } else { 0.0 };
        let left_integer_samples = left_delay_samples.floor() as usize;
        let right_integer_samples = right_delay_samples.floor() as usize;
        let left_fractional_sample =
            sanitize_zero(left_delay_samples - left_integer_samples as f64);
        let right_fractional_sample =
            sanitize_zero(right_delay_samples - right_integer_samples as f64);
        Ok(ItdEstimate {
            itd_seconds,
            itd_microseconds,
            itd_samples,
            left_delay_samples,
            right_delay_samples,
            left_integer_samples,
            left_fractional_sample,
            right_integer_samples,
            right_fractional_sample,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ItdEstimate {
    pub itd_seconds: f64,
    pub itd_microseconds: f64,
    pub itd_samples: f64,
    pub left_delay_samples: f64,
    pub right_delay_samples: f64,
    pub left_integer_samples: usize,
    pub left_fractional_sample: f64,
    pub right_integer_samples: usize,
    pub right_fractional_sample: f64,
}

impl ItdEstimate {
    pub fn clamp_delay_budget(
        &self,
        max_delay_samples: usize,
    ) -> Result<Self, BinauralHrtfSpecError> {
        if max_delay_samples == 0 {
            return Err(BinauralHrtfSpecError::InvalidDelaySampleLimit { max_delay_samples });
        }
        let max_f = max_delay_samples as f64;
        let left_delay_samples = self.left_delay_samples.min(max_f);
        let right_delay_samples = self.right_delay_samples.min(max_f);
        let left_integer_samples = left_delay_samples.floor() as usize;
        let right_integer_samples = right_delay_samples.floor() as usize;
        let left_fractional_sample =
            sanitize_zero(left_delay_samples - left_integer_samples as f64);
        let right_fractional_sample =
            sanitize_zero(right_delay_samples - right_integer_samples as f64);
        let clamped_signed = sanitize_zero(left_delay_samples - right_delay_samples);
        let ratio = if self.itd_samples.abs() > DIRECTION_EPSILON {
            (clamped_signed.abs() / self.itd_samples.abs()).min(1.0)
        } else {
            1.0
        };
        Ok(Self {
            itd_seconds: sanitize_zero(self.itd_seconds * ratio),
            itd_microseconds: sanitize_zero(self.itd_microseconds * ratio),
            itd_samples: clamped_signed,
            left_delay_samples,
            right_delay_samples,
            left_integer_samples,
            left_fractional_sample,
            right_integer_samples,
            right_fractional_sample,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IldCurveConfig {
    max_attenuation_db: f64,
    head_shadow_knee_hz: f64,
    elevation_rolloff_exponent: f64,
    near_ear_boost_db: f64,
}

impl Default for IldCurveConfig {
    fn default() -> Self {
        Self {
            max_attenuation_db: DEFAULT_MAX_ILD_DB,
            head_shadow_knee_hz: DEFAULT_HEAD_SHADOW_KNEE_HZ,
            elevation_rolloff_exponent: DEFAULT_ELEVATION_ROLLOFF_EXPONENT,
            near_ear_boost_db: DEFAULT_NEAR_EAR_BOOST_DB,
        }
    }
}

impl IldCurveConfig {
    pub fn new(
        max_attenuation_db: f64,
        head_shadow_knee_hz: f64,
        elevation_rolloff_exponent: f64,
        near_ear_boost_db: f64,
    ) -> Result<Self, BinauralHrtfSpecError> {
        let max_db = validate_range(
            "max_attenuation_db",
            max_attenuation_db,
            0.0,
            MAX_ALLOWED_ILD_DB,
        )?;
        let knee_hz = validate_range(
            "head_shadow_knee_hz",
            head_shadow_knee_hz,
            MIN_HEAD_SHADOW_KNEE_HZ,
            MAX_HEAD_SHADOW_KNEE_HZ,
        )?;
        let rolloff = validate_range(
            "elevation_rolloff_exponent",
            elevation_rolloff_exponent,
            MIN_ELEVATION_ROLLOFF_EXPONENT,
            MAX_ELEVATION_ROLLOFF_EXPONENT,
        )?;
        let boost_db = validate_range(
            "near_ear_boost_db",
            near_ear_boost_db,
            0.0,
            MAX_NEAR_EAR_BOOST_DB,
        )?;
        Ok(Self {
            max_attenuation_db: max_db,
            head_shadow_knee_hz: knee_hz,
            elevation_rolloff_exponent: rolloff,
            near_ear_boost_db: boost_db,
        })
    }

    pub fn max_attenuation_db(&self) -> f64 {
        self.max_attenuation_db
    }

    pub fn head_shadow_knee_hz(&self) -> f64 {
        self.head_shadow_knee_hz
    }

    pub fn frequency_shadow_weight(&self, frequency_hz: f64) -> Result<f64, BinauralHrtfSpecError> {
        let freq = validate_range(
            "frequency_hz",
            frequency_hz,
            MIN_FREQUENCY_HZ,
            MAX_FREQUENCY_HZ,
        )?;
        let ratio = freq / self.head_shadow_knee_hz;
        let sq = ratio * ratio;
        Ok(sq / (1.0 + sq))
    }

    pub fn evaluate_ild(
        &self,
        direction: SphericalDirection,
        frequency_hz: f64,
    ) -> Result<IldGainPair, BinauralHrtfSpecError> {
        let freq_weight = self.frequency_shadow_weight(frequency_hz)?;
        let az = direction.azimuth_deg().to_radians();
        let el = direction.elevation_deg().to_radians();
        let el_scale = el.cos().abs().powf(self.elevation_rolloff_exponent);
        let signed_lateral = sanitize_zero(el_scale * az.sin());
        let magnitude = signed_lateral.abs();

        let far_ear_atten_db = self.max_attenuation_db * freq_weight * magnitude;
        let near_ear_boost_db = self.near_ear_boost_db * freq_weight * magnitude;

        let (left_gain_db, right_gain_db) = if signed_lateral > 0.0 {
            (-far_ear_atten_db, near_ear_boost_db)
        } else if signed_lateral < 0.0 {
            (near_ear_boost_db, -far_ear_atten_db)
        } else {
            (0.0, 0.0)
        };

        let left_gain_db = sanitize_zero(left_gain_db);
        let right_gain_db = sanitize_zero(right_gain_db);
        let ild_db = sanitize_zero(right_gain_db - left_gain_db);

        Ok(IldGainPair {
            ild_db,
            left_gain_db,
            right_gain_db,
            left_gain_linear: db_to_linear(left_gain_db),
            right_gain_linear: db_to_linear(right_gain_db),
        })
    }

    pub fn sample_ild_curve(
        &self,
        direction: SphericalDirection,
        frequencies_hz: &[f64],
    ) -> Result<Vec<IldCurvePoint>, BinauralHrtfSpecError> {
        if frequencies_hz.is_empty() {
            return Err(BinauralHrtfSpecError::EmptyFrequencyBands);
        }
        let mut points = Vec::with_capacity(frequencies_hz.len());
        for &freq in frequencies_hz {
            let gains = self.evaluate_ild(direction, freq)?;
            points.push(IldCurvePoint {
                frequency_hz: freq,
                gains,
            });
        }
        Ok(points)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IldGainPair {
    pub ild_db: f64,
    pub left_gain_db: f64,
    pub right_gain_db: f64,
    pub left_gain_linear: f64,
    pub right_gain_linear: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IldCurvePoint {
    pub frequency_hz: f64,
    pub gains: IldGainPair,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HrtfGridPoint {
    pub direction: SphericalDirection,
    pub itd_seconds: f64,
    pub ild_db: f64,
    pub left_gain_linear: f64,
    pub right_gain_linear: f64,
    pub pinna_notch_hz: f64,
}

impl HrtfGridPoint {
    pub fn validated(
        direction: SphericalDirection,
        itd_seconds: f64,
        ild_db: f64,
        left_gain_linear: f64,
        right_gain_linear: f64,
        pinna_notch_hz: f64,
    ) -> Result<Self, BinauralHrtfSpecError> {
        let itd = validate_finite("itd_seconds", itd_seconds)?;
        let ild = validate_finite("ild_db", ild_db)?;
        let left = validate_range("left_gain_linear", left_gain_linear, 0.0, 16.0)?;
        let right = validate_range("right_gain_linear", right_gain_linear, 0.0, 16.0)?;
        let notch = validate_range(
            "pinna_notch_hz",
            pinna_notch_hz,
            MIN_FREQUENCY_HZ,
            MAX_FREQUENCY_HZ,
        )?;
        Ok(Self {
            direction,
            itd_seconds: itd,
            ild_db: ild,
            left_gain_linear: left,
            right_gain_linear: right,
            pinna_notch_hz: notch,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HrtfGridInterpolationMode {
    NearestNeighbor,
    Bilinear,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HrtfGridQueryResult {
    pub point: HrtfGridPoint,
    pub mode: HrtfGridInterpolationMode,
    pub nearest_angular_error_deg: f64,
    pub corner_count: usize,
    pub azimuth_wrapped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BinauralHrtfSpecSummary {
    pub grid_point_count: usize,
    pub azimuth_axis_count: usize,
    pub elevation_axis_count: usize,
    pub is_complete_rectilinear_grid: bool,
    pub max_abs_itd_microseconds: f64,
    pub max_abs_ild_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HrtfSphericalGrid {
    azimuth_axes_millideg: BTreeSet<i32>,
    elevation_axes_millideg: BTreeSet<i32>,
    points: BTreeMap<(i32, i32), HrtfGridPoint>,
}

impl HrtfSphericalGrid {
    pub fn from_points(points: Vec<HrtfGridPoint>) -> Result<Self, BinauralHrtfSpecError> {
        if points.is_empty() {
            return Err(BinauralHrtfSpecError::EmptyGrid);
        }
        let mut azimuth_axes_millideg = BTreeSet::new();
        let mut elevation_axes_millideg = BTreeSet::new();
        let mut map = BTreeMap::new();

        for point in points {
            let key = point.direction.quantized_millideg();
            if map.contains_key(&key) {
                return Err(BinauralHrtfSpecError::DuplicateGridCoordinate {
                    azimuth_millideg: key.0,
                    elevation_millideg: key.1,
                });
            }
            azimuth_axes_millideg.insert(key.0);
            elevation_axes_millideg.insert(key.1);
            map.insert(key, point);
        }

        Ok(Self {
            azimuth_axes_millideg,
            elevation_axes_millideg,
            points: map,
        })
    }

    pub fn build_analytic_grid(
        head: &HeadGeometryModel,
        ild_config: &IldCurveConfig,
        reference_freq_hz: f64,
        azimuth_step_deg: f64,
        elevation_step_deg: f64,
    ) -> Result<Self, BinauralHrtfSpecError> {
        let freq = validate_range(
            "reference_freq_hz",
            reference_freq_hz,
            MIN_FREQUENCY_HZ,
            MAX_FREQUENCY_HZ,
        )?;
        let az_step = validate_range(
            "azimuth_step_deg",
            azimuth_step_deg,
            MIN_GRID_STEP_DEG,
            MAX_GRID_STEP_DEG,
        )?;
        let el_step = validate_range(
            "elevation_step_deg",
            elevation_step_deg,
            MIN_GRID_STEP_DEG,
            MAX_GRID_STEP_DEG,
        )?;

        let mut az_values = Vec::new();
        let mut az = 0.0;
        while az < 360.0 - 1e-6 {
            az_values.push(az);
            az += az_step;
        }

        let mut el_values = Vec::new();
        let mut el = -90.0;
        while el < 90.0 - 1e-6 {
            el_values.push(el);
            el += el_step;
        }
        el_values.push(90.0);

        let mut points = Vec::with_capacity(az_values.len() * el_values.len());
        for &el_deg in &el_values {
            for &az_deg in &az_values {
                let direction = SphericalDirection::new(az_deg, el_deg)?;
                let itd_seconds = head.woodworth_itd_seconds(direction);
                let ild = ild_config.evaluate_ild(direction, freq)?;
                let pinna_notch_hz = BASE_PINNA_NOTCH_HZ
                    + (direction.elevation_deg() / 90.0) * PINNA_ELEVATION_SHIFT_HZ;
                let point = HrtfGridPoint::validated(
                    direction,
                    itd_seconds,
                    ild.ild_db,
                    ild.left_gain_linear,
                    ild.right_gain_linear,
                    pinna_notch_hz,
                )?;
                points.push(point);
            }
        }
        Self::from_points(points)
    }

    pub fn is_complete_rectilinear_grid(&self) -> bool {
        let expected = self.azimuth_axes_millideg.len() * self.elevation_axes_millideg.len();
        expected > 0 && expected == self.points.len()
    }

    pub fn summary(&self) -> BinauralHrtfSpecSummary {
        let mut max_abs_itd_sec = 0.0_f64;
        let mut max_abs_ild_db = 0.0_f64;
        for point in self.points.values() {
            max_abs_itd_sec = max_abs_itd_sec.max(point.itd_seconds.abs());
            max_abs_ild_db = max_abs_ild_db.max(point.ild_db.abs());
        }
        BinauralHrtfSpecSummary {
            grid_point_count: self.points.len(),
            azimuth_axis_count: self.azimuth_axes_millideg.len(),
            elevation_axis_count: self.elevation_axes_millideg.len(),
            is_complete_rectilinear_grid: self.is_complete_rectilinear_grid(),
            max_abs_itd_microseconds: sanitize_zero(max_abs_itd_sec * 1_000_000.0),
            max_abs_ild_db: sanitize_zero(max_abs_ild_db),
        }
    }

    pub fn query(
        &self,
        direction: SphericalDirection,
        mode: HrtfGridInterpolationMode,
    ) -> Result<HrtfGridQueryResult, BinauralHrtfSpecError> {
        match mode {
            HrtfGridInterpolationMode::NearestNeighbor => self.query_nearest(direction),
            HrtfGridInterpolationMode::Bilinear => self.query_bilinear(direction),
        }
    }

    fn query_nearest(
        &self,
        direction: SphericalDirection,
    ) -> Result<HrtfGridQueryResult, BinauralHrtfSpecError> {
        let mut best: Option<(f64, (i32, i32), HrtfGridPoint)> = None;
        for (&key, &point) in &self.points {
            let dist = direction.angular_distance_deg(&point.direction);
            let is_better = match best {
                None => true,
                Some((best_dist, best_key, _)) => {
                    dist < best_dist - DIRECTION_EPSILON
                        || ((dist - best_dist).abs() <= DIRECTION_EPSILON && key < best_key)
                }
            };
            if is_better {
                best = Some((dist, key, point));
            }
        }
        let Some((dist, _, point)) = best else {
            return Err(BinauralHrtfSpecError::EmptyGrid);
        };
        Ok(HrtfGridQueryResult {
            point,
            mode: HrtfGridInterpolationMode::NearestNeighbor,
            nearest_angular_error_deg: dist,
            corner_count: 1,
            azimuth_wrapped: false,
        })
    }

    fn query_bilinear(
        &self,
        direction: SphericalDirection,
    ) -> Result<HrtfGridQueryResult, BinauralHrtfSpecError> {
        let az_list: Vec<i32> = self.azimuth_axes_millideg.iter().copied().collect();
        let el_list: Vec<i32> = self.elevation_axes_millideg.iter().copied().collect();
        if az_list.is_empty() || el_list.is_empty() {
            return Err(BinauralHrtfSpecError::EmptyGrid);
        }

        let q_az = direction.azimuth_unsigned_deg() * 1000.0;
        let (az_low, az_high, u, azimuth_wrapped) = resolve_azimuth_bracket(&az_list, q_az);

        let q_el = direction.elevation_deg() * 1000.0;
        let (el_low, el_high, v) = resolve_elevation_bracket(&el_list, q_el);

        let p00 = self.fetch_corner(az_low, el_low)?;
        let p10 = self.fetch_corner(az_high, el_low)?;
        let p01 = self.fetch_corner(az_low, el_high)?;
        let p11 = self.fetch_corner(az_high, el_high)?;

        let mut unique_corners = BTreeSet::new();
        unique_corners.insert((az_low, el_low));
        unique_corners.insert((az_high, el_low));
        unique_corners.insert((az_low, el_high));
        unique_corners.insert((az_high, el_high));

        let mut nearest_err = f64::INFINITY;
        for corner in [p00, p10, p01, p11] {
            nearest_err = nearest_err.min(direction.angular_distance_deg(&corner.direction));
        }

        let interpolated = HrtfGridPoint {
            direction,
            itd_seconds: bilerp(
                p00.itd_seconds,
                p10.itd_seconds,
                p01.itd_seconds,
                p11.itd_seconds,
                u,
                v,
            ),
            ild_db: bilerp(p00.ild_db, p10.ild_db, p01.ild_db, p11.ild_db, u, v),
            left_gain_linear: bilerp(
                p00.left_gain_linear,
                p10.left_gain_linear,
                p01.left_gain_linear,
                p11.left_gain_linear,
                u,
                v,
            ),
            right_gain_linear: bilerp(
                p00.right_gain_linear,
                p10.right_gain_linear,
                p01.right_gain_linear,
                p11.right_gain_linear,
                u,
                v,
            ),
            pinna_notch_hz: bilerp(
                p00.pinna_notch_hz,
                p10.pinna_notch_hz,
                p01.pinna_notch_hz,
                p11.pinna_notch_hz,
                u,
                v,
            ),
        };

        Ok(HrtfGridQueryResult {
            point: interpolated,
            mode: HrtfGridInterpolationMode::Bilinear,
            nearest_angular_error_deg: sanitize_zero(nearest_err),
            corner_count: unique_corners.len(),
            azimuth_wrapped,
        })
    }

    fn fetch_corner(
        &self,
        azimuth_millideg: i32,
        elevation_millideg: i32,
    ) -> Result<HrtfGridPoint, BinauralHrtfSpecError> {
        self.points
            .get(&(azimuth_millideg, elevation_millideg))
            .copied()
            .ok_or(BinauralHrtfSpecError::IncompleteGridCell {
                azimuth_millideg,
                elevation_millideg,
            })
    }
}

fn resolve_azimuth_bracket(az_list: &[i32], q_az: f64) -> (i32, i32, f64, bool) {
    if az_list.len() == 1 {
        return (az_list[0], az_list[0], 0.0, false);
    }

    for &axis in az_list {
        if (q_az - axis as f64).abs() <= 1e-6 {
            return (axis, axis, 0.0, false);
        }
    }

    for window in az_list.windows(2) {
        let lo = window[0];
        let hi = window[1];
        if q_az > lo as f64 && q_az < hi as f64 {
            let u = ((q_az - lo as f64) / (hi - lo) as f64).clamp(0.0, 1.0);
            return (lo, hi, u, false);
        }
    }

    let last = az_list[az_list.len() - 1];
    let first = az_list[0];
    let span = (360_000 - last + first) as f64;
    let dist = if q_az >= last as f64 {
        q_az - last as f64
    } else {
        (360_000.0 - last as f64) + q_az
    };
    let u = if span > DIRECTION_EPSILON {
        (dist / span).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (last, first, u, true)
}

fn resolve_elevation_bracket(el_list: &[i32], q_el: f64) -> (i32, i32, f64) {
    if el_list.len() == 1 || q_el <= el_list[0] as f64 {
        return (el_list[0], el_list[0], 0.0);
    }
    let last = el_list[el_list.len() - 1];
    if q_el >= last as f64 {
        return (last, last, 0.0);
    }
    for &axis in el_list {
        if (q_el - axis as f64).abs() <= 1e-6 {
            return (axis, axis, 0.0);
        }
    }
    for window in el_list.windows(2) {
        let lo = window[0];
        let hi = window[1];
        if q_el > lo as f64 && q_el < hi as f64 {
            let span = (hi - lo) as f64;
            let v = if span > DIRECTION_EPSILON {
                ((q_el - lo as f64) / span).clamp(0.0, 1.0)
            } else {
                0.0
            };
            return (lo, hi, v);
        }
    }
    (last, last, 0.0)
}

#[cfg(test)]
mod tests;
