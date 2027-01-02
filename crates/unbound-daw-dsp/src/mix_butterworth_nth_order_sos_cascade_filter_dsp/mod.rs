#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::f64::consts::{LN_2, LN_10, PI, TAU};
use core::fmt;

const MAX_ORDER: usize = 16;
const MAX_BANDPASS_ORDER: usize = 8;
const MAX_SECTIONS: usize = MAX_ORDER / 2;
const MIN_SAMPLE_RATE: f64 = 1.0;
const MAX_SAMPLE_RATE: f64 = 1_536_000.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-30;
const MIN_MAGNITUDE_DB: f64 = -240.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterMode {
    LowPass,
    HighPass,
    BandPass,
}

impl FilterMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LowPass => "低通",
            Self::HighPass => "高通",
            Self::BandPass => "带通",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButterworthError {
    InvalidSampleRate,
    InvalidOrder,
    InvalidCutoffFrequency,
    InvalidBandEdges,
    BufferLengthMismatch,
    NonFiniteInput,
}

impl ButterworthError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且在有效范围内",
            Self::InvalidOrder => "滤波器阶数超出允许范围",
            Self::InvalidCutoffFrequency => "截止频率必须为有限正数且严格低于奈奎斯特频率",
            Self::InvalidBandEdges => "带通下截止频率必须严格小于上截止频率",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致",
            Self::NonFiniteInput => "检测到非有限数值输入",
        }
    }
}

impl fmt::Display for ButterworthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for ButterworthError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ButterworthConfig {
    pub mode: FilterMode,
    pub order: usize,
    pub sample_rate_hz: f64,
    pub low_cutoff_hz: f64,
    pub high_cutoff_hz: f64,
}

impl ButterworthConfig {
    pub fn low_pass(order: usize, sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        Self {
            mode: FilterMode::LowPass,
            order,
            sample_rate_hz,
            low_cutoff_hz: cutoff_hz,
            high_cutoff_hz: cutoff_hz,
        }
    }

    pub fn high_pass(order: usize, sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        Self {
            mode: FilterMode::HighPass,
            order,
            sample_rate_hz,
            low_cutoff_hz: cutoff_hz,
            high_cutoff_hz: cutoff_hz,
        }
    }

    pub fn band_pass(
        order: usize,
        sample_rate_hz: f64,
        low_cutoff_hz: f64,
        high_cutoff_hz: f64,
    ) -> Self {
        Self {
            mode: FilterMode::BandPass,
            order,
            sample_rate_hz,
            low_cutoff_hz,
            high_cutoff_hz,
        }
    }

