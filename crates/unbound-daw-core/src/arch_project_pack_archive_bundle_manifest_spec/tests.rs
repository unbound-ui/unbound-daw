use super::{
    ActualFileSnapshot, ArchiveBundleMode, ArchiveContainerFormat, AssetLicensePolicy,
    AssetLocationOrigin, AudioFormatHint, BundleLayoutPolicy, BundleManifestError,
    BundleManifestPlanner, CollectionAction, CollisionResolution, ContentDigest, DigestAlgorithm,
    ExternalMediaRecord, ManifestSchemaVersion, MediaAssetKind, MediaCollectionPolicy,
    NonRedistributableHandling, ProjectArchiveMetadata, ProjectFileEntry, declared_physical_files,
    diff_bundle_manifests, fnv1a_64_hex, normalize_and_validate_relative_path, parse_manifest,
    serialize_manifest, verify_bundle_integrity,
};
use std::collections::{BTreeMap, BTreeSet};

fn sample_metadata() -> ProjectArchiveMetadata {
    let mut tags = BTreeMap::new();
    tags.insert("client".to_string(), "studio_alpha".to_string());
    tags.insert("stage".to_string(), "mix_final".to_string());
    ProjectArchiveMetadata {
        project_id: "proj-w259-001".to_string(),
        project_name: "交响混音母带工程".to_string(),
        author: "音频工程师甲".to_string(),
        sample_rate_hz: 48_000,
        bit_depth: 24,
        tempo_millibpm: 120_000,
        created_utc_ms: 1_735_689_600_000,
        min_daw_version: "1.4.0".to_string(),
        custom_tags: tags,
    }
}

fn make_digest(asset_id: &str, seed: &[u8]) -> Result<ContentDigest, String> {
    ContentDigest::new(asset_id, DigestAlgorithm::Fnv1a64, &fnv1a_64_hex(seed))
        .map_err(|e| e.to_string())
}

fn make_primary_project_file(seed: &[u8], size_bytes: u64) -> Result<ProjectFileEntry, String> {
    Ok(ProjectFileEntry {
        relative_path: "project/main.udaw".to_string(),
        is_primary_project: true,
        size_bytes,
        digest: make_digest("main.udaw", seed)?,
    })
}

fn make_media(
    asset_id: &str,
    source_path: &str,
    kind: MediaAssetKind,
    origin: AssetLocationOrigin,
    size_bytes: u64,
    seed: &[u8],
    active: bool,
    license: AssetLicensePolicy,
) -> Result<ExternalMediaRecord, String> {
    let mut owners = BTreeSet::new();
    if active {
        owners.insert(format!("track_{asset_id}"));
    }
    Ok(ExternalMediaRecord {
        asset_id: asset_id.to_string(),
        logical_name: format!("素材_{asset_id}"),
        source_path: source_path.to_string(),
        relative_hint: None,
        kind,
        origin,
        size_bytes,
        digest: make_digest(asset_id, seed)?,
        audio_hint: Some(AudioFormatHint {
            sample_rate_hz: 48_000,
            bit_depth: 24,
            channels: 2,
            duration_frames: 48_000 * 12,
        }),
        referenced_by_active_timeline: active,
        referencing_owners: owners,
        license,
        is_symlink: false,
    })
}

