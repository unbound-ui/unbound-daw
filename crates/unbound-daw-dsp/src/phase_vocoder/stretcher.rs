use std::f64::consts::{PI, TAU};

use super::PhaseVocoderConfig;
use super::fft::Radix2Fft;

const FLUX_EMA_KEEP: f64 = 0.85;
const FLUX_EMA_UPDATE: f64 = 0.15;
const FLUX_FLOOR_SCALE: f64 = 1e-3;
const UNITY_RATIO_EPSILON: f64 = 1e-12;

#[derive(Debug, Clone)]
pub struct PhaseVocoderStretcher {
    config: PhaseVocoderConfig,
    fft: Radix2Fft,
    analysis_hop: f64,
    cola_gain: f64,
    warmup_frames: u64,
    hann_window: Vec<f64>,
    fft_re_l: Vec<f64>,
    fft_im_l: Vec<f64>,
    fft_re_r: Vec<f64>,
    fft_im_r: Vec<f64>,
    mag_l: Vec<f64>,
    mag_r: Vec<f64>,
    phase_l: Vec<f64>,
    phase_r: Vec<f64>,
    prev_phase_l: Vec<f64>,
    prev_phase_r: Vec<f64>,
    synth_phase_l: Vec<f64>,
    synth_phase_r: Vec<f64>,
    prev_mono_mag: Vec<f64>,
    cur_mono_mag: Vec<f64>,
    peak_bins: Vec<usize>,
    ola_l: Vec<f64>,
    ola_r: Vec<f64>,
    out_ring_l: Vec<f32>,
    out_ring_r: Vec<f32>,
    ring_read: usize,
    ring_write: usize,
    ring_len: usize,
    frame_index: u64,
    has_prev_frame: bool,
    prev_analysis_start: isize,
    flux_ema: f64,
    cooldown_remaining: usize,
    transient_count: u64,
}

impl PhaseVocoderStretcher {
    pub fn new(sample_rate_hz: u32, stretch_ratio: f64) -> Self {
        Self::with_config(PhaseVocoderConfig::new(sample_rate_hz, stretch_ratio))
    }

    pub fn with_config(config: PhaseVocoderConfig) -> Self {
        let normalized = config.normalized();
        let n = normalized.fft_size;
        let hop_s = normalized.synthesis_hop;
        let bins = n / 2 + 1;
        let analysis_hop = (hop_s as f64) / normalized.stretch_ratio;

        let mut hann_window = Vec::with_capacity(n);
        let mut window_sq_sum = 0.0_f64;
        for idx in 0..n {
            let phase = TAU * (idx as f64) / (n as f64);
            let w = 0.5 * (1.0 - phase.cos());
            hann_window.push(w);
            window_sq_sum += w * w;
        }
        let cola_gain = if window_sq_sum > 0.0 {
            (hop_s as f64) / window_sq_sum
        } else {
            1.0
        };
        let warmup_frames = (n / hop_s).saturating_sub(1) as u64;

        Self {
            config: normalized,
            fft: Radix2Fft::new(n),
            analysis_hop,
            cola_gain,
            warmup_frames,
            hann_window,
            fft_re_l: vec![0.0; n],
            fft_im_l: vec![0.0; n],
            fft_re_r: vec![0.0; n],
            fft_im_r: vec![0.0; n],
            mag_l: vec![0.0; bins],
            mag_r: vec![0.0; bins],
            phase_l: vec![0.0; bins],
            phase_r: vec![0.0; bins],
            prev_phase_l: vec![0.0; bins],
            prev_phase_r: vec![0.0; bins],
            synth_phase_l: vec![0.0; bins],
            synth_phase_r: vec![0.0; bins],
            prev_mono_mag: vec![0.0; bins],
            cur_mono_mag: vec![0.0; bins],
            peak_bins: vec![0; bins],
            ola_l: vec![0.0; n],
            ola_r: vec![0.0; n],
            out_ring_l: vec![0.0; n],
            out_ring_r: vec![0.0; n],
            ring_read: 0,
            ring_write: 0,
            ring_len: 0,
            frame_index: 0,
            has_prev_frame: false,
            prev_analysis_start: 0,
            flux_ema: 0.0,
            cooldown_remaining: 0,
            transient_count: 0,
        }
    }

