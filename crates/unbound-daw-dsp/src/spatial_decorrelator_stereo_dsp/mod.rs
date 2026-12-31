use core::error::Error;
use core::fmt;

const MAX_ALLPASS_DELAY_SAMPLES: usize = 512;
const ALLPASS_STAGES: usize = 6;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_MONO_ANCHOR_HZ: f32 = 20.0;
const MAX_MONO_ANCHOR_HZ: f32 = 2_000.0;
const MIN_METER_WINDOW_MS: f32 = 5.0;
const MAX_METER_WINDOW_MS: f32 = 2_000.0;
const MAX_ALLPASS_GAIN: f32 = 0.85;
const REFERENCE_SAMPLE_RATE_HZ: f32 = 48_000.0;
const DENORMAL_THRESHOLD: f32 = 1.0e-24;
const ENERGY_EPS: f64 = 1.0e-18;
const SILENCE_ENERGY_FLOOR: f64 = 1.0e-12;
const MIN_FOLD_LOSS_DB: f32 = -60.0;
const MAX_FOLD_LOSS_DB: f32 = 6.0;
const GUARD_ATTACK_MS: f32 = 15.0;
const GUARD_RELEASE_MS: f32 = 120.0;
const PI_F64: f64 = core::f64::consts::PI;
const TAU_F64: f64 = core::f64::consts::TAU;
const FRAC_PI_4_F64: f64 = core::f64::consts::FRAC_PI_4;
const LN_2_F64: f64 = core::f64::consts::LN_2;
const LOG10_E_F64: f64 = core::f64::consts::LOG10_E;
const SQRT_2_F64: f64 = core::f64::consts::SQRT_2;
const FRAC_1_SQRT_2_F64: f64 = core::f64::consts::FRAC_1_SQRT_2;

const BASE_DELAYS_PRIMARY: [usize; ALLPASS_STAGES] = [13, 29, 53, 89, 137, 211];
const BASE_DELAYS_SECONDARY: [usize; ALLPASS_STAGES] = [17, 37, 61, 101, 157, 229];
const BASE_GAINS_PRIMARY: [f32; ALLPASS_STAGES] = [0.62, -0.58, 0.54, -0.50, 0.46, -0.42];
const BASE_GAINS_SECONDARY: [f32; ALLPASS_STAGES] = [-0.60, 0.56, -0.52, 0.48, -0.44, 0.40];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DecorrelatorMode {
    #[default]
    MonoSafeMs,
    DualAllpass,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DecorrelatorError {
    InvalidSampleRate(f32),
    InvalidWidth(f32),
    InvalidDiffusion(f32),
    InvalidMonoAnchorHz(f32),
    InvalidMeterWindowMs(f32),
    InvalidMinSafeCorrelation(f32),
    InvalidMix(f32),
    BufferLengthMismatch {
        input_len: usize,
        left_len: usize,
        right_len: usize,
    },
    NonFiniteInput {
        index: usize,
        value: f32,
    },
}

impl fmt::Display for DecorrelatorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidSampleRate(rate) => {
                write!(
                    f,
                    "采样率参数无效：{rate} Hz，必须在 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz 之间"
                )
            }
            Self::InvalidWidth(width) => {
                write!(f, "立体声宽度参数无效：{width}，必须在 0.0 至 1.0 之间")
            }
            Self::InvalidDiffusion(diffusion) => {
                write!(f, "扩散系数参数无效：{diffusion}，必须在 0.0 至 1.0 之间")
            }
            Self::InvalidMonoAnchorHz(hz) => {
                write!(
                    f,
                    "低频单声道锚定频率无效：{hz} Hz，必须在 {MIN_MONO_ANCHOR_HZ} 至 {MAX_MONO_ANCHOR_HZ} Hz 之间"
                )
            }
            Self::InvalidMeterWindowMs(ms) => {
                write!(
                    f,
                    "相位相关性监测窗口无效：{ms} ms，必须在 {MIN_METER_WINDOW_MS} 至 {MAX_METER_WINDOW_MS} ms 之间"
                )
            }
            Self::InvalidMinSafeCorrelation(value) => {
                write!(
                    f,
                    "单声道兼容相关性阈值无效：{value}，必须在 -1.0 至 1.0 之间"
                )
            }
            Self::InvalidMix(mix) => {
                write!(f, "干湿比参数无效：{mix}，必须在 0.0 至 1.0 之间")
            }
            Self::BufferLengthMismatch {
                input_len,
                left_len,
                right_len,
            } => {
                write!(
                    f,
                    "缓冲区长度不一致：输入 {input_len}，左声道 {left_len}，右声道 {right_len}"
                )
            }
            Self::NonFiniteInput { index, value } => {
                write!(f, "输入采样包含非有限数值：位置 {index}，数值 {value}")
            }
        }
    }
}