#[test]
fn test_full_self_contained_collection_and_deduplication() -> Result<(), String> {
    let policy = MediaCollectionPolicy::self_contained_default();
    let mut planner =
        BundleManifestPlanner::new(sample_metadata(), policy).map_err(|e| e.to_string())?;
    planner
        .add_project_file(make_primary_project_file(b"project-v1", 65_536)?)
        .map_err(|e| e.to_string())?;
    planner
        .add_media_record(make_media(
            "a1",
            "/mnt/samples/drum_loop.wav",
            MediaAssetKind::AudioClip,
            AssetLocationOrigin::ExternalAbsolute,
            2_000_000,
            b"same-audio-payload",
            true,
            AssetLicensePolicy::Redistributable,
        )?)
        .map_err(|e| e.to_string())?;
    planner
        .add_media_record(make_media(
            "a2",
            "/Volumes/Backup/drum_loop_copy.wav",
            MediaAssetKind::AudioClip,
            AssetLocationOrigin::SharedLibrary,
            2_000_000,
            b"same-audio-payload",
            true,
            AssetLicensePolicy::AttributionRequired,
        )?)
        .map_err(|e| e.to_string())?;
    planner
        .add_media_record(make_media(
            "cache1",
            "cache/drum_loop.peak",
            MediaAssetKind::PeakCache,
            AssetLocationOrigin::ProjectLocal,
            4096,
            b"peak-cache-bytes",
            true,
            AssetLicensePolicy::Redistributable,
        )?)
        .map_err(|e| e.to_string())?;

    let plan = planner.build_plan().map_err(|e| e.to_string())?;
    assert_eq!(plan.copy_operations.len(), 1);
    assert_eq!(plan.manifest.summary.collected_unique_media_count, 1);
    assert_eq!(plan.manifest.summary.deduplicated_alias_count, 1);
    assert_eq!(plan.manifest.summary.skipped_cache_count, 1);
    assert_eq!(plan.manifest.summary.deduplicated_saved_bytes, 2_000_000);
    assert_eq!(plan.manifest.summary.physical_media_bytes, 2_000_000);
    assert_eq!(plan.manifest.summary.total_archive_bytes, 2_065_536);

    let a2_entry = plan
        .manifest
        .media_entries
        .get("a2")
        .ok_or_else(|| "缺少去重条目 a2".to_string())?;
    assert_eq!(a2_entry.action, CollectionAction::DeduplicatedAlias);
    assert_eq!(a2_entry.deduplicated_from_asset_id.as_deref(), Some("a1"));
    assert_eq!(
        plan.manifest
            .path_rewrites
            .get("/Volumes/Backup/drum_loop_copy.wav")
            .map(String::as_str),
        Some("media/audio/drum_loop.wav")
    );
    Ok(())
}

#[test]
fn test_minimal_active_pruning_and_license_handling() -> Result<(), String> {
    let mut policy = MediaCollectionPolicy::self_contained_default();
    policy.mode = ArchiveBundleMode::MinimalActiveOnly;
    policy.prune_unused_media = true;
    policy.non_redistributable_handling = NonRedistributableHandling::KeepExternalReference;

    let mut planner =
        BundleManifestPlanner::new(sample_metadata(), policy).map_err(|e| e.to_string())?;
    planner
        .add_project_file(make_primary_project_file(b"proj-min", 1024)?)
        .map_err(|e| e.to_string())?;
    planner
        .add_media_record(make_media(
            "unused_clip",
            "/ext/unused_take.wav",
            MediaAssetKind::AudioClip,
            AssetLocationOrigin::ExternalAbsolute,
            500_000,
            b"unused-payload",
            false,
            AssetLicensePolicy::Redistributable,
        )?)
        .map_err(|e| e.to_string())?;
    planner
        .add_media_record(make_media(
            "drm_sample",
            "/lib/commercial_violin.wav",
            MediaAssetKind::SamplerInstrument,
            AssetLocationOrigin::SharedLibrary,
            800_000,
            b"drm-payload",
            true,
            AssetLicensePolicy::NonRedistributable,
        )?)
        .map_err(|e| e.to_string())?;

    let plan = planner.build_plan().map_err(|e| e.to_string())?;
    assert_eq!(plan.manifest.summary.pruned_unused_count, 1);
    assert_eq!(plan.manifest.summary.kept_external_count, 1);
    assert!(plan.pruned_asset_ids.contains("unused_clip"));
    assert!(plan.external_reference_asset_ids.contains("drm_sample"));
    assert_eq!(plan.copy_operations.len(), 0);

    let mut strict_policy = MediaCollectionPolicy::self_contained_default();
    strict_policy.non_redistributable_handling = NonRedistributableHandling::FailBundle;
    let mut strict_planner =
        BundleManifestPlanner::new(sample_metadata(), strict_policy).map_err(|e| e.to_string())?;
    strict_planner
        .add_project_file(make_primary_project_file(b"proj-strict", 1024)?)
        .map_err(|e| e.to_string())?;
    strict_planner
        .add_media_record(make_media(
            "drm_sample",
            "/lib/commercial_violin.wav",
            MediaAssetKind::SamplerInstrument,
            AssetLocationOrigin::SharedLibrary,
            800_000,
            b"drm-payload",
            true,
            AssetLicensePolicy::NonRedistributable,
        )?)
        .map_err(|e| e.to_string())?;

    let err = match strict_planner.build_plan() {
        Ok(_) => return Err("预期不可再分发素材触发阻断错误".to_string()),
        Err(e) => e,
    };
    assert!(matches!(
        err,
        BundleManifestError::LicenseRedistributionBlocked { .. }
    ));
    assert!(err.to_string().contains("不可再分发许可"));
    Ok(())
}

