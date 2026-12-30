use crate::polyrhythm_midi_gen_dsp::compiled_table::{MAX_EVENTS_PER_BLOCK, MAX_RATCHET_SUBDIV};

pub const MAX_VOICES: usize = 64;
pub const MAX_PENDING_RATCHETS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiEventKind {
    NoteOn,
    NoteOff,
    AllNotesOff,
}

impl MidiEventKind {
    const fn sort_rank(self) -> u8 {
        match self {
            Self::NoteOff => 0,
            Self::AllNotesOff => 1,
            Self::NoteOn => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScheduledMidiEvent {
    pub sample_offset: u32,
    pub lane_index: u8,
    pub kind: MidiEventKind,
    pub pitch: u8,
    pub velocity: u8,
}

impl Default for ScheduledMidiEvent {
    fn default() -> Self {
        Self {
            sample_offset: 0,
            lane_index: 0,
            kind: MidiEventKind::NoteOff,
            pitch: 0,
            velocity: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixedEventBlock {
    events: [ScheduledMidiEvent; MAX_EVENTS_PER_BLOCK],
    len: usize,
    overflow_count: u32,
}

impl Default for FixedEventBlock {
    fn default() -> Self {
        Self::new()
    }
}

impl FixedEventBlock {
    pub const fn new() -> Self {
        Self {
            events: [ScheduledMidiEvent {
                sample_offset: 0,
                lane_index: 0,
                kind: MidiEventKind::NoteOff,
                pitch: 0,
                velocity: 0,
            }; MAX_EVENTS_PER_BLOCK],
            len: 0,
            overflow_count: 0,
        }
    }

    pub fn clear(&mut self) {
        self.len = 0;
        self.overflow_count = 0;
    }

    pub fn push(&mut self, event: ScheduledMidiEvent) -> bool {
        if self.len < MAX_EVENTS_PER_BLOCK {
            self.events[self.len] = event;
            self.len += 1;
            true
        } else {
            self.overflow_count = self.overflow_count.saturating_add(1);
            false
        }
    }

    pub fn as_slice(&self) -> &[ScheduledMidiEvent] {
        &self.events[..self.len]
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub const fn overflow_count(&self) -> u32 {
        self.overflow_count
    }

    pub fn sort_stable_by_offset(&mut self) {
        let mut i = 1_usize;
        while i < self.len {
            let key = self.events[i];
            let key_tuple = (
                key.sample_offset,
                key.kind.sort_rank(),
                key.lane_index,
                key.pitch,
            );
            let mut j = i;
            while j > 0 {
                let prev = self.events[j - 1];
                let prev_tuple = (
                    prev.sample_offset,
                    prev.kind.sort_rank(),
                    prev.lane_index,
                    prev.pitch,
                );
                if prev_tuple > key_tuple {
                    self.events[j] = prev;
                    j -= 1;
                } else {
                    break;
                }
            }
            self.events[j] = key;
            i += 1;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ActiveNoteSlot {
    pub active: bool,
    pub lane_index: u8,
    pub pitch: u8,
    pub start_frame: u64,
    pub end_frame: u64,
    pub age_seq: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockWindow {
    pub seg_start: u64,
    pub seg_offset_base: u32,
    pub block_frames: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteTriggerSpec {
    pub lane_index: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub trigger_frame: u64,
    pub gate_frames: u64,
    pub mono_legato: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RatchetTriggerSpec {
    pub lane_index: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub trigger_frame: u64,
    pub step_frames: f64,
    pub gate_ratio: f32,
    pub ratchet_count: u8,
    pub mono_legato: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingRatchetSlot {
    pub active: bool,
    pub lane_index: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub trigger_frame: u64,
    pub gate_frames: u64,
    pub mono_legato: bool,
}

impl Default for PendingRatchetSlot {
    fn default() -> Self {
        Self {
            active: false,
            lane_index: 0,
            pitch: 0,
            velocity: 0,
            trigger_frame: 0,
            gate_frames: 1,
            mono_legato: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoiceTracker {
    slots: [ActiveNoteSlot; MAX_VOICES],
    pending_ratchets: [PendingRatchetSlot; MAX_PENDING_RATCHETS],
    next_age_seq: u64,
    active_count: u8,
    total_notes_triggered: u64,
}

impl Default for VoiceTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl VoiceTracker {
    pub const fn new() -> Self {
        Self {
            slots: [ActiveNoteSlot {
                active: false,
                lane_index: 0,
                pitch: 0,
                start_frame: 0,
                end_frame: 0,
                age_seq: 0,
            }; MAX_VOICES],
            pending_ratchets: [PendingRatchetSlot {
                active: false,
                lane_index: 0,
                pitch: 0,
                velocity: 0,
                trigger_frame: 0,
                gate_frames: 1,
                mono_legato: false,
            }; MAX_PENDING_RATCHETS],
            next_age_seq: 0,
            active_count: 0,
            total_notes_triggered: 0,
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    pub const fn active_voice_count(&self) -> u8 {
        self.active_count
    }

    pub const fn total_notes_triggered(&self) -> u64 {
        self.total_notes_triggered
    }

    pub fn flush_due_note_offs_up_to(
        &mut self,
        inclusive_frame: u64,
        seg_start: u64,
        seg_offset_base: u32,
        block_frames: usize,
        out: &mut FixedEventBlock,
    ) {
        let max_offset = block_frames.saturating_sub(1) as u32;
        for slot in &mut self.slots {
            if slot.active && slot.end_frame <= inclusive_frame {
                let rel = slot.end_frame.saturating_sub(seg_start) as u32;
                let sample_offset = seg_offset_base.saturating_add(rel).min(max_offset);
                out.push(ScheduledMidiEvent {
                    sample_offset,
                    lane_index: slot.lane_index,
                    kind: MidiEventKind::NoteOff,
                    pitch: slot.pitch,
                    velocity: 0,
                });
                slot.active = false;
                self.active_count = self.active_count.saturating_sub(1);
            }
        }
    }

    pub fn flush_due_note_offs_before(
        &mut self,
        exclusive_end_frame: u64,
        seg_start: u64,
        seg_offset_base: u32,
        block_frames: usize,
        out: &mut FixedEventBlock,
    ) {
        if exclusive_end_frame == 0 {
            return;
        }
        self.flush_due_note_offs_up_to(
            exclusive_end_frame - 1,
            seg_start,
            seg_offset_base,
            block_frames,
            out,
        );
    }

    pub fn peek_earliest_ratchet(&self, seg_end: u64) -> Option<(usize, PendingRatchetSlot)> {
        let mut best: Option<(usize, PendingRatchetSlot)> = None;
        for (idx, slot) in self.pending_ratchets.iter().enumerate() {
            if slot.active && slot.trigger_frame < seg_end {
                let replace = match best {
                    None => true,
                    Some((_, cur)) => {
                        (slot.trigger_frame, slot.lane_index, slot.pitch)
                            < (cur.trigger_frame, cur.lane_index, cur.pitch)
                    }
                };
                if replace {
                    best = Some((idx, *slot));
                }
            }
        }
        best
    }

    pub fn take_ratchet(&mut self, idx: usize) -> Option<PendingRatchetSlot> {
        if idx < MAX_PENDING_RATCHETS && self.pending_ratchets[idx].active {
            let item = self.pending_ratchets[idx];
            self.pending_ratchets[idx].active = false;
            Some(item)
        } else {
            None
        }
    }

    pub fn trigger_note(
        &mut self,
        spec: NoteTriggerSpec,
        window: BlockWindow,
        out: &mut FixedEventBlock,
    ) {
        let safe_pitch = spec.pitch.min(127);
        let safe_vel = spec.velocity.min(127);
        if safe_vel == 0 {
            return;
        }
        let max_offset = window.block_frames.saturating_sub(1) as u32;
        let rel = spec.trigger_frame.saturating_sub(window.seg_start) as u32;
        let sample_offset = window.seg_offset_base.saturating_add(rel).min(max_offset);

        for slot in &mut self.slots {
            if !slot.active {
                continue;
            }
            let same_lane_legato = spec.mono_legato && slot.lane_index == spec.lane_index;
            let same_pitch_retrigger =
                slot.lane_index == spec.lane_index && slot.pitch == safe_pitch;
            if same_lane_legato || same_pitch_retrigger {
                out.push(ScheduledMidiEvent {
                    sample_offset,
                    lane_index: slot.lane_index,
                    kind: MidiEventKind::NoteOff,
                    pitch: slot.pitch,
                    velocity: 0,
                });
                slot.active = false;
                self.active_count = self.active_count.saturating_sub(1);
            }
        }

        let target_idx = self.acquire_slot(sample_offset, out);
        let end_frame = spec.trigger_frame.saturating_add(spec.gate_frames.max(1));
        self.slots[target_idx] = ActiveNoteSlot {
            active: true,
            lane_index: spec.lane_index,
            pitch: safe_pitch,
            start_frame: spec.trigger_frame,
            end_frame,
            age_seq: self.next_age_seq,
        };
        self.next_age_seq = self.next_age_seq.saturating_add(1);
        self.active_count = self.active_count.saturating_add(1);
        self.total_notes_triggered = self.total_notes_triggered.saturating_add(1);

        out.push(ScheduledMidiEvent {
            sample_offset,
            lane_index: spec.lane_index,
            kind: MidiEventKind::NoteOn,
            pitch: safe_pitch,
            velocity: safe_vel,
        });
    }

    pub fn schedule_note_with_ratchets(
        &mut self,
        spec: RatchetTriggerSpec,
        window: BlockWindow,
        out: &mut FixedEventBlock,
    ) {
        let subdiv = spec.ratchet_count.clamp(1, MAX_RATCHET_SUBDIV);
        let safe_step_frames = if spec.step_frames.is_finite() && spec.step_frames >= 1.0 {
            spec.step_frames
        } else {
            1.0
        };
        let sub_step = (safe_step_frames / (subdiv as f64)).max(1.0);
        let safe_gate = if spec.gate_ratio.is_finite() {
            (spec.gate_ratio as f64).clamp(0.05, 1.0)
        } else {
            0.5
        };
        let gate_frames = (sub_step * safe_gate).round().max(1.0) as u64;

        self.trigger_note(
            NoteTriggerSpec {
                lane_index: spec.lane_index,
                pitch: spec.pitch,
                velocity: spec.velocity,
                trigger_frame: spec.trigger_frame,
                gate_frames,
                mono_legato: spec.mono_legato,
            },
            window,
            out,
        );

        for r in 1..subdiv {
            let offset_frames = ((r as f64) * sub_step).round().max(1.0) as u64;
            let sub_trigger = spec.trigger_frame.saturating_add(offset_frames);
            self.enqueue_ratchet(PendingRatchetSlot {
                active: true,
                lane_index: spec.lane_index,
                pitch: spec.pitch.min(127),
                velocity: spec.velocity.min(127),
                trigger_frame: sub_trigger,
                gate_frames,
                mono_legato: spec.mono_legato,
            });
        }
    }

    pub fn stop_and_flush(
        &mut self,
        sample_offset: u32,
        emit_all_notes_off: bool,
        out: &mut FixedEventBlock,
    ) {
        for r in &mut self.pending_ratchets {
            r.active = false;
        }
        for slot in &mut self.slots {
            if slot.active {
                out.push(ScheduledMidiEvent {
                    sample_offset,
                    lane_index: slot.lane_index,
                    kind: MidiEventKind::NoteOff,
                    pitch: slot.pitch,
                    velocity: 0,
                });
                slot.active = false;
            }
        }
        self.active_count = 0;
        if emit_all_notes_off {
            out.push(ScheduledMidiEvent {
                sample_offset,
                lane_index: 0,
                kind: MidiEventKind::AllNotesOff,
                pitch: 0,
                velocity: 0,
            });
        }
    }

    fn acquire_slot(&mut self, sample_offset: u32, out: &mut FixedEventBlock) -> usize {
        for (idx, slot) in self.slots.iter().enumerate() {
            if !slot.active {
                return idx;
            }
        }
        let mut oldest_idx = 0_usize;
        let mut oldest_seq = u64::MAX;
        for (idx, slot) in self.slots.iter().enumerate() {
            if slot.age_seq < oldest_seq {
                oldest_seq = slot.age_seq;
                oldest_idx = idx;
            }
        }
        let victim = self.slots[oldest_idx];
        out.push(ScheduledMidiEvent {
            sample_offset,
            lane_index: victim.lane_index,
            kind: MidiEventKind::NoteOff,
            pitch: victim.pitch,
            velocity: 0,
        });
        self.slots[oldest_idx].active = false;
        self.active_count = self.active_count.saturating_sub(1);
        oldest_idx
    }

    fn enqueue_ratchet(&mut self, item: PendingRatchetSlot) {
        for slot in &mut self.pending_ratchets {
            if !slot.active {
                *slot = item;
                return;
            }
        }
        let mut latest_idx = 0_usize;
        let mut latest_frame = 0_u64;
        for (idx, slot) in self.pending_ratchets.iter().enumerate() {
            if slot.trigger_frame >= latest_frame {
                latest_frame = slot.trigger_frame;
                latest_idx = idx;
            }
        }
        self.pending_ratchets[latest_idx] = item;
    }
}
