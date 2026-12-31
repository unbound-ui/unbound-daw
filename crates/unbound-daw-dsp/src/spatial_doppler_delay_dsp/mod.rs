const MAX_DELAY_SAMPLES: usize = 8192;
const DELAY_MASK: usize = MAX_DELAY_SAMPLES - 1;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;
const DEFAULT_SPEED_OF_SOUND_MPS: f32 = 343.0;
const MIN_DISTANCE_M: f32 = 0.01;
const MAX_DISTANCE_M: f32 = 10_000.0;
const DEFAULT_REFERENCE_DISTANCE_M: f32 = 1.0;
const DEFAULT_MAX_DISTANCE_M: f32 = 100.0;
const DEFAULT_ROLLOFF: f32 = 1.0;
const DEFAULT_AIR_ABSORPTION: f32 = 0.025;
const DEFAULT_MIN_CUTOFF_HZ: f32 = 400.0;
const DEFAULT_MAX_CUTOFF_HZ: f32 = 20_000.0;
const DEFAULT_DELAY_SMOOTH_MS: f32 = 12.0;
const DEFAULT_GAIN_SMOOTH_MS: f32 = 5.0;
const DENORMAL_THRESHOLD: f32 = 1.0e-18;
const TWO_PI: f32 = 6.283_185_5;
const LN_2: f32 = 0.693_147_2;
const INV_LN_2: f32 = 1.442_695;
const SQRT_2: f32 = 1.414_213_5;
const MAX_ATTENUATION_GAIN: f32 = 2.0;
const MAX_DOPPLER_STEP_SAMPLES: f32 = 0.35;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpatialError {
    InvalidSampleRate,
    InvalidSpeedOfSound,
    InvalidDistanceRange,
    InvalidRolloff,
    InvalidAirAbsorption,
    InvalidCutoffRange,
    InvalidSmoothingTime,
    InvalidBufferLength,
}

impl SpatialError {
    pub const fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：须为有限值且位于 8000 至 384000 Hz 之间",
            Self::InvalidSpeedOfSound => "声速无效：须为大于 0 的有限值",
            Self::InvalidDistanceRange => "距离参数无效：参考距离须大于 0 且最大距离须大于参考距离",
            Self::InvalidRolloff => "衰减系数无效：须为不小于 0 的有限值",
            Self::InvalidAirAbsorption => "空气吸收系数无效：须为不小于 0 的有限值",
            Self::InvalidCutoffRange => {
                "空气低通截止频率范围无效：须为有限值且满足最低频率不超过最高频率"
            }
            Self::InvalidSmoothingTime => "平滑时间常数无效：须为不小于 0 的有限值",
            Self::InvalidBufferLength => "音频缓冲区长度不一致：输入与输出切片长度须相同",
        }
    }
}

impl core::fmt::Display for SpatialError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AttenuationModel {
    #[default]
    InverseSquare,
    Logarithmic,
    Linear,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialDopplerConfig {
    pub sample_rate_hz: f32,
    pub speed_of_sound_mps: f32,
    pub attenuation_model: AttenuationModel,
    pub reference_distance_m: f32,
    pub max_distance_m: f32,
    pub rolloff: f32,
    pub air_absorption: f32,
    pub min_cutoff_hz: f32,
    pub max_cutoff_hz: f32,
    pub delay_smooth_ms: f32,
    pub gain_smooth_ms: f32,
    pub doppler_enabled: bool,
}

impl Default for SpatialDopplerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            attenuation_model: AttenuationModel::InverseSquare,
            reference_distance_m: DEFAULT_REFERENCE_DISTANCE_M,
            max_distance_m: DEFAULT_MAX_DISTANCE_M,
            rolloff: DEFAULT_ROLLOFF,
            air_absorption: DEFAULT_AIR_ABSORPTION,
            min_cutoff_hz: DEFAULT_MIN_CUTOFF_HZ,
            max_cutoff_hz: DEFAULT_MAX_CUTOFF_HZ,
            delay_smooth_ms: DEFAULT_DELAY_SMOOTH_MS,
            gain_smooth_ms: DEFAULT_GAIN_SMOOTH_MS,
            doppler_enabled: true,
        }
    }
}

