use std::f64::consts::PI;

use crate::nodes::NoteSource;
use crate::nodes::drum_designer::config::{
    DRUM_DESIGNER_MAX_LAYERS_PER_PAD, DRUM_DESIGNER_MAX_VOICES, DRUM_DESIGNER_PAD_COUNT,
    DrumDesignerParams, DrumRoundRobinMode, MAX_DRUM_CHOKE_FADE_MS, MAX_PAD_FILTER_CUTOFF_HZ,
    MAX_PAD_FILTER_Q, MAX_PITCH_ENV_DECAY_MS, MAX_PITCH_ENV_ST, MIN_DRUM_CHOKE_FADE_MS,
    MIN_PAD_FILTER_CUTOFF_HZ, MIN_PAD_FILTER_Q, MIN_PITCH_ENV_DECAY_MS, MIN_PITCH_ENV_ST,
    PadFilterMode,
};
use crate::nodes::drum_designer::descriptor::{
    HASH_CHOKE_FADE_MS, HASH_MASTER_DRIVE, HASH_MASTER_GAIN, HASH_MASTER_PUNCH,
    HASH_ROUND_ROBIN_MODE, PAD_PARAM_HASH_TABLE_LEN, PadParamHashEntry, PadParamKind,
    build_pad_param_hash_table,
};
use crate::nodes::drum_designer::synth::{
    DrumDesignerVoice, SvfCoeffs, apply_soft_saturation, soft_clip_ceiling, synthesize_voice_sample,
};
use crate::plan::equal_power_pan_gains;
use crate::smoother::{ParamSmoother, flush_denormal};
use crate::{BLOCK_FRAMES, DeterministicRng, RenderSeed};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PadPeakSnapshot {
    pub peaks: [f64; DRUM_DESIGNER_PAD_COUNT],
    pub active_voices: [u8; DRUM_DESIGNER_PAD_COUNT],
    pub last_layer: [Option<u8>; DRUM_DESIGNER_PAD_COUNT],
}

