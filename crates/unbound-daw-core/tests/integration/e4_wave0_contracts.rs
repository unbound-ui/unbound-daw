use std::path::PathBuf;

use unbound_daw_core::acoustic::{
    AcousticGateProfile, AcousticGateVerdict, AcousticReport, BandEnergies, DetailedAcousticReport,
    EnvelopeProfile, ExtendedAcousticFeatures, GateVerdictStatus, PitchEstimate,
    SpectralBandProfile,
};
use unbound_daw_core::audio_to_patch::{
    AudioToPatchCandidateView, AudioToPatchParamDelta, AudioToPatchPreviewMode,
    AudioToPatchProgress, AudioToPatchSessionId, AudioToPatchSessionSnapshot, AudioToPatchStage,
    ReferenceAudioMeta, ReferenceWavSampleFormat,
};
use unbound_daw_core::autosave::{
    AUTOSAVE_MANIFEST_VERSION_V1, AutosaveError, AutosaveManifest, AutosavePolicy,
    AutosaveSlotEntry, DEFAULT_AUTOSAVE_MAX_SLOTS, MAX_AUTOSAVE_SLOTS, RecoveryAction,
    RecoveryCandidate, apply_recovery_action, detect_recovery_candidate, fnv1a_64,
    mark_clean_shutdown, write_autosave_slot,
};
use unbound_daw_core::id::{PatchNodeId, PreviewSessionId, ProjectRevision, TrackId};
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::{FiniteF64, NonEmptyString, ParamValue, StaticNodeRegistry};
use unbound_daw_core::smf::{
    DEFAULT_SMF_MAX_BYTES, DEFAULT_SMF_MAX_EVENTS_PER_TRACK, DEFAULT_SMF_MAX_TRACKS, SmfError,
    SmfExportOptions, SmfFormat, SmfImportOptions, SmfImportOutput, SmfImportReport,
    SmfImportWarning, SmfTrackSplitMode, UnclosedNotePolicy, export_smf_bytes, import_smf_bytes,
};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, PPQ, RoundingMode, TimeSignature, Timebase};

fn sample_detailed_report() -> DetailedAcousticReport {
    DetailedAcousticReport {
        core: AcousticReport {
            frame_count: 48_000,
            peak_abs: 0.65,
            peak_dbfs: -3.74,
            rms_abs: 0.16,
            rms_dbfs: -15.9,
            dc_offset_l: 0.0,
            dc_offset_r: 0.0,
            clip_sample_count: 0,
            nan_inf_count: 0,
            band_energies: BandEnergies {
                low_dbfs: -18.0,
                mid_dbfs: -15.5,
                high_dbfs: -21.0,
            },
            approx_lufs: -15.0,
            max_step_delta: 0.1,
        },
        sample_rate_hz: 48_000,
        integrated_lufs: -14.8,
        lufs_gated: true,
        true_peak_abs: 0.68,
        true_peak_dbtp: -3.35,
        clip_ratio: 0.0,
        spectral_bands: SpectralBandProfile {
            sub_bass_dbfs: -24.0,
            bass_dbfs: -18.0,
            low_mid_dbfs: -16.0,
            high_mid_dbfs: -17.0,
            presence_dbfs: -20.0,
            brilliance_dbfs: -26.0,
        },
        acoustic_features: Some(ExtendedAcousticFeatures {
            spectral_centroid_hz: 1_520.0,
            spectral_rolloff_85_hz: 3_600.0,
            spectral_rolloff_95_hz: 5_900.0,
            spectral_flatness: 0.14,
            envelope_profile: EnvelopeProfile {
                attack_time_ms: 8.0,
                decay_time_ms: 140.0,
                crest_factor_db: 12.1,
                envelope_rms_curve: [-22.0; 16],
            },
            pitch_estimate: PitchEstimate {
                fundamental_hz: Some(440.0),
                confidence: 0.96,
                voiced_ratio: 0.9,
            },
        }),
    }
}

