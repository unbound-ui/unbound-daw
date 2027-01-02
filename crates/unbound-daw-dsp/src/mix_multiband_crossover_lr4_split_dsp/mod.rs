#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

fn pi_f64() -> f64 {
    core::f64::consts::PI
}

fn half_pi_f64() -> f64 {
    core::f64::consts::FRAC_PI_2
}

fn quarter_pi_f64() -> f64 {
    core::f64::consts::FRAC_PI_4
}

fn sqrt2_f64() -> f64 {
    core::f64::consts::SQRT_2
}

fn ln2_f64() -> f64 {
    core::f64::consts::LN_2
}

fn ln10_f64() -> f64 {
    core::f64::consts::LN_10
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x < 0.0 {
        return f64::NAN;
    }
    if x == 0.0 {
        return 0.0;
    }
    let mut g = if x >= 1.0 { x } else { 1.0 };
    let mut shift = x;
    if x > 4.0 {
        let mut s = 1.0;
        while shift > 4.0 {
            shift *= 0.25;
            s *= 2.0;
        }
        g = s * (0.5 + 0.5 * shift);
    } else if x < 0.25 {
        let mut s = 1.0;
        while shift < 0.25 {
            shift *= 4.0;
            s *= 0.5;
        }
        g = s * (0.5 + 0.5 * shift);
    }
    let mut i = 0;
    while i < 16 {
        g = 0.5 * (g + x / g);
        i += 1;
    }
    g
}

fn sin_poly(x: f64) -> f64 {
    let x2 = x * x;
    let mut term = x;
    let mut sum = term;
    let mut k = 1u32;
    while k <= 8 {
        let d1 = (2 * k) as f64;
        let d2 = (2 * k + 1) as f64;
        term *= -x2 / (d1 * d2);
        sum += term;
        k += 1;
    }
    sum
}

fn cos_poly(x: f64) -> f64 {
    let x2 = x * x;
    let mut term = 1.0;
    let mut sum = term;
    let mut k = 1u32;
    while k <= 8 {
        let d1 = (2 * k - 1) as f64;
        let d2 = (2 * k) as f64;
        term *= -x2 / (d1 * d2);
        sum += term;
        k += 1;
    }
    sum
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let two_pi = 2.0 * pi_f64();
    let k = (angle / two_pi) as i64;
    let mut r = angle - (k as f64) * two_pi;
    while r > pi_f64() {
        r -= two_pi;
    }
    while r < -pi_f64() {
        r += two_pi;
    }
    let mut sign_s = 1.0;
    let mut sign_c = 1.0;
    if r < 0.0 {
        r = -r;
        sign_s = -1.0;
    }
    if r > half_pi_f64() {
        r = pi_f64() - r;
        sign_c = -1.0;
    }
    let (s, c) = if r <= quarter_pi_f64() {
        (sin_poly(r), cos_poly(r))
    } else {
        let t = half_pi_f64() - r;
        (cos_poly(t), sin_poly(t))
    };
    (s * sign_s, c * sign_c)
}

fn tan_f64(angle: f64) -> f64 {
    let (s, c) = sin_cos_f64(angle);
    s / c
}

