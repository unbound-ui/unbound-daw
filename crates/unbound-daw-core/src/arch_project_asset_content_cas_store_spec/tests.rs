use super::{
    AssetKind, AssetKindTag, AudioSampleMeta, CasStoreConfig, CasStoreError, ContentDigest,
    GcPolicy, ImpulseResponseMeta, IntegrityIssue, LogicalAssetPath, ProjectAssetCasStore,
    ProjectId, ScrubMode, WaveformCacheChunkMeta, diff_manifests, sha256_bytes,
};

fn sample_meta(frames: u64) -> AssetKind {
    AssetKind::AudioSample(AudioSampleMeta {
        sample_rate_hz: 48_000,
        channels: 2,
        bit_depth: 24,
        frame_count: frames,
        container_format: "wav".to_string(),
    })
}

fn ir_meta(taps: u64) -> AssetKind {
    AssetKind::ImpulseResponse(ImpulseResponseMeta {
        sample_rate_hz: 48_000,
        channels: 4,
        tap_count: taps,
        peak_millibels: -120,
        true_stereo: true,
    })
}

fn waveform_meta(source: ContentDigest, chunk_index: u32) -> AssetKind {
    AssetKind::WaveformCacheChunk(WaveformCacheChunkMeta {
        source_audio_digest: source,
        samples_per_peak: 256,
        chunk_index,
        bucket_count: 1024,
        channels: 2,
    })
}

