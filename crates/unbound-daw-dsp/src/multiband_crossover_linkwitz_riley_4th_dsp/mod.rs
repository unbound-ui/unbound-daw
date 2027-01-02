#![cfg_attr(not(test), no_std)]

use core::f64::consts::{FRAC_PI_2, FRAC_PI_4, LN_2, LN_10, PI, SQRT_2, TAU};
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CROSSOVER_HZ: f64 = 20.0;
const MAX_NYQUIST_RATIO: f64 = 0.45;
const MIN_CROSSOVER_RATIO: f64 = 1.15;
const MIN_BAND_GAIN_DB: f64 = -96.0;
const MAX_BAND_GAIN_DB: f64 = 24.0;
const MAX_SMOOTHING_MS: f64 = 500.0;
const DEFAULT_SMOOTHING_MS: f64 = 15.0;
const FREQ_SNAP_EPSILON_HZ: f64 = 1e-4;
const GAIN_SNAP_EPSILON: f64 = 1e-7;
const DENORMAL_GUARD: f64 = 1e-24;
const MIN_DB_FLOOR: f64 = -160.0;
const MAX_BANDS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BandMode {
    ThreeBand,
    FourBand,
}

impl BandMode {
    pub fn band_count(self) -> usize {
        match self {
            Self::ThreeBand => 3,
            Self::FourBand => 4,
        }
    }

    pub fn crossover_count(self) -> usize {
        match self {
            Self::ThreeBand => 2,
            Self::FourBand => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossoverError {
    InvalidSampleRate,
    InvalidCrossoverFrequency,
    CrossoverOrderViolation,
    InvalidBandIndex,
    InvalidGainDb,
    InvalidSmoothingTime,
    InvalidAnalysisFrequency,
    BufferLengthMismatch,
    BandSliceCountMismatch,
}

impl CrossoverError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于八千至三十八万四千赫兹之间",
            Self::InvalidCrossoverFrequency => "分频点频率必须为有限正数且处于安全奈奎斯特范围内",
            Self::CrossoverOrderViolation => "分频点频率必须严格递增并保持最小倍频间距",
            Self::InvalidBandIndex => "频段索引超出当前分频模式的合法范围",
            Self::InvalidGainDb => "频段增益分贝值必须为有限数值且位于负九十六至正二十四分贝之间",
            Self::InvalidSmoothingTime => "平滑过渡时间必须为有限非负数且不超过五百毫秒",
            Self::InvalidAnalysisFrequency => "分析频点必须为有限非负数且不超过奈奎斯特频率",
            Self::BufferLengthMismatch => "输入或输出音频缓冲区长度不一致",
            Self::BandSliceCountMismatch => "分频输出缓冲区切片数量少于当前启用的频段数",
        }
    }
}

impl fmt::Display for CrossoverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandControl {
    pub gain_db: f64,
    pub muted: bool,
    pub solo: bool,
}

