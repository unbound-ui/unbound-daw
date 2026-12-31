use core::error::Error;
use core::fmt;

const MAX_DELAY_SAMPLES: usize = 8192;
const DELAY_INDEX_MASK: usize = MAX_DELAY_SAMPLES - 1;
const MIN_DELAY_SAMPLES: f64 = 2.0;
const MAX_SAFE_DELAY_SAMPLES: f64 = (MAX_DELAY_SAMPLES - 4) as f64;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const MIN_SPEED_OF_SOUND_MPS: f64 = 200.0;
const MAX_SPEED_OF_SOUND_MPS: f64 = 1_500.0;
const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
const DEFAULT_SMOOTHING_MS: f64 = 12.0;
const MAX_SMOOTHING_MS: f64 = 500.0;
const DEFAULT_MAX_DISTANCE_METERS: f64 = 50.0;
const DEFAULT_REF_DISTANCE_METERS: f64 = 1.0;
const MIN_DOPPLER_RATIO: f64 = 0.25;
const MAX_DOPPLER_RATIO: f64 = 4.0;
const MAX_DOPPLER_STRENGTH: f64 = 2.0;
const MIN_REFERENCE_DISTANCE_METERS: f64 = 0.05;
const DENORMAL_THRESHOLD_F32: f32 = 1.0e-20;
const DENORMAL_THRESHOLD_F64: f64 = 1.0e-20;
const DISTANCE_EPSILON_METERS: f64 = 1.0e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DopplerError {
    InvalidSampleRate,
    InvalidSpeedOfSound,
    InvalidMaxDistance,
    InvalidReferenceDistance,
    InvalidSmoothingTime,
    InvalidDopplerStrength,
    NonFiniteInput,
    NegativeDistance,
    BufferLengthMismatch,
}

impl DopplerError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效或超出允许范围（8000 至 384000 Hz）",
            Self::InvalidSpeedOfSound => "声速无效或超出允许范围（200 至 1500 米/秒）",
            Self::InvalidMaxDistance => "最大距离必须为正有限数值且在缓冲区容量范围内",
            Self::InvalidReferenceDistance => "参考距离必须为正有限数值且不小于 0.05 米",
            Self::InvalidSmoothingTime => "延迟平滑时间无效或超出允许范围（0 至 500 毫秒）",
            Self::InvalidDopplerStrength => "多普勒强度系数必须位于 0.0 与 2.0 之间且为有限数值",
            Self::NonFiniteInput => "输入空间坐标、速度或距离包含非法数值（NaN 或无穷大）",
            Self::NegativeDistance => "声源与听者之间的距离不能为负数",
            Self::BufferLengthMismatch => "输入与输出音频缓冲区长度不一致",
        }
    }
}

impl fmt::Display for DopplerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for DopplerError {}

#[inline]
fn abs_f64(value: f64) -> f64 {
    if value < 0.0 {
        -value
    } else if value == 0.0 {
        0.0
    } else {
        value
    }
}

#[inline]
fn abs_f32(value: f32) -> f32 {
    if value < 0.0 {
        -value
    } else if value == 0.0 {
        0.0
    } else {
        value
    }
}

#[inline]
fn clamp_f64(value: f64, lo: f64, hi: f64) -> f64 {
    if value < lo {
        lo
    } else if value > hi {
        hi
    } else {
        value
    }
}

#[inline]
fn sanitize_f32(value: f32) -> (f32, bool) {
    if !value.is_finite() {
        return (0.0, true);
    }
    if abs_f32(value) < DENORMAL_THRESHOLD_F32 {
        return (0.0, false);
    }
    (value, false)
}

#[inline]
fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() || abs_f64(value) < DENORMAL_THRESHOLD_F64 {
        0.0
    } else {
        value
    }
}

#[inline]
fn sqrt_f64(value: f64) -> f64 {
    if value <= 0.0 || !value.is_finite() {
        return 0.0;
    }
    let mut estimate = if value >= 1.0 { value * 0.5 } else { 1.0 };
    let bits = value.to_bits();
    let guess_bits = (bits >> 1) + 0x1ff8_0000_0000_0000;
    let bit_guess = f64::from_bits(guess_bits);
    if bit_guess.is_finite() && bit_guess > 0.0 {
        estimate = bit_guess;
    }
    let mut index = 0;
    while index < 8 {
        estimate = 0.5 * (estimate + value / estimate);
        index += 1;
    }
    estimate
}

