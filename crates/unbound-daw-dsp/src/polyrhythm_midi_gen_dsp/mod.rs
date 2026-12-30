pub mod compiled_table;
pub mod polymeter_clock;
pub mod telemetry;
pub mod voice_tracker;

#[cfg(test)]
mod tests;

use thiserror::Error;

use crate::{BLOCK_FRAMES, DeterministicRng, RenderSeed};

pub use compiled_table::{
    CompiledLSystemBuffer, CompiledLane, CompiledMarkovTable, CompiledStep, CompiledStudioSnapshot,
    DEFAULT_BPM, DEFAULT_SAMPLE_RATE_HZ, LSystemSymbol, MAX_BPM, MAX_EVENTS_PER_BLOCK, MAX_LANES,
    MAX_LSYSTEM_SYMBOLS, MAX_MARKOV_STATES, MAX_MICROTIMING_MS, MAX_RATCHET_SUBDIV,
    MAX_SAMPLE_RATE_HZ, MAX_STEPS, MIN_BPM, MIN_SAMPLE_RATE_HZ, PolymeterRatio,
    build_euclidean_steps,
};
pub use polymeter_clock::{LaneClockState, PolyrhythmClockEngine, StepTriggerCandidate};
pub use telemetry::{
    PolyrhythmTelemetryFrame, clamp_midi_u8, sanitize_bpm, sanitize_gate_ratio,
    sanitize_microtiming_ms, sanitize_sample_rate, sanitize_swing, sanitize_unit_f32,
};
pub use voice_tracker::{
    ActiveNoteSlot, BlockWindow, FixedEventBlock, MAX_PENDING_RATCHETS, MAX_VOICES, MidiEventKind,
    NoteTriggerSpec, PendingRatchetSlot, RatchetTriggerSpec, ScheduledMidiEvent, VoiceTracker,
};

const MAX_LSYSTEM_STACK: usize = 16;
const MAX_EVENTS_PER_SEGMENT_LOOP: usize = 256;

