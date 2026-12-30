use core::f64::consts::FRAC_PI_2;

use crate::multisample_voice_dsp::envelope::{AhdsrStage, SineLfo};
use crate::multisample_voice_dsp::error::MultisampleVoiceError;
use crate::multisample_voice_dsp::interpolator::SincTable;
use crate::multisample_voice_dsp::params::{
    MULTISAMPLE_MAX_EVENTS_QUEUE, MULTISAMPLE_MAX_VELOCITY_XFADE_LAYERS, MULTISAMPLE_MAX_VOICES,
    MULTISAMPLE_MAX_ZONES_POOL, ModSource, ModTarget, RtZoneDescriptor, VOICE_STEAL_FADE_MS,
    VoiceEngineConfig, VoiceEngineTelemetry, VoiceMidiEvent, VoiceMidiEventKind, VoicePlayMode,
    db_to_linear, sanitize_f64, sanitize_output_f32,
};
use crate::multisample_voice_dsp::voice::{MultisampleVoice, VoiceControlInputs};
use crate::{DeterministicRng, RenderSeed};

pub struct MultisampleVoiceEngine {
    sample_rate_hz: f64,
    rng: DeterministicRng,
    cfg: VoiceEngineConfig,
    sinc_table: SincTable,
    zones: [RtZoneDescriptor; MULTISAMPLE_MAX_ZONES_POOL],
    zone_count: usize,
    voices: [MultisampleVoice; MULTISAMPLE_MAX_VOICES],
    pending_events: [VoiceMidiEvent; MULTISAMPLE_MAX_EVENTS_QUEUE],
    pending_event_count: usize,
    rr_counters: [u32; 128],
    active_keyswitch_group: u8,
    last_triggered_key: u8,
    held_keys_mask_lo: u64,
    held_keys_mask_hi: u64,
    pitch_bend_semitones: f64,
    mod_wheel: f64,
    aftertouch: f64,
    lfo1: SineLfo,
    lfo2: SineLfo,
}

impl MultisampleVoiceEngine {
    pub fn new(sample_rate_hz: f64, seed: RenderSeed) -> Result<Self, MultisampleVoiceError> {
        if !sample_rate_hz.is_finite() || sample_rate_hz < 8_000.0 || sample_rate_hz > 384_000.0 {
            return Err(MultisampleVoiceError::InvalidSampleRate(sample_rate_hz));
        }
        Ok(Self {
            sample_rate_hz,
            rng: DeterministicRng::from_seed(seed),
            cfg: VoiceEngineConfig::default(),
            sinc_table: SincTable::new(),
            zones: [RtZoneDescriptor::default(); MULTISAMPLE_MAX_ZONES_POOL],
            zone_count: 0,
            voices: [MultisampleVoice::new(sample_rate_hz); MULTISAMPLE_MAX_VOICES],
            pending_events: [VoiceMidiEvent::note_on(0, 0, 0); MULTISAMPLE_MAX_EVENTS_QUEUE],
            pending_event_count: 0,
            rr_counters: [0; 128],
            active_keyswitch_group: 0,
            last_triggered_key: 0,
            held_keys_mask_lo: 0,
            held_keys_mask_hi: 0,
            pitch_bend_semitones: 0.0,
            mod_wheel: 0.0,
            aftertouch: 0.0,
            lfo1: SineLfo::new(),
            lfo2: SineLfo::new(),
        })
    }

    pub fn reset(&mut self, seed: RenderSeed) {
        self.rng = DeterministicRng::from_seed(seed);
        self.pending_event_count = 0;
        self.rr_counters = [0; 128];
        self.active_keyswitch_group = 0;
        self.last_triggered_key = 0;
        self.held_keys_mask_lo = 0;
        self.held_keys_mask_hi = 0;
        self.pitch_bend_semitones = 0.0;
        self.mod_wheel = 0.0;
        self.aftertouch = 0.0;
        self.lfo1.reset();
        self.lfo2.reset();
        for voice in &mut self.voices {
            voice.reset();
        }
    }

    pub fn set_config(&mut self, cfg: VoiceEngineConfig) -> Result<(), MultisampleVoiceError> {
        cfg.validate()?;
        self.cfg = cfg;
        Ok(())
    }

