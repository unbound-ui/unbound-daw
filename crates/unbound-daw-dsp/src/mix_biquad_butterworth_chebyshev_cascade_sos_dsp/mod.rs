#![cfg_attr(not(test), no_std)]

use core::f64::consts::PI;
use core::fmt;

const MAX_FILTER_ORDER: usize = 12;
const MAX_SOS_SECTIONS: usize = 6;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_RIPPLE_DB: f64 = 0.05;
const MAX_RIPPLE_DB: f64 = 6.0;
const DENORMAL_FLOOR: f64 = 1.0e-24;
const TWO_PI: f64 = PI * 2.0;
const HALF_PI: f64 = PI * 0.5;
const LN_10: f64 = 2.302_585_092_994_046;
const LN_2: f64 = 0.693_147_180_559_945_3;
const LOG10_E: f64 = 0.434_294_481_903_251_8;

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_FLOOR { 0.0 } else { x }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if !x.is_finite() {
        return x;
    }
    let mut y = if x > 1.0 { x } else { 1.0 };
    let mut i = 0;
    while i < 64 {
        let next = 0.5 * (y + x / y);
        if abs_f64(next - y) <= 1.0e-15 * abs_f64(next) {
            return next;
        }
        y = next;
        i += 1;
    }
    y
}

fn reduce_angle_half_pi(x: f64) -> (f64, i64) {
    let k = if x >= 0.0 {
        ((x + HALF_PI * 0.5) / HALF_PI) as i64
    } else {
        ((x - HALF_PI * 0.5) / HALF_PI) as i64
    };
    let r = x - (k as f64) * HALF_PI;
    (r, k)
}

fn sin_poly(r: f64) -> f64 {
    let r2 = r * r;
    let mut term = r;
    let mut sum = r;
    let mut n = 1_u32;
    while n <= 12 {
        let d1 = (2 * n) as f64;
        let d2 = (2 * n + 1) as f64;
        term *= -r2 / (d1 * d2);
        sum += term;
        if abs_f64(term) < 1.0e-16 {
            break;
        }
        n += 1;
    }
    sum
}

