use std::ops::Range;

use unbound_daw_core::tuning_studio_bridge::{compute_project_tuning_table, table_to_freq_array};
use unbound_daw_core::tuning_system::{TuningError, TuningSystemState};

use crate::BLOCK_FRAMES;
use crate::microtonal_synth_dsp::{
    AdaptiveJustConfig, AdaptiveJustMode, AuditionTimbre, BeatMonitorSnapshot,
    DEFAULT_DRIFT_LIMIT_CENTS, DEFAULT_SMOOTH_MS, MAX_SMOOTH_MS, MIN_SMOOTH_MS,
    MicrotonalAuditionSynth, standard_12tet_table_hz,
};
use crate::smoother::{flush_denormal, param_key_hash};

const HASH_TIMBRE: u64 = param_key_hash("timbre");
const HASH_ADAPTIVE_MODE: u64 = param_key_hash("adaptive_mode");
const HASH_ADAPTIVE_DEPTH: u64 = param_key_hash("adaptive_depth");
const HASH_ADAPTIVE_SMOOTH_MS: u64 = param_key_hash("adaptive_smooth_ms");
const HASH_DRIFT_LIMIT_CENTS: u64 = param_key_hash("drift_limit_cents");
const HASH_REFERENCE_A4_HZ: u64 = param_key_hash("reference_a4_hz");
const HASH_MASTER_GAIN: u64 = param_key_hash("master_gain");
const HASH_BYPASS: u64 = param_key_hash("bypass");

#[inline]
fn sanitize_output_f32(sample: f32) -> f32 {
    if !sample.is_finite() {
        return 0.0;
    }
    let flushed = flush_denormal(f64::from(sample)) as f32;
    flushed.clamp(-2.0, 2.0)
}

#[must_use]
pub const fn audition_timbre_from_index(index: usize) -> AuditionTimbre {
    match index {
        0 => AuditionTimbre::PureSine,
        1 => AuditionTimbre::HarmonicOrgan,
        2 => AuditionTimbre::PluckedHarp,
        _ => AuditionTimbre::WarmEpiano,
    }
}

#[must_use]
pub const fn adaptive_mode_from_index(index: usize) -> AdaptiveJustMode {
    match index {
        0 => AdaptiveJustMode::Off,
        1 => AdaptiveJustMode::ClassicTriads,
        2 => AdaptiveJustMode::FullFiveLimit,
        _ => AdaptiveJustMode::SevenLimitNatural,
    }
}

pub struct MicrotonalTuningStudioProcessor {
    sample_rate_hz: f64,
    synth: MicrotonalAuditionSynth,
    adaptive_config: AdaptiveJustConfig,
    timbre: AuditionTimbre,
    reference_a4_hz: f64,
    master_gain: f32,
    bypass: bool,
    tuning_table_hz: [f64; 128],
    scratch_l: [f32; BLOCK_FRAMES],
    scratch_r: [f32; BLOCK_FRAMES],
}

impl std::fmt::Debug for MicrotonalTuningStudioProcessor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MicrotonalTuningStudioProcessor")
            .field("sample_rate_hz", &self.sample_rate_hz)
            .field("adaptive_config", &self.adaptive_config)
            .field("timbre", &self.timbre)
            .field("reference_a4_hz", &self.reference_a4_hz)
            .field("master_gain", &self.master_gain)
            .field("bypass", &self.bypass)
            .finish()
    }
}

impl Clone for MicrotonalTuningStudioProcessor {
    fn clone(&self) -> Self {
        let mut cloned = Self::new(self.sample_rate_hz);
        cloned.adaptive_config = self.adaptive_config;
        cloned.timbre = self.timbre;
        cloned.reference_a4_hz = self.reference_a4_hz;
        cloned.master_gain = self.master_gain;
        cloned.bypass = self.bypass;
        cloned.tuning_table_hz = self.tuning_table_hz;
        cloned.synth.set_tuning_table_hz(&cloned.tuning_table_hz);
        cloned.synth.set_adaptive_config(cloned.adaptive_config);
        cloned.synth.set_timbre(cloned.timbre);
        cloned
    }
}

impl MicrotonalTuningStudioProcessor {
    #[must_use]
    pub fn new(sample_rate_hz: f64) -> Self {
        let sr = if sample_rate_hz.is_finite() && sample_rate_hz > 0.0 {
            sample_rate_hz
        } else {
            48_000.0
        };
        let mut synth = MicrotonalAuditionSynth::new(sr);
        let tuning_table_hz = standard_12tet_table_hz(440.0);
        let adaptive_config = AdaptiveJustConfig {
            mode: AdaptiveJustMode::ClassicTriads,
            depth: 0.75,
            smooth_ms: DEFAULT_SMOOTH_MS,
            anchor_root_hz_drift_limit_cents: DEFAULT_DRIFT_LIMIT_CENTS,
        };
        let timbre = AuditionTimbre::HarmonicOrgan;
        let master_gain = 0.75_f32;
        synth.set_tuning_table_hz(&tuning_table_hz);
        synth.set_timbre(timbre);
        synth.set_master_gain(master_gain);
        synth.set_adaptive_config(adaptive_config);
        Self {
            sample_rate_hz: sr,
            synth,
            adaptive_config,
            timbre,
            reference_a4_hz: 440.0,
            master_gain,
            bypass: false,
            tuning_table_hz,
            scratch_l: [0.0; BLOCK_FRAMES],
            scratch_r: [0.0; BLOCK_FRAMES],
        }
    }

