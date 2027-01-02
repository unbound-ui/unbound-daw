#![cfg_attr(not(test), no_std)]

use core::f64::consts::{FRAC_PI_2, LN_2, PI, TAU};
use core::fmt;

const LN_10: f64 = 2.302_585_092_994_046;
const ADAA_EPS: f64 = 1.0e-5;
const MIN_SAMPLE_RATE: f64 = 8_000.0;
const MAX_SAMPLE_RATE: f64 = 768_000.0;
const MIN_DRIVE_DB: f64 = -24.0;
const MAX_DRIVE_DB: f64 = 36.0;
const MIN_THRESHOLD: f64 = 0.05;
const MAX_THRESHOLD: f64 = 4.0;
const MIN_HARMONIC_GAIN: f64 = -2.0;
const MAX_HARMONIC_GAIN: f64 = 2.0;
const MAX_OUTPUT_TRIM: f64 = 4.0;
const MAX_STAGES: u8 = 6;
const BUCHLA_GAINS: [f64; 5] = [1.0, 2.15, 3.3, 4.65, 6.2];
const BUCHLA_BIASES: [f64; 5] = [0.0, 0.22, -0.22, 0.48, -0.48];
const BUCHLA_WEIGHTS: [f64; 5] = [1.0, -0.82, 0.82, -0.68, 0.68];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WavefolderError {
    InvalidSampleRate,
    InvalidDrive,
    InvalidThreshold,
    InvalidMix,
    InvalidAsymmetry,
    InvalidHarmonicGain,
    InvalidCutoff,
    InvalidStages,
    InvalidOutputTrim,
    InvalidBlend,
    NonFiniteInput,
    ChannelMismatch,
}

impl WavefolderError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 至 768000 Hz 之间",
            Self::InvalidDrive => "驱动增益必须为有限值且位于 -24 至 36 dB 之间",
            Self::InvalidThreshold => "折叠阈值必须为有限值且位于 0.05 至 4.0 之间",
            Self::InvalidMix => "干湿比必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidAsymmetry => "非对称偏置必须为有限值且位于 -1.0 至 1.0 之间",
            Self::InvalidHarmonicGain => "谐波权重必须为有限值且位于 -2.0 至 2.0 之间",
            Self::InvalidCutoff => "直流阻隔截止频率必须为有限正数且低于奈奎斯特频率",
            Self::InvalidStages => "折叠级数必须在 1 至 6 之间",
            Self::InvalidOutputTrim => "输出补偿增益必须为有限值且位于 0.0 至 4.0 之间",
            Self::InvalidBlend => "切比雪夫混合比例必须为有限值且位于 0.0 至 1.0 之间",
            Self::NonFiniteInput => "输入采样值包含非有限数",
            Self::ChannelMismatch => "左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for WavefolderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FoldTopology {
    BuchlaParallel,
    TriangleFold,
    SineFold,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BuchlaChebyshevConfig {
    pub sample_rate: f64,
    pub drive_db: f64,
    pub fold_topology: FoldTopology,
    pub fold_stages: u8,
    pub fold_threshold: f64,
    pub asymmetry: f64,
    pub even_gain: f64,
    pub odd_gain: f64,
    pub harmonic_weights: [f64; 7],
    pub chebyshev_blend: f64,
    pub wet_mix: f64,
    pub output_trim: f64,
    pub dc_block_hz: f64,
    pub adaa_enabled: bool,
    pub remove_chebyshev_dc: bool,
}

impl Default for BuchlaChebyshevConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            drive_db: 6.0,
            fold_topology: FoldTopology::BuchlaParallel,
            fold_stages: 5,
            fold_threshold: 0.75,
            asymmetry: 0.0,
            even_gain: 0.35,
            odd_gain: 0.5,
            harmonic_weights: [0.65, 0.55, 0.45, 0.25, 0.2, 0.12, 0.08],
            chebyshev_blend: 0.5,
            wet_mix: 1.0,
            output_trim: 0.9,
            dc_block_hz: 18.0,
            adaa_enabled: true,
            remove_chebyshev_dc: true,
        }
    }
}