impl Default for BandControl {
    fn default() -> Self {
        Self {
            gain_db: 0.0,
            muted: false,
            solo: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoBandSplit {
    pub left: [f32; MAX_BANDS],
    pub right: [f32; MAX_BANDS],
    pub band_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrequencyResponseSnapshot {
    pub freq_hz: f64,
    pub band_count: usize,
    pub band_magnitude: [f64; MAX_BANDS],
    pub band_db: [f64; MAX_BANDS],
    pub band_phase_rad: [f64; MAX_BANDS],
    pub sum_magnitude: f64,
    pub sum_db: f64,
    pub sum_phase_rad: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossoverConfig {
    pub sample_rate_hz: f64,
    pub mode: BandMode,
    pub crossover_hz: [f64; 3],
    pub smoothing_ms: f64,
}

impl CrossoverConfig {
    pub fn three_band(sample_rate_hz: f64, low_mid_hz: f64, mid_high_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            mode: BandMode::ThreeBand,
            crossover_hz: [low_mid_hz, mid_high_hz, mid_high_hz * 2.0],
            smoothing_ms: DEFAULT_SMOOTHING_MS,
        }
    }

    pub fn four_band(sample_rate_hz: f64, low_hz: f64, mid_hz: f64, high_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            mode: BandMode::FourBand,
            crossover_hz: [low_hz, mid_hz, high_hz],
            smoothing_ms: DEFAULT_SMOOTHING_MS,
        }
    }

    pub fn validate(&self) -> Result<(), CrossoverError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(CrossoverError::InvalidSampleRate);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < 0.0
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(CrossoverError::InvalidSmoothingTime);
        }
        let max_freq = self.sample_rate_hz * MAX_NYQUIST_RATIO;
        let count = self.mode.crossover_count();
        let mut idx = 0;
        while idx < count {
            let f = self.crossover_hz[idx];
            if !f.is_finite() || f < MIN_CROSSOVER_HZ || f > max_freq {
                return Err(CrossoverError::InvalidCrossoverFrequency);
            }
            if idx > 0 {
                let prev = self.crossover_hz[idx - 1];
                if f <= prev || f < prev * MIN_CROSSOVER_RATIO {
                    return Err(CrossoverError::CrossoverOrderViolation);
                }
            }
            idx += 1;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Complex64 {
    re: f64,
    im: f64,
}

impl Complex64 {
    const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    fn add(self, other: Self) -> Self {
        Self {
            re: self.re + other.re,
            im: self.im + other.im,
        }
    }

    fn mul(self, other: Self) -> Self {
        Self {
            re: self.re * other.re - self.im * other.im,
            im: self.re * other.im + self.im * other.re,
        }
    }

    fn scale(self, s: f64) -> Self {
        Self {
            re: self.re * s,
            im: self.im * s,
        }
    }

    fn div(self, other: Self) -> Self {
        let denom = other.re * other.re + other.im * other.im;
        if denom <= 1e-30 {
            return Self::new(0.0, 0.0);
        }
        Self {
            re: (self.re * other.re + self.im * other.im) / denom,
            im: (self.im * other.re - self.re * other.im) / denom,
        }
    }

    fn abs(self) -> f64 {
        sqrt_f64(self.re * self.re + self.im * self.im)
    }

    fn arg(self) -> f64 {
        atan2_f64(self.im, self.re)
    }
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
    const fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn butterworth_lp2(freq_hz: f64, sample_rate_hz: f64) -> Self {
        let k = tan_f64(PI * freq_hz / sample_rate_hz);
        let k2 = k * k;
        let denom = 1.0 + SQRT_2 * k + k2;
        let inv = 1.0 / denom;
        Self {
            b0: k2 * inv,
            b1: 2.0 * k2 * inv,
            b2: k2 * inv,
            a1: 2.0 * (k2 - 1.0) * inv,
            a2: (1.0 - SQRT_2 * k + k2) * inv,
        }
    }

    fn butterworth_hp2(freq_hz: f64, sample_rate_hz: f64) -> Self {
        let k = tan_f64(PI * freq_hz / sample_rate_hz);
        let k2 = k * k;
        let denom = 1.0 + SQRT_2 * k + k2;
        let inv = 1.0 / denom;
        Self {
            b0: inv,
            b1: -2.0 * inv,
            b2: inv,
            a1: 2.0 * (k2 - 1.0) * inv,
            a2: (1.0 - SQRT_2 * k + k2) * inv,
        }
    }

    fn butterworth_ap2(freq_hz: f64, sample_rate_hz: f64) -> Self {
        let k = tan_f64(PI * freq_hz / sample_rate_hz);
        let k2 = k * k;
        let denom = 1.0 + SQRT_2 * k + k2;
        let inv = 1.0 / denom;
        let a1 = 2.0 * (k2 - 1.0) * inv;
        let a2 = (1.0 - SQRT_2 * k + k2) * inv;
        Self {
            b0: a2,
            b1: a1,
            b2: 1.0,
            a1,
            a2,
        }
    }

    fn eval_z(self, omega: f64) -> Complex64 {
        let (s1, c1) = sin_cos_f64(omega);
        let (s2, c2) = sin_cos_f64(2.0 * omega);
        let num = Complex64::new(
            self.b0 + self.b1 * c1 + self.b2 * c2,
            -(self.b1 * s1 + self.b2 * s2),
        );
        let den = Complex64::new(
            1.0 + self.a1 * c1 + self.a2 * c2,
            -(self.a1 * s1 + self.a2 * s2),
        );
        num.div(den)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadTdf2State {
    z1: f64,
    z2: f64,
}

impl BiquadTdf2State {
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f64, c: BiquadCoeffs) -> f64 {
        let y = c.b0 * input + self.z1;
        let mut next_z1 = c.b1 * input - c.a1 * y + self.z2;
        let mut next_z2 = c.b2 * input - c.a2 * y;
        if abs_f64(next_z1) < DENORMAL_GUARD {
            next_z1 = 0.0;
        }
        if abs_f64(next_z2) < DENORMAL_GUARD {
            next_z2 = 0.0;
        }
        self.z1 = next_z1;
        self.z2 = next_z2;
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct Lr4NodeCoeffs {
    lp: BiquadCoeffs,
    hp: BiquadCoeffs,
    ap: BiquadCoeffs,
}

impl Lr4NodeCoeffs {
    fn identity() -> Self {
        Self {
            lp: BiquadCoeffs::identity(),
            hp: BiquadCoeffs::identity(),
            ap: BiquadCoeffs::identity(),
        }
    }

    fn compute(freq_hz: f64, sample_rate_hz: f64) -> Self {
        Self {
            lp: BiquadCoeffs::butterworth_lp2(freq_hz, sample_rate_hz),
            hp: BiquadCoeffs::butterworth_hp2(freq_hz, sample_rate_hz),
            ap: BiquadCoeffs::butterworth_ap2(freq_hz, sample_rate_hz),
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct MonoLr4SplitState {
    lp1: BiquadTdf2State,
    lp2: BiquadTdf2State,
    hp1: BiquadTdf2State,
    hp2: BiquadTdf2State,
}

impl MonoLr4SplitState {
    fn reset(&mut self) {
        self.lp1.reset();
        self.lp2.reset();
        self.hp1.reset();
        self.hp2.reset();
    }

    fn process(&mut self, x: f64, c: Lr4NodeCoeffs) -> (f64, f64) {
        let lo = self.lp2.process(self.lp1.process(x, c.lp), c.lp);
        let hi = self.hp2.process(self.hp1.process(x, c.hp), c.hp);
        (lo, hi)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct MonoChannelState {
    split_a: MonoLr4SplitState,
    split_b: MonoLr4SplitState,
    split_c: MonoLr4SplitState,
    ap_low: BiquadTdf2State,
    ap_high: BiquadTdf2State,
}

impl MonoChannelState {
    fn reset(&mut self) {
        self.split_a.reset();
        self.split_b.reset();
        self.split_c.reset();
        self.ap_low.reset();
        self.ap_high.reset();
    }

    fn process_split(
        &mut self,
        x: f64,
        mode: BandMode,
        coeffs: &[Lr4NodeCoeffs; 3],
    ) -> [f64; MAX_BANDS] {
        match mode {
            BandMode::ThreeBand => {
                let (lo_raw, hi_raw) = self.split_a.process(x, coeffs[0]);
                let low = self.ap_low.process(lo_raw, coeffs[1].ap);
                let (mid, high) = self.split_b.process(hi_raw, coeffs[1]);
                [low, mid, high, 0.0]
            }
            BandMode::FourBand => {
                let (low_branch, high_branch) = self.split_b.process(x, coeffs[1]);
                let low_aligned = self.ap_low.process(low_branch, coeffs[2].ap);
                let high_aligned = self.ap_high.process(high_branch, coeffs[0].ap);
                let (b0, b1) = self.split_a.process(low_aligned, coeffs[0]);
                let (b2, b3) = self.split_c.process(high_aligned, coeffs[2]);
                [b0, b1, b2, b3]
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct MultibandCrossoverLr4 {
    sample_rate_hz: f64,
    mode: BandMode,
    smoothing_ms: f64,
    smooth_alpha: f64,
    current_freq_hz: [f64; 3],
    target_freq_hz: [f64; 3],
    coeffs: [Lr4NodeCoeffs; 3],
    controls: [BandControl; MAX_BANDS],
    current_gain_lin: [f64; MAX_BANDS],
    target_gain_lin: [f64; MAX_BANDS],
    left: MonoChannelState,
    right: MonoChannelState,
}

impl MultibandCrossoverLr4 {
    pub fn new(config: CrossoverConfig) -> Result<Self, CrossoverError> {
        config.validate()?;
        let smooth_alpha = compute_smoothing_alpha(config.smoothing_ms, config.sample_rate_hz);
        let mut coeffs = [Lr4NodeCoeffs::identity(); 3];
        let count = config.mode.crossover_count();
        let mut idx = 0;
        while idx < count {
            coeffs[idx] = Lr4NodeCoeffs::compute(config.crossover_hz[idx], config.sample_rate_hz);
            idx += 1;
        }
        let controls = [BandControl::default(); MAX_BANDS];
        let mut instance = Self {
            sample_rate_hz: config.sample_rate_hz,
            mode: config.mode,
            smoothing_ms: config.smoothing_ms,
            smooth_alpha,
            current_freq_hz: config.crossover_hz,
            target_freq_hz: config.crossover_hz,
            coeffs,
            controls,
            current_gain_lin: [1.0; MAX_BANDS],
            target_gain_lin: [1.0; MAX_BANDS],
            left: MonoChannelState::default(),
            right: MonoChannelState::default(),
        };
        instance.refresh_target_gains();
        instance.current_gain_lin = instance.target_gain_lin;
        Ok(instance)
    }

    pub fn mode(&self) -> BandMode {
        self.mode
    }

    pub fn band_count(&self) -> usize {
        self.mode.band_count()
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn smoothing_ms(&self) -> f64 {
        self.smoothing_ms
    }

    pub fn target_frequencies_hz(&self) -> [f64; 3] {
        self.target_freq_hz
    }

    pub fn current_frequencies_hz(&self) -> [f64; 3] {
        self.current_freq_hz
    }

    pub fn band_control(&self, band: usize) -> Result<BandControl, CrossoverError> {
        if band >= self.band_count() {
            return Err(CrossoverError::InvalidBandIndex);
        }
        Ok(self.controls[band])
    }

    pub fn set_smoothing_ms(&mut self, smoothing_ms: f64) -> Result<(), CrossoverError> {
        if !smoothing_ms.is_finite() || smoothing_ms < 0.0 || smoothing_ms > MAX_SMOOTHING_MS {
            return Err(CrossoverError::InvalidSmoothingTime);
        }
        self.smoothing_ms = smoothing_ms;
        self.smooth_alpha = compute_smoothing_alpha(smoothing_ms, self.sample_rate_hz);
        Ok(())
    }

    pub fn set_crossover_frequencies(
        &mut self,
        frequencies_hz: &[f64],
    ) -> Result<(), CrossoverError> {
        let required = self.mode.crossover_count();
        if frequencies_hz.len() != required {
            return Err(CrossoverError::InvalidCrossoverFrequency);
        }
        let mut candidate = self.target_freq_hz;
        let mut idx = 0;
        while idx < required {
            candidate[idx] = frequencies_hz[idx];
            idx += 1;
        }
        let check = CrossoverConfig {
            sample_rate_hz: self.sample_rate_hz,
            mode: self.mode,
            crossover_hz: candidate,
            smoothing_ms: self.smoothing_ms,
        };
        check.validate()?;
        self.target_freq_hz = candidate;
        if self.smoothing_ms == 0.0 {
            self.snap_parameters();
        }
        Ok(())
    }

    pub fn set_band_gain_db(&mut self, band: usize, gain_db: f64) -> Result<(), CrossoverError> {
        if band >= self.band_count() {
            return Err(CrossoverError::InvalidBandIndex);
        }
        if !gain_db.is_finite() || gain_db < MIN_BAND_GAIN_DB || gain_db > MAX_BAND_GAIN_DB {
            return Err(CrossoverError::InvalidGainDb);
        }
        self.controls[band].gain_db = gain_db;
        self.refresh_target_gains();
        if self.smoothing_ms == 0.0 {
            self.current_gain_lin = self.target_gain_lin;
        }
        Ok(())
    }

    pub fn set_band_mute(&mut self, band: usize, muted: bool) -> Result<(), CrossoverError> {
        if band >= self.band_count() {
            return Err(CrossoverError::InvalidBandIndex);
        }
        self.controls[band].muted = muted;
        self.refresh_target_gains();
        if self.smoothing_ms == 0.0 {
            self.current_gain_lin = self.target_gain_lin;
        }
        Ok(())
    }

    pub fn set_band_solo(&mut self, band: usize, solo: bool) -> Result<(), CrossoverError> {
        if band >= self.band_count() {
            return Err(CrossoverError::InvalidBandIndex);
        }
        self.controls[band].solo = solo;
        self.refresh_target_gains();
        if self.smoothing_ms == 0.0 {
            self.current_gain_lin = self.target_gain_lin;
        }
        Ok(())
    }

    pub fn set_band_control(
        &mut self,
        band: usize,
        control: BandControl,
    ) -> Result<(), CrossoverError> {
        if band >= self.band_count() {
            return Err(CrossoverError::InvalidBandIndex);
        }
        if !control.gain_db.is_finite()
            || control.gain_db < MIN_BAND_GAIN_DB
            || control.gain_db > MAX_BAND_GAIN_DB
        {
            return Err(CrossoverError::InvalidGainDb);
        }
        self.controls[band] = control;
        self.refresh_target_gains();
        if self.smoothing_ms == 0.0 {
            self.current_gain_lin = self.target_gain_lin;
        }
        Ok(())
    }

    pub fn snap_parameters(&mut self) {
        let count = self.mode.crossover_count();
        let mut idx = 0;
        while idx < count {
            self.current_freq_hz[idx] = self.target_freq_hz[idx];
            self.coeffs[idx] =
                Lr4NodeCoeffs::compute(self.current_freq_hz[idx], self.sample_rate_hz);
            idx += 1;
        }
        self.refresh_target_gains();
        self.current_gain_lin = self.target_gain_lin;
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.snap_parameters();
    }

    pub fn process_sample_split_stereo(&mut self, left: f32, right: f32) -> StereoBandSplit {
        self.advance_smoothers();
        let l_bands = self
            .left
            .process_split(left as f64, self.mode, &self.coeffs);
        let r_bands = self
            .right
            .process_split(right as f64, self.mode, &self.coeffs);
        let band_count = self.band_count();
        let mut out_l = [0.0f32; MAX_BANDS];
        let mut out_r = [0.0f32; MAX_BANDS];
        let mut b = 0;
        while b < band_count {
            let g = self.current_gain_lin[b];
            out_l[b] = (l_bands[b] * g) as f32;
            out_r[b] = (r_bands[b] * g) as f32;
            b += 1;
        }
        StereoBandSplit {
            left: out_l,
            right: out_r,
            band_count,
        }
    }

    pub fn process_sample_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        self.advance_smoothers();
        let l_bands = self
            .left
            .process_split(left as f64, self.mode, &self.coeffs);
        let r_bands = self
            .right
            .process_split(right as f64, self.mode, &self.coeffs);
        let band_count = self.band_count();
        let mut sum_l = 0.0;
        let mut sum_r = 0.0;
        let mut b = 0;
        while b < band_count {
            let g = self.current_gain_lin[b];
            sum_l += l_bands[b] * g;
            sum_r += r_bands[b] * g;
            b += 1;
        }
        (sum_l as f32, sum_r as f32)
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), CrossoverError> {
        if left.len() != right.len() {
            return Err(CrossoverError::BufferLengthMismatch);
        }
        let len = left.len();
        let mut i = 0;
        while i < len {
            let (out_l, out_r) = self.process_sample_stereo(left[i], right[i]);
            left[i] = out_l;
            right[i] = out_r;
            i += 1;
        }
        Ok(())
    }

    pub fn process_block_split_stereo(
        &mut self,
        left: &[f32],
        right: &[f32],
        band_left: &mut [&mut [f32]],
        band_right: &mut [&mut [f32]],
    ) -> Result<(), CrossoverError> {
        if left.len() != right.len() {
            return Err(CrossoverError::BufferLengthMismatch);
        }
        let band_count = self.band_count();
        if band_left.len() < band_count || band_right.len() < band_count {
            return Err(CrossoverError::BandSliceCountMismatch);
        }
        let frames = left.len();
        let mut b = 0;
        while b < band_count {
            if band_left[b].len() != frames || band_right[b].len() != frames {
                return Err(CrossoverError::BufferLengthMismatch);
            }
            b += 1;
        }
        let mut i = 0;
        while i < frames {
            let split = self.process_sample_split_stereo(left[i], right[i]);
            let mut k = 0;
            while k < band_count {
                band_left[k][i] = split.left[k];
                band_right[k][i] = split.right[k];
                k += 1;
            }
            i += 1;
        }
        Ok(())
    }

    pub fn frequency_response(
        &self,
        freq_hz: f64,
    ) -> Result<FrequencyResponseSnapshot, CrossoverError> {
        let nyquist = self.sample_rate_hz * 0.5;
        if !freq_hz.is_finite() || freq_hz < 0.0 || freq_hz > nyquist {
            return Err(CrossoverError::InvalidAnalysisFrequency);
        }
        let omega = TAU * freq_hz / self.sample_rate_hz;
        let band_count = self.band_count();
        let mut band_resp = [Complex64::new(0.0, 0.0); MAX_BANDS];
        match self.mode {
            BandMode::ThreeBand => {
                let c0 = Lr4NodeCoeffs::compute(self.target_freq_hz[0], self.sample_rate_hz);
                let c1 = Lr4NodeCoeffs::compute(self.target_freq_hz[1], self.sample_rate_hz);
                let lp0 = c0.lp.eval_z(omega);
                let hp0 = c0.hp.eval_z(omega);
                let lp1 = c1.lp.eval_z(omega);
                let hp1 = c1.hp.eval_z(omega);
                let ap1 = c1.ap.eval_z(omega);
                let lr4_lp0 = lp0.mul(lp0);
                let lr4_hp0 = hp0.mul(hp0);
                let lr4_lp1 = lp1.mul(lp1);
                let lr4_hp1 = hp1.mul(hp1);
                band_resp[0] = lr4_lp0.mul(ap1);
                band_resp[1] = lr4_hp0.mul(lr4_lp1);
                band_resp[2] = lr4_hp0.mul(lr4_hp1);
            }
            BandMode::FourBand => {
                let c0 = Lr4NodeCoeffs::compute(self.target_freq_hz[0], self.sample_rate_hz);
                let c1 = Lr4NodeCoeffs::compute(self.target_freq_hz[1], self.sample_rate_hz);
                let c2 = Lr4NodeCoeffs::compute(self.target_freq_hz[2], self.sample_rate_hz);
                let lp0 = c0.lp.eval_z(omega);
                let hp0 = c0.hp.eval_z(omega);
                let ap0 = c0.ap.eval_z(omega);
                let lp1 = c1.lp.eval_z(omega);
                let hp1 = c1.hp.eval_z(omega);
                let lp2 = c2.lp.eval_z(omega);
                let hp2 = c2.hp.eval_z(omega);
                let ap2 = c2.ap.eval_z(omega);
                let lr4_lp0 = lp0.mul(lp0);
                let lr4_hp0 = hp0.mul(hp0);
                let lr4_lp1 = lp1.mul(lp1);
                let lr4_hp1 = hp1.mul(hp1);
                let lr4_lp2 = lp2.mul(lp2);
                let lr4_hp2 = hp2.mul(hp2);
                let low_branch = lr4_lp1.mul(ap2);
                let high_branch = lr4_hp1.mul(ap0);
                band_resp[0] = low_branch.mul(lr4_lp0);
                band_resp[1] = low_branch.mul(lr4_hp0);
                band_resp[2] = high_branch.mul(lr4_lp2);
                band_resp[3] = high_branch.mul(lr4_hp2);
            }
        }
        let mut band_magnitude = [0.0; MAX_BANDS];
        let mut band_db = [MIN_DB_FLOOR; MAX_BANDS];
        let mut band_phase_rad = [0.0; MAX_BANDS];
        let mut total = Complex64::new(0.0, 0.0);
        let mut b = 0;
        while b < band_count {
            let weighted = band_resp[b].scale(self.target_gain_lin[b]);
            let mag = weighted.abs();
            band_magnitude[b] = mag;
            band_db[b] = linear_to_db_f64(mag);
            band_phase_rad[b] = weighted.arg();
            total = total.add(weighted);
            b += 1;
        }
        let sum_magnitude = total.abs();
        Ok(FrequencyResponseSnapshot {
            freq_hz,
            band_count,
            band_magnitude,
            band_db,
            band_phase_rad,
            sum_magnitude,
            sum_db: linear_to_db_f64(sum_magnitude),
            sum_phase_rad: total.arg(),
        })
    }

    fn refresh_target_gains(&mut self) {
        let band_count = self.band_count();
        let mut any_solo = false;
        let mut b = 0;
        while b < band_count {
            if self.controls[b].solo {
                any_solo = true;
                break;
            }
            b += 1;
        }
        let mut idx = 0;
        while idx < MAX_BANDS {
            if idx >= band_count {
                self.target_gain_lin[idx] = 0.0;
            } else {
                let ctrl = self.controls[idx];
                let audible = if ctrl.muted {
                    false
                } else if any_solo {
                    ctrl.solo
                } else {
                    true
                };
                self.target_gain_lin[idx] = if audible {
                    db_to_linear_f64(ctrl.gain_db)
                } else {
                    0.0
                };
            }
            idx += 1;
        }
    }

    fn advance_smoothers(&mut self) {
        let alpha = self.smooth_alpha;
        let xo_count = self.mode.crossover_count();
        let mut i = 0;
        while i < xo_count {
            let diff = self.target_freq_hz[i] - self.current_freq_hz[i];
            if abs_f64(diff) > FREQ_SNAP_EPSILON_HZ {
                self.current_freq_hz[i] += diff * alpha;
                self.coeffs[i] =
                    Lr4NodeCoeffs::compute(self.current_freq_hz[i], self.sample_rate_hz);
            } else if diff != 0.0 {
                self.current_freq_hz[i] = self.target_freq_hz[i];
                self.coeffs[i] =
                    Lr4NodeCoeffs::compute(self.current_freq_hz[i], self.sample_rate_hz);
            }
            i += 1;
        }
        let band_count = self.band_count();
        let mut b = 0;
        while b < band_count {
            let diff = self.target_gain_lin[b] - self.current_gain_lin[b];
            if abs_f64(diff) > GAIN_SNAP_EPSILON {
                self.current_gain_lin[b] += diff * alpha;
            } else {
                self.current_gain_lin[b] = self.target_gain_lin[b];
            }
            b += 1;
        }
    }
}

fn compute_smoothing_alpha(smoothing_ms: f64, sample_rate_hz: f64) -> f64 {
    if smoothing_ms <= 0.0 {
        return 1.0;
    }
    let samples = (smoothing_ms * 0.001) * sample_rate_hz;
    if samples <= 1.0 {
        return 1.0;
    }
    1.0 - exp_f64(-1.0 / samples)
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if x < f { f - 1.0 } else { f }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let approx_bits = (bits >> 1) + (0x3ff0_0000_0000_0000u64 >> 1);
    let mut y = f64::from_bits(approx_bits);
    let mut step = 0;
    while step < 7 {
        y = 0.5 * (y + x / y);
        step += 1;
    }
    y
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    let k = floor_f64(x / TAU + 0.5);
    let mut r = x - k * TAU;
    let mut quad: i32 = 0;
    if r > FRAC_PI_2 {
        r -= PI;
        quad = 2;
    } else if r < -FRAC_PI_2 {
        r += PI;
        quad = 2;
    }
    if r > FRAC_PI_4 {
        r -= FRAC_PI_2;
        quad += 1;
    } else if r < -FRAC_PI_4 {
        r += FRAC_PI_2;
        quad -= 1;
    }
    let r2 = r * r;
    let mut s_term = r;
    let mut s_sum = r;
    let mut c_term = 1.0;
    let mut c_sum = 1.0;
    let mut n = 1;
    while n <= 9 {
        let d1 = (2 * n) as f64;
        let d2 = (2 * n + 1) as f64;
        c_term = -c_term * r2 / ((d1 - 1.0) * d1);
        c_sum += c_term;
        s_term = -s_term * r2 / (d1 * d2);
        s_sum += s_term;
        n += 1;
    }
    let q = ((quad % 4) + 4) % 4;
    match q {
        0 => (s_sum, c_sum),
        1 => (c_sum, -s_sum),
        2 => (-s_sum, -c_sum),
        _ => (-c_sum, s_sum),
    }
}

fn tan_f64(x: f64) -> f64 {
    let (s, c) = sin_cos_f64(x);
    s / c
}

fn exp_f64(x: f64) -> f64 {
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::INFINITY;
    }
    let k = floor_f64(x / LN_2 + 0.5) as i32;
    let r = x - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 18 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let exp_bits = ((k + 1023) as u64) << 52;
    sum * f64::from_bits(exp_bits)
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    let bits = x.to_bits();
    let mut exp_i = ((bits >> 52) & 0x7ff) as i32 - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    if m > SQRT_2 {
        m *= 0.5;
        exp_i += 1;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let mut power = u;
    let mut sum = 0.0;
    let mut k = 1;
    while k <= 21 {
        sum += power / (k as f64);
        power *= u2;
        k += 2;
    }
    (exp_i as f64) * LN_2 + 2.0 * sum
}

fn db_to_linear_f64(db: f64) -> f64 {
    exp_f64(db * (LN_10 / 20.0))
}

fn linear_to_db_f64(linear: f64) -> f64 {
    if linear <= 1e-8 {
        return MIN_DB_FLOOR;
    }
    let db = 20.0 * (ln_f64(linear) / LN_10);
    if db < MIN_DB_FLOOR { MIN_DB_FLOOR } else { db }
}

fn atan_unit_f64(z: f64) -> f64 {
    let tan_pi_12 = 2.0 - sqrt_f64(3.0);
    let abs_z = abs_f64(z);
    let sign = if z < 0.0 { -1.0 } else { 1.0 };
    let (reduced, offset) = if abs_z > tan_pi_12 {
        let r = (abs_z * sqrt_f64(3.0) - 1.0) / (sqrt_f64(3.0) + abs_z);
        (r, PI / 6.0)
    } else {
        (abs_z, 0.0)
    };
    let r2 = reduced * reduced;
    let mut term = reduced;
    let mut sum = 0.0;
    let mut k = 0;
    while k < 14 {
        let denom = (2 * k + 1) as f64;
        if k % 2 == 0 {
            sum += term / denom;
        } else {
            sum -= term / denom;
        }
        term *= r2;
        k += 1;
    }
    sign * (offset + sum)
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        let ratio = y / x;
        if abs_f64(ratio) <= 1.0 {
            atan_unit_f64(ratio)
        } else if ratio > 0.0 {
            FRAC_PI_2 - atan_unit_f64(x / y)
        } else {
            -FRAC_PI_2 - atan_unit_f64(x / y)
        }
    } else if x < 0.0 {
        let ratio = y / x;
        let base = if abs_f64(ratio) <= 1.0 {
            atan_unit_f64(ratio)
        } else if ratio > 0.0 {
            FRAC_PI_2 - atan_unit_f64(x / y)
        } else {
            -FRAC_PI_2 - atan_unit_f64(x / y)
        };
        if y >= 0.0 { base + PI } else { base - PI }
    } else if y > 0.0 {
        FRAC_PI_2
    } else if y < 0.0 {
        -FRAC_PI_2
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests;
