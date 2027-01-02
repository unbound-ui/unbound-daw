#![cfg_attr(not(test), no_std)]

use core::f64::consts::PI;
use core::fmt;

const LN_2: f64 = 0.693_147_180_559_945_3;
const LN_10: f64 = 2.302_585_092_994_046;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CUTOFF_HZ: f64 = 20.0;
const MIN_Q: f64 = 0.25;
const MAX_Q: f64 = 24.0;
const MIN_TIME_MS: f64 = 0.1;
const MAX_TIME_MS: f64 = 2_000.0;
const MIN_SENSITIVITY: f64 = 0.0;
const MAX_SENSITIVITY: f64 = 10.0;
const MIN_DRIVE_DB: f64 = 0.0;
const MAX_DRIVE_DB: f64 = 24.0;
const MIN_GAIN_DB: f64 = -24.0;
const MAX_GAIN_DB: f64 = 24.0;
const MIN_CURVE_EXP: f64 = 0.25;
const MAX_CURVE_EXP: f64 = 4.0;
const DENORMAL_FLOOR: f64 = 1.0e-18;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SweepDirection {
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterTopology {
    TptSvf,
    BiquadRbj,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoWahError {
    InvalidSampleRate,
    InvalidFrequencyRange,
    InvalidResonance,
    InvalidAttackRelease,
    InvalidSensitivity,
    InvalidMix,
    InvalidDrive,
    InvalidOutputGain,
    InvalidCurveExponent,
    InvalidBufferLength,
    NonFiniteSample,
}

impl fmt::Display for AutoWahError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率无效：必须为有限正数且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidFrequencyRange => {
                "扫频频率范围无效：最低频率必须大于 20 Hz、小于最高频率，且最高频率必须低于奈奎斯特频率"
            }
            Self::InvalidResonance => "谐振 Q 值无效：必须为有限数且位于 0.25 至 24.0 之间",
            Self::InvalidAttackRelease => {
                "启动或释放时间无效：必须为有限数且位于 0.1 毫秒至 2000 毫秒之间"
            }
            Self::InvalidSensitivity => "包络灵敏度无效：必须为有限数且位于 0.0 至 10.0 之间",
            Self::InvalidMix => "干湿比无效：必须为有限数且位于 0.0 至 1.0 之间",
            Self::InvalidDrive => "输入激励增益无效：必须为有限数且位于 0.0 dB 至 24.0 dB 之间",
            Self::InvalidOutputGain => "输出增益无效：必须为有限数且位于 -24.0 dB 至 24.0 dB 之间",
            Self::InvalidCurveExponent => "扫频曲线指数无效：必须为有限数且位于 0.25 至 4.0 之间",
            Self::InvalidBufferLength => {
                "音频缓冲区长度无效：交错立体声长度必须为偶数且左右声道长度必须一致"
            }
            Self::NonFiniteSample => "输入音频采样包含非有限数值",
        };
        f.write_str(message)
    }
}

impl core::error::Error for AutoWahError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutoWahConfig {
    pub sample_rate: f64,
    pub min_freq_hz: f64,
    pub max_freq_hz: f64,
    pub q: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub sensitivity: f64,
    pub direction: SweepDirection,
    pub topology: FilterTopology,
    pub detector_mode: DetectorMode,
    pub drive_db: f64,
    pub mix: f64,
    pub output_gain_db: f64,
    pub curve_exponent: f64,
}

impl Default for AutoWahConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            min_freq_hz: 260.0,
            max_freq_hz: 3_200.0,
            q: 4.0,
            attack_ms: 4.0,
            release_ms: 110.0,
            sensitivity: 2.2,
            direction: SweepDirection::Up,
            topology: FilterTopology::TptSvf,
            detector_mode: DetectorMode::Peak,
            drive_db: 0.0,
            mix: 1.0,
            output_gain_db: 0.0,
            curve_exponent: 1.0,
        }
    }
}

