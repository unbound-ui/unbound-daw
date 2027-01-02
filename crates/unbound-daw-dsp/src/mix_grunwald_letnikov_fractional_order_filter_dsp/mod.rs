#![cfg_attr(not(test), no_std)]

use core::fmt;

const DB_PER_OCT_PER_ORDER: f64 = 6.020_599_913_279_624;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CUTOFF_HZ: f64 = 5.0;
const MIN_SLOPE_DB_PER_OCT: f64 = 0.6;
const MAX_SLOPE_DB_PER_OCT: f64 = 18.061_799_739_838_872;
const MIN_SHELF_GAIN_DB: f64 = -24.0;
const MAX_SHELF_GAIN_DB: f64 = 24.0;
const MIN_OUTPUT_GAIN_DB: f64 = -24.0;
const MAX_OUTPUT_GAIN_DB: f64 = 24.0;
const MIN_MEMORY_ORDER: usize = 8;
const MAX_MEMORY_ORDER: usize = 256;
const DEFAULT_MEMORY_ORDER: usize = 128;
const MAX_INTEGER_STAGES: usize = 3;
const DENORMAL_THRESHOLD: f64 = 1.0e-30;
const FRACTIONAL_EPSILON: f64 = 1.0e-6;
const LN_2: f64 = core::f64::consts::LN_2;
const LOG10_E: f64 = core::f64::consts::LOG10_E;
const PI: f64 = core::f64::consts::PI;
const FRAC_PI_2: f64 = core::f64::consts::FRAC_PI_2;
const FRAC_PI_6: f64 = core::f64::consts::FRAC_PI_6;
const SQRT_2_OVER_2: f64 = core::f64::consts::FRAC_1_SQRT_2;
const SQRT_2: f64 = core::f64::consts::SQRT_2;
const SQRT_3: f64 = 1.732_050_807_568_877_2;
const TAN_PI_12: f64 = 0.267_949_192_431_122_7;

pub fn db_per_oct_per_order() -> f64 {
    DB_PER_OCT_PER_ORDER
}

pub fn min_sample_rate_hz() -> f64 {
    MIN_SAMPLE_RATE_HZ
}

pub fn max_sample_rate_hz() -> f64 {
    MAX_SAMPLE_RATE_HZ
}

pub fn min_cutoff_hz() -> f64 {
    MIN_CUTOFF_HZ
}

pub fn min_slope_db_per_oct() -> f64 {
    MIN_SLOPE_DB_PER_OCT
}

pub fn max_slope_db_per_oct() -> f64 {
    MAX_SLOPE_DB_PER_OCT
}

pub fn min_memory_order() -> usize {
    MIN_MEMORY_ORDER
}

pub fn max_memory_order() -> usize {
    MAX_MEMORY_ORDER
}

pub fn default_memory_order() -> usize {
    DEFAULT_MEMORY_ORDER
}

pub fn slope_db_per_oct_to_order(slope_db_per_oct: f64) -> f64 {
    slope_db_per_oct / DB_PER_OCT_PER_ORDER
}

