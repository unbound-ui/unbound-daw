use std::f64::consts::TAU;

use crate::numeric_stability::sanitize_and_flush_f32;
use crate::smoother::{ParamSmoother, flush_denormal};
use crate::{BLOCK_FRAMES, DeterministicRng, RenderSeed};

use super::formant_shaper::FormantShaper;
use super::grain_pool::{GrainPool, GrainSpawnSpec};
use super::mod_eval::{ModMatrixEvaluator, ModSlotSpec};
use super::telemetry::{
    GRANMORPH_FORMANT_BANDS, GRANMORPH_FRAME_SAMPLES, GRANMORPH_MACRO_COUNT, GRANMORPH_MOD_SLOTS,
    GRANMORPH_WAVETABLE_FRAMES, GranMorphTelemetrySnapshot,
};
use super::window_lut::{GrainWindowKind, WindowLutBank};

pub const GRANMORPH_NORM_TAU_MS: f64 = 12.0;
pub const GRANMORPH_MAX_VOICES: usize = 8;
const FORMANT_UPDATE_STRIDE: u64 = 16;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GranularMorphDspConfig {
    pub sample_rate: f64,
    pub seed: RenderSeed,
    pub base_midi_note: u8,
    pub default_gain: f32,
}

impl Default for GranularMorphDspConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            seed: RenderSeed::new(0x4752_414E_4D4F_5250),
            base_midi_note: 60,
            default_gain: 0.85,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GranularMorphParamBlock {
    pub wavetable_pos: f32,
    pub density_hz: f32,
    pub grain_size_ms: f32,
    pub position_spray: f32,
    pub pitch_semitones: f32,
    pub pitch_spray_cents: f32,
    pub pan_spread: f32,
    pub reverse_prob: f32,
    pub window_kind: GrainWindowKind,
    pub window_shape: f32,
    pub formant_enabled: bool,
    pub formant_shift_semitones: f32,
    pub formant_preserve_strength: f32,
    pub energy_norm_strength: f32,
    pub output_gain: f32,
    pub aftertouch: f32,
    pub lfo_rates_hz: [f32; 2],
    pub macros: [f32; GRANMORPH_MACRO_COUNT],
    pub mod_slots: [ModSlotSpec; GRANMORPH_MOD_SLOTS],
}

