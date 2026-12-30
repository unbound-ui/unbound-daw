use std::f64::consts::TAU;
use std::ops::{Add, Mul, Sub};

pub const CONVOLVER_BLOCK_FRAMES: usize = 128;
pub const CONVOLVER_FFT_SIZE: usize = 256;
pub const HALF_SPECTRUM_BINS: usize = CONVOLVER_FFT_SIZE / 2 + 1;
const FFT_LOG2_N: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Complex64 {
    pub re: f64,
    pub im: f64,
}

impl Complex64 {
    pub const ZERO: Self = Self { re: 0.0, im: 0.0 };

    #[inline]
    pub const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    #[inline]
    pub fn conj(self) -> Self {
        Self {
            re: self.re,
            im: -self.im,
        }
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
pub struct Fft256Plan {
    bit_rev: [usize; CONVOLVER_FFT_SIZE],
    twiddles_fwd: [Complex64; CONVOLVER_FFT_SIZE / 2],
    twiddles_inv: [Complex64; CONVOLVER_FFT_SIZE / 2],
}

impl Default for Fft256Plan {
    fn default() -> Self {
        Self::new()
    }
}

impl Fft256Plan {
    pub fn new() -> Self {
        let mut bit_rev = [0_usize; CONVOLVER_FFT_SIZE];
        for (i, slot) in bit_rev.iter_mut().enumerate() {
            let mut x = i;
            let mut rev = 0_usize;
            for _ in 0..FFT_LOG2_N {
                rev = (rev << 1) | (x & 1);
                x >>= 1;
            }
            *slot = rev;
        }

        let mut twiddles_fwd = [Complex64::ZERO; CONVOLVER_FFT_SIZE / 2];
        let mut twiddles_inv = [Complex64::ZERO; CONVOLVER_FFT_SIZE / 2];
        for k in 0..(CONVOLVER_FFT_SIZE / 2) {
            let angle = TAU * (k as f64) / (CONVOLVER_FFT_SIZE as f64);
            let (s, c) = angle.sin_cos();
            twiddles_fwd[k] = Complex64::new(c, -s);
            twiddles_inv[k] = Complex64::new(c, s);
        }

        Self {
            bit_rev,
            twiddles_fwd,
            twiddles_inv,
        }
    }

    pub fn forward_real_to_half(
        &self,
        time_in: &[f64; CONVOLVER_FFT_SIZE],
        scratch: &mut [Complex64; CONVOLVER_FFT_SIZE],
        half_out: &mut [Complex64; HALF_SPECTRUM_BINS],
    ) {
        for (i, &rev) in self.bit_rev.iter().enumerate() {
            scratch[rev] = Complex64::new(time_in[i], 0.0);
        }
        self.run_butterflies(scratch, &self.twiddles_fwd);
        half_out.copy_from_slice(&scratch[..HALF_SPECTRUM_BINS]);
    }

    pub fn inverse_half_to_real(
        &self,
        half_in: &[Complex64; HALF_SPECTRUM_BINS],
        scratch: &mut [Complex64; CONVOLVER_FFT_SIZE],
        time_out: &mut [f64; CONVOLVER_FFT_SIZE],
    ) {
        let mut full = [Complex64::ZERO; CONVOLVER_FFT_SIZE];
        full[0] = Complex64::new(half_in[0].re, 0.0);
        full[CONVOLVER_FFT_SIZE / 2] = Complex64::new(half_in[CONVOLVER_FFT_SIZE / 2].re, 0.0);
        for k in 1..(CONVOLVER_FFT_SIZE / 2) {
            full[k] = half_in[k];
            full[CONVOLVER_FFT_SIZE - k] = half_in[k].conj();
        }
        for (i, &rev) in self.bit_rev.iter().enumerate() {
            scratch[rev] = full[i];
        }
        self.run_butterflies(scratch, &self.twiddles_inv);
        let inv_n = 1.0 / (CONVOLVER_FFT_SIZE as f64);
        for (dst, src) in time_out.iter_mut().zip(scratch.iter()) {
            *dst = src.re * inv_n;
        }
    }

    fn run_butterflies(
        &self,
        data: &mut [Complex64; CONVOLVER_FFT_SIZE],
        twiddles: &[Complex64; CONVOLVER_FFT_SIZE / 2],
    ) {
        let mut half_size = 1_usize;
        while half_size < CONVOLVER_FFT_SIZE {
            let step = half_size << 1;
            let twiddle_stride = CONVOLVER_FFT_SIZE / step;
            let mut base = 0_usize;
            while base < CONVOLVER_FFT_SIZE {
                for j in 0..half_size {
                    let w = twiddles[j * twiddle_stride];
                    let u = data[base + j];
                    let t = data[base + j + half_size] * w;
                    data[base + j] = u + t;
                    data[base + j + half_size] = u - t;
                }
                base += step;
            }
            half_size = step;
        }
    }
}
