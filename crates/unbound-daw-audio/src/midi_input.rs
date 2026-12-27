use rtrb::{Consumer, Producer, RingBuffer};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::{MidiPitch, MidiVelocity};

use crate::bridge::AudioEngineController;
use crate::command::EngineCommand;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiInputEvent {
    NoteOn {
        channel: u8,
        pitch: MidiPitch,
        velocity: MidiVelocity,
        sample_offset: u32,
    },
    NoteOff {
        channel: u8,
        pitch: MidiPitch,
        velocity: u8,
        sample_offset: u32,
    },
    ControlChange {
        channel: u8,
        controller: u8,
        value: u8,
        sample_offset: u32,
    },
    PitchBend {
        channel: u8,
        value: i16,
        sample_offset: u32,
    },
    AllNotesOff {
        channel: u8,
        sample_offset: u32,
    },
}

impl MidiInputEvent {
    pub fn from_short_bytes(bytes: [u8; 3], sample_offset: u32) -> Option<Self> {
        let status = bytes[0];
        let data1 = bytes[1];
        let data2 = bytes[2];
        if !(0x80..0xF0).contains(&status) || data1 > 127 || data2 > 127 {
            return None;
        }
        let kind = status & 0xF0;
        let channel = status & 0x0F;
        match kind {
            0x80 => {
                let pitch = MidiPitch::new(data1).ok()?;
                Some(Self::NoteOff {
                    channel,
                    pitch,
                    velocity: data2,
                    sample_offset,
                })
            }
            0x90 => {
                let pitch = MidiPitch::new(data1).ok()?;
                if data2 == 0 {
                    Some(Self::NoteOff {
                        channel,
                        pitch,
                        velocity: 0,
                        sample_offset,
                    })
                } else {
                    let velocity = MidiVelocity::new(data2).ok()?;
                    Some(Self::NoteOn {
                        channel,
                        pitch,
                        velocity,
                        sample_offset,
                    })
                }
            }
            0xB0 => {
                if data1 == 120 || data1 == 123 {
                    Some(Self::AllNotesOff {
                        channel,
                        sample_offset,
                    })
                } else {
                    Some(Self::ControlChange {
                        channel,
                        controller: data1,
                        value: data2,
                        sample_offset,
                    })
                }
            }
            0xE0 => {
                let raw = (i16::from(data2) << 7) | i16::from(data1);
                Some(Self::PitchBend {
                    channel,
                    value: raw - 8192,
                    sample_offset,
                })
            }
            _ => None,
        }
    }

    pub const fn channel(self) -> u8 {
        match self {
            Self::NoteOn { channel, .. }
            | Self::NoteOff { channel, .. }
            | Self::ControlChange { channel, .. }
            | Self::PitchBend { channel, .. }
            | Self::AllNotesOff { channel, .. } => channel,
        }
    }

    pub const fn sample_offset(self) -> u32 {
        match self {
            Self::NoteOn { sample_offset, .. }
            | Self::NoteOff { sample_offset, .. }
            | Self::ControlChange { sample_offset, .. }
            | Self::PitchBend { sample_offset, .. }
            | Self::AllNotesOff { sample_offset, .. } => sample_offset,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MidiChannelFilter {
    #[default]
    All,
    Channel(u8),
}

impl MidiChannelFilter {
    pub const fn matches(self, channel: u8) -> bool {
        match self {
            Self::All => channel < 16,
            Self::Channel(target) => target < 16 && channel == target,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiInputRoute {
    pub filter: MidiChannelFilter,
    pub target_track: TrackId,
}

impl MidiInputRoute {
    pub const fn new(filter: MidiChannelFilter, target_track: TrackId) -> Self {
        Self {
            filter,
            target_track,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MidiDrainStats {
    pub popped: usize,
    pub forwarded: usize,
    pub filtered_out: usize,
    pub ignored_unsupported: usize,
    pub dropped_queue_full: usize,
}

pub struct MidiInputProducer {
    tx: Producer<MidiInputEvent>,
}

impl MidiInputProducer {
    pub fn push(&mut self, event: MidiInputEvent) -> Result<(), MidiInputEvent> {
        self.tx.push(event).map_err(|err| match err {
            rtrb::PushError::Full(value) => value,
        })
    }

    pub fn is_full(&self) -> bool {
        self.tx.is_full()
    }

    pub fn slots(&self) -> usize {
        self.tx.slots()
    }
}

pub struct MidiInputConsumer {
    rx: Consumer<MidiInputEvent>,
}

impl MidiInputConsumer {
    pub fn pop(&mut self) -> Option<MidiInputEvent> {
        self.rx.pop().ok()
    }

    pub fn is_empty(&self) -> bool {
        self.rx.is_empty()
    }

    pub fn slots(&self) -> usize {
        self.rx.slots()
    }

    pub fn drain_into_slice(&mut self, out: &mut [MidiInputEvent]) -> usize {
        let mut count = 0_usize;
        while count < out.len() {
            let Ok(event) = self.rx.pop() else {
                break;
            };
            out[count] = event;
            count += 1;
        }
        count
    }

    pub fn drain_to_engine_commands(
        &mut self,
        route: MidiInputRoute,
        controller: &mut AudioEngineController,
    ) -> MidiDrainStats {
        let mut stats = MidiDrainStats::default();
        while let Ok(event) = self.rx.pop() {
            stats.popped += 1;
            if !route.filter.matches(event.channel()) {
                stats.filtered_out += 1;
                continue;
            }
            let command = match event {
                MidiInputEvent::NoteOn {
                    pitch, velocity, ..
                } => Some(EngineCommand::LiveNoteOn {
                    track_id: route.target_track,
                    pitch,
                    velocity,
                }),
                MidiInputEvent::NoteOff { pitch, .. } => Some(EngineCommand::LiveNoteOff {
                    track_id: route.target_track,
                    pitch,
                }),
                MidiInputEvent::AllNotesOff { .. } => Some(EngineCommand::AllNotesOff),
                MidiInputEvent::ControlChange { .. } | MidiInputEvent::PitchBend { .. } => None,
            };
            match command {
                Some(cmd) => match controller.send_command(cmd) {
                    Ok(()) => stats.forwarded += 1,
                    Err(_) => stats.dropped_queue_full += 1,
                },
                None => stats.ignored_unsupported += 1,
            }
        }
        stats
    }
}

pub fn create_midi_input_queue(capacity: usize) -> (MidiInputProducer, MidiInputConsumer) {
    let (tx, rx) = RingBuffer::new(capacity.max(1));
    (MidiInputProducer { tx }, MidiInputConsumer { rx })
}