    pub const fn config(&self) -> PhaseVocoderConfig {
        self.config
    }

    pub const fn detected_transients(&self) -> u64 {
        self.transient_count
    }

    pub fn reset(&mut self) {
        self.fft_re_l.fill(0.0);
        self.fft_im_l.fill(0.0);
        self.fft_re_r.fill(0.0);
        self.fft_im_r.fill(0.0);
        self.mag_l.fill(0.0);
        self.mag_r.fill(0.0);
        self.phase_l.fill(0.0);
        self.phase_r.fill(0.0);
        self.prev_phase_l.fill(0.0);
        self.prev_phase_r.fill(0.0);
        self.synth_phase_l.fill(0.0);
        self.synth_phase_r.fill(0.0);
        self.prev_mono_mag.fill(0.0);
        self.cur_mono_mag.fill(0.0);
        self.peak_bins.fill(0);
        self.ola_l.fill(0.0);
        self.ola_r.fill(0.0);
        self.out_ring_l.fill(0.0);
        self.out_ring_r.fill(0.0);
        self.ring_read = 0;
        self.ring_write = 0;
        self.ring_len = 0;
        self.frame_index = 0;
        self.has_prev_frame = false;
        self.prev_analysis_start = 0;
        self.flux_ema = 0.0;
        self.cooldown_remaining = 0;
        self.transient_count = 0;
    }