#[test]
fn test_collision_resolution_and_case_insensitive_protection() -> Result<(), String> {
    let mut hash_policy = MediaCollectionPolicy::self_contained_default();
    hash_policy.layout = BundleLayoutPolicy::FlatMediaDir;
    hash_policy.collision_resolution = CollisionResolution::AppendShortHash;

    let mut planner =
        BundleManifestPlanner::new(sample_metadata(), hash_policy).map_err(|e| e.to_string())?;
    planner
        .add_project_file(make_primary_project_file(b"proj-col", 2048)?)
        .map_err(|e| e.to_string())?;
    planner
        .add_media_record(make_media(
            "m1",
            "/dir_a/Kick.wav",
            MediaAssetKind::AudioClip,
            AssetLocationOrigin::ExternalAbsolute,
            10_000,
            b"kick-one",
            true,
            AssetLicensePolicy::Redistributable,
        )?)
        .map_err(|e| e.to_string())?;
    planner
        .add_media_record(make_media(
            "m2",
            "/dir_b/kick.wav",
            MediaAssetKind::AudioClip,
            AssetLocationOrigin::ExternalAbsolute,
            12_000,
            b"kick-two",
            true,
            AssetLicensePolicy::Redistributable,
        )?)
        .map_err(|e| e.to_string())?;

    let plan = planner.build_plan().map_err(|e| e.to_string())?;
    let p1 = plan
        .manifest
        .path_rewrites
        .get("/dir_a/Kick.wav")
        .ok_or_else(|| "缺少 m1 重写路径".to_string())?;
    let p2 = plan
        .manifest
        .path_rewrites
        .get("/dir_b/kick.wav")
        .ok_or_else(|| "缺少 m2 重写路径".to_string())?;
    assert_eq!(p1, "media/Kick.wav");
    assert_ne!(p1.to_ascii_lowercase(), p2.to_ascii_lowercase());
    assert!(p2.starts_with("media/kick_"));
    assert!(p2.ends_with(".wav"));

    let mut reject_policy = MediaCollectionPolicy::self_contained_default();
    reject_policy.layout = BundleLayoutPolicy::FlatMediaDir;
    reject_policy.collision_resolution = CollisionResolution::RejectCollision;
    let mut reject_planner =
        BundleManifestPlanner::new(sample_metadata(), reject_policy).map_err(|e| e.to_string())?;
    reject_planner
        .add_project_file(make_primary_project_file(b"proj-rej", 2048)?)
        .map_err(|e| e.to_string())?;
    reject_planner
        .add_media_record(make_media(
            "m1",
            "/dir_a/Kick.wav",
            MediaAssetKind::AudioClip,
            AssetLocationOrigin::ExternalAbsolute,
            10_000,
            b"kick-one",
            true,
            AssetLicensePolicy::Redistributable,
        )?)
        .map_err(|e| e.to_string())?;
    reject_planner
        .add_media_record(make_media(
            "m2",
            "/dir_b/kick.wav",
            MediaAssetKind::AudioClip,
            AssetLocationOrigin::ExternalAbsolute,
            12_000,
            b"kick-two",
            true,
            AssetLicensePolicy::Redistributable,
        )?)
        .map_err(|e| e.to_string())?;

    let reject_err = match reject_planner.build_plan() {
        Ok(_) => return Err("预期大小写路径冲突应被拒绝".to_string()),
        Err(e) => e,
    };
    assert!(matches!(
        reject_err,
        BundleManifestError::CaseInsensitivePathCollision { .. }
    ));
    Ok(())
}

#[test]
fn test_path_validation_security_rules() -> Result<(), String> {
    assert_eq!(
        normalize_and_validate_relative_path("media\\audio\\./vox.wav")
            .map_err(|e| e.to_string())?,
        "media/audio/vox.wav"
    );

    let bad_paths = [
        "",
        "/etc/passwd",
        "C:/Windows/system.ini",
        "media/../../secret.wav",
        "media/CON.wav",
        "media/bad:name.wav",
        "media/trailing_dot.",
    ];
    for bad in bad_paths {
        let res = normalize_and_validate_relative_path(bad);
        assert!(res.is_err(), "非法路径应当被拦截：{bad}");
    }
    Ok(())
}

