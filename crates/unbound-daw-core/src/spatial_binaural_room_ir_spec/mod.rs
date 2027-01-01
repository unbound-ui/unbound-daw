use std::collections::BTreeMap;
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

#[cfg(test)]
mod tests;

const HEAD_RADIUS_METERS: f64 = 0.0875;
const SPEED_OF_SOUND_MPS: f64 = 343.0;
const REFERENCE_DISTANCE_METERS: f64 = 1.0;
const MAX_DISTANCE_METERS: f64 = 100.0;
const MAX_GAIN_DB: f64 = 24.0;
const MIN_GAIN_DB: f64 = -96.0;
const MAX_RT60_SECONDS: f64 = 20.0;
const MAX_PRE_DELAY_MS: f64 = 500.0;
const MAX_SENSOR_LATENCY_MS: f64 = 250.0;
const MAX_PREDICTION_MS: f64 = 120.0;
const MAX_IR_SAMPLES: usize = 192_000 * 10;
const MAX_BLOCK_SIZE: usize = 8192;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, PartialEq)]
pub enum BinauralRoomIrError {
    EmptyName(String),
    InvalidSampleRate(u32),
    InvalidBlockSize(usize),
    InvalidIrLength(usize),
    InvalidPartitionSize(usize),
    InvalidAzimuth(f64),
    InvalidElevation(f64),
    InvalidDistance(f64),
    InvalidGainDb(f64),
    InvalidAngleDeg(f64),
    InvalidQuaternion,
    InvalidSmoothingFactor(f64),
    InvalidLatencyMs(f64),
    InvalidCrossfeed(f64),
    InvalidRt60(f64),
    InvalidPreDelay(f64),
    InvalidEarlyReflectionRatio(f64),
    InvalidDriftClamp(f64),
    EmptyProfiles,
    EmptyRoutes,
    DuplicateProfileId(String),
    DuplicateSourceId(String),
    UnknownProfileId(String),
    BudgetExceeded { actual_ms: f64, limit_ms: f64 },
}

impl fmt::Display for BinauralRoomIrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName(field) => write!(f, "字段不能为空：{field}"),
            Self::InvalidSampleRate(rate) => {
                write!(f, "采样率无效：{rate} 赫兹，必须在 8000 至 192000 之间")
            }
            Self::InvalidBlockSize(size) => {
                write!(
                    f,
                    "分块大小无效：{size}，必须为 2 的幂且不超过 {MAX_BLOCK_SIZE}"
                )
            }
            Self::InvalidIrLength(len) => {
                write!(
                    f,
                    "脉冲响应长度无效：{len}，必须在 1 至 {MAX_IR_SAMPLES} 采样之间"
                )
            }
            Self::InvalidPartitionSize(size) => {
                write!(f, "卷积分区大小无效：{size}，必须为 2 的幂且不小于分块大小")
            }
            Self::InvalidAzimuth(deg) => {
                write!(f, "方位角无效：{deg} 度，必须在 -180 至 180 度之间")
            }
            Self::InvalidElevation(deg) => {
                write!(f, "仰角无效：{deg} 度，必须在 -90 至 90 度之间")
            }
            Self::InvalidDistance(meters) => {
                write!(
                    f,
                    "声源距离无效：{meters} 米，必须大于 0 且不超过 {MAX_DISTANCE_METERS} 米"
                )
            }
            Self::InvalidGainDb(db) => {
                write!(
                    f,
                    "增益无效：{db} 分贝，必须在 {MIN_GAIN_DB} 至 {MAX_GAIN_DB} 分贝之间"
                )
            }
            Self::InvalidAngleDeg(deg) => {
                write!(f, "头部姿态角无效：{deg} 度，必须为有限数值且在合法范围内")
            }
            Self::InvalidQuaternion => write!(f, "头部姿态四元数无效：范数必须为正有限值"),
            Self::InvalidSmoothingFactor(alpha) => {
                write!(f, "平滑系数无效：{alpha}，必须在 0.0 至 1.0 之间")
            }
            Self::InvalidLatencyMs(ms) => {
                write!(
                    f,
                    "延迟配置无效：{ms} 毫秒，必须为非负有限数值且在允许范围内"
                )
            }
            Self::InvalidCrossfeed(ratio) => {
                write!(f, "串扰系数无效：{ratio}，必须在 0.0 至 1.0 之间")
            }
            Self::InvalidRt60(sec) => {
                write!(
                    f,
                    "混响衰减时间无效：{sec} 秒，必须在 0.0 至 {MAX_RT60_SECONDS} 秒之间"
                )
            }
            Self::InvalidPreDelay(ms) => {
                write!(
                    f,
                    "预延迟无效：{ms} 毫秒，必须在 0.0 至 {MAX_PRE_DELAY_MS} 毫秒之间"
                )
            }
            Self::InvalidEarlyReflectionRatio(ratio) => {
                write!(f, "早期反射占比无效：{ratio}，必须在 0.0 至 1.0 之间")
            }
            Self::InvalidDriftClamp(rate) => {
                write!(f, "漂移限幅无效：{rate} 度每秒，必须为非负有限数值")
            }
            Self::EmptyProfiles => write!(f, "房间脉冲响应配置列表不能为空"),
            Self::EmptyRoutes => write!(f, "双耳卷积路由列表不能为空"),
            Self::DuplicateProfileId(id) => write!(f, "存在重复的房间脉冲响应配置标识：{id}"),
            Self::DuplicateSourceId(id) => write!(f, "存在重复的声源标识：{id}"),
            Self::UnknownProfileId(id) => write!(f, "未找到对应的房间脉冲响应配置标识：{id}"),
            Self::BudgetExceeded {
                actual_ms,
                limit_ms,
            } => {
                write!(
                    f,
                    "路由总延迟超出预算：当前 {actual_ms:.3} 毫秒，上限 {limit_ms:.3} 毫秒"
                )
            }
        }
    }
}