#[test]
fn smf_contracts_defaults_roundtrip_and_stub_signatures() {
    let import_opts = SmfImportOptions::default();
    assert_eq!(import_opts.track_split_mode, SmfTrackSplitMode::BySmfTrack);
    assert_eq!(
        import_opts.unclosed_note_policy,
        UnclosedNotePolicy::TrimToTrackEnd
    );
    assert_eq!(import_opts.rounding_mode, RoundingMode::Nearest);
    assert_eq!(import_opts.max_bytes, DEFAULT_SMF_MAX_BYTES);
    assert_eq!(import_opts.max_tracks, DEFAULT_SMF_MAX_TRACKS);
    assert_eq!(
        import_opts.max_events_per_track,
        DEFAULT_SMF_MAX_EVENTS_PER_TRACK
    );

    let import_opts_json = serde_json::to_string(&import_opts).unwrap();
    let import_opts_back: SmfImportOptions = serde_json::from_str(&import_opts_json).unwrap();
    assert_eq!(import_opts_back, import_opts);

    let export_opts = SmfExportOptions::default();
    assert_eq!(export_opts.format, SmfFormat::Format1);
    assert_eq!(export_opts.ppq, PPQ as u16);
    assert!(!export_opts.include_empty_tracks);
    let export_opts_json = serde_json::to_string(&export_opts).unwrap();
    let export_opts_back: SmfExportOptions = serde_json::from_str(&export_opts_json).unwrap();
    assert_eq!(export_opts_back, export_opts);

    let report = SmfImportReport {
        format: SmfFormat::Format0,
        source_ppq: 480,
        source_track_count: 1,
        imported_track_count: 2,
        imported_note_count: 16,
        tempo_event_count: 1,
        ignored_event_count: 3,
        unclosed_notes_fixed: 1,
        warnings: vec![
            SmfImportWarning::ClampedTempoBpm {
                raw_bpm_milli: 500_000,
                clamped_bpm_milli: 400_000,
            },
            SmfImportWarning::UnsupportedTimeSignatureDenominator {
                numerator: 7,
                denominator_power: 5,
            },
            SmfImportWarning::MissingEndOfTrack { track_index: 0 },
            SmfImportWarning::ZeroDurationNoteClamped {
                track_index: 0,
                start_tick: 960,
                pitch: 60,
            },
            SmfImportWarning::UnknownChunkSkipped {
                chunk_id: *b"XTRK",
                byte_len: 12,
            },
        ],
    };
    let timebase = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let project = Project::new(NonEmptyString::new("SmfStub").unwrap(), timebase);
    let output = SmfImportOutput {
        project: project.clone(),
        report,
    };
    let output_json = serde_json::to_string(&output).unwrap();
    let output_back: SmfImportOutput = serde_json::from_str(&output_json).unwrap();
    assert_eq!(output_back, output);

    let registry = StaticNodeRegistry::new();
    assert_eq!(
        import_smf_bytes(&[], &import_opts, &registry),
        Err(SmfError::UnexpectedEof)
    );
    assert!(export_smf_bytes(&project, &export_opts).is_ok());
}

#[test]
fn autosave_contracts_fnv1a_policy_roundtrip_and_stub_signatures() {
    assert_eq!(AUTOSAVE_MANIFEST_VERSION_V1, 1);
    assert_eq!(DEFAULT_AUTOSAVE_MAX_SLOTS, 8);
    assert_eq!(MAX_AUTOSAVE_SLOTS, 64);

    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv1a_64(b"foobar"), 0x8594_4171_f739_67e8);

    let policy = AutosavePolicy::default();
    policy.validate().unwrap();
    let invalid_zero = AutosavePolicy {
        max_slots: 0,
        ..AutosavePolicy::default()
    };
    assert!(matches!(
        invalid_zero.validate(),
        Err(AutosaveError::InvalidPolicy(_))
    ));
    let invalid_high = AutosavePolicy {
        max_slots: MAX_AUTOSAVE_SLOTS + 1,
        ..AutosavePolicy::default()
    };
    assert!(matches!(
        invalid_high.validate(),
        Err(AutosaveError::InvalidPolicy(_))
    ));

    let slot = AutosaveSlotEntry {
        slot_id: 7,
        sequence: 7,
        project_revision: ProjectRevision::new(42),
        saved_at_unix_ms: 1_760_000_000_000,
        byte_len: 2048,
        fnv1a_64_checksum: fnv1a_64(b"snapshot-payload"),
        relative_file_name: "slot-000007-rev42.udaw.autosave.json".to_owned(),
    };
    let manifest = AutosaveManifest {
        manifest_version: AUTOSAVE_MANIFEST_VERSION_V1,
        project_key: "proj-alpha".to_owned(),
        project_name: "Alpha Session".to_owned(),
        source_project_path: Some(PathBuf::from("alpha.udaw.json")),
        clean_shutdown: false,
        last_clean_revision: Some(ProjectRevision::new(40)),
        next_sequence: 8,
        slots: vec![slot.clone()],
    };
    let manifest_json = serde_json::to_string(&manifest).unwrap();
    let manifest_back: AutosaveManifest = serde_json::from_str(&manifest_json).unwrap();
    assert_eq!(manifest_back, manifest);

    let candidate = RecoveryCandidate {
        slot_id: slot.slot_id,
        sequence: slot.sequence,
        project_key: manifest.project_key.clone(),
        project_name: manifest.project_name.clone(),
        project_revision: slot.project_revision,
        saved_at_unix_ms: slot.saved_at_unix_ms,
        slot_path: PathBuf::from("slot-000007-rev42.udaw.autosave.json"),
        skipped_corrupt_slots: 1,
        slot,
    };
    let candidate_json = serde_json::to_string(&candidate).unwrap();
    let candidate_back: RecoveryCandidate = serde_json::from_str(&candidate_json).unwrap();
    assert_eq!(candidate_back, candidate);

    assert_eq!(
        serde_json::to_string(&RecoveryAction::Recover).unwrap(),
        "\"recover\""
    );
    assert_eq!(
        serde_json::to_string(&RecoveryAction::Discard).unwrap(),
        "\"discard\""
    );
    assert_eq!(
        serde_json::to_string(&RecoveryAction::KeepBackup).unwrap(),
        "\"keep_backup\""
    );

    let registry = StaticNodeRegistry::new();
    let timebase = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let project = Project::new(NonEmptyString::new("AutosaveStub").unwrap(), timebase);
    let dir = std::env::temp_dir().join("unbound_daw_wave0_contract_missing_dir");
    assert!(matches!(
        write_autosave_slot(&dir, "k", None, &project, &invalid_zero, 1000),
        Err(AutosaveError::InvalidPolicy(_))
    ));
    assert!(mark_clean_shutdown(&dir, ProjectRevision::new(1)).is_ok());
    assert!(
        detect_recovery_candidate(&dir, &registry)
            .unwrap()
            .is_none()
    );
    assert!(matches!(
        apply_recovery_action(&dir, RecoveryAction::Recover, &registry),
        Err(AutosaveError::NoRecoveryCandidate)
    ));
}

