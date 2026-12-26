use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::{MidiPitch, MidiVelocity};
use unbound_daw_core::timebase::SampleFrame;
use unbound_daw_dsp::LoopRegion;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineCommand {
    Play,
    Pause,
    Stop,
    SeekFrame(SampleFrame),
    SetLoop(Option<LoopRegion>),
    AllNotesOff,
    LiveNoteOn {
        track_id: TrackId,
        pitch: MidiPitch,
        velocity: MidiVelocity,
    },
    LiveNoteOff {
        track_id: TrackId,
        pitch: MidiPitch,
    },
}