impl BuchlaChebyshevConfig {
    pub fn validate(&self) -> Result<(), WavefolderError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE
            || self.sample_rate > MAX_SAMPLE_RATE
        {
            return Err(WavefolderError::InvalidSampleRate);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(WavefolderError::InvalidDrive);
        }
        if !self.fold_threshold.is_finite()
            || self.fold_threshold < MIN_THRESHOLD
            || self.fold_threshold > MAX_THRESHOLD
        {
            return Err(WavefolderError::InvalidThreshold);
        }
        if !self.fold_stages_valid() {
            return Err(WavefolderError::InvalidStages);
        }
        if !self.asymmetry.is_finite() || self.asymmetry < -1.0 || self.asymmetry > 1.0 {
            return Err(WavefolderError::InvalidAsymmetry);
        }
        if !is_valid_harmonic_gain(self.even_gain) || !is_valid_harmonic_gain(self.odd_gain) {
            return Err(WavefolderError::InvalidHarmonicGain);
        }
        let mut idx = 0usize;
        while idx < self.harmonic_weights.len() {
            if !is_valid_harmonic_gain(self.harmonic_weights[idx]) {
                return Err(WavefolderError::InvalidHarmonicGain);
            }
            idx += 1;
        }
        if !self.chebyshev_blend.is_finite()
            || self.chebyshev_blend < 0.0
            || self.chebyshev_blend > 1.0
        {
            return Err(WavefolderError::InvalidBlend);
        }
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(WavefolderError::InvalidMix);
        }
        if !self.output_trim.is_finite()
            || self.output_trim < 0.0
            || self.output_trim > MAX_OUTPUT_TRIM
        {
            return Err(WavefolderError::InvalidOutputTrim);
        }
        if !self.dc_block_hz.is_finite()
            || self.dc_block_hz < 0.0
            || self.dc_block_hz >= self.sample_rate * 0.45
        {
            return Err(WavefolderError::InvalidCutoff);
        }
        Ok(())
    }

    fn fold_stages_valid(&self) -> bool {
        self.fold_stages >= 1 && self.fold_stages <= MAX_STAGES
    }
}

#[inline]
fn is_valid_harmonic_gain(v: f64) -> bool {
    v.is_finite() && (MIN_HARMONIC_GAIN..=MAX_HARMONIC_GAIN).contains(&v)
}

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
fn floor_f64(x: f64) -> f64 {
    if x >= 4_503_599_627_370_496.0 || x <= -4_503_599_627_370_496.0 {
        return x;
    }
    let truncated = (x as i64) as f64;
    if truncated > x {
        truncated - 1.0
    } else {
        truncated
    }
}

#[inline]
fn round_to_i64(x: f64) -> i64 {
    if x >= 0.0 {
        (x + 0.5) as i64
    } else {
        (x - 0.5) as i64
    }
}

#[inline]
fn sin_f64(x: f64) -> f64 {
    let k = floor_f64((x + PI) / TAU);
    let r = x - k * TAU;
    let y = if r > FRAC_PI_2 {
        PI - r
    } else if r < -FRAC_PI_2 {
        -PI - r
    } else {
        r
    };
    let y2 = y * y;
    let p = 1.0 / 1_307_674_368_000.0;
    let p = p * y2 - 1.0 / 6_227_020_800.0;
    let p = p * y2 + 1.0 / 39_916_800.0;
    let p = p * y2 - 1.0 / 362_880.0;
    let p = p * y2 + 1.0 / 5_040.0;
    let p = p * y2 - 1.0 / 120.0;
    let p = p * y2 + 1.0 / 6.0;
    let p = p * y2 - 1.0;
    -y * p
}

#[inline]
fn cos_f64(x: f64) -> f64 {
    sin_f64(x + FRAC_PI_2)
}

