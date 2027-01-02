#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384000.0;
const MIN_ALLOWED_FREQ_HZ: f32 = 20.0;
const NYQUIST_SAFETY_RATIO: f32 = 0.45;
const MIN_RESONANCE_Q: f32 = 0.5;
const MAX_RESONANCE_Q: f32 = 20.0;
const MIN_ENV_MS: f32 = 0.1;
const MAX_ENV_MS: f32 = 2000.0;
const MIN_SENSITIVITY: f32 = 0.0;
const MAX_SENSITIVITY: f32 = 20.0;
const MIN_DRIVE: f32 = 0.1;
const MAX_DRIVE: f32 = 8.0;
const MIN_OUTPUT_GAIN: f32 = 0.0;
const MAX_OUTPUT_GAIN: f32 = 4.0;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const PI: f32 = core::f32::consts::PI;
const FRAC_PI_2: f32 = core::f32::consts::FRAC_PI_2;
const FRAC_PI_4: f32 = core::f32::consts::FRAC_PI_4;
const LN_2: f32 = core::f32::consts::LN_2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoWahError {
    InvalidSampleRate,
    InvalidFrequencyRange,
    InvalidResonance,
    InvalidEnvelopeTime,
    InvalidSensitivity,
    InvalidRangeLimit,
    InvalidMix,
    InvalidDrive,
    InvalidOutputGain,
}

