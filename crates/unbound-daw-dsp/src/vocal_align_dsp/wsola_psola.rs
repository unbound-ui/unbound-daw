use std::f64::consts::PI;

use crate::smoother::flush_denormal;
use crate::vocal_align_dsp::align_engine::{TimeWarpCurve, VocalAlignDspError};

const WSOLA_WINDOW_MS: f64 = 20.0;
const WSOLA_SEARCH_MS: f64 = 5.0;
const DEFAULT_PITCH_PERIOD_MS: f64 = 6.0;
const MIN_F0_HZ: f64 = 75.0;
const MAX_F0_HZ: f64 = 550.0;

#[derive(Debug, Clone)]
pub struct TransientFormantWarper {
    sample_rate: u32,
    max_block_frames: usize,
    win_len: usize,
    half_win: usize,
    search_radius: usize,
    formant_preserve: f32,
    pitch_tightness: f32,
    hann_window: Vec<f32>,
    grain_buf: Vec<f32>,
    psola_grain_buf: Vec<f32>,
    ref_buf: Vec<f32>,
    ola_ring: Vec<f32>,
    ring_mask: usize,
    current_guide_frame: u64,
    next_grain_index: u64,
    prev_dub_center: f64,
    has_prev_grain: bool,
    pitch_ratios: Vec<f32>,
    pitch_hop_frames: usize,
    prepared: bool,
}

impl Default for TransientFormantWarper {
    fn default() -> Self {
        Self::new(1.0, 0.0)
    }
}

impl TransientFormantWarper {
    pub fn new(formant_preserve: f32, pitch_tightness: f32) -> Self {
        Self {
            sample_rate: 48_000,
            max_block_frames: 128,
            win_len: 960,
            half_win: 480,
            search_radius: 240,
            formant_preserve: formant_preserve.clamp(0.0, 1.0),
            pitch_tightness: pitch_tightness.clamp(0.0, 1.0),
            hann_window: Vec::new(),
            grain_buf: Vec::new(),
            psola_grain_buf: Vec::new(),
            ref_buf: Vec::new(),
            ola_ring: Vec::new(),
            ring_mask: 0,
            current_guide_frame: 0,
            next_grain_index: 0,
            prev_dub_center: 0.0,
            has_prev_grain: false,
            pitch_ratios: Vec::new(),
            pitch_hop_frames: 128,
            prepared: false,
        }
    }

    pub fn set_formant_preserve(&mut self, formant_preserve: f32) {
        self.formant_preserve = formant_preserve.clamp(0.0, 1.0);
    }

    pub fn set_pitch_tightness(&mut self, pitch_tightness: f32) {
        self.pitch_tightness = pitch_tightness.clamp(0.0, 1.0);
    }

    pub fn set_pitch_ratios(&mut self, ratios: &[f32], hop_frames: usize) {
        self.pitch_hop_frames = hop_frames.max(1);
        self.pitch_ratios.clear();
        self.pitch_ratios.extend_from_slice(ratios);
    }

    pub fn clear_pitch_ratios(&mut self) {
        self.pitch_ratios.clear();
    }

    pub fn max_block_frames(&self) -> usize {
        self.max_block_frames
    }

    pub fn prepare(
        &mut self,
        sample_rate: u32,
        max_block_frames: usize,
    ) -> Result<(), VocalAlignDspError> {
        if !(8_000..=384_000).contains(&sample_rate) {
            return Err(VocalAlignDspError::InvalidSampleRate(sample_rate));
        }
        if max_block_frames == 0 || max_block_frames > 65_536 {
            return Err(VocalAlignDspError::InvalidMaxBlockFrames(max_block_frames));
        }

        self.sample_rate = sample_rate;
        self.max_block_frames = max_block_frames;

        let raw_half = ((WSOLA_WINDOW_MS * 0.5 * 0.001) * sample_rate as f64).round() as usize;
        self.half_win = raw_half.clamp(64, 4096);
        self.win_len = self.half_win * 2;
        self.search_radius = ((WSOLA_SEARCH_MS * 0.001) * sample_rate as f64)
            .round()
            .clamp(16.0, 2048.0) as usize;

        self.hann_window.resize(self.win_len, 0.0);
        for i in 0..self.win_len {
            let phase = 2.0 * PI * (i as f64) / (self.win_len as f64);
            self.hann_window[i] = (0.5 * (1.0 - phase.cos())) as f32;
        }

        self.grain_buf.resize(self.win_len, 0.0);
        self.psola_grain_buf.resize(self.win_len, 0.0);
        self.ref_buf.resize(self.half_win, 0.0);

        let min_ring = (self.win_len + self.max_block_frames + 1024).next_power_of_two();
        self.ola_ring.resize(min_ring, 0.0);
        self.ring_mask = min_ring - 1;
        self.prepared = true;
        self.reset();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.ola_ring.fill(0.0);
        self.grain_buf.fill(0.0);
        self.psola_grain_buf.fill(0.0);
        self.ref_buf.fill(0.0);
        self.current_guide_frame = 0;
        self.next_grain_index = 0;
        self.prev_dub_center = 0.0;
        self.has_prev_grain = false;
    }

