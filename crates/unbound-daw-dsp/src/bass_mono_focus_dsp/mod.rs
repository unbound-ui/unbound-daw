use core::error::Error;
use core::fmt;

#[cfg(test)]
mod tests;

const MIN_SAMPLE_RATE_HZ: f64 = 24_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 192_000.0;
const MIN_CROSSOVER_HZ: f64 = 40.0;
const MAX_CROSSOVER_HZ: f64 = 300.0;
const MIN_THRESHOLD_DB: f64 = -48.0;
const MAX_THRESHOLD_DB: f64 = 0.0;
const MIN_ATTACK_MS: f64 = 0.5;
const MAX_ATTACK_MS: f64 = 100.0;
const MIN_RELEASE_MS: f64 = 5.0;
const MAX_RELEASE_MS: f64 = 500.0;
const MIN_LOW_GAIN_DB: f64 = -12.0;
const MAX_LOW_GAIN_DB: f64 = 12.0;
const MIN_HIGH_WIDTH: f64 = 0.0;
const MAX_HIGH_WIDTH: f64 = 2.0;
const DEFAULT_CROSSOVER_HZ: f64 = 120.0;
const DEFAULT_MONO_AMOUNT: f64 = 0.85;
const DEFAULT_DYNAMIC_DEPTH: f64 = 0.35;
const DEFAULT_THRESHOLD_DB: f64 = -24.0;
const DEFAULT_TRANSIENT_PRESERVE: f64 = 0.45;
const DEFAULT_ATTACK_MS: f64 = 4.0;
const DEFAULT_RELEASE_MS: f64 = 85.0;
const DEFAULT_LOW_GAIN_DB: f64 = 0.0;
const DEFAULT_HIGH_WIDTH: f64 = 1.0;
const DENORMAL_FLOOR: f64 = 1.0e-18;
const SILENCE_FLOOR: f64 = 1.0e-9;
const SILENCE_DB: f64 = -180.0;
const SAFETY_CEILING: f64 = 4.0;
const PI: f64 = core::f64::consts::PI;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const INV_SQRT_2: f64 = core::f64::consts::FRAC_1_SQRT_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BassMonoFocusError {
    InvalidSampleRate,
    InvalidCrossoverFrequency,
    InvalidMonoAmount,
    InvalidDynamicDepth,
    InvalidSideThreshold,
    InvalidTransientPreserve,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidEnvelopeOrder,
    InvalidLowGainDb,
    InvalidHighWidth,
    BufferLengthMismatch,
}

impl BassMonoFocusError {
    #[must_use]
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须是有限值且位于 24000 至 192000 赫兹之间",
            Self::InvalidCrossoverFrequency => {
                "分频点必须是有限值且位于 40 至 300 赫兹之间，并低于奈奎斯特频率的四分之一"
            }
            Self::InvalidMonoAmount => "低频单声道收敛强度必须是有限值且位于 0.0 至 1.0 之间",
            Self::InvalidDynamicDepth => "动态聚焦深度必须是有限值且位于 0.0 至 1.0 之间",
            Self::InvalidSideThreshold => "侧声道触发阈值必须是有限值且位于 -48.0 至 0.0 分贝之间",
            Self::InvalidTransientPreserve => "瞬态保护强度必须是有限值且位于 0.0 至 1.0 之间",
            Self::InvalidAttackMs => "包络启动时间必须是有限值且位于 0.5 至 100.0 毫秒之间",
            Self::InvalidReleaseMs => "包络释放时间必须是有限值且位于 5.0 至 500.0 毫秒之间",
            Self::InvalidEnvelopeOrder => "包络释放时间必须大于或等于包络启动时间",
            Self::InvalidLowGainDb => "低频增益补偿必须是有限值且位于 -12.0 至 12.0 分贝之间",
            Self::InvalidHighWidth => "高频立体声宽度必须是有限值且位于 0.0 至 2.0 之间",
            Self::BufferLengthMismatch => "左右声道输入缓冲区长度不一致",
        }
    }
}

