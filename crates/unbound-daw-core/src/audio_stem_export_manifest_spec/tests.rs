use super::*;

fn sample_stem(id: &str, name: &str, kind: StemKind, layout: ChannelLayout) -> StemEntry {
    StemEntry {
        id: id.to_owned(),
        display_name: name.to_owned(),
        kind,
        channel_layout: layout,
        naming_template: "{id}_{name}".to_owned(),
        format_override: None,
        bit_depth_override: None,
        loudness_override: None,
        depends_on: Vec::new(),
        start_sample: 0,
        end_sample: 48_000,
        tail_ms: 500,
        normalize: false,
    }
}

fn sample_manifest() -> StemExportManifest {
    let mut drums = sample_stem(
        "drums",
        "Drums",
        StemKind::AudioTrack,
        ChannelLayout::Stereo,
    );
    let mut bass = sample_stem("bass", "Bass", StemKind::AudioTrack, ChannelLayout::Mono);
    let mut fx = sample_stem(
        "reverb",
        "Reverb",
        StemKind::ReturnFx,
        ChannelLayout::Stereo,
    );
    fx.depends_on = vec!["drums".to_owned()];
    let mut submix = sample_stem(
        "bus_mix",
        "MusicBus",
        StemKind::Submix,
        ChannelLayout::Stereo,
    );
    submix.depends_on = vec!["drums".to_owned(), "bass".to_owned(), "reverb".to_owned()];
    let mut master = sample_stem("master", "Master", StemKind::Master, ChannelLayout::Stereo);
    master.depends_on = vec!["bus_mix".to_owned()];
    master.loudness_override = Some(LoudnessTarget::streaming_minus_14());
    drums.tail_ms = 200;
    bass.tail_ms = 100;

    StemExportManifest {
        manifest_version: 1,
        project_id: "proj_001".to_owned(),
        project_name: "交响混音工程".to_owned(),
        default_sample_rate_hz: 48_000,
        default_bit_depth: BitDepth::Int24,
        default_format: AudioExportFormat::Bwf,
        default_loudness: Some(LoudnessTarget::broadcast_ebu_r128()),
        stems: vec![master, submix, fx, bass, drums],
        created_epoch_ms: 1_700_000_000_000,
    }
}

#[test]
fn sha256_matches_fips_vectors() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn valid_manifest_produces_deterministic_topology_and_hash() {
    let manifest_a = sample_manifest();
    let mut manifest_b = sample_manifest();
    manifest_b.stems.reverse();
    for stem in &mut manifest_b.stems {
        stem.depends_on.reverse();
    }

    let report_a = validate_manifest(&manifest_a);
    let report_b = validate_manifest(&manifest_b);
    assert!(report_a.is_ok());
    assert!(report_b.is_ok());

    if let (Ok(ra), Ok(rb)) = (report_a, report_b) {
        assert_eq!(ra.manifest_sha256_hex, rb.manifest_sha256_hex);
        assert_eq!(ra.execution_order, rb.execution_order);
        assert_eq!(ra.parallel_waves.len(), 4);
        assert_eq!(ra.parallel_waves[0], vec!["bass", "drums"]);
        assert_eq!(ra.parallel_waves[1], vec!["reverb"]);
        assert_eq!(ra.parallel_waves[2], vec!["bus_mix"]);
        assert_eq!(ra.parallel_waves[3], vec!["master"]);
    }
}

