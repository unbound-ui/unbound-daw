#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_DELAY_SAMPLES: usize = 8192;
const DELAY_INDEX_MASK: usize = MAX_DELAY_SAMPLES - 1;
const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 192_000.0;
const MIN_DELAY_MS: f64 = 1.0;
const MAX_DELAY_MS: f64 = 35.0;
const MIN_CROSSOVER_HZ: f64 = 40.0;
const MAX_CROSSOVER_HZ: f64 = 500.0;
const MIN_OUTPUT_TRIM_DB: f64 = -24.0;
const MAX_OUTPUT_TRIM_DB: f64 = 12.0;
const MIN_CORR_WINDOW_MS: f64 = 5.0;
const MAX_CORR_WINDOW_MS: f64 = 500.0;
const DENORMAL_FLOOR: f64 = 1.0e-24;
const CORR_ENERGY_EPS: f64 = 1.0e-24;
const SQRT_HALF: f64 = 0.7071067811865476;
const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const LN2: f64 = core::f64::consts::LN_2;
const LN10_OVER_20: f64 = 0.11512925464970229;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HaasBranch {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterpolationMode {
    Linear,
    AllPass,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HaasWidenerError {
    InvalidSampleRate(f64),
    InvalidDelayMs(f64),
    InvalidCrossoverHz(f64),
    InvalidMix(f64),
    InvalidOutputTrimDb(f64),
    InvalidCorrelationWindowMs(f64),
    InvalidWarningThreshold(f64),
    DelayExceedsCapacity { requested: usize, capacity: usize },
    BufferLengthMismatch { left_len: usize, right_len: usize },
}

impl fmt::Display for HaasWidenerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidSampleRate(hz) => {
                write!(f, "采样率无效：{hz} Hz，允许范围为 8000 至 192000 Hz")
            }
            Self::InvalidDelayMs(ms) => {
                write!(f, "哈斯延迟时间无效：{ms} ms，允许范围为 1.0 至 35.0 ms")
            }
            Self::InvalidCrossoverHz(hz) => {
                write!(
                    f,
                    "低频分频点无效：{hz} Hz，允许范围为 40 至 500 Hz 且须低于奈奎斯特频率的 0.45 倍"
                )
            }
            Self::InvalidMix(mix) => {
                write!(f, "干湿混合比例无效：{mix}，允许范围为 0.0 至 1.0")
            }
            Self::InvalidOutputTrimDb(db) => {
                write!(f, "输出增益微调无效：{db} dB，允许范围为 -24.0 至 12.0 dB")
            }
            Self::InvalidCorrelationWindowMs(ms) => {
                write!(f, "相关性监测窗口无效：{ms} ms，允许范围为 5.0 至 500.0 ms")
            }
            Self::InvalidWarningThreshold(th) => {
                write!(f, "相位告警阈值无效：{th}，允许范围为 -1.0 至 1.0")
            }
            Self::DelayExceedsCapacity {
                requested,
                capacity,
            } => {
                write!(
                    f,
                    "延迟采样点数 {requested} 超出定长环形缓冲容量 {capacity}"
                )
            }
            Self::BufferLengthMismatch {
                left_len,
                right_len,
            } => {
                write!(
                    f,
                    "左右声道缓冲长度不一致：左声道 {left_len}，右声道 {right_len}"
                )
            }
        }
    }
}

impl core::error::Error for HaasWidenerError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HaasWidenerConfig {
    pub sample_rate_hz: f64,
    pub delay_ms: f64,
    pub branch: HaasBranch,
    pub interpolation: InterpolationMode,
    pub bass_mono_enabled: bool,
    pub crossover_hz: f64,
    pub mix: f64,
    pub output_trim_db: f64,
    pub invert_delayed_polarity: bool,
    pub correlation_window_ms: f64,
    pub warning_threshold: f64,
}

