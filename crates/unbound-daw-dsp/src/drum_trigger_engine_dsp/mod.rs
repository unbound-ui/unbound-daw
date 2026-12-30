pub mod bleed_gate;
pub mod multiband_detector;
pub mod phase_aligner;
pub mod sample_voice_pool;
pub mod telemetry;

#[cfg(test)]
mod tests;

pub use bleed_gate::{
    BleedGateConfig, BleedGateDecision, MAX_AUX_BLEED_CHANNELS, SuppressedBleedGate,
};
pub use multiband_detector::{
    BAND_COUNT, DB_FLOOR, DetectorFrame, DualEnvelopeFollower, LINEAR_FLOOR, MAX_SAMPLE_RATE_HZ,
    MIN_SAMPLE_RATE_HZ, MultibandDetectorConfig, MultibandTransientDetector, db_to_linear,
    linear_to_db, ms_to_coeff, sanitize_f32, sanitize_f64,
};
pub use phase_aligner::{
    DEFAULT_PHASE_CORRELATION_WINDOW, FarrowLagrangeDelayLine, MAX_PHASE_SEARCH_SAMPLES,
    PHASE_RING_BUFFER_LEN, PhaseAlignConfig, PhaseAlignMode, PhaseAligner, PhaseEstimate,
};
pub use sample_voice_pool::{
    MAX_ACTIVE_VOICES, MAX_RR_VARIATIONS, MAX_STEAL_TAILS, MAX_TRIGGER_SLOTS, MAX_VELOCITY_LAYERS,
    SLOT_SMOOTH_TAU_MS, SampleBuffer, SampleVoicePool, TriggerRoundRobinMode, TriggerSlotConfig,
    VOICE_STEAL_FADE_MS, hermite_interpolate,
};
pub use telemetry::{
    DrumTriggerTelemetryFrame, TELEMETRY_HIT_RING_CAPACITY, TELEMETRY_SLOT_COUNT,
    TELEMETRY_WAVEFORM_BUCKETS, TelemetryHitMarker,
};

use crate::RenderSeed;
use crate::smoother::{ParamSmoother, flush_denormal};
use thiserror::Error;

pub const DEFAULT_PARAM_SMOOTH_TAU_MS: f64 = 10.0;
pub const WAVEFORM_BUCKET_STRIDE: usize = 64;

#[derive(Debug, Error, Clone, PartialEq)]
pub enum DrumTriggerError {
    #[error("invalid sample rate {sample_rate_hz} Hz")]
    InvalidSampleRate { sample_rate_hz: f64 },
    #[error("invalid slot index {slot_index} (max {max})")]
    InvalidSlotIndex { slot_index: usize, max: usize },
    #[error("invalid velocity layer index {layer_index} (max {max})")]
    InvalidVelocityLayerIndex { layer_index: usize, max: usize },
    #[error("invalid velocity range {min_velocity}..={max_velocity}")]
    InvalidVelocityRange { min_velocity: u8, max_velocity: u8 },
    #[error("invalid round-robin index {rr_index} (max {max})")]
    InvalidRoundRobinIndex { rr_index: usize, max: usize },
    #[error("empty sample buffer is not allowed")]
    EmptySampleBuffer,
    #[error("buffer length mismatch: input={input_len}, out_l={out_l_len}, out_r={out_r_len}")]
    BufferLengthMismatch {
        input_len: usize,
        out_l_len: usize,
        out_r_len: usize,
    },
    #[error("aux sidechain channel {channel_index} length {aux_len} != input length {input_len}")]
    AuxBufferLengthMismatch {
        channel_index: usize,
        aux_len: usize,
        input_len: usize,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrumTriggerEngineConfig {
    pub sample_rate_hz: f64,
    pub seed: RenderSeed,
    pub detector: MultibandDetectorConfig,
    pub bleed_gate: BleedGateConfig,
    pub phase_align: PhaseAlignConfig,
    pub dry_wet_mix: f64,
    pub dynamics_preserve: f64,
    pub master_polarity_inverted: bool,
    pub output_gain_db: f64,
}

impl Default for DrumTriggerEngineConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            seed: RenderSeed::new(0xD704_7140_2026_0001),
            detector: MultibandDetectorConfig::default(),
            bleed_gate: BleedGateConfig::default(),
            phase_align: PhaseAlignConfig::default(),
            dry_wet_mix: 0.5,
            dynamics_preserve: 0.85,
            master_polarity_inverted: false,
            output_gain_db: 0.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DrumTriggerEngine {
    sample_rate_hz: f64,
    config: DrumTriggerEngineConfig,
    detector: MultibandTransientDetector,
    bleed_gate: SuppressedBleedGate,
    phase_aligner: PhaseAligner,
    voice_pool: SampleVoicePool,
    dry_wet_smoother: ParamSmoother,
    dynamics_smoother: ParamSmoother,
    output_gain_smoother: ParamSmoother,
    telemetry: DrumTriggerTelemetryFrame,
    sample_cursor: u64,
    bucket_min: f32,
    bucket_max: f32,
    bucket_count: usize,
}

impl DrumTriggerEngine {
    pub fn new(config: DrumTriggerEngineConfig) -> Result<Self, DrumTriggerError> {
        if !config.sample_rate_hz.is_finite()
            || config.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || config.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DrumTriggerError::InvalidSampleRate {
                sample_rate_hz: config.sample_rate_hz,
            });
        }
        let sr = config.sample_rate_hz;
        let dry_wet = sanitize_f64(config.dry_wet_mix).clamp(0.0, 1.0);
        let dyn_p = sanitize_f64(config.dynamics_preserve).clamp(0.0, 1.0);
        let out_gain = db_to_linear(config.output_gain_db.clamp(-60.0, 12.0));

        Ok(Self {
            sample_rate_hz: sr,
            config,
            detector: MultibandTransientDetector::new(sr, config.detector),
            bleed_gate: SuppressedBleedGate::new(sr, config.bleed_gate),
            phase_aligner: PhaseAligner::new(sr, config.phase_align),
            voice_pool: SampleVoicePool::new(sr, config.seed),
            dry_wet_smoother: ParamSmoother::new(dry_wet, DEFAULT_PARAM_SMOOTH_TAU_MS, sr),
            dynamics_smoother: ParamSmoother::new(dyn_p, DEFAULT_PARAM_SMOOTH_TAU_MS, sr),
            output_gain_smoother: ParamSmoother::new(out_gain, DEFAULT_PARAM_SMOOTH_TAU_MS, sr),
            telemetry: DrumTriggerTelemetryFrame::default(),
            sample_cursor: 0,
            bucket_min: 0.0,
            bucket_max: 0.0,
            bucket_count: 0,
        })
    }

