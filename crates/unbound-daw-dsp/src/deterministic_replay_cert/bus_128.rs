use std::f64::consts::TAU;

use serde::{Deserialize, Serialize};

use crate::numeric_stability::{
    sanitize_and_clamp_f32, sanitize_and_flush_f32, sanitize_and_flush_f64,
};
use crate::{DeterministicRng, RenderSeed, equal_power_pan_gains};

use super::automation_eval::{
    TrackAutomationParams, evaluate_track_cutoff_hz, evaluate_track_gain, one_pole_alpha,
};
use super::error::ReplayCertError;

pub const REPLAY_CERT_TRACKS: usize = 128;
pub const REPLAY_CERT_DEFAULT_BLOCK: usize = 128;
pub const REPLAY_CERT_CEILING_LINEAR: f32 = 1.0;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const HP_CUTOFF_HZ: f64 = 24.0;
const SOFT_KNEE_THRESHOLD: f64 = 0.85;
const MAX_ENVELOPE_LEVEL: f64 = 4.0;
const SUBNORMAL_PROBE_F64: f64 = 1.0e-312;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayCertConfig {
    pub sample_rate_hz: u32,
    pub total_frames: usize,
    pub active_tracks: usize,
    pub seed: u64,
    pub enable_automation_sweep: bool,
    pub inject_denormal_stress: bool,
}

impl Default for ReplayCertConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            total_frames: 4_096,
            active_tracks: REPLAY_CERT_TRACKS,
            seed: 0xC3A7_1280_0000_0001,
            enable_automation_sweep: true,
            inject_denormal_stress: false,
        }
    }
}

