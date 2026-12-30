use std::time::Instant;

use crate::hot_backup_vault::{
    BackupSlotIntegrity, DEFAULT_RING_SLOT_COUNT, HOT_BACKUP_SCHEMA_V1, HOT_BACKUP_VAULT_EXT_KEY,
    HotBackupError, HotBackupVaultEngine, WAL_FRAME_MAGIC, WalDeltaFrame, crc32c, crc32c_update,
    decode_vault_json, decode_wal_stream_with_tail_recovery, encode_vault_json, fnv1a_64,
    fnv1a_64_update, load_hot_backup_vault, remove_hot_backup_vault, save_hot_backup_vault,
};
use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

fn make_test_project() -> Result<Project, String> {
    let bpm = BpmMilli::new(120_000).map_err(|e| e.to_string())?;
    let ts = TimeSignature::new(4, BeatUnit::Quarter).map_err(|e| e.to_string())?;
    let name = NonEmptyString::new("热备份测试工程").map_err(|e| e.to_string())?;
    Ok(Project::new(name, Timebase::new(bpm, ts)))
}

fn deterministic_payload(seed: u64, len: usize) -> Vec<u8> {
    let mut state = seed ^ 0x9E37_79B9_7F4A_7C15;
    let mut out = Vec::with_capacity(len);
    for idx in 0..len {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        out.push(((state >> 24) as u8) ^ (idx as u8));
    }
    out
}

#[test]
fn crc32c_standard_vector_and_fnv64_incremental_match() {
    assert_eq!(crc32c(b"123456789"), 0xE306_9283);

    let full = deterministic_payload(42, 1024);
    let split = 333;
    let oneshot_crc = crc32c(&full);
    let inc_crc = crc32c_update(crc32c_update(0, &full[..split]), &full[split..]);
    assert_eq!(oneshot_crc, inc_crc);

    let oneshot_fnv = fnv1a_64(&full);
    let inc_fnv = fnv1a_64_update(fnv1a_64(&full[..split]), &full[split..]);
    assert_eq!(oneshot_fnv, inc_fnv);

    let mut mutated = full.clone();
    mutated[511] ^= 0x01;
    assert_ne!(crc32c(&mutated), oneshot_crc);
    assert_ne!(fnv1a_64(&mutated), oneshot_fnv);
}

#[test]
fn wal_frame_encode_decode_and_chain_verification() -> Result<(), String> {
    let f1 = WalDeltaFrame::new(1, 0, b"tx-1-track-gain".to_vec()).map_err(|e| e.to_string())?;
    let f2 = WalDeltaFrame::new(2, f1.frame_crc32c, b"tx-2-midi-note".to_vec())
        .map_err(|e| e.to_string())?;

    let bytes1 = f1.encode_bytes();
    let bytes2 = f2.encode_bytes();
    let mut combined = Vec::new();
    combined.extend_from_slice(&bytes1);
    combined.extend_from_slice(&bytes2);

    let scan = decode_wal_stream_with_tail_recovery(&combined, 0, 0);
    assert!(!scan.tail_truncated);
    assert_eq!(scan.discarded_tail_bytes, 0);
    assert_eq!(scan.valid_frames.len(), 2);
    assert_eq!(scan.valid_frames[0], f1);
    assert_eq!(scan.valid_frames[1], f2);
    Ok(())
}

