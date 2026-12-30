pub mod body_filter;
pub mod delay_line;
pub mod exciters;
pub mod loop_filters;
pub mod voice;

#[cfg(test)]
mod tests;

use crate::RenderSeed;
use crate::numeric_stability::{sanitize_and_flush_f32, sanitize_and_flush_f64};
use crate::smoother::ParamSmoother;

pub use body_filter::{AcousticBodyFilter, BODY_FORMANT_COUNT, WaveguideBodyPreset};
pub use delay_line::{FractionalDelayLine, WAVEGUIDE_MAX_DELAY_SAMPLES};
pub use exciters::{
    ExciterParams, WaveguideExciter, WaveguideExciterKind, friedlander_keller_friction,
    reed_reflection,
};
pub use loop_filters::{DISPERSION_STAGES, MAX_DISPERSION_COEFF, WaveguideLoopFilter};
pub use voice::{WAVEGUIDE_MAX_VOICES, WaveguideVoice, midi_note_to_hz};

const CONTROL_SMOOTH_MS: f64 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaveguidePatchDto {
    pub exciter: WaveguideExciterKind,
    pub body_preset: WaveguideBodyPreset,
    pub damping: f32,
    pub brightness: f32,
    pub dispersion: f32,
    pub decay_secs: f32,
    pub release_secs: f32,
    pub exciter_position: f32,
    pub exciter_hardness: f32,
    pub bow_pressure: f32,
    pub bow_velocity: f32,
    pub breath_pressure: f32,
    pub breath_noise: f32,
    pub pickup_position: f32,
    pub stereo_width: f32,
    pub body_mix: f32,
    pub body_size: f32,
    pub master_gain: f32,
}

impl Default for WaveguidePatchDto {
    fn default() -> Self {
        Self::acoustic_guitar()
    }
}

impl WaveguidePatchDto {
    pub const fn acoustic_guitar() -> Self {
        Self {
            exciter: WaveguideExciterKind::Pluck,
            body_preset: WaveguideBodyPreset::AcousticWood,
            damping: 0.22,
            brightness: 0.78,
            dispersion: 0.08,
            decay_secs: 3.2,
            release_secs: 0.35,
            exciter_position: 0.24,
            exciter_hardness: 0.65,
            bow_pressure: 0.45,
            bow_velocity: 0.50,
            breath_pressure: 0.55,
            breath_noise: 0.25,
            pickup_position: 0.28,
            stereo_width: 0.45,
            body_mix: 0.45,
            body_size: 1.0,
            master_gain: 0.85,
        }
    }

    pub const fn bowed_cello() -> Self {
        Self {
            exciter: WaveguideExciterKind::Bow,
            body_preset: WaveguideBodyPreset::SpruceTop,
            damping: 0.30,
            brightness: 0.68,
            dispersion: 0.14,
            decay_secs: 2.4,
            release_secs: 0.42,
            exciter_position: 0.16,
            exciter_hardness: 0.55,
            bow_pressure: 0.62,
            bow_velocity: 0.58,
            breath_pressure: 0.50,
            breath_noise: 0.15,
            pickup_position: 0.32,
            stereo_width: 0.50,
            body_mix: 0.58,
            body_size: 1.15,
            master_gain: 0.80,
        }
    }

    pub const fn bamboo_flute() -> Self {
        Self {
            exciter: WaveguideExciterKind::BlownReed,
            body_preset: WaveguideBodyPreset::BambooTube,
            damping: 0.18,
            brightness: 0.72,
            dispersion: 0.02,
            decay_secs: 1.8,
            release_secs: 0.28,
            exciter_position: 0.20,
            exciter_hardness: 0.50,
            bow_pressure: 0.40,
            bow_velocity: 0.45,
            breath_pressure: 0.72,
            breath_noise: 0.38,
            pickup_position: 0.38,
            stereo_width: 0.35,
            body_mix: 0.50,
            body_size: 0.92,
            master_gain: 0.80,
        }
    }