pub fn order_to_slope_db_per_oct(alpha: f64) -> f64 {
    alpha * DB_PER_OCT_PER_ORDER
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SlopePreset {
    Db3PerOct,
    Db4Point5PerOct,
    Db6PerOct,
    Db9PerOct,
    Db12PerOct,
    Db15PerOct,
    Db18PerOct,
    CustomDbPerOct(f64),
}

impl SlopePreset {
    pub fn slope_db_per_oct(self) -> f64 {
        match self {
            Self::Db3PerOct => 0.5 * DB_PER_OCT_PER_ORDER,
            Self::Db4Point5PerOct => 0.75 * DB_PER_OCT_PER_ORDER,
            Self::Db6PerOct => 1.0 * DB_PER_OCT_PER_ORDER,
            Self::Db9PerOct => 1.5 * DB_PER_OCT_PER_ORDER,
            Self::Db12PerOct => 2.0 * DB_PER_OCT_PER_ORDER,
            Self::Db15PerOct => 2.5 * DB_PER_OCT_PER_ORDER,
            Self::Db18PerOct => 3.0 * DB_PER_OCT_PER_ORDER,
            Self::CustomDbPerOct(db) => db,
        }
    }

    pub fn fractional_order(self) -> f64 {
        slope_db_per_oct_to_order(self.slope_db_per_oct())
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Db3PerOct => "3分贝每倍频程",
            Self::Db4Point5PerOct => "4.5分贝每倍频程",
            Self::Db6PerOct => "6分贝每倍频程",
            Self::Db9PerOct => "9分贝每倍频程",
            Self::Db12PerOct => "12分贝每倍频程",
            Self::Db15PerOct => "15分贝每倍频程",
            Self::Db18PerOct => "18分贝每倍频程",
            Self::CustomDbPerOct(_) => "自定义连续斜率",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterMode {
    LowPass,
    HighPass,
    BandPass,
    LowShelf,
    HighShelf,
    Tilt,
    FractionalDifferentiator,
}

impl FilterMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LowPass => "分数阶低通",
            Self::HighPass => "分数阶高通",
            Self::BandPass => "分数阶带通",
            Self::LowShelf => "分数阶低频搁架",
            Self::HighShelf => "分数阶高频搁架",
            Self::Tilt => "分数阶倾斜均衡",
            Self::FractionalDifferentiator => "分数阶微分算子",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StereoProcessingMode {
    LinkedStereo,
    MidSide,
}

impl StereoProcessingMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LinkedStereo => "立体声联动",
            Self::MidSide => "中侧独立编解码",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlFilterError {
    InvalidSampleRate,
    InvalidCutoffFrequency,
    InvalidBandPassRange,
    InvalidSlopeDbPerOct,
    InvalidShelfGainDb,
    InvalidMemoryOrder,
    InvalidDryWet,
    InvalidOutputGainDb,
    InvalidQueryFrequency,
    BufferLengthMismatch,
}

impl GlFilterError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须为有限数值且位于允许范围内",
            Self::InvalidCutoffFrequency => "截止频率无效，必须大于最低下限且低于奈奎斯特频率",
            Self::InvalidBandPassRange => "带通频率范围无效，低频截止必须严格小于高频截止",
            Self::InvalidSlopeDbPerOct => "斜率无效，必须为有限数值且位于连续分数阶斜率范围内",
            Self::InvalidShelfGainDb => "搁架或倾斜增益无效，必须位于正负二十四分贝之间",
            Self::InvalidMemoryOrder => "短记忆截断阶数无效，必须位于八至二百五十六之间",
            Self::InvalidDryWet => "干湿比无效，必须位于零至一之间",
            Self::InvalidOutputGainDb => "输出增益无效，必须位于正负二十四分贝之间",
            Self::InvalidQueryFrequency => "频响查询频率无效，必须为正有限值且不高于奈奎斯特频率",
            Self::BufferLengthMismatch => "输入与输出音频缓冲区长度不一致",
        }
    }
}

impl fmt::Display for GlFilterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlFilterConfig {
    pub sample_rate_hz: f64,
    pub cutoff_hz: f64,
    pub high_cutoff_hz: f64,
    pub slope_db_per_oct: f64,
    pub mode: FilterMode,
    pub shelf_gain_db: f64,
    pub memory_order: usize,
    pub dry_wet: f64,
    pub output_gain_db: f64,
    pub stereo_mode: StereoProcessingMode,
    pub bypass: bool,
}

impl GlFilterConfig {
    pub fn from_preset(
        sample_rate_hz: f64,
        cutoff_hz: f64,
        preset: SlopePreset,
        mode: FilterMode,
    ) -> Self {
        let high_cutoff_hz = (cutoff_hz * 4.0).min(sample_rate_hz * 0.42);
        Self {
            sample_rate_hz,
            cutoff_hz,
            high_cutoff_hz,
            slope_db_per_oct: preset.slope_db_per_oct(),
            mode,
            shelf_gain_db: 0.0,
            memory_order: DEFAULT_MEMORY_ORDER,
            dry_wet: 1.0,
            output_gain_db: 0.0,
            stereo_mode: StereoProcessingMode::LinkedStereo,
            bypass: false,
        }
    }

