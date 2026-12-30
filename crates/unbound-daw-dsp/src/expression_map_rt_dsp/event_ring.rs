use core::cmp::Ordering;

pub const DEFAULT_EVENT_RING_CAPACITY: usize = 2048;
pub const MIDI_CHANNEL_COUNT: usize = 16;
pub const MAX_REMOTE_TRIGGERS_PER_BLOCK: usize = 64;
pub const MAX_BLOCK_EMITTED_EVENTS: usize = 512;

pub const CC_MODULATION: u8 = 1;
pub const CC_EXPRESSION: u8 = 11;
pub const CC_VIBRATO: u8 = 21;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum RtMidiEventPriority {
    Keyswitch = 0,
    ProgramChange = 1,
    Cc = 2,
    NoteOn = 3,
    NoteOff = 4,
}

impl RtMidiEventPriority {
    pub const fn rank(self) -> u8 {
        self as u8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RtMidiEventKind {
    Keyswitch {
        pitch: u8,
        velocity: u8,
        slot_id: u32,
    },
    ProgramChange {
        bank_msb: Option<u8>,
        bank_lsb: Option<u8>,
        program: u8,
        slot_id: u32,
    },
    ControlChange {
        controller: u8,
        value: u8,
    },
    NoteOn {
        pitch: u8,
        velocity: u8,
        slot_id: u32,
    },
    NoteOff {
        pitch: u8,
        velocity: u8,
    },
}

impl RtMidiEventKind {
    pub const fn priority(self) -> RtMidiEventPriority {
        match self {
            Self::Keyswitch { .. } => RtMidiEventPriority::Keyswitch,
            Self::ProgramChange { .. } => RtMidiEventPriority::ProgramChange,
            Self::ControlChange { .. } => RtMidiEventPriority::Cc,
            Self::NoteOn { .. } => RtMidiEventPriority::NoteOn,
            Self::NoteOff { .. } => RtMidiEventPriority::NoteOff,
        }
    }

    pub const fn sanitized(self) -> Self {
        match self {
            Self::Keyswitch {
                pitch,
                velocity,
                slot_id,
            } => Self::Keyswitch {
                pitch: clamp_midi_data(pitch),
                velocity: clamp_midi_data(velocity),
                slot_id,
            },
            Self::ProgramChange {
                bank_msb,
                bank_lsb,
                program,
                slot_id,
            } => Self::ProgramChange {
                bank_msb: match bank_msb {
                    Some(v) => Some(clamp_midi_data(v)),
                    None => None,
                },
                bank_lsb: match bank_lsb {
                    Some(v) => Some(clamp_midi_data(v)),
                    None => None,
                },
                program: clamp_midi_data(program),
                slot_id,
            },
            Self::ControlChange { controller, value } => Self::ControlChange {
                controller: clamp_midi_data(controller),
                value: clamp_midi_data(value),
            },
            Self::NoteOn {
                pitch,
                velocity,
                slot_id,
            } => Self::NoteOn {
                pitch: clamp_midi_data(pitch),
                velocity: clamp_midi_data(velocity),
                slot_id,
            },
            Self::NoteOff { pitch, velocity } => Self::NoteOff {
                pitch: clamp_midi_data(pitch),
                velocity: clamp_midi_data(velocity),
            },
        }
    }
}

pub const fn clamp_midi_data(value: u8) -> u8 {
    if value > 127 { 127 } else { value }
}

pub const fn clamp_midi_channel(channel: u8) -> u8 {
    if channel > 15 { 15 } else { channel }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScheduledRtMidiEvent {
    pub sample_frame: u64,
    pub channel: u8,
    pub sequence_id: u64,
    pub kind: RtMidiEventKind,
}

impl ScheduledRtMidiEvent {
    pub const EMPTY: Self = Self {
        sample_frame: 0,
        channel: 0,
        sequence_id: 0,
        kind: RtMidiEventKind::NoteOff {
            pitch: 0,
            velocity: 0,
        },
    };

    pub const fn new(sample_frame: u64, channel: u8, kind: RtMidiEventKind) -> Self {
        Self {
            sample_frame,
            channel: clamp_midi_channel(channel),
            sequence_id: 0,
            kind: kind.sanitized(),
        }
    }

    pub const fn sanitized(self) -> Self {
        Self {
            sample_frame: self.sample_frame,
            channel: clamp_midi_channel(self.channel),
            sequence_id: self.sequence_id,
            kind: self.kind.sanitized(),
        }
    }

    pub const fn sort_key(&self) -> (u64, u8, u64, u8) {
        (
            self.sample_frame,
            self.kind.priority().rank(),
            self.sequence_id,
            self.channel,
        )
    }
}

impl Ord for ScheduledRtMidiEvent {
    fn cmp(&self, other: &Self) -> Ordering {
        self.sort_key().cmp(&other.sort_key())
    }
}

impl PartialOrd for ScheduledRtMidiEvent {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DispatchedBlockEvent {
    pub sample_offset: u16,
    pub sample_frame: u64,
    pub channel: u8,
    pub sequence_id: u64,
    pub kind: RtMidiEventKind,
    pub from_remote: bool,
}

impl DispatchedBlockEvent {
    pub const EMPTY: Self = Self {
        sample_offset: 0,
        sample_frame: 0,
        channel: 0,
        sequence_id: 0,
        kind: RtMidiEventKind::NoteOff {
            pitch: 0,
            velocity: 0,
        },
        from_remote: false,
    };

    pub const fn sort_key(&self) -> (u16, u8, u64, u8) {
        (
            self.sample_offset,
            self.kind.priority().rank(),
            self.sequence_id,
            self.channel,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RingPushOutcome {
    Enqueued,
    OverflowDropped { total_dropped: u64 },
}

#[derive(Debug, Clone)]
pub struct FixedMidiEventRing<const CAP: usize = DEFAULT_EVENT_RING_CAPACITY> {
    slots: [ScheduledRtMidiEvent; CAP],
    head: usize,
    len: usize,
    dropped_count: u64,
    next_sequence_id: u64,
}

impl<const CAP: usize> Default for FixedMidiEventRing<CAP> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const CAP: usize> FixedMidiEventRing<CAP> {
    pub const fn new() -> Self {
        Self {
            slots: [ScheduledRtMidiEvent::EMPTY; CAP],
            head: 0,
            len: 0,
            dropped_count: 0,
            next_sequence_id: 1,
        }
    }

    pub const fn capacity(&self) -> usize {
        CAP
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub const fn is_full(&self) -> bool {
        self.len >= CAP
    }

    pub const fn dropped_count(&self) -> u64 {
        self.dropped_count
    }

    pub fn clear(&mut self) {
        self.head = 0;
        self.len = 0;
        self.dropped_count = 0;
        self.next_sequence_id = 1;
    }

    pub fn push(&mut self, event: ScheduledRtMidiEvent) -> RingPushOutcome {
        if CAP == 0 || self.len >= CAP {
            self.dropped_count = self.dropped_count.saturating_add(1);
            return RingPushOutcome::OverflowDropped {
                total_dropped: self.dropped_count,
            };
        }

        let mut clean = event.sanitized();
        if clean.sequence_id == 0 {
            clean.sequence_id = self.next_sequence_id;
            self.next_sequence_id = self.next_sequence_id.saturating_add(1);
        } else if clean.sequence_id >= self.next_sequence_id {
            self.next_sequence_id = clean.sequence_id.saturating_add(1);
        }

        let mut pos = self.len;
        while pos > 0 {
            let prev_idx = (self.head + pos - 1) % CAP;
            let curr_idx = (self.head + pos) % CAP;
            if self.slots[prev_idx].sort_key() > clean.sort_key() {
                self.slots[curr_idx] = self.slots[prev_idx];
                pos -= 1;
            } else {
                break;
            }
        }
        let insert_idx = (self.head + pos) % CAP;
        self.slots[insert_idx] = clean;
        self.len += 1;
        RingPushOutcome::Enqueued
    }

    pub fn peek(&self) -> Option<&ScheduledRtMidiEvent> {
        if self.len == 0 || CAP == 0 {
            None
        } else {
            Some(&self.slots[self.head])
        }
    }

    pub fn pop(&mut self) -> Option<ScheduledRtMidiEvent> {
        if self.len == 0 || CAP == 0 {
            return None;
        }
        let item = self.slots[self.head];
        self.head = (self.head + 1) % CAP;
        self.len -= 1;
        Some(item)
    }

    pub fn drain_block(
        &mut self,
        block_start: u64,
        block_frames: usize,
        out: &mut [DispatchedBlockEvent],
        start_idx: usize,
    ) -> (usize, u64) {
        let block_end = block_start.saturating_add(block_frames as u64);
        let mut written = start_idx;
        let mut overflow = 0_u64;

        while let Some(front) = self.peek() {
            if front.sample_frame >= block_end {
                break;
            }
            if let Some(ev) = self.pop() {
                let offset = if ev.sample_frame <= block_start {
                    0_u16
                } else {
                    let delta = ev.sample_frame - block_start;
                    let max_offset = block_frames.saturating_sub(1) as u64;
                    delta.min(max_offset) as u16
                };
                if written < out.len() {
                    out[written] = DispatchedBlockEvent {
                        sample_offset: offset,
                        sample_frame: ev.sample_frame.max(block_start),
                        channel: ev.channel,
                        sequence_id: ev.sequence_id,
                        kind: ev.kind,
                        from_remote: false,
                    };
                    written += 1;
                } else {
                    overflow = overflow.saturating_add(1);
                }
            }
        }

        (written, overflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RemoteKeyswitchPad {
    pub slot_id: u32,
    pub channel: u8,
    pub keyswitch_pitch: u8,
    pub keyswitch_velocity: u8,
    pub program_change: Option<u8>,
    pub cc1_override: Option<u8>,
    pub cc11_override: Option<u8>,
    pub cc21_override: Option<u8>,
}

impl RemoteKeyswitchPad {
    pub const EMPTY: Self = Self {
        slot_id: 0,
        channel: 0,
        keyswitch_pitch: 0,
        keyswitch_velocity: 100,
        program_change: None,
        cc1_override: None,
        cc11_override: None,
        cc21_override: None,
    };

    pub const fn sanitized(self) -> Self {
        Self {
            slot_id: self.slot_id,
            channel: clamp_midi_channel(self.channel),
            keyswitch_pitch: clamp_midi_data(self.keyswitch_pitch),
            keyswitch_velocity: clamp_midi_data(self.keyswitch_velocity),
            program_change: match self.program_change {
                Some(v) => Some(clamp_midi_data(v)),
                None => None,
            },
            cc1_override: match self.cc1_override {
                Some(v) => Some(clamp_midi_data(v)),
                None => None,
            },
            cc11_override: match self.cc11_override {
                Some(v) => Some(clamp_midi_data(v)),
                None => None,
            },
            cc21_override: match self.cc21_override {
                Some(v) => Some(clamp_midi_data(v)),
                None => None,
            },
        }
    }
}

#[derive(Debug, Clone)]
pub struct FixedRemoteTriggerQueue<const CAP: usize = MAX_REMOTE_TRIGGERS_PER_BLOCK> {
    slots: [RemoteKeyswitchPad; CAP],
    head: usize,
    len: usize,
    dropped_count: u64,
}

impl<const CAP: usize> Default for FixedRemoteTriggerQueue<CAP> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const CAP: usize> FixedRemoteTriggerQueue<CAP> {
    pub const fn new() -> Self {
        Self {
            slots: [RemoteKeyswitchPad::EMPTY; CAP],
            head: 0,
            len: 0,
            dropped_count: 0,
        }
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub const fn dropped_count(&self) -> u64 {
        self.dropped_count
    }

    pub fn clear(&mut self) {
        self.head = 0;
        self.len = 0;
        self.dropped_count = 0;
    }

    pub fn push(&mut self, pad: RemoteKeyswitchPad) -> RingPushOutcome {
        if CAP == 0 || self.len >= CAP {
            self.dropped_count = self.dropped_count.saturating_add(1);
            return RingPushOutcome::OverflowDropped {
                total_dropped: self.dropped_count,
            };
        }
        let idx = (self.head + self.len) % CAP;
        self.slots[idx] = pad.sanitized();
        self.len += 1;
        RingPushOutcome::Enqueued
    }

    pub fn pop(&mut self) -> Option<RemoteKeyswitchPad> {
        if self.len == 0 || CAP == 0 {
            return None;
        }
        let item = self.slots[self.head];
        self.head = (self.head + 1) % CAP;
        self.len -= 1;
        Some(item)
    }
}

pub fn sort_dispatched_events_in_place(events: &mut [DispatchedBlockEvent]) {
    for i in 1..events.len() {
        let key_ev = events[i];
        let key = key_ev.sort_key();
        let mut j = i;
        while j > 0 && events[j - 1].sort_key() > key {
            events[j] = events[j - 1];
            j -= 1;
        }
        events[j] = key_ev;
    }
}