#[test]
fn sha256_vectors_and_digest_hex_roundtrip() -> Result<(), String> {
    let empty_digest = ContentDigest::compute(b"");
    assert_eq!(
        empty_digest.to_hex(),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );

    let abc_digest = ContentDigest::compute(b"abc");
    assert_eq!(
        abc_digest.to_hex(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(abc_digest.short_hex(), "ba7816bf8f01");
    assert_eq!(
        abc_digest.shard_path(),
        "ba/78/ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );

    let long_input = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
    let long_digest = ContentDigest::from_bytes(sha256_bytes(long_input));
    assert_eq!(
        long_digest.to_hex(),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );

    let parsed = ContentDigest::from_hex(&abc_digest.to_hex()).map_err(|e| e.to_string())?;
    assert_eq!(parsed, abc_digest);

    let bad_len = ContentDigest::from_hex("abcd");
    assert!(matches!(
        bad_len,
        Err(CasStoreError::InvalidDigestHex { .. })
    ));

    let bad_char =
        ContentDigest::from_hex("zz7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    assert!(matches!(
        bad_char,
        Err(CasStoreError::InvalidDigestHex { .. })
    ));
    Ok(())
}

#[test]
fn cross_project_dedup_and_hard_link_ref_counting() -> Result<(), String> {
    let mut store =
        ProjectAssetCasStore::new(CasStoreConfig::standard()).map_err(|e| e.to_string())?;

    let kick_bytes = vec![0x2a; 4096];
    let r1 = store
        .ingest_object(sample_meta(1024), kick_bytes.clone(), 1_000)
        .map_err(|e| e.to_string())?;
    assert!(!r1.deduplicated);
    assert_eq!(r1.byte_len, 4096);

    let r2 = store
        .ingest_object(sample_meta(1024), kick_bytes, 1_500)
        .map_err(|e| e.to_string())?;
    assert!(r2.deduplicated);
    assert!(r2.resurrected_from_orphan);
    assert_eq!(r1.digest, r2.digest);

    let proj_a = ProjectId::new("song-alpha").map_err(|e| e.to_string())?;
    let proj_b = ProjectId::new("song-beta").map_err(|e| e.to_string())?;
    let path_a = LogicalAssetPath::new("drums/kick.wav").map_err(|e| e.to_string())?;
    let path_b = LogicalAssetPath::new("percussion/main_kick.wav").map_err(|e| e.to_string())?;

    let link_a = store
        .link_project_asset(proj_a.clone(), path_a.clone(), r1.digest, 2_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(link_a.new_ref_count, 1);

    let link_a_dup = store
        .link_project_asset(proj_a.clone(), path_a.clone(), r1.digest, 2_100)
        .map_err(|e| e.to_string())?;
    assert_eq!(link_a_dup.new_ref_count, 1);

    let link_b = store
        .link_project_asset(proj_b.clone(), path_b.clone(), r1.digest, 2_200)
        .map_err(|e| e.to_string())?;
    assert_eq!(link_b.new_ref_count, 2);

    let stats = store.stats();
    assert_eq!(stats.unique_object_count, 1);
    assert_eq!(stats.total_physical_bytes, 4096);
    assert_eq!(stats.total_logical_links, 2);
    assert_eq!(stats.total_logical_bytes, 8192);
    assert_eq!(stats.dedup_saved_bytes_current, 4096);
    assert_eq!(stats.dedup_savings_bps(), 5000);
    assert_eq!(stats.cumulative_dedup_hits, 1);

    let refs = store.projects_referencing(&r1.digest);
    assert_eq!(refs.len(), 2);
    assert!(refs.contains(&proj_a));
    assert!(refs.contains(&proj_b));

    let unlinked = store
        .unlink_project_asset(&proj_a, &path_a, 3_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(unlinked, r1.digest);

    let Some(obj) = store.get_object(&r1.digest) else {
        return Err("对象不应在仍存在引用时消失".to_string());
    };
    assert_eq!(obj.ref_count, 1);
    assert!(!obj.is_orphaned());

    let removed_count = store
        .unlink_entire_project(&proj_b, 4_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(removed_count, 1);

    let Some(obj_orphan) = store.get_object(&r1.digest) else {
        return Err("对象应进入孤儿宽限期而非立即删除".to_string());
    };
    assert_eq!(obj_orphan.ref_count, 0);
    assert_eq!(obj_orphan.orphaned_since_ms, Some(4_000));
    Ok(())
}

#[test]
fn immutable_manifest_snapshot_diff_and_restore() -> Result<(), String> {
    let mut store =
        ProjectAssetCasStore::new(CasStoreConfig::standard()).map_err(|e| e.to_string())?;
    let proj = ProjectId::new("mix-session-01").map_err(|e| e.to_string())?;

    let vocal_v1 = store
        .ingest_object(sample_meta(48_000), vec![0x11; 2048], 1_000)
        .map_err(|e| e.to_string())?
        .digest;
    let vocal_v2 = store
        .ingest_object(sample_meta(48_000), vec![0x22; 2048], 1_100)
        .map_err(|e| e.to_string())?
        .digest;
    let hall_ir = store
        .ingest_object(ir_meta(96_000), vec![0x33; 1024], 1_200)
        .map_err(|e| e.to_string())?
        .digest;

    let p_vocal = LogicalAssetPath::new("tracks/vocal.wav").map_err(|e| e.to_string())?;
    let p_reverb = LogicalAssetPath::new("fx/hall_ir.wav").map_err(|e| e.to_string())?;

    store
        .link_project_asset(proj.clone(), p_vocal.clone(), vocal_v1, 1_300)
        .map_err(|e| e.to_string())?;
    store
        .link_project_asset(proj.clone(), p_reverb.clone(), hall_ir, 1_400)
        .map_err(|e| e.to_string())?;

    let m1 = store
        .snapshot_project_manifest(&proj, 1_500, true)
        .map_err(|e| e.to_string())?;
    assert_eq!(m1.manifest_version, 1);
    assert_eq!(m1.entries.len(), 2);
    store
        .verify_manifest_integrity(&m1)
        .map_err(|e| e.to_string())?;

    store
        .link_project_asset(proj.clone(), p_vocal.clone(), vocal_v2, 2_000)
        .map_err(|e| e.to_string())?;
    store
        .unlink_project_asset(&proj, &p_reverb, 2_100)
        .map_err(|e| e.to_string())?;

    let m2 = store
        .snapshot_project_manifest(&proj, 2_200, false)
        .map_err(|e| e.to_string())?;
    assert_eq!(m2.manifest_version, 2);

    let diff = diff_manifests(&m1, &m2);
    assert!(diff.added.is_empty());
    assert_eq!(diff.removed.get(&p_reverb), Some(&hall_ir));
    assert_eq!(diff.rebound.get(&p_vocal), Some(&(vocal_v1, vocal_v2)));
    assert!(diff.unchanged.is_empty());

    let policy = GcPolicy::standard();
    let sweep = store.execute_sweep(999_999, &policy);
    assert!(sweep.swept_digests.is_empty());
    assert!(store.get_object(&vocal_v1).is_some());
    assert!(store.get_object(&hall_ir).is_some());

    let restored = store
        .restore_project_from_manifest(&m1, 1_000_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(restored, 2);
    let Some(links) = store.project_links(&proj) else {
        return Err("恢复清单后工程链接不应为空".to_string());
    };
    assert_eq!(links.get(&p_vocal).map(|l| l.digest), Some(vocal_v1));
    assert_eq!(links.get(&p_reverb).map(|l| l.digest), Some(hall_ir));

    let mut tampered = m1;
    tampered.manifest_version = 99;
    let err = store.verify_manifest_integrity(&tampered);
    assert!(matches!(
        err,
        Err(CasStoreError::ManifestIntegrityFailed { .. })
    ));
    Ok(())
}

#[test]
fn mark_and_sweep_gc_grace_period_pinning_and_budget() -> Result<(), String> {
    let mut store =
        ProjectAssetCasStore::new(CasStoreConfig::standard()).map_err(|e| e.to_string())?;
    let proj = ProjectId::new("gc-lab").map_err(|e| e.to_string())?;

    let live_audio = store
        .ingest_object(sample_meta(24_000), vec![0xa1; 1000], 10_000)
        .map_err(|e| e.to_string())?
        .digest;
    let live_wave = store
        .ingest_object(waveform_meta(live_audio, 0), vec![0xa2; 256], 10_000)
        .map_err(|e| e.to_string())?
        .digest;

    let orphan_a = store
        .ingest_object(sample_meta(12_000), vec![0xb1; 600], 10_000)
        .map_err(|e| e.to_string())?
        .digest;
    let orphan_b = store
        .ingest_object(sample_meta(12_000), vec![0xb2; 700], 11_000)
        .map_err(|e| e.to_string())?
        .digest;
    let pinned_orphan = store
        .ingest_object(ir_meta(4096), vec![0xc3; 500], 10_000)
        .map_err(|e| e.to_string())?
        .digest;

    let path = LogicalAssetPath::new("audio/lead.wav").map_err(|e| e.to_string())?;
    store
        .link_project_asset(proj, path, live_audio, 10_500)
        .map_err(|e| e.to_string())?;
    store
        .pin_object(&pinned_orphan, "后台渲染作业锁定", 10_500)
        .map_err(|e| e.to_string())?;

    let mut policy = GcPolicy::standard();
    policy.grace_period_ms = 50_000;
    policy.max_sweep_objects_per_cycle = 1;

    let early_sweep = store.execute_sweep(40_000, &policy);
    assert!(early_sweep.swept_digests.is_empty());
    assert_eq!(early_sweep.grace_protected_count, 2);
    assert_eq!(early_sweep.pinned_protected_count, 1);

    let clock_skew_plan = store.plan_sweep(5_000, &policy);
    assert!(clock_skew_plan.sweep_candidates.is_empty());
    assert_eq!(clock_skew_plan.grace_protected.len(), 2);

    let first_sweep = store.execute_sweep(70_000, &policy);
    assert_eq!(first_sweep.swept_digests, vec![orphan_a]);
    assert_eq!(first_sweep.reclaimed_bytes, 600);
    assert_eq!(first_sweep.deferred_by_budget_count, 1);
    assert!(store.get_object(&orphan_a).is_none());
    assert!(store.get_object(&orphan_b).is_some());
    assert!(store.get_object(&live_audio).is_some());
    assert!(store.get_object(&live_wave).is_some());
    assert!(store.get_object(&pinned_orphan).is_some());

    let second_sweep = store.execute_sweep(71_000, &policy);
    assert_eq!(second_sweep.swept_digests, vec![orphan_b]);
    assert_eq!(second_sweep.reclaimed_bytes, 700);

    store
        .unpin_object(&pinned_orphan, "后台渲染作业锁定", 72_000)
        .map_err(|e| e.to_string())?;
    let mut urgent_policy = policy;
    urgent_policy.force_bypass_grace = true;
    let third_sweep = store.execute_sweep(72_100, &urgent_policy);
    assert_eq!(third_sweep.swept_digests, vec![pinned_orphan]);
    assert!(store.get_object(&live_audio).is_some());
    assert!(store.get_object(&live_wave).is_some());
    Ok(())
}

#[test]
fn integrity_scrub_quarantine_and_repair_lifecycle() -> Result<(), String> {
    let mut store =
        ProjectAssetCasStore::new(CasStoreConfig::standard()).map_err(|e| e.to_string())?;
    let proj = ProjectId::new("mastering-proj").map_err(|e| e.to_string())?;
    let path = LogicalAssetPath::new("stems/bass.wav").map_err(|e| e.to_string())?;

    let original_bytes = vec![0x5a; 1024];
    let digest = store
        .ingest_object(sample_meta(16_000), original_bytes.clone(), 1_000)
        .map_err(|e| e.to_string())?
        .digest;
    store
        .link_project_asset(proj.clone(), path, digest, 1_100)
        .map_err(|e| e.to_string())?;

    let clean_report = store.scrub_store(ScrubMode::Full, 2_000);
    assert!(clean_report.is_healthy());
    assert_eq!(clean_report.objects_verified, 1);
    assert_eq!(clean_report.bytes_verified, 1024);

    store.corrupt_payload_for_test(&digest, 128);
    store.force_ref_count_drift_for_test(&digest, 99);

    let bad_report = store.scrub_store(ScrubMode::Incremental { max_objects: 1 }, 3_000);
    assert!(!bad_report.is_healthy());
    assert!(
        bad_report
            .issues
            .iter()
            .any(|i| matches!(i, IntegrityIssue::PayloadDigestMismatch { .. }))
    );
    assert!(
        bad_report
            .issues
            .iter()
            .any(|i| matches!(i, IntegrityIssue::RefCountDrift { .. }))
    );

    let qrec = store
        .quarantine_corrupted_object(&digest, "磁盘静默位翻转校验失败", 3_100)
        .map_err(|e| e.to_string())?;
    assert!(qrec.affected_projects.contains(&proj));
    assert!(store.get_object(&digest).is_none());
    assert!(store.get_quarantine(&digest).is_some());

    let relink_err = store.link_project_asset(
        proj.clone(),
        LogicalAssetPath::new("stems/bass_copy.wav").map_err(|e| e.to_string())?,
        digest,
        3_200,
    );
    assert!(matches!(
        relink_err,
        Err(CasStoreError::ObjectQuarantined { .. })
    ));

    let bad_repair = store.repair_quarantined_object(&digest, vec![0x00; 1024], 3_300);
    assert!(matches!(
        bad_repair,
        Err(CasStoreError::RepairDigestMismatch { .. })
    ));

    store
        .repair_quarantined_object(&digest, original_bytes, 3_400)
        .map_err(|e| e.to_string())?;
    assert!(store.get_quarantine(&digest).is_none());

    let after_repair = store
        .verify_object(&digest, 3_500)
        .map_err(|e| e.to_string())?;
    assert!(after_repair.is_empty());
    let Some(restored_obj) = store.get_object(&digest) else {
        return Err("修复后对象应回到主存储".to_string());
    };
    assert_eq!(restored_obj.ref_count, 1);

    let diag = store.render_diagnostic_summary_zh();
    assert!(diag.contains("内容寻址存储状态"));
    assert!(diag.contains("隔离损坏 0 个"));
    Ok(())
}

#[test]
fn validation_capacity_and_kind_conflict_guards() -> Result<(), String> {
    let bad_cfg = CasStoreConfig {
        max_object_bytes: 2048,
        max_total_bytes: 1024,
        enforce_waveform_source_exists: true,
        strict_kind_dedup: true,
    };
    assert!(matches!(
        ProjectAssetCasStore::new(bad_cfg),
        Err(CasStoreError::InvalidConfig { .. })
    ));

    let tight_cfg = CasStoreConfig {
        max_object_bytes: 512,
        max_total_bytes: 768,
        enforce_waveform_source_exists: true,
        strict_kind_dedup: true,
    };
    let mut store = ProjectAssetCasStore::new(tight_cfg).map_err(|e| e.to_string())?;

    assert!(matches!(
        store.ingest_object(sample_meta(100), Vec::new(), 100),
        Err(CasStoreError::EmptyPayload)
    ));
    assert!(matches!(
        store.ingest_object(sample_meta(100), vec![1u8; 600], 100),
        Err(CasStoreError::ObjectTooLarge { .. })
    ));

    let first = store
        .ingest_object(sample_meta(100), vec![7u8; 500], 200)
        .map_err(|e| e.to_string())?;
    let conflict = store.ingest_object(ir_meta(100), vec![7u8; 500], 210);
    assert!(matches!(
        conflict,
        Err(CasStoreError::DigestKindConflict {
            existing_kind: AssetKindTag::AudioSample,
            incoming_kind: AssetKindTag::ImpulseResponse,
            ..
        })
    ));

    let overflow = store.ingest_object(sample_meta(100), vec![8u8; 400], 220);
    assert!(matches!(
        overflow,
        Err(CasStoreError::StoreCapacityExceeded { .. })
    ));

    let fake_source = ContentDigest::compute(b"missing-audio");
    let dangling_wave = store.ingest_object(waveform_meta(fake_source, 0), vec![9u8; 100], 230);
    assert!(matches!(
        dangling_wave,
        Err(CasStoreError::MissingSourceDependency { .. })
    ));

    let bad_proj = ProjectId::new("../escape");
    assert!(matches!(
        bad_proj,
        Err(CasStoreError::InvalidIdentifier { .. })
    ));
    let bad_path = LogicalAssetPath::new("/abs/path.wav");
    assert!(matches!(
        bad_path,
        Err(CasStoreError::InvalidIdentifier { .. })
    ));

    let fp1 = store.state_fingerprint();
    let fp2 = store.state_fingerprint();
    assert_eq!(fp1, fp2);
    assert_eq!(
        store.get_object(&first.digest).map(|o| o.byte_len),
        Some(500)
    );
    Ok(())
}
