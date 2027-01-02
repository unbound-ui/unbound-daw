#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI: f64 = 3.141_592_653_589_793;
const TWO_PI: f64 = 6.283_185_307_179_586;
const HALF_PI: f64 = 1.570_796_326_794_896_6;
const LN2: f64 = 0.693_147_180_559_945_3;
const LN10: f64 = 2.302_585_092_994_046;
const SQRT2: f64 = 1.414_213_562_373_095_1;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MAX_HAAS_DELAY_MS: f64 = 40.0;
const MIN_WIDTH: f64 = 0.0;
const MAX_WIDTH: f64 = 2.5;
const MIN_TRIM_DB: f64 = -24.0;
const MAX_TRIM_DB: f64 = 12.0;
const MIN_CROSSOVER_HZ: f64 = 20.0;
const DELAY_BUFFER_LEN: usize = 4096;
const DELAY_BUFFER_MASK: usize = DELAY_BUFFER_LEN - 1;
const AP_MAX_LEN: usize = 64;
const AP_STAGES: usize = 4;
const AP_DELAYS_LEFT: [usize; AP_STAGES] = [7, 13, 23, 37];
const AP_DELAYS_RIGHT: [usize; AP_STAGES] = [11, 17, 29, 43];
const EPS: f64 = 1.0e-12;
const SILENCE_FLOOR_DB: f64 = -120.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WidenerError {
    InvalidSampleRate,
    InvalidCrossoverHz,
    InvalidHaasDelayMs,
    InvalidWidth,
    InvalidTrimDb,
    InvalidCorrelationThreshold,
    InvalidDecorrelationAmount,
    InvalidMix,
    ChannelLengthMismatch,
}

