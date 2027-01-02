#![cfg_attr(not(test), no_std)]

use core::f64::consts::PI;
use core::fmt;

const MAX_TAPS: usize = 255;
const MIN_TAPS: usize = 15;
const BUFFER_SIZE: usize = 256;
const BUFFER_MASK: usize = BUFFER_SIZE - 1;
const MAX_BANDS: usize = 4;
const MAX_CROSSOVERS: usize = MAX_BANDS - 1;
const SYNTH_GRID_BINS: usize = 256;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CROSSOVER_HZ: f64 = 20.0;
const MIN_TRANSITION_RATIO: f64 = 0.05;
const MAX_TRANSITION_RATIO: f64 = 0.90;
const MIN_KAISER_BETA: f64 = 0.0;
const MAX_KAISER_BETA: f64 = 12.0;
const MIN_SHARPNESS: f64 = 1.0;
const MAX_SHARPNESS: f64 = 16.0;
const DB_FLOOR_LINEAR: f64 = 1.0e-12;
const DB_FLOOR: f64 = -240.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HorbachKeeleError {
    InvalidSampleRate,
    InvalidTapCount,
    InvalidCrossoverFrequency,
    UnorderedCrossoverFrequencies,
    InvalidTransitionRatio,
    InvalidKaiserBeta,
    InvalidSharpness,
    InvalidBandIndex,
    InvalidGainDb,
    NonFiniteParameter,
}

impl HorbachKeeleError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率超出允许范围（8000 Hz 至 384000 Hz）",
            Self::InvalidTapCount => "FIR 阶数必须为 15 至 255 之间的奇数",
            Self::InvalidCrossoverFrequency => "分频点频率必须位于 20 Hz 与奈奎斯特频率之间",
            Self::UnorderedCrossoverFrequencies => "多路分频点频率必须严格递增",
            Self::InvalidTransitionRatio => "过渡带比例超出允许范围（0.05 至 0.90）",
            Self::InvalidKaiserBeta => "凯撒窗 β 参数超出允许范围（0.0 至 12.0）",
            Self::InvalidSharpness => "Horbach-Keele 陡峭度参数超出允许范围（1.0 至 16.0）",
            Self::InvalidBandIndex => "频段索引超出当前分频路数范围",
            Self::InvalidGainDb => "频段增益超出允许范围（-60 dB 至 +24 dB）",
            Self::NonFiniteParameter => "参数包含 NaN 或无穷大数值",
        }
    }
}

impl fmt::Display for HorbachKeeleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HkBandMode {
    TwoWay,
    ThreeWay,
    FourWay,
}

impl HkBandMode {
    pub fn band_count(self) -> usize {
        match self {
            Self::TwoWay => 2,
            Self::ThreeWay => 3,
            Self::FourWay => 4,
        }
    }

    pub fn crossover_count(self) -> usize {
        self.band_count() - 1
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TwoWay => "二分频",
            Self::ThreeWay => "三分频",
            Self::FourWay => "四分频",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HkTransitionShape {
    RaisedCosine,
    CubicHermite,
    QuinticSmooth,
    HorbachKeeleSharp,
}

impl HkTransitionShape {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::RaisedCosine => "升余弦互补过渡",
            Self::CubicHermite => "三次埃尔米特平滑",
            Self::QuinticSmooth => "五次连续曲率过渡",
            Self::HorbachKeeleSharp => "Horbach-Keele 恒波束陡峭",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HkCrossoverConfig {
    pub sample_rate_hz: f64,
    pub tap_count: usize,
    pub mode: HkBandMode,
    pub crossover_hz: [f64; MAX_CROSSOVERS],
    pub transition_ratio: f64,
    pub shape: HkTransitionShape,
    pub kaiser_beta: f64,
    pub sharpness: f64,
}

impl Default for HkCrossoverConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            tap_count: 127,
            mode: HkBandMode::ThreeWay,
            crossover_hz: [250.0, 2_500.0, 8_000.0],
            transition_ratio: 0.35,
            shape: HkTransitionShape::HorbachKeeleSharp,
            kaiser_beta: 6.5,
            sharpness: 6.0,
        }
    }
}

