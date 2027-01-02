#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::f64::consts::{LN_2, LN_10, PI};
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CROSSOVER_HZ: f64 = 100.0;
const MAX_CROSSOVER_RATIO: f64 = 0.45;
const MIN_DRIVE_DB: f64 = -24.0;
const MAX_DRIVE_DB: f64 = 36.0;
const MIN_OUTPUT_TRIM_DB: f64 = -24.0;
const MAX_OUTPUT_TRIM_DB: f64 = 24.0;
const MAX_BAND_LIMIT_RATIO: f64 = 0.48;
const BUTTERWORTH_Q_STAGE1: f64 = 0.541_196_100_146_197;
const BUTTERWORTH_Q_STAGE2: f64 = 1.306_562_964_876_376_5;
const LINKWITZ_RILEY_Q: f64 = 0.707_106_781_186_547_6;
const DC_BLOCK_HZ: f64 = 20.0;
const DENORMAL_FLOOR: f64 = 1.0e-18;
const LOG_FLOOR: f64 = 1.0e-12;
const ENERGY_SMOOTH_ALPHA: f64 = 0.01;
const MAX_CHEBYSHEV_ORDER: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExciterError {
    InvalidSampleRate,
    InvalidCrossoverFreq,
    InvalidDriveDb,
    InvalidHarmonicLevel,
    InvalidTilt,
    InvalidBandLimitFreq,
    InvalidOutputTrimDb,
    InvalidDryWet,
    InvalidOrder,
    InvalidBuffer,
}

impl ExciterError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须为有限值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidCrossoverFreq => "高通分频频率无效，必须位于 100 Hz 与 0.45 倍采样率之间",
            Self::InvalidDriveDb => "激励驱动增益无效，必须为有限值且位于 -24 dB 至 36 dB 之间",
            Self::InvalidHarmonicLevel => {
                "偶次或奇次谐波量无效，必须为有限值且位于 0.0 至 1.0 之间"
            }
            Self::InvalidTilt => "谐波阶次倾斜参数无效，必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidBandLimitFreq => {
                "带限防混叠截止频率无效，必须不低于高通分频频率且不超过 0.48 倍采样率"
            }
            Self::InvalidOutputTrimDb => {
                "输出微调增益无效，必须为有限值且位于 -24 dB 至 24 dB 之间"
            }
            Self::InvalidDryWet => "干湿混合比例无效，必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidOrder => "切比雪夫谐波阶次无效，仅支持 0 至 5 阶",
            Self::InvalidBuffer => "输入与输出缓冲区长度不一致",
        }
    }
}

impl fmt::Display for ExciterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl Error for ExciterError {}

#[inline]
pub fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

#[inline]
pub fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
pub fn sanitize_sample(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) < DENORMAL_FLOOR {
        0.0
    } else {
        x
    }
}

pub fn sin_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let two_pi = 2.0 * PI;
    let turns = (x / two_pi) as i64;
    let mut r = x - (turns as f64) * two_pi;
    while r > PI {
        r -= two_pi;
    }
    while r < -PI {
        r += two_pi;
    }
    let mut sign = 1.0;
    if r > 0.5 * PI {
        r = PI - r;
    } else if r < -0.5 * PI {
        r = -PI - r;
    }
    if r < 0.0 {
        sign = -1.0;
        r = -r;
    }
    let r2 = r * r;
    let mut term = r;
    let mut sum = r;
    let mut k = 1.0;
    while k <= 8.0 {
        term *= -r2 / ((2.0 * k) * (2.0 * k + 1.0));
        sum += term;
        k += 1.0;
    }
    sign * sum
}

#[inline]
pub fn cos_f64(x: f64) -> f64 {
    sin_f64(x + 0.5 * PI)
}

pub fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    if x > 700.0 {
        return f64::INFINITY;
    }
    if x < -700.0 {
        return 0.0;
    }
    let k_f = x / LN_2;
    let k = if k_f >= 0.0 {
        (k_f + 0.5) as i64
    } else {
        (k_f - 0.5) as i64
    };
    let r = x - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1.0;
    while n <= 18.0 {
        term *= r / n;
        sum += term;
        n += 1.0;
    }
    let mut scale = 1.0;
    let mut steps = if k >= 0 { k } else { -k };
    let base = if k >= 0 { 2.0 } else { 0.5 };
    let mut p = base;
    while steps > 0 {
        if (steps & 1) != 0 {
            scale *= p;
        }
        p *= p;
        steps >>= 1;
    }
    sum * scale
}