#[test]
fn fault_injection_power_loss_truncation_50_scenarios() -> Result<(), String> {
    let mut engine = HotBackupVaultEngine::new(DEFAULT_RING_SLOT_COUNT, 1024 * 1024)
        .map_err(|e| e.to_string())?;

    let snap1 = deterministic_payload(101, 512);
    engine
        .record_snapshot_bytes(1, 1_700_000_000_000, &snap1, "初始自动快照")
        .map_err(|e| e.to_string())?;
    for lsn in 1_u64..=12 {
        let delta = deterministic_payload(200 + lsn, 96);
        engine
            .append_wal_tx(lsn, &delta)
            .map_err(|e| e.to_string())?;
    }
    let full_stream = engine.export_wal_stream();
    assert!(!full_stream.is_empty());

    let mut verified_cases = 0_usize;
    for pct in 0_usize..50_usize {
        let keep_len = (full_stream.len() * (pct * 2)) / 100;
        let truncated = &full_stream[..keep_len];
        let mut recovery_engine = HotBackupVaultEngine::new(DEFAULT_RING_SLOT_COUNT, 1024 * 1024)
            .map_err(|e| e.to_string())?;
        recovery_engine
            .record_snapshot_bytes(1, 1_700_000_000_000, &snap1, "初始自动快照")
            .map_err(|e| e.to_string())?;
        let scan = recovery_engine.ingest_raw_wal_stream(truncated);
        let plan = recovery_engine.inspect_and_plan_recovery();
        assert!(plan.unclean_shutdown_detected);
        assert_eq!(plan.latest_healthy_slot, Some(0));
        assert_eq!(plan.recovered_tx_count as usize, scan.valid_frames.len());
        assert_eq!(plan.discarded_corrupt_tail_bytes, scan.discarded_tail_bytes);

        let restored = recovery_engine
            .execute_atomic_restore(0)
            .map_err(|e| e.to_string())?;
        assert_eq!(restored.base_payload, snap1);
        assert_eq!(restored.replayed_tx_count as usize, scan.valid_frames.len());
        if keep_len > 0 && scan.discarded_tail_bytes > 0 {
            assert_eq!(
                restored.slot_meta.integrity,
                BackupSlotIntegrity::TailTruncatedRecovered
            );
        }
        verified_cases += 1;
    }
    assert_eq!(verified_cases, 50);
    Ok(())
}

#[test]
fn fault_injection_single_bit_flip_50_scenarios() -> Result<(), String> {
    let mut base_engine = HotBackupVaultEngine::new(DEFAULT_RING_SLOT_COUNT, 1024 * 1024)
        .map_err(|e| e.to_string())?;

    let snap1 = deterministic_payload(301, 256);
    let snap2 = deterministic_payload(302, 256);
    base_engine
        .record_snapshot_bytes(1, 1_700_000_001_000, &snap1, "槽位一备份")
        .map_err(|e| e.to_string())?;
    for lsn in 1_u64..=6 {
        base_engine
            .append_wal_tx(lsn, &deterministic_payload(400 + lsn, 64))
            .map_err(|e| e.to_string())?;
    }
    base_engine
        .record_snapshot_bytes(2, 1_700_000_002_000, &snap2, "槽位二备份")
        .map_err(|e| e.to_string())?;
    for lsn in 7_u64..=12 {
        base_engine
            .append_wal_tx(lsn, &deterministic_payload(400 + lsn, 64))
            .map_err(|e| e.to_string())?;
    }

    let mut verified_cases = 0_usize;

    for case_idx in 0_usize..25_usize {
        let mut engine = base_engine.clone();
        if let Some(slot_rec) = engine.slots_map_mut().get_mut(&1) {
            let bit_mask = 1_u8 << (case_idx % 8);
            if case_idx < 15 {
                let offset = (case_idx * 13) % slot_rec.payload.len();
                slot_rec.payload[offset] ^= bit_mask;
            } else if case_idx < 20 {
                slot_rec.meta.payload_crc32c ^= 1_u32 << (case_idx % 32);
            } else {
                slot_rec.meta.payload_fnv64 ^= 1_u64 << (case_idx % 64);
            }
        }
        let plan = engine.inspect_and_plan_recovery();
        assert_eq!(plan.latest_healthy_slot, Some(0));
        let corrupted_slot_meta = plan.slots.iter().find(|s| s.slot_index == 1);
        assert!(matches!(
            corrupted_slot_meta.map(|s| s.integrity),
            Some(BackupSlotIntegrity::CorruptedRejected)
        ));
        assert!(matches!(
            engine.execute_atomic_restore(1),
            Err(HotBackupError::SlotCorrupted { slot_index: 1, .. })
        ));
        let fallback = engine
            .execute_latest_healthy_restore()
            .map_err(|e| e.to_string())?;
        assert_eq!(fallback.slot_meta.slot_index, 0);
        assert_eq!(fallback.base_payload, snap1);
        assert_eq!(fallback.replayed_tx_count, 12);
        verified_cases += 1;
    }

    let full_wal = base_engine.export_wal_stream();
    for case_idx in 0_usize..25_usize {
        let mut corrupted_wal = full_wal.clone();
        let byte_pos = ((case_idx + 1) * corrupted_wal.len()) / 26;
        let bit_mask = 1_u8 << (case_idx % 8);
        corrupted_wal[byte_pos] ^= bit_mask;

        let mut engine = base_engine.clone();
        let scan = engine.ingest_raw_wal_stream(&corrupted_wal);
        assert!(scan.tail_truncated);
        assert!(scan.discarded_tail_bytes > 0);
        assert!(scan.valid_frames.len() < 12);

        let restored = engine
            .execute_latest_healthy_restore()
            .map_err(|e| e.to_string())?;
        assert_eq!(restored.slot_meta.slot_index, 1);
        assert_eq!(
            restored.discarded_corrupt_tail_bytes,
            scan.discarded_tail_bytes
        );
        verified_cases += 1;
    }

    assert_eq!(verified_cases, 50);
    Ok(())
}

