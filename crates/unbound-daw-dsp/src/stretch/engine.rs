use std::f64::consts::TAU;

use unbound_daw_core::audio_clip::{
    MAX_AUDIO_ASSET_SAMPLE_RATE_HZ, MIN_AUDIO_ASSET_SAMPLE_RATE_HZ,
};

use super::StretchError;
use super::fade::{FadeShapeConfig, evaluate_clip_envelope};
use super::transient::TransientMarker;
use super::warp::WarpMap;

const DEFAULT_WINDOW_MS: f64 = 0.032;
const MIN_WINDOW_LEN: usize = 256;
const MAX_WINDOW_LEN: usize = 4096;
const DEFAULT_TRANSIENT_PROTECT_MS: f64 = 18.0;
const DEFAULT_SOFT_CLIP_CEILING: f64 = 0.985;
const DC_BLOCK_CUTOFF_HZ: f64 = 5.0;
const NCC_EPSILON: f64 = 1e-12;
const NCC_TIE_BREAK_EPSILON: f64 = 1e-12;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElasticStretchConfig {
    pub sample_rate_hz: u32,
    pub window_len: usize,
    pub transient_protect_ms: f64,
    pub fade_config: Option<FadeShapeConfig>,
    pub dc_block_enabled: bool,
    pub soft_clip_ceiling: f64,
}

impl ElasticStretchConfig {
    pub fn new(sample_rate_hz: u32) -> Result<Self, StretchError> {
        if !(MIN_AUDIO_ASSET_SAMPLE_RATE_HZ..=MAX_AUDIO_ASSET_SAMPLE_RATE_HZ)
            .contains(&sample_rate_hz)
        {
            return Err(StretchError::InvalidSampleRate { sample_rate_hz });
        }
        let raw_win = (f64::from(sample_rate_hz) * DEFAULT_WINDOW_MS).round() as usize;
        let window_len = raw_win.clamp(MIN_WINDOW_LEN, MAX_WINDOW_LEN) & !1;
        Ok(Self {
            sample_rate_hz,
            window_len,
            transient_protect_ms: DEFAULT_TRANSIENT_PROTECT_MS,
            fade_config: None,
            dc_block_enabled: true,
            soft_clip_ceiling: DEFAULT_SOFT_CLIP_CEILING,
        })
    }

