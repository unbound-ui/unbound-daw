pub mod acoustic;
pub mod audio_to_patch;
pub mod automation;
pub mod autosave;
pub mod bus;
pub mod diff;
pub mod id;
pub mod model;
pub mod patch;
pub mod persistence;
pub mod preview;
pub mod smf;
pub mod timebase;

pub use acoustic::{
    AcousticDelta, AcousticGatePolicy, AcousticGateProfile, AcousticGateVerdict,
    AcousticPolicyError, AcousticReport, BandAssertion, BandAssertions, BandEnergies,
    BandEnergyDeltas, CLEAN_MIX_MAX_LUFS, CLEAN_MIX_MAX_TRUE_PEAK_DBTP, CLEAN_MIX_MIN_LUFS,
    DEFAULT_MAX_DC_OFFSET, DEFAULT_MIN_RMS_DBFS, DetailedAcousticReport, EnvelopeProfile,
    ExtendedAcousticFeatures, GateFinding, GateFindingSeverity, GateVerdictStatus, PitchEstimate,
    SATURATED_MAX_CLIP_RATIO, SATURATED_MAX_LUFS, SATURATED_MAX_TRUE_PEAK_DBTP, SATURATED_MIN_LUFS,
    SILENCE_DBFS, SpectralBandProfile, compute_acoustic_delta,
};
pub use audio_to_patch::{
    AudioToPatchCandidateView, AudioToPatchParamDelta, AudioToPatchPreviewMode,
    AudioToPatchProgress, AudioToPatchSessionId, AudioToPatchSessionSnapshot, AudioToPatchStage,
    ReferenceAudioMeta, ReferenceWavSampleFormat,
};
pub use automation::{
    AutomationCurve, AutomationLane, AutomationPoint, AutomationTarget, LfoWaveform,
    MAX_AUTOMATION_TENSION, MAX_MODULATION_DEPTH, MIN_AUTOMATION_TENSION, MIN_MODULATION_DEPTH,
    ModSourceSpec, ModulationRoute, Modulator,
};
pub use autosave::{
    AUTOSAVE_MANIFEST_VERSION_V1, AutosaveError, AutosaveManifest, AutosavePolicy,
    AutosaveSlotEntry, DEFAULT_AUTOSAVE_MAX_SLOTS, MAX_AUTOSAVE_SLOTS, RecoveryAction,
    RecoveryCandidate, RecoveryOutcome, apply_recovery_action, detect_recovery_candidate, fnv1a_64,
    mark_clean_shutdown, write_autosave_slot,
};
pub use bus::{
    Actor, BusError, Command, CommitOutcome, ConflictEntityRef, HistoryConfig, HistoryEntrySummary,
    RevisionConflict, Transaction, TransactionBus, collect_affected_entities,
};
pub use diff::{
    DetailedProjectDiff, DiffOverlaySnapshot, DiffSummary, EntityChange, FieldChange,
    GhostChangeKind, GhostClipOverlay, GhostNoteOverlay, GhostParamOverlay, ProjectDiff,
    build_diff_overlay_snapshot, compute_detailed_project_diff, compute_project_diff,
};
pub use id::{
    AutomationLaneId, AutomationPointId, BusId, ClipId, IdAllocator, IdError, ModulationRouteId,
    ModulatorId, NoteId, PatchEdgeId, PatchNodeId, PreviewSessionId, ProjectRevision, SendId,
    TrackId, TransactionId,
};
pub use model::{
    BusKind, BusSend, BusTarget, GainDb, MAX_TRACK_COLOR_INDEX, MAX_TRACK_GAIN_DB, MAX_TRACK_PAN,
    MIN_TRACK_GAIN_DB, MIN_TRACK_PAN, MidiClip, MidiNote, MidiPitch, MidiVelocity, MixerBus,
    ModelError, Pan, Project, SendTap, Track,
};
pub use patch::{
    FiniteF64, NodeKindId, NodeSpec, NonEmptyString, ParamKey, ParamSpec, ParamValue, PatchEdge,
    PatchError, PatchGraph, PatchNode, PortDirection, PortKind, PortName, PortRef, PortSpec,
    StaticNodeRegistry, ValueError,
};
pub use persistence::{
    LoadOutcome, LoadWarning, PersistError, ProjectEnvelope, SCHEMA_VERSION_V1, decode_json,
    encode_envelope_json, encode_json, load_file, save_atomic, save_envelope_atomic,
};
pub use preview::{PreviewSession, PreviewSlot};
pub use smf::{
    DEFAULT_SMF_MAX_BYTES, DEFAULT_SMF_MAX_EVENTS_PER_TRACK, DEFAULT_SMF_MAX_TRACKS, SmfError,
    SmfExportOptions, SmfFormat, SmfImportOptions, SmfImportOutput, SmfImportReport,
    SmfImportWarning, SmfTrackSplitMode, UnclosedNotePolicy, export_smf_bytes, import_smf_bytes,
};
pub use timebase::{
    BarBeatTick, BeatUnit, BpmMilli, MAX_BPM_MILLI, MIN_BPM_MILLI, PPQ, RoundingMode, SampleFrame,
    SampleRange, SampleRate, Tick, TickDelta, TickDuration, TickRange, TimeSignature, Timebase,
    TimebaseError,
};