impl Error for BinauralRoomIrError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EarChannel {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConvolutionMode {
    UniformPartitioned,
    NonUniformPartitioned,
    DirectTimeDomain,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomIrProfile {
    pub id: String,
    pub name: String,
    pub sample_rate_hz: u32,
    pub ir_length_samples: usize,
    pub partition_size: usize,
    pub convolution_mode: ConvolutionMode,
    pub rt60_seconds: f64,
    pub pre_delay_ms: f64,
    pub early_reflection_ratio: f64,
}

impl RoomIrProfile {
    pub fn validate(&self, block_size: usize) -> Result<(), BinauralRoomIrError> {
        ensure_non_empty(&self.id, "配置标识")?;
        ensure_non_empty(&self.name, "配置名称")?;
        validate_sample_rate(self.sample_rate_hz)?;
        validate_block_size(block_size)?;
        if self.ir_length_samples == 0 || self.ir_length_samples > MAX_IR_SAMPLES {
            return Err(BinauralRoomIrError::InvalidIrLength(self.ir_length_samples));
        }
        if self.convolution_mode != ConvolutionMode::DirectTimeDomain
            && (!self.partition_size.is_power_of_two() || self.partition_size < block_size)
        {
            return Err(BinauralRoomIrError::InvalidPartitionSize(
                self.partition_size,
            ));
        }
        if !self.rt60_seconds.is_finite()
            || self.rt60_seconds <= 0.0
            || self.rt60_seconds > MAX_RT60_SECONDS
        {
            return Err(BinauralRoomIrError::InvalidRt60(self.rt60_seconds));
        }
        if !self.pre_delay_ms.is_finite()
            || self.pre_delay_ms < 0.0
            || self.pre_delay_ms > MAX_PRE_DELAY_MS
        {
            return Err(BinauralRoomIrError::InvalidPreDelay(self.pre_delay_ms));
        }
        if !self.early_reflection_ratio.is_finite()
            || !(0.0..=1.0).contains(&self.early_reflection_ratio)
        {
            return Err(BinauralRoomIrError::InvalidEarlyReflectionRatio(
                self.early_reflection_ratio,
            ));
        }
        Ok(())
    }

    pub fn partition_count(&self) -> usize {
        match self.convolution_mode {
            ConvolutionMode::DirectTimeDomain => 1,
            ConvolutionMode::UniformPartitioned => {
                self.ir_length_samples.div_ceil(self.partition_size)
            }
            ConvolutionMode::NonUniformPartitioned => {
                let mut remaining = self.ir_length_samples;
                let mut step = self.partition_size;
                let mut count = 0usize;
                while remaining > 0 {
                    let take = step.min(remaining);
                    remaining -= take;
                    count += 1;
                    if step < self.partition_size * 8 {
                        step = step.saturating_mul(2);
                    }
                }
                count
            }
        }
    }

