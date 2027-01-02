use super::*;

fn sample_sha(ch: char) -> Result<ContentDigest, MediaPoolError> {
    let hex: String = core::iter::repeat_n(ch, 64).collect();
    ContentDigest::new(DigestAlgorithm::Sha256, &hex)
}

fn sample_spec() -> AudioSpec {
    AudioSpec {
        sample_rate_hz: 48_000,
        channels: 2,
        duration_ms: 12_500,
        bit_depth: 24,
    }
}

fn make_entry(
    asset_id: &str,
    file_name: &str,
    path: &str,
    byte_size: u64,
    digest: ContentDigest,
    owners: &[&str],
) -> MediaAssetEntry {
    let owner_set: BTreeSet<String> = owners.iter().map(|s| (*s).to_string()).collect();
    let ref_count = owner_set.len() as u64;
    MediaAssetEntry {
        asset_id: asset_id.to_string(),
        file_name: file_name.to_string(),
        current_path: path.to_string(),
        byte_size,
        digest,
        spec: sample_spec(),
        modified_epoch_sec: 1_700_000_000,
        status: MediaStatus::Online,
        ref_count,
        owners: owner_set,
        merged_aliases: BTreeSet::new(),
    }
}

#[test]
fn digest_validation_and_normalization() -> Result<(), MediaPoolError> {
    let upper_hex: String = core::iter::repeat_n('A', 64).collect();
    let digest = ContentDigest::new(DigestAlgorithm::Sha256, &upper_hex)?;
    assert_eq!(digest.algorithm(), DigestAlgorithm::Sha256);
    assert_eq!(
        digest.as_hex(),
        core::iter::repeat_n('a', 64).collect::<String>()
    );
    assert!(digest.to_string().starts_with("sha256:"));

    let xx_hex: String = core::iter::repeat_n('f', 32).collect();
    let xx = ContentDigest::new(DigestAlgorithm::XxHash128, &xx_hex)?;
    assert_eq!(xx.algorithm(), DigestAlgorithm::XxHash128);

    let err_len = ContentDigest::new(DigestAlgorithm::Blake3, "abcd");
    assert!(matches!(err_len, Err(MediaPoolError::InvalidDigest(_))));
    if let Err(err) = err_len {
        assert!(err.to_string().contains("需要 64 位"));
    }

    let bad_hex = format!("{}z", core::iter::repeat_n('0', 63).collect::<String>());
    let err_char = ContentDigest::new(DigestAlgorithm::Sha256, &bad_hex);
    assert!(matches!(err_char, Err(MediaPoolError::InvalidDigest(_))));
    if let Err(err) = err_char {
        assert!(err.to_string().contains("非法十六进制字符"));
    }
    Ok(())
}

#[test]
fn register_validation_and_digest_index() -> Result<(), MediaPoolError> {
    let mut pool = ProjectMediaPool::new();
    let d1 = sample_sha('1')?;
    let d2 = sample_sha('2')?;

    let mut invalid_spec = make_entry("a0", "bad.wav", "/media/bad.wav", 100, d1.clone(), &[]);
    invalid_spec.spec.sample_rate_hz = 0;
    assert!(matches!(
        pool.register_asset(invalid_spec),
        Err(MediaPoolError::InvalidAudioSpec(_))
    ));

    let empty_id = make_entry("   ", "a.wav", "/media/a.wav", 100, d1.clone(), &[]);
    assert!(matches!(
        pool.register_asset(empty_id),
        Err(MediaPoolError::EmptyIdentifier(_))
    ));

    pool.register_asset(make_entry(
        "a1",
        "kick.wav",
        "/media/kick.wav",
        1024,
        d1.clone(),
        &["c1"],
    ))?;
    pool.register_asset(make_entry(
        "a2",
        "kick_copy.wav",
        "/media/kick_copy.wav",
        1024,
        d1.clone(),
        &["c2"],
    ))?;
    pool.register_asset(make_entry(
        "a3",
        "snare.wav",
        "/media/snare.wav",
        2048,
        d2,
        &[],
    ))?;

    assert_eq!(pool.asset_count(), 3);
    assert_eq!(pool.find_by_digest(&d1).len(), 2);

    let dup_id = make_entry("a1", "dup.wav", "/media/dup.wav", 100, d1.clone(), &[]);
    assert!(matches!(
        pool.register_asset(dup_id),
        Err(MediaPoolError::AssetAlreadyExists(_))
    ));

    let occupied_path = make_entry("a4", "kick2.wav", "/media/kick.wav", 100, d1, &[]);
    assert!(matches!(
        pool.register_asset(occupied_path),
        Err(MediaPoolError::RelinkTargetOccupied { .. })
    ));
    Ok(())
}