impl Error for DecorrelatorError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DecorrelatorConfig {
    pub sample_rate_hz: f32,
    pub mode: DecorrelatorMode,
    pub width: f32,
    pub diffusion: f32,
    pub mono_anchor_hz: f32,
    pub meter_window_ms: f32,
    pub min_safe_correlation: f32,
    pub mono_guard_enabled: bool,
    pub dry_wet_mix: f32,
}

impl Default for DecorrelatorConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            mode: DecorrelatorMode::MonoSafeMs,
            width: 0.75,
            diffusion: 0.85,
            mono_anchor_hz: 160.0,
            meter_window_ms: 50.0,
            min_safe_correlation: 0.0,
            mono_guard_enabled: true,
            dry_wet_mix: 1.0,
        }
    }
}

impl DecorrelatorConfig {
    pub fn validate(&self) -> Result<(), DecorrelatorError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DecorrelatorError::InvalidSampleRate(self.sample_rate_hz));
        }
        if !self.width.is_finite() || !(0.0..=1.0).contains(&self.width) {
            return Err(DecorrelatorError::InvalidWidth(self.width));
        }
        if !self.diffusion.is_finite() || !(0.0..=1.0).contains(&self.diffusion) {
            return Err(DecorrelatorError::InvalidDiffusion(self.diffusion));
        }
        if !self.mono_anchor_hz.is_finite()
            || self.mono_anchor_hz < MIN_MONO_ANCHOR_HZ
            || self.mono_anchor_hz > MAX_MONO_ANCHOR_HZ
        {
            return Err(DecorrelatorError::InvalidMonoAnchorHz(self.mono_anchor_hz));
        }
        if !self.meter_window_ms.is_finite()
            || self.meter_window_ms < MIN_METER_WINDOW_MS
            || self.meter_window_ms > MAX_METER_WINDOW_MS
        {
            return Err(DecorrelatorError::InvalidMeterWindowMs(
                self.meter_window_ms,
            ));
        }
        if !self.min_safe_correlation.is_finite()
            || !(-1.0..=1.0).contains(&self.min_safe_correlation)
        {
            return Err(DecorrelatorError::InvalidMinSafeCorrelation(
                self.min_safe_correlation,
            ));
        }
        if !self.dry_wet_mix.is_finite() || !(0.0..=1.0).contains(&self.dry_wet_mix) {
            return Err(DecorrelatorError::InvalidMix(self.dry_wet_mix));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DecorrelatorTelemetry {
    pub correlation: f32,
    pub mono_fold_loss_db: f32,
    pub side_to_mid_ratio: f32,
    pub rms_mid: f32,
    pub rms_side: f32,
    pub peak_left: f32,
    pub peak_right: f32,
    pub effective_width_scale: f32,
    pub mono_compatible: bool,
    pub mono_guard_active: bool,
}

impl Default for DecorrelatorTelemetry {
    fn default() -> Self {
        Self {
            correlation: 1.0,
            mono_fold_loss_db: 0.0,
            side_to_mid_ratio: 0.0,
            rms_mid: 0.0,
            rms_side: 0.0,
            peak_left: 0.0,
            peak_right: 0.0,
            effective_width_scale: 1.0,
            mono_compatible: true,
            mono_guard_active: false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct AllpassSection {
    buffer: [f32; MAX_ALLPASS_DELAY_SAMPLES],
    index: usize,
    delay: usize,
    gain: f32,
}

impl AllpassSection {
    const fn new() -> Self {
        Self {
            buffer: [0.0; MAX_ALLPASS_DELAY_SAMPLES],
            index: 0,
            delay: 1,
            gain: 0.0,
        }
    }

    fn configure(&mut self, delay: usize, gain: f32) {
        self.delay = delay.clamp(1, MAX_ALLPASS_DELAY_SAMPLES);
        self.gain = gain.clamp(-MAX_ALLPASS_GAIN, MAX_ALLPASS_GAIN);
        if self.index >= self.delay {
            self.index = 0;
        }
    }

    fn reset(&mut self) {
        self.buffer = [0.0; MAX_ALLPASS_DELAY_SAMPLES];
        self.index = 0;
    }

    fn process(&mut self, input: f32) -> f32 {
        let delayed = self.buffer[self.index];
        let v = flush_denormal(input - self.gain * delayed);
        let out = flush_denormal(self.gain * v + delayed);
        self.buffer[self.index] = v;
        self.index += 1;
        if self.index >= self.delay {
            self.index = 0;
        }
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct AllpassChain {
    sections: [AllpassSection; ALLPASS_STAGES],
}

impl AllpassChain {
    const fn new() -> Self {
        Self {
            sections: [AllpassSection::new(); ALLPASS_STAGES],
        }
    }

    fn configure(
        &mut self,
        sample_rate_hz: f32,
        diffusion: f32,
        base_delays: [usize; ALLPASS_STAGES],
        base_gains: [f32; ALLPASS_STAGES],
    ) {
        let ratio = sample_rate_hz / REFERENCE_SAMPLE_RATE_HZ;
        let mut i = 0;
        while i < ALLPASS_STAGES {
            let scaled = (base_delays[i] as f32 * ratio + 0.5) as usize;
            let delay = scaled.clamp(1, MAX_ALLPASS_DELAY_SAMPLES);
            let gain = (base_gains[i] * diffusion).clamp(-MAX_ALLPASS_GAIN, MAX_ALLPASS_GAIN);
            self.sections[i].configure(delay, gain);
            i += 1;
        }
    }

    fn reset(&mut self) {
        let mut i = 0;
        while i < ALLPASS_STAGES {
            self.sections[i].reset();
            i += 1;
        }
    }

    fn process(&mut self, input: f32) -> f32 {
        let mut signal = input;
        let mut i = 0;
        while i < ALLPASS_STAGES {
            signal = self.sections[i].process(signal);
            i += 1;
        }
        signal
    }
}

#[derive(Debug, Clone, Copy)]
struct CorrelationMonitor {
    coeff: f64,
    energy_ll: f64,
    energy_rr: f64,
    energy_lr: f64,
    energy_mid: f64,
    energy_side: f64,
    peak_left: f32,
    peak_right: f32,
}

impl CorrelationMonitor {
    const fn new() -> Self {
        Self {
            coeff: 0.001,
            energy_ll: 0.0,
            energy_rr: 0.0,
            energy_lr: 0.0,
            energy_mid: 0.0,
            energy_side: 0.0,
            peak_left: 0.0,
            peak_right: 0.0,
        }
    }

    fn configure(&mut self, sample_rate_hz: f32, window_ms: f32) {
        let tau_secs = (window_ms as f64) * 0.001;
        let samples = (sample_rate_hz as f64) * tau_secs;
        let c = if samples > 1.0 {
            1.0 - exp_f64(-1.0 / samples)
        } else {
            1.0
        };
        self.coeff = c.clamp(1.0e-6, 1.0);
    }

    fn reset(&mut self) {
        self.energy_ll = 0.0;
        self.energy_rr = 0.0;
        self.energy_lr = 0.0;
        self.energy_mid = 0.0;
        self.energy_side = 0.0;
        self.peak_left = 0.0;
        self.peak_right = 0.0;
    }

    fn update(&mut self, left: f32, right: f32) {
        let l = left as f64;
        let r = right as f64;
        let mid = 0.5 * (l + r);
        let side = 0.5 * (l - r);
        let c = self.coeff;
        let keep = 1.0 - c;
        self.energy_ll = keep * self.energy_ll + c * (l * l);
        self.energy_rr = keep * self.energy_rr + c * (r * r);
        self.energy_lr = keep * self.energy_lr + c * (l * r);
        self.energy_mid = keep * self.energy_mid + c * (mid * mid);
        self.energy_side = keep * self.energy_side + c * (side * side);
        let abs_l = left.abs();
        let abs_r = right.abs();
        if abs_l > self.peak_left {
            self.peak_left = abs_l;
        }
        if abs_r > self.peak_right {
            self.peak_right = abs_r;
        }
    }

    fn clear_peaks(&mut self) {
        self.peak_left = 0.0;
        self.peak_right = 0.0;
    }

    fn snapshot(
        &self,
        min_safe_correlation: f32,
        effective_width_scale: f32,
        mono_guard_active: bool,
    ) -> DecorrelatorTelemetry {
        let avg_energy = 0.5 * (self.energy_ll + self.energy_rr);
        let correlation = if avg_energy <= SILENCE_ENERGY_FLOOR {
            1.0
        } else {
            let denom = sqrt_f64(self.energy_ll * self.energy_rr);
            if denom <= ENERGY_EPS {
                1.0
            } else {
                (self.energy_lr / denom).clamp(-1.0, 1.0) as f32
            }
        };
        let mono_fold_loss_db = if avg_energy <= SILENCE_ENERGY_FLOOR {
            0.0
        } else {
            let ratio = (self.energy_mid / avg_energy).max(1.0e-6);
            (10.0 * log10_f64(ratio)).clamp(MIN_FOLD_LOSS_DB as f64, MAX_FOLD_LOSS_DB as f64) as f32
        };
        let rms_mid = sqrt_f64(self.energy_mid) as f32;
        let rms_side = sqrt_f64(self.energy_side) as f32;
        let side_to_mid_ratio = if self.energy_mid <= SILENCE_ENERGY_FLOOR {
            0.0
        } else {
            (rms_side / (rms_mid + 1.0e-9)).min(100.0)
        };
        DecorrelatorTelemetry {
            correlation,
            mono_fold_loss_db,
            side_to_mid_ratio,
            rms_mid,
            rms_side,
            peak_left: self.peak_left,
            peak_right: self.peak_right,
            effective_width_scale,
            mono_compatible: correlation >= min_safe_correlation,
            mono_guard_active,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SpatialDecorrelatorStereo {
    config: DecorrelatorConfig,
    anchor_alpha: f32,
    anchor_lp_state: f32,
    primary_chain: AllpassChain,
    secondary_chain: AllpassChain,
    monitor: CorrelationMonitor,
    guard_attack_coeff: f32,
    guard_release_coeff: f32,
    width_scale: f32,
}

impl SpatialDecorrelatorStereo {
    pub fn new(config: DecorrelatorConfig) -> Result<Self, DecorrelatorError> {
        config.validate()?;
        let mut instance = Self {
            config,
            anchor_alpha: 0.0,
            anchor_lp_state: 0.0,
            primary_chain: AllpassChain::new(),
            secondary_chain: AllpassChain::new(),
            monitor: CorrelationMonitor::new(),
            guard_attack_coeff: 0.0,
            guard_release_coeff: 0.0,
            width_scale: 1.0,
        };
        instance.recompute_coefficients();
        Ok(instance)
    }

    pub fn set_config(&mut self, config: DecorrelatorConfig) -> Result<(), DecorrelatorError> {
        config.validate()?;
        self.config = config;
        self.recompute_coefficients();
        Ok(())
    }

    pub fn config(&self) -> DecorrelatorConfig {
        self.config
    }

    pub fn reset(&mut self) {
        self.anchor_lp_state = 0.0;
        self.primary_chain.reset();
        self.secondary_chain.reset();
        self.monitor.reset();
        self.width_scale = 1.0;
    }

    pub fn process_sample(&mut self, input: f32) -> (f32, f32) {
        let x = if input.is_finite() {
            flush_denormal(input)
        } else {
            0.0
        };
        self.anchor_lp_state =
            flush_denormal(self.anchor_lp_state + self.anchor_alpha * (x - self.anchor_lp_state));
        let low = self.anchor_lp_state;
        let high = x - low;

        let effective_width = (self.config.width * self.width_scale).clamp(0.0, 1.0);
        let theta = (effective_width as f64) * FRAC_PI_4_F64;
        let (sin_t, cos_t) = sin_cos_f64(theta);
        let mid_gain = cos_t as f32;
        let side_gain = sin_t as f32;

        let (wet_l, wet_r) = match self.config.mode {
            DecorrelatorMode::MonoSafeMs => {
                let side_ap = self.primary_chain.process(high);
                let base = low + high * mid_gain;
                let spread = side_ap * side_gain;
                (base + spread, base - spread)
            }
            DecorrelatorMode::DualAllpass => {
                let ap_l = self.primary_chain.process(high);
                let ap_r = self.secondary_chain.process(high);
                let dry_weight = 1.0 - effective_width;
                let high_l = high * dry_weight + ap_l * effective_width;
                let high_r = high * dry_weight + ap_r * effective_width;
                (low + high_l, low + high_r)
            }
        };

        let mix = self.config.dry_wet_mix;
        let out_l = flush_denormal(x * (1.0 - mix) + wet_l * mix);
        let out_r = flush_denormal(x * (1.0 - mix) + wet_r * mix);

        self.monitor.update(out_l, out_r);
        self.update_mono_guard();

        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        input: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<DecorrelatorTelemetry, DecorrelatorError> {
        if input.len() != out_left.len() || input.len() != out_right.len() {
            return Err(DecorrelatorError::BufferLengthMismatch {
                input_len: input.len(),
                left_len: out_left.len(),
                right_len: out_right.len(),
            });
        }
        for (index, &sample) in input.iter().enumerate() {
            if !sample.is_finite() {
                return Err(DecorrelatorError::NonFiniteInput {
                    index,
                    value: sample,
                });
            }
        }
        self.monitor.clear_peaks();
        for i in 0..input.len() {
            let (l, r) = self.process_sample(input[i]);
            out_left[i] = l;
            out_right[i] = r;
        }
        Ok(self.telemetry())
    }

    pub fn telemetry(&self) -> DecorrelatorTelemetry {
        let guard_active = self.config.mono_guard_enabled && self.width_scale < 0.999;
        self.monitor.snapshot(
            self.config.min_safe_correlation,
            self.width_scale,
            guard_active,
        )
    }

    pub fn fold_to_mono(left: f32, right: f32) -> f32 {
        0.5 * (left + right)
    }

    pub fn analyze_stereo_pair_correlation(
        left: &[f32],
        right: &[f32],
    ) -> Result<f32, DecorrelatorError> {
        if left.len() != right.len() {
            return Err(DecorrelatorError::BufferLengthMismatch {
                input_len: left.len(),
                left_len: left.len(),
                right_len: right.len(),
            });
        }
        let mut energy_ll = 0.0_f64;
        let mut energy_rr = 0.0_f64;
        let mut energy_lr = 0.0_f64;
        for i in 0..left.len() {
            let l = left[i];
            let r = right[i];
            if !l.is_finite() {
                return Err(DecorrelatorError::NonFiniteInput { index: i, value: l });
            }
            if !r.is_finite() {
                return Err(DecorrelatorError::NonFiniteInput { index: i, value: r });
            }
            let ld = l as f64;
            let rd = r as f64;
            energy_ll += ld * ld;
            energy_rr += rd * rd;
            energy_lr += ld * rd;
        }
        let avg = 0.5 * (energy_ll + energy_rr);
        if avg <= SILENCE_ENERGY_FLOOR {
            return Ok(1.0);
        }
        let denom = sqrt_f64(energy_ll * energy_rr);
        if denom <= ENERGY_EPS {
            return Ok(1.0);
        }
        Ok((energy_lr / denom).clamp(-1.0, 1.0) as f32)
    }

    fn recompute_coefficients(&mut self) {
        let sr = self.config.sample_rate_hz as f64;
        let fc = self.config.mono_anchor_hz as f64;
        self.anchor_alpha = (1.0 - exp_f64(-TAU_F64 * fc / sr)).clamp(0.0, 1.0) as f32;
        self.primary_chain.configure(
            self.config.sample_rate_hz,
            self.config.diffusion,
            BASE_DELAYS_PRIMARY,
            BASE_GAINS_PRIMARY,
        );
        self.secondary_chain.configure(
            self.config.sample_rate_hz,
            self.config.diffusion,
            BASE_DELAYS_SECONDARY,
            BASE_GAINS_SECONDARY,
        );
        self.monitor
            .configure(self.config.sample_rate_hz, self.config.meter_window_ms);
        self.guard_attack_coeff = time_constant_coeff(self.config.sample_rate_hz, GUARD_ATTACK_MS);
        self.guard_release_coeff =
            time_constant_coeff(self.config.sample_rate_hz, GUARD_RELEASE_MS);
    }

    fn update_mono_guard(&mut self) {
        if !self.config.mono_guard_enabled {
            self.width_scale = 1.0;
            return;
        }
        let avg_energy = 0.5 * (self.monitor.energy_ll + self.monitor.energy_rr);
        let target = if avg_energy <= SILENCE_ENERGY_FLOOR {
            1.0
        } else {
            let denom = sqrt_f64(self.monitor.energy_ll * self.monitor.energy_rr);
            let corr = if denom <= ENERGY_EPS {
                1.0
            } else {
                (self.monitor.energy_lr / denom).clamp(-1.0, 1.0) as f32
            };
            if corr < self.config.min_safe_correlation {
                let deficit = (self.config.min_safe_correlation - corr).clamp(0.0, 2.0);
                (1.0 - deficit * 0.5).clamp(0.1, 1.0)
            } else {
                1.0
            }
        };
        let coeff = if target < self.width_scale {
            self.guard_attack_coeff
        } else {
            self.guard_release_coeff
        };
        self.width_scale =
            flush_denormal(self.width_scale + coeff * (target - self.width_scale)).clamp(0.0, 1.0);
    }
}

fn time_constant_coeff(sample_rate_hz: f32, ms: f32) -> f32 {
    let samples = (sample_rate_hz as f64) * (ms as f64) * 0.001;
    if samples <= 1.0 {
        1.0
    } else {
        (1.0 - exp_f64(-1.0 / samples)).clamp(1.0e-6, 1.0) as f32
    }
}

fn flush_denormal(value: f32) -> f32 {
    if value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut y = f64::from_bits((x.to_bits() + (1023_u64 << 52)) >> 1);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::MAX;
    }
    let scaled = x / LN_2_F64;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i64
    } else {
        (scaled - 0.5) as i64
    };
    let r = x - (k as f64) * LN_2_F64;
    let mut term = 1.0_f64;
    let mut sum = 1.0_f64;
    let mut n = 1;
    while n <= 12 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let clamped_k = k.clamp(-1022, 1023);
    let pow2 = f64::from_bits(((clamped_k + 1023) as u64) << 52);
    sum * pow2
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let turns = (angle / TAU_F64) as i64;
    let mut x = angle - (turns as f64) * TAU_F64;
    if x > PI_F64 {
        x -= TAU_F64;
    } else if x < -PI_F64 {
        x += TAU_F64;
    }
    let mut s_sign = 1.0_f64;
    let mut c_sign = 1.0_f64;
    if x > PI_F64 * 0.5 {
        x = PI_F64 - x;
        c_sign = -1.0;
    } else if x < -PI_F64 * 0.5 {
        x = -PI_F64 - x;
        c_sign = -1.0;
    }
    let mut swap = false;
    if x < 0.0 {
        x = -x;
        s_sign = -s_sign;
    }
    if x > FRAC_PI_4_F64 {
        x = PI_F64 * 0.5 - x;
        swap = true;
    }
    let x2 = x * x;
    let s = x * (1.0 - x2 * (1.0 / 6.0 - x2 * (1.0 / 120.0 - x2 * (1.0 / 5040.0 - x2 / 362880.0))));
    let c = 1.0
        - x2 * (0.5
            - x2 * (1.0 / 24.0 - x2 * (1.0 / 720.0 - x2 * (1.0 / 40320.0 - x2 / 3628800.0))));
    let (raw_s, raw_c) = if swap { (c, s) } else { (s, c) };
    (raw_s * s_sign, raw_c * c_sign)
}

fn log10_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -100.0;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 52) & 0x7FF) as i64 - 1023;
    let mut mant = f64::from_bits((bits & 0x000F_FFFF_FFFF_FFFF) | (1023_u64 << 52));
    if mant > SQRT_2_F64 {
        mant *= 0.5;
        exp += 1;
    } else if mant < FRAC_1_SQRT_2_F64 {
        mant *= 2.0;
        exp -= 1;
    }
    let t = (mant - 1.0) / (mant + 1.0);
    let t2 = t * t;
    let mut p = 1.0 / 13.0;
    p = 1.0 / 11.0 + p * t2;
    p = 1.0 / 9.0 + p * t2;
    p = 1.0 / 7.0 + p * t2;
    p = 1.0 / 5.0 + p * t2;
    p = 1.0 / 3.0 + p * t2;
    p = 1.0 + p * t2;
    let ln_x = 2.0 * t * p + (exp as f64) * LN_2_F64;
    ln_x * LOG10_E_F64
}

#[cfg(test)]
mod tests;