    pub fn algorithmic_latency_ms(&self) -> f64 {
        let base_samples = match self.convolution_mode {
            ConvolutionMode::DirectTimeDomain => 0.0,
            ConvolutionMode::UniformPartitioned | ConvolutionMode::NonUniformPartitioned => {
                self.partition_size as f64
            }
        };
        let conv_ms = (base_samples / self.sample_rate_hz as f64) * 1000.0;
        conv_ms + self.pre_delay_ms
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalCoord {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance_m: f64,
}

impl SphericalCoord {
    pub fn validate(&self) -> Result<(), BinauralRoomIrError> {
        if !self.azimuth_deg.is_finite() || !(-180.0..=180.0).contains(&self.azimuth_deg) {
            return Err(BinauralRoomIrError::InvalidAzimuth(self.azimuth_deg));
        }
        if !self.elevation_deg.is_finite() || !(-90.0..=90.0).contains(&self.elevation_deg) {
            return Err(BinauralRoomIrError::InvalidElevation(self.elevation_deg));
        }
        if !self.distance_m.is_finite()
            || self.distance_m <= 0.0
            || self.distance_m > MAX_DISTANCE_METERS
        {
            return Err(BinauralRoomIrError::InvalidDistance(self.distance_m));
        }
        Ok(())
    }

    pub fn to_unit_vector(&self) -> [f64; 3] {
        let az = self.azimuth_deg * PI / 180.0;
        let el = self.elevation_deg * PI / 180.0;
        let cos_el = el.cos();
        [cos_el * az.sin(), el.sin(), cos_el * az.cos()]
    }

    pub fn from_unit_vector(vec: [f64; 3], distance_m: f64) -> Self {
        let norm = (vec[0] * vec[0] + vec[1] * vec[1] + vec[2] * vec[2]).sqrt();
        if norm <= 1e-12 {
            return Self {
                azimuth_deg: 0.0,
                elevation_deg: 0.0,
                distance_m,
            };
        }
        let x = vec[0] / norm;
        let y = (vec[1] / norm).clamp(-1.0, 1.0);
        let z = vec[2] / norm;
        let az = x.atan2(z) * 180.0 / PI;
        let el = y.asin() * 180.0 / PI;
        Self {
            azimuth_deg: normalize_azimuth_deg(az),
            elevation_deg: el.clamp(-90.0, 90.0),
            distance_m,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadPoseEuler {
    pub yaw_deg: f64,
    pub pitch_deg: f64,
    pub roll_deg: f64,
}

impl HeadPoseEuler {
    pub fn identity() -> Self {
        Self {
            yaw_deg: 0.0,
            pitch_deg: 0.0,
            roll_deg: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), BinauralRoomIrError> {
        if !self.yaw_deg.is_finite() || !(-180.0..=180.0).contains(&self.yaw_deg) {
            return Err(BinauralRoomIrError::InvalidAngleDeg(self.yaw_deg));
        }
        if !self.pitch_deg.is_finite() || !(-90.0..=90.0).contains(&self.pitch_deg) {
            return Err(BinauralRoomIrError::InvalidAngleDeg(self.pitch_deg));
        }
        if !self.roll_deg.is_finite() || !(-180.0..=180.0).contains(&self.roll_deg) {
            return Err(BinauralRoomIrError::InvalidAngleDeg(self.roll_deg));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadQuaternion {
    pub w: f64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl HeadQuaternion {
    pub fn identity() -> Self {
        Self {
            w: 1.0,
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }

    pub fn normalized(&self) -> Result<Self, BinauralRoomIrError> {
        if !self.w.is_finite() || !self.x.is_finite() || !self.y.is_finite() || !self.z.is_finite()
        {
            return Err(BinauralRoomIrError::InvalidQuaternion);
        }
        let norm_sq = self.w * self.w + self.x * self.x + self.y * self.y + self.z * self.z;
        if norm_sq <= 1e-12 || !norm_sq.is_finite() {
            return Err(BinauralRoomIrError::InvalidQuaternion);
        }
        let inv = 1.0 / norm_sq.sqrt();
        Ok(Self {
            w: self.w * inv,
            x: self.x * inv,
            y: self.y * inv,
            z: self.z * inv,
        })
    }

    pub fn conjugate(&self) -> Self {
        Self {
            w: self.w,
            x: -self.x,
            y: -self.y,
            z: -self.z,
        }
    }

    pub fn multiply(&self, rhs: &Self) -> Self {
        Self {
            w: self.w * rhs.w - self.x * rhs.x - self.y * rhs.y - self.z * rhs.z,
            x: self.w * rhs.x + self.x * rhs.w + self.y * rhs.z - self.z * rhs.y,
            y: self.w * rhs.y - self.x * rhs.z + self.y * rhs.w + self.z * rhs.x,
            z: self.w * rhs.z + self.x * rhs.y - self.y * rhs.x + self.z * rhs.w,
        }
    }

    pub fn from_euler(pose: &HeadPoseEuler) -> Result<Self, BinauralRoomIrError> {
        pose.validate()?;
        let half_yaw = pose.yaw_deg * PI / 360.0;
        let half_pitch = pose.pitch_deg * PI / 360.0;
        let half_roll = pose.roll_deg * PI / 360.0;
        let q_yaw = Self {
            w: half_yaw.cos(),
            x: 0.0,
            y: half_yaw.sin(),
            z: 0.0,
        };
        let q_pitch = Self {
            w: half_pitch.cos(),
            x: half_pitch.sin(),
            y: 0.0,
            z: 0.0,
        };
        let q_roll = Self {
            w: half_roll.cos(),
            x: 0.0,
            y: 0.0,
            z: half_roll.sin(),
        };
        q_yaw.multiply(&q_pitch).multiply(&q_roll).normalized()
    }

    pub fn rotate_vector(&self, vec: [f64; 3]) -> [f64; 3] {
        let p = Self {
            w: 0.0,
            x: vec[0],
            y: vec[1],
            z: vec[2],
        };
        let rotated = self.multiply(&p).multiply(&self.conjugate());
        [rotated.x, rotated.y, rotated.z]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadTrackingConfig {
    pub enabled: bool,
    pub smoothing_alpha: f64,
    pub drift_clamp_deg_per_sec: f64,
    pub sensor_latency_ms: f64,
    pub prediction_horizon_ms: f64,
    pub max_yaw_deg: f64,
    pub max_pitch_deg: f64,
    pub max_roll_deg: f64,
    pub recenter_offset: HeadPoseEuler,
}

impl HeadTrackingConfig {
    pub fn validate(&self) -> Result<(), BinauralRoomIrError> {
        if !self.smoothing_alpha.is_finite() || !(0.0..=1.0).contains(&self.smoothing_alpha) {
            return Err(BinauralRoomIrError::InvalidSmoothingFactor(
                self.smoothing_alpha,
            ));
        }
        if !self.drift_clamp_deg_per_sec.is_finite() || self.drift_clamp_deg_per_sec < 0.0 {
            return Err(BinauralRoomIrError::InvalidDriftClamp(
                self.drift_clamp_deg_per_sec,
            ));
        }
        if !self.sensor_latency_ms.is_finite()
            || !(0.0..=MAX_SENSOR_LATENCY_MS).contains(&self.sensor_latency_ms)
        {
            return Err(BinauralRoomIrError::InvalidLatencyMs(
                self.sensor_latency_ms,
            ));
        }
        if !self.prediction_horizon_ms.is_finite()
            || !(0.0..=MAX_PREDICTION_MS).contains(&self.prediction_horizon_ms)
        {
            return Err(BinauralRoomIrError::InvalidLatencyMs(
                self.prediction_horizon_ms,
            ));
        }
        if !self.max_yaw_deg.is_finite() || !(0.0..=180.0).contains(&self.max_yaw_deg) {
            return Err(BinauralRoomIrError::InvalidAngleDeg(self.max_yaw_deg));
        }
        if !self.max_pitch_deg.is_finite() || !(0.0..=90.0).contains(&self.max_pitch_deg) {
            return Err(BinauralRoomIrError::InvalidAngleDeg(self.max_pitch_deg));
        }
        if !self.max_roll_deg.is_finite() || !(0.0..=180.0).contains(&self.max_roll_deg) {
            return Err(BinauralRoomIrError::InvalidAngleDeg(self.max_roll_deg));
        }
        self.recenter_offset.validate()?;
        Ok(())
    }

    pub fn compensate_pose(
        &self,
        raw_pose: HeadPoseEuler,
        previous_pose: HeadPoseEuler,
        angular_velocity_dps: HeadPoseEuler,
    ) -> Result<HeadPoseEuler, BinauralRoomIrError> {
        raw_pose.validate()?;
        previous_pose.validate()?;
        if !self.enabled {
            return Ok(HeadPoseEuler::identity());
        }
        let horizon_s = self.prediction_horizon_ms / 1000.0;
        let predicted_yaw = raw_pose.yaw_deg + angular_velocity_dps.yaw_deg * horizon_s;
        let predicted_pitch = raw_pose.pitch_deg + angular_velocity_dps.pitch_deg * horizon_s;
        let predicted_roll = raw_pose.roll_deg + angular_velocity_dps.roll_deg * horizon_s;

        let alpha = self.smoothing_alpha;
        let smooth_yaw = previous_pose.yaw_deg + (predicted_yaw - previous_pose.yaw_deg) * alpha;
        let smooth_pitch =
            previous_pose.pitch_deg + (predicted_pitch - previous_pose.pitch_deg) * alpha;
        let smooth_roll =
            previous_pose.roll_deg + (predicted_roll - previous_pose.roll_deg) * alpha;

        let yaw = normalize_azimuth_deg(smooth_yaw - self.recenter_offset.yaw_deg)
            .clamp(-self.max_yaw_deg, self.max_yaw_deg);
        let pitch = (smooth_pitch - self.recenter_offset.pitch_deg)
            .clamp(-self.max_pitch_deg, self.max_pitch_deg);
        let roll = normalize_azimuth_deg(smooth_roll - self.recenter_offset.roll_deg)
            .clamp(-self.max_roll_deg, self.max_roll_deg);

        Ok(HeadPoseEuler {
            yaw_deg: yaw,
            pitch_deg: pitch,
            roll_deg: roll,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EarRouteGain {
    pub left_gain: f64,
    pub right_gain: f64,
    pub itd_samples: f64,
    pub ild_db: f64,
    pub distance_attenuation_db: f64,
    pub crossfeed_ratio: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BinauralRouteNode {
    pub source_id: String,
    pub profile_id: String,
    pub coord: SphericalCoord,
    pub trim_gain_db: f64,
    pub crossfeed_ratio: f64,
    pub muted: bool,
    pub bypass_head_tracking: bool,
}

impl BinauralRouteNode {
    pub fn validate(&self) -> Result<(), BinauralRoomIrError> {
        ensure_non_empty(&self.source_id, "声源标识")?;
        ensure_non_empty(&self.profile_id, "配置标识")?;
        self.coord.validate()?;
        if !self.trim_gain_db.is_finite()
            || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&self.trim_gain_db)
        {
            return Err(BinauralRoomIrError::InvalidGainDb(self.trim_gain_db));
        }
        if !self.crossfeed_ratio.is_finite() || !(0.0..=1.0).contains(&self.crossfeed_ratio) {
            return Err(BinauralRoomIrError::InvalidCrossfeed(self.crossfeed_ratio));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompiledBinauralRoute {
    pub source_id: String,
    pub profile_id: String,
    pub compensated_coord: SphericalCoord,
    pub ear_gain: EarRouteGain,
    pub effective_latency_ms: f64,
    pub partition_count: usize,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BinauralRoutingPlan {
    pub spec_id: String,
    pub sample_rate_hz: u32,
    pub total_active_sources: usize,
    pub max_route_latency_ms: f64,
    pub total_partitions: usize,
    pub applied_pose: HeadPoseEuler,
    pub routes: BTreeMap<String, CompiledBinauralRoute>,
    pub digest_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BinauralRoomIrSpec {
    pub spec_id: String,
    pub sample_rate_hz: u32,
    pub block_size: usize,
    pub latency_budget_ms: f64,
    pub head_tracking: HeadTrackingConfig,
    pub profiles: BTreeMap<String, RoomIrProfile>,
    pub routes: BTreeMap<String, BinauralRouteNode>,
}

impl BinauralRoomIrSpec {
    pub fn validate(&self) -> Result<(), BinauralRoomIrError> {
        ensure_non_empty(&self.spec_id, "规范标识")?;
        validate_sample_rate(self.sample_rate_hz)?;
        validate_block_size(self.block_size)?;
        if !self.latency_budget_ms.is_finite() || self.latency_budget_ms <= 0.0 {
            return Err(BinauralRoomIrError::InvalidLatencyMs(
                self.latency_budget_ms,
            ));
        }
        self.head_tracking.validate()?;
        if self.profiles.is_empty() {
            return Err(BinauralRoomIrError::EmptyProfiles);
        }
        if self.routes.is_empty() {
            return Err(BinauralRoomIrError::EmptyRoutes);
        }
        for (key, profile) in &self.profiles {
            if key != &profile.id {
                return Err(BinauralRoomIrError::DuplicateProfileId(profile.id.clone()));
            }
            profile.validate(self.block_size)?;
            if profile.sample_rate_hz != self.sample_rate_hz {
                return Err(BinauralRoomIrError::InvalidSampleRate(
                    profile.sample_rate_hz,
                ));
            }
        }
        for (key, node) in &self.routes {
            if key != &node.source_id {
                return Err(BinauralRoomIrError::DuplicateSourceId(
                    node.source_id.clone(),
                ));
            }
            node.validate()?;
            if !self.profiles.contains_key(&node.profile_id) {
                return Err(BinauralRoomIrError::UnknownProfileId(
                    node.profile_id.clone(),
                ));
            }
        }
        Ok(())
    }

    pub fn compile_plan(
        &self,
        raw_pose: HeadPoseEuler,
        previous_pose: HeadPoseEuler,
        angular_velocity_dps: HeadPoseEuler,
    ) -> Result<BinauralRoutingPlan, BinauralRoomIrError> {
        self.validate()?;
        let applied_pose =
            self.head_tracking
                .compensate_pose(raw_pose, previous_pose, angular_velocity_dps)?;
        let inv_head_q = HeadQuaternion::from_euler(&applied_pose)?.conjugate();

        let mut compiled_routes = BTreeMap::new();
        let mut total_active_sources = 0usize;
        let mut max_route_latency_ms = 0.0_f64;
        let mut total_partitions = 0usize;
        let mut hash = FNV_OFFSET_BASIS;

        hash = fnv1a_bytes(hash, self.spec_id.as_bytes());
        hash = fnv1a_u32(hash, self.sample_rate_hz);
        hash = fnv1a_f64(hash, applied_pose.yaw_deg);
        hash = fnv1a_f64(hash, applied_pose.pitch_deg);
        hash = fnv1a_f64(hash, applied_pose.roll_deg);

        for (source_id, node) in &self.routes {
            let profile = match self.profiles.get(&node.profile_id) {
                Some(p) => p,
                None => {
                    return Err(BinauralRoomIrError::UnknownProfileId(
                        node.profile_id.clone(),
                    ));
                }
            };
            let compensated_coord = if !node.bypass_head_tracking && self.head_tracking.enabled {
                let world_vec = node.coord.to_unit_vector();
                let ear_vec = inv_head_q.rotate_vector(world_vec);
                SphericalCoord::from_unit_vector(ear_vec, node.coord.distance_m)
            } else {
                node.coord
            };

            let ear_gain = compute_ear_gain(
                compensated_coord,
                node.trim_gain_db,
                node.crossfeed_ratio,
                node.muted,
                self.sample_rate_hz,
            );

            let tracking_latency = if !node.bypass_head_tracking && self.head_tracking.enabled {
                self.head_tracking.sensor_latency_ms
            } else {
                0.0
            };
            let effective_latency_ms = profile.algorithmic_latency_ms() + tracking_latency;
            if effective_latency_ms > self.latency_budget_ms {
                return Err(BinauralRoomIrError::BudgetExceeded {
                    actual_ms: effective_latency_ms,
                    limit_ms: self.latency_budget_ms,
                });
            }

            let partition_count = if node.muted {
                0
            } else {
                profile.partition_count()
            };
            let active = !node.muted;
            if active {
                total_active_sources += 1;
                total_partitions = total_partitions.saturating_add(partition_count);
                if effective_latency_ms > max_route_latency_ms {
                    max_route_latency_ms = effective_latency_ms;
                }
            }

            hash = fnv1a_bytes(hash, source_id.as_bytes());
            hash = fnv1a_bytes(hash, node.profile_id.as_bytes());
            hash = fnv1a_f64(hash, compensated_coord.azimuth_deg);
            hash = fnv1a_f64(hash, compensated_coord.elevation_deg);
            hash = fnv1a_f64(hash, ear_gain.left_gain);
            hash = fnv1a_f64(hash, ear_gain.right_gain);
            hash = fnv1a_f64(hash, ear_gain.itd_samples);
            hash = fnv1a_u32(hash, partition_count as u32);

            compiled_routes.insert(
                source_id.clone(),
                CompiledBinauralRoute {
                    source_id: source_id.clone(),
                    profile_id: node.profile_id.clone(),
                    compensated_coord,
                    ear_gain,
                    effective_latency_ms,
                    partition_count,
                    active,
                },
            );
        }

        Ok(BinauralRoutingPlan {
            spec_id: self.spec_id.clone(),
            sample_rate_hz: self.sample_rate_hz,
            total_active_sources,
            max_route_latency_ms,
            total_partitions,
            applied_pose,
            routes: compiled_routes,
            digest_fnv1a64: hash,
        })
    }
}

pub fn compute_ear_gain(
    coord: SphericalCoord,
    trim_gain_db: f64,
    crossfeed_ratio: f64,
    muted: bool,
    sample_rate_hz: u32,
) -> EarRouteGain {
    if muted {
        return EarRouteGain {
            left_gain: 0.0,
            right_gain: 0.0,
            itd_samples: 0.0,
            ild_db: 0.0,
            distance_attenuation_db: 0.0,
            crossfeed_ratio,
        };
    }

    let az_rad = coord.azimuth_deg * PI / 180.0;
    let el_rad = coord.elevation_deg * PI / 180.0;
    let lateral = az_rad.sin() * el_rad.cos();

    let theta = lateral.clamp(-1.0, 1.0).asin();
    let itd_seconds = (HEAD_RADIUS_METERS / SPEED_OF_SOUND_MPS) * (theta + theta.sin());
    let itd_samples = itd_seconds * sample_rate_hz as f64;

    let ild_db = lateral * 12.0;
    let distance_ratio = (coord.distance_m / REFERENCE_DISTANCE_METERS).max(0.25);
    let distance_attenuation_db = (-20.0 * distance_ratio.log10()).clamp(-40.0, 12.0);
    let total_linear = db_to_linear(trim_gain_db + distance_attenuation_db);

    let pan_angle = ((lateral + 1.0) * 0.5).clamp(0.0, 1.0) * (PI * 0.5);
    let raw_left = pan_angle.cos() * total_linear;
    let raw_right = pan_angle.sin() * total_linear;

    let cf = crossfeed_ratio.clamp(0.0, 1.0) * 0.35;
    let left_gain = raw_left * (1.0 - cf) + raw_right * cf;
    let right_gain = raw_right * (1.0 - cf) + raw_left * cf;

    EarRouteGain {
        left_gain,
        right_gain,
        itd_samples,
        ild_db,
        distance_attenuation_db,
        crossfeed_ratio,
    }
}

fn ensure_non_empty(value: &str, field: &str) -> Result<(), BinauralRoomIrError> {
    if value.trim().is_empty() {
        return Err(BinauralRoomIrError::EmptyName(field.to_string()));
    }
    Ok(())
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), BinauralRoomIrError> {
    if !(8_000..=192_000).contains(&sample_rate_hz) {
        return Err(BinauralRoomIrError::InvalidSampleRate(sample_rate_hz));
    }
    Ok(())
}

fn validate_block_size(block_size: usize) -> Result<(), BinauralRoomIrError> {
    if !block_size.is_power_of_two() || block_size == 0 || block_size > MAX_BLOCK_SIZE {
        return Err(BinauralRoomIrError::InvalidBlockSize(block_size));
    }
    Ok(())
}

fn normalize_azimuth_deg(deg: f64) -> f64 {
    let mut wrapped = (deg + 180.0).rem_euclid(360.0) - 180.0;
    if wrapped <= -180.0 {
        wrapped += 360.0;
    }
    wrapped
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn fnv1a_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv1a_u32(hash: u64, value: u32) -> u64 {
    fnv1a_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_f64(hash: u64, value: f64) -> u64 {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_bytes(hash, &normalized.to_bits().to_le_bytes())
}