    pub const fn config(&self) -> &VoiceEngineConfig {
        &self.cfg
    }

    pub fn load_zones(&mut self, zones: &[RtZoneDescriptor]) -> Result<(), MultisampleVoiceError> {
        if zones.len() > MULTISAMPLE_MAX_ZONES_POOL {
            return Err(MultisampleVoiceError::TooManyZones {
                count: zones.len(),
                max: MULTISAMPLE_MAX_ZONES_POOL,
            });
        }
        for (idx, z) in zones.iter().enumerate() {
            if z.low_key > z.high_key
                || z.high_key > 127
                || z.low_vel > z.high_vel
                || z.high_vel > 127
            {
                return Err(MultisampleVoiceError::InvalidZoneRange { index: idx });
            }
            if z.end_frame <= z.start_frame || z.sample_rate_hz == 0 {
                return Err(MultisampleVoiceError::InvalidZoneRange { index: idx });
            }
            if z.loop_enabled && (z.loop_end <= z.loop_start || z.loop_end > z.end_frame) {
                return Err(MultisampleVoiceError::InvalidLoopRange { index: idx });
            }
            if !z.gain_linear.is_finite() || !z.pan.is_finite() {
                return Err(MultisampleVoiceError::InvalidZoneRange { index: idx });
            }
        }
        for (idx, z) in zones.iter().enumerate() {
            self.zones[idx] = *z;
        }
        self.zone_count = zones.len();
        Ok(())
    }

    pub fn set_keyswitch_group(&mut self, group: u8) {
        self.active_keyswitch_group = group;
    }

    pub const fn active_keyswitch_group(&self) -> u8 {
        self.active_keyswitch_group
    }

    pub fn note_on(&mut self, midi_key: u8, velocity: u8, sample_offset: usize) {
        self.enqueue_event(VoiceMidiEvent::note_on(sample_offset, midi_key, velocity));
    }

    pub fn note_off(&mut self, midi_key: u8, release_velocity: u8, sample_offset: usize) {
        self.enqueue_event(VoiceMidiEvent::note_off(
            sample_offset,
            midi_key,
            release_velocity,
        ));
    }

    pub fn schedule_event(&mut self, event: VoiceMidiEvent) {
        self.enqueue_event(event);
    }

    pub fn set_pitch_bend(&mut self, semitones: f32) {
        if semitones.is_finite() {
            self.pitch_bend_semitones = (semitones as f64).clamp(-24.0, 24.0);
        }
    }

    pub fn set_mod_wheel(&mut self, value_norm: f32) {
        if value_norm.is_finite() {
            self.mod_wheel = (value_norm as f64).clamp(0.0, 1.0);
        }
    }

    pub fn set_aftertouch(&mut self, value_norm: f32) {
        if value_norm.is_finite() {
            self.aftertouch = (value_norm as f64).clamp(0.0, 1.0);
        }
    }

    #[inline]
    fn enqueue_event(&mut self, event: VoiceMidiEvent) {
        if self.pending_event_count < MULTISAMPLE_MAX_EVENTS_QUEUE {
            self.pending_events[self.pending_event_count] = event;
            self.pending_event_count += 1;
        }
    }

    #[inline]
    fn mark_key_held(&mut self, midi_key: u8, held: bool) {
        let k = midi_key.min(127);
        if k < 64 {
            let bit = 1_u64 << k;
            if held {
                self.held_keys_mask_lo |= bit;
            } else {
                self.held_keys_mask_lo &= !bit;
            }
        } else {
            let bit = 1_u64 << (k - 64);
            if held {
                self.held_keys_mask_hi |= bit;
            } else {
                self.held_keys_mask_hi &= !bit;
            }
        }
    }

    #[inline]
    const fn has_held_keys(&self) -> bool {
        (self.held_keys_mask_lo | self.held_keys_mask_hi) != 0
    }