    pub fn render_block(
        &mut self,
        dub_source: &[f32],
        curve: &TimeWarpCurve,
        start_guide_frame: u64,
        out_block: &mut [f32],
    ) {
        if out_block.is_empty() {
            return;
        }
        if !self.prepared || dub_source.is_empty() || curve.guide_to_dub_frames.is_empty() {
            for s in out_block.iter_mut() {
                *s = 0.0;
            }
            return;
        }

        if start_guide_frame != self.current_guide_frame
            || (!self.has_prev_grain && start_guide_frame > 0)
        {
            self.resync_to_guide_frame(dub_source, curve, start_guide_frame);
        }

        let end_guide_frame = start_guide_frame.saturating_add(out_block.len() as u64);
        let half_u64 = self.half_win as u64;

        loop {
            let grain_start_signed =
                (self.next_grain_index as i64).saturating_mul(half_u64 as i64) - (half_u64 as i64);
            if grain_start_signed >= end_guide_frame as i64 {
                break;
            }
            self.synthesize_grain(dub_source, curve, self.next_grain_index);
            self.next_grain_index = self.next_grain_index.saturating_add(1);
        }

        for (i, slot) in out_block.iter_mut().enumerate() {
            let g = start_guide_frame.saturating_add(i as u64);
            let ring_idx = (g as usize) & self.ring_mask;
            let raw = self.ola_ring[ring_idx];
            self.ola_ring[ring_idx] = 0.0;
            *slot = sanitize_output_f32(raw);
        }

        self.current_guide_frame = end_guide_frame;
    }

    pub fn render_offline(
        &mut self,
        dub_source: &[f32],
        curve: &TimeWarpCurve,
        out_full: &mut [f32],
    ) {
        self.reset();
        if out_full.is_empty() {
            return;
        }
        let step = self.max_block_frames.max(1);
        let mut offset = 0_usize;
        while offset < out_full.len() {
            let chunk_len = step.min(out_full.len() - offset);
            self.render_block(
                dub_source,
                curve,
                offset as u64,
                &mut out_full[offset..offset + chunk_len],
            );
            offset += chunk_len;
        }
    }

    fn resync_to_guide_frame(
        &mut self,
        dub_source: &[f32],
        curve: &TimeWarpCurve,
        start_guide_frame: u64,
    ) {
        self.ola_ring.fill(0.0);
        self.has_prev_grain = false;
        let half_u64 = self.half_win as u64;
        let first_grain = start_guide_frame / half_u64;
        self.next_grain_index = first_grain;
        self.current_guide_frame = start_guide_frame;
        if first_grain > 0 {
            let prev_center_guide = (first_grain - 1) * half_u64;
            self.prev_dub_center = curve.eval_dub_frame(prev_center_guide as f64);
            self.has_prev_grain = true;
        }
        let _ = dub_source;
    }

    fn synthesize_grain(&mut self, dub_source: &[f32], curve: &TimeWarpCurve, grain_idx: u64) {
        let half_i64 = self.half_win as i64;
        let grain_center_guide = grain_idx.saturating_mul(self.half_win as u64);
        let grain_start_guide = (grain_center_guide as i64) - half_i64;
        let target_dub_center = curve.eval_dub_frame(grain_center_guide as f64);
        let is_transient = curve.is_transient_at(grain_center_guide);
        let local_rate = curve.local_rate_at(grain_center_guide);

        let dub_center = if is_transient || !self.has_prev_grain || (local_rate - 1.0).abs() < 0.015
        {
            target_dub_center
        } else {
            let expected_natural_center = self.prev_dub_center + (self.half_win as f64);
            let best_offset =
                self.find_wsola_best_offset(dub_source, expected_natural_center, target_dub_center);
            target_dub_center + best_offset as f64
        };

        let pitch_ratio = self.eval_pitch_ratio(grain_center_guide);
        if (pitch_ratio - 1.0).abs() > 0.002 && !is_transient {
            self.fill_pitch_shifted_grain(dub_source, dub_center, pitch_ratio);
        } else {
            self.fill_direct_grain(dub_source, dub_center);
        }

        let start_clip = if grain_start_guide < 0 {
            (-grain_start_guide) as usize
        } else {
            0
        };
        for i in start_clip..self.win_len {
            let out_guide = (grain_start_guide + i as i64) as u64;
            let ring_idx = (out_guide as usize) & self.ring_mask;
            let sample = self.grain_buf[i] * self.hann_window[i];
            self.ola_ring[ring_idx] += sample;
        }

        self.prev_dub_center = dub_center;
        self.has_prev_grain = true;
    }

