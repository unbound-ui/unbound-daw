use super::*;

fn digest(ch: char) -> String {
    std::iter::repeat_n(ch, 64).collect()
}

fn sample_asset(
    id: &str,
    path: &str,
    role: AssetRole,
    hash_ch: char,
    size_bytes: u64,
    exists: bool,
) -> ExternalAssetRecord {
    ExternalAssetRecord {
        asset_id: id.to_string(),
        source_path: path.to_string(),
        role,
        content_sha256: digest(hash_ch),
        size_bytes,
        exists_on_disk: exists,
        modified_unix_secs: 1_700_000_000,
    }
}

#[test]
fn test_normalize_and_classify_paths() {
    assert_eq!(
        normalize_posix_path("/proj/./Media\\kick.wav").ok(),
        Some("/proj/Media/kick.wav".to_string())
    );
    assert!(matches!(
        normalize_posix_path("/proj/../secret/kick.wav"),
        Err(CollectError::PathTraversalDetected { .. })
    ));

    let kind_internal = classify_asset_location(
        "/proj/song",
        "/proj/song/Media/Clips/kick.wav",
        "/proj/song/Media/Clips/kick.wav",
        false,
    );
    assert_eq!(kind_internal, AssetLocationKind::InternalMedia);

    let kind_tmp = classify_asset_location(
        "/proj/song",
        "/tmp/render_preview.wav",
        "/tmp/render_preview.wav",
        false,
    );
    assert_eq!(kind_tmp, AssetLocationKind::TempCache);

    let kind_ext = classify_asset_location(
        "/proj/song",
        "/samples/drums/snare.wav",
        "/samples/drums/snare.wav",
        false,
    );
    assert_eq!(kind_ext, AssetLocationKind::ExternalAbsolute);

    let kind_net = classify_asset_location(
        "/proj/song",
        "smb:nas/audio/pad.wav",
        "smb:nas/audio/pad.wav",
        false,
    );
    assert_eq!(kind_net, AssetLocationKind::NetworkShare);
}

#[test]
fn test_dedup_by_content_hash_saves_bytes() {
    let config = CollectConfig::new("/projects/demo");
    let assets = vec![
        sample_asset(
            "a1",
            "/lib/a/kick.wav",
            AssetRole::AudioClip,
            'a',
            1000,
            true,
        ),
        sample_asset(
            "a2",
            "/lib/b/kick_copy.wav",
            AssetRole::AudioClip,
            'a',
            1000,
            true,
        ),
        sample_asset(
            "a3",
            "/lib/c/snare.wav",
            AssetRole::AudioClip,
            'b',
            2000,
            true,
        ),
    ];
    let refs = vec![
        ProjectAssetRef {
            ref_id: "r1".to_string(),
            track_name: "Kick".to_string(),
            asset_id: "a1".to_string(),
            original_ref_path: "/lib/a/kick.wav".to_string(),
        },
        ProjectAssetRef {
            ref_id: "r2".to_string(),
            track_name: "Kick Layer".to_string(),
            asset_id: "a2".to_string(),
            original_ref_path: "/lib/b/kick_copy.wav".to_string(),
        },
        ProjectAssetRef {
            ref_id: "r3".to_string(),
            track_name: "Snare".to_string(),
            asset_id: "a3".to_string(),
            original_ref_path: "/lib/c/snare.wav".to_string(),
        },
    ];

    let plan = match build_collect_plan(&config, &assets, &refs, &BTreeMap::new()) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    assert_eq!(plan.summary.copied_new, 2);
    assert_eq!(plan.summary.dedup_reused, 1);
    assert_eq!(plan.summary.total_bytes_to_copy, 3000);
    assert_eq!(plan.summary.saved_bytes_by_dedup, 1000);
    assert_eq!(plan.summary.savings_bps, 2500);
    assert_eq!(
        plan.rewrites[0].new_relative_path,
        plan.rewrites[1].new_relative_path
    );
    assert_eq!(
        plan.operations[1].action,
        CollectActionKind::ReusePlannedCopy
    );
}

#[test]
fn test_reuse_existing_media_by_hash() {
    let config = CollectConfig::new("/projects/demo");
    let mut existing = BTreeMap::new();
    existing.insert(
        "Media/Clips/existing_kick.wav".to_string(),
        TargetSlot {
            relative_path: "Media/Clips/existing_kick.wav".to_string(),
            content_sha256: digest('c'),
            size_bytes: 4096,
        },
    );
    let assets = vec![sample_asset(
        "a1",
        "/external/kick.wav",
        AssetRole::AudioClip,
        'c',
        4096,
        true,
    )];
    let refs = vec![ProjectAssetRef {
        ref_id: "r1".to_string(),
        track_name: "Drums".to_string(),
        asset_id: "a1".to_string(),
        original_ref_path: "/external/kick.wav".to_string(),
    }];

    let plan = match build_collect_plan(&config, &assets, &refs, &existing) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    assert_eq!(plan.summary.copied_new, 0);
    assert_eq!(plan.summary.dedup_reused, 1);
    assert_eq!(
        plan.operations[0].action,
        CollectActionKind::ReuseExistingHashMatch
    );
    assert_eq!(
        plan.rewrites[0].new_relative_path,
        "Media/Clips/existing_kick.wav"
    );
}