#[test]
fn reference_counting_and_archive_compaction() -> Result<(), MediaPoolError> {
    let mut pool = ProjectMediaPool::new();
    let d1 = sample_sha('3')?;
    pool.register_asset(make_entry(
        "a1",
        "pad.wav",
        "/media/pad.wav",
        4096,
        d1,
        &["track_1"],
    ))?;

    assert_eq!(pool.add_owner("a1", "track_2")?, 2);
    assert_eq!(pool.add_owner("a1", "track_2")?, 2);

    let missing_owner = pool.release_owner("a1", "unknown_track");
    assert!(matches!(
        missing_owner,
        Err(MediaPoolError::OwnerNotBound { .. })
    ));

    assert_eq!(pool.release_owner("a1", "track_1")?, 1);
    assert_eq!(
        pool.build_archive_compaction_plan().orphan_asset_ids.len(),
        0
    );

    assert_eq!(pool.release_owner("a1", "track_2")?, 0);
    let plan = pool.build_archive_compaction_plan();
    assert!(plan.orphan_asset_ids.contains("a1"));
    assert_eq!(plan.archivable_bytes, 4096);

    assert_eq!(pool.archive_orphans(), 1);
    let archived = pool
        .get_asset("a1")
        .ok_or_else(|| MediaPoolError::AssetNotFound("a1".to_string()))?;
    assert_eq!(archived.status, MediaStatus::Archived);
    assert_eq!(pool.archive_orphans(), 0);
    Ok(())
}

#[test]
fn duplicate_merge_transfers_owners_and_aliases() -> Result<(), MediaPoolError> {
    let mut pool = ProjectMediaPool::new();
    let d1 = sample_sha('4')?;
    let d2 = sample_sha('5')?;

    pool.register_asset(make_entry(
        "a1",
        "bass.wav",
        "/media/bass.wav",
        8192,
        d1.clone(),
        &["c1"],
    ))?;
    pool.register_asset(make_entry(
        "a2",
        "bass_dup.wav",
        "/backup/bass_dup.wav",
        8192,
        d1.clone(),
        &["c1", "c2"],
    ))?;
    pool.register_asset(make_entry(
        "a3",
        "lead.wav",
        "/media/lead.wav",
        4096,
        d2,
        &["c3"],
    ))?;

    assert!(matches!(
        pool.merge_duplicate("a1", "a1"),
        Err(MediaPoolError::DuplicateMergeSelf(_))
    ));
    assert!(matches!(
        pool.merge_duplicate("a1", "a3"),
        Err(MediaPoolError::DigestMismatch { .. })
    ));

    let record = pool.merge_duplicate("a1", "a2")?;
    assert_eq!(record.primary_asset_id, "a1");
    assert_eq!(record.duplicate_asset_id, "a2");
    assert_eq!(record.reclaimed_bytes, 8192);
    assert_eq!(record.transferred_owners.len(), 1);
    assert!(record.transferred_owners.contains("c2"));

    assert_eq!(pool.asset_count(), 2);
    assert_eq!(pool.resolve_asset_id("a2"), Some("a1"));
    assert_eq!(pool.add_owner("a2", "c4")?, 3);
    assert_eq!(pool.find_duplicate_groups().len(), 0);
    assert_eq!(pool.merge_history().len(), 1);
    Ok(())
}

#[test]
fn deduplicate_all_prefers_online_and_higher_refs() -> Result<(), MediaPoolError> {
    let mut pool = ProjectMediaPool::new();
    let d1 = sample_sha('6')?;

    pool.register_asset(make_entry(
        "a1",
        "v1.wav",
        "/media/v1.wav",
        1000,
        d1.clone(),
        &["c1"],
    ))?;
    pool.register_asset(make_entry(
        "a2",
        "v2.wav",
        "/media/v2.wav",
        1000,
        d1.clone(),
        &["c2", "c3"],
    ))?;
    pool.register_asset(make_entry(
        "a3",
        "v3.wav",
        "/media/v3.wav",
        1000,
        d1,
        &["c4", "c5", "c6"],
    ))?;
    pool.mark_offline("a3")?;

    let records = pool.deduplicate_all()?;
    assert_eq!(records.len(), 2);
    assert_eq!(pool.asset_count(), 1);
    let primary = pool
        .get_asset("a2")
        .ok_or_else(|| MediaPoolError::AssetNotFound("a2".to_string()))?;
    assert_eq!(primary.asset_id, "a2");
    assert_eq!(primary.ref_count, 6);
    assert_eq!(pool.resolve_asset_id("a1"), Some("a2"));
    assert_eq!(pool.resolve_asset_id("a3"), Some("a2"));
    Ok(())
}

