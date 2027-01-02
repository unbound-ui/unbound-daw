#![cfg_attr(not(test), no_std)]

use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipperCurve {
    Cubic,
    Quintic,
    Blend,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdaaOrder {
    None,
    FirstOrder,
    SecondOrder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipperError {
    InvalidSampleRate,
    InvalidDriveDb,
    InvalidCeilingDb,
    InvalidOutputGainDb,
    InvalidCurveBlend,
    InvalidBias,
    InvalidMix,
    InvalidEpsilon,
    ChannelOutOfRange,
    StereoLengthMismatch,
}

impl ClipperError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间且为有限值",
            Self::InvalidDriveDb => "驱动增益无效，必须在 -24 dB 至 48 dB 之间且为有限值",
            Self::InvalidCeilingDb => "削波上限无效，必须在 -36 dB 至 6 dB 之间且为有限值",
            Self::InvalidOutputGainDb => "输出增益无效，必须在 -24 dB 至 24 dB 之间且为有限值",
            Self::InvalidCurveBlend => "曲线混合比例无效，必须在 0.0 至 1.0 之间且为有限值",
            Self::InvalidBias => "直流偏置无效，必须在 -0.5 至 0.5 之间且为有限值",
            Self::InvalidMix => "干湿比无效，必须在 0.0 至 1.0 之间且为有限值",
            Self::InvalidEpsilon => "抗奇异阈值无效，必须在 1e-7 至 1e-2 之间且为有限值",
            Self::ChannelOutOfRange => "声道索引超出范围，仅支持 0 至 7 号声道",
            Self::StereoLengthMismatch => "立体声左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for ClipperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipperConfig {
    pub sample_rate_hz: f64,
    pub curve: ClipperCurve,
    pub adaa_order: AdaaOrder,
    pub drive_db: f64,
    pub ceiling_db: f64,
    pub output_gain_db: f64,
    pub curve_blend: f64,
    pub bias: f64,
    pub dc_block_enabled: bool,
    pub mix: f64,
    pub auto_makeup: bool,
    pub epsilon: f64,
}

impl Default for ClipperConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48000.0,
            curve: ClipperCurve::Cubic,
            adaa_order: AdaaOrder::FirstOrder,
            drive_db: 0.0,
            ceiling_db: 0.0,
            output_gain_db: 0.0,
            curve_blend: 0.5,
            bias: 0.0,
            dc_block_enabled: true,
            mix: 1.0,
            auto_makeup: false,
            epsilon: 1.0e-5,
        }
    }
}

impl ClipperConfig {
    pub fn validate(&self) -> Result<(), ClipperError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < 8000.0
            || self.sample_rate_hz > 384000.0
        {
            return Err(ClipperError::InvalidSampleRate);
        }
        if !self.drive_db.is_finite() || self.drive_db < -24.0 || self.drive_db > 48.0 {
            return Err(ClipperError::InvalidDriveDb);
        }
        if !self.ceiling_db.is_finite() || self.ceiling_db < -36.0 || self.ceiling_db > 6.0 {
            return Err(ClipperError::InvalidCeilingDb);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < -24.0
            || self.output_gain_db > 24.0
        {
            return Err(ClipperError::InvalidOutputGainDb);
        }
        if !self.curve_blend.is_finite() || self.curve_blend < 0.0 || self.curve_blend > 1.0 {
            return Err(ClipperError::InvalidCurveBlend);
        }
        if !self.bias.is_finite() || self.bias < -0.5 || self.bias > 0.5 {
            return Err(ClipperError::InvalidBias);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(ClipperError::InvalidMix);
        }
        if !self.epsilon.is_finite() || self.epsilon < 1.0e-7 || self.epsilon > 1.0e-2 {
            return Err(ClipperError::InvalidEpsilon);
        }
        Ok(())
    }

