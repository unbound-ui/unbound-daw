#![cfg_attr(not(test), no_std)]

use core::f64::consts::PI;

const MAX_SECTIONS: usize = 6;
const MAX_CHANNELS: usize = 8;
const MAX_ORDER_LOWPASS: usize = 12;
const MAX_ORDER_NOTCH: usize = 6;
const MIN_SAMPLE_RATE_HZ: f64 = 1000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MIN_STOPBAND_DB: f64 = 10.0;
const MAX_STOPBAND_DB: f64 = 140.0;
const MIN_PASSBAND_LOSS_DB: f64 = 0.01;
const MAX_PASSBAND_LOSS_DB: f64 = 20.0;
const MIN_Q: f64 = 0.1;
const MAX_Q: f64 = 100.0;
const DENORMAL_FLOOR: f64 = 1.0e-30;
const LN2: f64 = core::f64::consts::LN_2;
const FRAC_PI_2: f64 = core::f64::consts::FRAC_PI_2;
const FRAC_PI_6: f64 = core::f64::consts::FRAC_PI_6;
const SQRT2: f64 = core::f64::consts::SQRT_2;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterError {
    InvalidSampleRate,
    InvalidOrder,
    InvalidFrequency,
    InvalidBandwidth,
    InvalidStopbandAttenuation,
    InvalidPassbandLoss,
    InvalidQualityFactor,
    InvalidChannelIndex,
    NonFiniteInput,
    UnstableCoefficient,
    OrderExceedsLimit,
    SectionOverflow,
}

impl FilterError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => {
                "采样率超出有效范围，须位于 1000 Hz 至 768000 Hz 之间且为有限值。"
            }
            Self::InvalidOrder => "滤波器阶数无效，低通须为 1 至 12 阶，陷波原型须为 1 至 6 阶。",
            Self::InvalidFrequency => "频率参数无效，须为正有限值且严格低于奈奎斯特频率。",
            Self::InvalidBandwidth => {
                "阻带带宽参数无效，须为正有限值且上下边频须严格位于采样边界内。"
            }
            Self::InvalidStopbandAttenuation => {
                "阻带衰减量无效，须位于 10 dB 至 140 dB 之间且为有限值。"
            }
            Self::InvalidPassbandLoss => {
                "通带允许衰减量无效，须位于 0.01 dB 至 20 dB 之间且严格小于阻带衰减量。"
            }
            Self::InvalidQualityFactor => "品质因数无效，须位于 0.1 至 100 之间且为有限值。",
            Self::InvalidChannelIndex => "通道索引超出最大支持通道数 8。",
            Self::NonFiniteInput => "输入参数包含非有限浮点数。",
            Self::UnstableCoefficient => "计算得到的滤波器极点未严格位于单位圆内。",
            Self::OrderExceedsLimit => "满足指标所需的最小阶数超出当前实现上限。",
            Self::SectionOverflow => "二阶节级联数量超出固定容量上限。",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterTopology {
    Lowpass,
    Notch,
    ExactBiquadNotch,
}

impl FilterTopology {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Lowpass => "切比雪夫 II 型阻带等波纹低通",
            Self::Notch => "切比雪夫 II 型阻带等波纹陷波",
            Self::ExactBiquadNotch => "切比雪夫对齐双二阶精准陷波",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChebyshevType2Config {
    pub sample_rate_hz: f64,
    pub topology: FilterTopology,
    pub order: usize,
    pub stopband_freq_hz: f64,
    pub notch_bandwidth_hz: f64,
    pub stopband_attenuation_db: f64,
    pub notch_q: f64,
}

impl ChebyshevType2Config {
    pub fn lowpass(
        sample_rate_hz: f64,
        order: usize,
        stopband_freq_hz: f64,
        stopband_attenuation_db: f64,
    ) -> Self {
        Self {
            sample_rate_hz,
            topology: FilterTopology::Lowpass,
            order,
            stopband_freq_hz,
            notch_bandwidth_hz: 0.0,
            stopband_attenuation_db,
            notch_q: 1.0,
        }
    }

    pub fn notch(
        sample_rate_hz: f64,
        prototype_order: usize,
        center_freq_hz: f64,
        bandwidth_hz: f64,
        stopband_attenuation_db: f64,
    ) -> Self {
        Self {
            sample_rate_hz,
            topology: FilterTopology::Notch,
            order: prototype_order,
            stopband_freq_hz: center_freq_hz,
            notch_bandwidth_hz: bandwidth_hz,
            stopband_attenuation_db,
            notch_q: 1.0,
        }
    }

    pub fn exact_biquad_notch(sample_rate_hz: f64, center_freq_hz: f64, notch_q: f64) -> Self {
        Self {
            sample_rate_hz,
            topology: FilterTopology::ExactBiquadNotch,
            order: 2,
            stopband_freq_hz: center_freq_hz,
            notch_bandwidth_hz: 0.0,
            stopband_attenuation_db: 60.0,
            notch_q,
        }
    }