fn cos_poly(r: f64) -> f64 {
    let r2 = r * r;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1_u32;
    while n <= 12 {
        let d1 = (2 * n - 1) as f64;
        let d2 = (2 * n) as f64;
        term *= -r2 / (d1 * d2);
        sum += term;
        if abs_f64(term) < 1.0e-16 {
            break;
        }
        n += 1;
    }
    sum
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    let wrapped = x - ((x / TWO_PI) as i64 as f64) * TWO_PI;
    let (r, k) = reduce_angle_half_pi(wrapped);
    let s = sin_poly(r);
    let c = cos_poly(r);
    match k.rem_euclid(4) {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

fn tan_f64(x: f64) -> f64 {
    let (s, c) = sin_cos_f64(x);
    s / c
}

fn exp_f64(x: f64) -> f64 {
    if x == 0.0 {
        return 1.0;
    }
    if x > 709.0 {
        return f64::INFINITY;
    }
    if x < -745.0 {
        return 0.0;
    }
    let k = if x >= 0.0 {
        (x / LN_2 + 0.5) as i32
    } else {
        (x / LN_2 - 0.5) as i32
    };
    let r = x - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1_u32;
    while n <= 32 {
        term *= r / (n as f64);
        sum += term;
        if abs_f64(term) < 1.0e-16 * abs_f64(sum) {
            break;
        }
        n += 1;
    }
    let mut result = sum;
    if k > 0 {
        let mut i = 0;
        while i < k {
            result *= 2.0;
            i += 1;
        }
    } else if k < 0 {
        let mut i = 0;
        while i < -k {
            result *= 0.5;
            i += 1;
        }
    }
    result
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    if !x.is_finite() {
        return x;
    }
    let mut v = x;
    let mut k = 0_i32;
    while v >= 2.0 {
        v *= 0.5;
        k += 1;
    }
    while v < 1.0 {
        v *= 2.0;
        k -= 1;
    }
    let z = (v - 1.0) / (v + 1.0);
    let z2 = z * z;
    let mut term = z;
    let mut sum = z;
    let mut n = 1_u32;
    while n <= 40 {
        term *= z2;
        let add = term / ((2 * n + 1) as f64);
        sum += add;
        if abs_f64(add) < 1.0e-16 * abs_f64(sum) {
            break;
        }
        n += 1;
    }
    2.0 * sum + (k as f64) * LN_2
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) * LOG10_E
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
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

fn atan_unit(x: f64) -> f64 {
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let mut n = 1_u32;
    while n <= 40 {
        term *= -x2;
        let add = term / ((2 * n + 1) as f64);
        sum += add;
        if abs_f64(add) < 1.0e-16 {
            break;
        }
        n += 1;
    }
    sum
}

fn atan_f64(x: f64) -> f64 {
    let ax = abs_f64(x);
    let val = if ax > 1.0 {
        HALF_PI - atan_unit(1.0 / ax)
    } else if ax > 0.414_213_562_373_095_1 {
        HALF_PI * 0.5 + atan_unit((ax - 1.0) / (ax + 1.0))
    } else {
        atan_unit(ax)
    };
    if x < 0.0 { -val } else { val }
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        atan_f64(y / x)
    } else if x < 0.0 {
        if y >= 0.0 {
            atan_f64(y / x) + PI
        } else {
            atan_f64(y / x) - PI
        }
    } else if y > 0.0 {
        HALF_PI
    } else if y < 0.0 {
        -HALF_PI
    } else {
        0.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterFamily {
    Butterworth,
    ChebyshevType1,
}

impl FilterFamily {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Butterworth => "巴特沃斯（Butterworth）",
            Self::ChebyshevType1 => "切比雪夫 I 型（Chebyshev Type-I）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterTopology {
    LowPass,
    HighPass,
}

impl FilterTopology {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LowPass => "低通",
            Self::HighPass => "高通",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SosFilterError {
    InvalidSampleRate,
    InvalidCutoffFrequency,
    InvalidOrder,
    InvalidRippleDb,
    NonFiniteSample,
    UnstableSection,
}

impl SosFilterError {
    pub fn as_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须为有限正数且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidCutoffFrequency => "截止频率无效：必须为有限正数且严格低于奈奎斯特频率",
            Self::InvalidOrder => "滤波器阶数无效：必须在 1 至 12 阶之间",
            Self::InvalidRippleDb => {
                "切比雪夫通带纹波无效：必须为有限数且位于 0.05 dB 至 6.0 dB 之间"
            }
            Self::NonFiniteSample => "输入采样包含非有限数值（NaN 或 Inf）",
            Self::UnstableSection => "二阶节系数不稳定：极点未严格位于单位圆内",
        }
    }
}

impl fmt::Display for SosFilterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CascadeFilterConfig {
    pub sample_rate_hz: f64,
    pub cutoff_hz: f64,
    pub order: usize,
    pub family: FilterFamily,
    pub topology: FilterTopology,
    pub passband_ripple_db: f64,
}

impl CascadeFilterConfig {
    pub fn butterworth(
        sample_rate_hz: f64,
        cutoff_hz: f64,
        order: usize,
        topology: FilterTopology,
    ) -> Self {
        Self {
            sample_rate_hz,
            cutoff_hz,
            order,
            family: FilterFamily::Butterworth,
            topology,
            passband_ripple_db: 0.0,
        }
    }

    pub fn chebyshev_type1(
        sample_rate_hz: f64,
        cutoff_hz: f64,
        order: usize,
        topology: FilterTopology,
        passband_ripple_db: f64,
    ) -> Self {
        Self {
            sample_rate_hz,
            cutoff_hz,
            order,
            family: FilterFamily::ChebyshevType1,
            topology,
            passband_ripple_db,
        }
    }

    pub fn validate(&self) -> Result<(), SosFilterError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(SosFilterError::InvalidSampleRate);
        }
        let nyquist = self.sample_rate_hz * 0.5;
        if !self.cutoff_hz.is_finite() || self.cutoff_hz <= 0.0 || self.cutoff_hz >= nyquist {
            return Err(SosFilterError::InvalidCutoffFrequency);
        }
        if self.order == 0 || self.order > MAX_FILTER_ORDER {
            return Err(SosFilterError::InvalidOrder);
        }
        if self.family == FilterFamily::ChebyshevType1
            && (!self.passband_ripple_db.is_finite()
                || self.passband_ripple_db < MIN_RIPPLE_DB
                || self.passband_ripple_db > MAX_RIPPLE_DB)
        {
            return Err(SosFilterError::InvalidRippleDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SosSection {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl SosSection {
    pub fn identity() -> Self {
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

    pub fn from_coefficients(
        b0: f64,
        b1: f64,
        b2: f64,
        a1: f64,
        a2: f64,
    ) -> Result<Self, SosFilterError> {
        let sec = Self {
            b0,
            b1,
            b2,
            a1,
            a2,
            z1: 0.0,
            z2: 0.0,
        };
        if !sec.is_stable() {
            return Err(SosFilterError::UnstableSection);
        }
        Ok(sec)
    }

    pub fn coefficients(&self) -> [f64; 5] {
        [self.b0, self.b1, self.b2, self.a1, self.a2]
    }

    pub fn is_stable(&self) -> bool {
        self.b0.is_finite()
            && self.b1.is_finite()
            && self.b2.is_finite()
            && self.a1.is_finite()
            && self.a2.is_finite()
            && abs_f64(self.a2) < 1.0
            && (1.0 + self.a1 + self.a2) > 0.0
            && (1.0 - self.a1 + self.a2) > 0.0
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        let y = self.b0 * input + self.z1;
        self.z1 = flush_denormal(self.b1 * input - self.a1 * y + self.z2);
        self.z2 = flush_denormal(self.b2 * input - self.a2 * y);
        flush_denormal(y)
    }

    pub fn frequency_response(&self, omega: f64) -> (f64, f64) {
        let (s1, c1) = sin_cos_f64(omega);
        let (s2, c2) = sin_cos_f64(2.0 * omega);
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = -(self.b1 * s1 + self.b2 * s2);
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = -(self.a1 * s1 + self.a2 * s2);
        let den_mag2 = den_re * den_re + den_im * den_im;
        if den_mag2 <= DENORMAL_FLOOR {
            return (0.0, 0.0);
        }
        let re = (num_re * den_re + num_im * den_im) / den_mag2;
        let im = (num_im * den_re - num_re * den_im) / den_mag2;
        (re, im)
    }

    pub fn magnitude_squared(&self, omega: f64) -> f64 {
        let (re, im) = self.frequency_response(omega);
        re * re + im * im
    }
}

fn design_biquad_from_conjugate_pair(
    wc: f64,
    sigma_norm: f64,
    omega_norm: f64,
    topology: FilterTopology,
) -> Result<SosSection, SosFilterError> {
    let r2_norm = sigma_norm * sigma_norm + omega_norm * omega_norm;
    let (sr, si) = match topology {
        FilterTopology::LowPass => (wc * sigma_norm, wc * omega_norm),
        FilterTopology::HighPass => (wc * sigma_norm / r2_norm, -wc * omega_norm / r2_norm),
    };
    let r2 = sr * sr + si * si;
    let p_sum = -2.0 * sr;
    let a0 = 4.0 + 2.0 * p_sum + r2;
    let a1 = (2.0 * r2 - 8.0) / a0;
    let a2 = (4.0 - 2.0 * p_sum + r2) / a0;
    let (b0, b1, b2) = match topology {
        FilterTopology::LowPass => (r2 / a0, (2.0 * r2) / a0, r2 / a0),
        FilterTopology::HighPass => (4.0 / a0, -8.0 / a0, 4.0 / a0),
    };
    SosSection::from_coefficients(b0, b1, b2, a1, a2)
}

fn design_first_order_from_real_pole(
    wc: f64,
    sigma_norm: f64,
    topology: FilterTopology,
) -> Result<SosSection, SosFilterError> {
    let sr = match topology {
        FilterTopology::LowPass => wc * sigma_norm,
        FilterTopology::HighPass => wc / sigma_norm,
    };
    let pr = -sr;
    let a0 = 2.0 + pr;
    let a1 = (pr - 2.0) / a0;
    let (b0, b1) = match topology {
        FilterTopology::LowPass => (pr / a0, pr / a0),
        FilterTopology::HighPass => (2.0 / a0, -2.0 / a0),
    };
    SosSection::from_coefficients(b0, b1, 0.0, a1, 0.0)
}

fn synthesize_cascade(
    config: &CascadeFilterConfig,
) -> Result<([SosSection; MAX_SOS_SECTIONS], usize, f64), SosFilterError> {
    config.validate()?;
    let n = config.order;
    let wc = 2.0 * tan_f64(PI * config.cutoff_hz / config.sample_rate_hz);
    let pairs = n / 2;
    let has_odd = (n % 2) == 1;

    let mut sections = [SosSection::identity(); MAX_SOS_SECTIONS];
    let mut section_count = 0_usize;

    let overall_gain = match config.family {
        FilterFamily::Butterworth => {
            let mut k = 0_usize;
            while k < pairs {
                let phi = PI * ((2 * k + 1) as f64) / ((2 * n) as f64);
                let (sp, cp) = sin_cos_f64(phi);
                let sigma = -sp;
                let omega = cp;
                sections[section_count] =
                    design_biquad_from_conjugate_pair(wc, sigma, omega, config.topology)?;
                section_count += 1;
                k += 1;
            }
            if has_odd {
                sections[section_count] =
                    design_first_order_from_real_pole(wc, -1.0, config.topology)?;
                section_count += 1;
            }
            1.0
        }
        FilterFamily::ChebyshevType1 => {
            let eps = sqrt_f64(pow10_f64(config.passband_ripple_db * 0.1) - 1.0);
            let mu = asinh_f64(1.0 / eps) / (n as f64);
            let sh = sinh_f64(mu);
            let ch = cosh_f64(mu);
            let mut k = 0_usize;
            while k < pairs {
                let phi = PI * ((2 * k + 1) as f64) / ((2 * n) as f64);
                let (sp, cp) = sin_cos_f64(phi);
                let sigma = -sh * sp;
                let omega = ch * cp;
                sections[section_count] =
                    design_biquad_from_conjugate_pair(wc, sigma, omega, config.topology)?;
                section_count += 1;
                k += 1;
            }
            if has_odd {
                sections[section_count] =
                    design_first_order_from_real_pole(wc, -sh, config.topology)?;
                section_count += 1;
                1.0
            } else {
                1.0 / sqrt_f64(1.0 + eps * eps)
            }
        }
    };

    Ok((sections, section_count, overall_gain))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CascadeSosTelemetry {
    pub active_order: usize,
    pub section_count: usize,
    pub overall_gain: f64,
    pub dc_magnitude_db: f64,
    pub cutoff_magnitude_db: f64,
    pub nyquist_magnitude_db: f64,
    pub all_sections_stable: bool,
    pub processed_samples: u64,
}

#[derive(Debug, Clone)]
pub struct ButterworthChebyshevSosCascade {
    sections: [SosSection; MAX_SOS_SECTIONS],
    section_count: usize,
    overall_gain: f64,
    config: CascadeFilterConfig,
    processed_samples: u64,
}

impl ButterworthChebyshevSosCascade {
    pub fn new(config: CascadeFilterConfig) -> Result<Self, SosFilterError> {
        let (sections, section_count, overall_gain) = synthesize_cascade(&config)?;
        Ok(Self {
            sections,
            section_count,
            overall_gain,
            config,
            processed_samples: 0,
        })
    }

    pub fn reconfigure(&mut self, config: CascadeFilterConfig) -> Result<(), SosFilterError> {
        let (sections, section_count, overall_gain) = synthesize_cascade(&config)?;
        self.sections = sections;
        self.section_count = section_count;
        self.overall_gain = overall_gain;
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        let mut i = 0;
        while i < self.section_count {
            self.sections[i].reset();
            i += 1;
        }
        self.processed_samples = 0;
    }

    pub fn config(&self) -> CascadeFilterConfig {
        self.config
    }

    pub fn section_count(&self) -> usize {
        self.section_count
    }

    pub fn overall_gain(&self) -> f64 {
        self.overall_gain
    }

    pub fn section(&self, index: usize) -> Option<&SosSection> {
        if index < self.section_count {
            Some(&self.sections[index])
        } else {
            None
        }
    }

    pub fn is_stable(&self) -> bool {
        let mut i = 0;
        while i < self.section_count {
            if !self.sections[i].is_stable() {
                return false;
            }
            i += 1;
        }
        self.overall_gain.is_finite()
    }

    #[inline]
    pub fn process_sample_f64(&mut self, input: f64) -> Result<f64, SosFilterError> {
        if !input.is_finite() {
            return Err(SosFilterError::NonFiniteSample);
        }
        let mut acc = input * self.overall_gain;
        let mut i = 0;
        while i < self.section_count {
            acc = self.sections[i].process_sample(acc);
            i += 1;
        }
        self.processed_samples = self.processed_samples.wrapping_add(1);
        Ok(flush_denormal(acc))
    }

    #[inline]
    pub fn process_sample(&mut self, input: f32) -> Result<f32, SosFilterError> {
        let y = self.process_sample_f64(input as f64)?;
        Ok(y as f32)
    }

    pub fn process_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<usize, SosFilterError> {
        let count = if input.len() < output.len() {
            input.len()
        } else {
            output.len()
        };
        let mut i = 0;
        while i < count {
            output[i] = self.process_sample(input[i])?;
            i += 1;
        }
        Ok(count)
    }

    pub fn process_block_in_place(&mut self, buffer: &mut [f32]) -> Result<(), SosFilterError> {
        let mut i = 0;
        while i < buffer.len() {
            buffer[i] = self.process_sample(buffer[i])?;
            i += 1;
        }
        Ok(())
    }

    pub fn frequency_response(&self, freq_hz: f64) -> (f64, f64) {
        let omega = TWO_PI * freq_hz / self.config.sample_rate_hz;
        let mut re = self.overall_gain;
        let mut im = 0.0;
        let mut i = 0;
        while i < self.section_count {
            let (sr, si) = self.sections[i].frequency_response(omega);
            let nr = re * sr - im * si;
            let ni = re * si + im * sr;
            re = nr;
            im = ni;
            i += 1;
        }
        (re, im)
    }

    pub fn magnitude_response(&self, freq_hz: f64) -> f64 {
        let (re, im) = self.frequency_response(freq_hz);
        sqrt_f64(re * re + im * im)
    }

    pub fn magnitude_db(&self, freq_hz: f64) -> f64 {
        let mag = self.magnitude_response(freq_hz);
        let clamped = if mag < 1.0e-12 { 1.0e-12 } else { mag };
        20.0 * log10_f64(clamped)
    }

    pub fn phase_response_rad(&self, freq_hz: f64) -> f64 {
        let omega = TWO_PI * freq_hz / self.config.sample_rate_hz;
        let mut phase = 0.0;
        let mut i = 0;
        while i < self.section_count {
            let (sr, si) = self.sections[i].frequency_response(omega);
            phase += atan2_f64(si, sr);
            i += 1;
        }
        phase
    }

    pub fn telemetry(&self) -> CascadeSosTelemetry {
        let nyquist = self.config.sample_rate_hz * 0.5;
        CascadeSosTelemetry {
            active_order: self.config.order,
            section_count: self.section_count,
            overall_gain: self.overall_gain,
            dc_magnitude_db: self.magnitude_db(0.0),
            cutoff_magnitude_db: self.magnitude_db(self.config.cutoff_hz),
            nyquist_magnitude_db: self.magnitude_db(nyquist),
            all_sections_stable: self.is_stable(),
            processed_samples: self.processed_samples,
        }
    }
}

#[cfg(test)]
mod tests;
