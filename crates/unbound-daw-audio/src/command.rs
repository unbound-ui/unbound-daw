use unbound_daw_core::id::{BusId, PatchNodeId, TrackId};
use unbound_daw_core::model::{MidiPitch, MidiVelocity};
use unbound_daw_core::timebase::SampleFrame;
use unbound_daw_dsp::LoopRegion;

#[derive(Debug, Clone, Copy, PartialEq)]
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
    SetTrackGainPan {
        track_id: TrackId,
        gain_db: f64,
        pan: f64,
    },
    SetBusGainPan {
        bus_id: BusId,
        gain_db: f64,
        pan: f64,
    },
    SetNodeFloatParam {
        node_id: PatchNodeId,
        param_hash: u64,
        value: f64,
    },
    SetNodeBypass {
        node_id: PatchNodeId,
        bypass: bool,
    },
}