    fn find_matching_zones(
        &self,
        midi_key: u8,
        velocity: u8,
        release_trigger: bool,
    ) -> ([(usize, f64); MULTISAMPLE_MAX_VELOCITY_XFADE_LAYERS], usize) {
        let vel = velocity.max(1);
        let rr_cur = self.rr_counters[midi_key.min(127) as usize];
        let mut matched_idx = [0_usize; MULTISAMPLE_MAX_VELOCITY_XFADE_LAYERS];
        let mut count = 0_usize;
        let mut fallback_idx = [0_usize; MULTISAMPLE_MAX_VELOCITY_XFADE_LAYERS];
        let mut fallback_count = 0_usize;

        for idx in 0..self.zone_count {
            let z = &self.zones[idx];
            if z.is_release_trigger != release_trigger {
                continue;
            }
            if z.keyswitch_group != self.active_keyswitch_group {
                continue;
            }
            if midi_key < z.low_key || midi_key > z.high_key {
                continue;
            }
            if vel < z.low_vel || vel > z.high_vel {
                continue;
            }
            if fallback_count < MULTISAMPLE_MAX_VELOCITY_XFADE_LAYERS {
                fallback_idx[fallback_count] = idx;
                fallback_count += 1;
            }
            let rr_total = (z.rr_total.max(1)) as u32;
            let expected_rr = (rr_cur % rr_total) as u8;
            if z.rr_index == expected_rr && count < MULTISAMPLE_MAX_VELOCITY_XFADE_LAYERS {
                matched_idx[count] = idx;
                count += 1;
            }
        }

        if count == 0 {
            matched_idx = fallback_idx;
            count = fallback_count;
        }

        let mut out = [(0_usize, 0.0_f64); MULTISAMPLE_MAX_VELOCITY_XFADE_LAYERS];
        if count == 0 {
            return (out, 0);
        }
        if count == 1 {
            out[0] = (matched_idx[0], 1.0);
            return (out, 1);
        }

        for i in 1..count {
            let key_idx = matched_idx[i];
            let key_zone = &self.zones[key_idx];
            let mut j = i;
            while j > 0 {
                let prev_idx = matched_idx[j - 1];
                let prev_zone = &self.zones[prev_idx];
                let should_swap = (prev_zone.low_vel, prev_zone.high_vel, prev_idx)
                    > (key_zone.low_vel, key_zone.high_vel, key_idx);
                if should_swap {
                    matched_idx[j] = prev_idx;
                    j -= 1;
                } else {
                    break;
                }
            }
            matched_idx[j] = key_idx;
        }

        if count == 2 {
            let z_lo = &self.zones[matched_idx[0]];
            let z_hi = &self.zones[matched_idx[1]];
            let ov_lo = z_lo.low_vel.max(z_hi.low_vel);
            let ov_hi = z_lo.high_vel.min(z_hi.high_vel);
            let t = if ov_hi >= ov_lo {
                (((vel.clamp(ov_lo, ov_hi) - ov_lo) as f64) + 0.5)
                    / (((ov_hi - ov_lo) as f64) + 1.0)
            } else {
                0.5
            };
            let angle = FRAC_PI_2 * t.clamp(0.0, 1.0);
            out[0] = (matched_idx[0], angle.cos());
            out[1] = (matched_idx[1], angle.sin());
            return (out, 2);
        }

        let mut weights = [0.0_f64; MULTISAMPLE_MAX_VELOCITY_XFADE_LAYERS];
        let mut sum_sq = 0.0_f64;
        for i in 0..count {
            let z = &self.zones[matched_idx[i]];
            let center = 0.5 * ((z.low_vel as f64) + (z.high_vel as f64));
            let half_span = (0.5 * (z.high_vel.saturating_sub(z.low_vel) as f64)).max(0.5);
            let dist_norm = ((vel as f64) - center).abs() / (half_span + 1.0);
            let affinity = (1.0 - dist_norm.clamp(0.0, 0.99)).max(0.01);
            weights[i] = affinity;
            sum_sq += affinity * affinity;
        }
        let inv_norm = if sum_sq > 0.0 {
            1.0 / sum_sq.sqrt()
        } else {
            1.0 / (count as f64).sqrt()
        };
        for i in 0..count {
            out[i] = (matched_idx[i], weights[i] * inv_norm);
        }
        (out, count)
    }

