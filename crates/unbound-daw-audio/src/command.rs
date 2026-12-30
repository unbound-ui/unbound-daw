use unbound_daw_core::comping::{TakeLaneGroupId, TakeLaneId};
use unbound_daw_core::folder_vca::VcaGroupId;
use unbound_daw_core::id::{
    AutomationLaneId, BusId, ModulationRouteId, ModulatorId, PatchNodeId, SendId, TrackId,
};
use unbound_daw_core::model::{MidiPitch, MidiVelocity};
use unbound_daw_core::session_launcher::SceneId;
use unbound_daw_core::timebase::SampleFrame;
use unbound_daw_dsp::{LoopRegion, SpatialReverbRtParams};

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
    SetNodeEnumIndex {
        node_id: PatchNodeId,
        param_hash: u64,
        index: u16,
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
    SetWorkspacePlaybackMode {
        is_session: bool,
    },
    SessionLaunchSlot {
        track_id: TrackId,
        scene_id: SceneId,
    },
    SessionTriggerScene {
        scene_id: SceneId,
    },
    SessionStopTrack {
        track_id: TrackId,
    },
    SessionStopAll,
    SetMidiFxBypass {
        track_id: TrackId,
        bypass: bool,
    },
    SetVcaGroupGain {
        group_id: VcaGroupId,
        gain_db: f64,
    },
    SetCompingAuditionTake {
        group_id: TakeLaneGroupId,
        take_id: Option<TakeLaneId>,
    },
    SetModularMacro {
        slot: u8,
        value: f32,
    },
    UpdateSpatialReverbTail {
        params: SpatialReverbRtParams,
    },
}
