use thiserror::Error;

use crate::id::{
    AudioAssetId, AudioClipId, AutomationLaneId, AutomationPointId, BusId, ClipId, IdError,
    ModulationRouteId, ModulatorId, NoteId, PatchNodeId, ProjectRevision, SendId, TrackId,
};
use crate::model::ModelError;
use crate::tempo_ops::TempoWriteError;
use crate::timebase::Tick;

use super::command::RevisionConflict;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum BusError {
    #[error("transaction must contain at least one command")]
    EmptyTransaction,
    #[error("history capacity must be greater than zero")]
    ZeroHistoryCapacity,
    #[error("track {} not found", .0.get())]
    TrackNotFound(TrackId),
    #[error("track {} already exists", .0.get())]
    DuplicateTrackId(TrackId),
    #[error("track {} is frozen and write-protected", track_id.get())]
    TrackFrozenWriteProtected { track_id: TrackId },
    #[error("track {} is already frozen", .0.get())]
    TrackAlreadyFrozen(TrackId),
    #[error("track {} is not frozen", .0.get())]
    TrackNotFrozen(TrackId),
    #[error("clip {} not found on track {}", clip_id.get(), track_id.get())]
    ClipNotFound { track_id: TrackId, clip_id: ClipId },
    #[error("clip {} already exists on track {}", clip_id.get(), track_id.get())]
    DuplicateClipId { track_id: TrackId, clip_id: ClipId },
    #[error("split tick {} is not strictly inside clip {} on track {}", split_tick.get(), clip_id.get(), track_id.get())]
    InvalidClipSplitPoint {
        track_id: TrackId,
        clip_id: ClipId,
        split_tick: Tick,
    },
    #[error("missing replacement note id for split note {} in clip {} on track {}", note_id.get(), clip_id.get(), track_id.get())]
    MissingSplitNoteId {
        track_id: TrackId,
        clip_id: ClipId,
        note_id: NoteId,
    },
    #[error("missing replacement note id for duplicated note {} in clip {} on track {}", note_id.get(), clip_id.get(), track_id.get())]
    MissingDuplicateNoteId {
        track_id: TrackId,
        clip_id: ClipId,
        note_id: NoteId,
    },
    #[error("note {} not found in clip {} on track {}", note_id.get(), clip_id.get(), track_id.get())]
    NoteNotFound {
        track_id: TrackId,
        clip_id: ClipId,
        note_id: NoteId,
    },
    #[error("note {} already exists in clip {} on track {}", note_id.get(), clip_id.get(), track_id.get())]
    DuplicateNoteId {
        track_id: TrackId,
        clip_id: ClipId,
        note_id: NoteId,
    },
    #[error("patch node {} not found on track {}", node_id.get(), track_id.get())]
    PatchNodeNotFound {
        track_id: TrackId,
        node_id: PatchNodeId,
    },
    #[error("bus {} not found", .0.get())]
    BusNotFound(BusId),
    #[error("bus {} already exists", .0.get())]
    DuplicateBusId(BusId),
    #[error("bus {} is still referenced by a track or another bus", .0.get())]
    BusInUse(BusId),
    #[error("send {} not found on track {}", send_id.get(), track_id.get())]
    SendNotFound { track_id: TrackId, send_id: SendId },
    #[error("patch node {} not found on bus {}", node_id.get(), bus_id.get())]
    BusPatchNodeNotFound { bus_id: BusId, node_id: PatchNodeId },
    #[error("master fx patch is not configured")]
    MasterFxNotSet,
    #[error("patch node {} not found in master fx", .0.get())]
    MasterFxNodeNotFound(PatchNodeId),
    #[error("undo history is empty")]
    NothingToUndo,
    #[error("redo history is empty")]
    NothingToRedo,
    #[error("revision {} not found in history", .0.get())]
    RevisionNotFound(ProjectRevision),
    #[error("automation lane {} not found", .0.get())]
    AutomationLaneNotFound(AutomationLaneId),
    #[error("automation point {} not found in lane {}", point_id.get(), lane_id.get())]
    AutomationPointNotFound {
        lane_id: AutomationLaneId,
        point_id: AutomationPointId,
    },
    #[error("modulator {} not found", .0.get())]
    ModulatorNotFound(ModulatorId),
    #[error("modulator {} is still referenced by a modulation route", .0.get())]
    ModulatorInUse(ModulatorId),
    #[error("modulation route {} not found", .0.get())]
    ModulationRouteNotFound(ModulationRouteId),
    #[error("audio asset {} not found", .0.get())]
    AudioAssetNotFound(AudioAssetId),
    #[error("audio asset {} already exists", .0.get())]
    DuplicateAudioAssetId(AudioAssetId),
    #[error("audio asset {} is still referenced by an audio clip", .0.get())]
    AudioAssetInUse(AudioAssetId),
    #[error("audio clip {} not found on track {}", clip_id.get(), track_id.get())]
    AudioClipNotFound {
        track_id: TrackId,
        clip_id: AudioClipId,
    },
    #[error("audio clip {} already exists on track {}", clip_id.get(), track_id.get())]
    DuplicateAudioClipId {
        track_id: TrackId,
        clip_id: AudioClipId,
    },
    #[error("insufficient allocated note ids: required {required}, provided {provided}")]
    InsufficientAllocatedNoteIds { required: usize, provided: usize },
    #[error("preview base revision {} conflicts with current revision {}", expected.get(), actual.get())]
    BaseRevisionConflict {
        expected: ProjectRevision,
        actual: ProjectRevision,
    },
    #[error("expected revision {} conflicts with current revision {}", .0.expected_revision.get(), .0.actual_revision.get())]
    RevisionConflict(RevisionConflict),
    #[error("invalid project archive metadata: {0}")]
    InvalidProjectArchiveMetadata(String),
    #[error("invalid modular patch: {0}")]
    InvalidModularPatch(String),
    #[error("invalid spatial reverb state: {0}")]
    InvalidSpatialReverbState(String),
    #[error("invalid fm additive state: {0}")]
    InvalidFmAdditiveState(String),
    #[error("invalid dj stem state: {0}")]
    InvalidDjStemState(String),
    #[error("invalid multiband saturator state: {0}")]
    InvalidMultibandSaturatorState(String),
    #[error("invalid electric piano state: {0}")]
    InvalidElectricPianoState(String),
    #[error("invalid tonewheel organ state: {0}")]
    InvalidTonewheelOrganState(String),
    #[error("invalid analog filterbank state: {0}")]
    InvalidAnalogFilterbankState(String),
    #[error("invalid acoustic drum studio state: {0}")]
    InvalidAcousticDrumStudioState(String),
    #[error("invalid control surface state: {0}")]
    InvalidControlSurfaceState(String),
    #[error("invalid broadcast loudness config: {0}")]
    InvalidBroadcastLoudnessConfig(String),
    #[error("invalid live session state: {0}")]
    InvalidLiveSessionState(String),
    #[error("invalid guitar tab studio state: {0}")]
    InvalidGuitarTabStudioState(String),
    #[error("invalid control room state: {0}")]
    InvalidControlRoomState(String),
    #[error("invalid sound library state: {0}")]
    InvalidSoundLibraryState(String),
    #[error("invalid expression map studio state: {0}")]
    InvalidExpressionMapStudioState(String),
    #[error("invalid film scoring studio state: {0}")]
    InvalidFilmScoringStudioState(String),
    #[error("invalid tuning system state: {0}")]
    InvalidTuningSystemState(String),
    #[error("invalid spatial studio state: {0}")]
    InvalidSpatialStudioState(String),
    #[error("invalid instrument builder document: {0}")]
    InvalidInstrumentBuilderDocument(String),
    #[error("invalid adaptive music studio state: {0}")]
    InvalidAdaptiveMusicStudioState(String),
    #[error(transparent)]
    Id(#[from] IdError),
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error(transparent)]
    TempoWrite(#[from] TempoWriteError),
    #[error("session launcher error: {0}")]
    SessionLauncher(String),
    #[error("arranger track error: {0}")]
    ArrangerTrack(String),
    #[error("folder vca error: {0}")]
    FolderVca(String),
    #[error("comping error: {0}")]
    Comping(String),
    #[error("step sequencer error: {0}")]
    StepSequencer(String),
    #[error("midi fx error: {0}")]
    MidiFx(String),
    #[error("groove pool error: {0}")]
    GroovePool(String),
    #[error("audio slicing error: {0}")]
    AudioSlicing(String),
    #[error("mod fx studio error: {0}")]
    ModFxStudio(String),
    #[error("drum trigger studio error: {0}")]
    DrumTriggerStudio(String),
}