impl fmt::Display for WidenerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 至 384000 Hz 之间",
            Self::InvalidCrossoverHz => "低频单声道分频点必须为有限正数且低于奈奎斯特频率的 45%",
            Self::InvalidHaasDelayMs => "哈斯延迟时间必须为有限值且位于 0 至 40 ms 之间",
            Self::InvalidWidth => "立体声展宽系数必须为有限值且位于 0 至 2.5 之间",
            Self::InvalidTrimDb => "输出增益微调必须为有限值且位于 -24 至 12 dB 之间",
            Self::InvalidCorrelationThreshold => {
                "防梳状滤波相关系数保护阈值必须为有限值且位于 -1 至 1 之间"
            }
            Self::InvalidDecorrelationAmount => "全通去相关强度必须为有限值且位于 0 至 1 之间",
            Self::InvalidMix => "干湿混合比例必须为有限值且位于 0 至 1 之间",
            Self::ChannelLengthMismatch => "左右声道输入缓冲区长度不一致",
        };
        f.write_str(message)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HaasDelayedSide {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CombSafeMode {
    Off,
    MonoLowPreserve,
    AdaptiveDecorrelate,
    FullSafe,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WidenerConfig {
    pub sample_rate_hz: f64,
    pub haas_delay_ms: f64,
    pub delayed_side: HaasDelayedSide,
    pub width: f64,
    pub mono_low_crossover_hz: f64,
    pub decorrelation_amount: f64,
    pub correlation_guard_threshold: f64,
    pub comb_safe_mode: CombSafeMode,
    pub output_trim_db: f64,
    pub mix: f64,
}

impl Default for WidenerConfig {
    fn default() -> Self {
        Self::default_48k()
    }
}

impl WidenerConfig {
    pub fn default_48k() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            haas_delay_ms: 12.0,
            delayed_side: HaasDelayedSide::Right,
            width: 1.25,
            mono_low_crossover_hz: 140.0,
            decorrelation_amount: 0.35,
            correlation_guard_threshold: 0.15,
            comb_safe_mode: CombSafeMode::FullSafe,
            output_trim_db: 0.0,
            mix: 1.0,
        }
    }

    pub fn validate(&self) -> Result<(), WidenerError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(WidenerError::InvalidSampleRate);
        }
        let max_crossover_hz = self.sample_rate_hz * 0.225;
        if !self.mono_low_crossover_hz.is_finite()
            || self.mono_low_crossover_hz < MIN_CROSSOVER_HZ
            || self.mono_low_crossover_hz > max_crossover_hz
        {
            return Err(WidenerError::InvalidCrossoverHz);
        }
        if !self.haas_delay_ms.is_finite()
            || self.haas_delay_ms < 0.0
            || self.haas_delay_ms > MAX_HAAS_DELAY_MS
        {
            return Err(WidenerError::InvalidHaasDelayMs);
        }
        if !self.width.is_finite() || self.width < MIN_WIDTH || self.width > MAX_WIDTH {
            return Err(WidenerError::InvalidWidth);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_TRIM_DB
            || self.output_trim_db > MAX_TRIM_DB
        {
            return Err(WidenerError::InvalidTrimDb);
        }
        if !self.correlation_guard_threshold.is_finite()
            || self.correlation_guard_threshold < -1.0
            || self.correlation_guard_threshold > 1.0
        {
            return Err(WidenerError::InvalidCorrelationThreshold);
        }
        if !self.decorrelation_amount.is_finite()
            || self.decorrelation_amount < 0.0
            || self.decorrelation_amount > 1.0
        {
            return Err(WidenerError::InvalidDecorrelationAmount);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(WidenerError::InvalidMix);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WidenerTelemetry {
    pub correlation: f64,
    pub mono_folddown_loss_db: f64,
    pub comb_risk_index: f64,
    pub effective_width: f64,
    pub effective_haas_mix: f64,
    pub low_band_mono_energy: f64,
    pub high_band_side_energy: f64,
    pub processed_frames: u64,
    pub non_finite_sanitized_count: u64,
    pub guard_active: bool,
}

impl Default for WidenerTelemetry {
    fn default() -> Self {
        Self {
            correlation: 1.0,
            mono_folddown_loss_db: 0.0,
            comb_risk_index: 0.0,
            effective_width: 1.0,
            effective_haas_mix: 1.0,
            low_band_mono_energy: 0.0,
            high_band_side_energy: 0.0,
            processed_frames: 0,
            non_finite_sanitized_count: 0,
            guard_active: false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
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

    fn butterworth_lp(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let omega = TWO_PI * cutoff_hz / sample_rate_hz;
        let sn = sin_f64(omega);
        let cs = cos_f64(omega);
        let alpha = sn / SQRT2;
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b1 = (1.0 - cs) * inv_a0;
        Self {
            b0: 0.5 * b1,
            b1,
            b2: 0.5 * b1,
            a1: -2.0 * cs * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn butterworth_hp(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let omega = TWO_PI * cutoff_hz / sample_rate_hz;
        let sn = sin_f64(omega);
        let cs = cos_f64(omega);
        let alpha = sn / SQRT2;
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b0 = 0.5 * (1.0 + cs) * inv_a0;
        Self {
            b0,
            b1: -2.0 * b0,
            b2: b0,
            a1: -2.0 * cs * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn set_coeffs(&mut self, other: Self) {
        self.b0 = other.b0;
        self.b1 = other.b1;
        self.b2 = other.b2;
        self.a1 = other.a1;
        self.a2 = other.a2;
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

#[derive(Clone, Copy, Debug)]
struct Lr4Crossover {
    lp1: Biquad,
    lp2: Biquad,
    hp1: Biquad,
    hp2: Biquad,
}

impl Lr4Crossover {
    fn new(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let lp = Biquad::butterworth_lp(sample_rate_hz, cutoff_hz);
        let hp = Biquad::butterworth_hp(sample_rate_hz, cutoff_hz);
        Self {
            lp1: lp,
            lp2: lp,
            hp1: hp,
            hp2: hp,
        }
    }

    fn update(&mut self, sample_rate_hz: f64, cutoff_hz: f64) {
        let lp = Biquad::butterworth_lp(sample_rate_hz, cutoff_hz);
        let hp = Biquad::butterworth_hp(sample_rate_hz, cutoff_hz);
        self.lp1.set_coeffs(lp);
        self.lp2.set_coeffs(lp);
        self.hp1.set_coeffs(hp);
        self.hp2.set_coeffs(hp);
    }

    fn reset(&mut self) {
        self.lp1.reset();
        self.lp2.reset();
        self.hp1.reset();
        self.hp2.reset();
    }

    fn split(&mut self, x: f64) -> (f64, f64) {
        let low = self.lp2.process(self.lp1.process(x));
        let high = self.hp2.process(self.hp1.process(x));
        (low, high)
    }
}

#[derive(Clone, Debug)]
struct HaasDelayLine {
    buffer: [f64; DELAY_BUFFER_LEN],
    write_idx: usize,
}

impl HaasDelayLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; DELAY_BUFFER_LEN],
            write_idx: 0,
        }
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_idx = 0;
    }

    fn push_and_read(&mut self, input: f64, delay_samples: f64) -> f64 {
        self.buffer[self.write_idx] = input;
        let max_delay = (DELAY_BUFFER_LEN - 4) as f64;
        let clamped_delay = clamp_f64(delay_samples, 0.0, max_delay);
        let int_delay = clamped_delay as usize;
        let frac = clamped_delay - int_delay as f64;
        let i0 = (self.write_idx + DELAY_BUFFER_LEN - int_delay) & DELAY_BUFFER_MASK;
        let i1 = (i0 + DELAY_BUFFER_LEN - 1) & DELAY_BUFFER_MASK;
        let im1 = (i0 + 1) & DELAY_BUFFER_MASK;
        let i2 = (i1 + DELAY_BUFFER_LEN - 1) & DELAY_BUFFER_MASK;

        let ym1 = self.buffer[im1];
        let y0 = self.buffer[i0];
        let y1 = self.buffer[i1];
        let y2 = self.buffer[i2];

        let c0 = y0;
        let c1 = 0.5 * (y1 - ym1);
        let c2 = ym1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
        let c3 = 0.5 * (y2 - ym1) + 1.5 * (y0 - y1);
        let out = ((c3 * frac + c2) * frac + c1) * frac + c0;

        self.write_idx = (self.write_idx + 1) & DELAY_BUFFER_MASK;
        out
    }
}

#[derive(Clone, Debug)]
struct AllPassStage {
    buffer: [f64; AP_MAX_LEN],
    delay: usize,
    idx: usize,
}

impl AllPassStage {
    fn new(delay: usize) -> Self {
        let safe_delay = if delay == 0 {
            1
        } else if delay >= AP_MAX_LEN {
            AP_MAX_LEN - 1
        } else {
            delay
        };
        Self {
            buffer: [0.0; AP_MAX_LEN],
            delay: safe_delay,
            idx: 0,
        }
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.idx = 0;
    }

    fn process(&mut self, input: f64, coeff: f64) -> f64 {
        let delayed = self.buffer[self.idx];
        let v = input - coeff * delayed;
        let out = delayed + coeff * v;
        self.buffer[self.idx] = v;
        self.idx += 1;
        if self.idx >= self.delay {
            self.idx = 0;
        }
        out
    }
}

#[derive(Clone, Debug)]
struct DecorrelatorBank {
    stages: [AllPassStage; AP_STAGES],
}

impl DecorrelatorBank {
    fn new(delays: [usize; AP_STAGES]) -> Self {
        Self {
            stages: [
                AllPassStage::new(delays[0]),
                AllPassStage::new(delays[1]),
                AllPassStage::new(delays[2]),
                AllPassStage::new(delays[3]),
            ],
        }
    }

    fn reset(&mut self) {
        for stage in &mut self.stages {
            stage.reset();
        }
    }

    fn process(&mut self, input: f64, amount: f64) -> f64 {
        if amount <= 0.0 {
            return input;
        }
        let coeff = 0.58 * clamp_f64(amount, 0.0, 1.0);
        let mut s = input;
        for stage in &mut self.stages {
            s = stage.process(s, coeff);
        }
        input * (1.0 - amount) + s * amount
    }
}

#[derive(Clone, Debug)]
pub struct CombSafeHaasWidener {
    config: WidenerConfig,
    xover_left: Lr4Crossover,
    xover_right: Lr4Crossover,
    delay_left: HaasDelayLine,
    delay_right: HaasDelayLine,
    decorr_left: DecorrelatorBank,
    decorr_right: DecorrelatorBank,
    corr_ll: f64,
    corr_rr: f64,
    corr_lr: f64,
    mono_rms_sq: f64,
    stereo_rms_sq: f64,
    low_mono_rms_sq: f64,
    high_side_rms_sq: f64,
    smooth_haas_mix: f64,
    smooth_width: f64,
    smooth_delay_samples: f64,
    smooth_trim_gain: f64,
    stat_coeff: f64,
    param_coeff: f64,
    telemetry: WidenerTelemetry,
}

impl CombSafeHaasWidener {
    pub fn new(config: WidenerConfig) -> Result<Self, WidenerError> {
        config.validate()?;
        let stat_coeff = exp_f64(-1.0 / (0.050 * config.sample_rate_hz));
        let param_coeff = exp_f64(-1.0 / (0.012 * config.sample_rate_hz));
        let initial_delay_samples = config.haas_delay_ms * 0.001 * config.sample_rate_hz;
        let initial_trim_gain = db_to_linear(config.output_trim_db);
        let mut telemetry = WidenerTelemetry::default();
        telemetry.effective_width = config.width;
        telemetry.effective_haas_mix = 1.0;

        let mut xover_left = Lr4Crossover::new(config.sample_rate_hz, config.mono_low_crossover_hz);
        let mut xover_right =
            Lr4Crossover::new(config.sample_rate_hz, config.mono_low_crossover_hz);
        let _ = Biquad::identity();
        xover_left.reset();
        xover_right.reset();

        Ok(Self {
            config,
            xover_left,
            xover_right,
            delay_left: HaasDelayLine::new(),
            delay_right: HaasDelayLine::new(),
            decorr_left: DecorrelatorBank::new(AP_DELAYS_LEFT),
            decorr_right: DecorrelatorBank::new(AP_DELAYS_RIGHT),
            corr_ll: 0.0,
            corr_rr: 0.0,
            corr_lr: 0.0,
            mono_rms_sq: 0.0,
            stereo_rms_sq: 0.0,
            low_mono_rms_sq: 0.0,
            high_side_rms_sq: 0.0,
            smooth_haas_mix: 1.0,
            smooth_width: config.width,
            smooth_delay_samples: initial_delay_samples,
            smooth_trim_gain: initial_trim_gain,
            stat_coeff,
            param_coeff,
            telemetry,
        })
    }

    pub fn config(&self) -> WidenerConfig {
        self.config
    }

    pub fn telemetry(&self) -> WidenerTelemetry {
        self.telemetry
    }

    pub fn set_config(&mut self, config: WidenerConfig) -> Result<(), WidenerError> {
        config.validate()?;
        let rate_changed = abs_f64(config.sample_rate_hz - self.config.sample_rate_hz) > 1.0e-6;
        let xover_changed =
            abs_f64(config.mono_low_crossover_hz - self.config.mono_low_crossover_hz) > 1.0e-6;
        self.config = config;
        if rate_changed || xover_changed {
            self.xover_left
                .update(config.sample_rate_hz, config.mono_low_crossover_hz);
            self.xover_right
                .update(config.sample_rate_hz, config.mono_low_crossover_hz);
        }
        if rate_changed {
            self.stat_coeff = exp_f64(-1.0 / (0.050 * config.sample_rate_hz));
            self.param_coeff = exp_f64(-1.0 / (0.012 * config.sample_rate_hz));
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.xover_left.reset();
        self.xover_right.reset();
        self.delay_left.reset();
        self.delay_right.reset();
        self.decorr_left.reset();
        self.decorr_right.reset();
        self.corr_ll = 0.0;
        self.corr_rr = 0.0;
        self.corr_lr = 0.0;
        self.mono_rms_sq = 0.0;
        self.stereo_rms_sq = 0.0;
        self.low_mono_rms_sq = 0.0;
        self.high_side_rms_sq = 0.0;
        self.smooth_haas_mix = 1.0;
        self.smooth_width = self.config.width;
        self.smooth_delay_samples = self.config.haas_delay_ms * 0.001 * self.config.sample_rate_hz;
        self.smooth_trim_gain = db_to_linear(self.config.output_trim_db);
        let mut t = WidenerTelemetry::default();
        t.effective_width = self.config.width;
        t.effective_haas_mix = 1.0;
        self.telemetry = t;
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        let (dry_l, bad_l) = sanitize_sample(left);
        let (dry_r, bad_r) = sanitize_sample(right);
        if bad_l {
            self.telemetry.non_finite_sanitized_count += 1;
        }
        if bad_r {
            self.telemetry.non_finite_sanitized_count += 1;
        }

        let target_delay = self.config.haas_delay_ms * 0.001 * self.config.sample_rate_hz;
        self.smooth_delay_samples =
            self.param_coeff * self.smooth_delay_samples + (1.0 - self.param_coeff) * target_delay;

        let target_trim = db_to_linear(self.config.output_trim_db);
        self.smooth_trim_gain =
            self.param_coeff * self.smooth_trim_gain + (1.0 - self.param_coeff) * target_trim;

        let (low_l, high_l, low_r, high_r) = match self.config.comb_safe_mode {
            CombSafeMode::MonoLowPreserve | CombSafeMode::FullSafe => {
                let (ll, hl) = self.xover_left.split(dry_l);
                let (lr, hr) = self.xover_right.split(dry_r);
                (ll, hl, lr, hr)
            }
            CombSafeMode::Off | CombSafeMode::AdaptiveDecorrelate => (0.0, dry_l, 0.0, dry_r),
        };

        let low_mono = 0.5 * (low_l + low_r);

        let (haas_in_l, haas_in_r) = (high_l, high_r);
        let (delayed_l, delayed_r) = match self.config.delayed_side {
            HaasDelayedSide::Left => (
                self.delay_left
                    .push_and_read(haas_in_l, self.smooth_delay_samples),
                self.delay_right.push_and_read(haas_in_r, 0.0),
            ),
            HaasDelayedSide::Right => (
                self.delay_left.push_and_read(haas_in_l, 0.0),
                self.delay_right
                    .push_and_read(haas_in_r, self.smooth_delay_samples),
            ),
        };

        let (proc_l, proc_r) = match self.config.comb_safe_mode {
            CombSafeMode::AdaptiveDecorrelate | CombSafeMode::FullSafe => (
                self.decorr_left
                    .process(delayed_l, self.config.decorrelation_amount),
                self.decorr_right
                    .process(delayed_r, self.config.decorrelation_amount),
            ),
            CombSafeMode::Off | CombSafeMode::MonoLowPreserve => (delayed_l, delayed_r),
        };

        let guard_enabled = matches!(
            self.config.comb_safe_mode,
            CombSafeMode::AdaptiveDecorrelate | CombSafeMode::FullSafe
        );

        let corr_now = self.current_correlation();
        let (target_haas_mix, target_width, guard_active) =
            if guard_enabled && corr_now < self.config.correlation_guard_threshold {
                let deficit = clamp_f64(
                    (self.config.correlation_guard_threshold - corr_now) * 0.75,
                    0.0,
                    1.0,
                );
                let mix_factor = 1.0 - 0.85 * deficit;
                let safe_width = self.config.width * (1.0 - deficit) + 1.0 * deficit;
                (mix_factor, safe_width, true)
            } else {
                (1.0, self.config.width, false)
            };

        self.smooth_haas_mix =
            self.param_coeff * self.smooth_haas_mix + (1.0 - self.param_coeff) * target_haas_mix;
        self.smooth_width =
            self.param_coeff * self.smooth_width + (1.0 - self.param_coeff) * target_width;

        let blended_l = high_l * (1.0 - self.smooth_haas_mix) + proc_l * self.smooth_haas_mix;
        let blended_r = high_r * (1.0 - self.smooth_haas_mix) + proc_r * self.smooth_haas_mix;

        let mid = 0.5 * (blended_l + blended_r);
        let side = 0.5 * (blended_l - blended_r) * self.smooth_width;

        let wet_high_l = mid + side;
        let wet_high_r = mid - side;

        let wet_l = (low_mono + wet_high_l) * self.smooth_trim_gain;
        let wet_r = (low_mono + wet_high_r) * self.smooth_trim_gain;

        let out_l = clamp_f64(
            dry_l * (1.0 - self.config.mix) + wet_l * self.config.mix,
            -4.0,
            4.0,
        );
        let out_r = clamp_f64(
            dry_r * (1.0 - self.config.mix) + wet_r * self.config.mix,
            -4.0,
            4.0,
        );

        let sc = self.stat_coeff;
        let one_minus_sc = 1.0 - sc;
        self.corr_ll = sc * self.corr_ll + one_minus_sc * (out_l * out_l);
        self.corr_rr = sc * self.corr_rr + one_minus_sc * (out_r * out_r);
        self.corr_lr = sc * self.corr_lr + one_minus_sc * (out_l * out_r);

        let mono_sum = 0.5 * (out_l + out_r);
        let stereo_pow = 0.5 * (out_l * out_l + out_r * out_r);
        self.mono_rms_sq = sc * self.mono_rms_sq + one_minus_sc * (mono_sum * mono_sum);
        self.stereo_rms_sq = sc * self.stereo_rms_sq + one_minus_sc * stereo_pow;
        self.low_mono_rms_sq = sc * self.low_mono_rms_sq + one_minus_sc * (low_mono * low_mono);
        self.high_side_rms_sq = sc * self.high_side_rms_sq + one_minus_sc * (side * side);

        let updated_corr = self.current_correlation();
        let folddown_loss_db = if self.stereo_rms_sq > EPS {
            let ratio = clamp_f64(self.mono_rms_sq / self.stereo_rms_sq, 1.0e-12, 1.0);
            let db = -10.0 * log10_f64(ratio);
            if db < 0.0 { 0.0 } else { db }
        } else {
            0.0
        };
        let risk = clamp_f64(0.5 * (1.0 - updated_corr) * self.smooth_haas_mix, 0.0, 1.0);

        self.telemetry.correlation = updated_corr;
        self.telemetry.mono_folddown_loss_db = folddown_loss_db;
        self.telemetry.comb_risk_index = risk;
        self.telemetry.effective_width = self.smooth_width;
        self.telemetry.effective_haas_mix = self.smooth_haas_mix;
        self.telemetry.low_band_mono_energy = sqrt_f64(self.low_mono_rms_sq);
        self.telemetry.high_band_side_energy = sqrt_f64(self.high_side_rms_sq);
        self.telemetry.processed_frames += 1;
        self.telemetry.guard_active = guard_active;

        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<WidenerTelemetry, WidenerError> {
        if left.len() != right.len() {
            return Err(WidenerError::ChannelLengthMismatch);
        }
        let len = left.len();
        let mut i = 0usize;
        while i < len {
            let (ol, or) = self.process_frame(left[i], right[i]);
            left[i] = ol;
            right[i] = or;
            i += 1;
        }
        Ok(self.telemetry)
    }

    pub fn estimate_mono_cancellation_db(delay_ms: f64, freq_hz: f64) -> f64 {
        if !delay_ms.is_finite() || !freq_hz.is_finite() || delay_ms < 0.0 || freq_hz <= 0.0 {
            return 0.0;
        }
        let delay_s = delay_ms * 0.001;
        let phase = PI * freq_hz * delay_s;
        let mag = abs_f64(cos_f64(phase));
        if mag < 1.0e-6 {
            return -SILENCE_FLOOR_DB;
        }
        let db = -20.0 * log10_f64(mag);
        if db < 0.0 { 0.0 } else { db }
    }

    fn current_correlation(&self) -> f64 {
        let denom = sqrt_f64(self.corr_ll * self.corr_rr);
        if denom <= EPS {
            return 1.0;
        }
        clamp_f64(self.corr_lr / denom, -1.0, 1.0)
    }
}

fn sanitize_sample(x: f64) -> (f64, bool) {
    if x.is_finite() {
        (x, false)
    } else {
        (0.0, true)
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut g = if x > 1.0 { x * 0.5 } else { 1.0 };
    let mut i = 0;
    while i < 16 {
        g = 0.5 * (g + x / g);
        i += 1;
    }
    g
}

fn sin_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let mut r = x - TWO_PI * floor_f64((x + PI) / TWO_PI);
    let mut sign = 1.0;
    if r > HALF_PI {
        r = PI - r;
    } else if r < -HALF_PI {
        r = -PI - r;
    }
    if r < 0.0 {
        r = -r;
        sign = -1.0;
    }
    let r2 = r * r;
    let term = r
        * (1.0
            + r2 * (-1.0 / 6.0
                + r2 * (1.0 / 120.0
                    + r2 * (-1.0 / 5_040.0 + r2 * (1.0 / 362_880.0 - r2 / 39_916_800.0)))));
    sign * term
}

fn cos_f64(x: f64) -> f64 {
    sin_f64(x + HALF_PI)
}

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    if (i as f64) > x {
        (i - 1) as f64
    } else {
        i as f64
    }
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
    let k = floor_f64(x / LN2 + 0.5);
    let r = x - k * LN2;
    let mut sum = 1.0;
    let mut term = 1.0;
    let mut n = 1;
    while n <= 16 {
        term *= r / n as f64;
        sum += term;
        n += 1;
    }
    let ki = k as i32;
    if ki >= 0 {
        let mut p = 1.0;
        let mut i = 0;
        while i < ki {
            p *= 2.0;
            i += 1;
        }
        sum * p
    } else {
        let mut p = 1.0;
        let mut i = 0;
        while i < -ki {
            p *= 2.0;
            i += 1;
        }
        sum / p
    }
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -700.0;
    }
    let mut m = x;
    let mut k = 0i32;
    while m > 2.0 {
        m *= 0.5;
        k += 1;
    }
    while m < 0.5 {
        m *= 2.0;
        k -= 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut sum = 0.0;
    let mut yp = y;
    let mut n = 1;
    while n <= 15 {
        sum += yp / n as f64;
        yp *= y2;
        n += 2;
    }
    2.0 * sum + k as f64 * LN2
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN10
}

fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * (LN10 / 20.0))
}

#[cfg(test)]
mod tests;
