use std::f64::consts::PI;

use super::telemetry::{FORMANT_ENVELOPE_BINS, sanitize_f32, sanitize_f64};

pub(crate) const CEPSTRUM_FFT_SIZE: usize = 1024;
pub(crate) const CEPSTRUM_HALF_BINS: usize = CEPSTRUM_FFT_SIZE / 2 + 1;
pub(crate) const CEPSTRUM_HOP_SIZE: usize = 256;
pub(crate) const CEPSTRUM_LIFTER_ORDER: usize = 32;
pub(crate) const FORMANT_GAIN_MIN: f64 = 0.125;
pub(crate) const FORMANT_GAIN_MAX: f64 = 8.0;
const CEPSTRUM_EPSILON: f64 = 1e-6;
const OLA_WINDOW_NORM: f64 = 1.5;

#[derive(Debug, Clone)]
pub(crate) struct Radix2Fft1024 {
    bit_rev: Vec<usize>,
    twiddle_cos: Vec<f64>,
    twiddle_sin: Vec<f64>,
    hann: Vec<f64>,
}

impl Radix2Fft1024 {
    pub(crate) fn new() -> Self {
        let n = CEPSTRUM_FFT_SIZE;
        let bits = n.trailing_zeros() as usize;
        let mut bit_rev = vec![0usize; n];
        for (i, slot) in bit_rev.iter_mut().enumerate() {
            let mut x = i;
            let mut rev = 0usize;
            for _ in 0..bits {
                rev = (rev << 1) | (x & 1);
                x >>= 1;
            }
            *slot = rev;
        }
        let half = n / 2;
        let mut twiddle_cos = vec![0.0_f64; half];
        let mut twiddle_sin = vec![0.0_f64; half];
        for k in 0..half {
            let angle = -2.0 * PI * (k as f64) / (n as f64);
            twiddle_cos[k] = angle.cos();
            twiddle_sin[k] = angle.sin();
        }
        let mut hann = vec![0.0_f64; n];
        for (i, w) in hann.iter_mut().enumerate() {
            *w = 0.5 * (1.0 - (2.0 * PI * (i as f64) / (n as f64)).cos());
        }
        Self {
            bit_rev,
            twiddle_cos,
            twiddle_sin,
            hann,
        }
    }

    pub(crate) fn hann_window(&self) -> &[f64] {
        &self.hann
    }

    pub(crate) fn forward(&self, re: &mut [f64], im: &mut [f64]) {
        self.transform_internal(re, im, false);
    }

    pub(crate) fn inverse(&self, re: &mut [f64], im: &mut [f64]) {
        self.transform_internal(re, im, true);
        let inv_n = 1.0 / (CEPSTRUM_FFT_SIZE as f64);
        for i in 0..CEPSTRUM_FFT_SIZE {
            re[i] = sanitize_f64(re[i] * inv_n);
            im[i] = sanitize_f64(im[i] * inv_n);
        }
    }

