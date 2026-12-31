use core::fmt;
use std::error::Error;

pub const MAX_OUTPUT_CHANNELS: usize = 16;
pub const EARLY_REFLECTION_COUNT: usize = 6;
pub const MAX_DELAY_SAMPLES: usize = 4096;
pub const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
pub const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
pub const DENORMAL_THRESHOLD: f64 = 1.0e-20;
pub const MIN_DISTANCE_M: f64 = 1.0e-3;
pub const MAX_DOPPLER_SHIFT_RATIO: f64 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpatialDistanceError {
    InvalidSampleRate,
    InvalidDistanceRange,
    InvalidRolloffFactor,
    InvalidSpeedOfSound,
    InvalidRoomDimensions,
    InvalidAbsorptionCoefficient,
    InvalidSmoothingTime,
    InvalidChannelCount,
    InvalidMaxDelaySamples,
    NonFiniteInput,
}

impl SpatialDistanceError {
    pub const fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为正有限数值",
            Self::InvalidDistanceRange => "距离参数范围非法，参考距离必须大于零且不大于最大距离",
            Self::InvalidRolloffFactor => "衰减滚降系数必须为非负有限数值",
            Self::InvalidSpeedOfSound => "声速必须为正有限数值",
            Self::InvalidRoomDimensions => "房间尺寸各轴必须为正有限数值",
            Self::InvalidAbsorptionCoefficient => "空气吸收系数或墙面反射率超出合法范围",
            Self::InvalidSmoothingTime => "平滑时间常数必须为非负有限数值",
            Self::InvalidChannelCount => "输出声道数量必须在 1 至 16 之间",
            Self::InvalidMaxDelaySamples => "最大延迟采样点数超出允许范围",
            Self::NonFiniteInput => "输入空间坐标或声学参数包含非有限数值（NaN 或无穷大）",
        }
    }
}

impl fmt::Display for SpatialDistanceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for SpatialDistanceError {}