impl ReplayCertConfig {
    pub fn validate(&self) -> Result<(), ReplayCertError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(ReplayCertError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.active_tracks == 0 || self.active_tracks > REPLAY_CERT_TRACKS {
            return Err(ReplayCertError::InvalidActiveTracks {
                requested: self.active_tracks,
                max: REPLAY_CERT_TRACKS,
            });
        }
        if self.total_frames == 0 {
            return Err(ReplayCertError::InvalidTotalFrames(self.total_frames));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CertTrackState {
    initial_phase: f64,
    phase: f64,
    phase_inc: f64,
    harmonic_ratio: f64,
    harmonic_mix: f64,
    pan_l: f64,
    pan_r: f64,
    norm_gain: f64,
    lp_state: f64,
    hp_state: f64,
    hp_prev_in: f64,
    hp_alpha: f64,
    auto_params: TrackAutomationParams,
    denormal_period: u64,
}

impl CertTrackState {
    fn new(track_index: usize, config: ReplayCertConfig) -> Self {
        let mut rng = DeterministicRng::derive(
            RenderSeed::new(config.seed),
            (track_index as u64).wrapping_add(1),
        );
        let sr = f64::from(config.sample_rate_hz);

        let semitone_offset = (track_index % 48) as f64 + (rng.next_f64_unit() - 0.5) * 0.25;
        let base_freq_hz = (55.0 * 2.0_f64.powf(semitone_offset / 12.0)).clamp(50.0, 2_400.0);
        let initial_phase = rng.next_f64_unit();
        let phase_inc = base_freq_hz / sr;
        let harmonic_ratio = 2.0 + (track_index % 3) as f64;
        let harmonic_mix = 0.12 + rng.next_f64_unit() * 0.22;

        let pan = -0.92 + (1.84 * (track_index as f64) / ((REPLAY_CERT_TRACKS - 1) as f64));
        let (pan_l, pan_r) = equal_power_pan_gains(pan);
        let norm_gain = 0.65 / (config.active_tracks.max(1) as f64).sqrt();
        let hp_alpha = (sr / (sr + TAU * HP_CUTOFF_HZ)).clamp(0.5, 0.9999);
        let auto_params = TrackAutomationParams::from_rng(&mut rng, track_index);
        let denormal_period = 64 + ((track_index as u64) * 13) % 192;

        Self {
            initial_phase,
            phase: initial_phase,
            phase_inc,
            harmonic_ratio,
            harmonic_mix,
            pan_l,
            pan_r,
            norm_gain,
            lp_state: 0.0,
            hp_state: 0.0,
            hp_prev_in: 0.0,
            hp_alpha,
            auto_params,
            denormal_period,
        }
    }

    #[inline]
    fn reset(&mut self) {
        self.phase = self.initial_phase;
        self.lp_state = 0.0;
        self.hp_state = 0.0;
        self.hp_prev_in = 0.0;
    }

    #[inline]
    fn inject_state_hazard(&mut self, value: f32) {
        let v = f64::from(value);
        self.lp_state = v;
        self.hp_state = v;
        self.hp_prev_in = v;
        self.phase = v;
    }

    #[inline]
    fn process_sample(
        &mut self,
        sample_index: u64,
        sample_rate_hz: f64,
        enable_sweep: bool,
        inject_denormal_stress: bool,
    ) -> (f64, f64) {
        if !self.phase.is_finite() {
            self.phase = self.initial_phase;
        }
        self.lp_state = sanitize_and_flush_f64(self.lp_state);
        self.hp_state = sanitize_and_flush_f64(self.hp_state);
        self.hp_prev_in = sanitize_and_flush_f64(self.hp_prev_in);

        let fundamental = (TAU * self.phase).sin();
        let overtone = (TAU * self.phase * self.harmonic_ratio).sin();
        let mut osc = fundamental + self.harmonic_mix * overtone;

        self.phase += self.phase_inc;
        if self.phase >= 1.0 {
            self.phase -= self.phase.floor();
        } else if self.phase < 0.0 {
            self.phase = self.phase - self.phase.floor();
        }

        if inject_denormal_stress {
            let slot = sample_index % self.denormal_period.max(1);
            if slot < 16 {
                let sign = if (slot & 1) == 0 { 1.0 } else { -1.0 };
                osc = sign * SUBNORMAL_PROBE_F64;
            }
        }

        let gain = evaluate_track_gain(
            &self.auto_params,
            sample_index,
            sample_rate_hz,
            enable_sweep,
        );
        let cutoff = evaluate_track_cutoff_hz(
            &self.auto_params,
            sample_index,
            sample_rate_hz,
            enable_sweep,
        );
        let lp_alpha = one_pole_alpha(cutoff, sample_rate_hz);

        let gated = sanitize_and_flush_f64(osc * gain * self.norm_gain);
        self.lp_state = sanitize_and_flush_f64(self.lp_state + lp_alpha * (gated - self.lp_state));

        let hp_out = sanitize_and_flush_f64(
            self.hp_alpha * (self.hp_state + self.lp_state - self.hp_prev_in),
        );
        self.hp_prev_in = self.lp_state;
        self.hp_state = hp_out;

        let out_l = sanitize_and_flush_f64(hp_out * self.pan_l);
        let out_r = sanitize_and_flush_f64(hp_out * self.pan_r);
        (out_l, out_r)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoftCeilingGuard {
    envelope: f64,
    attack_coeff: f64,
    release_coeff: f64,
    ceiling: f64,
}

impl SoftCeilingGuard {
    pub fn new(sample_rate_hz: u32) -> Self {
        let sr = f64::from(sample_rate_hz.max(1));
        let attack_coeff = (1.0 - (-1.0 / (0.0005 * sr).max(1.0)).exp()).clamp(1e-4, 1.0);
        let release_coeff = (1.0 - (-1.0 / (0.045 * sr).max(1.0)).exp()).clamp(1e-5, 1.0);
        Self {
            envelope: 0.0,
            attack_coeff,
            release_coeff,
            ceiling: f64::from(REPLAY_CERT_CEILING_LINEAR),
        }
    }

    #[inline]
    pub fn reset(&mut self) {
        self.envelope = 0.0;
    }

    #[inline]
    pub fn process_stereo(&mut self, in_l: f64, in_r: f64) -> (f32, f32) {
        let clean_l = sanitize_and_flush_f64(in_l);
        let clean_r = sanitize_and_flush_f64(in_r);

        let level = clean_l.abs().max(clean_r.abs()).min(MAX_ENVELOPE_LEVEL);
        let env = sanitize_and_flush_f64(self.envelope).clamp(0.0, MAX_ENVELOPE_LEVEL);
        let coeff = if level > env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.envelope =
            sanitize_and_flush_f64(env + coeff * (level - env)).clamp(0.0, MAX_ENVELOPE_LEVEL);

        let gain = if self.envelope > SOFT_KNEE_THRESHOLD {
            let excess = self.envelope - SOFT_KNEE_THRESHOLD;
            let headroom = (self.ceiling - SOFT_KNEE_THRESHOLD).max(1e-3);
            let compressed = SOFT_KNEE_THRESHOLD + headroom * (excess / headroom).tanh();
            (compressed / self.envelope).clamp(0.0, 1.0)
        } else {
            1.0
        };

        let shaped_l = Self::soft_clip(clean_l * gain, self.ceiling);
        let shaped_r = Self::soft_clip(clean_r * gain, self.ceiling);

        let out_l = sanitize_and_clamp_f32(shaped_l as f32, REPLAY_CERT_CEILING_LINEAR);
        let out_r = sanitize_and_clamp_f32(shaped_r as f32, REPLAY_CERT_CEILING_LINEAR);
        (sanitize_and_flush_f32(out_l), sanitize_and_flush_f32(out_r))
    }

    #[inline]
    fn soft_clip(sample: f64, ceiling: f64) -> f64 {
        let clean = sanitize_and_flush_f64(sample);
        if clean.abs() <= SOFT_KNEE_THRESHOLD {
            return clean;
        }
        let sign = clean.signum();
        let excess = clean.abs() - SOFT_KNEE_THRESHOLD;
        let headroom = (ceiling - SOFT_KNEE_THRESHOLD).max(1e-3);
        let bounded = SOFT_KNEE_THRESHOLD + headroom * (excess / headroom).tanh();
        sign * bounded.min(ceiling)
    }
}

#[derive(Debug, Clone)]
pub struct Deterministic128TrackKernel {
    tracks: [CertTrackState; REPLAY_CERT_TRACKS],
    master_limiter: SoftCeilingGuard,
    sample_cursor: u64,
    active_tracks: usize,
    config: ReplayCertConfig,
}

impl Deterministic128TrackKernel {
    pub fn new(config: ReplayCertConfig) -> Result<Self, ReplayCertError> {
        config.validate()?;
        let tracks = std::array::from_fn(|idx| CertTrackState::new(idx, config));
        let master_limiter = SoftCeilingGuard::new(config.sample_rate_hz);
        Ok(Self {
            tracks,
            master_limiter,
            sample_cursor: 0,
            active_tracks: config.active_tracks,
            config,
        })
    }

    pub fn reset(&mut self) {
        self.sample_cursor = 0;
        self.master_limiter.reset();
        for track in &mut self.tracks {
            track.reset();
        }
    }

    pub const fn sample_cursor(&self) -> u64 {
        self.sample_cursor
    }

    pub const fn active_tracks(&self) -> usize {
        self.active_tracks
    }

    pub const fn config(&self) -> ReplayCertConfig {
        self.config
    }

    pub fn inject_track_state_hazard(&mut self, track_index: usize, value: f32) {
        if let Some(track) = self.tracks.get_mut(track_index) {
            track.inject_state_hazard(value);
        }
    }

    pub fn process_block_rt(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let frames = out_l.len().min(out_r.len());
        let sr = f64::from(self.config.sample_rate_hz);
        let enable_sweep = self.config.enable_automation_sweep;
        let inject_denormal = self.config.inject_denormal_stress;
        let track_count = self.active_tracks.min(REPLAY_CERT_TRACKS);

        for frame_idx in 0..frames {
            let sample_index = self.sample_cursor;
            let mut sum_l = 0.0_f64;
            let mut sum_r = 0.0_f64;

            for track in &mut self.tracks[..track_count] {
                let (tl, tr) =
                    track.process_sample(sample_index, sr, enable_sweep, inject_denormal);
                sum_l += tl;
                sum_r += tr;
            }

            let (final_l, final_r) = self.master_limiter.process_stereo(sum_l, sum_r);
            out_l[frame_idx] = final_l;
            out_r[frame_idx] = final_r;
            self.sample_cursor = self.sample_cursor.saturating_add(1);
        }
    }

    pub fn process_block_rt_with_hazards(
        &mut self,
        out_l: &mut [f32],
        out_r: &mut [f32],
        hazard_in_l: &[f32],
        hazard_in_r: &[f32],
    ) {
        let frames = out_l
            .len()
            .min(out_r.len())
            .min(hazard_in_l.len())
            .min(hazard_in_r.len());
        let sr = f64::from(self.config.sample_rate_hz);
        let enable_sweep = self.config.enable_automation_sweep;
        let inject_denormal = self.config.inject_denormal_stress;
        let track_count = self.active_tracks.min(REPLAY_CERT_TRACKS);

        for frame_idx in 0..frames {
            let sample_index = self.sample_cursor;
            let mut sum_l = f64::from(hazard_in_l[frame_idx]);
            let mut sum_r = f64::from(hazard_in_r[frame_idx]);

            for track in &mut self.tracks[..track_count] {
                let (tl, tr) =
                    track.process_sample(sample_index, sr, enable_sweep, inject_denormal);
                sum_l += tl;
                sum_r += tr;
            }

            let (final_l, final_r) = self.master_limiter.process_stereo(sum_l, sum_r);
            out_l[frame_idx] = final_l;
            out_r[frame_idx] = final_r;
            self.sample_cursor = self.sample_cursor.saturating_add(1);
        }
    }
}
