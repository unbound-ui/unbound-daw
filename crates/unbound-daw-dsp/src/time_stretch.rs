use std::f64::consts::TAU;

use unbound_daw_core::audio_clip::AudioClip;
use unbound_daw_core::tempo_map::{
    AudioStretchMode, MAX_AUDIO_STRETCH_RATIO, MIN_AUDIO_STRETCH_RATIO, StretchRatioMilli,
};

const WSOLA_WINDOW_MS: f64 = 0.04;
const WSOLA_MIN_WINDOW_LEN: usize = 512;
const WSOLA_MAX_WINDOW_LEN: usize = 4096;
const NCC_DENOM_EPSILON: f64 = 1e-12;
const NCC_TIE_BREAK_EPSILON: f64 = 1e-12;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WsolaConfig {
    pub sample_rate_hz: u32,
    pub stretch_ratio: f64,
    pub window_len: usize,
    pub synthesis_hop: usize,
    pub search_radius: usize,
}

impl WsolaConfig {
    pub fn new(sample_rate_hz: u32, stretch_ratio: f64) -> Self {
        let clamped_ratio = clamp_stretch_ratio(stretch_ratio);
        let window_len = wsola_window_len(sample_rate_hz);
        let synthesis_hop = window_len / 2;
        let search_radius = synthesis_hop / 2;
        Self {
            sample_rate_hz,
            stretch_ratio: clamped_ratio,
            window_len,
            synthesis_hop,
            search_radius,
        }
    }
}

pub fn clamp_stretch_ratio(ratio: f64) -> f64 {
    if !ratio.is_finite() {
        return 1.0;
    }
    ratio.clamp(MIN_AUDIO_STRETCH_RATIO, MAX_AUDIO_STRETCH_RATIO)
}

pub fn wsola_window_len(sample_rate_hz: u32) -> usize {
    let raw = (f64::from(sample_rate_hz) * WSOLA_WINDOW_MS).round() as usize;
    let clamped = raw.clamp(WSOLA_MIN_WINDOW_LEN, WSOLA_MAX_WINDOW_LEN);
    clamped & !1
}

pub fn resolve_clip_stretch_ratio(clip: &AudioClip, target_bpm: f64) -> f64 {
    if clip.stretch_mode == AudioStretchMode::Off {
        return 1.0;
    }
    if clip.stretch_ratio_milli == StretchRatioMilli::UNITY
        && let Some(source_bpm) = clip.source_bpm_milli
        && target_bpm.is_finite()
        && target_bpm > 0.0
    {
        let derived = (f64::from(source_bpm.get()) / 1_000.0) / target_bpm;
        return clamp_stretch_ratio(derived);
    }
    clamp_stretch_ratio(clip.stretch_ratio_milli.as_ratio_f64())
}

#[derive(Debug, Clone)]
pub struct WsolaStretcher {
    config: WsolaConfig,
    analysis_hop: f64,
    hann_window: Vec<f64>,
    natural_template: Vec<f64>,
    overlap_l: Vec<f64>,
    overlap_r: Vec<f64>,
    out_ring_l: Vec<f32>,
    out_ring_r: Vec<f32>,
    ring_read: usize,
    ring_write: usize,
    ring_len: usize,
    frame_index: u64,
}

impl WsolaStretcher {
    pub fn new(sample_rate_hz: u32, stretch_ratio: f64) -> Self {
        let config = WsolaConfig::new(sample_rate_hz, stretch_ratio);
        let window_len = config.window_len;
        let hop = config.synthesis_hop;
        let analysis_hop = (hop as f64) / config.stretch_ratio;

        let mut hann_window = Vec::with_capacity(window_len);
        for n in 0..window_len {
            let phase = TAU * (n as f64) / (window_len as f64);
            hann_window.push(0.5 * (1.0 - phase.cos()));
        }

        Self {
            config,
            analysis_hop,
            hann_window,
            natural_template: vec![0.0; hop],
            overlap_l: vec![0.0; hop],
            overlap_r: vec![0.0; hop],
            out_ring_l: vec![0.0; window_len],
            out_ring_r: vec![0.0; window_len],
            ring_read: 0,
            ring_write: 0,
            ring_len: 0,
            frame_index: 0,
        }
    }

    pub const fn config(&self) -> WsolaConfig {
        self.config
    }