    pub fn reset(&mut self) {
        self.detector.reset();
        self.bleed_gate.reset();
        self.phase_aligner.reset();
        self.voice_pool.reset();
        self.dry_wet_smoother
            .reset(sanitize_f64(self.config.dry_wet_mix).clamp(0.0, 1.0));
        self.dynamics_smoother
            .reset(sanitize_f64(self.config.dynamics_preserve).clamp(0.0, 1.0));
        self.output_gain_smoother
            .reset(db_to_linear(self.config.output_gain_db.clamp(-60.0, 12.0)));
        self.telemetry.reset();
        self.sample_cursor = 0;
        self.bucket_min = 0.0;
        self.bucket_max = 0.0;
        self.bucket_count = 0;
    }

    pub const fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn set_detector_config(&mut self, config: MultibandDetectorConfig) {
        self.config.detector = config;
        self.detector.set_config(config);
    }

    pub fn set_bleed_gate_config(&mut self, config: BleedGateConfig) {
        self.config.bleed_gate = config;
        self.bleed_gate.set_config(config);
    }

    pub fn set_phase_align_config(&mut self, config: PhaseAlignConfig) {
        self.config.phase_align = config;
        self.phase_aligner.set_config(config);
    }

    pub fn set_dry_wet_mix(&mut self, mix: f64) {
        let clamped = sanitize_f64(mix).clamp(0.0, 1.0);
        self.config.dry_wet_mix = clamped;
        self.dry_wet_smoother.set_target(clamped);
    }

    pub fn set_dynamics_preserve(&mut self, dynamics_preserve: f64) {
        let clamped = sanitize_f64(dynamics_preserve).clamp(0.0, 1.0);
        self.config.dynamics_preserve = clamped;
        self.dynamics_smoother.set_target(clamped);
    }

    pub fn set_master_polarity_inverted(&mut self, inverted: bool) {
        self.config.master_polarity_inverted = inverted;
    }

    pub fn set_output_gain_db(&mut self, gain_db: f64) {
        let clamped = sanitize_f64(gain_db).clamp(-60.0, 12.0);
        self.config.output_gain_db = clamped;
        self.output_gain_smoother.set_target(db_to_linear(clamped));
    }

