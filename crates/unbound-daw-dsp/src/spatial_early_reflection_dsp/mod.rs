use std::error::Error;
use std::fmt;

pub const EARLY_REFLECTION_TAP_COUNT: usize = 6;
pub const MAX_REFLECTION_BUFFER_LEN: usize = 32_768;
const REFLECTION_BUFFER_MASK: usize = MAX_REFLECTION_BUFFER_LEN - 1;
pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
pub const MIN_ROOM_DIMENSION_M: f64 = 2.0;
pub const MAX_ROOM_DIMENSION_M: f64 = 50.0;
pub const MIN_SPEED_OF_SOUND_MPS: f64 = 300.0;
pub const MAX_SPEED_OF_SOUND_MPS: f64 = 380.0;
pub const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
pub const MIN_WALL_ABSORPTION: f64 = 0.05;
pub const MAX_WALL_ABSORPTION: f64 = 0.98;
pub const DENORMAL_THRESHOLD_F64: f64 = 1.0e-20;
pub const DENORMAL_THRESHOLD_F32: f32 = 1.0e-20;
pub const MAX_ABS_SAMPLE_F64: f64 = 4.0;
pub const MAX_ABS_SAMPLE_F32: f32 = 4.0;
pub const BUDGET_DEGRADE_THRESHOLD_PERCENT: u64 = 85;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SpatialEarlyReflectionError {
    InvalidSampleRate { value: f64 },
    InvalidRoomDimension { axis: &'static str, value: f64 },
    InvalidSpeedOfSound { value: f64 },
    InvalidWallAbsorption { wall_index: usize, value: f64 },
    InvalidWetMix { value: f64 },
    InvalidLateSendScale { value: f64 },
    ChannelLengthMismatch { left_len: usize, right_len: usize },
}

impl SpatialEarlyReflectionError {
    pub const fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate { .. } => {
                "采样率非法，必须为有限数值且位于 8000 至 384000 Hz 之间"
            }
            Self::InvalidRoomDimension { .. } => {
                "房间尺寸非法，长宽高必须为有限数值且位于 2.0 至 50.0 米之间"
            }
            Self::InvalidSpeedOfSound { .. } => {
                "声速非法，必须为有限数值且位于 300.0 至 380.0 米/秒之间"
            }
            Self::InvalidWallAbsorption { .. } => {
                "墙面吸声系数非法，必须为有限数值且位于 0.05 至 0.98 之间"
            }
            Self::InvalidWetMix { .. } => {
                "早期反射干湿比非法，必须为有限数值且位于 0.0 至 1.0 之间"
            }
            Self::InvalidLateSendScale { .. } => {
                "后期混响发送缩放非法，必须为有限数值且位于 0.0 至 1.0 之间"
            }
            Self::ChannelLengthMismatch { .. } => {
                "左右声道缓冲长度不一致，无法执行立体声早期反射处理"
            }
        }
    }
}

impl fmt::Display for SpatialEarlyReflectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message_zh())
    }
}

impl Error for SpatialEarlyReflectionError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BinauralDistanceMode {
    Off,
    Near,
    Mid,
    Far,
}

impl BinauralDistanceMode {
    pub const fn wet_scale(self) -> f64 {
        match self {
            Self::Off => 0.0,
            Self::Near => 0.35,
            Self::Mid => 0.68,
            Self::Far => 1.0,
        }
    }

