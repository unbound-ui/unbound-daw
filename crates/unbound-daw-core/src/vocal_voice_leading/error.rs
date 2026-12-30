use thiserror::Error;

use crate::timebase::Tick;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum VoiceLeadingError {
    #[error("chord progression must contain at least one chord span")]
    EmptyProgression,
    #[error("chord span at index {index} has invalid tick range: start {} >= end {}", start.get(), end.get())]
    InvalidTickSpan {
        index: usize,
        start: Tick,
        end: Tick,
    },
    #[error("chord span at index {index} starts at {} before previous end {}", start.get(), prev_end.get())]
    OverlappingOrUnsortedSpans {
        index: usize,
        start: Tick,
        prev_end: Tick,
    },
    #[error("pitch class {pitch_class} is out of valid range 0..12")]
    InvalidPitchClass { pitch_class: u8 },
    #[error("chord span at index {index} has an empty or out-of-range 12-bit mask: {mask:#06x}")]
    InvalidChordMask { index: usize, mask: u16 },
    #[error("lead pitch point at index {index} has invalid MIDI note {midi_note}")]
    InvalidLeadMidiNote { index: usize, midi_note: u8 },
    #[error("voice movement weights must all be non-zero")]
    ZeroVoiceWeight,
    #[error("no feasible voicing exists for chord span at index {index}")]
    NoFeasibleVoicing { index: usize },
}
