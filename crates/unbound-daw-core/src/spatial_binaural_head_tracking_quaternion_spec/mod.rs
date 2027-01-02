use core::f64::consts::PI;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const SPEC_VERSION: &str = "spatial-w99-v1";
const NORM_EPSILON: f64 = 1e-12;
const SLERP_DOT_LINEAR_THRESHOLD: f64 = 0.999_5;
const DENORMAL_FLUSH_THRESHOLD: f64 = 1e-20;
const POLAR_HORIZONTAL_EPSILON: f64 = 1e-9;
const DEFAULT_HEAD_RADIUS_M: f64 = 0.0875;
const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
const MAX_TRACKED_SOURCES: usize = 128;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

type HtResult<T> = Result<T, HeadTrackingError>;

pub fn spec_version() -> &'static str {
    SPEC_VERSION
}
pub fn max_tracked_sources() -> usize {
    MAX_TRACKED_SOURCES
}

#[derive(Debug, Clone, PartialEq)]
pub enum HeadTrackingError {
    NonFiniteInput(&'static str),
    ZeroNormQuaternion(f64),
    ParameterOutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    NonMonotonicTimestamp {
        previous_us: u64,
        current_us: u64,
    },
    SourceLimitExceeded {
        current: usize,
        max_allowed: usize,
    },
    SourceNotFound(u32),
    DuplicateSourceId(u32),
    InvalidItdDelayBudget {
        delay_samples: f64,
        max_samples: f64,
    },
    InvalidLagrangeOrder(u8),
    EmptyBatchInput,
}
impl HeadTrackingError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NonFiniteInput(_) => "HT_NON_FINITE_INPUT",
            Self::ZeroNormQuaternion(_) => "HT_ZERO_NORM_QUATERNION",
            Self::ParameterOutOfRange { .. } => "HT_PARAMETER_OUT_OF_RANGE",
            Self::NonMonotonicTimestamp { .. } => "HT_NON_MONOTONIC_TIMESTAMP",
            Self::SourceLimitExceeded { .. } => "HT_SOURCE_LIMIT_EXCEEDED",
            Self::SourceNotFound(_) => "HT_SOURCE_NOT_FOUND",
            Self::DuplicateSourceId(_) => "HT_DUPLICATE_SOURCE_ID",
            Self::InvalidItdDelayBudget { .. } => "HT_INVALID_ITD_DELAY_BUDGET",
            Self::InvalidLagrangeOrder(_) => "HT_INVALID_LAGRANGE_ORDER",
            Self::EmptyBatchInput => "HT_EMPTY_BATCH_INPUT",
        }
    }
    pub fn message_zh(&self) -> String {
        match self {
            Self::NonFiniteInput(f) => format!("参数 {} 包含非法非有限数值（NaN 或无穷大）", f),
            Self::ZeroNormQuaternion(n) => {
                format!("四元数范数过小（{:.3e}），无法执行单位归一化", n)
            }
            Self::ParameterOutOfRange {
                field: f,
                value: v,
                min: lo,
                max: hi,
            } => {
                format!("参数 {f} 数值 {v:.6} 超出允许范围 [{lo:.6}, {hi:.6}]")
            }
            Self::NonMonotonicTimestamp {
                previous_us: p,
                current_us: c,
            } => {
                format!("传感器时间戳倒退：当前 {c} 微秒早于上一帧 {p} 微秒")
            }
            Self::SourceLimitExceeded {
                current: c,
                max_allowed: m,
            } => {
                format!("声源总数 {c} 超过上限 {m}，无法继续注册")
            }
            Self::SourceNotFound(id) => format!("未找到编号为 {id} 的空间声源"),
            Self::DuplicateSourceId(id) => format!("声源编号 {id} 已存在，禁止重复注册"),
            Self::InvalidItdDelayBudget {
                delay_samples: d,
                max_samples: m,
            } => {
                format!("耳间时间差延迟 {d:.4} 采样点超出最大缓冲预算 {m:.4} 采样点")
            }
            Self::InvalidLagrangeOrder(o) => {
                format!("拉格朗日插值阶数 {} 不受支持，仅支持 1、3 或 4 阶", o)
            }
            Self::EmptyBatchInput => "批量声源重投影输入为空，至少需要一个声源".to_string(),
        }
    }
}
impl fmt::Display for HeadTrackingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code(), self.message_zh())
    }
}
impl Error for HeadTrackingError {}