    pub fn latency_samples(&self) -> f64 {
        match self.adaa_order {
            AdaaOrder::None => 0.0,
            AdaaOrder::FirstOrder => 0.5,
            AdaaOrder::SecondOrder => 1.0,
        }
    }

    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        h = fnv1a_u64(h, self.sample_rate_hz.to_bits());
        h = fnv1a_u64(
            h,
            match self.curve {
                ClipperCurve::Cubic => 1,
                ClipperCurve::Quintic => 2,
                ClipperCurve::Blend => 3,
            },
        );
        h = fnv1a_u64(
            h,
            match self.adaa_order {
                AdaaOrder::None => 0,
                AdaaOrder::FirstOrder => 1,
                AdaaOrder::SecondOrder => 2,
            },
        );
        h = fnv1a_u64(h, self.drive_db.to_bits());
        h = fnv1a_u64(h, self.ceiling_db.to_bits());
        h = fnv1a_u64(h, self.output_gain_db.to_bits());
        h = fnv1a_u64(h, self.curve_blend.to_bits());
        h = fnv1a_u64(h, self.bias.to_bits());
        h = fnv1a_u64(h, u64::from(self.dc_block_enabled));
        h = fnv1a_u64(h, self.mix.to_bits());
        h = fnv1a_u64(h, u64::from(self.auto_makeup));
        h = fnv1a_u64(h, self.epsilon.to_bits());
        h
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShaperMetrics {
    pub peak_in: f64,
    pub peak_out: f64,
    pub clipped_samples: u64,
    pub total_samples: u64,
    pub max_gain_reduction_db: f64,
}

impl Default for ShaperMetrics {
    fn default() -> Self {
        Self {
            peak_in: 0.0,
            peak_out: 0.0,
            clipped_samples: 0,
            total_samples: 0,
            max_gain_reduction_db: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ChannelAdaaState {
    x1: f64,
    x2: f64,
    dc_x1: f64,
    dc_y1: f64,
}

impl Default for ChannelAdaaState {
    fn default() -> Self {
        Self {
            x1: 0.0,
            x2: 0.0,
            dc_x1: 0.0,
            dc_y1: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicQuinticAdaaShaper {
    config: ClipperConfig,
    drive_lin: f64,
    ceiling_lin: f64,
    inv_ceiling_lin: f64,
    output_lin: f64,
    makeup_lin: f64,
    dc_coeff: f64,
    bias_offset_out: f64,
    channels: [ChannelAdaaState; 8],
    metrics: ShaperMetrics,
}

impl CubicQuinticAdaaShaper {
    pub fn new(config: ClipperConfig) -> Result<Self, ClipperError> {
        config.validate()?;
        let mut shaper = Self {
            config,
            drive_lin: 1.0,
            ceiling_lin: 1.0,
            inv_ceiling_lin: 1.0,
            output_lin: 1.0,
            makeup_lin: 1.0,
            dc_coeff: 0.995,
            bias_offset_out: 0.0,
            channels: [ChannelAdaaState::default(); 8],
            metrics: ShaperMetrics::default(),
        };
        shaper.recompute_derived();
        Ok(shaper)
    }

    pub fn set_config(&mut self, config: ClipperConfig) -> Result<(), ClipperError> {
        config.validate()?;
        self.config = config;
        self.recompute_derived();
        Ok(())
    }

    pub fn config(&self) -> &ClipperConfig {
        &self.config
    }

    pub fn metrics(&self) -> ShaperMetrics {
        self.metrics
    }

    pub fn reset_metrics(&mut self) {
        self.metrics = ShaperMetrics::default();
    }

    pub fn latency_samples(&self) -> f64 {
        self.config.latency_samples()
    }

    pub fn reset(&mut self) {
        self.channels = [ChannelAdaaState::default(); 8];
        self.metrics = ShaperMetrics::default();
    }

    fn recompute_derived(&mut self) {
        self.drive_lin = db_to_linear(self.config.drive_db);
        self.ceiling_lin = db_to_linear(self.config.ceiling_db);
        self.inv_ceiling_lin = if self.ceiling_lin > 1.0e-12 {
            1.0 / self.ceiling_lin
        } else {
            1.0
        };
        self.output_lin = db_to_linear(self.config.output_gain_db);
        self.makeup_lin = if self.config.auto_makeup {
            let attn = eval_transfer(self.config.curve, self.config.curve_blend, 1.0);
            if attn > 1.0e-6 { 1.0 / attn } else { 1.0 }
        } else {
            1.0
        };
        self.dc_coeff = compute_dc_block_coeff(self.config.sample_rate_hz, 20.0);
        self.bias_offset_out =
            eval_transfer(self.config.curve, self.config.curve_blend, self.config.bias);
    }

    pub fn process_sample(&mut self, channel: usize, input: f64) -> Result<f64, ClipperError> {
        if channel >= self.channels.len() {
            return Err(ClipperError::ChannelOutOfRange);
        }
        let dry = sanitize_f64(input);
        let x0 = sanitize_f64(dry * self.drive_lin * self.inv_ceiling_lin + self.config.bias);

        let st = &mut self.channels[channel];
        let x1 = st.x1;
        let x2 = st.x2;

        let shaped = match self.config.adaa_order {
            AdaaOrder::None => eval_transfer(self.config.curve, self.config.curve_blend, x0),
            AdaaOrder::FirstOrder => eval_adaa1(
                self.config.curve,
                self.config.curve_blend,
                x0,
                x1,
                self.config.epsilon,
            ),
            AdaaOrder::SecondOrder => eval_adaa2(
                self.config.curve,
                self.config.curve_blend,
                x0,
                x1,
                x2,
                self.config.epsilon,
            ),
        };

        st.x2 = x1;
        st.x1 = x0;

        let mut wet = sanitize_f64((shaped - self.bias_offset_out) * self.ceiling_lin);
        if self.config.dc_block_enabled {
            let y = sanitize_f64(wet - st.dc_x1 + self.dc_coeff * st.dc_y1);
            st.dc_x1 = wet;
            st.dc_y1 = y;
            wet = y;
        }

        let wet_scaled = sanitize_f64(wet * self.output_lin * self.makeup_lin);
        let out = sanitize_f64(dry * (1.0 - self.config.mix) + wet_scaled * self.config.mix);

        let abs_in = abs_f64(dry);
        let abs_out = abs_f64(out);
        if abs_in > self.metrics.peak_in {
            self.metrics.peak_in = abs_in;
        }
        if abs_out > self.metrics.peak_out {
            self.metrics.peak_out = abs_out;
        }
        self.metrics.total_samples = self.metrics.total_samples.saturating_add(1);
        let limit = match self.config.curve {
            ClipperCurve::Cubic => 1.5,
            ClipperCurve::Quintic | ClipperCurve::Blend => 1.875,
        };
        if abs_f64(x0) >= limit {
            self.metrics.clipped_samples = self.metrics.clipped_samples.saturating_add(1);
        }
        if abs_in > 1.0e-9 && abs_out < abs_in * self.drive_lin {
            let gr = linear_to_db(abs_in * self.drive_lin / (abs_out + 1.0e-12));
            if gr > self.metrics.max_gain_reduction_db {
                self.metrics.max_gain_reduction_db = gr;
            }
        }

        Ok(out)
    }

    pub fn process_sample_f32(&mut self, channel: usize, input: f32) -> Result<f32, ClipperError> {
        let out = self.process_sample(channel, f64::from(input))?;
        Ok(sanitize_f32(out as f32))
    }

    pub fn process_block(
        &mut self,
        channel: usize,
        samples: &mut [f32],
    ) -> Result<(), ClipperError> {
        if channel >= self.channels.len() {
            return Err(ClipperError::ChannelOutOfRange);
        }
        for s in samples.iter_mut() {
            *s = self.process_sample_f32(channel, *s)?;
        }
        Ok(())
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), ClipperError> {
        if left.len() != right.len() {
            return Err(ClipperError::StereoLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            *l = self.process_sample_f32(0, *l)?;
            *r = self.process_sample_f32(1, *r)?;
        }
        Ok(())
    }
}

pub fn eval_transfer(curve: ClipperCurve, blend: f64, u: f64) -> f64 {
    let x = sanitize_f64(u);
    match curve {
        ClipperCurve::Cubic => eval_cubic(x),
        ClipperCurve::Quintic => eval_quintic(x),
        ClipperCurve::Blend => {
            let a = clamp_f64(sanitize_f64(blend), 0.0, 1.0);
            (1.0 - a) * eval_cubic(x) + a * eval_quintic(x)
        }
    }
}

pub fn eval_derivative(curve: ClipperCurve, blend: f64, u: f64) -> f64 {
    let x = sanitize_f64(u);
    match curve {
        ClipperCurve::Cubic => eval_cubic_deriv(x),
        ClipperCurve::Quintic => eval_quintic_deriv(x),
        ClipperCurve::Blend => {
            let a = clamp_f64(sanitize_f64(blend), 0.0, 1.0);
            (1.0 - a) * eval_cubic_deriv(x) + a * eval_quintic_deriv(x)
        }
    }
}

pub fn eval_antiderivative_1(curve: ClipperCurve, blend: f64, u: f64) -> f64 {
    let x = sanitize_f64(u);
    match curve {
        ClipperCurve::Cubic => eval_cubic_ad1(x),
        ClipperCurve::Quintic => eval_quintic_ad1(x),
        ClipperCurve::Blend => {
            let a = clamp_f64(sanitize_f64(blend), 0.0, 1.0);
            (1.0 - a) * eval_cubic_ad1(x) + a * eval_quintic_ad1(x)
        }
    }
}

pub fn eval_antiderivative_2(curve: ClipperCurve, blend: f64, u: f64) -> f64 {
    let x = sanitize_f64(u);
    match curve {
        ClipperCurve::Cubic => eval_cubic_ad2(x),
        ClipperCurve::Quintic => eval_quintic_ad2(x),
        ClipperCurve::Blend => {
            let a = clamp_f64(sanitize_f64(blend), 0.0, 1.0);
            (1.0 - a) * eval_cubic_ad2(x) + a * eval_quintic_ad2(x)
        }
    }
}

pub fn eval_adaa1(curve: ClipperCurve, blend: f64, x0: f64, x1: f64, epsilon: f64) -> f64 {
    let dx = x0 - x1;
    if abs_f64(dx) <= epsilon {
        eval_transfer(curve, blend, 0.5 * (x0 + x1))
    } else {
        (eval_antiderivative_1(curve, blend, x0) - eval_antiderivative_1(curve, blend, x1)) / dx
    }
}

pub fn eval_adaa2(curve: ClipperCurve, blend: f64, x0: f64, x1: f64, x2: f64, epsilon: f64) -> f64 {
    let d1 = eval_d1(curve, blend, x0, x1, epsilon);
    let d2 = eval_d1(curve, blend, x1, x2, epsilon);
    let span = x0 - x2;
    if abs_f64(span) <= epsilon {
        eval_adaa2_fallback(curve, blend, 0.5 * (x0 + x2), x1, epsilon)
    } else {
        2.0 * (d1 - d2) / span
    }
}

fn eval_d1(curve: ClipperCurve, blend: f64, a: f64, b: f64, epsilon: f64) -> f64 {
    let dx = a - b;
    if abs_f64(dx) <= epsilon {
        eval_antiderivative_1(curve, blend, 0.5 * (a + b))
    } else {
        (eval_antiderivative_2(curve, blend, a) - eval_antiderivative_2(curve, blend, b)) / dx
    }
}

fn eval_adaa2_fallback(curve: ClipperCurve, blend: f64, x_mid: f64, x1: f64, epsilon: f64) -> f64 {
    let dx = x_mid - x1;
    if abs_f64(dx) <= epsilon {
        eval_transfer(curve, blend, 0.5 * (x_mid + x1))
    } else {
        let term = eval_antiderivative_1(curve, blend, x_mid)
            - (eval_antiderivative_2(curve, blend, x_mid)
                - eval_antiderivative_2(curve, blend, x1))
                / dx;
        2.0 * term / dx
    }
}

fn eval_cubic(u: f64) -> f64 {
    if u <= -1.5 {
        -1.0
    } else if u >= 1.5 {
        1.0
    } else {
        u - (4.0 / 27.0) * u * u * u
    }
}

fn eval_cubic_deriv(u: f64) -> f64 {
    if abs_f64(u) >= 1.5 {
        0.0
    } else {
        1.0 - (4.0 / 9.0) * u * u
    }
}

fn eval_cubic_ad1(u: f64) -> f64 {
    let a = abs_f64(u);
    if a <= 1.5 {
        let u2 = u * u;
        0.5 * u2 - (1.0 / 27.0) * u2 * u2
    } else {
        a - (9.0 / 16.0)
    }
}

fn eval_cubic_ad2(u: f64) -> f64 {
    let a = abs_f64(u);
    let sign = if u < 0.0 { -1.0 } else { 1.0 };
    if a <= 1.5 {
        let u2 = u * u;
        u * u2 * ((1.0 / 6.0) - (1.0 / 135.0) * u2)
    } else {
        sign * (0.5 * a * a - (9.0 / 16.0) * a + (9.0 / 40.0))
    }
}

fn eval_quintic(u: f64) -> f64 {
    let x0 = 1.875;
    if u <= -x0 {
        -1.0
    } else if u >= x0 {
        1.0
    } else {
        let s = u / x0;
        let s2 = s * s;
        x0 * s * (1.0 + s2 * (-(2.0 / 3.0) + (1.0 / 5.0) * s2))
    }
}

fn eval_quintic_deriv(u: f64) -> f64 {
    let x0 = 1.875;
    if abs_f64(u) >= x0 {
        0.0
    } else {
        let s = u / x0;
        let t = 1.0 - s * s;
        t * t
    }
}

fn eval_quintic_ad1(u: f64) -> f64 {
    let x0 = 1.875;
    let a = abs_f64(u);
    if a <= x0 {
        let s = a / x0;
        let s2 = s * s;
        x0 * x0 * s2 * (0.5 + s2 * (-(1.0 / 6.0) + (1.0 / 30.0) * s2))
    } else {
        a - (75.0 / 128.0)
    }
}

fn eval_quintic_ad2(u: f64) -> f64 {
    let x0 = 1.875;
    let a = abs_f64(u);
    let sign = if u < 0.0 { -1.0 } else { 1.0 };
    if a <= x0 {
        let s = a / x0;
        let s2 = s * s;
        sign * x0 * x0 * x0 * s * s2 * ((1.0 / 6.0) + s2 * (-(1.0 / 30.0) + (1.0 / 210.0) * s2))
    } else {
        sign * (0.5 * a * a - (75.0 / 128.0) * a + (225.0 / 896.0))
    }
}

pub fn compute_dc_block_coeff(sample_rate_hz: f64, cutoff_hz: f64) -> f64 {
    let sr = if sample_rate_hz.is_finite() && sample_rate_hz > 1.0 {
        sample_rate_hz
    } else {
        48000.0
    };
    let fc = clamp_f64(cutoff_hz, 1.0, 0.25 * sr);
    let omega = 2.0 * core::f64::consts::PI * fc / sr;
    clamp_f64(exp_f64(-omega), 0.9, 0.9999)
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 1.0;
    }
    let ln10_over_20 = core::f64::consts::LN_10 / 20.0;
    exp_f64(db * ln10_over_20)
}

pub fn linear_to_db(gain: f64) -> f64 {
    if !gain.is_finite() || gain <= 1.0e-12 {
        return -240.0;
    }
    20.0 * ln_f64(gain) / core::f64::consts::LN_10
}

pub fn sanitize_f64(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) < 1.0e-30 {
        0.0
    } else {
        x
    }
}

pub fn sanitize_f32(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < 1.0e-20 {
        0.0
    } else {
        x
    }
}

fn abs_f64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7fff_ffff_ffff_ffff)
}

fn clamp_f64(x: f64, min: f64, max: f64) -> f64 {
    if x < min {
        min
    } else if x > max {
        max
    } else {
        x
    }
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x > 709.0 {
        return f64::from_bits(0x7fe0_0000_0000_0000);
    }
    if x < -708.0 {
        return 0.0;
    }
    let ln2 = core::f64::consts::LN_2;
    let inv_ln2 = core::f64::consts::LOG2_E;
    let k_f = x * inv_ln2;
    let k = if k_f >= 0.0 {
        (k_f + 0.5) as i32
    } else {
        (k_f - 0.5) as i32
    };
    let r = x - f64::from(k) * ln2;
    let r2 = r * r;
    let poly = 1.0
        + r
        + r2 * (0.5
            + r * ((1.0 / 6.0)
                + r * ((1.0 / 24.0)
                    + r * ((1.0 / 120.0)
                        + r * ((1.0 / 720.0)
                            + r * ((1.0 / 5040.0)
                                + r * ((1.0 / 40320.0) + r * (1.0 / 362880.0))))))));
    let biased_exp = k + 1023;
    if biased_exp <= 0 {
        0.0
    } else if biased_exp >= 2047 {
        f64::from_bits(0x7fe0_0000_0000_0000)
    } else {
        let pow2 = f64::from_bits((biased_exp as u64) << 52);
        poly * pow2
    }
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -708.0;
    }
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i32;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    let mut exp = raw_exp - 1023;
    if m > core::f64::consts::SQRT_2 {
        m *= 0.5;
        exp += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut sum = t;
    let mut term = t;
    let mut i = 1u32;
    while i <= 15 {
        term *= t2;
        sum += term / f64::from(2 * i + 1);
        i += 1;
    }
    2.0 * sum + f64::from(exp) * core::f64::consts::LN_2
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    let bytes = value.to_le_bytes();
    let mut i = 0;
    while i < bytes.len() {
        hash ^= u64::from(bytes[i]);
        hash = hash.wrapping_mul(0x00000100000001b3);
        i += 1;
    }
    hash
}

#[cfg(test)]
mod tests;
