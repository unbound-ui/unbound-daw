use crate::drum_slicer_dsp::types::{DEFAULT_FFT_SIZE, MAX_FFT_SIZE, MIN_FFT_SIZE, sanitize_f32};
use std::f64::consts::PI;

pub fn normalize_fft_size(requested: usize) -> usize {
    let clamped = if requested == 0 {
        DEFAULT_FFT_SIZE
    } else {
        requested.clamp(MIN_FFT_SIZE, MAX_FFT_SIZE)
    };
    let mut size = MIN_FFT_SIZE;
    while size < clamped && (size << 1) <= MAX_FFT_SIZE {
        size <<= 1;
    }
    size
}

pub fn build_periodic_hann_window(size: usize) -> Vec<f32> {
    let mut window = vec![0.0_f32; size];
    if size == 0 {
        return window;
    }
    let denom = size as f64;
    for (i, slot) in window.iter_mut().enumerate() {
        let phase = 2.0 * PI * (i as f64) / denom;
        *slot = (0.5 * (1.0 - phase.cos())) as f32;
    }
    window
}

pub fn fill_periodic_hann_window(buf: &mut [f32], len: usize) {
    let count = len.min(buf.len());
    if count == 0 {
        return;
    }
    let denom = count as f64;
    for (i, slot) in buf.iter_mut().take(count).enumerate() {
        let phase = 2.0 * PI * (i as f64) / denom;
        *slot = (0.5 * (1.0 - phase.cos())) as f32;
    }
}

pub fn build_twiddle_tables(fft_size: usize) -> (Vec<f32>, Vec<f32>) {
    let half = fft_size / 2;
    let mut cos_table = vec![0.0_f32; half];
    let mut sin_table = vec![0.0_f32; half];
    let denom = fft_size as f64;
    for k in 0..half {
        let angle = -2.0 * PI * (k as f64) / denom;
        cos_table[k] = angle.cos() as f32;
        sin_table[k] = angle.sin() as f32;
    }
    (cos_table, sin_table)
}

#[inline]
fn bit_reverse(mut x: usize, bits: u32) -> usize {
    let mut out = 0_usize;
    for _ in 0..bits {
        out = (out << 1) | (x & 1);
        x >>= 1;
    }
    out
}

pub fn fft_radix2_magnitudes(
    real: &mut [f32],
    imag: &mut [f32],
    magnitudes: &mut [f32],
    twiddle_cos: &[f32],
    twiddle_sin: &[f32],
    fft_size: usize,
) {
    let n = fft_size.min(real.len()).min(imag.len());
    if n < 2 || !n.is_power_of_two() {
        return;
    }
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = bit_reverse(i, bits);
        if j > i {
            real.swap(i, j);
            imag.swap(i, j);
        }
    }

    let mut len = 2_usize;
    while len <= n {
        let half = len >> 1;
        let step = n / len;
        let mut start = 0_usize;
        while start < n {
            for k in 0..half {
                let tw_idx = k * step;
                let wr = twiddle_cos.get(tw_idx).copied().unwrap_or(1.0);
                let wi = twiddle_sin.get(tw_idx).copied().unwrap_or(0.0);
                let even = start + k;
                let odd = even + half;
                let or = real[odd];
                let oi = imag[odd];
                let tr = wr * or - wi * oi;
                let ti = wr * oi + wi * or;
                let er = real[even];
                let ei = imag[even];
                real[even] = sanitize_f32(er + tr);
                imag[even] = sanitize_f32(ei + ti);
                real[odd] = sanitize_f32(er - tr);
                imag[odd] = sanitize_f32(ei - ti);
            }
            start += len;
        }
        len <<= 1;
    }

    let bins = (n / 2 + 1).min(magnitudes.len());
    for k in 0..bins {
        let r = f64::from(real[k]);
        let im = f64::from(imag[k]);
        magnitudes[k] = sanitize_f32((r * r + im * im).sqrt() as f32);
    }
}
