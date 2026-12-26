pub mod bus;
pub mod diff;
pub mod id;
pub mod model;
pub mod patch;
pub mod persistence;
pub mod preview;
pub mod timebase;

pub use bus::{
    Actor, BusError, Command, CommitOutcome, HistoryConfig, HistoryEntrySummary, Transaction,
    TransactionBus,
};
pub use diff::{
    DetailedProjectDiff, DiffSummary, EntityChange, FieldChange, ProjectDiff,
    compute_detailed_project_diff, compute_project_diff,
};
pub use id::{
    BusId, ClipId, IdAllocator, IdError, NoteId, PatchEdgeId, PatchNodeId, PreviewSessionId,
    ProjectRevision, SendId, TrackId, TransactionId,
};
pub use model::{
    BusKind, BusSend, BusTarget, GainDb, MAX_TRACK_COLOR_INDEX, MAX_TRACK_GAIN_DB, MAX_TRACK_PAN,
    MIN_TRACK_GAIN_DB, MIN_TRACK_PAN, MidiClip, MidiNote, MidiPitch, MidiVelocity, MixerBus,
    ModelError, Pan, Project, SendTap, Track,
};
pub use patch::{
    FiniteF64, NodeKindId, NodeRegistry, NodeSpec, NonEmptyString, ParamKey, ParamSpec, ParamValue,
    PatchEdge, PatchError, PatchGraph, PatchNode, PortDirection, PortKind, PortName, PortRef,
    PortSpec, StaticNodeRegistry, ValueError,
};
pub use persistence::{
    LoadOutcome, LoadWarning, PersistError, ProjectEnvelope, SCHEMA_VERSION_V1, decode_json,
    encode_envelope_json, encode_json, load_file, save_atomic, save_envelope_atomic,
};
pub use preview::{PreviewSession, PreviewSlot};
pub use timebase::{
    BarBeatTick, BeatUnit, BpmMilli, MAX_BPM_MILLI, MIN_BPM_MILLI, PPQ, RoundingMode, SampleFrame,
    SampleRange, SampleRate, Tick, TickDelta, TickDuration, TickRange, TimeSignature, Timebase,
    TimebaseError,
};