    pub fn render_block(
        &mut self,
        src_l: &[f32],
        src_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> usize {
        let len = out_l.len().min(out_r.len());
        if len == 0 {
            return 0;
        }
        let src_len = src_l.len().min(src_r.len());
        if src_len == 0 {
            out_l[..len].fill(0.0);
            out_r[..len].fill(0.0);
            return len;
        }

        let ring_cap = self.out_ring_l.len();
        let mut written = 0usize;
        while written < len {
            while self.ring_len == 0 {
                self.synthesize_next_frame(src_l, src_r, src_len);
            }
            let take = (len - written).min(self.ring_len);
            for _ in 0..take {
                out_l[written] = self.out_ring_l[self.ring_read];
                out_r[written] = self.out_ring_r[self.ring_read];
                self.ring_read += 1;
                if self.ring_read == ring_cap {
                    self.ring_read = 0;
                }
                self.ring_len -= 1;
                written += 1;
            }
        }
        written
    }

    fn synthesize_next_frame(&mut self, src_l: &[f32], src_r: &[f32], src_len: usize) {
        let n = self.config.fft_size;
        let hop_s = self.config.synthesis_hop;
        let bins = n / 2 + 1;
        let half_n = (n / 2) as isize;

        let synth_start =
            (self.frame_index as isize - self.warmup_frames as isize) * (hop_s as isize);
        let synth_center = synth_start + half_n;
        let center_in_hops = (synth_center as f64) / (hop_s as f64);
        let analysis_center = (center_in_hops * self.analysis_hop).round() as isize;
        let analysis_start = analysis_center - half_n;

        for idx in 0..n {
            let (l, r) =
                sample_stereo_clamped(src_l, src_r, src_len, analysis_start + idx as isize);
            let w = self.hann_window[idx];
            self.fft_re_l[idx] = l * w;
            self.fft_im_l[idx] = 0.0;
            self.fft_re_r[idx] = r * w;
            self.fft_im_r[idx] = 0.0;
        }

        self.fft.forward(&mut self.fft_re_l, &mut self.fft_im_l);
        self.fft.forward(&mut self.fft_re_r, &mut self.fft_im_r);

        let mut flux = 0.0_f64;
        for b in 0..bins {
            let ml = self.fft_re_l[b].hypot(self.fft_im_l[b]);
            let mr = self.fft_re_r[b].hypot(self.fft_im_r[b]);
            self.mag_l[b] = ml;
            self.mag_r[b] = mr;
            self.phase_l[b] = self.fft_im_l[b].atan2(self.fft_re_l[b]);
            self.phase_r[b] = self.fft_im_r[b].atan2(self.fft_re_r[b]);
            let mono_mag = 0.5 * (ml + mr);
            self.cur_mono_mag[b] = mono_mag;
            if self.has_prev_frame {
                let diff = mono_mag - self.prev_mono_mag[b];
                if diff > 0.0 {
                    flux += diff;
                }
            }
        }

        let is_transient = self.detect_transient(flux, n);
        let actual_hop_a = if self.has_prev_frame {
            let delta = (analysis_start - self.prev_analysis_start) as f64;
            if delta > 0.0 {
                delta
            } else {
                self.analysis_hop
            }
        } else {
            self.analysis_hop
        };

        let is_unity = (self.config.stretch_ratio - 1.0).abs() < UNITY_RATIO_EPSILON;
        if !self.has_prev_frame || is_transient || is_unity {
            self.synth_phase_l.copy_from_slice(&self.phase_l);
            self.synth_phase_r.copy_from_slice(&self.phase_r);
        } else {
            self.propagate_phases_identity_locked(actual_hop_a, hop_s, n, bins);
        }

        self.rebuild_spectrum_and_ifft(n);

        for idx in 0..n {
            let w = self.hann_window[idx];
            self.ola_l[idx] += self.fft_re_l[idx] * w;
            self.ola_r[idx] += self.fft_re_r[idx] * w;
        }

        if self.frame_index >= self.warmup_frames {
            let ring_cap = self.out_ring_l.len();
            let gain = self.cola_gain;
            for idx in 0..hop_s {
                let sl = sanitize_f32(self.ola_l[idx] * gain);
                let sr = sanitize_f32(self.ola_r[idx] * gain);
                self.push_ring(sl, sr, ring_cap);
            }
        }

        self.ola_l.copy_within(hop_s..n, 0);
        self.ola_l[(n - hop_s)..n].fill(0.0);
        self.ola_r.copy_within(hop_s..n, 0);
        self.ola_r[(n - hop_s)..n].fill(0.0);

        self.prev_phase_l.copy_from_slice(&self.phase_l);
        self.prev_phase_r.copy_from_slice(&self.phase_r);
        self.prev_mono_mag.copy_from_slice(&self.cur_mono_mag);
        self.prev_analysis_start = analysis_start;
        self.has_prev_frame = true;
        self.frame_index = self.frame_index.saturating_add(1);
    }

    fn detect_transient(&mut self, flux: f64, fft_size: usize) -> bool {
        if !self.has_prev_frame {
            self.flux_ema = flux;
            return false;
        }
        let flux_floor = FLUX_FLOOR_SCALE * (fft_size as f64);
        let threshold = (self.config.transient_threshold * self.flux_ema).max(flux_floor);
        let is_transient = self.cooldown_remaining == 0 && flux > threshold;
        self.flux_ema = FLUX_EMA_KEEP * self.flux_ema + FLUX_EMA_UPDATE * flux;
        if is_transient {
            self.cooldown_remaining = self.config.transient_cooldown_hops;
            self.transient_count = self.transient_count.saturating_add(1);
        } else if self.cooldown_remaining > 0 {
            self.cooldown_remaining -= 1;
        }
        is_transient
    }

    fn propagate_phases_identity_locked(
        &mut self,
        actual_hop_a: f64,
        hop_s: usize,
        n: usize,
        bins: usize,
    ) {
        let mut peak_count = 0usize;
        for b in 1..(bins - 1) {
            let cur = self.cur_mono_mag[b];
            if cur > self.cur_mono_mag[b - 1] && cur >= self.cur_mono_mag[b + 1] {
                self.peak_bins[peak_count] = b;
                peak_count += 1;
            }
        }

        let inv_n = TAU / (n as f64);
        let hop_s_f = hop_s as f64;
        if peak_count == 0 {
            for b in 0..bins {
                let omega = inv_n * (b as f64);
                let expected = omega * actual_hop_a;
                let delta_l = princarg(self.phase_l[b] - self.prev_phase_l[b] - expected);
                let delta_r = princarg(self.phase_r[b] - self.prev_phase_r[b] - expected);
                self.synth_phase_l[b] =
                    princarg(self.synth_phase_l[b] + (omega + delta_l / actual_hop_a) * hop_s_f);
                self.synth_phase_r[b] =
                    princarg(self.synth_phase_r[b] + (omega + delta_r / actual_hop_a) * hop_s_f);
            }
            return;
        }

        for idx in 0..peak_count {
            let p = self.peak_bins[idx];
            let omega = inv_n * (p as f64);
            let expected = omega * actual_hop_a;
            let delta_l = princarg(self.phase_l[p] - self.prev_phase_l[p] - expected);
            let delta_r = princarg(self.phase_r[p] - self.prev_phase_r[p] - expected);
            self.synth_phase_l[p] =
                princarg(self.synth_phase_l[p] + (omega + delta_l / actual_hop_a) * hop_s_f);
            self.synth_phase_r[p] =
                princarg(self.synth_phase_r[p] + (omega + delta_r / actual_hop_a) * hop_s_f);
        }

        for idx in 0..peak_count {
            let p = self.peak_bins[idx];
            let region_start = if idx == 0 {
                0
            } else {
                (self.peak_bins[idx - 1] + p) / 2 + 1
            };
            let region_end = if idx + 1 == peak_count {
                bins
            } else {
                (p + self.peak_bins[idx + 1]) / 2 + 1
            };
            let rot_l = self.synth_phase_l[p] - self.phase_l[p];
            let rot_r = self.synth_phase_r[p] - self.phase_r[p];
            for b in region_start..region_end {
                if b != p {
                    self.synth_phase_l[b] = princarg(self.phase_l[b] + rot_l);
                    self.synth_phase_r[b] = princarg(self.phase_r[b] + rot_r);
                }
            }
        }
    }

    fn rebuild_spectrum_and_ifft(&mut self, n: usize) {
        let half = n / 2;
        self.fft_re_l[0] = self.mag_l[0] * self.synth_phase_l[0].cos();
        self.fft_im_l[0] = 0.0;
        self.fft_re_r[0] = self.mag_r[0] * self.synth_phase_r[0].cos();
        self.fft_im_r[0] = 0.0;

        self.fft_re_l[half] = self.mag_l[half] * self.synth_phase_l[half].cos();
        self.fft_im_l[half] = 0.0;
        self.fft_re_r[half] = self.mag_r[half] * self.synth_phase_r[half].cos();
        self.fft_im_r[half] = 0.0;

        for b in 1..half {
            let re_l = self.mag_l[b] * self.synth_phase_l[b].cos();
            let im_l = self.mag_l[b] * self.synth_phase_l[b].sin();
            self.fft_re_l[b] = re_l;
            self.fft_im_l[b] = im_l;
            self.fft_re_l[n - b] = re_l;
            self.fft_im_l[n - b] = -im_l;

            let re_r = self.mag_r[b] * self.synth_phase_r[b].cos();
            let im_r = self.mag_r[b] * self.synth_phase_r[b].sin();
            self.fft_re_r[b] = re_r;
            self.fft_im_r[b] = im_r;
            self.fft_re_r[n - b] = re_r;
            self.fft_im_r[n - b] = -im_r;
        }

        self.fft.inverse(&mut self.fft_re_l, &mut self.fft_im_l);
        self.fft.inverse(&mut self.fft_re_r, &mut self.fft_im_r);
    }

    fn push_ring(&mut self, l: f32, r: f32, ring_cap: usize) {
        self.out_ring_l[self.ring_write] = l;
        self.out_ring_r[self.ring_write] = r;
        self.ring_write += 1;
        if self.ring_write == ring_cap {
            self.ring_write = 0;
        }
        self.ring_len += 1;
    }
}

fn princarg(phase: f64) -> f64 {
    let wrapped = (phase + PI).rem_euclid(TAU) - PI;
    if wrapped <= -PI { PI } else { wrapped }
}

fn sample_stereo_clamped(src_l: &[f32], src_r: &[f32], src_len: usize, pos: isize) -> (f64, f64) {
    if pos < 0 || (pos as usize) >= src_len {
        return (0.0, 0.0);
    }
    let idx = pos as usize;
    let l = f64::from(src_l[idx]);
    let r = f64::from(src_r[idx]);
    (
        if l.is_finite() { l } else { 0.0 },
        if r.is_finite() { r } else { 0.0 },
    )
}

fn sanitize_f32(value: f64) -> f32 {
    if value.is_finite() { value as f32 } else { 0.0 }
}