#[inline]
fn exp_f64(x: f64) -> f64 {
    if x > 709.0 {
        return f64::MAX;
    }
    if x < -745.0 {
        return 0.0;
    }
    let k = round_to_i64(x / LN_2);
    let r = x - (k as f64) * LN_2;
    let p = 1.0 / 40_320.0;
    let p = p * r + 1.0 / 5_040.0;
    let p = p * r + 1.0 / 720.0;
    let p = p * r + 1.0 / 120.0;
    let p = p * r + 1.0 / 24.0;
    let p = p * r + 1.0 / 6.0;
    let p = p * r + 0.5;
    let p = p * r + 1.0;
    let p = p * r + 1.0;
    let exp_bits = k + 1023;
    if exp_bits <= 0 {
        return 0.0;
    }
    if exp_bits >= 2047 {
        return f64::MAX;
    }
    let scale = f64::from_bits((exp_bits as u64) << 52);
    p * scale
}

#[inline]
fn ln1p_nonneg(u: f64) -> f64 {
    let t = u / (u + 2.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = term;
    let mut n = 3usize;
    while n <= 17 {
        term *= t2;
        sum += term / (n as f64);
        n += 2;
    }
    2.0 * sum
}

#[inline]
fn tanh_f64(x: f64) -> f64 {
    let ax = abs_f64(x);
    if ax > 20.0 {
        return if x < 0.0 { -1.0 } else { 1.0 };
    }
    let e = exp_f64(-2.0 * ax);
    let mag = (1.0 - e) / (1.0 + e);
    if x < 0.0 { -mag } else { mag }
}

#[inline]
fn ln_cosh_f64(x: f64) -> f64 {
    let ax = abs_f64(x);
    if ax > 20.0 {
        return ax - LN_2;
    }
    ax + ln1p_nonneg(exp_f64(-2.0 * ax)) - LN_2
}

#[inline]
fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * (LN_10 / 20.0))
}

#[inline]
fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let approx = (bits >> 1) + 0x1ff8_0000_0000_0000;
    let mut g = f64::from_bits(approx);
    let mut iter = 0usize;
    while iter < 6 {
        g = 0.5 * (g + x / g);
        iter += 1;
    }
    g
}

#[inline]
fn triangle_fold(x: f64) -> f64 {
    let s = x + 1.0;
    let q = floor_f64(s * 0.25);
    let u = s - 4.0 * q;
    if u <= 2.0 { u - 1.0 } else { 3.0 - u }
}

#[inline]
fn triangle_fold_antideriv(x: f64) -> f64 {
    let s = x + 1.0;
    let q = floor_f64(s * 0.25);
    let u = s - 4.0 * q;
    if u <= 2.0 {
        0.5 * u * u - u
    } else {
        3.0 * u - 0.5 * u * u - 4.0
    }
}

#[inline]
fn buchla_parallel_eval(x: f64, stages: u8, threshold: f64) -> f64 {
    let inv_t = 1.0 / threshold;
    let scaled = x * inv_t;
    let base_count = if stages <= 5 { stages as usize } else { 5 };
    let mut sum = 0.28 * tanh_f64(scaled * 0.85);
    let mut idx = 0usize;
    while idx < base_count {
        let g = BUCHLA_GAINS[idx];
        let b = BUCHLA_BIASES[idx];
        let w = BUCHLA_WEIGHTS[idx];
        sum += w * tanh_f64(g * (scaled - b));
        idx += 1;
    }
    if stages == 6 {
        sum += -0.45 * tanh_f64(7.6 * (scaled - 0.65));
        sum += 0.45 * tanh_f64(7.6 * (scaled + 0.65));
    }
    sum * 0.55
}

#[inline]
fn buchla_parallel_antideriv(x: f64, stages: u8, threshold: f64) -> f64 {
    let inv_t = 1.0 / threshold;
    let scaled = x * inv_t;
    let base_count = if stages <= 5 { stages as usize } else { 5 };
    let mut sum = (0.28 / 0.85) * ln_cosh_f64(scaled * 0.85);
    let mut idx = 0usize;
    while idx < base_count {
        let g = BUCHLA_GAINS[idx];
        let b = BUCHLA_BIASES[idx];
        let w = BUCHLA_WEIGHTS[idx];
        sum += (w / g) * ln_cosh_f64(g * (scaled - b));
        idx += 1;
    }
    if stages == 6 {
        sum += (-0.45 / 7.6) * ln_cosh_f64(7.6 * (scaled - 0.65));
        sum += (0.45 / 7.6) * ln_cosh_f64(7.6 * (scaled + 0.65));
    }
    sum * 0.55 * threshold
}