pub fn sanitize_f64(v: f64) -> f64 {
    if !v.is_finite() || v.abs() < DENORMAL_FLUSH_THRESHOLD || v == 0.0 {
        0.0
    } else {
        v
    }
}
fn require_finite(v: f64, field: &'static str) -> HtResult<f64> {
    if !v.is_finite() {
        return Err(HeadTrackingError::NonFiniteInput(field));
    }
    Ok(sanitize_f64(v))
}
fn oor(field: &'static str, value: f64, min: f64, max: f64) -> HeadTrackingError {
    HeadTrackingError::ParameterOutOfRange {
        field,
        value,
        min,
        max,
    }
}
fn check_range(v: f64, min: f64, max: f64, field: &'static str) -> HtResult<f64> {
    let clean = require_finite(v, field)?;
    if clean < min || clean > max {
        return Err(oor(field, clean, min, max));
    }
    Ok(clean)
}
fn non_mono(previous_us: u64, current_us: u64) -> HeadTrackingError {
    HeadTrackingError::NonMonotonicTimestamp {
        previous_us,
        current_us,
    }
}
fn v3(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3 { x, y, z }
}
fn q4(w: f64, x: f64, y: f64, z: f64) -> UnitQuaternion {
    UnitQuaternion { w, x, y, z }
}
fn q_or_id(w: f64, x: f64, y: f64, z: f64) -> UnitQuaternion {
    match UnitQuaternion::from_raw(w, x, y, z) {
        Ok(q) => q,
        Err(_) => UnitQuaternion::identity(),
    }
}
fn lateral_sin(az_deg: f64, el_deg: f64) -> f64 {
    (wrap_azimuth_deg(az_deg).to_radians().sin() * clamp_elevation_deg(el_deg).to_radians().cos())
        .clamp(-1.0, 1.0)
}
pub fn wrap_azimuth_deg(deg: f64) -> f64 {
    if !deg.is_finite() {
        return 0.0;
    }
    let mut w = (deg + 180.0).rem_euclid(360.0) - 180.0;
    if w <= -180.0 {
        w += 360.0;
    }
    sanitize_f64(w)
}
pub fn clamp_elevation_deg(deg: f64) -> f64 {
    if !deg.is_finite() {
        0.0
    } else {
        sanitize_f64(deg.clamp(-90.0, 90.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}
impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> HtResult<Self> {
        Ok(Self {
            x: require_finite(x, "vec3.x")?,
            y: require_finite(y, "vec3.y")?,
            z: require_finite(z, "vec3.z")?,
        })
    }
    pub fn forward() -> Self {
        v3(0.0, 1.0, 0.0)
    }
    pub fn right() -> Self {
        v3(1.0, 0.0, 0.0)
    }
    pub fn up() -> Self {
        v3(0.0, 0.0, 1.0)
    }
    pub fn norm(self) -> f64 {
        sanitize_f64((self.x * self.x + self.y * self.y + self.z * self.z).sqrt())
    }
    pub fn dot(self, r: Self) -> f64 {
        sanitize_f64(self.x * r.x + self.y * r.y + self.z * r.z)
    }
    pub fn cross(self, r: Self) -> Self {
        v3(
            sanitize_f64(self.y * r.z - self.z * r.y),
            sanitize_f64(self.z * r.x - self.x * r.z),
            sanitize_f64(self.x * r.y - self.y * r.x),
        )
    }
    pub fn normalize(self) -> HtResult<Self> {
        let n = self.norm();
        if n <= NORM_EPSILON {
            return Err(oor("vec3.norm", n, NORM_EPSILON, f64::MAX));
        }
        Ok(v3(
            sanitize_f64(self.x / n),
            sanitize_f64(self.y / n),
            sanitize_f64(self.z / n),
        ))
    }
    pub fn to_spherical(self) -> HtResult<(f64, f64, f64, bool)> {
        let (x, y, z) = (
            require_finite(self.x, "vec3.x")?,
            require_finite(self.y, "vec3.y")?,
            require_finite(self.z, "vec3.z")?,
        );
        let dist = sanitize_f64((x * x + y * y + z * z).sqrt());
        if dist <= NORM_EPSILON {
            return Ok((0.0, 0.0, 0.0, false));
        }
        let horiz = (x * x + y * y).sqrt();
        let el = clamp_elevation_deg((z / dist).clamp(-1.0, 1.0).asin().to_degrees());
        let (az, polar) = if horiz <= POLAR_HORIZONTAL_EPSILON * dist {
            (0.0, true)
        } else {
            (wrap_azimuth_deg(x.atan2(y).to_degrees()), false)
        };
        Ok((az, el, dist, polar))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EulerAnglesDeg {
    pub yaw_deg: f64,
    pub pitch_deg: f64,
    pub roll_deg: f64,
}
impl EulerAnglesDeg {
    pub fn new(yaw_deg: f64, pitch_deg: f64, roll_deg: f64) -> HtResult<Self> {
        Ok(Self {
            yaw_deg: wrap_azimuth_deg(require_finite(yaw_deg, "euler.yaw")?),
            pitch_deg: clamp_elevation_deg(check_range(pitch_deg, -90.0, 90.0, "euler.pitch")?),
            roll_deg: wrap_azimuth_deg(require_finite(roll_deg, "euler.roll")?),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnitQuaternion {
    w: f64,
    x: f64,
    y: f64,
    z: f64,
}
impl UnitQuaternion {
    pub fn identity() -> Self {
        q4(1.0, 0.0, 0.0, 0.0)
    }
    pub fn from_raw(w: f64, x: f64, y: f64, z: f64) -> HtResult<Self> {
        let (w, x) = (require_finite(w, "q.w")?, require_finite(x, "q.x")?);
        let (y, z) = (require_finite(y, "q.y")?, require_finite(z, "q.z")?);
        let n = (w * w + x * x + y * y + z * z).sqrt();
        if !n.is_finite() || n <= NORM_EPSILON {
            return Err(HeadTrackingError::ZeroNormQuaternion(n));
        }
        let s = if w < 0.0 { -1.0 / n } else { 1.0 / n };
        Ok(q4(
            sanitize_f64(w * s),
            sanitize_f64(x * s),
            sanitize_f64(y * s),
            sanitize_f64(z * s),
        ))
    }
    pub fn components(self) -> [f64; 4] {
        [self.w, self.x, self.y, self.z]
    }
    pub fn norm(self) -> f64 {
        sanitize_f64((self.w * self.w + self.x * self.x + self.y * self.y + self.z * self.z).sqrt())
    }
    pub fn conjugate(self) -> Self {
        q4(
            sanitize_f64(self.w),
            sanitize_f64(-self.x),
            sanitize_f64(-self.y),
            sanitize_f64(-self.z),
        )
    }
    pub fn inverse(self) -> Self {
        q_or_id(self.w, -self.x, -self.y, -self.z)
    }
    pub fn multiply(self, r: Self) -> Self {
        let w = self.w * r.w - self.x * r.x - self.y * r.y - self.z * r.z;
        let x = self.w * r.x + self.x * r.w + self.y * r.z - self.z * r.y;
        let y = self.w * r.y - self.x * r.z + self.y * r.w + self.z * r.x;
        let z = self.w * r.z + self.x * r.y - self.y * r.x + self.z * r.w;
        q_or_id(w, x, y, z)
    }
    pub fn dot(self, o: Self) -> f64 {
        sanitize_f64(self.w * o.w + self.x * o.x + self.y * o.y + self.z * o.z)
    }
    pub fn angular_distance_deg(self, o: Self) -> f64 {
        sanitize_f64((2.0 * self.dot(o).abs().clamp(0.0, 1.0).acos()).to_degrees())
    }
    pub fn from_axis_angle(axis: Vec3, angle_rad: f64) -> HtResult<Self> {
        let u = axis.normalize()?;
        let (s, c) = (0.5 * require_finite(angle_rad, "axis_angle.rad")?).sin_cos();
        Self::from_raw(c, u.x * s, u.y * s, u.z * s)
    }
    pub fn from_euler_deg(euler: EulerAnglesDeg) -> HtResult<Self> {
        let v = EulerAnglesDeg::new(euler.yaw_deg, euler.pitch_deg, euler.roll_deg)?;
        let qy = Self::from_axis_angle(Vec3::up(), -v.yaw_deg.to_radians())?;
        let qp = Self::from_axis_angle(Vec3::right(), v.pitch_deg.to_radians())?;
        let qr = Self::from_axis_angle(Vec3::forward(), v.roll_deg.to_radians())?;
        Ok(qy.multiply(qp).multiply(qr))
    }
    pub fn to_euler_deg(self) -> EulerAnglesDeg {
        let (fwd, up, right) = (
            self.rotate_vec3(Vec3::forward()),
            self.rotate_vec3(Vec3::up()),
            self.rotate_vec3(Vec3::right()),
        );
        let yaw = fwd.x.atan2(fwd.y);
        let pitch = fwd.z.clamp(-1.0, 1.0).asin();
        let hr = v3(yaw.cos(), -yaw.sin(), 0.0);
        let roll = (-up.dot(hr)).atan2(right.dot(hr));
        EulerAnglesDeg {
            yaw_deg: wrap_azimuth_deg(yaw.to_degrees()),
            pitch_deg: clamp_elevation_deg(pitch.to_degrees()),
            roll_deg: wrap_azimuth_deg(roll.to_degrees()),
        }
    }
    pub fn rotate_vec3(self, v: Vec3) -> Vec3 {
        let qv = v3(self.x, self.y, self.z);
        let t0 = qv.cross(v);
        let t = v3(2.0 * t0.x, 2.0 * t0.y, 2.0 * t0.z);
        let c = qv.cross(t);
        v3(
            sanitize_f64(v.x + self.w * t.x + c.x),
            sanitize_f64(v.y + self.w * t.y + c.y),
            sanitize_f64(v.z + self.w * t.z + c.z),
        )
    }
    pub fn inverse_rotate_vec3(self, v: Vec3) -> Vec3 {
        self.conjugate().rotate_vec3(v)
    }
    pub fn yaw_only_projection(self) -> Self {
        q_or_id(self.w, 0.0, 0.0, self.z)
    }
    pub fn slerp(self, target: Self, alpha: f64) -> HtResult<Self> {
        let t = check_range(alpha, 0.0, 1.0, "slerp.alpha")?;
        if t == 0.0 {
            return Ok(self);
        }
        if t == 1.0 {
            return Ok(target);
        }
        let raw_dot = self.dot(target);
        let (dot, sign) = if raw_dot < 0.0 {
            (-raw_dot, -1.0)
        } else {
            (raw_dot, 1.0)
        };
        let c = dot.clamp(0.0, 1.0);
        let (s0, s1) = if c > SLERP_DOT_LINEAR_THRESHOLD {
            (1.0 - t, t * sign)
        } else {
            let th = c.acos();
            let sin_th = th.sin();
            if sin_th.abs() <= NORM_EPSILON {
                (1.0 - t, t * sign)
            } else {
                (
                    ((1.0 - t) * th).sin() / sin_th,
                    ((t * th).sin() / sin_th) * sign,
                )
            }
        };
        Self::from_raw(
            s0 * self.w + s1 * target.w,
            s0 * self.x + s1 * target.x,
            s0 * self.y + s1 * target.y,
            s0 * self.z + s1 * target.z,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlerpSmoothingConfig {
    pub smoothing_tau_ms: f64,
    pub max_angular_velocity_deg_per_sec: f64,
    pub adaptive_fast_turn_threshold_deg: f64,
    pub adaptive_fast_tau_ms: f64,
    pub deadband_deg: f64,
}
impl SlerpSmoothingConfig {
    pub fn studio_default() -> Self {
        Self {
            smoothing_tau_ms: 18.0,
            max_angular_velocity_deg_per_sec: 720.0,
            adaptive_fast_turn_threshold_deg: 12.0,
            adaptive_fast_tau_ms: 6.0,
            deadband_deg: 0.08,
        }
    }
    pub fn validate(&self) -> HtResult<()> {
        let tau = check_range(self.smoothing_tau_ms, 0.0, 2_000.0, "slerp.tau_ms")?;
        check_range(
            self.max_angular_velocity_deg_per_sec,
            10.0,
            3_600.0,
            "slerp.max_vel",
        )?;
        check_range(
            self.adaptive_fast_turn_threshold_deg,
            0.5,
            180.0,
            "slerp.fast_thresh",
        )?;
        let fast = check_range(self.adaptive_fast_tau_ms, 0.0, 2_000.0, "slerp.fast_tau")?;
        if fast > tau && tau > 0.0 {
            return Err(oor("slerp.fast_tau", fast, 0.0, tau));
        }
        check_range(self.deadband_deg, 0.0, 5.0, "slerp.deadband")?;
        Ok(())
    }
    pub fn step_slerp(
        &self,
        current: UnitQuaternion,
        target: UnitQuaternion,
        dt_ms: f64,
    ) -> HtResult<SlerpStepResult> {
        self.validate()?;
        let dt = check_range(dt_ms, 0.0, 60_000.0, "slerp.dt_ms")?;
        let err = current.angular_distance_deg(target);
        if err <= self.deadband_deg {
            return Ok(SlerpStepResult {
                orientation: current,
                angular_delta_deg: 0.0,
                slew_clamped: false,
                within_deadband: true,
            });
        }
        let tau = if err >= self.adaptive_fast_turn_threshold_deg {
            self.adaptive_fast_tau_ms
        } else {
            self.smoothing_tau_ms
        };
        let base_a = if dt == 0.0 {
            0.0
        } else if tau <= NORM_EPSILON {
            1.0
        } else {
            (1.0 - (-dt / tau).exp()).clamp(0.0, 1.0)
        };
        let max_step = self.max_angular_velocity_deg_per_sec * (dt / 1_000.0);
        let (alpha, clamped) = if err * base_a > max_step && err > NORM_EPSILON {
            ((max_step / err).clamp(0.0, 1.0), true)
        } else {
            (base_a, false)
        };
        let next = current.slerp(target, alpha)?;
        Ok(SlerpStepResult {
            orientation: next,
            angular_delta_deg: current.angular_distance_deg(next),
            slew_clamped: clamped,
            within_deadband: false,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlerpStepResult {
    pub orientation: UnitQuaternion,
    pub angular_delta_deg: f64,
    pub slew_clamped: bool,
    pub within_deadband: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RecenterMode {
    InstantFull3Dof,
    InstantYawOnly,
    SmoothRampFull3Dof,
    SmoothRampYawOnly,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecenterController {
    mode: RecenterMode,
    ramp_duration_ms: f64,
    origin_offset: UnitQuaternion,
    ramp_start: UnitQuaternion,
    ramp_target: UnitQuaternion,
    ramp_elapsed_ms: f64,
    ramp_active: bool,
    recenter_count: u64,
}
impl RecenterController {
    pub fn new(mode: RecenterMode, ramp_duration_ms: f64) -> HtResult<Self> {
        let dur = check_range(ramp_duration_ms, 0.0, 5_000.0, "recenter.ramp_ms")?;
        let id = UnitQuaternion::identity();
        Ok(Self {
            mode,
            ramp_duration_ms: dur,
            origin_offset: id,
            ramp_start: id,
            ramp_target: id,
            ramp_elapsed_ms: 0.0,
            ramp_active: false,
            recenter_count: 0,
        })
    }
    pub fn origin_offset(&self) -> UnitQuaternion {
        self.origin_offset
    }
    pub fn is_ramping(&self) -> bool {
        self.ramp_active
    }
    pub fn recenter_count(&self) -> u64 {
        self.recenter_count
    }
    pub fn trigger_recenter(&mut self, raw: UnitQuaternion) {
        let target = match self.mode {
            RecenterMode::InstantFull3Dof | RecenterMode::SmoothRampFull3Dof => raw,
            RecenterMode::InstantYawOnly | RecenterMode::SmoothRampYawOnly => {
                raw.yaw_only_projection()
            }
        };
        self.recenter_count = self.recenter_count.saturating_add(1);
        self.ramp_elapsed_ms = 0.0;
        let instant = matches!(
            self.mode,
            RecenterMode::InstantFull3Dof | RecenterMode::InstantYawOnly
        ) || self.ramp_duration_ms <= NORM_EPSILON;
        self.ramp_start = if instant { target } else { self.origin_offset };
        self.ramp_target = target;
        if instant {
            self.origin_offset = target;
        }
        self.ramp_active = !instant;
    }
    pub fn reset_origin(&mut self) {
        let id = UnitQuaternion::identity();
        (
            self.origin_offset,
            self.ramp_start,
            self.ramp_target,
            self.ramp_elapsed_ms,
            self.ramp_active,
        ) = (id, id, id, 0.0, false);
    }
    pub fn advance(&mut self, dt_ms: f64) -> HtResult<()> {
        let dt = check_range(dt_ms, 0.0, 60_000.0, "recenter.dt_ms")?;
        if !self.ramp_active {
            return Ok(());
        }
        self.ramp_elapsed_ms += dt;
        let t = (self.ramp_elapsed_ms / self.ramp_duration_ms).clamp(0.0, 1.0);
        self.origin_offset = self
            .ramp_start
            .slerp(self.ramp_target, t * t * (3.0 - 2.0 * t))?;
        if t >= 1.0 {
            self.origin_offset = self.ramp_target;
            self.ramp_active = false;
        }
        Ok(())
    }
    pub fn apply_relative_pose(&self, raw: UnitQuaternion) -> UnitQuaternion {
        self.origin_offset.inverse().multiply(raw)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GyroDriftConfig {
    pub enabled: bool,
    pub stationary_angular_velocity_deg_per_sec: f64,
    pub auto_center_dwell_ms: f64,
    pub drift_deadzone_deg: f64,
    pub max_auto_center_angle_deg: f64,
    pub pullback_rate_deg_per_sec: f64,
    pub yaw_only_compensation: bool,
}
impl GyroDriftConfig {
    pub fn studio_default() -> Self {
        Self {
            enabled: true,
            stationary_angular_velocity_deg_per_sec: 1.5,
            auto_center_dwell_ms: 4_000.0,
            drift_deadzone_deg: 0.4,
            max_auto_center_angle_deg: 35.0,
            pullback_rate_deg_per_sec: 2.0,
            yaw_only_compensation: true,
        }
    }
    pub fn validate(&self) -> HtResult<()> {
        check_range(
            self.stationary_angular_velocity_deg_per_sec,
            0.05,
            45.0,
            "drift.vel",
        )?;
        check_range(self.auto_center_dwell_ms, 100.0, 120_000.0, "drift.dwell")?;
        let dz = check_range(self.drift_deadzone_deg, 0.0, 15.0, "drift.deadzone")?;
        let max_a = check_range(
            self.max_auto_center_angle_deg,
            1.0,
            180.0,
            "drift.max_angle",
        )?;
        if dz >= max_a {
            return Err(oor("drift.deadzone", dz, 0.0, max_a));
        }
        check_range(self.pullback_rate_deg_per_sec, 0.05, 60.0, "drift.pullback")?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AutoCenterPhase {
    Disabled,
    TrackingMotion,
    DwellCountdown,
    PullingTowardOrigin,
    LockedWithinDeadzone,
    PausedLargeAngle,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GyroDriftReport {
    pub phase: AutoCenterPhase,
    pub applied_correction_deg: f64,
    pub cumulative_drift_corrected_deg: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GyroDriftCompensator {
    config: GyroDriftConfig,
    last_pose: Option<UnitQuaternion>,
    drift_offset: UnitQuaternion,
    dwell_elapsed_ms: f64,
    cumulative_deg: f64,
    phase: AutoCenterPhase,
}
impl GyroDriftCompensator {
    pub fn new(config: GyroDriftConfig) -> HtResult<Self> {
        config.validate()?;
        let phase = if config.enabled {
            AutoCenterPhase::TrackingMotion
        } else {
            AutoCenterPhase::Disabled
        };
        Ok(Self {
            config,
            last_pose: None,
            drift_offset: UnitQuaternion::identity(),
            dwell_elapsed_ms: 0.0,
            cumulative_deg: 0.0,
            phase,
        })
    }
    pub fn drift_offset(&self) -> UnitQuaternion {
        self.drift_offset
    }
    pub fn reset(&mut self) {
        (self.last_pose, self.drift_offset, self.dwell_elapsed_ms) =
            (None, UnitQuaternion::identity(), 0.0);
        self.phase = if self.config.enabled {
            AutoCenterPhase::TrackingMotion
        } else {
            AutoCenterPhase::Disabled
        };
    }
    fn make_report(&self, applied: f64) -> GyroDriftReport {
        GyroDriftReport {
            phase: self.phase,
            applied_correction_deg: sanitize_f64(applied),
            cumulative_drift_corrected_deg: sanitize_f64(self.cumulative_deg),
        }
    }
    pub fn step(
        &mut self,
        rel: UnitQuaternion,
        dt_ms: f64,
    ) -> HtResult<(UnitQuaternion, GyroDriftReport)> {
        let dt = check_range(dt_ms, 0.0, 60_000.0, "drift.dt_ms")?;
        let c = self.config;
        if !c.enabled {
            self.phase = AutoCenterPhase::Disabled;
            return Ok((rel, self.make_report(0.0)));
        }
        let vel = match self.last_pose {
            Some(p) if dt > NORM_EPSILON => p.angular_distance_deg(rel) / (dt / 1_000.0),
            _ => 0.0,
        };
        self.last_pose = Some(rel);
        let before = self.drift_offset.inverse().multiply(rel);
        let dev = if c.yaw_only_compensation {
            before.yaw_only_projection()
        } else {
            before
        };
        let dev_deg = dev.angular_distance_deg(UnitQuaternion::identity());
        let mut applied = 0.0;
        if vel > c.stationary_angular_velocity_deg_per_sec {
            (self.dwell_elapsed_ms, self.phase) = (0.0, AutoCenterPhase::TrackingMotion);
        } else if dev_deg > c.max_auto_center_angle_deg {
            (self.dwell_elapsed_ms, self.phase) = (0.0, AutoCenterPhase::PausedLargeAngle);
        } else if dev_deg <= c.drift_deadzone_deg {
            self.dwell_elapsed_ms = (self.dwell_elapsed_ms + dt).min(c.auto_center_dwell_ms);
            self.phase = AutoCenterPhase::LockedWithinDeadzone;
        } else {
            self.dwell_elapsed_ms += dt;
            if self.dwell_elapsed_ms < c.auto_center_dwell_ms {
                self.phase = AutoCenterPhase::DwellCountdown;
            } else {
                self.phase = AutoCenterPhase::PullingTowardOrigin;
                let step = (c.pullback_rate_deg_per_sec * (dt / 1_000.0))
                    .min(dev_deg - c.drift_deadzone_deg)
                    .max(0.0);
                if step > NORM_EPSILON && dev_deg > NORM_EPSILON {
                    let corr =
                        UnitQuaternion::identity().slerp(dev, (step / dev_deg).clamp(0.0, 1.0))?;
                    self.drift_offset = self.drift_offset.multiply(corr);
                    applied = step;
                    self.cumulative_deg += step;
                }
            }
        }
        Ok((
            self.drift_offset.inverse().multiply(rel),
            self.make_report(applied),
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SensorLinkStatus {
    Connected,
    StaleGracePeriod,
    DisconnectedFallingBack,
    FallbackAtFront,
    ReconnectingBlend,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FallbackCurve {
    Linear,
    Smoothstep,
    ExponentialDecay,
}
impl FallbackCurve {
    pub fn evaluate(self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::Smoothstep => t * t * (3.0 - 2.0 * t),
            Self::ExponentialDecay => {
                if t >= 1.0 {
                    1.0
                } else {
                    (1.0 - (-5.0 * t).exp()) / (1.0 - (-5.0_f64).exp())
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DisconnectFallbackConfig {
    pub stale_timeout_ms: f64,
    pub disconnect_timeout_ms: f64,
    pub fallback_duration_ms: f64,
    pub reconnect_blend_ms: f64,
    pub curve: FallbackCurve,
}
impl DisconnectFallbackConfig {
    pub fn studio_default() -> Self {
        Self {
            stale_timeout_ms: 80.0,
            disconnect_timeout_ms: 350.0,
            fallback_duration_ms: 1_200.0,
            reconnect_blend_ms: 300.0,
            curve: FallbackCurve::Smoothstep,
        }
    }
    pub fn validate(&self) -> HtResult<()> {
        let stale = check_range(self.stale_timeout_ms, 5.0, 10_000.0, "fb.stale")?;
        let disc = check_range(self.disconnect_timeout_ms, 10.0, 30_000.0, "fb.disc")?;
        if stale > disc {
            return Err(oor("fb.stale", stale, 5.0, disc));
        }
        check_range(self.fallback_duration_ms, 10.0, 15_000.0, "fb.dur")?;
        check_range(self.reconnect_blend_ms, 0.0, 5_000.0, "fb.rec")?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FallbackStepOutput {
    pub status: SensorLinkStatus,
    pub pose: UnitQuaternion,
    pub fallback_progress: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SensorDisconnectFallback {
    config: DisconnectFallbackConfig,
    status: SensorLinkStatus,
    last_packet_us: Option<u64>,
    last_tick_us: Option<u64>,
    current_pose: UnitQuaternion,
    transition_start: UnitQuaternion,
    transition_elapsed_ms: f64,
}
impl SensorDisconnectFallback {
    pub fn new(config: DisconnectFallbackConfig) -> HtResult<Self> {
        config.validate()?;
        let id = UnitQuaternion::identity();
        Ok(Self {
            config,
            status: SensorLinkStatus::Connected,
            last_packet_us: None,
            last_tick_us: None,
            current_pose: id,
            transition_start: id,
            transition_elapsed_ms: 0.0,
        })
    }
    pub fn status(&self) -> SensorLinkStatus {
        self.status
    }
    fn check_dt(&self, now_us: u64) -> HtResult<f64> {
        match self.last_tick_us {
            Some(prev) if now_us < prev => Err(non_mono(prev, now_us)),
            Some(prev) => Ok((now_us - prev) as f64 / 1_000.0),
            None => Ok(0.0),
        }
    }
    fn output(&self, progress: f64) -> FallbackStepOutput {
        FallbackStepOutput {
            status: self.status,
            pose: self.current_pose,
            fallback_progress: sanitize_f64(progress),
        }
    }
    pub fn on_packet(&mut self, pose: UnitQuaternion, now_us: u64) -> HtResult<FallbackStepOutput> {
        let dt_ms = self.check_dt(now_us)?;
        let was_disc = matches!(
            self.status,
            SensorLinkStatus::DisconnectedFallingBack | SensorLinkStatus::FallbackAtFront
        );
        (self.last_packet_us, self.last_tick_us) = (Some(now_us), Some(now_us));
        if was_disc && self.config.reconnect_blend_ms > NORM_EPSILON {
            self.status = SensorLinkStatus::ReconnectingBlend;
            self.transition_start = self.current_pose;
            self.transition_elapsed_ms = 0.0;
        } else if self.status == SensorLinkStatus::ReconnectingBlend {
            self.transition_elapsed_ms += dt_ms;
            let t = (self.transition_elapsed_ms / self.config.reconnect_blend_ms).clamp(0.0, 1.0);
            self.current_pose = self
                .transition_start
                .slerp(pose, self.config.curve.evaluate(t))?;
            if t >= 1.0 {
                (self.status, self.current_pose) = (SensorLinkStatus::Connected, pose);
            }
        } else {
            (self.status, self.current_pose) = (SensorLinkStatus::Connected, pose);
        }
        Ok(self.output(0.0))
    }
    pub fn on_tick(&mut self, now_us: u64) -> HtResult<FallbackStepOutput> {
        let dt_ms = self.check_dt(now_us)?;
        self.last_tick_us = Some(now_us);
        let silence_ms = self
            .last_packet_us
            .map_or(0.0, |p| now_us.saturating_sub(p) as f64 / 1_000.0);
        if silence_ms < self.config.stale_timeout_ms {
            return Ok(self.output(0.0));
        }
        if silence_ms < self.config.disconnect_timeout_ms {
            self.status = SensorLinkStatus::StaleGracePeriod;
            return Ok(self.output(0.0));
        }
        if !matches!(
            self.status,
            SensorLinkStatus::DisconnectedFallingBack | SensorLinkStatus::FallbackAtFront
        ) {
            self.status = SensorLinkStatus::DisconnectedFallingBack;
            self.transition_start = self.current_pose;
            self.transition_elapsed_ms = (silence_ms - self.config.disconnect_timeout_ms).max(0.0);
        } else {
            self.transition_elapsed_ms += dt_ms;
        }
        let raw_t = (self.transition_elapsed_ms / self.config.fallback_duration_ms).clamp(0.0, 1.0);
        self.current_pose = self.transition_start.slerp(
            UnitQuaternion::identity(),
            self.config.curve.evaluate(raw_t),
        )?;
        if raw_t >= 1.0 {
            (self.status, self.current_pose) = (
                SensorLinkStatus::FallbackAtFront,
                UnitQuaternion::identity(),
            );
        }
        Ok(self.output(raw_t))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldAudioSource {
    pub source_id: u32,
    pub position: Vec3,
    pub spread_deg: f64,
    pub head_locked: bool,
    pub enabled: bool,
}
impl WorldAudioSource {
    pub fn new(
        source_id: u32,
        position: Vec3,
        spread_deg: f64,
        head_locked: bool,
    ) -> HtResult<Self> {
        Ok(Self {
            source_id,
            position: Vec3::new(position.x, position.y, position.z)?,
            spread_deg: check_range(spread_deg, 0.0, 180.0, "src.spread")?,
            head_locked,
            enabled: true,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReprojectedSourcePose {
    pub source_id: u32,
    pub relative_vec: Vec3,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance_m: f64,
    pub polar_near_zenith: bool,
    pub head_locked: bool,
}

pub struct SourceReprojectionContract;

impl SourceReprojectionContract {
    pub fn reproject_source(
        listener: UnitQuaternion,
        source: WorldAudioSource,
    ) -> HtResult<ReprojectedSourcePose> {
        let rel = if source.head_locked {
            source.position
        } else {
            listener.inverse_rotate_vec3(source.position)
        };
        let (azimuth_deg, elevation_deg, distance_m, polar_near_zenith) = rel.to_spherical()?;
        Ok(ReprojectedSourcePose {
            source_id: source.source_id,
            relative_vec: rel,
            azimuth_deg,
            elevation_deg,
            distance_m,
            polar_near_zenith,
            head_locked: source.head_locked,
        })
    }
    pub fn reproject_batch(
        listener: UnitQuaternion,
        sources: &BTreeMap<u32, WorldAudioSource>,
    ) -> HtResult<BTreeMap<u32, ReprojectedSourcePose>> {
        if sources.is_empty() {
            return Err(HeadTrackingError::EmptyBatchInput);
        }
        let mut out = BTreeMap::new();
        for (&id, &src) in sources {
            if src.enabled {
                out.insert(id, Self::reproject_source(listener, src)?);
            }
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ItdCompensationConfig {
    pub head_radius_m: f64,
    pub speed_of_sound_mps: f64,
    pub sample_rate_hz: u32,
    pub max_slew_us_per_sec: f64,
    pub max_delay_samples: f64,
    pub lagrange_order: u8,
    pub crossfeed_interlock_bypass: bool,
}
impl ItdCompensationConfig {
    pub fn studio_default(sample_rate_hz: u32) -> HtResult<Self> {
        let mut cfg = Self {
            head_radius_m: DEFAULT_HEAD_RADIUS_M,
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            sample_rate_hz,
            max_slew_us_per_sec: 12_000.0,
            max_delay_samples: 64.0,
            lagrange_order: 4,
            crossfeed_interlock_bypass: true,
        };
        cfg.max_delay_samples = (cfg.max_theoretical_itd_samples() * 1.5).ceil().max(64.0);
        cfg.validate()?;
        Ok(cfg)
    }
    pub fn max_theoretical_itd_us(&self) -> f64 {
        sanitize_f64(
            (self.head_radius_m / self.speed_of_sound_mps) * (0.5 * PI + 1.0) * 1_000_000.0,
        )
    }
    pub fn max_theoretical_itd_samples(&self) -> f64 {
        sanitize_f64((self.max_theoretical_itd_us() / 1_000_000.0) * self.sample_rate_hz as f64)
    }
    pub fn validate(&self) -> HtResult<()> {
        check_range(self.head_radius_m, 0.055, 0.130, "itd.radius")?;
        check_range(self.speed_of_sound_mps, 300.0, 380.0, "itd.sound_speed")?;
        check_range(
            self.sample_rate_hz as f64,
            8_000.0,
            384_000.0,
            "itd.sample_rate",
        )?;
        check_range(self.max_slew_us_per_sec, 100.0, 200_000.0, "itd.max_slew")?;
        let needed = self.max_theoretical_itd_samples();
        let budget = require_finite(self.max_delay_samples, "itd.max_delay")?;
        if budget < needed {
            return Err(HeadTrackingError::InvalidItdDelayBudget {
                delay_samples: needed,
                max_samples: budget,
            });
        }
        if !matches!(self.lagrange_order, 1 | 3 | 4) {
            return Err(HeadTrackingError::InvalidLagrangeOrder(self.lagrange_order));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FractionalDelayTap {
    pub integer_samples: u32,
    pub fractional_sample: f64,
    pub lagrange_coeffs: [f64; 5],
}
impl FractionalDelayTap {
    pub fn from_delay_samples(delay_samples: f64, order: u8) -> HtResult<Self> {
        let clean = check_range(delay_samples, 0.0, 65_536.0, "itd.delay")?;
        if !matches!(order, 1 | 3 | 4) {
            return Err(HeadTrackingError::InvalidLagrangeOrder(order));
        }
        let integer_samples = clean.floor() as u32;
        let frac = sanitize_f64(clean - integer_samples as f64);
        let mut coeffs = [0.0_f64; 5];
        for k in 0..=(order as usize) {
            let (mut num, mut den) = (1.0_f64, 1.0_f64);
            for m in 0..=(order as usize) {
                if m != k {
                    num *= frac - m as f64;
                    den *= k as f64 - m as f64;
                }
            }
            coeffs[k] = sanitize_f64(num / den);
        }
        Ok(Self {
            integer_samples,
            fractional_sample: frac,
            lagrange_coeffs: coeffs,
        })
    }
    pub fn coeff_sum(&self) -> f64 {
        sanitize_f64(self.lagrange_coeffs.iter().sum())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EarDelayPair {
    pub source_id: u32,
    pub raw_target_itd_us: f64,
    pub compensated_itd_us: f64,
    pub left_delay_us: f64,
    pub right_delay_us: f64,
    pub left_tap: FractionalDelayTap,
    pub right_tap: FractionalDelayTap,
    pub slew_limited: bool,
    pub head_shadow_ild_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ItdCompensator {
    config: ItdCompensationConfig,
    previous_itd_us: BTreeMap<u32, f64>,
}
impl ItdCompensator {
    pub fn new(config: ItdCompensationConfig) -> HtResult<Self> {
        config.validate()?;
        Ok(Self {
            config,
            previous_itd_us: BTreeMap::new(),
        })
    }
    pub fn compute_woodworth_itd_us(&self, azimuth_deg: f64, elevation_deg: f64) -> f64 {
        let theta = lateral_sin(azimuth_deg, elevation_deg).asin();
        let a = theta.abs();
        let us = (self.config.head_radius_m / self.config.speed_of_sound_mps)
            * (a + a.sin())
            * 1_000_000.0;
        sanitize_f64(if theta >= 0.0 { us } else { -us })
    }
    pub fn compensate_source(
        &mut self,
        pose: ReprojectedSourcePose,
        block_frames: u32,
    ) -> HtResult<EarDelayPair> {
        check_range(block_frames as f64, 16.0, 8_192.0, "itd.block")?;
        let c = self.config;
        let raw_us = self.compute_woodworth_itd_us(pose.azimuth_deg, pose.elevation_deg);
        let max_d = c.max_slew_us_per_sec * (block_frames as f64 / c.sample_rate_hz as f64);
        let (comp_us, slew_limited) = match self.previous_itd_us.get(&pose.source_id) {
            Some(&prev) if (raw_us - prev).abs() > max_d => {
                (sanitize_f64(prev + (raw_us - prev).signum() * max_d), true)
            }
            _ => (raw_us, false),
        };
        self.previous_itd_us.insert(pose.source_id, comp_us);
        let (left_us, right_us) = if comp_us >= 0.0 {
            (comp_us, 0.0)
        } else {
            (0.0, -comp_us)
        };
        let spu = c.sample_rate_hz as f64 / 1_000_000.0;
        let (left_s, right_s) = (left_us * spu, right_us * spu);
        if left_s > c.max_delay_samples || right_s > c.max_delay_samples {
            return Err(HeadTrackingError::InvalidItdDelayBudget {
                delay_samples: left_s.max(right_s),
                max_samples: c.max_delay_samples,
            });
        }
        Ok(EarDelayPair {
            source_id: pose.source_id,
            raw_target_itd_us: raw_us,
            compensated_itd_us: comp_us,
            left_delay_us: sanitize_f64(left_us),
            right_delay_us: sanitize_f64(right_us),
            left_tap: FractionalDelayTap::from_delay_samples(left_s, c.lagrange_order)?,
            right_tap: FractionalDelayTap::from_delay_samples(right_s, c.lagrange_order)?,
            slew_limited,
            head_shadow_ild_db: sanitize_f64(
                lateral_sin(pose.azimuth_deg, pose.elevation_deg) * 8.5,
            ),
        })
    }
    pub fn compensate_batch(
        &mut self,
        reprojected: &BTreeMap<u32, ReprojectedSourcePose>,
        block_frames: u32,
    ) -> HtResult<BTreeMap<u32, EarDelayPair>> {
        if reprojected.is_empty() {
            return Err(HeadTrackingError::EmptyBatchInput);
        }
        let mut out = BTreeMap::new();
        for (&id, &pose) in reprojected {
            out.insert(id, self.compensate_source(pose, block_frames)?);
        }
        Ok(out)
    }
    pub fn reset_source(&mut self, source_id: u32) {
        self.previous_itd_us.remove(&source_id);
    }
    pub fn reset_all(&mut self) {
        self.previous_itd_us.clear();
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadTrackingSpecConfig {
    pub slerp: SlerpSmoothingConfig,
    pub recenter_mode: RecenterMode,
    pub recenter_ramp_ms: f64,
    pub drift: GyroDriftConfig,
    pub fallback: DisconnectFallbackConfig,
    pub itd: ItdCompensationConfig,
    pub block_frames: u32,
}
impl HeadTrackingSpecConfig {
    pub fn studio_reference(sample_rate_hz: u32, block_frames: u32) -> HtResult<Self> {
        let cfg = Self {
            slerp: SlerpSmoothingConfig::studio_default(),
            recenter_mode: RecenterMode::SmoothRampYawOnly,
            recenter_ramp_ms: 250.0,
            drift: GyroDriftConfig::studio_default(),
            fallback: DisconnectFallbackConfig::studio_default(),
            itd: ItdCompensationConfig::studio_default(sample_rate_hz)?,
            block_frames,
        };
        cfg.validate()?;
        Ok(cfg)
    }
    pub fn validate(&self) -> HtResult<()> {
        self.slerp.validate()?;
        check_range(self.recenter_ramp_ms, 0.0, 5_000.0, "recenter.ramp_ms")?;
        self.drift.validate()?;
        self.fallback.validate()?;
        self.itd.validate()?;
        check_range(self.block_frames as f64, 16.0, 8_192.0, "spec.block_frames")?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeadTrackingFrameOutput {
    pub timestamp_us: u64,
    pub link_status: SensorLinkStatus,
    pub effective_orientation: UnitQuaternion,
    pub effective_euler_deg: EulerAnglesDeg,
    pub slerp_step: SlerpStepResult,
    pub drift_report: GyroDriftReport,
    pub fallback_progress: f64,
    pub reprojected_sources: BTreeMap<u32, ReprojectedSourcePose>,
    pub ear_delays: BTreeMap<u32, EarDelayPair>,
    pub crossfeed_auto_bypassed: bool,
    pub state_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeadTrackingEngine {
    config: HeadTrackingSpecConfig,
    sources: BTreeMap<u32, WorldAudioSource>,
    recenter: RecenterController,
    drift: GyroDriftCompensator,
    fallback: SensorDisconnectFallback,
    itd: ItdCompensator,
    smoothed_orientation: UnitQuaternion,
    last_raw_pose: UnitQuaternion,
    last_timestamp_us: Option<u64>,
    processed_frames: u64,
}
impl HeadTrackingEngine {
    pub fn new(config: HeadTrackingSpecConfig) -> HtResult<Self> {
        config.validate()?;
        Ok(Self {
            config,
            sources: BTreeMap::new(),
            recenter: RecenterController::new(config.recenter_mode, config.recenter_ramp_ms)?,
            drift: GyroDriftCompensator::new(config.drift)?,
            fallback: SensorDisconnectFallback::new(config.fallback)?,
            itd: ItdCompensator::new(config.itd)?,
            smoothed_orientation: UnitQuaternion::identity(),
            last_raw_pose: UnitQuaternion::identity(),
            last_timestamp_us: None,
            processed_frames: 0,
        })
    }
    pub fn source_ids(&self) -> BTreeSet<u32> {
        self.sources.keys().copied().collect()
    }
    pub fn processed_frames(&self) -> u64 {
        self.processed_frames
    }
    pub fn recenter_count(&self) -> u64 {
        self.recenter.recenter_count()
    }
    pub fn link_status(&self) -> SensorLinkStatus {
        self.fallback.status()
    }
    pub fn register_source(&mut self, source: WorldAudioSource) -> HtResult<()> {
        if self.sources.contains_key(&source.source_id) {
            return Err(HeadTrackingError::DuplicateSourceId(source.source_id));
        }
        if self.sources.len() >= MAX_TRACKED_SOURCES {
            return Err(HeadTrackingError::SourceLimitExceeded {
                current: self.sources.len() + 1,
                max_allowed: MAX_TRACKED_SOURCES,
            });
        }
        self.sources.insert(source.source_id, source);
        Ok(())
    }
    pub fn remove_source(&mut self, source_id: u32) -> HtResult<WorldAudioSource> {
        let removed = self
            .sources
            .remove(&source_id)
            .ok_or(HeadTrackingError::SourceNotFound(source_id))?;
        self.itd.reset_source(source_id);
        Ok(removed)
    }
    pub fn trigger_recenter(&mut self) {
        self.recenter.trigger_recenter(self.last_raw_pose);
        self.drift.reset();
    }
    pub fn reset_origin(&mut self) {
        self.recenter.reset_origin();
        self.drift.reset();
        self.itd.reset_all();
    }
    pub fn process_sensor_sample(
        &mut self,
        raw_wxyz: [f64; 4],
        timestamp_us: u64,
    ) -> HtResult<HeadTrackingFrameOutput> {
        let unit_raw =
            UnitQuaternion::from_raw(raw_wxyz[0], raw_wxyz[1], raw_wxyz[2], raw_wxyz[3])?;
        let dt_ms = self.advance_timestamp(timestamp_us)?;
        self.last_raw_pose = unit_raw;
        self.recenter.advance(dt_ms)?;
        let (drift_free, drift_report) = self
            .drift
            .step(self.recenter.apply_relative_pose(unit_raw), dt_ms)?;
        let fb_out = self.fallback.on_packet(drift_free, timestamp_us)?;
        self.finalize_frame(timestamp_us, dt_ms, fb_out, drift_report)
    }
    pub fn process_tick_without_sensor(
        &mut self,
        timestamp_us: u64,
    ) -> HtResult<HeadTrackingFrameOutput> {
        let dt_ms = self.advance_timestamp(timestamp_us)?;
        self.recenter.advance(dt_ms)?;
        let fb_out = self.fallback.on_tick(timestamp_us)?;
        let drift_report = GyroDriftReport {
            phase: AutoCenterPhase::Disabled,
            applied_correction_deg: 0.0,
            cumulative_drift_corrected_deg: 0.0,
        };
        self.finalize_frame(timestamp_us, dt_ms, fb_out, drift_report)
    }
    fn advance_timestamp(&mut self, ts: u64) -> HtResult<f64> {
        let dt = match self.last_timestamp_us {
            Some(prev) if ts < prev => return Err(non_mono(prev, ts)),
            Some(prev) => (ts - prev) as f64 / 1_000.0,
            None => 0.0,
        };
        self.last_timestamp_us = Some(ts);
        Ok(dt)
    }
    fn finalize_frame(
        &mut self,
        timestamp_us: u64,
        dt_ms: f64,
        fb_out: FallbackStepOutput,
        drift_report: GyroDriftReport,
    ) -> HtResult<HeadTrackingFrameOutput> {
        let slerp_step =
            self.config
                .slerp
                .step_slerp(self.smoothed_orientation, fb_out.pose, dt_ms)?;
        self.smoothed_orientation = slerp_step.orientation;
        let (reprojected_sources, ear_delays) = if self.sources.is_empty() {
            (BTreeMap::new(), BTreeMap::new())
        } else {
            let rep = SourceReprojectionContract::reproject_batch(
                self.smoothed_orientation,
                &self.sources,
            )?;
            let del = if rep.is_empty() {
                BTreeMap::new()
            } else {
                self.itd.compensate_batch(&rep, self.config.block_frames)?
            };
            (rep, del)
        };
        self.processed_frames = self.processed_frames.saturating_add(1);
        let state_fingerprint = self.deterministic_fingerprint_fnv1a64();
        Ok(HeadTrackingFrameOutput {
            timestamp_us,
            link_status: fb_out.status,
            effective_orientation: self.smoothed_orientation,
            effective_euler_deg: self.smoothed_orientation.to_euler_deg(),
            slerp_step,
            drift_report,
            fallback_progress: fb_out.fallback_progress,
            reprojected_sources,
            ear_delays,
            crossfeed_auto_bypassed: self.config.itd.crossfeed_interlock_bypass,
            state_fingerprint,
        })
    }
    pub fn deterministic_fingerprint_fnv1a64(&self) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        h = fnv1a_bytes(h, SPEC_VERSION.as_bytes());
        h = fnv1a_bytes(h, &self.processed_frames.to_le_bytes());
        h = fnv1a_bytes(h, &self.recenter.recenter_count().to_le_bytes());
        for c in self.smoothed_orientation.components() {
            h = fnv1a_bytes(h, &sanitize_f64(c).to_bits().to_le_bytes());
        }
        for (&id, src) in &self.sources {
            h = fnv1a_bytes(h, &(id as u64).to_le_bytes());
            for v in [src.position.x, src.position.y, src.position.z] {
                h = fnv1a_bytes(h, &sanitize_f64(v).to_bits().to_le_bytes());
            }
            h = fnv1a_bytes(h, &[u8::from(src.head_locked)]);
        }
        h
    }
}
fn fnv1a_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
