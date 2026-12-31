use std::fmt;

pub const DEFAULT_MIN_AZIMUTH_DEG: f64 = -180.0;
pub const DEFAULT_MAX_AZIMUTH_DEG: f64 = 180.0;
pub const DEFAULT_MIN_ELEVATION_DEG: f64 = -90.0;
pub const DEFAULT_MAX_ELEVATION_DEG: f64 = 90.0;
pub const DEFAULT_MIN_DISTANCE_M: f64 = 0.25;
pub const DEFAULT_MAX_DISTANCE_M: f64 = 30.0;
pub const MIN_SPREAD: f64 = 0.0;
pub const MAX_SPREAD: f64 = 1.0;
pub const MIN_GAIN_LINEAR: f64 = 0.0;
pub const MAX_GAIN_LINEAR: f64 = 4.0;
pub const TRAJECTORY_SPEC_SCHEMA_VERSION: u32 = 1;

const BOUNDARY_SNAP_EPSILON: f64 = 1e-12;
const ZERO_VECTOR_EPSILON: f64 = 1e-15;

#[derive(Debug, Clone, PartialEq)]
pub enum TrajectorySpecError {
    NonFiniteValue {
        field: String,
    },
    OutOfRange {
        field: String,
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidBounds {
        field: String,
        min: f64,
        max: f64,
    },
    ZeroVector,
    EmptyKeyframes,
    UnsortedKeyframes {
        prev_tick: u64,
        next_tick: u64,
    },
    DuplicateKeyframeTick {
        tick: u64,
    },
    JsonParse {
        position: usize,
        detail: String,
    },
    UnsupportedSchemaVersion {
        found: u64,
        expected: u32,
    },
    UnknownInterpolationMode {
        mode: String,
    },
    MissingField {
        field: &'static str,
    },
    UnknownField {
        field: String,
    },
}

impl TrajectorySpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::NonFiniteValue { field } => {
                format!("字段 {field} 包含非有限数值（NaN 或无穷大）")
            }
            Self::OutOfRange {
                field,
                value,
                min,
                max,
            } => {
                format!("字段 {field} 的值 {value} 超出允许范围 [{min}, {max}]")
            }
            Self::InvalidBounds { field, min, max } => {
                format!("边界配置 {field} 非法：最小值 {min} 大于最大值 {max}")
            }
            Self::ZeroVector => "笛卡尔坐标为零向量，无法换算为球面坐标".to_string(),
            Self::EmptyKeyframes => "轨迹关键帧列表不能为空".to_string(),
            Self::UnsortedKeyframes {
                prev_tick,
                next_tick,
            } => {
                format!("关键帧时间戳未按升序排列：前帧 {prev_tick} 大于后帧 {next_tick}")
            }
            Self::DuplicateKeyframeTick { tick } => {
                format!("存在重复的关键帧时间戳：{tick}")
            }
            Self::JsonParse { position, detail } => {
                format!("JSON 解析失败（位置 {position}）：{detail}")
            }
            Self::UnsupportedSchemaVersion { found, expected } => {
                format!("不支持的轨迹规格版本 {found}，当前仅支持版本 {expected}")
            }
            Self::UnknownInterpolationMode { mode } => {
                format!("未知的关键帧插值模式：{mode}")
            }
            Self::MissingField { field } => {
                format!("JSON 对象缺少必需字段：{field}")
            }
            Self::UnknownField { field } => {
                format!("JSON 对象包含未识别字段：{field}")
            }
        }
    }
}

impl fmt::Display for TrajectorySpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for TrajectorySpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoordinateBounds {
    pub min_elevation_deg: f64,
    pub max_elevation_deg: f64,
    pub min_distance_m: f64,
    pub max_distance_m: f64,
}

impl Default for CoordinateBounds {
    fn default() -> Self {
        Self {
            min_elevation_deg: DEFAULT_MIN_ELEVATION_DEG,
            max_elevation_deg: DEFAULT_MAX_ELEVATION_DEG,
            min_distance_m: DEFAULT_MIN_DISTANCE_M,
            max_distance_m: DEFAULT_MAX_DISTANCE_M,
        }
    }
}