    pub fn validate(&self) -> Result<(), FilterError> {
        if !is_finite_f64(self.sample_rate_hz)
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(FilterError::InvalidSampleRate);
        }
        let nyquist = 0.5 * self.sample_rate_hz;
        if !is_finite_f64(self.stopband_freq_hz)
            || self.stopband_freq_hz <= 0.0
            || self.stopband_freq_hz >= nyquist * 0.995
        {
            return Err(FilterError::InvalidFrequency);
        }
        match self.topology {
            FilterTopology::Lowpass => {
                if self.order == 0 || self.order > MAX_ORDER_LOWPASS {
                    return Err(FilterError::InvalidOrder);
                }
                if !is_finite_f64(self.stopband_attenuation_db)
                    || self.stopband_attenuation_db < MIN_STOPBAND_DB
                    || self.stopband_attenuation_db > MAX_STOPBAND_DB
                {
                    return Err(FilterError::InvalidStopbandAttenuation);
                }
            }
            FilterTopology::Notch => {
                if self.order == 0 || self.order > MAX_ORDER_NOTCH {
                    return Err(FilterError::InvalidOrder);
                }
                if !is_finite_f64(self.stopband_attenuation_db)
                    || self.stopband_attenuation_db < MIN_STOPBAND_DB
                    || self.stopband_attenuation_db > MAX_STOPBAND_DB
                {
                    return Err(FilterError::InvalidStopbandAttenuation);
                }
                if !is_finite_f64(self.notch_bandwidth_hz) || self.notch_bandwidth_hz <= 0.0 {
                    return Err(FilterError::InvalidBandwidth);
                }
                let half_bw = 0.5 * self.notch_bandwidth_hz;
                if self.stopband_freq_hz - half_bw <= 0.5
                    || self.stopband_freq_hz + half_bw >= nyquist * 0.995
                {
                    return Err(FilterError::InvalidBandwidth);
                }
            }
            FilterTopology::ExactBiquadNotch => {
                if !is_finite_f64(self.notch_q) || self.notch_q < MIN_Q || self.notch_q > MAX_Q {
                    return Err(FilterError::InvalidQualityFactor);
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Complex {
    re: f64,
    im: f64,
}

impl Complex {
    fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    fn norm_sq(self) -> f64 {
        self.re * self.re + self.im * self.im
    }

    fn norm(self) -> f64 {
        sqrt_f64(self.norm_sq())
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
        let den = rhs.norm_sq();
        if den <= 1.0e-30 {
            return Self { re: 0.0, im: 0.0 };
        }
        Self {
            re: (self.re * rhs.re + self.im * rhs.im) / den,
            im: (self.im * rhs.re - self.re * rhs.im) / den,
        }
    }

    fn sqrt(self) -> Self {
        let r = self.norm();
        if r == 0.0 {
            return Self::new(0.0, 0.0);
        }
        let re = sqrt_f64(0.5 * (r + self.re));
        let im_mag = sqrt_f64(0.5 * (r - self.re));
        let im = if self.im < 0.0 { -im_mag } else { im_mag };
        Self::new(re, im)
    }

    fn inv(self) -> Self {
        let d = self.norm_sq();
        if d <= 1.0e-30 {
            return Self::new(0.0, 0.0);
        }
        Self::new(self.re / d, -self.im / d)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BiquadSos {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadSos {
    pub fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn pole_radius(&self) -> f64 {
        let disc = self.a1 * self.a1 - 4.0 * self.a2;
        if disc < 0.0 {
            sqrt_f64(self.a2.max(0.0))
        } else {
            let s = sqrt_f64(disc);
            let r1 = abs_f64(0.5 * (-self.a1 + s));
            let r2 = abs_f64(0.5 * (-self.a1 - s));
            r1.max(r2)
        }
    }

    pub fn frequency_response(&self, omega_rad: f64) -> (f64, f64) {
        let c1 = cos_f64(omega_rad);
        let s1 = -sin_f64(omega_rad);
        let c2 = cos_f64(2.0 * omega_rad);
        let s2 = -sin_f64(2.0 * omega_rad);
        let num = Complex::new(
            self.b0 + self.b1 * c1 + self.b2 * c2,
            self.b1 * s1 + self.b2 * s2,
        );
        let den = Complex::new(
            1.0 + self.a1 * c1 + self.a2 * c2,
            self.a1 * s1 + self.a2 * s2,
        );
        let h = num.div(den);
        (h.re, h.im)
    }

    pub fn is_finite(&self) -> bool {
        is_finite_f64(self.b0)
            && is_finite_f64(self.b1)
            && is_finite_f64(self.b2)
            && is_finite_f64(self.a1)
            && is_finite_f64(self.a2)
    }

    pub fn dc_gain(&self) -> f64 {
        let num = self.b0 + self.b1 + self.b2;
        let den = 1.0 + self.a1 + self.a2;
        if abs_f64(den) < 1.0e-15 {
            1.0
        } else {
            num / den
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Df2tState {
    z1: f64,
    z2: f64,
}

impl Df2tState {
    fn zero() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn tick(&mut self, sos: &BiquadSos, x: f64) -> f64 {
        let input = sanitize_sample(x);
        let y = sanitize_sample(sos.b0 * input + self.z1);
        self.z1 = sanitize_sample(sos.b1 * input - sos.a1 * y + self.z2);
        self.z2 = sanitize_sample(sos.b2 * input - sos.a2 * y);
        y
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FilterSpecAudit {
    pub topology: FilterTopology,
    pub section_count: usize,
    pub max_pole_radius: f64,
    pub dc_gain_db: f64,
    pub max_passband_droop_db: f64,
    pub max_stopband_gain_db: f64,
    pub min_notch_gain_db: f64,
    pub is_stable: bool,
    pub is_stopband_compliant: bool,
    pub fnv1a_checksum: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChebyshevType2Filter {
    config: ChebyshevType2Config,
    sections: [BiquadSos; MAX_SECTIONS],
    section_count: usize,
    states: [[Df2tState; MAX_SECTIONS]; MAX_CHANNELS],
    max_pole_radius: f64,
    checksum: u64,
}

impl ChebyshevType2Filter {
    pub fn new(config: ChebyshevType2Config) -> Result<Self, FilterError> {
        let (sections, section_count) = synthesize_sections(&config)?;
        let max_pole_radius = compute_max_pole_radius(&sections, section_count)?;
        let checksum = compute_checksum(&config, &sections, section_count);
        Ok(Self {
            config,
            sections,
            section_count,
            states: [[Df2tState::zero(); MAX_SECTIONS]; MAX_CHANNELS],
            max_pole_radius,
            checksum,
        })
    }

    pub fn reconfigure(&mut self, config: ChebyshevType2Config) -> Result<(), FilterError> {
        let (sections, section_count) = synthesize_sections(&config)?;
        let max_pole_radius = compute_max_pole_radius(&sections, section_count)?;
        let checksum = compute_checksum(&config, &sections, section_count);
        self.config = config;
        self.sections = sections;
        self.section_count = section_count;
        self.max_pole_radius = max_pole_radius;
        self.checksum = checksum;
        Ok(())
    }

    pub fn reset(&mut self) {
        let mut ch = 0;
        while ch < MAX_CHANNELS {
            let mut s = 0;
            while s < MAX_SECTIONS {
                self.states[ch][s].reset();
                s += 1;
            }
            ch += 1;
        }
    }

    pub fn reset_channel(&mut self, channel: usize) -> Result<(), FilterError> {
        if channel >= MAX_CHANNELS {
            return Err(FilterError::InvalidChannelIndex);
        }
        let mut s = 0;
        while s < MAX_SECTIONS {
            self.states[channel][s].reset();
            s += 1;
        }
        Ok(())
    }

    pub fn config(&self) -> ChebyshevType2Config {
        self.config
    }

    pub fn section_count(&self) -> usize {
        self.section_count
    }

    pub fn sections(&self) -> &[BiquadSos] {
        &self.sections[..self.section_count]
    }

    pub fn max_pole_radius(&self) -> f64 {
        self.max_pole_radius
    }

    pub fn checksum(&self) -> u64 {
        self.checksum
    }

    pub fn max_sections_limit() -> usize {
        MAX_SECTIONS
    }

    pub fn max_channels_limit() -> usize {
        MAX_CHANNELS
    }

    pub fn process_sample(&mut self, channel: usize, sample: f64) -> Result<f64, FilterError> {
        if channel >= MAX_CHANNELS {
            return Err(FilterError::InvalidChannelIndex);
        }
        let mut x = sanitize_sample(sample);
        let mut i = 0;
        while i < self.section_count {
            x = self.states[channel][i].tick(&self.sections[i], x);
            i += 1;
        }
        Ok(x)
    }

    pub fn process_sample_f32(&mut self, channel: usize, sample: f32) -> Result<f32, FilterError> {
        let out = self.process_sample(channel, sample as f64)?;
        Ok(out as f32)
    }

    pub fn process_block(&mut self, channel: usize, buffer: &mut [f64]) -> Result<(), FilterError> {
        if channel >= MAX_CHANNELS {
            return Err(FilterError::InvalidChannelIndex);
        }
        for sample in buffer.iter_mut() {
            let mut x = sanitize_sample(*sample);
            let mut i = 0;
            while i < self.section_count {
                x = self.states[channel][i].tick(&self.sections[i], x);
                i += 1;
            }
            *sample = x;
        }
        Ok(())
    }

    pub fn process_stereo_block(&mut self, left: &mut [f64], right: &mut [f64]) {
        for sample in left.iter_mut() {
            let mut x = sanitize_sample(*sample);
            let mut i = 0;
            while i < self.section_count {
                x = self.states[0][i].tick(&self.sections[i], x);
                i += 1;
            }
            *sample = x;
        }
        for sample in right.iter_mut() {
            let mut x = sanitize_sample(*sample);
            let mut i = 0;
            while i < self.section_count {
                x = self.states[1][i].tick(&self.sections[i], x);
                i += 1;
            }
            *sample = x;
        }
    }

    pub fn frequency_response(&self, freq_hz: f64) -> (f64, f64) {
        let omega = 2.0 * PI * freq_hz / self.config.sample_rate_hz;
        let mut acc = Complex::new(1.0, 0.0);
        let mut i = 0;
        while i < self.section_count {
            let (re, im) = self.sections[i].frequency_response(omega);
            acc = acc.mul(Complex::new(re, im));
            i += 1;
        }
        (acc.re, acc.im)
    }

    pub fn magnitude_response(&self, freq_hz: f64) -> f64 {
        let (re, im) = self.frequency_response(freq_hz);
        sqrt_f64(re * re + im * im)
    }

    pub fn magnitude_response_db(&self, freq_hz: f64) -> f64 {
        let mag = self.magnitude_response(freq_hz);
        linear_to_db(mag)
    }

    pub fn phase_response_rad(&self, freq_hz: f64) -> f64 {
        let (re, im) = self.frequency_response(freq_hz);
        atan2_f64(im, re)
    }

    pub fn group_delay_samples(&self, freq_hz: f64) -> f64 {
        let sr = self.config.sample_rate_hz;
        let delta_f = (sr * 1.0e-5).max(0.05);
        let f_lo = (freq_hz - delta_f).max(0.0);
        let f_hi = (freq_hz + delta_f).min(0.4999 * sr);
        let d_omega = 2.0 * PI * (f_hi - f_lo) / sr;
        if d_omega <= 1.0e-12 {
            return 0.0;
        }
        let p_lo = self.phase_response_rad(f_lo);
        let p_hi = self.phase_response_rad(f_hi);
        let mut d_phase = p_hi - p_lo;
        while d_phase > PI {
            d_phase -= 2.0 * PI;
        }
        while d_phase < -PI {
            d_phase += 2.0 * PI;
        }
        -d_phase / d_omega
    }

    pub fn evaluate_spec_audit(&self, sample_points: usize) -> FilterSpecAudit {
        let points = sample_points.max(32);
        let sr = self.config.sample_rate_hz;
        let nyquist = 0.5 * sr;
        let dc_gain_db = self.magnitude_response_db(0.0);
        let mut max_passband_droop_db = 0.0_f64;
        let mut max_stopband_gain_db = -200.0_f64;
        let mut min_notch_gain_db = 0.0_f64;
        let is_stable = self.max_pole_radius < 1.0;

        match self.config.topology {
            FilterTopology::Lowpass => {
                let f_stop = self.config.stopband_freq_hz;
                let pass_upper = f_stop * 0.5;
                let mut i = 0;
                while i <= points {
                    let frac = (i as f64) / (points as f64);
                    let f_p = pass_upper * frac;
                    let db_p = self.magnitude_response_db(f_p);
                    if db_p < max_passband_droop_db {
                        max_passband_droop_db = db_p;
                    }
                    let f_s = f_stop + (nyquist * 0.99 - f_stop) * frac;
                    let db_s = self.magnitude_response_db(f_s);
                    if db_s > max_stopband_gain_db {
                        max_stopband_gain_db = db_s;
                    }
                    if db_s < min_notch_gain_db {
                        min_notch_gain_db = db_s;
                    }
                    i += 1;
                }
            }
            FilterTopology::Notch => {
                let f0 = self.config.stopband_freq_hz;
                let half_bw = 0.5 * self.config.notch_bandwidth_hz;
                let f_lo = f0 - half_bw;
                let f_hi = f0 + half_bw;
                let mut i = 0;
                while i <= points {
                    let frac = (i as f64) / (points as f64);
                    let f_s = f_lo + (f_hi - f_lo) * frac;
                    let db_s = self.magnitude_response_db(f_s);
                    if db_s > max_stopband_gain_db {
                        max_stopband_gain_db = db_s;
                    }
                    if db_s < min_notch_gain_db {
                        min_notch_gain_db = db_s;
                    }
                    i += 1;
                }
                let p_low_edge = (f_lo * 0.5).max(1.0);
                let p_high_edge = (f_hi + (nyquist - f_hi) * 0.5).min(nyquist * 0.98);
                max_passband_droop_db = self
                    .magnitude_response_db(p_low_edge)
                    .min(self.magnitude_response_db(p_high_edge));
            }
            FilterTopology::ExactBiquadNotch => {
                let f0 = self.config.stopband_freq_hz;
                min_notch_gain_db = self.magnitude_response_db(f0);
                max_stopband_gain_db = min_notch_gain_db;
                max_passband_droop_db = self.magnitude_response_db((f0 * 0.25).max(1.0)).min(
                    self.magnitude_response_db((f0 + (nyquist - f0) * 0.5).min(nyquist * 0.98)),
                );
            }
        }

        let target_limit = match self.config.topology {
            FilterTopology::ExactBiquadNotch => -60.0,
            FilterTopology::Lowpass | FilterTopology::Notch => {
                -self.config.stopband_attenuation_db + 0.25
            }
        };
        let is_stopband_compliant = max_stopband_gain_db <= target_limit;

        FilterSpecAudit {
            topology: self.config.topology,
            section_count: self.section_count,
            max_pole_radius: self.max_pole_radius,
            dc_gain_db,
            max_passband_droop_db,
            max_stopband_gain_db,
            min_notch_gain_db,
            is_stable,
            is_stopband_compliant,
            fnv1a_checksum: self.checksum,
        }
    }
}

pub fn estimate_minimum_order(
    sample_rate_hz: f64,
    passband_freq_hz: f64,
    stopband_freq_hz: f64,
    passband_loss_db: f64,
    stopband_attenuation_db: f64,
) -> Result<usize, FilterError> {
    if !is_finite_f64(sample_rate_hz)
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(FilterError::InvalidSampleRate);
    }
    let nyquist = 0.5 * sample_rate_hz;
    if !is_finite_f64(passband_freq_hz)
        || !is_finite_f64(stopband_freq_hz)
        || passband_freq_hz <= 0.0
        || stopband_freq_hz <= passband_freq_hz
        || stopband_freq_hz >= nyquist * 0.995
    {
        return Err(FilterError::InvalidFrequency);
    }
    if !is_finite_f64(passband_loss_db)
        || passband_loss_db < MIN_PASSBAND_LOSS_DB
        || passband_loss_db > MAX_PASSBAND_LOSS_DB
    {
        return Err(FilterError::InvalidPassbandLoss);
    }
    if !is_finite_f64(stopband_attenuation_db)
        || stopband_attenuation_db < MIN_STOPBAND_DB
        || stopband_attenuation_db > MAX_STOPBAND_DB
        || passband_loss_db >= stopband_attenuation_db
    {
        return Err(FilterError::InvalidStopbandAttenuation);
    }

    let wp = tan_f64(PI * passband_freq_hz / sample_rate_hz);
    let ws = tan_f64(PI * stopband_freq_hz / sample_rate_hz);
    let ratio_w = ws / wp;
    let num = pow10_f64(stopband_attenuation_db * 0.1) - 1.0;
    let den = pow10_f64(passband_loss_db * 0.1) - 1.0;
    let ratio_a = sqrt_f64(num / den);
    let raw_n = acosh_f64(ratio_a) / acosh_f64(ratio_w);
    if !is_finite_f64(raw_n) {
        return Err(FilterError::NonFiniteInput);
    }
    let ceil_n = ceil_f64(raw_n - 1.0e-12) as usize;
    let order = ceil_n.max(1);
    if order > MAX_ORDER_LOWPASS {
        return Err(FilterError::OrderExceedsLimit);
    }
    Ok(order)
}

pub fn sanitize_sample(x: f64) -> f64 {
    if !is_finite_f64(x) || abs_f64(x) < DENORMAL_FLOOR {
        0.0
    } else {
        x
    }
}

pub fn linear_to_db(magnitude: f64) -> f64 {
    let clamped = if is_finite_f64(magnitude) && magnitude > 1.0e-10 {
        magnitude
    } else {
        1.0e-10
    };
    20.0 * log10_f64(clamped)
}

fn synthesize_sections(
    config: &ChebyshevType2Config,
) -> Result<([BiquadSos; MAX_SECTIONS], usize), FilterError> {
    config.validate()?;
    match config.topology {
        FilterTopology::Lowpass => synthesize_lowpass_cheby2(
            config.sample_rate_hz,
            config.order,
            config.stopband_freq_hz,
            config.stopband_attenuation_db,
        ),
        FilterTopology::Notch => synthesize_notch_cheby2(
            config.sample_rate_hz,
            config.order,
            config.stopband_freq_hz,
            config.notch_bandwidth_hz,
            config.stopband_attenuation_db,
        ),
        FilterTopology::ExactBiquadNotch => synthesize_exact_biquad_notch(
            config.sample_rate_hz,
            config.stopband_freq_hz,
            config.notch_q,
        ),
    }
}

fn synthesize_lowpass_cheby2(
    sample_rate_hz: f64,
    order: usize,
    stopband_freq_hz: f64,
    stopband_attenuation_db: f64,
) -> Result<([BiquadSos; MAX_SECTIONS], usize), FilterError> {
    let epsilon = 1.0 / sqrt_f64(pow10_f64(stopband_attenuation_db * 0.1) - 1.0);
    let mu = asinh_f64(1.0 / epsilon) / (order as f64);
    let sinh_mu = sinh_f64(mu);
    let cosh_mu = cosh_f64(mu);
    let k = 1.0 / tan_f64(PI * stopband_freq_hz / sample_rate_hz);
    let k2 = k * k;

    let mut sections = [BiquadSos::identity(); MAX_SECTIONS];
    let mut count = 0;
    let pairs = order / 2;

    let mut m = 1;
    while m <= pairs {
        if count >= MAX_SECTIONS {
            return Err(FilterError::SectionOverflow);
        }
        let theta = ((2 * m - 1) as f64) * PI / (2.0 * (order as f64));
        let p1 = Complex::new(-sinh_mu * sin_f64(theta), cosh_mu * cos_f64(theta));
        let p = p1.inv();
        let p_norm_sq = p.norm_sq();
        let a1_s = -2.0 * p.re;
        let a0_s = p_norm_sq;
        let cos_t = cos_f64(theta);
        let wz_sq = 1.0 / (cos_t * cos_t);
        let g = p_norm_sq / wz_sq;
        let b2_s = g;
        let b0_s = p_norm_sq;

        let den = k2 + a1_s * k + a0_s;
        if abs_f64(den) < 1.0e-18 || !is_finite_f64(den) {
            return Err(FilterError::UnstableCoefficient);
        }
        sections[count] = BiquadSos {
            b0: (b2_s * k2 + b0_s) / den,
            b1: (2.0 * (b0_s - b2_s * k2)) / den,
            b2: (b2_s * k2 + b0_s) / den,
            a1: (2.0 * (a0_s - k2)) / den,
            a2: (k2 - a1_s * k + a0_s) / den,
        };
        count += 1;
        m += 1;
    }

    if order % 2 == 1 {
        if count >= MAX_SECTIONS {
            return Err(FilterError::SectionOverflow);
        }
        let p0 = 1.0 / sinh_mu;
        let den = k + p0;
        sections[count] = BiquadSos {
            b0: p0 / den,
            b1: p0 / den,
            b2: 0.0,
            a1: (p0 - k) / den,
            a2: 0.0,
        };
        count += 1;
    }

    Ok((sections, count))
}

fn synthesize_notch_cheby2(
    sample_rate_hz: f64,
    proto_order: usize,
    center_freq_hz: f64,
    bandwidth_hz: f64,
    stopband_attenuation_db: f64,
) -> Result<([BiquadSos; MAX_SECTIONS], usize), FilterError> {
    let f_low = center_freq_hz - 0.5 * bandwidth_hz;
    let f_high = center_freq_hz + 0.5 * bandwidth_hz;
    let w_low = tan_f64(PI * f_low / sample_rate_hz);
    let w_high = tan_f64(PI * f_high / sample_rate_hz);
    let bw_w = w_high - w_low;
    let w0_sq = w_low * w_high;
    let w0 = sqrt_f64(w0_sq);

    let epsilon = 1.0 / sqrt_f64(pow10_f64(stopband_attenuation_db * 0.1) - 1.0);
    let mu = asinh_f64(1.0 / epsilon) / (proto_order as f64);
    let sinh_mu = sinh_f64(mu);
    let cosh_mu = cosh_f64(mu);

    let mut sections = [BiquadSos::identity(); MAX_SECTIONS];
    let mut count = 0;
    let pairs = proto_order / 2;

    let mut m = 1;
    while m <= pairs {
        let theta = ((2 * m - 1) as f64) * PI / (2.0 * (proto_order as f64));
        let p1 = Complex::new(-sinh_mu * sin_f64(theta), cosh_mu * cos_f64(theta));
        let p_lp = p1.inv();
        let cos_t = cos_f64(theta);
        let z_lp_im = 1.0 / cos_t;

        let alpha = Complex::new(bw_w, 0.0).div(p_lp);
        let disc = alpha.mul(alpha).sub(Complex::new(4.0 * w0_sq, 0.0));
        let sqrt_disc = disc.sqrt();
        let s_pole_a = alpha.add(sqrt_disc).mul(Complex::new(0.5, 0.0));
        let s_pole_b = alpha.sub(sqrt_disc).mul(Complex::new(0.5, 0.0));

        let b_z = bw_w / abs_f64(z_lp_im);
        let root_z_disc = sqrt_f64(b_z * b_z + 4.0 * w0_sq);
        let wz_a = 0.5 * (b_z + root_z_disc);
        let wz_b = 0.5 * (-b_z + root_z_disc);

        if count + 2 > MAX_SECTIONS {
            return Err(FilterError::SectionOverflow);
        }
        sections[count] = analog_pair_to_digital_biquad(s_pole_a, wz_a);
        count += 1;
        sections[count] = analog_pair_to_digital_biquad(s_pole_b, wz_b);
        count += 1;
        m += 1;
    }

    if proto_order % 2 == 1 {
        if count >= MAX_SECTIONS {
            return Err(FilterError::SectionOverflow);
        }
        let p0 = 1.0 / sinh_mu;
        let alpha = Complex::new(bw_w / p0, 0.0);
        let disc = alpha.mul(alpha).sub(Complex::new(4.0 * w0_sq, 0.0));
        let s_pole = alpha.add(disc.sqrt()).mul(Complex::new(0.5, 0.0));
        sections[count] = analog_pair_to_digital_biquad(s_pole, w0);
        count += 1;
    }

    Ok((sections, count))
}

fn analog_pair_to_digital_biquad(s_pole: Complex, wz: f64) -> BiquadSos {
    let p_re = if s_pole.re < 0.0 {
        s_pole.re
    } else {
        -abs_f64(s_pole.re)
    };
    let a1_s = -2.0 * p_re;
    let a0_s = p_re * p_re + s_pole.im * s_pole.im;
    let wz_sq = wz * wz;
    let g = a0_s / wz_sq;

    let den = 1.0 + a1_s + a0_s;
    BiquadSos {
        b0: g * (1.0 + wz_sq) / den,
        b1: g * (2.0 * (wz_sq - 1.0)) / den,
        b2: g * (1.0 + wz_sq) / den,
        a1: (2.0 * (a0_s - 1.0)) / den,
        a2: (1.0 - a1_s + a0_s) / den,
    }
}

fn synthesize_exact_biquad_notch(
    sample_rate_hz: f64,
    center_freq_hz: f64,
    notch_q: f64,
) -> Result<([BiquadSos; MAX_SECTIONS], usize), FilterError> {
    let omega = 2.0 * PI * center_freq_hz / sample_rate_hz;
    let cos_w = cos_f64(omega);
    let alpha = sin_f64(omega) / (2.0 * notch_q);
    let a0 = 1.0 + alpha;
    let mut sections = [BiquadSos::identity(); MAX_SECTIONS];
    sections[0] = BiquadSos {
        b0: 1.0 / a0,
        b1: (-2.0 * cos_w) / a0,
        b2: 1.0 / a0,
        a1: (-2.0 * cos_w) / a0,
        a2: (1.0 - alpha) / a0,
    };
    Ok((sections, 1))
}

fn compute_max_pole_radius(
    sections: &[BiquadSos; MAX_SECTIONS],
    count: usize,
) -> Result<f64, FilterError> {
    let mut max_r = 0.0_f64;
    let mut i = 0;
    while i < count {
        if !sections[i].is_finite() {
            return Err(FilterError::NonFiniteInput);
        }
        let r = sections[i].pole_radius();
        if !is_finite_f64(r) || r >= 1.0 {
            return Err(FilterError::UnstableCoefficient);
        }
        if r > max_r {
            max_r = r;
        }
        i += 1;
    }
    Ok(max_r)
}

fn compute_checksum(
    config: &ChebyshevType2Config,
    sections: &[BiquadSos; MAX_SECTIONS],
    count: usize,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv_u64(hash, config.sample_rate_hz.to_bits());
    hash = fnv_u64(
        hash,
        match config.topology {
            FilterTopology::Lowpass => 1,
            FilterTopology::Notch => 2,
            FilterTopology::ExactBiquadNotch => 3,
        },
    );
    hash = fnv_u64(hash, config.order as u64);
    hash = fnv_u64(hash, config.stopband_freq_hz.to_bits());
    hash = fnv_u64(hash, config.notch_bandwidth_hz.to_bits());
    hash = fnv_u64(hash, config.stopband_attenuation_db.to_bits());
    hash = fnv_u64(hash, config.notch_q.to_bits());
    let mut i = 0;
    while i < count {
        let s = &sections[i];
        hash = fnv_u64(hash, s.b0.to_bits());
        hash = fnv_u64(hash, s.b1.to_bits());
        hash = fnv_u64(hash, s.b2.to_bits());
        hash = fnv_u64(hash, s.a1.to_bits());
        hash = fnv_u64(hash, s.a2.to_bits());
        i += 1;
    }
    hash
}

fn fnv_u64(mut hash: u64, value: u64) -> u64 {
    let bytes = value.to_le_bytes();
    let mut i = 0;
    while i < 8 {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
        i += 1;
    }
    hash
}

fn abs_f64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7fff_ffff_ffff_ffff)
}

fn is_finite_f64(x: f64) -> bool {
    (x.to_bits() & 0x7ff0_0000_0000_0000) != 0x7ff0_0000_0000_0000
}

fn ceil_f64(x: f64) -> f64 {
    let i = x as i64;
    if (i as f64) < x {
        (i + 1) as f64
    } else {
        i as f64
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !is_finite_f64(x) {
        return 0.0;
    }
    let bits = x.to_bits();
    let exp = (((bits >> 52) & 0x7ff) as i64) - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    let half_exp = exp >> 1;
    if (exp & 1) != 0 {
        m *= 2.0;
    }
    let mut y = 0.5 * (m + 1.0);
    let mut i = 0;
    while i < 8 {
        y = 0.5 * (y + m / y);
        i += 1;
    }
    scale_pow2(y, half_exp)
}

fn scale_pow2(x: f64, exp: i64) -> f64 {
    let clamped = exp.clamp(-1022, 1023);
    let pow2 = f64::from_bits(((clamped + 1023) as u64) << 52);
    x * pow2
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !is_finite_f64(x) {
        return -1.0e30;
    }
    let bits = x.to_bits();
    let mut k = (((bits >> 52) & 0x7ff) as i64) - 1023;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    if m > SQRT2 {
        m *= 0.5;
        k += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = t;
    let mut n = 1;
    while n <= 16 {
        term *= t2;
        sum += term / ((2 * n + 1) as f64);
        n += 1;
    }
    2.0 * sum + (k as f64) * LN2
}

fn exp_f64(x: f64) -> f64 {
    if x > 709.0 {
        return f64::from_bits(0x7fe0_0000_0000_0000);
    }
    if x < -708.0 {
        return 0.0;
    }
    let k = (x / LN2 + if x >= 0.0 { 0.5 } else { -0.5 }) as i64;
    let r = x - (k as f64) * LN2;
    let mut sum = 1.0;
    let mut term = 1.0;
    let mut n = 1;
    while n <= 20 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    scale_pow2(sum, k)
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * core::f64::consts::LN_10)
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / core::f64::consts::LN_10
}

fn sinh_f64(x: f64) -> f64 {
    let ep = exp_f64(x);
    let em = exp_f64(-x);
    0.5 * (ep - em)
}

fn cosh_f64(x: f64) -> f64 {
    let ep = exp_f64(x);
    let em = exp_f64(-x);
    0.5 * (ep + em)
}

fn asinh_f64(x: f64) -> f64 {
    let ax = abs_f64(x);
    let res = ln_f64(ax + sqrt_f64(ax * ax + 1.0));
    if x < 0.0 { -res } else { res }
}

fn acosh_f64(x: f64) -> f64 {
    if x <= 1.0 {
        return 0.0;
    }
    ln_f64(x + sqrt_f64(x * x - 1.0))
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    let q_f = x / FRAC_PI_2;
    let q = (q_f + if q_f >= 0.0 { 0.5 } else { -0.5 }) as i64;
    let r = x - (q as f64) * FRAC_PI_2;
    let r2 = r * r;
    let mut s = r;
    let mut st = r;
    let mut c = 1.0;
    let mut ct = 1.0;
    let mut n = 1;
    while n <= 10 {
        ct *= -r2 / (((2 * n - 1) * (2 * n)) as f64);
        c += ct;
        st *= -r2 / (((2 * n) * (2 * n + 1)) as f64);
        s += st;
        n += 1;
    }
    match q & 3 {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

fn sin_f64(x: f64) -> f64 {
    sin_cos_f64(x).0
}

fn cos_f64(x: f64) -> f64 {
    sin_cos_f64(x).1
}

fn tan_f64(x: f64) -> f64 {
    let (s, c) = sin_cos_f64(x);
    if abs_f64(c) < 1.0e-15 {
        if s >= 0.0 { 1.0e15 } else { -1.0e15 }
    } else {
        s / c
    }
}

fn atan_f64(x: f64) -> f64 {
    if !is_finite_f64(x) {
        return if x >= 0.0 { FRAC_PI_2 } else { -FRAC_PI_2 };
    }
    let neg = x < 0.0;
    let mut ax = abs_f64(x);
    let mut inv = false;
    if ax > 1.0 {
        ax = 1.0 / ax;
        inv = true;
    }
    let mut shift = false;
    let sqrt3_inv = 1.0 / sqrt_f64(3.0);
    if ax > 0.267_949_192_431_122_7 {
        ax = (ax - sqrt3_inv) / (1.0 + ax * sqrt3_inv);
        shift = true;
    }
    let a2 = ax * ax;
    let mut term = ax;
    let mut sum = ax;
    let mut n = 1;
    while n <= 16 {
        term *= -a2;
        sum += term / ((2 * n + 1) as f64);
        n += 1;
    }
    if shift {
        sum += FRAC_PI_6;
    }
    if inv {
        sum = FRAC_PI_2 - sum;
    }
    if neg { -sum } else { sum }
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        atan_f64(y / x)
    } else if x < 0.0 && y >= 0.0 {
        atan_f64(y / x) + PI
    } else if x < 0.0 && y < 0.0 {
        atan_f64(y / x) - PI
    } else if x == 0.0 && y > 0.0 {
        FRAC_PI_2
    } else if x == 0.0 && y < 0.0 {
        -FRAC_PI_2
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests;
