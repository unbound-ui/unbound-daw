pub mod acoustic;
pub mod arrangement;
pub mod audio_clip;
pub mod audio_elastic;
pub mod audio_record;
pub mod audio_to_patch;
pub mod automation;
pub mod automix;
pub mod autosave;
pub mod bundle;
pub mod bus;
pub mod diff;
pub mod freeze;
pub mod group_bus;
pub mod id;
pub mod midi_record;
pub mod model;
pub mod patch;
pub mod persistence;
pub mod preview;
pub mod smf;
pub mod tempo_map;
pub mod tempo_ops;
pub mod timebase;

pub use acoustic::{
    AcousticDelta, AcousticGatePolicy, AcousticGateProfile, AcousticGateVerdict,
    AcousticPolicyError, AcousticReport, BandAssertion, BandAssertions, BandEnergies,
    BandEnergyDeltas, CLEAN_MIX_MAX_LUFS, CLEAN_MIX_MAX_TRUE_PEAK_DBTP, CLEAN_MIX_MIN_LUFS,
    DEFAULT_MAX_DC_OFFSET, DEFAULT_MIN_RMS_DBFS, DetailedAcousticReport, EnvelopeProfile,
    ExportAcousticSummary, ExtendedAcousticFeatures, GateFinding, GateFindingSeverity,
    GateVerdictStatus, PitchEstimate, SATURATED_MAX_CLIP_RATIO, SATURATED_MAX_LUFS,
    SATURATED_MAX_TRUE_PEAK_DBTP, SATURATED_MIN_LUFS, SILENCE_DBFS, SpectralBandProfile,
    compute_acoustic_delta,
};
pub use arrangement::{
    ArrangementAction, ArrangementError, ArrangementProposalDiff, ArrangementTrackSuggestion,
    MAX_MASTERING_TRUE_PEAK_CEILING_DBTP, MasteringParamChange, MasteringProposalDiff,
    MasteringStageProposal, ProposalAbPreviewMetrics, ProposalId, ProposalKind, ProposalStatus,
    ReferenceAcousticProfile, ReferenceSectionEnvelope,
};
pub use audio_clip::{
    AudioAssetRef, AudioClip, AudioFadeCurve, MAX_AUDIO_ASSET_CHANNELS,
    MAX_AUDIO_ASSET_SAMPLE_RATE_HZ, MIN_AUDIO_ASSET_CHANNELS, MIN_AUDIO_ASSET_SAMPLE_RATE_HZ,
    WAVEFORM_PYRAMID_BUCKET_SIZES, WaveformPeakBucket, WaveformPeakLevel, WaveformPeaks,
};
pub use audio_elastic::{
    AUDIO_ELASTIC_EXTENSION_KEY, AudioElasticCommand, AudioElasticError, AudioElasticHistory,
    AudioElasticUndoRecord, ClipElasticState, ClipFadeEnvelope, ClipFadeMirror, CrossfadeOverlap,
    FadeCurvature, M2_AUDIO_ELASTIC_BASELINE_SCENARIO_ID, M2ElasticBaselineSummary,
    M2ElasticVisualBaseline, MAX_ELASTIC_STRETCH_RATIO, MAX_FADE_CURVATURE,
    MAX_TRANSIENT_CONFIDENCE, MIN_ELASTIC_STRETCH_RATIO, MIN_FADE_CURVATURE,
    MIN_TRANSIENT_CONFIDENCE, ProjectAudioElasticState, TransientMarker, WarpMarker, WarpMarkerId,
    apply_audio_elastic_command, build_m2_audio_elastic_baseline, clip_elastic_state,
    ensure_track_not_frozen, find_clip_with_track, load_project_audio_elastic,
    redo_audio_elastic_record, store_project_audio_elastic, undo_audio_elastic_record,
    validate_clip_fade_envelope, validate_crossfade_overlap, validate_project_audio_elastic,
    validate_transients, validate_warp_markers,
};
pub use audio_record::{
    AudioCaptureTake, AudioInputDeviceInfo, AudioRecordError, AudioRecordState,
    DEFAULT_AUDIO_CAPTURE_CHANNELS, DEFAULT_AUDIO_CAPTURE_SAMPLE_RATE_HZ,
    MAX_AUDIO_CAPTURE_CHANNELS, MidiHotplugEvent,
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
pub use bundle::{
    BUNDLE_ASSETS_DIR, BUNDLE_FORMAT_VERSION_V1, BUNDLE_MANIFEST_FILE, BUNDLE_PROJECT_FILE,
    BundleError, BundledAssetEntry, LoadedProjectBundle, MissingBundledAsset,
    ProjectBundleManifest, load_project_bundle, load_project_bundle_lenient, save_project_bundle,
    sha256_hex,
};
pub use bus::{
    Actor, BusError, BusEvent, Command, CommitOutcome, ConflictEntityRef, CoreError, HistoryConfig,
    HistoryEntrySummary, RevisionConflict, Transaction, TransactionBus, collect_affected_entities,
};
pub use diff::{
    DetailedProjectDiff, DiffOverlaySnapshot, DiffSummary, EntityChange, FieldChange,
    GhostChangeKind, GhostClipOverlay, GhostNoteOverlay, GhostParamOverlay, ProjectDiff,
    build_diff_overlay_snapshot, compute_detailed_project_diff, compute_project_diff,
};
pub use freeze::{
    BounceInPlaceOptions, BounceTargetMode, FreezeAssetMeta, StemTelemetryReport, TrackFreezeState,
};
pub use group_bus::{
    EffectiveAudibility, GroupBusDissolvePolicy, GroupBusEntity, GroupBusMember, GroupBusMetadata,
    GroupBusRouteEdge, GroupBusTopology, GroupBusTopologyError, MAX_GROUP_BUS_COLOR_INDEX,
    apply_group_bus_command, group_bus_metadata_or_default, validate_group_bus_routing,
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
pub use tempo_map::{
    AudioStretchMode, DEFAULT_AUDIO_STRETCH_RATIO_MILLI, MAX_AUDIO_STRETCH_RATIO,
    MAX_AUDIO_STRETCH_RATIO_MILLI, MIN_AUDIO_STRETCH_RATIO, MIN_AUDIO_STRETCH_RATIO_MILLI,
    StretchRatioMilli, TEMPO_WRITE_MAX_BPM_MILLI, TEMPO_WRITE_MIN_BPM_MILLI, TempoCurve, TempoMap,
    TempoMapError, TempoPoint, TimeSignaturePoint,
};
pub use tempo_ops::{
    TIME_SIGNATURE_ALLOWED_DENOMINATORS, TIME_SIGNATURE_MAX_NUMERATOR,
    TIME_SIGNATURE_MIN_NUMERATOR, TempoMapWriteDiff, TempoMapWriteSummary, TempoWriteError,
    TempoWriteOp, TimeSignatureWriteOp, apply_tempo_ops_to_project, apply_tempo_write_batch,
    apply_tempo_write_op, apply_time_signature_write_op, validate_write_bpm,
    validate_write_time_signature,
};
pub use timebase::{
    BarBeatTick, BeatUnit, BpmMilli, MAX_BPM_MILLI, MIN_BPM_MILLI, PPQ, RoundingMode, SampleFrame,
    SampleRange, SampleRate, Tick, TickDelta, TickDuration, TickRange, TimeSignature, Timebase,
    TimebaseError,
};
