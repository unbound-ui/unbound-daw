use std::f64::consts::PI;

use super::engine::{InpaintFftSize, InpaintOverlapFactor, InpaintWindowKind};
use crate::smoother::flush_denormal;

pub const MAX_INPAINT_FFT_SIZE: usize = 4096;
pub const MAX_INPAINT_BINS: usize = MAX_INPAINT_FFT_SIZE / 2 + 1;

const BH_A0: f64 = 0.35875;
const BH_A1: f64 = 0.48829;
const BH_A2: f64 = 0.14128;
const BH_A3: f64 = 0.01168;

#[derive(Debug, Clone)]
pub struct Radix2Fft {
    size: usize,
    bit_rev: Vec<usize>,
    cos_table: Vec<f64>,
    sin_table: Vec<f64>,
}

impl Radix2Fft {
    pub fn new(size: usize) -> Option<Self> {
        if !is_valid_fft_size(size) {
            return None;
        }
        let half_max = MAX_INPAINT_FFT_SIZE / 2;
        let mut cos_table = vec![0.0_f64; half_max];
        let mut sin_table = vec![0.0_f64; half_max];
        let max_f = MAX_INPAINT_FFT_SIZE as f64;
        let mut k = 0_usize;
        while k < half_max {
            let angle = -2.0 * PI * (k as f64) / max_f;
            cos_table[k] = angle.cos();
            sin_table[k] = angle.sin();
            k += 1;
        }

        let mut fft = Self {
            size: MAX_INPAINT_FFT_SIZE,
            bit_rev: vec![0_usize; MAX_INPAINT_FFT_SIZE],
            cos_table,
            sin_table,
        };
        fft.configure(size);
        Some(fft)
    }

    pub fn size(&self) -> usize {
        self.size
    }

    pub fn configure(&mut self, size: usize) -> bool {
        if !is_valid_fft_size(size) {
            return false;
        }
        self.size = size;
        let log_n = size.trailing_zeros();
        let mut i = 0_usize;
        while i < size {
            self.bit_rev[i] = i.reverse_bits() >> (usize::BITS - log_n);
            i += 1;
        }
        true
    }

    pub fn forward(&self, re: &mut [f64], im: &mut [f64]) {
        self.transform_in_place(re, im, false);
    }

    pub fn inverse(&self, re: &mut [f64], im: &mut [f64]) {
        self.transform_in_place(re, im, true);
        let n = self.size;
        let inv_n = 1.0 / (n as f64);
        let mut i = 0_usize;
        while i < n {
            re[i] = flush_denormal(re[i] * inv_n);
            im[i] = flush_denormal(im[i] * inv_n);
            i += 1;
        }
    }

    fn transform_in_place(&self, re: &mut [f64], im: &mut [f64], inverse: bool) {
        let n = self.size;
        if re.len() < n || im.len() < n {
            return;
        }

        let mut i = 0_usize;
        while i < n {
            let j = self.bit_rev[i];
            if i < j {
                re.swap(i, j);
                im.swap(i, j);
            }
            i += 1;
        }

        let sign = if inverse { -1.0_f64 } else { 1.0_f64 };
        let mut len = 2_usize;
        while len <= n {
            let half = len / 2;
            let tw_step = MAX_INPAINT_FFT_SIZE / len;
            let mut start = 0_usize;
            while start < n {
                let mut k = 0_usize;
                while k < half {
                    let tw_idx = k * tw_step;
                    let wr = self.cos_table[tw_idx];
                    let wi = sign * self.sin_table[tw_idx];
                    let even = start + k;
                    let odd = even + half;
                    let tr = wr * re[odd] - wi * im[odd];
                    let ti = wr * im[odd] + wi * re[odd];
                    re[odd] = re[even] - tr;
                    im[odd] = im[even] - ti;
                    re[even] += tr;
                    im[even] += ti;
                    k += 1;
                }
                start += len;
            }
            len <<= 1;
        }
    }
}

#[derive(Debug, Clone)]
pub struct StftWindowPair {
    size: usize,
    hop_size: usize,
    analysis: Vec<f64>,
    synthesis: Vec<f64>,
    cola_norm: Vec<f64>,
}

impl StftWindowPair {
    pub fn new(
        fft_size: InpaintFftSize,
        kind: InpaintWindowKind,
        overlap: InpaintOverlapFactor,
    ) -> Self {
        let mut pair = Self {
            size: fft_size.as_usize(),
            hop_size: fft_size.as_usize() / overlap.as_usize(),
            analysis: vec![0.0_f64; MAX_INPAINT_FFT_SIZE],
            synthesis: vec![0.0_f64; MAX_INPAINT_FFT_SIZE],
            cola_norm: vec![0.0_f64; MAX_INPAINT_FFT_SIZE],
        };
        pair.configure(fft_size, kind, overlap);
        pair
    }

    pub fn configure(
        &mut self,
        fft_size: InpaintFftSize,
        kind: InpaintWindowKind,
        overlap: InpaintOverlapFactor,
    ) {
        let n = fft_size.as_usize();
        let o = overlap.as_usize();
        let hop = n / o;
        self.size = n;
        self.hop_size = hop;

        let n_f = n as f64;
        let mut i = 0_usize;
        while i < n {
            let phase = 2.0 * PI * (i as f64) / n_f;
            let w = match kind {
                InpaintWindowKind::RootHann => {
                    let hann = 0.5 * (1.0 - phase.cos());
                    hann.max(0.0).sqrt()
                }
                InpaintWindowKind::BlackmanHarris4 => {
                    let bh = BH_A0 - BH_A1 * phase.cos() + BH_A2 * (2.0 * phase).cos()
                        - BH_A3 * (3.0 * phase).cos();
                    bh.max(0.0)
                }
            };
            self.analysis[i] = w;
            self.synthesis[i] = w;
            i += 1;
        }

        let mut r = 0_usize;
        while r < hop {
            let mut sum = 0.0_f64;
            let mut m = 0_usize;
            while m < o {
                let idx = r + m * hop;
                sum += self.analysis[idx] * self.synthesis[idx];
                m += 1;
            }
            self.cola_norm[r] = if sum > 1e-18 { sum } else { 1.0 };
            r += 1;
        }

        let mut j = 0_usize;
        while j < n {
            let denom = self.cola_norm[j % hop];
            self.synthesis[j] /= denom;
            j += 1;
        }
    }

    pub fn size(&self) -> usize {
        self.size
    }

    pub fn hop_size(&self) -> usize {
        self.hop_size
    }

    pub fn analysis(&self) -> &[f64] {
        &self.analysis[..self.size]
    }

    pub fn synthesis(&self) -> &[f64] {
        &self.synthesis[..self.size]
    }
}

fn is_valid_fft_size(size: usize) -> bool {
    (2..=MAX_INPAINT_FFT_SIZE).contains(&size) && size.is_power_of_two()
}
