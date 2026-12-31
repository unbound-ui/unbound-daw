use super::{
    ActualFileRecord, ArchiveConfig, ArchiveError, AssetKind, CollectPolicy, CollisionStrategy,
    HashAlgorithm, IntegrityIssueKind, ProjectReference, SourceAsset, compute_fnv1a64_hex,
    compute_sha256_hex, decode_manifest, encode_manifest, extract_file_name, is_absolute_path,
    normalize_separators, plan_project_archive, sanitize_filename, try_make_relative_to_root,
    validate_portable_relative_path, verify_archive_integrity,
};

fn make_sample(
    id: &str,
    path: &str,
    kind: AssetKind,
    payload: &[u8],
    is_external: bool,
    is_used: bool,
) -> SourceAsset {
    SourceAsset {
        id: id.to_string(),
        original_path: path.to_string(),
        kind,
        size_bytes: payload.len() as u64,
        digest: compute_sha256_hex(payload),
        hash_algorithm: HashAlgorithm::Sha256,
        is_external,
        is_used,
        sample_rate_hz: Some(48_000),
        channels: Some(2),
    }
}

#[test]
fn sha256_matches_standard_vectors() {
    assert_eq!(
        compute_sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        compute_sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn fnv1a64_is_deterministic() {
    let a = compute_fnv1a64_hex(b"unbound-daw-sample");
    let b = compute_fnv1a64_hex(b"unbound-daw-sample");
    let c = compute_fnv1a64_hex(b"unbound-daw-impulse");
    assert_eq!(a.len(), 16);
    assert_eq!(a, b);
    assert_ne!(a, c);
}

#[test]
fn portable_path_normalization_and_validation() {
    assert_eq!(
        normalize_separators("samples\\drums\\kick.wav"),
        "samples/drums/kick.wav"
    );
    assert_eq!(
        normalize_separators(concat!("./samples/", "/snare.wav")),
        "samples/snare.wav"
    );
    assert!(is_absolute_path("/var/audio/loop.wav"));
    assert!(is_absolute_path("C:\\Samples\\kick.wav"));
    assert!(!is_absolute_path("samples/kick.wav"));

    assert_eq!(
        validate_portable_relative_path("samples/drums/kick.wav"),
        Ok("samples/drums/kick.wav".to_string())
    );
    assert!(matches!(
        validate_portable_relative_path("../escape.wav"),
        Err(ArchiveError::PathTraversalDetected(_))
    ));
    assert!(matches!(
        validate_portable_relative_path("/etc/passwd"),
        Err(ArchiveError::InvalidRelativePath { .. })
    ));
    assert!(matches!(
        validate_portable_relative_path("samples/CON.wav"),
        Err(ArchiveError::InvalidRelativePath { .. })
    ));
    assert_eq!(sanitize_filename("lead:synth?.wav"), "lead_synth_.wav");
    assert_eq!(
        extract_file_name("D:\\Ext\\Kick:01.wav"),
        Ok("Kick_01.wav".to_string())
    );
    assert_eq!(
        try_make_relative_to_root("/proj/audio/vox.wav", "/proj"),
        Some("audio/vox.wav".to_string())
    );
}

#[test]
fn plan_collects_external_samples_and_rewrites_paths() -> Result<(), ArchiveError> {
    let config = ArchiveConfig {
        project_name: "交响混音工程".to_string(),
        project_root: "/studio/proj".to_string(),
        policy: CollectPolicy::CollectExternalOnly,
        collision_strategy: CollisionStrategy::DeduplicateByHash,
        ..ArchiveConfig::default()
    };
    let assets = vec![
        make_sample(
            "a1",
            "D:\\External\\Drums\\kick.wav",
            AssetKind::AudioSample,
            b"kick-pcm",
            true,
            true,
        ),
        make_sample(
            "a2",
            "D:\\Other\\kick.wav",
            AssetKind::AudioSample,
            b"kick-pcm",
            true,
            true,
        ),
        make_sample(
            "a3",
            "/studio/proj/samples/local_bass.wav",
            AssetKind::AudioSample,
            b"bass-pcm",
            false,
            true,
        ),
        make_sample(
            "a4",
            "/ext/reverb/hall.wav",
            AssetKind::ImpulseResponse,
            b"ir-hall",
            true,
            true,
        ),
    ];
    let refs = vec![
        ProjectReference {
            owner_id: "track-1/clip-1".to_string(),
            asset_id: "a1".to_string(),
            reference_path: "D:\\External\\Drums\\kick.wav".to_string(),
        },
        ProjectReference {
            owner_id: "track-2/clip-1".to_string(),
            asset_id: "a2".to_string(),
            reference_path: "D:\\Other\\kick.wav".to_string(),
        },
        ProjectReference {
            owner_id: "track-3/clip-1".to_string(),
            asset_id: "a3".to_string(),
            reference_path: "/studio/proj/samples/local_bass.wav".to_string(),
        },
        ProjectReference {
            owner_id: "bus-rev/ir".to_string(),
            asset_id: "a4".to_string(),
            reference_path: "/ext/reverb/hall.wav".to_string(),
        },
    ];

    let plan = plan_project_archive(&config, &assets, &refs)?;
    assert_eq!(plan.copy_operations.len(), 2);
    assert_eq!(plan.manifest.skipped_assets, vec!["a3".to_string()]);
    assert_eq!(plan.manifest.total_collected_bytes, 15);
    assert_eq!(plan.manifest.total_deduplicated_bytes, 8);
    assert_eq!(
        plan.rewritten_references[0].reference_path,
        "samples/kick.wav"
    );
    assert_eq!(
        plan.rewritten_references[1].reference_path,
        "samples/kick.wav"
    );
    assert_eq!(
        plan.rewritten_references[2].reference_path,
        "samples/local_bass.wav"
    );
    assert_eq!(
        plan.rewritten_references[3].reference_path,
        "impulses/hall.wav"
    );
    Ok(())
}

#[test]
fn collision_suffix_and_reject_strategies() -> Result<(), ArchiveError> {
    let assets = vec![
        make_sample(
            "s1",
            "/bank-a/snare.wav",
            AssetKind::AudioSample,
            b"snare-a",
            true,
            true,
        ),
        make_sample(
            "s2",
            "/bank-b/snare.wav",
            AssetKind::AudioSample,
            b"snare-b",
            true,
            true,
        ),
    ];

    let suffix_cfg = ArchiveConfig {
        collision_strategy: CollisionStrategy::SuffixSequence,
        ..ArchiveConfig::default()
    };
    let plan = plan_project_archive(&suffix_cfg, &assets, &[])?;
    assert_eq!(plan.copy_operations.len(), 2);
    assert_eq!(
        plan.copy_operations[0].destination_relative_path,
        "samples/snare.wav"
    );
    assert_eq!(
        plan.copy_operations[1].destination_relative_path,
        "samples/snare_1.wav"
    );

    let reject_cfg = ArchiveConfig {
        collision_strategy: CollisionStrategy::RejectConflict,
        ..ArchiveConfig::default()
    };
    let err = plan_project_archive(&reject_cfg, &assets, &[]);
    assert!(matches!(err, Err(ArchiveError::CollisionRejected { .. })));
    Ok(())
}

#[test]
fn dry_run_emits_no_copy_operations() -> Result<(), ArchiveError> {
    let cfg = ArchiveConfig {
        policy: CollectPolicy::DryRunReport,
        ..ArchiveConfig::default()
    };
    let assets = vec![make_sample(
        "d1",
        "/ext/pad.wav",
        AssetKind::AudioSample,
        b"pad-data",
        true,
        true,
    )];
    let plan = plan_project_archive(&cfg, &assets, &[])?;
    assert!(plan.copy_operations.is_empty());
    assert_eq!(plan.manifest.total_collected_bytes, 0);
    assert_eq!(plan.manifest.entries.len(), 1);
    Ok(())
}

#[test]
fn integrity_verification_detects_tampering_missing_and_unexpected() -> Result<(), ArchiveError> {
    let cfg = ArchiveConfig::default();
    let payload_a = b"vox-lead";
    let payload_b = b"gtr-rhythm";
    let assets = vec![
        make_sample(
            "v1",
            "/ext/vox.wav",
            AssetKind::AudioSample,
            payload_a,
            true,
            true,
        ),
        make_sample(
            "g1",
            "/ext/gtr.wav",
            AssetKind::AudioSample,
            payload_b,
            true,
            true,
        ),
    ];
    let plan = plan_project_archive(&cfg, &assets, &[])?;

    let ok_records = vec![
        ActualFileRecord {
            relative_path: "samples/vox.wav".to_string(),
            size_bytes: payload_a.len() as u64,
            digest: compute_sha256_hex(payload_a),
        },
        ActualFileRecord {
            relative_path: "samples/gtr.wav".to_string(),
            size_bytes: payload_b.len() as u64,
            digest: compute_sha256_hex(payload_b),
        },
    ];
    let ok_report = verify_archive_integrity(&plan.manifest, &ok_records)?;
    assert!(ok_report.is_valid());
    assert_eq!(ok_report.passed_count, 2);

    let bad_records = vec![
        ActualFileRecord {
            relative_path: "samples/vox.wav".to_string(),
            size_bytes: payload_a.len() as u64 + 1,
            digest: compute_sha256_hex(b"tampered"),
        },
        ActualFileRecord {
            relative_path: "samples/stray.wav".to_string(),
            size_bytes: 3,
            digest: compute_sha256_hex(b"bad"),
        },
    ];
    let bad_report = verify_archive_integrity(&plan.manifest, &bad_records)?;
    assert!(!bad_report.is_valid());
    assert!(
        bad_report
            .issues
            .iter()
            .any(|i| i.kind == IntegrityIssueKind::SizeMismatch)
    );
    assert!(
        bad_report
            .issues
            .iter()
            .any(|i| i.kind == IntegrityIssueKind::DigestMismatch)
    );
    assert!(
        bad_report
            .issues
            .iter()
            .any(|i| i.kind == IntegrityIssueKind::MissingFile)
    );
    assert!(
        bad_report
            .issues
            .iter()
            .any(|i| i.kind == IntegrityIssueKind::UnexpectedFile)
    );
    Ok(())
}

#[test]
fn manifest_round_trips_deterministically() -> Result<(), ArchiveError> {
    let cfg = ArchiveConfig {
        project_name: "母带归档\t测试".to_string(),
        ..ArchiveConfig::default()
    };
    let assets = vec![make_sample(
        "m1",
        "/ext/master.wav",
        AssetKind::AudioSample,
        b"master-bytes",
        true,
        true,
    )];
    let plan = plan_project_archive(&cfg, &assets, &[])?;
    let encoded = encode_manifest(&plan.manifest);
    let decoded = decode_manifest(&encoded)?;
    assert_eq!(decoded, plan.manifest);
    assert_eq!(encode_manifest(&decoded), encoded);
    Ok(())
}

#[test]
fn rejects_invalid_inputs_with_chinese_errors() {
    let bad_cfg = ArchiveConfig {
        project_name: " ".to_string(),
        ..ArchiveConfig::default()
    };
    let err = bad_cfg.validate().err();
    assert!(err.is_some());
    if let Some(e) = err {
        assert!(e.to_string().contains("工程名称"));
    }

    let dup_assets = vec![
        make_sample("dup", "/a.wav", AssetKind::AudioSample, b"1", true, true),
        make_sample("dup", "/b.wav", AssetKind::AudioSample, b"2", true, true),
    ];
    let dup_err = plan_project_archive(&ArchiveConfig::default(), &dup_assets, &[]).err();
    assert!(matches!(dup_err, Some(ArchiveError::DuplicateAssetId(_))));
}
