pub mod acoustic;
pub mod amp_pedalboard;
pub mod analog_tape_console;
pub mod arrangement;
pub mod arrangement_ergonomics;
pub mod arranger_track;
pub mod audio_clip;
pub mod audio_elastic;
pub mod audio_record;
pub mod audio_slicing;
pub mod audio_to_patch;
pub mod automation;
pub mod automation_pro;
pub mod automix;
pub mod autosave;
pub mod autosave_runtime;
pub mod bundle;
pub mod bus;
pub mod bus_matrix_routing_model;
pub mod comping;
pub mod control_room;
pub mod crash_telemetry_bundle;
pub mod diff;
pub mod folder_vca;
pub mod freeze;
pub mod freeze_rollback;
pub mod groove_pool;
pub mod group_bus;
pub mod harmony_assistant;
pub mod id;
pub mod interchange;
pub mod keymap;
pub mod memory_budget;
pub mod midi_compose_pro;
pub mod midi_fx;
pub mod midi_record;
pub mod mix_ergonomics;
pub mod mod_matrix;
pub mod model;
pub mod mpe_expression;
pub mod patch;
pub mod persistence;
pub mod preset_library;
pub mod preview;
pub mod project_archive;
pub mod project_doctor;
pub mod recovery_guard;
pub mod sampler_mastering;
pub mod sandbox;
pub mod session_launcher;
pub mod sidechain_routing;
pub mod smf;
pub mod snapshot_recovery;
pub mod step_sequencer;
pub mod template_studio;
pub mod tempo_map;
pub mod tempo_ops;
pub mod timebase;
pub mod track_batch;
pub mod track_macros;
pub mod tx_wal;
pub mod udaw_storage;
pub mod workspace_ergonomics;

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
pub use preset_library::{
    BatchImportOutcome, DrumSamplerPresetPayload, ImportAction, ImportConflictPolicy,
    ImportedPresetRecord, MAX_PRESET_CATEGORY_LEN, MAX_PRESET_ID_LEN, MAX_PRESET_TAG_LEN,
    MAX_PRESET_TAGS_PER_ITEM, MasteringChainPresetPayload, PRESET_SCHEMA_VERSION_V1,
    PresetBundleV1, PresetCatalog, PresetCategory, PresetEnvelopeV1, PresetId, PresetKind,
    PresetLibraryError, PresetMetadata, PresetPayload, PresetQuery, PresetSortOrder, PresetSummary,
    PresetTag, SynthPatchPresetPayload, TagMatchMode, build_builtin_presets,
    canonicalize_preset_envelope, export_bundle_json, export_preset_json, import_bundle_json,
    import_preset_json, normalize_tag_set, validate_preset_envelope, validate_preset_metadata,
};
pub use preview::{PreviewSession, PreviewSlot};
pub use sampler_mastering::{
    ChokeGroupId, DynamicEqBandSpec, EvaluatedMacroTarget, MACRO_SLOT_COUNT, MAX_ADSR_SUSTAIN,
    MAX_ADSR_TIME_MS, MAX_CHOKE_FADE_MS, MAX_DYNAMIC_EQ_ATTACK_MS, MAX_DYNAMIC_EQ_FREQ_HZ,
    MAX_DYNAMIC_EQ_GAIN_DB, MAX_DYNAMIC_EQ_Q, MAX_DYNAMIC_EQ_RELEASE_MS,
    MAX_DYNAMIC_EQ_THRESHOLD_DB, MAX_FILTER_CUTOFF_HZ, MAX_FILTER_ENV_AMOUNT, MAX_FILTER_RESONANCE,
    MAX_LIMITER_LOOKAHEAD_MS, MAX_LIMITER_RELEASE_MS, MAX_MACRO_VALUE, MAX_MASTERING_TARGET_LUFS,
    MAX_MIDI_KEY, MAX_MIDI_VELOCITY, MAX_PITCH_CENTS, MAX_PITCH_SEMITONES, MAX_SAMPLER_POLYPHONY,
    MAX_SATURATION_DRIVE_DB, MAX_SIDECHAIN_ATTACK_MS, MAX_SIDECHAIN_KNEE_DB, MAX_SIDECHAIN_RATIO,
    MAX_SIDECHAIN_RELEASE_MS, MAX_SIDECHAIN_THRESHOLD_DB, MAX_SIDECHAIN_WET_MIX, MAX_STEREO_WIDTH,
    MAX_ZONE_GAIN_DB, MAX_ZONE_PAN, MIN_ADSR_SUSTAIN, MIN_ADSR_TIME_MS, MIN_CHOKE_FADE_MS,
    MIN_DYNAMIC_EQ_ATTACK_MS, MIN_DYNAMIC_EQ_FREQ_HZ, MIN_DYNAMIC_EQ_GAIN_DB, MIN_DYNAMIC_EQ_Q,
    MIN_DYNAMIC_EQ_RELEASE_MS, MIN_DYNAMIC_EQ_THRESHOLD_DB, MIN_FILTER_CUTOFF_HZ,
    MIN_FILTER_ENV_AMOUNT, MIN_FILTER_RESONANCE, MIN_LIMITER_LOOKAHEAD_MS, MIN_LIMITER_RELEASE_MS,
    MIN_MACRO_VALUE, MIN_MASTERING_TARGET_LUFS, MIN_MASTERING_TRUE_PEAK_CEILING_DBTP, MIN_MIDI_KEY,
    MIN_MIDI_VELOCITY, MIN_PITCH_CENTS, MIN_PITCH_SEMITONES, MIN_SAMPLER_POLYPHONY,
    MIN_SATURATION_DRIVE_DB, MIN_SIDECHAIN_ATTACK_MS, MIN_SIDECHAIN_KNEE_DB, MIN_SIDECHAIN_RATIO,
    MIN_SIDECHAIN_RELEASE_MS, MIN_SIDECHAIN_THRESHOLD_DB, MIN_SIDECHAIN_WET_MIX, MIN_STEREO_WIDTH,
    MIN_ZONE_GAIN_DB, MIN_ZONE_PAN, MacroBankSpec, MacroBinding, MacroCurve, MacroSlot,
    MasteringChainSpec, MasteringLimiterSpec, MasteringPresetKind, ProjectSamplerMasteringState,
    RoundRobinGroupId, SAMPLER_MASTERING_EXTENSION_KEY, SamplerFilterAdsr, SamplerFilterKind,
    SamplerKeyRange, SamplerLoopRange, SamplerMasteringCommand, SamplerMasteringDiffAction,
    SamplerMasteringDiffChange, SamplerMasteringDiffSummary, SamplerMasteringEntityKind,
    SamplerMasteringError, SamplerMasteringHistory, SamplerMasteringUndoRecord, SamplerMatrixSpec,
    SamplerVelocityRange, SamplerZoneId, SamplerZoneSpec, SidechainBinding, SidechainEndpoint,
    apply_sampler_mastering_command, build_empty_macro_bank, build_mastering_preset,
    compute_sampler_mastering_diff, evaluate_macro_bank, evaluate_macro_binding,
    evaluate_macro_slot, load_project_sampler_mastering, redo_sampler_mastering_record,
    store_project_sampler_mastering, undo_sampler_mastering_record, validate_dynamic_eq_band,
    validate_finite_in_range, validate_macro_bank, validate_macro_binding, validate_macro_slot,
    validate_mastering_chain, validate_mastering_limiter, validate_project_sampler_mastering,
    validate_sampler_filter_adsr, validate_sampler_matrix, validate_sampler_zone,
    validate_sidechain_binding, validate_sidechain_endpoint,
};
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
pub mod film_timecode;
pub mod foley_layer_model;
pub mod foley_ucs_batch;
pub mod instrument_builder;
pub mod keymap_matrix;
pub mod notation_layout;
pub mod notation_model;
pub mod notation_svg_export;
pub mod sample_feature_analyzer;
pub mod scala_exchange;
pub mod sound_library_index;
pub mod sound_library_studio_bridge;
pub mod tuning_system;

