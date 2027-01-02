use super::*;
use std::collections::BTreeMap;

fn make_meta(
    size: u64,
    hash: u64,
    duration_ms: Option<u64>,
    sr: Option<u32>,
    ch: Option<u16>,
) -> AssetMetadata {
    AssetMetadata {
        byte_size: size,
        content_hash_fnv1a: hash,
        duration_ms,
        sample_rate_hz: sr,
        channel_count: ch,
        modified_epoch_secs: 1_700_000_000,
    }
}

fn make_asset(
    id: &str,
    path: &str,
    category: AssetCategory,
    origin: ReferenceOrigin,
    used: bool,
    frozen: bool,
    locked: bool,
    meta: AssetMetadata,
) -> ProjectAssetRef {
    let asset_id = match AssetId::new(id) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            loop {}
        }
    };
    let stored_path = match VirtualPath::parse(path) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            loop {}
        }
    };
    ProjectAssetRef {
        asset_id,
        track_name: "主奏轨".to_string(),
        display_name: id.to_string(),
        category,
        origin,
        stored_path,
        is_used_in_arrangement: used,
        is_frozen_render: frozen,
        is_locked_external: locked,
        metadata: meta,
    }
}

fn make_source(
    path: &str,
    meta: AssetMetadata,
    readable: bool,
    online: bool,
) -> AvailableSourceFile {
    let canonical_path = match VirtualPath::parse(path) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            loop {}
        }
    };
    AvailableSourceFile {
        canonical_path,
        metadata: meta,
        readable,
        volume_online: online,
    }
}

#[test]
fn virtual_path_normalization_relative_and_escape_guard() {
    let win_path =
        VirtualPath::parse("d:\\Studio\\Projects\\SongA\\.\\Audio\\..\\Vocals\\Lead.wav");
    assert!(win_path.is_ok());
    let Ok(win_path) = win_path else {
        return;
    };
    assert_eq!(
        win_path.to_portable_string(),
        "D:/Studio/Projects/SongA/Vocals/Lead.wav"
    );
    assert_eq!(
        win_path.to_windows_string(),
        "D:\\Studio\\Projects\\SongA\\Vocals\\Lead.wav"
    );
    assert_eq!(win_path.file_name(), Some("Lead.wav"));
    assert_eq!(win_path.file_stem(), Some("Lead"));
    assert_eq!(win_path.extension_lower().as_deref(), Some("wav"));

    let base = VirtualPath::parse("D:/Studio/Projects/SongA");
    assert!(base.is_ok());
    let Ok(base) = base else {
        return;
    };
    let rel = win_path.relative_to(&base, true);
    assert_eq!(rel.as_deref(), Ok("Vocals/Lead.wav"));

    let sibling = VirtualPath::parse("D:/Studio/Shared/Kick.wav");
    assert!(sibling.is_ok());
    let Ok(sibling) = sibling else {
        return;
    };
    assert_eq!(
        sibling.relative_to(&base, true).as_deref(),
        Ok("../../Shared/Kick.wav")
    );

    let escaped = VirtualPath::parse("../outside/secret.wav");
    assert!(matches!(
        escaped,
        Err(BundlePackError::PathEscapesRoot { .. })
    ));

    let posix_base = VirtualPath::parse("/Volumes/Studio/SongA");
    assert!(posix_base.is_ok());
    let Ok(posix_base) = posix_base else {
        return;
    };
    let cross_root = win_path.relative_to(&posix_base, true);
    assert!(matches!(
        cross_root,
        Err(BundlePackError::IncompatiblePathRoots { .. })
    ));
}