#[test]
fn multi_dimensional_candidate_scoring() -> Result<(), MediaPoolError> {
    let mut pool = ProjectMediaPool::new();
    let d1 = sample_sha('7')?;
    let d2 = sample_sha('8')?;
    pool.register_asset(make_entry(
        "a1",
        "vocal_take1.wav",
        "/projects/album/audio/vocal_take1.wav",
        5000,
        d1.clone(),
        &["c1"],
    ))?;

    let weights = RelinkScoringWeights::standard();
    let candidates = vec![
        CandidateFileInfo {
            path: "/projects/album/audio/vocal_take1.wav".to_string(),
            file_name: "vocal_take1.wav".to_string(),
            byte_size: 5000,
            digest: Some(d1),
            spec: Some(sample_spec()),
            modified_epoch_sec: 1_700_000_000,
        },
        CandidateFileInfo {
            path: "/other/dir/vocal_take1.flac".to_string(),
            file_name: "vocal_take1.flac".to_string(),
            byte_size: 5000,
            digest: None,
            spec: Some(AudioSpec {
                sample_rate_hz: 48_000,
                channels: 2,
                duration_ms: 9_999,
                bit_depth: 16,
            }),
            modified_epoch_sec: 1_700_000_030,
        },
        CandidateFileInfo {
            path: "/projects/album/audio/vocal_take1_alt.wav".to_string(),
            file_name: "vocal_take1_alt.wav".to_string(),
            byte_size: 4000,
            digest: Some(d2),
            spec: None,
            modified_epoch_sec: 1_700_100_000,
        },
    ];

    let scored = pool.score_candidates("a1", &candidates, &weights)?;
    assert_eq!(scored.len(), 3);
    assert_eq!(scored[0].breakdown.total_score, weights.max_score());
    assert!(!scored[0].breakdown.digest_conflict);

    let conflict_item = scored
        .iter()
        .find(|item| item.candidate.file_name == "vocal_take1_alt.wav")
        .ok_or_else(|| MediaPoolError::AssetNotFound("vocal_take1_alt.wav".to_string()))?;
    assert!(conflict_item.breakdown.digest_conflict);
    assert_eq!(conflict_item.breakdown.checksum_score, 0);

    let partial_item = scored
        .iter()
        .find(|item| item.candidate.file_name == "vocal_take1.flac")
        .ok_or_else(|| MediaPoolError::AssetNotFound("vocal_take1.flac".to_string()))?;
    assert_eq!(partial_item.breakdown.audio_spec_score, 60);
    assert_eq!(partial_item.breakdown.file_name_score, 80);
    assert_eq!(partial_item.breakdown.timestamp_score, 24);
    Ok(())
}