pub mod acoustic_ir_synthesizer;
pub mod adaptive_music_model;
pub mod adaptive_music_studio_bridge;
pub mod adaptive_transition_planner;
pub mod algorithmic_polyrhythm_model;
pub mod algorithmic_variation_solver;
pub mod analog_calibration_planner;
pub mod broadcast_loudness_spec;
pub mod broadcast_loudness_studio_bridge;
pub mod control_room_studio_bridge;
pub mod control_surface_model;
pub mod control_surface_studio_bridge;
pub mod convolution_reverb_studio;
pub mod dj_deck_model;
pub mod dj_stem_studio_bridge;
pub mod dj_sync_harmonic_planner;
pub mod drum_groove_extractor;
pub mod drum_trigger_model;
pub mod drum_trigger_studio_bridge;
pub mod expression_map_compiler;
pub mod expression_map_model;
pub mod expression_map_studio_bridge;
pub mod film_hitpoint_solver;
pub mod film_scoring_studio_bridge;
pub mod granular_morph_studio_bridge;
pub mod granular_wavetable_model;
pub mod guitar_fingering_tab;
pub mod guitar_fretboard_model;
pub mod guitar_tab_studio_bridge;
pub mod instrument_builder_studio_bridge;
pub mod mcu_osc_protocol;
pub mod modular_patch_graph;
pub mod polyrhythm_studio_bridge;
pub mod session_arrangement_bridge;
pub mod session_launcher_model;
pub mod session_studio_bridge;
pub mod spatial_bed_model;
pub mod spatial_studio_bridge;
pub mod spectral_dynamics_model;
pub mod spectral_dynamics_studio_bridge;
pub mod spectral_masking_planner;
pub mod spectral_wavetable_planner;
pub mod tape_console_model;
pub mod tape_console_studio_bridge;
pub mod tuning_studio_bridge;
pub mod vocal_harmony_model;
pub mod vocal_voice_leading;

