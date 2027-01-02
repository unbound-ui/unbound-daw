use super::{
    AssetKind, AssetRefId, ContentAddressableStore, ContentDigest, GcPolicy, HashAlgorithm,
    IntegrityState, RootPinId, StoreConfig, StoreError, compute_fnv1a64, compute_sha256,
};

fn digest_hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

#[test]
fn sha256_matches_standard_vectors() {
    let empty_hash = digest_hex(&compute_sha256(b""));
    assert_eq!(
        empty_hash,
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    let abc_hash = digest_hex(&compute_sha256(b"abc"));
    assert_eq!(
        abc_hash,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let fnv_a = compute_fnv1a64(b"unbound-daw");
    let fnv_b = compute_fnv1a64(b"unbound-daw");
    assert_eq!(fnv_a, fnv_b);
    assert_ne!(fnv_a, compute_fnv1a64(b"unbound-daw-2"));
}

#[test]
fn digest_roundtrip_and_shard_path() {
    let digest = ContentDigest::compute(HashAlgorithm::Sha256, b"kick-drum-pcm");
    let canonical = digest.to_canonical_key();
    let parsed = ContentDigest::parse_canonical_key(&canonical);
    assert_eq!(parsed, Ok(digest.clone()));
    let shard = digest.shard_path(2);
    assert!(shard.is_ok());
    if let Ok(path) = shard {
        assert!(path.starts_with("objects/sha256/"));
        assert!(path.ends_with(&digest.to_hex()));
    }
    assert!(matches!(
        digest.shard_path(0),
        Err(StoreError::InvalidConfig { .. })
    ));
    assert!(matches!(
        ContentDigest::parse_canonical_key("md5:deadbeef"),
        Err(StoreError::InvalidDigestFormat { .. })
    ));
}

#[test]
fn dedup_saves_bytes_and_tracks_ratio() {
    let mut store = match ContentAddressableStore::new(StoreConfig::default()) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    let payload = vec![0x42u8; 4096];
    let first = match store.put_asset(AssetKind::AudioPcm, &payload, 10) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "首次写入失败：{e}");
            return;
        }
    };
    let second = match store.put_asset(AssetKind::AudioPcm, &payload, 20) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "重复写入失败：{e}");
            return;
        }
    };
    assert!(!first.deduplicated);
    assert!(second.deduplicated);
    assert_eq!(first.digest, second.digest);
    let stats = store.stats();
    assert_eq!(stats.object_count, 1);
    assert_eq!(stats.total_physical_bytes, 4096);
    assert_eq!(stats.total_logical_bytes, 8192);
    assert_eq!(stats.dedup_hit_count, 1);
    assert_eq!(stats.saved_bytes, 4096);
    assert_eq!(stats.dedup_ratio_bps, 5000);
    let audit = store.audit_invariants();
    assert!(audit.healthy, "审计失败：{:?}", audit.issues);
}