#[inline]
fn exp_neg_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 1.0;
    }
    if x >= 80.0 {
        return 0.0;
    }
    let mut shifts = 0u32;
    let mut reduced = x;
    while reduced > 0.25 {
        reduced *= 0.5;
        shifts += 1;
    }
    let r = -reduced;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut k = 1u32;
    while k <= 14 {
        term *= r / (k as f64);
        sum += term;
        k += 1;
    }
    let mut result = if sum < 0.0 { 0.0 } else { sum };
    let mut s = 0u32;
    while s < shifts {
        result *= result;
        s += 1;
    }
    clamp_f64(result, 0.0, 1.0)
}

#[inline]
fn floor_usize_fraction(value: f64) -> (usize, f64) {
    let clamped = clamp_f64(value, MIN_DELAY_SAMPLES, MAX_SAFE_DELAY_SAMPLES);
    let base = clamped as usize;
    let frac = clamped - (base as f64);
    (base, frac)
}

#[inline]
fn smoothing_coeff(sample_rate_hz: f64, smoothing_ms: f64) -> f64 {
    if smoothing_ms <= 0.0 {
        return 1.0;
    }
    let tau_samples = sample_rate_hz * (smoothing_ms * 0.001);
    if tau_samples <= 1.0 {
        return 1.0;
    }
    clamp_f64(1.0 - exp_neg_f64(1.0 / tau_samples), 0.0, 1.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub fn is_finite(&self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    pub fn dot(&self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn distance_to(&self, other: Self) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        sqrt_f64(dx * dx + dy * dy + dz * dz)
    }

    pub fn unit_direction_to(&self, other: Self) -> Self {
        let dx = other.x - self.x;
        let dy = other.y - self.y;
        let dz = other.z - self.z;
        let dist = sqrt_f64(dx * dx + dy * dy + dz * dz);
        if dist <= DISTANCE_EPSILON_METERS {
            return Self::default();
        }
        let inv = 1.0 / dist;
        Self {
            x: dx * inv,
            y: dy * inv,
            z: dz * inv,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DopplerConfig {
    pub sample_rate_hz: f64,
    pub speed_of_sound_mps: f64,
    pub doppler_strength: f64,
    pub delay_smoothing_ms: f64,
    pub max_distance_meters: f64,
    pub reference_distance_meters: f64,
    pub enable_distance_attenuation: bool,
}

impl DopplerConfig {
    pub fn default_48k() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            doppler_strength: 1.0,
            delay_smoothing_ms: DEFAULT_SMOOTHING_MS,
            max_distance_meters: DEFAULT_MAX_DISTANCE_METERS,
            reference_distance_meters: DEFAULT_REF_DISTANCE_METERS,
            enable_distance_attenuation: true,
        }
    }

    pub fn max_buffer_distance_meters(&self) -> f64 {
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz <= 0.0 {
            return 0.0;
        }
        ((MAX_SAFE_DELAY_SAMPLES - MIN_DELAY_SAMPLES) / self.sample_rate_hz)
            * self.speed_of_sound_mps
    }

    pub fn validate(&self) -> Result<(), DopplerError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DopplerError::InvalidSampleRate);
        }
        if !self.speed_of_sound_mps.is_finite()
            || self.speed_of_sound_mps < MIN_SPEED_OF_SOUND_MPS
            || self.speed_of_sound_mps > MAX_SPEED_OF_SOUND_MPS
        {
            return Err(DopplerError::InvalidSpeedOfSound);
        }
        if !self.max_distance_meters.is_finite()
            || self.max_distance_meters <= 0.0
            || self.max_distance_meters > self.max_buffer_distance_meters()
        {
            return Err(DopplerError::InvalidMaxDistance);
        }
        if !self.reference_distance_meters.is_finite()
            || self.reference_distance_meters < MIN_REFERENCE_DISTANCE_METERS
            || self.reference_distance_meters > self.max_distance_meters
        {
            return Err(DopplerError::InvalidReferenceDistance);
        }
        if !self.delay_smoothing_ms.is_finite()
            || self.delay_smoothing_ms < 0.0
            || self.delay_smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(DopplerError::InvalidSmoothingTime);
        }
        if !self.doppler_strength.is_finite()
            || self.doppler_strength < 0.0
            || self.doppler_strength > MAX_DOPPLER_STRENGTH
        {
            return Err(DopplerError::InvalidDopplerStrength);
        }
        Ok(())
    }
}

