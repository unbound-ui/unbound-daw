use std::collections::{BTreeMap, BTreeSet};

use super::{
    AssetDedupStoreIndex, AssetId, AssetKind, DedupStoreConfig, DedupStoreError, EvictionPolicy,
    IngestOutcome, ProjectId, Sha256Digest, Sha256Hasher, StorageTier, VerificationMode,
    VerificationStatus, deserialize_snapshot, normalize_asset_path, serialize_snapshot,
    sha256_digest, sha256_hex,
};

#[test]
fn sha256_standard_vectors_match_fips() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let mut hasher = Sha256Hasher::new();
    hasher.update(b"abcdbcdecdefdefgefghfghighij");
    hasher.update(b"hijkijkljklmklmnlmnomnopnopq");
    assert_eq!(
        hasher.finalize().to_hex(),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
    let parsed = Sha256Digest::from_hex(&sha256_hex(b"unbound-daw"));
    assert!(parsed.is_ok());
    if let Ok(d) = parsed {
        assert_eq!(d.shard_path(2).split('/').count(), 3);
    }
    assert!(Sha256Digest::from_hex("1234").is_err());
    assert!(Sha256Digest::from_hex(&"z".repeat(64)).is_err());
}

#[test]
fn path_normalization_and_validation() {
    let ok = normalize_asset_path("Audio\\Kick\\Main_01.WAV", false);
    assert_eq!(ok, Ok("audio/kick/main_01.wav".to_string()));
    let case_keep = normalize_asset_path("./Stems//Vocal.flac", true);
    assert_eq!(case_keep, Ok("Stems/Vocal.flac".to_string()));

    assert!(normalize_asset_path("", false).is_err());
    assert!(normalize_asset_path("/abs/file.wav", false).is_err());
    assert!(normalize_asset_path("C:\\music\\loop.wav", false).is_err());
    assert!(normalize_asset_path("audio/../secret.wav", false).is_err());
    assert!(normalize_asset_path("audio/bad.", false).is_err());
    assert!(normalize_asset_path("audio/bad\0.wav", false).is_err());
}

#[test]
fn ingest_deduplication_and_savings_accounting() {
    let config = DedupStoreConfig::default();
    let mut store = match AssetDedupStoreIndex::new(config) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    let payload = vec![0x42u8; 4096];
    let mut tags = BTreeSet::new();
    tags.insert("drum".to_string());

    let r1 = store.ingest_bytes(
        AssetId(1),
        ProjectId(10),
        "Audio/Kick.wav",
        AssetKind::AudioWav,
        &payload,
        tags.clone(),
        100,
    );
    assert!(r1.is_ok());
    if let Ok(receipt) = r1 {
        assert_eq!(receipt.outcome, IngestOutcome::StoredNew);
        assert_eq!(receipt.physical_bytes_added, 4096);
        assert_eq!(receipt.logical_bytes_saved, 0);
        assert_eq!(receipt.ref_count_after, 1);
    }

    let r2 = store.ingest_bytes(
        AssetId(2),
        ProjectId(20),
        "Samples/KickCopy.wav",
        AssetKind::AudioWav,
        &payload,
        tags,
        120,
    );
    assert!(r2.is_ok());
    if let Ok(receipt) = r2 {
        assert_eq!(receipt.outcome, IngestOutcome::DeduplicatedExisting);
        assert_eq!(receipt.physical_bytes_added, 0);
        assert_eq!(receipt.logical_bytes_saved, 4096);
        assert_eq!(receipt.ref_count_after, 2);
    }

    let stats = store.savings_stats();
    assert_eq!(stats.unique_blobs, 1);
    assert_eq!(stats.total_logical_assets, 2);
    assert_eq!(stats.physical_bytes, 4096);
    assert_eq!(stats.logical_bytes, 8192);
    assert_eq!(stats.saved_bytes, 4096);
    assert_eq!(stats.space_saving_bps, 5000);
    assert!(store.audit_invariants().is_clean());
    assert!(store.render_dashboard_zh().contains("节省空间: 4096 B"));
}

#[test]
fn remove_pin_grace_period_and_gc_execution() {
    let config = DedupStoreConfig {
        grace_period_ticks: 500,
        eviction_policy: EvictionPolicy::LargestUnreferencedFirst,
        ..DedupStoreConfig::default()
    };
    let mut store = match AssetDedupStoreIndex::new(config) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    let data_small = vec![1u8; 256];
    let data_large = vec![2u8; 1024];
    assert!(
        store
            .ingest_bytes(
                AssetId(1),
                ProjectId(1),
                "a.wav",
                AssetKind::AudioWav,
                &data_small,
                BTreeSet::new(),
                10,
            )
            .is_ok()
    );
    assert!(
        store
            .ingest_bytes(
                AssetId(2),
                ProjectId(1),
                "b.wav",
                AssetKind::AudioWav,
                &data_large,
                BTreeSet::new(),
                10,
            )
            .is_ok()
    );
    assert!(store.set_asset_pinned(AssetId(1), true).is_ok());
    assert!(matches!(
        store.remove_asset(AssetId(1), 20),
        Err(DedupStoreError::AssetPinned(_))
    ));
    assert!(store.set_asset_pinned(AssetId(1), false).is_ok());
    assert!(store.remove_asset(AssetId(1), 100).is_ok());
    assert!(store.remove_asset(AssetId(2), 100).is_ok());

    let plan_early = store.plan_gc(300);
    assert_eq!(plan_early.candidates.len(), 0);
    assert_eq!(plan_early.skipped_grace_period, 2);

    let digest_small = sha256_digest(&data_small);
    assert!(store.set_blob_pinned(digest_small, true).is_ok());

    let plan_ready = store.plan_gc(700);
    assert_eq!(plan_ready.candidates.len(), 1);
    assert_eq!(plan_ready.skipped_pinned, 1);
    assert_eq!(plan_ready.total_reclaimable_bytes, 1024);

    let report = store.execute_gc(&plan_ready);
    assert!(report.is_ok());
    if let Ok(exec) = report {
        assert_eq!(exec.reclaimed_blobs, 1);
        assert_eq!(exec.reclaimed_bytes, 1024);
        assert_eq!(exec.remaining_physical_bytes, 256);
    }
    assert!(store.audit_invariants().is_clean());
}