impl CoordinateBounds {
    pub fn validate(self) -> Result<Self, TrajectorySpecError> {
        ensure_finite("bounds.min_elevation_deg", self.min_elevation_deg)?;
        ensure_finite("bounds.max_elevation_deg", self.max_elevation_deg)?;
        ensure_finite("bounds.min_distance_m", self.min_distance_m)?;
        ensure_finite("bounds.max_distance_m", self.max_distance_m)?;
        ensure_in_range(
            "bounds.min_elevation_deg",
            self.min_elevation_deg,
            DEFAULT_MIN_ELEVATION_DEG,
            DEFAULT_MAX_ELEVATION_DEG,
        )?;
        ensure_in_range(
            "bounds.max_elevation_deg",
            self.max_elevation_deg,
            DEFAULT_MIN_ELEVATION_DEG,
            DEFAULT_MAX_ELEVATION_DEG,
        )?;
        if self.min_elevation_deg > self.max_elevation_deg {
            return Err(TrajectorySpecError::InvalidBounds {
                field: "elevation_deg".to_string(),
                min: self.min_elevation_deg,
                max: self.max_elevation_deg,
            });
        }
        if self.min_distance_m <= 0.0 {
            return Err(TrajectorySpecError::OutOfRange {
                field: "bounds.min_distance_m".to_string(),
                value: self.min_distance_m,
                min: DEFAULT_MIN_DISTANCE_M,
                max: DEFAULT_MAX_DISTANCE_M,
            });
        }
        if self.min_distance_m > self.max_distance_m {
            return Err(TrajectorySpecError::InvalidBounds {
                field: "distance_m".to_string(),
                min: self.min_distance_m,
                max: self.max_distance_m,
            });
        }
        Ok(Self {
            min_elevation_deg: normalize_zero(self.min_elevation_deg),
            max_elevation_deg: normalize_zero(self.max_elevation_deg),
            min_distance_m: normalize_zero(self.min_distance_m),
            max_distance_m: normalize_zero(self.max_distance_m),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalCoord {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance_m: f64,
}

impl SphericalCoord {
    pub fn new(
        azimuth_deg: f64,
        elevation_deg: f64,
        distance_m: f64,
    ) -> Result<Self, TrajectorySpecError> {
        let coord = Self {
            azimuth_deg: normalize_zero(azimuth_deg),
            elevation_deg: normalize_zero(elevation_deg),
            distance_m: normalize_zero(distance_m),
        };
        coord.validate_with_bounds("position", CoordinateBounds::default())?;
        Ok(coord)
    }

    pub fn validate_with_bounds(
        self,
        prefix: &str,
        bounds: CoordinateBounds,
    ) -> Result<(), TrajectorySpecError> {
        let valid_bounds = bounds.validate()?;
        ensure_in_range(
            &format!("{prefix}.azimuth_deg"),
            self.azimuth_deg,
            DEFAULT_MIN_AZIMUTH_DEG,
            DEFAULT_MAX_AZIMUTH_DEG,
        )?;
        ensure_in_range(
            &format!("{prefix}.elevation_deg"),
            self.elevation_deg,
            valid_bounds.min_elevation_deg,
            valid_bounds.max_elevation_deg,
        )?;
        ensure_in_range(
            &format!("{prefix}.distance_m"),
            self.distance_m,
            valid_bounds.min_distance_m,
            valid_bounds.max_distance_m,
        )?;
        Ok(())
    }

    pub fn canonicalized(self) -> Self {
        Self {
            azimuth_deg: normalize_zero(self.azimuth_deg),
            elevation_deg: normalize_zero(self.elevation_deg),
            distance_m: normalize_zero(self.distance_m),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CartesianCoord {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl CartesianCoord {
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub fn norm(self) -> f64 {
        self.x.hypot(self.y).hypot(self.z)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClampedSpherical {
    pub coord: SphericalCoord,
    pub azimuth_wrapped: bool,
    pub elevation_clamped: bool,
    pub distance_clamped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InterpolationMode {
    Step,
    Linear,
    CatmullRom,
}

impl InterpolationMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Step => "step",
            Self::Linear => "linear",
            Self::CatmullRom => "catmull_rom",
        }
    }

    pub fn parse(value: &str) -> Result<Self, TrajectorySpecError> {
        match value {
            "step" => Ok(Self::Step),
            "linear" => Ok(Self::Linear),
            "catmull_rom" => Ok(Self::CatmullRom),
            other => Err(TrajectorySpecError::UnknownInterpolationMode {
                mode: other.to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrajectoryKeyframe {
    pub time_tick: u64,
    pub position: SphericalCoord,
    pub spread: f64,
    pub gain_linear: f64,
    pub mode: InterpolationMode,
}

impl TrajectoryKeyframe {
    pub fn validate(&self, prefix: &str) -> Result<(), TrajectorySpecError> {
        self.position
            .validate_with_bounds(&format!("{prefix}.position"), CoordinateBounds::default())?;
        ensure_in_range(
            &format!("{prefix}.spread"),
            self.spread,
            MIN_SPREAD,
            MAX_SPREAD,
        )?;
        ensure_in_range(
            &format!("{prefix}.gain_linear"),
            self.gain_linear,
            MIN_GAIN_LINEAR,
            MAX_GAIN_LINEAR,
        )?;
        Ok(())
    }

    pub fn canonicalized(&self) -> Self {
        Self {
            time_tick: self.time_tick,
            position: self.position.canonicalized(),
            spread: normalize_zero(self.spread),
            gain_linear: normalize_zero(self.gain_linear),
            mode: self.mode,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrajectoryTrack {
    pub object_id: u32,
    pub keyframes: Vec<TrajectoryKeyframe>,
}

impl TrajectoryTrack {
    pub fn new(
        object_id: u32,
        keyframes: Vec<TrajectoryKeyframe>,
    ) -> Result<Self, TrajectorySpecError> {
        let track = Self {
            object_id,
            keyframes,
        };
        track.validate()?;
        Ok(track)
    }

    pub fn validate(&self) -> Result<(), TrajectorySpecError> {
        if self.keyframes.is_empty() {
            return Err(TrajectorySpecError::EmptyKeyframes);
        }
        let mut prev_tick: Option<u64> = None;
        for (idx, kf) in self.keyframes.iter().enumerate() {
            kf.validate(&format!("keyframes[{idx}]"))?;
            if let Some(prev) = prev_tick {
                if kf.time_tick < prev {
                    return Err(TrajectorySpecError::UnsortedKeyframes {
                        prev_tick: prev,
                        next_tick: kf.time_tick,
                    });
                }
                if kf.time_tick == prev {
                    return Err(TrajectorySpecError::DuplicateKeyframeTick { tick: kf.time_tick });
                }
            }
            prev_tick = Some(kf.time_tick);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EvaluatedPose {
    pub time_tick: u64,
    pub position: SphericalCoord,
    pub cartesian: CartesianCoord,
    pub spread: f64,
    pub gain_linear: f64,
}

pub fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn ensure_finite(field: &str, value: f64) -> Result<(), TrajectorySpecError> {
    if !value.is_finite() {
        return Err(TrajectorySpecError::NonFiniteValue {
            field: field.to_string(),
        });
    }
    Ok(())
}

fn ensure_in_range(field: &str, value: f64, min: f64, max: f64) -> Result<(), TrajectorySpecError> {
    ensure_finite(field, value)?;
    if value < min || value > max {
        return Err(TrajectorySpecError::OutOfRange {
            field: field.to_string(),
            value,
            min,
            max,
        });
    }
    Ok(())
}

fn snap_boundary(value: f64, min: f64, max: f64) -> f64 {
    if value < min && (min - value) <= BOUNDARY_SNAP_EPSILON {
        min
    } else if value > max && (value - max) <= BOUNDARY_SNAP_EPSILON {
        max
    } else {
        value
    }
}

pub fn normalize_azimuth_deg(azimuth_deg: f64) -> Result<f64, TrajectorySpecError> {
    ensure_finite("azimuth_deg", azimuth_deg)?;
    let mut wrapped = (azimuth_deg + 180.0).rem_euclid(360.0) - 180.0;
    if (wrapped + 180.0).abs() <= BOUNDARY_SNAP_EPSILON && azimuth_deg > 0.0 {
        wrapped = 180.0;
    }
    Ok(normalize_zero(wrapped))
}

pub fn shortest_azimuth_delta_deg(from_deg: f64, to_deg: f64) -> Result<f64, TrajectorySpecError> {
    ensure_finite("from_deg", from_deg)?;
    ensure_finite("to_deg", to_deg)?;
    let raw = (to_deg - from_deg + 180.0).rem_euclid(360.0) - 180.0;
    if (raw + 180.0).abs() <= BOUNDARY_SNAP_EPSILON && to_deg >= from_deg {
        Ok(180.0)
    } else {
        Ok(normalize_zero(raw))
    }
}

pub fn interpolate_azimuth_deg(
    from_deg: f64,
    to_deg: f64,
    t: f64,
) -> Result<f64, TrajectorySpecError> {
    ensure_in_range("t", t, 0.0, 1.0)?;
    let delta = shortest_azimuth_delta_deg(from_deg, to_deg)?;
    normalize_azimuth_deg(from_deg + delta * t)
}

pub fn clamp_spherical(
    coord: SphericalCoord,
    bounds: CoordinateBounds,
) -> Result<ClampedSpherical, TrajectorySpecError> {
    let valid_bounds = bounds.validate()?;
    ensure_finite("coord.azimuth_deg", coord.azimuth_deg)?;
    ensure_finite("coord.elevation_deg", coord.elevation_deg)?;
    ensure_finite("coord.distance_m", coord.distance_m)?;

    let wrapped_az = normalize_azimuth_deg(coord.azimuth_deg)?;
    let azimuth_wrapped =
        coord.azimuth_deg < DEFAULT_MIN_AZIMUTH_DEG || coord.azimuth_deg > DEFAULT_MAX_AZIMUTH_DEG;

    let clamped_el = coord.elevation_deg.clamp(
        valid_bounds.min_elevation_deg,
        valid_bounds.max_elevation_deg,
    );
    let elevation_clamped = coord.elevation_deg < valid_bounds.min_elevation_deg
        || coord.elevation_deg > valid_bounds.max_elevation_deg;

    let clamped_dist = coord
        .distance_m
        .clamp(valid_bounds.min_distance_m, valid_bounds.max_distance_m);
    let distance_clamped = coord.distance_m < valid_bounds.min_distance_m
        || coord.distance_m > valid_bounds.max_distance_m;

    Ok(ClampedSpherical {
        coord: SphericalCoord {
            azimuth_deg: normalize_zero(wrapped_az),
            elevation_deg: normalize_zero(clamped_el),
            distance_m: normalize_zero(clamped_dist),
        },
        azimuth_wrapped,
        elevation_clamped,
        distance_clamped,
    })
}

pub fn spherical_to_unit_cartesian(
    coord: SphericalCoord,
) -> Result<CartesianCoord, TrajectorySpecError> {
    coord.validate_with_bounds("position", CoordinateBounds::default())?;
    let az_rad = coord.azimuth_deg.to_radians();
    let el_rad = coord.elevation_deg.to_radians();
    let cos_el = el_rad.cos();
    Ok(CartesianCoord::new(
        normalize_zero(-cos_el * az_rad.sin()),
        normalize_zero(cos_el * az_rad.cos()),
        normalize_zero(el_rad.sin()),
    ))
}

pub fn spherical_to_cartesian(
    coord: SphericalCoord,
) -> Result<CartesianCoord, TrajectorySpecError> {
    let unit = spherical_to_unit_cartesian(coord)?;
    Ok(CartesianCoord::new(
        normalize_zero(unit.x * coord.distance_m),
        normalize_zero(unit.y * coord.distance_m),
        normalize_zero(unit.z * coord.distance_m),
    ))
}

pub fn cartesian_to_spherical(
    coord: CartesianCoord,
) -> Result<SphericalCoord, TrajectorySpecError> {
    ensure_finite("cartesian.x", coord.x)?;
    ensure_finite("cartesian.y", coord.y)?;
    ensure_finite("cartesian.z", coord.z)?;
    let horizontal = coord.x.hypot(coord.y);
    let distance_m = horizontal.hypot(coord.z);
    if distance_m <= ZERO_VECTOR_EPSILON {
        return Err(TrajectorySpecError::ZeroVector);
    }
    let elevation_deg = normalize_zero(
        coord
            .z
            .atan2(horizontal)
            .to_degrees()
            .clamp(DEFAULT_MIN_ELEVATION_DEG, DEFAULT_MAX_ELEVATION_DEG),
    );
    let azimuth_deg = if horizontal <= ZERO_VECTOR_EPSILON {
        0.0
    } else {
        normalize_azimuth_deg((-coord.x).atan2(coord.y).to_degrees())?
            .clamp(DEFAULT_MIN_AZIMUTH_DEG, DEFAULT_MAX_AZIMUTH_DEG)
    };
    let snapped_distance = normalize_zero(snap_boundary(
        distance_m,
        DEFAULT_MIN_DISTANCE_M,
        DEFAULT_MAX_DISTANCE_M,
    ));
    ensure_in_range(
        "cartesian.distance_m",
        snapped_distance,
        DEFAULT_MIN_DISTANCE_M,
        DEFAULT_MAX_DISTANCE_M,
    )?;
    Ok(SphericalCoord {
        azimuth_deg,
        elevation_deg,
        distance_m: snapped_distance,
    })
}

pub fn evaluate_trajectory(
    track: &TrajectoryTrack,
    time_tick: u64,
) -> Result<EvaluatedPose, TrajectorySpecError> {
    evaluate_trajectory_with_bounds(track, time_tick, CoordinateBounds::default())
}

pub fn evaluate_trajectory_with_bounds(
    track: &TrajectoryTrack,
    time_tick: u64,
    bounds: CoordinateBounds,
) -> Result<EvaluatedPose, TrajectorySpecError> {
    let valid_bounds = bounds.validate()?;
    track.validate()?;
    let keyframes = &track.keyframes;
    let first = keyframes
        .first()
        .ok_or(TrajectorySpecError::EmptyKeyframes)?;
    if time_tick <= first.time_tick {
        return build_pose(
            time_tick,
            first.position,
            first.spread,
            first.gain_linear,
            valid_bounds,
        );
    }
    let last = keyframes
        .last()
        .ok_or(TrajectorySpecError::EmptyKeyframes)?;
    if time_tick >= last.time_tick {
        return build_pose(
            time_tick,
            last.position,
            last.spread,
            last.gain_linear,
            valid_bounds,
        );
    }

    let next_idx = keyframes.partition_point(|kf| kf.time_tick < time_tick);
    if let Some(exact) = keyframes.get(next_idx)
        && exact.time_tick == time_tick
    {
        return build_pose(
            time_tick,
            exact.position,
            exact.spread,
            exact.gain_linear,
            valid_bounds,
        );
    }
    let prev_idx = next_idx.saturating_sub(1);
    let k1 = keyframes
        .get(prev_idx)
        .ok_or(TrajectorySpecError::EmptyKeyframes)?;
    let k2 = keyframes
        .get(next_idx)
        .ok_or(TrajectorySpecError::EmptyKeyframes)?;
    let span = k2.time_tick.saturating_sub(k1.time_tick);
    if span == 0 {
        return build_pose(
            time_tick,
            k1.position,
            k1.spread,
            k1.gain_linear,
            valid_bounds,
        );
    }
    let t = (time_tick.saturating_sub(k1.time_tick)) as f64 / span as f64;

    match k1.mode {
        InterpolationMode::Step => build_pose(
            time_tick,
            k1.position,
            k1.spread,
            k1.gain_linear,
            valid_bounds,
        ),
        InterpolationMode::Linear => {
            let az = interpolate_azimuth_deg(k1.position.azimuth_deg, k2.position.azimuth_deg, t)?;
            let el = lerp(k1.position.elevation_deg, k2.position.elevation_deg, t);
            let dist = lerp(k1.position.distance_m, k2.position.distance_m, t);
            let spread = lerp(k1.spread, k2.spread, t).clamp(MIN_SPREAD, MAX_SPREAD);
            let gain =
                lerp(k1.gain_linear, k2.gain_linear, t).clamp(MIN_GAIN_LINEAR, MAX_GAIN_LINEAR);
            build_pose(
                time_tick,
                SphericalCoord {
                    azimuth_deg: az,
                    elevation_deg: el,
                    distance_m: dist,
                },
                spread,
                gain,
                valid_bounds,
            )
        }
        InterpolationMode::CatmullRom => {
            let k0 = match keyframes.get(prev_idx.saturating_sub(1)) {
                Some(v) => v,
                None => k1,
            };
            let max_idx = keyframes.len().saturating_sub(1);
            let k3 = match keyframes.get((next_idx + 1).min(max_idx)) {
                Some(v) => v,
                None => k2,
            };

            let a1 = k1.position.azimuth_deg;
            let a0 = a1 - shortest_azimuth_delta_deg(k0.position.azimuth_deg, a1)?;
            let a2 = a1 + shortest_azimuth_delta_deg(a1, k2.position.azimuth_deg)?;
            let a3 =
                a2 + shortest_azimuth_delta_deg(k2.position.azimuth_deg, k3.position.azimuth_deg)?;

            let az = normalize_azimuth_deg(catmull_rom(a0, a1, a2, a3, t))?;
            let el = catmull_rom(
                k0.position.elevation_deg,
                k1.position.elevation_deg,
                k2.position.elevation_deg,
                k3.position.elevation_deg,
                t,
            );
            let dist = catmull_rom(
                k0.position.distance_m,
                k1.position.distance_m,
                k2.position.distance_m,
                k3.position.distance_m,
                t,
            );
            let spread = catmull_rom(k0.spread, k1.spread, k2.spread, k3.spread, t)
                .clamp(MIN_SPREAD, MAX_SPREAD);
            let gain = catmull_rom(
                k0.gain_linear,
                k1.gain_linear,
                k2.gain_linear,
                k3.gain_linear,
                t,
            )
            .clamp(MIN_GAIN_LINEAR, MAX_GAIN_LINEAR);

            build_pose(
                time_tick,
                SphericalCoord {
                    azimuth_deg: az,
                    elevation_deg: el,
                    distance_m: dist,
                },
                spread,
                gain,
                valid_bounds,
            )
        }
    }
}

fn build_pose(
    time_tick: u64,
    raw_position: SphericalCoord,
    spread: f64,
    gain_linear: f64,
    bounds: CoordinateBounds,
) -> Result<EvaluatedPose, TrajectorySpecError> {
    let clamped = clamp_spherical(raw_position, bounds)?.coord;
    ensure_in_range("pose.spread", spread, MIN_SPREAD, MAX_SPREAD)?;
    ensure_in_range(
        "pose.gain_linear",
        gain_linear,
        MIN_GAIN_LINEAR,
        MAX_GAIN_LINEAR,
    )?;
    let cartesian = spherical_to_cartesian(clamped)?;
    Ok(EvaluatedPose {
        time_tick,
        position: clamped,
        cartesian,
        spread: normalize_zero(spread),
        gain_linear: normalize_zero(gain_linear),
    })
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn catmull_rom(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * ((2.0 * p1)
        + (-p0 + p2) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)
}

fn format_canonical_f64(value: f64) -> String {
    let v = normalize_zero(value);
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{v:.1}")
    } else {
        format!("{v}")
    }
}

pub fn to_json_string(track: &TrajectoryTrack) -> Result<String, TrajectorySpecError> {
    track.validate()?;
    let mut out = String::new();
    out.push_str("{\"schema_version\":");
    out.push_str(&TRAJECTORY_SPEC_SCHEMA_VERSION.to_string());
    out.push_str(",\"object_id\":");
    out.push_str(&track.object_id.to_string());
    out.push_str(",\"keyframes\":[");
    for (idx, kf) in track.keyframes.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        let c = kf.canonicalized();
        out.push_str("{\"time_tick\":");
        out.push_str(&c.time_tick.to_string());
        out.push_str(",\"azimuth_deg\":");
        out.push_str(&format_canonical_f64(c.position.azimuth_deg));
        out.push_str(",\"elevation_deg\":");
        out.push_str(&format_canonical_f64(c.position.elevation_deg));
        out.push_str(",\"distance_m\":");
        out.push_str(&format_canonical_f64(c.position.distance_m));
        out.push_str(",\"spread\":");
        out.push_str(&format_canonical_f64(c.spread));
        out.push_str(",\"gain_linear\":");
        out.push_str(&format_canonical_f64(c.gain_linear));
        out.push_str(",\"mode\":\"");
        out.push_str(c.mode.as_str());
        out.push_str("\"}");
    }
    out.push_str("]}");
    Ok(out)
}

struct JsonCursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonCursor<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn err(&self, detail: &str) -> TrajectorySpecError {
        TrajectorySpecError::JsonParse {
            position: self.pos,
            detail: detail.to_string(),
        }
    }

    fn skip_ws(&mut self) {
        while let Some(&b) = self.bytes.get(self.pos) {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn expect_byte(&mut self, expected: u8) -> Result<(), TrajectorySpecError> {
        self.skip_ws();
        match self.peek() {
            Some(b) if b == expected => {
                self.pos += 1;
                Ok(())
            }
            _ => Err(self.err(&format!("预期字符 '{}'", expected as char))),
        }
    }

    fn parse_string(&mut self) -> Result<String, TrajectorySpecError> {
        self.skip_ws();
        if self.peek() != Some(b'"') {
            return Err(self.err("预期字符串起始双引号"));
        }
        self.pos += 1;
        let mut out = String::new();
        while let Some(&b) = self.bytes.get(self.pos) {
            self.pos += 1;
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    let Some(&esc) = self.bytes.get(self.pos) else {
                        return Err(self.err("字符串转义不完整"));
                    };
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        _ => return Err(self.err("不支持的字符串转义序列")),
                    }
                }
                c if c < 0x20 => return Err(self.err("字符串包含非法控制字符")),
                _ => {
                    let start = self.pos - 1;
                    let mut end = self.pos;
                    while end < self.bytes.len() && (self.bytes[end] & 0xC0) == 0x80 {
                        end += 1;
                    }
                    let slice = self
                        .bytes
                        .get(start..end)
                        .ok_or_else(|| self.err("字符串 UTF-8 切片越界"))?;
                    let s = std::str::from_utf8(slice)
                        .map_err(|_| self.err("字符串包含非法 UTF-8 字节"))?;
                    out.push_str(s);
                    self.pos = end;
                }
            }
        }
        Err(self.err("字符串缺少结束双引号"))
    }

    fn parse_number_token(&mut self) -> Result<&'a str, TrajectorySpecError> {
        self.skip_ws();
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let mut has_digits = false;
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() {
                has_digits = true;
                self.pos += 1;
            } else {
                break;
            }
        }
        if !has_digits {
            return Err(self.err("预期合法数字"));
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            let mut frac_digits = false;
            while let Some(b) = self.peek() {
                if b.is_ascii_digit() {
                    frac_digits = true;
                    self.pos += 1;
                } else {
                    break;
                }
            }
            if !frac_digits {
                return Err(self.err("小数点后缺少数字"));
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            let mut exp_digits = false;
            while let Some(b) = self.peek() {
                if b.is_ascii_digit() {
                    exp_digits = true;
                    self.pos += 1;
                } else {
                    break;
                }
            }
            if !exp_digits {
                return Err(self.err("指数部分缺少数字"));
            }
        }
        let slice = self
            .bytes
            .get(start..self.pos)
            .ok_or_else(|| self.err("数字切片越界"))?;
        std::str::from_utf8(slice).map_err(|_| self.err("数字不是有效 UTF-8"))
    }

    fn parse_u64(&mut self) -> Result<u64, TrajectorySpecError> {
        let token = self.parse_number_token()?;
        token
            .parse::<u64>()
            .map_err(|_| self.err("预期非负整数 u64"))
    }

    fn parse_u32(&mut self) -> Result<u32, TrajectorySpecError> {
        let token = self.parse_number_token()?;
        token
            .parse::<u32>()
            .map_err(|_| self.err("预期非负整数 u32"))
    }

    fn parse_f64(&mut self, field: &str) -> Result<f64, TrajectorySpecError> {
        let token = self.parse_number_token()?;
        let val = token
            .parse::<f64>()
            .map_err(|_| self.err("预期合法浮点数"))?;
        ensure_finite(field, val)?;
        Ok(normalize_zero(val))
    }

    fn parse_keyframe(&mut self) -> Result<TrajectoryKeyframe, TrajectorySpecError> {
        self.expect_byte(b'{')?;
        let mut time_tick: Option<u64> = None;
        let mut azimuth_deg: Option<f64> = None;
        let mut elevation_deg: Option<f64> = None;
        let mut distance_m: Option<f64> = None;
        let mut spread: Option<f64> = None;
        let mut gain_linear: Option<f64> = None;
        let mut mode: Option<InterpolationMode> = None;

        self.skip_ws();
        if self.peek() != Some(b'}') {
            loop {
                let key = self.parse_string()?;
                self.expect_byte(b':')?;
                match key.as_str() {
                    "time_tick" => time_tick = Some(self.parse_u64()?),
                    "azimuth_deg" => azimuth_deg = Some(self.parse_f64("azimuth_deg")?),
                    "elevation_deg" => elevation_deg = Some(self.parse_f64("elevation_deg")?),
                    "distance_m" => distance_m = Some(self.parse_f64("distance_m")?),
                    "spread" => spread = Some(self.parse_f64("spread")?),
                    "gain_linear" => gain_linear = Some(self.parse_f64("gain_linear")?),
                    "mode" => {
                        let s = self.parse_string()?;
                        mode = Some(InterpolationMode::parse(&s)?);
                    }
                    other => {
                        return Err(TrajectorySpecError::UnknownField {
                            field: other.to_string(),
                        });
                    }
                }
                self.skip_ws();
                match self.peek() {
                    Some(b',') => {
                        self.pos += 1;
                    }
                    Some(b'}') => break,
                    _ => return Err(self.err("预期 ',' 或 '}'")),
                }
            }
        }
        self.expect_byte(b'}')?;

        let pos = SphericalCoord::new(
            azimuth_deg.ok_or(TrajectorySpecError::MissingField {
                field: "azimuth_deg",
            })?,
            elevation_deg.ok_or(TrajectorySpecError::MissingField {
                field: "elevation_deg",
            })?,
            distance_m.ok_or(TrajectorySpecError::MissingField {
                field: "distance_m",
            })?,
        )?;
        Ok(TrajectoryKeyframe {
            time_tick: time_tick.ok_or(TrajectorySpecError::MissingField { field: "time_tick" })?,
            position: pos,
            spread: spread.ok_or(TrajectorySpecError::MissingField { field: "spread" })?,
            gain_linear: gain_linear.ok_or(TrajectorySpecError::MissingField {
                field: "gain_linear",
            })?,
            mode: mode.ok_or(TrajectorySpecError::MissingField { field: "mode" })?,
        })
    }

    fn parse_keyframes(&mut self) -> Result<Vec<TrajectoryKeyframe>, TrajectorySpecError> {
        self.expect_byte(b'[')?;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() != Some(b']') {
            loop {
                items.push(self.parse_keyframe()?);
                self.skip_ws();
                match self.peek() {
                    Some(b',') => {
                        self.pos += 1;
                    }
                    Some(b']') => break,
                    _ => return Err(self.err("预期 ',' 或 ']'")),
                }
            }
        }
        self.expect_byte(b']')?;
        Ok(items)
    }
}

pub fn from_json_str(input: &str) -> Result<TrajectoryTrack, TrajectorySpecError> {
    let mut cursor = JsonCursor::new(input);
    cursor.expect_byte(b'{')?;
    let mut schema_version: Option<u64> = None;
    let mut object_id: Option<u32> = None;
    let mut keyframes: Option<Vec<TrajectoryKeyframe>> = None;

    cursor.skip_ws();
    if cursor.peek() != Some(b'}') {
        loop {
            let key = cursor.parse_string()?;
            cursor.expect_byte(b':')?;
            match key.as_str() {
                "schema_version" => schema_version = Some(cursor.parse_u64()?),
                "object_id" => object_id = Some(cursor.parse_u32()?),
                "keyframes" => keyframes = Some(cursor.parse_keyframes()?),
                other => {
                    return Err(TrajectorySpecError::UnknownField {
                        field: other.to_string(),
                    });
                }
            }
            cursor.skip_ws();
            match cursor.peek() {
                Some(b',') => {
                    cursor.pos += 1;
                }
                Some(b'}') => break,
                _ => return Err(cursor.err("预期 ',' 或 '}'")),
            }
        }
    }
    cursor.expect_byte(b'}')?;
    cursor.skip_ws();
    if cursor.pos != cursor.bytes.len() {
        return Err(cursor.err("JSON 文档末尾存在多余内容"));
    }

    let version = schema_version.ok_or(TrajectorySpecError::MissingField {
        field: "schema_version",
    })?;
    if version != u64::from(TRAJECTORY_SPEC_SCHEMA_VERSION) {
        return Err(TrajectorySpecError::UnsupportedSchemaVersion {
            found: version,
            expected: TRAJECTORY_SPEC_SCHEMA_VERSION,
        });
    }
    let id = object_id.ok_or(TrajectorySpecError::MissingField { field: "object_id" })?;
    let list = keyframes.ok_or(TrajectorySpecError::MissingField { field: "keyframes" })?;
    TrajectoryTrack::new(id, list)
}

#[cfg(test)]
mod tests;
