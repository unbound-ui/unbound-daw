use std::f64::consts::PI;

use unbound_daw_core::timebase::SampleRate;

use crate::kernel::BlockOutput;
use crate::nodes::{NoteSource, db_to_linear};
use crate::plan::{MasterDcBlocker, equal_power_pan_gains};
use crate::smoother::{ParamSmoother, flush_denormal, param_key_hash};
use crate::telemetry::{DetailedAcousticReport, analyze_stereo_slices_detailed};
use crate::{BLOCK_FRAMES, DeterministicRng, RenderSeed};

use super::patch::{
    ChokeGroupId, CompiledSamplerMatrix, CompiledSamplerSlot, RoundRobinMode,
    SAMPLER_MATRIX_MAX_SEND_BUSES, SAMPLER_MATRIX_MAX_VOICES, SamplerAdsrConfig, SamplerFilterMode,
    SamplerMatrixError,
};

const HASH_GAIN: u64 = param_key_hash("gain");
const HASH_GAIN_DB: u64 = param_key_hash("gain_db");
const HASH_CUTOFF_SCALE: u64 = param_key_hash("cutoff_scale");
const HASH_TUNE_SEMITONES: u64 = param_key_hash("tune_semitones");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SamplerNoteEventKind {
    NoteOn {
        pitch: u8,
        velocity: u8,
        source: NoteSource,
    },
    NoteOff {
        pitch: u8,
        source: NoteSource,
    },
    AllNotesOff,
    ReleaseSequenceNotes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SamplerNoteEvent {
    pub sample_frame: u64,
    pub kind: SamplerNoteEventKind,
}

#[derive(Debug, Clone)]
pub struct SamplerMatrixOfflineOutput {
    pub sample_rate: SampleRate,
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub send_left: Vec<Vec<f32>>,
    pub send_right: Vec<Vec<f32>>,
    pub report: DetailedAcousticReport,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AdsrStage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Debug, Clone, Copy)]
struct AdsrEnvelope {
    stage: AdsrStage,
    level: f64,
    attack_step: f64,
    decay_step: f64,
    sustain_level: f64,
    release_step: f64,
}

impl AdsrEnvelope {
    const fn idle() -> Self {
        Self {
            stage: AdsrStage::Idle,
            level: 0.0,
            attack_step: 1.0,
            decay_step: 1.0,
            sustain_level: 1.0,
            release_step: 1.0,
        }
    }

    fn trigger(&mut self, cfg: SamplerAdsrConfig, sample_rate_hz: f64) {
        let attack_samples = (cfg.attack_ms * 0.001 * sample_rate_hz).round();
        let decay_samples = (cfg.decay_ms * 0.001 * sample_rate_hz).round();
        let release_samples = (cfg.release_ms * 0.001 * sample_rate_hz).max(1.0);

        self.sustain_level = cfg.sustain_level.clamp(0.0, 1.0);
        self.attack_step = if attack_samples <= 1.0 {
            1.0
        } else {
            1.0 / attack_samples
        };
        self.decay_step = if decay_samples <= 1.0 {
            1.0
        } else {
            (1.0 - self.sustain_level).max(0.0) / decay_samples
        };
        self.release_step = 1.0 / release_samples;

        if attack_samples <= 1.0 {
            self.level = 1.0;
            self.stage = if decay_samples <= 1.0 {
                self.level = self.sustain_level;
                AdsrStage::Sustain
            } else {
                AdsrStage::Decay
            };
        } else {
            self.level = 0.0;
            self.stage = AdsrStage::Attack;
        }
    }

    fn release(&mut self) {
        if !matches!(self.stage, AdsrStage::Idle | AdsrStage::Release) {
            self.stage = AdsrStage::Release;
        }
    }

    fn next(&mut self) -> f64 {
        match self.stage {
            AdsrStage::Idle => 0.0,
            AdsrStage::Attack => {
                self.level += self.attack_step;
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = AdsrStage::Decay;
                }
                self.level
            }
            AdsrStage::Decay => {
                if self.decay_step <= 0.0 || self.level <= self.sustain_level {
                    self.level = self.sustain_level;
                    self.stage = AdsrStage::Sustain;
                } else {
                    self.level -= self.decay_step;
                    if self.level <= self.sustain_level {
                        self.level = self.sustain_level;
                        self.stage = AdsrStage::Sustain;
                    }
                }
                self.level
            }
            AdsrStage::Sustain => self.sustain_level,
            AdsrStage::Release => {
                self.level -= self.release_step;
                if self.level <= 1e-6 {
                    self.level = 0.0;
                    self.stage = AdsrStage::Idle;
                }
                self.level
            }
        }
    }

    const fn is_idle(&self) -> bool {
        matches!(self.stage, AdsrStage::Idle)
    }
}