impl SpatialDopplerConfig {
    pub fn validate(&self) -> Result<(), SpatialError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(SpatialError::InvalidSampleRate);
        }
        if !self.speed_of_sound_mps.is_finite() || self.speed_of_sound_mps <= 0.0 {
            return Err(SpatialError::InvalidSpeedOfSound);
        }
        if !self.reference_distance_m.is_finite()
            || !self.max_distance_m.is_finite()
            || self.reference_distance_m <= 0.0
            || self.max_distance_m <= self.reference_distance_m
        {
            return Err(SpatialError::InvalidDistanceRange);
        }
        if !self.rolloff.is_finite() || self.rolloff < 0.0 {
            return Err(SpatialError::InvalidRolloff);
        }
        if !self.air_absorption.is_finite() || self.air_absorption < 0.0 {
            return Err(SpatialError::InvalidAirAbsorption);
        }
        if !self.min_cutoff_hz.is_finite()
            || !self.max_cutoff_hz.is_finite()
            || self.min_cutoff_hz <= 0.0
            || self.max_cutoff_hz < self.min_cutoff_hz
        {
            return Err(SpatialError::InvalidCutoffRange);
        }
        if !self.delay_smooth_ms.is_finite()
            || self.delay_smooth_ms < 0.0
            || !self.gain_smooth_ms.is_finite()
            || self.gain_smooth_ms < 0.0
        {
            return Err(SpatialError::InvalidSmoothingTime);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialTelemetry {
    pub distance_m: f32,
    pub target_gain: f32,
    pub smoothed_gain: f32,
    pub target_delay_samples: f32,
    pub smoothed_delay_samples: f32,
    pub cutoff_hz: f32,
    pub pitch_ratio_estimate: f32,
}

#[derive(Debug, Clone)]
pub struct SpatialDopplerProcessor {
    delay_line: [f32; MAX_DELAY_SAMPLES],
    write_index: usize,
    config: SpatialDopplerConfig,
    lpf_state: f32,
    lpf_coeff: f32,
    target_distance_m: f32,
    target_gain: f32,
    smoothed_gain: f32,
    target_delay_samples: f32,
    smoothed_delay_samples: f32,
    delay_smooth_coeff: f32,
    gain_smooth_coeff: f32,
    current_cutoff_hz: f32,
    last_pitch_ratio: f32,
}

impl SpatialDopplerProcessor {
    pub fn new(config: SpatialDopplerConfig) -> Result<Self, SpatialError> {
        config.validate()?;
        let ref_d = config.reference_distance_m;
        let delay_smooth_coeff = one_pole_time_coeff(config.delay_smooth_ms, config.sample_rate_hz);
        let gain_smooth_coeff = one_pole_time_coeff(config.gain_smooth_ms, config.sample_rate_hz);
        let mut processor = Self {
            delay_line: [0.0; MAX_DELAY_SAMPLES],
            write_index: 0,
            config,
            lpf_state: 0.0,
            lpf_coeff: 1.0,
            target_distance_m: ref_d,
            target_gain: 1.0,
            smoothed_gain: 1.0,
            target_delay_samples: 0.0,
            smoothed_delay_samples: 0.0,
            delay_smooth_coeff,
            gain_smooth_coeff,
            current_cutoff_hz: config.max_cutoff_hz,
            last_pitch_ratio: 1.0,
        };
        processor.set_distance_m(ref_d);
        processor.snap_to_target();
        Ok(processor)
    }

    pub fn with_sample_rate(sample_rate_hz: f32) -> Result<Self, SpatialError> {
        let config = SpatialDopplerConfig {
            sample_rate_hz,
            ..SpatialDopplerConfig::default()
        };
        Self::new(config)
    }

    pub fn config(&self) -> SpatialDopplerConfig {
        self.config
    }

    pub fn update_config(&mut self, config: SpatialDopplerConfig) -> Result<(), SpatialError> {
        config.validate()?;
        self.config = config;
        self.delay_smooth_coeff =
            one_pole_time_coeff(config.delay_smooth_ms, config.sample_rate_hz);
        self.gain_smooth_coeff = one_pole_time_coeff(config.gain_smooth_ms, config.sample_rate_hz);
        self.set_distance_m(self.target_distance_m);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.delay_line = [0.0; MAX_DELAY_SAMPLES];
        self.write_index = 0;
        self.lpf_state = 0.0;
        self.snap_to_target();
    }

    pub fn snap_to_target(&mut self) {
        self.smoothed_gain = self.target_gain;
        self.smoothed_delay_samples = self.target_delay_samples;
        self.last_pitch_ratio = 1.0;
    }

    pub fn set_distance_m(&mut self, distance_m: f32) {
        let sanitized = sanitize_distance(distance_m);
        self.target_distance_m = sanitized;
        self.target_gain = self.compute_attenuation_gain(sanitized);
        self.current_cutoff_hz = self.compute_air_cutoff_hz(sanitized);
        self.lpf_coeff = one_pole_lpf_coeff(self.current_cutoff_hz, self.config.sample_rate_hz);
        self.target_delay_samples = self.compute_delay_samples(sanitized);
    }

    pub fn compute_attenuation_gain(&self, distance_m: f32) -> f32 {
        let d = sanitize_distance(distance_m);
        let ref_d = self.config.reference_distance_m;
        let max_d = self.config.max_distance_m;
        let rolloff = self.config.rolloff;
        if d <= ref_d || rolloff <= 0.0 {
            return 1.0;
        }
        let raw = match self.config.attenuation_model {
            AttenuationModel::InverseSquare => {
                let denom = ref_d + rolloff * (d - ref_d);
                if denom <= 0.0 {
                    1.0
                } else {
                    clamp_f32(ref_d / denom, 0.0, MAX_ATTENUATION_GAIN)
                }
            }
            AttenuationModel::Logarithmic => {
                let ratio_max = max_d / ref_d;
                let denom = ln_approx(ratio_max);
                if denom <= DENORMAL_THRESHOLD {
                    0.0
                } else {
                    let ratio_d = clamp_f32(d / ref_d, 1.0, ratio_max);
                    clamp_f32(1.0 - rolloff * ln_approx(ratio_d) / denom, 0.0, 1.0)
                }
            }
            AttenuationModel::Linear => {
                let span = max_d - ref_d;
                if span <= DENORMAL_THRESHOLD {
                    0.0
                } else {
                    clamp_f32(1.0 - rolloff * (d - ref_d) / span, 0.0, 1.0)
                }
            }
        };
        sanitize_sample(raw)
    }

    pub fn compute_air_cutoff_hz(&self, distance_m: f32) -> f32 {
        let d = sanitize_distance(distance_m);
        let effective_d = if d > self.config.reference_distance_m {
            d - self.config.reference_distance_m
        } else {
            0.0
        };
        let nyquist_cap = self.config.sample_rate_hz * 0.45;
        let max_hz = clamp_f32(
            self.config.max_cutoff_hz,
            self.config.min_cutoff_hz,
            nyquist_cap,
        );
        let min_hz = clamp_f32(self.config.min_cutoff_hz, 20.0, max_hz);
        let atten = exp_approx(-self.config.air_absorption * effective_d);
        clamp_f32(min_hz + (max_hz - min_hz) * atten, min_hz, max_hz)
    }

    fn compute_delay_samples(&self, distance_m: f32) -> f32 {
        if !self.config.doppler_enabled {
            return 0.0;
        }
        let max_delay = (MAX_DELAY_SAMPLES - 4) as f32;
        let samples = (distance_m / self.config.speed_of_sound_mps) * self.config.sample_rate_hz;
        if !samples.is_finite() {
            return 0.0;
        }
        clamp_f32(samples, 0.0, max_delay)
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let clean_in = sanitize_sample(input);
        self.delay_line[self.write_index] = clean_in;

        let prev_delay = self.smoothed_delay_samples;
        let target_delay = self.target_delay_samples;
        let raw_next_delay = prev_delay + self.delay_smooth_coeff * (target_delay - prev_delay);
        let delta_delay = clamp_f32(
            raw_next_delay - prev_delay,
            -MAX_DOPPLER_STEP_SAMPLES,
            MAX_DOPPLER_STEP_SAMPLES,
        );
        let max_delay = (MAX_DELAY_SAMPLES - 4) as f32;
        self.smoothed_delay_samples = clamp_f32(prev_delay + delta_delay, 0.0, max_delay);
        self.last_pitch_ratio = sanitize_positive_or(1.0 - delta_delay, 1.0);

        let delayed = self.read_fractional_cubic(self.smoothed_delay_samples);

        let filtered = self.lpf_state + self.lpf_coeff * (delayed - self.lpf_state);
        self.lpf_state = sanitize_sample(filtered);

        let next_gain =
            self.smoothed_gain + self.gain_smooth_coeff * (self.target_gain - self.smoothed_gain);
        self.smoothed_gain = clamp_f32(
            sanitize_non_negative_or(next_gain, 0.0),
            0.0,
            MAX_ATTENUATION_GAIN,
        );

        let out = sanitize_sample(self.lpf_state * self.smoothed_gain);
        self.write_index = (self.write_index + 1) & DELAY_MASK;
        out
    }

    pub fn process_block(&mut self, input: &[f32], output: &mut [f32]) -> Result<(), SpatialError> {
        if input.len() != output.len() {
            return Err(SpatialError::InvalidBufferLength);
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample(*src);
        }
        Ok(())
    }

    pub fn process_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn telemetry(&self) -> SpatialTelemetry {
        SpatialTelemetry {
            distance_m: self.target_distance_m,
            target_gain: self.target_gain,
            smoothed_gain: self.smoothed_gain,
            target_delay_samples: self.target_delay_samples,
            smoothed_delay_samples: self.smoothed_delay_samples,
            cutoff_hz: self.current_cutoff_hz,
            pitch_ratio_estimate: self.last_pitch_ratio,
        }
    }

    fn read_fractional_cubic(&self, delay_samples: f32) -> f32 {
        let max_delay = (MAX_DELAY_SAMPLES - 4) as f32;
        let d = clamp_f32(delay_samples, 0.0, max_delay);
        let int_delay = d as usize;
        let frac = d - (int_delay as f32);
        let base = self.write_index.wrapping_sub(int_delay) & DELAY_MASK;
        if frac <= DENORMAL_THRESHOLD {
            return sanitize_sample(self.delay_line[base]);
        }
        let i0 = base.wrapping_add(1) & DELAY_MASK;
        let i1 = base;
        let i2 = base.wrapping_sub(1) & DELAY_MASK;
        let i3 = base.wrapping_sub(2) & DELAY_MASK;
        let y0 = self.delay_line[i0];
        let y1 = self.delay_line[i1];
        let y2 = self.delay_line[i2];
        let y3 = self.delay_line[i3];
        let c0 = y1;
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
        sanitize_sample(((c3 * frac + c2) * frac + c1) * frac + c0)
    }
}

fn clamp_f32(x: f32, min_v: f32, max_v: f32) -> f32 {
    if !x.is_finite() {
        return min_v;
    }
    if x < min_v {
        min_v
    } else if x > max_v {
        max_v
    } else {
        x
    }
}

fn sanitize_sample(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn sanitize_positive_or(x: f32, fallback: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        fallback
    } else {
        x
    }
}

fn sanitize_non_negative_or(x: f32, fallback: f32) -> f32 {
    if !x.is_finite() || x < 0.0 {
        fallback
    } else {
        x
    }
}

fn sanitize_distance(distance_m: f32) -> f32 {
    if !distance_m.is_finite() || distance_m <= MIN_DISTANCE_M {
        MIN_DISTANCE_M
    } else if distance_m >= MAX_DISTANCE_M {
        MAX_DISTANCE_M
    } else {
        distance_m
    }
}

fn one_pole_time_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    if !time_ms.is_finite()
        || time_ms <= 0.0
        || !sample_rate_hz.is_finite()
        || sample_rate_hz <= 0.0
    {
        return 1.0;
    }
    let samples = (time_ms * 0.001) * sample_rate_hz;
    if samples <= 1.0 {
        return 1.0;
    }
    clamp_f32(1.0 - exp_approx(-1.0 / samples), 0.0, 1.0)
}