impl AutoWahConfig {
    pub fn validate(&self) -> Result<(), AutoWahError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE_HZ
            || self.sample_rate > MAX_SAMPLE_RATE_HZ
        {
            return Err(AutoWahError::InvalidSampleRate);
        }
        let nyquist = self.sample_rate * 0.45;
        if !self.min_freq_hz.is_finite()
            || !self.max_freq_hz.is_finite()
            || self.min_freq_hz <= MIN_CUTOFF_HZ
            || self.max_freq_hz <= self.min_freq_hz
            || self.max_freq_hz >= nyquist
        {
            return Err(AutoWahError::InvalidFrequencyRange);
        }
        if !self.q.is_finite() || self.q < MIN_Q || self.q > MAX_Q {
            return Err(AutoWahError::InvalidResonance);
        }
        if !self.attack_ms.is_finite()
            || !self.release_ms.is_finite()
            || self.attack_ms < MIN_TIME_MS
            || self.attack_ms > MAX_TIME_MS
            || self.release_ms < MIN_TIME_MS
            || self.release_ms > MAX_TIME_MS
        {
            return Err(AutoWahError::InvalidAttackRelease);
        }
        if !self.sensitivity.is_finite()
            || self.sensitivity < MIN_SENSITIVITY
            || self.sensitivity > MAX_SENSITIVITY
        {
            return Err(AutoWahError::InvalidSensitivity);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(AutoWahError::InvalidDrive);
        }
        if !self.mix.is_finite() || !(0.0..=1.0).contains(&self.mix) {
            return Err(AutoWahError::InvalidMix);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_GAIN_DB
            || self.output_gain_db > MAX_GAIN_DB
        {
            return Err(AutoWahError::InvalidOutputGain);
        }
        if !self.curve_exponent.is_finite()
            || self.curve_exponent < MIN_CURVE_EXP
            || self.curve_exponent > MAX_CURVE_EXP
        {
            return Err(AutoWahError::InvalidCurveExponent);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutoWahTelemetry {
    pub envelope_level: f64,
    pub sweep_normalized: f64,
    pub cutoff_hz: f64,
    pub peak_output_abs: f64,
    pub direction: SweepDirection,
}

#[derive(Clone, Copy, Debug, Default)]
struct SvfState {
    ic1eq: f64,
    ic2eq: f64,
}

impl SvfState {
    fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    fn process_bandpass(&mut self, input: f64, g: f64, k: f64) -> f64 {
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = input - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;
        self.ic1eq = flush_denormal(2.0 * v1 - self.ic1eq);
        self.ic2eq = flush_denormal(2.0 * v2 - self.ic2eq);
        flush_denormal(v1 * k)
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct BiquadState {
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}

impl BiquadState {
    fn reset(&mut self) {
        self.x1 = 0.0;
        self.x2 = 0.0;
        self.y1 = 0.0;
        self.y2 = 0.0;
    }

    fn process_bandpass(&mut self, input: f64, omega: f64, q: f64) -> f64 {
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b0 = alpha * inv_a0;
        let b2 = -b0;
        let a1 = (-2.0 * cos_w) * inv_a0;
        let a2 = (1.0 - alpha) * inv_a0;
        let y = b0 * input + b2 * self.x2 - a1 * self.y1 - a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = input;
        self.y2 = self.y1;
        self.y1 = flush_denormal(y);
        self.y1
    }
}

#[derive(Clone, Copy, Debug)]
pub struct AutoWahProcessor {
    config: AutoWahConfig,
    attack_coeff: f64,
    release_coeff: f64,
    cutoff_smooth_coeff: f64,
    drive_gain: f64,
    output_gain: f64,
    env_left: f64,
    env_right: f64,
    ms_left: f64,
    ms_right: f64,
    smoothed_sweep: f64,
    svf_left: SvfState,
    svf_right: SvfState,
    biquad_left: BiquadState,
    biquad_right: BiquadState,
    last_telemetry: AutoWahTelemetry,
}

impl AutoWahProcessor {
    pub fn new(config: AutoWahConfig) -> Result<Self, AutoWahError> {
        config.validate()?;
        let initial_sweep = match config.direction {
            SweepDirection::Up => 0.0,
            SweepDirection::Down => 1.0,
        };
        let initial_cutoff = match config.direction {
            SweepDirection::Up => config.min_freq_hz,
            SweepDirection::Down => config.max_freq_hz,
        };
        let mut processor = Self {
            config,
            attack_coeff: 0.0,
            release_coeff: 0.0,
            cutoff_smooth_coeff: 0.0,
            drive_gain: 1.0,
            output_gain: 1.0,
            env_left: 0.0,
            env_right: 0.0,
            ms_left: 0.0,
            ms_right: 0.0,
            smoothed_sweep: initial_sweep,
            svf_left: SvfState::default(),
            svf_right: SvfState::default(),
            biquad_left: BiquadState::default(),
            biquad_right: BiquadState::default(),
            last_telemetry: AutoWahTelemetry {
                envelope_level: 0.0,
                sweep_normalized: initial_sweep,
                cutoff_hz: initial_cutoff,
                peak_output_abs: 0.0,
                direction: config.direction,
            },
        };
        processor.recompute_coeffs();
        Ok(processor)
    }

    pub fn config(&self) -> &AutoWahConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: AutoWahConfig) -> Result<(), AutoWahError> {
        config.validate()?;
        self.config = config;
        self.last_telemetry.direction = config.direction;
        self.recompute_coeffs();
        Ok(())
    }

    pub fn set_direction(&mut self, direction: SweepDirection) {
        self.config.direction = direction;
        self.last_telemetry.direction = direction;
    }

    pub fn set_topology(&mut self, topology: FilterTopology) {
        self.config.topology = topology;
    }

    pub fn set_detector_mode(&mut self, detector_mode: DetectorMode) {
        self.config.detector_mode = detector_mode;
    }

    pub fn set_frequency_range(
        &mut self,
        min_freq_hz: f64,
        max_freq_hz: f64,
    ) -> Result<(), AutoWahError> {
        let mut next = self.config;
        next.min_freq_hz = min_freq_hz;
        next.max_freq_hz = max_freq_hz;
        next.validate()?;
        self.config = next;
        Ok(())
    }

    pub fn set_resonance_q(&mut self, q: f64) -> Result<(), AutoWahError> {
        let mut next = self.config;
        next.q = q;
        next.validate()?;
        self.config = next;
        Ok(())
    }

    pub fn set_attack_release_ms(
        &mut self,
        attack_ms: f64,
        release_ms: f64,
    ) -> Result<(), AutoWahError> {
        let mut next = self.config;
        next.attack_ms = attack_ms;
        next.release_ms = release_ms;
        next.validate()?;
        self.config = next;
        self.recompute_coeffs();
        Ok(())
    }

    pub fn set_sensitivity(&mut self, sensitivity: f64) -> Result<(), AutoWahError> {
        let mut next = self.config;
        next.sensitivity = sensitivity;
        next.validate()?;
        self.config = next;
        Ok(())
    }

    pub fn set_mix(&mut self, mix: f64) -> Result<(), AutoWahError> {
        let mut next = self.config;
        next.mix = mix;
        next.validate()?;
        self.config = next;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.env_left = 0.0;
        self.env_right = 0.0;
        self.ms_left = 0.0;
        self.ms_right = 0.0;
        let base_sweep = match self.config.direction {
            SweepDirection::Up => 0.0,
            SweepDirection::Down => 1.0,
        };
        self.smoothed_sweep = base_sweep;
        self.svf_left.reset();
        self.svf_right.reset();
        self.biquad_left.reset();
        self.biquad_right.reset();
        self.last_telemetry = AutoWahTelemetry {
            envelope_level: 0.0,
            sweep_normalized: base_sweep,
            cutoff_hz: self.cutoff_from_sweep(base_sweep),
            peak_output_abs: 0.0,
            direction: self.config.direction,
        };
    }

    pub fn telemetry(&self) -> AutoWahTelemetry {
        self.last_telemetry
    }

    pub fn process_sample_mono(&mut self, input: f64) -> Result<f64, AutoWahError> {
        if !input.is_finite() {
            return Err(AutoWahError::NonFiniteSample);
        }
        let driven = self.apply_drive(input);
        let env = self.update_envelope(driven, true);
        let target_sweep = self.compute_target_sweep(env);
        self.smoothed_sweep += self.cutoff_smooth_coeff * (target_sweep - self.smoothed_sweep);
        let cutoff = self.cutoff_from_sweep(self.smoothed_sweep);
        let wet = self.process_filter_left(driven, cutoff);
        let out = (input * (1.0 - self.config.mix) + wet * self.config.mix) * self.output_gain;
        let out_clean = flush_denormal(out);
        self.last_telemetry = AutoWahTelemetry {
            envelope_level: env,
            sweep_normalized: self.smoothed_sweep,
            cutoff_hz: cutoff,
            peak_output_abs: out_clean.abs(),
            direction: self.config.direction,
        };
        Ok(out_clean)
    }

    pub fn process_sample_stereo(
        &mut self,
        left: f64,
        right: f64,
    ) -> Result<(f64, f64), AutoWahError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(AutoWahError::NonFiniteSample);
        }
        let driven_l = self.apply_drive(left);
        let driven_r = self.apply_drive(right);
        let env_l = self.update_envelope(driven_l, true);
        let env_r = self.update_envelope(driven_r, false);
        let linked_env = if env_l > env_r { env_l } else { env_r };
        let target_sweep = self.compute_target_sweep(linked_env);
        self.smoothed_sweep += self.cutoff_smooth_coeff * (target_sweep - self.smoothed_sweep);
        let cutoff = self.cutoff_from_sweep(self.smoothed_sweep);
        let wet_l = self.process_filter_left(driven_l, cutoff);
        let wet_r = self.process_filter_right(driven_r, cutoff);
        let out_l = flush_denormal(
            (left * (1.0 - self.config.mix) + wet_l * self.config.mix) * self.output_gain,
        );
        let out_r = flush_denormal(
            (right * (1.0 - self.config.mix) + wet_r * self.config.mix) * self.output_gain,
        );
        let abs_l = out_l.abs();
        let abs_r = out_r.abs();
        self.last_telemetry = AutoWahTelemetry {
            envelope_level: linked_env,
            sweep_normalized: self.smoothed_sweep,
            cutoff_hz: cutoff,
            peak_output_abs: if abs_l > abs_r { abs_l } else { abs_r },
            direction: self.config.direction,
        };
        Ok((out_l, out_r))
    }

    pub fn process_mono_in_place(&mut self, buffer: &mut [f64]) -> Result<(), AutoWahError> {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample_mono(*sample)?;
        }
        Ok(())
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), AutoWahError> {
        if left.len() != right.len() {
            return Err(AutoWahError::InvalidBufferLength);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_sample_stereo(*l, *r)?;
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn process_interleaved_stereo_in_place(
        &mut self,
        buffer: &mut [f64],
    ) -> Result<(), AutoWahError> {
        if !buffer.len().is_multiple_of(2) {
            return Err(AutoWahError::InvalidBufferLength);
        }
        let mut idx = 0;
        while idx < buffer.len() {
            let (out_l, out_r) = self.process_sample_stereo(buffer[idx], buffer[idx + 1])?;
            buffer[idx] = out_l;
            buffer[idx + 1] = out_r;
            idx += 2;
        }
        Ok(())
    }

    fn recompute_coeffs(&mut self) {
        self.attack_coeff = time_ms_to_coeff(self.config.attack_ms, self.config.sample_rate);
        self.release_coeff = time_ms_to_coeff(self.config.release_ms, self.config.sample_rate);
        self.cutoff_smooth_coeff = 1.0 - time_ms_to_coeff(1.2, self.config.sample_rate);
        self.drive_gain = db_to_linear(self.config.drive_db);
        self.output_gain = db_to_linear(self.config.output_gain_db);
    }

    fn apply_drive(&self, input: f64) -> f64 {
        if self.config.drive_db <= 1.0e-9 {
            input
        } else {
            soft_clip_tanh(input * self.drive_gain)
        }
    }

    fn update_envelope(&mut self, sample: f64, is_left: bool) -> f64 {
        match self.config.detector_mode {
            DetectorMode::Peak => {
                let rect = sample.abs();
                let state = if is_left {
                    &mut self.env_left
                } else {
                    &mut self.env_right
                };
                let coeff = if rect > *state {
                    self.attack_coeff
                } else {
                    self.release_coeff
                };
                *state = flush_denormal(coeff * *state + (1.0 - coeff) * rect);
                *state
            }
            DetectorMode::Rms => {
                let sq = sample * sample;
                let ms_state = if is_left {
                    &mut self.ms_left
                } else {
                    &mut self.ms_right
                };
                let env_state = if is_left {
                    &mut self.env_left
                } else {
                    &mut self.env_right
                };
                let coeff = if sq > *ms_state {
                    self.attack_coeff
                } else {
                    self.release_coeff
                };
                *ms_state = flush_denormal(coeff * *ms_state + (1.0 - coeff) * sq);
                *env_state = sqrt_f64(*ms_state);
                *env_state
            }
        }
    }

    fn compute_target_sweep(&self, envelope: f64) -> f64 {
        let scaled = (envelope * self.config.sensitivity).clamp(0.0, 1.0);
        let shaped = if (self.config.curve_exponent - 1.0).abs() <= 1.0e-9 {
            scaled
        } else {
            powf_f64(scaled, self.config.curve_exponent).clamp(0.0, 1.0)
        };
        match self.config.direction {
            SweepDirection::Up => shaped,
            SweepDirection::Down => 1.0 - shaped,
        }
    }

    fn cutoff_from_sweep(&self, sweep: f64) -> f64 {
        let clamped = sweep.clamp(0.0, 1.0);
        let ratio = self.config.max_freq_hz / self.config.min_freq_hz;
        let freq = self.config.min_freq_hz * powf_f64(ratio, clamped);
        freq.clamp(self.config.min_freq_hz, self.config.max_freq_hz)
    }

    fn process_filter_left(&mut self, input: f64, cutoff_hz: f64) -> f64 {
        match self.config.topology {
            FilterTopology::TptSvf => {
                let g = tan_f64(PI * cutoff_hz / self.config.sample_rate);
                let k = 1.0 / self.config.q;
                self.svf_left.process_bandpass(input, g, k)
            }
            FilterTopology::BiquadRbj => {
                let omega = 2.0 * PI * cutoff_hz / self.config.sample_rate;
                self.biquad_left
                    .process_bandpass(input, omega, self.config.q)
            }
        }
    }

    fn process_filter_right(&mut self, input: f64, cutoff_hz: f64) -> f64 {
        match self.config.topology {
            FilterTopology::TptSvf => {
                let g = tan_f64(PI * cutoff_hz / self.config.sample_rate);
                let k = 1.0 / self.config.q;
                self.svf_right.process_bandpass(input, g, k)
            }
            FilterTopology::BiquadRbj => {
                let omega = 2.0 * PI * cutoff_hz / self.config.sample_rate;
                self.biquad_right
                    .process_bandpass(input, omega, self.config.q)
            }
        }
    }
}

fn flush_denormal(value: f64) -> f64 {
    if value.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

fn time_ms_to_coeff(time_ms: f64, sample_rate: f64) -> f64 {
    let samples = (time_ms * 0.001) * sample_rate;
    if samples <= 1.0e-6 {
        0.0
    } else {
        exp_f64(-1.0 / samples)
    }
}

fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * (LN_10 / 20.0))
}

fn soft_clip_tanh(x: f64) -> f64 {
    if x > 3.0 {
        return 1.0;
    }
    if x < -3.0 {
        return -1.0;
    }
    let x2 = x * x;
    x * (27.0 + x2) / (27.0 + 9.0 * x2)
}

fn round_i64(x: f64) -> i64 {
    if x >= 0.0 {
        (x + 0.5) as i64
    } else {
        (x - 0.5) as i64
    }
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    if x > 700.0 {
        return f64::INFINITY;
    }
    if x < -700.0 {
        return 0.0;
    }
    let mut k = round_i64(x / LN_2) as i32;
    let r = x - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 18 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    if k >= 0 {
        while k > 0 {
            sum *= 2.0;
            k -= 1;
        }
    } else {
        while k < 0 {
            sum *= 0.5;
            k += 1;
        }
    }
    sum
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut value = x;
    let mut k = 0i32;
    while value >= 2.0 {
        value *= 0.5;
        k += 1;
    }
    while value < 1.0 {
        value *= 2.0;
        k -= 1;
    }
    let t = (value - 1.0) / (value + 1.0);
    let t2 = t * t;
    let mut power = t;
    let mut sum = 0.0;
    let mut n = 1;
    while n <= 23 {
        sum += power / (n as f64);
        power *= t2;
        n += 2;
    }
    2.0 * sum + (k as f64) * LN_2
}

fn powf_f64(base: f64, exponent: f64) -> f64 {
    if base <= 0.0 {
        return if exponent == 0.0 { 1.0 } else { 0.0 };
    }
    if !base.is_finite() || !exponent.is_finite() {
        return 0.0;
    }
    exp_f64(exponent * ln_f64(base))
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut guess = if x > 1.0 { x * 0.5 } else { 1.0 };
    let mut i = 0;
    while i < 16 {
        let next = 0.5 * (guess + x / guess);
        if (next - guess).abs() <= 1.0e-15 * guess.abs() {
            return next;
        }
        guess = next;
        i += 1;
    }
    guess
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    let two_pi = 2.0 * PI;
    let mut angle = x - two_pi * (round_i64(x / two_pi) as f64);
    let mut sign_sin = 1.0;
    let mut sign_cos = 1.0;
    if angle > PI * 0.5 {
        angle = PI - angle;
        sign_cos = -1.0;
    } else if angle < -PI * 0.5 {
        angle = -PI - angle;
        sign_cos = -1.0;
    }
    if angle < 0.0 {
        angle = -angle;
        sign_sin = -1.0;
    }
    let x2 = angle * angle;
    let mut sin_term = angle;
    let mut sin_sum = angle;
    let mut cos_term = 1.0;
    let mut cos_sum = 1.0;
    let mut k = 1;
    while k <= 9 {
        sin_term *= -x2 / ((2 * k) * (2 * k + 1)) as f64;
        sin_sum += sin_term;
        cos_term *= -x2 / ((2 * k - 1) * (2 * k)) as f64;
        cos_sum += cos_term;
        k += 1;
    }
    (sin_sum * sign_sin, cos_sum * sign_cos)
}

fn tan_f64(x: f64) -> f64 {
    let (s, c) = sin_cos_f64(x);
    let denom = if c.abs() < 1.0e-9 {
        if c < 0.0 { -1.0e-9 } else { 1.0e-9 }
    } else {
        c
    };
    s / denom
}

#[cfg(test)]
mod tests;
