use std::f64::consts::PI;
use std::ops::{Add, Mul, Sub};

use serde::{Deserialize, Serialize};

use super::PlannerError;

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Complex64 {
    pub re: f64,
    pub im: f64,
}

impl Complex64 {
    pub const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    pub const fn zero() -> Self {
        Self { re: 0.0, im: 0.0 }
    }

    pub fn conj(self) -> Self {
        Self {
            re: self.re,
            im: -self.im,
        }
    }

    pub fn scale(self, factor: f64) -> Self {
        Self {
            re: self.re * factor,
            im: self.im * factor,
        }
    }

    pub fn norm_sq(self) -> f64 {
        self.re * self.re + self.im * self.im
    }

    pub fn norm(self) -> f64 {
        self.norm_sq().sqrt()
    }

    pub fn is_finite(self) -> bool {
        self.re.is_finite() && self.im.is_finite()
    }
}

impl Add for Complex64 {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        Self {
            re: self.re + rhs.re,
            im: self.im + rhs.im,
        }
    }
}

impl Sub for Complex64 {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self::Output {
        Self {
            re: self.re - rhs.re,
            im: self.im - rhs.im,
        }
    }
}

impl Mul for Complex64 {
    type Output = Self;

    fn mul(self, rhs: Self) -> Self::Output {
        Self {
            re: self.re * rhs.re - self.im * rhs.im,
            im: self.re * rhs.im + self.im * rhs.re,
        }
    }
}

pub const fn is_power_of_two_len(len: usize) -> bool {
    len > 0 && len.is_power_of_two()
}

fn transform_in_place(buf: &mut [Complex64], inverse: bool) -> Result<(), PlannerError> {
    let n = buf.len();
    if !is_power_of_two_len(n) {
        return Err(PlannerError::InvalidFftLength { len: n });
    }
    if buf.iter().any(|c| !c.is_finite()) {
        return Err(PlannerError::InvalidSpec {
            field: "fft_buffer_non_finite",
        });
    }
    if n == 1 {
        return Ok(());
    }

    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            buf.swap(i, j);
        }
    }

    let sign = if inverse { 1.0 } else { -1.0 };
    let mut len = 2usize;
    while len <= n {
        let half = len >> 1;
        let angle_step = sign * 2.0 * PI / (len as f64);
        let mut start = 0usize;
        while start < n {
            for k in 0..half {
                let angle = angle_step * (k as f64);
                let twiddle = Complex64::new(angle.cos(), angle.sin());
                let idx_a = start + k;
                let idx_b = idx_a + half;
                let u = buf[idx_a];
                let v = buf[idx_b] * twiddle;
                buf[idx_a] = u + v;
                buf[idx_b] = u - v;
            }
            start += len;
        }
        len <<= 1;
    }

    if inverse {
        let inv_n = 1.0 / (n as f64);
        for item in buf.iter_mut() {
            *item = item.scale(inv_n);
        }
    }

    Ok(())
}

pub fn fft_in_place(buf: &mut [Complex64]) -> Result<(), PlannerError> {
    transform_in_place(buf, false)
}

pub fn ifft_in_place(buf: &mut [Complex64]) -> Result<(), PlannerError> {
    transform_in_place(buf, true)
}

pub fn real_to_magnitude_spectrum(samples: &[f64]) -> Result<Vec<f64>, PlannerError> {
    let n = samples.len();
    if !is_power_of_two_len(n) {
        return Err(PlannerError::InvalidFftLength { len: n });
    }
    if samples.iter().any(|v| !v.is_finite()) {
        return Err(PlannerError::InvalidSpec {
            field: "samples_non_finite",
        });
    }
    let mut buf: Vec<Complex64> = samples.iter().map(|&re| Complex64::new(re, 0.0)).collect();
    fft_in_place(&mut buf)?;
    let half = n / 2;
    let scale = 2.0 / (n as f64);
    let mut mags = vec![0.0; half];
    for (k, slot) in mags.iter_mut().enumerate().skip(1) {
        *slot = buf[k].norm() * scale;
    }
    Ok(mags)
}
