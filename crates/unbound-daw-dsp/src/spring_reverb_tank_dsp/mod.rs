use core::fmt;

const ALLPASS_STAGES: usize = 6;
const MAX_SPRING_SAMPLES: usize = 2048;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MAX_DECAY: f32 = 0.98;
const MAX_DISPERSION_ABS: f32 = 0.92;
const MAX_DAMPING: f32 = 0.99;
const MAX_CROSS_MIX: f32 = 0.5;
const MIN_DRIVE: f32 = 0.1;
const MAX_DRIVE: f32 = 8.0;
const MIN_KNOCK_THRESHOLD: f32 = 1.2;
const MAX_KNOCK_THRESHOLD: f32 = 20.0;
const MIN_TANK_LENGTH_SCALE: f32 = 0.25;
const MAX_TANK_LENGTH_SCALE: f32 = 1.0;
const MAX_MOD_DEPTH_SAMPLES: f32 = 12.0;
const MAX_MOD_RATE_HZ: f32 = 5.0;
const ENV_FLOOR: f32 = 0.000_5;
const KNOCK_MIN_LEVEL: f32 = 0.04;
const BASE_DELAY_LEFT: usize = 1_361;
const BASE_DELAY_RIGHT: usize = 1_747;
const ALLPASS_WEIGHTS: [f32; ALLPASS_STAGES] = [0.82, 0.88, 0.94, 0.98, 1.0, 0.91];
const DC_BLOCK_R: f32 = 0.995;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpringReverbTankError {
    InvalidSampleRate,
    InvalidDecay,
    InvalidDispersion,
    InvalidDamping,
    InvalidWetMix,
    InvalidCrossMix,
    InvalidDrive,
    InvalidKnockThreshold,
    InvalidKnockSuppression,
    InvalidTankLengthScale,
    InvalidModDepth,
    InvalidModRate,
    BufferLengthMismatch,
}

impl SpringReverbTankError {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 至 384000 Hz 之间",
            Self::InvalidDecay => "混响衰减系数必须为有限值且位于 0.0 至 0.98 之间",
            Self::InvalidDispersion => "色散全通系数必须为有限值且位于 -0.92 至 0.92 之间",
            Self::InvalidDamping => "高频阻尼系数必须为有限值且位于 0.0 至 0.99 之间",
            Self::InvalidWetMix => "干湿混合比必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidCrossMix => "双弹簧交叉耦合比必须为有限值且位于 0.0 至 0.5 之间",
            Self::InvalidDrive => "输入激励增益必须为有限值且位于 0.1 至 8.0 之间",
            Self::InvalidKnockThreshold => "敲击瞬态检测阈值必须为有限值且位于 1.2 至 20.0 之间",
            Self::InvalidKnockSuppression => "敲击瞬态抑制强度必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidTankLengthScale => "水槽弹簧长度缩放比必须为有限值且位于 0.25 至 1.0 之间",
            Self::InvalidModDepth => "调制深度必须为有限值且位于 0.0 至 12.0 样本之间",
            Self::InvalidModRate => "调制频率必须为有限值且位于 0.0 至 5.0 Hz 之间",
            Self::BufferLengthMismatch => "左右声道输入与输出缓冲区长度不一致",
        }
    }
}

impl fmt::Display for SpringReverbTankError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl core::error::Error for SpringReverbTankError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringReverbTankConfig {
    pub sample_rate_hz: f32,
    pub decay: f32,
    pub dispersion: f32,
    pub damping: f32,
    pub wet_mix: f32,
    pub cross_mix: f32,
    pub drive: f32,
    pub knock_threshold: f32,
    pub knock_suppression: f32,
    pub tank_length_scale: f32,
    pub mod_depth_samples: f32,
    pub mod_rate_hz: f32,
}

impl Default for SpringReverbTankConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            decay: 0.72,
            dispersion: 0.68,
            damping: 0.42,
            wet_mix: 0.35,
            cross_mix: 0.18,
            drive: 1.25,
            knock_threshold: 3.5,
            knock_suppression: 0.75,
            tank_length_scale: 0.85,
            mod_depth_samples: 2.5,
            mod_rate_hz: 0.55,
        }
    }
}

