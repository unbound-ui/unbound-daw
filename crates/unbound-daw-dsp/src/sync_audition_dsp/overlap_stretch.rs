use std::f64::consts::TAU;

use super::sinc_interp::sample_stereo_hermite;
use super::types::{
    MAX_TEMPO_RATIO, MIN_TEMPO_RATIO, sanitize_f64, sanitize_sample, sanitize_sample_rate,
};

pub const MIN_GRAIN_FRAMES: usize = 256;
pub const MAX_GRAIN_FRAMES: usize = 4096;
pub const DEFAULT_GRAIN_DURATION_MS: f32 = 46.0;
const PHASE_ALIGN_SEARCH_RADIUS: isize = 160;
const PHASE_ALIGN_COARSE_STEP: isize = 4;
const PHASE_ALIGN_TAPS: usize = 8;
const PHASE_ALIGN_TAP_STRIDE: isize = 8;

#[derive(Debug, Clone, Copy)]
struct GrainState {
    phase: f64,
    read_pos: f64,
}

#[derive(Debug, Clone)]
pub struct DualGrainStretcher {
    hann_lut: Vec<f32>,
    grain_frames: usize,
    phase_step: f64,
    timeline_pos: f64,
    grain_a: GrainState,
    grain_b: GrainState,
    reached_end: bool,
}