impl Default for HaasWidenerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            delay_ms: 12.0,
            branch: HaasBranch::Right,
            interpolation: InterpolationMode::AllPass,
            bass_mono_enabled: true,
            crossover_hz: 120.0,
            mix: 1.0,
            output_trim_db: 0.0,
            invert_delayed_polarity: false,
            correlation_window_ms: 50.0,
            warning_threshold: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CorrelationSnapshot {
    pub correlation: f64,
    pub min_correlation: f64,
    pub left_rms: f64,
    pub right_rms: f64,
    pub phase_warning: bool,
}

#[derive(Clone, Copy, Debug)]
struct BiquadStage {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadStage {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn butterworth_lowpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = TAU * cutoff_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * SQRT_HALF);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b1 = (1.0 - cos_w) * inv_a0;
        let b0 = 0.5 * b1;
        Self {
            b0,
            b1,
            b2: b0,
            a1: -2.0 * cos_w * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn butterworth_highpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = TAU * cutoff_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * SQRT_HALF);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b0 = 0.5 * (1.0 + cos_w) * inv_a0;
        let b1 = -(1.0 + cos_w) * inv_a0;
        Self {
            b0,
            b1,
            b2: b0,
            a1: -2.0 * cos_w * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = self.b0 * input + self.z1;
        let next_z1 = self.b1 * input - self.a1 * out + self.z2;
        let next_z2 = self.b2 * input - self.a2 * out;
        self.z1 = flush_denormal(next_z1);
        self.z2 = flush_denormal(next_z2);
        out
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Clone, Copy, Debug)]
struct LinkwitzRiley4Channel {
    lp1: BiquadStage,
    lp2: BiquadStage,
    hp1: BiquadStage,
    hp2: BiquadStage,
}

impl LinkwitzRiley4Channel {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let lp = BiquadStage::butterworth_lowpass(cutoff_hz, sample_rate_hz);
        let hp = BiquadStage::butterworth_highpass(cutoff_hz, sample_rate_hz);
        Self {
            lp1: lp,
            lp2: lp,
            hp1: hp,
            hp2: hp,
        }
    }

    fn identity() -> Self {
        let id = BiquadStage::identity();
        Self {
            lp1: id,
            lp2: id,
            hp1: id,
            hp2: id,
        }
    }

    fn update(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let lp = BiquadStage::butterworth_lowpass(cutoff_hz, sample_rate_hz);
        let hp = BiquadStage::butterworth_highpass(cutoff_hz, sample_rate_hz);
        self.lp1.b0 = lp.b0;
        self.lp1.b1 = lp.b1;
        self.lp1.b2 = lp.b2;
        self.lp1.a1 = lp.a1;
        self.lp1.a2 = lp.a2;
        self.lp2.b0 = lp.b0;
        self.lp2.b1 = lp.b1;
        self.lp2.b2 = lp.b2;
        self.lp2.a1 = lp.a1;
        self.lp2.a2 = lp.a2;
        self.hp1.b0 = hp.b0;
        self.hp1.b1 = hp.b1;
        self.hp1.b2 = hp.b2;
        self.hp1.a1 = hp.a1;
        self.hp1.a2 = hp.a2;
        self.hp2.b0 = hp.b0;
        self.hp2.b1 = hp.b1;
        self.hp2.b2 = hp.b2;
        self.hp2.a1 = hp.a1;
        self.hp2.a2 = hp.a2;
    }

    fn split(&mut self, input: f64) -> (f64, f64) {
        let low = self.lp2.process(self.lp1.process(input));
        let high = self.hp2.process(self.hp1.process(input));
        (low, high)
    }

    fn reset(&mut self) {
        self.lp1.reset();
        self.lp2.reset();
        self.hp1.reset();
        self.hp2.reset();
    }
}