#[derive(Debug, Error, Clone, Copy, PartialEq)]
pub enum PolyrhythmDspError {
    #[error("invalid sample rate: {0}")]
    InvalidSampleRate(f64),
    #[error("invalid bpm: {0}")]
    InvalidBpm(f64),
    #[error("invalid block frames: {0}")]
    InvalidBlockFrames(usize),
    #[error("invalid polymeter ratio on lane {lane}: {numerator}/{denominator}")]
    InvalidPolymeterRatio {
        lane: usize,
        numerator: u8,
        denominator: u8,
    },
    #[error("invalid step count on lane {lane}: {step_count}")]
    InvalidStepCount { lane: usize, step_count: u8 },
    #[error("invalid markov state count: {0}")]
    InvalidMarkovStateCount(u8),
    #[error("invalid l-system buffer length: {0}")]
    InvalidLSystemLength(u16),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransportState {
    pub is_playing: bool,
    pub bpm: f64,
    pub position_frames: u64,
    pub loop_enabled: bool,
    pub loop_start_frames: u64,
    pub loop_end_frames: u64,
}

impl Default for TransportState {
    fn default() -> Self {
        Self {
            is_playing: false,
            bpm: DEFAULT_BPM,
            position_frames: 0,
            loop_enabled: false,
            loop_start_frames: 0,
            loop_end_frames: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OfflineMidiEvent {
    pub abs_frame: u64,
    pub time_secs: f64,
    pub lane_index: u8,
    pub kind: MidiEventKind,
    pub pitch: u8,
    pub velocity: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PolyrhythmMidiGenProcessor {
    sample_rate_hz: f64,
    seed: RenderSeed,
    rng: DeterministicRng,
    snapshot: CompiledStudioSnapshot,
    clock: PolyrhythmClockEngine,
    voices: VoiceTracker,
    markov_state: u8,
    lsystem_cursor: u16,
    lsystem_pitch_offset: i8,
    lsystem_gate_scale: f32,
    lsystem_stack: [(i8, f32); MAX_LSYSTEM_STACK],
    lsystem_stack_len: u8,
    is_playing: bool,
    loop_enabled: bool,
    loop_start_frames: u64,
    loop_end_frames: u64,
}

impl PolyrhythmMidiGenProcessor {
    pub fn new(sample_rate_hz: f64, seed: RenderSeed) -> Self {
        let safe_sr = sanitize_sample_rate(sample_rate_hz);
        Self {
            sample_rate_hz: safe_sr,
            seed,
            rng: DeterministicRng::from_seed(seed),
            snapshot: CompiledStudioSnapshot::default(),
            clock: PolyrhythmClockEngine::new(safe_sr, DEFAULT_BPM),
            voices: VoiceTracker::new(),
            markov_state: 0,
            lsystem_cursor: 0,
            lsystem_pitch_offset: 0,
            lsystem_gate_scale: 1.0,
            lsystem_stack: [(0, 1.0); MAX_LSYSTEM_STACK],
            lsystem_stack_len: 0,
            is_playing: false,
            loop_enabled: false,
            loop_start_frames: 0,
            loop_end_frames: 0,
        }
    }

    pub fn try_new(sample_rate_hz: f64, seed: RenderSeed) -> Result<Self, PolyrhythmDspError> {
        if !sample_rate_hz.is_finite()
            || sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(PolyrhythmDspError::InvalidSampleRate(sample_rate_hz));
        }
        Ok(Self::new(sample_rate_hz, seed))
    }

    pub fn reset(&mut self) {
        self.rng = DeterministicRng::from_seed(self.seed);
        self.clock.reset();
        self.clock.set_bpm(self.snapshot.bpm);
        self.voices.reset();
        self.markov_state = 0;
        self.lsystem_cursor = 0;
        self.lsystem_pitch_offset = 0;
        self.lsystem_gate_scale = 1.0;
        self.lsystem_stack = [(0, 1.0); MAX_LSYSTEM_STACK];
        self.lsystem_stack_len = 0;
        self.is_playing = false;
    }

    pub fn load_snapshot(&mut self, snapshot: CompiledStudioSnapshot) {
        let clean = snapshot.sanitized();
        self.snapshot = clean;
        self.clock.set_bpm(clean.bpm);
        if self.markov_state >= clean.markov.state_count {
            self.markov_state %= clean.markov.state_count.max(1);
        }
        if clean.lsystem.len == 0 {
            self.lsystem_cursor = 0;
        } else {
            self.lsystem_cursor %= clean.lsystem.len;
        }
    }

    pub fn try_load_snapshot(
        &mut self,
        snapshot: CompiledStudioSnapshot,
    ) -> Result<(), PolyrhythmDspError> {
        snapshot.validate()?;
        self.load_snapshot(snapshot);
        Ok(())
    }

    pub fn set_transport(&mut self, state: TransportState, out: &mut FixedEventBlock) {
        let safe_bpm = sanitize_bpm(state.bpm);
        self.clock.set_bpm(safe_bpm);

        self.loop_enabled = state.loop_enabled && state.loop_end_frames > state.loop_start_frames;
        self.loop_start_frames = state.loop_start_frames;
        self.loop_end_frames = state.loop_end_frames;

        let was_playing = self.is_playing;
        let frame_jumped = state.position_frames != self.clock.current_frame();

        if was_playing && !state.is_playing {
            self.is_playing = false;
            self.voices.stop_and_flush(0, true, out);
            self.clock
                .seek_to_frame(state.position_frames, &self.snapshot.lanes);
            out.sort_stable_by_offset();
            return;
        }

        if frame_jumped {
            if self.voices.active_voice_count() > 0 {
                self.voices.stop_and_flush(0, false, out);
                out.sort_stable_by_offset();
            }
            self.clock
                .seek_to_frame(state.position_frames, &self.snapshot.lanes);
        }

        self.is_playing = state.is_playing;
    }

    pub fn stop_and_flush(&mut self, out: &mut FixedEventBlock) {
        self.is_playing = false;
        self.voices.stop_and_flush(0, true, out);
        out.sort_stable_by_offset();
    }

    pub const fn active_voice_count(&self) -> u8 {
        self.voices.active_voice_count()
    }

    pub const fn current_frame(&self) -> u64 {
        self.clock.current_frame()
    }

    pub fn process_block(
        &mut self,
        block_frames: usize,
        out: &mut FixedEventBlock,
    ) -> PolyrhythmTelemetryFrame {
        out.clear();
        if block_frames == 0 || !self.is_playing {
            return self.build_telemetry(0);
        }

        let mut lane_hit_mask = 0_u8;
        let mut remaining = block_frames;
        let mut seg_offset_base = 0_u32;

        while remaining > 0 {
            let seg_start = self.clock.current_frame();
            let mut seg_len = remaining;
            let mut hit_loop_end = false;

            if self.loop_enabled
                && self.loop_end_frames > self.loop_start_frames
                && seg_start < self.loop_end_frames
            {
                let dist = self.loop_end_frames - seg_start;
                if dist <= seg_len as u64 {
                    seg_len = dist as usize;
                    hit_loop_end = true;
                }
            }

            let seg_end = seg_start.saturating_add(seg_len as u64);
            lane_hit_mask |= self.process_contiguous_segment(
                seg_start,
                seg_end,
                seg_offset_base,
                block_frames,
                out,
            );
            self.clock.advance_to_frame(seg_end, &self.snapshot.lanes);

            remaining -= seg_len;
            seg_offset_base = seg_offset_base.saturating_add(seg_len as u32);

            if hit_loop_end {
                let flush_offset = seg_offset_base.min(block_frames.saturating_sub(1) as u32);
                self.voices.stop_and_flush(flush_offset, false, out);
                self.clock
                    .seek_to_frame(self.loop_start_frames, &self.snapshot.lanes);
            }
        }

        out.sort_stable_by_offset();
        self.build_telemetry(lane_hit_mask)
    }

    fn process_contiguous_segment(
        &mut self,
        seg_start: u64,
        seg_end: u64,
        seg_offset_base: u32,
        block_frames: usize,
        out: &mut FixedEventBlock,
    ) -> u8 {
        let mut lane_hit_mask = 0_u8;
        let mut guard = 0_usize;

        while guard < MAX_EVENTS_PER_SEGMENT_LOOP {
            guard += 1;

            let mut best_step: Option<StepTriggerCandidate> = None;
            for lane_idx in 0..MAX_LANES {
                if let Some(cand) = self.clock.peek_lane_next_trigger(
                    lane_idx,
                    &self.snapshot.lanes[lane_idx],
                    seg_start,
                    seg_end,
                ) {
                    let take = match best_step {
                        None => true,
                        Some(cur) => {
                            (cand.trigger_frame, cand.lane_index)
                                < (cur.trigger_frame, cur.lane_index)
                        }
                    };
                    if take {
                        best_step = Some(cand);
                    }
                }
            }

            let best_ratchet = self.voices.peek_earliest_ratchet(seg_end);

            match (best_step, best_ratchet) {
                (None, None) => break,
                (Some(step_cand), None) => {
                    self.voices.flush_due_note_offs_up_to(
                        step_cand.trigger_frame,
                        seg_start,
                        seg_offset_base,
                        block_frames,
                        out,
                    );
                    self.clock.consume_lane_step(step_cand.lane_index as usize);
                    if self.fire_step_candidate(
                        step_cand,
                        seg_start,
                        seg_offset_base,
                        block_frames,
                        out,
                    ) {
                        lane_hit_mask |= 1_u8 << step_cand.lane_index;
                    }
                }
                (None, Some((r_idx, ratchet))) => {
                    self.voices.flush_due_note_offs_up_to(
                        ratchet.trigger_frame,
                        seg_start,
                        seg_offset_base,
                        block_frames,
                        out,
                    );
                    if let Some(r) = self.voices.take_ratchet(r_idx) {
                        self.voices.trigger_note(
                            NoteTriggerSpec {
                                lane_index: r.lane_index,
                                pitch: r.pitch,
                                velocity: r.velocity,
                                trigger_frame: r.trigger_frame,
                                gate_frames: r.gate_frames,
                                mono_legato: r.mono_legato,
                            },
                            BlockWindow {
                                seg_start,
                                seg_offset_base,
                                block_frames,
                            },
                            out,
                        );
                        lane_hit_mask |= 1_u8 << r.lane_index;
                    }
                }
                (Some(step_cand), Some((r_idx, ratchet))) => {
                    if (ratchet.trigger_frame, ratchet.lane_index)
                        < (step_cand.trigger_frame, step_cand.lane_index)
                    {
                        self.voices.flush_due_note_offs_up_to(
                            ratchet.trigger_frame,
                            seg_start,
                            seg_offset_base,
                            block_frames,
                            out,
                        );
                        if let Some(r) = self.voices.take_ratchet(r_idx) {
                            self.voices.trigger_note(
                                NoteTriggerSpec {
                                    lane_index: r.lane_index,
                                    pitch: r.pitch,
                                    velocity: r.velocity,
                                    trigger_frame: r.trigger_frame,
                                    gate_frames: r.gate_frames,
                                    mono_legato: r.mono_legato,
                                },
                                BlockWindow {
                                    seg_start,
                                    seg_offset_base,
                                    block_frames,
                                },
                                out,
                            );
                            lane_hit_mask |= 1_u8 << r.lane_index;
                        }
                    } else {
                        self.voices.flush_due_note_offs_up_to(
                            step_cand.trigger_frame,
                            seg_start,
                            seg_offset_base,
                            block_frames,
                            out,
                        );
                        self.clock.consume_lane_step(step_cand.lane_index as usize);
                        if self.fire_step_candidate(
                            step_cand,
                            seg_start,
                            seg_offset_base,
                            block_frames,
                            out,
                        ) {
                            lane_hit_mask |= 1_u8 << step_cand.lane_index;
                        }
                    }
                }
            }
        }

        self.voices.flush_due_note_offs_before(
            seg_end,
            seg_start,
            seg_offset_base,
            block_frames,
            out,
        );
        lane_hit_mask
    }

    fn fire_step_candidate(
        &mut self,
        cand: StepTriggerCandidate,
        seg_start: u64,
        seg_offset_base: u32,
        block_frames: usize,
        out: &mut FixedEventBlock,
    ) -> bool {
        if !cand.step.active {
            return false;
        }
        let prob = sanitize_unit_f32(cand.step.probability);
        if prob <= 0.0 {
            return false;
        }
        if prob < 1.0 {
            let draw = self.rng.next_f64_unit() as f32;
            if draw > prob {
                return false;
            }
        }

        let lane = self.snapshot.lanes[cand.lane_index as usize];
        let mut pitch_i32 = cand.step.pitch as i32;
        let mut vel_i32 = cand.step.velocity as i32;
        let mut gate_ratio = cand.step.gate_ratio;

        if cand.step.markov_pitch_enabled {
            let u = self.rng.next_f64_unit();
            let next_state = self.snapshot.markov.sample_next(self.markov_state, u);
            self.markov_state = next_state;
            pitch_i32 += self.snapshot.markov.pitch_offset(next_state) as i32;
        }

        if cand.step.lsystem_mod_enabled && self.snapshot.lsystem.len > 0 {
            let (should_trigger, ls_pitch_delta, ls_vel_boost, ls_gate_scale) =
                self.advance_lsystem_turtle();
            if !should_trigger {
                return false;
            }
            pitch_i32 += ls_pitch_delta as i32;
            vel_i32 += ls_vel_boost as i32;
            gate_ratio = sanitize_gate_ratio(gate_ratio * ls_gate_scale);
        }

        let final_pitch = lane.clamp_pitch_to_range(pitch_i32);
        let final_vel = clamp_midi_u8(vel_i32);
        if final_vel == 0 {
            return false;
        }

        self.voices.schedule_note_with_ratchets(
            RatchetTriggerSpec {
                lane_index: cand.lane_index,
                pitch: final_pitch,
                velocity: final_vel,
                trigger_frame: cand.trigger_frame,
                step_frames: cand.step_frames,
                gate_ratio,
                ratchet_count: cand.step.ratchet_count,
                mono_legato: lane.mono_legato,
            },
            BlockWindow {
                seg_start,
                seg_offset_base,
                block_frames,
            },
            out,
        );
        true
    }

    fn advance_lsystem_turtle(&mut self) -> (bool, i8, u8, f32) {
        let len = self.snapshot.lsystem.len;
        if len == 0 {
            return (true, 0, 0, 1.0);
        }
        let mut steps_scanned = 0_u16;
        let mut vel_boost = 0_u8;
        while steps_scanned < 8 {
            let idx = (self.lsystem_cursor % len) as usize;
            let sym = self.snapshot.lsystem.symbols[idx];
            self.lsystem_cursor = (self.lsystem_cursor + 1) % len;
            steps_scanned += 1;

            match sym {
                LSystemSymbol::Trigger => {
                    return (
                        true,
                        self.lsystem_pitch_offset,
                        vel_boost,
                        self.lsystem_gate_scale,
                    );
                }
                LSystemSymbol::Rest => {
                    return (false, 0, 0, 1.0);
                }
                LSystemSymbol::PitchUp => {
                    self.lsystem_pitch_offset = self
                        .lsystem_pitch_offset
                        .saturating_add(self.snapshot.lsystem.semitone_step)
                        .clamp(-24, 24);
                }
                LSystemSymbol::PitchDown => {
                    self.lsystem_pitch_offset = self
                        .lsystem_pitch_offset
                        .saturating_sub(self.snapshot.lsystem.semitone_step)
                        .clamp(-24, 24);
                }
                LSystemSymbol::Accent => {
                    vel_boost = vel_boost.saturating_add(self.snapshot.lsystem.accent_boost);
                }
                LSystemSymbol::Push => {
                    let s_len = self.lsystem_stack_len as usize;
                    if s_len < MAX_LSYSTEM_STACK {
                        self.lsystem_stack[s_len] =
                            (self.lsystem_pitch_offset, self.lsystem_gate_scale);
                        self.lsystem_stack_len += 1;
                    }
                }
                LSystemSymbol::Pop => {
                    if self.lsystem_stack_len > 0 {
                        self.lsystem_stack_len -= 1;
                        let (saved_pitch, saved_gate) =
                            self.lsystem_stack[self.lsystem_stack_len as usize];
                        self.lsystem_pitch_offset = saved_pitch;
                        self.lsystem_gate_scale = saved_gate;
                    }
                }
                LSystemSymbol::GateDouble => {
                    self.lsystem_gate_scale = (self.lsystem_gate_scale * 2.0).clamp(0.25, 2.0);
                }
                LSystemSymbol::GateHalf => {
                    self.lsystem_gate_scale = (self.lsystem_gate_scale * 0.5).clamp(0.25, 2.0);
                }
            }
        }
        (
            true,
            self.lsystem_pitch_offset,
            vel_boost,
            self.lsystem_gate_scale,
        )
    }

    fn build_telemetry(&self, lane_hit_mask: u8) -> PolyrhythmTelemetryFrame {
        let mut lane_current_step = [0_u8; MAX_LANES];
        let mut lane_phase = [0.0_f32; MAX_LANES];
        for idx in 0..MAX_LANES {
            let st = self.clock.lane_state(idx);
            lane_current_step[idx] = st.current_step;
            lane_phase[idx] = sanitize_unit_f32(st.normalized_phase);
        }
        PolyrhythmTelemetryFrame {
            lane_current_step,
            lane_phase,
            lane_hit_mask,
            markov_state_index: self.markov_state,
            lsystem_cursor: self.lsystem_cursor,
            active_voice_count: self.voices.active_voice_count(),
            total_notes_triggered: self.voices.total_notes_triggered(),
            transport_frame: self.clock.current_frame(),
            is_playing: self.is_playing,
        }
    }
}

pub fn render_offline_events(
    snapshot: &CompiledStudioSnapshot,
    sample_rate_hz: f64,
    seed: RenderSeed,
    total_frames: u64,
) -> Vec<OfflineMidiEvent> {
    let safe_sr = sanitize_sample_rate(sample_rate_hz);
    let clean = snapshot.sanitized();
    let mut proc = PolyrhythmMidiGenProcessor::new(safe_sr, seed);
    proc.load_snapshot(clean);

    let mut block_out = FixedEventBlock::new();
    proc.set_transport(
        TransportState {
            is_playing: true,
            bpm: clean.bpm,
            position_frames: 0,
            loop_enabled: false,
            loop_start_frames: 0,
            loop_end_frames: 0,
        },
        &mut block_out,
    );

    let mut rendered = Vec::new();
    let offline_chunk = (BLOCK_FRAMES * 4) as u64;
    let mut cursor = 0_u64;
    while cursor < total_frames {
        let chunk = (total_frames - cursor).min(offline_chunk) as usize;
        proc.process_block(chunk, &mut block_out);
        for ev in block_out.as_slice() {
            let abs_frame = cursor + (ev.sample_offset as u64);
            rendered.push(OfflineMidiEvent {
                abs_frame,
                time_secs: (abs_frame as f64) / safe_sr,
                lane_index: ev.lane_index,
                kind: ev.kind,
                pitch: ev.pitch,
                velocity: ev.velocity,
            });
        }
        cursor += chunk as u64;
    }

    rendered
}
