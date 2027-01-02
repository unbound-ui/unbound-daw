use super::{
    AssetKind, CasStoreError, ContentDedupCasStore, ContentDigest, GcPolicy, LinkKind,
    ObjectHealth, PinReason, ReferenceKey, StoragePolicy,
};

fn make_owner(kind: LinkKind, id: &str) -> Result<ReferenceKey, CasStoreError> {
    ReferenceKey::new(kind, id)
}

#[test]
fn sha256_deterministic_addressing_and_shard_path() -> Result<(), CasStoreError> {
    let empty = ContentDigest::compute(b"");
    assert_eq!(
        empty.to_hex(),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );

    let abc = ContentDigest::compute(b"abc");
    assert_eq!(
        abc.to_hex(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );

    let parsed = ContentDigest::from_hex(&abc.to_hex())?;
    assert_eq!(parsed, abc);

    let shard = abc.shard_path(2)?;
    assert_eq!(shard, format!("ba/78/{}", abc.to_hex()));

    let d1 = ContentDigest::compute_with_domain("audio", b"same");
    let d2 = ContentDigest::compute_with_domain("midi", b"same");
    assert_ne!(d1, d2);

    let bad_hex = ContentDigest::from_hex("zzzz");
    assert!(matches!(
        bad_hex,
        Err(CasStoreError::InvalidDigestFormat { .. })
    ));

    Ok(())
}

#[test]
fn dedup_put_hardlink_and_virtual_ref_counting() -> Result<(), CasStoreError> {
    let mut store = ContentDedupCasStore::new(StoragePolicy::standard_studio())?;
    let payload = b"RIFF_FAKE_WAV_PAYLOAD_00112233445566778899";

    let owner_a = make_owner(LinkKind::HardLink, "proj_alpha/track_01/take_01.wav")?;
    let owner_b = make_owner(LinkKind::VirtualProjectRef, "proj_beta/clip_19")?;
    let owner_c = make_owner(LinkKind::UndoHistoryRef, "undo_step_42")?;

    let out1 = store.put_object(AssetKind::AudioPcm, payload, owner_a.clone(), None)?;
    assert!(!out1.deduplicated);
    assert_eq!(out1.bytes_written, payload.len());
    assert_eq!(out1.bytes_saved, 0);
    assert_eq!(out1.total_ref_count, 1);

    let out2 = store.put_object(
        AssetKind::AudioPcm,
        payload,
        owner_b.clone(),
        Some(out1.digest),
    )?;
    assert!(out2.deduplicated);
    assert_eq!(out2.bytes_written, 0);
    assert_eq!(out2.bytes_saved, payload.len());
    assert_eq!(out2.total_ref_count, 2);

    let dup_err = store.put_object(AssetKind::AudioPcm, payload, owner_a.clone(), None);
    assert!(matches!(
        dup_err,
        Err(CasStoreError::DuplicateReference { .. })
    ));

    let attached = store.attach_ref(out1.digest, owner_c.clone())?;
    assert_eq!(attached, 3);

    let meta = store.get_meta(out1.digest)?;
    assert_eq!(meta.hard_link_count, 1);
    assert_eq!(meta.virtual_ref_count, 2);
    assert_eq!(meta.total_ref_count(), 3);
    assert_eq!(meta.dedup_hit_count, 2);

    let metrics = store.metrics();
    assert_eq!(metrics.unique_objects, 1);
    assert_eq!(metrics.physical_bytes_used, payload.len() as u64);
    assert_eq!(metrics.logical_bytes_referenced, (payload.len() * 3) as u64);
    assert_eq!(metrics.dedup_ratio_bps(), 6666);

    assert_eq!(store.detach_ref(out1.digest, &owner_a)?, 2);
    assert_eq!(store.detach_ref(out1.digest, &owner_b)?, 1);
    assert_eq!(store.detach_ref(out1.digest, &owner_c)?, 0);

    let orphan_meta = store.get_meta(out1.digest)?;
    assert_eq!(orphan_meta.orphan_since_tick, Some(0));
    assert!(store.audit_invariants().healthy);

    Ok(())
}

#[test]
fn orphan_grace_period_gc_and_resurrection() -> Result<(), CasStoreError> {
    let mut store = ContentDedupCasStore::new(StoragePolicy::standard_studio())?;
    let gc_policy = GcPolicy::standard(100);

    let owner_1 = make_owner(LinkKind::HardLink, "proj_1/clip_a")?;
    let owner_2 = make_owner(LinkKind::VirtualProjectRef, "proj_2/clip_b")?;

    let put_1 = store.put_object(AssetKind::MidiClip, b"MIDI_DATA_A", owner_1.clone(), None)?;
    let put_2 = store.put_object(AssetKind::PeakCache, b"PEAK_DATA_B", owner_2.clone(), None)?;

    store.advance_tick(10)?;
    store.detach_ref(put_1.digest, &owner_1)?;
    store.detach_ref(put_2.digest, &owner_2)?;

    store.advance_tick(50)?;
    let dry_early = store.dry_run_gc(&gc_policy);
    assert_eq!(dry_early.scanned_orphans, 2);
    assert_eq!(dry_early.reclaimed_digests.len(), 0);
    assert_eq!(dry_early.deferred_in_grace, 2);

    let owner_resurrect = make_owner(LinkKind::SnapshotRef, "snap_2027_01")?;
    assert_eq!(store.attach_ref(put_1.digest, owner_resurrect)?, 1);
    let meta_1 = store.get_meta(put_1.digest)?;
    assert_eq!(meta_1.orphan_since_tick, None);

    store.advance_tick(110)?;
    let report = store.sweep_expired_orphans(&gc_policy);
    assert!(!report.dry_run);
    assert_eq!(report.scanned_orphans, 1);
    assert_eq!(report.reclaimed_digests, vec![put_2.digest]);
    assert_eq!(report.reclaimed_bytes, b"PEAK_DATA_B".len() as u64);

    assert!(matches!(
        store.get_meta(put_2.digest),
        Err(CasStoreError::ObjectNotFound { .. })
    ));
    assert!(store.get_payload(put_1.digest).is_ok());
    assert!(store.audit_invariants().healthy);

    let regress = store.advance_tick(5);
    assert!(matches!(
        regress,
        Err(CasStoreError::ClockRegression { .. })
    ));

    Ok(())
}

#[test]
fn pin_protection_blocks_gc_and_immediate_delete() -> Result<(), CasStoreError> {
    let mut store = ContentDedupCasStore::new(StoragePolicy::standard_studio())?;
    let gc_policy = GcPolicy::standard(10);
    let owner = make_owner(LinkKind::HardLink, "proj_freeze/stem_vocal")?;

    let put = store.put_object(
        AssetKind::StemBounce,
        b"STEM_VOCAL_BYTES",
        owner.clone(),
        None,
    )?;
    assert_eq!(
        store.pin_object(put.digest, "export_job_9", PinReason::ExportFreeze)?,
        1
    );

    let dup_pin = store.pin_object(put.digest, "export_job_9", PinReason::UserLocked);
    assert!(matches!(dup_pin, Err(CasStoreError::DuplicatePin { .. })));

    store.detach_ref(put.digest, &owner)?;
    store.advance_tick(500)?;

    let report = store.sweep_expired_orphans(&gc_policy);
    assert_eq!(report.reclaimed_digests.len(), 0);
    assert_eq!(report.protected_by_pin, 1);

    let imm = store.remove_unreferenced_immediate(put.digest);
    assert!(matches!(imm, Err(CasStoreError::ObjectPinned { .. })));

    assert_eq!(store.unpin_object(put.digest, "export_job_9")?, 0);
    let report_after = store.sweep_expired_orphans(&gc_policy);
    assert_eq!(report_after.reclaimed_digests, vec![put.digest]);
    assert!(store.audit_invariants().healthy);

    Ok(())
}

#[test]
fn corrupted_chunk_isolation_and_repair() -> Result<(), CasStoreError> {
    let mut store = ContentDedupCasStore::new(StoragePolicy::standard_studio())?;
    let gc_policy = GcPolicy::standard(1);
    let owner = make_owner(LinkKind::HardLink, "proj_ir/hall_impulse")?;
    let original = b"IMPULSE_RESPONSE_PCM_FRAME_DATA";

    let put = store.put_object(AssetKind::ImpulseResponse, original, owner.clone(), None)?;
    assert!(store.verify_object_integrity(put.digest)?);

    assert!(store.simulate_bitrot_for_test(put.digest, 4));
    assert!(!store.verify_object_integrity(put.digest)?);

    let meta = store.get_meta(put.digest)?;
    assert_eq!(meta.health, ObjectHealth::Quarantined);
    assert_eq!(store.list_quarantined().len(), 1);

    let read_err = store.get_payload(put.digest);
    assert!(matches!(
        read_err,
        Err(CasStoreError::ObjectQuarantined { .. })
    ));

    store.detach_ref(put.digest, &owner)?;
    store.advance_tick(50)?;
    let gc_report = store.sweep_expired_orphans(&gc_policy);
    assert_eq!(gc_report.reclaimed_digests.len(), 0);
    assert_eq!(gc_report.skipped_quarantined, 1);

    let wrong_repair = store.repair_quarantined_object(put.digest, b"WRONG_BYTES");
    assert!(matches!(
        wrong_repair,
        Err(CasStoreError::DigestMismatch { .. })
    ));

    store.repair_quarantined_object(put.digest, original)?;
    assert_eq!(store.list_quarantined().len(), 0);
    assert_eq!(store.get_payload(put.digest)?, original);
    assert!(store.audit_invariants().healthy);

    Ok(())
}

#[test]
fn snapshot_checksum_validation_and_quota_guards() -> Result<(), CasStoreError> {
    let policy = StoragePolicy {
        max_object_bytes: 32,
        max_total_bytes: 48,
        max_objects: 2,
        shard_depth: 2,
        default_grace_ticks: 30,
        allow_read_quarantined_metadata: true,
    };
    let mut store = ContentDedupCasStore::new(policy)?;
    let owner_1 = make_owner(LinkKind::HardLink, "proj_q/asset_1")?;
    let owner_2 = make_owner(LinkKind::HardLink, "proj_q/asset_2")?;

    let too_big = store.put_object(AssetKind::ProjectMeta, &[1u8; 33], owner_1.clone(), None);
    assert!(matches!(too_big, Err(CasStoreError::ObjectTooLarge { .. })));

    store.put_object(AssetKind::ProjectMeta, &[2u8; 28], owner_1.clone(), None)?;
    let over_quota = store.put_object(AssetKind::ProjectMeta, &[3u8; 28], owner_2.clone(), None);
    assert!(matches!(
        over_quota,
        Err(CasStoreError::StorageQuotaExceeded { .. })
    ));

    let snapshot = store.encode_snapshot();
    assert!(ContentDedupCasStore::verify_snapshot_checksum(&snapshot).is_ok());

    let tampered = snapshot.replace("proj_q/asset_1", "proj_q/asset_X");
    assert!(matches!(
        ContentDedupCasStore::verify_snapshot_checksum(&tampered),
        Err(CasStoreError::SnapshotCorrupted { .. })
    ));

    let err_text = format!(
        "{}",
        CasStoreError::ObjectNotFound {
            digest: String::from("abcd"),
        }
    );
    assert!(err_text.contains("未找到"));

    Ok(())
}