impl Default for PadPeakSnapshot {
    fn default() -> Self {
        Self {
            peaks: [0.0; DRUM_DESIGNER_PAD_COUNT],
            active_voices: [0; DRUM_DESIGNER_PAD_COUNT],
            last_layer: [None; DRUM_DESIGNER_PAD_COUNT],
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlockerChannel {
    prev_in: f64,
    prev_out: f64,
    r: f64,
}

impl DcBlockerChannel {
    fn new(sample_rate_hz: f64) -> Self {
        let sr = sample_rate_hz.max(1.0);
        let r = (1.0 - (2.0 * PI * 10.0 / sr)).clamp(0.99, 0.9999);
        Self {
            prev_in: 0.0,
            prev_out: 0.0,
            r,
        }
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let out = flush_denormal(input - self.prev_in + self.r * self.prev_out);
        self.prev_in = input;
        self.prev_out = out;
        out
    }
}

#[derive(Debug, Clone)]
struct PadRuntimeState {
    gain_smoother: ParamSmoother,
    pan_smoother: ParamSmoother,
    cutoff_smoother: ParamSmoother,
    q_smoother: ParamSmoother,
    send_a_smoother: ParamSmoother,
    send_b_smoother: ParamSmoother,
    cached_cutoff_hz: f64,
    cached_q: f64,
    cached_coeffs: SvfCoeffs,
    rr_cursor: usize,
    last_rr_layer: Option<usize>,
    rr_rng: DeterministicRng,
    peak_level: f64,
}

impl PadRuntimeState {
    fn from_pad(
        pad: &crate::nodes::drum_designer::config::DrumPadConfig,
        sample_rate_hz: f64,
        rr_rng: DeterministicRng,
    ) -> Self {
        let max_cutoff = (sample_rate_hz * 0.45).max(MIN_PAD_FILTER_CUTOFF_HZ);
        let clamped_cutoff = pad
            .filter
            .cutoff_hz
            .clamp(MIN_PAD_FILTER_CUTOFF_HZ, max_cutoff);
        let clamped_q = pad.filter.q.clamp(MIN_PAD_FILTER_Q, MAX_PAD_FILTER_Q);
        Self {
            gain_smoother: ParamSmoother::new(pad.gain.clamp(0.0, 2.0), 6.0, sample_rate_hz),
            pan_smoother: ParamSmoother::new(pad.pan.clamp(-1.0, 1.0), 6.0, sample_rate_hz),
            cutoff_smoother: ParamSmoother::new(clamped_cutoff, 8.0, sample_rate_hz),
            q_smoother: ParamSmoother::new(clamped_q, 8.0, sample_rate_hz),
            send_a_smoother: ParamSmoother::new(pad.send_a.clamp(0.0, 1.0), 6.0, sample_rate_hz),
            send_b_smoother: ParamSmoother::new(pad.send_b.clamp(0.0, 1.0), 6.0, sample_rate_hz),
            cached_cutoff_hz: clamped_cutoff,
            cached_q: clamped_q,
            cached_coeffs: SvfCoeffs::compute(clamped_cutoff, clamped_q, sample_rate_hz),
            rr_cursor: 0,
            last_rr_layer: None,
            rr_rng,
            peak_level: 0.0,
        }
    }

    #[inline]
    fn coeffs_for(&mut self, cutoff_hz: f64, q: f64, sample_rate_hz: f64) -> SvfCoeffs {
        if (cutoff_hz - self.cached_cutoff_hz).abs() > 1e-9 || (q - self.cached_q).abs() > 1e-9 {
            self.cached_cutoff_hz = cutoff_hz;
            self.cached_q = q;
            self.cached_coeffs = SvfCoeffs::compute(cutoff_hz, q, sample_rate_hz);
        }
        self.cached_coeffs
    }
}

#[derive(Debug, Clone)]
pub struct DrumDesigner {
    params: DrumDesignerParams,
    sample_rate_hz: f64,
    seed: RenderSeed,
    salt: u64,
    voices: [DrumDesignerVoice; DRUM_DESIGNER_MAX_VOICES],
    pad_states: [PadRuntimeState; DRUM_DESIGNER_PAD_COUNT],
    pad_param_hashes: [PadParamHashEntry; PAD_PARAM_HASH_TABLE_LEN],
    trigger_counter: u64,
    master_gain_smoother: ParamSmoother,
    master_drive_smoother: ParamSmoother,
    master_punch_smoother: ParamSmoother,
    dc_main_l: DcBlockerChannel,
    dc_main_r: DcBlockerChannel,
    dc_send_a_l: DcBlockerChannel,
    dc_send_a_r: DcBlockerChannel,
    dc_send_b_l: DcBlockerChannel,
    dc_send_b_r: DcBlockerChannel,
}

impl DrumDesigner {
    pub fn new(
        params: DrumDesignerParams,
        sample_rate_hz: f64,
        seed: RenderSeed,
        salt: u64,
    ) -> Self {
        let sr = sample_rate_hz.max(1.0);
        let pad_states = std::array::from_fn(|idx| {
            let pad = &params.pads[idx];
            let pad_salt = salt
                ^ ((idx as u64)
                    .wrapping_add(1)
                    .wrapping_mul(0xD1B5_4A32_D192_ED03));
            PadRuntimeState::from_pad(pad, sr, DeterministicRng::derive(seed, pad_salt))
        });
        let base_rng = DeterministicRng::derive(seed, salt);
        Self {
            master_gain_smoother: ParamSmoother::new(params.master_gain.clamp(0.0, 2.0), 8.0, sr),
            master_drive_smoother: ParamSmoother::new(params.master_drive.clamp(0.0, 1.0), 8.0, sr),
            master_punch_smoother: ParamSmoother::new(params.master_punch.clamp(0.0, 1.0), 8.0, sr),
            params,
            sample_rate_hz: sr,
            seed,
            salt,
            voices: [DrumDesignerVoice::idle(base_rng); DRUM_DESIGNER_MAX_VOICES],
            pad_states,
            pad_param_hashes: build_pad_param_hash_table(),
            trigger_counter: 0,
            dc_main_l: DcBlockerChannel::new(sr),
            dc_main_r: DcBlockerChannel::new(sr),
            dc_send_a_l: DcBlockerChannel::new(sr),
            dc_send_a_r: DcBlockerChannel::new(sr),
            dc_send_b_l: DcBlockerChannel::new(sr),
            dc_send_b_r: DcBlockerChannel::new(sr),
        }
    }

    pub fn params(&self) -> &DrumDesignerParams {
        &self.params
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        match param_hash {
            HASH_MASTER_GAIN => {
                let clamped = value.clamp(0.0, 2.0);
                self.params.master_gain = clamped;
                self.master_gain_smoother.set_target(clamped);
                return true;
            }
            HASH_MASTER_DRIVE => {
                let clamped = value.clamp(0.0, 1.0);
                self.params.master_drive = clamped;
                self.master_drive_smoother.set_target(clamped);
                return true;
            }
            HASH_MASTER_PUNCH => {
                let clamped = value.clamp(0.0, 1.0);
                self.params.master_punch = clamped;
                self.master_punch_smoother.set_target(clamped);
                return true;
            }
            HASH_CHOKE_FADE_MS => {
                let clamped = value.clamp(MIN_DRUM_CHOKE_FADE_MS, MAX_DRUM_CHOKE_FADE_MS);
                self.params.choke_fade_ms = clamped;
                for pad in &mut self.params.pads {
                    pad.choke_fade_ms = clamped;
                }
                return true;
            }
            HASH_ROUND_ROBIN_MODE => {
                let mode = DrumRoundRobinMode::from_float_code(value);
                self.params.round_robin_mode = mode;
                for pad in &mut self.params.pads {
                    pad.round_robin_mode = mode;
                }
                return true;
            }
            _ => {}
        }

        let max_cutoff = (self.sample_rate_hz * 0.45).max(MIN_PAD_FILTER_CUTOFF_HZ);
        for entry in &self.pad_param_hashes {
            if entry.hash != param_hash {
                continue;
            }
            let pad_idx = entry.pad_index as usize;
            let pad = &mut self.params.pads[pad_idx];
            let state = &mut self.pad_states[pad_idx];
            match entry.kind {
                PadParamKind::Gain => {
                    let clamped = value.clamp(0.0, 2.0);
                    pad.gain = clamped;
                    state.gain_smoother.set_target(clamped);
                }
                PadParamKind::Pan => {
                    let clamped = value.clamp(-1.0, 1.0);
                    pad.pan = clamped;
                    state.pan_smoother.set_target(clamped);
                }
                PadParamKind::PitchEnvSt => {
                    pad.pitch_env.pitch_env_st = value.clamp(MIN_PITCH_ENV_ST, MAX_PITCH_ENV_ST);
                }
                PadParamKind::PitchEnvDecayMs => {
                    pad.pitch_env.pitch_env_decay_ms =
                        value.clamp(MIN_PITCH_ENV_DECAY_MS, MAX_PITCH_ENV_DECAY_MS);
                }
                PadParamKind::FineTuneCents => {
                    pad.pitch_env.fine_tune_cents = value.clamp(-100.0, 100.0);
                }
                PadParamKind::AttackPunch => {
                    pad.transient.attack_punch = value.clamp(0.0, 1.0);
                }
                PadParamKind::ClickBlend => {
                    pad.transient.click_blend = value.clamp(0.0, 1.0);
                }
                PadParamKind::BodySustain => {
                    pad.transient.body_sustain = value.clamp(0.0, 1.0);
                }
                PadParamKind::Drive => {
                    pad.transient.drive = value.clamp(0.0, 1.0);
                }
                PadParamKind::FilterMode => {
                    pad.filter.mode = PadFilterMode::from_float_code(value);
                }
                PadParamKind::FilterCutoffHz => {
                    let clamped = value
                        .clamp(MIN_PAD_FILTER_CUTOFF_HZ, MAX_PAD_FILTER_CUTOFF_HZ)
                        .min(max_cutoff);
                    pad.filter.cutoff_hz = clamped;
                    state.cutoff_smoother.set_target(clamped);
                }
                PadParamKind::FilterQ => {
                    let clamped = value.clamp(MIN_PAD_FILTER_Q, MAX_PAD_FILTER_Q);
                    pad.filter.q = clamped;
                    state.q_smoother.set_target(clamped);
                }
                PadParamKind::SendA => {
                    let clamped = value.clamp(0.0, 1.0);
                    pad.send_a = clamped;
                    state.send_a_smoother.set_target(clamped);
                }
                PadParamKind::SendB => {
                    let clamped = value.clamp(0.0, 1.0);
                    pad.send_b = clamped;
                    state.send_b_smoother.set_target(clamped);
                }
                PadParamKind::ChokeFadeMs => {
                    pad.choke_fade_ms = value.clamp(MIN_DRUM_CHOKE_FADE_MS, MAX_DRUM_CHOKE_FADE_MS);
                }
            }
            return true;
        }
        false
    }

    pub fn note_on(&mut self, pitch: u8, velocity: u8, _source: NoteSource) {
        if velocity == 0 {
            return;
        }
        let pad_idx = self.resolve_pad_index(pitch);
        let choke_group = self.params.pads[pad_idx].choke_group;
        let choke_fade_ms = self.params.pads[pad_idx]
            .choke_fade_ms
            .clamp(MIN_DRUM_CHOKE_FADE_MS, MAX_DRUM_CHOKE_FADE_MS);
        let choke_frames = ((choke_fade_ms * 0.001 * self.sample_rate_hz).round() as usize).max(1);

        if let Some(group) = choke_group {
            for voice in &mut self.voices {
                if voice.active && voice.choke_group == Some(group) {
                    voice.begin_fade(choke_frames);
                }
            }
        }

        let mut eligible = [(0usize, 0.0f64); DRUM_DESIGNER_MAX_LAYERS_PER_PAD];
        let mut eligible_count = 0usize;
        for (layer_idx, layer) in self.params.pads[pad_idx].layers.iter().enumerate() {
            if !layer.enabled {
                continue;
            }
            let weight = layer.velocity_zone.weight(velocity);
            if weight > 0.0 {
                eligible[eligible_count] = (layer_idx, weight);
                eligible_count += 1;
            }
        }

        if eligible_count == 0 {
            return;
        }

        let velocity_gain = (f64::from(velocity) / 127.0).clamp(0.0, 1.0);

        if self.params.pads[pad_idx].round_robin_enabled {
            let mode = self.params.pads[pad_idx].round_robin_mode;
            let chosen_pos =
                self.select_round_robin_candidate(pad_idx, eligible, eligible_count, mode);
            let (layer_idx, weight) = eligible[chosen_pos];
            self.pad_states[pad_idx].last_rr_layer = Some(layer_idx);
            self.spawn_voice(pad_idx, layer_idx, velocity_gain, weight, choke_group);
        } else {
            let mut last_layer = None;
            for &(layer_idx, weight) in eligible.iter().take(eligible_count) {
                last_layer = Some(layer_idx);
                self.spawn_voice(pad_idx, layer_idx, velocity_gain, weight, choke_group);
            }
            self.pad_states[pad_idx].last_rr_layer = last_layer;
        }
    }

    pub fn note_off(&mut self, _pitch: u8, _source: NoteSource) {}

    pub fn release_sequence_notes(&mut self) {}

    pub fn all_notes_off(&mut self) {
        self.hard_fade(64);
    }

    pub fn hard_fade(&mut self, fade_frames: usize) {
        let frames = fade_frames.max(1);
        for voice in &mut self.voices {
            if voice.active {
                voice.begin_fade(frames);
            }
        }
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices.iter().filter(|v| v.active).count()
    }

    pub fn active_voice_count_for_pad(&self, pad_index: usize) -> usize {
        if pad_index >= DRUM_DESIGNER_PAD_COUNT {
            return 0;
        }
        self.voices
            .iter()
            .filter(|v| v.active && (v.pad_index as usize) == pad_index)
            .count()
    }

    pub fn last_triggered_layer(&self, pad_index: usize) -> Option<usize> {
        self.pad_states.get(pad_index)?.last_rr_layer
    }

    pub fn pad_peak_snapshot(&self) -> PadPeakSnapshot {
        let mut snapshot = PadPeakSnapshot::default();
        for pad_idx in 0..DRUM_DESIGNER_PAD_COUNT {
            snapshot.peaks[pad_idx] = self.pad_states[pad_idx].peak_level;
            snapshot.last_layer[pad_idx] = self.pad_states[pad_idx].last_rr_layer.map(|v| v as u8);
        }
        for voice in &self.voices {
            if voice.active {
                let idx = voice.pad_index as usize;
                if idx < DRUM_DESIGNER_PAD_COUNT {
                    snapshot.active_voices[idx] = snapshot.active_voices[idx].saturating_add(1);
                }
            }
        }
        snapshot
    }

    pub fn reset_pad_peaks(&mut self) {
        for state in &mut self.pad_states {
            state.peak_level = 0.0;
        }
    }

    pub fn render_range(
        &mut self,
        out_l: &mut [f64; BLOCK_FRAMES],
        out_r: &mut [f64; BLOCK_FRAMES],
        start: usize,
        end: usize,
    ) {
        let mut dummy_a_l = [0.0_f64; BLOCK_FRAMES];
        let mut dummy_a_r = [0.0_f64; BLOCK_FRAMES];
        let mut dummy_b_l = [0.0_f64; BLOCK_FRAMES];
        let mut dummy_b_r = [0.0_f64; BLOCK_FRAMES];
        self.render_range_with_sends(
            out_l,
            out_r,
            &mut dummy_a_l,
            &mut dummy_a_r,
            &mut dummy_b_l,
            &mut dummy_b_r,
            start,
            end,
        );
    }

    #[expect(clippy::too_many_arguments)]
    pub fn render_range_with_sends(
        &mut self,
        out_l: &mut [f64; BLOCK_FRAMES],
        out_r: &mut [f64; BLOCK_FRAMES],
        send_a_l: &mut [f64; BLOCK_FRAMES],
        send_a_r: &mut [f64; BLOCK_FRAMES],
        send_b_l: &mut [f64; BLOCK_FRAMES],
        send_b_r: &mut [f64; BLOCK_FRAMES],
        start: usize,
        end: usize,
    ) {
        let clamped_start = start.min(BLOCK_FRAMES);
        let clamped_end = end.min(BLOCK_FRAMES);
        if clamped_start >= clamped_end {
            return;
        }

        out_l[clamped_start..clamped_end].fill(0.0);
        out_r[clamped_start..clamped_end].fill(0.0);
        send_a_l[clamped_start..clamped_end].fill(0.0);
        send_a_r[clamped_start..clamped_end].fill(0.0);
        send_b_l[clamped_start..clamped_end].fill(0.0);
        send_b_r[clamped_start..clamped_end].fill(0.0);

        let sr = self.sample_rate_hz;
        for i in clamped_start..clamped_end {
            let master_gain = self.master_gain_smoother.next() * 0.72;
            let master_drive = self.master_drive_smoother.next();
            let master_punch = self.master_punch_smoother.next();

            let mut pad_gains = [0.0_f64; DRUM_DESIGNER_PAD_COUNT];
            let mut pad_pan_l = [0.0_f64; DRUM_DESIGNER_PAD_COUNT];
            let mut pad_pan_r = [0.0_f64; DRUM_DESIGNER_PAD_COUNT];
            let mut pad_send_a = [0.0_f64; DRUM_DESIGNER_PAD_COUNT];
            let mut pad_send_b = [0.0_f64; DRUM_DESIGNER_PAD_COUNT];
            let mut pad_coeffs = [SvfCoeffs {
                k: 1.0,
                a1: 0.0,
                a2: 0.0,
                a3: 0.0,
            }; DRUM_DESIGNER_PAD_COUNT];

            for pad_idx in 0..DRUM_DESIGNER_PAD_COUNT {
                let state = &mut self.pad_states[pad_idx];
                pad_gains[pad_idx] = state.gain_smoother.next();
                let (pl, pr) = equal_power_pan_gains(state.pan_smoother.next());
                pad_pan_l[pad_idx] = pl;
                pad_pan_r[pad_idx] = pr;
                pad_send_a[pad_idx] = state.send_a_smoother.next();
                pad_send_b[pad_idx] = state.send_b_smoother.next();
                let cutoff = state.cutoff_smoother.next();
                let q = state.q_smoother.next();
                pad_coeffs[pad_idx] = state.coeffs_for(cutoff, q, sr);
            }

            let mut sum_l = 0.0_f64;
            let mut sum_r = 0.0_f64;
            let mut sum_sa_l = 0.0_f64;
            let mut sum_sa_r = 0.0_f64;
            let mut sum_sb_l = 0.0_f64;
            let mut sum_sb_r = 0.0_f64;

            for voice in &mut self.voices {
                if !voice.active {
                    continue;
                }
                let pad_idx = voice.pad_index as usize;
                let layer_idx = voice.layer_index as usize;
                let pad = &self.params.pads[pad_idx];
                let layer = &pad.layers[layer_idx];

                let (raw_l, raw_r, alive) =
                    synthesize_voice_sample(voice, pad, layer, sr, master_punch);

                let sat_l = apply_soft_saturation(raw_l, pad.transient.drive);
                let sat_r = apply_soft_saturation(raw_r, pad.transient.drive);

                let coeffs = pad_coeffs[pad_idx];
                let filt_l = voice.filter_l.process(
                    sat_l,
                    coeffs.k,
                    coeffs.a1,
                    coeffs.a2,
                    coeffs.a3,
                    pad.filter.mode,
                );
                let filt_r = voice.filter_r.process(
                    sat_r,
                    coeffs.k,
                    coeffs.a1,
                    coeffs.a2,
                    coeffs.a3,
                    pad.filter.mode,
                );

                let fade_mul = if voice.fade_left > 0 {
                    let frac = (voice.fade_left as f64) / (voice.fade_total.max(1) as f64);
                    let smooth_mul = 0.5 - 0.5 * (PI * frac).cos();
                    voice.fade_left -= 1;
                    if voice.fade_left == 0 {
                        voice.active = false;
                    }
                    smooth_mul
                } else {
                    1.0
                };

                let amp = voice.velocity_gain * pad_gains[pad_idx] * fade_mul;
                let voice_l = filt_l * amp * pad_pan_l[pad_idx];
                let voice_r = filt_r * amp * pad_pan_r[pad_idx];

                let voice_peak = voice_l.abs().max(voice_r.abs());
                if voice_peak > self.pad_states[pad_idx].peak_level {
                    self.pad_states[pad_idx].peak_level = voice_peak.min(1.0);
                }

                sum_l += voice_l;
                sum_r += voice_r;
                sum_sa_l += voice_l * pad_send_a[pad_idx];
                sum_sa_r += voice_r * pad_send_a[pad_idx];
                sum_sb_l += voice_l * pad_send_b[pad_idx];
                sum_sb_r += voice_r * pad_send_b[pad_idx];

                voice.age_samples += 1;
                if !alive {
                    voice.active = false;
                }
            }

            let main_l = soft_clip_ceiling(
                self.dc_main_l
                    .process(apply_soft_saturation(sum_l * master_gain, master_drive)),
            );
            let main_r = soft_clip_ceiling(
                self.dc_main_r
                    .process(apply_soft_saturation(sum_r * master_gain, master_drive)),
            );
            out_l[i] = main_l;
            out_r[i] = main_r;
            send_a_l[i] = soft_clip_ceiling(self.dc_send_a_l.process(sum_sa_l * master_gain));
            send_a_r[i] = soft_clip_ceiling(self.dc_send_a_r.process(sum_sa_r * master_gain));
            send_b_l[i] = soft_clip_ceiling(self.dc_send_b_l.process(sum_sb_l * master_gain));
            send_b_r[i] = soft_clip_ceiling(self.dc_send_b_r.process(sum_sb_r * master_gain));
        }
    }

    fn resolve_pad_index(&self, pitch: u8) -> usize {
        for (idx, pad) in self.params.pads.iter().enumerate() {
            if pad.midi_note == pitch {
                return idx;
            }
        }
        (pitch as usize) % DRUM_DESIGNER_PAD_COUNT
    }

    fn select_round_robin_candidate(
        &mut self,
        pad_idx: usize,
        eligible: [(usize, f64); DRUM_DESIGNER_MAX_LAYERS_PER_PAD],
        eligible_count: usize,
        mode: DrumRoundRobinMode,
    ) -> usize {
        if eligible_count <= 1 {
            return 0;
        }
        let state = &mut self.pad_states[pad_idx];
        match mode {
            DrumRoundRobinMode::Sequential => {
                let pos = state.rr_cursor % eligible_count;
                state.rr_cursor = state.rr_cursor.wrapping_add(1);
                pos
            }
            DrumRoundRobinMode::DeterministicRandom => {
                (state.rr_rng.next_u64() as usize) % eligible_count
            }
            DrumRoundRobinMode::NoRepeat => {
                let last = state.last_rr_layer;
                let mut prev_pos = None;
                for (pos, &(layer_idx, _)) in eligible.iter().take(eligible_count).enumerate() {
                    if Some(layer_idx) == last {
                        prev_pos = Some(pos);
                        break;
                    }
                }
                if let Some(skip_pos) = prev_pos {
                    let pick = (state.rr_rng.next_u64() as usize) % (eligible_count - 1);
                    if pick >= skip_pos { pick + 1 } else { pick }
                } else {
                    (state.rr_rng.next_u64() as usize) % eligible_count
                }
            }
        }
    }

    fn spawn_voice(
        &mut self,
        pad_idx: usize,
        layer_idx: usize,
        velocity_gain: f64,
        layer_weight: f64,
        choke_group: Option<crate::nodes::drum_designer::config::DrumChokeGroupId>,
    ) {
        let slot = self.select_voice_slot();
        self.trigger_counter = self.trigger_counter.wrapping_add(1);
        let voice_salt = self.salt
            ^ self.trigger_counter.wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ ((pad_idx as u64) << 8)
            ^ (layer_idx as u64);
        let mut voice = DrumDesignerVoice::idle(DeterministicRng::derive(self.seed, voice_salt));
        voice.active = true;
        voice.pad_index = pad_idx as u8;
        voice.layer_index = layer_idx as u8;
        voice.choke_group = choke_group;
        voice.velocity_gain = velocity_gain;
        voice.layer_weight = layer_weight;
        voice.trigger_order = self.trigger_counter;
        self.voices[slot] = voice;
    }

    fn select_voice_slot(&self) -> usize {
        if let Some((idx, _)) = self.voices.iter().enumerate().find(|(_, v)| !v.active) {
            return idx;
        }
        self.voices
            .iter()
            .enumerate()
            .min_by_key(|(_, v)| v.trigger_order)
            .map_or(0, |(idx, _)| idx)
    }
}
