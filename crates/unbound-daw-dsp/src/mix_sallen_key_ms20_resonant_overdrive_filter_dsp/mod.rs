#![cfg_attr(not(test), no_std)]

use core::f64::consts::{FRAC_PI_2, LN_2, PI, TAU};
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CUTOFF_HZ: f64 = 10.0;
const MAX_CUTOFF_RATIO: f64 = 0.45;
const MIN_RESONANCE: f64 = 0.0;
const MAX_RESONANCE: f64 = 3.95;
const MIN_DRIVE_DB: f64 = -24.0;
const MAX_DRIVE_DB: f64 = 36.0;
const MIN_OUTPUT_GAIN_DB: f64 = -36.0;
const MAX_OUTPUT_GAIN_DB: f64 = 24.0;
const MIN_ASYMMETRY: f64 = 0.0;
const MAX_ASYMMETRY: f64 = 1.0;
const SELF_OSC_THRESHOLD: f64 = 2.0;
const DENORMAL_FLOOR: f64 = 1.0e-18;
const NEWTON_MAX_ITERS: u32 = 8;
const NEWTON_TOL: f64 = 1.0e-9;
const TANH_SAT_LIMIT: f64 = 18.0;
const EXP_CLAMP_LIMIT: f64 = 80.0;
const LN_10_OVER_20: f64 = 0.115_129_254_649_702_29;
const TAN_MAX_ARG: f64 = FRAC_PI_2 - 1.0e-5;
const INV_LN_2: f64 = core::f64::consts::LOG2_E;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterMode {
    LowPass,
    HighPass,
    BandPass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaturationCurve {
    SymmetricTanh,
    AsymmetricDiode,
    SoftFold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterError {
    InvalidSampleRate,
    InvalidCutoff,
    InvalidResonance,
    InvalidDrive,
    InvalidOutputGain,
    InvalidAsymmetry,
    InvalidMix,
    InvalidStereoLength,
    InvalidChannels,
}

impl FilterError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须位于 8000 Hz 至 384000 Hz 之间且为有限值",
            Self::InvalidCutoff => "截止频率无效：必须位于 10 Hz 至 0.45 倍采样率之间且为有限值",
            Self::InvalidResonance => "谐振系数无效：必须位于 0.0 至 3.95 之间且为有限值",
            Self::InvalidDrive => "过载驱动增益无效：必须位于 -24 dB 至 36 dB 之间且为有限值",
            Self::InvalidOutputGain => "输出增益无效：必须位于 -36 dB 至 24 dB 之间且为有限值",
            Self::InvalidAsymmetry => "非对称系数无效：必须位于 0.0 至 1.0 之间且为有限值",
            Self::InvalidMix => "干湿比无效：必须位于 0.0 至 1.0 之间且为有限值",
            Self::InvalidStereoLength => "立体声缓冲区长度不一致：左右声道采样点数必须相等",
            Self::InvalidChannels => "交错缓冲区声道数无效：必须严格等于 2 声道",
        }
    }
}

impl fmt::Display for FilterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SallenKeyConfig {
    pub mode: FilterMode,
    pub curve: SaturationCurve,
    pub cutoff_hz: f64,
    pub resonance: f64,
    pub drive_db: f64,
    pub asymmetry: f64,
    pub output_gain_db: f64,
    pub wet_mix: f64,
}

impl Default for SallenKeyConfig {
    fn default() -> Self {
        Self {
            mode: FilterMode::LowPass,
            curve: SaturationCurve::AsymmetricDiode,
            cutoff_hz: 1_200.0,
            resonance: 0.707,
            drive_db: 0.0,
            asymmetry: 0.35,
            output_gain_db: 0.0,
            wet_mix: 1.0,
        }
    }
}