    pub fn validate(&self) -> Result<(), GlFilterError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(GlFilterError::InvalidSampleRate);
        }
        let max_cutoff = self.sample_rate_hz * 0.45;
        if !self.cutoff_hz.is_finite()
            || self.cutoff_hz < MIN_CUTOFF_HZ
            || self.cutoff_hz > max_cutoff
        {
            return Err(GlFilterError::InvalidCutoffFrequency);
        }
        if self.mode == FilterMode::BandPass {
            if !self.high_cutoff_hz.is_finite()
                || self.high_cutoff_hz < MIN_CUTOFF_HZ
                || self.high_cutoff_hz > max_cutoff
                || self.cutoff_hz >= self.high_cutoff_hz
            {
                return Err(GlFilterError::InvalidBandPassRange);
            }
        }
        if !self.slope_db_per_oct.is_finite()
            || self.slope_db_per_oct < MIN_SLOPE_DB_PER_OCT
            || self.slope_db_per_oct > MAX_SLOPE_DB_PER_OCT
        {
            return Err(GlFilterError::InvalidSlopeDbPerOct);
        }
        if !self.shelf_gain_db.is_finite()
            || self.shelf_gain_db < MIN_SHELF_GAIN_DB
            || self.shelf_gain_db > MAX_SHELF_GAIN_DB
        {
            return Err(GlFilterError::InvalidShelfGainDb);
        }
        if self.memory_order < MIN_MEMORY_ORDER || self.memory_order > MAX_MEMORY_ORDER {
            return Err(GlFilterError::InvalidMemoryOrder);
        }
        if !self.dry_wet.is_finite() || self.dry_wet < 0.0 || self.dry_wet > 1.0 {
            return Err(GlFilterError::InvalidDryWet);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(GlFilterError::InvalidOutputGainDb);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrequencyResponsePoint {
    pub frequency_hz: f64,
    pub magnitude_linear: f64,
    pub magnitude_db: f64,
    pub phase_rad: f64,
    pub phase_deg: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlFilterTelemetry {
    pub processed_samples: u64,
    pub peak_input_linear: f64,
    pub peak_output_linear: f64,
    pub active_alpha: f64,
    pub integer_stages: usize,
    pub fractional_order: f64,
    pub dc_residual_weight: f64,
    pub non_finite_sanitized_count: u64,
}

#[derive(Clone, Copy, Debug)]
struct Complex64 {
    re: f64,
    im: f64,
}

impl Complex64 {
    const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    fn add(self, rhs: Self) -> Self {
        Self {
            re: self.re + rhs.re,
            im: self.im + rhs.im,
        }
    }

    fn sub(self, rhs: Self) -> Self {
        Self {
            re: self.re - rhs.re,
            im: self.im - rhs.im,
        }
    }

    fn mul(self, rhs: Self) -> Self {
        Self {
            re: self.re * rhs.re - self.im * rhs.im,
            im: self.re * rhs.im + self.im * rhs.re,
        }
    }

    fn div(self, rhs: Self) -> Self {
        let denom = rhs.re * rhs.re + rhs.im * rhs.im;
        if denom <= 1.0e-30 {
            return Self::new(0.0, 0.0);
        }
        Self {
            re: (self.re * rhs.re + self.im * rhs.im) / denom,
            im: (self.im * rhs.re - self.re * rhs.im) / denom,
        }
    }

    fn scale(self, s: f64) -> Self {
        Self {
            re: self.re * s,
            im: self.im * s,
        }
    }

    fn mag(self) -> f64 {
        sqrt_f64(self.re * self.re + self.im * self.im)
    }

    fn arg(self) -> f64 {
        atan2_f64(self.im, self.re)
    }
}

fn flush_denormal(x: f64) -> f64 {
    if !x.is_finite() || x.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if !x.is_finite() {
        return x;
    }
    let bits = x.to_bits();
    let approx_bits = (bits >> 1) + (0x3ff0_0000_0000_0000_u64 >> 1);
    let mut g = f64::from_bits(approx_bits);
    let mut i = 0usize;
    while i < 6 {
        g = 0.5 * (g + x / g);
        i += 1;
    }
    g
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return -1000.0;
    }
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i32;
    let mut exp = raw_exp - 1023;
    let mantissa_bits = (bits & 0x000f_ffff_ffff_ffff_u64) | 0x3ff0_0000_0000_0000_u64;
    let mut m = f64::from_bits(mantissa_bits);
    if m > SQRT_2 {
        m *= 0.5;
        exp += 1;
    } else if m < SQRT_2_OVER_2 {
        m *= 2.0;
        exp -= 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = t;
    let mut k = 3u32;
    while k <= 21 {
        term *= t2;
        sum += term / (k as f64);
        k += 2;
    }
    2.0 * sum + (exp as f64) * LN_2
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = x.clamp(-700.0, 700.0);
    let scaled = clamped / LN_2;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i32
    } else {
        (scaled - 0.5) as i32
    };
    let r = clamped - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut i = 1u32;
    while i <= 16 {
        term *= r / (i as f64);
        sum += term;
        i += 1;
    }
    let exp_bits = ((k + 1023) as u64) << 52;
    sum * f64::from_bits(exp_bits)
}

fn pow_f64(base: f64, exponent: f64) -> f64 {
    if base <= 0.0 {
        return 0.0;
    }
    if exponent == 0.0 {
        return 1.0;
    }
    if exponent == 1.0 {
        return base;
    }
    exp_f64(exponent * ln_f64(base))
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) * LOG10_E
}