#[test]
fn ref_binding_and_gc_grace_period() {
    let mut store = match ContentAddressableStore::new(StoreConfig::default()) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    let a = match store.put_asset(AssetKind::AudioPcm, b"alpha-take-1", 100) {
        Ok(v) => v.digest,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let b = match store.put_asset(AssetKind::MidiSequence, b"beta-midi-1", 100) {
        Ok(v) => v.digest,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let c = match store.put_asset(AssetKind::PluginPreset, b"gamma-preset", 100) {
        Ok(v) => v.digest,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let ref_clip = match AssetRefId::new("track/1/clip/1") {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let pin_snap = match RootPinId::new("snapshot/autosave/1") {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(store.bind_ref(ref_clip.clone(), &a, 110).is_ok());
    assert!(store.pin_root(pin_snap.clone(), &b, 110).is_ok());

    let policy = GcPolicy {
        grace_ticks: 500,
        max_reclaim_objects: None,
        max_reclaim_bytes: None,
        reclaim_corrupted_if_unreferenced: true,
        dry_run: false,
    };

    let early_report = store.run_gc(400, &policy);
    assert_eq!(early_report.reachable_objects, 2);
    assert_eq!(early_report.grace_protected_objects, 1);
    assert_eq!(early_report.reclaimed_objects, 0);
    assert!(store.exists(&c));

    let dry_policy = GcPolicy {
        dry_run: true,
        ..policy.clone()
    };
    let dry_report = store.run_gc(700, &dry_policy);
    assert!(dry_report.dry_run);
    assert_eq!(dry_report.reclaimed_objects, 0);
    assert_eq!(dry_report.reclaimed_digests.len(), 1);
    assert!(store.exists(&c));

    let real_report = store.run_gc(700, &policy);
    assert_eq!(real_report.reclaimed_objects, 1);
    assert!(!store.exists(&c));
    assert!(store.exists(&a));
    assert!(store.exists(&b));

    assert!(store.unbind_ref(&ref_clip, 800).is_ok());
    assert!(store.unpin_root(&pin_snap, 800).is_ok());
    let final_report = store.run_gc(1500, &policy);
    assert_eq!(final_report.reclaimed_objects, 2);
    assert_eq!(store.stats().object_count, 0);
    assert_eq!(store.stats().total_physical_bytes, 0);
    assert!(store.audit_invariants().healthy);
}

#[test]
fn corruption_detection_and_fast_reclaim() {
    let mut store = match ContentAddressableStore::new(StoreConfig::default()) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let item = match store.put_asset(AssetKind::ImpulseResponse, b"hall-ir-data", 10) {
        Ok(v) => v.digest,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    store.corrupt_object_for_test(&item);
    let read_err = store.get_bytes(&item, 20);
    assert!(matches!(read_err, Err(StoreError::ChecksumMismatch { .. })));
    let meta = store.metadata(&item);
    assert!(meta.is_some());
    if let Some(m) = meta {
        assert_eq!(m.integrity_state, IntegrityState::Corrupted);
    }
    let scrub = store.scrub_all(25);
    assert_eq!(scrub.scanned_objects, 1);
    assert_eq!(scrub.verified_objects, 0);
    assert_eq!(scrub.corrupted_digests.len(), 1);
    let gc = store.run_gc(30, &GcPolicy::default());
    assert_eq!(gc.reclaimed_objects, 1);
    assert!(!store.exists(&item));
}

#[test]
fn quota_and_manifest_integrity() {
    let config = StoreConfig {
        algorithm: HashAlgorithm::Fnv1a64,
        max_total_bytes: 16,
        max_object_count: 2,
        max_single_object_bytes: 10,
        shard_depth: 1,
        auto_verify_on_read: true,
        enable_dedup: true,
    };
    let mut store = match ContentAddressableStore::new(config) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(matches!(
        store.put_asset(AssetKind::GenericBlob, b"0123456789abcdef", 1),
        Err(StoreError::SingleObjectTooLarge { .. })
    ));
    let d1 = match store.put_asset(AssetKind::GenericBlob, b"1234567890", 1) {
        Ok(v) => v.digest,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(matches!(
        store.put_asset(AssetKind::GenericBlob, b"abcdefg", 2),
        Err(StoreError::QuotaExceededBytes { .. })
    ));
    let manifest = store.export_manifest();
    let count = ContentAddressableStore::verify_manifest_text(&manifest);
    assert_eq!(count, Ok(1));
    let tampered = manifest.replace("generic_blob", "audio_pcm");
    assert!(matches!(
        ContentAddressableStore::verify_manifest_text(&tampered),
        Err(StoreError::ManifestInvalid { .. })
    ));
    assert!(store.verify_object(&d1, 5).is_ok());
}

#[test]
fn errors_are_simplified_chinese_and_no_dedup_mode_rejects_dup() {
    let config = StoreConfig {
        enable_dedup: false,
        ..StoreConfig::default()
    };
    let mut store = match ContentAddressableStore::new(config) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(store.put_asset(AssetKind::WaveformPeak, b"peak", 1).is_ok());
    let dup = store.put_asset(AssetKind::WaveformPeak, b"peak", 2);
    assert!(matches!(
        dup,
        Err(StoreError::DuplicateCollisionRejected { .. })
    ));
    if let Err(err) = dup {
        let msg = err.to_string();
        assert!(msg.contains("拒绝重复内容对象"), "非中文错误：{msg}");
    }
    let bad_ref = AssetRefId::new("   ");
    assert!(matches!(bad_ref, Err(StoreError::InvalidIdentifier { .. })));
    if let Err(err) = bad_ref {
        assert!(err.to_string().contains("不能为空"));
    }
}