    fn transform_internal(&self, re: &mut [f64], im: &mut [f64], inverse: bool) {
        let n = CEPSTRUM_FFT_SIZE;
        if re.len() < n || im.len() < n {
            return;
        }
        for (i, &j) in self.bit_rev.iter().enumerate().take(n) {
            if i < j {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let mut len = 2usize;
        while len <= n {
            let half = len >> 1;
            let step = n / len;
            let mut start = 0usize;
            while start < n {
                for j in 0..half {
                    let tw_idx = j * step;
                    let wr = self.twiddle_cos[tw_idx];
                    let wi = if inverse {
                        -self.twiddle_sin[tw_idx]
                    } else {
                        self.twiddle_sin[tw_idx]
                    };
                    let idx_a = start + j;
                    let idx_b = idx_a + half;
                    let br = re[idx_b];
                    let bi = im[idx_b];
                    let tr = wr * br - wi * bi;
                    let ti = wr * bi + wi * br;
                    let ar = re[idx_a];
                    let ai = im[idx_a];
                    re[idx_a] = ar + tr;
                    im[idx_a] = ai + ti;
                    re[idx_b] = ar - tr;
                    im[idx_b] = ai - ti;
                }
                start += len;
            }
            len <<= 1;
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct CepstralScratch {
    pub(crate) spec_re: Vec<f64>,
    pub(crate) spec_im: Vec<f64>,
    pub(crate) cep_re: Vec<f64>,
    pub(crate) cep_im: Vec<f64>,
    pub(crate) dry_log_env: Vec<f64>,
    pub(crate) wet_log_env: Vec<f64>,
    pub(crate) dry_lin_env: Vec<f64>,
}

impl CepstralScratch {
    pub(crate) fn new() -> Self {
        Self {
            spec_re: vec![0.0_f64; CEPSTRUM_FFT_SIZE],
            spec_im: vec![0.0_f64; CEPSTRUM_FFT_SIZE],
            cep_re: vec![0.0_f64; CEPSTRUM_FFT_SIZE],
            cep_im: vec![0.0_f64; CEPSTRUM_FFT_SIZE],
            dry_log_env: vec![0.0_f64; CEPSTRUM_HALF_BINS],
            wet_log_env: vec![0.0_f64; CEPSTRUM_HALF_BINS],
            dry_lin_env: vec![0.0_f64; CEPSTRUM_HALF_BINS],
        }
    }

    pub(crate) fn reset(&mut self) {
        self.spec_re.fill(0.0);
        self.spec_im.fill(0.0);
        self.cep_re.fill(0.0);
        self.cep_im.fill(0.0);
        self.dry_log_env.fill(0.0);
        self.wet_log_env.fill(0.0);
        self.dry_lin_env.fill(0.0);
    }

    pub(crate) fn extract_log_envelope_from_spectrum(
        &mut self,
        fft: &Radix2Fft1024,
        out_is_dry: bool,
    ) {
        let n = CEPSTRUM_FFT_SIZE;
        for k in 0..n {
            let mag =
                (self.spec_re[k] * self.spec_re[k] + self.spec_im[k] * self.spec_im[k]).sqrt();
            self.cep_re[k] = (mag + CEPSTRUM_EPSILON).ln();
            self.cep_im[k] = 0.0;
        }
        fft.inverse(&mut self.cep_re, &mut self.cep_im);
        for q in 0..n {
            let dist = q.min(n - q);
            if dist > CEPSTRUM_LIFTER_ORDER {
                self.cep_re[q] = 0.0;
            } else if dist == CEPSTRUM_LIFTER_ORDER {
                self.cep_re[q] *= 0.5;
            }
            self.cep_im[q] = 0.0;
        }
        fft.forward(&mut self.cep_re, &mut self.cep_im);
        if out_is_dry {
            for k in 0..CEPSTRUM_HALF_BINS {
                let log_v = self.cep_re[k].clamp(-18.0, 12.0);
                self.dry_log_env[k] = log_v;
                self.dry_lin_env[k] = sanitize_f64(log_v.exp());
            }
        } else {
            for k in 0..CEPSTRUM_HALF_BINS {
                self.wet_log_env[k] = self.cep_re[k].clamp(-18.0, 12.0);
            }
        }
    }

    pub(crate) fn analyze_dry_frame(
        &mut self,
        fft: &Radix2Fft1024,
        ring: &[f64],
        write_pos: usize,
        mask: usize,
    ) {
        let hann = fft.hann_window();
        let start = write_pos.wrapping_sub(CEPSTRUM_FFT_SIZE);
        for i in 0..CEPSTRUM_FFT_SIZE {
            let idx = start.wrapping_add(i) & mask;
            self.spec_re[i] = sanitize_f64(ring[idx] * hann[i]);
            self.spec_im[i] = 0.0;
        }
        fft.forward(&mut self.spec_re, &mut self.spec_im);
        self.extract_log_envelope_from_spectrum(fft, true);
    }

    pub(crate) fn build_telemetry_envelope(
        &self,
        sample_rate_hz: f64,
        out: &mut [f32; FORMANT_ENVELOPE_BINS],
    ) {
        let sr = sample_rate_hz.max(8000.0);
        let min_hz = 80.0_f64;
        let max_hz = (sr * 0.45).min(8000.0).max(min_hz * 2.0);
        let log_min = min_hz.ln();
        let log_max = max_hz.ln();
        let bin_hz = sr / (CEPSTRUM_FFT_SIZE as f64);
        let max_bin = (CEPSTRUM_HALF_BINS - 1) as f64;
        for (i, slot) in out.iter_mut().enumerate() {
            let frac = (i as f64) / ((FORMANT_ENVELOPE_BINS - 1) as f64);
            let freq = (log_min + frac * (log_max - log_min)).exp();
            let pos = (freq / bin_hz).clamp(0.0, max_bin);
            let idx0 = pos.floor() as usize;
            let idx1 = (idx0 + 1).min(CEPSTRUM_HALF_BINS - 1);
            let t = pos - (idx0 as f64);
            let v0 = self.dry_lin_env[idx0];
            let v1 = self.dry_lin_env[idx1];
            let env_val = v0 + (v1 - v0) * t;
            *slot = sanitize_f32(env_val.max(0.0) as f32);
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct CepstralFormantShaper {
    in_ring: Vec<f64>,
    ola_ring: Vec<f64>,
    in_write: usize,
    ola_pos: usize,
    mask: usize,
}

impl CepstralFormantShaper {
    pub(crate) fn new() -> Self {
        let size = CEPSTRUM_FFT_SIZE * 2;
        Self {
            in_ring: vec![0.0_f64; size],
            ola_ring: vec![0.0_f64; size],
            in_write: 0,
            ola_pos: 0,
            mask: size - 1,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.in_ring.fill(0.0);
        self.ola_ring.fill(0.0);
        self.in_write = 0;
        self.ola_pos = 0;
    }

    #[inline]
    pub(crate) fn push_sample(&mut self, sample: f64) {
        self.in_ring[self.in_write & self.mask] = sanitize_f64(sample);
        self.in_write = self.in_write.wrapping_add(1);
    }

    #[inline]
    pub(crate) fn pop_sample(&mut self) -> f64 {
        let idx = self.ola_pos & self.mask;
        let out = sanitize_f64(self.ola_ring[idx]);
        self.ola_ring[idx] = 0.0;
        self.ola_pos = self.ola_pos.wrapping_add(1);
        out
    }

    pub(crate) fn process_hop(
        &mut self,
        fft: &Radix2Fft1024,
        scratch: &mut CepstralScratch,
        effective_formant_ratio: f64,
        apply_shaping: bool,
    ) {
        let hann = fft.hann_window();
        let start = self.in_write.wrapping_sub(CEPSTRUM_FFT_SIZE);
        for i in 0..CEPSTRUM_FFT_SIZE {
            let idx = start.wrapping_add(i) & self.mask;
            scratch.spec_re[i] = sanitize_f64(self.in_ring[idx] * hann[i]);
            scratch.spec_im[i] = 0.0;
        }
        fft.forward(&mut scratch.spec_re, &mut scratch.spec_im);
        if apply_shaping {
            scratch.extract_log_envelope_from_spectrum(fft, false);
            let gamma = effective_formant_ratio.clamp(0.25, 4.0);
            let inv_gamma = 1.0 / gamma;
            let max_bin = (CEPSTRUM_HALF_BINS - 1) as f64;
            for k in 0..CEPSTRUM_HALF_BINS {
                let src_pos = ((k as f64) * inv_gamma).clamp(0.0, max_bin);
                let idx0 = src_pos.floor() as usize;
                let idx1 = (idx0 + 1).min(CEPSTRUM_HALF_BINS - 1);
                let frac = src_pos - (idx0 as f64);
                let target_log = scratch.dry_log_env[idx0]
                    + (scratch.dry_log_env[idx1] - scratch.dry_log_env[idx0]) * frac;
                let wet_env = scratch.wet_log_env[k].exp();
                let target_env = target_log.exp();
                let gain = (target_env / (wet_env + CEPSTRUM_EPSILON))
                    .clamp(FORMANT_GAIN_MIN, FORMANT_GAIN_MAX);
                scratch.spec_re[k] *= gain;
                scratch.spec_im[k] *= gain;
                if k > 0 && k < CEPSTRUM_FFT_SIZE / 2 {
                    let mirror = CEPSTRUM_FFT_SIZE - k;
                    scratch.spec_re[mirror] *= gain;
                    scratch.spec_im[mirror] *= gain;
                }
            }
        }
        fft.inverse(&mut scratch.spec_re, &mut scratch.spec_im);
        let inv_norm = 1.0 / OLA_WINDOW_NORM;
        for i in 0..CEPSTRUM_FFT_SIZE {
            let out_idx = self.ola_pos.wrapping_add(i) & self.mask;
            let val = sanitize_f64(scratch.spec_re[i] * hann[i] * inv_norm);
            self.ola_ring[out_idx] = sanitize_f64(self.ola_ring[out_idx] + val);
        }
    }
}
