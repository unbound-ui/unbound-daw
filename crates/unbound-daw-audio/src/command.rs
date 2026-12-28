use unbound_daw_core::id::{
    AutomationLaneId, BusId, ModulationRouteId, ModulatorId, PatchNodeId, SendId, TrackId,
};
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
    SetTrackSendGain {
        track_id: TrackId,
        send_id: SendId,
        gain_db: f64,
        enabled: bool,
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
    SetModulatorRate {
        modulator_id: ModulatorId,
        rate_hz: f64,
        enabled: bool,
    },
    SetModulationRouteDepth {
        route_id: ModulationRouteId,
        depth: f64,
        enabled: bool,
    },
    SetAutomationLaneEnabled {
        lane_id: AutomationLaneId,
        enabled: bool,
    },
    ResetRtBudget,
}
