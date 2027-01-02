#![cfg_attr(not(test), no_std)]

use core::f64::consts::{FRAC_PI_2, LN_2, LN_10, PI, SQRT_2, TAU};
use core::fmt;

const MAX_SECTIONS: usize = 5;
const MAX_ORDER: usize = 10;
const MIN_ORDER: usize = 2;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CUTOFF_HZ: f64 = 10.0;
const MAX_CUTOFF_NYQUIST_RATIO: f64 = 0.48;
const MIN_RIPPLE_DB: f64 = 0.01;
const MAX_RIPPLE_DB: f64 = 6.0;
const MIN_STOPBAND_ATTEN_DB: f64 = 20.0;
const MAX_STOPBAND_ATTEN_DB: f64 = 120.0;
const SQRT3: f64 = 1.7320508075688772935274463415059;
const DENORMAL_OFFSET: f64 = 1.0e-25;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EllipticGainMode {
    PassbandPeakZeroDb,
    DcUnity,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EllipticError {
    InvalidSampleRate { value_hz: f64 },
    InvalidCutoffFrequency { value_hz: f64, sample_rate_hz: f64 },
    InvalidOrder { value: usize },
    InvalidPassbandRipple { value_db: f64 },
    InvalidStopbandAttenuation { value_db: f64 },
    InvalidMix { value: f64 },
    NumericalInstability,
    BufferLengthMismatch { input_len: usize, output_len: usize },
}

impl fmt::Display for EllipticError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidSampleRate { value_hz } => {
                write!(f, "采样率超出合法范围（8000-384000 Hz）：{value_hz}")
            }
            Self::InvalidCutoffFrequency {
                value_hz,
                sample_rate_hz,
            } => {
                write!(
                    f,
                    "截止频率超出合法范围（采样率 {sample_rate_hz} Hz）：{value_hz} Hz"
                )
            }
            Self::InvalidOrder { value } => {
                write!(f, "滤波器阶数超出合法范围（2-10）：{value}")
            }
            Self::InvalidPassbandRipple { value_db } => {
                write!(f, "通带波纹超出合法范围（0.01-6.0 dB）：{value_db} dB")
            }
            Self::InvalidStopbandAttenuation { value_db } => {
                write!(f, "阻带衰减超出合法范围（20.0-120.0 dB）：{value_db} dB")
            }
            Self::InvalidMix { value } => {
                write!(f, "干湿比超出合法范围（0.0-1.0）：{value}")
            }
            Self::NumericalInstability => {
                write!(f, "椭圆滤波器系数计算出现数值不稳定")
            }
            Self::BufferLengthMismatch {
                input_len,
                output_len,
            } => {
                write!(
                    f,
                    "输入与输出缓冲区长度不一致：输入 {input_len}，输出 {output_len}"
                )
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EllipticFilterConfig {
    pub sample_rate_hz: f64,
    pub cutoff_hz: f64,
    pub order: usize,
    pub passband_ripple_db: f64,
    pub stopband_attenuation_db: f64,
    pub gain_mode: EllipticGainMode,
    pub mix: f64,
    pub bypassed: bool,
    pub denormal_guard: bool,
}

impl Default for EllipticFilterConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            cutoff_hz: 4_000.0,
            order: 6,
            passband_ripple_db: 0.5,
            stopband_attenuation_db: 60.0,
            gain_mode: EllipticGainMode::PassbandPeakZeroDb,
            mix: 1.0,
            bypassed: false,
            denormal_guard: true,
        }
    }
}