impl HkCrossoverConfig {
    pub fn validate(&self) -> Result<(), HorbachKeeleError> {
        if !self.sample_rate_hz.is_finite()
            || !self.transition_ratio.is_finite()
            || !self.kaiser_beta.is_finite()
            || !self.sharpness.is_finite()
        {
            return Err(HorbachKeeleError::NonFiniteParameter);
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(HorbachKeeleError::InvalidSampleRate);
        }
        if self.tap_count < MIN_TAPS || self.tap_count > MAX_TAPS || self.tap_count % 2 == 0 {
            return Err(HorbachKeeleError::InvalidTapCount);
        }
        if !(MIN_TRANSITION_RATIO..=MAX_TRANSITION_RATIO).contains(&self.transition_ratio) {
            return Err(HorbachKeeleError::InvalidTransitionRatio);
        }
        if !(MIN_KAISER_BETA..=MAX_KAISER_BETA).contains(&self.kaiser_beta) {
            return Err(HorbachKeeleError::InvalidKaiserBeta);
        }
        if !(MIN_SHARPNESS..=MAX_SHARPNESS).contains(&self.sharpness) {
            return Err(HorbachKeeleError::InvalidSharpness);
        }

        let nyquist = self.sample_rate_hz * 0.5;
        let max_fc = nyquist * 0.92;
        let count = self.mode.crossover_count();
        let mut prev = 0.0;
        let mut idx = 0;
        while idx < count {
            let fc = self.crossover_hz[idx];
            if !fc.is_finite() {
                return Err(HorbachKeeleError::NonFiniteParameter);
            }
            if fc < MIN_CROSSOVER_HZ || fc > max_fc {
                return Err(HorbachKeeleError::InvalidCrossoverFrequency);
            }
            if idx > 0 && fc <= prev {
                return Err(HorbachKeeleError::UnorderedCrossoverFrequencies);
            }
            prev = fc;
            idx += 1;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandMixControl {
    pub gain_db: f64,
    pub muted: bool,
    pub solo: bool,
    pub invert_phase: bool,
}

impl Default for BandMixControl {
    fn default() -> Self {
        Self {
            gain_db: 0.0,
            muted: false,
            solo: false,
            invert_phase: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HkTelemetry {
    pub group_delay_samples: usize,
    pub group_delay_ms: f64,
    pub max_reconstruction_error: f64,
    pub sanitized_samples: u64,
    pub processed_samples: u64,
}

#[derive(Debug, Clone)]
pub struct HorbachKeeleCrossover {
    config: HkCrossoverConfig,
    half_len: usize,
    kernels: [[f64; MAX_TAPS]; MAX_BANDS],
    band_controls: [BandMixControl; MAX_BANDS],
    band_linear_gains: [f64; MAX_BANDS],
    ring: [f64; BUFFER_SIZE],
    write_pos: usize,
    sanitized_samples: u64,
    processed_samples: u64,
}

impl HorbachKeeleCrossover {
    pub fn new(config: HkCrossoverConfig) -> Result<Self, HorbachKeeleError> {
        config.validate()?;
        let mut instance = Self {
            config,
            half_len: (config.tap_count - 1) / 2,
            kernels: [[0.0; MAX_TAPS]; MAX_BANDS],
            band_controls: [BandMixControl::default(); MAX_BANDS],
            band_linear_gains: [1.0; MAX_BANDS],
            ring: [0.0; BUFFER_SIZE],
            write_pos: 0,
            sanitized_samples: 0,
            processed_samples: 0,
        };
        instance.synthesize_kernels();
        instance.refresh_effective_gains();
        Ok(instance)
    }

    pub fn config(&self) -> HkCrossoverConfig {
        self.config
    }

    pub fn update_config(&mut self, config: HkCrossoverConfig) -> Result<(), HorbachKeeleError> {
        config.validate()?;
        self.config = config;
        self.half_len = (config.tap_count - 1) / 2;
        self.synthesize_kernels();
        self.refresh_effective_gains();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.ring = [0.0; BUFFER_SIZE];
        self.write_pos = 0;
        self.sanitized_samples = 0;
        self.processed_samples = 0;
    }

    pub fn set_band_control(
        &mut self,
        band_idx: usize,
        control: BandMixControl,
    ) -> Result<(), HorbachKeeleError> {
        if band_idx >= self.config.mode.band_count() {
            return Err(HorbachKeeleError::InvalidBandIndex);
        }
        if !control.gain_db.is_finite() {
            return Err(HorbachKeeleError::NonFiniteParameter);
        }
        if !(-60.0..=24.0).contains(&control.gain_db) {
            return Err(HorbachKeeleError::InvalidGainDb);
        }
        self.band_controls[band_idx] = control;
        self.refresh_effective_gains();
        Ok(())
    }

    pub fn band_control(&self, band_idx: usize) -> Result<BandMixControl, HorbachKeeleError> {
        if band_idx >= self.config.mode.band_count() {
            return Err(HorbachKeeleError::InvalidBandIndex);
        }
        Ok(self.band_controls[band_idx])
    }

    pub fn band_kernel(&self, band_idx: usize) -> Result<&[f64], HorbachKeeleError> {
        if band_idx >= self.config.mode.band_count() {
            return Err(HorbachKeeleError::InvalidBandIndex);
        }
        Ok(&self.kernels[band_idx][..self.config.tap_count])
    }

    pub fn group_delay_samples(&self) -> usize {
        self.half_len
    }

    pub fn group_delay_ms(&self) -> f64 {
        (self.half_len as f64) * 1_000.0 / self.config.sample_rate_hz
    }

    pub fn process_sample_bands(&mut self, input: f32) -> [f32; MAX_BANDS] {
        let clean = if input.is_finite() {
            input as f64
        } else {
            self.sanitized_samples = self.sanitized_samples.saturating_add(1);
            0.0
        };
        self.ring[self.write_pos] = clean;

        let mut outputs = [0.0_f32; MAX_BANDS];
        let taps = self.config.tap_count;
        let bands = self.config.mode.band_count();

        let mut band = 0;
        while band < bands {
            let mut acc = 0.0_f64;
            let kernel = &self.kernels[band];
            let mut n = 0;
            while n < taps {
                let idx = self.write_pos.wrapping_sub(n) & BUFFER_MASK;
                acc += self.ring[idx] * kernel[n];
                n += 1;
            }
            outputs[band] = (acc * self.band_linear_gains[band]) as f32;
            band += 1;
        }

        self.write_pos = (self.write_pos + 1) & BUFFER_MASK;
        self.processed_samples = self.processed_samples.saturating_add(1);
        outputs
    }

    pub fn process_sample_sum(&mut self, input: f32) -> f32 {
        let bands = self.process_sample_bands(input);
        let count = self.config.mode.band_count();
        let mut sum = 0.0_f64;
        let mut idx = 0;
        while idx < count {
            sum += bands[idx] as f64;
            idx += 1;
        }
        sum as f32
    }

    pub fn process_block_sum(&mut self, input: &[f32], output: &mut [f32]) {
        let len = input.len().min(output.len());
        let mut idx = 0;
        while idx < len {
            output[idx] = self.process_sample_sum(input[idx]);
            idx += 1;
        }
    }

    pub fn process_block_bands(&mut self, input: &[f32], outputs: &mut [[f32; MAX_BANDS]]) {
        let len = input.len().min(outputs.len());
        let mut idx = 0;
        while idx < len {
            outputs[idx] = self.process_sample_bands(input[idx]);
            idx += 1;
        }
    }

    pub fn reconstruction_impulse_error(&self) -> f64 {
        let taps = self.config.tap_count;
        let bands = self.config.mode.band_count();
        let mut max_err = 0.0_f64;
        let mut n = 0;
        while n < taps {
            let mut sum = 0.0_f64;
            let mut b = 0;
            while b < bands {
                sum += self.kernels[b][n];
                b += 1;
            }
            let target = if n == self.half_len { 1.0 } else { 0.0 };
            let err = abs_f64(sum - target);
            if err > max_err {
                max_err = err;
            }
            n += 1;
        }
        max_err
    }

    pub fn magnitude_response(
        &self,
        band_idx: usize,
        freq_hz: f64,
    ) -> Result<f64, HorbachKeeleError> {
        if band_idx >= self.config.mode.band_count() {
            return Err(HorbachKeeleError::InvalidBandIndex);
        }
        if !freq_hz.is_finite() {
            return Err(HorbachKeeleError::NonFiniteParameter);
        }
        let nyquist = self.config.sample_rate_hz * 0.5;
        let clamped_hz = clamp_f64(freq_hz, 0.0, nyquist);
        let omega = 2.0 * PI * clamped_hz / self.config.sample_rate_hz;
        let center = self.half_len;
        let kernel = &self.kernels[band_idx];
        let mut acc = kernel[center];
        let mut k = 1;
        while k <= center {
            acc += 2.0 * kernel[center - k] * cos_f64(omega * (k as f64));
            k += 1;
        }
        Ok(abs_f64(acc))
    }

    pub fn magnitude_response_db(
        &self,
        band_idx: usize,
        freq_hz: f64,
    ) -> Result<f64, HorbachKeeleError> {
        let mag = self.magnitude_response(band_idx, freq_hz)?;
        if mag <= DB_FLOOR_LINEAR {
            Ok(DB_FLOOR)
        } else {
            Ok(20.0 * ln_f64(mag) / core::f64::consts::LN_10)
        }
    }

    pub fn telemetry(&self) -> HkTelemetry {
        HkTelemetry {
            group_delay_samples: self.half_len,
            group_delay_ms: self.group_delay_ms(),
            max_reconstruction_error: self.reconstruction_impulse_error(),
            sanitized_samples: self.sanitized_samples,
            processed_samples: self.processed_samples,
        }
    }

    fn synthesize_kernels(&mut self) {
        self.kernels = [[0.0; MAX_TAPS]; MAX_BANDS];
        let taps = self.config.tap_count;
        let center = self.half_len;
        let xover_count = self.config.mode.crossover_count();
        let mut lowpass_bank = [[0.0_f64; MAX_TAPS]; MAX_CROSSOVERS];

        let mut c = 0;
        while c < xover_count {
            let fc = self.config.crossover_hz[c];
            synthesize_lowpass_kernel(
                fc,
                self.config.sample_rate_hz,
                taps,
                self.config.transition_ratio,
                self.config.shape,
                self.config.kaiser_beta,
                self.config.sharpness,
                &mut lowpass_bank[c],
            );
            c += 1;
        }

        let mut n = 0;
        while n < taps {
            self.kernels[0][n] = lowpass_bank[0][n];
            n += 1;
        }

        let mut b = 1;
        while b < xover_count {
            let mut idx = 0;
            while idx < taps {
                self.kernels[b][idx] = lowpass_bank[b][idx] - lowpass_bank[b - 1][idx];
                idx += 1;
            }
            b += 1;
        }

        let top_band = xover_count;
        let mut idx = 0;
        while idx < taps {
            let delta = if idx == center { 1.0 } else { 0.0 };
            self.kernels[top_band][idx] = delta - lowpass_bank[xover_count - 1][idx];
            idx += 1;
        }
    }

    fn refresh_effective_gains(&mut self) {
        let bands = self.config.mode.band_count();
        let mut any_solo = false;
        let mut idx = 0;
        while idx < bands {
            if self.band_controls[idx].solo {
                any_solo = true;
                break;
            }
            idx += 1;
        }

        let mut b = 0;
        while b < bands {
            let ctrl = self.band_controls[b];
            let active = if any_solo { ctrl.solo } else { !ctrl.muted };
            if !active {
                self.band_linear_gains[b] = 0.0;
            } else {
                let lin = exp_f64(ctrl.gain_db * core::f64::consts::LN_10 / 20.0);
                self.band_linear_gains[b] = if ctrl.invert_phase { -lin } else { lin };
            }
            b += 1;
        }
    }
}

#[derive(Debug, Clone)]
pub struct HorbachKeeleCrossoverStereo {
    left: HorbachKeeleCrossover,
    right: HorbachKeeleCrossover,
}

impl HorbachKeeleCrossoverStereo {
    pub fn new(config: HkCrossoverConfig) -> Result<Self, HorbachKeeleError> {
        Ok(Self {
            left: HorbachKeeleCrossover::new(config)?,
            right: HorbachKeeleCrossover::new(config)?,
        })
    }

    pub fn update_config(&mut self, config: HkCrossoverConfig) -> Result<(), HorbachKeeleError> {
        self.left.update_config(config)?;
        self.right.update_config(config)?;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn set_band_control(
        &mut self,
        band_idx: usize,
        control: BandMixControl,
    ) -> Result<(), HorbachKeeleError> {
        self.left.set_band_control(band_idx, control)?;
        self.right.set_band_control(band_idx, control)?;
        Ok(())
    }

    pub fn process_frame_bands(
        &mut self,
        left_in: f32,
        right_in: f32,
    ) -> ([f32; MAX_BANDS], [f32; MAX_BANDS]) {
        (
            self.left.process_sample_bands(left_in),
            self.right.process_sample_bands(right_in),
        )
    }

    pub fn process_frame_sum(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        (
            self.left.process_sample_sum(left_in),
            self.right.process_sample_sum(right_in),
        )
    }

    pub fn telemetry_left(&self) -> HkTelemetry {
        self.left.telemetry()
    }

    pub fn telemetry_right(&self) -> HkTelemetry {
        self.right.telemetry()
    }
}

#[allow(clippy::too_many_arguments)]
fn synthesize_lowpass_kernel(
    fc_hz: f64,
    sample_rate_hz: f64,
    taps: usize,
    transition_ratio: f64,
    shape: HkTransitionShape,
    kaiser_beta: f64,
    sharpness: f64,
    out: &mut [f64; MAX_TAPS],
) {
    let center = (taps - 1) / 2;
    let nyquist = sample_rate_hz * 0.5;
    let omega_c = PI * clamp_f64(fc_hz / nyquist, 0.0, 1.0);
    let half_width = clamp_f64(omega_c * transition_ratio, PI / 256.0, PI * 0.45);
    let i0_beta = bessel_i0(kaiser_beta);

    let mut d = 0;
    while d <= center {
        let mut h = 0.0_f64;
        let mut k = 0;
        while k < SYNTH_GRID_BINS {
            let omega = PI * ((k as f64) + 0.5) / (SYNTH_GRID_BINS as f64);
            let target = hk_lowpass_target(omega, omega_c, half_width, shape, sharpness);
            h += target * cos_f64(omega * (d as f64));
            k += 1;
        }
        h /= SYNTH_GRID_BINS as f64;

        let ratio = if center == 0 {
            0.0
        } else {
            (d as f64) / (center as f64)
        };
        let window_arg = clamp_f64(1.0 - ratio * ratio, 0.0, 1.0);
        let win = if kaiser_beta <= 0.0 {
            1.0
        } else {
            bessel_i0(kaiser_beta * sqrt_f64(window_arg)) / i0_beta
        };
        let val = h * win;
        out[center - d] = val;
        out[center + d] = val;
        d += 1;
    }

    let mut sum = 0.0_f64;
    let mut n = 0;
    while n < taps {
        sum += out[n];
        n += 1;
    }
    if abs_f64(sum) > 1.0e-12 {
        let inv = 1.0 / sum;
        let mut idx = 0;
        while idx < taps {
            out[idx] *= inv;
            idx += 1;
        }
    }
}

fn hk_lowpass_target(
    omega: f64,
    omega_c: f64,
    half_width: f64,
    shape: HkTransitionShape,
    sharpness: f64,
) -> f64 {
    let x = (omega - omega_c) / half_width;
    if x <= -1.0 {
        return 1.0;
    }
    if x >= 1.0 {
        return 0.0;
    }
    match shape {
        HkTransitionShape::RaisedCosine => 0.5 * (1.0 - sin_f64(PI * 0.5 * x)),
        HkTransitionShape::CubicHermite => 0.5 * (1.0 - 1.5 * x + 0.5 * x * x * x),
        HkTransitionShape::QuinticSmooth => {
            let x2 = x * x;
            0.5 * (1.0 - x * (1.875 - x2 * (1.25 - 0.375 * x2)))
        }
        HkTransitionShape::HorbachKeeleSharp => {
            let s = sin_f64(PI * 0.5 * x);
            let mapped = x * (sharpness / (1.0 + (sharpness - 1.0) * (1.0 - s * s)));
            let denom = 1.0 + exp_f64(clamp_f64(sharpness * mapped, -40.0, 40.0));
            let base = 1.0 / denom;
            let edge_hi = 1.0 / (1.0 + exp_f64(clamp_f64(sharpness, -40.0, 40.0)));
            let edge_lo = 1.0 - edge_hi;
            let span = edge_lo - edge_hi;
            if span <= 1.0e-12 {
                0.5 * (1.0 - s)
            } else {
                clamp_f64((base - edge_hi) / span, 0.0, 1.0)
            }
        }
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
    if x <= 0.0 {
        return 0.0;
    }
    let mut guess = if x >= 1.0 { x * 0.5 } else { 1.0 };
    let mut i = 0;
    while i < 16 {
        guess = 0.5 * (guess + x / guess);
        i += 1;
    }
    guess
}

fn bessel_i0(x: f64) -> f64 {
    let ax = abs_f64(x);
    let half = ax * 0.5;
    let half_sq = half * half;
    let mut term = 1.0_f64;
    let mut sum = 1.0_f64;
    let mut k = 1_u32;
    while k < 32 {
        let kf = k as f64;
        term *= half_sq / (kf * kf);
        sum += term;
        if term < sum * 1.0e-15 {
            break;
        }
        k += 1;
    }
    sum
}

fn wrap_pi(mut x: f64) -> f64 {
    let two_pi = 2.0 * PI;
    let k = (x / two_pi) as i64;
    x -= (k as f64) * two_pi;
    if x > PI {
        x -= two_pi;
    } else if x < -PI {
        x += two_pi;
    }
    x
}

fn sin_f64(x: f64) -> f64 {
    let mut a = wrap_pi(x);
    let half_pi = PI * 0.5;
    if a > half_pi {
        a = PI - a;
    } else if a < -half_pi {
        a = -PI - a;
    }
    let a2 = a * a;
    let mut term = a;
    let mut sum = a;
    let mut k = 1_u32;
    while k <= 12 {
        let denom = ((2 * k) * (2 * k + 1)) as f64;
        term *= -a2 / denom;
        sum += term;
        k += 1;
    }
    sum
}

fn cos_f64(x: f64) -> f64 {
    sin_f64(x + PI * 0.5)
}

fn exp_f64(x: f64) -> f64 {
    let xc = clamp_f64(x, -80.0, 80.0);
    let mut shifts = 0_i32;
    let mut scaled = xc;
    while abs_f64(scaled) > 0.5 {
        scaled *= 0.5;
        shifts += 1;
    }
    let mut term = 1.0_f64;
    let mut sum = 1.0_f64;
    let mut k = 1_u32;
    while k <= 18 {
        term *= scaled / (k as f64);
        sum += term;
        k += 1;
    }
    let mut s = 0;
    while s < shifts {
        sum *= sum;
        s += 1;
    }
    sum
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return -100.0;
    }
    let mut v = x;
    let mut k = 0_i32;
    let ln2 = core::f64::consts::LN_2;
    while v > 1.5 {
        v *= 0.5;
        k += 1;
    }
    while v < 0.75 {
        v *= 2.0;
        k -= 1;
    }
    let t = (v - 1.0) / (v + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = t;
    let mut i = 1_u32;
    while i <= 20 {
        term *= t2;
        sum += term / ((2 * i + 1) as f64);
        i += 1;
    }
    (k as f64) * ln2 + 2.0 * sum
}

#[cfg(test)]
mod tests;