impl SallenKeyConfig {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), FilterError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_cutoff(self.cutoff_hz, sample_rate_hz)?;
        validate_resonance(self.resonance)?;
        validate_drive_db(self.drive_db)?;
        validate_output_gain_db(self.output_gain_db)?;
        validate_asymmetry(self.asymmetry)?;
        validate_mix(self.wet_mix)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SallenKeyOutputs {
    pub low_pass: f64,
    pub high_pass: f64,
    pub band_pass: f64,
    pub selected: f64,
    pub feedback_state: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SallenKeyTelemetry {
    pub peak_input: f64,
    pub peak_output: f64,
    pub peak_feedback: f64,
    pub non_finite_count: u64,
    pub denormal_flush_count: u64,
    pub max_newton_iters: u32,
    pub total_samples: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct SallenKeyFilter {
    sample_rate_hz: f64,
    config: SallenKeyConfig,
    g: f64,
    big_g: f64,
    one_minus_g: f64,
    inv_one_plus_g: f64,
    drive_lin: f64,
    output_gain_lin: f64,
    s1: f64,
    s2: f64,
    last_bp: f64,
    telemetry: SallenKeyTelemetry,
}

impl SallenKeyFilter {
    pub fn new(sample_rate_hz: f64, config: SallenKeyConfig) -> Result<Self, FilterError> {
        config.validate(sample_rate_hz)?;
        let g = compute_cutoff_coeff(config.cutoff_hz, sample_rate_hz);
        let inv_one_plus_g = 1.0 / (1.0 + g);
        let big_g = g * inv_one_plus_g;
        let one_minus_g = 1.0 - big_g;
        Ok(Self {
            sample_rate_hz,
            config,
            g,
            big_g,
            one_minus_g,
            inv_one_plus_g,
            drive_lin: db_to_linear(config.drive_db),
            output_gain_lin: db_to_linear(config.output_gain_db),
            s1: 0.0,
            s2: 0.0,
            last_bp: 0.0,
            telemetry: SallenKeyTelemetry::default(),
        })
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), FilterError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_cutoff(self.config.cutoff_hz, sample_rate_hz)?;
        self.sample_rate_hz = sample_rate_hz;
        self.recompute_coeffs();
        Ok(())
    }

    pub fn set_config(&mut self, config: SallenKeyConfig) -> Result<(), FilterError> {
        config.validate(self.sample_rate_hz)?;
        self.config = config;
        self.recompute_coeffs();
        Ok(())
    }

    pub fn set_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), FilterError> {
        validate_cutoff(cutoff_hz, self.sample_rate_hz)?;
        self.config.cutoff_hz = cutoff_hz;
        self.recompute_cutoff();
        Ok(())
    }

    pub fn set_resonance(&mut self, resonance: f64) -> Result<(), FilterError> {
        validate_resonance(resonance)?;
        self.config.resonance = resonance;
        Ok(())
    }

    pub fn set_drive_db(&mut self, drive_db: f64) -> Result<(), FilterError> {
        validate_drive_db(drive_db)?;
        self.config.drive_db = drive_db;
        self.drive_lin = db_to_linear(drive_db);
        Ok(())
    }

    pub fn set_output_gain_db(&mut self, output_gain_db: f64) -> Result<(), FilterError> {
        validate_output_gain_db(output_gain_db)?;
        self.config.output_gain_db = output_gain_db;
        self.output_gain_lin = db_to_linear(output_gain_db);
        Ok(())
    }

    pub fn set_asymmetry(&mut self, asymmetry: f64) -> Result<(), FilterError> {
        validate_asymmetry(asymmetry)?;
        self.config.asymmetry = asymmetry;
        Ok(())
    }

    pub fn set_wet_mix(&mut self, wet_mix: f64) -> Result<(), FilterError> {
        validate_mix(wet_mix)?;
        self.config.wet_mix = wet_mix;
        Ok(())
    }

    pub fn set_mode(&mut self, mode: FilterMode) {
        self.config.mode = mode;
    }

    pub fn set_curve(&mut self, curve: SaturationCurve) {
        self.config.curve = curve;
    }

    pub fn reset(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
        self.last_bp = 0.0;
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry = SallenKeyTelemetry::default();
    }

    pub fn config(&self) -> SallenKeyConfig {
        self.config
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn telemetry(&self) -> SallenKeyTelemetry {
        self.telemetry
    }

    pub fn cutoff_coefficient(&self) -> f64 {
        self.g
    }

    pub fn is_self_oscillating(&self) -> bool {
        self.config.resonance >= SELF_OSC_THRESHOLD
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        self.process_sample_multi(input).selected
    }

    pub fn process_sample_f32(&mut self, input: f32) -> f32 {
        self.process_sample(input as f64) as f32
    }

    pub fn process_sample_multi(&mut self, input: f64) -> SallenKeyOutputs {
        self.telemetry.total_samples = self.telemetry.total_samples.saturating_add(1);
        let dry = if input.is_finite() {
            input
        } else {
            self.telemetry.non_finite_count = self.telemetry.non_finite_count.saturating_add(1);
            0.0
        };
        let dry_abs = abs_f64(dry);
        if dry_abs > self.telemetry.peak_input {
            self.telemetry.peak_input = dry_abs;
        }

        if !self.s1.is_finite() || !self.s2.is_finite() || !self.last_bp.is_finite() {
            self.reset();
            self.telemetry.non_finite_count = self.telemetry.non_finite_count.saturating_add(1);
        }

        let driven = dry * self.drive_lin;
        let x = apply_saturation(driven, self.config.curve, self.config.asymmetry).0;

        let big_g = self.big_g;
        let one_minus_g = self.one_minus_g;
        let s1_scaled = self.s1 * self.inv_one_plus_g;
        let s2_scaled = self.s2 * self.inv_one_plus_g;
        let k = self.config.resonance;
        let a = big_g * one_minus_g;
        let b = one_minus_g * (big_g * x + s1_scaled) - s2_scaled;

        let mut bp = self.last_bp;
        let mut iters = 0_u32;
        if k > 0.0 {
            while iters < NEWTON_MAX_ITERS {
                iters += 1;
                let (sat_bp, deriv_bp) =
                    apply_saturation(bp, self.config.curve, self.config.asymmetry);
                let f_val = bp - a * k * sat_bp - b;
                if abs_f64(f_val) <= NEWTON_TOL {
                    break;
                }
                let f_prime = 1.0 - a * k * deriv_bp;
                let safe_prime = if abs_f64(f_prime) < 1.0e-6 {
                    if f_prime < 0.0 { -1.0e-6 } else { 1.0e-6 }
                } else {
                    f_prime
                };
                let step = f_val / safe_prime;
                bp -= step;
                if !bp.is_finite() {
                    bp = b;
                    self.telemetry.non_finite_count =
                        self.telemetry.non_finite_count.saturating_add(1);
                    break;
                }
                if abs_f64(step) <= NEWTON_TOL {
                    break;
                }
            }
        } else {
            bp = b;
        }

        if iters > self.telemetry.max_newton_iters {
            self.telemetry.max_newton_iters = iters;
        }

        let sat_bp = apply_saturation(bp, self.config.curve, self.config.asymmetry).0;
        let fb = k * sat_bp;
        let u = x + fb;
        let y1 = big_g * u + s1_scaled;
        let y2 = big_g * y1 + s2_scaled;

        let mut next_s1 = 2.0 * y1 - self.s1;
        let mut next_s2 = 2.0 * y2 - self.s2;
        if !next_s1.is_finite() || !next_s2.is_finite() {
            next_s1 = 0.0;
            next_s2 = 0.0;
            self.telemetry.non_finite_count = self.telemetry.non_finite_count.saturating_add(1);
        }

        let (flushed_s1, d1) = flush_denormal(next_s1);
        let (flushed_s2, d2) = flush_denormal(next_s2);
        let (flushed_bp, d3) = flush_denormal(bp);
        if d1 || d2 || d3 {
            self.telemetry.denormal_flush_count =
                self.telemetry.denormal_flush_count.saturating_add(1);
        }

        self.s1 = flushed_s1;
        self.s2 = flushed_s2;
        self.last_bp = flushed_bp;

        let fb_abs = abs_f64(fb);
        if fb_abs > self.telemetry.peak_feedback {
            self.telemetry.peak_feedback = fb_abs;
        }

        let raw_lp = sanitize_sample(y2);
        let raw_bp = sanitize_sample(y1 - y2);
        let raw_hp = sanitize_sample(u - 2.0 * y1 + y2);

        let wet_raw = match self.config.mode {
            FilterMode::LowPass => raw_lp,
            FilterMode::HighPass => raw_hp,
            FilterMode::BandPass => raw_bp,
        };

        let mix = self.config.wet_mix;
        let mixed = dry * (1.0 - mix) + wet_raw * mix;
        let selected = sanitize_sample(mixed * self.output_gain_lin);
        let low_pass = sanitize_sample(raw_lp * self.output_gain_lin);
        let high_pass = sanitize_sample(raw_hp * self.output_gain_lin);
        let band_pass = sanitize_sample(raw_bp * self.output_gain_lin);

        let out_abs = abs_f64(selected);
        if out_abs > self.telemetry.peak_output {
            self.telemetry.peak_output = out_abs;
        }

        SallenKeyOutputs {
            low_pass,
            high_pass,
            band_pass,
            selected,
            feedback_state: sanitize_sample(fb),
        }
    }

    pub fn process_block(&mut self, buffer: &mut [f64]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn process_block_f32(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample_f32(*sample);
        }
    }

    fn recompute_cutoff(&mut self) {
        self.g = compute_cutoff_coeff(self.config.cutoff_hz, self.sample_rate_hz);
        self.inv_one_plus_g = 1.0 / (1.0 + self.g);
        self.big_g = self.g * self.inv_one_plus_g;
        self.one_minus_g = 1.0 - self.big_g;
    }

    fn recompute_coeffs(&mut self) {
        self.recompute_cutoff();
        self.drive_lin = db_to_linear(self.config.drive_db);
        self.output_gain_lin = db_to_linear(self.config.output_gain_db);
    }
}

#[derive(Debug, Clone, Copy)]
pub struct StereoSallenKeyFilter {
    left: SallenKeyFilter,
    right: SallenKeyFilter,
}

impl StereoSallenKeyFilter {
    pub fn new(sample_rate_hz: f64, config: SallenKeyConfig) -> Result<Self, FilterError> {
        let left = SallenKeyFilter::new(sample_rate_hz, config)?;
        let right = SallenKeyFilter::new(sample_rate_hz, config)?;
        Ok(Self { left, right })
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), FilterError> {
        self.left.set_sample_rate(sample_rate_hz)?;
        self.right.set_sample_rate(sample_rate_hz)?;
        Ok(())
    }

    pub fn set_config(&mut self, config: SallenKeyConfig) -> Result<(), FilterError> {
        self.left.set_config(config)?;
        self.right.set_config(config)?;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        (
            self.left.process_sample(left),
            self.right.process_sample(right),
        )
    }

    pub fn process_frame_f32(&mut self, left: f32, right: f32) -> (f32, f32) {
        (
            self.left.process_sample_f32(left),
            self.right.process_sample_f32(right),
        )
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), FilterError> {
        if left.len() != right.len() {
            return Err(FilterError::InvalidStereoLength);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            *l = self.left.process_sample(*l);
            *r = self.right.process_sample(*r);
        }
        Ok(())
    }

    pub fn process_interleaved(
        &mut self,
        buffer: &mut [f64],
        channels: usize,
    ) -> Result<(), FilterError> {
        if channels != 2 || !buffer.len().is_multiple_of(2) {
            return Err(FilterError::InvalidChannels);
        }
        let mut idx = 0;
        while idx < buffer.len() {
            let l = buffer[idx];
            let r = buffer[idx + 1];
            buffer[idx] = self.left.process_sample(l);
            buffer[idx + 1] = self.right.process_sample(r);
            idx += 2;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> (SallenKeyTelemetry, SallenKeyTelemetry) {
        (self.left.telemetry(), self.right.telemetry())
    }
}

pub fn sanitize_sample(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if abs_f64(x) < DENORMAL_FLOOR { 0.0 } else { x }
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 1.0;
    }
    exp_approx(db * LN_10_OVER_20)
}

pub fn exp_approx(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_positive() {
            f64::from_bits((1023_u64 + 128_u64) << 52)
        } else {
            0.0
        };
    }
    let clamped = x.clamp(-EXP_CLAMP_LIMIT, EXP_CLAMP_LIMIT);
    let kf = round_f64(clamped * INV_LN_2);
    let k = kf as i32;
    let r = clamped - kf * LN_2;
    let mut term = 1.0_f64;
    let mut poly = 1.0_f64;
    let mut n = 1_u32;
    while n <= 12 {
        term = term * r / (n as f64);
        poly += term;
        n += 1;
    }
    let exp_bits = ((1023 + k) as u64) << 52;
    poly * f64::from_bits(exp_bits)
}

pub fn sin_approx(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let (r, negate) = reduce_trig(x);
    let val = sin_poly(r);
    if negate { -val } else { val }
}

pub fn cos_approx(x: f64) -> f64 {
    if !x.is_finite() {
        return 1.0;
    }
    let (r, negate) = reduce_trig(x + FRAC_PI_2);
    let val = sin_poly(r);
    if negate { -val } else { val }
}

pub fn tan_approx(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = x.clamp(-TAN_MAX_ARG, TAN_MAX_ARG);
    let s = sin_approx(clamped);
    let c = cos_approx(clamped);
    if abs_f64(c) < 1.0e-9 {
        if clamped < 0.0 { -1.0e9 } else { 1.0e9 }
    } else {
        s / c
    }
}

pub fn tanh_approx(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_nan() {
            0.0
        } else if x.is_sign_positive() {
            1.0
        } else {
            -1.0
        };
    }
    if x > TANH_SAT_LIMIT {
        return 1.0;
    }
    if x < -TANH_SAT_LIMIT {
        return -1.0;
    }
    if abs_f64(x) < 1.0e-4 {
        let x2 = x * x;
        return x * (1.0 - x2 * (1.0 / 3.0 - x2 * (2.0 / 15.0)));
    }
    let e2x = exp_approx(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

fn apply_saturation(x: f64, curve: SaturationCurve, asymmetry: f64) -> (f64, f64) {
    match curve {
        SaturationCurve::SymmetricTanh => {
            let y = tanh_approx(x);
            (y, 1.0 - y * y)
        }
        SaturationCurve::AsymmetricDiode => {
            if x >= 0.0 {
                let y = tanh_approx(x);
                (y, 1.0 - y * y)
            } else {
                let scale = 1.0 + 0.65 * asymmetry;
                let t = tanh_approx(scale * x);
                let y = t / scale;
                (y, 1.0 - t * t)
            }
        }
        SaturationCurve::SoftFold => {
            let alpha = 0.25 + 0.45 * asymmetry;
            let t = tanh_approx(x);
            let sech2 = 1.0 - t * t;
            let y = t - alpha * t * t * t * 0.25;
            let dy = sech2 * (1.0 - alpha * 0.75 * t * t);
            (y, dy)
        }
    }
}

fn compute_cutoff_coeff(cutoff_hz: f64, sample_rate_hz: f64) -> f64 {
    let omega = PI * cutoff_hz / sample_rate_hz;
    let g = tan_approx(omega);
    if g < 1.0e-6 { 1.0e-6 } else { g }
}

fn flush_denormal(x: f64) -> (f64, bool) {
    if abs_f64(x) < DENORMAL_FLOOR && x != 0.0 {
        (0.0, true)
    } else {
        (x, false)
    }
}

fn abs_f64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7fff_ffff_ffff_ffff)
}