#[test]
fn cross_platform_remapper_longest_prefix_and_priority() {
    let r1 = PathRemapRule {
        rule_id: "rule_root".to_string(),
        source_prefix: match VirtualPath::parse("D:/Samples") {
            Ok(p) => p,
            Err(_) => return,
        },
        target_prefix: match VirtualPath::parse("/Volumes/Audio/Samples") {
            Ok(p) => p,
            Err(_) => return,
        },
        priority: 10,
        case_insensitive: true,
    };
    let r2 = PathRemapRule {
        rule_id: "rule_drums_specific".to_string(),
        source_prefix: match VirtualPath::parse("D:/Samples/Drums") {
            Ok(p) => p,
            Err(_) => return,
        },
        target_prefix: match VirtualPath::parse("/Volumes/FastSSD/DrumKits") {
            Ok(p) => p,
            Err(_) => return,
        },
        priority: 20,
        case_insensitive: true,
    };

    let remapper = CrossPlatformPathRemapper::new(vec![r1, r2]);
    assert!(remapper.is_ok());
    let Ok(remapper) = remapper else {
        return;
    };

    let assets = vec![
        make_asset(
            "a1",
            "d:\\samples\\drums\\Kick_01.wav",
            AssetCategory::AudioClip,
            ReferenceOrigin::SharedLibrary,
            true,
            false,
            false,
            make_meta(1024, 0x11, Some(500), Some(48_000), Some(2)),
        ),
        make_asset(
            "a2",
            "D:/Samples/Strings/Violin.wav",
            AssetCategory::SampleLibrary,
            ReferenceOrigin::SharedLibrary,
            true,
            false,
            false,
            make_meta(2048, 0x22, Some(1500), Some(48_000), Some(2)),
        ),
        make_asset(
            "a3",
            "audio/local_vocal.wav",
            AssetCategory::AudioClip,
            ReferenceOrigin::ProjectInternal,
            true,
            false,
            false,
            make_meta(4096, 0x33, Some(2500), Some(48_000), Some(1)),
        ),
    ];

    let mapped = remapper.remap_project_assets(&assets);
    assert!(mapped.is_ok());
    let Ok((updated, diff)) = mapped else {
        return;
    };
    assert_eq!(diff.remapped_count, 2);
    assert_eq!(diff.unchanged_count, 1);
    assert_eq!(
        updated[0].stored_path.to_portable_string(),
        "/Volumes/FastSSD/DrumKits/Kick_01.wav"
    );
    assert_eq!(
        updated[1].stored_path.to_portable_string(),
        "/Volumes/Audio/Samples/Strings/Violin.wav"
    );
    assert_eq!(
        updated[2].stored_path.to_portable_string(),
        "audio/local_vocal.wav"
    );
}

#[test]
fn pack_plan_dedup_collision_rename_and_relative_rewrite() {
    let project_root = match VirtualPath::parse("/Studio/Projects/Track01") {
        Ok(p) => p,
        Err(_) => return,
    };
    let config =
        match BundlePackConfig::portable_archive_preset(project_root.clone(), "Track01_Bundle") {
            Ok(c) => c,
            Err(_) => return,
        };

    let shared_hash = fnv1a_64_str("identical-kick-pcm");
    let other_hash = fnv1a_64_str("different-kick-pcm");

    let assets = vec![
        make_asset(
            "asset_01",
            "takes/Kick.wav",
            AssetCategory::AudioClip,
            ReferenceOrigin::ProjectInternal,
            true,
            false,
            false,
            make_meta(5000, shared_hash, Some(400), Some(48_000), Some(2)),
        ),
        make_asset(
            "asset_02",
            "/Library/Drums/Kick_Copy.wav",
            AssetCategory::AudioClip,
            ReferenceOrigin::SharedLibrary,
            true,
            false,
            false,
            make_meta(5000, shared_hash, Some(400), Some(48_000), Some(2)),
        ),
        make_asset(
            "asset_03",
            "/External/Alt/Kick.wav",
            AssetCategory::AudioClip,
            ReferenceOrigin::ExternalLocal,
            true,
            false,
            false,
            make_meta(6000, other_hash, Some(420), Some(48_000), Some(2)),
        ),
    ];

    let available = vec![
        make_source(
            "/Studio/Projects/Track01/takes/Kick.wav",
            make_meta(5000, shared_hash, Some(400), Some(48_000), Some(2)),
            true,
            true,
        ),
        make_source(
            "/Library/Drums/Kick_Copy.wav",
            make_meta(5000, shared_hash, Some(400), Some(48_000), Some(2)),
            true,
            true,
        ),
        make_source(
            "/External/Alt/Kick.wav",
            make_meta(6000, other_hash, Some(420), Some(48_000), Some(2)),
            true,
            true,
        ),
    ];

    let bundle_id = match BundleId::new("bundle_w160_01") {
        Ok(v) => v,
        Err(_) => return,
    };
    let project_id = match ProjectId::new("proj_track01") {
        Ok(v) => v,
        Err(_) => return,
    };

    let plan = build_bundle_pack_plan(bundle_id, project_id, &assets, &available, &config);
    assert!(plan.is_ok());
    let Ok(plan) = plan else {
        return;
    };

    assert_eq!(plan.archive_blobs.len(), 2);
    assert_eq!(plan.total_source_bytes, 16_000);
    assert_eq!(plan.total_archived_bytes, 11_000);
    assert_eq!(plan.dedup_saved_bytes, 5_000);
    assert_eq!(plan.collision_rename_count, 1);

    let dedup_entry = &plan.entries[1];
    assert!(matches!(
        dedup_entry.disposition,
        PackEntryDisposition::DeduplicatedAlias { .. }
    ));
    let renamed_entry = &plan.entries[2];
    assert!(renamed_entry.collision_renamed);
    assert!(renamed_entry.remapped_relative_path.is_some());

    let rewritten = apply_pack_plan_to_project(&assets, &plan);
    for item in &rewritten {
        assert!(!item.stored_path.is_absolute());
        assert_eq!(item.origin, ReferenceOrigin::ProjectInternal);
    }

    let summary = format_pack_audit_summary_zh(&plan);
    assert!(summary.contains("去重节省 5000 字节"));
    assert!(summary.contains("冲突重命名 1 次"));
}

