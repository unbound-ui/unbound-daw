#[cfg(test)]
mod tests;

const MAX_TAPS: usize = 26;
const MAX_DELAY_SAMPLES: usize = 8192;
const DELAY_MASK: usize = MAX_DELAY_SAMPLES - 1;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_SPEED_OF_SOUND: f32 = 250.0;
const MAX_SPEED_OF_SOUND: f32 = 450.0;
const MIN_ROOM_DIM_M: f32 = 1.0;
const MAX_ROOM_DIM_M: f32 = 100.0;
const BOUNDARY_EPSILON_M: f32 = 0.01;
const MIN_DISTANCE_M: f32 = 0.05;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const PI: f32 = core::f32::consts::PI;
const TAU: f32 = core::f32::consts::TAU;
const FRAC_PI_2: f32 = core::f32::consts::FRAC_PI_2;
const FRAC_PI_4: f32 = core::f32::consts::FRAC_PI_4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EarlyReflectionsError {
    InvalidSampleRate,
    InvalidSpeedOfSound,
    InvalidRoomDimension,
    InvalidAbsorption,
    SourceOutsideRoom,
    ListenerOutsideRoom,
    InvalidParameter,
    InvalidReflectionOrder,
    BufferLengthMismatch,
}

impl EarlyReflectionsError {
    pub const fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率超出有效范围（需位于 8000 至 384000 Hz 之间）",
            Self::InvalidSpeedOfSound => "声速参数超出有效范围（需位于 250 至 450 米/秒之间）",
            Self::InvalidRoomDimension => "房间尺寸超出有效范围（长宽高需位于 1 至 100 米之间）",
            Self::InvalidAbsorption => "墙面吸声系数超出有效范围（需位于 0.0 至 1.0 之间）",
            Self::SourceOutsideRoom => "声源坐标位于房间边界之外或包含非法数值",
            Self::ListenerOutsideRoom => "听音点坐标位于房间边界之外或包含非法数值",
            Self::InvalidParameter => "效果器参数非法（需为有限数值且处于允许区间）",
            Self::InvalidReflectionOrder => "反射阶数非法（仅支持 1 至 3 阶）",
            Self::BufferLengthMismatch => "输入与输出缓冲长度不一致",
        }
    }
}

impl core::fmt::Display for EarlyReflectionsError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl core::error::Error for EarlyReflectionsError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomGeometry {
    pub width_m: f32,
    pub depth_m: f32,
    pub height_m: f32,
}

impl RoomGeometry {
    pub const fn default_studio() -> Self {
        Self {
            width_m: 6.0,
            depth_m: 8.0,
            height_m: 3.2,
        }
    }