#[test]
fn test_conflict_resolution_short_hash_and_parent_folder() {
    let mut cfg = CollectConfig::new("/projects/demo");
    cfg.conflict_policy = HashConflictPolicy::SuffixShortHash;
    cfg.short_hash_len = 8;

    let assets = vec![
        sample_asset(
            "a1",
            "/pack1/vocal.wav",
            AssetRole::AudioClip,
            '1',
            500,
            true,
        ),
        sample_asset(
            "a2",
            "/pack2/vocal.wav",
            AssetRole::AudioClip,
            '2',
            600,
            true,
        ),
    ];
    let refs = vec![];

    let plan_hash = match build_collect_plan(&cfg, &assets, &refs, &BTreeMap::new()) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(plan_hash.summary.conflicts_resolved, 1);
    assert_eq!(
        plan_hash.operations[0].target_relative_path.as_deref(),
        Some("Media/Clips/vocal.wav")
    );
    assert_eq!(
        plan_hash.operations[1].target_relative_path.as_deref(),
        Some("Media/Clips/vocal_22222222.wav")
    );

    cfg.conflict_policy = HashConflictPolicy::PreserveParentFolder;
    let plan_parent = match build_collect_plan(&cfg, &assets, &refs, &BTreeMap::new()) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(plan_parent.summary.conflicts_resolved, 1);
    assert_eq!(
        plan_parent.operations[1].target_relative_path.as_deref(),
        Some("Media/Clips/pack2/vocal.wav")
    );
}

#[test]
fn test_conflict_resolution_counter_and_reject() {
    let mut cfg = CollectConfig::new("/projects/demo");
    cfg.conflict_policy = HashConflictPolicy::SuffixCounter;
    let assets = vec![
        sample_asset("a1", "/d1/loop.wav", AssetRole::StemExport, 'd', 100, true),
        sample_asset("a2", "/d2/loop.wav", AssetRole::StemExport, 'e', 200, true),
    ];
    let plan = match build_collect_plan(&cfg, &assets, &[], &BTreeMap::new()) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(
        plan.operations[1].target_relative_path.as_deref(),
        Some("Media/Stems/loop_1.wav")
    );

    cfg.conflict_policy = HashConflictPolicy::RejectConflict;
    assert!(matches!(
        build_collect_plan(&cfg, &assets, &[], &BTreeMap::new()),
        Err(CollectError::PlanIntegrityViolation { .. })
    ));
}

#[test]
fn test_case_insensitive_fs_collision_detection() {
    let mut cfg = CollectConfig::new("/projects/demo");
    cfg.case_insensitive_fs = true;
    cfg.conflict_policy = HashConflictPolicy::SuffixCounter;
    let assets = vec![
        sample_asset(
            "a1",
            "/d1/Piano.wav",
            AssetRole::SamplerInstrument,
            '0',
            1024,
            true,
        ),
        sample_asset(
            "a2",
            "/d2/piano.wav",
            AssetRole::SamplerInstrument,
            'f',
            1024,
            true,
        ),
    ];
    let plan = match build_collect_plan(&cfg, &assets, &[], &BTreeMap::new()) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(plan.summary.conflicts_resolved, 1);
    assert_eq!(
        plan.operations[1].target_relative_path.as_deref(),
        Some("Media/Samples/piano_1.wav")
    );
}

#[test]
fn test_missing_asset_and_disk_quota_policies() {
    let mut cfg = CollectConfig::new("/projects/demo");
    let missing_assets = vec![sample_asset(
        "m1",
        "/gone/bass.wav",
        AssetRole::AudioClip,
        '9',
        512,
        false,
    )];
    assert!(matches!(
        build_collect_plan(&cfg, &missing_assets, &[], &BTreeMap::new()),
        Err(CollectError::SourceMissing { .. })
    ));

    cfg.missing_policy = MissingAssetPolicy::SkipAndReport;
    let plan_skip = match build_collect_plan(&cfg, &missing_assets, &[], &BTreeMap::new()) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(plan_skip.summary.skipped_missing, 1);
    assert_eq!(plan_skip.missing_asset_ids, vec!["m1".to_string()]);

    cfg.available_disk_bytes = Some(100);
    let big_assets = vec![sample_asset(
        "b1",
        "/ext/big.wav",
        AssetRole::AudioClip,
        '7',
        500,
        true,
    )];
    assert!(matches!(
        build_collect_plan(&cfg, &big_assets, &[], &BTreeMap::new()),
        Err(CollectError::QuotaExceeded {
            required_bytes: 500,
            available_bytes: 100
        })
    ));
}

#[test]
fn test_summary_and_fingerprint_determinism() {
    let mut cfg = CollectConfig::new("/projects/demo");
    cfg.dry_run = true;
    let assets = vec![
        sample_asset(
            "a1",
            "/projects/demo/Media/Clips/in.wav",
            AssetRole::AudioClip,
            'a',
            800,
            true,
        ),
        sample_asset(
            "a2",
            "/tmp/cache/bounce.wav",
            AssetRole::FrozenBounce,
            'b',
            1200,
            true,
        ),
    ];
    let refs = vec![
        ProjectAssetRef {
            ref_id: "r1".to_string(),
            track_name: "T1".to_string(),
            asset_id: "a1".to_string(),
            original_ref_path: "Media/Clips/in.wav".to_string(),
        },
        ProjectAssetRef {
            ref_id: "r2".to_string(),
            track_name: "T2".to_string(),
            asset_id: "a2".to_string(),
            original_ref_path: "/tmp/cache/bounce.wav".to_string(),
        },
    ];
    let p1 = match build_collect_plan(&cfg, &assets, &refs, &BTreeMap::new()) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let p2 = match build_collect_plan(&cfg, &assets, &refs, &BTreeMap::new()) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(p1.plan_fingerprint_hex, p2.plan_fingerprint_hex);
    assert_eq!(p1.summary.kept_in_place, 1);
    assert_eq!(p1.summary.copied_new, 1);
    assert!(!p1.warnings_zh.is_empty());
    let summary = format_collect_summary_zh(&p1);
    assert!(summary.contains("[演练]"));
    assert!(summary.contains(&p1.plan_fingerprint_hex));
}