#[test]
fn verification_detects_corruption_and_missing_blobs() {
    let config = DedupStoreConfig {
        verify_interval_ticks: 100,
        ..DedupStoreConfig::default()
    };
    let mut store = match AssetDedupStoreIndex::new(config) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    let good = b"clean audio payload".to_vec();
    let bad = b"corrupted later payload".to_vec();
    let missing = b"vanished payload".to_vec();
    let d_good = sha256_digest(&good);
    let d_bad = sha256_digest(&bad);
    let d_missing = sha256_digest(&missing);

    assert!(
        store
            .ingest_bytes(
                AssetId(1),
                ProjectId(1),
                "good.wav",
                AssetKind::AudioWav,
                &good,
                BTreeSet::new(),
                0,
            )
            .is_ok()
    );
    assert!(
        store
            .ingest_bytes(
                AssetId(2),
                ProjectId(1),
                "bad.wav",
                AssetKind::AudioWav,
                &bad,
                BTreeSet::new(),
                0,
            )
            .is_ok()
    );
    assert!(
        store
            .ingest_bytes(
                AssetId(3),
                ProjectId(1),
                "missing.wav",
                AssetKind::AudioWav,
                &missing,
                BTreeSet::new(),
                0,
            )
            .is_ok()
    );

    let mut disk = BTreeMap::new();
    disk.insert(d_good, good);
    let mut tampered = bad;
    tampered[0] ^= 0xff;
    disk.insert(d_bad, tampered);

    let periodic_skip = store.verify_batch(&disk, VerificationMode::PeriodicScheduled, 50);
    assert_eq!(periodic_skip.skipped_count, 3);

    let report = store.verify_batch(&disk, VerificationMode::FullByteHash, 200);
    assert!(!report.all_healthy());
    assert_eq!(report.healthy_count, 1);
    assert_eq!(report.mismatch_count, 1);
    assert_eq!(report.missing_count, 1);
    assert!(report.render_summary_zh().contains("校验和异常 1 项"));

    if let Some(blob) = store.lookup_blob(d_bad) {
        assert!(blob.corrupted);
        assert_eq!(blob.verify_failures, 1);
    }
    if let Some(blob) = store.lookup_blob(d_missing) {
        assert!(blob.corrupted);
    }
    let audit = store.audit_invariants();
    assert!(!audit.is_clean());
    assert!(audit.render_summary_zh().contains("严重 2 项"));

    let size_only = store.verify_batch(&disk, VerificationMode::SizeOnlyQuick, 210);
    assert_eq!(size_only.healthy_count, 2);
    assert_eq!(size_only.missing_count, 1);
    let mut found_healthy = false;
    for r in size_only.results {
        if r.digest == d_good && r.status == VerificationStatus::Healthy {
            found_healthy = true;
        }
    }
    assert!(found_healthy);
}

#[test]
fn snapshot_roundtrip_and_tamper_rejection() {
    let config = DedupStoreConfig::default();
    let mut store = match AssetDedupStoreIndex::new(config) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    let mut tags = BTreeSet::new();
    tags.insert("vocal".to_string());
    tags.insert("lead".to_string());
    assert!(
        store
            .ingest_bytes(
                AssetId(7),
                ProjectId(99),
                "Vocals/Lead_Take3.flac",
                AssetKind::AudioFlac,
                b"vocal stem data",
                tags,
                500,
            )
            .is_ok()
    );
    let digest = sha256_digest(b"vocal stem data");
    assert!(
        store
            .set_blob_tier(digest, StorageTier::WarmPool, 520)
            .is_ok()
    );

    let snap = store.snapshot();
    let encoded = serialize_snapshot(&snap);
    let decoded = match deserialize_snapshot(&encoded) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "快照反序列化失败: {e}");
            return;
        }
    };
    let restored = match AssetDedupStoreIndex::restore_from_snapshot(&decoded) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "快照恢复失败: {e}");
            return;
        }
    };
    assert_eq!(restored.epoch(), store.epoch());
    assert_eq!(
        restored.savings_stats().unique_blobs,
        store.savings_stats().unique_blobs
    );
    assert!(restored.audit_invariants().is_clean());
    if let Some(blob) = restored.lookup_blob(digest) {
        assert_eq!(blob.tier, StorageTier::WarmPool);
    }

    let tampered = encoded.replace("Vocals/Lead_Take3.flac", "vocals/hacked.flac");
    if let Ok(bad_snap) = deserialize_snapshot(&tampered) {
        assert!(matches!(
            AssetDedupStoreIndex::restore_from_snapshot(&bad_snap),
            Err(DedupStoreError::ChecksumMismatch { .. })
        ));
    }
}
