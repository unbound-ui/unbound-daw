use std::f64::consts::PI;

pub const MAX_ATMOS_TOTAL_CHANNELS: usize = 128;
pub const MAX_SPEAKER_CHANNELS: usize = 16;
pub const MAX_SPATIAL_OBJECTS: usize = 16;
pub const MAX_TRAJECTORY_POINTS: usize = 16;
pub const ITD_DELAY_CAPACITY: usize = 256;
pub const DEFAULT_HEAD_RADIUS_M: f64 = 0.0875;
pub const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
pub const DENORMAL_THRESHOLD: f64 = 1e-20;
pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 192_000.0;
pub const BASE_DELAY_SAMPLES: f64 = 4.0;
const ITD_DELAY_MASK: usize = ITD_DELAY_CAPACITY - 1;
const SHADOW_ALPHA_MIN: f64 = 0.15;

#[derive(Debug, Clone, PartialEq)]
pub enum SpatialObjectBinauralError {
    InvalidSampleRate { value: f64 },
    InvalidHeadRadius { value: f64 },
    InvalidSpeedOfSound { value: f64 },
    InvalidSmoothingTauMs { value: f64 },
    InvalidAzimuthDeg { value: f64 },
    InvalidElevationDeg { value: f64 },
    InvalidDistanceM { value: f64 },
    InvalidCartesianCoord { axis: &'static str, value: f64 },
    InvalidSpread { value: f64 },
    InvalidGain { value: f64 },
    InvalidTrajectoryCount { count: usize },
    NonMonotonicTrajectoryTime { index: usize, value: f64 },
    ObjectSlotOutOfRange { slot: usize, max_slots: usize },
    BufferLengthMismatch { left_len: usize, right_len: usize },
}

impl SpatialObjectBinauralError {
    pub const fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate { .. } => {
                "采样率无效，必须为 8000 至 192000 赫兹之间的有限数值"
            }
            Self::InvalidHeadRadius { .. } => "球头半径无效，必须为 0.05 至 0.14 米之间的有限数值",
            Self::InvalidSpeedOfSound { .. } => "声速无效，必须为 300 至 380 米每秒之间的有限数值",
            Self::InvalidSmoothingTauMs { .. } => {
                "平滑时间常数无效，必须为 0.1 至 250 毫秒之间的有限数值"
            }
            Self::InvalidAzimuthDeg { .. } => "方位角无效，必须为 -180 至 180 度之间的有限数值",
            Self::InvalidElevationDeg { .. } => "仰角无效，必须为 -90 至 90 度之间的有限数值",
            Self::InvalidDistanceM { .. } => "距离无效，必须为 0.25 至 30 米之间的有限数值",
            Self::InvalidCartesianCoord { .. } => {
                "笛卡尔坐标分量无效，必须为 -1 至 1 之间的有限数值"
            }
            Self::InvalidSpread { .. } => "扩散度无效，必须为 0 至 1 之间的有限数值",
            Self::InvalidGain { .. } => "线性增益无效，必须为 0 至 4 之间的有限数值",
            Self::InvalidTrajectoryCount { .. } => "轨迹关键帧数量无效，必须为 1 至 16 个",
            Self::NonMonotonicTrajectoryTime { .. } => {
                "轨迹关键帧时间必须严格位于 0 至 1 之间且单调不减"
            }
            Self::ObjectSlotOutOfRange { .. } => "空间对象槽位编号超出固定池上限",
            Self::BufferLengthMismatch { .. } => "左右输出缓冲区长度不一致",
        }
    }
}

