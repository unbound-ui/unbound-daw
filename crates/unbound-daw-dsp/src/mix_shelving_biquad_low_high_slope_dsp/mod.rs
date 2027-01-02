#![cfg_attr(not(test), no_std)]

use core::f64::consts::{FRAC_PI_2, LN_2, LN_10, PI, TAU};
use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShelfMode {
    LowShelf,
    HighShelf,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ShelfError {
    InvalidSampleRate { value: f64 },
    InvalidFrequency { freq_hz: f64, sample_rate: f64 },
    InvalidGainDb { gain_db: f64 },
    InvalidSlope { slope_s: f64, gain_db: f64 },
    BufferLengthMismatch { left_len: usize, right_len: usize },
}

impl fmt::Display for ShelfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidSampleRate { value } => {
                write!(
                    f,
                    "采样率无效：{value}，必须为有限正数且在 1000 至 768000 Hz 之间"
                )
            }
            Self::InvalidFrequency {
                freq_hz,
                sample_rate,
            } => {
                write!(
                    f,
                    "截止频率无效：{freq_hz} Hz，必须大于 0 且小于奈奎斯特频率 ({} Hz)",
                    sample_rate * 0.5
                )
            }
            Self::InvalidGainDb { gain_db } => {
                write!(
                    f,
                    "增益参数无效：{gain_db} dB，必须在 -48.0 至 48.0 dB 范围内"
                )
            }
            Self::InvalidSlope { slope_s, gain_db } => {
                write!(
                    f,
                    "斜率参数 S 无效：S={slope_s}（增益={gain_db} dB），必须大于 0 且满足二阶实根条件"
                )
            }
            Self::BufferLengthMismatch {
                left_len,
                right_len,
            } => {
                write!(
                    f,
                    "立体声缓冲区长度不一致：左声道={left_len}，右声道={right_len}"
                )
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShelfParams {
    pub mode: ShelfMode,
    pub sample_rate: f64,
    pub freq_hz: f64,
    pub gain_db: f64,
    pub slope_s: f64,
}

impl ShelfParams {
    pub fn validate(&self) -> Result<(), ShelfError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < 1_000.0
            || self.sample_rate > 768_000.0
        {
            return Err(ShelfError::InvalidSampleRate {
                value: self.sample_rate,
            });
        }
        let nyquist = self.sample_rate * 0.5;
        if !self.freq_hz.is_finite() || self.freq_hz <= 0.0 || self.freq_hz >= nyquist {
            return Err(ShelfError::InvalidFrequency {
                freq_hz: self.freq_hz,
                sample_rate: self.sample_rate,
            });
        }
        if !self.gain_db.is_finite() || self.gain_db < -48.0 || self.gain_db > 48.0 {
            return Err(ShelfError::InvalidGainDb {
                gain_db: self.gain_db,
            });
        }
        if !self.slope_s.is_finite() || self.slope_s <= 0.0 || self.slope_s > 10.0 {
            return Err(ShelfError::InvalidSlope {
                slope_s: self.slope_s,
                gain_db: self.gain_db,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
    pub bypassed: bool,
}

impl BiquadCoeffs {
    pub fn unity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            bypassed: true,
        }
    }

    pub fn from_params(params: ShelfParams) -> Result<Self, ShelfError> {
        params.validate()?;

        if abs_f64(params.gain_db) <= 1.0e-9 {
            return Ok(Self::unity());
        }

        let a = pow10_f64(params.gain_db / 40.0);
        if !a.is_finite() || a <= 0.0 {
            return Err(ShelfError::InvalidGainDb {
                gain_db: params.gain_db,
            });
        }

        let inv_a = 1.0 / a;
        let radicand = (a + inv_a) * (1.0 / params.slope_s - 1.0) + 2.0;
        if !radicand.is_finite() || radicand < 0.0 {
            return Err(ShelfError::InvalidSlope {
                slope_s: params.slope_s,
                gain_db: params.gain_db,
            });
        }

        let omega = TAU * params.freq_hz / params.sample_rate;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = 0.5 * sin_w * sqrt_f64(radicand);
        let beta = 2.0 * sqrt_f64(a) * alpha;
        let ap1 = a + 1.0;
        let am1 = a - 1.0;

        let (b0, b1, b2, a0, a1, a2) = match params.mode {
            ShelfMode::LowShelf => (
                a * (ap1 - am1 * cos_w + beta),
                2.0 * a * (am1 - ap1 * cos_w),
                a * (ap1 - am1 * cos_w - beta),
                ap1 + am1 * cos_w + beta,
                -2.0 * (am1 + ap1 * cos_w),
                ap1 + am1 * cos_w - beta,
            ),
            ShelfMode::HighShelf => (
                a * (ap1 + am1 * cos_w + beta),
                -2.0 * a * (am1 + ap1 * cos_w),
                a * (ap1 + am1 * cos_w - beta),
                ap1 - am1 * cos_w + beta,
                2.0 * (am1 - ap1 * cos_w),
                ap1 - am1 * cos_w - beta,
            ),
        };

        if !a0.is_finite() || abs_f64(a0) <= 1.0e-18 {
            return Err(ShelfError::InvalidSlope {
                slope_s: params.slope_s,
                gain_db: params.gain_db,
            });
        }

        let inv_a0 = 1.0 / a0;
        Ok(Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
            bypassed: false,
        })
    }

    pub fn magnitude_at(&self, freq_hz: f64, sample_rate: f64) -> Result<f64, ShelfError> {
        if !sample_rate.is_finite() || sample_rate < 1_000.0 || sample_rate > 768_000.0 {
            return Err(ShelfError::InvalidSampleRate { value: sample_rate });
        }
        if !freq_hz.is_finite() || freq_hz < 0.0 || freq_hz > sample_rate * 0.5 {
            return Err(ShelfError::InvalidFrequency {
                freq_hz,
                sample_rate,
            });
        }
        if self.bypassed {
            return Ok(1.0);
        }

        let omega = TAU * freq_hz / sample_rate;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let cos_2w = cos_w * cos_w - sin_w * sin_w;
        let sin_2w = 2.0 * sin_w * cos_w;

        let num_re = self.b0 + self.b1 * cos_w + self.b2 * cos_2w;
        let num_im = -(self.b1 * sin_w + self.b2 * sin_2w);
        let den_re = 1.0 + self.a1 * cos_w + self.a2 * cos_2w;
        let den_im = -(self.a1 * sin_w + self.a2 * sin_2w);

        let num_sq = num_re * num_re + num_im * num_im;
        let den_sq = den_re * den_re + den_im * den_im;
        if den_sq <= 1.0e-30 {
            return Ok(0.0);
        }
        Ok(sqrt_f64(num_sq / den_sq))
    }

    pub fn is_stable(&self) -> bool {
        if self.bypassed {
            return true;
        }
        abs_f64(self.a2) < 1.0 && abs_f64(self.a1) < 1.0 + self.a2
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, coeffs: &BiquadCoeffs, input: f64) -> f64 {
        if coeffs.bypassed {
            return input;
        }
        let y = coeffs.b0 * input + self.z1;
        let mut z1 = coeffs.b1 * input - coeffs.a1 * y + self.z2;
        let mut z2 = coeffs.b2 * input - coeffs.a2 * y;
        if abs_f64(z1) < 1.0e-20 {
            z1 = 0.0;
        }
        if abs_f64(z2) < 1.0e-20 {
            z2 = 0.0;
        }
        self.z1 = z1;
        self.z2 = z2;
        y
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoShelvingBiquad {
    params: ShelfParams,
    coeffs: BiquadCoeffs,
    left: BiquadState,
    right: BiquadState,
}

impl StereoShelvingBiquad {
    pub fn new(params: ShelfParams) -> Result<Self, ShelfError> {
        let coeffs = BiquadCoeffs::from_params(params)?;
        Ok(Self {
            params,
            coeffs,
            left: BiquadState::default(),
            right: BiquadState::default(),
        })
    }

    pub fn set_params(&mut self, params: ShelfParams) -> Result<(), ShelfError> {
        let coeffs = BiquadCoeffs::from_params(params)?;
        self.params = params;
        self.coeffs = coeffs;
        Ok(())
    }

    pub fn params(&self) -> ShelfParams {
        self.params
    }

    pub fn coeffs(&self) -> BiquadCoeffs {
        self.coeffs
    }

    pub fn is_bypassed(&self) -> bool {
        self.coeffs.bypassed
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn process_sample(&mut self, left: f64, right: f64) -> (f64, f64) {
        let out_l = self.left.process(&self.coeffs, left);
        let out_r = self.right.process(&self.coeffs, right);
        (out_l, out_r)
    }

    pub fn process_stereo_f32(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), ShelfError> {
        if left.len() != right.len() {
            return Err(ShelfError::BufferLengthMismatch {
                left_len: left.len(),
                right_len: right.len(),
            });
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_sample(*l as f64, *r as f64);
            *l = out_l as f32;
            *r = out_r as f32;
        }
        Ok(())
    }

    pub fn process_stereo_f64(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), ShelfError> {
        if left.len() != right.len() {
            return Err(ShelfError::BufferLengthMismatch {
                left_len: left.len(),
                right_len: right.len(),
            });
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_sample(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    if (i as f64) > x {
        (i - 1) as f64
    } else {
        i as f64
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if !x.is_finite() {
        return x;
    }
    let mut y = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    let mut i = 0;
    while i < 6 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

fn sin_cos_f64(mut x: f64) -> (f64, f64) {
    let k = floor_f64((x + PI) / TAU);
    x -= k * TAU;

    let mut quadrant = 0i32;
    let mut r = x;
    if r > FRAC_PI_2 {
        r -= PI;
        quadrant = 2;
    } else if r < -FRAC_PI_2 {
        r += PI;
        quadrant = 2;
    }

    let r2 = r * r;
    let sin_r = r
        * (1.0
            + r2 * (-1.0 / 6.0
                + r2 * (1.0 / 120.0
                    + r2 * (-1.0 / 5_040.0
                        + r2 * (1.0 / 362_880.0
                            + r2 * (-1.0 / 39_916_800.0 + r2 * (1.0 / 6_227_020_800.0)))))));
    let cos_r = 1.0
        + r2 * (-0.5
            + r2 * (1.0 / 24.0
                + r2 * (-1.0 / 720.0
                    + r2 * (1.0 / 40_320.0
                        + r2 * (-1.0 / 3_628_800.0
                            + r2 * (1.0 / 479_001_600.0 + r2 * (-1.0 / 87_178_291_200.0)))))));

    if quadrant == 2 {
        (-sin_r, -cos_r)
    } else {
        (sin_r, cos_r)
    }
}

fn exp_f64(x: f64) -> f64 {
    if x > 700.0 {
        return f64::INFINITY;
    }
    if x < -700.0 {
        return 0.0;
    }
    let k = floor_f64(x / LN_2 + 0.5);
    let r = x - k * LN_2;

    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 16 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }

    let ki = k as i64;
    let scale = f64::from_bits(((ki + 1023) as u64) << 52);
    sum * scale
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

#[cfg(test)]
mod tests;