impl DualGrainStretcher {
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_sample_rate(sample_rate_hz);
        let raw_frames = ((sr * DEFAULT_GRAIN_DURATION_MS * 0.001).round() as usize)
            .clamp(MIN_GRAIN_FRAMES, MAX_GRAIN_FRAMES);
        let grain_frames = if raw_frames.is_multiple_of(2) {
            raw_frames
        } else {
            raw_frames + 1
        };
        let mut hann_lut = vec![0.0_f32; grain_frames];
        for (i, slot) in hann_lut.iter_mut().enumerate() {
            let phase = (i as f64) / (grain_frames as f64);
            let w = 0.5 * (1.0 - (TAU * phase).cos());
            *slot = sanitize_sample(w as f32);
        }
        Self {
            hann_lut,
            grain_frames,
            phase_step: 1.0 / (grain_frames as f64),
            timeline_pos: 0.0,
            grain_a: GrainState {
                phase: 0.0,
                read_pos: 0.0,
            },
            grain_b: GrainState {
                phase: 0.5,
                read_pos: 0.0,
            },
            reached_end: false,
        }
    }

    pub fn reset(&mut self) {
        self.timeline_pos = 0.0;
        self.grain_a = GrainState {
            phase: 0.0,
            read_pos: 0.0,
        };
        self.grain_b = GrainState {
            phase: 0.5,
            read_pos: 0.0,
        };
        self.reached_end = false;
    }

    pub fn copy_state_from(&mut self, other: &Self) {
        self.timeline_pos = other.timeline_pos;
        self.grain_a = other.grain_a;
        self.grain_b = other.grain_b;
        self.reached_end = other.reached_end;
    }

    #[inline]
    pub const fn grain_frames(&self) -> usize {
        self.grain_frames
    }

    #[inline]
    pub const fn timeline_pos(&self) -> f64 {
        self.timeline_pos
    }

    #[inline]
    pub const fn reached_end(&self) -> bool {
        self.reached_end
    }

    #[inline]
    fn hann_weight(&self, phase: f64) -> f32 {
        let wrapped = sanitize_f64(phase, 0.0).rem_euclid(1.0);
        let scaled = wrapped * (self.grain_frames as f64);
        let idx0 = (scaled.floor() as usize) % self.grain_frames;
        let idx1 = (idx0 + 1) % self.grain_frames;
        let frac = (scaled - scaled.floor()) as f32;
        let w0 = self.hann_lut[idx0];
        let w1 = self.hann_lut[idx1];
        sanitize_sample(w0 + (w1 - w0) * frac)
    }

    #[inline]
    fn wrap_pos(pos: f64, source_len: usize, loop_enabled: bool) -> f64 {
        if !pos.is_finite() || source_len == 0 {
            return 0.0;
        }
        if loop_enabled {
            pos.rem_euclid(source_len as f64)
        } else {
            pos
        }
    }

    #[inline]
    fn mono_at(
        left: &[f32],
        right: &[f32],
        source_len: usize,
        idx: isize,
        loop_enabled: bool,
    ) -> f32 {
        let effective = source_len.min(left.len()).min(right.len());
        if effective == 0 {
            return 0.0;
        }
        if loop_enabled {
            let i = idx.rem_euclid(effective as isize) as usize;
            0.5 * (sanitize_sample(left[i]) + sanitize_sample(right[i]))
        } else if idx < 0 || idx >= effective as isize {
            0.0
        } else {
            let i = idx as usize;
            0.5 * (sanitize_sample(left[i]) + sanitize_sample(right[i]))
        }
    }

    fn phase_aligned_reset_pos(
        left: &[f32],
        right: &[f32],
        source_len: usize,
        anchor_pos: f64,
        reference_pos: f64,
        is_identity: bool,
        loop_enabled: bool,
    ) -> f64 {
        if is_identity {
            return anchor_pos;
        }
        if source_len < 64 {
            return anchor_pos;
        }
        let ref_base = reference_pos.floor() as isize;
        let anchor_base = anchor_pos.floor() as isize;
        let frac = reference_pos - reference_pos.floor();

        let mut ref_taps = [0.0_f32; PHASE_ALIGN_TAPS];
        let mut ref_energy = 0.0_f32;
        for (k, slot) in ref_taps.iter_mut().enumerate() {
            let v = Self::mono_at(
                left,
                right,
                source_len,
                ref_base + (k as isize) * PHASE_ALIGN_TAP_STRIDE,
                loop_enabled,
            );
            *slot = v;
            ref_energy += v * v;
        }
        if ref_energy < 1e-10 {
            return anchor_pos;
        }

        let score_candidate = |delta: isize| -> f32 {
            let mut dot = 0.0_f32;
            let mut cand_energy = 0.0_f32;
            for (k, &rv) in ref_taps.iter().enumerate() {
                let cv = Self::mono_at(
                    left,
                    right,
                    source_len,
                    anchor_base + delta + (k as isize) * PHASE_ALIGN_TAP_STRIDE,
                    loop_enabled,
                );
                dot += rv * cv;
                cand_energy += cv * cv;
            }
            let denom = (ref_energy * cand_energy).sqrt();
            if denom > 1e-10 { dot / denom } else { -1.0 }
        };

        let mut best_delta = 0isize;
        let mut best_score = score_candidate(0);
        let mut delta = -PHASE_ALIGN_SEARCH_RADIUS;
        while delta <= PHASE_ALIGN_SEARCH_RADIUS {
            let score = score_candidate(delta);
            if score > best_score {
                best_score = score;
                best_delta = delta;
            }
            delta += PHASE_ALIGN_COARSE_STEP;
        }

        let fine_lo = (best_delta - (PHASE_ALIGN_COARSE_STEP - 1)).max(-PHASE_ALIGN_SEARCH_RADIUS);
        let fine_hi = (best_delta + (PHASE_ALIGN_COARSE_STEP - 1)).min(PHASE_ALIGN_SEARCH_RADIUS);
        let mut refined_delta = best_delta;
        for d in fine_lo..=fine_hi {
            let score = score_candidate(d);
            if score > best_score {
                best_score = score;
                refined_delta = d;
            }
        }

        let aligned = ((anchor_base + refined_delta) as f64) + frac;
        if loop_enabled {
            Self::wrap_pos(aligned, source_len, true)
        } else {
            aligned.clamp(0.0, (source_len.saturating_sub(1)) as f64)
        }
    }

    #[inline]
    pub fn process_frame(
        &mut self,
        left: &[f32],
        right: &[f32],
        source_len: usize,
        tempo_ratio: f64,
        pitch_ratio: f64,
        loop_enabled: bool,
    ) -> (f32, f32) {
        if source_len == 0 || (!loop_enabled && self.reached_end) {
            return (0.0, 0.0);
        }

        let safe_tempo = sanitize_f64(tempo_ratio, 1.0)
            .clamp(f64::from(MIN_TEMPO_RATIO), f64::from(MAX_TEMPO_RATIO));
        let safe_pitch = sanitize_f64(pitch_ratio, 1.0).clamp(0.25, 4.0);

        let w_a = self.hann_weight(self.grain_a.phase);
        let w_b = self.hann_weight(self.grain_b.phase);

        let (la, ra) =
            sample_stereo_hermite(left, right, source_len, self.grain_a.read_pos, loop_enabled);
        let (lb, rb) =
            sample_stereo_hermite(left, right, source_len, self.grain_b.read_pos, loop_enabled);

        let out_l = sanitize_sample(la * w_a + lb * w_b);
        let out_r = sanitize_sample(ra * w_a + rb * w_b);

        self.timeline_pos = sanitize_f64(self.timeline_pos + safe_tempo, 0.0);
        if loop_enabled {
            self.timeline_pos = self.timeline_pos.rem_euclid(source_len as f64);
        } else if self.timeline_pos >= source_len as f64 {
            self.timeline_pos = source_len as f64;
            self.reached_end = true;
        }

        let is_identity = (safe_tempo - 1.0).abs() < 1e-6 && (safe_pitch - 1.0).abs() < 1e-6;
        let next_a_ref =
            Self::wrap_pos(self.grain_a.read_pos + safe_pitch, source_len, loop_enabled);
        let next_b_ref =
            Self::wrap_pos(self.grain_b.read_pos + safe_pitch, source_len, loop_enabled);

        self.grain_a.phase += self.phase_step;
        if self.grain_a.phase >= 1.0 {
            self.grain_a.phase -= 1.0;
            self.grain_a.read_pos = Self::phase_aligned_reset_pos(
                left,
                right,
                source_len,
                self.timeline_pos,
                next_b_ref,
                is_identity,
                loop_enabled,
            );
        } else {
            self.grain_a.read_pos = next_a_ref;
        }

        self.grain_b.phase += self.phase_step;
        if self.grain_b.phase >= 1.0 {
            self.grain_b.phase -= 1.0;
            self.grain_b.read_pos = Self::phase_aligned_reset_pos(
                left,
                right,
                source_len,
                self.timeline_pos,
                next_a_ref,
                is_identity,
                loop_enabled,
            );
        } else {
            self.grain_b.read_pos = next_b_ref;
        }

        (out_l, out_r)
    }
}