    #[must_use]
    pub fn new_boxed(sample_rate_hz: f64) -> Box<Self> {
        Box::new(Self::new(sample_rate_hz))
    }

    #[must_use]
    pub const fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    #[must_use]
    pub const fn reference_a4_hz(&self) -> f64 {
        self.reference_a4_hz
    }

    #[must_use]
    pub const fn tuning_table_hz(&self) -> &[f64; 128] {
        &self.tuning_table_hz
    }

    #[must_use]
    pub const fn adaptive_config(&self) -> AdaptiveJustConfig {
        self.adaptive_config
    }

    #[must_use]
    pub const fn timbre(&self) -> AuditionTimbre {
        self.timbre
    }

    pub fn set_tuning_table_hz(&mut self, freqs_hz: &[f64; 128]) {
        let fallback = standard_12tet_table_hz(self.reference_a4_hz);
        for (idx, dst) in self.tuning_table_hz.iter_mut().enumerate() {
            let hz = freqs_hz[idx];
            *dst = if hz.is_finite() && hz > 0.0 {
                hz.clamp(8.0, 24_000.0)
            } else {
                fallback[idx]
            };
        }
        self.synth.set_tuning_table_hz(&self.tuning_table_hz);
    }

    pub fn apply_core_state(&mut self, state: &TuningSystemState) -> Result<(), TuningError> {
        let table = compute_project_tuning_table(state)?;
        let freqs = table_to_freq_array(&table);
        self.reference_a4_hz = table.reference_freq_hz;
        self.set_tuning_table_hz(&freqs);
        let depth = if state.adaptive_just_enabled && state.adaptive_just_depth.is_finite() {
            state.adaptive_just_depth.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if !state.adaptive_just_enabled {
            self.adaptive_config.mode = AdaptiveJustMode::Off;
        } else if self.adaptive_config.mode == AdaptiveJustMode::Off {
            self.adaptive_config.mode = AdaptiveJustMode::ClassicTriads;
        }
        self.adaptive_config.depth = depth;
        self.synth.set_adaptive_config(self.adaptive_config);
        Ok(())
    }

    pub fn set_timbre(&mut self, timbre: AuditionTimbre) {
        self.timbre = timbre;
        self.synth.set_timbre(timbre);
    }

    pub fn set_adaptive_config(&mut self, config: AdaptiveJustConfig) {
        self.adaptive_config = config.sanitized();
        self.synth.set_adaptive_config(self.adaptive_config);
    }

    pub fn set_master_gain(&mut self, gain: f32) {
        self.master_gain = if gain.is_finite() {
            gain.clamp(0.0, 1.0)
        } else {
            0.75
        };
        self.synth.set_master_gain(self.master_gain);
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return true;
        }
        if param_hash == HASH_ADAPTIVE_DEPTH {
            self.adaptive_config.depth = (value as f32).clamp(0.0, 1.0);
            self.synth.set_adaptive_config(self.adaptive_config);
            true
        } else if param_hash == HASH_ADAPTIVE_SMOOTH_MS {
            self.adaptive_config.smooth_ms = (value as f32).clamp(MIN_SMOOTH_MS, MAX_SMOOTH_MS);
            self.synth.set_adaptive_config(self.adaptive_config);
            true
        } else if param_hash == HASH_DRIFT_LIMIT_CENTS {
            self.adaptive_config.anchor_root_hz_drift_limit_cents =
                (value as f32).clamp(0.0, 100.0);
            self.synth.set_adaptive_config(self.adaptive_config);
            true
        } else if param_hash == HASH_REFERENCE_A4_HZ {
            let clamped = value.clamp(380.0, 480.0);
            let ratio = clamped / self.reference_a4_hz;
            self.reference_a4_hz = clamped;
            if ratio.is_finite() && ratio > 0.0 {
                for hz in &mut self.tuning_table_hz {
                    *hz = (*hz * ratio).clamp(8.0, 24_000.0);
                }
                self.synth.set_tuning_table_hz(&self.tuning_table_hz);
            }
            true
        } else if param_hash == HASH_MASTER_GAIN {
            self.set_master_gain(value as f32);
            true
        } else if param_hash == HASH_BYPASS {
            self.bypass = value >= 0.5;
            true
        } else {
            false
        }
    }