impl fmt::Display for BassMonoFocusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for BassMonoFocusError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BassMonoFocusConfig {
    pub sample_rate_hz: f64,
    pub crossover_hz: f64,
    pub mono_amount: f64,
    pub dynamic_focus_depth: f64,
    pub side_threshold_db: f64,
    pub transient_preserve: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub low_gain_db: f64,
    pub high_width: f64,
}

impl BassMonoFocusConfig {
    pub fn mastering_preset(sample_rate_hz: f64) -> Result<Self, BassMonoFocusError> {
        let config = Self {
            sample_rate_hz,
            crossover_hz: DEFAULT_CROSSOVER_HZ,
            mono_amount: DEFAULT_MONO_AMOUNT,
            dynamic_focus_depth: DEFAULT_DYNAMIC_DEPTH,
            side_threshold_db: DEFAULT_THRESHOLD_DB,
            transient_preserve: DEFAULT_TRANSIENT_PRESERVE,
            attack_ms: DEFAULT_ATTACK_MS,
            release_ms: DEFAULT_RELEASE_MS,
            low_gain_db: DEFAULT_LOW_GAIN_DB,
            high_width: DEFAULT_HIGH_WIDTH,
        };
        validate_config(config)?;
        Ok(config)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BassMonoFocusTelemetry {
    pub low_mid_rms: f64,
    pub low_side_rms: f64,
    pub transient_activity: f64,
    pub effective_mono_amount: f64,
    pub side_attenuation_db: f64,
    pub low_correlation: f64,
    pub clipped_samples: u64,
    pub processed_frames: u64,
}

#[derive(Debug, Clone, Copy)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn lowpass(sample_rate_hz: f64, cutoff_hz: f64, q: f64) -> Self {
        let w0 = 2.0 * PI * cutoff_hz / sample_rate_hz;
        let (sin_w0, cos_w0) = sin_cos_core(w0);
        let alpha = sin_w0 / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_minus_cos = 1.0 - cos_w0;
        Self {
            b0: (0.5 * one_minus_cos) * inv_a0,
            b1: one_minus_cos * inv_a0,
            b2: (0.5 * one_minus_cos) * inv_a0,
            a1: (-2.0 * cos_w0) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn highpass(sample_rate_hz: f64, cutoff_hz: f64, q: f64) -> Self {
        let w0 = 2.0 * PI * cutoff_hz / sample_rate_hz;
        let (sin_w0, cos_w0) = sin_cos_core(w0);
        let alpha = sin_w0 / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_plus_cos = 1.0 + cos_w0;
        Self {
            b0: (0.5 * one_plus_cos) * inv_a0,
            b1: (-one_plus_cos) * inv_a0,
            b2: (0.5 * one_plus_cos) * inv_a0,
            a1: (-2.0 * cos_w0) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn tick(&mut self, coeffs: BiquadCoeffs, input: f64) -> f64 {
        let output = coeffs.b0 * input + self.z1;
        let next_z1 = coeffs.b1 * input - coeffs.a1 * output + self.z2;
        let next_z2 = coeffs.b2 * input - coeffs.a2 * output;
        self.z1 = flush_denormal(next_z1);
        self.z2 = flush_denormal(next_z2);
        flush_denormal(output)
    }
}

#[derive(Debug, Clone, Copy)]
struct Lr4Band {
    coeffs: BiquadCoeffs,
    stage1_l: BiquadState,
    stage2_l: BiquadState,
    stage1_r: BiquadState,
    stage2_r: BiquadState,
}

impl Lr4Band {
    fn new(coeffs: BiquadCoeffs) -> Self {
        Self {
            coeffs,
            stage1_l: BiquadState::default(),
            stage2_l: BiquadState::default(),
            stage1_r: BiquadState::default(),
            stage2_r: BiquadState::default(),
        }
    }

    fn update_coeffs(&mut self, coeffs: BiquadCoeffs) {
        self.coeffs = coeffs;
    }

    fn reset(&mut self) {
        self.stage1_l.reset();
        self.stage2_l.reset();
        self.stage1_r.reset();
        self.stage2_r.reset();
    }

    fn process_stereo(&mut self, left: f64, right: f64) -> (f64, f64) {
        let l1 = self.stage1_l.tick(self.coeffs, left);
        let l2 = self.stage2_l.tick(self.coeffs, l1);
        let r1 = self.stage1_r.tick(self.coeffs, right);
        let r2 = self.stage2_r.tick(self.coeffs, r1);
        (l2, r2)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct BassMonoFocusProcessor {
    config: BassMonoFocusConfig,
    low_band: Lr4Band,
    high_band: Lr4Band,
    attack_coeff: f64,
    release_coeff: f64,
    fast_env_coeff: f64,
    slow_env_coeff: f64,
    meter_coeff: f64,
    low_gain_lin: f64,
    side_env: f64,
    fast_low_env: f64,
    slow_low_env: f64,
    mono_smooth: f64,
    mid_sq_acc: f64,
    side_sq_acc: f64,
    lr_dot_acc: f64,
    l_sq_acc: f64,
    r_sq_acc: f64,
    transient_activity: f64,
    clipped_samples: u64,
    processed_frames: u64,
}

impl BassMonoFocusProcessor {
    pub fn try_new(config: BassMonoFocusConfig) -> Result<Self, BassMonoFocusError> {
        validate_config(config)?;
        let lp_coeffs =
            BiquadCoeffs::lowpass(config.sample_rate_hz, config.crossover_hz, INV_SQRT_2);
        let hp_coeffs =
            BiquadCoeffs::highpass(config.sample_rate_hz, config.crossover_hz, INV_SQRT_2);
        let (attack_coeff, release_coeff, fast_env_coeff, slow_env_coeff, meter_coeff) =
            compute_time_coeffs(config);
        Ok(Self {
            config,
            low_band: Lr4Band::new(lp_coeffs),
            high_band: Lr4Band::new(hp_coeffs),
            attack_coeff,
            release_coeff,
            fast_env_coeff,
            slow_env_coeff,
            meter_coeff,
            low_gain_lin: db_to_linear(config.low_gain_db),
            side_env: 0.0,
            fast_low_env: 0.0,
            slow_low_env: 0.0,
            mono_smooth: config.mono_amount,
            mid_sq_acc: 0.0,
            side_sq_acc: 0.0,
            lr_dot_acc: 0.0,
            l_sq_acc: 0.0,
            r_sq_acc: 0.0,
            transient_activity: 0.0,
            clipped_samples: 0,
            processed_frames: 0,
        })
    }

    pub fn update_config(&mut self, config: BassMonoFocusConfig) -> Result<(), BassMonoFocusError> {
        validate_config(config)?;
        self.config = config;
        self.low_band.update_coeffs(BiquadCoeffs::lowpass(
            config.sample_rate_hz,
            config.crossover_hz,
            INV_SQRT_2,
        ));
        self.high_band.update_coeffs(BiquadCoeffs::highpass(
            config.sample_rate_hz,
            config.crossover_hz,
            INV_SQRT_2,
        ));
        let (attack_coeff, release_coeff, fast_env_coeff, slow_env_coeff, meter_coeff) =
            compute_time_coeffs(config);
        self.attack_coeff = attack_coeff;
        self.release_coeff = release_coeff;
        self.fast_env_coeff = fast_env_coeff;
        self.slow_env_coeff = slow_env_coeff;
        self.meter_coeff = meter_coeff;
        self.low_gain_lin = db_to_linear(config.low_gain_db);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.low_band.reset();
        self.high_band.reset();
        self.side_env = 0.0;
        self.fast_low_env = 0.0;
        self.slow_low_env = 0.0;
        self.mono_smooth = self.config.mono_amount;
        self.mid_sq_acc = 0.0;
        self.side_sq_acc = 0.0;
        self.lr_dot_acc = 0.0;
        self.l_sq_acc = 0.0;
        self.r_sq_acc = 0.0;
        self.transient_activity = 0.0;
        self.clipped_samples = 0;
        self.processed_frames = 0;
    }

    #[must_use]
    pub fn config(&self) -> BassMonoFocusConfig {
        self.config
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        let in_l = sanitize_sample(left);
        let in_r = sanitize_sample(right);

        let (low_l, low_r) = self.low_band.process_stereo(in_l, in_r);
        let (high_l, high_r) = self.high_band.process_stereo(in_l, in_r);

        let low_mid = 0.5 * (low_l + low_r);
        let low_side = 0.5 * (low_l - low_r);

        let side_abs = abs_f64(low_side);
        let side_step = if side_abs > self.side_env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.side_env = flush_denormal(self.side_env + side_step * (side_abs - self.side_env));

        let low_energy = abs_f64(low_mid) + side_abs;
        let fast_step = if low_energy > self.fast_low_env {
            self.fast_env_coeff
        } else {
            self.attack_coeff
        };
        let slow_step = if low_energy > self.slow_low_env {
            self.release_coeff * 0.65
        } else {
            self.slow_env_coeff
        };
        self.fast_low_env =
            flush_denormal(self.fast_low_env + fast_step * (low_energy - self.fast_low_env));
        self.slow_low_env =
            flush_denormal(self.slow_low_env + slow_step * (low_energy - self.slow_low_env));

        let transient = if self.fast_low_env > SILENCE_FLOOR {
            clamp_f64(
                (self.fast_low_env - self.slow_low_env) / (self.fast_low_env + SILENCE_FLOOR),
                0.0,
                1.0,
            )
        } else {
            0.0
        };
        self.transient_activity = flush_denormal(transient);

        let side_db = linear_to_db(self.side_env);
        let threshold_span = max_f64(1.0, -self.config.side_threshold_db);
        let over_ratio = clamp_f64(
            (side_db - self.config.side_threshold_db) / threshold_span,
            0.0,
            1.0,
        );
        let dynamic_boost =
            self.config.dynamic_focus_depth * over_ratio * (1.0 - self.config.mono_amount);
        let transient_relax = self.config.transient_preserve * self.transient_activity * 0.35;
        let target_mono = clamp_f64(
            self.config.mono_amount + dynamic_boost - transient_relax,
            0.0,
            1.0,
        );
        let mono_step = if target_mono > self.mono_smooth {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.mono_smooth =
            flush_denormal(self.mono_smooth + mono_step * (target_mono - self.mono_smooth));

        let side_gain = 1.0 - self.mono_smooth;
        let focused_side = low_side * side_gain;
        let focused_low_l = (low_mid + focused_side) * self.low_gain_lin;
        let focused_low_r = (low_mid - focused_side) * self.low_gain_lin;

        let high_mid = 0.5 * (high_l + high_r);
        let high_side = 0.5 * (high_l - high_r) * self.config.high_width;
        let out_high_l = high_mid + high_side;
        let out_high_r = high_mid - high_side;

        let (out_l, clipped_l) = limit_safety(focused_low_l + out_high_l);
        let (out_r, clipped_r) = limit_safety(focused_low_r + out_high_r);
        self.clipped_samples = self
            .clipped_samples
            .saturating_add(u64::from(clipped_l) + u64::from(clipped_r));
        self.processed_frames = self.processed_frames.saturating_add(1);

        let m = self.meter_coeff;
        self.mid_sq_acc =
            flush_denormal(self.mid_sq_acc + m * (low_mid * low_mid - self.mid_sq_acc));
        self.side_sq_acc =
            flush_denormal(self.side_sq_acc + m * (focused_side * focused_side - self.side_sq_acc));
        self.lr_dot_acc =
            flush_denormal(self.lr_dot_acc + m * (focused_low_l * focused_low_r - self.lr_dot_acc));
        self.l_sq_acc =
            flush_denormal(self.l_sq_acc + m * (focused_low_l * focused_low_l - self.l_sq_acc));
        self.r_sq_acc =
            flush_denormal(self.r_sq_acc + m * (focused_low_r * focused_low_r - self.r_sq_acc));

        (out_l, out_r)
    }

    pub fn process_block_in_place(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<BassMonoFocusTelemetry, BassMonoFocusError> {
        if left.len() != right.len() {
            return Err(BassMonoFocusError::BufferLengthMismatch);
        }
        let mut index = 0usize;
        while index < left.len() {
            let (out_l, out_r) = self.process_frame(left[index], right[index]);
            left[index] = out_l;
            right[index] = out_r;
            index += 1;
        }
        Ok(self.telemetry())
    }

    #[must_use]
    pub fn telemetry(&self) -> BassMonoFocusTelemetry {
        let low_mid_rms = sqrt_core(max_f64(0.0, self.mid_sq_acc));
        let low_side_rms = sqrt_core(max_f64(0.0, self.side_sq_acc));
        let side_gain = max_f64(SILENCE_FLOOR, 1.0 - self.mono_smooth);
        let side_attenuation_db = linear_to_db(side_gain);
        let denom = sqrt_core(max_f64(0.0, self.l_sq_acc * self.r_sq_acc));
        let low_correlation = if denom > SILENCE_FLOOR {
            clamp_f64(self.lr_dot_acc / denom, -1.0, 1.0)
        } else {
            1.0
        };
        BassMonoFocusTelemetry {
            low_mid_rms,
            low_side_rms,
            transient_activity: self.transient_activity,
            effective_mono_amount: self.mono_smooth,
            side_attenuation_db,
            low_correlation,
            clipped_samples: self.clipped_samples,
            processed_frames: self.processed_frames,
        }
    }
}

pub fn validate_config(config: BassMonoFocusConfig) -> Result<(), BassMonoFocusError> {
    if !in_finite_range(
        config.sample_rate_hz,
        MIN_SAMPLE_RATE_HZ,
        MAX_SAMPLE_RATE_HZ,
    ) {
        return Err(BassMonoFocusError::InvalidSampleRate);
    }
    let nyquist_quarter = config.sample_rate_hz * 0.25;
    if !in_finite_range(
        config.crossover_hz,
        MIN_CROSSOVER_HZ,
        min_f64(MAX_CROSSOVER_HZ, nyquist_quarter),
    ) {
        return Err(BassMonoFocusError::InvalidCrossoverFrequency);
    }
    if !in_finite_range(config.mono_amount, 0.0, 1.0) {
        return Err(BassMonoFocusError::InvalidMonoAmount);
    }
    if !in_finite_range(config.dynamic_focus_depth, 0.0, 1.0) {
        return Err(BassMonoFocusError::InvalidDynamicDepth);
    }
    if !in_finite_range(config.side_threshold_db, MIN_THRESHOLD_DB, MAX_THRESHOLD_DB) {
        return Err(BassMonoFocusError::InvalidSideThreshold);
    }
    if !in_finite_range(config.transient_preserve, 0.0, 1.0) {
        return Err(BassMonoFocusError::InvalidTransientPreserve);
    }
    if !in_finite_range(config.attack_ms, MIN_ATTACK_MS, MAX_ATTACK_MS) {
        return Err(BassMonoFocusError::InvalidAttackMs);
    }
    if !in_finite_range(config.release_ms, MIN_RELEASE_MS, MAX_RELEASE_MS) {
        return Err(BassMonoFocusError::InvalidReleaseMs);
    }
    if config.release_ms < config.attack_ms {
        return Err(BassMonoFocusError::InvalidEnvelopeOrder);
    }
    if !in_finite_range(config.low_gain_db, MIN_LOW_GAIN_DB, MAX_LOW_GAIN_DB) {
        return Err(BassMonoFocusError::InvalidLowGainDb);
    }
    if !in_finite_range(config.high_width, MIN_HIGH_WIDTH, MAX_HIGH_WIDTH) {
        return Err(BassMonoFocusError::InvalidHighWidth);
    }
    Ok(())
}

fn compute_time_coeffs(config: BassMonoFocusConfig) -> (f64, f64, f64, f64, f64) {
    let attack = ms_to_coeff(config.attack_ms, config.sample_rate_hz);
    let release = ms_to_coeff(config.release_ms, config.sample_rate_hz);
    let fast_env = ms_to_coeff(max_f64(0.35, config.attack_ms * 0.5), config.sample_rate_hz);
    let slow_env = ms_to_coeff(
        max_f64(20.0, config.release_ms * 1.4),
        config.sample_rate_hz,
    );
    let meter = ms_to_coeff(30.0, config.sample_rate_hz);
    (attack, release, fast_env, slow_env, meter)
}

fn ms_to_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    let samples = max_f64(1.0, time_ms * 0.001 * sample_rate_hz);
    clamp_f64(1.0 - exp_core(-1.0 / samples), 0.0, 1.0)
}

fn in_finite_range(value: f64, lo: f64, hi: f64) -> bool {
    value.is_finite() && value >= lo && value <= hi
}

fn sanitize_sample(value: f64) -> f64 {
    if value.is_finite() {
        flush_denormal(value)
    } else {
        0.0
    }
}

fn limit_safety(value: f64) -> (f64, bool) {
    if !value.is_finite() {
        return (0.0, true);
    }
    let clean = flush_denormal(value);
    if clean > SAFETY_CEILING {
        (SAFETY_CEILING, true)
    } else if clean < -SAFETY_CEILING {
        (-SAFETY_CEILING, true)
    } else {
        (clean, false)
    }
}

fn flush_denormal(value: f64) -> f64 {
    if abs_f64(value) < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn min_f64(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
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

fn db_to_linear(db: f64) -> f64 {
    exp_core((db / 20.0) * LN_10)
}

fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= SILENCE_FLOOR {
        SILENCE_DB
    } else {
        20.0 * (ln_core(linear) / LN_10)
    }
}

fn sqrt_core(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let approx_bits = (bits >> 1) + 0x1ff8_0000_0000_0000u64;
    let mut guess = f64::from_bits(approx_bits);
    let mut i = 0u32;
    while i < 8 {
        guess = 0.5 * (guess + x / guess);
        i += 1;
    }
    guess
}

fn exp_core(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    let clamped = clamp_f64(x, -700.0, 700.0);
    let k_float = (clamped / LN_2) + if clamped >= 0.0 { 0.5 } else { -0.5 };
    let k = k_float as i32;
    let r = clamped - (f64::from(k) * LN_2);
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1u32;
    while n <= 12 {
        term *= r / f64::from(n);
        sum += term;
        n += 1;
    }
    scale_pow2(sum, k)
}

fn scale_pow2(value: f64, exp: i32) -> f64 {
    let mut remaining = exp;
    let mut out = value;
    while remaining > 512 {
        out *= f64::from_bits(((512 + 1023) as u64) << 52);
        remaining -= 512;
    }
    while remaining < -512 {
        out *= f64::from_bits(((-512 + 1023) as u64) << 52);
        remaining += 512;
    }
    let biased = (remaining + 1023) as u64;
    out * f64::from_bits(biased << 52)
}

fn ln_core(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -1000.0;
    }
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i32;
    let mut exp = raw_exp - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffffu64) | (1023u64 << 52);
    let mut m = f64::from_bits(mant_bits);
    if m > 1.414_213_562_373_095_1 {
        m *= 0.5;
        exp += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut power = t;
    let mut sum = 0.0;
    let mut k = 1u32;
    while k <= 15 {
        sum += power / f64::from(k);
        power *= t2;
        k += 2;
    }
    2.0 * sum + f64::from(exp) * LN_2
}

fn sin_cos_core(angle: f64) -> (f64, f64) {
    let two_pi = 2.0 * PI;
    let turns_float = (angle / two_pi) + if angle >= 0.0 { 0.5 } else { -0.5 };
    let turns = turns_float as i32;
    let mut x = angle - f64::from(turns) * two_pi;
    let half_pi = 0.5 * PI;
    let mut cos_sign = 1.0;
    if x > half_pi {
        x = PI - x;
        cos_sign = -1.0;
    } else if x < -half_pi {
        x = -PI - x;
        cos_sign = -1.0;
    }
    let x2 = x * x;
    let mut sin_term = x;
    let mut sin_sum = x;
    let mut n = 1u32;
    while n <= 10 {
        let denom = f64::from((2 * n) * (2 * n + 1));
        sin_term *= -x2 / denom;
        sin_sum += sin_term;
        n += 1;
    }
    let mut cos_term = 1.0;
    let mut cos_sum = 1.0;
    let mut m = 1u32;
    while m <= 10 {
        let denom = f64::from((2 * m - 1) * (2 * m));
        cos_term *= -x2 / denom;
        cos_sum += cos_term;
        m += 1;
    }
    (sin_sum, cos_sum * cos_sign)
}
