use super::{
    AssetObjectKind, CasError, ChunkingPolicy, CompressionCodec, ContentAddressableStore,
    ContentDigest, GcLock, GcPolicy, IntegrityIssueKind, QuotaPolicy, QuotaStatus, RefSource,
    StoreConfig,
};
use std::collections::BTreeSet;

fn make_store() -> ContentAddressableStore {
    let config = StoreConfig {
        chunking: ChunkingPolicy {
            min_chunk_bytes: 16,
            target_chunk_bytes: 32,
            max_chunk_bytes: 64,
        },
        gc: GcPolicy {
            grace_period_ticks: 100,
            max_reclaim_bytes_per_run: None,
            block_when_corrupted: true,
        },
        quota: QuotaPolicy {
            soft_limit_bytes: 512,
            hard_limit_bytes: 2048,
            max_chunk_count: None,
            max_asset_count: None,
        },
        default_codec: CompressionCodec::RunLength,
    };
    match ContentAddressableStore::new(config) {
        Ok(store) => store,
        Err(err) => {
            assert!(false, "初始化存储失败：{err}");
            loop {}
        }
    }
}

fn make_pattern_bytes(len: usize, seed: u8) -> Vec<u8> {
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        out.push(seed.wrapping_add(((i * 37) % 251) as u8));
    }
    out
}