#[test]
fn format_bitdepth_and_sample_rate_validation() {
    let mut m = sample_manifest();
    m.default_sample_rate_hz = 22_050;
    assert!(matches!(
        validate_manifest(&m),
        Err(StemManifestError::UnsupportedSampleRate(22_050))
    ));

    let mut m2 = sample_manifest();
    m2.default_format = AudioExportFormat::Flac;
    m2.default_bit_depth = BitDepth::Float32;
    assert!(matches!(
        validate_manifest(&m2),
        Err(StemManifestError::IncompatibleFormatBitDepth { .. })
    ));

    let mut m3 = sample_manifest();
    m3.default_format = AudioExportFormat::Mp3;
    m3.stems[0].channel_layout = ChannelLayout::Surround51;
    assert!(matches!(
        validate_manifest(&m3),
        Err(StemManifestError::FormatChannelLimitExceeded { .. })
    ));

    let mut m4 = sample_manifest();
    m4.default_format = AudioExportFormat::Opus;
    m4.default_sample_rate_hz = 44_100;
    assert!(matches!(
        validate_manifest(&m4),
        Err(StemManifestError::FormatSampleRateUnsupported { .. })
    ));

    let mut m5 = sample_manifest();
    m5.stems[0].channel_layout = ChannelLayout::Custom(0);
    assert!(matches!(
        validate_manifest(&m5),
        Err(StemManifestError::InvalidChannelCount(0))
    ));
}

#[test]
fn loudness_validation_rejects_invalid_and_non_finite() {
    let mut m = sample_manifest();
    m.default_loudness = Some(LoudnessTarget {
        integrated_lufs: f64::NAN,
        true_peak_dbtp: -1.0,
        max_lra_lu: Some(10.0),
        tolerance_lu: 1.0,
    });
    assert!(matches!(
        validate_manifest(&m),
        Err(StemManifestError::InvalidLoudnessValue(_))
    ));

    let mut m2 = sample_manifest();
    m2.default_loudness = Some(LoudnessTarget {
        integrated_lufs: -14.0,
        true_peak_dbtp: 0.5,
        max_lra_lu: Some(10.0),
        tolerance_lu: 1.0,
    });
    assert!(matches!(
        validate_manifest(&m2),
        Err(StemManifestError::InvalidLoudnessValue(_))
    ));
}

#[test]
fn naming_template_security_and_deduplication() {
    let mut m = sample_manifest();
    m.stems[0].naming_template = "bad:name".to_owned();
    assert!(matches!(
        validate_manifest(&m),
        Err(StemManifestError::IllegalTemplateCharacter { ch: ':', .. })
    ));

    let mut m2 = sample_manifest();
    m2.stems[0].naming_template = "../escape".to_owned();
    assert!(matches!(
        validate_manifest(&m2),
        Err(StemManifestError::TemplatePathTraversal(_))
    ));

    let mut m3 = sample_manifest();
    m3.stems[0].naming_template = "con".to_owned();
    assert!(matches!(
        validate_manifest(&m3),
        Err(StemManifestError::ReservedTemplateName { .. })
    ));

    let mut m4 = sample_manifest();
    m4.stems[0].naming_template = "same_file".to_owned();
    m4.stems[1].naming_template = "SAME_FILE".to_owned();
    assert!(matches!(
        validate_manifest(&m4),
        Err(StemManifestError::DuplicateRenderedFilename(_))
    ));
}

#[test]
fn topology_detects_self_dangling_duplicate_and_cycles() {
    let mut self_dep = sample_manifest();
    self_dep.stems[0].depends_on = vec![self_dep.stems[0].id.clone()];
    assert!(matches!(
        validate_manifest(&self_dep),
        Err(StemManifestError::SelfDependency(_))
    ));

    let mut dangling = sample_manifest();
    dangling.stems[0].depends_on = vec!["missing_node".to_owned()];
    assert!(matches!(
        validate_manifest(&dangling),
        Err(StemManifestError::DanglingDependency { .. })
    ));

    let mut dup_edge = sample_manifest();
    dup_edge.stems[0].depends_on = vec!["bus_mix".to_owned(), "bus_mix".to_owned()];
    assert!(matches!(
        validate_manifest(&dup_edge),
        Err(StemManifestError::DuplicateDependency { .. })
    ));

    let mut a = sample_stem("a", "A", StemKind::AudioTrack, ChannelLayout::Stereo);
    let mut b = sample_stem("b", "B", StemKind::Bus, ChannelLayout::Stereo);
    a.depends_on = vec!["b".to_owned()];
    b.depends_on = vec!["a".to_owned()];
    assert!(matches!(
        resolve_export_topology(&[a, b]),
        Err(StemManifestError::DependencyCycle(_))
    ));
}