pub fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -100.0;
    }
    let mut m = x;
    let mut exp2: i64 = 0;
    while m >= 2.0 {
        m *= 0.5;
        exp2 += 1;
    }
    while m < 1.0 {
        m *= 2.0;
        exp2 -= 1;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let mut term = u;
    let mut sum = u;
    let mut n = 1.0;
    while n <= 12.0 {
        term *= u2;
        sum += term / (2.0 * n + 1.0);
        n += 1.0;
    }
    2.0 * sum + (exp2 as f64) * LN_2
}

pub fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut guess = if x >= 1.0 { x * 0.5 } else { 1.0 };
    let mut i = 0;
    while i < 16 {
        let next = 0.5 * (guess + x / guess);
        if abs_f64(next - guess) <= 1.0e-14 * (1.0 + next) {
            return next;
        }
        guess = next;
        i += 1;
    }
    guess
}

pub fn tanh_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_nan() {
            0.0
        } else if x > 0.0 {
            1.0
        } else {
            -1.0
        };
    }
    if x >= 20.0 {
        return 1.0;
    }
    if x <= -20.0 {
        return -1.0;
    }
    let e2 = exp_f64(2.0 * x);
    (e2 - 1.0) / (e2 + 1.0)
}

#[inline]
pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    exp_f64(db * (LN_10 / 20.0))
}

#[inline]
pub fn linear_to_db(linear: f64) -> f64 {
    let safe = if !linear.is_finite() || linear < LOG_FLOOR {
        LOG_FLOOR
    } else {
        linear
    };
    20.0 * (ln_f64(safe) / LN_10)
}

pub fn chebyshev_t(order: usize, x: f64) -> Result<f64, ExciterError> {
    if order > MAX_CHEBYSHEV_ORDER {
        return Err(ExciterError::InvalidOrder);
    }
    let u = clamp_f64(sanitize_sample(x), -1.0, 1.0);
    let u2 = u * u;
    let value = match order {
        0 => 1.0,
        1 => u,
        2 => 2.0 * u2 - 1.0,
        3 => (4.0 * u2 - 3.0) * u,
        4 => 8.0 * u2 * u2 - 8.0 * u2 + 1.0,
        5 => (16.0 * u2 * u2 - 20.0 * u2 + 5.0) * u,
        _ => return Err(ExciterError::InvalidOrder),
    };
    Ok(value)
}

#[inline]
pub fn harmonic_nyquist_gain(
    order: usize,
    crossover_hz: f64,
    band_limit_hz: f64,
    sample_rate_hz: f64,
) -> f64 {
    let nyquist = 0.5 * sample_rate_hz;
    if nyquist <= 0.0 || !nyquist.is_finite() {
        return 0.0;
    }
    let effective_limit = if band_limit_hz < nyquist {
        band_limit_hz
    } else {
        nyquist
    };
    let proj_freq = crossover_hz * (order as f64);
    if proj_freq <= effective_limit * 0.75 {
        return 1.0;
    }
    if proj_freq >= nyquist * 1.15 {
        return 0.0;
    }
    let span = nyquist * 1.15 - effective_limit * 0.75;
    if span <= 1.0e-6 {
        return 0.0;
    }
    let t = clamp_f64((proj_freq - effective_limit * 0.75) / span, 0.0, 1.0);
    0.5 * (1.0 + cos_f64(PI * t))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExciterConfig {
    pub sample_rate_hz: f64,
    pub crossover_hz: f64,
    pub drive_db: f64,
    pub even_amount: f64,
    pub odd_amount: f64,
    pub even_order_tilt: f64,
    pub odd_order_tilt: f64,
    pub band_limit_hz: f64,
    pub output_trim_db: f64,
    pub dry_wet: f64,
    pub dc_block_enabled: bool,
}

impl ExciterConfig {
    pub fn new_default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            crossover_hz: 2_500.0,
            drive_db: 6.0,
            even_amount: 0.45,
            odd_amount: 0.35,
            even_order_tilt: 0.5,
            odd_order_tilt: 0.5,
            band_limit_hz: 16_000.0,
            output_trim_db: 0.0,
            dry_wet: 0.5,
            dc_block_enabled: true,
        }
    }

    pub fn validate(&self) -> Result<(), ExciterError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(ExciterError::InvalidSampleRate);
        }
        let max_xover = self.sample_rate_hz * MAX_CROSSOVER_RATIO;
        if !self.crossover_hz.is_finite()
            || self.crossover_hz < MIN_CROSSOVER_HZ
            || self.crossover_hz > max_xover
        {
            return Err(ExciterError::InvalidCrossoverFreq);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(ExciterError::InvalidDriveDb);
        }
        if !self.even_amount.is_finite()
            || self.even_amount < 0.0
            || self.even_amount > 1.0
            || !self.odd_amount.is_finite()
            || self.odd_amount < 0.0
            || self.odd_amount > 1.0
        {
            return Err(ExciterError::InvalidHarmonicLevel);
        }
        if !self.even_order_tilt.is_finite()
            || self.even_order_tilt < 0.0
            || self.even_order_tilt > 1.0
            || !self.odd_order_tilt.is_finite()
            || self.odd_order_tilt < 0.0
            || self.odd_order_tilt > 1.0
        {
            return Err(ExciterError::InvalidTilt);
        }
        let max_band_limit = self.sample_rate_hz * MAX_BAND_LIMIT_RATIO;
        if !self.band_limit_hz.is_finite()
            || self.band_limit_hz < self.crossover_hz
            || self.band_limit_hz > max_band_limit
        {
            return Err(ExciterError::InvalidBandLimitFreq);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_OUTPUT_TRIM_DB
            || self.output_trim_db > MAX_OUTPUT_TRIM_DB
        {
            return Err(ExciterError::InvalidOutputTrimDb);
        }
        if !self.dry_wet.is_finite() || self.dry_wet < 0.0 || self.dry_wet > 1.0 {
            return Err(ExciterError::InvalidDryWet);
        }
        Ok(())
    }
}

