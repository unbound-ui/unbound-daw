pub mod acoustic;
pub mod audio_clip;
pub mod audio_to_patch;
pub mod automation;
pub mod automix;
pub mod autosave;
pub mod bus;
pub mod diff;
pub mod id;
pub mod midi_record;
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
pub use audio_clip::{
    AudioAssetRef, AudioClip, AudioFadeCurve, MAX_AUDIO_ASSET_CHANNELS,
    MAX_AUDIO_ASSET_SAMPLE_RATE_HZ, MIN_AUDIO_ASSET_CHANNELS, MIN_AUDIO_ASSET_SAMPLE_RATE_HZ,
    WAVEFORM_PYRAMID_BUCKET_SIZES, WaveformPeakBucket, WaveformPeakLevel, WaveformPeaks,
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
pub use automix::{
    AutoMixAdjustmentScope, AutoMixCandidateView, AutoMixConfigError, AutoMixMaskingFinding,
    AutoMixProgress, AutoMixSessionSnapshot, AutoMixStage, AutoMixTarget, AutoMixTrackAdjustment,
    AutoMixTrackRole, AutoMixTrackStemSummary, DEFAULT_AUTOMIX_DYNAMICS_WEIGHT,
    DEFAULT_AUTOMIX_LOUDNESS_WEIGHT, DEFAULT_AUTOMIX_LUFS_TOLERANCE_DB,
    DEFAULT_AUTOMIX_MASKING_PENALTY_WEIGHT, DEFAULT_AUTOMIX_MAX_TRUE_PEAK_DBTP,
    DEFAULT_AUTOMIX_REGULARIZATION_WEIGHT, DEFAULT_AUTOMIX_TARGET_LUFS,
    MAX_AUTOMIX_LUFS_TOLERANCE_DB, MAX_AUTOMIX_MAX_TRUE_PEAK_DBTP, MAX_AUTOMIX_TARGET_LUFS,
    MIN_AUTOMIX_MAX_TRUE_PEAK_DBTP, MIN_AUTOMIX_TARGET_LUFS, SpectralBandKind,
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
    AudioAssetId, AudioClipId, AutoMixSessionId, AutomationLaneId, AutomationPointId, BusId,
    ClipId, IdAllocator, IdError, ModulationRouteId, ModulatorId, NoteId, PatchEdgeId, PatchNodeId,
    PreviewSessionId, ProjectRevision, SendId, TrackId, TransactionId,
};
pub use midi_record::{
    CountInBars, DEFAULT_COUNT_IN_BARS, MAX_COUNT_IN_BARS, MAX_MIDI_INPUT_CHANNEL,
    MidiInputDeviceSelection, MidiPortDescriptor, MidiQuantizeGrid, MidiRecordError,
    MidiRecordMode, MidiRecordSessionState, MidiRecordingSnapshot, RecordedMidiNote,
    TrackRecordArm, quantize_recorded_notes,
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