fn round_f64(x: f64) -> f64 {
    if x >= 0.0 {
        ((x + 0.5) as i64) as f64
    } else {
        ((x - 0.5) as i64) as f64
    }
}

fn sin_poly(r: f64) -> f64 {
    let r2 = r * r;
    let mut term = r;
    let mut sum = r;
    let mut n = 1_u32;
    while n <= 7 {
        let denom = ((2 * n) * (2 * n + 1)) as f64;
        term = -term * r2 / denom;
        sum += term;
        n += 1;
    }
    sum
}

fn reduce_trig(x: f64) -> (f64, bool) {
    let turns = round_f64(x / TAU);
    let mut r = x - turns * TAU;
    let mut negate = false;
    if r > FRAC_PI_2 {
        r = PI - r;
    } else if r < -FRAC_PI_2 {
        r = -PI - r;
    }
    if r > FRAC_PI_2 {
        r -= PI;
        negate = true;
    } else if r < -FRAC_PI_2 {
        r += PI;
        negate = true;
    }
    (r, negate)
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), FilterError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        Err(FilterError::InvalidSampleRate)
    } else {
        Ok(())
    }
}

fn validate_cutoff(cutoff_hz: f64, sample_rate_hz: f64) -> Result<(), FilterError> {
    let max_cutoff = sample_rate_hz * MAX_CUTOFF_RATIO;
    if !cutoff_hz.is_finite() || cutoff_hz < MIN_CUTOFF_HZ || cutoff_hz > max_cutoff {
        Err(FilterError::InvalidCutoff)
    } else {
        Ok(())
    }
}