#[test]
fn audio_to_patch_contracts_roundtrip_and_snake_case_enums() {
    assert_eq!(AudioToPatchStage::default(), AudioToPatchStage::Idle);
    assert_eq!(
        AudioToPatchPreviewMode::default(),
        AudioToPatchPreviewMode::OriginalPatch
    );
    assert_eq!(
        serde_json::to_string(&AudioToPatchStage::AnalyzingReference).unwrap(),
        "\"analyzing_reference\""
    );
    assert_eq!(
        serde_json::to_string(&AudioToPatchStage::ReadyForReview).unwrap(),
        "\"ready_for_review\""
    );
    assert_eq!(
        serde_json::to_string(&AudioToPatchStage::PreviewingCandidate).unwrap(),
        "\"previewing_candidate\""
    );
    assert_eq!(
        serde_json::to_string(&AudioToPatchStage::RolledBack).unwrap(),
        "\"rolled_back\""
    );
    assert_eq!(
        serde_json::to_string(&AudioToPatchPreviewMode::CandidatePatch).unwrap(),
        "\"candidate_patch\""
    );
    assert_eq!(
        serde_json::to_string(&AudioToPatchPreviewMode::ReferenceAudio).unwrap(),
        "\"reference_audio\""
    );
    assert_eq!(
        serde_json::to_string(&ReferenceWavSampleFormat::Float32).unwrap(),
        "\"float32\""
    );

    let report = sample_detailed_report();
    let reference = ReferenceAudioMeta {
        file_name: "lead_reference.wav".to_owned(),
        source_path: None,
        original_sample_rate_hz: 44_100,
        analysis_sample_rate_hz: 48_000,
        original_channels: 2,
        sample_format: ReferenceWavSampleFormat::Pcm24,
        bits_per_sample: 24,
        file_size_bytes: 524_288,
        frame_count: 96_000,
        duration_secs: 2.0,
        peak_dbfs: -3.2,
        rms_dbfs: -15.4,
        resampled: true,
        downmixed_to_mono: true,
        truncated: false,
        detailed_report: report,
    };

    let candidate = AudioToPatchCandidateView {
        candidate_index: 0,
        iteration: 12,
        distance: 0.14,
        baseline_distance: 0.82,
        improvement_ratio: 0.829,
        confidence: 0.877,
        gate_status: GateVerdictStatus::Pass,
        feasible: true,
        param_changes: vec![AudioToPatchParamDelta {
            node_id: PatchNodeId::new(2),
            param_key: "cutoff_hz".to_owned(),
            before: ParamValue::Float(FiniteF64::new(1_200.0).unwrap()),
            after: ParamValue::Float(FiniteF64::new(2_450.0).unwrap()),
        }],
        reference_band_levels: Vec::new(),
        candidate_band_levels: Vec::new(),
        pitch_match_pct: None,
        brightness_match_pct: None,
        loudness_match_pct: None,
        report,
        verdict: AcousticGateVerdict {
            status: GateVerdictStatus::Pass,
            profile: AcousticGateProfile::CleanMix,
            findings: Vec::new(),
        },
    };

    let snapshot = AudioToPatchSessionSnapshot {
        session_id: AudioToPatchSessionId::new(101),
        track_id: TrackId::new(1),
        base_revision: ProjectRevision::new(5),
        stage: AudioToPatchStage::PreviewingCandidate,
        preview_mode: AudioToPatchPreviewMode::CandidatePatch,
        preview_session_id: Some(PreviewSessionId::new(8)),
        reference: Some(reference),
        progress: AudioToPatchProgress {
            completed_iterations: 12,
            max_iterations: 48,
            elapsed_render_secs: 1.8,
            max_total_render_secs: 10.0,
            current_distance: Some(0.14),
            best_distance: Some(0.14),
            best_confidence: Some(0.877),
        },
        best_candidate: Some(candidate.clone()),
        candidates: vec![candidate],
        diff_overlay: None,
        stop_reason: Some("converged".to_owned()),
        error_code: None,
        error_message: None,
        applied_revision: None,
        rolled_back_to_revision: None,
    };

    assert_eq!(snapshot.session_id.get(), 101);
    let json = serde_json::to_string(&snapshot).unwrap();
    let decoded: AudioToPatchSessionSnapshot = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, snapshot);
}