    pub fn sanitized(self) -> Self {
        Self {
            exciter: self.exciter,
            body_preset: self.body_preset,
            damping: sanitize_f32_range(self.damping, 0.22, 0.0, 1.0),
            brightness: sanitize_f32_range(self.brightness, 0.78, 0.0, 1.0),
            dispersion: sanitize_f32_range(self.dispersion, 0.0, 0.0, MAX_DISPERSION_COEFF as f32),
            decay_secs: sanitize_f32_range(self.decay_secs, 3.0, 0.1, 15.0),
            release_secs: sanitize_f32_range(self.release_secs, 0.35, 0.02, 4.0),
            exciter_position: sanitize_f32_range(self.exciter_position, 0.24, 0.05, 0.95),
            exciter_hardness: sanitize_f32_range(self.exciter_hardness, 0.65, 0.0, 1.0),
            bow_pressure: sanitize_f32_range(self.bow_pressure, 0.50, 0.0, 1.0),
            bow_velocity: sanitize_f32_range(self.bow_velocity, 0.50, 0.0, 1.0),
            breath_pressure: sanitize_f32_range(self.breath_pressure, 0.60, 0.0, 1.0),
            breath_noise: sanitize_f32_range(self.breath_noise, 0.25, 0.0, 1.0),
            pickup_position: sanitize_f32_range(self.pickup_position, 0.28, 0.05, 0.95),
            stereo_width: sanitize_f32_range(self.stereo_width, 0.45, 0.0, 1.0),
            body_mix: sanitize_f32_range(self.body_mix, 0.45, 0.0, 1.0),
            body_size: sanitize_f32_range(self.body_size, 1.0, 0.5, 1.5),
            master_gain: sanitize_f32_range(self.master_gain, 0.85, 0.0, 2.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaveguideControlSnapshot {
    pub exciter_position: f32,
    pub exciter_hardness: f32,
    pub bow_pressure: f32,
    pub bow_velocity: f32,
    pub breath_pressure: f32,
    pub breath_noise: f32,
    pub damping: f32,
    pub brightness: f32,
    pub dispersion: f32,
    pub pickup_position: f32,
    pub stereo_width: f32,
    pub body_mix: f32,
    pub body_size: f32,
    pub master_gain: f32,
}

impl Default for WaveguideControlSnapshot {
    fn default() -> Self {
        Self::from_patch(&WaveguidePatchDto::default())
    }
}

impl WaveguideControlSnapshot {
    pub const fn from_patch(patch: &WaveguidePatchDto) -> Self {
        Self {
            exciter_position: patch.exciter_position,
            exciter_hardness: patch.exciter_hardness,
            bow_pressure: patch.bow_pressure,
            bow_velocity: patch.bow_velocity,
            breath_pressure: patch.breath_pressure,
            breath_noise: patch.breath_noise,
            damping: patch.damping,
            brightness: patch.brightness,
            dispersion: patch.dispersion,
            pickup_position: patch.pickup_position,
            stereo_width: patch.stereo_width,
            body_mix: patch.body_mix,
            body_size: patch.body_size,
            master_gain: patch.master_gain,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct WaveguideVoiceTelemetry {
    pub active_voices: usize,
    pub releasing_voices: usize,
    pub stolen_voices_total: u64,
    pub peak_level_l: f32,
    pub peak_level_r: f32,
    pub peak_level: f32,
    pub excitation_energy: f32,
    pub sanitized_non_finite_count: u64,
}

#[derive(Debug, Clone)]
pub struct WaveguideSynthEngine {
    sample_rate: f64,
    seed: RenderSeed,
    patch: WaveguidePatchDto,
    voices: [WaveguideVoice; WAVEGUIDE_MAX_VOICES],
    body_filter: AcousticBodyFilter,
    damping_sm: ParamSmoother,
    brightness_sm: ParamSmoother,
    dispersion_sm: ParamSmoother,
    exciter_pos_sm: ParamSmoother,
    exciter_hard_sm: ParamSmoother,
    bow_pressure_sm: ParamSmoother,
    bow_velocity_sm: ParamSmoother,
    breath_pressure_sm: ParamSmoother,
    breath_noise_sm: ParamSmoother,
    pickup_pos_sm: ParamSmoother,
    stereo_width_sm: ParamSmoother,
    body_mix_sm: ParamSmoother,
    body_size_sm: ParamSmoother,
    master_gain_sm: ParamSmoother,
    trigger_seq: u64,
    stolen_voices_total: u64,
    sanitized_non_finite_count: u64,
    frame_counter: u64,
}

impl WaveguideSynthEngine {
    pub fn new(sample_rate: f32, seed: RenderSeed) -> Self {
        let sr = voice::sanitize_sample_rate(sample_rate as f64);
        let patch = WaveguidePatchDto::default();
        let voices = std::array::from_fn(|idx| WaveguideVoice::new(sr, seed, idx));
        let body_filter = AcousticBodyFilter::new(sr, patch.body_preset);

        Self {
            sample_rate: sr,
            seed,
            patch,
            voices,
            body_filter,
            damping_sm: ParamSmoother::new(patch.damping as f64, CONTROL_SMOOTH_MS, sr),
            brightness_sm: ParamSmoother::new(patch.brightness as f64, CONTROL_SMOOTH_MS, sr),
            dispersion_sm: ParamSmoother::new(patch.dispersion as f64, CONTROL_SMOOTH_MS, sr),
            exciter_pos_sm: ParamSmoother::new(
                patch.exciter_position as f64,
                CONTROL_SMOOTH_MS,
                sr,
            ),
            exciter_hard_sm: ParamSmoother::new(
                patch.exciter_hardness as f64,
                CONTROL_SMOOTH_MS,
                sr,
            ),
            bow_pressure_sm: ParamSmoother::new(patch.bow_pressure as f64, CONTROL_SMOOTH_MS, sr),
            bow_velocity_sm: ParamSmoother::new(patch.bow_velocity as f64, CONTROL_SMOOTH_MS, sr),
            breath_pressure_sm: ParamSmoother::new(
                patch.breath_pressure as f64,
                CONTROL_SMOOTH_MS,
                sr,
            ),
            breath_noise_sm: ParamSmoother::new(patch.breath_noise as f64, CONTROL_SMOOTH_MS, sr),
            pickup_pos_sm: ParamSmoother::new(patch.pickup_position as f64, CONTROL_SMOOTH_MS, sr),
            stereo_width_sm: ParamSmoother::new(patch.stereo_width as f64, CONTROL_SMOOTH_MS, sr),
            body_mix_sm: ParamSmoother::new(patch.body_mix as f64, CONTROL_SMOOTH_MS, sr),
            body_size_sm: ParamSmoother::new(patch.body_size as f64, CONTROL_SMOOTH_MS, sr),
            master_gain_sm: ParamSmoother::new(patch.master_gain as f64, CONTROL_SMOOTH_MS, sr),
            trigger_seq: 0,
            stolen_voices_total: 0,
            sanitized_non_finite_count: 0,
            frame_counter: 0,
        }
    }

    pub fn reset(&mut self) {
        for (idx, v) in self.voices.iter_mut().enumerate() {
            v.reset(self.seed, idx);
        }
        self.body_filter.reset();
        self.body_filter
            .set_preset_and_size(self.patch.body_preset, self.patch.body_size as f64);
        self.damping_sm.reset(self.patch.damping as f64);
        self.brightness_sm.reset(self.patch.brightness as f64);
        self.dispersion_sm.reset(self.patch.dispersion as f64);
        self.exciter_pos_sm
            .reset(self.patch.exciter_position as f64);
        self.exciter_hard_sm
            .reset(self.patch.exciter_hardness as f64);
        self.bow_pressure_sm.reset(self.patch.bow_pressure as f64);
        self.bow_velocity_sm.reset(self.patch.bow_velocity as f64);
        self.breath_pressure_sm
            .reset(self.patch.breath_pressure as f64);
        self.breath_noise_sm.reset(self.patch.breath_noise as f64);
        self.pickup_pos_sm.reset(self.patch.pickup_position as f64);
        self.stereo_width_sm.reset(self.patch.stereo_width as f64);
        self.body_mix_sm.reset(self.patch.body_mix as f64);
        self.body_size_sm.reset(self.patch.body_size as f64);
        self.master_gain_sm.reset(self.patch.master_gain as f64);
        self.trigger_seq = 0;
        self.stolen_voices_total = 0;
        self.sanitized_non_finite_count = 0;
        self.frame_counter = 0;
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        let sr = voice::sanitize_sample_rate(sample_rate as f64);
        self.sample_rate = sr;
        for v in &mut self.voices {
            v.set_sample_rate(sr);
        }
        self.body_filter.set_sample_rate(sr);
        self.damping_sm = ParamSmoother::new(self.damping_sm.target(), CONTROL_SMOOTH_MS, sr);
        self.brightness_sm = ParamSmoother::new(self.brightness_sm.target(), CONTROL_SMOOTH_MS, sr);
        self.dispersion_sm = ParamSmoother::new(self.dispersion_sm.target(), CONTROL_SMOOTH_MS, sr);
        self.exciter_pos_sm =
            ParamSmoother::new(self.exciter_pos_sm.target(), CONTROL_SMOOTH_MS, sr);
        self.exciter_hard_sm =
            ParamSmoother::new(self.exciter_hard_sm.target(), CONTROL_SMOOTH_MS, sr);
        self.bow_pressure_sm =
            ParamSmoother::new(self.bow_pressure_sm.target(), CONTROL_SMOOTH_MS, sr);
        self.bow_velocity_sm =
            ParamSmoother::new(self.bow_velocity_sm.target(), CONTROL_SMOOTH_MS, sr);
        self.breath_pressure_sm =
            ParamSmoother::new(self.breath_pressure_sm.target(), CONTROL_SMOOTH_MS, sr);
        self.breath_noise_sm =
            ParamSmoother::new(self.breath_noise_sm.target(), CONTROL_SMOOTH_MS, sr);
        self.pickup_pos_sm = ParamSmoother::new(self.pickup_pos_sm.target(), CONTROL_SMOOTH_MS, sr);
        self.stereo_width_sm =
            ParamSmoother::new(self.stereo_width_sm.target(), CONTROL_SMOOTH_MS, sr);
        self.body_mix_sm = ParamSmoother::new(self.body_mix_sm.target(), CONTROL_SMOOTH_MS, sr);
        self.body_size_sm = ParamSmoother::new(self.body_size_sm.target(), CONTROL_SMOOTH_MS, sr);
        self.master_gain_sm =
            ParamSmoother::new(self.master_gain_sm.target(), CONTROL_SMOOTH_MS, sr);
    }

    pub fn apply_patch(&mut self, patch: WaveguidePatchDto) {
        let clean = patch.sanitized();
        self.patch = clean;
        self.body_filter
            .set_preset_and_size(clean.body_preset, clean.body_size as f64);
        self.set_controls(WaveguideControlSnapshot::from_patch(&clean));
    }

    pub fn set_controls(&mut self, controls: WaveguideControlSnapshot) {
        self.damping_sm
            .set_target(sanitize_f64_range(controls.damping as f64, 0.22, 0.0, 1.0));
        self.brightness_sm.set_target(sanitize_f64_range(
            controls.brightness as f64,
            0.78,
            0.0,
            1.0,
        ));
        self.dispersion_sm.set_target(sanitize_f64_range(
            controls.dispersion as f64,
            0.0,
            0.0,
            MAX_DISPERSION_COEFF,
        ));
        self.exciter_pos_sm.set_target(sanitize_f64_range(
            controls.exciter_position as f64,
            0.24,
            0.05,
            0.95,
        ));
        self.exciter_hard_sm.set_target(sanitize_f64_range(
            controls.exciter_hardness as f64,
            0.65,
            0.0,
            1.0,
        ));
        self.bow_pressure_sm.set_target(sanitize_f64_range(
            controls.bow_pressure as f64,
            0.50,
            0.0,
            1.0,
        ));
        self.bow_velocity_sm.set_target(sanitize_f64_range(
            controls.bow_velocity as f64,
            0.50,
            0.0,
            1.0,
        ));
        self.breath_pressure_sm.set_target(sanitize_f64_range(
            controls.breath_pressure as f64,
            0.60,
            0.0,
            1.0,
        ));
        self.breath_noise_sm.set_target(sanitize_f64_range(
            controls.breath_noise as f64,
            0.25,
            0.0,
            1.0,
        ));
        self.pickup_pos_sm.set_target(sanitize_f64_range(
            controls.pickup_position as f64,
            0.28,
            0.05,
            0.95,
        ));
        self.stereo_width_sm.set_target(sanitize_f64_range(
            controls.stereo_width as f64,
            0.45,
            0.0,
            1.0,
        ));
        self.body_mix_sm
            .set_target(sanitize_f64_range(controls.body_mix as f64, 0.45, 0.0, 1.0));
        self.body_size_sm
            .set_target(sanitize_f64_range(controls.body_size as f64, 1.0, 0.5, 1.5));
        self.master_gain_sm.set_target(sanitize_f64_range(
            controls.master_gain as f64,
            0.85,
            0.0,
            2.0,
        ));
    }

    pub fn note_on(&mut self, note: u8, velocity: f32) {
        let safe_vel = if velocity.is_finite() {
            (velocity as f64).clamp(0.0, 1.0)
        } else {
            self.sanitized_non_finite_count = self.sanitized_non_finite_count.saturating_add(1);
            0.0
        };
        if safe_vel <= 0.0 {
            self.note_off(note);
            return;
        }

        let (victim_idx, was_stolen) = voice::select_victim_voice(&self.voices);
        if was_stolen {
            self.stolen_voices_total = self.stolen_voices_total.saturating_add(1);
        }
        self.trigger_seq = self.trigger_seq.saturating_add(1);

        let params = self.current_voice_params();
        self.voices[victim_idx].trigger(
            note,
            safe_vel,
            self.seed,
            self.trigger_seq,
            &params,
            was_stolen,
        );
    }

    pub fn note_off(&mut self, note: u8) {
        for v in &mut self.voices {
            if v.is_active() && v.note() == note {
                v.release();
            }
        }
    }

    pub fn set_note_expression(
        &mut self,
        note: u8,
        pressure: f32,
        timbre: f32,
        pitch_bend_semitones: f32,
    ) {
        let p = if pressure.is_finite() {
            pressure as f64
        } else {
            self.sanitized_non_finite_count = self.sanitized_non_finite_count.saturating_add(1);
            0.0
        };
        let t = if timbre.is_finite() {
            timbre as f64
        } else {
            self.sanitized_non_finite_count = self.sanitized_non_finite_count.saturating_add(1);
            0.5
        };
        let b = if pitch_bend_semitones.is_finite() {
            pitch_bend_semitones as f64
        } else {
            self.sanitized_non_finite_count = self.sanitized_non_finite_count.saturating_add(1);
            0.0
        };

        for v in &mut self.voices {
            if v.is_active() && v.note() == note {
                v.set_expression(p, t, b);
            }
        }
    }

    pub fn process_block(
        &mut self,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> WaveguideVoiceTelemetry {
        let frames = out_l.len().min(out_r.len());
        let mut peak_l = 0.0_f32;
        let mut peak_r = 0.0_f32;

        for i in 0..frames {
            let damping = self.damping_sm.next();
            let brightness = self.brightness_sm.next();
            let dispersion = self.dispersion_sm.next();
            let exciter_position = self.exciter_pos_sm.next();
            let exciter_hardness = self.exciter_hard_sm.next();
            let bow_pressure = self.bow_pressure_sm.next();
            let bow_velocity = self.bow_velocity_sm.next();
            let breath_pressure = self.breath_pressure_sm.next();
            let breath_noise = self.breath_noise_sm.next();
            let pickup_position = self.pickup_pos_sm.next();
            let stereo_width = self.stereo_width_sm.next();
            let body_mix = self.body_mix_sm.next();
            let body_size = self.body_size_sm.next();
            let master_gain = self.master_gain_sm.next();

            if (self.frame_counter & 15) == 0 {
                self.body_filter
                    .set_preset_and_size(self.patch.body_preset, body_size);
            }
            self.frame_counter = self.frame_counter.saturating_add(1);

            let v_params = voice::VoiceRenderParams {
                exciter_kind: self.patch.exciter,
                damping,
                brightness,
                dispersion,
                decay_secs: self.patch.decay_secs as f64,
                release_secs: self.patch.release_secs as f64,
                exciter_position,
                exciter_hardness,
                bow_pressure,
                bow_velocity,
                breath_pressure,
                breath_noise,
                pickup_position,
                stereo_width,
            };

            let mut sum_l = 0.0_f64;
            let mut sum_r = 0.0_f64;
            for v in &mut self.voices {
                if v.is_active() {
                    let (vl, vr) = v.process_sample(&v_params);
                    sum_l += vl;
                    sum_r += vr;
                }
            }

            let (body_l, body_r) = self.body_filter.process_stereo(sum_l, sum_r, body_mix);
            let scaled_l = sanitize_and_flush_f64(body_l * master_gain);
            let scaled_r = sanitize_and_flush_f64(body_r * master_gain);

            let limited_l = soft_limit(scaled_l);
            let limited_r = soft_limit(scaled_r);

            let final_l = sanitize_and_flush_f32(limited_l as f32);
            let final_r = sanitize_and_flush_f32(limited_r as f32);

            if let Some(slot) = out_l.get_mut(i) {
                *slot = final_l;
            }
            if let Some(slot) = out_r.get_mut(i) {
                *slot = final_r;
            }

            let abs_l = final_l.abs();
            let abs_r = final_r.abs();
            if abs_l > peak_l {
                peak_l = abs_l;
            }
            if abs_r > peak_r {
                peak_r = abs_r;
            }
        }

        let mut active_voices = 0_usize;
        let mut releasing_voices = 0_usize;
        let mut exc_energy = 0.0_f64;
        for v in &self.voices {
            if v.is_active() {
                active_voices += 1;
                if v.is_releasing() {
                    releasing_voices += 1;
                }
                exc_energy += v.exciter_energy();
            }
        }

        WaveguideVoiceTelemetry {
            active_voices,
            releasing_voices,
            stolen_voices_total: self.stolen_voices_total,
            peak_level_l: peak_l,
            peak_level_r: peak_r,
            peak_level: peak_l.max(peak_r),
            excitation_energy: sanitize_and_flush_f32(exc_energy as f32),
            sanitized_non_finite_count: self.sanitized_non_finite_count,
        }
    }

    fn current_voice_params(&self) -> voice::VoiceRenderParams {
        voice::VoiceRenderParams {
            exciter_kind: self.patch.exciter,
            damping: self.damping_sm.current(),
            brightness: self.brightness_sm.current(),
            dispersion: self.dispersion_sm.current(),
            decay_secs: self.patch.decay_secs as f64,
            release_secs: self.patch.release_secs as f64,
            exciter_position: self.exciter_pos_sm.current(),
            exciter_hardness: self.exciter_hard_sm.current(),
            bow_pressure: self.bow_pressure_sm.current(),
            bow_velocity: self.bow_velocity_sm.current(),
            breath_pressure: self.breath_pressure_sm.current(),
            breath_noise: self.breath_noise_sm.current(),
            pickup_position: self.pickup_pos_sm.current(),
            stereo_width: self.stereo_width_sm.current(),
        }
    }
}

#[inline]
fn soft_limit(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let abs = x.abs();
    if abs <= 0.92 {
        x
    } else {
        x.signum() * (0.92 + 0.08 * ((abs - 0.92) / 0.08).tanh())
    }
}

#[inline]
fn sanitize_f32_range(value: f32, default: f32, min: f32, max: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        default
    }
}

#[inline]
fn sanitize_f64_range(value: f64, default: f64, min: f64, max: f64) -> f64 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        default
    }
}