#[test]
fn sha256_digest_roundtrip_and_determinism() {
    let empty = ContentDigest::from_bytes(b"");
    assert_eq!(
        empty.to_hex(),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    let parsed = ContentDigest::from_hex(&empty.to_hex());
    assert_eq!(parsed, Ok(empty));
    assert_eq!(empty.short_prefix(), "e3b0c44298fc");
    assert_eq!(empty.as_bytes().len(), 32);
    assert_eq!(format!("{empty}"), empty.to_hex());

    let bad_len = ContentDigest::from_hex("abcd");
    assert!(matches!(bad_len, Err(CasError::InvalidDigestHex(_))));
    let bad_char = ContentDigest::from_hex(&"z".repeat(64));
    assert!(matches!(bad_char, Err(CasError::InvalidDigestHex(_))));
}

#[test]
fn chunk_deduplication_saves_physical_storage() {
    let mut store = make_store();
    let payload_a = make_pattern_bytes(192, 11);
    let payload_b = payload_a.clone();

    let clip_a = RefSource::AudioClip {
        project_id: "proj-1".to_string(),
        track_id: "track-1".to_string(),
        clip_id: "clip-a".to_string(),
    };
    let clip_b = RefSource::AudioClip {
        project_id: "proj-1".to_string(),
        track_id: "track-2".to_string(),
        clip_id: "clip-b".to_string(),
    };

    let m1 = store.ingest_asset(
        "asset-a",
        "鼓组主干A",
        AssetObjectKind::AudioPcm,
        &payload_a,
        clip_a,
        10,
    );
    assert!(m1.is_ok());
    let m2 = store.ingest_asset(
        "asset-b",
        "鼓组主干B",
        AssetObjectKind::AudioPcm,
        &payload_b,
        clip_b,
        12,
    );
    assert!(m2.is_ok());

    let stats = store.storage_stats();
    assert_eq!(stats.asset_count, 2);
    assert_eq!(stats.logical_bytes, 384);
    assert_eq!(stats.physical_bytes, 192);
    assert_eq!(stats.dedup_saved_bytes, 192);
    assert!((stats.dedup_ratio - 2.0).abs() < 1e-6);
    assert_eq!(stats.quota_status, QuotaStatus::Normal);
    assert_eq!(store.reconstruct_asset("asset-a"), Ok(payload_a));
    assert_eq!(store.reconstruct_asset("asset-b"), Ok(payload_b));
}

#[test]
fn undo_snapshot_reference_protects_and_revives_marked_asset() {
    let mut store = make_store();
    let payload = make_pattern_bytes(128, 5);
    let snap_ref = RefSource::ProjectSnapshot {
        project_id: "proj-2".to_string(),
        snapshot_id: "snap-1".to_string(),
    };
    let undo_ref = RefSource::UndoHistory {
        project_id: "proj-2".to_string(),
        step_index: 42,
    };

    assert!(
        store
            .ingest_asset(
                "asset-vocal",
                "人声轨道",
                AssetObjectKind::AudioPcm,
                &payload,
                snap_ref.clone(),
                100,
            )
            .is_ok()
    );
    assert_eq!(store.clone_snapshot_refs(&snap_ref, undo_ref.clone()), 1);
    assert_eq!(store.asset_ref_count("asset-vocal"), 2);
    assert_eq!(store.list_ref_sources("asset-vocal").len(), 2);

    assert!(store.release_ref("asset-vocal", &snap_ref));
    let mark_while_undo_alive = store.mark_orphans(150);
    assert_eq!(mark_while_undo_alive.newly_marked_assets, 0);

    assert_eq!(store.release_all_for_source(&undo_ref), 1);
    let mark_orphan = store.mark_orphans(160);
    assert_eq!(mark_orphan.newly_marked_assets, 1);

    let early_sweep = store.sweep_expired(200);
    assert_eq!(early_sweep.reclaimed_assets.len(), 0);
    assert_eq!(early_sweep.retained_in_grace, 1);

    assert!(store.add_ref("asset-vocal", undo_ref).is_ok());
    let revived = store.mark_orphans(300);
    assert_eq!(revived.unmarked_revived_assets, 0);
    let sweep_after_revive = store.sweep_expired(300);
    assert_eq!(sweep_after_revive.reclaimed_assets.len(), 0);
    assert!(store.get_asset("asset-vocal").is_some());
}

#[test]
fn two_phase_grace_period_gc_and_protection_lock() {
    let mut store = make_store();
    let payload_locked = make_pattern_bytes(96, 21);
    let payload_free = make_pattern_bytes(96, 99);

    let src_locked = RefSource::PinnedArchive {
        label: "归档基准".to_string(),
    };
    let src_free = RefSource::AudioClip {
        project_id: "proj-3".to_string(),
        track_id: "t1".to_string(),
        clip_id: "c1".to_string(),
    };

    assert!(
        store
            .ingest_asset(
                "asset-locked",
                "锁定母带",
                AssetObjectKind::ImpulseResponse,
                &payload_locked,
                src_locked.clone(),
                10,
            )
            .is_ok()
    );
    assert!(
        store
            .ingest_asset(
                "asset-free",
                "临时录音",
                AssetObjectKind::WaveformPeak,
                &payload_free,
                src_free.clone(),
                10,
            )
            .is_ok()
    );

    let mut protected_assets = BTreeSet::new();
    protected_assets.insert("asset-locked".to_string());
    assert!(
        store
            .acquire_lock(GcLock {
                lock_id: "lock-backup".to_string(),
                reason: "离线导出备份中".to_string(),
                acquired_at_tick: 20,
                expires_at_tick: Some(500),
                protected_assets,
            })
            .is_ok()
    );

    store.release_all_for_source(&src_locked);
    store.release_all_for_source(&src_free);

    let mark = store.mark_orphans(100);
    assert_eq!(mark.newly_marked_assets, 1);
    assert_eq!(mark.protected_skipped_assets, 1);

    let sweep_grace = store.sweep_expired(199);
    assert_eq!(sweep_grace.reclaimed_assets.len(), 0);
    assert_eq!(sweep_grace.retained_in_grace, 1);

    let sweep_ok = store.sweep_expired(200);
    assert!(!sweep_ok.blocked_by_integrity);
    assert_eq!(sweep_ok.reclaimed_assets, vec!["asset-free".to_string()]);
    assert_eq!(sweep_ok.reclaimed_bytes, 96);
    assert!(store.get_asset("asset-free").is_none());
    assert!(store.get_asset("asset-locked").is_some());

    assert!(store.release_lock("lock-backup").is_ok());
    let mark_unlocked = store.mark_orphans(210);
    assert_eq!(mark_unlocked.newly_marked_assets, 1);
    let sweep_unlocked = store.sweep_expired(310);
    assert_eq!(
        sweep_unlocked.reclaimed_assets,
        vec!["asset-locked".to_string()]
    );
    assert_eq!(store.storage_stats().chunk_count, 0);
}

#[test]
fn integrity_scan_detects_bit_rot_blocks_gc_and_allows_repair() {
    let mut store = make_store();
    let payload = make_pattern_bytes(128, 73);
    let src = RefSource::AudioClip {
        project_id: "proj-4".to_string(),
        track_id: "t-main".to_string(),
        clip_id: "c-1".to_string(),
    };

    let manifest = match store.ingest_asset(
        "asset-check",
        "待检测音频",
        AssetObjectKind::AudioPcm,
        &payload,
        src.clone(),
        10,
    ) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "写入失败：{err}");
            return;
        }
    };

    let first_digest = manifest.chunk_digests[0];
    let original_bytes = match store.get_chunk(&first_digest) {
        Some(chunk) => chunk.payload.clone(),
        None => {
            assert!(false, "未找到首个数据块");
            return;
        }
    };

    assert!(store.scan_integrity().is_healthy());
    if let Some(chunk) = store.chunks.get_mut(&first_digest) {
        chunk.payload[0] ^= 0xff;
    }

    let bad_report = store.scan_integrity();
    assert!(!bad_report.is_healthy());
    assert!(
        bad_report
            .issues
            .iter()
            .any(|issue| issue.kind == IntegrityIssueKind::DigestMismatch)
    );

    store.release_all_for_source(&src);
    store.mark_orphans(20);
    let blocked_sweep = store.sweep_expired(200);
    assert!(blocked_sweep.blocked_by_integrity);
    assert!(store.get_asset("asset-check").is_some());

    let wrong_repair = store.repair_chunk_from_bytes(&first_digest, b"wrong");
    assert!(matches!(wrong_repair, Err(CasError::IntegrityViolation(_))));
    assert!(
        store
            .repair_chunk_from_bytes(&first_digest, &original_bytes)
            .is_ok()
    );
    assert!(store.scan_integrity().is_healthy());
}