#[test]
fn atomic_state_machine_happy_path_and_rollback() {
    let created = AtomicExportStateMachine::new("abc123".to_owned());
    assert!(created.is_ok());
    if let Ok(mut sm) = created {
        assert_eq!(sm.phase(), ExportBatchPhase::Pending);
        assert!(sm.begin_staging().is_err());
        assert!(sm.mark_validated().is_ok());
        assert!(sm.begin_staging().is_ok());
        assert!(
            sm.record_staged_artifact(StagedArtifact {
                stem_id: "drums".to_owned(),
                temp_path: "/tmp/drums.tmp".to_owned(),
                final_path: "/out/drums.wav".to_owned(),
                backup_path: None,
                sha256_hex: "11".to_owned(),
                byte_len: 1024,
                committed: false,
            })
            .is_ok()
        );
        assert!(
            sm.record_staged_artifact(StagedArtifact {
                stem_id: "bass".to_owned(),
                temp_path: "/tmp/bass.tmp".to_owned(),
                final_path: "/out/bass.wav".to_owned(),
                backup_path: Some("/bak/bass.wav".to_owned()),
                sha256_hex: "22".to_owned(),
                byte_len: 2048,
                committed: false,
            })
            .is_ok()
        );
        assert!(sm.begin_committing().is_ok());
        assert!(sm.mark_artifact_committed("drums", None).is_ok());
        assert!(
            sm.mark_artifact_committed("bass", Some("/bak/bass.wav".to_owned()))
                .is_ok()
        );
        assert!(sm.complete_commit().is_ok());
        assert_eq!(sm.phase(), ExportBatchPhase::Committed);
        assert!(sm.trigger_rollback("late".to_owned()).is_err());
    }

    let created_rb = AtomicExportStateMachine::new("def456".to_owned());
    assert!(created_rb.is_ok());
    if let Ok(mut sm) = created_rb {
        assert!(sm.mark_validated().is_ok());
        assert!(sm.begin_staging().is_ok());
        assert!(
            sm.record_staged_artifact(StagedArtifact {
                stem_id: "s1".to_owned(),
                temp_path: "/tmp/s1.tmp".to_owned(),
                final_path: "/out/s1.wav".to_owned(),
                backup_path: None,
                sha256_hex: "aa".to_owned(),
                byte_len: 10,
                committed: false,
            })
            .is_ok()
        );
        assert!(
            sm.record_staged_artifact(StagedArtifact {
                stem_id: "s2".to_owned(),
                temp_path: "/tmp/s2.tmp".to_owned(),
                final_path: "/out/s2.wav".to_owned(),
                backup_path: None,
                sha256_hex: "bb".to_owned(),
                byte_len: 20,
                committed: false,
            })
            .is_ok()
        );
        assert!(sm.begin_committing().is_ok());
        assert!(
            sm.mark_artifact_committed("s1", Some("/bak/s1.wav".to_owned()))
                .is_ok()
        );
        let actions = sm.trigger_rollback("磁盘空间不足".to_owned());
        assert!(actions.is_ok());
        if let Ok(plan) = actions {
            assert_eq!(plan.len(), 2);
            assert!(matches!(plan[0], RollbackAction::RestoreBackup { .. }));
            assert!(matches!(plan[1], RollbackAction::RemoveTempFile { .. }));
        }
        assert!(sm.acknowledge_rollback_complete().is_ok());
        assert_eq!(sm.phase(), ExportBatchPhase::RolledBack);
    }
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = StemManifestError::EmptyStemList;
    assert!(err.static_message().contains("分轨"));
    let display = format!("{}", err);
    assert!(display.contains("分轨"));
    let phase_label = ExportBatchPhase::RollingBack.label();
    assert_eq!(phase_label, "回滚中");
}