    pub fn validate(&self) -> Result<(), StretchError> {
        if !(MIN_AUDIO_ASSET_SAMPLE_RATE_HZ..=MAX_AUDIO_ASSET_SAMPLE_RATE_HZ)
            .contains(&self.sample_rate_hz)
        {
            return Err(StretchError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.window_len < MIN_WINDOW_LEN
            || self.window_len > MAX_WINDOW_LEN
            || !self.window_len.is_multiple_of(2)
        {
            return Err(StretchError::InvalidWindowLen {
                window_len: self.window_len,
            });
        }
        if !self.transient_protect_ms.is_finite() || self.transient_protect_ms < 0.0 {
            return Err(StretchError::InvalidParameter {
                name: "transient_protect_ms",
                value: self.transient_protect_ms,
            });
        }
        if !self.soft_clip_ceiling.is_finite()
            || self.soft_clip_ceiling <= 0.1
            || self.soft_clip_ceiling >= 1.0
        {
            return Err(StretchError::InvalidParameter {
                name: "soft_clip_ceiling",
                value: self.soft_clip_ceiling,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct ElasticStretchEngine {
    config: ElasticStretchConfig,
    warp_map: WarpMap,
    transient_frames: Vec<usize>,
    transient_protect_frames: usize,
    synthesis_hop: usize,
    search_radius: usize,
    hann_window: Vec<f64>,
    natural_template: Vec<f64>,
    overlap_l: Vec<f64>,
    overlap_r: Vec<f64>,
    out_ring_l: Vec<f32>,
    out_ring_r: Vec<f32>,
    ring_read: usize,
    ring_write: usize,
    ring_len: usize,
    synth_hop_index: u64,
    output_cursor: usize,
    dc_coeff: f64,
    dc_prev_in_l: f64,
    dc_prev_out_l: f64,
    dc_prev_in_r: f64,
    dc_prev_out_r: f64,
}

impl ElasticStretchEngine {
    pub fn new(
        config: ElasticStretchConfig,
        warp_map: WarpMap,
        transients: &[TransientMarker],
    ) -> Result<Self, StretchError> {
        config.validate()?;
        let window_len = config.window_len;
        let synthesis_hop = window_len / 2;
        let search_radius = (synthesis_hop / 2).max(1);
        let transient_protect_frames = ((config.transient_protect_ms / 1_000.0)
            * f64::from(config.sample_rate_hz))
        .round() as usize;

        let mut hann_window = Vec::with_capacity(window_len);
        for n in 0..window_len {
            let phase = TAU * (n as f64) / (window_len as f64);
            hann_window.push(0.5 * (1.0 - phase.cos()));
        }

        let mut transient_frames: Vec<usize> = transients.iter().map(|m| m.sample_frame).collect();
        transient_frames.sort_unstable();
        transient_frames.dedup();

        let dc_coeff =
            (1.0 - TAU * DC_BLOCK_CUTOFF_HZ / f64::from(config.sample_rate_hz)).clamp(0.95, 0.9999);

        Ok(Self {
            config,
            warp_map,
            transient_frames,
            transient_protect_frames,
            synthesis_hop,
            search_radius,
            hann_window,
            natural_template: vec![0.0; synthesis_hop],
            overlap_l: vec![0.0; synthesis_hop],
            overlap_r: vec![0.0; synthesis_hop],
            out_ring_l: vec![0.0; window_len],
            out_ring_r: vec![0.0; window_len],
            ring_read: 0,
            ring_write: 0,
            ring_len: 0,
            synth_hop_index: 0,
            output_cursor: 0,
            dc_coeff,
            dc_prev_in_l: 0.0,
            dc_prev_out_l: 0.0,
            dc_prev_in_r: 0.0,
            dc_prev_out_r: 0.0,
        })
    }

    pub const fn config(&self) -> &ElasticStretchConfig {
        &self.config
    }

    pub const fn warp_map(&self) -> &WarpMap {
        &self.warp_map
    }

    pub const fn target_len(&self) -> usize {
        self.warp_map.target_len()
    }

    pub const fn output_cursor(&self) -> usize {
        self.output_cursor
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
        self.synth_hop_index = 0;
        self.output_cursor = 0;
        self.dc_prev_in_l = 0.0;
        self.dc_prev_out_l = 0.0;
        self.dc_prev_in_r = 0.0;
        self.dc_prev_out_r = 0.0;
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
        let total_target = self.warp_map.target_len();
        let mut written = 0usize;

        while written < len {
            if self.ring_len == 0 {
                self.synthesize_next_hop(src_l, src_r, src_len);
            }
            let take = (len - written).min(self.ring_len);
            for _ in 0..take {
                let raw_l = f64::from(self.out_ring_l[self.ring_read]);
                let raw_r = f64::from(self.out_ring_r[self.ring_read]);
                self.ring_read += 1;
                if self.ring_read == ring_cap {
                    self.ring_read = 0;
                }
                self.ring_len -= 1;

                let (dc_l, dc_r) = self.apply_dc_block(raw_l, raw_r);
                let env = match &self.config.fade_config {
                    Some(fade_cfg) => {
                        evaluate_clip_envelope(self.output_cursor, total_target, fade_cfg)
                    }
                    None => 1.0,
                };
                let shaped_l = soft_clip(dc_l * env, self.config.soft_clip_ceiling);
                let shaped_r = soft_clip(dc_r * env, self.config.soft_clip_ceiling);

                out_l[written] = sanitize_f32(shaped_l);
                out_r[written] = sanitize_f32(shaped_r);
                self.output_cursor = self.output_cursor.saturating_add(1);
                written += 1;
            }
        }
        written
    }

    fn apply_dc_block(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        if !self.config.dc_block_enabled {
            return (in_l, in_r);
        }
        let out_l = in_l - self.dc_prev_in_l + self.dc_coeff * self.dc_prev_out_l;
        let out_r = in_r - self.dc_prev_in_r + self.dc_coeff * self.dc_prev_out_r;
        self.dc_prev_in_l = in_l;
        self.dc_prev_out_l = if out_l.abs() < 1e-30 { 0.0 } else { out_l };
        self.dc_prev_in_r = in_r;
        self.dc_prev_out_r = if out_r.abs() < 1e-30 { 0.0 } else { out_r };
        (self.dc_prev_out_l, self.dc_prev_out_r)
    }

    fn synthesize_next_hop(&mut self, src_l: &[f32], src_r: &[f32], src_len: usize) {
        let hop = self.synthesis_hop;
        let ring_cap = self.out_ring_l.len();

        if self.synth_hop_index == 0 {
            for m in 0..hop {
                let (l0, r0) = sample_stereo_clamped(src_l, src_r, src_len, m as isize);
                self.push_ring(sanitize_f32(l0), sanitize_f32(r0), ring_cap);

                let (l1, r1) = sample_stereo_clamped(src_l, src_r, src_len, (hop + m) as isize);
                let w_tail = self.hann_window[hop + m];
                self.overlap_l[m] = l1 * w_tail;
                self.overlap_r[m] = r1 * w_tail;
                self.natural_template[m] = 0.5 * (l1 + r1);
            }
            self.synth_hop_index = 1;
            return;
        }

        let target_pos = (self.synth_hop_index as f64) * (hop as f64);
        let (ideal_src_f64, _local_ratio) = self.warp_map.map_target_to_source(target_pos);
        let ideal_pos = ideal_src_f64.round() as isize;
        let protected = self.is_near_transient(ideal_pos);
        let best_delta = if protected {
            0
        } else {
            self.find_best_offset(src_l, src_r, src_len, ideal_pos)
        };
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

        self.synth_hop_index = self.synth_hop_index.saturating_add(1);
    }

    fn is_near_transient(&self, src_pos: isize) -> bool {
        if self.transient_frames.is_empty() || self.transient_protect_frames == 0 || src_pos < 0 {
            return false;
        }
        let pos = src_pos as usize;
        let idx = self.transient_frames.partition_point(|&t| t < pos);
        if idx < self.transient_frames.len()
            && self.transient_frames[idx].saturating_sub(pos) <= self.transient_protect_frames
        {
            return true;
        }
        if idx > 0
            && pos.saturating_sub(self.transient_frames[idx - 1]) <= self.transient_protect_frames
        {
            return true;
        }
        false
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
        if nat_energy <= NCC_EPSILON {
            return 0;
        }

        let radius = self.search_radius as isize;
        let mut best_delta = 0_isize;
        let mut best_score = self.score_offset(src_l, src_r, src_len, ideal_pos, nat_energy);

        for dist in 1..=radius {
            let pos_score = self.score_offset(src_l, src_r, src_len, ideal_pos + dist, nat_energy);
            if pos_score > best_score + NCC_TIE_BREAK_EPSILON {
                best_score = pos_score;
                best_delta = dist;
            }
            let neg_score = self.score_offset(src_l, src_r, src_len, ideal_pos - dist, nat_energy);
            if neg_score > best_score + NCC_TIE_BREAK_EPSILON {
                best_score = neg_score;
                best_delta = -dist;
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
        let denom = (nat_energy * cand_energy + NCC_EPSILON).sqrt();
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

pub fn render_elastic_offline(
    src_l: &[f32],
    src_r: &[f32],
    config: ElasticStretchConfig,
    warp_map: WarpMap,
    transients: &[TransientMarker],
) -> Result<(Vec<f32>, Vec<f32>), StretchError> {
    let src_len = src_l.len().min(src_r.len());
    if src_len == 0 {
        return Err(StretchError::EmptySource);
    }
    let out_len = warp_map.target_len();
    let mut engine = ElasticStretchEngine::new(config, warp_map, transients)?;
    let mut out_l = vec![0.0_f32; out_len];
    let mut out_r = vec![0.0_f32; out_len];
    engine.render_block(&src_l[..src_len], &src_r[..src_len], &mut out_l, &mut out_r);
    Ok((out_l, out_r))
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

fn soft_clip(value: f64, ceiling: f64) -> f64 {
    let abs = value.abs();
    if abs <= ceiling {
        return value;
    }
    let headroom = 1.0 - ceiling;
    let excess = (abs - ceiling) / headroom;
    value.signum() * (ceiling + headroom * excess.tanh())
}

fn sanitize_f32(value: f64) -> f32 {
    if value.is_finite() { value as f32 } else { 0.0 }
}