#[test]
fn pack_plan_scope_budget_and_missing_fail_fast() {
    let project_root = match VirtualPath::parse("/Studio/SongB") {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut config = match BundlePackConfig::studio_handoff_preset(project_root, "SongB_Handoff") {
        Ok(c) => c,
        Err(_) => return,
    };
    config.max_total_bytes = Some(8_000);
    config.max_single_asset_bytes = None;
    config.include_frozen_renders = false;

    let assets = vec![
        make_asset(
            "used_ok",
            "audio/vox.wav",
            AssetCategory::AudioClip,
            ReferenceOrigin::ProjectInternal,
            true,
            false,
            false,
            make_meta(5_000, 0xaa, Some(1000), Some(48_000), Some(1)),
        ),
        make_asset(
            "unused_pool",
            "audio/unused.wav",
            AssetCategory::AudioClip,
            ReferenceOrigin::ProjectInternal,
            false,
            false,
            false,
            make_meta(9_000, 0xbb, Some(2000), Some(48_000), Some(2)),
        ),
        make_asset(
            "frozen_skip",
            "freeze/synth_freeze.wav",
            AssetCategory::AudioClip,
            ReferenceOrigin::ProjectInternal,
            true,
            true,
            false,
            make_meta(7_000, 0xcc, Some(3000), Some(48_000), Some(2)),
        ),
        make_asset(
            "missing_ir",
            "/External/Hall.ir",
            AssetCategory::ImpulseResponse,
            ReferenceOrigin::ExternalLocal,
            true,
            false,
            false,
            make_meta(1_200, 0xdd, Some(2500), Some(48_000), Some(2)),
        ),
    ];

    let available = vec![make_source(
        "/Studio/SongB/audio/vox.wav",
        make_meta(5_000, 0xaa, Some(1000), Some(48_000), Some(1)),
        true,
        true,
    )];

    let bundle_id = match BundleId::new("b_handoff") {
        Ok(v) => v,
        Err(_) => return,
    };
    let project_id = match ProjectId::new("p_songb") {
        Ok(v) => v,
        Err(_) => return,
    };

    let plan = build_bundle_pack_plan(
        bundle_id.clone(),
        project_id.clone(),
        &assets,
        &available,
        &config,
    );
    assert!(plan.is_ok());
    let Ok(plan) = plan else {
        return;
    };
    assert_eq!(plan.skipped_assets.len(), 2);
    assert_eq!(plan.missing_assets.len(), 1);
    assert_eq!(plan.total_archived_bytes, 5_000);

    config.missing_policy = MissingAssetPackPolicy::FailFast;
    let strict_err = build_bundle_pack_plan(
        bundle_id.clone(),
        project_id.clone(),
        &assets,
        &available,
        &config,
    );
    assert!(matches!(
        strict_err,
        Err(BundlePackError::MissingRequiredAsset { .. })
    ));

    config.missing_policy = MissingAssetPackPolicy::SkipMissing;
    config.max_total_bytes = Some(4_000);
    let budget_err = build_bundle_pack_plan(bundle_id, project_id, &assets, &available, &config);
    assert!(matches!(
        budget_err,
        Err(BundlePackError::BundleBudgetExceeded { .. })
    ));
}

#[test]
fn missing_asset_repair_auto_relink_ambiguity_and_manual_apply() {
    let hash_exact = fnv1a_64_str("snare-exact-data");
    let missing = vec![
        MissingAssetRecord {
            asset_id: match AssetId::new("m_exact") {
                Ok(v) => v,
                Err(_) => return,
            },
            recorded_path: match VirtualPath::parse("D:/OldDrive/Drums/Snare_Top.wav") {
                Ok(p) => p,
                Err(_) => return,
            },
            category: AssetCategory::AudioClip,
            recorded_size: 4096,
            recorded_hash_fnv1a: hash_exact,
            recorded_duration_ms: Some(320),
            recorded_sample_rate_hz: Some(48_000),
            recorded_channel_count: Some(1),
            reason: MissingReason::VolumeOffline,
        },
        MissingAssetRecord {
            asset_id: match AssetId::new("m_ambiguous") {
                Ok(v) => v,
                Err(_) => return,
            },
            recorded_path: match VirtualPath::parse("D:/OldDrive/Pad/Warm_Pad.wav") {
                Ok(p) => p,
                Err(_) => return,
            },
            category: AssetCategory::AudioClip,
            recorded_size: 8192,
            recorded_hash_fnv1a: 0,
            recorded_duration_ms: Some(4000),
            recorded_sample_rate_hz: Some(48_000),
            recorded_channel_count: Some(2),
            reason: MissingReason::FileNotFound,
        },
        MissingAssetRecord {
            asset_id: match AssetId::new("m_lost") {
                Ok(v) => v,
                Err(_) => return,
            },
            recorded_path: match VirtualPath::parse("D:/OldDrive/Lost/NoMatch.wav") {
                Ok(p) => p,
                Err(_) => return,
            },
            category: AssetCategory::AudioClip,
            recorded_size: 9999,
            recorded_hash_fnv1a: 0xdead_beef,
            recorded_duration_ms: Some(900),
            recorded_sample_rate_hz: Some(44_100),
            recorded_channel_count: Some(2),
            reason: MissingReason::FileNotFound,
        },
    ];

    let roots = vec![
        SearchRootSpec {
            root_path: match VirtualPath::parse("/Volumes/StudioSSD") {
                Ok(p) => p,
                Err(_) => return,
            },
            priority: 1,
            case_insensitive: true,
            max_depth: 5,
            label: "工作室固态盘".to_string(),
        },
        SearchRootSpec {
            root_path: match VirtualPath::parse("/Volumes/ArchiveHDD") {
                Ok(p) => p,
                Err(_) => return,
            },
            priority: 2,
            case_insensitive: true,
            max_depth: 5,
            label: "冷备归档盘".to_string(),
        },
    ];

    let indexed = vec![
        make_source(
            "/Volumes/StudioSSD/Kits/Snare_Top_Renamed.wav",
            make_meta(4096, hash_exact, Some(320), Some(48_000), Some(1)),
            true,
            true,
        ),
        make_source(
            "/Volumes/StudioSSD/BankA/Warm_Pad.wav",
            make_meta(8192, 0x101, Some(4000), Some(48_000), Some(2)),
            true,
            true,
        ),
        make_source(
            "/Volumes/StudioSSD/BankB/Warm_Pad.wav",
            make_meta(8192, 0x202, Some(4000), Some(48_000), Some(2)),
            true,
            true,
        ),
    ];

    let policy = RepairPolicy::balanced_studio_preset();
    let repair_plan = discover_missing_asset_repairs(&missing, &roots, &indexed, &policy);
    assert!(repair_plan.is_ok());
    let Ok(repair_plan) = repair_plan else {
        return;
    };

    assert_eq!(repair_plan.auto_relinked_count, 1);
    assert_eq!(repair_plan.manual_review_count, 1);
    assert_eq!(repair_plan.still_missing_count, 1);

    let project_assets = vec![
        make_asset(
            "m_exact",
            "D:/OldDrive/Drums/Snare_Top.wav",
            AssetCategory::AudioClip,
            ReferenceOrigin::ExternalLocal,
            true,
            false,
            false,
            make_meta(4096, hash_exact, Some(320), Some(48_000), Some(1)),
        ),
        make_asset(
            "m_ambiguous",
            "D:/OldDrive/Pad/Warm_Pad.wav",
            AssetCategory::AudioClip,
            ReferenceOrigin::ExternalLocal,
            true,
            false,
            false,
            make_meta(8192, 0, Some(4000), Some(48_000), Some(2)),
        ),
        make_asset(
            "m_lost",
            "D:/OldDrive/Lost/NoMatch.wav",
            AssetCategory::AudioClip,
            ReferenceOrigin::ExternalLocal,
            true,
            false,
            false,
            make_meta(9999, 0xdead_beef, Some(900), Some(44_100), Some(2)),
        ),
    ];

    let mut manual_choices = BTreeMap::new();
    let amb_id = match AssetId::new("m_ambiguous") {
        Ok(v) => v,
        Err(_) => return,
    };
    let lost_id = match AssetId::new("m_lost") {
        Ok(v) => v,
        Err(_) => return,
    };
    let chosen_pad = match VirtualPath::parse("/Volumes/StudioSSD/BankB/Warm_Pad.wav") {
        Ok(p) => p,
        Err(_) => return,
    };
    manual_choices.insert(amb_id, ManualRepairChoice::RelinkTo(chosen_pad));
    manual_choices.insert(lost_id, ManualRepairChoice::ReplaceWithSilencePlaceholder);

    let applied = apply_repair_plan(&project_assets, &repair_plan, &manual_choices);
    assert!(applied.is_ok());
    let Ok((repaired_assets, report)) = applied else {
        return;
    };

    assert_eq!(repaired_assets.len(), 3);
    assert_eq!(report.auto_relinked_count, 1);
    assert_eq!(report.manual_relinked_count, 1);
    assert_eq!(report.placeholder_replaced_count, 1);
    assert_eq!(report.remaining_missing_count, 0);
    assert_eq!(
        repaired_assets[0].stored_path.to_portable_string(),
        "/Volumes/StudioSSD/Kits/Snare_Top_Renamed.wav"
    );
    assert_eq!(
        repaired_assets[1].stored_path.to_portable_string(),
        "/Volumes/StudioSSD/BankB/Warm_Pad.wav"
    );
    assert_eq!(
        repaired_assets[2].stored_path.to_portable_string(),
        "placeholders/m_lost.silent.wav"
    );

    let summary = format_repair_summary_zh(&report);
    assert!(summary.contains("自动重链 1 项"));
    assert!(summary.contains("人工重链 1 项"));
    assert!(summary.contains("静音占位 1 项"));
}

#[test]
fn manifest_roundtrip_tamper_detection_and_blob_integrity_audit() {
    let project_root = match VirtualPath::parse("/Studio/SongC") {
        Ok(p) => p,
        Err(_) => return,
    };
    let config = match BundlePackConfig::portable_archive_preset(project_root, "SongC_Pack") {
        Ok(c) => c,
        Err(_) => return,
    };
    let h1 = fnv1a_64_str("bass-line-pcm");
    let assets = vec![make_asset(
        "bass_01",
        "audio/bass.wav",
        AssetCategory::AudioClip,
        ReferenceOrigin::ProjectInternal,
        true,
        false,
        false,
        make_meta(3200, h1, Some(1200), Some(48_000), Some(1)),
    )];
    let available = vec![make_source(
        "/Studio/SongC/audio/bass.wav",
        make_meta(3200, h1, Some(1200), Some(48_000), Some(1)),
        true,
        true,
    )];

    let plan = match build_bundle_pack_plan(
        match BundleId::new("b_songc") {
            Ok(v) => v,
            Err(_) => return,
        },
        match ProjectId::new("p_songc") {
            Ok(v) => v,
            Err(_) => return,
        },
        &assets,
        &available,
        &config,
    ) {
        Ok(p) => p,
        Err(_) => return,
    };

    let encoded = encode_bundle_manifest(&plan);
    assert!(encoded.contains("REDACTED"));
    let decoded = decode_bundle_manifest(&encoded);
    assert!(decoded.is_ok());
    let Ok(decoded) = decoded else {
        return;
    };
    assert_eq!(decoded.bundle_id.as_str(), "b_songc");
    assert_eq!(decoded.entries.len(), 1);
    assert_eq!(
        decoded.recorded_checksum_fnv1a,
        plan.manifest_checksum_fnv1a
    );

    let tampered = encoded.replace("3200", "3201");
    let tamper_err = decode_bundle_manifest(&tampered);
    assert!(matches!(
        tamper_err,
        Err(BundlePackError::ManifestChecksumMismatch { .. })
    ));

    let mut present_blobs = BTreeMap::new();
    present_blobs.insert(
        "audio/bass.wav".to_string(),
        make_meta(3200, h1, Some(1200), Some(48_000), Some(1)),
    );
    let healthy = verify_bundle_integrity(&decoded, &present_blobs);
    assert_eq!(healthy.status, IntegrityStatus::Healthy);
    assert_eq!(healthy.verified_entry_count, 1);
    assert!(healthy.issues.is_empty());

    present_blobs.insert(
        "audio/orphan.wav".to_string(),
        make_meta(100, 0x55, None, None, None),
    );
    let extra = verify_bundle_integrity(&decoded, &present_blobs);
    assert_eq!(extra.status, IntegrityStatus::HasExtraFiles);
    assert_eq!(extra.issues.len(), 1);

    present_blobs.insert(
        "audio/bass.wav".to_string(),
        make_meta(3200, h1 ^ 1, Some(1200), Some(48_000), Some(1)),
    );
    let corrupted = verify_bundle_integrity(&decoded, &present_blobs);
    assert_eq!(corrupted.status, IntegrityStatus::Corrupted);
    assert!(
        corrupted
            .issues
            .iter()
            .any(|issue| matches!(issue, IntegrityIssue::BlobHashMismatch { .. }))
    );
}

#[test]
fn error_messages_are_simplified_chinese_and_validation_guards_hold() {
    let empty_id = AssetId::new("   ");
    assert!(matches!(
        empty_id,
        Err(BundlePackError::EmptyIdentifier { .. })
    ));
    if let Err(err) = empty_id {
        assert!(err.to_string().contains("不能为空白"));
    }

    let bad_id = BundleId::new("bad|id");
    assert!(matches!(
        bad_id,
        Err(BundlePackError::InvalidIdentifierCharacter { .. })
    ));
    if let Err(err) = bad_id {
        assert!(err.to_string().contains("非法控制字符或分隔符"));
    }

    let mut bad_policy = RepairPolicy::strict_hash_preset();
    bad_policy.min_auto_relink_score = 1200;
    let err = bad_policy.validate();
    assert!(matches!(
        err,
        Err(BundlePackError::InvalidPolicyParameter { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("不能超过 1000"));
    }

    assert_eq!(AssetCategory::AudioClip.label_zh(), "音频片段");
    assert_eq!(MissingReason::VolumeOffline.label_zh(), "存储卷离线");
    assert_eq!(
        AssetCategory::infer_from_extension("flac"),
        AssetCategory::AudioClip
    );
    assert_eq!(
        AssetCategory::infer_from_extension("musicxml"),
        AssetCategory::ScoreSheet
    );
}