impl EllipticFilterConfig {
    pub fn validate(&self) -> Result<(), EllipticError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(EllipticError::InvalidSampleRate {
                value_hz: self.sample_rate_hz,
            });
        }
        let max_cutoff = self.sample_rate_hz * MAX_CUTOFF_NYQUIST_RATIO;
        if !self.cutoff_hz.is_finite()
            || self.cutoff_hz < MIN_CUTOFF_HZ
            || self.cutoff_hz > max_cutoff
        {
            return Err(EllipticError::InvalidCutoffFrequency {
                value_hz: self.cutoff_hz,
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.order < MIN_ORDER || self.order > MAX_ORDER {
            return Err(EllipticError::InvalidOrder { value: self.order });
        }
        if !self.passband_ripple_db.is_finite()
            || self.passband_ripple_db < MIN_RIPPLE_DB
            || self.passband_ripple_db > MAX_RIPPLE_DB
        {
            return Err(EllipticError::InvalidPassbandRipple {
                value_db: self.passband_ripple_db,
            });
        }
        if !self.stopband_attenuation_db.is_finite()
            || self.stopband_attenuation_db < MIN_STOPBAND_ATTEN_DB
            || self.stopband_attenuation_db > MAX_STOPBAND_ATTEN_DB
        {
            return Err(EllipticError::InvalidStopbandAttenuation {
                value_db: self.stopband_attenuation_db,
            });
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(EllipticError::InvalidMix { value: self.mix });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EllipticBiquadSection {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
    z1: f64,
    z2: f64,
}

impl EllipticBiquadSection {
    const fn identity() -> Self {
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

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn process_sample(&mut self, input: f64, denormal_guard: bool) -> f64 {
        let mut out = self.b0 * input + self.z1;
        let mut next_z1 = self.b1 * input - self.a1 * out + self.z2;
        let mut next_z2 = self.b2 * input - self.a2 * out;
        if denormal_guard {
            if next_z1.abs() < DENORMAL_OFFSET {
                next_z1 = 0.0;
            }
            if next_z2.abs() < DENORMAL_OFFSET {
                next_z2 = 0.0;
            }
            if out.abs() < DENORMAL_OFFSET {
                out = 0.0;
            }
        }
        self.z1 = next_z1;
        self.z2 = next_z2;
        out
    }

    pub fn pole_radius(&self) -> f64 {
        let disc = self.a1 * self.a1 - 4.0 * self.a2;
        if disc < 0.0 {
            sqrt_core(self.a2.max(0.0))
        } else {
            let s = sqrt_core(disc);
            let r1 = 0.5 * (-self.a1 + s);
            let r2 = 0.5 * (-self.a1 - s);
            r1.abs().max(r2.abs())
        }
    }

    pub fn complex_response(&self, omega_rad: f64) -> (f64, f64) {
        let (s1, c1) = sin_cos_core(omega_rad);
        let (s2, c2) = sin_cos_core(2.0 * omega_rad);
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = -(self.b1 * s1 + self.b2 * s2);
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = -(self.a1 * s1 + self.a2 * s2);
        let den_mag_sq = den_re * den_re + den_im * den_im;
        if den_mag_sq <= 1.0e-30 {
            return (0.0, 0.0);
        }
        let re = (num_re * den_re + num_im * den_im) / den_mag_sq;
        let im = (num_im * den_re - num_re * den_im) / den_mag_sq;
        (re, im)
    }

    fn is_finite_and_stable(&self) -> bool {
        self.b0.is_finite()
            && self.b1.is_finite()
            && self.b2.is_finite()
            && self.a1.is_finite()
            && self.a2.is_finite()
            && self.pole_radius() < 1.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EllipticDesignSummary {
    pub order: usize,
    pub section_count: usize,
    pub selectivity_k: f64,
    pub cutoff_hz: f64,
    pub stopband_edge_hz: f64,
    pub transition_width_hz: f64,
    pub output_gain: f64,
    pub dc_gain_db: f64,
    pub max_pole_radius: f64,
    pub is_stable: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct EllipticCauerLowpassDsp {
    config: EllipticFilterConfig,
    sections: [EllipticBiquadSection; MAX_SECTIONS],
    section_count: usize,
    output_gain: f64,
    selectivity_k: f64,
    stopband_edge_hz: f64,
    max_pole_radius: f64,
}

impl EllipticCauerLowpassDsp {
    pub fn new(config: EllipticFilterConfig) -> Result<Self, EllipticError> {
        config.validate()?;
        let mut instance = Self {
            config,
            sections: [EllipticBiquadSection::identity(); MAX_SECTIONS],
            section_count: 0,
            output_gain: 1.0,
            selectivity_k: 0.0,
            stopband_edge_hz: config.cutoff_hz,
            max_pole_radius: 0.0,
        };
        instance.redesign(config)?;
        Ok(instance)
    }

    pub fn config(&self) -> EllipticFilterConfig {
        self.config
    }

    pub fn update_config(&mut self, config: EllipticFilterConfig) -> Result<(), EllipticError> {
        config.validate()?;
        self.redesign(config)?;
        self.config = config;
        Ok(())
    }

    pub fn set_mix(&mut self, mix: f64) -> Result<(), EllipticError> {
        if !mix.is_finite() || !(0.0..=1.0).contains(&mix) {
            return Err(EllipticError::InvalidMix { value: mix });
        }
        self.config.mix = mix;
        Ok(())
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        self.config.bypassed = bypassed;
    }

    pub fn reset(&mut self) {
        for idx in 0..self.section_count {
            self.sections[idx].reset();
        }
    }

    pub fn sections(&self) -> &[EllipticBiquadSection] {
        &self.sections[..self.section_count]
    }

    pub fn summary(&self) -> EllipticDesignSummary {
        let dc_mag = self.magnitude_response_at_hz(0.0);
        let dc_gain_db = linear_to_db(dc_mag);
        let transition_width_hz = (self.stopband_edge_hz - self.config.cutoff_hz).max(0.0);
        EllipticDesignSummary {
            order: self.config.order,
            section_count: self.section_count,
            selectivity_k: self.selectivity_k,
            cutoff_hz: self.config.cutoff_hz,
            stopband_edge_hz: self.stopband_edge_hz,
            transition_width_hz,
            output_gain: self.output_gain,
            dc_gain_db,
            max_pole_radius: self.max_pole_radius,
            is_stable: self.max_pole_radius < 1.0 && self.max_pole_radius.is_finite(),
        }
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let dry = if input.is_finite() { input } else { 0.0 };
        if self.config.bypassed {
            return dry;
        }
        let guard = self.config.denormal_guard;
        let mut x = dry;
        for idx in 0..self.section_count {
            x = self.sections[idx].process_sample(x, guard);
        }
        let wet = if x.is_finite() {
            x * self.output_gain
        } else {
            self.reset();
            0.0
        };
        dry + (wet - dry) * self.config.mix
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<usize, EllipticError> {
        if input.len() != output.len() {
            return Err(EllipticError::BufferLengthMismatch {
                input_len: input.len(),
                output_len: output.len(),
            });
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample(*src);
        }
        Ok(input.len())
    }

    pub fn process_block_in_place(&mut self, buffer: &mut [f64]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn complex_response_at_hz(&self, freq_hz: f64) -> (f64, f64) {
        if !freq_hz.is_finite() || freq_hz < 0.0 {
            return (0.0, 0.0);
        }
        let omega = TAU * freq_hz / self.config.sample_rate_hz;
        let mut re = self.output_gain;
        let mut im = 0.0;
        for sec in self.sections.iter().take(self.section_count) {
            let (sre, sim) = sec.complex_response(omega);
            let next_re = re * sre - im * sim;
            let next_im = re * sim + im * sre;
            re = next_re;
            im = next_im;
        }
        (re, im)
    }

    pub fn magnitude_response_at_hz(&self, freq_hz: f64) -> f64 {
        let (re, im) = self.complex_response_at_hz(freq_hz);
        sqrt_core(re * re + im * im)
    }

    pub fn magnitude_response_db_at_hz(&self, freq_hz: f64) -> f64 {
        linear_to_db(self.magnitude_response_at_hz(freq_hz))
    }

    pub fn phase_response_rad_at_hz(&self, freq_hz: f64) -> f64 {
        let (re, im) = self.complex_response_at_hz(freq_hz);
        atan2_core(im, re)
    }

    pub fn group_delay_samples_at_hz(&self, freq_hz: f64) -> f64 {
        let delta_hz = (self.config.sample_rate_hz * 1.0e-5).max(0.1);
        let f_lo = (freq_hz - delta_hz).max(0.0);
        let f_hi = (freq_hz + delta_hz).min(self.config.sample_rate_hz * 0.499);
        if f_hi <= f_lo {
            return 0.0;
        }
        let p_lo = self.phase_response_rad_at_hz(f_lo);
        let p_hi = self.phase_response_rad_at_hz(f_hi);
        let mut dphi = p_hi - p_lo;
        while dphi > PI {
            dphi -= TAU;
        }
        while dphi < -PI {
            dphi += TAU;
        }
        let domega = TAU * (f_hi - f_lo) / self.config.sample_rate_hz;
        if domega <= 1.0e-18 {
            return 0.0;
        }
        -dphi / domega
    }

    fn redesign(&mut self, config: EllipticFilterConfig) -> Result<(), EllipticError> {
        let order = config.order;
        let order_f = order as f64;
        let ep = sqrt_core((pow10_core(config.passband_ripple_db * 0.1) - 1.0).max(1.0e-15));
        let es = sqrt_core((pow10_core(config.stopband_attenuation_db * 0.1) - 1.0).max(1.0e-15));
        let k1 = ep / es;
        if !k1.is_finite() || k1 <= 0.0 || k1 >= 1.0 {
            return Err(EllipticError::NumericalInstability);
        }
        let k1_prime = sqrt_core((1.0 - k1 * k1).max(0.0));
        let k_big1 = elliptic_k_from_prime(k1_prime);
        let k_big1_prime = elliptic_k_from_prime(k1);
        let q1 = exp_core(-PI * k_big1_prime / k_big1);
        if !q1.is_finite() || q1 <= 0.0 || q1 >= 1.0 {
            return Err(EllipticError::NumericalInstability);
        }
        let q = pow_core(q1, 1.0 / order_f);
        let k = modularity_from_nome(q);
        if !k.is_finite() || k <= 0.0 || k >= 1.0 {
            return Err(EllipticError::NumericalInstability);
        }
        let k_prime = sqrt_core((1.0 - k * k).max(0.0));
        let k_big = elliptic_k_from_prime(k_prime);
        let k_big_prime = elliptic_k_from_prime(k);

        let target_sn = 1.0 / sqrt_core(1.0 + ep * ep);
        let v_raw = inverse_sn_real(target_sn, k1_prime, k_big1_prime);
        let u0 = (v_raw / k_big1_prime) * k_big_prime;
        let (s0, c0, d0) = jacobi_elliptic_u(u0, k_prime);
        if !s0.is_finite() || !c0.is_finite() || !d0.is_finite() || c0.abs() < 1.0e-15 {
            return Err(EllipticError::NumericalInstability);
        }

        let warp_tan = tan_core(PI * config.cutoff_hz / config.sample_rate_hz);
        if !warp_tan.is_finite() || warp_tan <= 1.0e-12 {
            return Err(EllipticError::NumericalInstability);
        }
        let c_warp = 1.0 / warp_tan;
        let c_sq = c_warp * c_warp;

        let pairs = order / 2;
        let is_odd = (order % 2) == 1;
        let mut new_sections = [EllipticBiquadSection::identity(); MAX_SECTIONS];
        let mut count = 0usize;
        let mut max_radius = 0.0f64;

        if is_odd {
            let sigma0 = s0 / c0;
            if !sigma0.is_finite() || sigma0 <= 0.0 {
                return Err(EllipticError::NumericalInstability);
            }
            let a0 = c_warp + sigma0;
            let b0 = sigma0 / a0;
            let b1 = sigma0 / a0;
            let a1 = (sigma0 - c_warp) / a0;
            let sec = EllipticBiquadSection {
                b0,
                b1,
                b2: 0.0,
                a1,
                a2: 0.0,
                z1: self.sections[count].z1,
                z2: 0.0,
            };
            if !sec.is_finite_and_stable() {
                return Err(EllipticError::NumericalInstability);
            }
            let r = sec.pole_radius();
            if r > max_radius {
                max_radius = r;
            }
            new_sections[count] = sec;
            count += 1;
        }

        for m in 1..=pairs {
            let index = if is_odd {
                (2 * m) as f64
            } else {
                (2 * m - 1) as f64
            };
            let u_m = (index / order_f) * k_big;
            let (sm, cm, dm) = jacobi_elliptic_u(u_m, k);
            if !sm.is_finite() || !cm.is_finite() || !dm.is_finite() || sm.abs() < 1.0e-15 {
                return Err(EllipticError::NumericalInstability);
            }
            let omega_z = 1.0 / (k * sm);
            let denom = 1.0 - (dm * s0) * (dm * s0);
            if !denom.is_finite() || denom <= 1.0e-15 {
                return Err(EllipticError::NumericalInstability);
            }
            let sigma = -(cm * dm * s0 * c0) / denom;
            let omega_p = (sm * d0) / denom;
            if !sigma.is_finite() || !omega_p.is_finite() || sigma >= 0.0 {
                return Err(EllipticError::NumericalInstability);
            }

            let wz_sq = omega_z * omega_z;
            let r_sq = sigma * sigma + omega_p * omega_p;
            let a0 = c_sq - 2.0 * sigma * c_warp + r_sq;
            if !a0.is_finite() || a0.abs() < 1.0e-18 {
                return Err(EllipticError::NumericalInstability);
            }
            let num_scale = r_sq / wz_sq;
            let b0 = num_scale * (c_sq + wz_sq) / a0;
            let b1 = num_scale * (2.0 * (wz_sq - c_sq)) / a0;
            let b2 = b0;
            let a1 = 2.0 * (r_sq - c_sq) / a0;
            let a2 = (c_sq + 2.0 * sigma * c_warp + r_sq) / a0;

            let sec = EllipticBiquadSection {
                b0,
                b1,
                b2,
                a1,
                a2,
                z1: self.sections[count].z1,
                z2: self.sections[count].z2,
            };
            if !sec.is_finite_and_stable() {
                return Err(EllipticError::NumericalInstability);
            }
            let r = sec.pole_radius();
            if r > max_radius {
                max_radius = r;
            }
            new_sections[count] = sec;
            count += 1;
        }

        let stopband_edge_hz = (atan_core(warp_tan / k) / PI) * config.sample_rate_hz;
        let output_gain = match config.gain_mode {
            EllipticGainMode::DcUnity => 1.0,
            EllipticGainMode::PassbandPeakZeroDb => {
                if is_odd {
                    1.0
                } else {
                    pow10_core(-config.passband_ripple_db * 0.05)
                }
            }
        };

        self.sections = new_sections;
        self.section_count = count;
        self.output_gain = output_gain;
        self.selectivity_k = k;
        self.stopband_edge_hz = stopband_edge_hz;
        self.max_pole_radius = max_radius;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
pub struct StereoEllipticCauerLowpassDsp {
    left: EllipticCauerLowpassDsp,
    right: EllipticCauerLowpassDsp,
}

impl StereoEllipticCauerLowpassDsp {
    pub fn new(config: EllipticFilterConfig) -> Result<Self, EllipticError> {
        let left = EllipticCauerLowpassDsp::new(config)?;
        let right = EllipticCauerLowpassDsp::new(config)?;
        Ok(Self { left, right })
    }

    pub fn update_config(&mut self, config: EllipticFilterConfig) -> Result<(), EllipticError> {
        config.validate()?;
        self.left.update_config(config)?;
        self.right.update_config(config)?;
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

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<usize, EllipticError> {
        if left.len() != right.len() {
            return Err(EllipticError::BufferLengthMismatch {
                input_len: left.len(),
                output_len: right.len(),
            });
        }
        self.left.process_block_in_place(left);
        self.right.process_block_in_place(right);
        Ok(left.len())
    }

    pub fn summary(&self) -> EllipticDesignSummary {
        self.left.summary()
    }
}

fn linear_to_db(magnitude: f64) -> f64 {
    if magnitude <= 1.0e-12 {
        -240.0
    } else {
        20.0 * ln_core(magnitude) / LN_10
    }
}

fn sqrt_core(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    if x <= 0.0 {
        return 0.0;
    }
    let mut guess = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    if !guess.is_finite() || guess <= 0.0 {
        guess = 1.0;
    }
    for _ in 0..7 {
        guess = 0.5 * (guess + x / guess);
    }
    guess
}

fn floor_core(x: f64) -> f64 {
    if !x.is_finite() || x.abs() >= 4.5e15 {
        return x;
    }
    let i = x as i64;
    let f = i as f64;
    if f > x { f - 1.0 } else { f }
}

fn exp_core(x: f64) -> f64 {
    if !x.is_finite() {
        if x > 0.0 {
            return f64::INFINITY;
        }
        return 0.0;
    }
    if x > 709.0 {
        return f64::MAX;
    }
    if x < -745.0 {
        return 0.0;
    }
    let k_f = floor_core(x / LN_2 + 0.5);
    let k = k_f as i32;
    let r = x - k_f * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    for n in 1..=24 {
        term *= r / (n as f64);
        sum += term;
        if term.abs() < 1.0e-17 {
            break;
        }
    }
    let exp_bits = ((k + 1023) as u64) << 52;
    sum * f64::from_bits(exp_bits)
}

fn ln_core(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    if x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 52) & 0x7ff) as i32 - 1023;
    let mut mant = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    if mant > SQRT_2 {
        mant *= 0.5;
        exp += 1;
    }
    let t = (mant - 1.0) / (mant + 1.0);
    let t2 = t * t;
    let mut power = t;
    let mut sum = t;
    for n in 1..=16 {
        power *= t2;
        let term = power / ((2 * n + 1) as f64);
        sum += term;
        if term.abs() < 1.0e-17 {
            break;
        }
    }
    2.0 * sum + (exp as f64) * LN_2
}

fn pow10_core(x: f64) -> f64 {
    exp_core(x * LN_10)
}

fn pow_core(base: f64, exponent: f64) -> f64 {
    if base <= 0.0 {
        return 0.0;
    }
    exp_core(exponent * ln_core(base))
}

fn sin_cos_core(x: f64) -> (f64, f64) {
    if !x.is_finite() {
        return (0.0, 0.0);
    }
    let turns = floor_core(x / TAU + 0.5);
    let mut r = x - turns * TAU;
    let mut sin_sign = 1.0;
    let mut cos_sign = 1.0;
    if r < 0.0 {
        r = -r;
        sin_sign = -1.0;
    }
    if r > FRAC_PI_2 {
        r = PI - r;
        cos_sign = -1.0;
    }
    let swap = r > FRAC_PI_2 * 0.5;
    if swap {
        r = FRAC_PI_2 - r;
    }
    let r2 = r * r;
    let mut sin_term = r;
    let mut sin_sum = r;
    let mut cos_term = 1.0;
    let mut cos_sum = 1.0;
    for n in 1..=11 {
        let d1 = (2 * n) as f64;
        let d2 = (2 * n + 1) as f64;
        cos_term *= -r2 / ((d1 - 1.0) * d1);
        cos_sum += cos_term;
        sin_term *= -r2 / (d1 * d2);
        sin_sum += sin_term;
    }
    if swap {
        (cos_sum * sin_sign, sin_sum * cos_sign)
    } else {
        (sin_sum * sin_sign, cos_sum * cos_sign)
    }
}

fn tan_core(x: f64) -> f64 {
    let (s, c) = sin_cos_core(x);
    s / c
}

fn atan_core(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { FRAC_PI_2 } else { -FRAC_PI_2 };
    }
    let mut sign = 1.0;
    let mut v = x;
    if v < 0.0 {
        sign = -1.0;
        v = -v;
    }
    let invert = v > 1.0;
    if invert {
        v = 1.0 / v;
    }
    let shifted = v > 0.2679491924311227;
    if shifted {
        v = (SQRT3 * v - 1.0) / (SQRT3 + v);
    }
    let v2 = v * v;
    let mut power = v;
    let mut sum = v;
    for n in 1..=14 {
        power *= -v2;
        let term = power / ((2 * n + 1) as f64);
        sum += term;
        if term.abs() < 1.0e-17 {
            break;
        }
    }
    if shifted {
        sum += PI / 6.0;
    }
    if invert {
        sum = FRAC_PI_2 - sum;
    }
    sum * sign
}

fn atan2_core(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        atan_core(y / x)
    } else if x < 0.0 {
        if y >= 0.0 {
            atan_core(y / x) + PI
        } else {
            atan_core(y / x) - PI
        }
    } else if y > 0.0 {
        FRAC_PI_2
    } else if y < 0.0 {
        -FRAC_PI_2
    } else {
        0.0
    }
}

fn asin_core(x: f64) -> f64 {
    let clamped = x.clamp(-1.0, 1.0);
    let denom = sqrt_core((1.0 - clamped * clamped).max(0.0));
    atan2_core(clamped, denom)
}

fn agm_core(mut a: f64, mut b: f64) -> f64 {
    for _ in 0..32 {
        let next_a = 0.5 * (a + b);
        let next_b = sqrt_core((a * b).max(0.0));
        if (next_a - next_b).abs() <= 1.0e-15 * next_a.abs().max(1.0) {
            return next_a;
        }
        a = next_a;
        b = next_b;
    }
    0.5 * (a + b)
}

fn elliptic_k_from_prime(k_prime: f64) -> f64 {
    let g = agm_core(1.0, k_prime.clamp(0.0, 1.0));
    if g <= 1.0e-30 {
        return 1.0e30;
    }
    FRAC_PI_2 / g
}

fn modularity_from_nome(q: f64) -> f64 {
    let mut theta2_sum = 0.0;
    let mut theta3_sum = 1.0;
    for m in 0..=16 {
        let e2 = (m * (m + 1)) as f64;
        let t2 = pow_core(q, e2);
        theta2_sum += t2;
        if m >= 1 {
            let e3 = (m * m) as f64;
            let t3 = pow_core(q, e3);
            theta3_sum += 2.0 * t3;
            if t3 < 1.0e-18 && t2 < 1.0e-18 {
                break;
            }
        }
    }
    let theta2 = 2.0 * pow_core(q, 0.25) * theta2_sum;
    let ratio = theta2 / theta3_sum;
    (ratio * ratio).clamp(0.0, 1.0)
}

fn jacobi_elliptic_u(u: f64, k: f64) -> (f64, f64, f64) {
    let k_clamped = k.clamp(0.0, 1.0);
    if k_clamped <= 1.0e-15 {
        let (s, c) = sin_cos_core(u);
        return (s, c, 1.0);
    }
    let mut a_arr = [0.0f64; 32];
    let mut c_arr = [0.0f64; 32];
    let mut a = 1.0;
    let mut b = sqrt_core((1.0 - k_clamped * k_clamped).max(0.0));
    let mut c = k_clamped;
    let mut steps = 0usize;
    a_arr[0] = a;
    c_arr[0] = c;
    while c.abs() > 1.0e-15 * a && steps < 31 {
        let next_a = 0.5 * (a + b);
        let next_b = sqrt_core((a * b).max(0.0));
        let next_c = 0.5 * (a - b);
        steps += 1;
        a = next_a;
        b = next_b;
        c = next_c;
        a_arr[steps] = a;
        c_arr[steps] = c;
    }
    let mut scale = 1.0;
    for _ in 0..steps {
        scale *= 2.0;
    }
    let mut phi = scale * a_arr[steps] * u;
    let mut idx = steps;
    while idx > 0 {
        let (s_phi, _) = sin_cos_core(phi);
        let ratio = (c_arr[idx] / a_arr[idx]) * s_phi;
        phi = 0.5 * (phi + asin_core(ratio));
        idx -= 1;
    }
    let (sn, cn) = sin_cos_core(phi);
    let dn = sqrt_core((1.0 - k_clamped * k_clamped * sn * sn).max(0.0));
    (sn, cn, dn)
}

fn inverse_sn_real(target: f64, k: f64, k_big: f64) -> f64 {
    let clamped = target.clamp(0.0, 1.0);
    let mut lo = 0.0;
    let mut hi = k_big;
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        let (sn, _, _) = jacobi_elliptic_u(mid, k);
        if sn < clamped {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

#[cfg(test)]
mod tests;