    pub const fn late_send_bonus(self) -> f64 {
        match self {
            Self::Off => 0.0,
            Self::Near => 0.40,
            Self::Mid => 0.72,
            Self::Far => 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EarlyReflectionQuality {
    FullSixWall,
    ReducedBilateral,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RtBudgetSpec {
    pub sample_rate_hz: u32,
    pub block_frames: usize,
    pub callback_period_micros: u32,
    pub spatial_subsystem_micros: u32,
    pub early_reflection_micros: u32,
}

pub const COMMERCIAL_EARLY_REFLECTION_BUDGETS: [RtBudgetSpec; 4] = [
    RtBudgetSpec {
        sample_rate_hz: 48_000,
        block_frames: 128,
        callback_period_micros: 2_667,
        spatial_subsystem_micros: 933,
        early_reflection_micros: 203,
    },
    RtBudgetSpec {
        sample_rate_hz: 48_000,
        block_frames: 64,
        callback_period_micros: 1_333,
        spatial_subsystem_micros: 466,
        early_reflection_micros: 101,
    },
    RtBudgetSpec {
        sample_rate_hz: 96_000,
        block_frames: 128,
        callback_period_micros: 1_333,
        spatial_subsystem_micros: 466,
        early_reflection_micros: 101,
    },
    RtBudgetSpec {
        sample_rate_hz: 96_000,
        block_frames: 64,
        callback_period_micros: 667,
        spatial_subsystem_micros: 233,
        early_reflection_micros: 50,
    },
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomGeometry {
    pub width_m: f64,
    pub depth_m: f64,
    pub height_m: f64,
}

impl Default for RoomGeometry {
    fn default() -> Self {
        Self {
            width_m: 6.0,
            depth_m: 8.0,
            height_m: 3.2,
        }
    }
}

impl RoomGeometry {
    pub fn validate(&self) -> Result<(), SpatialEarlyReflectionError> {
        let checks = [
            ("width_m", self.width_m),
            ("depth_m", self.depth_m),
            ("height_m", self.height_m),
        ];
        for (axis, dim) in checks {
            if !dim.is_finite() || !(MIN_ROOM_DIMENSION_M..=MAX_ROOM_DIMENSION_M).contains(&dim) {
                return Err(SpatialEarlyReflectionError::InvalidRoomDimension { axis, value: dim });
            }
        }
        Ok(())
    }

    pub fn volume_m3(&self) -> f64 {
        self.width_m * self.depth_m * self.height_m
    }

    pub fn surface_areas_m2(&self) -> [f64; EARLY_REFLECTION_TAP_COUNT] {
        let side = self.depth_m * self.height_m;
        let front_back = self.width_m * self.height_m;
        let floor_ceil = self.width_m * self.depth_m;
        [side, side, front_back, front_back, floor_ceil, floor_ceil]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallAbsorption {
    pub coefficients: [f64; EARLY_REFLECTION_TAP_COUNT],
}

impl Default for WallAbsorption {
    fn default() -> Self {
        Self {
            coefficients: [0.32, 0.32, 0.38, 0.36, 0.45, 0.28],
        }
    }
}

impl WallAbsorption {
    pub fn uniform(alpha: f64) -> Self {
        Self {
            coefficients: [alpha; EARLY_REFLECTION_TAP_COUNT],
        }
    }

    pub fn validate(&self) -> Result<(), SpatialEarlyReflectionError> {
        for (wall_index, &value) in self.coefficients.iter().enumerate() {
            if !value.is_finite() || !(MIN_WALL_ABSORPTION..=MAX_WALL_ABSORPTION).contains(&value) {
                return Err(SpatialEarlyReflectionError::InvalidWallAbsorption {
                    wall_index,
                    value,
                });
            }
        }
        Ok(())
    }

    pub fn weighted_average(&self, room: RoomGeometry) -> f64 {
        let areas = room.surface_areas_m2();
        let mut total_area = 0.0;
        let mut absorbed_area = 0.0;
        for i in 0..EARLY_REFLECTION_TAP_COUNT {
            total_area += areas[i];
            absorbed_area += areas[i] * self.coefficients[i];
        }
        if total_area <= 0.0 || !total_area.is_finite() {
            return 0.35;
        }
        (absorbed_area / total_area).clamp(MIN_WALL_ABSORPTION, MAX_WALL_ABSORPTION)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialRoomConfig {
    pub sample_rate_hz: f64,
    pub speed_of_sound_mps: f64,
    pub room: RoomGeometry,
    pub absorption: WallAbsorption,
    pub wet_mix: f64,
    pub late_send_scale: f64,
    pub distance_mode: BinauralDistanceMode,
    pub quality_mode: EarlyReflectionQuality,
}

impl Default for SpatialRoomConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            room: RoomGeometry::default(),
            absorption: WallAbsorption::default(),
            wet_mix: 0.38,
            late_send_scale: 0.65,
            distance_mode: BinauralDistanceMode::Mid,
            quality_mode: EarlyReflectionQuality::FullSixWall,
        }
    }
}

impl SpatialRoomConfig {
    pub fn validate(&self) -> Result<(), SpatialEarlyReflectionError> {
        if !self.sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz)
        {
            return Err(SpatialEarlyReflectionError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if !self.speed_of_sound_mps.is_finite()
            || !(MIN_SPEED_OF_SOUND_MPS..=MAX_SPEED_OF_SOUND_MPS).contains(&self.speed_of_sound_mps)
        {
            return Err(SpatialEarlyReflectionError::InvalidSpeedOfSound {
                value: self.speed_of_sound_mps,
            });
        }
        self.room.validate()?;
        self.absorption.validate()?;
        if !self.wet_mix.is_finite() || !(0.0..=1.0).contains(&self.wet_mix) {
            return Err(SpatialEarlyReflectionError::InvalidWetMix {
                value: self.wet_mix,
            });
        }
        if !self.late_send_scale.is_finite() || !(0.0..=1.0).contains(&self.late_send_scale) {
            return Err(SpatialEarlyReflectionError::InvalidLateSendScale {
                value: self.late_send_scale,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReflectionTap {
    pub wall_index: usize,
    pub delay_samples: usize,
    pub delay_ms: f64,
    pub gain_left: f64,
    pub gain_right: f64,
    pub active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReverbDecaySchedule {
    pub rt60_seconds: f64,
    pub pre_delay_ms: f64,
    pub pre_delay_samples: usize,
    pub crossover_ms: f64,
    pub late_send_gain: f64,
    pub high_damping_ratio: f64,
    pub mean_absorption: f64,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialBlockTelemetry {
    pub processed_frames: usize,
    pub sanitized_non_finite_count: u64,
    pub flushed_denormal_count: u64,
    pub peak_left: f64,
    pub peak_right: f64,
    pub active_tap_count: usize,
    pub quality_mode: EarlyReflectionQuality,
}

#[inline]
pub fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    if value == 0.0 || value.abs() < DENORMAL_THRESHOLD_F64 {
        return 0.0;
    }
    value.clamp(-MAX_ABS_SAMPLE_F64, MAX_ABS_SAMPLE_F64)
}

#[inline]
pub fn sanitize_f32(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    if value == 0.0 || value.abs() < DENORMAL_THRESHOLD_F32 {
        return 0.0;
    }
    value.clamp(-MAX_ABS_SAMPLE_F32, MAX_ABS_SAMPLE_F32)
}

#[inline]
fn sanitize_f64_with_stats(value: f64, non_finite: &mut u64, denormals: &mut u64) -> f64 {
    if !value.is_finite() {
        *non_finite += 1;
        return 0.0;
    }
    if value != 0.0 && value.abs() < DENORMAL_THRESHOLD_F64 {
        *denormals += 1;
        return 0.0;
    }
    if value == 0.0 {
        return 0.0;
    }
    value.clamp(-MAX_ABS_SAMPLE_F64, MAX_ABS_SAMPLE_F64)
}

fn fnv1a_update_u64(hash: &mut u64, value: u64) {
    let bytes = value.to_le_bytes();
    for byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn quantize_f64(value: f64, scale: f64) -> u64 {
    let normalized = if value.is_finite() { value } else { 0.0 };
    (normalized * scale).round() as i64 as u64
}

pub fn compute_taps_and_schedule(
    config: &SpatialRoomConfig,
) -> (
    [ReflectionTap; EARLY_REFLECTION_TAP_COUNT],
    ReverbDecaySchedule,
) {
    let wall_distances = [
        config.room.width_m * 0.55,
        config.room.width_m * 0.62,
        config.room.depth_m * 0.50,
        config.room.depth_m * 0.72,
        config.room.height_m * 0.85,
        config.room.height_m * 1.15,
    ];
    let pan_l = [0.85, 0.35, 0.65, 0.45, 0.58, 0.52];
    let pan_r = [0.35, 0.85, 0.60, 0.68, 0.55, 0.60];

    let mut taps = [ReflectionTap {
        wall_index: 0,
        delay_samples: 1,
        delay_ms: 0.0,
        gain_left: 0.0,
        gain_right: 0.0,
        active: false,
    }; EARLY_REFLECTION_TAP_COUNT];

    let max_delay_samples = (MAX_REFLECTION_BUFFER_LEN - 2) as f64;
    let mut min_delay_ms = f64::INFINITY;
    let mut max_delay_ms = 0.0_f64;

    for i in 0..EARLY_REFLECTION_TAP_COUNT {
        let path_m = wall_distances[i] * 2.0;
        let delay_sec = path_m / config.speed_of_sound_mps;
        let delay_ms = delay_sec * 1_000.0;
        let delay_samples = (delay_sec * config.sample_rate_hz)
            .round()
            .clamp(1.0, max_delay_samples) as usize;
        let reflectivity = (1.0 - config.absorption.coefficients[i]).clamp(0.02, 0.95);
        let dist_atten = 1.0 / (1.0 + 0.12 * path_m);
        let polarity = if i % 2 == 0 { 1.0 } else { -1.0 };
        let base_gain = reflectivity * 0.28 * dist_atten * polarity;
        let active = match config.quality_mode {
            EarlyReflectionQuality::FullSixWall => true,
            EarlyReflectionQuality::ReducedBilateral => i < 2,
        };
        if delay_ms < min_delay_ms {
            min_delay_ms = delay_ms;
        }
        if delay_ms > max_delay_ms {
            max_delay_ms = delay_ms;
        }
        taps[i] = ReflectionTap {
            wall_index: i,
            delay_samples,
            delay_ms,
            gain_left: sanitize_f64(base_gain * pan_l[i]),
            gain_right: sanitize_f64(base_gain * pan_r[i]),
            active,
        };
    }

    let volume = config.room.volume_m3();
    let mean_absorption = config.absorption.weighted_average(config.room);
    let areas = config.room.surface_areas_m2();
    let mut effective_absorption_area = 0.0;
    for i in 0..EARLY_REFLECTION_TAP_COUNT {
        effective_absorption_area += areas[i] * config.absorption.coefficients[i];
    }
    let raw_rt60 = if effective_absorption_area > 0.0 {
        0.161 * volume / effective_absorption_area
    } else {
        0.8
    };
    let rt60_seconds = raw_rt60.clamp(0.12, 8.0);
    let pre_delay_ms = if min_delay_ms.is_finite() {
        min_delay_ms.clamp(0.5, 120.0)
    } else {
        1.0
    };
    let pre_delay_samples = ((pre_delay_ms * 0.001) * config.sample_rate_hz)
        .round()
        .clamp(1.0, max_delay_samples) as usize;
    let crossover_ms = (max_delay_ms * 1.15).clamp(15.0, 200.0);
    let mean_reflectivity = (1.0 - mean_absorption).clamp(0.02, 0.95);
    let late_send_gain = sanitize_f64(
        (mean_reflectivity * config.late_send_scale * config.distance_mode.late_send_bonus())
            .clamp(0.0, 1.0),
    );
    let high_damping_ratio = (0.25 + mean_absorption * 0.70).clamp(0.15, 0.95);

    let mut hash = FNV1A_OFFSET_BASIS;
    fnv1a_update_u64(&mut hash, quantize_f64(config.room.width_m, 1_000.0));
    fnv1a_update_u64(&mut hash, quantize_f64(config.room.depth_m, 1_000.0));
    fnv1a_update_u64(&mut hash, quantize_f64(config.room.height_m, 1_000.0));
    fnv1a_update_u64(&mut hash, quantize_f64(config.speed_of_sound_mps, 1_000.0));
    for tap in &taps {
        fnv1a_update_u64(&mut hash, tap.wall_index as u64);
        fnv1a_update_u64(&mut hash, quantize_f64(tap.delay_ms, 10_000.0));
        fnv1a_update_u64(&mut hash, quantize_f64(tap.gain_left, 1_000_000.0));
        fnv1a_update_u64(&mut hash, quantize_f64(tap.gain_right, 1_000_000.0));
        fnv1a_update_u64(&mut hash, u64::from(tap.active));
    }
    fnv1a_update_u64(&mut hash, quantize_f64(rt60_seconds, 10_000.0));
    fnv1a_update_u64(&mut hash, quantize_f64(pre_delay_ms, 10_000.0));
    fnv1a_update_u64(&mut hash, quantize_f64(crossover_ms, 10_000.0));
    fnv1a_update_u64(&mut hash, quantize_f64(late_send_gain, 1_000_000.0));
    fnv1a_update_u64(&mut hash, quantize_f64(high_damping_ratio, 1_000_000.0));

    let schedule = ReverbDecaySchedule {
        rt60_seconds,
        pre_delay_ms,
        pre_delay_samples,
        crossover_ms,
        late_send_gain,
        high_damping_ratio,
        mean_absorption,
        fingerprint: hash,
    };

    (taps, schedule)
}

#[derive(Debug, Clone)]
pub struct SpatialEarlyReflectionDsp {
    config: SpatialRoomConfig,
    taps: [ReflectionTap; EARLY_REFLECTION_TAP_COUNT],
    schedule: ReverbDecaySchedule,
    buffer_l: Box<[f64]>,
    buffer_r: Box<[f64]>,
    write_pos: usize,
    active_tap_count: usize,
}

impl SpatialEarlyReflectionDsp {
    pub fn new(config: SpatialRoomConfig) -> Result<Self, SpatialEarlyReflectionError> {
        config.validate()?;
        let (taps, schedule) = compute_taps_and_schedule(&config);
        let active_tap_count = count_active_taps(&taps);
        Ok(Self {
            config,
            taps,
            schedule,
            buffer_l: vec![0.0; MAX_REFLECTION_BUFFER_LEN].into_boxed_slice(),
            buffer_r: vec![0.0; MAX_REFLECTION_BUFFER_LEN].into_boxed_slice(),
            write_pos: 0,
            active_tap_count,
        })
    }

    pub fn update_config(
        &mut self,
        config: SpatialRoomConfig,
    ) -> Result<(), SpatialEarlyReflectionError> {
        config.validate()?;
        let (taps, schedule) = compute_taps_and_schedule(&config);
        self.config = config;
        self.taps = taps;
        self.schedule = schedule;
        self.active_tap_count = count_active_taps(&self.taps);
        Ok(())
    }

    pub fn set_distance_mode(&mut self, mode: BinauralDistanceMode) {
        if self.config.distance_mode != mode {
            self.config.distance_mode = mode;
            let (taps, schedule) = compute_taps_and_schedule(&self.config);
            self.taps = taps;
            self.schedule = schedule;
        }
    }

    pub fn set_quality_mode(&mut self, mode: EarlyReflectionQuality) {
        if self.config.quality_mode != mode {
            self.config.quality_mode = mode;
            let (taps, schedule) = compute_taps_and_schedule(&self.config);
            self.taps = taps;
            self.schedule = schedule;
            self.active_tap_count = count_active_taps(&self.taps);
        }
    }

    pub fn apply_budget_degrade(
        &mut self,
        block_micros: u32,
        budget_micros: u32,
    ) -> EarlyReflectionQuality {
        if budget_micros == 0 {
            return self.config.quality_mode;
        }
        let lhs = u64::from(block_micros) * 100;
        let rhs = u64::from(budget_micros) * BUDGET_DEGRADE_THRESHOLD_PERCENT;
        if lhs > rhs {
            self.set_quality_mode(EarlyReflectionQuality::ReducedBilateral);
        }
        self.config.quality_mode
    }

    pub fn reset(&mut self) {
        self.buffer_l.fill(0.0);
        self.buffer_r.fill(0.0);
        self.write_pos = 0;
    }

    #[inline]
    pub fn process_sample(&mut self, left: f64, right: f64) -> (f64, f64) {
        let mut non_finite = 0_u64;
        let mut denormals = 0_u64;
        self.process_sample_internal(left, right, &mut non_finite, &mut denormals)
    }

    #[inline]
    fn process_sample_internal(
        &mut self,
        left: f64,
        right: f64,
        non_finite: &mut u64,
        denormals: &mut u64,
    ) -> (f64, f64) {
        let in_l = sanitize_f64_with_stats(left, non_finite, denormals);
        let in_r = sanitize_f64_with_stats(right, non_finite, denormals);

        self.buffer_l[self.write_pos] = in_l;
        self.buffer_r[self.write_pos] = in_r;

        let mut ref_l = 0.0;
        let mut ref_r = 0.0;

        let tap_limit = match self.config.quality_mode {
            EarlyReflectionQuality::FullSixWall => EARLY_REFLECTION_TAP_COUNT,
            EarlyReflectionQuality::ReducedBilateral => 2,
        };

        for tap in &self.taps[..tap_limit] {
            let read_idx = self.write_pos.wrapping_sub(tap.delay_samples) & REFLECTION_BUFFER_MASK;
            ref_l += self.buffer_l[read_idx] * tap.gain_left;
            ref_r += self.buffer_r[read_idx] * tap.gain_right;
        }

        self.write_pos = (self.write_pos + 1) & REFLECTION_BUFFER_MASK;

        let effective_wet = self.config.wet_mix * self.config.distance_mode.wet_scale();
        let out_l = sanitize_f64_with_stats(in_l + ref_l * effective_wet, non_finite, denormals);
        let out_r = sanitize_f64_with_stats(in_r + ref_r * effective_wet, non_finite, denormals);
        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<SpatialBlockTelemetry, SpatialEarlyReflectionError> {
        if left.len() != right.len() {
            return Err(SpatialEarlyReflectionError::ChannelLengthMismatch {
                left_len: left.len(),
                right_len: right.len(),
            });
        }
        let mut non_finite = 0_u64;
        let mut denormals = 0_u64;
        let mut peak_left = 0.0_f64;
        let mut peak_right = 0.0_f64;

        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) =
                self.process_sample_internal(*l, *r, &mut non_finite, &mut denormals);
            *l = out_l;
            *r = out_r;
            let abs_l = out_l.abs();
            let abs_r = out_r.abs();
            if abs_l > peak_left {
                peak_left = abs_l;
            }
            if abs_r > peak_right {
                peak_right = abs_r;
            }
        }

        Ok(SpatialBlockTelemetry {
            processed_frames: left.len(),
            sanitized_non_finite_count: non_finite,
            flushed_denormal_count: denormals,
            peak_left,
            peak_right,
            active_tap_count: self.active_tap_count,
            quality_mode: self.config.quality_mode,
        })
    }

    pub fn process_block_f32(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<SpatialBlockTelemetry, SpatialEarlyReflectionError> {
        if left.len() != right.len() {
            return Err(SpatialEarlyReflectionError::ChannelLengthMismatch {
                left_len: left.len(),
                right_len: right.len(),
            });
        }
        let mut non_finite = 0_u64;
        let mut denormals = 0_u64;
        let mut peak_left = 0.0_f64;
        let mut peak_right = 0.0_f64;

        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let in_l = sanitize_f32(*l);
            let in_r = sanitize_f32(*r);
            let (out_l, out_r) = self.process_sample_internal(
                f64::from(in_l),
                f64::from(in_r),
                &mut non_finite,
                &mut denormals,
            );
            let clamped_l = sanitize_f32(out_l as f32);
            let clamped_r = sanitize_f32(out_r as f32);
            *l = clamped_l;
            *r = clamped_r;
            let abs_l = f64::from(clamped_l.abs());
            let abs_r = f64::from(clamped_r.abs());
            if abs_l > peak_left {
                peak_left = abs_l;
            }
            if abs_r > peak_right {
                peak_right = abs_r;
            }
        }

        Ok(SpatialBlockTelemetry {
            processed_frames: left.len(),
            sanitized_non_finite_count: non_finite,
            flushed_denormal_count: denormals,
            peak_left,
            peak_right,
            active_tap_count: self.active_tap_count,
            quality_mode: self.config.quality_mode,
        })
    }

    pub fn config(&self) -> &SpatialRoomConfig {
        &self.config
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.config.sample_rate_hz
    }

    pub fn taps(&self) -> &[ReflectionTap; EARLY_REFLECTION_TAP_COUNT] {
        &self.taps
    }

    pub fn decay_schedule(&self) -> &ReverbDecaySchedule {
        &self.schedule
    }

    pub fn config_fingerprint(&self) -> u64 {
        self.schedule.fingerprint
    }

    pub fn quality_mode(&self) -> EarlyReflectionQuality {
        self.config.quality_mode
    }
}

fn count_active_taps(taps: &[ReflectionTap; EARLY_REFLECTION_TAP_COUNT]) -> usize {
    let mut count = 0;
    for tap in taps {
        if tap.active {
            count += 1;
        }
    }
    count
}

#[cfg(test)]
mod tests;