    fn fill_direct_grain(&mut self, dub_source: &[f32], dub_center: f64) {
        let start_pos = dub_center - (self.half_win as f64);
        for i in 0..self.win_len {
            self.grain_buf[i] = read_cubic_hermite(dub_source, start_pos + i as f64);
        }
    }

    fn fill_pitch_shifted_grain(&mut self, dub_source: &[f32], dub_center: f64, pitch_ratio: f64) {
        let clamped_ratio = pitch_ratio.clamp(0.5, 2.0);
        let formant_blend = self.formant_preserve as f64;

        for i in 0..self.win_len {
            let rel = (i as f64) - (self.half_win as f64);
            let src_pos = dub_center + rel * clamped_ratio;
            self.grain_buf[i] = read_cubic_hermite(dub_source, src_pos);
        }

        if formant_blend <= 0.01 {
            return;
        }

        let est_period = estimate_local_period_samples(dub_source, dub_center, self.sample_rate);
        let target_period = (est_period / clamped_ratio).max(16.0);
        for v in &mut self.psola_grain_buf[..self.win_len] {
            *v = 0.0;
        }
        let mut weight_sum = 0.0_f64;
        let pulse_half = est_period.max(16.0);
        let num_pulses = ((self.win_len as f64) / target_period).ceil() as isize + 1;
        for p in -num_pulses..=num_pulses {
            let pulse_center_out = (self.half_win as f64) + (p as f64) * target_period;
            let src_pulse_center = dub_center + (p as f64) * est_period * (1.0 / clamped_ratio);
            let start_i = (pulse_center_out - pulse_half).floor().max(0.0) as usize;
            let end_i = (pulse_center_out + pulse_half)
                .ceil()
                .min((self.win_len - 1) as f64) as usize;
            if start_i >= end_i {
                continue;
            }
            for (i, slot) in self
                .psola_grain_buf
                .iter_mut()
                .enumerate()
                .take(end_i + 1)
                .skip(start_i)
            {
                let d = (i as f64) - pulse_center_out;
                if d.abs() >= pulse_half {
                    continue;
                }
                let w = 0.5 * (1.0 + (PI * d / pulse_half).cos());
                let sample = read_cubic_hermite(dub_source, src_pulse_center + d);
                *slot += (sample as f64 * w) as f32;
                weight_sum += w;
            }
        }

        if weight_sum > 1e-6 {
            let norm = (self.win_len as f64 / weight_sum).clamp(0.5, 2.0) as f32;
            let fb = formant_blend as f32;
            let inv_fb = 1.0 - fb;
            for i in 0..self.win_len {
                let psola_s = self.psola_grain_buf[i] * norm;
                self.grain_buf[i] = inv_fb * self.grain_buf[i] + fb * psola_s;
            }
        }
    }

    fn find_wsola_best_offset(
        &mut self,
        dub_source: &[f32],
        expected_natural_center: f64,
        target_dub_center: f64,
    ) -> isize {
        let ref_start = expected_natural_center - (self.half_win as f64);
        let mut ref_energy = 0.0_f64;
        for i in 0..self.half_win {
            let s = read_linear(dub_source, ref_start + i as f64);
            self.ref_buf[i] = s;
            ref_energy += (s as f64) * (s as f64);
        }
        if ref_energy < 1e-9 {
            return 0;
        }

        let cand_base = target_dub_center - (self.half_win as f64);
        let radius = self.search_radius as isize;
        let coarse_step = 4_isize;
        let mut best_offset = 0_isize;
        let mut best_score = f64::NEG_INFINITY;

        let mut delta = -radius;
        while delta <= radius {
            let score =
                self.eval_correlation_score(dub_source, cand_base + delta as f64, ref_energy, 2);
            if score > best_score {
                best_score = score;
                best_offset = delta;
            }
            delta += coarse_step;
        }

        let fine_start = (best_offset - coarse_step).max(-radius);
        let fine_end = (best_offset + coarse_step).min(radius);
        best_score = f64::NEG_INFINITY;
        for d in fine_start..=fine_end {
            let score =
                self.eval_correlation_score(dub_source, cand_base + d as f64, ref_energy, 1);
            if score > best_score {
                best_score = score;
                best_offset = d;
            }
        }

        best_offset
    }