    pub fn validate(self) -> Result<(), EarlyReflectionsError> {
        if !is_in_range(self.width_m, MIN_ROOM_DIM_M, MAX_ROOM_DIM_M)
            || !is_in_range(self.depth_m, MIN_ROOM_DIM_M, MAX_ROOM_DIM_M)
            || !is_in_range(self.height_m, MIN_ROOM_DIM_M, MAX_ROOM_DIM_M)
        {
            return Err(EarlyReflectionsError::InvalidRoomDimension);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallAbsorption {
    pub left: f32,
    pub right: f32,
    pub front: f32,
    pub back: f32,
    pub floor: f32,
    pub ceiling: f32,
}

impl WallAbsorption {
    pub const fn default_treated() -> Self {
        Self {
            left: 0.35,
            right: 0.35,
            front: 0.45,
            back: 0.40,
            floor: 0.30,
            ceiling: 0.50,
        }
    }

    pub const fn uniform(alpha: f32) -> Self {
        Self {
            left: alpha,
            right: alpha,
            front: alpha,
            back: alpha,
            floor: alpha,
            ceiling: alpha,
        }
    }

    pub fn validate(self) -> Result<(), EarlyReflectionsError> {
        let walls = [
            self.left,
            self.right,
            self.front,
            self.back,
            self.floor,
            self.ceiling,
        ];
        for alpha in walls {
            if !is_in_range(alpha, 0.0, 1.0) {
                return Err(EarlyReflectionsError::InvalidAbsorption);
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point3D {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Point3D {
    pub fn distance_to(self, other: Self) -> f32 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        sqrt_f32(dx * dx + dy * dy + dz * dz)
    }

    fn is_inside(self, room: RoomGeometry) -> bool {
        let max_x = room.width_m - BOUNDARY_EPSILON_M;
        let max_y = room.depth_m - BOUNDARY_EPSILON_M;
        let max_z = room.height_m - BOUNDARY_EPSILON_M;
        is_in_range(self.x, BOUNDARY_EPSILON_M, max_x)
            && is_in_range(self.y, BOUNDARY_EPSILON_M, max_y)
            && is_in_range(self.z, BOUNDARY_EPSILON_M, max_z)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EarlyReflectionsConfig {
    pub sample_rate_hz: f32,
    pub speed_of_sound_mps: f32,
    pub room: RoomGeometry,
    pub absorption: WallAbsorption,
    pub source: Point3D,
    pub listener: Point3D,
    pub head_yaw_rad: f32,
    pub air_damping: f32,
    pub dry_mix: f32,
    pub wet_mix: f32,
    pub reflection_order: u8,
}

impl EarlyReflectionsConfig {
    pub const fn default_studio(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            speed_of_sound_mps: 343.0,
            room: RoomGeometry::default_studio(),
            absorption: WallAbsorption::default_treated(),
            source: Point3D {
                x: 2.2,
                y: 5.5,
                z: 1.6,
            },
            listener: Point3D {
                x: 3.0,
                y: 2.4,
                z: 1.2,
            },
            head_yaw_rad: 0.0,
            air_damping: 0.18,
            dry_mix: 1.0,
            wet_mix: 0.45,
            reflection_order: 2,
        }
    }

    pub fn validate(self) -> Result<(), EarlyReflectionsError> {
        if !is_in_range(self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(EarlyReflectionsError::InvalidSampleRate);
        }
        if !is_in_range(
            self.speed_of_sound_mps,
            MIN_SPEED_OF_SOUND,
            MAX_SPEED_OF_SOUND,
        ) {
            return Err(EarlyReflectionsError::InvalidSpeedOfSound);
        }
        self.room.validate()?;
        self.absorption.validate()?;
        if !self.source.is_inside(self.room) {
            return Err(EarlyReflectionsError::SourceOutsideRoom);
        }
        if !self.listener.is_inside(self.room) {
            return Err(EarlyReflectionsError::ListenerOutsideRoom);
        }
        if !self.head_yaw_rad.is_finite()
            || !is_in_range(self.air_damping, 0.0, 1.0)
            || !is_in_range(self.dry_mix, 0.0, 1.0)
            || !is_in_range(self.wet_mix, 0.0, 1.0)
        {
            return Err(EarlyReflectionsError::InvalidParameter);
        }
        if self.reflection_order == 0 || self.reflection_order > 3 {
            return Err(EarlyReflectionsError::InvalidReflectionOrder);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReflectionTap {
    pub delay_samples: f32,
    pub distance_m: f32,
    pub gain_left: f32,
    pub gain_right: f32,
    pub damping_coeff: f32,
    pub order: u8,
    pub active: bool,
}

impl ReflectionTap {
    const fn inactive() -> Self {
        Self {
            delay_samples: 0.0,
            distance_m: 0.0,
            gain_left: 0.0,
            gain_right: 0.0,
            damping_coeff: 0.0,
            order: 0,
            active: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EarlyReflectionsSnapshot {
    pub direct_distance_m: f32,
    pub active_taps: usize,
    pub dropped_taps: usize,
    pub min_delay_ms: f32,
    pub max_delay_ms: f32,
    pub total_energy_ratio: f32,
    pub processed_frames: u64,
    pub sanitized_count: u64,
}

pub struct EarlyReflectionsProcessor {
    config: EarlyReflectionsConfig,
    delay_line: [f32; MAX_DELAY_SAMPLES],
    write_idx: usize,
    taps: [ReflectionTap; MAX_TAPS],
    tap_lp_state: [f32; MAX_TAPS],
    active_taps: usize,
    dropped_taps: usize,
    direct_distance_m: f32,
    processed_frames: u64,
    sanitized_count: u64,
}

impl EarlyReflectionsProcessor {
    pub const fn max_taps() -> usize {
        MAX_TAPS
    }

    pub const fn max_delay_samples() -> usize {
        MAX_DELAY_SAMPLES
    }

    pub fn new(config: EarlyReflectionsConfig) -> Result<Self, EarlyReflectionsError> {
        config.validate()?;
        let mut processor = Self {
            config,
            delay_line: [0.0; MAX_DELAY_SAMPLES],
            write_idx: 0,
            taps: [ReflectionTap::inactive(); MAX_TAPS],
            tap_lp_state: [0.0; MAX_TAPS],
            active_taps: 0,
            dropped_taps: 0,
            direct_distance_m: MIN_DISTANCE_M,
            processed_frames: 0,
            sanitized_count: 0,
        };
        processor.recompute_taps();
        Ok(processor)
    }

    pub fn update_config(
        &mut self,
        config: EarlyReflectionsConfig,
    ) -> Result<(), EarlyReflectionsError> {
        config.validate()?;
        self.config = config;
        self.recompute_taps();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.delay_line.fill(0.0);
        self.tap_lp_state.fill(0.0);
        self.write_idx = 0;
        self.processed_frames = 0;
        self.sanitized_count = 0;
    }

    pub fn config(&self) -> EarlyReflectionsConfig {
        self.config
    }

    pub fn active_tap_count(&self) -> usize {
        self.active_taps
    }

    pub fn tap(&self, index: usize) -> Option<ReflectionTap> {
        if index < self.active_taps {
            Some(self.taps[index])
        } else {
            None
        }
    }

    pub fn process_sample(&mut self, input: f32) -> (f32, f32) {
        let (clean, was_sanitized) = sanitize_sample(input);
        if was_sanitized {
            self.sanitized_count = self.sanitized_count.saturating_add(1);
        }

        self.delay_line[self.write_idx] = clean;

        let mut wet_left = 0.0f32;
        let mut wet_right = 0.0f32;
        let max_read_delay = (MAX_DELAY_SAMPLES - 2) as f32;

        let mut i = 0;
        while i < self.active_taps {
            let tap = self.taps[i];
            if tap.active {
                let d = clamp_f32(tap.delay_samples, 0.0, max_read_delay);
                let delayed = self.read_linear(d);
                let alpha = tap.damping_coeff;
                let prev = self.tap_lp_state[i];
                let (filtered, state_sanitized) =
                    sanitize_sample(delayed * (1.0 - alpha) + prev * alpha);
                if state_sanitized {
                    self.sanitized_count = self.sanitized_count.saturating_add(1);
                }
                self.tap_lp_state[i] = filtered;
                wet_left += filtered * tap.gain_left;
                wet_right += filtered * tap.gain_right;
            }
            i += 1;
        }

        self.write_idx = (self.write_idx + 1) & DELAY_MASK;
        self.processed_frames = self.processed_frames.saturating_add(1);

        let dry = clean * self.config.dry_mix;
        let wet = self.config.wet_mix;
        let (out_l, san_l) = sanitize_sample(dry + wet_left * wet);
        let (out_r, san_r) = sanitize_sample(dry + wet_right * wet);
        if san_l {
            self.sanitized_count = self.sanitized_count.saturating_add(1);
        }
        if san_r {
            self.sanitized_count = self.sanitized_count.saturating_add(1);
        }
        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        input: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), EarlyReflectionsError> {
        if input.len() != out_left.len() || input.len() != out_right.len() {
            return Err(EarlyReflectionsError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < input.len() {
            let (l, r) = self.process_sample(input[i]);
            out_left[i] = l;
            out_right[i] = r;
            i += 1;
        }
        Ok(())
    }

    pub fn snapshot(&self) -> EarlyReflectionsSnapshot {
        let inv_sr_ms = 1_000.0 / self.config.sample_rate_hz;
        let mut min_delay = f32::MAX;
        let mut max_delay = 0.0f32;
        let mut total_energy = 0.0f32;

        let mut i = 0;
        while i < self.active_taps {
            let tap = self.taps[i];
            if tap.active {
                if tap.delay_samples < min_delay {
                    min_delay = tap.delay_samples;
                }
                if tap.delay_samples > max_delay {
                    max_delay = tap.delay_samples;
                }
                total_energy += tap.gain_left * tap.gain_left + tap.gain_right * tap.gain_right;
            }
            i += 1;
        }

        let min_delay_ms = if self.active_taps == 0 {
            0.0
        } else {
            min_delay * inv_sr_ms
        };
        let max_delay_ms = max_delay * inv_sr_ms;

        EarlyReflectionsSnapshot {
            direct_distance_m: self.direct_distance_m,
            active_taps: self.active_taps,
            dropped_taps: self.dropped_taps,
            min_delay_ms,
            max_delay_ms,
            total_energy_ratio: total_energy,
            processed_frames: self.processed_frames,
            sanitized_count: self.sanitized_count,
        }
    }

    fn read_linear(&self, delay_samples: f32) -> f32 {
        let int_part = floor_f32(delay_samples) as usize;
        let frac = delay_samples - int_part as f32;
        let idx0 = self.write_idx.wrapping_sub(int_part) & DELAY_MASK;
        let idx1 = idx0.wrapping_sub(1) & DELAY_MASK;
        let s0 = self.delay_line[idx0];
        let s1 = self.delay_line[idx1];
        s0 + (s1 - s0) * frac
    }

    fn recompute_taps(&mut self) {
        let room = self.config.room;
        let src = self.config.source;
        let lst = self.config.listener;
        let abs = self.config.absorption;

        let direct_dist = max_f32(src.distance_to(lst), MIN_DISTANCE_M);
        self.direct_distance_m = direct_dist;

        let r_left = sqrt_f32(clamp_f32(1.0 - abs.left, 0.0, 1.0));
        let r_right = sqrt_f32(clamp_f32(1.0 - abs.right, 0.0, 1.0));
        let r_front = sqrt_f32(clamp_f32(1.0 - abs.front, 0.0, 1.0));
        let r_back = sqrt_f32(clamp_f32(1.0 - abs.back, 0.0, 1.0));
        let r_floor = sqrt_f32(clamp_f32(1.0 - abs.floor, 0.0, 1.0));
        let r_ceiling = sqrt_f32(clamp_f32(1.0 - abs.ceiling, 0.0, 1.0));

        let samples_per_meter = self.config.sample_rate_hz / self.config.speed_of_sound_mps;
        let max_delay = (MAX_DELAY_SAMPLES - 2) as f32;

        self.taps = [ReflectionTap::inactive(); MAX_TAPS];
        let mut count = 0usize;
        let mut dropped = 0usize;

        let mut nx = -1i32;
        while nx <= 1 {
            let mut ny = -1i32;
            while ny <= 1 {
                let mut nz = -1i32;
                while nz <= 1 {
                    let order = (nx.abs() + ny.abs() + nz.abs()) as u8;
                    if order >= 1 && order <= self.config.reflection_order {
                        let ix = mirror_coord(nx, src.x, room.width_m);
                        let iy = mirror_coord(ny, src.y, room.depth_m);
                        let iz = mirror_coord(nz, src.z, room.height_m);

                        let dx = ix - lst.x;
                        let dy = iy - lst.y;
                        let dz = iz - lst.z;
                        let dist = max_f32(sqrt_f32(dx * dx + dy * dy + dz * dz), MIN_DISTANCE_M);

                        let rel_dist = max_f32(dist - direct_dist, 0.0);
                        let delay_samples = rel_dist * samples_per_meter;

                        if delay_samples <= max_delay && count < MAX_TAPS {
                            let mut refl_gain = 1.0f32;
                            if nx < 0 {
                                refl_gain *= r_left;
                            } else if nx > 0 {
                                refl_gain *= r_right;
                            }
                            if ny < 0 {
                                refl_gain *= r_back;
                            } else if ny > 0 {
                                refl_gain *= r_front;
                            }
                            if nz < 0 {
                                refl_gain *= r_floor;
                            } else if nz > 0 {
                                refl_gain *= r_ceiling;
                            }

                            let atten = clamp_f32(direct_dist / dist, 0.0, 1.0);
                            let total_gain = atten * refl_gain;

                            let az = atan2_f32(dx, dy) - self.config.head_yaw_rad;
                            let (sin_az, _) = sin_cos_f32(az);
                            let pan = clamp_f32(sin_az, -1.0, 1.0);
                            let angle = (pan + 1.0) * FRAC_PI_4;
                            let (sin_p, cos_p) = sin_cos_f32(angle);

                            let damping = clamp_f32(
                                self.config.air_damping * (dist / (dist + 6.0))
                                    + (order as f32 - 1.0) * 0.08,
                                0.0,
                                0.85,
                            );

                            self.taps[count] = ReflectionTap {
                                delay_samples,
                                distance_m: dist,
                                gain_left: total_gain * cos_p,
                                gain_right: total_gain * sin_p,
                                damping_coeff: damping,
                                order,
                                active: true,
                            };
                            count += 1;
                        } else {
                            dropped += 1;
                        }
                    }
                    nz += 1;
                }
                ny += 1;
            }
            nx += 1;
        }

        self.active_taps = count;
        self.dropped_taps = dropped;
        sort_taps_by_delay(&mut self.taps[..count]);
    }
}

fn sort_taps_by_delay(taps: &mut [ReflectionTap]) {
    let len = taps.len();
    let mut i = 1;
    while i < len {
        let key = taps[i];
        let mut j = i;
        while j > 0 && taps[j - 1].delay_samples > key.delay_samples {
            taps[j] = taps[j - 1];
            j -= 1;
        }
        taps[j] = key;
        i += 1;
    }
}

fn mirror_coord(index: i32, pos: f32, length: f32) -> f32 {
    if index.rem_euclid(2) == 0 {
        index as f32 * length + pos
    } else {
        index as f32 * length + (length - pos)
    }
}

fn is_in_range(value: f32, min_val: f32, max_val: f32) -> bool {
    value.is_finite() && value >= min_val && value <= max_val
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

fn clamp_f32(x: f32, min_val: f32, max_val: f32) -> f32 {
    if x < min_val {
        min_val
    } else if x > max_val {
        max_val
    } else {
        x
    }
}

fn floor_f32(x: f32) -> f32 {
    let i = x as i32;
    if (i as f32) > x {
        (i - 1) as f32
    } else {
        i as f32
    }
}

fn sanitize_sample(x: f32) -> (f32, bool) {
    if !x.is_finite() {
        (0.0, true)
    } else if abs_f32(x) < DENORMAL_THRESHOLD {
        (0.0, false)
    } else {
        (x, false)
    }
}

fn sqrt_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let half = 0.5 * x;
    let i = 0x5f37_59dfu32.wrapping_sub(x.to_bits() >> 1);
    let mut y = f32::from_bits(i);
    y = y * (1.5 - half * y * y);
    y = y * (1.5 - half * y * y);
    y = y * (1.5 - half * y * y);
    let res = x * y;
    if res.is_finite() && res > 0.0 {
        res
    } else {
        0.0
    }
}

fn sin_cos_f32(angle: f32) -> (f32, f32) {
    if !angle.is_finite() {
        return (0.0, 1.0);
    }
    let mut x = angle - floor_f32((angle + PI) / TAU) * TAU;
    let mut sign_cos = 1.0f32;
    if x > FRAC_PI_2 {
        x = PI - x;
        sign_cos = -1.0;
    } else if x < -FRAC_PI_2 {
        x = -PI - x;
        sign_cos = -1.0;
    }
    let x2 = x * x;
    let sin_val = x * (1.0 + x2 * (-1.0 / 6.0 + x2 * (1.0 / 120.0 + x2 * (-1.0 / 5040.0))));
    let cos_val = sign_cos * (1.0 + x2 * (-0.5 + x2 * (1.0 / 24.0 + x2 * (-1.0 / 720.0))));
    (clamp_f32(sin_val, -1.0, 1.0), clamp_f32(cos_val, -1.0, 1.0))
}

fn atan_approx(z: f32) -> f32 {
    let az = abs_f32(z);
    if az > 1.0 {
        let r = 1.0 / az;
        let t = atan_unit(r);
        if z > 0.0 {
            FRAC_PI_2 - t
        } else {
            -(FRAC_PI_2 - t)
        }
    } else {
        atan_unit(z)
    }
}

fn atan_unit(z: f32) -> f32 {
    z * (FRAC_PI_4 + 0.273 * (1.0 - abs_f32(z)))
}

fn atan2_f32(y: f32, x: f32) -> f32 {
    if !y.is_finite() || !x.is_finite() {
        return 0.0;
    }
    if x > 0.0 {
        atan_approx(y / x)
    } else if x < 0.0 {
        if y >= 0.0 {
            atan_approx(y / x) + PI
        } else {
            atan_approx(y / x) - PI
        }
    } else if y > 0.0 {
        FRAC_PI_2
    } else if y < 0.0 {
        -FRAC_PI_2
    } else {
        0.0
    }
}