fn db_to_linear(db: f64) -> f64 {
    pow_f64(10.0, db * 0.05)
}

fn linear_to_db(linear: f64) -> f64 {
    if linear <= 1.0e-15 {
        -300.0
    } else {
        20.0 * log10_f64(linear)
    }
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    let q_float = x / FRAC_PI_2;
    let q = if q_float >= 0.0 {
        (q_float + 0.5) as i64
    } else {
        (q_float - 0.5) as i64
    };
    let r = x - (q as f64) * FRAC_PI_2;
    let r2 = r * r;
    let mut s_term = r;
    let mut s_sum = r;
    let mut c_term = 1.0;
    let mut c_sum = 1.0;
    let mut k = 1u32;
    while k <= 8 {
        let d1 = (2 * k) as f64;
        let d2 = (2 * k + 1) as f64;
        c_term = -c_term * r2 / ((d1 - 1.0) * d1);
        c_sum += c_term;
        s_term = -s_term * r2 / (d1 * d2);
        s_sum += s_term;
        k += 1;
    }
    match q.rem_euclid(4) {
        0 => (s_sum, c_sum),
        1 => (c_sum, -s_sum),
        2 => (-s_sum, -c_sum),
        _ => (-c_sum, s_sum),
    }
}

fn atan_unit(z: f64) -> f64 {
    let (u, offset) = if z > TAN_PI_12 {
        ((SQRT_3 * z - 1.0) / (SQRT_3 + z), FRAC_PI_6)
    } else {
        (z, 0.0)
    };
    let u2 = u * u;
    let mut term = u;
    let mut sum = u;
    let mut k = 1u32;
    while k <= 10 {
        term = -term * u2;
        sum += term / ((2 * k + 1) as f64);
        k += 1;
    }
    offset + sum
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    if x == 0.0 && y == 0.0 {
        return 0.0;
    }
    let ax = x.abs();
    let ay = y.abs();
    let base = if ay <= ax {
        atan_unit(ay / ax)
    } else {
        FRAC_PI_2 - atan_unit(ax / ay)
    };
    if x >= 0.0 {
        if y >= 0.0 { base } else { -base }
    } else if y >= 0.0 {
        PI - base
    } else {
        -(PI - base)
    }
}

pub fn compute_grunwald_letnikov_weights(alpha: f64, out: &mut [f64]) -> f64 {
    if out.is_empty() {
        return 0.0;
    }
    out[0] = 1.0;
    let mut sum = 1.0;
    let mut j = 1usize;
    while j < out.len() {
        let prev = out[j - 1];
        let w = prev * (1.0 - (alpha + 1.0) / (j as f64));
        out[j] = w;
        sum += w;
        j += 1;
    }
    sum
}

#[derive(Clone, Debug)]
struct GlStageBank {
    integer_stages: usize,
    fractional_order: f64,
    has_fractional_stage: bool,
    memory_order: usize,
    integer_lambda: f64,
    fractional_lambda: f64,
    fractional_dc_residual: f64,
    gl_weights: [f64; MAX_MEMORY_ORDER + 1],
    integer_state: [f64; MAX_INTEGER_STAGES],
    fractional_ring: [f64; MAX_MEMORY_ORDER],
    ring_head: usize,
}

impl GlStageBank {
    fn new(sample_rate_hz: f64, cutoff_hz: f64, total_alpha: f64, memory_order: usize) -> Self {
        let mut bank = Self {
            integer_stages: 0,
            fractional_order: 0.0,
            has_fractional_stage: false,
            memory_order,
            integer_lambda: 0.0,
            fractional_lambda: 0.0,
            fractional_dc_residual: 0.0,
            gl_weights: [0.0; MAX_MEMORY_ORDER + 1],
            integer_state: [0.0; MAX_INTEGER_STAGES],
            fractional_ring: [0.0; MAX_MEMORY_ORDER],
            ring_head: 0,
        };
        bank.configure(sample_rate_hz, cutoff_hz, total_alpha, memory_order);
        bank
    }