impl Default for ExciterConfig {
    fn default() -> Self {
        Self::new_default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExciterTelemetry {
    pub dry_peak_abs: f64,
    pub wet_peak_abs: f64,
    pub output_peak_abs: f64,
    pub hpf_energy_sq: f64,
    pub even_energy_sq: f64,
    pub odd_energy_sq: f64,
    pub dc_estimate: f64,
    pub alias_attenuation_db: f64,
    pub samples_processed: u64,
}

impl ExciterTelemetry {
    fn empty() -> Self {
        Self {
            dry_peak_abs: 0.0,
            wet_peak_abs: 0.0,
            output_peak_abs: 0.0,
            hpf_energy_sq: 0.0,
            even_energy_sq: 0.0,
            odd_energy_sq: 0.0,
            dc_estimate: 0.0,
            alias_attenuation_db: 0.0,
            samples_processed: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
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
    fn make_highpass(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let omega = 2.0 * PI * freq_hz / sample_rate_hz;
        let cos_w = cos_f64(omega);
        let sin_w = sin_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let b0 = ((1.0 + cos_w) * 0.5) * inv_a0;
        let b1 = -(1.0 + cos_w) * inv_a0;
        let b2 = b0;
        let a1 = (-2.0 * cos_w) * inv_a0;
        let a2 = (1.0 - alpha) * inv_a0;
        Self {
            b0,
            b1,
            b2,
            a1,
            a2,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn make_lowpass(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let omega = 2.0 * PI * freq_hz / sample_rate_hz;
        let cos_w = cos_f64(omega);
        let sin_w = sin_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let b0 = ((1.0 - cos_w) * 0.5) * inv_a0;
        let b1 = (1.0 - cos_w) * inv_a0;
        let b2 = b0;
        let a1 = (-2.0 * cos_w) * inv_a0;
        let a2 = (1.0 - alpha) * inv_a0;
        Self {
            b0,
            b1,
            b2,
            a1,
            a2,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let x = sanitize_sample(input);
        let y = self.b0 * x + self.z1;
        self.z1 = sanitize_sample(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = sanitize_sample(self.b2 * x - self.a2 * y);
        sanitize_sample(y)
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    pole: f64,
    prev_x: f64,
    prev_y: f64,
}

impl DcBlocker {
    fn new(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let pole = clamp_f64(exp_f64(-2.0 * PI * cutoff_hz / sample_rate_hz), 0.9, 0.9995);
        Self {
            pole,
            prev_x: 0.0,
            prev_y: 0.0,
        }
    }

    fn reset(&mut self) {
        self.prev_x = 0.0;
        self.prev_y = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let x = sanitize_sample(input);
        let y = x - self.prev_x + self.pole * self.prev_y;
        self.prev_x = x;
        self.prev_y = sanitize_sample(y);
        self.prev_y
    }
}

#[derive(Debug, Clone)]
pub struct HarmonicExciter {
    config: ExciterConfig,
    hpf_stage1: BiquadStage,
    hpf_stage2: BiquadStage,
    lpf_stage1: BiquadStage,
    lpf_stage2: BiquadStage,
    dc_blocker: DcBlocker,
    drive_lin: f64,
    output_trim_lin: f64,
    order_gains: [f64; 4],
    telemetry: ExciterTelemetry,
}

impl HarmonicExciter {
    pub fn new(config: ExciterConfig) -> Result<Self, ExciterError> {
        config.validate()?;
        let order_gains = compute_order_gains(&config);
        let mut exciter = Self {
            hpf_stage1: BiquadStage::make_highpass(
                config.sample_rate_hz,
                config.crossover_hz,
                LINKWITZ_RILEY_Q,
            ),
            hpf_stage2: BiquadStage::make_highpass(
                config.sample_rate_hz,
                config.crossover_hz,
                LINKWITZ_RILEY_Q,
            ),
            lpf_stage1: BiquadStage::make_lowpass(
                config.sample_rate_hz,
                config.band_limit_hz,
                BUTTERWORTH_Q_STAGE1,
            ),
            lpf_stage2: BiquadStage::make_lowpass(
                config.sample_rate_hz,
                config.band_limit_hz,
                BUTTERWORTH_Q_STAGE2,
            ),
            dc_blocker: DcBlocker::new(config.sample_rate_hz, DC_BLOCK_HZ),
            drive_lin: db_to_linear(config.drive_db),
            output_trim_lin: db_to_linear(config.output_trim_db),
            order_gains,
            config,
            telemetry: ExciterTelemetry::empty(),
        };
        exciter.refresh_alias_telemetry();
        Ok(exciter)
    }

    pub fn update_config(&mut self, config: ExciterConfig) -> Result<(), ExciterError> {
        config.validate()?;
        self.hpf_stage1 = BiquadStage::make_highpass(
            config.sample_rate_hz,
            config.crossover_hz,
            LINKWITZ_RILEY_Q,
        );
        self.hpf_stage2 = BiquadStage::make_highpass(
            config.sample_rate_hz,
            config.crossover_hz,
            LINKWITZ_RILEY_Q,
        );
        self.lpf_stage1 = BiquadStage::make_lowpass(
            config.sample_rate_hz,
            config.band_limit_hz,
            BUTTERWORTH_Q_STAGE1,
        );
        self.lpf_stage2 = BiquadStage::make_lowpass(
            config.sample_rate_hz,
            config.band_limit_hz,
            BUTTERWORTH_Q_STAGE2,
        );
        self.dc_blocker = DcBlocker::new(config.sample_rate_hz, DC_BLOCK_HZ);
        self.drive_lin = db_to_linear(config.drive_db);
        self.output_trim_lin = db_to_linear(config.output_trim_db);
        self.order_gains = compute_order_gains(&config);
        self.config = config;
        self.refresh_alias_telemetry();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.hpf_stage1.reset();
        self.hpf_stage2.reset();
        self.lpf_stage1.reset();
        self.lpf_stage2.reset();
        self.dc_blocker.reset();
        self.telemetry = ExciterTelemetry::empty();
        self.refresh_alias_telemetry();
    }

    pub fn config(&self) -> &ExciterConfig {
        &self.config
    }

    pub fn telemetry(&self) -> ExciterTelemetry {
        self.telemetry
    }

    pub fn harmonic_attenuation_gains(&self) -> [f64; 4] {
        self.order_gains
    }

    pub fn shape_static(&self, sample: f64) -> (f64, f64) {
        let driven = tanh_f64(sanitize_sample(sample) * self.drive_lin);
        let u2 = driven * driven;
        let t2_zero = 2.0 * u2;
        let t4_zero = 8.0 * u2 * u2 - 8.0 * u2;
        let t3 = (4.0 * u2 - 3.0) * driven;
        let t5 = (16.0 * u2 * u2 - 20.0 * u2 + 5.0) * driven;

        let even_w2 = 1.0 - self.config.even_order_tilt;
        let even_w4 = self.config.even_order_tilt;
        let odd_w3 = 1.0 - self.config.odd_order_tilt;
        let odd_w5 = self.config.odd_order_tilt;

        let even_raw =
            (even_w2 * t2_zero * self.order_gains[0]) + (even_w4 * t4_zero * self.order_gains[2]);
        let odd_raw = (odd_w3 * t3 * self.order_gains[1]) + (odd_w5 * t5 * self.order_gains[3]);

        (
            sanitize_sample(even_raw * self.config.even_amount),
            sanitize_sample(odd_raw * self.config.odd_amount),
        )
    }

    pub fn process_sample(&mut self, dry_input: f64) -> f64 {
        let dry = sanitize_sample(dry_input);
        let hp = self.hpf_stage2.process(self.hpf_stage1.process(dry));
        let (even_sig, odd_sig) = self.shape_static(hp);
        let harmonic_sum = even_sig + odd_sig;
        let band_limited = self
            .lpf_stage2
            .process(self.lpf_stage1.process(harmonic_sum));
        let wet_core = if self.config.dc_block_enabled {
            self.dc_blocker.process(band_limited)
        } else {
            band_limited
        };
        let wet = sanitize_sample(wet_core * self.output_trim_lin);
        let mix = self.config.dry_wet;
        let out = sanitize_sample(dry * (1.0 - mix) + wet * mix);

        let dry_abs = abs_f64(dry);
        let wet_abs = abs_f64(wet);
        let out_abs = abs_f64(out);
        if dry_abs > self.telemetry.dry_peak_abs {
            self.telemetry.dry_peak_abs = dry_abs;
        }
        if wet_abs > self.telemetry.wet_peak_abs {
            self.telemetry.wet_peak_abs = wet_abs;
        }
        if out_abs > self.telemetry.output_peak_abs {
            self.telemetry.output_peak_abs = out_abs;
        }
        let keep = 1.0 - ENERGY_SMOOTH_ALPHA;
        self.telemetry.hpf_energy_sq =
            keep * self.telemetry.hpf_energy_sq + ENERGY_SMOOTH_ALPHA * hp * hp;
        self.telemetry.even_energy_sq =
            keep * self.telemetry.even_energy_sq + ENERGY_SMOOTH_ALPHA * even_sig * even_sig;
        self.telemetry.odd_energy_sq =
            keep * self.telemetry.odd_energy_sq + ENERGY_SMOOTH_ALPHA * odd_sig * odd_sig;
        self.telemetry.dc_estimate = keep * self.telemetry.dc_estimate + ENERGY_SMOOTH_ALPHA * wet;
        self.telemetry.samples_processed = self.telemetry.samples_processed.saturating_add(1);

        out
    }

    pub fn process_block(&mut self, input: &[f64], output: &mut [f64]) -> Result<(), ExciterError> {
        if input.len() != output.len() {
            return Err(ExciterError::InvalidBuffer);
        }
        let mut idx = 0usize;
        while idx < input.len() {
            output[idx] = self.process_sample(input[idx]);
            idx += 1;
        }
        Ok(())
    }

    pub fn process_block_in_place(&mut self, buffer: &mut [f64]) {
        let mut idx = 0usize;
        while idx < buffer.len() {
            buffer[idx] = self.process_sample(buffer[idx]);
            idx += 1;
        }
    }

    pub fn process_block_f32(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), ExciterError> {
        if input.len() != output.len() {
            return Err(ExciterError::InvalidBuffer);
        }
        let mut idx = 0usize;
        while idx < input.len() {
            output[idx] = self.process_sample(input[idx] as f64) as f32;
            idx += 1;
        }
        Ok(())
    }

    fn refresh_alias_telemetry(&mut self) {
        let avg = 0.25
            * (self.order_gains[0]
                + self.order_gains[1]
                + self.order_gains[2]
                + self.order_gains[3]);
        self.telemetry.alias_attenuation_db = linear_to_db(avg);
    }
}

fn compute_order_gains(config: &ExciterConfig) -> [f64; 4] {
    [
        harmonic_nyquist_gain(
            2,
            config.crossover_hz,
            config.band_limit_hz,
            config.sample_rate_hz,
        ),
        harmonic_nyquist_gain(
            3,
            config.crossover_hz,
            config.band_limit_hz,
            config.sample_rate_hz,
        ),
        harmonic_nyquist_gain(
            4,
            config.crossover_hz,
            config.band_limit_hz,
            config.sample_rate_hz,
        ),
        harmonic_nyquist_gain(
            5,
            config.crossover_hz,
            config.band_limit_hz,
            config.sample_rate_hz,
        ),
    ]
}

#[cfg(test)]
mod tests;