fn one_pole_lpf_coeff(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    if !cutoff_hz.is_finite() || !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
        return 1.0;
    }
    let omega = TWO_PI * clamp_f32(cutoff_hz, 20.0, sample_rate_hz * 0.45) / sample_rate_hz;
    clamp_f32(1.0 - exp_approx(-omega), 0.0, 1.0)
}

fn ln_approx(x: f32) -> f32 {
    if !x.is_finite() || x <= DENORMAL_THRESHOLD {
        return 0.0;
    }
    let bits = x.to_bits();
    let exp_bits = ((bits >> 23) & 0xff) as i32;
    let frac_bits = bits & 0x007f_ffff;
    let mut exp = exp_bits - 127;
    let mut m = f32::from_bits(frac_bits | 0x3f80_0000);
    if m > SQRT_2 {
        m *= 0.5;
        exp += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let poly = t * (2.0 + t2 * (0.666_666_7 + t2 * (0.4 + t2 * 0.285_714_3)));
    (exp as f32) * LN_2 + poly
}

fn exp_approx(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let xc = clamp_f32(x, -87.0, 87.0);
    let k_f = xc * INV_LN_2;
    let k_raw = if k_f >= 0.0 {
        (k_f + 0.5) as i32
    } else {
        (k_f - 0.5) as i32
    };
    let k = if k_raw < -126 {
        -126
    } else if k_raw > 126 {
        126
    } else {
        k_raw
    };
    let r = xc - (k as f32) * LN_2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let p = 1.0 + r + r2 * 0.5 + r3 * 0.166_666_67 + r4 * 0.041_666_668 + r5 * 0.008_333_334;
    let pow2 = f32::from_bits(((k + 127) as u32) << 23);
    let res = p * pow2;
    if !res.is_finite() || res < DENORMAL_THRESHOLD {
        0.0
    } else {
        res
    }
}

#[cfg(test)]
mod tests;
