#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_DELAY_SAMPLES: usize = 8192;
const DELAY_MASK: usize = MAX_DELAY_SAMPLES - 1;
const MIN_SAMPLE_RATE: f32 = 8000.0;
const MAX_SAMPLE_RATE: f32 = 192000.0;
const MIN_DELAY_MS: f32 = 0.1;
const MAX_DELAY_MS: f32 = 40.0;
const MIN_WIDTH: f32 = 0.0;
const MAX_WIDTH: f32 = 2.0;
const MIN_PROTECTION_AMOUNT: f32 = 0.0;
const MAX_PROTECTION_AMOUNT: f32 = 1.0;
const MIN_HIGHPASS_HZ: f32 = 40.0;
const MAX_HIGHPASS_HZ: f32 = 2000.0;
const MIN_LOWPASS_HZ: f32 = 1000.0;
const MAX_LOWPASS_HZ: f32 = 20000.0;
const MIN_COMPENSATION_DB: f32 = -12.0;
const MAX_COMPENSATION_DB: f32 = 6.0;
const MIN_SMOOTHING_MS: f32 = 0.5;
const MAX_SMOOTHING_MS: f32 = 200.0;
const TWO_PI_F64: f64 = core::f64::consts::TAU;
const LN2_F64: f64 = core::f64::consts::LN_2;
const LN10_F64: f64 = core::f64::consts::LN_10;
const EPS_ENERGY: f32 = 1.0e-12;
const ALLPASS_STAGE_COUNT: usize = 4;
const ALLPASS_BUF_SIZE: usize = 128;
const ALLPASS_MASK: usize = ALLPASS_BUF_SIZE - 1;
const ALLPASS_DELAYS: [usize; ALLPASS_STAGE_COUNT] = [17, 29, 43, 61];
const ALLPASS_GAINS: [f32; ALLPASS_STAGE_COUNT] = [0.42, -0.37, 0.31, -0.26];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HaasError {
    InvalidSampleRate,
    InvalidDelayMs,
    InvalidWidth,
    InvalidMonoProtection,
    InvalidHighpassHz,
    InvalidLowpassHz,
    InvalidCorrelationThreshold,
    InvalidMix,
    InvalidSmoothingMs,
    InvalidCompensationDb,
    BufferLengthMismatch,
    NonFiniteInput,
}

impl HaasError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且在 8000 至 192000 赫兹范围内",
            Self::InvalidDelayMs => "哈斯延迟时间必须为有限值且在 0.1 至 40.0 毫秒范围内",
            Self::InvalidWidth => "立体声宽度系数必须为有限值且在 0.0 至 2.0 范围内",
            Self::InvalidMonoProtection => "单声道梳状保护强度必须为有限值且在 0.0 至 1.0 范围内",
            Self::InvalidHighpassHz => "单声道保护分频频率必须为有限值且在 40 至 2000 赫兹范围内",
            Self::InvalidLowpassHz => "延迟通道低通频率必须为有限值且在 1000 至 20000 赫兹范围内",
            Self::InvalidCorrelationThreshold => "相关系数阈值必须为有限值且在 -1.0 至 1.0 范围内",
            Self::InvalidMix => "干湿比必须为有限值且在 0.0 至 1.0 范围内",
            Self::InvalidSmoothingMs => "参数平滑时间必须为有限值且在 0.5 至 200.0 毫秒范围内",
            Self::InvalidCompensationDb => {
                "延迟通道电平补偿必须为有限值且在 -12.0 至 6.0 分贝范围内"
            }
            Self::BufferLengthMismatch => "左右声道输入缓冲区长度不一致",
            Self::NonFiniteInput => "输入音频包含非有限采样值",
        }
    }
}