#[test]
fn relink_conflicts_and_snapshot_rollback() -> Result<(), MediaPoolError> {
    let mut pool = ProjectMediaPool::new();
    let d1 = sample_sha('9')?;
    let d2 = sample_sha('a')?;
    let d3 = sample_sha('b')?;

    pool.register_asset(make_entry(
        "a1",
        "guitar.wav",
        "/orig/guitar.wav",
        2048,
        d1.clone(),
        &["c1"],
    ))?;
    pool.register_asset(make_entry(
        "a2",
        "synth.wav",
        "/orig/synth.wav",
        3072,
        d2,
        &["c2"],
    ))?;
    pool.mark_offline("a1")?;
    pool.mark_offline("a2")?;

    let candidates = vec![
        CandidateFileInfo {
            path: "/mirror_b/guitar.wav".to_string(),
            file_name: "guitar.wav".to_string(),
            byte_size: 2048,
            digest: Some(d1.clone()),
            spec: Some(sample_spec()),
            modified_epoch_sec: 1_700_000_010,
        },
        CandidateFileInfo {
            path: "/mirror_a/guitar.wav".to_string(),
            file_name: "guitar.wav".to_string(),
            byte_size: 2048,
            digest: Some(d1),
            spec: Some(sample_spec()),
            modified_epoch_sec: 1_700_000_005,
        },
        CandidateFileInfo {
            path: "/mirror_c/synth.wav".to_string(),
            file_name: "synth.wav".to_string(),
            byte_size: 3072,
            digest: Some(d3),
            spec: Some(sample_spec()),
            modified_epoch_sec: 1_700_000_000,
        },
    ];

    let weights = RelinkScoringWeights::standard();
    let report = pool.relink_offline_assets(
        &candidates,
        &weights,
        300,
        &ConflictResolution::PreferNewest,
        "重链前快照",
    )?;
    assert_eq!(report.conflicts.len(), 2);

    let a1_after = pool
        .get_asset("a1")
        .ok_or_else(|| MediaPoolError::AssetNotFound("a1".to_string()))?;
    assert_eq!(a1_after.status, MediaStatus::Online);
    assert_eq!(a1_after.current_path, "/mirror_b/guitar.wav");

    let a2_after = pool
        .get_asset("a2")
        .ok_or_else(|| MediaPoolError::AssetNotFound("a2".to_string()))?;
    assert_eq!(a2_after.status, MediaStatus::Quarantined);

    pool.rollback_to_snapshot(report.snapshot_id)?;
    let a1_restored = pool
        .get_asset("a1")
        .ok_or_else(|| MediaPoolError::AssetNotFound("a1".to_string()))?;
    assert_eq!(a1_restored.status, MediaStatus::Offline);
    assert_eq!(a1_restored.current_path, "/orig/guitar.wav");

    let a2_restored = pool
        .get_asset("a2")
        .ok_or_else(|| MediaPoolError::AssetNotFound("a2".to_string()))?;
    assert_eq!(a2_restored.status, MediaStatus::Offline);

    assert!(matches!(
        pool.rollback_to_snapshot(999),
        Err(MediaPoolError::SnapshotNotFound(999))
    ));
    Ok(())
}

#[test]
fn invalid_weights_and_threshold_errors() -> Result<(), MediaPoolError> {
    let mut pool = ProjectMediaPool::new();
    let zero_weights = RelinkScoringWeights {
        checksum_match: 0,
        size_match: 0,
        audio_spec_match: 0,
        file_name_match: 0,
        directory_proximity: 0,
        timestamp_proximity: 0,
    };
    assert!(matches!(
        pool.relink_offline_assets(&[], &zero_weights, 0, &ConflictResolution::Skip, "无效权重"),
        Err(MediaPoolError::InvalidWeights(_))
    ));

    let std_weights = RelinkScoringWeights::standard();
    let err = pool.relink_offline_assets(
        &[],
        &std_weights,
        std_weights.max_score() + 1,
        &ConflictResolution::Skip,
        "无效阈值",
    );
    assert!(matches!(err, Err(MediaPoolError::InvalidThreshold(_))));
    if let Err(msg) = err {
        assert!(msg.to_string().contains("超过最大可能得分"));
    }
    Ok(())
}

#[test]
fn target_path_occupied_during_relink_is_skipped() -> Result<(), MediaPoolError> {
    let mut pool = ProjectMediaPool::new();
    let d1 = sample_sha('c')?;
    let d2 = sample_sha('d')?;

    pool.register_asset(make_entry(
        "a1",
        "loop.wav",
        "/live/loop.wav",
        1024,
        d1,
        &["c1"],
    ))?;
    pool.register_asset(make_entry(
        "a2",
        "loop.wav",
        "/old/loop.wav",
        1024,
        d2.clone(),
        &["c2"],
    ))?;
    pool.mark_offline("a2")?;

    let candidates = vec![CandidateFileInfo {
        path: "/live/loop.wav".to_string(),
        file_name: "loop.wav".to_string(),
        byte_size: 1024,
        digest: Some(d2),
        spec: Some(sample_spec()),
        modified_epoch_sec: 1_700_000_000,
    }];

    let report = pool.relink_offline_assets(
        &candidates,
        &RelinkScoringWeights::standard(),
        500,
        &ConflictResolution::AutoBestScore,
        "路径占用测试",
    )?;
    assert!(
        report
            .conflicts
            .iter()
            .any(|c| c.kind == ConflictKind::TargetPathOccupied)
    );
    assert!(
        report
            .outcomes
            .iter()
            .any(|o| matches!(o, RelinkOutcome::Skipped { .. }))
    );
    Ok(())
}