#[derive(Clone, Debug)]
pub struct FractionalDelayLine {
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_pos: usize,
    allpass_state: f64,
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
            write_pos: 0,
            allpass_state: 0.0,
        }
    }

    pub fn capacity(&self) -> usize {
        MAX_DELAY_SAMPLES
    }

    pub fn reset(&mut self) {
        for slot in &mut self.buffer {
            *slot = 0.0;
        }
        self.write_pos = 0;
        self.allpass_state = 0.0;
    }

    pub fn process_sample(
        &mut self,
        input: f32,
        delay_samples: f64,
        mode: InterpolationMode,
    ) -> f32 {
        let clamped_delay = if delay_samples < 0.0 {
            0.0
        } else if delay_samples > (MAX_DELAY_SAMPLES - 3) as f64 {
            (MAX_DELAY_SAMPLES - 3) as f64
        } else {
            delay_samples
        };

        let wp = self.write_pos;
        self.buffer[wp] = input;
        self.write_pos = (wp + 1) & DELAY_INDEX_MASK;

        let out = match mode {
            InterpolationMode::Linear => {
                let int_part = floor_f64(clamped_delay) as usize;
                let frac = clamped_delay - int_part as f64;
                let idx0 = wp.wrapping_sub(int_part) & DELAY_INDEX_MASK;
                let idx1 = wp.wrapping_sub(int_part + 1) & DELAY_INDEX_MASK;
                let s0 = self.buffer[idx0] as f64;
                let s1 = self.buffer[idx1] as f64;
                s0 + (s1 - s0) * frac
            }
            InterpolationMode::AllPass => {
                let mut int_part = floor_f64(clamped_delay) as usize;
                let mut delta = clamped_delay - int_part as f64;
                if delta < 0.5 && int_part > 0 {
                    int_part -= 1;
                    delta += 1.0;
                }
                let eta = (1.0 - delta) / (1.0 + delta);
                let idx0 = wp.wrapping_sub(int_part) & DELAY_INDEX_MASK;
                let idx1 = wp.wrapping_sub(int_part + 1) & DELAY_INDEX_MASK;
                let x0 = self.buffer[idx0] as f64;
                let x1 = self.buffer[idx1] as f64;
                let y = eta * x0 + x1 - eta * self.allpass_state;
                self.allpass_state = flush_denormal(y);
                y
            }
        };

        out as f32
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CorrelationMonitor {
    coeff: f64,
    sum_lr: f64,
    sum_ll: f64,
    sum_rr: f64,
    min_correlation: f64,
    has_signal: bool,
    warning_threshold: f64,
}

impl CorrelationMonitor {
    pub fn new(sample_rate_hz: f64, window_ms: f64, warning_threshold: f64) -> Self {
        let coeff = smoothing_coeff(sample_rate_hz, window_ms);
        Self {
            coeff,
            sum_lr: 0.0,
            sum_ll: 0.0,
            sum_rr: 0.0,
            min_correlation: 1.0,
            has_signal: false,
            warning_threshold,
        }
    }

    pub fn update_params(&mut self, sample_rate_hz: f64, window_ms: f64, warning_threshold: f64) {
        self.coeff = smoothing_coeff(sample_rate_hz, window_ms);
        self.warning_threshold = warning_threshold;
    }

    pub fn reset(&mut self) {
        self.sum_lr = 0.0;
        self.sum_ll = 0.0;
        self.sum_rr = 0.0;
        self.min_correlation = 1.0;
        self.has_signal = false;
    }

    pub fn push(&mut self, left: f32, right: f32) -> f64 {
        let l = left as f64;
        let r = right as f64;
        let one_minus_a = 1.0 - self.coeff;
        self.sum_lr = flush_denormal(self.coeff * self.sum_lr + one_minus_a * l * r);
        self.sum_ll = flush_denormal(self.coeff * self.sum_ll + one_minus_a * l * l);
        self.sum_rr = flush_denormal(self.coeff * self.sum_rr + one_minus_a * r * r);
        let corr = self.current_correlation();
        let energy = self.sum_ll * self.sum_rr;
        if energy > CORR_ENERGY_EPS {
            self.has_signal = true;
            if corr < self.min_correlation {
                self.min_correlation = corr;
            }
        }
        corr
    }

    pub fn current_correlation(&self) -> f64 {
        let denom_sq = self.sum_ll * self.sum_rr;
        if denom_sq <= CORR_ENERGY_EPS {
            return 0.0;
        }
        let raw = self.sum_lr / sqrt_f64(denom_sq);
        raw.clamp(-1.0, 1.0)
    }

    pub fn snapshot(&self) -> CorrelationSnapshot {
        let correlation = self.current_correlation();
        let min_correlation = if self.has_signal {
            self.min_correlation
        } else {
            0.0
        };
        CorrelationSnapshot {
            correlation,
            min_correlation,
            left_rms: sqrt_f64(self.sum_ll),
            right_rms: sqrt_f64(self.sum_rr),
            phase_warning: self.has_signal && correlation < self.warning_threshold,
        }
    }
}

#[derive(Clone, Debug)]
pub struct HaasPrecedenceWidener {
    config: HaasWidenerConfig,
    delay_samples: f64,
    trim_gain: f64,
    delay_line: FractionalDelayLine,
    xover_left: LinkwitzRiley4Channel,
    xover_right: LinkwitzRiley4Channel,
    monitor: CorrelationMonitor,
}

impl HaasPrecedenceWidener {
    pub fn new(config: HaasWidenerConfig) -> Result<Self, HaasWidenerError> {
        let delay_samples = validate_config(&config)?;
        let trim_gain = db_to_linear(config.output_trim_db);
        let xover_left = LinkwitzRiley4Channel::new(config.crossover_hz, config.sample_rate_hz);
        let xover_right = LinkwitzRiley4Channel::new(config.crossover_hz, config.sample_rate_hz);
        let monitor = CorrelationMonitor::new(
            config.sample_rate_hz,
            config.correlation_window_ms,
            config.warning_threshold,
        );
        Ok(Self {
            config,
            delay_samples,
            trim_gain,
            delay_line: FractionalDelayLine::new(),
            xover_left,
            xover_right,
            monitor,
        })
    }

    pub fn with_sample_rate(sample_rate_hz: f64) -> Result<Self, HaasWidenerError> {
        let config = HaasWidenerConfig {
            sample_rate_hz,
            ..HaasWidenerConfig::default()
        };
        Self::new(config)
    }

    pub fn config(&self) -> HaasWidenerConfig {
        self.config
    }

    pub fn delay_samples(&self) -> f64 {
        self.delay_samples
    }

    pub fn set_config(&mut self, config: HaasWidenerConfig) -> Result<(), HaasWidenerError> {
        let delay_samples = validate_config(&config)?;
        self.delay_samples = delay_samples;
        self.trim_gain = db_to_linear(config.output_trim_db);
        self.xover_left
            .update(config.crossover_hz, config.sample_rate_hz);
        self.xover_right
            .update(config.crossover_hz, config.sample_rate_hz);
        self.monitor.update_params(
            config.sample_rate_hz,
            config.correlation_window_ms,
            config.warning_threshold,
        );
        self.config = config;
        Ok(())
    }

    pub fn set_delay_ms(&mut self, delay_ms: f64) -> Result<(), HaasWidenerError> {
        if !delay_ms.is_finite() || !(MIN_DELAY_MS..=MAX_DELAY_MS).contains(&delay_ms) {
            return Err(HaasWidenerError::InvalidDelayMs(delay_ms));
        }
        let samples = validate_delay_capacity(delay_ms, self.config.sample_rate_hz)?;
        self.config.delay_ms = delay_ms;
        self.delay_samples = samples;
        Ok(())
    }

    pub fn set_crossover_hz(&mut self, crossover_hz: f64) -> Result<(), HaasWidenerError> {
        validate_crossover(crossover_hz, self.config.sample_rate_hz)?;
        self.config.crossover_hz = crossover_hz;
        self.xover_left
            .update(crossover_hz, self.config.sample_rate_hz);
        self.xover_right
            .update(crossover_hz, self.config.sample_rate_hz);
        Ok(())
    }

    pub fn set_mix(&mut self, mix: f64) -> Result<(), HaasWidenerError> {
        if !mix.is_finite() || !(0.0..=1.0).contains(&mix) {
            return Err(HaasWidenerError::InvalidMix(mix));
        }
        self.config.mix = mix;
        Ok(())
    }

    pub fn set_branch(&mut self, branch: HaasBranch) {
        if self.config.branch != branch {
            self.config.branch = branch;
            self.delay_line.reset();
        }
    }

    pub fn set_interpolation(&mut self, interpolation: InterpolationMode) {
        self.config.interpolation = interpolation;
    }

    pub fn set_bass_mono_enabled(&mut self, enabled: bool) {
        self.config.bass_mono_enabled = enabled;
    }

    pub fn set_invert_delayed_polarity(&mut self, invert: bool) {
        self.config.invert_delayed_polarity = invert;
    }

    pub fn reset(&mut self) {
        self.delay_line.reset();
        self.xover_left.reset();
        self.xover_right.reset();
        self.monitor.reset();
    }

    pub fn correlation_snapshot(&self) -> CorrelationSnapshot {
        self.monitor.snapshot()
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = if left.is_finite() { left as f64 } else { 0.0 };
        let in_r = if right.is_finite() { right as f64 } else { 0.0 };

        let (low_l, high_l, low_r, high_r) = if self.config.bass_mono_enabled {
            let (ll, hl) = self.xover_left.split(in_l);
            let (lr, hr) = self.xover_right.split(in_r);
            let mono_low = 0.5 * (ll + lr);
            (mono_low, hl, mono_low, hr)
        } else {
            (0.0, in_l, 0.0, in_r)
        };

        let polarity = if self.config.invert_delayed_polarity {
            -1.0
        } else {
            1.0
        };
        let wet = self.config.mix;
        let dry = 1.0 - wet;

        let (proc_high_l, proc_high_r) = match self.config.branch {
            HaasBranch::Left => {
                let delayed = self.delay_line.process_sample(
                    high_l as f32,
                    self.delay_samples,
                    self.config.interpolation,
                ) as f64;
                let blended = dry * high_l + wet * polarity * delayed;
                (blended, high_r)
            }
            HaasBranch::Right => {
                let delayed = self.delay_line.process_sample(
                    high_r as f32,
                    self.delay_samples,
                    self.config.interpolation,
                ) as f64;
                let blended = dry * high_r + wet * polarity * delayed;
                (high_l, blended)
            }
        };

        let out_l = ((low_l + proc_high_l) * self.trim_gain) as f32;
        let out_r = ((low_r + proc_high_r) * self.trim_gain) as f32;
        self.monitor.push(out_l, out_r);
        (out_l, out_r)
    }

    pub fn process_buffers(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<CorrelationSnapshot, HaasWidenerError> {
        if left.len() != right.len() {
            return Err(HaasWidenerError::BufferLengthMismatch {
                left_len: left.len(),
                right_len: right.len(),
            });
        }
        for idx in 0..left.len() {
            let (out_l, out_r) = self.process_frame(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
        }
        Ok(self.monitor.snapshot())
    }

    pub fn new_identity_for_test(&self) -> f64 {
        let mut ch = LinkwitzRiley4Channel::identity();
        let (l, _) = ch.split(1.0);
        l
    }
}

fn validate_config(config: &HaasWidenerConfig) -> Result<f64, HaasWidenerError> {
    if !config.sample_rate_hz.is_finite()
        || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&config.sample_rate_hz)
    {
        return Err(HaasWidenerError::InvalidSampleRate(config.sample_rate_hz));
    }
    if !config.delay_ms.is_finite() || !(MIN_DELAY_MS..=MAX_DELAY_MS).contains(&config.delay_ms) {
        return Err(HaasWidenerError::InvalidDelayMs(config.delay_ms));
    }
    validate_crossover(config.crossover_hz, config.sample_rate_hz)?;
    if !config.mix.is_finite() || !(0.0..=1.0).contains(&config.mix) {
        return Err(HaasWidenerError::InvalidMix(config.mix));
    }
    if !config.output_trim_db.is_finite()
        || !(MIN_OUTPUT_TRIM_DB..=MAX_OUTPUT_TRIM_DB).contains(&config.output_trim_db)
    {
        return Err(HaasWidenerError::InvalidOutputTrimDb(config.output_trim_db));
    }
    if !config.correlation_window_ms.is_finite()
        || !(MIN_CORR_WINDOW_MS..=MAX_CORR_WINDOW_MS).contains(&config.correlation_window_ms)
    {
        return Err(HaasWidenerError::InvalidCorrelationWindowMs(
            config.correlation_window_ms,
        ));
    }
    if !config.warning_threshold.is_finite() || !(-1.0..=1.0).contains(&config.warning_threshold) {
        return Err(HaasWidenerError::InvalidWarningThreshold(
            config.warning_threshold,
        ));
    }
    validate_delay_capacity(config.delay_ms, config.sample_rate_hz)
}

fn validate_crossover(crossover_hz: f64, sample_rate_hz: f64) -> Result<(), HaasWidenerError> {
    let max_allowed = if MAX_CROSSOVER_HZ < sample_rate_hz * 0.45 {
        MAX_CROSSOVER_HZ
    } else {
        sample_rate_hz * 0.45
    };
    if !crossover_hz.is_finite() || crossover_hz < MIN_CROSSOVER_HZ || crossover_hz > max_allowed {
        return Err(HaasWidenerError::InvalidCrossoverHz(crossover_hz));
    }
    Ok(())
}

fn validate_delay_capacity(delay_ms: f64, sample_rate_hz: f64) -> Result<f64, HaasWidenerError> {
    let delay_samples = delay_ms * 0.001 * sample_rate_hz;
    let max_usable = MAX_DELAY_SAMPLES - 3;
    let required = ceil_f64(delay_samples) as usize;
    if required > max_usable {
        return Err(HaasWidenerError::DelayExceedsCapacity {
            requested: required,
            capacity: max_usable,
        });
    }
    Ok(delay_samples)
}

fn smoothing_coeff(sample_rate_hz: f64, window_ms: f64) -> f64 {
    let window_samples = sample_rate_hz * window_ms * 0.001;
    if window_samples <= 1.0 {
        return 0.0;
    }
    exp_f64(-1.0 / window_samples).clamp(0.0, 0.999999)
}

fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * LN10_OVER_20)
}