impl fmt::Display for HaasError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HaasLeadChannel {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HaasMode {
    Standard,
    MidSideHybrid,
    BandProtected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonoProtectionStrategy {
    Bypass,
    AllpassDecorrelate,
    CorrelationDuck,
    Combined,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HaasConfig {
    pub sample_rate: f32,
    pub delay_ms: f32,
    pub width: f32,
    pub lead_channel: HaasLeadChannel,
    pub mode: HaasMode,
    pub mono_protection: MonoProtectionStrategy,
    pub mono_protection_amount: f32,
    pub mono_safe_highpass_hz: f32,
    pub delay_lowpass_hz: f32,
    pub delay_gain_compensation_db: f32,
    pub correlation_threshold: f32,
    pub mix: f32,
    pub smoothing_ms: f32,
}

impl HaasConfig {
    pub fn default_for_sample_rate(sample_rate: f32) -> Result<Self, HaasError> {
        let cfg = Self {
            sample_rate,
            delay_ms: 12.0,
            width: 1.0,
            lead_channel: HaasLeadChannel::Left,
            mode: HaasMode::BandProtected,
            mono_protection: MonoProtectionStrategy::Combined,
            mono_protection_amount: 0.75,
            mono_safe_highpass_hz: 180.0,
            delay_lowpass_hz: 9500.0,
            delay_gain_compensation_db: -1.5,
            correlation_threshold: 0.15,
            mix: 1.0,
            smoothing_ms: 15.0,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn subtle_vocal(sample_rate: f32) -> Result<Self, HaasError> {
        let cfg = Self {
            sample_rate,
            delay_ms: 8.5,
            width: 0.75,
            lead_channel: HaasLeadChannel::Left,
            mode: HaasMode::BandProtected,
            mono_protection: MonoProtectionStrategy::Combined,
            mono_protection_amount: 0.85,
            mono_safe_highpass_hz: 240.0,
            delay_lowpass_hz: 7500.0,
            delay_gain_compensation_db: -2.5,
            correlation_threshold: 0.25,
            mix: 0.65,
            smoothing_ms: 20.0,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn wide_guitar(sample_rate: f32) -> Result<Self, HaasError> {
        let cfg = Self {
            sample_rate,
            delay_ms: 18.0,
            width: 1.35,
            lead_channel: HaasLeadChannel::Right,
            mode: HaasMode::MidSideHybrid,
            mono_protection: MonoProtectionStrategy::AllpassDecorrelate,
            mono_protection_amount: 0.6,
            mono_safe_highpass_hz: 140.0,
            delay_lowpass_hz: 11000.0,
            delay_gain_compensation_db: -1.0,
            correlation_threshold: 0.1,
            mix: 0.9,
            smoothing_ms: 12.0,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn mono_safe_master(sample_rate: f32) -> Result<Self, HaasError> {
        let cfg = Self {
            sample_rate,
            delay_ms: 6.0,
            width: 0.6,
            lead_channel: HaasLeadChannel::Left,
            mode: HaasMode::BandProtected,
            mono_protection: MonoProtectionStrategy::Combined,
            mono_protection_amount: 0.95,
            mono_safe_highpass_hz: 320.0,
            delay_lowpass_hz: 6800.0,
            delay_gain_compensation_db: -3.0,
            correlation_threshold: 0.35,
            mix: 0.5,
            smoothing_ms: 25.0,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), HaasError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE
            || self.sample_rate > MAX_SAMPLE_RATE
        {
            return Err(HaasError::InvalidSampleRate);
        }
        if !self.delay_ms.is_finite()
            || self.delay_ms < MIN_DELAY_MS
            || self.delay_ms > MAX_DELAY_MS
        {
            return Err(HaasError::InvalidDelayMs);
        }
        if !self.width.is_finite() || self.width < MIN_WIDTH || self.width > MAX_WIDTH {
            return Err(HaasError::InvalidWidth);
        }
        if !self.mono_protection_amount.is_finite()
            || self.mono_protection_amount < MIN_PROTECTION_AMOUNT
            || self.mono_protection_amount > MAX_PROTECTION_AMOUNT
        {
            return Err(HaasError::InvalidMonoProtection);
        }
        if !self.mono_safe_highpass_hz.is_finite()
            || self.mono_safe_highpass_hz < MIN_HIGHPASS_HZ
            || self.mono_safe_highpass_hz > MAX_HIGHPASS_HZ
        {
            return Err(HaasError::InvalidHighpassHz);
        }
        if !self.delay_lowpass_hz.is_finite()
            || self.delay_lowpass_hz < MIN_LOWPASS_HZ
            || self.delay_lowpass_hz > MAX_LOWPASS_HZ
        {
            return Err(HaasError::InvalidLowpassHz);
        }
        if !self.correlation_threshold.is_finite()
            || self.correlation_threshold < -1.0
            || self.correlation_threshold > 1.0
        {
            return Err(HaasError::InvalidCorrelationThreshold);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(HaasError::InvalidMix);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < MIN_SMOOTHING_MS
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(HaasError::InvalidSmoothingMs);
        }
        if !self.delay_gain_compensation_db.is_finite()
            || self.delay_gain_compensation_db < MIN_COMPENSATION_DB
            || self.delay_gain_compensation_db > MAX_COMPENSATION_DB
        {
            return Err(HaasError::InvalidCompensationDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonoFoldMetrics {
    pub correlation: f32,
    pub mono_energy_loss_db: f32,
    pub comb_risk_score: f32,
    pub active_delay_ms: f32,
    pub effective_width: f32,
    pub protection_attenuation: f32,
    pub peak_left: f32,
    pub peak_right: f32,
}

#[derive(Debug, Clone)]
struct OnePoleSmoother {
    current: f32,
    coeff: f32,
}

impl OnePoleSmoother {
    fn new(initial: f32, sample_rate: f32, smoothing_ms: f32) -> Self {
        let mut s = Self {
            current: initial,
            coeff: 0.0,
        };
        s.set_time(sample_rate, smoothing_ms);
        s
    }

    fn set_time(&mut self, sample_rate: f32, smoothing_ms: f32) {
        let tau = (smoothing_ms * 0.001).max(0.0001) as f64;
        let exponent = -1.0 / (tau * sample_rate as f64);
        self.coeff = exp_f64(exponent) as f32;
    }

    fn reset(&mut self, value: f32) {
        self.current = value;
    }

    fn step(&mut self, target: f32) -> f32 {
        self.current = target + self.coeff * (self.current - target);
        if !self.current.is_finite() {
            self.current = target;
        }
        self.current
    }
}

#[derive(Debug, Clone)]
struct OnePoleLowpass {
    coeff: f32,
    state: f32,
}

impl OnePoleLowpass {
    fn new(sample_rate: f32, cutoff_hz: f32) -> Self {
        let mut f = Self {
            coeff: 0.0,
            state: 0.0,
        };
        f.set_cutoff(sample_rate, cutoff_hz);
        f
    }

    fn set_cutoff(&mut self, sample_rate: f32, cutoff_hz: f32) {
        let nyquist = sample_rate * 0.48;
        let fc = clamp_f32(cutoff_hz, 20.0, nyquist);
        let w = TWO_PI_F64 * (fc as f64) / (sample_rate as f64);
        self.coeff = exp_f64(-w) as f32;
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn process(&mut self, input: f32) -> f32 {
        self.state = input + self.coeff * (self.state - input);
        if !self.state.is_finite() {
            self.state = 0.0;
        }
        self.state
    }
}

#[derive(Debug, Clone)]
struct AllpassStage {
    buf: [f32; ALLPASS_BUF_SIZE],
    write_idx: usize,
    delay: usize,
    gain: f32,
}

impl AllpassStage {
    fn new(delay: usize, gain: f32) -> Self {
        let bounded = delay.clamp(1, ALLPASS_BUF_SIZE - 1);
        Self {
            buf: [0.0; ALLPASS_BUF_SIZE],
            write_idx: 0,
            delay: bounded,
            gain,
        }
    }

    fn reset(&mut self) {
        self.buf = [0.0; ALLPASS_BUF_SIZE];
        self.write_idx = 0;
    }

    fn process(&mut self, input: f32) -> f32 {
        let read_idx = self.write_idx.wrapping_sub(self.delay) & ALLPASS_MASK;
        let delayed = self.buf[read_idx];
        let v = input - self.gain * delayed;
        self.buf[self.write_idx] = v;
        self.write_idx = (self.write_idx + 1) & ALLPASS_MASK;
        delayed + self.gain * v
    }
}

#[derive(Debug, Clone)]
struct DecorrelatorChain {
    stages: [AllpassStage; ALLPASS_STAGE_COUNT],
}

impl DecorrelatorChain {
    fn new() -> Self {
        Self {
            stages: [
                AllpassStage::new(ALLPASS_DELAYS[0], ALLPASS_GAINS[0]),
                AllpassStage::new(ALLPASS_DELAYS[1], ALLPASS_GAINS[1]),
                AllpassStage::new(ALLPASS_DELAYS[2], ALLPASS_GAINS[2]),
                AllpassStage::new(ALLPASS_DELAYS[3], ALLPASS_GAINS[3]),
            ],
        }
    }

    fn reset(&mut self) {
        for stage in &mut self.stages {
            stage.reset();
        }
    }

    fn process(&mut self, input: f32) -> f32 {
        let mut x = input;
        for stage in &mut self.stages {
            x = stage.process(x);
        }
        x
    }
}

#[derive(Debug, Clone)]
struct FractionalDelayLine {
    buf: [f32; MAX_DELAY_SAMPLES],
    write_idx: usize,
}

impl FractionalDelayLine {
    fn new() -> Self {
        Self {
            buf: [0.0; MAX_DELAY_SAMPLES],
            write_idx: 0,
        }
    }

    fn reset(&mut self) {
        self.buf = [0.0; MAX_DELAY_SAMPLES];
        self.write_idx = 0;
    }

    fn push(&mut self, sample: f32) {
        self.buf[self.write_idx] = sample;
        self.write_idx = (self.write_idx + 1) & DELAY_MASK;
    }

    fn read_hermite(&self, delay_samples: f32) -> f32 {
        let max_delay = (MAX_DELAY_SAMPLES - 4) as f32;
        let clamped = clamp_f32(delay_samples, 1.0, max_delay);
        let int_part = clamped as usize;
        let frac = clamped - int_part as f32;

        let base = self.write_idx.wrapping_sub(int_part + 1);
        let y0 = self.buf[base.wrapping_add(1) & DELAY_MASK];
        let y1 = self.buf[base & DELAY_MASK];
        let y2 = self.buf[base.wrapping_sub(1) & DELAY_MASK];
        let y3 = self.buf[base.wrapping_sub(2) & DELAY_MASK];

        let c0 = y1;
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
        ((c3 * frac + c2) * frac + c1) * frac + c0
    }
}

#[derive(Debug, Clone)]
struct CorrelationTracker {
    coeff: f32,
    e_ll: f32,
    e_rr: f32,
    e_lr: f32,
}

impl CorrelationTracker {
    fn new(sample_rate: f32) -> Self {
        let mut t = Self {
            coeff: 0.0,
            e_ll: 0.0,
            e_rr: 0.0,
            e_lr: 0.0,
        };
        t.set_sample_rate(sample_rate);
        t
    }

    fn set_sample_rate(&mut self, sample_rate: f32) {
        let tau_s = 0.05_f64;
        self.coeff = exp_f64(-1.0 / (tau_s * sample_rate as f64)) as f32;
    }

    fn reset(&mut self) {
        self.e_ll = 0.0;
        self.e_rr = 0.0;
        self.e_lr = 0.0;
    }

    fn update(&mut self, left: f32, right: f32) -> f32 {
        let one_minus = 1.0 - self.coeff;
        self.e_ll = self.coeff * self.e_ll + one_minus * (left * left);
        self.e_rr = self.coeff * self.e_rr + one_minus * (right * right);
        self.e_lr = self.coeff * self.e_lr + one_minus * (left * right);
        let denom = sqrt_f32(self.e_ll * self.e_rr + EPS_ENERGY);
        clamp_f32(self.e_lr / denom, -1.0, 1.0)
    }

    fn current(&self) -> f32 {
        let denom = sqrt_f32(self.e_ll * self.e_rr + EPS_ENERGY);
        if denom <= sqrt_f32(EPS_ENERGY) * 1.1 {
            return 1.0;
        }
        clamp_f32(self.e_lr / denom, -1.0, 1.0)
    }
}

#[derive(Debug, Clone)]
pub struct HaasProcessor {
    config: HaasConfig,
    delay_left: FractionalDelayLine,
    delay_right: FractionalDelayLine,
    split_lp_left: OnePoleLowpass,
    split_lp_right: OnePoleLowpass,
    damping_lp: OnePoleLowpass,
    decorrelator: DecorrelatorChain,
    correlation: CorrelationTracker,
    delay_ms_smoother: OnePoleSmoother,
    width_smoother: OnePoleSmoother,
    mix_smoother: OnePoleSmoother,
    delay_gain_smoother: OnePoleSmoother,
    duck_smoother: OnePoleSmoother,
    peak_left: f32,
    peak_right: f32,
    stereo_energy_acc: f32,
    mono_energy_acc: f32,
    last_metrics: MonoFoldMetrics,
}

impl HaasProcessor {
    pub fn new(config: HaasConfig) -> Result<Self, HaasError> {
        config.validate()?;
        let delay_gain = db_to_linear(config.delay_gain_compensation_db);
        let proc = Self {
            delay_left: FractionalDelayLine::new(),
            delay_right: FractionalDelayLine::new(),
            split_lp_left: OnePoleLowpass::new(config.sample_rate, config.mono_safe_highpass_hz),
            split_lp_right: OnePoleLowpass::new(config.sample_rate, config.mono_safe_highpass_hz),
            damping_lp: OnePoleLowpass::new(config.sample_rate, config.delay_lowpass_hz),
            decorrelator: DecorrelatorChain::new(),
            correlation: CorrelationTracker::new(config.sample_rate),
            delay_ms_smoother: OnePoleSmoother::new(
                config.delay_ms,
                config.sample_rate,
                config.smoothing_ms,
            ),
            width_smoother: OnePoleSmoother::new(
                config.width,
                config.sample_rate,
                config.smoothing_ms,
            ),
            mix_smoother: OnePoleSmoother::new(config.mix, config.sample_rate, config.smoothing_ms),
            delay_gain_smoother: OnePoleSmoother::new(
                delay_gain,
                config.sample_rate,
                config.smoothing_ms,
            ),
            duck_smoother: OnePoleSmoother::new(1.0, config.sample_rate, config.smoothing_ms),
            peak_left: 0.0,
            peak_right: 0.0,
            stereo_energy_acc: 0.0,
            mono_energy_acc: 0.0,
            last_metrics: MonoFoldMetrics {
                correlation: 1.0,
                mono_energy_loss_db: 0.0,
                comb_risk_score: 0.0,
                active_delay_ms: config.delay_ms,
                effective_width: config.width,
                protection_attenuation: 1.0,
                peak_left: 0.0,
                peak_right: 0.0,
            },
            config,
        };
        Ok(proc)
    }

    pub fn config(&self) -> &HaasConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: HaasConfig) -> Result<(), HaasError> {
        config.validate()?;
        self.split_lp_left
            .set_cutoff(config.sample_rate, config.mono_safe_highpass_hz);
        self.split_lp_right
            .set_cutoff(config.sample_rate, config.mono_safe_highpass_hz);
        self.damping_lp
            .set_cutoff(config.sample_rate, config.delay_lowpass_hz);
        self.correlation.set_sample_rate(config.sample_rate);
        self.delay_ms_smoother
            .set_time(config.sample_rate, config.smoothing_ms);
        self.width_smoother
            .set_time(config.sample_rate, config.smoothing_ms);
        self.mix_smoother
            .set_time(config.sample_rate, config.smoothing_ms);
        self.delay_gain_smoother
            .set_time(config.sample_rate, config.smoothing_ms);
        self.duck_smoother
            .set_time(config.sample_rate, config.smoothing_ms);
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.delay_left.reset();
        self.delay_right.reset();
        self.split_lp_left.reset();
        self.split_lp_right.reset();
        self.damping_lp.reset();
        self.decorrelator.reset();
        self.correlation.reset();
        self.delay_ms_smoother.reset(self.config.delay_ms);
        self.width_smoother.reset(self.config.width);
        self.mix_smoother.reset(self.config.mix);
        self.delay_gain_smoother
            .reset(db_to_linear(self.config.delay_gain_compensation_db));
        self.duck_smoother.reset(1.0);
        self.peak_left = 0.0;
        self.peak_right = 0.0;
        self.stereo_energy_acc = 0.0;
        self.mono_energy_acc = 0.0;
        self.last_metrics = MonoFoldMetrics {
            correlation: 1.0,
            mono_energy_loss_db: 0.0,
            comb_risk_score: 0.0,
            active_delay_ms: self.config.delay_ms,
            effective_width: self.config.width,
            protection_attenuation: 1.0,
            peak_left: 0.0,
            peak_right: 0.0,
        };
    }

    pub fn metrics(&self) -> MonoFoldMetrics {
        self.last_metrics
    }

    pub fn estimate_comb_notch_spacing_hz(&self) -> f32 {
        1000.0 / self.config.delay_ms.max(MIN_DELAY_MS)
    }

    pub fn estimate_itd_bias_ms(&self) -> f32 {
        match self.config.lead_channel {
            HaasLeadChannel::Left => self.config.delay_ms,
            HaasLeadChannel::Right => -self.config.delay_ms,
        }
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = sanitize_sample(left);
        let in_r = sanitize_sample(right);

        let delay_ms = self.delay_ms_smoother.step(self.config.delay_ms);
        let width = self.width_smoother.step(self.config.width);
        let mix = self.mix_smoother.step(self.config.mix);
        let target_delay_gain = db_to_linear(self.config.delay_gain_compensation_db);
        let delay_gain = self.delay_gain_smoother.step(target_delay_gain);

        let delay_samples = delay_ms * 0.001 * self.config.sample_rate;

        let (low_l, band_l, low_r, band_r) = match self.config.mode {
            HaasMode::BandProtected => {
                let ll = self.split_lp_left.process(in_l);
                let lr = self.split_lp_right.process(in_r);
                (ll, in_l - ll, lr, in_r - lr)
            }
            HaasMode::Standard | HaasMode::MidSideHybrid => (0.0, in_l, 0.0, in_r),
        };

        self.delay_left.push(band_l);
        self.delay_right.push(band_r);

        let (lead_sig, raw_delayed) = match self.config.lead_channel {
            HaasLeadChannel::Left => (band_l, self.delay_right.read_hermite(delay_samples)),
            HaasLeadChannel::Right => (band_r, self.delay_left.read_hermite(delay_samples)),
        };

        let damped = self.damping_lp.process(raw_delayed);

        let decorrelated = match self.config.mono_protection {
            MonoProtectionStrategy::AllpassDecorrelate | MonoProtectionStrategy::Combined => {
                let ap = self.decorrelator.process(damped);
                let blend = self.config.mono_protection_amount;
                damped * (1.0 - blend) + ap * blend
            }
            MonoProtectionStrategy::Bypass | MonoProtectionStrategy::CorrelationDuck => damped,
        };

        let corr_pre = self.correlation.current();
        let target_duck = match self.config.mono_protection {
            MonoProtectionStrategy::CorrelationDuck | MonoProtectionStrategy::Combined => {
                if corr_pre < self.config.correlation_threshold {
                    let deficit = clamp_f32(
                        (self.config.correlation_threshold - corr_pre) / 1.5,
                        0.0,
                        1.0,
                    );
                    1.0 - deficit * self.config.mono_protection_amount * 0.65
                } else {
                    1.0
                }
            }
            MonoProtectionStrategy::Bypass | MonoProtectionStrategy::AllpassDecorrelate => 1.0,
        };
        let duck = self.duck_smoother.step(target_duck);
        let delayed_sig = decorrelated * delay_gain * duck;

        let (haas_l, haas_r) = match self.config.lead_channel {
            HaasLeadChannel::Left => (lead_sig, delayed_sig),
            HaasLeadChannel::Right => (delayed_sig, lead_sig),
        };

        let (mode_l, mode_r) = match self.config.mode {
            HaasMode::Standard => {
                let mid = 0.5 * (haas_l + haas_r);
                let side = 0.5 * (haas_l - haas_r) * width;
                (mid + side, mid - side)
            }
            HaasMode::MidSideHybrid => {
                let dry_mid = 0.5 * (band_l + band_r);
                let haas_side = 0.5 * (haas_l - haas_r) * width;
                (dry_mid + haas_side, dry_mid - haas_side)
            }
            HaasMode::BandProtected => {
                let dry_mid = 0.5 * (band_l + band_r);
                let haas_side = 0.5 * (haas_l - haas_r) * width;
                (low_l + dry_mid + haas_side, low_r + dry_mid - haas_side)
            }
        };

        let out_l = in_l * (1.0 - mix) + mode_l * mix;
        let out_r = in_r * (1.0 - mix) + mode_r * mix;

        let corr = self.correlation.update(out_l, out_r);
        let abs_l = out_l.abs();
        let abs_r = out_r.abs();
        if abs_l > self.peak_left {
            self.peak_left = abs_l;
        }
        if abs_r > self.peak_right {
            self.peak_right = abs_r;
        }

        let stereo_e = 0.5 * (out_l * out_l + out_r * out_r);
        let mono_sum = 0.5 * (out_l + out_r);
        let mono_e = mono_sum * mono_sum;
        self.stereo_energy_acc = self.stereo_energy_acc * 0.999 + stereo_e * 0.001;
        self.mono_energy_acc = self.mono_energy_acc * 0.999 + mono_e * 0.001;

        let mono_loss_db =
            compute_mono_energy_loss_db(self.stereo_energy_acc, self.mono_energy_acc);
        let comb_risk = compute_comb_risk(corr, mono_loss_db, delay_ms);

        self.last_metrics = MonoFoldMetrics {
            correlation: corr,
            mono_energy_loss_db: mono_loss_db,
            comb_risk_score: comb_risk,
            active_delay_ms: delay_ms,
            effective_width: width,
            protection_attenuation: duck,
            peak_left: self.peak_left,
            peak_right: self.peak_right,
        };

        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<MonoFoldMetrics, HaasError> {
        if left.len() != right.len() {
            return Err(HaasError::BufferLengthMismatch);
        }
        for i in 0..left.len() {
            if !left[i].is_finite() || !right[i].is_finite() {
                return Err(HaasError::NonFiniteInput);
            }
        }
        for i in 0..left.len() {
            let (out_l, out_r) = self.process_sample(left[i], right[i]);
            left[i] = out_l;
            right[i] = out_r;
        }
        Ok(self.last_metrics)
    }
}

pub fn analyze_mono_fold(left: &[f32], right: &[f32]) -> Result<MonoFoldMetrics, HaasError> {
    if left.len() != right.len() {
        return Err(HaasError::BufferLengthMismatch);
    }
    if left.is_empty() {
        return Ok(MonoFoldMetrics {
            correlation: 1.0,
            mono_energy_loss_db: 0.0,
            comb_risk_score: 0.0,
            active_delay_ms: 0.0,
            effective_width: 0.0,
            protection_attenuation: 1.0,
            peak_left: 0.0,
            peak_right: 0.0,
        });
    }

    let mut e_ll = 0.0_f64;
    let mut e_rr = 0.0_f64;
    let mut e_lr = 0.0_f64;
    let mut mono_e = 0.0_f64;
    let mut peak_l = 0.0_f32;
    let mut peak_r = 0.0_f32;

    for i in 0..left.len() {
        let l = left[i];
        let r = right[i];
        if !l.is_finite() || !r.is_finite() {
            return Err(HaasError::NonFiniteInput);
        }
        let ld = l as f64;
        let rd = r as f64;
        e_ll += ld * ld;
        e_rr += rd * rd;
        e_lr += ld * rd;
        let m = 0.5 * (ld + rd);
        mono_e += m * m;
        let al = l.abs();
        let ar = r.abs();
        if al > peak_l {
            peak_l = al;
        }
        if ar > peak_r {
            peak_r = ar;
        }
    }

    let stereo_e = 0.5 * (e_ll + e_rr);
    let corr = if e_ll * e_rr <= 1.0e-24 {
        1.0
    } else {
        clamp_f32((e_lr / sqrt_f64(e_ll * e_rr)) as f32, -1.0, 1.0)
    };
    let loss_db = compute_mono_energy_loss_db(stereo_e as f32, mono_e as f32);
    let risk = compute_comb_risk(corr, loss_db, 10.0);

    Ok(MonoFoldMetrics {
        correlation: corr,
        mono_energy_loss_db: loss_db,
        comb_risk_score: risk,
        active_delay_ms: 0.0,
        effective_width: clamp_f32(1.0 - corr, 0.0, 2.0),
        protection_attenuation: 1.0,
        peak_left: peak_l,
        peak_right: peak_r,
    })
}

fn compute_mono_energy_loss_db(stereo_energy: f32, mono_energy: f32) -> f32 {
    if stereo_energy <= EPS_ENERGY {
        return 0.0;
    }
    let ratio = (mono_energy / stereo_energy).max(1.0e-6);
    let loss = -linear_to_db(sqrt_f32(ratio));
    if loss < 0.0 { 0.0 } else { loss }
}

fn compute_comb_risk(correlation: f32, mono_loss_db: f32, delay_ms: f32) -> f32 {
    let phase_risk = clamp_f32((0.5 - correlation) / 1.5, 0.0, 1.0);
    let loss_risk = clamp_f32(mono_loss_db / 12.0, 0.0, 1.0);
    let delay_factor = clamp_f32((delay_ms - 0.5) / 15.0, 0.0, 1.0);
    clamp_f32(
        0.55 * loss_risk + 0.35 * phase_risk + 0.1 * delay_factor,
        0.0,
        1.0,
    )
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

fn sanitize_sample(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

fn db_to_linear(db: f32) -> f32 {
    exp_f64((db as f64) * LN10_F64 / 20.0) as f32
}

fn linear_to_db(linear: f32) -> f32 {
    if linear <= 1.0e-12 {
        return -240.0;
    }
    (20.0 * ln_f64(linear as f64) / LN10_F64) as f32
}

fn sqrt_f32(x: f32) -> f32 {
    sqrt_f64(x as f64) as f32
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut g = if x > 1.0 { x * 0.5 } else { 1.0 };
    for _ in 0..24 {
        let next = 0.5 * (g + x / g);
        if (next - g).abs() <= 1.0e-15 * g {
            return next;
        }
        g = next;
    }
    g
}

fn exp_f64(x: f64) -> f64 {
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::MAX;
    }
    let kf = round_f64(x / LN2_F64);
    let k = kf as i32;
    let r = x - kf * LN2_F64;
    let mut term = 1.0;
    let mut sum = 1.0;
    for i in 1..20 {
        term *= r / (i as f64);
        sum += term;
    }
    let pow2 = if k >= 0 {
        let mut p = 1.0;
        for _ in 0..k {
            p *= 2.0;
        }
        p
    } else {
        let mut p = 1.0;
        for _ in 0..(-k) {
            p *= 0.5;
        }
        p
    };
    sum * pow2
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return -1.0e30;
    }
    let mut m = x;
    let mut k = 0_i32;
    while m >= 2.0 {
        m *= 0.5;
        k += 1;
    }
    while m < 0.5 {
        m *= 2.0;
        k -= 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    for i in 1..18 {
        term *= y2;
        sum += term / ((2 * i + 1) as f64);
    }
    2.0 * sum + (k as f64) * LN2_F64
}

fn round_f64(x: f64) -> f64 {
    if x >= 0.0 {
        (x + 0.5) as i64 as f64
    } else {
        (x - 0.5) as i64 as f64
    }
}

#[cfg(test)]
mod tests;