impl Default for GranularMorphParamBlock {
    fn default() -> Self {
        Self {
            wavetable_pos: 0.25,
            density_hz: 24.0,
            grain_size_ms: 140.0,
            position_spray: 0.08,
            pitch_semitones: 0.0,
            pitch_spray_cents: 6.0,
            pan_spread: 0.45,
            reverse_prob: 0.0,
            window_kind: GrainWindowKind::Hann,
            window_shape: 0.5,
            formant_enabled: false,
            formant_shift_semitones: 0.0,
            formant_preserve_strength: 0.85,
            energy_norm_strength: 1.0,
            output_gain: 0.85,
            aftertouch: 0.0,
            lfo_rates_hz: [0.6, 1.8],
            macros: [0.0; GRANMORPH_MACRO_COUNT],
            mod_slots: [ModSlotSpec::default(); GRANMORPH_MOD_SLOTS],
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct ActiveNoteSlot {
    active: bool,
    midi_note: u8,
    velocity: f64,
    order: u64,
}

#[derive(Debug, Clone)]
pub struct GranularMorphSynthEngine {
    sample_rate: f64,
    rng: DeterministicRng,
    window_luts: WindowLutBank,
    wavetable_data: Vec<f32>,
    formant_envelopes: Vec<[f32; GRANMORPH_FORMANT_BANDS]>,
    grain_pool: GrainPool,
    formant_shaper: FormantShaper,
    mod_eval: ModMatrixEvaluator,
    energy_smoother: ParamSmoother,
    gain_smoother: ParamSmoother,
    spawn_phase: f64,
    sample_clock: u64,
    note_order_counter: u64,
    notes: [ActiveNoteSlot; GRANMORPH_MAX_VOICES],
    current_midi_note: u8,
    current_velocity: f64,
    gate_open: bool,
    last_norm_gain: f64,
    last_frame_idx: f64,
    last_mod_readings: [f32; GRANMORPH_MOD_SLOTS],
}

impl GranularMorphSynthEngine {
    pub fn new(sample_rate: f64, seed: RenderSeed) -> Self {
        let config = GranularMorphDspConfig {
            sample_rate,
            seed,
            ..GranularMorphDspConfig::default()
        };
        Self::from_config(config)
    }

    pub fn from_config(config: GranularMorphDspConfig) -> Self {
        let sr = if config.sample_rate.is_finite() {
            config.sample_rate.clamp(8_000.0, 384_000.0)
        } else {
            48_000.0
        };
        let mut wavetable_data =
            vec![0.0_f32; GRANMORPH_WAVETABLE_FRAMES * GRANMORPH_FRAME_SAMPLES];
        let mut formant_envelopes =
            vec![[0.5_f32; GRANMORPH_FORMANT_BANDS]; GRANMORPH_WAVETABLE_FRAMES];
        populate_default_wavetable(&mut wavetable_data, &mut formant_envelopes);

        let default_gain = if config.default_gain.is_finite() {
            f64::from(config.default_gain).clamp(0.0, 2.0)
        } else {
            0.85
        };

        Self {
            sample_rate: sr,
            rng: DeterministicRng::from_seed(config.seed),
            window_luts: WindowLutBank::new(),
            wavetable_data,
            formant_envelopes,
            grain_pool: GrainPool::new(sr),
            formant_shaper: FormantShaper::new(sr),
            mod_eval: ModMatrixEvaluator::new(sr),
            energy_smoother: ParamSmoother::new(1.0, GRANMORPH_NORM_TAU_MS, sr),
            gain_smoother: ParamSmoother::new(default_gain, 5.0, sr),
            spawn_phase: 1.0,
            sample_clock: 0,
            note_order_counter: 0,
            notes: [ActiveNoteSlot::default(); GRANMORPH_MAX_VOICES],
            current_midi_note: config.base_midi_note.min(127),
            current_velocity: 0.8,
            gate_open: true,
            last_norm_gain: 1.0,
            last_frame_idx: 0.0,
            last_mod_readings: [0.0; GRANMORPH_MOD_SLOTS],
        }
    }

    pub fn load_wavetable_frame(
        &mut self,
        frame_idx: usize,
        samples: &[f32; GRANMORPH_FRAME_SAMPLES],
        formant_env: &[f32; GRANMORPH_FORMANT_BANDS],
    ) {
        if frame_idx >= GRANMORPH_WAVETABLE_FRAMES {
            return;
        }
        let base = frame_idx * GRANMORPH_FRAME_SAMPLES;
        let dst = &mut self.wavetable_data[base..base + GRANMORPH_FRAME_SAMPLES];
        for (out_s, &in_s) in dst.iter_mut().zip(samples.iter()) {
            *out_s = sanitize_and_flush_f32(in_s).clamp(-4.0, 4.0);
        }
        let dst_env = &mut self.formant_envelopes[frame_idx];
        for (out_b, &in_b) in dst_env.iter_mut().zip(formant_env.iter()) {
            *out_b = sanitize_and_flush_f32(in_b).clamp(0.0, 8.0);
        }
    }

    pub fn note_on(&mut self, midi_note: u8, velocity: f32) {
        let clamped_note = midi_note.min(127);
        let safe_vel = if velocity.is_finite() {
            f64::from(velocity).clamp(0.0, 1.0)
        } else {
            0.0
        };
        if safe_vel <= 1e-6 {
            self.note_off(clamped_note);
            return;
        }
        self.note_order_counter = self.note_order_counter.saturating_add(1);
        let order = self.note_order_counter;

        let mut target_idx = None;
        for (idx, slot) in self.notes.iter().enumerate() {
            if slot.active && slot.midi_note == clamped_note {
                target_idx = Some(idx);
                break;
            }
        }
        if target_idx.is_none() {
            for (idx, slot) in self.notes.iter().enumerate() {
                if !slot.active {
                    target_idx = Some(idx);
                    break;
                }
            }
        }
        let slot_idx = match target_idx {
            Some(idx) => idx,
            None => {
                let mut oldest_idx = 0_usize;
                let mut oldest_order = u64::MAX;
                for (idx, slot) in self.notes.iter().enumerate() {
                    if slot.order < oldest_order {
                        oldest_order = slot.order;
                        oldest_idx = idx;
                    }
                }
                oldest_idx
            }
        };
        self.notes[slot_idx] = ActiveNoteSlot {
            active: true,
            midi_note: clamped_note,
            velocity: safe_vel,
            order,
        };
        self.current_midi_note = clamped_note;
        self.current_velocity = safe_vel;
        self.gate_open = true;
        self.mod_eval.note_on();
    }

    pub fn note_off(&mut self, midi_note: u8) {
        let clamped_note = midi_note.min(127);
        for slot in &mut self.notes {
            if slot.active && slot.midi_note == clamped_note {
                slot.active = false;
            }
        }
        let mut latest_idx = None;
        let mut latest_order = 0_u64;
        for (idx, slot) in self.notes.iter().enumerate() {
            if slot.active && slot.order >= latest_order {
                latest_order = slot.order;
                latest_idx = Some(idx);
            }
        }
        if let Some(idx) = latest_idx {
            self.current_midi_note = self.notes[idx].midi_note;
            self.current_velocity = self.notes[idx].velocity;
            self.gate_open = true;
        } else {
            self.gate_open = false;
            self.mod_eval.note_off();
        }
    }

    pub fn voice_steal_count(&self) -> u64 {
        self.grain_pool.steal_count()
    }

    pub fn window_luts(&self) -> &WindowLutBank {
        &self.window_luts
    }

    pub fn process_block(
        &mut self,
        params: &GranularMorphParamBlock,
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> GranMorphTelemetrySnapshot {
        let frames = out_left.len().min(out_right.len());
        let base_wt_pos = sanitize_f32(params.wavetable_pos, 0.0, 1.0, 0.0);
        let base_density = sanitize_f32(params.density_hz, 0.5, 250.0, 20.0);
        let base_grain_ms = sanitize_f32(params.grain_size_ms, 5.0, 500.0, 120.0);
        let base_pos_spray = sanitize_f32(params.position_spray, 0.0, 1.0, 0.0);
        let base_pitch_st = sanitize_f32(params.pitch_semitones, -36.0, 36.0, 0.0);
        let base_pitch_spray = sanitize_f32(params.pitch_spray_cents, 0.0, 200.0, 0.0);
        let base_pan_spread = sanitize_f32(params.pan_spread, 0.0, 1.0, 0.0);
        let base_reverse_prob = sanitize_f32(params.reverse_prob, 0.0, 1.0, 0.0);
        let base_win_shape = sanitize_f32(params.window_shape, 0.0, 1.0, 0.5);
        let base_formant_st = sanitize_f32(params.formant_shift_semitones, -24.0, 24.0, 0.0);
        let base_formant_strength = if params.formant_enabled {
            sanitize_f32(params.formant_preserve_strength, 0.0, 1.0, 0.85)
        } else {
            0.0
        };
        let norm_strength = sanitize_f32(params.energy_norm_strength, 0.0, 1.0, 1.0);
        let target_gain = sanitize_f32(params.output_gain, 0.0, 2.0, 0.85);
        let aftertouch = sanitize_f32(params.aftertouch, 0.0, 1.0, 0.0);

        self.gain_smoother.set_target(target_gain);

        for frame in 0..frames {
            let mods = self.mod_eval.tick_and_evaluate(
                &params.macros,
                &params.mod_slots,
                params.lfo_rates_hz,
                self.current_velocity,
                aftertouch,
                &mut self.rng,
            );
            self.last_mod_readings = mods.slot_readings;

            let wt_pos = (base_wt_pos + mods.wavetable_pos).clamp(0.0, 1.0);
            let density = (base_density + mods.grain_density * 120.0).clamp(0.5, 250.0);
            let grain_ms = (base_grain_ms + mods.grain_size * 200.0).clamp(5.0, 500.0);
            let pos_spray = (base_pos_spray + mods.position_spray).clamp(0.0, 1.0);
            let pitch_st = (base_pitch_st + mods.pitch_offset * 24.0).clamp(-36.0, 36.0);
            let win_shape = (base_win_shape + mods.window_shape).clamp(0.0, 1.0);
            let formant_st = (base_formant_st + mods.formant_shift * 24.0).clamp(-24.0, 24.0);
            let pan_spread = (base_pan_spread + mods.pan_spread).clamp(0.0, 1.0);

            let formant_ratio = (2.0_f64).powf(formant_st / 12.0);
            let frame_pos = wt_pos * ((GRANMORPH_WAVETABLE_FRAMES - 1) as f64);
            self.last_frame_idx = frame_pos;

            if self.sample_clock.is_multiple_of(FORMANT_UPDATE_STRIDE) {
                let fa = (frame_pos.floor() as usize).min(GRANMORPH_WAVETABLE_FRAMES - 1);
                let fb = (fa + 1).min(GRANMORPH_WAVETABLE_FRAMES - 1);
                let ff = frame_pos - (fa as f64);
                self.formant_shaper.update_from_envelope(
                    &self.formant_envelopes[fa],
                    &self.formant_envelopes[fb],
                    ff,
                    formant_ratio,
                );
            }

            if self.gate_open {
                self.spawn_phase += density / self.sample_rate;
                if self.spawn_phase >= 1.0 {
                    self.spawn_phase -= self.spawn_phase.floor();
                    let spray_delta = self.rng.next_f64_bipolar() * 0.5 * pos_spray;
                    let grain_pos = (wt_pos + spray_delta).clamp(0.0, 1.0);
                    let pitch_jitter_st = (self.rng.next_f64_bipolar() * base_pitch_spray) / 100.0;
                    let note_offset_st = f64::from(self.current_midi_note) - 60.0;
                    let total_st = note_offset_st + pitch_st + pitch_jitter_st;
                    let pitch_ratio = (2.0_f64).powf(total_st / 12.0);
                    let pan = self.rng.next_f64_bipolar() * pan_spread;
                    let reverse = self.rng.next_f64_unit() < base_reverse_prob;
                    let start_phase = self.rng.next_f64_unit();
                    let duration_samples =
                        ((grain_ms * 0.001 * self.sample_rate).round() as u32).max(16);

                    self.grain_pool.spawn(GrainSpawnSpec {
                        wavetable_pos: grain_pos,
                        duration_samples,
                        base_freq_hz: 261.625_565_3,
                        pitch_ratio,
                        formant_ratio,
                        formant_strength: base_formant_strength,
                        pan,
                        reverse,
                        start_phase,
                        velocity: self.current_velocity,
                        window_kind: params.window_kind,
                        window_shape: win_shape,
                    });
                }
            }

            let (raw_l, raw_r, inst_energy) = self
                .grain_pool
                .process_sample(&self.wavetable_data, &self.window_luts);

            self.energy_smoother.set_target(inst_energy.max(1.0));
            let smooth_energy = self.energy_smoother.next().max(1.0);
            let inv_sqrt = 1.0 / smooth_energy.sqrt();
            let norm_gain = 1.0 + (inv_sqrt - 1.0) * norm_strength;
            self.last_norm_gain = norm_gain;

            let (shaped_l, shaped_r) = if base_formant_strength > 1e-6 {
                self.formant_shaper
                    .process_stereo(raw_l, raw_r, base_formant_strength)
            } else {
                (raw_l, raw_r)
            };

            let gain = self.gain_smoother.next() * norm_gain;
            let final_l = soft_ceiling(flush_denormal(shaped_l * gain));
            let final_r = soft_ceiling(flush_denormal(shaped_r * gain));

            out_left[frame] = sanitize_and_flush_f32(final_l as f32);
            out_right[frame] = sanitize_and_flush_f32(final_r as f32);
            self.sample_clock = self.sample_clock.wrapping_add(1);
        }

        let mut snapshot = GranMorphTelemetrySnapshot {
            current_frame_idx: self.last_frame_idx as f32,
            spectrum_bands: self.formant_shaper.active_profile(),
            active_grain_count: self.grain_pool.active_count(),
            norm_gain: self.last_norm_gain as f32,
            mod_slot_readings: self.last_mod_readings,
            ..GranMorphTelemetrySnapshot::default()
        };
        self.grain_pool.fill_telemetry(&mut snapshot.grains);
        snapshot
    }

    pub fn render_offline_stereo(
        &mut self,
        params: &GranularMorphParamBlock,
        total_frames: usize,
    ) -> (Vec<f32>, Vec<f32>) {
        let mut left = vec![0.0_f32; total_frames];
        let mut right = vec![0.0_f32; total_frames];
        let mut offset = 0_usize;
        while offset < total_frames {
            let end = (offset + BLOCK_FRAMES).min(total_frames);
            let _ = self.process_block(params, &mut left[offset..end], &mut right[offset..end]);
            offset = end;
        }
        (left, right)
    }
}

#[inline]
fn sanitize_f32(raw: f32, min_v: f64, max_v: f64, fallback: f64) -> f64 {
    if raw.is_finite() {
        f64::from(raw).clamp(min_v, max_v)
    } else {
        fallback.clamp(min_v, max_v)
    }
}

#[inline]
fn soft_ceiling(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let abs_x = x.abs();
    if abs_x <= 0.85 {
        return x;
    }
    let excess = (abs_x - 0.85) / 0.17;
    let limited = 0.85 + 0.17 * excess.tanh();
    x.signum() * limited.min(1.02)
}

fn populate_default_wavetable(
    wavetable_data: &mut [f32],
    formant_envelopes: &mut [[f32; GRANMORPH_FORMANT_BANDS]],
) {
    let max_frame = (GRANMORPH_WAVETABLE_FRAMES - 1) as f64;
    for (frame, env_row) in formant_envelopes
        .iter_mut()
        .enumerate()
        .take(GRANMORPH_WAVETABLE_FRAMES)
    {
        let morph = (frame as f64) / max_frame;
        let harmonics = 1 + (morph * 15.0).round() as usize;
        let base = frame * GRANMORPH_FRAME_SAMPLES;
        let mut peak = 0.0_f64;
        let mut tmp = [0.0_f64; GRANMORPH_FRAME_SAMPLES];
        for (idx, slot) in tmp.iter_mut().enumerate() {
            let phase = (idx as f64) / (GRANMORPH_FRAME_SAMPLES as f64);
            let mut sum = 0.0_f64;
            for h in 1..=harmonics {
                let hf = h as f64;
                let weight = 1.0 / hf.powf(1.0 - 0.35 * morph);
                sum += weight * (TAU * hf * phase).sin();
            }
            *slot = sum;
            peak = peak.max(sum.abs());
        }
        let scale = if peak > 1e-6 { 0.95 / peak } else { 1.0 };
        for (idx, &val) in tmp.iter().enumerate() {
            wavetable_data[base + idx] = (val * scale) as f32;
        }
        for (b, band) in env_row.iter_mut().enumerate() {
            let bf = (b as f64) / ((GRANMORPH_FORMANT_BANDS - 1) as f64);
            let c1 = 0.28 + 0.22 * morph;
            let c2 = 0.62 - 0.14 * morph;
            let g1 = (-((bf - c1) / 0.09).powi(2)).exp();
            let g2 = 0.75 * (-((bf - c2) / 0.11).powi(2)).exp();
            *band = (0.12 + g1 + g2) as f32;
        }
    }
}