    pub fn validate(&self) -> Result<(), ButterworthError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE
            || self.sample_rate_hz > MAX_SAMPLE_RATE
        {
            return Err(ButterworthError::InvalidSampleRate);
        }
        let nyquist = self.sample_rate_hz * 0.5;
        match self.mode {
            FilterMode::LowPass | FilterMode::HighPass => {
                if self.order == 0 || self.order > MAX_ORDER {
                    return Err(ButterworthError::InvalidOrder);
                }
                if !self.low_cutoff_hz.is_finite()
                    || self.low_cutoff_hz <= 0.0
                    || self.low_cutoff_hz >= nyquist
                {
                    return Err(ButterworthError::InvalidCutoffFrequency);
                }
            }
            FilterMode::BandPass => {
                if self.order == 0 || self.order > MAX_BANDPASS_ORDER {
                    return Err(ButterworthError::InvalidOrder);
                }
                if !self.low_cutoff_hz.is_finite()
                    || !self.high_cutoff_hz.is_finite()
                    || self.low_cutoff_hz <= 0.0
                    || self.high_cutoff_hz <= 0.0
                    || self.low_cutoff_hz >= nyquist
                    || self.high_cutoff_hz >= nyquist
                {
                    return Err(ButterworthError::InvalidCutoffFrequency);
                }
                if self.low_cutoff_hz >= self.high_cutoff_hz {
                    return Err(ButterworthError::InvalidBandEdges);
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SosSection {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl SosSection {
    pub fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn is_stable(&self) -> bool {
        self.b0.is_finite()
            && self.b1.is_finite()
            && self.b2.is_finite()
            && self.a1.is_finite()
            && self.a2.is_finite()
            && abs_f64(self.a2) < 1.0
            && abs_f64(self.a1) < 1.0 + self.a2
    }

    pub fn magnitude_squared_at_omega(&self, omega: f64) -> f64 {
        let (s1, c1) = sin_cos_f64(omega);
        let (s2, c2) = sin_cos_f64(2.0 * omega);
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = -(self.b1 * s1 + self.b2 * s2);
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = -(self.a1 * s1 + self.a2 * s2);
        let num_sq = num_re * num_re + num_im * num_im;
        let den_sq = den_re * den_re + den_im * den_im;
        if den_sq <= 1.0e-30 {
            return 0.0;
        }
        num_sq / den_sq
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn zero() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, section: &SosSection, x: f64) -> f64 {
        let y = flush_denormal(section.b0 * x + self.z1);
        self.z1 = flush_denormal(section.b1 * x - section.a1 * y + self.z2);
        self.z2 = flush_denormal(section.b2 * x - section.a2 * y);
        y
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ButterworthSosFilter {
    config: ButterworthConfig,
    sections: [SosSection; MAX_SECTIONS],
    states: [BiquadState; MAX_SECTIONS],
    section_count: usize,
    bypassed: bool,
}

impl ButterworthSosFilter {
    pub fn new(config: ButterworthConfig) -> Result<Self, ButterworthError> {
        let mut sections = [SosSection::identity(); MAX_SECTIONS];
        let section_count = design_sections(&config, &mut sections)?;
        Ok(Self {
            config,
            sections,
            states: [BiquadState::zero(); MAX_SECTIONS],
            section_count,
            bypassed: false,
        })
    }

    pub fn set_config(&mut self, config: ButterworthConfig) -> Result<(), ButterworthError> {
        let mut sections = [SosSection::identity(); MAX_SECTIONS];
        let section_count = design_sections(&config, &mut sections)?;
        self.config = config;
        self.sections = sections;
        self.section_count = section_count;
        Ok(())
    }

    pub fn config(&self) -> ButterworthConfig {
        self.config
    }

    pub fn order(&self) -> usize {
        self.config.order
    }

    pub fn section_count(&self) -> usize {
        self.section_count
    }

    pub fn section(&self, index: usize) -> Option<SosSection> {
        if index < self.section_count {
            Some(self.sections[index])
        } else {
            None
        }
    }

    pub fn slope_db_per_octave(&self) -> f64 {
        6.0 * (self.config.order as f64)
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        self.bypassed = bypassed;
    }

    pub fn is_bypassed(&self) -> bool {
        self.bypassed
    }

    pub fn reset(&mut self) {
        let mut idx = 0usize;
        while idx < MAX_SECTIONS {
            self.states[idx].reset();
            idx += 1;
        }
    }

    pub fn is_stable(&self) -> bool {
        let mut idx = 0usize;
        while idx < self.section_count {
            if !self.sections[idx].is_stable() {
                return false;
            }
            idx += 1;
        }
        true
    }

    pub fn process_sample(&mut self, sample: f64) -> f64 {
        if !sample.is_finite() {
            return 0.0;
        }
        if self.bypassed {
            return sample;
        }
        let mut acc = sample;
        let mut idx = 0usize;
        while idx < self.section_count {
            acc = self.states[idx].process(&self.sections[idx], acc);
            idx += 1;
        }
        if acc.is_finite() {
            flush_denormal(acc)
        } else {
            self.reset();
            0.0
        }
    }

    pub fn process_sample_f32(&mut self, sample: f32) -> f32 {
        self.process_sample(sample as f64) as f32
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), ButterworthError> {
        if input.len() != output.len() {
            return Err(ButterworthError::BufferLengthMismatch);
        }
        let mut idx = 0usize;
        while idx < input.len() {
            let x = input[idx];
            if !x.is_finite() {
                return Err(ButterworthError::NonFiniteInput);
            }
            output[idx] = self.process_sample(x);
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
    ) -> Result<(), ButterworthError> {
        if input.len() != output.len() {
            return Err(ButterworthError::BufferLengthMismatch);
        }
        let mut idx = 0usize;
        while idx < input.len() {
            let x = input[idx] as f64;
            if !x.is_finite() {
                return Err(ButterworthError::NonFiniteInput);
            }
            output[idx] = self.process_sample(x) as f32;
            idx += 1;
        }
        Ok(())
    }

    pub fn magnitude_response_at(&self, freq_hz: f64) -> f64 {
        if !freq_hz.is_finite() || freq_hz < 0.0 || freq_hz > self.config.sample_rate_hz * 0.5 {
            return 0.0;
        }
        let omega = TAU * freq_hz / self.config.sample_rate_hz;
        let mut mag_sq = 1.0;
        let mut idx = 0usize;
        while idx < self.section_count {
            mag_sq *= self.sections[idx].magnitude_squared_at_omega(omega);
            idx += 1;
        }
        if mag_sq <= 0.0 || !mag_sq.is_finite() {
            0.0
        } else {
            sqrt_f64(mag_sq)
        }
    }

    pub fn magnitude_db_at(&self, freq_hz: f64) -> f64 {
        let mag = self.magnitude_response_at(freq_hz);
        if mag <= 1.0e-12 {
            MIN_MAGNITUDE_DB
        } else {
            20.0 * log10_f64(mag)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoButterworthSosFilter {
    config: ButterworthConfig,
    sections: [SosSection; MAX_SECTIONS],
    left_states: [BiquadState; MAX_SECTIONS],
    right_states: [BiquadState; MAX_SECTIONS],
    section_count: usize,
    bypassed: bool,
}

impl StereoButterworthSosFilter {
    pub fn new(config: ButterworthConfig) -> Result<Self, ButterworthError> {
        let mut sections = [SosSection::identity(); MAX_SECTIONS];
        let section_count = design_sections(&config, &mut sections)?;
        Ok(Self {
            config,
            sections,
            left_states: [BiquadState::zero(); MAX_SECTIONS],
            right_states: [BiquadState::zero(); MAX_SECTIONS],
            section_count,
            bypassed: false,
        })
    }

    pub fn set_config(&mut self, config: ButterworthConfig) -> Result<(), ButterworthError> {
        let mut sections = [SosSection::identity(); MAX_SECTIONS];
        let section_count = design_sections(&config, &mut sections)?;
        self.config = config;
        self.sections = sections;
        self.section_count = section_count;
        Ok(())
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        self.bypassed = bypassed;
    }

    pub fn is_bypassed(&self) -> bool {
        self.bypassed
    }

    pub fn reset(&mut self) {
        let mut idx = 0usize;
        while idx < MAX_SECTIONS {
            self.left_states[idx].reset();
            self.right_states[idx].reset();
            idx += 1;
        }
    }

    pub fn process_sample(&mut self, left: f64, right: f64) -> (f64, f64) {
        let safe_l = if left.is_finite() { left } else { 0.0 };
        let safe_r = if right.is_finite() { right } else { 0.0 };
        if self.bypassed {
            return (safe_l, safe_r);
        }
        let mut acc_l = safe_l;
        let mut acc_r = safe_r;
        let mut idx = 0usize;
        while idx < self.section_count {
            acc_l = self.left_states[idx].process(&self.sections[idx], acc_l);
            acc_r = self.right_states[idx].process(&self.sections[idx], acc_r);
            idx += 1;
        }
        let out_l = if acc_l.is_finite() {
            flush_denormal(acc_l)
        } else {
            self.reset();
            0.0
        };
        let out_r = if acc_r.is_finite() {
            flush_denormal(acc_r)
        } else {
            self.reset();
            0.0
        };
        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), ButterworthError> {
        if left.len() != right.len() {
            return Err(ButterworthError::BufferLengthMismatch);
        }
        let mut idx = 0usize;
        while idx < left.len() {
            let (out_l, out_r) = self.process_sample(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }

    pub fn is_stable(&self) -> bool {
        let mut idx = 0usize;
        while idx < self.section_count {
            if !self.sections[idx].is_stable() {
                return false;
            }
            idx += 1;
        }
        true
    }

    pub fn section_count(&self) -> usize {
        self.section_count
    }

    pub fn config(&self) -> ButterworthConfig {
        self.config
    }
}

pub fn max_order() -> usize {
    MAX_ORDER
}

pub fn max_bandpass_order() -> usize {
    MAX_BANDPASS_ORDER
}

pub fn max_sections() -> usize {
    MAX_SECTIONS
}

fn design_sections(
    config: &ButterworthConfig,
    out: &mut [SosSection; MAX_SECTIONS],
) -> Result<usize, ButterworthError> {
    config.validate()?;
    match config.mode {
        FilterMode::LowPass => Ok(append_butterworth_lowpass(
            config.order,
            config.sample_rate_hz,
            config.low_cutoff_hz,
            out,
            0,
        )),
        FilterMode::HighPass => Ok(append_butterworth_highpass(
            config.order,
            config.sample_rate_hz,
            config.low_cutoff_hz,
            out,
            0,
        )),
        FilterMode::BandPass => {
            let count = append_butterworth_highpass(
                config.order,
                config.sample_rate_hz,
                config.low_cutoff_hz,
                out,
                0,
            );
            Ok(append_butterworth_lowpass(
                config.order,
                config.sample_rate_hz,
                config.high_cutoff_hz,
                out,
                count,
            ))
        }
    }
}

fn append_butterworth_lowpass(
    order: usize,
    sample_rate_hz: f64,
    cutoff_hz: f64,
    out: &mut [SosSection; MAX_SECTIONS],
    start: usize,
) -> usize {
    let k = tan_f64(PI * cutoff_hz / sample_rate_hz);
    let k2 = k * k;
    let pairs = order / 2;
    let mut cursor = start;
    let mut idx = 0usize;
    while idx < pairs {
        let phi = PI * ((2 * idx + 1) as f64) / ((2 * order) as f64);
        let damping = 2.0 * sin_f64(phi);
        let a0 = 1.0 + damping * k + k2;
        let inv_a0 = 1.0 / a0;
        let b0 = k2 * inv_a0;
        out[cursor] = SosSection {
            b0,
            b1: 2.0 * b0,
            b2: b0,
            a1: 2.0 * (k2 - 1.0) * inv_a0,
            a2: (1.0 - damping * k + k2) * inv_a0,
        };
        cursor += 1;
        idx += 1;
    }
    if order % 2 == 1 {
        let inv_a0 = 1.0 / (1.0 + k);
        let b0 = k * inv_a0;
        out[cursor] = SosSection {
            b0,
            b1: b0,
            b2: 0.0,
            a1: (k - 1.0) * inv_a0,
            a2: 0.0,
        };
        cursor += 1;
    }
    cursor
}

fn append_butterworth_highpass(
    order: usize,
    sample_rate_hz: f64,
    cutoff_hz: f64,
    out: &mut [SosSection; MAX_SECTIONS],
    start: usize,
) -> usize {
    let k = tan_f64(PI * cutoff_hz / sample_rate_hz);
    let k2 = k * k;
    let pairs = order / 2;
    let mut cursor = start;
    let mut idx = 0usize;
    while idx < pairs {
        let phi = PI * ((2 * idx + 1) as f64) / ((2 * order) as f64);
        let damping = 2.0 * sin_f64(phi);
        let a0 = 1.0 + damping * k + k2;
        let inv_a0 = 1.0 / a0;
        out[cursor] = SosSection {
            b0: inv_a0,
            b1: -2.0 * inv_a0,
            b2: inv_a0,
            a1: 2.0 * (k2 - 1.0) * inv_a0,
            a2: (1.0 - damping * k + k2) * inv_a0,
        };
        cursor += 1;
        idx += 1;
    }
    if order % 2 == 1 {
        let inv_a0 = 1.0 / (1.0 + k);
        out[cursor] = SosSection {
            b0: inv_a0,
            b1: -inv_a0,
            b2: 0.0,
            a1: (k - 1.0) * inv_a0,
            a2: 0.0,
        };
        cursor += 1;
    }
    cursor
}

fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn abs_f64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7fff_ffff_ffff_ffff)
}

fn floor_f64(x: f64) -> f64 {
    let t = (x as i64) as f64;
    if t > x { t - 1.0 } else { t }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut g = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    let mut iter = 0usize;
    while iter < 6 {
        g = 0.5 * (g + x / g);
        iter += 1;
    }
    g
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    if !x.is_finite() {
        return (0.0, 1.0);
    }
    let half_pi = PI * 0.5;
    let q_float = floor_f64((x + PI * 0.25) / half_pi);
    let q = (q_float as i64) & 3;
    let r = x - q_float * half_pi;
    let r2 = r * r;

    let mut s = r;
    let mut term_s = r;
    let mut n = 1usize;
    while n <= 8 {
        let d1 = (2 * n) as f64;
        let d2 = (2 * n + 1) as f64;
        term_s = -term_s * r2 / (d1 * d2);
        s += term_s;
        n += 1;
    }

    let mut c = 1.0;
    let mut term_c = 1.0;
    let mut m = 1usize;
    while m <= 8 {
        let d1 = (2 * m - 1) as f64;
        let d2 = (2 * m) as f64;
        term_c = -term_c * r2 / (d1 * d2);
        c += term_c;
        m += 1;
    }

    match q {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

fn sin_f64(x: f64) -> f64 {
    sin_cos_f64(x).0
}

fn tan_f64(x: f64) -> f64 {
    let (s, c) = sin_cos_f64(x);
    if abs_f64(c) <= 1.0e-15 {
        if s >= 0.0 { 1.0e15 } else { -1.0e15 }
    } else {
        s / c
    }
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -700.0;
    }
    let bits = x.to_bits();
    let exp_raw = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    let mut k = exp_raw;
    if m > 1.414_213_562_373_095_1 {
        m *= 0.5;
        k += 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut sum = 0.0;
    let mut pow = y;
    let mut n = 0usize;
    while n < 18 {
        sum += pow / ((2 * n + 1) as f64);
        pow *= y2;
        n += 1;
    }
    2.0 * sum + (k as f64) * LN_2
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

#[cfg(test)]
mod tests;