#[test]
fn test_manifest_round_trip_serialization_and_tamper_detection() -> Result<(), String> {
    let mut policy = MediaCollectionPolicy::self_contained_default();
    policy.container = ArchiveContainerFormat::TarZstd;
    policy.split_volume_bytes = Some(2 * 1024 * 1024);

    let mut planner =
        BundleManifestPlanner::new(sample_metadata(), policy).map_err(|e| e.to_string())?;
    planner
        .add_project_file(make_primary_project_file(b"proj-ser", 100_000)?)
        .map_err(|e| e.to_string())?;
    planner
        .add_media_record(make_media(
            "ir1",
            "/ir/hall_large.wav",
            MediaAssetKind::ImpulseResponse,
            AssetLocationOrigin::ExternalAbsolute,
            3_000_000,
            b"hall-ir-data",
            true,
            AssetLicensePolicy::Redistributable,
        )?)
        .map_err(|e| e.to_string())?;

    let plan = planner.build_plan().map_err(|e| e.to_string())?;
    assert_eq!(plan.manifest.summary.estimated_volume_count, 2);

    let text = serialize_manifest(&plan.manifest);
    let parsed = parse_manifest(&text).map_err(|e| e.to_string())?;
    assert_eq!(parsed, plan.manifest);

    let tampered = text.replace("交响混音母带工程", "被篡改工程名");
    let tamper_err = match parse_manifest(&tampered) {
        Ok(_) => return Err("预期篡改后的清单摘要校验失败".to_string()),
        Err(e) => e,
    };
    assert!(matches!(
        tamper_err,
        BundleManifestError::IntegrityCheckFailed { .. }
    ));
    Ok(())
}

#[test]
fn test_bundle_integrity_verification_detects_missing_extra_and_corrupted() -> Result<(), String> {
    let policy = MediaCollectionPolicy::self_contained_default();
    let mut planner =
        BundleManifestPlanner::new(sample_metadata(), policy).map_err(|e| e.to_string())?;
    planner
        .add_project_file(make_primary_project_file(b"proj-int", 4096)?)
        .map_err(|e| e.to_string())?;
    planner
        .add_media_record(make_media(
            "bass",
            "/audio/bass.wav",
            MediaAssetKind::AudioClip,
            AssetLocationOrigin::ExternalAbsolute,
            8192,
            b"bass-v1",
            true,
            AssetLicensePolicy::Redistributable,
        )?)
        .map_err(|e| e.to_string())?;

    let plan = planner.build_plan().map_err(|e| e.to_string())?;
    let mut actual = declared_physical_files(&plan.manifest);
    let clean_report = verify_bundle_integrity(&plan.manifest, &actual);
    assert!(clean_report.is_valid);
    assert!(clean_report.diagnostics.is_empty());

    actual.remove("media/audio/bass.wav");
    actual.insert(
        "media/audio/rogue.wav".to_string(),
        ActualFileSnapshot {
            size_bytes: 512,
            digest: make_digest("rogue", b"rogue")?,
        },
    );
    if let Some(pf) = actual.get_mut("project/main.udaw") {
        pf.size_bytes = 9999;
        pf.digest = make_digest("main.udaw", b"corrupted")?;
    }

    let bad_report = verify_bundle_integrity(&plan.manifest, &actual);
    assert!(!bad_report.is_valid);
    assert!(bad_report.missing_paths.contains("media/audio/bass.wav"));
    assert!(bad_report.extra_paths.contains("media/audio/rogue.wav"));
    assert!(bad_report.size_mismatches.contains_key("project/main.udaw"));
    assert!(
        bad_report
            .digest_mismatches
            .contains_key("project/main.udaw")
    );
    Ok(())
}