    fn configure(
        &mut self,
        sample_rate_hz: f64,
        cutoff_hz: f64,
        total_alpha: f64,
        memory_order: usize,
    ) {
        let clamped_alpha = total_alpha.clamp(0.05, 3.0);
        let mut int_stages = clamped_alpha as usize;
        let mut frac = clamped_alpha - (int_stages as f64);
        if frac > 1.0 - FRACTIONAL_EPSILON && int_stages < MAX_INTEGER_STAGES {
            int_stages += 1;
            frac = 0.0;
        }
        if int_stages > MAX_INTEGER_STAGES {
            int_stages = MAX_INTEGER_STAGES;
            frac = 0.0;
        }
        let has_frac = frac >= FRACTIONAL_EPSILON;
        self.integer_stages = int_stages;
        self.fractional_order = if has_frac { frac } else { 0.0 };
        self.has_fractional_stage = has_frac;
        self.memory_order = memory_order.clamp(MIN_MEMORY_ORDER, MAX_MEMORY_ORDER);

        let (sin_half, _) = sin_cos_f64(PI * cutoff_hz / sample_rate_hz);
        let omega_mag = (2.0 * sin_half).max(1.0e-9);
        self.integer_lambda = omega_mag;
        self.fractional_lambda = if has_frac {
            pow_f64(omega_mag, frac)
        } else {
            1.0
        };

        let mut i = 0usize;
        while i <= MAX_MEMORY_ORDER {
            self.gl_weights[i] = 0.0;
            i += 1;
        }
        if has_frac {
            self.fractional_dc_residual =
                compute_grunwald_letnikov_weights(frac, &mut self.gl_weights[..=self.memory_order]);
        } else {
            self.gl_weights[0] = 1.0;
            self.gl_weights[1] = -1.0;
            self.fractional_dc_residual = 0.0;
        }
    }

    fn reset(&mut self) {
        self.integer_state = [0.0; MAX_INTEGER_STAGES];
        self.fractional_ring = [0.0; MAX_MEMORY_ORDER];
        self.ring_head = 0;
    }

    fn process_fractional_lp_core(&mut self, input: f64) -> f64 {
        let mut hist_sum = 0.0;
        let len = self.memory_order;
        let mut j = 1usize;
        while j <= len {
            let idx = (self.ring_head + len - j) % len;
            hist_sum += self.gl_weights[j] * self.fractional_ring[idx];
            j += 1;
        }
        let denom = 1.0 + self.fractional_lambda;
        let num = (self.fractional_lambda + self.fractional_dc_residual) * input - hist_sum;
        let y = flush_denormal(num / denom);
        self.fractional_ring[self.ring_head] = y;
        self.ring_head = (self.ring_head + 1) % len;
        y
    }

    fn process_lowpass(&mut self, input: f64) -> f64 {
        let mut sig = input;
        let a = self.integer_lambda / (1.0 + self.integer_lambda);
        let b = 1.0 / (1.0 + self.integer_lambda);
        let mut s = 0usize;
        while s < self.integer_stages {
            let y = flush_denormal(a * sig + b * self.integer_state[s]);
            self.integer_state[s] = y;
            sig = y;
            s += 1;
        }
        if self.has_fractional_stage {
            sig = self.process_fractional_lp_core(sig);
        }
        sig
    }

    fn process_highpass(&mut self, input: f64) -> f64 {
        let mut sig = input;
        let a = self.integer_lambda / (1.0 + self.integer_lambda);
        let b = 1.0 / (1.0 + self.integer_lambda);
        let mut s = 0usize;
        while s < self.integer_stages {
            let lp = flush_denormal(a * sig + b * self.integer_state[s]);
            self.integer_state[s] = lp;
            sig = flush_denormal(sig - lp);
            s += 1;
        }
        if self.has_fractional_stage {
            let lp = self.process_fractional_lp_core(sig);
            sig = flush_denormal(sig - lp);
        }
        sig
    }

    fn process_fractional_diff(&mut self, input: f64) -> f64 {
        let len = self.memory_order;
        let mut acc = self.gl_weights[0] * input;
        let mut j = 1usize;
        while j <= len {
            let idx = (self.ring_head + len - j) % len;
            acc += self.gl_weights[j] * self.fractional_ring[idx];
            j += 1;
        }
        self.fractional_ring[self.ring_head] = flush_denormal(input);
        self.ring_head = (self.ring_head + 1) % len;
        let scale = if self.has_fractional_stage {
            self.fractional_lambda
        } else {
            self.integer_lambda
        };
        flush_denormal(acc / scale)
    }

    fn integer_lp_response(&self, omega: f64) -> Complex64 {
        let (s, c) = sin_cos_f64(omega);
        let z_inv = Complex64::new(c, -s);
        let num = Complex64::new(self.integer_lambda, 0.0);
        let den = Complex64::new(1.0 + self.integer_lambda, 0.0).sub(z_inv);
        num.div(den)
    }