    pub fn set_enum_index_by_hash(&mut self, param_hash: u64, index: usize) -> bool {
        if param_hash == HASH_TIMBRE {
            self.set_timbre(audition_timbre_from_index(index));
            true
        } else if param_hash == HASH_ADAPTIVE_MODE {
            self.adaptive_config.mode = adaptive_mode_from_index(index);
            self.synth.set_adaptive_config(self.adaptive_config);
            true
        } else {
            false
        }
    }

    pub fn note_on(&mut self, midi_key: u8, velocity: u8) {
        let vel = (f32::from(velocity.min(127)) / 127.0).clamp(0.0, 1.0);
        self.synth.note_on(midi_key.min(127), vel);
    }

    pub fn note_off(&mut self, midi_key: u8) {
        self.synth.note_off(midi_key.min(127));
    }

    pub fn all_notes_off(&mut self) {
        self.synth.all_notes_off();
    }

    #[must_use]
    pub fn active_voice_count(&self) -> usize {
        usize::from(self.synth.telemetry().active_voice_count)
    }

    #[must_use]
    pub fn telemetry_snapshot(&self) -> BeatMonitorSnapshot {
        self.synth.telemetry()
    }

    pub fn reset(&mut self) {
        self.synth = MicrotonalAuditionSynth::new(self.sample_rate_hz);
        self.synth.set_tuning_table_hz(&self.tuning_table_hz);
        self.synth.set_timbre(self.timbre);
        self.synth.set_master_gain(self.master_gain);
        self.synth.set_adaptive_config(self.adaptive_config);
        self.scratch_l.fill(0.0);
        self.scratch_r.fill(0.0);
    }

    pub fn process_range(&mut self, out_l: &mut [f64], out_r: &mut [f64], range: Range<usize>) {
        let max_len = out_l.len().min(out_r.len());
        let start = range.start.min(max_len);
        let end = range.end.min(max_len);
        if start >= end {
            return;
        }
        if self.bypass {
            for idx in start..end {
                out_l[idx] = 0.0;
                out_r[idx] = 0.0;
            }
            return;
        }
        let mut cursor = start;
        while cursor < end {
            let chunk = (end - cursor).min(BLOCK_FRAMES);
            self.scratch_l[..chunk].fill(0.0);
            self.scratch_r[..chunk].fill(0.0);
            self.synth
                .process_block(&mut self.scratch_l[..chunk], &mut self.scratch_r[..chunk]);
            for i in 0..chunk {
                out_l[cursor + i] = f64::from(sanitize_output_f32(self.scratch_l[i]));
                out_r[cursor + i] = f64::from(sanitize_output_f32(self.scratch_r[i]));
            }
            cursor += chunk;
        }
    }

    pub fn process_range_f32(&mut self, out_l: &mut [f32], out_r: &mut [f32], range: Range<usize>) {
        let max_len = out_l.len().min(out_r.len());
        let start = range.start.min(max_len);
        let end = range.end.min(max_len);
        if start >= end {
            return;
        }
        if self.bypass {
            out_l[start..end].fill(0.0);
            out_r[start..end].fill(0.0);
            return;
        }
        let mut cursor = start;
        while cursor < end {
            let chunk = (end - cursor).min(BLOCK_FRAMES);
            let dst_l = &mut out_l[cursor..cursor + chunk];
            let dst_r = &mut out_r[cursor..cursor + chunk];
            dst_l.fill(0.0);
            dst_r.fill(0.0);
            self.synth.process_block(dst_l, dst_r);
            for i in 0..chunk {
                dst_l[i] = sanitize_output_f32(dst_l[i]);
                dst_r[i] = sanitize_output_f32(dst_r[i]);
            }
            cursor += chunk;
        }
    }

    #[must_use]
    pub fn process_offline_stereo(
        &mut self,
        events: &[(usize, bool, u8, u8)],
        total_frames: usize,
    ) -> (Vec<f32>, Vec<f32>) {
        let mut out_l = vec![0.0_f32; total_frames];
        let mut out_r = vec![0.0_f32; total_frames];
        let mut cursor = 0_usize;
        let mut ev_idx = 0_usize;
        while cursor < total_frames {
            while ev_idx < events.len() && events[ev_idx].0 <= cursor {
                let (_, is_on, key, vel) = events[ev_idx];
                if is_on {
                    self.note_on(key, vel);
                } else {
                    self.note_off(key);
                }
                ev_idx += 1;
            }
            let next_ev = if ev_idx < events.len() {
                events[ev_idx].0.min(total_frames)
            } else {
                total_frames
            };
            let end = next_ev.max(cursor + 1).min(total_frames);
            self.process_range_f32(&mut out_l, &mut out_r, cursor..end);
            cursor = end;
        }
        (out_l, out_r)
    }
}