#[inline]
pub fn flush_denormal(value: f64) -> f64 {
    if value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

#[inline]
pub fn sanitize_sample(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    let normalized = if value == 0.0 { 0.0 } else { value };
    let flushed = flush_denormal(normalized);
    flushed.clamp(-8.0, 8.0)
}

#[inline]
pub fn sanitize_f32_sample(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    let normalized = if value == 0.0 { 0.0 } else { value };
    if normalized.abs() < 1e-20_f32 {
        0.0
    } else {
        normalized.clamp(-8.0_f32, 8.0_f32)
    }
}

#[inline]
pub fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

pub fn validate_sample_rate(sample_rate_hz: f64) -> Result<f64, SpatialObjectBinauralError> {
    if !sample_rate_hz.is_finite()
        || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        return Err(SpatialObjectBinauralError::InvalidSampleRate {
            value: sample_rate_hz,
        });
    }
    Ok(sample_rate_hz)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BinauralDistanceMode {
    Off,
    Near,
    Mid,
    Far,
}

impl BinauralDistanceMode {
    pub const fn crossfeed_blend(self) -> f64 {
        match self {
            Self::Off => 0.5,
            Self::Near => 0.08,
            Self::Mid => 0.16,
            Self::Far => 0.28,
        }
    }

    pub const fn air_damping_coeff(self) -> f64 {
        match self {
            Self::Off => 0.0,
            Self::Near => 0.04,
            Self::Mid => 0.12,
            Self::Far => 0.24,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalCoord {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance_m: f64,
}

impl Default for SphericalCoord {
    fn default() -> Self {
        Self {
            azimuth_deg: 0.0,
            elevation_deg: 0.0,
            distance_m: 1.0,
        }
    }
}

impl SphericalCoord {
    pub const fn new(azimuth_deg: f64, elevation_deg: f64, distance_m: f64) -> Self {
        Self {
            azimuth_deg,
            elevation_deg,
            distance_m,
        }
    }

    pub fn validate(&self) -> Result<Self, SpatialObjectBinauralError> {
        if !self.azimuth_deg.is_finite() || !(-180.0..=180.0).contains(&self.azimuth_deg) {
            return Err(SpatialObjectBinauralError::InvalidAzimuthDeg {
                value: self.azimuth_deg,
            });
        }
        if !self.elevation_deg.is_finite() || !(-90.0..=90.0).contains(&self.elevation_deg) {
            return Err(SpatialObjectBinauralError::InvalidElevationDeg {
                value: self.elevation_deg,
            });
        }
        if !self.distance_m.is_finite() || !(0.25..=30.0).contains(&self.distance_m) {
            return Err(SpatialObjectBinauralError::InvalidDistanceM {
                value: self.distance_m,
            });
        }
        Ok(Self {
            azimuth_deg: normalize_zero(self.azimuth_deg),
            elevation_deg: normalize_zero(self.elevation_deg),
            distance_m: self.distance_m,
        })
    }

    pub fn to_cartesian(&self) -> CartesianCoord {
        let theta = self.azimuth_deg.to_radians();
        let phi = self.elevation_deg.to_radians();
        let cos_phi = phi.cos();
        CartesianCoord {
            x: normalize_zero((cos_phi * theta.sin()).clamp(-1.0, 1.0)),
            y: normalize_zero((cos_phi * theta.cos()).clamp(-1.0, 1.0)),
            z: normalize_zero(phi.sin().clamp(-1.0, 1.0)),
        }
    }

    pub fn distance_gain(&self) -> f64 {
        let d = if self.distance_m.is_finite() {
            self.distance_m.clamp(0.25, 30.0)
        } else {
            1.0
        };
        (1.0 / (0.5 + 0.5 * d)).clamp(0.08, 1.6)
    }

    pub fn interpolate_shortest_arc(start: Self, end: Self, t: f64) -> Self {
        let alpha = if t.is_finite() {
            t.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let mut delta_az = end.azimuth_deg - start.azimuth_deg;
        while delta_az > 180.0 {
            delta_az -= 360.0;
        }
        while delta_az < -180.0 {
            delta_az += 360.0;
        }
        let mut az = start.azimuth_deg + delta_az * alpha;
        while az > 180.0 {
            az -= 360.0;
        }
        while az < -180.0 {
            az += 360.0;
        }
        let el = (start.elevation_deg + (end.elevation_deg - start.elevation_deg) * alpha)
            .clamp(-90.0, 90.0);
        let dist =
            (start.distance_m + (end.distance_m - start.distance_m) * alpha).clamp(0.25, 30.0);
        Self {
            azimuth_deg: normalize_zero(az),
            elevation_deg: normalize_zero(el),
            distance_m: dist,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CartesianCoord {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Default for CartesianCoord {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 1.0,
            z: 0.0,
        }
    }
}

impl CartesianCoord {
    pub fn validate(&self) -> Result<Self, SpatialObjectBinauralError> {
        if !self.x.is_finite() || !(-1.0..=1.0).contains(&self.x) {
            return Err(SpatialObjectBinauralError::InvalidCartesianCoord {
                axis: "x",
                value: self.x,
            });
        }
        if !self.y.is_finite() || !(-1.0..=1.0).contains(&self.y) {
            return Err(SpatialObjectBinauralError::InvalidCartesianCoord {
                axis: "y",
                value: self.y,
            });
        }
        if !self.z.is_finite() || !(-1.0..=1.0).contains(&self.z) {
            return Err(SpatialObjectBinauralError::InvalidCartesianCoord {
                axis: "z",
                value: self.z,
            });
        }
        Ok(Self {
            x: normalize_zero(self.x),
            y: normalize_zero(self.y),
            z: normalize_zero(self.z),
        })
    }

    pub fn to_spherical(&self, distance_m: f64) -> SphericalCoord {
        let x = if self.x.is_finite() { self.x } else { 0.0 };
        let y = if self.y.is_finite() { self.y } else { 1.0 };
        let z = if self.z.is_finite() { self.z } else { 0.0 };
        let horiz = (x * x + y * y).sqrt();
        let azimuth_deg = if horiz < 1e-12 {
            0.0
        } else {
            x.atan2(y).to_degrees().clamp(-180.0, 180.0)
        };
        let radius = (horiz * horiz + z * z).sqrt();
        let elevation_deg = if radius < 1e-12 {
            0.0
        } else {
            (z / radius).clamp(-1.0, 1.0).asin().to_degrees()
        };
        let safe_dist = if distance_m.is_finite() {
            distance_m.clamp(0.25, 30.0)
        } else {
            1.0
        };
        SphericalCoord {
            azimuth_deg: normalize_zero(azimuth_deg),
            elevation_deg: normalize_zero(elevation_deg),
            distance_m: safe_dist,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BinauralParamsConfig {
    pub head_radius_m: f64,
    pub speed_of_sound_mps: f64,
    pub smoothing_tau_ms: f64,
}

impl Default for BinauralParamsConfig {
    fn default() -> Self {
        Self {
            head_radius_m: DEFAULT_HEAD_RADIUS_M,
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            smoothing_tau_ms: 8.0,
        }
    }
}

impl BinauralParamsConfig {
    pub fn validate(&self) -> Result<(), SpatialObjectBinauralError> {
        if !self.head_radius_m.is_finite() || !(0.05..=0.14).contains(&self.head_radius_m) {
            return Err(SpatialObjectBinauralError::InvalidHeadRadius {
                value: self.head_radius_m,
            });
        }
        if !self.speed_of_sound_mps.is_finite()
            || !(300.0..=380.0).contains(&self.speed_of_sound_mps)
        {
            return Err(SpatialObjectBinauralError::InvalidSpeedOfSound {
                value: self.speed_of_sound_mps,
            });
        }
        if !self.smoothing_tau_ms.is_finite() || !(0.1..=250.0).contains(&self.smoothing_tau_ms) {
            return Err(SpatialObjectBinauralError::InvalidSmoothingTauMs {
                value: self.smoothing_tau_ms,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BinauralCues {
    pub itd_seconds: f64,
    pub delay_samples_l: f64,
    pub delay_samples_r: f64,
    pub gain_l: f64,
    pub gain_r: f64,
    pub shadow_alpha_l: f64,
    pub shadow_alpha_r: f64,
}

#[inline]
pub fn woodworth_itd_seconds(coord: SphericalCoord, config: &BinauralParamsConfig) -> f64 {
    let theta = coord.azimuth_deg.to_radians();
    let phi = coord.elevation_deg.to_radians();
    let sin_alpha = (phi.cos() * theta.sin()).clamp(-1.0, 1.0);
    let alpha = sin_alpha.asin();
    (config.head_radius_m / config.speed_of_sound_mps) * (sin_alpha + alpha)
}

#[inline]
pub fn compute_binaural_cues(
    coord: SphericalCoord,
    spread: f64,
    gain_linear: f64,
    mode: BinauralDistanceMode,
    sample_rate_hz: f64,
    config: &BinauralParamsConfig,
) -> BinauralCues {
    let safe_spread = if spread.is_finite() {
        spread.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let safe_gain = if gain_linear.is_finite() {
        gain_linear.clamp(0.0, 4.0)
    } else {
        0.0
    };
    let focus = 1.0 - safe_spread * 0.85;
    let itd_sec = woodworth_itd_seconds(coord, config) * focus;
    let itd_samples = (itd_sec * sample_rate_hz).clamp(
        -((ITD_DELAY_CAPACITY / 4) as f64),
        (ITD_DELAY_CAPACITY / 4) as f64,
    );

    let (delay_samples_l, delay_samples_r) = if itd_samples >= 0.0 {
        (BASE_DELAY_SAMPLES + itd_samples, BASE_DELAY_SAMPLES)
    } else {
        (BASE_DELAY_SAMPLES, BASE_DELAY_SAMPLES - itd_samples)
    };

    let theta = coord.azimuth_deg.to_radians();
    let phi = coord.elevation_deg.to_radians();
    let lateral = (phi.cos() * theta.sin()).clamp(-1.0, 1.0) * focus;

    let pan_angle = (lateral + 1.0) * 0.25 * PI;
    let base_l = pan_angle.cos();
    let base_r = pan_angle.sin();

    let blend = (mode.crossfeed_blend() * (0.35 + 0.65 * safe_spread)).clamp(0.0, 0.5);
    let dist_gain = coord.distance_gain();
    let mono_ref = 0.5 * (base_l + base_r);
    let gain_l =
        ((base_l * (1.0 - blend) + mono_ref * blend) * dist_gain * safe_gain).clamp(0.0, 4.0);
    let gain_r =
        ((base_r * (1.0 - blend) + mono_ref * blend) * dist_gain * safe_gain).clamp(0.0, 4.0);

    let shadow_alpha_l = ((1.0 + SHADOW_ALPHA_MIN * 0.5)
        - (1.0 - SHADOW_ALPHA_MIN * 0.5) * lateral)
        .clamp(SHADOW_ALPHA_MIN, 2.0);
    let shadow_alpha_r = ((1.0 + SHADOW_ALPHA_MIN * 0.5)
        + (1.0 - SHADOW_ALPHA_MIN * 0.5) * lateral)
        .clamp(SHADOW_ALPHA_MIN, 2.0);

    BinauralCues {
        itd_seconds: normalize_zero(itd_sec),
        delay_samples_l,
        delay_samples_r,
        gain_l: flush_denormal(gain_l),
        gain_r: flush_denormal(gain_r),
        shadow_alpha_l,
        shadow_alpha_r,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrajectoryKeyframe {
    pub time_norm: f64,
    pub coord: SphericalCoord,
    pub spread: f64,
    pub gain_linear: f64,
}

impl Default for TrajectoryKeyframe {
    fn default() -> Self {
        Self {
            time_norm: 0.0,
            coord: SphericalCoord::default(),
            spread: 0.0,
            gain_linear: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialTrajectory {
    points: [TrajectoryKeyframe; MAX_TRAJECTORY_POINTS],
    len: usize,
}

impl Default for SpatialTrajectory {
    fn default() -> Self {
        Self::single(TrajectoryKeyframe::default())
    }
}

impl SpatialTrajectory {
    pub const fn single(point: TrajectoryKeyframe) -> Self {
        let mut points = [TrajectoryKeyframe {
            time_norm: 0.0,
            coord: SphericalCoord {
                azimuth_deg: 0.0,
                elevation_deg: 0.0,
                distance_m: 1.0,
            },
            spread: 0.0,
            gain_linear: 1.0,
        }; MAX_TRAJECTORY_POINTS];
        points[0] = point;
        Self { points, len: 1 }
    }

    pub fn from_slice(
        keyframes: &[TrajectoryKeyframe],
    ) -> Result<Self, SpatialObjectBinauralError> {
        if keyframes.is_empty() || keyframes.len() > MAX_TRAJECTORY_POINTS {
            return Err(SpatialObjectBinauralError::InvalidTrajectoryCount {
                count: keyframes.len(),
            });
        }
        let mut points = [TrajectoryKeyframe::default(); MAX_TRAJECTORY_POINTS];
        let mut prev_t = -1.0;
        for (idx, kf) in keyframes.iter().enumerate() {
            if !kf.time_norm.is_finite()
                || !(0.0..=1.0).contains(&kf.time_norm)
                || kf.time_norm < prev_t
            {
                return Err(SpatialObjectBinauralError::NonMonotonicTrajectoryTime {
                    index: idx,
                    value: kf.time_norm,
                });
            }
            let valid_coord = kf.coord.validate()?;
            if !kf.spread.is_finite() || !(0.0..=1.0).contains(&kf.spread) {
                return Err(SpatialObjectBinauralError::InvalidSpread { value: kf.spread });
            }
            if !kf.gain_linear.is_finite() || !(0.0..=4.0).contains(&kf.gain_linear) {
                return Err(SpatialObjectBinauralError::InvalidGain {
                    value: kf.gain_linear,
                });
            }
            points[idx] = TrajectoryKeyframe {
                time_norm: kf.time_norm,
                coord: valid_coord,
                spread: kf.spread,
                gain_linear: kf.gain_linear,
            };
            prev_t = kf.time_norm;
        }
        Ok(Self {
            points,
            len: keyframes.len(),
        })
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn sample_at(&self, time_norm: f64) -> TrajectoryKeyframe {
        if self.len == 0 {
            return TrajectoryKeyframe::default();
        }
        if self.len == 1 {
            return self.points[0];
        }
        let t = if time_norm.is_finite() {
            time_norm.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if t <= self.points[0].time_norm {
            return self.points[0];
        }
        let last_idx = self.len - 1;
        if t >= self.points[last_idx].time_norm {
            return self.points[last_idx];
        }
        let mut idx = 0;
        while idx < last_idx {
            let a = self.points[idx];
            let b = self.points[idx + 1];
            if t <= b.time_norm {
                let span = b.time_norm - a.time_norm;
                let u = if span > 1e-12 {
                    ((t - a.time_norm) / span).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                return TrajectoryKeyframe {
                    time_norm: t,
                    coord: SphericalCoord::interpolate_shortest_arc(a.coord, b.coord, u),
                    spread: a.spread + (b.spread - a.spread) * u,
                    gain_linear: a.gain_linear + (b.gain_linear - a.gain_linear) * u,
                };
            }
            idx += 1;
        }
        self.points[last_idx]
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    current: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, sample_rate_hz: f64, tau_ms: f64) -> Self {
        let coeff = Self::compute_coeff(sample_rate_hz, tau_ms);
        Self {
            current: flush_denormal(sanitize_sample(initial)),
            coeff,
        }
    }

    fn compute_coeff(sample_rate_hz: f64, tau_ms: f64) -> f64 {
        let tau_sec = (tau_ms * 0.001).max(0.0001);
        let c = (-1.0 / (sample_rate_hz * tau_sec)).exp();
        if c.is_finite() {
            c.clamp(0.0, 0.99999)
        } else {
            0.0
        }
    }

    fn set_tau(&mut self, sample_rate_hz: f64, tau_ms: f64) {
        self.coeff = Self::compute_coeff(sample_rate_hz, tau_ms);
    }

    fn reset(&mut self, value: f64) {
        self.current = flush_denormal(value);
    }

    #[inline]
    fn step(&mut self, target: f64) -> f64 {
        let safe_target = if target.is_finite() {
            target
        } else {
            self.current
        };
        let next = self.coeff * self.current + (1.0 - self.coeff) * safe_target;
        self.current = flush_denormal(next);
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
struct LagrangeDelayLine {
    buffer: [f64; ITD_DELAY_CAPACITY],
    write_pos: usize,
}

impl LagrangeDelayLine {
    const fn new() -> Self {
        Self {
            buffer: [0.0; ITD_DELAY_CAPACITY],
            write_pos: 0,
        }
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
    }

    #[inline]
    fn push_and_read(&mut self, input: f64, delay_samples: f64) -> f64 {
        let x = sanitize_sample(input);
        self.buffer[self.write_pos] = x;

        let max_delay = (ITD_DELAY_CAPACITY - 4) as f64;
        let clamped = if delay_samples.is_finite() {
            delay_samples.clamp(1.0, max_delay)
        } else {
            BASE_DELAY_SAMPLES
        };
        let d_int = clamped.floor() as usize;
        let u = clamped - clamped.floor();

        let i_m1 = self.write_pos.wrapping_sub(d_int.saturating_sub(1)) & ITD_DELAY_MASK;
        let i_0 = self.write_pos.wrapping_sub(d_int) & ITD_DELAY_MASK;
        let i_1 = self.write_pos.wrapping_sub(d_int + 1) & ITD_DELAY_MASK;
        let i_2 = self.write_pos.wrapping_sub(d_int + 2) & ITD_DELAY_MASK;

        let c_m1 = -u * (u - 1.0) * (u - 2.0) * (1.0 / 6.0);
        let c_0 = (u + 1.0) * (u - 1.0) * (u - 2.0) * 0.5;
        let c_1 = -(u + 1.0) * u * (u - 2.0) * 0.5;
        let c_2 = (u + 1.0) * u * (u - 1.0) * (1.0 / 6.0);

        let y = c_m1 * self.buffer[i_m1]
            + c_0 * self.buffer[i_0]
            + c_1 * self.buffer[i_1]
            + c_2 * self.buffer[i_2];

        self.write_pos = (self.write_pos + 1) & ITD_DELAY_MASK;
        sanitize_sample(y)
    }
}

#[derive(Debug, Clone, Copy)]
struct HeadShadowFilter {
    x1: f64,
    y1: f64,
}

impl HeadShadowFilter {
    const fn new() -> Self {
        Self { x1: 0.0, y1: 0.0 }
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    #[inline]
    fn process(
        &mut self,
        input: f64,
        alpha_ear: f64,
        sample_rate_hz: f64,
        config: &BinauralParamsConfig,
        damping_coeff: f64,
    ) -> f64 {
        let omega_0 = config.speed_of_sound_mps / config.head_radius_m;
        let k = (2.0 * sample_rate_hz) / omega_0;
        let inv_den = 1.0 / (k + 1.0);
        let b0 = (alpha_ear * k + 1.0) * inv_den;
        let b1 = (1.0 - alpha_ear * k) * inv_den;
        let a1 = (1.0 - k) * inv_den;

        let x = sanitize_sample(input);
        let raw_y = b0 * x + b1 * self.x1 - a1 * self.y1;
        let damped_y = raw_y * (1.0 - damping_coeff) + self.y1 * damping_coeff;
        self.x1 = x;
        self.y1 = sanitize_sample(damped_y);
        self.y1
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SpatialObjectBinauralVoice {
    sample_rate_hz: f64,
    config: BinauralParamsConfig,
    mode: BinauralDistanceMode,
    muted: bool,
    target_cues: BinauralCues,
    smooth_delay_l: OnePoleSmoother,
    smooth_delay_r: OnePoleSmoother,
    smooth_gain_l: OnePoleSmoother,
    smooth_gain_r: OnePoleSmoother,
    smooth_shadow_l: OnePoleSmoother,
    smooth_shadow_r: OnePoleSmoother,
    delay_l: LagrangeDelayLine,
    delay_r: LagrangeDelayLine,
    shadow_l: HeadShadowFilter,
    shadow_r: HeadShadowFilter,
}

impl SpatialObjectBinauralVoice {
    pub fn new(
        sample_rate_hz: f64,
        config: BinauralParamsConfig,
    ) -> Result<Self, SpatialObjectBinauralError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        config.validate()?;
        let mode = BinauralDistanceMode::Near;
        let initial_cues =
            compute_binaural_cues(SphericalCoord::default(), 0.0, 1.0, mode, sr, &config);
        Ok(Self {
            sample_rate_hz: sr,
            config,
            mode,
            muted: false,
            target_cues: initial_cues,
            smooth_delay_l: OnePoleSmoother::new(
                initial_cues.delay_samples_l,
                sr,
                config.smoothing_tau_ms,
            ),
            smooth_delay_r: OnePoleSmoother::new(
                initial_cues.delay_samples_r,
                sr,
                config.smoothing_tau_ms,
            ),
            smooth_gain_l: OnePoleSmoother::new(initial_cues.gain_l, sr, config.smoothing_tau_ms),
            smooth_gain_r: OnePoleSmoother::new(initial_cues.gain_r, sr, config.smoothing_tau_ms),
            smooth_shadow_l: OnePoleSmoother::new(
                initial_cues.shadow_alpha_l,
                sr,
                config.smoothing_tau_ms,
            ),
            smooth_shadow_r: OnePoleSmoother::new(
                initial_cues.shadow_alpha_r,
                sr,
                config.smoothing_tau_ms,
            ),
            delay_l: LagrangeDelayLine::new(),
            delay_r: LagrangeDelayLine::new(),
            shadow_l: HeadShadowFilter::new(),
            shadow_r: HeadShadowFilter::new(),
        })
    }

    pub fn set_sample_rate(
        &mut self,
        sample_rate_hz: f64,
    ) -> Result<(), SpatialObjectBinauralError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        self.sample_rate_hz = sr;
        let tau = self.config.smoothing_tau_ms;
        self.smooth_delay_l.set_tau(sr, tau);
        self.smooth_delay_r.set_tau(sr, tau);
        self.smooth_gain_l.set_tau(sr, tau);
        self.smooth_gain_r.set_tau(sr, tau);
        self.smooth_shadow_l.set_tau(sr, tau);
        self.smooth_shadow_r.set_tau(sr, tau);
        Ok(())
    }

    pub fn set_mode(&mut self, mode: BinauralDistanceMode) {
        self.mode = mode;
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
    }

    pub fn set_target(
        &mut self,
        coord: SphericalCoord,
        spread: f64,
        gain_linear: f64,
    ) -> Result<(), SpatialObjectBinauralError> {
        let valid_coord = coord.validate()?;
        if !spread.is_finite() || !(0.0..=1.0).contains(&spread) {
            return Err(SpatialObjectBinauralError::InvalidSpread { value: spread });
        }
        if !gain_linear.is_finite() || !(0.0..=4.0).contains(&gain_linear) {
            return Err(SpatialObjectBinauralError::InvalidGain { value: gain_linear });
        }
        self.target_cues = compute_binaural_cues(
            valid_coord,
            spread,
            gain_linear,
            self.mode,
            self.sample_rate_hz,
            &self.config,
        );
        Ok(())
    }

    pub fn set_target_unchecked(&mut self, coord: SphericalCoord, spread: f64, gain_linear: f64) {
        self.target_cues = compute_binaural_cues(
            coord,
            spread,
            gain_linear,
            self.mode,
            self.sample_rate_hz,
            &self.config,
        );
    }

    pub fn snap_smoothers(&mut self) {
        self.smooth_delay_l.reset(self.target_cues.delay_samples_l);
        self.smooth_delay_r.reset(self.target_cues.delay_samples_r);
        self.smooth_gain_l.reset(self.target_cues.gain_l);
        self.smooth_gain_r.reset(self.target_cues.gain_r);
        self.smooth_shadow_l.reset(self.target_cues.shadow_alpha_l);
        self.smooth_shadow_r.reset(self.target_cues.shadow_alpha_r);
    }

    pub fn reset(&mut self) {
        self.delay_l.reset();
        self.delay_r.reset();
        self.shadow_l.reset();
        self.shadow_r.reset();
        self.snap_smoothers();
    }

    pub fn target_cues(&self) -> BinauralCues {
        self.target_cues
    }

    pub fn current_delays(&self) -> (f64, f64) {
        (self.smooth_delay_l.current, self.smooth_delay_r.current)
    }

    pub fn current_gains(&self) -> (f64, f64) {
        (self.smooth_gain_l.current, self.smooth_gain_r.current)
    }

    #[inline]
    pub fn process_sample(&mut self, mono_input: f64) -> (f64, f64) {
        let dl = self.smooth_delay_l.step(self.target_cues.delay_samples_l);
        let dr = self.smooth_delay_r.step(self.target_cues.delay_samples_r);
        let gl = self.smooth_gain_l.step(self.target_cues.gain_l);
        let gr = self.smooth_gain_r.step(self.target_cues.gain_r);
        let sl = self.smooth_shadow_l.step(self.target_cues.shadow_alpha_l);
        let sr = self.smooth_shadow_r.step(self.target_cues.shadow_alpha_r);

        let x = if self.muted {
            0.0
        } else {
            sanitize_sample(mono_input)
        };
        let delayed_l = self.delay_l.push_and_read(x, dl);
        let delayed_r = self.delay_r.push_and_read(x, dr);

        let damp = self.mode.air_damping_coeff();
        let filtered_l =
            self.shadow_l
                .process(delayed_l, sl, self.sample_rate_hz, &self.config, damp);
        let filtered_r =
            self.shadow_r
                .process(delayed_r, sr, self.sample_rate_hz, &self.config, damp);

        (
            sanitize_sample(filtered_l * gl),
            sanitize_sample(filtered_r * gr),
        )
    }

    pub fn process_block_f32(
        &mut self,
        input: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), SpatialObjectBinauralError> {
        if out_left.len() != input.len() || out_right.len() != input.len() {
            return Err(SpatialObjectBinauralError::BufferLengthMismatch {
                left_len: out_left.len(),
                right_len: out_right.len(),
            });
        }
        for i in 0..input.len() {
            let (l, r) = self.process_sample(input[i] as f64);
            out_left[i] = sanitize_f32_sample(l as f32);
            out_right[i] = sanitize_f32_sample(r as f32);
        }
        Ok(())
    }

    pub fn process_trajectory_block_f32(
        &mut self,
        trajectory: &SpatialTrajectory,
        t_start: f64,
        t_end: f64,
        input: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), SpatialObjectBinauralError> {
        if out_left.len() != input.len() || out_right.len() != input.len() {
            return Err(SpatialObjectBinauralError::BufferLengthMismatch {
                left_len: out_left.len(),
                right_len: out_right.len(),
            });
        }
        let n = input.len();
        if n == 0 {
            return Ok(());
        }
        let denom = if n > 1 { (n - 1) as f64 } else { 1.0 };
        for i in 0..n {
            let u = (i as f64) / denom;
            let t = t_start + (t_end - t_start) * u;
            let kf = trajectory.sample_at(t);
            self.set_target_unchecked(kf.coord, kf.spread, kf.gain_linear);
            let (l, r) = self.process_sample(input[i] as f64);
            out_left[i] = sanitize_f32_sample(l as f32);
            out_right[i] = sanitize_f32_sample(r as f32);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SpatialObjectBinauralPool {
    voices: [SpatialObjectBinauralVoice; MAX_SPATIAL_OBJECTS],
    active: [bool; MAX_SPATIAL_OBJECTS],
}

impl SpatialObjectBinauralPool {
    pub fn new(
        sample_rate_hz: f64,
        config: BinauralParamsConfig,
    ) -> Result<Self, SpatialObjectBinauralError> {
        let proto = SpatialObjectBinauralVoice::new(sample_rate_hz, config)?;
        Ok(Self {
            voices: [proto; MAX_SPATIAL_OBJECTS],
            active: [false; MAX_SPATIAL_OBJECTS],
        })
    }

    pub fn set_voice_active(
        &mut self,
        slot: usize,
        enabled: bool,
    ) -> Result<(), SpatialObjectBinauralError> {
        if slot >= MAX_SPATIAL_OBJECTS {
            return Err(SpatialObjectBinauralError::ObjectSlotOutOfRange {
                slot,
                max_slots: MAX_SPATIAL_OBJECTS,
            });
        }
        self.active[slot] = enabled;
        Ok(())
    }

    pub fn voice_mut(
        &mut self,
        slot: usize,
    ) -> Result<&mut SpatialObjectBinauralVoice, SpatialObjectBinauralError> {
        if slot >= MAX_SPATIAL_OBJECTS {
            return Err(SpatialObjectBinauralError::ObjectSlotOutOfRange {
                slot,
                max_slots: MAX_SPATIAL_OBJECTS,
            });
        }
        Ok(&mut self.voices[slot])
    }

    pub fn reset_all(&mut self) {
        for voice in &mut self.voices {
            voice.reset();
        }
    }

    pub fn process_sum_block_f32(
        &mut self,
        inputs: &[&[f32]],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), SpatialObjectBinauralError> {
        if out_left.len() != out_right.len() {
            return Err(SpatialObjectBinauralError::BufferLengthMismatch {
                left_len: out_left.len(),
                right_len: out_right.len(),
            });
        }
        let frames = out_left.len();
        out_left.fill(0.0);
        out_right.fill(0.0);
        let count = inputs.len().min(MAX_SPATIAL_OBJECTS);
        for slot in 0..count {
            if !self.active[slot] {
                continue;
            }
            let src = inputs[slot];
            let n = frames.min(src.len());
            for i in 0..n {
                let (l, r) = self.voices[slot].process_sample(src[i] as f64);
                out_left[i] = sanitize_f32_sample(out_left[i] + l as f32);
                out_right[i] = sanitize_f32_sample(out_right[i] + r as f32);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