    fn fractional_lp_response(&self, omega: f64) -> Complex64 {
        let mut den = Complex64::new(1.0 + self.fractional_lambda, 0.0);
        let mut j = 1usize;
        while j <= self.memory_order {
            let (s, c) = sin_cos_f64(omega * (j as f64));
            let term = Complex64::new(c, -s).scale(self.gl_weights[j]);
            den = den.add(term);
            j += 1;
        }
        let num = Complex64::new(self.fractional_lambda + self.fractional_dc_residual, 0.0);
        num.div(den)
    }

    fn lowpass_response(&self, omega: f64) -> Complex64 {
        let mut h = Complex64::new(1.0, 0.0);
        let int_h = self.integer_lp_response(omega);
        let mut s = 0usize;
        while s < self.integer_stages {
            h = h.mul(int_h);
            s += 1;
        }
        if self.has_fractional_stage {
            h = h.mul(self.fractional_lp_response(omega));
        }
        h
    }

    fn highpass_response(&self, omega: f64) -> Complex64 {
        let one = Complex64::new(1.0, 0.0);
        let mut h = one;
        let int_hp = one.sub(self.integer_lp_response(omega));
        let mut s = 0usize;
        while s < self.integer_stages {
            h = h.mul(int_hp);
            s += 1;
        }
        if self.has_fractional_stage {
            let frac_hp = one.sub(self.fractional_lp_response(omega));
            h = h.mul(frac_hp);
        }
        h
    }

    fn diff_response(&self, omega: f64) -> Complex64 {
        let mut sum = Complex64::new(self.gl_weights[0], 0.0);
        let mut j = 1usize;
        while j <= self.memory_order {
            let (s, c) = sin_cos_f64(omega * (j as f64));
            sum = sum.add(Complex64::new(c, -s).scale(self.gl_weights[j]));
            j += 1;
        }
        let scale = if self.has_fractional_stage {
            self.fractional_lambda
        } else {
            self.integer_lambda
        };
        sum.scale(1.0 / scale)
    }
}

#[derive(Clone, Debug)]
pub struct GrunwaldLetnikovMonoFilter {
    config: GlFilterConfig,
    primary: GlStageBank,
    secondary: GlStageBank,
    output_gain_linear: f64,
    shelf_low_gain: f64,
    shelf_high_gain: f64,
    processed_samples: u64,
    peak_input_linear: f64,
    peak_output_linear: f64,
    non_finite_sanitized_count: u64,
}

impl GrunwaldLetnikovMonoFilter {
    pub fn new(config: GlFilterConfig) -> Result<Self, GlFilterError> {
        config.validate()?;
        let alpha = slope_db_per_oct_to_order(config.slope_db_per_oct);
        let primary = GlStageBank::new(
            config.sample_rate_hz,
            config.cutoff_hz,
            alpha,
            config.memory_order,
        );
        let secondary_cutoff = if config.mode == FilterMode::BandPass {
            config.high_cutoff_hz
        } else {
            config.cutoff_hz
        };
        let secondary = GlStageBank::new(
            config.sample_rate_hz,
            secondary_cutoff,
            alpha,
            config.memory_order,
        );
        let (shelf_low_gain, shelf_high_gain) =
            compute_shelf_gains(config.mode, config.shelf_gain_db);
        Ok(Self {
            config,
            primary,
            secondary,
            output_gain_linear: db_to_linear(config.output_gain_db),
            shelf_low_gain,
            shelf_high_gain,
            processed_samples: 0,
            peak_input_linear: 0.0,
            peak_output_linear: 0.0,
            non_finite_sanitized_count: 0,
        })
    }

    pub fn from_preset(
        sample_rate_hz: f64,
        cutoff_hz: f64,
        preset: SlopePreset,
        mode: FilterMode,
    ) -> Result<Self, GlFilterError> {
        Self::new(GlFilterConfig::from_preset(
            sample_rate_hz,
            cutoff_hz,
            preset,
            mode,
        ))
    }

    pub fn reconfigure(&mut self, config: GlFilterConfig) -> Result<(), GlFilterError> {
        config.validate()?;
        let alpha = slope_db_per_oct_to_order(config.slope_db_per_oct);
        self.primary.configure(
            config.sample_rate_hz,
            config.cutoff_hz,
            alpha,
            config.memory_order,
        );
        let secondary_cutoff = if config.mode == FilterMode::BandPass {
            config.high_cutoff_hz
        } else {
            config.cutoff_hz
        };
        self.secondary.configure(
            config.sample_rate_hz,
            secondary_cutoff,
            alpha,
            config.memory_order,
        );
        let (low_g, high_g) = compute_shelf_gains(config.mode, config.shelf_gain_db);
        self.shelf_low_gain = low_g;
        self.shelf_high_gain = high_g;
        self.output_gain_linear = db_to_linear(config.output_gain_db);
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.primary.reset();
        self.secondary.reset();
        self.processed_samples = 0;
        self.peak_input_linear = 0.0;
        self.peak_output_linear = 0.0;
        self.non_finite_sanitized_count = 0;
    }