fn exp_f64(x: f64) -> f64 {
    if x > 709.0 {
        return f64::INFINITY;
    }
    if x < -745.0 {
        return 0.0;
    }
    let ln2 = ln2_f64();
    let k = (x / ln2) as i32;
    let mut r = x - (k as f64) * ln2;
    while r > 0.5 * ln2 {
        r -= ln2;
    }
    while r < -0.5 * ln2 {
        r += ln2;
    }
    let k_adj = ((x - r) / ln2 + if x - r >= 0.0 { 0.5 } else { -0.5 }) as i32;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1u32;
    while n <= 20 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let mut scale = 1.0;
    if k_adj >= 0 {
        let mut i = 0;
        while i < k_adj {
            scale *= 2.0;
            i += 1;
        }
    } else {
        let mut i = 0;
        while i < -k_adj {
            scale *= 0.5;
            i += 1;
        }
    }
    let _ = k;
    sum * scale
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x < 0.0 {
        return f64::NAN;
    }
    if x == 0.0 {
        return f64::NEG_INFINITY;
    }
    let mut m = x;
    let mut k = 0i32;
    let inv_sqrt2 = 1.0 / sqrt2_f64();
    while m > sqrt2_f64() {
        m *= 0.5;
        k += 1;
    }
    while m < inv_sqrt2 {
        m *= 2.0;
        k -= 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = term;
    let mut n = 1u32;
    while n <= 24 {
        term *= y2;
        sum += term / ((2 * n + 1) as f64);
        n += 1;
    }
    2.0 * sum + (k as f64) * ln2_f64()
}

pub fn db_to_linear_f64(db: f64) -> f64 {
    exp_f64(db * (ln10_f64() / 20.0))
}

pub fn linear_to_db_f64(linear: f64) -> f64 {
    if linear <= 1.0e-15 {
        return -300.0;
    }
    20.0 * ln_f64(linear) / ln10_f64()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lr4CrossoverError {
    InvalidSampleRate,
    InvalidLowFrequency,
    InvalidHighFrequency,
    FrequencyOrderViolation,
    FrequencyTooClose,
    BufferLengthMismatch,
    NonFiniteInput,
    InvalidBandGainDb,
}

impl Lr4CrossoverError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 Hz 至 768000 Hz 范围内",
            Self::InvalidLowFrequency => "低频分频点必须为有限正数且严格低于奈奎斯特频率",
            Self::InvalidHighFrequency => "高频分频点必须为有限正数且严格低于奈奎斯特频率",
            Self::FrequencyOrderViolation => "低频分频点必须严格小于高频分频点",
            Self::FrequencyTooClose => "高低分频点间距过近，不满足最小倍频程比值要求",
            Self::BufferLengthMismatch => "输入与输出频段缓冲区长度不一致",
            Self::NonFiniteInput => "输入采样包含非有限值（NaN 或无穷大）",
            Self::InvalidBandGainDb => "频段增益必须为有限值且位于 -96 dB 至 +24 dB 范围内",
        }
    }
}

impl fmt::Display for Lr4CrossoverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for Lr4CrossoverError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandId {
    Low = 0,
    Mid = 1,
    High = 2,
}