    fn allocate_voice_slot(&mut self) -> usize {
        for (idx, v) in self.voices.iter().enumerate() {
            if !v.is_active() {
                return idx;
            }
        }
        let mut best_idx = 0_usize;
        let mut best_releasing = false;
        let mut best_level = f64::INFINITY;
        let mut best_age = 0_u64;

        for (idx, v) in self.voices.iter().enumerate() {
            let rel = v.is_releasing() || matches!(v.amp_env_stage(), AhdsrStage::Release);
            let lvl = v.amp_env_level();
            let age = v.age_samples();
            let take = if rel && !best_releasing {
                true
            } else if rel == best_releasing {
                lvl < best_level || ((lvl - best_level).abs() < 1e-9 && age > best_age)
            } else {
                false
            };
            if take {
                best_idx = idx;
                best_releasing = rel;
                best_level = lvl;
                best_age = age;
            }
        }
        best_idx
    }

    #[inline]
    fn compute_start_offset_mod(&self, velocity_norm: f64, zone: &RtZoneDescriptor) -> f64 {
        let mut offset = 0.0_f64;
        for slot in &self.cfg.mod_slots {
            if slot.enabled && matches!(slot.target, ModTarget::SampleStartOffset) {
                let src = match slot.source {
                    ModSource::Velocity => velocity_norm,
                    ModSource::ModWheel => self.mod_wheel,
                    ModSource::Aftertouch => self.aftertouch,
                    _ => 0.0,
                };
                offset += src * (slot.amount as f64);
            }
        }
        let span = zone.end_frame.saturating_sub(zone.start_frame) as f64;
        offset.clamp(0.0, span * 0.5)
    }

    fn handle_note_on(&mut self, midi_key: u8, velocity: u8) {
        if velocity == 0 {
            self.handle_note_off(midi_key, 0);
            return;
        }
        let key = midi_key.min(127);
        let had_held = self.has_held_keys();

        if matches!(self.cfg.play_mode, VoicePlayMode::LegatoGlide) && had_held {
            for voice in &mut self.voices {
                if voice.is_active() && !voice.is_release_voice() && !voice.is_steal_fading() {
                    voice.retrigger_legato(key, velocity, self.cfg.glide_time_ms);
                    self.mark_key_held(key, true);
                    self.last_triggered_key = key;
                    return;
                }
            }
        }

        let (matched_zones, match_count) = self.find_matching_zones(key, velocity, false);
        if match_count == 0 {
            return;
        }
        let steal_fade_samples =
            ((VOICE_STEAL_FADE_MS * 0.001 * self.sample_rate_hz) as usize).max(1);

        let mut glide_from: Option<f64> = None;
        if matches!(
            self.cfg.play_mode,
            VoicePlayMode::Mono | VoicePlayMode::LegatoGlide
        ) {
            for voice in &mut self.voices {
                if voice.is_active() && !voice.is_release_voice() {
                    glide_from = Some(voice.current_pitch_semitones());
                    voice.begin_steal_fade(steal_fade_samples);
                }
            }
        }

        let vel_norm = (velocity.min(127) as f64) / 127.0;
        for &(zone_idx, layer_gain) in &matched_zones[..match_count] {
            let zone = self.zones[zone_idx];
            let slot = self.allocate_voice_slot();
            if self.voices[slot].is_active() {
                let mut fade_slot = None;
                for (idx, v) in self.voices.iter().enumerate() {
                    if !v.is_active() {
                        fade_slot = Some(idx);
                        break;
                    }
                }
                if fade_slot.is_none() {
                    self.voices[slot].begin_steal_fade(steal_fade_samples);
                }
            }

            let rand_val = self.rng.next_f64_bipolar();
            let start_offset = self.compute_start_offset_mod(vel_norm, &zone);
            self.voices[slot].trigger(
                key,
                velocity,
                zone_idx,
                &zone,
                &self.cfg,
                start_offset,
                rand_val,
                glide_from,
            );
            self.voices[slot].set_velocity_layer_gain(layer_gain);
        }

        self.rr_counters[key as usize] = self.rr_counters[key as usize].wrapping_add(1);
        self.mark_key_held(key, true);
        self.last_triggered_key = key;
    }

