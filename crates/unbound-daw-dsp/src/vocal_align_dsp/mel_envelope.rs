use std::f64::consts::PI;

use crate::smoother::flush_denormal;

pub const DEFAULT_MEL_BANDS: usize = 16;
pub const MIN_MEL_HZ: f64 = 80.0;
pub const MAX_MEL_HZ: f64 = 8000.0;
pub const HF_TRANSIENT_CUTOFF_HZ: f64 = 2500.0;

#[derive(Debug, Clone, Copy, PartialEq)]
struct BandpassBiquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BandpassBiquad {
    fn design(sample_rate: f64, center_hz: f64, q: f64) -> Self {
        let nyquist = (sample_rate * 0.48).max(MIN_MEL_HZ + 10.0);
        let fc = center_hz.clamp(20.0, nyquist);
        let safe_q = q.clamp(0.5, 16.0);
        let omega = 2.0 * PI * fc / sample_rate.max(1.0);
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * safe_q);
        let a0 = 1.0 + alpha;
        let inv_a0 = if a0.abs() > 1e-12 { 1.0 / a0 } else { 1.0 };
        Self {
            b0: alpha * inv_a0,
            b1: 0.0,
            b2: -alpha * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn process_forward_backward(&self, input: &[f32], forward: &mut [f64], output: &mut [f64]) {
        let n = input.len().min(forward.len()).min(output.len());
        if n == 0 {
            return;
        }
        let mut z1 = 0.0_f64;
        let mut z2 = 0.0_f64;
        for i in 0..n {
            let x = sanitize_sample_f64(input[i]);
            let y = flush_denormal(self.b0 * x + z1);
            z1 = flush_denormal(self.b1 * x - self.a1 * y + z2);
            z2 = flush_denormal(self.b2 * x - self.a2 * y);
            forward[i] = y;
        }
        z1 = 0.0;
        z2 = 0.0;
        for i in (0..n).rev() {
            let x = forward[i];
            let y = flush_denormal(self.b0 * x + z1);
            z1 = flush_denormal(self.b1 * x - self.a1 * y + z2);
            z2 = flush_denormal(self.b2 * x - self.a2 * y);
            output[i] = y;
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MelEnvelopeFeatures {
    pub num_hops: usize,
    pub mel_bands: usize,
    pub feature_dim: usize,
    pub features: Vec<f32>,
    pub frame_rms: Vec<f32>,
    pub hf_energy: Vec<f32>,
    pub hf_flux: Vec<f32>,
    pub active_flags: Vec<bool>,
}

impl MelEnvelopeFeatures {
    pub fn frame_slice(&self, hop: usize) -> &[f32] {
        let start = hop.saturating_mul(self.feature_dim);
        let end = start
            .saturating_add(self.feature_dim)
            .min(self.features.len());
        if start <= end && end <= self.features.len() {
            &self.features[start..end]
        } else {
            &[]
        }
    }
}

#[derive(Debug, Clone)]
pub struct MelBandpassEnvelopeExtractor {
    sample_rate: u32,
    mel_bands: usize,
    hop_frames: usize,
    filters: Vec<BandpassBiquad>,
    center_freqs_hz: Vec<f64>,
    forward_scratch: Vec<f64>,
    filtered_scratch: Vec<f64>,
    band_env_scratch: Vec<f32>,
}

impl MelBandpassEnvelopeExtractor {
    pub fn new(sample_rate: u32, mel_bands: usize, hop_frames: usize) -> Self {
        let sr = sample_rate.max(8000);
        let bands = mel_bands.clamp(4, 64);
        let hop = hop_frames.max(16);
        let max_hz = (sr as f64 * 0.45).clamp(MIN_MEL_HZ + 100.0, MAX_MEL_HZ);
        let mel_min = hz_to_mel(MIN_MEL_HZ);
        let mel_max = hz_to_mel(max_hz);

        let mut edges_hz = Vec::with_capacity(bands + 2);
        for i in 0..=(bands + 1) {
            let frac = i as f64 / (bands + 1) as f64;
            let mel = mel_min + frac * (mel_max - mel_min);
            edges_hz.push(mel_to_hz(mel));
        }

        let mut filters = Vec::with_capacity(bands);
        let mut center_freqs_hz = Vec::with_capacity(bands);
        for b in 0..bands {
            let low = edges_hz[b];
            let center = edges_hz[b + 1];
            let high = edges_hz[b + 2];
            let bw = (high - low).max(20.0);
            let q = (center / bw).clamp(0.8, 12.0);
            filters.push(BandpassBiquad::design(sr as f64, center, q));
            center_freqs_hz.push(center);
        }

        Self {
            sample_rate: sr,
            mel_bands: bands,
            hop_frames: hop,
            filters,
            center_freqs_hz,
            forward_scratch: Vec::new(),
            filtered_scratch: Vec::new(),
            band_env_scratch: Vec::new(),
        }
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn mel_bands(&self) -> usize {
        self.mel_bands
    }

    pub fn hop_frames(&self) -> usize {
        self.hop_frames
    }

    pub fn center_freqs_hz(&self) -> &[f64] {
        &self.center_freqs_hz
    }

    pub fn extract(&mut self, mono: &[f32]) -> MelEnvelopeFeatures {
        let num_samples = mono.len();
        let num_hops = if num_samples == 0 {
            0
        } else {
            num_samples.div_ceil(self.hop_frames)
        };
        let feature_dim = self.mel_bands * 2;
        if num_hops == 0 {
            return MelEnvelopeFeatures {
                num_hops: 0,
                mel_bands: self.mel_bands,
                feature_dim,
                features: Vec::new(),
                frame_rms: Vec::new(),
                hf_energy: Vec::new(),
                hf_flux: Vec::new(),
                active_flags: Vec::new(),
            };
        }

        if self.forward_scratch.len() < num_samples {
            self.forward_scratch.resize(num_samples, 0.0);
        }
        if self.filtered_scratch.len() < num_samples {
            self.filtered_scratch.resize(num_samples, 0.0);
        }
        let total_band_cells = num_hops * self.mel_bands;
        if self.band_env_scratch.len() < total_band_cells {
            self.band_env_scratch.resize(total_band_cells, 0.0);
        }
        for v in &mut self.band_env_scratch[..total_band_cells] {
            *v = 0.0;
        }

        let win_half = self.hop_frames;
        let mut frame_rms = vec![0.0_f32; num_hops];
        let mut active_flags = vec![false; num_hops];
        for h in 0..num_hops {
            let center = h * self.hop_frames;
            let start = center.saturating_sub(win_half);
            let end = (center + win_half).min(num_samples);
            let count = end.saturating_sub(start).max(1);
            let mut sum_sq = 0.0_f64;
            for &s in &mono[start..end] {
                let v = sanitize_sample_f64(s);
                sum_sq += v * v;
            }
            let rms = (sum_sq / count as f64).sqrt() as f32;
            frame_rms[h] = rms;
            active_flags[h] = rms > 1e-4;
        }

        let mut hf_energy = vec![0.0_f32; num_hops];
        let mut hf_flux = vec![0.0_f32; num_hops];

        for b in 0..self.mel_bands {
            self.filters[b].process_forward_backward(
                mono,
                &mut self.forward_scratch[..num_samples],
                &mut self.filtered_scratch[..num_samples],
            );
            let is_hf = self.center_freqs_hz[b] >= HF_TRANSIENT_CUTOFF_HZ;
            let mut prev_env = 0.0_f32;
            for h in 0..num_hops {
                let center = h * self.hop_frames;
                let start = center.saturating_sub(win_half);
                let end = (center + win_half).min(num_samples);
                let count = end.saturating_sub(start).max(1);
                let mut sum_sq = 0.0_f64;
                for &v in &self.filtered_scratch[start..end] {
                    let av = v.abs();
                    sum_sq += av * av;
                }
                let env = (sum_sq / count as f64).sqrt() as f32;
                self.band_env_scratch[h * self.mel_bands + b] = env;
                if is_hf {
                    hf_energy[h] += env * env;
                    let diff = (env - prev_env).max(0.0);
                    hf_flux[h] += diff;
                }
                prev_env = env;
            }
        }

        let mut features = vec![0.0_f32; num_hops * feature_dim];
        for (h, &is_active) in active_flags.iter().enumerate().take(num_hops) {
            let feat_base = h * feature_dim;
            let env_base = h * self.mel_bands;
            let prev_env_base = h.saturating_sub(1) * self.mel_bands;
            let mut norm_sq = 0.0_f64;
            for b in 0..self.mel_bands {
                let env = self.band_env_scratch[env_base + b];
                let prev = if h == 0 {
                    0.0
                } else {
                    self.band_env_scratch[prev_env_base + b]
                };
                let flux = (env - prev).max(0.0);
                let compressed_env = (1.0 + 20.0 * env).ln();
                let compressed_flux = (1.0 + 40.0 * flux).ln();
                features[feat_base + b] = compressed_env;
                features[feat_base + self.mel_bands + b] = compressed_flux;
                norm_sq += (compressed_env as f64) * (compressed_env as f64)
                    + (compressed_flux as f64) * (compressed_flux as f64);
            }
            if is_active && norm_sq > 1e-12 {
                let inv_norm = (1.0 / (norm_sq.sqrt() + 1e-9)) as f32;
                for v in &mut features[feat_base..feat_base + feature_dim] {
                    *v *= inv_norm;
                }
            } else {
                for v in &mut features[feat_base..feat_base + feature_dim] {
                    *v = 0.0;
                }
            }
        }

        MelEnvelopeFeatures {
            num_hops,
            mel_bands: self.mel_bands,
            feature_dim,
            features,
            frame_rms,
            hf_energy,
            hf_flux,
            active_flags,
        }
    }
}

#[inline]
fn hz_to_mel(hz: f64) -> f64 {
    2595.0 * (1.0 + hz / 700.0).log10()
}

#[inline]
fn mel_to_hz(mel: f64) -> f64 {
    700.0 * (10.0_f64.powf(mel / 2595.0) - 1.0)
}

#[inline]
fn sanitize_sample_f64(sample: f32) -> f64 {
    if sample.is_finite() {
        flush_denormal(sample as f64)
    } else {
        0.0
    }
}