#[test]
fn quota_enforcement_and_bundle_manifest_deduplication() {
    let config = StoreConfig {
        chunking: ChunkingPolicy {
            min_chunk_bytes: 16,
            target_chunk_bytes: 32,
            max_chunk_bytes: 64,
        },
        gc: GcPolicy::default(),
        quota: QuotaPolicy {
            soft_limit_bytes: 80,
            hard_limit_bytes: 160,
            max_chunk_count: None,
            max_asset_count: Some(3),
        },
        default_codec: CompressionCodec::CompactAudioArchive,
    };
    let mut store = match ContentAddressableStore::new(config) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    let sample = make_pattern_bytes(100, 17);
    let src = RefSource::PinnedArchive {
        label: "打包集合".to_string(),
    };
    assert!(
        store
            .ingest_asset(
                "a1",
                "采样资产1",
                AssetObjectKind::PluginPreset,
                &sample,
                src.clone(),
                1,
            )
            .is_ok()
    );
    assert_eq!(
        store.storage_stats().quota_status,
        QuotaStatus::SoftLimitExceeded
    );

    assert!(
        store
            .ingest_asset(
                "a2",
                "采样资产2",
                AssetObjectKind::MidiSequence,
                &sample,
                src.clone(),
                2,
            )
            .is_ok()
    );

    let too_big = make_pattern_bytes(180, 3);
    let err = store.ingest_asset(
        "a3",
        "超限采样",
        AssetObjectKind::AutomationCurve,
        &too_big,
        src,
        3,
    );
    assert!(matches!(err, Err(CasError::QuotaExceeded(_))));

    let bundle = match store.build_bundle_manifest(
        "bundle-001",
        10,
        &["a1".to_string(), "a2".to_string()],
        CompressionCodec::CompactAudioArchive,
    ) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "构建打包清单失败：{err}");
            return;
        }
    };
    assert_eq!(bundle.total_raw_bytes, 100);
    assert!(bundle.total_compressed_bytes < bundle.total_raw_bytes);
    assert!(!bundle.entries.is_empty());
    assert_eq!(bundle.entries[0].offset_bytes, 0);
}