impl SpringReverbTankConfig {
    pub fn validate(&self) -> Result<(), SpringReverbTankError> {
        if !in_range(self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(SpringReverbTankError::InvalidSampleRate);
        }
        if !in_range(self.decay, 0.0, MAX_DECAY) {
            return Err(SpringReverbTankError::InvalidDecay);
        }
        if !in_range(self.dispersion, -MAX_DISPERSION_ABS, MAX_DISPERSION_ABS) {
            return Err(SpringReverbTankError::InvalidDispersion);
        }
        if !in_range(self.damping, 0.0, MAX_DAMPING) {
            return Err(SpringReverbTankError::InvalidDamping);
        }
        if !in_range(self.wet_mix, 0.0, 1.0) {
            return Err(SpringReverbTankError::InvalidWetMix);
        }
        if !in_range(self.cross_mix, 0.0, MAX_CROSS_MIX) {
            return Err(SpringReverbTankError::InvalidCrossMix);
        }
        if !in_range(self.drive, MIN_DRIVE, MAX_DRIVE) {
            return Err(SpringReverbTankError::InvalidDrive);
        }
        if !in_range(
            self.knock_threshold,
            MIN_KNOCK_THRESHOLD,
            MAX_KNOCK_THRESHOLD,
        ) {
            return Err(SpringReverbTankError::InvalidKnockThreshold);
        }
        if !in_range(self.knock_suppression, 0.0, 1.0) {
            return Err(SpringReverbTankError::InvalidKnockSuppression);
        }
        if !in_range(
            self.tank_length_scale,
            MIN_TANK_LENGTH_SCALE,
            MAX_TANK_LENGTH_SCALE,
        ) {
            return Err(SpringReverbTankError::InvalidTankLengthScale);
        }
        if !in_range(self.mod_depth_samples, 0.0, MAX_MOD_DEPTH_SAMPLES) {
            return Err(SpringReverbTankError::InvalidModDepth);
        }
        if !in_range(self.mod_rate_hz, 0.0, MAX_MOD_RATE_HZ) {
            return Err(SpringReverbTankError::InvalidModRate);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringReverbTankTelemetry {
    pub peak_abs: f32,
    pub fast_env: f32,
    pub slow_env: f32,
    pub knock_gain: f32,
    pub knock_active: bool,
    pub processed_frames: u64,
    pub sanitized_samples: u64,
}

impl Default for SpringReverbTankTelemetry {
    fn default() -> Self {
        Self {
            peak_abs: 0.0,
            fast_env: 0.0,
            slow_env: 0.0,
            knock_gain: 1.0,
            knock_active: false,
            processed_frames: 0,
            sanitized_samples: 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct DcBlocker {
    prev_in: f32,
    prev_out: f32,
}

impl DcBlocker {
    const fn new() -> Self {
        Self {
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, input: f32) -> f32 {
        let output = input - self.prev_in + DC_BLOCK_R * self.prev_out;
        self.prev_in = input;
        self.prev_out = sanitize_unit(output);
        self.prev_out
    }
}

#[derive(Clone, Copy, Debug)]
struct DispersiveAllpassChain {
    states: [f32; ALLPASS_STAGES],
}

impl DispersiveAllpassChain {
    const fn new() -> Self {
        Self {
            states: [0.0; ALLPASS_STAGES],
        }
    }

    fn reset(&mut self) {
        self.states = [0.0; ALLPASS_STAGES];
    }

    fn process(&mut self, input: f32, base_coeff: f32) -> f32 {
        let mut signal = input;
        let mut idx = 0;
        while idx < ALLPASS_STAGES {
            let coeff = clamp_f32(
                base_coeff * ALLPASS_WEIGHTS[idx],
                -MAX_DISPERSION_ABS,
                MAX_DISPERSION_ABS,
            );
            let state = self.states[idx];
            let node = signal + coeff * state;
            let output = state - coeff * node;
            self.states[idx] = sanitize_unit(node);
            signal = sanitize_unit(output);
            idx += 1;
        }
        signal
    }
}

#[derive(Clone, Debug)]
struct SpringDelayLine {
    buffer: [f32; MAX_SPRING_SAMPLES],
    write_idx: usize,
    nominal_delay: usize,
    damp_state: f32,
    lowcut_state: f32,
}

impl SpringDelayLine {
    const fn new(nominal_delay: usize) -> Self {
        Self {
            buffer: [0.0; MAX_SPRING_SAMPLES],
            write_idx: 0,
            nominal_delay,
            damp_state: 0.0,
            lowcut_state: 0.0,
        }
    }

    fn set_nominal_delay(&mut self, nominal_delay: usize) {
        let bounded = if nominal_delay < 32 {
            32
        } else if nominal_delay >= MAX_SPRING_SAMPLES - 16 {
            MAX_SPRING_SAMPLES - 16
        } else {
            nominal_delay
        };
        self.nominal_delay = bounded;
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_idx = 0;
        self.damp_state = 0.0;
        self.lowcut_state = 0.0;
    }

    fn read_fractional(&self, delay_samples: f32) -> f32 {
        let max_delay = (MAX_SPRING_SAMPLES - 2) as f32;
        let bounded_delay = clamp_f32(delay_samples, 1.0, max_delay);
        let int_delay = bounded_delay as usize;
        let frac = bounded_delay - int_delay as f32;

        let idx_a = (self.write_idx + MAX_SPRING_SAMPLES - int_delay) % MAX_SPRING_SAMPLES;
        let idx_b = (idx_a + MAX_SPRING_SAMPLES - 1) % MAX_SPRING_SAMPLES;
        let sample_a = self.buffer[idx_a];
        let sample_b = self.buffer[idx_b];
        sample_a + (sample_b - sample_a) * frac
    }

    fn write_sample(&mut self, sample: f32) {
        self.buffer[self.write_idx] = sanitize_unit(sample);
        self.write_idx = (self.write_idx + 1) % MAX_SPRING_SAMPLES;
    }

    fn filter_feedback(&mut self, sample: f32, damping: f32) -> f32 {
        let keep = 1.0 - damping;
        self.damp_state = sanitize_unit(keep * sample + damping * self.damp_state);
        self.lowcut_state = sanitize_unit(0.992 * self.lowcut_state + 0.008 * self.damp_state);
        soft_clip(self.damp_state - self.lowcut_state)
    }
}

#[derive(Clone, Copy, Debug)]
struct KnockSuppressor {
    fast_env: f32,
    slow_env: f32,
    smoothed_gain: f32,
    fast_attack: f32,
    fast_release: f32,
    slow_attack: f32,
    slow_release: f32,
    gain_attack: f32,
    gain_release: f32,
}

impl KnockSuppressor {
    fn new(sample_rate_hz: f32) -> Self {
        let mut suppressor = Self {
            fast_env: 0.0,
            slow_env: 0.0,
            smoothed_gain: 1.0,
            fast_attack: 0.0,
            fast_release: 0.0,
            slow_attack: 0.0,
            slow_release: 0.0,
            gain_attack: 0.0,
            gain_release: 0.0,
        };
        suppressor.update_rate(sample_rate_hz);
        suppressor
    }

    fn update_rate(&mut self, sample_rate_hz: f32) {
        self.fast_attack = one_pole_coeff(0.001_5, sample_rate_hz);
        self.fast_release = one_pole_coeff(0.025, sample_rate_hz);
        self.slow_attack = one_pole_coeff(0.045, sample_rate_hz);
        self.slow_release = one_pole_coeff(0.180, sample_rate_hz);
        self.gain_attack = one_pole_coeff(0.002, sample_rate_hz);
        self.gain_release = one_pole_coeff(0.065, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.fast_env = 0.0;
        self.slow_env = 0.0;
        self.smoothed_gain = 1.0;
    }

    fn process(&mut self, abs_level: f32, threshold: f32, suppression: f32) -> (f32, bool) {
        let fast_c = if abs_level > self.fast_env {
            self.fast_attack
        } else {
            self.fast_release
        };
        let slow_c = if abs_level > self.slow_env {
            self.slow_attack
        } else {
            self.slow_release
        };

        self.fast_env = fast_c * self.fast_env + (1.0 - fast_c) * abs_level;
        self.slow_env = slow_c * self.slow_env + (1.0 - slow_c) * abs_level;

        let baseline = max_f32(self.slow_env, ENV_FLOOR);
        let ratio = self.fast_env / baseline;
        let is_knock = abs_level > KNOCK_MIN_LEVEL && ratio > threshold;

        let target_gain = if is_knock && suppression > 0.0 {
            let excess = clamp_f32((ratio - threshold) / max_f32(threshold, 1.0), 0.0, 2.0);
            let reduction = clamp_f32(suppression * (0.45 + 0.275 * excess), 0.0, suppression);
            clamp_f32(1.0 - reduction, 0.05, 1.0)
        } else {
            1.0
        };

        let gain_c = if target_gain < self.smoothed_gain {
            self.gain_attack
        } else {
            self.gain_release
        };
        self.smoothed_gain = gain_c * self.smoothed_gain + (1.0 - gain_c) * target_gain;
        self.smoothed_gain = clamp_f32(self.smoothed_gain, 0.05, 1.0);
        (self.smoothed_gain, self.smoothed_gain < 0.96)
    }
}

#[derive(Clone, Debug)]
pub struct SpringReverbTankDsp {
    config: SpringReverbTankConfig,
    dc_left: DcBlocker,
    dc_right: DcBlocker,
    allpass_left: DispersiveAllpassChain,
    allpass_right: DispersiveAllpassChain,
    delay_left: SpringDelayLine,
    delay_right: SpringDelayLine,
    knock: KnockSuppressor,
    lfo_phase: f32,
    telemetry: SpringReverbTankTelemetry,
}

impl SpringReverbTankDsp {
    pub fn new(config: SpringReverbTankConfig) -> Result<Self, SpringReverbTankError> {
        config.validate()?;
        let mut dsp = Self {
            config,
            dc_left: DcBlocker::new(),
            dc_right: DcBlocker::new(),
            allpass_left: DispersiveAllpassChain::new(),
            allpass_right: DispersiveAllpassChain::new(),
            delay_left: SpringDelayLine::new(BASE_DELAY_LEFT),
            delay_right: SpringDelayLine::new(BASE_DELAY_RIGHT),
            knock: KnockSuppressor::new(config.sample_rate_hz),
            lfo_phase: 0.0,
            telemetry: SpringReverbTankTelemetry::default(),
        };
        dsp.apply_tank_geometry();
        Ok(dsp)
    }

    pub fn config(&self) -> SpringReverbTankConfig {
        self.config
    }

    pub fn telemetry(&self) -> SpringReverbTankTelemetry {
        self.telemetry
    }

    pub fn set_config(
        &mut self,
        config: SpringReverbTankConfig,
    ) -> Result<(), SpringReverbTankError> {
        config.validate()?;
        self.config = config;
        self.knock.update_rate(config.sample_rate_hz);
        self.apply_tank_geometry();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.dc_left.reset();
        self.dc_right.reset();
        self.allpass_left.reset();
        self.allpass_right.reset();
        self.delay_left.reset();
        self.delay_right.reset();
        self.knock.reset();
        self.lfo_phase = 0.0;
        self.telemetry = SpringReverbTankTelemetry::default();
    }

    pub fn process_frame(&mut self, in_left: f32, in_right: f32) -> (f32, f32) {
        let dry_left = self.sanitize_input(in_left);
        let dry_right = self.sanitize_input(in_right);

        let cleaned_left = self.dc_left.process(dry_left);
        let cleaned_right = self.dc_right.process(dry_right);

        let level = max_f32(cleaned_left.abs(), cleaned_right.abs());
        let (knock_gain, knock_active) = self.knock.process(
            level,
            self.config.knock_threshold,
            self.config.knock_suppression,
        );

        let excited_left = soft_clip(cleaned_left * self.config.drive * knock_gain);
        let excited_right = soft_clip(cleaned_right * self.config.drive * knock_gain);

        let dispersed_left = self
            .allpass_left
            .process(excited_left, self.config.dispersion);
        let dispersed_right = self
            .allpass_right
            .process(excited_right, -self.config.dispersion);

        let lfo = triangle_lfo(self.lfo_phase);
        self.advance_lfo();
        let mod_offset = lfo * self.config.mod_depth_samples;

        let read_left = self
            .delay_left
            .read_fractional(self.delay_left.nominal_delay as f32 + mod_offset);
        let read_right = self
            .delay_right
            .read_fractional(self.delay_right.nominal_delay as f32 - mod_offset);

        let cross = self.config.cross_mix;
        let fb_in_left = read_left * (1.0 - cross) + read_right * cross;
        let fb_in_right = read_right * (1.0 - cross) + read_left * cross;

        let fb_left = self
            .delay_left
            .filter_feedback(fb_in_left, self.config.damping);
        let fb_right = self
            .delay_right
            .filter_feedback(fb_in_right, self.config.damping);

        let decay = self.config.decay;
        self.delay_left
            .write_sample(dispersed_left + decay * fb_left);
        self.delay_right
            .write_sample(dispersed_right + decay * fb_right);

        let wet = self.config.wet_mix;
        let dry = 1.0 - wet;
        let out_left = sanitize_unit(dry * dry_left + wet * read_left);
        let out_right = sanitize_unit(dry * dry_right + wet * read_right);

        let frame_peak = max_f32(out_left.abs(), out_right.abs());
        if frame_peak > self.telemetry.peak_abs {
            self.telemetry.peak_abs = frame_peak;
        }
        self.telemetry.fast_env = self.knock.fast_env;
        self.telemetry.slow_env = self.knock.slow_env;
        self.telemetry.knock_gain = knock_gain;
        self.telemetry.knock_active = knock_active;
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);

        (out_left, out_right)
    }

    pub fn process_stereo(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), SpringReverbTankError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(SpringReverbTankError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < len {
            let (left, right) = self.process_frame(in_left[idx], in_right[idx]);
            out_left[idx] = left;
            out_right[idx] = right;
            idx += 1;
        }
        Ok(())
    }

    fn apply_tank_geometry(&mut self) {
        let scale = self.config.tank_length_scale;
        let rate_ratio = clamp_f32(self.config.sample_rate_hz / 48_000.0, 0.25, 1.15);
        let left_delay = ((BASE_DELAY_LEFT as f32) * scale * rate_ratio) as usize;
        let right_delay = ((BASE_DELAY_RIGHT as f32) * scale * rate_ratio) as usize;
        self.delay_left.set_nominal_delay(left_delay);
        self.delay_right.set_nominal_delay(right_delay);
    }

    fn advance_lfo(&mut self) {
        let inc = self.config.mod_rate_hz / self.config.sample_rate_hz;
        let next = self.lfo_phase + inc;
        self.lfo_phase = if next >= 1.0 { next - 1.0 } else { next };
    }

    fn sanitize_input(&mut self, value: f32) -> f32 {
        if value.is_finite() {
            clamp_f32(value, -16.0, 16.0)
        } else {
            self.telemetry.sanitized_samples = self.telemetry.sanitized_samples.saturating_add(1);
            0.0
        }
    }
}

fn in_range(value: f32, min_val: f32, max_val: f32) -> bool {
    value.is_finite() && value >= min_val && value <= max_val
}

fn clamp_f32(value: f32, min_val: f32, max_val: f32) -> f32 {
    if value < min_val {
        min_val
    } else if value > max_val {
        max_val
    } else {
        value
    }
}

fn max_f32(lhs: f32, rhs: f32) -> f32 {
    if lhs >= rhs { lhs } else { rhs }
}

fn sanitize_unit(value: f32) -> f32 {
    if value.is_finite() {
        clamp_f32(value, -4.0, 4.0)
    } else {
        0.0
    }
}

fn soft_clip(value: f32) -> f32 {
    let x = clamp_f32(value, -3.0, 3.0);
    let x2 = x * x;
    x * (27.0 + x2) / (27.0 + 9.0 * x2)
}

fn one_pole_coeff(time_sec: f32, sample_rate_hz: f32) -> f32 {
    let tau_samples = max_f32(time_sec * sample_rate_hz, 1.0);
    let x = 1.0 / tau_samples;
    clamp_f32(1.0 / (1.0 + x + 0.5 * x * x), 0.0, 0.999_95)
}

fn triangle_lfo(phase: f32) -> f32 {
    let p = clamp_f32(phase, 0.0, 1.0);
    if p < 0.25 {
        p * 4.0
    } else if p < 0.75 {
        2.0 - p * 4.0
    } else {
        p * 4.0 - 4.0
    }
}

#[cfg(test)]
mod tests;