#[inline]
fn eval_folder(x: f64, topology: FoldTopology, stages: u8, threshold: f64) -> f64 {
    match topology {
        FoldTopology::BuchlaParallel => buchla_parallel_eval(x, stages, threshold),
        FoldTopology::TriangleFold => triangle_fold(x / threshold),
        FoldTopology::SineFold => sin_f64(x * FRAC_PI_2 / threshold),
    }
}

#[inline]
fn eval_folder_antideriv(x: f64, topology: FoldTopology, stages: u8, threshold: f64) -> f64 {
    match topology {
        FoldTopology::BuchlaParallel => buchla_parallel_antideriv(x, stages, threshold),
        FoldTopology::TriangleFold => threshold * triangle_fold_antideriv(x / threshold),
        FoldTopology::SineFold => -(threshold / FRAC_PI_2) * cos_f64(x * FRAC_PI_2 / threshold),
    }
}

#[inline]
fn chebyshev_basis(x: f64) -> [f64; 9] {
    let mut t = [0.0; 9];
    t[0] = 1.0;
    t[1] = x;
    let two_x = 2.0 * x;
    let mut n = 2usize;
    while n <= 8 {
        t[n] = two_x * t[n - 1] - t[n - 2];
        n += 1;
    }
    t
}

#[inline]
fn chebyshev_dc_term(order: usize) -> f64 {
    match order {
        2 => -1.0,
        4 => 1.0,
        6 => -1.0,
        _ => 0.0,
    }
}

pub fn chebyshev_eval(
    x: f64,
    weights: &[f64; 7],
    even_gain: f64,
    odd_gain: f64,
    remove_dc: bool,
) -> f64 {
    let u = clamp_f64(x, -1.0, 1.0);
    let t = chebyshev_basis(u);
    let mut sum = 0.0;
    let mut idx = 0usize;
    while idx < 7 {
        let order = idx + 1;
        let parity_gain = if order % 2 == 0 { even_gain } else { odd_gain };
        let dc_sub = if remove_dc {
            chebyshev_dc_term(order)
        } else {
            0.0
        };
        sum += weights[idx] * parity_gain * (t[order] - dc_sub);
        idx += 1;
    }
    sum
}

pub fn chebyshev_antideriv(
    x: f64,
    weights: &[f64; 7],
    even_gain: f64,
    odd_gain: f64,
    remove_dc: bool,
) -> f64 {
    let u = clamp_f64(x, -1.0, 1.0);
    let t = chebyshev_basis(u);
    let mut sum = 0.0;
    let mut idx = 0usize;
    while idx < 7 {
        let order = idx + 1;
        let parity_gain = if order % 2 == 0 { even_gain } else { odd_gain };
        let base_int = if order == 1 {
            0.5 * u * u
        } else {
            let np1 = (order + 1) as f64;
            let nm1 = (order - 1) as f64;
            0.5 * (t[order + 1] / np1 - t[order - 1] / nm1)
        };
        let dc_int = if remove_dc {
            chebyshev_dc_term(order) * u
        } else {
            0.0
        };
        sum += weights[idx] * parity_gain * (base_int - dc_int);
        idx += 1;
    }
    sum
}

#[derive(Clone, Copy, Debug)]
struct AdaaState {
    prev_x: f64,
    prev_f_int: f64,
    initialized: bool,
}

impl AdaaState {
    const fn new() -> Self {
        Self {
            prev_x: 0.0,
            prev_f_int: 0.0,
            initialized: false,
        }
    }

    fn reset(&mut self) {
        self.prev_x = 0.0;
        self.prev_f_int = 0.0;
        self.initialized = false;
    }

