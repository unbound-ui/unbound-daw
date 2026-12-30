use std::f64::consts::TAU;
use std::ops::{Add, Mul, Sub};

use crate::partitioned_ir_reverb_dsp::error::PartitionedReverbError;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Complex64 {
    pub re: f64,
    pub im: f64,
}

impl Complex64 {
    pub const ZERO: Self = Self { re: 0.0, im: 0.0 };

    #[inline]
    #[must_use]
    pub const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    #[inline]
    #[must_use]
    pub fn conj(self) -> Self {
        Self {
            re: self.re,
            im: -self.im,
        }
    }

    #[inline]
    pub fn mac(&mut self, a: Self, b: Self) {
        self.re += a.re * b.re - a.im * b.im;
        self.im += a.re * b.im + a.im * b.re;
    }
}

impl Add for Complex64 {
    type Output = Self;

    #[inline]
    fn add(self, rhs: Self) -> Self {
        Self {
            re: self.re + rhs.re,
            im: self.im + rhs.im,
        }
    }
}

impl Sub for Complex64 {
    type Output = Self;

    #[inline]
    fn sub(self, rhs: Self) -> Self {
        Self {
            re: self.re - rhs.re,
            im: self.im - rhs.im,
        }
    }
}

impl Mul for Complex64 {
    type Output = Self;

    #[inline]
    fn mul(self, rhs: Self) -> Self {
        Self {
            re: self.re * rhs.re - self.im * rhs.im,
            im: self.re * rhs.im + self.im * rhs.re,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Radix2FftPlan {
    size: usize,
    half_bins: usize,
    inv_size: f64,
    bit_rev: Vec<usize>,
    twiddles_fwd: Vec<Complex64>,
    twiddles_inv: Vec<Complex64>,
}

impl Radix2FftPlan {
    pub fn new(size: usize) -> Result<Self, PartitionedReverbError> {
        if size < 2 || !size.is_power_of_two() {
            return Err(PartitionedReverbError::InvalidFftSize(size));
        }
        let bits = size.trailing_zeros();
        let mut bit_rev = vec![0_usize; size];
        for (i, slot) in bit_rev.iter_mut().enumerate() {
            let mut rev = 0_usize;
            let mut x = i;
            for _ in 0..bits {
                rev = (rev << 1) | (x & 1);
                x >>= 1;
            }
            *slot = rev;
        }

        let mut twiddles_fwd = Vec::with_capacity(size);
        let mut twiddles_inv = Vec::with_capacity(size);
        let mut len = 2_usize;
        while len <= size {
            let half = len / 2;
            let step = TAU / (len as f64);
            for j in 0..half {
                let angle = step * (j as f64);
                let c = angle.cos();
                let s = angle.sin();
                twiddles_fwd.push(Complex64::new(c, -s));
                twiddles_inv.push(Complex64::new(c, s));
            }
            len <<= 1;
        }

        Ok(Self {
            size,
            half_bins: size / 2 + 1,
            inv_size: 1.0 / (size as f64),
            bit_rev,
            twiddles_fwd,
            twiddles_inv,
        })
    }

    #[inline]
    #[must_use]
    pub const fn size(&self) -> usize {
        self.size
    }

    #[inline]
    #[must_use]
    pub const fn half_bins(&self) -> usize {
        self.half_bins
    }

    pub fn forward_in_place(&self, buf: &mut [Complex64]) {
        self.transform_in_place(buf, false);
    }

    pub fn inverse_in_place(&self, buf: &mut [Complex64]) {
        self.transform_in_place(buf, true);
        let scale = self.inv_size;
        for c in buf.iter_mut().take(self.size) {
            c.re *= scale;
            c.im *= scale;
        }
    }

    pub fn forward_real_to_half(
        &self,
        real_in: &[f64],
        scratch: &mut [Complex64],
        half_out: &mut [Complex64],
    ) {
        if scratch.len() < self.size || half_out.len() < self.half_bins {
            return;
        }
        let copy_len = real_in.len().min(self.size);
        for i in 0..copy_len {
            let v = real_in[i];
            scratch[i] = Complex64::new(if v.is_finite() { v } else { 0.0 }, 0.0);
        }
        for slot in scratch.iter_mut().take(self.size).skip(copy_len) {
            *slot = Complex64::ZERO;
        }
        self.forward_in_place(&mut scratch[..self.size]);
        half_out[..self.half_bins].copy_from_slice(&scratch[..self.half_bins]);
    }

    pub fn inverse_half_to_real(
        &self,
        half_in: &[Complex64],
        scratch: &mut [Complex64],
        real_out: &mut [f64],
    ) {
        if half_in.len() < self.half_bins || scratch.len() < self.size {
            return;
        }
        scratch[0] = Complex64::new(half_in[0].re, 0.0);
        let nyquist = self.size / 2;
        for k in 1..nyquist {
            let v = half_in[k];
            scratch[k] = v;
            scratch[self.size - k] = v.conj();
        }
        scratch[nyquist] = Complex64::new(half_in[nyquist].re, 0.0);
        self.inverse_in_place(&mut scratch[..self.size]);
        let out_len = real_out.len().min(self.size);
        for (dst, src) in real_out.iter_mut().take(out_len).zip(scratch.iter()) {
            *dst = src.re;
        }
    }

    fn transform_in_place(&self, buf: &mut [Complex64], inverse: bool) {
        if buf.len() < self.size {
            return;
        }
        for (i, &j) in self.bit_rev.iter().enumerate().take(self.size) {
            if i < j {
                buf.swap(i, j);
            }
        }
        let twiddles = if inverse {
            &self.twiddles_inv
        } else {
            &self.twiddles_fwd
        };
        let mut tw_offset = 0_usize;
        let mut len = 2_usize;
        while len <= self.size {
            let half = len / 2;
            let mut start = 0_usize;
            while start < self.size {
                for j in 0..half {
                    let w = twiddles[tw_offset + j];
                    let u = buf[start + j];
                    let v = buf[start + j + half] * w;
                    buf[start + j] = u + v;
                    buf[start + j + half] = u - v;
                }
                start += len;
            }
            tw_offset += half;
            len <<= 1;
        }
    }
}