    pub fn config(&self) -> GlFilterConfig {
        self.config
    }

    pub fn gl_weights(&self) -> &[f64] {
        &self.primary.gl_weights[..=self.primary.memory_order]
    }

    pub fn process_sample(&mut self, sample: f64) -> f64 {
        let clean_in = if sample.is_finite() {
            sample
        } else {
            self.non_finite_sanitized_count += 1;
            0.0
        };
        let in_abs = clean_in.abs();
        if in_abs > self.peak_input_linear {
            self.peak_input_linear = in_abs;
        }
        self.processed_samples += 1;

        if self.config.bypass {
            if in_abs > self.peak_output_linear {
                self.peak_output_linear = in_abs;
            }
            return clean_in;
        }

        let wet = match self.config.mode {
            FilterMode::LowPass => self.primary.process_lowpass(clean_in),
            FilterMode::HighPass => self.primary.process_highpass(clean_in),
            FilterMode::BandPass => {
                let hp = self.primary.process_highpass(clean_in);
                self.secondary.process_lowpass(hp)
            }
            FilterMode::LowShelf | FilterMode::HighShelf | FilterMode::Tilt => {
                let lp = self.primary.process_lowpass(clean_in);
                let comp = clean_in - lp;
                self.shelf_low_gain * lp + self.shelf_high_gain * comp
            }
            FilterMode::FractionalDifferentiator => self.primary.process_fractional_diff(clean_in),
        };

        let mixed = clean_in * (1.0 - self.config.dry_wet) + wet * self.config.dry_wet;
        let out = flush_denormal(mixed * self.output_gain_linear);
        let out_abs = out.abs();
        if out_abs > self.peak_output_linear {
            self.peak_output_linear = out_abs;
        }
        out
    }

    pub fn process_block_in_place(&mut self, buffer: &mut [f64]) {
        let mut i = 0usize;
        while i < buffer.len() {
            buffer[i] = self.process_sample(buffer[i]);
            i += 1;
        }
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), GlFilterError> {
        if input.len() != output.len() {
            return Err(GlFilterError::BufferLengthMismatch);
        }
        let mut i = 0usize;
        while i < input.len() {
            output[i] = self.process_sample(input[i]);
            i += 1;
        }
        Ok(())
    }

    pub fn frequency_response(
        &self,
        freq_hz: f64,
    ) -> Result<FrequencyResponsePoint, GlFilterError> {
        let nyquist = self.config.sample_rate_hz * 0.5;
        if !freq_hz.is_finite() || freq_hz <= 0.0 || freq_hz > nyquist {
            return Err(GlFilterError::InvalidQueryFrequency);
        }
        if self.config.bypass {
            return Ok(FrequencyResponsePoint {
                frequency_hz: freq_hz,
                magnitude_linear: 1.0,
                magnitude_db: 0.0,
                phase_rad: 0.0,
                phase_deg: 0.0,
            });
        }
        let omega = 2.0 * PI * freq_hz / self.config.sample_rate_hz;
        let one = Complex64::new(1.0, 0.0);
        let wet_h = match self.config.mode {
            FilterMode::LowPass => self.primary.lowpass_response(omega),
            FilterMode::HighPass => self.primary.highpass_response(omega),
            FilterMode::BandPass => self
                .primary
                .highpass_response(omega)
                .mul(self.secondary.lowpass_response(omega)),
            FilterMode::LowShelf | FilterMode::HighShelf | FilterMode::Tilt => {
                let lp = self.primary.lowpass_response(omega);
                let comp = one.sub(lp);
                lp.scale(self.shelf_low_gain)
                    .add(comp.scale(self.shelf_high_gain))
            }
            FilterMode::FractionalDifferentiator => self.primary.diff_response(omega),
        };
        let mixed = one
            .scale(1.0 - self.config.dry_wet)
            .add(wet_h.scale(self.config.dry_wet))
            .scale(self.output_gain_linear);
        let mag = mixed.mag();
        let phase_rad = mixed.arg();
        Ok(FrequencyResponsePoint {
            frequency_hz: freq_hz,
            magnitude_linear: mag,
            magnitude_db: linear_to_db(mag),
            phase_rad,
            phase_deg: phase_rad * (180.0 / PI),
        })
    }

