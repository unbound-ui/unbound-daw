use std::f64::consts::TAU;
use std::ops::{Add, Mul, Sub};

use crate::BLOCK_FRAMES;

use super::CabConvolverError;

pub const CAB_BLOCK_SIZE: usize = BLOCK_FRAMES;
pub const CAB_FFT_SIZE: usize = CAB_BLOCK_SIZE * 2;
pub const CAB_SPECTRUM_BINS: usize = CAB_FFT_SIZE / 2 + 1;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Complex {
    pub re: f64,
    pub im: f64,
}

impl Complex {
    pub const ZERO: Self = Self { re: 0.0, im: 0.0 };

    pub const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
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
}

impl Add for Complex {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        Self {
            re: self.re + rhs.re,
            im: self.im + rhs.im,
        }
    }
}

impl Sub for Complex {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self::Output {
        Self {
            re: self.re - rhs.re,
            im: self.im - rhs.im,
        }
    }
}

impl Mul for Complex {
    type Output = Self;

    fn mul(self, rhs: Self) -> Self::Output {
        Self {
            re: self.re * rhs.re - self.im * rhs.im,
            im: self.re * rhs.im + self.im * rhs.re,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CabRadix2Fft {
    size: usize,
    bit_rev: Vec<usize>,
    twiddles_fwd: Vec<Complex>,
    twiddles_inv: Vec<Complex>,
    inv_scale: f64,
}

impl CabRadix2Fft {
    pub fn new(size: usize) -> Result<Self, CabConvolverError> {
        if size < 2 || !size.is_power_of_two() {
            return Err(CabConvolverError::InvalidFftSize(size));
        }

        let bits = size.trailing_zeros();
        let mut bit_rev = vec![0usize; size];
        for (i, slot) in bit_rev.iter_mut().enumerate() {
            *slot = i.reverse_bits() >> (usize::BITS - bits);
        }

        let half = size / 2;
        let mut twiddles_fwd = Vec::with_capacity(half);
        let mut twiddles_inv = Vec::with_capacity(half);
        let step_angle = TAU / (size as f64);
        for k in 0..half {
            let angle = step_angle * (k as f64);
            let (sin_v, cos_v) = angle.sin_cos();
            twiddles_fwd.push(Complex::new(cos_v, -sin_v));
            twiddles_inv.push(Complex::new(cos_v, sin_v));
        }

        Ok(Self {
            size,
            bit_rev,
            twiddles_fwd,
            twiddles_inv,
            inv_scale: 1.0 / (size as f64),
        })
    }

    pub fn size(&self) -> usize {
        self.size
    }

    pub fn spectrum_bins(&self) -> usize {
        self.size / 2 + 1
    }

    pub fn forward_in_place(&self, buf: &mut [Complex]) {
        if buf.len() != self.size {
            return;
        }
        self.transform_in_place(buf, &self.twiddles_fwd);
    }

    pub fn inverse_in_place(&self, buf: &mut [Complex]) {
        if buf.len() != self.size {
            return;
        }
        self.transform_in_place(buf, &self.twiddles_inv);
        for bin in buf.iter_mut() {
            *bin = bin.scale(self.inv_scale);
        }
    }

    pub fn real_forward_into(
        &self,
        real_in: &[f64],
        scratch: &mut [Complex],
        out_bins: &mut [Complex],
    ) {
        let bins = self.spectrum_bins();
        if scratch.len() != self.size || out_bins.len() < bins {
            return;
        }

        let copy_len = real_in.len().min(self.size);
        for (dst, &src) in scratch.iter_mut().take(copy_len).zip(real_in.iter()) {
            *dst = Complex::new(if src.is_finite() { src } else { 0.0 }, 0.0);
        }
        for dst in scratch.iter_mut().skip(copy_len) {
            *dst = Complex::ZERO;
        }

        self.forward_in_place(scratch);
        out_bins[..bins].copy_from_slice(&scratch[..bins]);
    }

    pub fn real_inverse_from(
        &self,
        in_bins: &[Complex],
        scratch: &mut [Complex],
        real_out: &mut [f64],
    ) {
        let bins = self.spectrum_bins();
        if scratch.len() != self.size || in_bins.len() < bins || real_out.len() < self.size {
            return;
        }

        let half = self.size / 2;
        scratch[0] = Complex::new(in_bins[0].re, 0.0);
        scratch[half] = Complex::new(in_bins[half].re, 0.0);
        for k in 1..half {
            let v = in_bins[k];
            scratch[k] = v;
            scratch[self.size - k] = v.conj();
        }

        self.inverse_in_place(scratch);
        for (dst, src) in real_out.iter_mut().take(self.size).zip(scratch.iter()) {
            *dst = src.re;
        }
    }

    fn transform_in_place(&self, buf: &mut [Complex], twiddles: &[Complex]) {
        for (i, &rev) in self.bit_rev.iter().enumerate() {
            if i < rev {
                buf.swap(i, rev);
            }
        }

        let mut len = 2usize;
        while len <= self.size {
            let half = len / 2;
            let step = self.size / len;
            let mut start = 0usize;
            while start < self.size {
                for j in 0..half {
                    let w = twiddles[j * step];
                    let u = buf[start + j];
                    let v = buf[start + j + half] * w;
                    buf[start + j] = u + v;
                    buf[start + j + half] = u - v;
                }
                start += len;
            }
            len <<= 1;
        }
    }
}