#[derive(Debug, Clone, Copy)]
struct VoiceSvfState {
    ic1eq_l: f64,
    ic2eq_l: f64,
    ic1eq_r: f64,
    ic2eq_r: f64,
}

impl VoiceSvfState {
    const fn zeroed() -> Self {
        Self {
            ic1eq_l: 0.0,
            ic2eq_l: 0.0,
            ic1eq_r: 0.0,
            ic2eq_r: 0.0,
        }
    }

    fn process(
        &mut self,
        in_l: f64,
        in_r: f64,
        cutoff_hz: f64,
        q: f64,
        mode: SamplerFilterMode,
        sample_rate_hz: f64,
    ) -> (f64, f64) {
        let max_cutoff = sample_rate_hz * 0.45;
        let clamped_c = cutoff_hz.clamp(20.0, max_cutoff);
        let clamped_q = q.clamp(0.1, 18.0);
        let g = (PI * clamped_c / sample_rate_hz).tan();
        let k = 1.0 / clamped_q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;

        let v3_l = in_l - self.ic2eq_l;
        let v1_l = a1 * self.ic1eq_l + a2 * v3_l;
        let v2_l = self.ic2eq_l + a2 * self.ic1eq_l + a3 * v3_l;
        self.ic1eq_l = flush_denormal(2.0 * v1_l - self.ic1eq_l);
        self.ic2eq_l = flush_denormal(2.0 * v2_l - self.ic2eq_l);

        let v3_r = in_r - self.ic2eq_r;
        let v1_r = a1 * self.ic1eq_r + a2 * v3_r;
        let v2_r = self.ic2eq_r + a2 * self.ic1eq_r + a3 * v3_r;
        self.ic1eq_r = flush_denormal(2.0 * v1_r - self.ic1eq_r);
        self.ic2eq_r = flush_denormal(2.0 * v2_r - self.ic2eq_r);

        match mode {
            SamplerFilterMode::Lowpass => (v2_l, v2_r),
            SamplerFilterMode::Bandpass => (v1_l, v1_r),
            SamplerFilterMode::Highpass => (in_l - k * v1_l - v2_l, in_r - k * v1_r - v2_r),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct SamplerVoice {
    active: bool,
    zone_idx: usize,
    slot_idx: usize,
    pitch: u8,
    source: NoteSource,
    choke_group: Option<ChokeGroupId>,
    velocity_gain: f64,
    base_pitch_semitones: f64,
    playhead: f64,
    amp_env: AdsrEnvelope,
    filter_env: AdsrEnvelope,
    svf: VoiceSvfState,
    choke_fade_left: usize,
    choke_fade_total: usize,
    choke_fade_start_gain: f64,
    trigger_order: u64,
}

impl SamplerVoice {
    const fn idle() -> Self {
        Self {
            active: false,
            zone_idx: 0,
            slot_idx: 0,
            pitch: 60,
            source: NoteSource::Sequence,
            choke_group: None,
            velocity_gain: 0.0,
            base_pitch_semitones: 0.0,
            playhead: 0.0,
            amp_env: AdsrEnvelope::idle(),
            filter_env: AdsrEnvelope::idle(),
            svf: VoiceSvfState::zeroed(),
            choke_fade_left: 0,
            choke_fade_total: 0,
            choke_fade_start_gain: 1.0,
            trigger_order: 0,
        }
    }

    fn start_choke_fade(&mut self, fade_frames: usize) {
        if !self.active {
            return;
        }
        let frames = fade_frames.max(1);
        let current_fade_gain = if self.choke_fade_total > 0 {
            (self.choke_fade_left as f64) / (self.choke_fade_total as f64)
                * self.choke_fade_start_gain
        } else {
            1.0
        };
        self.choke_fade_start_gain = current_fade_gain;
        self.choke_fade_total = frames;
        self.choke_fade_left = frames;
    }
}

#[derive(Debug, Clone, Copy)]
struct RoundRobinRuntimeState {
    mode: RoundRobinMode,
    step_cursor: u64,
    rng: DeterministicRng,
    last_slot: Option<usize>,
}

impl RoundRobinRuntimeState {
    fn new(mode: RoundRobinMode, group_id: u32) -> Self {
        let seed = match mode {
            RoundRobinMode::Sequential => RenderSeed::new(u64::from(group_id)),
            RoundRobinMode::SeededShuffle { seed } => RenderSeed::new(seed),
        };
        Self {
            mode,
            step_cursor: 0,
            rng: DeterministicRng::derive(seed, u64::from(group_id) ^ 0xA55A_3C3C),
            last_slot: None,
        }
    }

    fn reset(&mut self, group_id: u32) {
        *self = Self::new(self.mode, group_id);
    }

    fn next_slot(&mut self, slot_count: usize) -> usize {
        if slot_count <= 1 {
            self.step_cursor = self.step_cursor.wrapping_add(1);
            self.last_slot = Some(0);
            return 0;
        }
        match self.mode {
            RoundRobinMode::Sequential => {
                let idx = (self.step_cursor as usize) % slot_count;
                self.step_cursor = self.step_cursor.wrapping_add(1);
                self.last_slot = Some(idx);
                idx
            }
            RoundRobinMode::SeededShuffle { .. } => {
                let mut idx = (self.rng.next_u64() as usize) % slot_count;
                if self.last_slot == Some(idx) {
                    idx = (idx + 1) % slot_count;
                }
                self.step_cursor = self.step_cursor.wrapping_add(1);
                self.last_slot = Some(idx);
                idx
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct SamplerMatrixEngine {
    compiled: CompiledSamplerMatrix,
    voices: [SamplerVoice; SAMPLER_MATRIX_MAX_VOICES],
    rr_states: Vec<RoundRobinRuntimeState>,
    trigger_counter: u64,
    master_gain_smoother: ParamSmoother,
    cutoff_scale_smoother: ParamSmoother,
    tune_semitones_smoother: ParamSmoother,
    dc_blocker: MasterDcBlocker,
    scratch_l: [f64; BLOCK_FRAMES],
    scratch_r: [f64; BLOCK_FRAMES],
    scratch_send_l: [[f64; BLOCK_FRAMES]; SAMPLER_MATRIX_MAX_SEND_BUSES],
    scratch_send_r: [[f64; BLOCK_FRAMES]; SAMPLER_MATRIX_MAX_SEND_BUSES],
    current_frame: u64,
}

impl SamplerMatrixEngine {
    pub fn new(compiled: CompiledSamplerMatrix) -> Self {
        let sr = f64::from(compiled.sample_rate.get());
        let rr_states = compiled
            .round_robin_groups
            .iter()
            .map(|g| RoundRobinRuntimeState::new(g.mode, g.group_id))
            .collect();
        let master_gain_smoother = ParamSmoother::new(compiled.master_gain_linear, 8.0, sr);
        let cutoff_scale_smoother = ParamSmoother::new(1.0, 10.0, sr);
        let tune_semitones_smoother = ParamSmoother::new(0.0, 10.0, sr);
        let dc_blocker = MasterDcBlocker::new(compiled.sample_rate);
        Self {
            compiled,
            voices: [SamplerVoice::idle(); SAMPLER_MATRIX_MAX_VOICES],
            rr_states,
            trigger_counter: 0,
            master_gain_smoother,
            cutoff_scale_smoother,
            tune_semitones_smoother,
            dc_blocker,
            scratch_l: [0.0; BLOCK_FRAMES],
            scratch_r: [0.0; BLOCK_FRAMES],
            scratch_send_l: [[0.0; BLOCK_FRAMES]; SAMPLER_MATRIX_MAX_SEND_BUSES],
            scratch_send_r: [[0.0; BLOCK_FRAMES]; SAMPLER_MATRIX_MAX_SEND_BUSES],
            current_frame: 0,
        }
    }

    pub fn compiled(&self) -> &CompiledSamplerMatrix {
        &self.compiled
    }

    pub const fn current_frame(&self) -> u64 {
        self.current_frame
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices.iter().filter(|v| v.active).count()
    }

    pub fn reset(&mut self) {
        self.voices = [SamplerVoice::idle(); SAMPLER_MATRIX_MAX_VOICES];
        for (state, group) in self
            .rr_states
            .iter_mut()
            .zip(self.compiled.round_robin_groups.iter())
        {
            state.reset(group.group_id);
        }
        self.trigger_counter = 0;
        self.master_gain_smoother
            .reset(self.compiled.master_gain_linear);
        self.cutoff_scale_smoother.reset(1.0);
        self.tune_semitones_smoother.reset(0.0);
        self.dc_blocker = MasterDcBlocker::new(self.compiled.sample_rate);
        self.scratch_l.fill(0.0);
        self.scratch_r.fill(0.0);
        for buf in &mut self.scratch_send_l {
            buf.fill(0.0);
        }
        for buf in &mut self.scratch_send_r {
            buf.fill(0.0);
        }
        self.current_frame = 0;
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        match param_hash {
            HASH_GAIN => {
                self.master_gain_smoother.set_target(value.clamp(0.0, 4.0));
                true
            }
            HASH_GAIN_DB => {
                self.master_gain_smoother
                    .set_target(db_to_linear(value.clamp(-96.0, 12.0)));
                true
            }
            HASH_CUTOFF_SCALE => {
                self.cutoff_scale_smoother.set_target(value.clamp(0.1, 4.0));
                true
            }
            HASH_TUNE_SEMITONES => {
                self.tune_semitones_smoother
                    .set_target(value.clamp(-24.0, 24.0));
                true
            }
            _ => false,
        }
    }

    pub fn note_on(&mut self, pitch: u8, velocity: u8, source: NoteSource) {
        if velocity == 0 {
            self.note_off(pitch, source);
            return;
        }

        let sr = f64::from(self.compiled.sample_rate.get());
        let vel_norm = (f64::from(velocity.min(127)) / 127.0).clamp(1.0 / 127.0, 1.0);
        let vel_gain = vel_norm.powf(1.35);
        let choke_fade_frames = self.compiled.choke_fade_frames;
        let zone_count = self.compiled.zones.len();

        for zone_idx in 0..zone_count {
            let (
                key_min,
                key_max,
                vel_min,
                vel_max,
                pitch_track,
                root_key,
                rr_idx,
                choke_group,
                slot_count,
            ) = {
                let z = &self.compiled.zones[zone_idx];
                (
                    z.key_min,
                    z.key_max,
                    z.vel_min,
                    z.vel_max,
                    z.pitch_track,
                    z.root_key,
                    z.round_robin_group_idx,
                    z.choke_group,
                    z.slots.len(),
                )
            };

            if pitch < key_min || pitch > key_max || velocity < vel_min || velocity > vel_max {
                continue;
            }

            if let Some(cg) = choke_group {
                for voice in &mut self.voices {
                    if voice.active && voice.choke_group == Some(cg) {
                        voice.start_choke_fade(choke_fade_frames);
                    }
                }
            }

            if let Some(rr_group_idx) = rr_idx {
                let selected_slot = self.rr_states[rr_group_idx].next_slot(slot_count);
                self.spawn_voice(VoiceSpawnParams {
                    zone_idx,
                    slot_idx: selected_slot,
                    pitch,
                    source,
                    choke_group,
                    velocity_gain: vel_gain,
                    pitch_track,
                    root_key,
                    sample_rate_hz: sr,
                });
            } else {
                for slot_idx in 0..slot_count {
                    self.spawn_voice(VoiceSpawnParams {
                        zone_idx,
                        slot_idx,
                        pitch,
                        source,
                        choke_group,
                        velocity_gain: vel_gain,
                        pitch_track,
                        root_key,
                        sample_rate_hz: sr,
                    });
                }
            }
        }
    }

    pub fn note_off(&mut self, pitch: u8, source: NoteSource) {
        for voice in &mut self.voices {
            if voice.active && voice.pitch == pitch && voice.source == source {
                voice.amp_env.release();
                voice.filter_env.release();
            }
        }
    }

    pub fn release_sequence_notes(&mut self) {
        for voice in &mut self.voices {
            if voice.active && voice.source == NoteSource::Sequence {
                voice.amp_env.release();
                voice.filter_env.release();
            }
        }
    }

    pub fn all_notes_off(&mut self) {
        for voice in &mut self.voices {
            if voice.active {
                voice.amp_env.release();
                voice.filter_env.release();
            }
        }
    }

    pub fn hard_fade(&mut self, fade_frames: usize) {
        for voice in &mut self.voices {
            if voice.active {
                voice.start_choke_fade(fade_frames);
            }
        }
    }

    pub fn render_range(
        &mut self,
        out_l: &mut [f64; BLOCK_FRAMES],
        out_r: &mut [f64; BLOCK_FRAMES],
        start: usize,
        end: usize,
    ) {
        let clamped_start = start.min(BLOCK_FRAMES);
        let clamped_end = end.min(BLOCK_FRAMES);
        if clamped_start >= clamped_end {
            return;
        }
        self.render_range_internal(out_l, out_r, clamped_start, clamped_end, false);
    }

    pub fn process_block(&mut self, events: &[SamplerNoteEvent], out: &mut BlockOutput) {
        self.process_block_internal(events, out, false);
    }

    pub fn process_block_with_sends(
        &mut self,
        events: &[SamplerNoteEvent],
        out: &mut BlockOutput,
        send_l: &mut [[f64; BLOCK_FRAMES]],
        send_r: &mut [[f64; BLOCK_FRAMES]],
    ) -> Result<(), SamplerMatrixError> {
        let expected = self.compiled.send_bus_count;
        if send_l.len() != expected || send_r.len() != expected {
            return Err(SamplerMatrixError::InvalidSendBufferCount {
                provided: send_l.len().min(send_r.len()),
                expected,
            });
        }
        self.process_block_internal(events, out, true);
        for bus_idx in 0..expected {
            send_l[bus_idx].copy_from_slice(&self.scratch_send_l[bus_idx]);
            send_r[bus_idx].copy_from_slice(&self.scratch_send_r[bus_idx]);
        }
        Ok(())
    }

    pub fn render_offline(
        &mut self,
        events: &[SamplerNoteEvent],
        total_frames: usize,
    ) -> Result<SamplerMatrixOfflineOutput, SamplerMatrixError> {
        if total_frames == 0 {
            return Err(SamplerMatrixError::InvalidRenderFrames { total_frames });
        }

        self.reset();
        let send_count = self.compiled.send_bus_count;
        let mut left = Vec::with_capacity(total_frames);
        let mut right = Vec::with_capacity(total_frames);
        let mut send_left = vec![Vec::with_capacity(total_frames); send_count];
        let mut send_right = vec![Vec::with_capacity(total_frames); send_count];
        let mut block = BlockOutput::zeroed();
        let mut block_send_l = vec![[0.0_f64; BLOCK_FRAMES]; send_count];
        let mut block_send_r = vec![[0.0_f64; BLOCK_FRAMES]; send_count];

        let mut rendered = 0usize;
        while rendered < total_frames {
            if send_count > 0 {
                self.process_block_with_sends(
                    events,
                    &mut block,
                    &mut block_send_l,
                    &mut block_send_r,
                )?;
            } else {
                self.process_block(events, &mut block);
            }
            let take = (total_frames - rendered).min(BLOCK_FRAMES);
            left.extend_from_slice(&block.left[..take]);
            right.extend_from_slice(&block.right[..take]);
            for bus_idx in 0..send_count {
                for i in 0..take {
                    send_left[bus_idx].push(block_send_l[bus_idx][i] as f32);
                    send_right[bus_idx].push(block_send_r[bus_idx][i] as f32);
                }
            }
            rendered += take;
        }

        let report = analyze_stereo_slices_detailed(&left, &right, self.compiled.sample_rate);
        Ok(SamplerMatrixOfflineOutput {
            sample_rate: self.compiled.sample_rate,
            left,
            right,
            send_left,
            send_right,
            report,
        })
    }

    fn process_block_internal(
        &mut self,
        events: &[SamplerNoteEvent],
        out: &mut BlockOutput,
        accumulate_sends: bool,
    ) {
        let block_start = self.current_frame;
        let block_end = block_start.saturating_add(BLOCK_FRAMES as u64);

        self.scratch_l.fill(0.0);
        self.scratch_r.fill(0.0);
        if accumulate_sends {
            for bus_idx in 0..self.compiled.send_bus_count {
                self.scratch_send_l[bus_idx].fill(0.0);
                self.scratch_send_r[bus_idx].fill(0.0);
            }
        }

        let mut cursor = 0usize;
        while cursor < BLOCK_FRAMES {
            let mut next_offset = BLOCK_FRAMES;
            for ev in events {
                if ev.sample_frame >= block_start && ev.sample_frame < block_end {
                    let offset = (ev.sample_frame - block_start) as usize;
                    if offset >= cursor && offset < next_offset {
                        next_offset = offset;
                    }
                }
            }

            if next_offset > cursor {
                let mut tmp_l = [0.0_f64; BLOCK_FRAMES];
                let mut tmp_r = [0.0_f64; BLOCK_FRAMES];
                self.render_range_internal(
                    &mut tmp_l,
                    &mut tmp_r,
                    cursor,
                    next_offset,
                    accumulate_sends,
                );
                self.scratch_l[cursor..next_offset].copy_from_slice(&tmp_l[cursor..next_offset]);
                self.scratch_r[cursor..next_offset].copy_from_slice(&tmp_r[cursor..next_offset]);
                cursor = next_offset;
            }

            if cursor < BLOCK_FRAMES {
                let target_frame = block_start + (cursor as u64);
                for ev in events {
                    if ev.sample_frame == target_frame {
                        self.apply_event(ev.kind);
                    }
                }

                let mut has_later_event = false;
                let mut following_offset = BLOCK_FRAMES;
                for ev in events {
                    if ev.sample_frame > target_frame && ev.sample_frame < block_end {
                        let offset = (ev.sample_frame - block_start) as usize;
                        if offset < following_offset {
                            following_offset = offset;
                            has_later_event = true;
                        }
                    }
                }
                let seg_end = if has_later_event {
                    following_offset
                } else {
                    BLOCK_FRAMES
                };
                let mut tmp_l = [0.0_f64; BLOCK_FRAMES];
                let mut tmp_r = [0.0_f64; BLOCK_FRAMES];
                self.render_range_internal(
                    &mut tmp_l,
                    &mut tmp_r,
                    cursor,
                    seg_end,
                    accumulate_sends,
                );
                self.scratch_l[cursor..seg_end].copy_from_slice(&tmp_l[cursor..seg_end]);
                self.scratch_r[cursor..seg_end].copy_from_slice(&tmp_r[cursor..seg_end]);
                cursor = seg_end;
            }
        }

        if self.compiled.dc_block_enabled {
            self.dc_blocker
                .process_in_place(&mut self.scratch_l, &mut self.scratch_r);
        }

        let safety_limiter = self.compiled.safety_limiter_enabled;
        for i in 0..BLOCK_FRAMES {
            let l = sanitize_sample(self.scratch_l[i], safety_limiter);
            let r = sanitize_sample(self.scratch_r[i], safety_limiter);
            out.left[i] = l as f32;
            out.right[i] = r as f32;
        }

        if accumulate_sends {
            for bus_idx in 0..self.compiled.send_bus_count {
                for i in 0..BLOCK_FRAMES {
                    self.scratch_send_l[bus_idx][i] =
                        sanitize_sample(self.scratch_send_l[bus_idx][i], safety_limiter);
                    self.scratch_send_r[bus_idx][i] =
                        sanitize_sample(self.scratch_send_r[bus_idx][i], safety_limiter);
                }
            }
        }

        self.current_frame = block_end;
    }

    fn apply_event(&mut self, kind: SamplerNoteEventKind) {
        match kind {
            SamplerNoteEventKind::NoteOn {
                pitch,
                velocity,
                source,
            } => self.note_on(pitch, velocity, source),
            SamplerNoteEventKind::NoteOff { pitch, source } => self.note_off(pitch, source),
            SamplerNoteEventKind::AllNotesOff => self.all_notes_off(),
            SamplerNoteEventKind::ReleaseSequenceNotes => self.release_sequence_notes(),
        }
    }

    fn render_range_internal(
        &mut self,
        out_l: &mut [f64; BLOCK_FRAMES],
        out_r: &mut [f64; BLOCK_FRAMES],
        start: usize,
        end: usize,
        accumulate_sends: bool,
    ) {
        let sr = f64::from(self.compiled.sample_rate.get());
        let send_bus_count = self.compiled.send_bus_count;

        for i in start..end {
            out_l[i] = 0.0;
            out_r[i] = 0.0;
            let master_gain = self.master_gain_smoother.next();
            let cutoff_scale = self.cutoff_scale_smoother.next();
            let global_tune = self.tune_semitones_smoother.next();

            let mut sum_l = 0.0_f64;
            let mut sum_r = 0.0_f64;

            for voice in &mut self.voices {
                if !voice.active {
                    continue;
                }
                let slot = &self.compiled.zones[voice.zone_idx].slots[voice.slot_idx];
                let amp_level = voice.amp_env.next();
                if voice.amp_env.is_idle() {
                    voice.active = false;
                    continue;
                }

                let choke_gain = if voice.choke_fade_total > 0 {
                    if voice.choke_fade_left == 0 {
                        voice.active = false;
                        continue;
                    }
                    let frac = (voice.choke_fade_left as f64) / (voice.choke_fade_total as f64);
                    voice.choke_fade_left -= 1;
                    frac * voice.choke_fade_start_gain
                } else {
                    1.0
                };

                let (mut sample_l, mut sample_r) = sample_slot_interpolated(slot, voice.playhead);

                let filter_env = voice.filter_env.next();
                if slot.filter.enabled {
                    let mod_cutoff = (slot.filter.cutoff_hz
                        + filter_env * slot.filter.env_depth_hz)
                        * cutoff_scale;
                    let (fl, fr) = voice.svf.process(
                        sample_l,
                        sample_r,
                        mod_cutoff,
                        slot.filter.resonance_q,
                        slot.filter.mode,
                        sr,
                    );
                    sample_l = fl;
                    sample_r = fr;
                }

                let (pan_l, pan_r) = equal_power_pan_gains(slot.pan);
                let gain = voice.velocity_gain * slot.gain_linear * amp_level * choke_gain;
                let voice_l = sample_l * gain * pan_l;
                let voice_r = sample_r * gain * pan_r;

                sum_l += voice_l;
                sum_r += voice_r;

                if accumulate_sends {
                    for bus_idx in 0..send_bus_count {
                        let send_gain = slot.send_gains_linear[bus_idx];
                        if send_gain > 0.0 {
                            self.scratch_send_l[bus_idx][i] += voice_l * send_gain * master_gain;
                            self.scratch_send_r[bus_idx][i] += voice_r * send_gain * master_gain;
                        }
                    }
                }

                let total_semitones = voice.base_pitch_semitones + global_tune;
                let step = 2.0_f64.powf(total_semitones / 12.0);
                voice.playhead += step;

                if let Some(lr) = slot.loop_range {
                    let loop_end = lr.loop_end_frame as f64;
                    let wrap_start = (lr.loop_start_frame + lr.crossfade_frames) as f64;
                    let effective_len = (loop_end - wrap_start).max(1.0);
                    if voice.playhead >= loop_end {
                        voice.playhead = wrap_start + (voice.playhead - loop_end) % effective_len;
                    }
                } else if voice.playhead >= (slot.sample_end_frame as f64) {
                    voice.active = false;
                }
            }

            out_l[i] = sum_l * master_gain;
            out_r[i] = sum_r * master_gain;
        }
    }

    fn spawn_voice(&mut self, params: VoiceSpawnParams) {
        let voice_idx = self.allocate_voice_slot();
        let slot = &self.compiled.zones[params.zone_idx].slots[params.slot_idx];
        self.trigger_counter = self.trigger_counter.wrapping_add(1);

        let key_offset = if params.pitch_track {
            f64::from(params.pitch) - f64::from(params.root_key)
        } else {
            0.0
        };

        let voice = &mut self.voices[voice_idx];
        voice.active = true;
        voice.zone_idx = params.zone_idx;
        voice.slot_idx = params.slot_idx;
        voice.pitch = params.pitch;
        voice.source = params.source;
        voice.choke_group = params.choke_group;
        voice.velocity_gain = params.velocity_gain;
        voice.base_pitch_semitones = key_offset + slot.tune_semitones;
        voice.playhead = slot.sample_start_frame as f64;
        voice.amp_env.trigger(slot.amp_adsr, params.sample_rate_hz);
        voice
            .filter_env
            .trigger(slot.filter.env_adsr, params.sample_rate_hz);
        voice.svf = VoiceSvfState::zeroed();
        voice.choke_fade_left = 0;
        voice.choke_fade_total = 0;
        voice.choke_fade_start_gain = 1.0;
        voice.trigger_order = self.trigger_counter;
    }

    fn allocate_voice_slot(&self) -> usize {
        if let Some((idx, _)) = self.voices.iter().enumerate().find(|(_, v)| !v.active) {
            return idx;
        }
        let mut best_idx = 0usize;
        let mut best_score = (u8::MAX, u64::MAX);
        for (idx, v) in self.voices.iter().enumerate() {
            let priority = if v.choke_fade_total > 0 {
                0
            } else if matches!(v.amp_env.stage, AdsrStage::Release) {
                1
            } else {
                2
            };
            let score = (priority, v.trigger_order);
            if score < best_score {
                best_score = score;
                best_idx = idx;
            }
        }
        best_idx
    }
}

fn sample_slot_interpolated(slot: &CompiledSamplerSlot, pos: f64) -> (f64, f64) {
    let min_idx = slot.sample_start_frame;
    let max_idx = slot.sample_end_frame.saturating_sub(1);
    let (mut l, mut r) = hermite_sample_stereo(&slot.left, &slot.right, pos, min_idx, max_idx);

    if let Some(lr) = slot.loop_range
        && lr.crossfade_frames > 0
    {
        let xfade_start = (lr.loop_end_frame - lr.crossfade_frames) as f64;
        if pos >= xfade_start && pos < (lr.loop_end_frame as f64) {
            let t = ((pos - xfade_start) / (lr.crossfade_frames as f64)).clamp(0.0, 1.0);
            let wrap_pos = (lr.loop_start_frame as f64) + (pos - xfade_start);
            let (wl, wr) =
                hermite_sample_stereo(&slot.left, &slot.right, wrap_pos, min_idx, max_idx);
            let fade_out = (t * 0.5 * PI).cos();
            let fade_in = (t * 0.5 * PI).sin();
            l = l * fade_out + wl * fade_in;
            r = r * fade_out + wr * fade_in;
        }
    }

    (l, r)
}

fn hermite_sample_stereo(
    left: &[f32],
    right: &[f32],
    pos: f64,
    min_idx: usize,
    max_idx: usize,
) -> (f64, f64) {
    if left.is_empty() || right.is_empty() || min_idx > max_idx {
        return (0.0, 0.0);
    }
    let clamped_pos = pos.clamp(min_idx as f64, max_idx as f64);
    let i1 = (clamped_pos.floor() as usize).clamp(min_idx, max_idx);
    let frac = clamped_pos - (i1 as f64);
    let i0 = i1.saturating_sub(1).max(min_idx);
    let i2 = (i1 + 1).min(max_idx);
    let i3 = (i1 + 2).min(max_idx);

    let l = hermite_4pt(
        f64::from(left[i0]),
        f64::from(left[i1]),
        f64::from(left[i2]),
        f64::from(left[i3]),
        frac,
    );
    let r = hermite_4pt(
        f64::from(right[i0]),
        f64::from(right[i1]),
        f64::from(right[i2]),
        f64::from(right[i3]),
        frac,
    );
    (l, r)
}

#[inline]
fn hermite_4pt(y0: f64, y1: f64, y2: f64, y3: f64, t: f64) -> f64 {
    let c0 = y1;
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    ((c3 * t + c2) * t + c1) * t + c0
}

#[inline]
fn sanitize_sample(sample: f64, safety_limiter: bool) -> f64 {
    if !sample.is_finite() {
        return 0.0;
    }
    let flushed = flush_denormal(sample);
    if !safety_limiter {
        return flushed;
    }
    const KNEE: f64 = 0.90;
    const CEIL: f64 = 0.995;
    let abs = flushed.abs();
    if abs <= KNEE {
        flushed
    } else {
        let excess = abs - KNEE;
        let headroom = CEIL - KNEE;
        let shaped = KNEE + headroom * (excess / headroom).tanh();
        shaped.copysign(flushed)
    }
}

#[derive(Debug, Clone, Copy)]
struct VoiceSpawnParams {
    zone_idx: usize,
    slot_idx: usize,
    pitch: u8,
    source: NoteSource,
    choke_group: Option<ChokeGroupId>,
    velocity_gain: f64,
    pitch_track: bool,
    root_key: u8,
    sample_rate_hz: f64,
}