    pub fn measured_slope_db_per_oct(&self, f1_hz: f64, f2_hz: f64) -> Result<f64, GlFilterError> {
        let p1 = self.frequency_response(f1_hz)?;
        let p2 = self.frequency_response(f2_hz)?;
        if f1_hz >= f2_hz {
            return Err(GlFilterError::InvalidQueryFrequency);
        }
        let octaves = ln_f64(f2_hz / f1_hz) / LN_2;
        if octaves <= 1.0e-9 {
            return Err(GlFilterError::InvalidQueryFrequency);
        }
        Ok((p2.magnitude_db - p1.magnitude_db) / octaves)
    }

    pub fn telemetry(&self) -> GlFilterTelemetry {
        GlFilterTelemetry {
            processed_samples: self.processed_samples,
            peak_input_linear: self.peak_input_linear,
            peak_output_linear: self.peak_output_linear,
            active_alpha: slope_db_per_oct_to_order(self.config.slope_db_per_oct),
            integer_stages: self.primary.integer_stages,
            fractional_order: self.primary.fractional_order,
            dc_residual_weight: self.primary.fractional_dc_residual,
            non_finite_sanitized_count: self.non_finite_sanitized_count,
        }
    }
}

fn compute_shelf_gains(mode: FilterMode, shelf_gain_db: f64) -> (f64, f64) {
    match mode {
        FilterMode::LowShelf => (db_to_linear(shelf_gain_db), 1.0),
        FilterMode::HighShelf => (1.0, db_to_linear(shelf_gain_db)),
        FilterMode::Tilt => (
            db_to_linear(-0.5 * shelf_gain_db),
            db_to_linear(0.5 * shelf_gain_db),
        ),
        _ => (1.0, 1.0),
    }
}

#[derive(Clone, Debug)]
pub struct GrunwaldLetnikovStereoFilter {
    left_or_mid: GrunwaldLetnikovMonoFilter,
    right_or_side: GrunwaldLetnikovMonoFilter,
}

impl GrunwaldLetnikovStereoFilter {
    pub fn new(config: GlFilterConfig) -> Result<Self, GlFilterError> {
        let left_or_mid = GrunwaldLetnikovMonoFilter::new(config)?;
        let right_or_side = GrunwaldLetnikovMonoFilter::new(config)?;
        Ok(Self {
            left_or_mid,
            right_or_side,
        })
    }

    pub fn from_preset(
        sample_rate_hz: f64,
        cutoff_hz: f64,
        preset: SlopePreset,
        mode: FilterMode,
    ) -> Result<Self, GlFilterError> {
        Self::new(GlFilterConfig::from_preset(
            sample_rate_hz,
            cutoff_hz,
            preset,
            mode,
        ))
    }

    pub fn reconfigure(&mut self, config: GlFilterConfig) -> Result<(), GlFilterError> {
        self.left_or_mid.reconfigure(config)?;
        self.right_or_side.reconfigure(config)?;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left_or_mid.reset();
        self.right_or_side.reset();
    }

    pub fn config(&self) -> GlFilterConfig {
        self.left_or_mid.config()
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        match self.left_or_mid.config().stereo_mode {
            StereoProcessingMode::LinkedStereo => (
                self.left_or_mid.process_sample(left),
                self.right_or_side.process_sample(right),
            ),
            StereoProcessingMode::MidSide => {
                let mid_in = 0.5 * (left + right);
                let side_in = 0.5 * (left - right);
                let mid_out = self.left_or_mid.process_sample(mid_in);
                let side_out = self.right_or_side.process_sample(side_in);
                (mid_out + side_out, mid_out - side_out)
            }
        }
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), GlFilterError> {
        if left.len() != right.len() {
            return Err(GlFilterError::BufferLengthMismatch);
        }
        let mut i = 0usize;
        while i < left.len() {
            let (l, r) = self.process_frame(left[i], right[i]);
            left[i] = l;
            right[i] = r;
            i += 1;
        }
        Ok(())
    }

    pub fn frequency_response(
        &self,
        freq_hz: f64,
    ) -> Result<FrequencyResponsePoint, GlFilterError> {
        self.left_or_mid.frequency_response(freq_hz)
    }

    pub fn telemetry(&self) -> (GlFilterTelemetry, GlFilterTelemetry) {
        (self.left_or_mid.telemetry(), self.right_or_side.telemetry())
    }
}

#[cfg(test)]
mod tests;