    fn handle_note_off(&mut self, midi_key: u8, release_velocity: u8) {
        let key = midi_key.min(127);
        self.mark_key_held(key, false);

        for voice in &mut self.voices {
            if voice.is_active() && !voice.is_release_voice() && voice.midi_key() == key {
                voice.release(&self.cfg);
            }
        }

        let (rel_zones, rel_count) = self.find_matching_zones(key, release_velocity.max(64), true);
        for &(rel_zone_idx, layer_gain) in &rel_zones[..rel_count] {
            let zone = self.zones[rel_zone_idx];
            let slot = self.allocate_voice_slot();
            let rand_val = self.rng.next_f64_bipolar();
            self.voices[slot].trigger(
                key,
                release_velocity.max(1),
                rel_zone_idx,
                &zone,
                &self.cfg,
                0.0,
                rand_val,
                None,
            );
            self.voices[slot].set_velocity_layer_gain(layer_gain);
        }
    }

    #[inline]
    fn apply_event(&mut self, event: VoiceMidiEvent) {
        match event.kind {
            VoiceMidiEventKind::NoteOn => self.handle_note_on(event.midi_key, event.velocity),
            VoiceMidiEventKind::NoteOff => self.handle_note_off(event.midi_key, event.velocity),
            VoiceMidiEventKind::PitchBend => self.set_pitch_bend(event.value),
            VoiceMidiEventKind::ModWheel => self.set_mod_wheel(event.value),
            VoiceMidiEventKind::Aftertouch => self.set_aftertouch(event.value),
            VoiceMidiEventKind::Keyswitch => self.set_keyswitch_group(event.midi_key),
        }
    }

    fn consume_queued_events_at(&mut self, frame_offset: usize) {
        let mut write = 0_usize;
        let count = self.pending_event_count;
        for read in 0..count {
            let ev = self.pending_events[read];
            if ev.sample_offset <= frame_offset {
                self.apply_event(ev);
            } else {
                self.pending_events[write] = ev;
                write += 1;
            }
        }
        self.pending_event_count = write;
    }

    fn decrement_queued_offsets(&mut self, frames: usize) {
        for idx in 0..self.pending_event_count {
            self.pending_events[idx].sample_offset = self.pending_events[idx]
                .sample_offset
                .saturating_sub(frames);
        }
    }

    #[inline]
    fn render_frame_internal(
        &mut self,
        sample_banks_l: &[&[f32]],
        sample_banks_r: &[&[f32]],
    ) -> (f32, f32, u8, f32, f32, u64, u64) {
        let lfo2_val = self
            .lfo2
            .next_sample(self.cfg.lfo2_rate_hz as f64, self.sample_rate_hz);
        let mut lfo1_rate_mod = 0.0_f64;
        for slot in &self.cfg.mod_slots {
            if slot.enabled && matches!(slot.target, ModTarget::Lfo1RateHz) {
                let src = match slot.source {
                    ModSource::ModWheel => self.mod_wheel,
                    ModSource::Aftertouch => self.aftertouch,
                    ModSource::Lfo2 => lfo2_val,
                    _ => 0.0,
                };
                lfo1_rate_mod += src * (slot.amount as f64);
            }
        }
        let lfo1_rate = ((self.cfg.lfo1_rate_hz as f64) + lfo1_rate_mod).clamp(0.01, 40.0);
        let lfo1_val = self.lfo1.next_sample(lfo1_rate, self.sample_rate_hz);

        let ctrl = VoiceControlInputs {
            pitch_bend_semitones: self.pitch_bend_semitones,
            mod_wheel: self.mod_wheel,
            aftertouch: self.aftertouch,
            lfo1: lfo1_val,
            lfo2: lfo2_val,
        };

        let mut sum_l = 0.0_f64;
        let mut sum_r = 0.0_f64;
        let mut active_count = 0_u8;
        let mut env_peak = 0.0_f64;
        let mut eff_cutoff = self.cfg.filter.cutoff_hz as f64;
        let mut mask_lo = 0_u64;
        let mut mask_hi = 0_u64;
        let active_zones = &self.zones[..self.zone_count];

        for voice in &mut self.voices {
            if !voice.is_active() {
                continue;
            }
            let (vl, vr, env_val, cutoff) = voice.process_frame(
                active_zones,
                sample_banks_l,
                sample_banks_r,
                &self.cfg,
                &ctrl,
                &self.sinc_table,
            );
            sum_l += vl;
            sum_r += vr;
            if voice.is_active() {
                active_count = active_count.saturating_add(1);
                let k = voice.midi_key().min(127);
                if k < 64 {
                    mask_lo |= 1_u64 << k;
                } else {
                    mask_hi |= 1_u64 << (k - 64);
                }
                if env_val > env_peak {
                    env_peak = env_val;
                    eff_cutoff = cutoff;
                }
            }
        }

        let master_gain = db_to_linear(self.cfg.master_gain_db as f64);
        let out_l = sanitize_output_f32(sanitize_f64(sum_l * master_gain) as f32);
        let out_r = sanitize_output_f32(sanitize_f64(sum_r * master_gain) as f32);

        (
            out_l,
            out_r,
            active_count,
            env_peak as f32,
            eff_cutoff as f32,
            mask_lo,
            mask_hi,
        )
    }