    pub fn reset(&mut self) {
        self.natural_template.fill(0.0);
        self.overlap_l.fill(0.0);
        self.overlap_r.fill(0.0);
        self.out_ring_l.fill(0.0);
        self.out_ring_r.fill(0.0);
        self.ring_read = 0;
        self.ring_write = 0;
        self.ring_len = 0;
        self.frame_index = 0;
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
            if self.ring_len == 0 {
                self.synthesize_next_hop(src_l, src_r, src_len);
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

    fn synthesize_next_hop(&mut self, src_l: &[f32], src_r: &[f32], src_len: usize) {
        let hop = self.config.synthesis_hop;
        let ring_cap = self.out_ring_l.len();

        if self.frame_index == 0 {
            for m in 0..hop {
                let (l0, r0) = sample_stereo_clamped(src_l, src_r, src_len, m as isize);
                self.push_ring(l0 as f32, r0 as f32, ring_cap);

                let (l1, r1) = sample_stereo_clamped(src_l, src_r, src_len, (hop + m) as isize);
                let w_tail = self.hann_window[hop + m];
                self.overlap_l[m] = l1 * w_tail;
                self.overlap_r[m] = r1 * w_tail;
                self.natural_template[m] = 0.5 * (l1 + r1);
            }
            self.frame_index = 1;
            return;
        }

        let ideal_pos = ((self.frame_index as f64) * self.analysis_hop).round() as isize;
        let best_delta = self.find_best_offset(src_l, src_r, src_len, ideal_pos);
        let chosen_pos = ideal_pos + best_delta;

        for m in 0..hop {
            let (l0, r0) = sample_stereo_clamped(src_l, src_r, src_len, chosen_pos + (m as isize));
            let w_head = self.hann_window[m];
            let sample_l = self.overlap_l[m] + l0 * w_head;
            let sample_r = self.overlap_r[m] + r0 * w_head;
            self.push_ring(sanitize_f32(sample_l), sanitize_f32(sample_r), ring_cap);

            let (l1, r1) =
                sample_stereo_clamped(src_l, src_r, src_len, chosen_pos + ((hop + m) as isize));
            let w_tail = self.hann_window[hop + m];
            self.overlap_l[m] = l1 * w_tail;
            self.overlap_r[m] = r1 * w_tail;
            self.natural_template[m] = 0.5 * (l1 + r1);
        }

        self.frame_index = self.frame_index.saturating_add(1);
    }

    fn find_best_offset(
        &self,
        src_l: &[f32],
        src_r: &[f32],
        src_len: usize,
        ideal_pos: isize,
    ) -> isize {
        let mut nat_energy = 0.0_f64;
        for &v in &self.natural_template {
            nat_energy += v * v;
        }
        if nat_energy <= NCC_DENOM_EPSILON {
            return 0;
        }

        let radius = self.config.search_radius as isize;
        let mut best_delta = 0_isize;
        let mut best_score = self.score_offset(src_l, src_r, src_len, ideal_pos, nat_energy);

        for dist in 1..=radius {
            let pos_delta = dist;
            let pos_score =
                self.score_offset(src_l, src_r, src_len, ideal_pos + pos_delta, nat_energy);
            if pos_score > best_score + NCC_TIE_BREAK_EPSILON {
                best_score = pos_score;
                best_delta = pos_delta;
            }

            let neg_delta = -dist;
            let neg_score =
                self.score_offset(src_l, src_r, src_len, ideal_pos + neg_delta, nat_energy);
            if neg_score > best_score + NCC_TIE_BREAK_EPSILON {
                best_score = neg_score;
                best_delta = neg_delta;
            }
        }

        best_delta
    }

    fn score_offset(
        &self,
        src_l: &[f32],
        src_r: &[f32],
        src_len: usize,
        candidate_pos: isize,
        nat_energy: f64,
    ) -> f64 {
        let mut cross = 0.0_f64;
        let mut cand_energy = 0.0_f64;
        for (m, &nat) in self.natural_template.iter().enumerate() {
            let (l, r) = sample_stereo_clamped(src_l, src_r, src_len, candidate_pos + (m as isize));
            let mono = 0.5 * (l + r);
            cross += nat * mono;
            cand_energy += mono * mono;
        }
        let denom = (nat_energy * cand_energy + NCC_DENOM_EPSILON).sqrt();
        cross / denom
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

pub fn stretch_stereo_wsola(
    src_l: &[f32],
    src_r: &[f32],
    sample_rate_hz: u32,
    stretch_ratio: f64,
) -> (Vec<f32>, Vec<f32>) {
    let src_len = src_l.len().min(src_r.len());
    if src_len == 0 {
        return (Vec::new(), Vec::new());
    }
    let ratio = clamp_stretch_ratio(stretch_ratio);
    let out_len = ((src_len as f64) * ratio).round().max(1.0) as usize;
    let mut out_l = vec![0.0_f32; out_len];
    let mut out_r = vec![0.0_f32; out_len];
    let mut stretcher = WsolaStretcher::new(sample_rate_hz, ratio);
    stretcher.render_block(&src_l[..src_len], &src_r[..src_len], &mut out_l, &mut out_r);
    (out_l, out_r)
}

pub fn stretch_stereo_with_mode(
    mode: AudioStretchMode,
    src_l: &[f32],
    src_r: &[f32],
    sample_rate_hz: u32,
    stretch_ratio: f64,
) -> (Vec<f32>, Vec<f32>) {
    let src_len = src_l.len().min(src_r.len());
    match mode {
        AudioStretchMode::Off => (src_l[..src_len].to_vec(), src_r[..src_len].to_vec()),
        AudioStretchMode::Wsola => stretch_stereo_wsola(
            &src_l[..src_len],
            &src_r[..src_len],
            sample_rate_hz,
            stretch_ratio,
        ),
        AudioStretchMode::TransientPhaseVocoder => {
            crate::phase_vocoder::stretch_stereo_phase_vocoder(
                &src_l[..src_len],
                &src_r[..src_len],
                sample_rate_hz,
                stretch_ratio,
            )
        }
    }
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
