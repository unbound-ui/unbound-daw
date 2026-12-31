use core::fmt;

pub const DEFAULT_MIN_AZIMUTH_DEG: f64 = -180.0;
pub const DEFAULT_MAX_AZIMUTH_DEG: f64 = 180.0;
pub const DEFAULT_MIN_ELEVATION_DEG: f64 = -90.0;
pub const DEFAULT_MAX_ELEVATION_DEG: f64 = 90.0;
pub const DEFAULT_MIN_DISTANCE_M: f64 = 0.25;
pub const DEFAULT_MAX_DISTANCE_M: f64 = 30.0;
pub const DEFAULT_MIN_SPREAD: f64 = 0.0;
pub const DEFAULT_MAX_SPREAD: f64 = 1.0;
pub const DEFAULT_MIN_GAIN_LINEAR: f64 = 0.0;
pub const DEFAULT_MAX_GAIN_LINEAR: f64 = 4.0;
pub const DEFAULT_MAX_AZIMUTH_DEG_PER_SEC: f64 = 720.0;
pub const DEFAULT_MAX_ELEVATION_DEG_PER_SEC: f64 = 360.0;
pub const DEFAULT_MAX_DISTANCE_M_PER_SEC: f64 = 50.0;
pub const MAX_EXPORT_SAMPLE_COUNT: usize = 65_536;

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;
const EPSILON_NORM: f64 = 1.0e-12;
const ANTIPODAL_DOT_THRESHOLD: f64 = -0.999_999;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyframeInterpolationMode {
    Step,
    Linear,
    SmoothStep,
    SphericalSlerp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrajectoryLoopMode {
    OneShot,
    Loop,
    PingPong,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalKeyframePose {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance_m: f64,
    pub spread: f64,
    pub gain_linear: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CartesianUnitVector {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrajectoryKeyframeSpec {
    pub tick: u64,
    pub pose: SphericalKeyframePose,
    pub mode: KeyframeInterpolationMode,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrajectoryConstraintBounds {
    pub min_elevation_deg: f64,
    pub max_elevation_deg: f64,
    pub min_distance_m: f64,
    pub max_distance_m: f64,
    pub max_azimuth_deg_per_sec: f64,
    pub max_elevation_deg_per_sec: f64,
    pub max_distance_m_per_sec: f64,
}

impl Default for TrajectoryConstraintBounds {
    fn default() -> Self {
        Self {
            min_elevation_deg: DEFAULT_MIN_ELEVATION_DEG,
            max_elevation_deg: DEFAULT_MAX_ELEVATION_DEG,
            min_distance_m: DEFAULT_MIN_DISTANCE_M,
            max_distance_m: DEFAULT_MAX_DISTANCE_M,
            max_azimuth_deg_per_sec: DEFAULT_MAX_AZIMUTH_DEG_PER_SEC,
            max_elevation_deg_per_sec: DEFAULT_MAX_ELEVATION_DEG_PER_SEC,
            max_distance_m_per_sec: DEFAULT_MAX_DISTANCE_M_PER_SEC,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClampedPoseResult {
    pub pose: SphericalKeyframePose,
    pub azimuth_wrapped: bool,
    pub elevation_clamped: bool,
    pub distance_clamped: bool,
    pub spread_clamped: bool,
    pub gain_clamped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SegmentRateMetrics {
    pub from_tick: u64,
    pub to_tick: u64,
    pub duration_sec: f64,
    pub azimuth_deg_per_sec: f64,
    pub elevation_deg_per_sec: f64,
    pub distance_m_per_sec: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClosureTolerance {
    pub max_azimuth_delta_deg: f64,
    pub max_elevation_delta_deg: f64,
    pub max_distance_delta_m: f64,
    pub max_spread_delta: f64,
    pub max_gain_delta: f64,
}

impl Default for ClosureTolerance {
    fn default() -> Self {
        Self {
            max_azimuth_delta_deg: 0.5,
            max_elevation_delta_deg: 0.5,
            max_distance_delta_m: 0.05,
            max_spread_delta: 0.02,
            max_gain_delta: 0.02,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClosureCheckReport {
    pub loop_mode: TrajectoryLoopMode,
    pub is_closed: bool,
    pub seam_azimuth_delta_deg: f64,
    pub seam_elevation_delta_deg: f64,
    pub seam_distance_delta_m: f64,
    pub seam_spread_delta: f64,
    pub seam_gain_delta: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrajectorySamplingRequest {
    pub start_tick: u64,
    pub end_tick: u64,
    pub step_ticks: u64,
    pub ticks_per_second: f64,
    pub loop_mode: TrajectoryLoopMode,
    pub clamp_to_bounds: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SampledTrajectoryPoint {
    pub index: usize,
    pub tick: u64,
    pub pose: SphericalKeyframePose,
    pub cartesian_x: f64,
    pub cartesian_y: f64,
    pub cartesian_z: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SampledTrajectoryExport {
    pub points: Vec<SampledTrajectoryPoint>,
    pub fingerprint_fnv1a64: u64,
    pub total_duration_ticks: u64,
    pub loop_mode: TrajectoryLoopMode,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SpatialTrajectoryError {
    EmptyKeyframes,
    NonFiniteValue {
        field: &'static str,
    },
    InvalidConstraintBounds {
        field: &'static str,
    },
    NonMonotonicTicks {
        prev_tick: u64,
        next_tick: u64,
    },
    DuplicateKeyframeTick {
        tick: u64,
    },
    InvalidTicksPerSecond {
        ticks_per_second: f64,
    },
    InvalidSamplingWindow {
        start_tick: u64,
        end_tick: u64,
        step_ticks: u64,
    },
    SampleBudgetExceeded {
        requested: usize,
        max_allowed: usize,
    },
    ElevationOutOfBounds {
        tick: u64,
        elevation_deg: f64,
        min_deg: f64,
        max_deg: f64,
    },
    DistanceOutOfBounds {
        tick: u64,
        distance_m: f64,
        min_m: f64,
        max_m: f64,
    },
    SpreadOutOfBounds {
        tick: u64,
        spread: f64,
    },
    GainOutOfBounds {
        tick: u64,
        gain_linear: f64,
    },
    AzimuthRateExceeded {
        from_tick: u64,
        to_tick: u64,
        rate_deg_per_sec: f64,
        limit_deg_per_sec: f64,
    },
    ElevationRateExceeded {
        from_tick: u64,
        to_tick: u64,
        rate_deg_per_sec: f64,
        limit_deg_per_sec: f64,
    },
    DistanceRateExceeded {
        from_tick: u64,
        to_tick: u64,
        rate_m_per_sec: f64,
        limit_m_per_sec: f64,
    },
    LoopClosureFailed {
        axis: &'static str,
        delta: f64,
        tolerance: f64,
    },
}

impl SpatialTrajectoryError {
    pub const fn message_zh(&self) -> &'static str {
        match self {
            Self::EmptyKeyframes => "空间轨迹关键帧列表不能为空",
            Self::NonFiniteValue { .. } => "空间轨迹参数包含非有限数值（NaN 或无穷大）",
            Self::InvalidConstraintBounds { .. } => "空间轨迹安全边界或速率上限配置非法",
            Self::NonMonotonicTicks { .. } => "空间轨迹关键帧时间戳必须严格递增",
            Self::DuplicateKeyframeTick { .. } => "空间轨迹存在重复的关键帧时间戳",
            Self::InvalidTicksPerSecond { .. } => "每秒 Tick 数必须为有限正数",
            Self::InvalidSamplingWindow { .. } => "轨迹采样时间窗口或步长非法",
            Self::SampleBudgetExceeded { .. } => "轨迹导出采样点数量超过上限预算",
            Self::ElevationOutOfBounds { .. } => "关键帧仰角超出安全边界范围",
            Self::DistanceOutOfBounds { .. } => "关键帧距离超出安全边界范围",
            Self::SpreadOutOfBounds { .. } => "关键帧扩散系数超出 [0.0, 1.0] 范围",
            Self::GainOutOfBounds { .. } => "关键帧线性增益超出 [0.0, 4.0] 范围",
            Self::AzimuthRateExceeded { .. } => "方位角变化速率超出安全限制",
            Self::ElevationRateExceeded { .. } => "仰角变化速率超出安全限制",
            Self::DistanceRateExceeded { .. } => "距离变化速率超出安全限制",
            Self::LoopClosureFailed { .. } => "循环轨迹首尾闭合误差超出容差阈值",
        }
    }
}

impl fmt::Display for SpatialTrajectoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

pub fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

pub fn normalize_azimuth_deg(azimuth_deg: f64) -> f64 {
    let mut wrapped = (azimuth_deg + 180.0).rem_euclid(360.0) - 180.0;
    if wrapped <= -180.0 {
        wrapped = 180.0;
    }
    normalize_zero(wrapped)
}

pub fn shortest_azimuth_delta_deg(from_deg: f64, to_deg: f64) -> f64 {
    let a = normalize_azimuth_deg(from_deg);
    let b = normalize_azimuth_deg(to_deg);
    let mut delta = b - a;
    if delta > 180.0 {
        delta -= 360.0;
    } else if delta < -180.0 {
        delta += 360.0;
    }
    normalize_zero(delta)
}

pub fn validate_finite(field: &'static str, value: f64) -> Result<f64, SpatialTrajectoryError> {
    if !value.is_finite() {
        return Err(SpatialTrajectoryError::NonFiniteValue { field });
    }
    Ok(normalize_zero(value))
}

pub fn validate_constraint_bounds(
    bounds: TrajectoryConstraintBounds,
) -> Result<(), SpatialTrajectoryError> {
    let min_el = validate_finite("bounds.min_elevation_deg", bounds.min_elevation_deg)?;
    let max_el = validate_finite("bounds.max_elevation_deg", bounds.max_elevation_deg)?;
    let min_dist = validate_finite("bounds.min_distance_m", bounds.min_distance_m)?;
    let max_dist = validate_finite("bounds.max_distance_m", bounds.max_distance_m)?;
    let max_az_rate = validate_finite(
        "bounds.max_azimuth_deg_per_sec",
        bounds.max_azimuth_deg_per_sec,
    )?;
    let max_el_rate = validate_finite(
        "bounds.max_elevation_deg_per_sec",
        bounds.max_elevation_deg_per_sec,
    )?;
    let max_dist_rate = validate_finite(
        "bounds.max_distance_m_per_sec",
        bounds.max_distance_m_per_sec,
    )?;

    if min_el < DEFAULT_MIN_ELEVATION_DEG || max_el > DEFAULT_MAX_ELEVATION_DEG || min_el > max_el {
        return Err(SpatialTrajectoryError::InvalidConstraintBounds {
            field: "elevation_bounds",
        });
    }
    if min_dist <= 0.0 || min_dist > max_dist {
        return Err(SpatialTrajectoryError::InvalidConstraintBounds {
            field: "distance_bounds",
        });
    }
    if max_az_rate <= 0.0 || max_el_rate <= 0.0 || max_dist_rate <= 0.0 {
        return Err(SpatialTrajectoryError::InvalidConstraintBounds {
            field: "rate_limits",
        });
    }
    Ok(())
}

pub fn validate_closure_tolerance(
    tolerance: ClosureTolerance,
) -> Result<(), SpatialTrajectoryError> {
    let az = validate_finite(
        "tolerance.max_azimuth_delta_deg",
        tolerance.max_azimuth_delta_deg,
    )?;
    let el = validate_finite(
        "tolerance.max_elevation_delta_deg",
        tolerance.max_elevation_delta_deg,
    )?;
    let dist = validate_finite(
        "tolerance.max_distance_delta_m",
        tolerance.max_distance_delta_m,
    )?;
    let spread = validate_finite("tolerance.max_spread_delta", tolerance.max_spread_delta)?;
    let gain = validate_finite("tolerance.max_gain_delta", tolerance.max_gain_delta)?;
    if az < 0.0 || el < 0.0 || dist < 0.0 || spread < 0.0 || gain < 0.0 {
        return Err(SpatialTrajectoryError::InvalidConstraintBounds {
            field: "closure_tolerance",
        });
    }
    Ok(())
}

pub fn validate_pose_finite(pose: SphericalKeyframePose) -> Result<(), SpatialTrajectoryError> {
    let _ = validate_finite("pose.azimuth_deg", pose.azimuth_deg)?;
    let _ = validate_finite("pose.elevation_deg", pose.elevation_deg)?;
    let _ = validate_finite("pose.distance_m", pose.distance_m)?;
    let _ = validate_finite("pose.spread", pose.spread)?;
    let _ = validate_finite("pose.gain_linear", pose.gain_linear)?;
    Ok(())
}

pub fn clamp_pose_to_bounds(
    pose: SphericalKeyframePose,
    bounds: TrajectoryConstraintBounds,
) -> Result<ClampedPoseResult, SpatialTrajectoryError> {
    validate_constraint_bounds(bounds)?;
    validate_pose_finite(pose)?;

    let wrapped_az = normalize_azimuth_deg(pose.azimuth_deg);
    let clamped_el = normalize_zero(
        pose.elevation_deg
            .clamp(bounds.min_elevation_deg, bounds.max_elevation_deg),
    );
    let clamped_dist = normalize_zero(
        pose.distance_m
            .clamp(bounds.min_distance_m, bounds.max_distance_m),
    );
    let clamped_spread = normalize_zero(pose.spread.clamp(DEFAULT_MIN_SPREAD, DEFAULT_MAX_SPREAD));
    let clamped_gain = normalize_zero(
        pose.gain_linear
            .clamp(DEFAULT_MIN_GAIN_LINEAR, DEFAULT_MAX_GAIN_LINEAR),
    );

    Ok(ClampedPoseResult {
        pose: SphericalKeyframePose {
            azimuth_deg: wrapped_az,
            elevation_deg: clamped_el,
            distance_m: clamped_dist,
            spread: clamped_spread,
            gain_linear: clamped_gain,
        },
        azimuth_wrapped: (wrapped_az - normalize_zero(pose.azimuth_deg)).abs() > 0.0,
        elevation_clamped: (clamped_el - normalize_zero(pose.elevation_deg)).abs() > 0.0,
        distance_clamped: (clamped_dist - normalize_zero(pose.distance_m)).abs() > 0.0,
        spread_clamped: (clamped_spread - normalize_zero(pose.spread)).abs() > 0.0,
        gain_clamped: (clamped_gain - normalize_zero(pose.gain_linear)).abs() > 0.0,
    })
}

pub fn spherical_to_unit_vector(azimuth_deg: f64, elevation_deg: f64) -> CartesianUnitVector {
    let az_rad = normalize_azimuth_deg(azimuth_deg).to_radians();
    let el_rad = elevation_deg
        .clamp(DEFAULT_MIN_ELEVATION_DEG, DEFAULT_MAX_ELEVATION_DEG)
        .to_radians();
    let cos_el = el_rad.cos();
    CartesianUnitVector {
        x: normalize_zero(cos_el * az_rad.sin()),
        y: normalize_zero(cos_el * az_rad.cos()),
        z: normalize_zero(el_rad.sin()),
    }
}

pub fn unit_vector_to_spherical_deg(vec: CartesianUnitVector, fallback_az_deg: f64) -> (f64, f64) {
    let len = (vec.x * vec.x + vec.y * vec.y + vec.z * vec.z).sqrt();
    if len <= EPSILON_NORM {
        return (normalize_azimuth_deg(fallback_az_deg), 0.0);
    }
    let nx = vec.x / len;
    let ny = vec.y / len;
    let nz = (vec.z / len).clamp(-1.0, 1.0);
    let el_deg = normalize_zero(nz.asin().to_degrees());
    let horiz = (nx * nx + ny * ny).sqrt();
    let az_deg = if horiz <= EPSILON_NORM {
        normalize_azimuth_deg(fallback_az_deg)
    } else {
        normalize_azimuth_deg(nx.atan2(ny).to_degrees())
    };
    (az_deg, el_deg)
}

pub fn interpolate_pose(
    from: SphericalKeyframePose,
    to: SphericalKeyframePose,
    t_raw: f64,
    mode: KeyframeInterpolationMode,
) -> Result<SphericalKeyframePose, SpatialTrajectoryError> {
    validate_pose_finite(from)?;
    validate_pose_finite(to)?;
    let t_in = validate_finite("interpolation.t", t_raw)?;
    let t = t_in.clamp(0.0, 1.0);

    if t <= 0.0 || matches!(mode, KeyframeInterpolationMode::Step) {
        return Ok(SphericalKeyframePose {
            azimuth_deg: normalize_azimuth_deg(from.azimuth_deg),
            elevation_deg: normalize_zero(from.elevation_deg),
            distance_m: normalize_zero(from.distance_m),
            spread: normalize_zero(from.spread),
            gain_linear: normalize_zero(from.gain_linear),
        });
    }
    if t >= 1.0 {
        return Ok(SphericalKeyframePose {
            azimuth_deg: normalize_azimuth_deg(to.azimuth_deg),
            elevation_deg: normalize_zero(to.elevation_deg),
            distance_m: normalize_zero(to.distance_m),
            spread: normalize_zero(to.spread),
            gain_linear: normalize_zero(to.gain_linear),
        });
    }

    let u = match mode {
        KeyframeInterpolationMode::Step => 0.0,
        KeyframeInterpolationMode::Linear | KeyframeInterpolationMode::SphericalSlerp => t,
        KeyframeInterpolationMode::SmoothStep => t * t * (3.0 - 2.0 * t),
    };

    let (azimuth_deg, elevation_deg) = match mode {
        KeyframeInterpolationMode::SphericalSlerp => {
            let v0 = spherical_to_unit_vector(from.azimuth_deg, from.elevation_deg);
            let v1 = spherical_to_unit_vector(to.azimuth_deg, to.elevation_deg);
            let dot = (v0.x * v1.x + v0.y * v1.y + v0.z * v1.z).clamp(-1.0, 1.0);
            if dot >= 1.0 - EPSILON_NORM {
                let az_delta = shortest_azimuth_delta_deg(from.azimuth_deg, to.azimuth_deg);
                (
                    normalize_azimuth_deg(from.azimuth_deg + az_delta * u),
                    normalize_zero(
                        from.elevation_deg + (to.elevation_deg - from.elevation_deg) * u,
                    ),
                )
            } else if dot <= ANTIPODAL_DOT_THRESHOLD {
                let az_delta = shortest_azimuth_delta_deg(from.azimuth_deg, to.azimuth_deg);
                (
                    normalize_azimuth_deg(from.azimuth_deg + az_delta * u),
                    normalize_zero(
                        from.elevation_deg + (to.elevation_deg - from.elevation_deg) * u,
                    ),
                )
            } else {
                let theta = dot.acos();
                let sin_theta = theta.sin();
                let w0 = ((1.0 - u) * theta).sin() / sin_theta;
                let w1 = (u * theta).sin() / sin_theta;
                let interp = CartesianUnitVector {
                    x: w0 * v0.x + w1 * v1.x,
                    y: w0 * v0.y + w1 * v1.y,
                    z: w0 * v0.z + w1 * v1.z,
                };
                let fallback_az = normalize_azimuth_deg(
                    from.azimuth_deg
                        + shortest_azimuth_delta_deg(from.azimuth_deg, to.azimuth_deg) * u,
                );
                unit_vector_to_spherical_deg(interp, fallback_az)
            }
        }
        KeyframeInterpolationMode::Step
        | KeyframeInterpolationMode::Linear
        | KeyframeInterpolationMode::SmoothStep => {
            let az_delta = shortest_azimuth_delta_deg(from.azimuth_deg, to.azimuth_deg);
            (
                normalize_azimuth_deg(from.azimuth_deg + az_delta * u),
                normalize_zero(from.elevation_deg + (to.elevation_deg - from.elevation_deg) * u),
            )
        }
    };

    Ok(SphericalKeyframePose {
        azimuth_deg,
        elevation_deg,
        distance_m: normalize_zero(from.distance_m + (to.distance_m - from.distance_m) * u),
        spread: normalize_zero(from.spread + (to.spread - from.spread) * u),
        gain_linear: normalize_zero(from.gain_linear + (to.gain_linear - from.gain_linear) * u),
    })
}

pub fn check_segment_rate_limits(
    prev: TrajectoryKeyframeSpec,
    next: TrajectoryKeyframeSpec,
    ticks_per_second: f64,
    bounds: TrajectoryConstraintBounds,
) -> Result<SegmentRateMetrics, SpatialTrajectoryError> {
    validate_constraint_bounds(bounds)?;
    let tps = validate_finite("ticks_per_second", ticks_per_second)?;
    if tps <= 0.0 {
        return Err(SpatialTrajectoryError::InvalidTicksPerSecond { ticks_per_second });
    }
    if next.tick == prev.tick {
        return Err(SpatialTrajectoryError::DuplicateKeyframeTick { tick: next.tick });
    }
    if next.tick < prev.tick {
        return Err(SpatialTrajectoryError::NonMonotonicTicks {
            prev_tick: prev.tick,
            next_tick: next.tick,
        });
    }
    validate_pose_finite(prev.pose)?;
    validate_pose_finite(next.pose)?;

    let duration_sec = (next.tick - prev.tick) as f64 / tps;
    let az_delta = shortest_azimuth_delta_deg(prev.pose.azimuth_deg, next.pose.azimuth_deg).abs();
    let el_delta = (next.pose.elevation_deg - prev.pose.elevation_deg).abs();
    let dist_delta = (next.pose.distance_m - prev.pose.distance_m).abs();

    let az_rate = normalize_zero(az_delta / duration_sec);
    let el_rate = normalize_zero(el_delta / duration_sec);
    let dist_rate = normalize_zero(dist_delta / duration_sec);

    if az_rate > bounds.max_azimuth_deg_per_sec {
        return Err(SpatialTrajectoryError::AzimuthRateExceeded {
            from_tick: prev.tick,
            to_tick: next.tick,
            rate_deg_per_sec: az_rate,
            limit_deg_per_sec: bounds.max_azimuth_deg_per_sec,
        });
    }
    if el_rate > bounds.max_elevation_deg_per_sec {
        return Err(SpatialTrajectoryError::ElevationRateExceeded {
            from_tick: prev.tick,
            to_tick: next.tick,
            rate_deg_per_sec: el_rate,
            limit_deg_per_sec: bounds.max_elevation_deg_per_sec,
        });
    }
    if dist_rate > bounds.max_distance_m_per_sec {
        return Err(SpatialTrajectoryError::DistanceRateExceeded {
            from_tick: prev.tick,
            to_tick: next.tick,
            rate_m_per_sec: dist_rate,
            limit_m_per_sec: bounds.max_distance_m_per_sec,
        });
    }

    Ok(SegmentRateMetrics {
        from_tick: prev.tick,
        to_tick: next.tick,
        duration_sec,
        azimuth_deg_per_sec: az_rate,
        elevation_deg_per_sec: el_rate,
        distance_m_per_sec: dist_rate,
    })
}

pub fn validate_keyframes_strict(
    keyframes: &[TrajectoryKeyframeSpec],
    ticks_per_second: f64,
    bounds: TrajectoryConstraintBounds,
) -> Result<(), SpatialTrajectoryError> {
    if keyframes.is_empty() {
        return Err(SpatialTrajectoryError::EmptyKeyframes);
    }
    validate_constraint_bounds(bounds)?;
    let tps = validate_finite("ticks_per_second", ticks_per_second)?;
    if tps <= 0.0 {
        return Err(SpatialTrajectoryError::InvalidTicksPerSecond { ticks_per_second });
    }

    for (idx, kf) in keyframes.iter().enumerate() {
        validate_pose_finite(kf.pose)?;
        if kf.pose.elevation_deg < bounds.min_elevation_deg
            || kf.pose.elevation_deg > bounds.max_elevation_deg
        {
            return Err(SpatialTrajectoryError::ElevationOutOfBounds {
                tick: kf.tick,
                elevation_deg: kf.pose.elevation_deg,
                min_deg: bounds.min_elevation_deg,
                max_deg: bounds.max_elevation_deg,
            });
        }
        if kf.pose.distance_m < bounds.min_distance_m || kf.pose.distance_m > bounds.max_distance_m
        {
            return Err(SpatialTrajectoryError::DistanceOutOfBounds {
                tick: kf.tick,
                distance_m: kf.pose.distance_m,
                min_m: bounds.min_distance_m,
                max_m: bounds.max_distance_m,
            });
        }
        if kf.pose.spread < DEFAULT_MIN_SPREAD || kf.pose.spread > DEFAULT_MAX_SPREAD {
            return Err(SpatialTrajectoryError::SpreadOutOfBounds {
                tick: kf.tick,
                spread: kf.pose.spread,
            });
        }
        if kf.pose.gain_linear < DEFAULT_MIN_GAIN_LINEAR
            || kf.pose.gain_linear > DEFAULT_MAX_GAIN_LINEAR
        {
            return Err(SpatialTrajectoryError::GainOutOfBounds {
                tick: kf.tick,
                gain_linear: kf.pose.gain_linear,
            });
        }
        if idx > 0 {
            let prev = keyframes[idx - 1];
            let _ = check_segment_rate_limits(prev, *kf, tps, bounds)?;
        }
    }
    Ok(())
}

pub fn validate_trajectory_closure(
    keyframes: &[TrajectoryKeyframeSpec],
    loop_mode: TrajectoryLoopMode,
    tolerance: ClosureTolerance,
    ticks_per_second: f64,
    bounds: TrajectoryConstraintBounds,
) -> Result<ClosureCheckReport, SpatialTrajectoryError> {
    validate_closure_tolerance(tolerance)?;
    validate_keyframes_strict(keyframes, ticks_per_second, bounds)?;

    let (Some(first), Some(last)) = (keyframes.first(), keyframes.last()) else {
        return Err(SpatialTrajectoryError::EmptyKeyframes);
    };

    let az_delta = shortest_azimuth_delta_deg(last.pose.azimuth_deg, first.pose.azimuth_deg).abs();
    let el_delta = (first.pose.elevation_deg - last.pose.elevation_deg).abs();
    let dist_delta = (first.pose.distance_m - last.pose.distance_m).abs();
    let spread_delta = (first.pose.spread - last.pose.spread).abs();
    let gain_delta = (first.pose.gain_linear - last.pose.gain_linear).abs();

    match loop_mode {
        TrajectoryLoopMode::OneShot => Ok(ClosureCheckReport {
            loop_mode,
            is_closed: true,
            seam_azimuth_delta_deg: normalize_zero(az_delta),
            seam_elevation_delta_deg: normalize_zero(el_delta),
            seam_distance_delta_m: normalize_zero(dist_delta),
            seam_spread_delta: normalize_zero(spread_delta),
            seam_gain_delta: normalize_zero(gain_delta),
        }),
        TrajectoryLoopMode::PingPong => Ok(ClosureCheckReport {
            loop_mode,
            is_closed: true,
            seam_azimuth_delta_deg: 0.0,
            seam_elevation_delta_deg: 0.0,
            seam_distance_delta_m: 0.0,
            seam_spread_delta: 0.0,
            seam_gain_delta: 0.0,
        }),
        TrajectoryLoopMode::Loop => {
            if az_delta > tolerance.max_azimuth_delta_deg {
                return Err(SpatialTrajectoryError::LoopClosureFailed {
                    axis: "azimuth_deg",
                    delta: az_delta,
                    tolerance: tolerance.max_azimuth_delta_deg,
                });
            }
            if el_delta > tolerance.max_elevation_delta_deg {
                return Err(SpatialTrajectoryError::LoopClosureFailed {
                    axis: "elevation_deg",
                    delta: el_delta,
                    tolerance: tolerance.max_elevation_delta_deg,
                });
            }
            if dist_delta > tolerance.max_distance_delta_m {
                return Err(SpatialTrajectoryError::LoopClosureFailed {
                    axis: "distance_m",
                    delta: dist_delta,
                    tolerance: tolerance.max_distance_delta_m,
                });
            }
            if spread_delta > tolerance.max_spread_delta {
                return Err(SpatialTrajectoryError::LoopClosureFailed {
                    axis: "spread",
                    delta: spread_delta,
                    tolerance: tolerance.max_spread_delta,
                });
            }
            if gain_delta > tolerance.max_gain_delta {
                return Err(SpatialTrajectoryError::LoopClosureFailed {
                    axis: "gain_linear",
                    delta: gain_delta,
                    tolerance: tolerance.max_gain_delta,
                });
            }
            Ok(ClosureCheckReport {
                loop_mode,
                is_closed: true,
                seam_azimuth_delta_deg: normalize_zero(az_delta),
                seam_elevation_delta_deg: normalize_zero(el_delta),
                seam_distance_delta_m: normalize_zero(dist_delta),
                seam_spread_delta: normalize_zero(spread_delta),
                seam_gain_delta: normalize_zero(gain_delta),
            })
        }
    }
}

fn map_tick_for_loop(
    tick: u64,
    first_tick: u64,
    last_tick: u64,
    loop_mode: TrajectoryLoopMode,
) -> u64 {
    if last_tick <= first_tick {
        return first_tick;
    }
    match loop_mode {
        TrajectoryLoopMode::OneShot => tick.clamp(first_tick, last_tick),
        TrajectoryLoopMode::Loop => {
            let span = last_tick - first_tick;
            if tick < first_tick {
                first_tick
            } else {
                let offset = (tick - first_tick) % span;
                if tick > first_tick && offset == 0 {
                    last_tick
                } else {
                    first_tick + offset
                }
            }
        }
        TrajectoryLoopMode::PingPong => {
            let span = last_tick - first_tick;
            if tick < first_tick {
                return first_tick;
            }
            let double_span = span.saturating_mul(2);
            if double_span == 0 {
                return first_tick;
            }
            let phase = (tick - first_tick) % double_span;
            if phase <= span {
                first_tick + phase
            } else {
                last_tick - (phase - span)
            }
        }
    }
}

pub fn evaluate_trajectory_at_tick(
    keyframes: &[TrajectoryKeyframeSpec],
    tick: u64,
    loop_mode: TrajectoryLoopMode,
) -> Result<SphericalKeyframePose, SpatialTrajectoryError> {
    let (Some(first), Some(last)) = (keyframes.first(), keyframes.last()) else {
        return Err(SpatialTrajectoryError::EmptyKeyframes);
    };
    for idx in 1..keyframes.len() {
        let prev = keyframes[idx - 1].tick;
        let curr = keyframes[idx].tick;
        if curr == prev {
            return Err(SpatialTrajectoryError::DuplicateKeyframeTick { tick: curr });
        }
        if curr < prev {
            return Err(SpatialTrajectoryError::NonMonotonicTicks {
                prev_tick: prev,
                next_tick: curr,
            });
        }
    }

    let mapped_tick = map_tick_for_loop(tick, first.tick, last.tick, loop_mode);
    if mapped_tick <= first.tick {
        return Ok(SphericalKeyframePose {
            azimuth_deg: normalize_azimuth_deg(first.pose.azimuth_deg),
            elevation_deg: normalize_zero(first.pose.elevation_deg),
            distance_m: normalize_zero(first.pose.distance_m),
            spread: normalize_zero(first.pose.spread),
            gain_linear: normalize_zero(first.pose.gain_linear),
        });
    }
    if mapped_tick >= last.tick {
        return Ok(SphericalKeyframePose {
            azimuth_deg: normalize_azimuth_deg(last.pose.azimuth_deg),
            elevation_deg: normalize_zero(last.pose.elevation_deg),
            distance_m: normalize_zero(last.pose.distance_m),
            spread: normalize_zero(last.pose.spread),
            gain_linear: normalize_zero(last.pose.gain_linear),
        });
    }

    let next_idx = keyframes.partition_point(|kf| kf.tick < mapped_tick);
    if let Some(exact) = keyframes.get(next_idx)
        && exact.tick == mapped_tick
    {
        return Ok(SphericalKeyframePose {
            azimuth_deg: normalize_azimuth_deg(exact.pose.azimuth_deg),
            elevation_deg: normalize_zero(exact.pose.elevation_deg),
            distance_m: normalize_zero(exact.pose.distance_m),
            spread: normalize_zero(exact.pose.spread),
            gain_linear: normalize_zero(exact.pose.gain_linear),
        });
    }
    let prev = keyframes[next_idx - 1];
    let next = keyframes[next_idx];
    let span = (next.tick - prev.tick) as f64;
    let t = (mapped_tick - prev.tick) as f64 / span;
    interpolate_pose(prev.pose, next.pose, t, prev.mode)
}

fn fnv1a_64_feed_bytes(state: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *state ^= u64::from(byte);
        *state = state.wrapping_mul(FNV1A_64_PRIME);
    }
}

fn fnv1a_64_feed_f64(state: &mut u64, value: f64) {
    let canonical = normalize_zero(value);
    fnv1a_64_feed_bytes(state, &canonical.to_le_bytes());
}

pub fn compute_trajectory_fingerprint(
    points: &[SampledTrajectoryPoint],
    loop_mode: TrajectoryLoopMode,
    ticks_per_second: f64,
) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    let mode_tag: u8 = match loop_mode {
        TrajectoryLoopMode::OneShot => 1,
        TrajectoryLoopMode::Loop => 2,
        TrajectoryLoopMode::PingPong => 3,
    };
    fnv1a_64_feed_bytes(&mut hash, &[mode_tag]);
    fnv1a_64_feed_f64(&mut hash, ticks_per_second);
    fnv1a_64_feed_bytes(&mut hash, &(points.len() as u64).to_le_bytes());
    for pt in points {
        fnv1a_64_feed_bytes(&mut hash, &(pt.index as u64).to_le_bytes());
        fnv1a_64_feed_bytes(&mut hash, &pt.tick.to_le_bytes());
        fnv1a_64_feed_f64(&mut hash, pt.pose.azimuth_deg);
        fnv1a_64_feed_f64(&mut hash, pt.pose.elevation_deg);
        fnv1a_64_feed_f64(&mut hash, pt.pose.distance_m);
        fnv1a_64_feed_f64(&mut hash, pt.pose.spread);
        fnv1a_64_feed_f64(&mut hash, pt.pose.gain_linear);
        fnv1a_64_feed_f64(&mut hash, pt.cartesian_x);
        fnv1a_64_feed_f64(&mut hash, pt.cartesian_y);
        fnv1a_64_feed_f64(&mut hash, pt.cartesian_z);
    }
    hash
}

pub fn export_sampled_trajectory(
    keyframes: &[TrajectoryKeyframeSpec],
    request: TrajectorySamplingRequest,
    bounds: TrajectoryConstraintBounds,
) -> Result<SampledTrajectoryExport, SpatialTrajectoryError> {
    if keyframes.is_empty() {
        return Err(SpatialTrajectoryError::EmptyKeyframes);
    }
    validate_constraint_bounds(bounds)?;
    let tps = validate_finite("request.ticks_per_second", request.ticks_per_second)?;
    if tps <= 0.0 {
        return Err(SpatialTrajectoryError::InvalidTicksPerSecond {
            ticks_per_second: request.ticks_per_second,
        });
    }
    if request.step_ticks == 0 || request.end_tick < request.start_tick {
        return Err(SpatialTrajectoryError::InvalidSamplingWindow {
            start_tick: request.start_tick,
            end_tick: request.end_tick,
            step_ticks: request.step_ticks,
        });
    }

    let total_duration_ticks = request.end_tick - request.start_tick;
    let estimated_steps = (total_duration_ticks / request.step_ticks).saturating_add(1);
    let includes_tail = !total_duration_ticks.is_multiple_of(request.step_ticks);
    let requested_u64 = if includes_tail {
        estimated_steps.saturating_add(1)
    } else {
        estimated_steps
    };
    let requested = match usize::try_from(requested_u64) {
        Ok(value) => value,
        Err(_) => usize::MAX,
    };
    if requested > MAX_EXPORT_SAMPLE_COUNT {
        return Err(SpatialTrajectoryError::SampleBudgetExceeded {
            requested,
            max_allowed: MAX_EXPORT_SAMPLE_COUNT,
        });
    }

    let mut points = Vec::with_capacity(requested);
    let mut tick = request.start_tick;
    let mut index = 0usize;
    loop {
        let raw_pose = evaluate_trajectory_at_tick(keyframes, tick, request.loop_mode)?;
        let pose = if request.clamp_to_bounds {
            clamp_pose_to_bounds(raw_pose, bounds)?.pose
        } else {
            raw_pose
        };
        let unit = spherical_to_unit_vector(pose.azimuth_deg, pose.elevation_deg);
        points.push(SampledTrajectoryPoint {
            index,
            tick,
            pose,
            cartesian_x: normalize_zero(unit.x * pose.distance_m),
            cartesian_y: normalize_zero(unit.y * pose.distance_m),
            cartesian_z: normalize_zero(unit.z * pose.distance_m),
        });
        if tick == request.end_tick {
            break;
        }
        let next_tick = tick.saturating_add(request.step_ticks);
        tick = if next_tick >= request.end_tick {
            request.end_tick
        } else {
            next_tick
        };
        index += 1;
    }

    let fingerprint_fnv1a64 = compute_trajectory_fingerprint(&points, request.loop_mode, tps);
    Ok(SampledTrajectoryExport {
        points,
        fingerprint_fnv1a64,
        total_duration_ticks,
        loop_mode: request.loop_mode,
    })
}

#[cfg(test)]
mod tests;