    fn eval_correlation_score(
        &self,
        dub_source: &[f32],
        cand_start: f64,
        ref_energy: f64,
        stride: usize,
    ) -> f64 {
        let mut dot = 0.0_f64;
        let mut cand_energy = 0.0_f64;
        let mut i = 0;
        while i < self.half_win {
            let r = self.ref_buf[i] as f64;
            let c = read_linear(dub_source, cand_start + i as f64) as f64;
            dot += r * c;
            cand_energy += c * c;
            i += stride;
        }
        let denom = (ref_energy * cand_energy).sqrt() + 1e-9;
        dot / denom
    }

    fn eval_pitch_ratio(&self, guide_frame: u64) -> f64 {
        if self.pitch_tightness <= 1e-4 || self.pitch_ratios.is_empty() {
            return 1.0;
        }
        let hop_pos = (guide_frame as f64) / (self.pitch_hop_frames as f64);
        let idx0 = (hop_pos.floor() as usize).min(self.pitch_ratios.len() - 1);
        let idx1 = (idx0 + 1).min(self.pitch_ratios.len() - 1);
        let frac = (hop_pos - idx0 as f64).clamp(0.0, 1.0);
        let raw_ratio = (self.pitch_ratios[idx0] as f64) * (1.0 - frac)
            + (self.pitch_ratios[idx1] as f64) * frac;
        let alpha = self.pitch_tightness as f64;
        (1.0 + alpha * (raw_ratio - 1.0)).clamp(0.5, 2.0)
    }
}

pub fn estimate_local_period_samples(audio: &[f32], center: f64, sample_rate: u32) -> f64 {
    let default_period = (DEFAULT_PITCH_PERIOD_MS * 0.001) * sample_rate as f64;
    if audio.len() < 128 {
        return default_period;
    }
    let min_lag = ((sample_rate as f64 / MAX_F0_HZ).floor() as usize).max(16);
    let max_lag = ((sample_rate as f64 / MIN_F0_HZ).ceil() as usize).min(audio.len() / 2);
    if min_lag >= max_lag {
        return default_period;
    }
    let base = (center.round() as isize - (max_lag as isize / 2)).max(0) as usize;
    let win = max_lag.min(audio.len().saturating_sub(base + max_lag));
    if win < 32 {
        return default_period;
    }

    let mut best_lag = min_lag;
    let mut best_corr = 0.0_f64;
    for lag in min_lag..=max_lag {
        let mut dot = 0.0_f64;
        let mut e0 = 0.0_f64;
        let mut e1 = 0.0_f64;
        let mut i = 0;
        while i < win {
            let a = audio[base + i] as f64;
            let b = audio[base + i + lag] as f64;
            dot += a * b;
            e0 += a * a;
            e1 += b * b;
            i += 2;
        }
        let denom = (e0 * e1).sqrt() + 1e-12;
        let corr = dot / denom;
        if corr > best_corr {
            best_corr = corr;
            best_lag = lag;
        }
    }

    if best_corr > 0.35 {
        best_lag as f64
    } else {
        default_period
    }
}

#[inline]
fn read_linear(buf: &[f32], pos: f64) -> f32 {
    if buf.is_empty() || pos < 0.0 {
        return 0.0;
    }
    let last = buf.len() - 1;
    let i0 = pos.floor() as usize;
    if i0 >= last {
        return if i0 == last { buf[last] } else { 0.0 };
    }
    let frac = (pos - i0 as f64) as f32;
    buf[i0] * (1.0 - frac) + buf[i0 + 1] * frac
}

#[inline]
fn read_cubic_hermite(buf: &[f32], pos: f64) -> f32 {
    if buf.is_empty() || pos < 0.0 {
        return 0.0;
    }
    let len = buf.len();
    let i1 = pos.floor() as isize;
    if i1 < 0 || i1 as usize >= len {
        return 0.0;
    }
    let t = (pos - i1 as f64) as f32;
    let sample_at = |idx: isize| -> f32 {
        if idx < 0 || idx as usize >= len {
            0.0
        } else {
            let v = buf[idx as usize];
            if v.is_finite() { v } else { 0.0 }
        }
    };
    let y0 = sample_at(i1 - 1);
    let y1 = sample_at(i1);
    let y2 = sample_at(i1 + 1);
    let y3 = sample_at(i1 + 2);

    let c0 = y1;
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    ((c3 * t + c2) * t + c1) * t + c0
}

#[inline]
fn sanitize_output_f32(value: f32) -> f32 {
    if !value.is_finite() {
        0.0
    } else {
        flush_denormal(value as f64) as f32
    }
}