    pub fn set_slot_config(
        &mut self,
        slot_index: usize,
        config: TriggerSlotConfig,
    ) -> Result<(), DrumTriggerError> {
        if self.voice_pool.set_slot_config(slot_index, config) {
            Ok(())
        } else {
            Err(DrumTriggerError::InvalidSlotIndex {
                slot_index,
                max: MAX_TRIGGER_SLOTS - 1,
            })
        }
    }

    pub fn configure_velocity_layer(
        &mut self,
        slot_index: usize,
        layer_index: usize,
        min_velocity: u8,
        max_velocity: u8,
    ) -> Result<(), DrumTriggerError> {
        if slot_index >= MAX_TRIGGER_SLOTS {
            return Err(DrumTriggerError::InvalidSlotIndex {
                slot_index,
                max: MAX_TRIGGER_SLOTS - 1,
            });
        }
        if layer_index >= MAX_VELOCITY_LAYERS {
            return Err(DrumTriggerError::InvalidVelocityLayerIndex {
                layer_index,
                max: MAX_VELOCITY_LAYERS - 1,
            });
        }
        if min_velocity == 0 || max_velocity > 127 || min_velocity > max_velocity {
            return Err(DrumTriggerError::InvalidVelocityRange {
                min_velocity,
                max_velocity,
            });
        }
        self.voice_pool.configure_velocity_layer(
            slot_index,
            layer_index,
            min_velocity,
            max_velocity,
        );
        Ok(())
    }

    pub fn load_slot_sample(
        &mut self,
        slot_index: usize,
        layer_index: usize,
        rr_index: usize,
        buffer: SampleBuffer,
    ) -> Result<usize, DrumTriggerError> {
        if slot_index >= MAX_TRIGGER_SLOTS {
            return Err(DrumTriggerError::InvalidSlotIndex {
                slot_index,
                max: MAX_TRIGGER_SLOTS - 1,
            });
        }
        if layer_index >= MAX_VELOCITY_LAYERS {
            return Err(DrumTriggerError::InvalidVelocityLayerIndex {
                layer_index,
                max: MAX_VELOCITY_LAYERS - 1,
            });
        }
        if rr_index >= MAX_RR_VARIATIONS {
            return Err(DrumTriggerError::InvalidRoundRobinIndex {
                rr_index,
                max: MAX_RR_VARIATIONS - 1,
            });
        }
        if buffer.is_empty() {
            return Err(DrumTriggerError::EmptySampleBuffer);
        }
        self.voice_pool
            .load_slot_sample(slot_index, layer_index, rr_index, buffer)
            .ok_or(DrumTriggerError::EmptySampleBuffer)
    }

    pub fn telemetry(&self) -> DrumTriggerTelemetryFrame {
        self.telemetry
    }

    pub const fn voice_pool(&self) -> &SampleVoicePool {
        &self.voice_pool
    }

    pub const fn phase_aligner(&self) -> &PhaseAligner {
        &self.phase_aligner
    }