#[test]
fn fault_injection_out_of_order_and_cascading_slot_corruption_50_scenarios() -> Result<(), String> {
    let mut base_engine = HotBackupVaultEngine::new(DEFAULT_RING_SLOT_COUNT, 2 * 1024 * 1024)
        .map_err(|e| e.to_string())?;

    for gen_seq in 1_u64..=6 {
        let snap = deterministic_payload(500 + gen_seq, 200);
        base_engine
            .record_snapshot_bytes(
                gen_seq,
                1_700_000_000_000 + gen_seq * 1000,
                &snap,
                &format!("快照世代-{gen_seq}"),
            )
            .map_err(|e| e.to_string())?;
        for step in 1_u64..=4 {
            let lsn = (gen_seq - 1) * 4 + step;
            base_engine
                .append_wal_tx(lsn, &deterministic_payload(700 + lsn, 48))
                .map_err(|e| e.to_string())?;
        }
    }

    let mut verified_cases = 0_usize;

    for corrupt_idx in 0_usize..20_usize {
        let mut engine = base_engine.clone();
        let target_frame_idx = corrupt_idx % 20;
        let frames = engine.wal_frames_mut();
        match corrupt_idx % 4 {
            0 => {
                if target_frame_idx + 1 < frames.len() {
                    frames.swap(target_frame_idx, target_frame_idx + 1);
                }
            }
            1 => {
                frames[target_frame_idx].lsn = 0;
            }
            2 => {
                frames[target_frame_idx].prev_crc32c ^= 0xDEAD_BEEF;
            }
            _ => {
                frames[target_frame_idx].magic = *b"XXXX";
            }
        }
        let plan = engine.inspect_and_plan_recovery();
        assert_eq!(plan.latest_healthy_slot, Some(5));
        assert!(plan.discarded_corrupt_tail_bytes > 0);
        let restored = engine
            .execute_latest_healthy_restore()
            .map_err(|e| e.to_string())?;
        assert_eq!(restored.slot_meta.slot_index, 5);
        assert!(restored.discarded_corrupt_tail_bytes > 0);
        verified_cases += 1;
    }

    for dup_idx in 0_usize..10_usize {
        let mut engine = base_engine.clone();
        let frames = engine.wal_frames_mut();
        let pos = 1 + (dup_idx % 10);
        frames[pos].lsn = frames[pos - 1].lsn;
        let plan = engine.inspect_and_plan_recovery();
        assert!(plan.discarded_corrupt_tail_bytes > 0);
        verified_cases += 1;
    }

    for cascade_case in 0_usize..20_usize {
        let mut engine = base_engine.clone();
        let corrupt_count = 1 + (cascade_case % 5);
        for offset in 0..corrupt_count {
            let slot_idx = (5 - offset) as u16;
            if let Some(rec) = engine.slots_map_mut().get_mut(&slot_idx) {
                if cascade_case % 2 == 0 {
                    rec.magic = *b"BAD!";
                } else {
                    rec.record_crc32c ^= 0x00FF_00FF;
                }
            }
        }
        let expected_healthy = (5 - corrupt_count) as u16;
        let plan = engine.inspect_and_plan_recovery();
        assert_eq!(plan.latest_healthy_slot, Some(expected_healthy));
        let restored = engine
            .execute_latest_healthy_restore()
            .map_err(|e| e.to_string())?;
        assert_eq!(restored.slot_meta.slot_index, expected_healthy);
        assert_eq!(restored.final_lsn, 24);
        verified_cases += 1;
    }

    assert_eq!(verified_cases, 50);
    Ok(())
}