#[test]
fn test_incremental_manifest_diff_and_budget_limits() -> Result<(), String> {
    let policy_base = MediaCollectionPolicy::self_contained_default();
    let mut planner_base =
        BundleManifestPlanner::new(sample_metadata(), policy_base).map_err(|e| e.to_string())?;
    planner_base
        .add_project_file(make_primary_project_file(b"proj-v1", 2048)?)
        .map_err(|e| e.to_string())?;
    planner_base
        .add_media_record(make_media(
            "m_keep",
            "/s/keep.wav",
            MediaAssetKind::AudioClip,
            AssetLocationOrigin::ExternalAbsolute,
            10_000,
            b"keep-bytes",
            true,
            AssetLicensePolicy::Redistributable,
        )?)
        .map_err(|e| e.to_string())?;
    planner_base
        .add_media_record(make_media(
            "m_remove",
            "/s/old.wav",
            MediaAssetKind::AudioClip,
            AssetLocationOrigin::ExternalAbsolute,
            5_000,
            b"old-bytes",
            true,
            AssetLicensePolicy::Redistributable,
        )?)
        .map_err(|e| e.to_string())?;
    let base_plan = planner_base.build_plan().map_err(|e| e.to_string())?;

    let policy_next = MediaCollectionPolicy::self_contained_default();
    let mut planner_next =
        BundleManifestPlanner::new(sample_metadata(), policy_next).map_err(|e| e.to_string())?;
    planner_next
        .add_project_file(make_primary_project_file(b"proj-v2", 3072)?)
        .map_err(|e| e.to_string())?;
    planner_next
        .add_media_record(make_media(
            "m_keep",
            "/s/keep.wav",
            MediaAssetKind::AudioClip,
            AssetLocationOrigin::ExternalAbsolute,
            10_000,
            b"keep-bytes",
            true,
            AssetLicensePolicy::Redistributable,
        )?)
        .map_err(|e| e.to_string())?;
    planner_next
        .add_media_record(make_media(
            "m_added",
            "/s/new_lead.wav",
            MediaAssetKind::AudioClip,
            AssetLocationOrigin::ExternalAbsolute,
            15_000,
            b"new-lead-bytes",
            true,
            AssetLicensePolicy::Redistributable,
        )?)
        .map_err(|e| e.to_string())?;
    let next_plan = planner_next.build_plan().map_err(|e| e.to_string())?;

    let diff = diff_bundle_manifests(&base_plan.manifest, &next_plan.manifest);
    assert!(diff.unchanged_paths.contains("media/audio/keep.wav"));
    assert!(diff.removed_paths.contains("media/audio/old.wav"));
    assert!(diff.added_paths.contains("media/audio/new_lead.wav"));
    assert!(diff.modified_paths.contains("project/main.udaw"));
    assert_eq!(diff.delta_transfer_bytes, 3072 + 15_000);

    let mut tight_policy = MediaCollectionPolicy::self_contained_default();
    tight_policy.max_total_bundle_bytes = Some(10_000);
    let mut tight_planner =
        BundleManifestPlanner::new(sample_metadata(), tight_policy).map_err(|e| e.to_string())?;
    tight_planner
        .add_project_file(make_primary_project_file(b"proj-tight", 4_000)?)
        .map_err(|e| e.to_string())?;
    tight_planner
        .add_media_record(make_media(
            "big",
            "/s/big.wav",
            MediaAssetKind::AudioClip,
            AssetLocationOrigin::ExternalAbsolute,
            8_000,
            b"big-bytes",
            true,
            AssetLicensePolicy::Redistributable,
        )?)
        .map_err(|e| e.to_string())?;
    let budget_err = match tight_planner.build_plan() {
        Ok(_) => return Err("预期超出总预算应报错".to_string()),
        Err(e) => e,
    };
    assert!(matches!(
        budget_err,
        BundleManifestError::BundleBudgetExceeded { .. }
    ));

    let future_schema = ManifestSchemaVersion {
        major: 2,
        minor: 0,
        patch: 0,
    };
    assert!(future_schema.validate().is_err());
    Ok(())
}

#[test]
fn test_content_addressed_layout_and_policy_validation() -> Result<(), String> {
    let mut policy = MediaCollectionPolicy::self_contained_default();
    policy.layout = BundleLayoutPolicy::ContentAddressed;
    let mut planner =
        BundleManifestPlanner::new(sample_metadata(), policy).map_err(|e| e.to_string())?;
    planner
        .add_project_file(make_primary_project_file(b"proj-cas", 1024)?)
        .map_err(|e| e.to_string())?;
    planner
        .add_media_record(make_media(
            "cas1",
            "/nas/studio/piano_c4.flac",
            MediaAssetKind::SamplerInstrument,
            AssetLocationOrigin::NetworkVolume,
            44_100,
            b"piano-c4-flac",
            true,
            AssetLicensePolicy::Redistributable,
        )?)
        .map_err(|e| e.to_string())?;

    let plan = planner.build_plan().map_err(|e| e.to_string())?;
    let rewritten = plan
        .manifest
        .path_rewrites
        .get("/nas/studio/piano_c4.flac")
        .ok_or_else(|| "缺少内容寻址路径映射".to_string())?;
    assert!(rewritten.starts_with("objects/"));
    assert!(rewritten.ends_with(".flac"));

    let mut bad_policy = MediaCollectionPolicy::self_contained_default();
    bad_policy.mode = ArchiveBundleMode::TemplateClean;
    bad_policy.prune_unused_media = false;
    assert!(bad_policy.validate().is_err());

    let mut bad_split = MediaCollectionPolicy::self_contained_default();
    bad_split.container = ArchiveContainerFormat::DirectoryTree;
    bad_split.split_volume_bytes = Some(2 * 1024 * 1024);
    assert!(bad_split.validate().is_err());
    Ok(())
}