impl BandId {
    pub fn index(self) -> usize {
        self as usize
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Low => "低频段",
            Self::Mid => "中频段",
            Self::High => "高频段",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lr4CrossoverConfig {
    pub sample_rate_hz: f64,
    pub low_crossover_hz: f64,
    pub high_crossover_hz: f64,
    pub min_crossover_ratio: f64,
}

impl Lr4CrossoverConfig {
    pub fn new(
        sample_rate_hz: f64,
        low_crossover_hz: f64,
        high_crossover_hz: f64,
    ) -> Result<Self, Lr4CrossoverError> {
        let cfg = Self {
            sample_rate_hz,
            low_crossover_hz,
            high_crossover_hz,
            min_crossover_ratio: 1.25,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn with_min_ratio(
        sample_rate_hz: f64,
        low_crossover_hz: f64,
        high_crossover_hz: f64,
        min_crossover_ratio: f64,
    ) -> Result<Self, Lr4CrossoverError> {
        let cfg = Self {
            sample_rate_hz,
            low_crossover_hz,
            high_crossover_hz,
            min_crossover_ratio,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), Lr4CrossoverError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < 8_000.0
            || self.sample_rate_hz > 768_000.0
        {
            return Err(Lr4CrossoverError::InvalidSampleRate);
        }
        let max_freq = self.sample_rate_hz * 0.49;
        if !self.low_crossover_hz.is_finite()
            || self.low_crossover_hz < 10.0
            || self.low_crossover_hz >= max_freq
        {
            return Err(Lr4CrossoverError::InvalidLowFrequency);
        }
        if !self.high_crossover_hz.is_finite()
            || self.high_crossover_hz < 10.0
            || self.high_crossover_hz >= max_freq
        {
            return Err(Lr4CrossoverError::InvalidHighFrequency);
        }
        if self.low_crossover_hz >= self.high_crossover_hz {
            return Err(Lr4CrossoverError::FrequencyOrderViolation);
        }
        let min_ratio = if self.min_crossover_ratio.is_finite() && self.min_crossover_ratio > 1.0 {
            self.min_crossover_ratio
        } else {
            1.25
        };
        if self.high_crossover_hz / self.low_crossover_hz < min_ratio {
            return Err(Lr4CrossoverError::FrequencyTooClose);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadCoeffs {
    pub fn butterworth_lowpass(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let k = tan_f64(pi_f64() * cutoff_hz / sample_rate_hz);
        let k2 = k * k;
        let sqrt2_k = sqrt2_f64() * k;
        let norm = 1.0 / (1.0 + sqrt2_k + k2);
        let b0 = k2 * norm;
        Self {
            b0,
            b1: 2.0 * b0,
            b2: b0,
            a1: 2.0 * (k2 - 1.0) * norm,
            a2: (1.0 - sqrt2_k + k2) * norm,
        }
    }

    pub fn butterworth_highpass(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let k = tan_f64(pi_f64() * cutoff_hz / sample_rate_hz);
        let k2 = k * k;
        let sqrt2_k = sqrt2_f64() * k;
        let norm = 1.0 / (1.0 + sqrt2_k + k2);
        let b0 = norm;
        Self {
            b0,
            b1: -2.0 * b0,
            b2: b0,
            a1: 2.0 * (k2 - 1.0) * norm,
            a2: (1.0 - sqrt2_k + k2) * norm,
        }
    }

    pub fn butterworth_allpass(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let k = tan_f64(pi_f64() * cutoff_hz / sample_rate_hz);
        let k2 = k * k;
        let sqrt2_k = sqrt2_f64() * k;
        let norm = 1.0 / (1.0 + sqrt2_k + k2);
        let a1 = 2.0 * (k2 - 1.0) * norm;
        let a2 = (1.0 - sqrt2_k + k2) * norm;
        Self {
            b0: a2,
            b1: a1,
            b2: 1.0,
            a1,
            a2,
        }
    }

    pub fn eval_complex(&self, omega: f64) -> (f64, f64) {
        let (s1, c1) = sin_cos_f64(-omega);
        let (s2, c2) = sin_cos_f64(-2.0 * omega);
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = self.b1 * s1 + self.b2 * s2;
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = self.a1 * s1 + self.a2 * s2;
        let den_sq = den_re * den_re + den_im * den_im;
        (
            (num_re * den_re + num_im * den_im) / den_sq,
            (num_im * den_re - num_re * den_im) / den_sq,
        )
    }
}

fn complex_mul(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

fn complex_add(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 + b.0, a.1 + b.1)
}

fn complex_mag(a: (f64, f64)) -> f64 {
    sqrt_f64(a.0 * a.0 + a.1 * a.1)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn process(&mut self, input: f64, coeffs: &BiquadCoeffs) -> f64 {
        let out = coeffs.b0 * input + self.z1;
        self.z1 = coeffs.b1 * input - coeffs.a1 * out + self.z2;
        self.z2 = coeffs.b2 * input - coeffs.a2 * out;
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Lr4Cascade {
    coeffs: BiquadCoeffs,
    stage1: BiquadState,
    stage2: BiquadState,
}

impl Lr4Cascade {
    fn new(coeffs: BiquadCoeffs) -> Self {
        Self {
            coeffs,
            stage1: BiquadState::default(),
            stage2: BiquadState::default(),
        }
    }

    fn set_coeffs(&mut self, coeffs: BiquadCoeffs) {
        self.coeffs = coeffs;
    }

    fn reset(&mut self) {
        self.stage1.reset();
        self.stage2.reset();
    }

    fn process(&mut self, input: f64) -> f64 {
        let mid = self.stage1.process(input, &self.coeffs);
        self.stage2.process(mid, &self.coeffs)
    }

    fn eval_complex(&self, omega: f64) -> (f64, f64) {
        let h = self.coeffs.eval_complex(omega);
        complex_mul(h, h)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct AllPassAlignStage {
    coeffs: BiquadCoeffs,
    state: BiquadState,
}

impl AllPassAlignStage {
    fn new(coeffs: BiquadCoeffs) -> Self {
        Self {
            coeffs,
            state: BiquadState::default(),
        }
    }

    fn set_coeffs(&mut self, coeffs: BiquadCoeffs) {
        self.coeffs = coeffs;
    }

    fn reset(&mut self) {
        self.state.reset();
    }

    fn process(&mut self, input: f64) -> f64 {
        self.state.process(input, &self.coeffs)
    }

    fn eval_complex(&self, omega: f64) -> (f64, f64) {
        self.coeffs.eval_complex(omega)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandControl {
    pub gain_db: f64,
    pub gain_linear: f64,
    pub mute: bool,
    pub solo: bool,
    pub invert_phase: bool,
}

impl BandControl {
    pub fn unity() -> Self {
        Self {
            gain_db: 0.0,
            gain_linear: 1.0,
            mute: false,
            solo: false,
            invert_phase: false,
        }
    }

    pub fn set_gain_db(&mut self, gain_db: f64) -> Result<(), Lr4CrossoverError> {
        if !gain_db.is_finite() || !(-96.0..=24.0).contains(&gain_db) {
            return Err(Lr4CrossoverError::InvalidBandGainDb);
        }
        self.gain_db = gain_db;
        self.gain_linear = if gain_db <= -96.0 {
            0.0
        } else {
            db_to_linear_f64(gain_db)
        };
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ThreeBandFrame {
    pub low: f64,
    pub mid: f64,
    pub high: f64,
}

impl ThreeBandFrame {
    pub fn sum(self) -> f64 {
        self.low + self.mid + self.high
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ThreeBandSample {
    pub low: f32,
    pub mid: f32,
    pub high: f32,
}

impl ThreeBandSample {
    pub fn sum(self) -> f32 {
        self.low + self.mid + self.high
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandFrequencyResponse {
    pub low_db: f64,
    pub mid_db: f64,
    pub high_db: f64,
    pub sum_db: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lr4ThreeBandCrossover {
    config: Lr4CrossoverConfig,
    low_split_lp: Lr4Cascade,
    low_split_hp: Lr4Cascade,
    low_phase_align_ap: AllPassAlignStage,
    high_split_lp: Lr4Cascade,
    high_split_hp: Lr4Cascade,
    bands: [BandControl; 3],
}

impl Lr4ThreeBandCrossover {
    pub fn new(config: Lr4CrossoverConfig) -> Result<Self, Lr4CrossoverError> {
        config.validate()?;
        let fs = config.sample_rate_hz;
        let fl = config.low_crossover_hz;
        let fh = config.high_crossover_hz;
        Ok(Self {
            config,
            low_split_lp: Lr4Cascade::new(BiquadCoeffs::butterworth_lowpass(fs, fl)),
            low_split_hp: Lr4Cascade::new(BiquadCoeffs::butterworth_highpass(fs, fl)),
            low_phase_align_ap: AllPassAlignStage::new(BiquadCoeffs::butterworth_allpass(fs, fh)),
            high_split_lp: Lr4Cascade::new(BiquadCoeffs::butterworth_lowpass(fs, fh)),
            high_split_hp: Lr4Cascade::new(BiquadCoeffs::butterworth_highpass(fs, fh)),
            bands: [
                BandControl::unity(),
                BandControl::unity(),
                BandControl::unity(),
            ],
        })
    }

    pub fn config(&self) -> Lr4CrossoverConfig {
        self.config
    }

    pub fn band_control(&self, band: BandId) -> BandControl {
        self.bands[band.index()]
    }

    pub fn set_crossover_frequencies(
        &mut self,
        low_crossover_hz: f64,
        high_crossover_hz: f64,
    ) -> Result<(), Lr4CrossoverError> {
        let next = Lr4CrossoverConfig::with_min_ratio(
            self.config.sample_rate_hz,
            low_crossover_hz,
            high_crossover_hz,
            self.config.min_crossover_ratio,
        )?;
        let fs = next.sample_rate_hz;
        let fl = next.low_crossover_hz;
        let fh = next.high_crossover_hz;
        self.config = next;
        self.low_split_lp
            .set_coeffs(BiquadCoeffs::butterworth_lowpass(fs, fl));
        self.low_split_hp
            .set_coeffs(BiquadCoeffs::butterworth_highpass(fs, fl));
        self.low_phase_align_ap
            .set_coeffs(BiquadCoeffs::butterworth_allpass(fs, fh));
        self.high_split_lp
            .set_coeffs(BiquadCoeffs::butterworth_lowpass(fs, fh));
        self.high_split_hp
            .set_coeffs(BiquadCoeffs::butterworth_highpass(fs, fh));
        Ok(())
    }

    pub fn set_band_gain_db(
        &mut self,
        band: BandId,
        gain_db: f64,
    ) -> Result<(), Lr4CrossoverError> {
        self.bands[band.index()].set_gain_db(gain_db)
    }

    pub fn set_band_mute(&mut self, band: BandId, mute: bool) {
        self.bands[band.index()].mute = mute;
    }

    pub fn set_band_solo(&mut self, band: BandId, solo: bool) {
        self.bands[band.index()].solo = solo;
    }

    pub fn set_band_phase_invert(&mut self, band: BandId, invert_phase: bool) {
        self.bands[band.index()].invert_phase = invert_phase;
    }

    pub fn reset(&mut self) {
        self.low_split_lp.reset();
        self.low_split_hp.reset();
        self.low_phase_align_ap.reset();
        self.high_split_lp.reset();
        self.high_split_hp.reset();
    }

    fn effective_gain(&self, band: BandId) -> f64 {
        let any_solo = self.bands[0].solo || self.bands[1].solo || self.bands[2].solo;
        let ctrl = self.bands[band.index()];
        if ctrl.mute || (any_solo && !ctrl.solo) {
            return 0.0;
        }
        let polarity = if ctrl.invert_phase { -1.0 } else { 1.0 };
        ctrl.gain_linear * polarity
    }

    pub fn process_frame_f64(&mut self, input: f64) -> Result<ThreeBandFrame, Lr4CrossoverError> {
        if !input.is_finite() {
            return Err(Lr4CrossoverError::NonFiniteInput);
        }
        let low_raw = self.low_split_lp.process(input);
        let upper_raw = self.low_split_hp.process(input);
        let low_aligned = self.low_phase_align_ap.process(low_raw);
        let mid_raw = self.high_split_lp.process(upper_raw);
        let high_raw = self.high_split_hp.process(upper_raw);
        Ok(ThreeBandFrame {
            low: low_aligned * self.effective_gain(BandId::Low),
            mid: mid_raw * self.effective_gain(BandId::Mid),
            high: high_raw * self.effective_gain(BandId::High),
        })
    }

    pub fn process_sample(&mut self, input: f32) -> Result<ThreeBandSample, Lr4CrossoverError> {
        let frame = self.process_frame_f64(input as f64)?;
        Ok(ThreeBandSample {
            low: frame.low as f32,
            mid: frame.mid as f32,
            high: frame.high as f32,
        })
    }

    pub fn process_split_block(
        &mut self,
        input: &[f32],
        low_out: &mut [f32],
        mid_out: &mut [f32],
        high_out: &mut [f32],
    ) -> Result<(), Lr4CrossoverError> {
        let n = input.len();
        if low_out.len() != n || mid_out.len() != n || high_out.len() != n {
            return Err(Lr4CrossoverError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < n {
            let s = self.process_sample(input[i])?;
            low_out[i] = s.low;
            mid_out[i] = s.mid;
            high_out[i] = s.high;
            i += 1;
        }
        Ok(())
    }

    pub fn process_sum_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), Lr4CrossoverError> {
        if input.len() != output.len() {
            return Err(Lr4CrossoverError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < input.len() {
            let s = self.process_sample(input[i])?;
            output[i] = s.sum();
            i += 1;
        }
        Ok(())
    }

    pub fn eval_frequency_response(&self, freq_hz: f64) -> BandFrequencyResponse {
        let omega = 2.0 * pi_f64() * freq_hz / self.config.sample_rate_hz;
        let h_low_lp = self.low_split_lp.eval_complex(omega);
        let h_low_hp = self.low_split_hp.eval_complex(omega);
        let h_ap = self.low_phase_align_ap.eval_complex(omega);
        let h_high_lp = self.high_split_lp.eval_complex(omega);
        let h_high_hp = self.high_split_hp.eval_complex(omega);

        let g_low = self.effective_gain(BandId::Low);
        let g_mid = self.effective_gain(BandId::Mid);
        let g_high = self.effective_gain(BandId::High);

        let raw_low = complex_mul(h_low_lp, h_ap);
        let raw_mid = complex_mul(h_low_hp, h_high_lp);
        let raw_high = complex_mul(h_low_hp, h_high_hp);

        let c_low = (raw_low.0 * g_low, raw_low.1 * g_low);
        let c_mid = (raw_mid.0 * g_mid, raw_mid.1 * g_mid);
        let c_high = (raw_high.0 * g_high, raw_high.1 * g_high);
        let c_sum = complex_add(complex_add(c_low, c_mid), c_high);

        BandFrequencyResponse {
            low_db: linear_to_db_f64(complex_mag(c_low)),
            mid_db: linear_to_db_f64(complex_mag(c_mid)),
            high_db: linear_to_db_f64(complex_mag(c_high)),
            sum_db: linear_to_db_f64(complex_mag(c_sum)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReferenceAllPassChain {
    ap_low: AllPassAlignStage,
    ap_high: AllPassAlignStage,
}

impl ReferenceAllPassChain {
    pub fn new(config: Lr4CrossoverConfig) -> Result<Self, Lr4CrossoverError> {
        config.validate()?;
        Ok(Self {
            ap_low: AllPassAlignStage::new(BiquadCoeffs::butterworth_allpass(
                config.sample_rate_hz,
                config.low_crossover_hz,
            )),
            ap_high: AllPassAlignStage::new(BiquadCoeffs::butterworth_allpass(
                config.sample_rate_hz,
                config.high_crossover_hz,
            )),
        })
    }

    pub fn reset(&mut self) {
        self.ap_low.reset();
        self.ap_high.reset();
    }

    pub fn process_f64(&mut self, input: f64) -> f64 {
        let mid = self.ap_low.process(input);
        self.ap_high.process(mid)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StereoLr4ThreeBandCrossover {
    left: Lr4ThreeBandCrossover,
    right: Lr4ThreeBandCrossover,
}

impl StereoLr4ThreeBandCrossover {
    pub fn new(config: Lr4CrossoverConfig) -> Result<Self, Lr4CrossoverError> {
        Ok(Self {
            left: Lr4ThreeBandCrossover::new(config)?,
            right: Lr4ThreeBandCrossover::new(config)?,
        })
    }

    pub fn config(&self) -> Lr4CrossoverConfig {
        self.left.config()
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn set_crossover_frequencies(
        &mut self,
        low_crossover_hz: f64,
        high_crossover_hz: f64,
    ) -> Result<(), Lr4CrossoverError> {
        self.left
            .set_crossover_frequencies(low_crossover_hz, high_crossover_hz)?;
        self.right
            .set_crossover_frequencies(low_crossover_hz, high_crossover_hz)
    }

    pub fn set_band_gain_db(
        &mut self,
        band: BandId,
        gain_db: f64,
    ) -> Result<(), Lr4CrossoverError> {
        self.left.set_band_gain_db(band, gain_db)?;
        self.right.set_band_gain_db(band, gain_db)
    }

    pub fn set_band_mute(&mut self, band: BandId, mute: bool) {
        self.left.set_band_mute(band, mute);
        self.right.set_band_mute(band, mute);
    }

    pub fn set_band_solo(&mut self, band: BandId, solo: bool) {
        self.left.set_band_solo(band, solo);
        self.right.set_band_solo(band, solo);
    }

    pub fn set_band_phase_invert(&mut self, band: BandId, invert_phase: bool) {
        self.left.set_band_phase_invert(band, invert_phase);
        self.right.set_band_phase_invert(band, invert_phase);
    }

    pub fn process_stereo_sample(
        &mut self,
        left_in: f32,
        right_in: f32,
    ) -> Result<(ThreeBandSample, ThreeBandSample), Lr4CrossoverError> {
        let l = self.left.process_sample(left_in)?;
        let r = self.right.process_sample(right_in)?;
        Ok((l, r))
    }

    pub fn process_stereo_sum_block(
        &mut self,
        left_in: &[f32],
        right_in: &[f32],
        left_out: &mut [f32],
        right_out: &mut [f32],
    ) -> Result<(), Lr4CrossoverError> {
        if left_in.len() != right_in.len()
            || left_in.len() != left_out.len()
            || left_in.len() != right_out.len()
        {
            return Err(Lr4CrossoverError::BufferLengthMismatch);
        }
        self.left.process_sum_block(left_in, left_out)?;
        self.right.process_sum_block(right_in, right_out)
    }
}

#[cfg(test)]
mod tests;