fn validate_resonance(resonance: f64) -> Result<(), FilterError> {
    if !resonance.is_finite() || resonance < MIN_RESONANCE || resonance > MAX_RESONANCE {
        Err(FilterError::InvalidResonance)
    } else {
        Ok(())
    }
}

fn validate_drive_db(drive_db: f64) -> Result<(), FilterError> {
    if !drive_db.is_finite() || drive_db < MIN_DRIVE_DB || drive_db > MAX_DRIVE_DB {
        Err(FilterError::InvalidDrive)
    } else {
        Ok(())
    }
}

fn validate_output_gain_db(output_gain_db: f64) -> Result<(), FilterError> {
    if !output_gain_db.is_finite()
        || output_gain_db < MIN_OUTPUT_GAIN_DB
        || output_gain_db > MAX_OUTPUT_GAIN_DB
    {
        Err(FilterError::InvalidOutputGain)
    } else {
        Ok(())
    }
}

fn validate_asymmetry(asymmetry: f64) -> Result<(), FilterError> {
    if !asymmetry.is_finite() || asymmetry < MIN_ASYMMETRY || asymmetry > MAX_ASYMMETRY {
        Err(FilterError::InvalidAsymmetry)
    } else {
        Ok(())
    }
}

fn validate_mix(wet_mix: f64) -> Result<(), FilterError> {
    if !wet_mix.is_finite() || wet_mix < 0.0 || wet_mix > 1.0 {
        Err(FilterError::InvalidMix)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests;
