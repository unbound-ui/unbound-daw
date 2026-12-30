use core::f64::consts::FRAC_PI_2;

use crate::multisample_voice_dsp::envelope::{AhdsrEnvelope, AhdsrStage};
use crate::multisample_voice_dsp::interpolator::{
    LoopBounds, SincTable, interpolate_sample, wrap_phase,
};
use crate::multisample_voice_dsp::params::{
    ModSource, ModTarget, RtZoneDescriptor, VoiceEngineConfig, db_to_linear, sanitize_f64,
};
use crate::multisample_voice_dsp::svf_filter::SvfFilterCore;

#[derive(Debug, Clone, Copy)]
pub struct VoiceControlInputs {
    pub pitch_bend_semitones: f64,
    pub mod_wheel: f64,
    pub aftertouch: f64,
    pub lfo1: f64,
    pub lfo2: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct MultisampleVoice {
    active: bool,
    releasing: bool,
    is_release_voice: bool,
    steal_fading: bool,
    steal_fade_pos: usize,
    steal_fade_len: usize,
    midi_key: u8,
    velocity_norm: f64,
    velocity_layer_gain: f64,
    zone_index: usize,
    age_samples: u64,
    phase: f64,
    current_pitch_semitones: f64,
    target_pitch_semitones: f64,
    glide_coeff: f64,
    glide_remaining_samples: usize,
    amp_env: AhdsrEnvelope,
    filter_env: AhdsrEnvelope,
    filter_l: SvfFilterCore,
    filter_r: SvfFilterCore,
    random_per_voice: f64,
    sample_rate_hz: f64,
}

impl MultisampleVoice {
    pub const fn new(sample_rate_hz: f64) -> Self {
        Self {
            active: false,
            releasing: false,
            is_release_voice: false,
            steal_fading: false,
            steal_fade_pos: 0,
            steal_fade_len: 1,
            midi_key: 0,
            velocity_norm: 0.0,
            velocity_layer_gain: 1.0,
            zone_index: 0,
            age_samples: 0,
            phase: 0.0,
            current_pitch_semitones: 60.0,
            target_pitch_semitones: 60.0,
            glide_coeff: 1.0,
            glide_remaining_samples: 0,
            amp_env: AhdsrEnvelope::new(sample_rate_hz),
            filter_env: AhdsrEnvelope::new(sample_rate_hz),
            filter_l: SvfFilterCore::new(),
            filter_r: SvfFilterCore::new(),
            random_per_voice: 0.0,
            sample_rate_hz,
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) {
        self.sample_rate_hz = sample_rate_hz.max(1.0);
        self.amp_env.set_sample_rate(self.sample_rate_hz);
        self.filter_env.set_sample_rate(self.sample_rate_hz);
    }

    pub fn reset(&mut self) {
        self.active = false;
        self.releasing = false;
        self.is_release_voice = false;
        self.steal_fading = false;
        self.steal_fade_pos = 0;
        self.steal_fade_len = 1;
        self.midi_key = 0;
        self.velocity_norm = 0.0;
        self.velocity_layer_gain = 1.0;
        self.zone_index = 0;
        self.age_samples = 0;
        self.phase = 0.0;
        self.current_pitch_semitones = 60.0;
        self.target_pitch_semitones = 60.0;
        self.glide_coeff = 1.0;
        self.glide_remaining_samples = 0;
        self.amp_env.reset();
        self.filter_env.reset();
        self.filter_l.reset();
        self.filter_r.reset();
        self.random_per_voice = 0.0;
    }

    pub const fn is_active(&self) -> bool {
        self.active
    }

    pub const fn is_releasing(&self) -> bool {
        self.releasing
    }

    pub const fn is_release_voice(&self) -> bool {
        self.is_release_voice
    }

    pub const fn is_steal_fading(&self) -> bool {
        self.steal_fading
    }

    pub const fn midi_key(&self) -> u8 {
        self.midi_key
    }

    pub const fn age_samples(&self) -> u64 {
        self.age_samples
    }

    pub const fn amp_env_level(&self) -> f64 {
        self.amp_env.level()
    }

    pub const fn amp_env_stage(&self) -> AhdsrStage {
        self.amp_env.stage()
    }

    pub const fn current_pitch_semitones(&self) -> f64 {
        self.current_pitch_semitones
    }

    pub const fn zone_index(&self) -> usize {
        self.zone_index
    }

    #[allow(clippy::too_many_arguments)]
    pub fn trigger(
        &mut self,
        midi_key: u8,
        velocity: u8,
        zone_index: usize,
        zone: &RtZoneDescriptor,
        cfg: &VoiceEngineConfig,
        start_offset_frames: f64,
        random_per_voice: f64,
        glide_from_semitones: Option<f64>,
    ) {
        self.active = true;
        self.releasing = false;
        self.is_release_voice = zone.is_release_trigger;
        self.steal_fading = false;
        self.steal_fade_pos = 0;
        self.midi_key = midi_key;
        self.velocity_norm = (velocity.min(127) as f64) / 127.0;
        self.velocity_layer_gain = 1.0;
        self.zone_index = zone_index;
        self.age_samples = 0;
        self.random_per_voice = sanitize_f64(random_per_voice).clamp(-1.0, 1.0);

        let max_offset = zone
            .end_frame
            .saturating_sub(zone.start_frame)
            .saturating_sub(1) as f64;
        let clamped_off = if start_offset_frames.is_finite() {
            start_offset_frames.clamp(0.0, max_offset.max(0.0))
        } else {
            0.0
        };
        self.phase = (zone.start_frame as f64) + clamped_off;

        let target_pitch = midi_key as f64;
        self.target_pitch_semitones = target_pitch;
        if let Some(prev_pitch) = glide_from_semitones {
            let glide_samples = ((cfg.glide_time_ms as f64) * 0.001 * self.sample_rate_hz) as usize;
            if glide_samples > 0 && prev_pitch.is_finite() {
                self.current_pitch_semitones = prev_pitch;
                self.glide_remaining_samples = glide_samples;
                self.glide_coeff = 1.0 - (-5.0 / (glide_samples as f64)).exp();
            } else {
                self.current_pitch_semitones = target_pitch;
                self.glide_remaining_samples = 0;
                self.glide_coeff = 1.0;
            }
        } else {
            self.current_pitch_semitones = target_pitch;
            self.glide_remaining_samples = 0;
            self.glide_coeff = 1.0;
        }

        self.amp_env.trigger(&cfg.amp_env, false);
        self.filter_env.trigger(&cfg.filter_env, false);
        self.filter_l.reset();
        self.filter_r.reset();
    }

    pub fn set_velocity_layer_gain(&mut self, gain: f64) {
        self.velocity_layer_gain = sanitize_f64(gain).clamp(0.0, 1.0);
    }

    pub fn retrigger_legato(&mut self, new_midi_key: u8, new_velocity: u8, glide_time_ms: f32) {
        if !self.active {
            return;
        }
        self.midi_key = new_midi_key;
        self.releasing = false;
        self.velocity_norm = (new_velocity.min(127) as f64) / 127.0;
        self.target_pitch_semitones = new_midi_key as f64;
        let glide_samples =
            ((glide_time_ms.max(0.0) as f64) * 0.001 * self.sample_rate_hz) as usize;
        if glide_samples == 0 {
            self.current_pitch_semitones = self.target_pitch_semitones;
            self.glide_remaining_samples = 0;
            self.glide_coeff = 1.0;
        } else {
            self.glide_remaining_samples = glide_samples;
            self.glide_coeff = 1.0 - (-5.0 / (glide_samples as f64)).exp();
        }
    }

    pub fn release(&mut self, cfg: &VoiceEngineConfig) {
        if !self.active || self.releasing {
            return;
        }
        self.releasing = true;
        self.amp_env.release(&cfg.amp_env);
        self.filter_env.release(&cfg.filter_env);
    }

    pub fn begin_steal_fade(&mut self, fade_samples: usize) {
        if !self.active || self.steal_fading {
            return;
        }
        self.steal_fading = true;
        self.steal_fade_pos = 0;
        self.steal_fade_len = fade_samples.max(1);
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn process_frame(
        &mut self,
        zones: &[RtZoneDescriptor],
        sample_banks_l: &[&[f32]],
        sample_banks_r: &[&[f32]],
        cfg: &VoiceEngineConfig,
        ctrl: &VoiceControlInputs,
        sinc_table: &SincTable,
    ) -> (f64, f64, f64, f64) {
        if !self.active {
            return (0.0, 0.0, 0.0, cfg.filter.cutoff_hz as f64);
        }
        let Some(zone) = zones.get(self.zone_index) else {
            self.active = false;
            return (0.0, 0.0, 0.0, cfg.filter.cutoff_hz as f64);
        };
        let Some(bank_l) = sample_banks_l.get(zone.sample_bank_index as usize) else {
            self.active = false;
            return (0.0, 0.0, 0.0, cfg.filter.cutoff_hz as f64);
        };
        let bank_r = sample_banks_r
            .get(zone.sample_bank_index as usize)
            .copied()
            .unwrap_or(bank_l);

        if self.glide_remaining_samples > 0 {
            let diff = self.target_pitch_semitones - self.current_pitch_semitones;
            self.current_pitch_semitones += diff * self.glide_coeff;
            self.glide_remaining_samples -= 1;
            if self.glide_remaining_samples == 0 || diff.abs() < 1e-4 {
                self.current_pitch_semitones = self.target_pitch_semitones;
                self.glide_remaining_samples = 0;
            }
        }

        let amp_env_val = self.amp_env.next_sample(&cfg.amp_env);
        let filter_env_val = self.filter_env.next_sample(&cfg.filter_env);
        let key_track = ((self.current_pitch_semitones - 60.0) / 60.0).clamp(-1.0, 1.0);

        let mut mod_pitch_cents = 0.0_f64;
        let mut mod_cutoff_semi = 0.0_f64;
        let mut mod_res_q = 0.0_f64;
        let mut mod_amp_db = 0.0_f64;
        let mut mod_pan = 0.0_f64;

        for slot in &cfg.mod_slots {
            if !slot.enabled {
                continue;
            }
            let src = match slot.source {
                ModSource::Velocity => self.velocity_norm,
                ModSource::KeyTrack => key_track,
                ModSource::ModWheel => ctrl.mod_wheel,
                ModSource::Aftertouch => ctrl.aftertouch,
                ModSource::PitchBend => ctrl.pitch_bend_semitones / 12.0,
                ModSource::AmpEnv => amp_env_val,
                ModSource::FilterEnv => filter_env_val,
                ModSource::Lfo1 => ctrl.lfo1,
                ModSource::Lfo2 => ctrl.lfo2,
                ModSource::RandomPerVoice => self.random_per_voice,
            };
            let delta = src * (slot.amount as f64);
            match slot.target {
                ModTarget::PitchCents => mod_pitch_cents += delta,
                ModTarget::FilterCutoffSemitones => mod_cutoff_semi += delta,
                ModTarget::FilterResonance => mod_res_q += delta,
                ModTarget::AmpGainDb => mod_amp_db += delta,
                ModTarget::Pan => mod_pan += delta,
                ModTarget::SampleStartOffset | ModTarget::Lfo1RateHz => {}
            }
        }

        let pitch_semitones = (self.current_pitch_semitones - (zone.root_key as f64))
            + ((zone.tune_cents as f64) + mod_pitch_cents) * 0.01
            + ctrl.pitch_bend_semitones;
        let zone_sr = (zone.sample_rate_hz.max(1)) as f64;
        let playback_ratio = 2.0_f64.powf(pitch_semitones / 12.0) * (zone_sr / self.sample_rate_hz);

        let bounds = LoopBounds {
            start_frame: zone.start_frame,
            end_frame: zone.end_frame.min(bank_l.len()),
            loop_enabled: zone.loop_enabled,
            loop_start: zone.loop_start,
            loop_end: zone.loop_end,
            loop_crossfade: zone.loop_crossfade,
        };

        let Some(read_phase) = wrap_phase(self.phase, &bounds) else {
            self.active = false;
            return (0.0, 0.0, 0.0, cfg.filter.cutoff_hz as f64);
        };

        let raw_l = interpolate_sample(
            bank_l,
            read_phase,
            playback_ratio,
            &bounds,
            cfg.quality,
            sinc_table,
        );
        let raw_r = interpolate_sample(
            bank_r,
            read_phase,
            playback_ratio,
            &bounds,
            cfg.quality,
            sinc_table,
        );

        let next_phase = read_phase + playback_ratio;
        if let Some(wrapped_next) = wrap_phase(next_phase, &bounds) {
            self.phase = wrapped_next;
        } else {
            self.active = false;
        }

        let cutoff_semi_total = (cfg.filter.env_amount_semitones as f64) * filter_env_val
            + (cfg.filter.key_track as f64) * (self.current_pitch_semitones - 60.0)
            + mod_cutoff_semi;
        let eff_cutoff = ((cfg.filter.cutoff_hz as f64) * 2.0_f64.powf(cutoff_semi_total / 12.0))
            .clamp(20.0, (0.45 * self.sample_rate_hz).max(20.0));
        let eff_q = ((cfg.filter.resonance_q as f64) + mod_res_q).clamp(0.5, 18.0);

        let filt_l = self.filter_l.process(
            raw_l,
            eff_cutoff,
            eff_q,
            cfg.filter.mode,
            self.sample_rate_hz,
        );
        let filt_r = self.filter_r.process(
            raw_r,
            eff_cutoff,
            eff_q,
            cfg.filter.mode,
            self.sample_rate_hz,
        );

        let zone_gain = sanitize_f64(zone.gain_linear as f64).clamp(0.0, 4.0);
        let mod_gain = db_to_linear(mod_amp_db);
        let mut gain =
            self.velocity_norm * self.velocity_layer_gain * amp_env_val * zone_gain * mod_gain;

        if self.steal_fading {
            let u = ((self.steal_fade_pos as f64) + 0.5) / (self.steal_fade_len as f64);
            let fade_gain = (FRAC_PI_2 * u.clamp(0.0, 1.0)).cos();
            gain *= fade_gain;
            self.steal_fade_pos += 1;
            if self.steal_fade_pos >= self.steal_fade_len {
                self.active = false;
            }
        }

        let pan = ((zone.pan as f64) + mod_pan).clamp(-1.0, 1.0);
        let pan_angle = (pan + 1.0) * 0.5 * FRAC_PI_2;
        let pan_l = pan_angle.cos();
        let pan_r = pan_angle.sin();

        let out_l = sanitize_f64(filt_l * gain * pan_l);
        let out_r = sanitize_f64(filt_r * gain * pan_r);

        self.age_samples = self.age_samples.saturating_add(1);
        if !self.amp_env.is_active() {
            self.active = false;
        }

        (out_l, out_r, amp_env_val, eff_cutoff)
    }
}