#[test]
fn ring_eviction_500_wal_tx_and_disk_byte_budget_hard_cap() -> Result<(), String> {
    let max_total_bytes = 24 * 1024_u64;
    let mut engine = HotBackupVaultEngine::new(DEFAULT_RING_SLOT_COUNT, max_total_bytes)
        .map_err(|e| e.to_string())?;

    let mut generation = 1_u64;
    engine
        .record_snapshot_bytes(
            generation,
            1_700_000_000_000,
            &deterministic_payload(1, 1024),
            "基线快照",
        )
        .map_err(|e| e.to_string())?;
    engine.set_slot_pinned(0, true).map_err(|e| e.to_string())?;

    for lsn in 1_u64..=500 {
        let delta = deterministic_payload(1000 + lsn, 80);
        engine
            .append_wal_tx(lsn, &delta)
            .map_err(|e| e.to_string())?;
        assert!(
            engine.total_used_bytes() <= max_total_bytes,
            "byte budget exceeded after WAL {lsn}: {} > {}",
            engine.total_used_bytes(),
            max_total_bytes
        );

        if lsn % 20 == 0 {
            generation += 1;
            let snap = deterministic_payload(2000 + generation, 1024);
            engine
                .record_snapshot_bytes(
                    generation,
                    1_700_000_000_000 + lsn * 100,
                    &snap,
                    &format!("周期快照-{generation}"),
                )
                .map_err(|e| e.to_string())?;
            assert!(engine.slot_count() <= DEFAULT_RING_SLOT_COUNT);
            assert!(
                engine.total_used_bytes() <= max_total_bytes,
                "byte budget exceeded after snapshot {generation}: {} > {}",
                engine.total_used_bytes(),
                max_total_bytes
            );
        }
    }

    let plan = engine.inspect_and_plan_recovery();
    assert!(plan.slots.iter().any(|s| s.slot_index == 0));
    assert!(plan.latest_healthy_slot.is_some());
    assert!(engine.total_used_bytes() <= max_total_bytes);

    let restored = engine
        .execute_latest_healthy_restore()
        .map_err(|e| e.to_string())?;
    assert_eq!(
        restored.slot_meta.integrity,
        BackupSlotIntegrity::VerifiedIntact
    );
    Ok(())
}

#[test]
fn recovery_1000_wal_tx_completes_under_50ms() -> Result<(), String> {
    let mut engine = HotBackupVaultEngine::new(DEFAULT_RING_SLOT_COUNT, 4 * 1024 * 1024)
        .map_err(|e| e.to_string())?;

    let base_snapshot = deterministic_payload(888, 16 * 1024);
    engine
        .record_snapshot_bytes(1, 1_700_000_000_000, &base_snapshot, "千笔事务基线")
        .map_err(|e| e.to_string())?;
    for lsn in 1_u64..=1000 {
        let delta = deterministic_payload(9000 + lsn, 128);
        engine
            .append_wal_tx(lsn, &delta)
            .map_err(|e| e.to_string())?;
    }

    let start = Instant::now();
    let plan = engine.inspect_and_plan_recovery();
    let restored = engine
        .execute_atomic_restore(0)
        .map_err(|e| e.to_string())?;
    let elapsed_ms = start.elapsed().as_millis();

    assert_eq!(plan.latest_healthy_slot, Some(0));
    assert_eq!(plan.recovered_tx_count, 1000);
    assert_eq!(restored.replayed_tx_count, 1000);
    assert_eq!(restored.final_lsn, 1000);
    assert_eq!(restored.discarded_corrupt_tail_bytes, 0);
    assert!(
        elapsed_ms < 50,
        "1000 WAL recovery exceeded 50ms budget: {elapsed_ms}ms"
    );
    Ok(())
}