    fn process<F, I>(&mut self, x: f64, enabled: bool, eval_f: F, eval_int: I) -> f64
    where
        F: Fn(f64) -> f64,
        I: Fn(f64) -> f64,
    {
        if !enabled {
            self.prev_x = x;
            self.initialized = false;
            return eval_f(x);
        }
        let curr_int = eval_int(x);
        let y = if !self.initialized {
            self.initialized = true;
            eval_f(x)
        } else {
            let dx = x - self.prev_x;
            if abs_f64(dx) < ADAA_EPS {
                eval_f(0.5 * (x + self.prev_x))
            } else {
                (curr_int - self.prev_f_int) / dx
            }
        };
        self.prev_x = x;
        self.prev_f_int = curr_int;
        y
    }
}

#[derive(Clone, Copy, Debug)]
struct DcBlocker {
    r: f64,
    x1: f64,
    y1: f64,
    active: bool,
}

impl DcBlocker {
    fn new(cutoff_hz: f64, sample_rate: f64) -> Self {
        if cutoff_hz <= 0.0 {
            return Self {
                r: 0.0,
                x1: 0.0,
                y1: 0.0,
                active: false,
            };
        }
        let r = clamp_f64(exp_f64(-TAU * cutoff_hz / sample_rate), 0.0, 0.9999);
        Self {
            r,
            x1: 0.0,
            y1: 0.0,
            active: true,
        }
    }

    fn update_coeff(&mut self, cutoff_hz: f64, sample_rate: f64) {
        if cutoff_hz <= 0.0 {
            self.active = false;
            self.r = 0.0;
        } else {
            self.active = true;
            self.r = clamp_f64(exp_f64(-TAU * cutoff_hz / sample_rate), 0.0, 0.9999);
        }
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        if !self.active {
            return x;
        }
        let y = x - self.x1 + self.r * self.y1;
        self.x1 = x;
        self.y1 = y;
        y
    }
}

#[derive(Clone, Copy, Debug)]
pub struct WavefolderShaperMono {
    config: BuchlaChebyshevConfig,
    drive_lin: f64,
    folder_adaa: AdaaState,
    cheby_adaa: AdaaState,
    dc_blocker: DcBlocker,
}

impl WavefolderShaperMono {
    pub fn new(config: BuchlaChebyshevConfig) -> Result<Self, WavefolderError> {
        config.validate()?;
        Ok(Self {
            drive_lin: db_to_linear(config.drive_db),
            dc_blocker: DcBlocker::new(config.dc_block_hz, config.sample_rate),
            folder_adaa: AdaaState::new(),
            cheby_adaa: AdaaState::new(),
            config,
        })
    }

