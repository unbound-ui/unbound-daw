use thiserror::Error;
use unbound_daw_core::midi_fx::MidiFxError;

pub const MIDI_FX_EVENT_CAPACITY: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MidiFxEventKind {
    NoteOff = 0,
    NoteOn = 1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MidiFxEvent {
    pub frame_offset: u32,
    pub kind: MidiFxEventKind,
    pub pitch: u8,
    pub velocity: u8,
}

impl MidiFxEvent {
    pub const fn note_on(frame_offset: u32, pitch: u8, velocity: u8) -> Self {
        Self {
            frame_offset,
            kind: MidiFxEventKind::NoteOn,
            pitch,
            velocity,
        }
    }

    pub const fn note_off(frame_offset: u32, pitch: u8, velocity: u8) -> Self {
        Self {
            frame_offset,
            kind: MidiFxEventKind::NoteOff,
            pitch,
            velocity,
        }
    }

    pub const fn sort_key(self) -> (u32, MidiFxEventKind, u8) {
        (self.frame_offset, self.kind, self.pitch)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AbsoluteMidiFxEvent {
    pub frame: u64,
    pub kind: MidiFxEventKind,
    pub pitch: u8,
    pub velocity: u8,
}

impl AbsoluteMidiFxEvent {
    pub const fn note_on(frame: u64, pitch: u8, velocity: u8) -> Self {
        Self {
            frame,
            kind: MidiFxEventKind::NoteOn,
            pitch,
            velocity,
        }
    }

    pub const fn note_off(frame: u64, pitch: u8, velocity: u8) -> Self {
        Self {
            frame,
            kind: MidiFxEventKind::NoteOff,
            pitch,
            velocity,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MidiFxEventBuffer {
    events: [MidiFxEvent; MIDI_FX_EVENT_CAPACITY],
    len: usize,
}

impl Default for MidiFxEventBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl MidiFxEventBuffer {
    pub const fn new() -> Self {
        Self {
            events: [MidiFxEvent::note_off(0, 0, 0); MIDI_FX_EVENT_CAPACITY],
            len: 0,
        }
    }

    pub fn clear(&mut self) {
        self.len = 0;
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn push(&mut self, event: MidiFxEvent) -> bool {
        if self.len >= MIDI_FX_EVENT_CAPACITY {
            return false;
        }
        self.events[self.len] = event;
        self.len += 1;
        true
    }

    pub fn as_slice(&self) -> &[MidiFxEvent] {
        &self.events[..self.len]
    }

    pub fn copy_from_slice(&mut self, src: &[MidiFxEvent]) {
        self.len = 0;
        for &ev in src {
            if !self.push(ev) {
                break;
            }
        }
    }

    pub fn sort_stable_in_place(&mut self) {
        let mut i = 1;
        while i < self.len {
            let key = self.events[i];
            let key_ord = key.sort_key();
            let mut j = i;
            while j > 0 && self.events[j - 1].sort_key() > key_ord {
                self.events[j] = self.events[j - 1];
                j -= 1;
            }
            self.events[j] = key;
            i += 1;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiFxTransportContext {
    pub sample_rate_hz: u32,
    pub bpm_milli: u32,
}

impl MidiFxTransportContext {
    pub const fn new(sample_rate_hz: u32, bpm_milli: u32) -> Self {
        Self {
            sample_rate_hz,
            bpm_milli,
        }
    }

    pub const fn is_valid(self) -> bool {
        self.sample_rate_hz >= 8_000
            && self.sample_rate_hz <= 384_000
            && self.bpm_milli >= 20_000
            && self.bpm_milli <= 400_000
    }
}

#[derive(Debug, Error)]
pub enum MidiFxEngineError {
    #[error(transparent)]
    InvalidRack(#[from] MidiFxError),
    #[error("invalid transport context: sample_rate_hz={sample_rate_hz}, bpm_milli={bpm_milli}")]
    InvalidTransport { sample_rate_hz: u32, bpm_milli: u32 },
    #[error("block_frames must be positive")]
    InvalidBlockFrames,
}