fn flush_denormal(value: f64) -> f64 {
    if value.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    if (i as f64) > x {
        (i - 1) as f64
    } else {
        i as f64
    }
}

fn ceil_f64(x: f64) -> f64 {
    let i = x as i64;
    if (i as f64) < x {
        (i + 1) as f64
    } else {
        i as f64
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut y = if x > 1.0 { x } else { 1.0 };
    let mut i = 0;
    while i < 20 {
        let next = 0.5 * (y + x / y);
        if (next - y).abs() <= 1.0e-15 * y {
            return next;
        }
        y = next;
        i += 1;
    }
    y
}

fn exp_f64(x: f64) -> f64 {
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::MAX;
    }
    let k = floor_f64(x / LN2 + 0.5);
    let r = x - k * LN2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 20 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let k_int = k as i32;
    let mut scale = 1.0;
    if k_int >= 0 {
        let mut i = 0;
        while i < k_int {
            scale *= 2.0;
            i += 1;
        }
    } else {
        let mut i = 0;
        while i > k_int {
            scale *= 0.5;
            i -= 1;
        }
    }
    sum * scale
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let mut x = angle - floor_f64((angle + PI) / TAU) * TAU;
    let mut sign_cos = 1.0;
    if x > PI * 0.5 {
        x = PI - x;
        sign_cos = -1.0;
    } else if x < -PI * 0.5 {
        x = -PI - x;
        sign_cos = -1.0;
    }
    let x2 = x * x;
    let sin_val = x
        * (1.0
            - x2 / 6.0
                * (1.0 - x2 / 20.0 * (1.0 - x2 / 42.0 * (1.0 - x2 / 72.0 * (1.0 - x2 / 110.0)))));
    let cos_val = sign_cos
        * (1.0
            - x2 / 2.0
                * (1.0 - x2 / 12.0 * (1.0 - x2 / 30.0 * (1.0 - x2 / 56.0 * (1.0 - x2 / 90.0)))));
    (sin_val, cos_val)
}

#[cfg(test)]
mod tests;