    pub fn process_block(
        &mut self,
        sample_banks_l: &[&[f32]],
        sample_banks_r: &[&[f32]],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> VoiceEngineTelemetry {
        let frames = out_left.len().min(out_right.len());
        let mut telemetry = VoiceEngineTelemetry {
            active_keyswitch_group: self.active_keyswitch_group,
            last_triggered_key: self.last_triggered_key,
            filter_cutoff_hz_effective: self.cfg.filter.cutoff_hz,
            ..VoiceEngineTelemetry::default()
        };

        for frame_idx in 0..frames {
            self.consume_queued_events_at(frame_idx);
            let (l, r, active_count, env_peak, eff_cutoff, mask_lo, mask_hi) =
                self.render_frame_internal(sample_banks_l, sample_banks_r);
            out_left[frame_idx] = l;
            out_right[frame_idx] = r;
            let al = l.abs();
            let ar = r.abs();
            if al > telemetry.peak_left_linear {
                telemetry.peak_left_linear = al;
            }
            if ar > telemetry.peak_right_linear {
                telemetry.peak_right_linear = ar;
            }
            if env_peak > telemetry.amp_env_peak {
                telemetry.amp_env_peak = env_peak;
            }
            telemetry.active_voice_count = active_count;
            telemetry.active_key_mask_lo = mask_lo;
            telemetry.active_key_mask_hi = mask_hi;
            telemetry.filter_cutoff_hz_effective = eff_cutoff;
            telemetry.last_triggered_key = self.last_triggered_key;
        }
        self.decrement_queued_offsets(frames);

        if out_left.len() > frames {
            out_left[frames..].fill(0.0);
        }
        if out_right.len() > frames {
            out_right[frames..].fill(0.0);
        }
        telemetry
    }

    pub fn render_offline(
        &mut self,
        events: &[VoiceMidiEvent],
        sample_banks_l: &[&[f32]],
        sample_banks_r: &[&[f32]],
        total_frames: usize,
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> VoiceEngineTelemetry {
        let frames = total_frames.min(out_left.len()).min(out_right.len());
        let mut telemetry = VoiceEngineTelemetry {
            active_keyswitch_group: self.active_keyswitch_group,
            last_triggered_key: self.last_triggered_key,
            filter_cutoff_hz_effective: self.cfg.filter.cutoff_hz,
            ..VoiceEngineTelemetry::default()
        };

        for frame_idx in 0..frames {
            for ev in events {
                if ev.sample_offset == frame_idx {
                    self.apply_event(*ev);
                }
            }
            let (l, r, active_count, env_peak, eff_cutoff, mask_lo, mask_hi) =
                self.render_frame_internal(sample_banks_l, sample_banks_r);
            out_left[frame_idx] = l;
            out_right[frame_idx] = r;
            let al = l.abs();
            let ar = r.abs();
            if al > telemetry.peak_left_linear {
                telemetry.peak_left_linear = al;
            }
            if ar > telemetry.peak_right_linear {
                telemetry.peak_right_linear = ar;
            }
            if env_peak > telemetry.amp_env_peak {
                telemetry.amp_env_peak = env_peak;
            }
            telemetry.active_voice_count = active_count;
            telemetry.active_key_mask_lo = mask_lo;
            telemetry.active_key_mask_hi = mask_hi;
            telemetry.filter_cutoff_hz_effective = eff_cutoff;
            telemetry.last_triggered_key = self.last_triggered_key;
        }
        telemetry
    }
}