    pub fn config(&self) -> &BuchlaChebyshevConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: BuchlaChebyshevConfig) -> Result<(), WavefolderError> {
        config.validate()?;
        self.config = config;
        self.drive_lin = db_to_linear(config.drive_db);
        self.dc_blocker
            .update_coeff(config.dc_block_hz, config.sample_rate);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.folder_adaa.reset();
        self.cheby_adaa.reset();
        self.dc_blocker.reset();
    }

    pub fn process_sample(&mut self, input: f64) -> Result<f64, WavefolderError> {
        if !input.is_finite() {
            return Err(WavefolderError::NonFiniteInput);
        }
        let bias = self.config.asymmetry * 0.35;
        let driven = input * self.drive_lin + bias;
        let topology = self.config.fold_topology;
        let stages = self.config.fold_stages;
        let threshold = self.config.fold_threshold;
        let adaa = self.config.adaa_enabled;
        let folded = self.folder_adaa.process(
            driven,
            adaa,
            |v| eval_folder(v, topology, stages, threshold),
            |v| eval_folder_antideriv(v, topology, stages, threshold),
        );
        let cheby_in = clamp_f64(tanh_f64(driven * 0.75), -1.0, 1.0);
        let weights = self.config.harmonic_weights;
        let even_gain = self.config.even_gain;
        let odd_gain = self.config.odd_gain;
        let remove_dc = self.config.remove_chebyshev_dc;
        let shaped = self.cheby_adaa.process(
            cheby_in,
            adaa,
            |v| chebyshev_eval(v, &weights, even_gain, odd_gain, remove_dc),
            |v| chebyshev_antideriv(v, &weights, even_gain, odd_gain, remove_dc),
        );
        let blend = self.config.chebyshev_blend;
        let combined = folded * (1.0 - blend) + shaped * blend;
        let dc_clean = self.dc_blocker.process(combined);
        let wet = dc_clean * self.config.output_trim;
        let out = input * (1.0 - self.config.wet_mix) + wet * self.config.wet_mix;
        Ok(clamp_f64(out, -4.0, 4.0))
    }

    pub fn process_block(&mut self, buffer: &mut [f64]) -> Result<(), WavefolderError> {
        let mut idx = 0usize;
        while idx < buffer.len() {
            buffer[idx] = self.process_sample(buffer[idx])?;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_block_f32(&mut self, buffer: &mut [f32]) -> Result<(), WavefolderError> {
        let mut idx = 0usize;
        while idx < buffer.len() {
            let y = self.process_sample(buffer[idx] as f64)?;
            buffer[idx] = y as f32;
            idx += 1;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct WavefolderShaperStereo {
    left: WavefolderShaperMono,
    right: WavefolderShaperMono,
}

impl WavefolderShaperStereo {
    pub fn new(config: BuchlaChebyshevConfig) -> Result<Self, WavefolderError> {
        let left = WavefolderShaperMono::new(config)?;
        let right = WavefolderShaperMono::new(config)?;
        Ok(Self { left, right })
    }

    pub fn config(&self) -> &BuchlaChebyshevConfig {
        self.left.config()
    }

    pub fn set_config(&mut self, config: BuchlaChebyshevConfig) -> Result<(), WavefolderError> {
        self.left.set_config(config)?;
        self.right.set_config(config)
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> Result<(f64, f64), WavefolderError> {
        let l = self.left.process_sample(left)?;
        let r = self.right.process_sample(right)?;
        Ok((l, r))
    }

    pub fn process_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), WavefolderError> {
        if left.len() != right.len() {
            return Err(WavefolderError::ChannelMismatch);
        }
        let mut idx = 0usize;
        while idx < left.len() {
            let (l, r) = self.process_frame(left[idx], right[idx])?;
            left[idx] = l;
            right[idx] = r;
            idx += 1;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SignalMetrics {
    pub peak: f64,
    pub rms: f64,
    pub dc_offset: f64,
}

pub fn analyze_signal(samples: &[f64]) -> Result<SignalMetrics, WavefolderError> {
    if samples.is_empty() {
        return Ok(SignalMetrics {
            peak: 0.0,
            rms: 0.0,
            dc_offset: 0.0,
        });
    }
    let mut sum = 0.0;
    let mut sq_sum = 0.0;
    let mut peak = 0.0;
    let mut idx = 0usize;
    while idx < samples.len() {
        let s = samples[idx];
        if !s.is_finite() {
            return Err(WavefolderError::NonFiniteInput);
        }
        let a = abs_f64(s);
        if a > peak {
            peak = a;
        }
        sum += s;
        sq_sum += s * s;
        idx += 1;
    }
    let n = samples.len() as f64;
    Ok(SignalMetrics {
        peak,
        rms: sqrt_f64(sq_sum / n),
        dc_offset: sum / n,
    })
}

pub fn measure_harmonic_ratio(samples: &[f64], sample_rate: f64, freq_hz: f64, order: u32) -> f64 {
    if samples.is_empty() || sample_rate <= 0.0 || freq_hz <= 0.0 || order == 0 {
        return 0.0;
    }
    let omega = TAU * freq_hz * (order as f64) / sample_rate;
    let mut re = 0.0;
    let mut im = 0.0;
    let mut idx = 0usize;
    while idx < samples.len() {
        let angle = omega * (idx as f64);
        let s = samples[idx];
        re += s * cos_f64(angle);
        im -= s * sin_f64(angle);
        idx += 1;
    }
    let inv_n = 2.0 / (samples.len() as f64);
    sqrt_f64(re * re + im * im) * inv_n
}

#[cfg(test)]
mod tests;