#[test]
fn extra_fields_hot_backup_vault_v1_roundtrip_and_tamper_detection() -> Result<(), String> {
    let mut project = make_test_project()?;
    assert_eq!(load_hot_backup_vault(&project), Ok(None));

    let mut engine = HotBackupVaultEngine::new(DEFAULT_RING_SLOT_COUNT, 1024 * 1024)
        .map_err(|e| e.to_string())?;
    engine
        .record_snapshot_bytes(
            1,
            1_700_000_010_000,
            &deterministic_payload(77, 300),
            "持久化校验快照",
        )
        .map_err(|e| e.to_string())?;
    engine
        .append_wal_tx(1, b"delta-a")
        .map_err(|e| e.to_string())?;
    engine
        .append_wal_tx(2, b"delta-b")
        .map_err(|e| e.to_string())?;

    save_hot_backup_vault(&mut project, &engine).map_err(|e| e.to_string())?;
    assert!(project.extra_fields.contains_key(HOT_BACKUP_VAULT_EXT_KEY));

    let serialized_project = serde_json::to_string(&project).map_err(|e| e.to_string())?;
    let deserialized_project: Project =
        serde_json::from_str(&serialized_project).map_err(|e| e.to_string())?;

    let loaded = load_hot_backup_vault(&deserialized_project)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "expected persisted vault".to_string())?;
    assert_eq!(loaded, engine);

    let json = encode_vault_json(&engine).map_err(|e| e.to_string())?;
    assert_eq!(decode_vault_json(&json), Ok(engine.clone()));

    let mut tampered = deserialized_project.clone();
    if let Some(entry) = tampered.extra_fields.get_mut(HOT_BACKUP_VAULT_EXT_KEY)
        && let Some(obj) = entry.as_object_mut()
    {
        obj.insert("crc32c".to_string(), serde_json::Value::from(0_u64));
    }
    assert_eq!(
        load_hot_backup_vault(&tampered),
        Err(HotBackupError::PersistenceIntegrityMismatch)
    );

    let mut bad_version = deserialized_project.clone();
    if let Some(entry) = bad_version.extra_fields.get_mut(HOT_BACKUP_VAULT_EXT_KEY)
        && let Some(obj) = entry.as_object_mut()
    {
        obj.insert(
            "schema_version".to_string(),
            serde_json::Value::from(HOT_BACKUP_SCHEMA_V1 + 99),
        );
    }
    assert_eq!(
        load_hot_backup_vault(&bad_version),
        Err(HotBackupError::UnsupportedSchemaVersion(
            HOT_BACKUP_SCHEMA_V1 + 99
        ))
    );

    assert!(remove_hot_backup_vault(&mut project));
    assert!(!remove_hot_backup_vault(&mut project));
    assert_eq!(load_hot_backup_vault(&project), Ok(None));
    Ok(())
}

#[test]
fn clean_shutdown_and_edge_cases_validation() -> Result<(), String> {
    assert!(matches!(
        HotBackupVaultEngine::new(0, 1024),
        Err(HotBackupError::InvalidConfig { .. })
    ));
    assert!(matches!(
        HotBackupVaultEngine::new(4, 0),
        Err(HotBackupError::InvalidConfig { .. })
    ));

    let mut engine = HotBackupVaultEngine::new(2, 4096).map_err(|e| e.to_string())?;
    assert!(engine.is_clean_shutdown());
    assert!(!engine.inspect_and_plan_recovery().unclean_shutdown_detected);
    assert_eq!(
        engine.execute_latest_healthy_restore(),
        Err(HotBackupError::NoHealthySlotAvailable)
    );

    assert_eq!(
        engine.record_snapshot_bytes(1, 1000, &[], "空载荷"),
        Err(HotBackupError::EmptyPayload)
    );
    assert_eq!(
        engine.append_wal_tx(1, &[]),
        Err(HotBackupError::EmptyPayload)
    );
    assert!(matches!(
        engine.record_snapshot_bytes(1, 1000, &vec![7_u8; 5000], "超预算"),
        Err(HotBackupError::PayloadExceedsBudget { .. })
    ));

    engine
        .record_snapshot_bytes(1, 1000, b"slot-1-data", "快照一")
        .map_err(|e| e.to_string())?;
    assert!(!engine.is_clean_shutdown());
    assert!(engine.inspect_and_plan_recovery().unclean_shutdown_detected);

    engine.mark_clean_shutdown();
    assert!(engine.is_clean_shutdown());
    assert!(!engine.inspect_and_plan_recovery().unclean_shutdown_detected);

    assert_eq!(
        engine.record_snapshot_bytes(1, 2000, b"dup-gen", "重复代际"),
        Err(HotBackupError::NonMonotonicGeneration {
            provided: 1,
            latest: 1,
        })
    );
    engine
        .record_snapshot_bytes(2, 2000, b"slot-2-data", "快照二")
        .map_err(|e| e.to_string())?;
    engine.set_slot_pinned(0, true).map_err(|e| e.to_string())?;
    engine.set_slot_pinned(1, true).map_err(|e| e.to_string())?;
    assert_eq!(
        engine.record_snapshot_bytes(3, 3000, b"slot-3-data", "快照三"),
        Err(HotBackupError::AllSlotsPinned)
    );

    engine
        .append_wal_tx(10, b"wal-10")
        .map_err(|e| e.to_string())?;
    assert_eq!(
        engine.append_wal_tx(10, b"wal-dup"),
        Err(HotBackupError::NonMonotonicWalLsn {
            provided: 10,
            latest: 10,
        })
    );
    assert_eq!(
        engine.execute_atomic_restore(99),
        Err(HotBackupError::SlotNotFound { slot_index: 99 })
    );
    assert_eq!(WAL_FRAME_MAGIC, *b"UWAL");
    Ok(())
}