pub const fn flush_denormal(value: f64) -> f64 {
    if value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

pub fn sanitize_finite(value: f64, fallback: f64) -> f64 {
    if value.is_finite() {
        if value == 0.0 {
            0.0
        } else {
            flush_denormal(value)
        }
    } else if fallback.is_finite() {
        if fallback == 0.0 {
            0.0
        } else {
            flush_denormal(fallback)
        }
    } else {
        0.0
    }
}

pub fn sanitize_non_negative(value: f64, fallback: f64) -> f64 {
    let cleaned = sanitize_finite(value, fallback);
    if cleaned < 0.0 { 0.0 } else { cleaned }
}

pub fn sanitize_vec3(v: [f64; 3]) -> Result<[f64; 3], SpatialDistanceError> {
    if !v[0].is_finite() || !v[1].is_finite() || !v[2].is_finite() {
        return Err(SpatialDistanceError::NonFiniteInput);
    }
    Ok([
        sanitize_finite(v[0], 0.0),
        sanitize_finite(v[1], 0.0),
        sanitize_finite(v[2], 0.0),
    ])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttenuationCurve {
    InverseSquare,
    Linear,
    Exponential,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DistanceModel {
    pub curve: AttenuationCurve,
    pub reference_distance_m: f64,
    pub max_distance_m: f64,
    pub rolloff_factor: f64,
    pub min_gain: f64,
    pub max_gain: f64,
}

impl DistanceModel {
    pub fn new(
        curve: AttenuationCurve,
        reference_distance_m: f64,
        max_distance_m: f64,
        rolloff_factor: f64,
        min_gain: f64,
        max_gain: f64,
    ) -> Result<Self, SpatialDistanceError> {
        if !reference_distance_m.is_finite()
            || !max_distance_m.is_finite()
            || reference_distance_m <= 0.0
            || max_distance_m < reference_distance_m
        {
            return Err(SpatialDistanceError::InvalidDistanceRange);
        }
        if !rolloff_factor.is_finite() || rolloff_factor < 0.0 {
            return Err(SpatialDistanceError::InvalidRolloffFactor);
        }
        if !min_gain.is_finite() || !max_gain.is_finite() || min_gain < 0.0 || max_gain < min_gain {
            return Err(SpatialDistanceError::NonFiniteInput);
        }
        Ok(Self {
            curve,
            reference_distance_m,
            max_distance_m,
            rolloff_factor,
            min_gain,
            max_gain,
        })
    }

    pub fn gain_for_distance(&self, distance_m: f64) -> f64 {
        let d_raw = sanitize_non_negative(distance_m, self.reference_distance_m);
        let d = d_raw.clamp(
            self.reference_distance_m.max(MIN_DISTANCE_M),
            self.max_distance_m,
        );
        let ref_d = self.reference_distance_m.max(MIN_DISTANCE_M);
        let raw_gain = match self.curve {
            AttenuationCurve::InverseSquare => {
                let denom = ref_d + self.rolloff_factor * (d - ref_d);
                if denom <= 0.0 || !denom.is_finite() {
                    self.max_gain
                } else {
                    ref_d / denom
                }
            }
            AttenuationCurve::Linear => {
                let span = self.max_distance_m - ref_d;
                if span <= 0.0 {
                    1.0
                } else {
                    1.0 - self.rolloff_factor * ((d - ref_d) / span)
                }
            }
            AttenuationCurve::Exponential => (d / ref_d).powf(-self.rolloff_factor),
        };
        sanitize_finite(raw_gain, self.min_gain).clamp(self.min_gain, self.max_gain)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirAbsorptionConfig {
    pub absorption_db_per_meter_at_10khz: f64,
    pub humidity_percent: f64,
    pub temperature_c: f64,
    pub min_cutoff_hz: f64,
    pub max_cutoff_hz: f64,
}

impl AirAbsorptionConfig {
    pub fn new(
        absorption_db_per_meter_at_10khz: f64,
        humidity_percent: f64,
        temperature_c: f64,
        min_cutoff_hz: f64,
        max_cutoff_hz: f64,
    ) -> Result<Self, SpatialDistanceError> {
        if !absorption_db_per_meter_at_10khz.is_finite()
            || !(0.0..=10.0).contains(&absorption_db_per_meter_at_10khz)
        {
            return Err(SpatialDistanceError::InvalidAbsorptionCoefficient);
        }
        if !humidity_percent.is_finite() || !(0.0..=100.0).contains(&humidity_percent) {
            return Err(SpatialDistanceError::InvalidAbsorptionCoefficient);
        }
        if !temperature_c.is_finite() || !(-40.0..=60.0).contains(&temperature_c) {
            return Err(SpatialDistanceError::NonFiniteInput);
        }
        if !min_cutoff_hz.is_finite()
            || !max_cutoff_hz.is_finite()
            || min_cutoff_hz <= 0.0
            || max_cutoff_hz < min_cutoff_hz
        {
            return Err(SpatialDistanceError::NonFiniteInput);
        }
        Ok(Self {
            absorption_db_per_meter_at_10khz,
            humidity_percent,
            temperature_c,
            min_cutoff_hz,
            max_cutoff_hz,
        })
    }

    pub fn effective_cutoff_hz(&self, distance_m: f64) -> f64 {
        let d = sanitize_non_negative(distance_m, 0.0);
        let humidity_factor = 1.0 + 0.01 * (50.0 - self.humidity_percent);
        let temp_factor = 1.0 + 0.004 * (self.temperature_c - 20.0);
        let effective_db_per_m = (self.absorption_db_per_meter_at_10khz
            * humidity_factor.max(0.25)
            * temp_factor.max(0.5))
        .max(0.0);
        let attenuation = (effective_db_per_m * d * 0.05).max(0.0);
        let cutoff = self.max_cutoff_hz * (-attenuation).exp();
        sanitize_finite(cutoff, self.min_cutoff_hz).clamp(self.min_cutoff_hz, self.max_cutoff_hz)
    }

    pub fn lowpass_coeff(
        &self,
        distance_m: f64,
        sample_rate_hz: f64,
    ) -> Result<f64, SpatialDistanceError> {
        if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return Err(SpatialDistanceError::InvalidSampleRate);
        }
        let nyquist = sample_rate_hz * 0.49;
        let fc = self.effective_cutoff_hz(distance_m).min(nyquist);
        let omega = core::f64::consts::TAU * fc / sample_rate_hz;
        let coeff = 1.0 - (-omega).exp();
        Ok(sanitize_finite(coeff, 1.0).clamp(1.0e-6, 1.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirAbsorptionFilter {
    state: f64,
    coeff: f64,
}

impl AirAbsorptionFilter {
    pub fn new(coeff: f64) -> Self {
        Self {
            state: 0.0,
            coeff: sanitize_finite(coeff, 1.0).clamp(1.0e-6, 1.0),
        }
    }

    pub fn set_coeff(&mut self, coeff: f64) {
        self.coeff = sanitize_finite(coeff, 1.0).clamp(1.0e-6, 1.0);
    }

    pub fn reset(&mut self) {
        self.state = 0.0;
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let x = sanitize_finite(input, 0.0);
        let next = self.state + self.coeff * (x - self.state);
        self.state = flush_denormal(sanitize_finite(next, 0.0));
        self.state
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DopplerDelaySmoother {
    sample_rate_hz: f64,
    speed_of_sound_mps: f64,
    max_delay_samples: f64,
    max_slew_samples_per_sample: f64,
    smooth_alpha: f64,
    current_delay_samples: f64,
    initialized: bool,
}

impl DopplerDelaySmoother {
    pub fn new(
        sample_rate_hz: f64,
        speed_of_sound_mps: f64,
        max_delay_samples: f64,
        smoothing_time_ms: f64,
        max_slew_samples_per_sample: f64,
    ) -> Result<Self, SpatialDistanceError> {
        if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return Err(SpatialDistanceError::InvalidSampleRate);
        }
        if !speed_of_sound_mps.is_finite() || speed_of_sound_mps <= 0.0 {
            return Err(SpatialDistanceError::InvalidSpeedOfSound);
        }
        if !max_delay_samples.is_finite()
            || max_delay_samples < 1.0
            || max_delay_samples > (MAX_DELAY_SAMPLES - 2) as f64
        {
            return Err(SpatialDistanceError::InvalidMaxDelaySamples);
        }
        if !smoothing_time_ms.is_finite() || smoothing_time_ms < 0.0 {
            return Err(SpatialDistanceError::InvalidSmoothingTime);
        }
        if !max_slew_samples_per_sample.is_finite() || max_slew_samples_per_sample <= 0.0 {
            return Err(SpatialDistanceError::NonFiniteInput);
        }
        let smooth_alpha = if smoothing_time_ms == 0.0 {
            1.0
        } else {
            let tau_samples = sample_rate_hz * (smoothing_time_ms * 0.001);
            (1.0 - (-1.0 / tau_samples.max(1.0)).exp()).clamp(1.0e-6, 1.0)
        };
        Ok(Self {
            sample_rate_hz,
            speed_of_sound_mps,
            max_delay_samples,
            max_slew_samples_per_sample,
            smooth_alpha,
            current_delay_samples: 0.0,
            initialized: false,
        })
    }

    pub fn reset(&mut self) {
        self.current_delay_samples = 0.0;
        self.initialized = false;
    }

    pub fn target_delay_samples(&self, distance_m: f64) -> f64 {
        let d = sanitize_non_negative(distance_m, 0.0);
        let raw = (d / self.speed_of_sound_mps) * self.sample_rate_hz;
        sanitize_finite(raw, 0.0).clamp(0.0, self.max_delay_samples)
    }

    pub fn step_distance(&mut self, distance_m: f64) -> f64 {
        let target = self.target_delay_samples(distance_m);
        if !self.initialized {
            self.current_delay_samples = target;
            self.initialized = true;
            return target;
        }
        let delta = target - self.current_delay_samples;
        let smoothed_delta = delta * self.smooth_alpha;
        let clamped_delta = smoothed_delta.clamp(
            -self.max_slew_samples_per_sample,
            self.max_slew_samples_per_sample,
        );
        self.current_delay_samples =
            sanitize_finite(self.current_delay_samples + clamped_delta, target)
                .clamp(0.0, self.max_delay_samples);
        self.current_delay_samples
    }

    pub fn current_delay_samples(&self) -> f64 {
        self.current_delay_samples
    }

    pub fn doppler_pitch_ratio(&self, relative_velocity_mps: f64) -> f64 {
        let v = sanitize_finite(relative_velocity_mps, 0.0);
        let limit = self.speed_of_sound_mps * 0.5;
        let clamped_v = v.clamp(-limit, limit);
        let ratio = self.speed_of_sound_mps / (self.speed_of_sound_mps + clamped_v);
        let min_ratio = 1.0 / MAX_DOPPLER_SHIFT_RATIO;
        sanitize_finite(ratio, 1.0).clamp(min_ratio, MAX_DOPPLER_SHIFT_RATIO)
    }
}

#[derive(Debug, Clone)]
pub struct FixedDelayLine {
    buffer: [f64; MAX_DELAY_SAMPLES],
    write_index: usize,
}

impl Default for FixedDelayLine {
    fn default() -> Self {
        Self::new()
    }
}

impl FixedDelayLine {
    pub fn new() -> Self {
        Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_index: 0,
        }
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_index = 0;
    }

    pub fn push_and_read(&mut self, input: f64, delay_samples: f64) -> f64 {
        let x = flush_denormal(sanitize_finite(input, 0.0));
        self.buffer[self.write_index] = x;

        let max_d = (MAX_DELAY_SAMPLES - 2) as f64;
        let d = sanitize_non_negative(delay_samples, 0.0).clamp(0.0, max_d);
        let int_d = d.floor() as usize;
        let frac = d - (int_d as f64);

        let idx0 = (self.write_index + MAX_DELAY_SAMPLES - int_d) % MAX_DELAY_SAMPLES;
        let idx1 = (idx0 + MAX_DELAY_SAMPLES - 1) % MAX_DELAY_SAMPLES;

        let s0 = self.buffer[idx0];
        let s1 = self.buffer[idx1];
        let out = s0 + frac * (s1 - s0);

        self.write_index = (self.write_index + 1) % MAX_DELAY_SAMPLES;
        flush_denormal(sanitize_finite(out, 0.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomGeometry {
    pub width_m: f64,
    pub depth_m: f64,
    pub height_m: f64,
    pub wall_reflectivity: [f64; EARLY_REFLECTION_COUNT],
}

impl RoomGeometry {
    pub fn new(
        width_m: f64,
        depth_m: f64,
        height_m: f64,
        wall_reflectivity: [f64; EARLY_REFLECTION_COUNT],
    ) -> Result<Self, SpatialDistanceError> {
        if !width_m.is_finite()
            || !depth_m.is_finite()
            || !height_m.is_finite()
            || width_m <= 0.0
            || depth_m <= 0.0
            || height_m <= 0.0
        {
            return Err(SpatialDistanceError::InvalidRoomDimensions);
        }
        for r in wall_reflectivity {
            if !r.is_finite() || !(0.0..=1.0).contains(&r) {
                return Err(SpatialDistanceError::InvalidAbsorptionCoefficient);
            }
        }
        Ok(Self {
            width_m,
            depth_m,
            height_m,
            wall_reflectivity,
        })
    }

    pub fn image_sources(&self, source_pos: [f64; 3]) -> [[f64; 3]; EARLY_REFLECTION_COUNT] {
        let sx = source_pos[0].clamp(0.0, self.width_m);
        let sy = source_pos[1].clamp(0.0, self.depth_m);
        let sz = source_pos[2].clamp(0.0, self.height_m);
        [
            [-sx, sy, sz],
            [2.0 * self.width_m - sx, sy, sz],
            [sx, -sy, sz],
            [sx, 2.0 * self.depth_m - sy, sz],
            [sx, sy, -sz],
            [sx, sy, 2.0 * self.height_m - sz],
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EarlyReflectionTap {
    pub surface_index: u8,
    pub distance_m: f64,
    pub delay_samples: f64,
    pub gain_linear: f64,
    pub lowpass_coeff: f64,
    pub direction: [f64; 3],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MultiChannelPan {
    gains: [f64; MAX_OUTPUT_CHANNELS],
    channel_count: usize,
}

impl MultiChannelPan {
    pub fn new(channel_count: usize) -> Result<Self, SpatialDistanceError> {
        if channel_count == 0 || channel_count > MAX_OUTPUT_CHANNELS {
            return Err(SpatialDistanceError::InvalidChannelCount);
        }
        let mut gains = [0.0; MAX_OUTPUT_CHANNELS];
        let uniform = 1.0 / (channel_count as f64).sqrt();
        for g in gains.iter_mut().take(channel_count) {
            *g = uniform;
        }
        Ok(Self {
            gains,
            channel_count,
        })
    }

    pub fn set_gains(&mut self, raw_gains: &[f64]) -> Result<(), SpatialDistanceError> {
        if raw_gains.len() != self.channel_count {
            return Err(SpatialDistanceError::InvalidChannelCount);
        }
        for (dst, src) in self
            .gains
            .iter_mut()
            .take(self.channel_count)
            .zip(raw_gains)
        {
            *dst = sanitize_non_negative(*src, 0.0);
        }
        for dst in self.gains.iter_mut().skip(self.channel_count) {
            *dst = 0.0;
        }
        Ok(())
    }

    pub fn normalize_energy(&mut self) {
        let energy = self.total_energy();
        if energy <= DENORMAL_THRESHOLD || !energy.is_finite() {
            let uniform = 1.0 / (self.channel_count as f64).sqrt();
            for g in self.gains.iter_mut().take(self.channel_count) {
                *g = uniform;
            }
            return;
        }
        let inv_norm = 1.0 / energy.sqrt();
        for g in self.gains.iter_mut().take(self.channel_count) {
            *g = flush_denormal(sanitize_non_negative(*g * inv_norm, 0.0));
        }
    }

    pub fn normalize_amplitude(&mut self) {
        let mut sum = 0.0;
        for g in self.gains.iter().take(self.channel_count) {
            sum += sanitize_non_negative(*g, 0.0);
        }
        if sum <= DENORMAL_THRESHOLD || !sum.is_finite() {
            let uniform = 1.0 / (self.channel_count as f64);
            for g in self.gains.iter_mut().take(self.channel_count) {
                *g = uniform;
            }
            return;
        }
        let inv_sum = 1.0 / sum;
        for g in self.gains.iter_mut().take(self.channel_count) {
            *g = flush_denormal(sanitize_non_negative(*g * inv_sum, 0.0));
        }
    }

    pub fn gains(&self) -> &[f64] {
        &self.gains[..self.channel_count]
    }

    pub fn total_energy(&self) -> f64 {
        let mut sum = 0.0;
        for g in self.gains.iter().take(self.channel_count) {
            let cleaned = sanitize_finite(*g, 0.0);
            sum += cleaned * cleaned;
        }
        flush_denormal(sanitize_finite(sum, 0.0))
    }

    pub fn pan_from_direction(
        direction: [f64; 3],
        speaker_directions: &[[f64; 3]],
    ) -> Result<Self, SpatialDistanceError> {
        let count = speaker_directions.len();
        if count == 0 || count > MAX_OUTPUT_CHANNELS {
            return Err(SpatialDistanceError::InvalidChannelCount);
        }
        let src = normalize_vec3(sanitize_vec3(direction)?);
        let mut pan = Self::new(count)?;
        let mut raw = [0.0; MAX_OUTPUT_CHANNELS];
        for (idx, spk) in speaker_directions.iter().enumerate() {
            let spk_dir = normalize_vec3(sanitize_vec3(*spk)?);
            let dot = src[0] * spk_dir[0] + src[1] * spk_dir[1] + src[2] * spk_dir[2];
            let weight = ((dot + 1.0) * 0.5).max(0.0);
            raw[idx] = weight * weight;
        }
        pan.set_gains(&raw[..count])?;
        pan.normalize_energy();
        Ok(pan)
    }

    pub fn pan_from_azimuth_elevation(
        azimuth_rad: f64,
        elevation_rad: f64,
        speaker_directions: &[[f64; 3]],
    ) -> Result<Self, SpatialDistanceError> {
        if !azimuth_rad.is_finite() || !elevation_rad.is_finite() {
            return Err(SpatialDistanceError::NonFiniteInput);
        }
        let cos_el = elevation_rad.cos();
        let dir = [
            azimuth_rad.sin() * cos_el,
            azimuth_rad.cos() * cos_el,
            elevation_rad.sin(),
        ];
        Self::pan_from_direction(dir, speaker_directions)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialDistanceFrame {
    pub direct_distance_m: f64,
    pub direct_gain: f64,
    pub direct_lowpass_coeff: f64,
    pub direct_delay_samples: f64,
    pub direct_direction: [f64; 3],
    pub reflections: [EarlyReflectionTap; EARLY_REFLECTION_COUNT],
    pub pan: MultiChannelPan,
}

#[derive(Debug, Clone)]
pub struct SpatialDistanceProcessor {
    distance_model: DistanceModel,
    air_absorption: AirAbsorptionConfig,
    doppler_smoother: DopplerDelaySmoother,
    room: RoomGeometry,
    direct_filter: AirAbsorptionFilter,
    direct_delay_line: FixedDelayLine,
    sample_rate_hz: f64,
    speed_of_sound_mps: f64,
    speaker_directions: [[f64; 3]; MAX_OUTPUT_CHANNELS],
    channel_count: usize,
}

impl SpatialDistanceProcessor {
    pub fn new(
        distance_model: DistanceModel,
        air_absorption: AirAbsorptionConfig,
        doppler_smoother: DopplerDelaySmoother,
        room: RoomGeometry,
        sample_rate_hz: f64,
        speed_of_sound_mps: f64,
        speaker_directions: &[[f64; 3]],
    ) -> Result<Self, SpatialDistanceError> {
        if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return Err(SpatialDistanceError::InvalidSampleRate);
        }
        if !speed_of_sound_mps.is_finite() || speed_of_sound_mps <= 0.0 {
            return Err(SpatialDistanceError::InvalidSpeedOfSound);
        }
        let channel_count = speaker_directions.len();
        if channel_count == 0 || channel_count > MAX_OUTPUT_CHANNELS {
            return Err(SpatialDistanceError::InvalidChannelCount);
        }
        let mut stored_dirs = [[0.0; 3]; MAX_OUTPUT_CHANNELS];
        for (dst, src) in stored_dirs.iter_mut().zip(speaker_directions) {
            *dst = normalize_vec3(sanitize_vec3(*src)?);
        }
        Ok(Self {
            distance_model,
            air_absorption,
            doppler_smoother,
            room,
            direct_filter: AirAbsorptionFilter::new(1.0),
            direct_delay_line: FixedDelayLine::new(),
            sample_rate_hz,
            speed_of_sound_mps,
            speaker_directions: stored_dirs,
            channel_count,
        })
    }

    pub fn reset(&mut self) {
        self.doppler_smoother.reset();
        self.direct_filter.reset();
        self.direct_delay_line.reset();
    }

    pub fn compute_frame(
        &mut self,
        source_pos: [f64; 3],
        listener_pos: [f64; 3],
    ) -> Result<SpatialDistanceFrame, SpatialDistanceError> {
        let src = sanitize_vec3(source_pos)?;
        let lst = sanitize_vec3(listener_pos)?;
        let direct_vec = [src[0] - lst[0], src[1] - lst[1], src[2] - lst[2]];
        let direct_distance_m = vec3_norm(direct_vec).max(MIN_DISTANCE_M);
        let direct_direction = normalize_vec3(direct_vec);
        let direct_gain = self.distance_model.gain_for_distance(direct_distance_m);
        let direct_lowpass_coeff = self
            .air_absorption
            .lowpass_coeff(direct_distance_m, self.sample_rate_hz)?;
        let direct_delay_samples = self.doppler_smoother.step_distance(direct_distance_m);
        let pan = MultiChannelPan::pan_from_direction(
            direct_direction,
            &self.speaker_directions[..self.channel_count],
        )?;

        let images = self.room.image_sources(src);
        let mut reflections = [EarlyReflectionTap {
            surface_index: 0,
            distance_m: MIN_DISTANCE_M,
            delay_samples: 0.0,
            gain_linear: 0.0,
            lowpass_coeff: 1.0,
            direction: [0.0, 1.0, 0.0],
        }; EARLY_REFLECTION_COUNT];

        let max_delay = (MAX_DELAY_SAMPLES - 2) as f64;
        for (idx, img) in images.iter().enumerate() {
            let v = [img[0] - lst[0], img[1] - lst[1], img[2] - lst[2]];
            let dist = vec3_norm(v).max(MIN_DISTANCE_M);
            let delay =
                ((dist / self.speed_of_sound_mps) * self.sample_rate_hz).clamp(0.0, max_delay);
            let base_gain = self.distance_model.gain_for_distance(dist);
            let reflectivity = self.room.wall_reflectivity[idx];
            let lp = self
                .air_absorption
                .lowpass_coeff(dist, self.sample_rate_hz)?;
            reflections[idx] = EarlyReflectionTap {
                surface_index: idx as u8,
                distance_m: dist,
                delay_samples: delay,
                gain_linear: flush_denormal(sanitize_non_negative(base_gain * reflectivity, 0.0)),
                lowpass_coeff: lp,
                direction: normalize_vec3(v),
            };
        }

        Ok(SpatialDistanceFrame {
            direct_distance_m,
            direct_gain,
            direct_lowpass_coeff,
            direct_delay_samples,
            direct_direction,
            reflections,
            pan,
        })
    }

    pub fn process_direct_sample(&mut self, input: f64, frame: &SpatialDistanceFrame) -> f64 {
        self.direct_filter.set_coeff(frame.direct_lowpass_coeff);
        let delayed = self
            .direct_delay_line
            .push_and_read(input, frame.direct_delay_samples);
        let filtered = self.direct_filter.process_sample(delayed);
        let gain = sanitize_non_negative(frame.direct_gain, 0.0);
        flush_denormal(sanitize_finite(filtered * gain, 0.0))
    }
}

fn vec3_norm(v: [f64; 3]) -> f64 {
    let sq = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    sanitize_non_negative(sq, 0.0).sqrt()
}

fn normalize_vec3(v: [f64; 3]) -> [f64; 3] {
    let norm = vec3_norm(v);
    if norm <= DENORMAL_THRESHOLD || !norm.is_finite() {
        return [0.0, 1.0, 0.0];
    }
    let inv = 1.0 / norm;
    [
        sanitize_finite(v[0] * inv, 0.0),
        sanitize_finite(v[1] * inv, 1.0),
        sanitize_finite(v[2] * inv, 0.0),
    ]
}

#[cfg(test)]
mod tests;