impl Default for DopplerConfig {
    fn default() -> Self {
        Self::default_48k()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DopplerKinematics {
    pub source_position: Vec3,
    pub source_velocity: Vec3,
    pub listener_position: Vec3,
    pub listener_velocity: Vec3,
}

impl DopplerKinematics {
    pub fn validate(&self) -> Result<(), DopplerError> {
        if !self.source_position.is_finite()
            || !self.source_velocity.is_finite()
            || !self.listener_position.is_finite()
            || !self.listener_velocity.is_finite()
        {
            return Err(DopplerError::NonFiniteInput);
        }
        Ok(())
    }

    pub fn radial_distance_meters(&self) -> Result<f64, DopplerError> {
        self.validate()?;
        Ok(self.listener_position.distance_to(self.source_position))
    }

    pub fn radial_velocity_mps(&self) -> Result<f64, DopplerError> {
        self.validate()?;
        let listener_to_source = self
            .listener_position
            .unit_direction_to(self.source_position);
        let relative_velocity = Vec3::new(
            self.listener_velocity.x - self.source_velocity.x,
            self.listener_velocity.y - self.source_velocity.y,
            self.listener_velocity.z - self.source_velocity.z,
        );
        Ok(sanitize_f64(relative_velocity.dot(listener_to_source)))
    }

    pub fn doppler_ratio(
        &self,
        speed_of_sound_mps: f64,
        strength: f64,
    ) -> Result<f64, DopplerError> {
        self.validate()?;
        if !speed_of_sound_mps.is_finite()
            || speed_of_sound_mps < MIN_SPEED_OF_SOUND_MPS
            || speed_of_sound_mps > MAX_SPEED_OF_SOUND_MPS
        {
            return Err(DopplerError::InvalidSpeedOfSound);
        }
        if !strength.is_finite() || !(0.0..=MAX_DOPPLER_STRENGTH).contains(&strength) {
            return Err(DopplerError::InvalidDopplerStrength);
        }
        let listener_to_source = self
            .listener_position
            .unit_direction_to(self.source_position);
        let source_to_listener = Vec3::new(
            -listener_to_source.x,
            -listener_to_source.y,
            -listener_to_source.z,
        );
        let v_listener = self.listener_velocity.dot(listener_to_source) * strength;
        let v_source = self.source_velocity.dot(source_to_listener) * strength;
        let numerator = clamp_f64(
            speed_of_sound_mps + v_listener,
            speed_of_sound_mps * MIN_DOPPLER_RATIO,
            speed_of_sound_mps * MAX_DOPPLER_RATIO,
        );
        let denominator = clamp_f64(
            speed_of_sound_mps - v_source,
            speed_of_sound_mps * MIN_DOPPLER_RATIO,
            speed_of_sound_mps * MAX_DOPPLER_RATIO,
        );
        Ok(clamp_f64(
            numerator / denominator,
            MIN_DOPPLER_RATIO,
            MAX_DOPPLER_RATIO,
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DopplerTelemetry {
    pub current_delay_samples: f64,
    pub target_delay_samples: f64,
    pub doppler_ratio: f64,
    pub radial_distance_meters: f64,
    pub radial_velocity_mps: f64,
    pub distance_gain: f32,
    pub sanitized_input_count: u64,
    pub clamped_delay_count: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct FractionalDelayLine {
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_index: usize,
}

impl Default for FractionalDelayLine {
    fn default() -> Self {
        Self::new()
    }
}

impl FractionalDelayLine {
    pub fn new() -> Self {
        Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_index: 0,
        }
    }

    pub fn reset(&mut self) {
        self.buffer = [0.0; MAX_DELAY_SAMPLES];
        self.write_index = 0;
    }

    #[inline]
    pub fn push(&mut self, sample: f32) -> bool {
        let (clean, was_non_finite) = sanitize_f32(sample);
        self.buffer[self.write_index] = clean;
        self.write_index = (self.write_index + 1) & DELAY_INDEX_MASK;
        was_non_finite
    }

    #[inline]
    pub fn read_lagrange4(&self, delay_samples: f64) -> f32 {
        let (base_delay, frac) = floor_usize_fraction(delay_samples);
        let newest_index = (self.write_index + DELAY_INDEX_MASK) & DELAY_INDEX_MASK;
        let i0 = (newest_index + MAX_DELAY_SAMPLES - (base_delay - 1)) & DELAY_INDEX_MASK;
        let i1 = (newest_index + MAX_DELAY_SAMPLES - base_delay) & DELAY_INDEX_MASK;
        let i2 = (newest_index + MAX_DELAY_SAMPLES - (base_delay + 1)) & DELAY_INDEX_MASK;
        let i3 = (newest_index + MAX_DELAY_SAMPLES - (base_delay + 2)) & DELAY_INDEX_MASK;

        let y0 = self.buffer[i0] as f64;
        let y1 = self.buffer[i1] as f64;
        let y2 = self.buffer[i2] as f64;
        let y3 = self.buffer[i3] as f64;

        let x = frac;
        let c0 = -((x) * (x - 1.0) * (x - 2.0)) / 6.0;
        let c1 = ((x + 1.0) * (x - 1.0) * (x - 2.0)) / 2.0;
        let c2 = -((x + 1.0) * x * (x - 2.0)) / 2.0;
        let c3 = ((x + 1.0) * x * (x - 1.0)) / 6.0;

        let out = c0 * y0 + c1 * y1 + c2 * y2 + c3 * y3;
        sanitize_f64(out) as f32
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DopplerShiftProcessor {
    config: DopplerConfig,
    delay_line: FractionalDelayLine,
    current_delay_samples: f64,
    target_delay_samples: f64,
    smoothing_alpha: f64,
    last_ratio: f64,
    last_distance_meters: f64,
    last_radial_velocity_mps: f64,
    last_distance_gain: f32,
    sanitized_input_count: u64,
    clamped_delay_count: u64,
}

impl DopplerShiftProcessor {
    pub fn new(config: DopplerConfig) -> Result<Self, DopplerError> {
        config.validate()?;
        let initial_delay = MIN_DELAY_SAMPLES;
        Ok(Self {
            config,
            delay_line: FractionalDelayLine::new(),
            current_delay_samples: initial_delay,
            target_delay_samples: initial_delay,
            smoothing_alpha: smoothing_coeff(config.sample_rate_hz, config.delay_smoothing_ms),
            last_ratio: 1.0,
            last_distance_meters: 0.0,
            last_radial_velocity_mps: 0.0,
            last_distance_gain: 1.0,
            sanitized_input_count: 0,
            clamped_delay_count: 0,
        })
    }

    pub fn config(&self) -> DopplerConfig {
        self.config
    }

    pub fn reset(&mut self) {
        self.delay_line.reset();
        self.current_delay_samples = self.target_delay_samples;
        self.last_ratio = 1.0;
        self.last_radial_velocity_mps = 0.0;
        self.sanitized_input_count = 0;
        self.clamped_delay_count = 0;
    }

    pub fn max_delay_capacity(&self) -> usize {
        MAX_DELAY_SAMPLES
    }

    pub fn telemetry(&self) -> DopplerTelemetry {
        DopplerTelemetry {
            current_delay_samples: self.current_delay_samples,
            target_delay_samples: self.target_delay_samples,
            doppler_ratio: self.last_ratio,
            radial_distance_meters: self.last_distance_meters,
            radial_velocity_mps: self.last_radial_velocity_mps,
            distance_gain: self.last_distance_gain,
            sanitized_input_count: self.sanitized_input_count,
            clamped_delay_count: self.clamped_delay_count,
        }
    }

    fn distance_to_delay_samples(&mut self, distance_meters: f64) -> f64 {
        let clamped_dist = clamp_f64(distance_meters, 0.0, self.config.max_distance_meters);
        if clamped_dist != distance_meters {
            self.clamped_delay_count += 1;
        }
        let raw_delay = MIN_DELAY_SAMPLES
            + (clamped_dist / self.config.speed_of_sound_mps) * self.config.sample_rate_hz;
        let delay = clamp_f64(raw_delay, MIN_DELAY_SAMPLES, MAX_SAFE_DELAY_SAMPLES);
        if delay != raw_delay {
            self.clamped_delay_count += 1;
        }
        delay
    }

    fn compute_distance_gain(&self, distance_meters: f64) -> f32 {
        if !self.config.enable_distance_attenuation {
            return 1.0;
        }
        let clamped = clamp_f64(distance_meters, 0.0, self.config.max_distance_meters);
        let ref_d = self.config.reference_distance_meters;
        if clamped <= ref_d {
            return 1.0;
        }
        clamp_f64(ref_d / clamped, 0.0, 1.0) as f32
    }

    pub fn set_distance_meters(&mut self, distance_meters: f64) -> Result<(), DopplerError> {
        if !distance_meters.is_finite() {
            return Err(DopplerError::NonFiniteInput);
        }
        if distance_meters < 0.0 {
            return Err(DopplerError::NegativeDistance);
        }
        let delay = self.distance_to_delay_samples(distance_meters);
        self.target_delay_samples = delay;
        self.last_distance_meters = distance_meters;
        self.last_distance_gain = self.compute_distance_gain(distance_meters);
        Ok(())
    }

    pub fn snap_to_distance_meters(&mut self, distance_meters: f64) -> Result<(), DopplerError> {
        self.set_distance_meters(distance_meters)?;
        self.current_delay_samples = self.target_delay_samples;
        self.last_ratio = 1.0;
        self.last_radial_velocity_mps = 0.0;
        Ok(())
    }

    pub fn update_kinematics(&mut self, kinematics: DopplerKinematics) -> Result<(), DopplerError> {
        let distance = kinematics.radial_distance_meters()?;
        let radial_velocity = kinematics.radial_velocity_mps()?;
        let ratio = kinematics
            .doppler_ratio(self.config.speed_of_sound_mps, self.config.doppler_strength)?;
        self.set_distance_meters(distance)?;
        self.last_radial_velocity_mps = radial_velocity;
        self.last_ratio = ratio;
        Ok(())
    }

    #[inline]
    pub fn process_sample(&mut self, input: f32) -> f32 {
        if self.delay_line.push(input) {
            self.sanitized_input_count += 1;
        }
        let delta = self.target_delay_samples - self.current_delay_samples;
        self.current_delay_samples = clamp_f64(
            self.current_delay_samples + self.smoothing_alpha * delta,
            MIN_DELAY_SAMPLES,
            MAX_SAFE_DELAY_SAMPLES,
        );
        let delayed = self.delay_line.read_lagrange4(self.current_delay_samples);
        let gain = if self.config.enable_distance_attenuation {
            self.last_distance_gain
        } else {
            1.0
        };
        let output = delayed * gain;
        let (clean_out, _) = sanitize_f32(output);
        clean_out
    }

    pub fn process_block(&mut self, input: &[f32], output: &mut [f32]) -> Result<(), DopplerError> {
        if input.len() != output.len() {
            return Err(DopplerError::BufferLengthMismatch);
        }
        let mut index = 0;
        while index < input.len() {
            output[index] = self.process_sample(input[index]);
            index += 1;
        }
        Ok(())
    }

    pub fn process_block_with_distance(
        &mut self,
        input: &[f32],
        output: &mut [f32],
        start_distance_meters: f64,
        end_distance_meters: f64,
    ) -> Result<(), DopplerError> {
        if input.len() != output.len() {
            return Err(DopplerError::BufferLengthMismatch);
        }
        if !start_distance_meters.is_finite() || !end_distance_meters.is_finite() {
            return Err(DopplerError::NonFiniteInput);
        }
        if start_distance_meters < 0.0 || end_distance_meters < 0.0 {
            return Err(DopplerError::NegativeDistance);
        }
        let count = input.len();
        if count == 0 {
            return Ok(());
        }
        let prev_delay = self.current_delay_samples;
        let inv_span = if count > 1 {
            1.0 / ((count - 1) as f64)
        } else {
            0.0
        };
        let mut index = 0;
        while index < count {
            let t = (index as f64) * inv_span;
            let dist = start_distance_meters + (end_distance_meters - start_distance_meters) * t;
            let delay = self.distance_to_delay_samples(dist);
            self.target_delay_samples = delay;
            self.last_distance_meters = dist;
            self.last_distance_gain = self.compute_distance_gain(dist);
            output[index] = self.process_sample(input[index]);
            index += 1;
        }
        let total_delay_delta = self.current_delay_samples - prev_delay;
        let per_sample_slope = total_delay_delta / (count as f64);
        self.last_ratio = clamp_f64(1.0 - per_sample_slope, MIN_DOPPLER_RATIO, MAX_DOPPLER_RATIO);
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
pub struct StereoDopplerProcessor {
    channels: [DopplerShiftProcessor; 2],
}

impl StereoDopplerProcessor {
    pub fn new(config: DopplerConfig) -> Result<Self, DopplerError> {
        let left = DopplerShiftProcessor::new(config)?;
        let right = DopplerShiftProcessor::new(config)?;
        Ok(Self {
            channels: [left, right],
        })
    }

    pub fn reset(&mut self) {
        self.channels[0].reset();
        self.channels[1].reset();
    }

    pub fn update_stereo_kinematics(
        &mut self,
        left: DopplerKinematics,
        right: DopplerKinematics,
    ) -> Result<(), DopplerError> {
        self.channels[0].update_kinematics(left)?;
        self.channels[1].update_kinematics(right)?;
        Ok(())
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        (
            self.channels[0].process_sample(left),
            self.channels[1].process_sample(right),
        )
    }

    pub fn process_block(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), DopplerError> {
        self.channels[0].process_block(in_left, out_left)?;
        self.channels[1].process_block(in_right, out_right)?;
        Ok(())
    }

    pub fn telemetry(&self) -> (DopplerTelemetry, DopplerTelemetry) {
        (self.channels[0].telemetry(), self.channels[1].telemetry())
    }
}

#[cfg(test)]
mod tests;