pub mod acoustic_drum_model;
pub mod acoustic_drum_planner;
pub mod acoustic_drum_studio_bridge;
pub mod analog_filterbank_model;
pub mod analog_filterbank_planner;
pub mod analog_filterbank_studio_bridge;
pub mod channel_vocoder_model;
pub mod content_pack;
pub mod disk_stream_bridge;
pub mod disk_stream_cache;
pub mod electric_piano_model;
pub mod electric_piano_planner;
pub mod electric_piano_studio_bridge;
pub mod fm_additive_studio_bridge;
pub mod fm_additive_synth_model;
pub mod fm_harmonic_resynth_planner;
pub mod harmonic_exciter_planner;
pub mod multiband_saturator_bridge;
pub mod multiband_saturator_model;
pub mod multitap_delay_mod_model;
pub mod multitap_mod_fx_studio_bridge;
pub mod multitap_rhythm_mod_planner;
pub mod organ_rotary_planner;
pub mod pack_registry;
pub mod peak_pyramid;
pub mod physical_model_patch;
pub mod physical_model_studio_bridge;
pub mod project_alternatives;
pub mod recording_pipeline;
pub mod recovery_orchestrator;
pub mod session_merge_review;
pub mod spatial_reverb_model;
pub mod spatial_room_ir_synthesizer;
pub mod tonewheel_organ_model;
pub mod tonewheel_organ_studio_bridge;
pub mod vocal_harmony_align_planner;
pub mod vocal_pitch_blob_model;
pub mod vocal_pitch_harmony_studio_bridge;
pub mod vocoder_filterbank_planner;
pub mod vocoder_studio_bridge;

pub mod ai_session_journal;
pub mod offline_bounce_queue;
pub mod onboarding_journey_engine;
pub mod orchestral_ensemble;
pub mod podcast_studio;
pub mod project_template_foundry;
pub mod release_stress_harness;
pub mod restoration_chain_model;
pub mod spectral_repair;
pub mod studio_registry;
pub mod track_freeze_orchestrator;
pub mod window_layout_model;

pub mod adaptive_layout_solver;
pub mod command_palette_index;
pub mod drum_beat_studio;
pub mod forensic_custody_case_model;
pub mod forensic_enf_auth_model;
pub mod glacier_cryoseism_rift_model;
pub mod hot_backup_vault;
pub mod hydro_sonar_array_model;
pub mod ice_shelf_melt_flux_ledger_model;
pub mod mastering_album;
pub mod ocean_acoustic_propagation_model;
pub mod orchestral_divisi;
pub mod podcast_denoise_profile_model;
pub mod release_package_updater;
pub mod vocal_align_comping;
pub mod workspace_perspective;
