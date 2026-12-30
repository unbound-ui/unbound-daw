use std::f64::consts::PI;

use crate::smoother::flush_denormal;

pub const FFT_SIZE: usize = 512;
pub const HOP_SIZE: usize = 128;
pub const SPECTRUM_BINS: usize = FFT_SIZE / 2 + 1;
pub const OLA_NORM_FACTOR: f64 = 1.5;

#[derive(Debug, Clone)]
pub struct FftPlan {
    size: usize,
    bit_rev: Vec<usize>,
    twiddle_re: Vec<f64>,
    twiddle_im: Vec<f64>,
    hann_window: Vec<f64>,
}

impl FftPlan {
    pub fn new(size: usize) -> Self {
        let valid_size = if size.is_power_of_two() && size >= 8 {
            size
        } else {
            FFT_SIZE
        };
        let log2_n = valid_size.trailing_zeros();
        let mut bit_rev = vec![0usize; valid_size];
        for (i, slot) in bit_rev.iter_mut().enumerate() {
            let mut x = i;
            let mut r = 0usize;
            for _ in 0..log2_n {
                r = (r << 1) | (x & 1);
                x >>= 1;
            }
            *slot = r;
        }

        let half = valid_size / 2;
        let mut twiddle_re = vec![0.0_f64; half];
        let mut twiddle_im = vec![0.0_f64; half];
        let inv_n = 1.0 / (valid_size as f64);
        for k in 0..half {
            let angle = -2.0 * PI * (k as f64) * inv_n;
            twiddle_re[k] = angle.cos();
            twiddle_im[k] = angle.sin();
        }

        let mut hann_window = vec![0.0_f64; valid_size];
        for (i, slot) in hann_window.iter_mut().enumerate() {
            *slot = 0.5 * (1.0 - (2.0 * PI * (i as f64) * inv_n).cos());
        }

        Self {
            size: valid_size,
            bit_rev,
            twiddle_re,
            twiddle_im,
            hann_window,
        }
    }

    pub const fn size(&self) -> usize {
        self.size
    }

    pub fn hann_window(&self) -> &[f64] {
        &self.hann_window
    }

    pub fn forward(&self, re: &mut [f64], im: &mut [f64]) {
        self.transform_in_place(re, im, false);
    }

    pub fn inverse(&self, re: &mut [f64], im: &mut [f64]) {
        self.transform_in_place(re, im, true);
        let inv_n = 1.0 / (self.size as f64);
        for i in 0..self.size {
            re[i] = flush_denormal(re[i] * inv_n);
            im[i] = flush_denormal(im[i] * inv_n);
        }
    }

    fn transform_in_place(&self, re: &mut [f64], im: &mut [f64], inverse: bool) {
        let n = self.size;
        if re.len() < n || im.len() < n {
            return;
        }
        for (i, &j) in self.bit_rev.iter().enumerate().take(n) {
            if i < j {
                re.swap(i, j);
                im.swap(i, j);
            }
        }

        let sign = if inverse { -1.0 } else { 1.0 };
        let mut len = 2usize;
        while len <= n {
            let half = len / 2;
            let step = n / len;
            let mut start = 0usize;
            while start < n {
                let mut k = 0usize;
                let mut tw_idx = 0usize;
                while k < half {
                    let wr = self.twiddle_re[tw_idx];
                    let wi = sign * self.twiddle_im[tw_idx];
                    let idx_even = start + k;
                    let idx_odd = idx_even + half;
                    let tr = wr * re[idx_odd] - wi * im[idx_odd];
                    let ti = wr * im[idx_odd] + wi * re[idx_odd];
                    let ur = re[idx_even];
                    let ui = im[idx_even];
                    re[idx_even] = flush_denormal(ur + tr);
                    im[idx_even] = flush_denormal(ui + ti);
                    re[idx_odd] = flush_denormal(ur - tr);
                    im[idx_odd] = flush_denormal(ui - ti);
                    k += 1;
                    tw_idx += step;
                }
                start += len;
            }
            len <<= 1;
        }
    }
}

#[inline]
pub fn wrap_phase(mut phase: f64) -> f64 {
    if !phase.is_finite() {
        return 0.0;
    }
    let two_pi = 2.0 * PI;
    phase = (phase + PI).rem_euclid(two_pi) - PI;
    flush_denormal(phase)
}