impl fmt::Display for AutoWahError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => {
                f.write_str("采样率必须为有限正数且位于 8000.0 至 384000.0 Hz 之间")
            }
            Self::InvalidFrequencyRange => f.write_str(
                "扫频频率范围非法：最小频率必须高于 20.0 Hz、小于最大频率且低于奈奎斯特安全上限",
            ),
            Self::InvalidResonance => {
                f.write_str("共振品质因数 Q 必须为有限正数且位于 0.5 至 20.0 之间")
            }
            Self::InvalidEnvelopeTime => {
                f.write_str("包络启动或释放时间必须为有限正数且位于 0.1 至 2000.0 ms 之间")
            }
            Self::InvalidSensitivity => {
                f.write_str("包络灵敏度必须为有限值且位于 0.0 至 20.0 之间")
            }
            Self::InvalidRangeLimit => {
                f.write_str("扫频限幅比例非法：下限必须小于上限且位于 0.0 至 1.0 之间")
            }
            Self::InvalidMix => f.write_str("干湿比必须为有限值且位于 0.0 至 1.0 之间"),
            Self::InvalidDrive => f.write_str("输入驱动增益必须为有限正数且位于 0.1 至 8.0 之间"),
            Self::InvalidOutputGain => f.write_str("输出增益必须为有限正数且位于 0.0 至 4.0 之间"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SweepDirection {
    #[default]
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutoWahConfig {
    pub min_freq_hz: f32,
    pub max_freq_hz: f32,
    pub resonance_q: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub sensitivity: f32,
    pub range_low_norm: f32,
    pub range_high_norm: f32,
    pub sweep_direction: SweepDirection,
    pub mix: f32,
    pub drive: f32,
    pub output_gain: f32,
}

impl Default for AutoWahConfig {
    fn default() -> Self {
        Self {
            min_freq_hz: 250.0,
            max_freq_hz: 3200.0,
            resonance_q: 4.5,
            attack_ms: 6.0,
            release_ms: 120.0,
            sensitivity: 2.5,
            range_low_norm: 0.0,
            range_high_norm: 1.0,
            sweep_direction: SweepDirection::Up,
            mix: 0.85,
            drive: 1.0,
            output_gain: 1.0,
        }
    }
}

impl AutoWahConfig {
    pub fn validate(&self, sample_rate: f32) -> Result<(), AutoWahError> {
        validate_sample_rate(sample_rate)?;
        let nyquist_limit = sample_rate * NYQUIST_SAFETY_RATIO;
        if !self.min_freq_hz.is_finite()
            || !self.max_freq_hz.is_finite()
            || self.min_freq_hz < MIN_ALLOWED_FREQ_HZ
            || self.max_freq_hz <= self.min_freq_hz
            || self.max_freq_hz > nyquist_limit
        {
            return Err(AutoWahError::InvalidFrequencyRange);
        }
        if !self.resonance_q.is_finite()
            || self.resonance_q < MIN_RESONANCE_Q
            || self.resonance_q > MAX_RESONANCE_Q
        {
            return Err(AutoWahError::InvalidResonance);
        }
        validate_env_time(self.attack_ms)?;
        validate_env_time(self.release_ms)?;
        if !self.sensitivity.is_finite()
            || self.sensitivity < MIN_SENSITIVITY
            || self.sensitivity > MAX_SENSITIVITY
        {
            return Err(AutoWahError::InvalidSensitivity);
        }
        if !self.range_low_norm.is_finite()
            || !self.range_high_norm.is_finite()
            || self.range_low_norm < 0.0
            || self.range_high_norm > 1.0
            || self.range_low_norm >= self.range_high_norm
        {
            return Err(AutoWahError::InvalidRangeLimit);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(AutoWahError::InvalidMix);
        }
        if !self.drive.is_finite() || self.drive < MIN_DRIVE || self.drive > MAX_DRIVE {
            return Err(AutoWahError::InvalidDrive);
        }
        if !self.output_gain.is_finite()
            || self.output_gain < MIN_OUTPUT_GAIN
            || self.output_gain > MAX_OUTPUT_GAIN
        {
            return Err(AutoWahError::InvalidOutputGain);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PeakEnvelopeFollower {
    sample_rate: f32,
    attack_coeff: f32,
    release_coeff: f32,
    envelope: f32,
}

impl PeakEnvelopeFollower {
    pub fn new(sample_rate: f32, attack_ms: f32, release_ms: f32) -> Result<Self, AutoWahError> {
        validate_sample_rate(sample_rate)?;
        validate_env_time(attack_ms)?;
        validate_env_time(release_ms)?;
        Ok(Self {
            sample_rate,
            attack_coeff: calc_one_pole_coeff(attack_ms, sample_rate),
            release_coeff: calc_one_pole_coeff(release_ms, sample_rate),
            envelope: 0.0,
        })
    }

    pub fn set_times(&mut self, attack_ms: f32, release_ms: f32) -> Result<(), AutoWahError> {
        validate_env_time(attack_ms)?;
        validate_env_time(release_ms)?;
        self.attack_coeff = calc_one_pole_coeff(attack_ms, self.sample_rate);
        self.release_coeff = calc_one_pole_coeff(release_ms, self.sample_rate);
        Ok(())
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let level = abs_f32(sanitize_f32(input));
        let coeff = if level > self.envelope {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        let next = coeff * self.envelope + (1.0 - coeff) * level;
        self.envelope = sanitize_f32(next);
        self.envelope
    }

    pub fn level(&self) -> f32 {
        self.envelope
    }

    pub fn reset(&mut self) {
        self.envelope = 0.0;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SvfBandpass {
    sample_rate: f32,
    ic1eq: f32,
    ic2eq: f32,
    a1: f32,
    a2: f32,
    a3: f32,
    k: f32,
    cutoff_hz: f32,
}

impl SvfBandpass {
    pub fn new(sample_rate: f32, cutoff_hz: f32, resonance_q: f32) -> Result<Self, AutoWahError> {
        validate_sample_rate(sample_rate)?;
        if !resonance_q.is_finite()
            || resonance_q < MIN_RESONANCE_Q
            || resonance_q > MAX_RESONANCE_Q
        {
            return Err(AutoWahError::InvalidResonance);
        }
        let nyquist_limit = sample_rate * NYQUIST_SAFETY_RATIO;
        if !cutoff_hz.is_finite() || cutoff_hz < MIN_ALLOWED_FREQ_HZ || cutoff_hz > nyquist_limit {
            return Err(AutoWahError::InvalidFrequencyRange);
        }
        let mut filter = Self {
            sample_rate,
            ic1eq: 0.0,
            ic2eq: 0.0,
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
            k: 1.0 / resonance_q,
            cutoff_hz,
        };
        filter.update_coefficients(cutoff_hz, resonance_q);
        Ok(filter)
    }

    pub fn update_coefficients(&mut self, cutoff_hz: f32, resonance_q: f32) {
        let nyquist_limit = self.sample_rate * NYQUIST_SAFETY_RATIO;
        let clamped_freq = clamp_f32(sanitize_f32(cutoff_hz), MIN_ALLOWED_FREQ_HZ, nyquist_limit);
        let clamped_q = clamp_f32(sanitize_f32(resonance_q), MIN_RESONANCE_Q, MAX_RESONANCE_Q);
        let ratio = clamp_f32(
            clamped_freq / self.sample_rate,
            0.0001,
            NYQUIST_SAFETY_RATIO,
        );
        let g = tan_pi_ratio_f32(ratio);
        let k = 1.0 / clamped_q;
        let denom = 1.0 + g * (g + k);
        let a1 = 1.0 / denom;
        let a2 = g * a1;
        let a3 = g * a2;
        self.a1 = a1;
        self.a2 = a2;
        self.a3 = a3;
        self.k = k;
        self.cutoff_hz = clamped_freq;
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let x = sanitize_f32(input);
        let v3 = x - self.ic2eq;
        let v1 = self.a1 * self.ic1eq + self.a2 * v3;
        let v2 = self.ic2eq + self.a2 * self.ic1eq + self.a3 * v3;
        self.ic1eq = sanitize_f32(2.0 * v1 - self.ic1eq);
        self.ic2eq = sanitize_f32(2.0 * v2 - self.ic2eq);
        sanitize_f32(self.k * v1)
    }

    pub fn cutoff_hz(&self) -> f32 {
        self.cutoff_hz
    }

    pub fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutoWahProcessor {
    sample_rate: f32,
    config: AutoWahConfig,
    envelope: PeakEnvelopeFollower,
    filter: SvfBandpass,
    current_cutoff_hz: f32,
}

impl AutoWahProcessor {
    pub fn new(sample_rate: f32, config: AutoWahConfig) -> Result<Self, AutoWahError> {
        config.validate(sample_rate)?;
        let nyquist_limit = sample_rate * NYQUIST_SAFETY_RATIO;
        let initial_cutoff = map_envelope_to_freq(0.0, &config, nyquist_limit);
        let envelope = PeakEnvelopeFollower::new(sample_rate, config.attack_ms, config.release_ms)?;
        let filter = SvfBandpass::new(sample_rate, initial_cutoff, config.resonance_q)?;
        Ok(Self {
            sample_rate,
            config,
            envelope,
            filter,
            current_cutoff_hz: initial_cutoff,
        })
    }

    pub fn set_config(&mut self, config: AutoWahConfig) -> Result<(), AutoWahError> {
        config.validate(self.sample_rate)?;
        self.envelope
            .set_times(config.attack_ms, config.release_ms)?;
        self.config = config;
        let nyquist_limit = self.sample_rate * NYQUIST_SAFETY_RATIO;
        let next_cutoff = map_envelope_to_freq(self.envelope.level(), &self.config, nyquist_limit);
        self.current_cutoff_hz = next_cutoff;
        self.filter
            .update_coefficients(next_cutoff, self.config.resonance_q);
        Ok(())
    }

    pub fn config(&self) -> &AutoWahConfig {
        &self.config
    }

    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    pub fn current_cutoff_hz(&self) -> f32 {
        self.current_cutoff_hz
    }

    pub fn current_envelope(&self) -> f32 {
        self.envelope.level()
    }

    pub fn reset(&mut self) {
        self.envelope.reset();
        self.filter.reset();
        let nyquist_limit = self.sample_rate * NYQUIST_SAFETY_RATIO;
        self.current_cutoff_hz = map_envelope_to_freq(0.0, &self.config, nyquist_limit);
        self.filter
            .update_coefficients(self.current_cutoff_hz, self.config.resonance_q);
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let dry = sanitize_f32(input);
        let driven = soft_clip_drive(dry * self.config.drive);
        let env = self.envelope.process_sample(driven);
        let nyquist_limit = self.sample_rate * NYQUIST_SAFETY_RATIO;
        let cutoff = map_envelope_to_freq(env, &self.config, nyquist_limit);
        self.current_cutoff_hz = cutoff;
        self.filter
            .update_coefficients(cutoff, self.config.resonance_q);
        let wet = self.filter.process_sample(driven);
        let blended = dry * (1.0 - self.config.mix) + wet * self.config.mix;
        sanitize_f32(blended * self.config.output_gain)
    }

    pub fn process_block(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutoWahStereoProcessor {
    sample_rate: f32,
    config: AutoWahConfig,
    envelope: PeakEnvelopeFollower,
    left_filter: SvfBandpass,
    right_filter: SvfBandpass,
    current_cutoff_hz: f32,
}

impl AutoWahStereoProcessor {
    pub fn new(sample_rate: f32, config: AutoWahConfig) -> Result<Self, AutoWahError> {
        config.validate(sample_rate)?;
        let nyquist_limit = sample_rate * NYQUIST_SAFETY_RATIO;
        let initial_cutoff = map_envelope_to_freq(0.0, &config, nyquist_limit);
        let envelope = PeakEnvelopeFollower::new(sample_rate, config.attack_ms, config.release_ms)?;
        let left_filter = SvfBandpass::new(sample_rate, initial_cutoff, config.resonance_q)?;
        let right_filter = SvfBandpass::new(sample_rate, initial_cutoff, config.resonance_q)?;
        Ok(Self {
            sample_rate,
            config,
            envelope,
            left_filter,
            right_filter,
            current_cutoff_hz: initial_cutoff,
        })
    }

    pub fn set_config(&mut self, config: AutoWahConfig) -> Result<(), AutoWahError> {
        config.validate(self.sample_rate)?;
        self.envelope
            .set_times(config.attack_ms, config.release_ms)?;
        self.config = config;
        let nyquist_limit = self.sample_rate * NYQUIST_SAFETY_RATIO;
        let next_cutoff = map_envelope_to_freq(self.envelope.level(), &self.config, nyquist_limit);
        self.current_cutoff_hz = next_cutoff;
        self.left_filter
            .update_coefficients(next_cutoff, self.config.resonance_q);
        self.right_filter
            .update_coefficients(next_cutoff, self.config.resonance_q);
        Ok(())
    }

    pub fn current_cutoff_hz(&self) -> f32 {
        self.current_cutoff_hz
    }

    pub fn current_envelope(&self) -> f32 {
        self.envelope.level()
    }

    pub fn reset(&mut self) {
        self.envelope.reset();
        self.left_filter.reset();
        self.right_filter.reset();
        let nyquist_limit = self.sample_rate * NYQUIST_SAFETY_RATIO;
        self.current_cutoff_hz = map_envelope_to_freq(0.0, &self.config, nyquist_limit);
        self.left_filter
            .update_coefficients(self.current_cutoff_hz, self.config.resonance_q);
        self.right_filter
            .update_coefficients(self.current_cutoff_hz, self.config.resonance_q);
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_f32(left);
        let dry_r = sanitize_f32(right);
        let driven_l = soft_clip_drive(dry_l * self.config.drive);
        let driven_r = soft_clip_drive(dry_r * self.config.drive);
        let abs_l = abs_f32(driven_l);
        let abs_r = abs_f32(driven_r);
        let detector_in = if abs_l >= abs_r { abs_l } else { abs_r };
        let env = self.envelope.process_sample(detector_in);
        let nyquist_limit = self.sample_rate * NYQUIST_SAFETY_RATIO;
        let cutoff = map_envelope_to_freq(env, &self.config, nyquist_limit);
        self.current_cutoff_hz = cutoff;
        self.left_filter
            .update_coefficients(cutoff, self.config.resonance_q);
        self.right_filter
            .update_coefficients(cutoff, self.config.resonance_q);
        let wet_l = self.left_filter.process_sample(driven_l);
        let wet_r = self.right_filter.process_sample(driven_r);
        let out_l =
            (dry_l * (1.0 - self.config.mix) + wet_l * self.config.mix) * self.config.output_gain;
        let out_r =
            (dry_r * (1.0 - self.config.mix) + wet_r * self.config.mix) * self.config.output_gain;
        (sanitize_f32(out_l), sanitize_f32(out_r))
    }

    pub fn process_block(&mut self, left: &mut [f32], right: &mut [f32]) {
        let len = left.len().min(right.len());
        for idx in 0..len {
            let (out_l, out_r) = self.process_frame(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
        }
    }
}

pub fn map_envelope_to_freq(env: f32, config: &AutoWahConfig, nyquist_limit: f32) -> f32 {
    let min_f = clamp_f32(config.min_freq_hz, MIN_ALLOWED_FREQ_HZ, nyquist_limit);
    let max_f = clamp_f32(config.max_freq_hz, min_f, nyquist_limit);
    let scaled = clamp_f32(sanitize_f32(env) * config.sensitivity, 0.0, 1.0);
    let directed = match config.sweep_direction {
        SweepDirection::Up => scaled,
        SweepDirection::Down => 1.0 - scaled,
    };
    let clamped_norm = clamp_f32(directed, config.range_low_norm, config.range_high_norm);
    if max_f <= min_f {
        return min_f;
    }
    let log_ratio = log2_pos_f32(max_f / min_f);
    let freq = min_f * exp2_f32(clamped_norm * log_ratio);
    clamp_f32(sanitize_f32(freq), min_f, max_f)
}

fn validate_sample_rate(sample_rate: f32) -> Result<(), AutoWahError> {
    if !sample_rate.is_finite()
        || sample_rate < MIN_SAMPLE_RATE_HZ
        || sample_rate > MAX_SAMPLE_RATE_HZ
    {
        return Err(AutoWahError::InvalidSampleRate);
    }
    Ok(())
}

fn validate_env_time(time_ms: f32) -> Result<(), AutoWahError> {
    if !time_ms.is_finite() || time_ms < MIN_ENV_MS || time_ms > MAX_ENV_MS {
        return Err(AutoWahError::InvalidEnvelopeTime);
    }
    Ok(())
}

fn calc_one_pole_coeff(time_ms: f32, sample_rate: f32) -> f32 {
    let samples = (time_ms * 0.001) * sample_rate;
    if samples <= 0.0 {
        return 0.0;
    }
    let exp_arg = -1.0 / (samples * LN_2);
    clamp_f32(exp2_f32(exp_arg), 0.0, 0.999999)
}

fn abs_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7fff_ffff)
}

fn clamp_f32(x: f32, low: f32, high: f32) -> f32 {
    if x < low {
        low
    } else if x > high {
        high
    } else {
        x
    }
}

fn sanitize_f32(x: f32) -> f32 {
    if !x.is_finite() || abs_f32(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn soft_clip_drive(x: f32) -> f32 {
    let clamped = clamp_f32(sanitize_f32(x), -3.0, 3.0);
    let x2 = clamped * clamped;
    clamped * (27.0 + x2) / (27.0 + 9.0 * x2)
}

fn floor_f32(x: f32) -> f32 {
    let truncated = x as i32;
    let as_f32 = truncated as f32;
    if as_f32 > x { as_f32 - 1.0 } else { as_f32 }
}

fn exp2_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = clamp_f32(x, -126.0, 126.0);
    let k_f = floor_f32(clamped);
    let k = k_f as i32;
    let f = clamped - k_f;
    let p = 1.0
        + f * (0.693_147_2
            + f * (0.240_226_5 + f * (0.055_504_1 + f * (0.009_618_1 + f * 0.001_333_4))));
    let pow2k = f32::from_bits(((k + 127) as u32) << 23);
    pow2k * p
}

fn log2_pos_f32(x: f32) -> f32 {
    let safe = if x < 1.0e-30 { 1.0e-30 } else { x };
    let bits = safe.to_bits();
    let exp = (((bits >> 23) & 0xff) as i32) - 127;
    let mant_bits = (bits & 0x007f_ffff) | 0x3f80_0000;
    let m = f32::from_bits(mant_bits);
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let poly = t * (2.0 + t2 * (0.666_666_7 + t2 * (0.4 + t2 * 0.285_714_3)));
    (exp as f32) + poly * core::f32::consts::LOG2_E
}

fn tan_pi_ratio_f32(ratio: f32) -> f32 {
    let u = clamp_f32(ratio, 0.0001, NYQUIST_SAFETY_RATIO) * PI;
    if u <= FRAC_PI_4 {
        tan_small_f32(u)
    } else {
        let comp = FRAC_PI_2 - u;
        1.0 / tan_small_f32(comp)
    }
}

fn tan_small_f32(x: f32) -> f32 {
    let x2 = x * x;
    let numer = x * (105.0 - 10.0 * x2);
    let denom = 105.0 - 45.0 * x2 + x2 * x2;
    numer / denom
}

#[cfg(test)]
mod tests;