    pub fn process_block(
        &mut self,
        target_mono: &[f32],
        aux_sidechains: &[&[f32]],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(), DrumTriggerError> {
        let frames = target_mono.len();
        if out_l.len() != frames || out_r.len() != frames {
            return Err(DrumTriggerError::BufferLengthMismatch {
                input_len: frames,
                out_l_len: out_l.len(),
                out_r_len: out_r.len(),
            });
        }
        let aux_count = aux_sidechains.len().min(MAX_AUX_BLEED_CHANNELS);
        for (ch, slice) in aux_sidechains.iter().take(aux_count).enumerate() {
            if slice.len() != frames {
                return Err(DrumTriggerError::AuxBufferLengthMismatch {
                    channel_index: ch,
                    aux_len: slice.len(),
                    input_len: frames,
                });
            }
        }

        let master_pol = if self.config.master_polarity_inverted {
            -1.0
        } else {
            1.0
        };
        let mut last_band_energies = self.telemetry.band_energies_db;
        let mut last_bleed_floor = self.telemetry.bleed_floor_db;

        for i in 0..frames {
            let dry_raw = target_mono[i];
            let dry = sanitize_f32(dry_raw);
            self.phase_aligner.push_dry_sample(dry as f32);

            let det = self.detector.process_sample(dry as f32);
            last_band_energies = det.band_energies_db;

            let mut aux_frame = [0.0_f32; MAX_AUX_BLEED_CHANNELS];
            for ch in 0..aux_count {
                aux_frame[ch] = aux_sidechains[ch][i];
            }

            let gate_decision = self.bleed_gate.process_sample(
                det.peak_db,
                &det.band_fast_env,
                &aux_frame,
                aux_count,
                det.candidate_trigger,
            );
            last_bleed_floor = gate_decision.bleed_floor_db;

            let dyn_p = self.dynamics_smoother.next();
            if gate_decision.triggered {
                self.detector.notify_trigger_accepted(det.peak_db);
                self.phase_aligner.schedule_capture();
                let vel = peak_db_to_midi_velocity(det.peak_db);
                let advance = self.phase_aligner.voice_start_advance_samples();
                self.voice_pool.trigger_hit(vel, dyn_p, advance);
                self.telemetry.push_hit(TelemetryHitMarker {
                    sample_pos: self.sample_cursor,
                    peak_dbfs: det.peak_db as f32,
                    velocity: vel,
                    suppressed_by_bleed: false,
                    bleed_confidence: gate_decision.bleed_confidence,
                    estimated_lag_samples: self.phase_aligner.current_lag_samples() as f32,
                });
            } else if gate_decision.suppressed {
                let vel = peak_db_to_midi_velocity(det.peak_db);
                self.telemetry.push_hit(TelemetryHitMarker {
                    sample_pos: self.sample_cursor,
                    peak_dbfs: det.peak_db as f32,
                    velocity: vel,
                    suppressed_by_bleed: true,
                    bleed_confidence: gate_decision.bleed_confidence,
                    estimated_lag_samples: self.phase_aligner.current_lag_samples() as f32,
                });
            }

            let attack_ref = self.voice_pool.primary_attack_slice();
            let _ = self.phase_aligner.step_capture_and_align(attack_ref);

            let (raw_wet_l, raw_wet_r) = self.voice_pool.process_sample();
            let (aligned_wet_l, aligned_wet_r) = self
                .phase_aligner
                .process_wet_stereo(raw_wet_l, raw_wet_r, dry);

            let mix = self.dry_wet_smoother.next();
            let out_gain = self.output_gain_smoother.next();

            let mixed_l =
                flush_denormal(((1.0 - mix) * dry + mix * aligned_wet_l * master_pol) * out_gain);
            let mixed_r =
                flush_denormal(((1.0 - mix) * dry + mix * aligned_wet_r * master_pol) * out_gain);

            out_l[i] = mixed_l as f32;
            out_r[i] = mixed_r as f32;

            let dry_f32 = dry as f32;
            if self.bucket_count == 0 {
                self.bucket_min = dry_f32;
                self.bucket_max = dry_f32;
            } else {
                if dry_f32 < self.bucket_min {
                    self.bucket_min = dry_f32;
                }
                if dry_f32 > self.bucket_max {
                    self.bucket_max = dry_f32;
                }
            }
            self.bucket_count += 1;
            if self.bucket_count >= WAVEFORM_BUCKET_STRIDE {
                self.telemetry
                    .push_waveform_bucket(self.bucket_min, self.bucket_max);
                self.bucket_count = 0;
            }

            self.sample_cursor = self.sample_cursor.saturating_add(1);
        }

        self.telemetry.sample_cursor = self.sample_cursor;
        self.telemetry.band_energies_db = last_band_energies;
        self.telemetry.bleed_floor_db = last_bleed_floor;
        self.telemetry.phase_correlation = self.phase_aligner.phase_correlation();
        self.telemetry.estimated_lag_samples = self.phase_aligner.current_lag_samples() as f32;
        self.telemetry.phase_locked = self.phase_aligner.phase_locked();
        self.telemetry.slot_levels_db = self.voice_pool.slot_levels_db();
        self.telemetry.slot_active_velocity_layer = self.voice_pool.slot_active_velocity_layers();
        self.telemetry.slot_active_rr_index = self.voice_pool.slot_active_rr_indices();
        self.telemetry.active_voice_count = self.voice_pool.active_voice_count();

        Ok(())
    }

    pub fn process_offline(
        &mut self,
        target_mono: &[f32],
        aux_sidechains: &[&[f32]],
    ) -> Result<(Vec<f32>, Vec<f32>), DrumTriggerError> {
        let len = target_mono.len();
        let mut out_l = vec![0.0_f32; len];
        let mut out_r = vec![0.0_f32; len];
        self.process_block(target_mono, aux_sidechains, &mut out_l, &mut out_r)?;
        Ok((out_l, out_r))
    }
}

#[inline]
fn peak_db_to_midi_velocity(peak_db: f64) -> u8 {
    let clamped = sanitize_f64(peak_db).clamp(-60.0, 0.0);
    let norm = (clamped + 60.0) / 60.0;
    let vel = (1.0 + norm * 126.0).round() as i32;
    vel.clamp(1, 127) as u8
}
