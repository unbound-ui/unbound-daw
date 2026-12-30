use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::hot_backup_vault::crc32c::{crc32c_update, fnv1a_64, fnv1a_64_update};
use crate::hot_backup_vault::error::HotBackupError;
use crate::hot_backup_vault::ring_vault::{
    BackupSlotIntegrity, HotBackupSlotMeta, HotBackupSlotRecord,
};
use crate::hot_backup_vault::wal_frame::{WalDeltaFrame, validate_wal_frames_prefix};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrashRecoveryPlan {
    pub unclean_shutdown_detected: bool,
    pub latest_healthy_slot: Option<u16>,
    pub recovered_tx_count: u32,
    pub discarded_corrupt_tail_bytes: u64,
    pub slots: Vec<HotBackupSlotMeta>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestoredPayloadBundle {
    pub slot_meta: HotBackupSlotMeta,
    pub base_payload: Vec<u8>,
    pub replayed_wal_frames: Vec<WalDeltaFrame>,
    pub replayed_tx_count: u32,
    pub final_lsn: u64,
    pub combined_crc32c: u32,
    pub combined_fnv64: u64,
    pub discarded_corrupt_tail_bytes: u64,
}

pub(crate) fn build_recovery_plan(
    slots: &BTreeMap<u16, HotBackupSlotRecord>,
    wal_frames: &[WalDeltaFrame],
    wal_base_crc32c: u32,
    clean_shutdown_flag: bool,
    raw_wal_tail_corrupt_bytes: u64,
) -> CrashRecoveryPlan {
    let (valid_wal_count, inline_discarded_bytes) =
        validate_wal_frames_prefix(wal_frames, wal_base_crc32c);
    let discarded_corrupt_tail_bytes =
        raw_wal_tail_corrupt_bytes.saturating_add(inline_discarded_bytes);
    let valid_wal = &wal_frames[..valid_wal_count];

    let mut latest_healthy: Option<(u64, u16, u64)> = None;
    let mut evaluated_slots = Vec::with_capacity(slots.len());

    for record in slots.values() {
        let mut meta = record.meta.clone();
        if record.verify_record().is_ok() {
            meta.integrity = BackupSlotIntegrity::VerifiedIntact;
            let is_newer = match latest_healthy {
                Some((best_gen, _, _)) => record.meta.generation_seq > best_gen,
                None => true,
            };
            if is_newer {
                latest_healthy = Some((
                    record.meta.generation_seq,
                    record.meta.slot_index,
                    record.meta.tx_lsn_end,
                ));
            }
        } else {
            meta.integrity = BackupSlotIntegrity::CorruptedRejected;
        }
        evaluated_slots.push(meta);
    }

    let (latest_healthy_slot, recovered_tx_count) = match latest_healthy {
        Some((_, slot_idx, tx_lsn_end)) => {
            if discarded_corrupt_tail_bytes > 0
                && let Some(slot_meta) = evaluated_slots
                    .iter_mut()
                    .find(|m| m.slot_index == slot_idx)
            {
                slot_meta.integrity = BackupSlotIntegrity::TailTruncatedRecovered;
            }
            let replayed = valid_wal
                .iter()
                .filter(|frame| frame.lsn > tx_lsn_end)
                .count();
            let count_u32 = u32::try_from(replayed).unwrap_or(u32::MAX);
            (Some(slot_idx), count_u32)
        }
        None => (None, 0),
    };

    CrashRecoveryPlan {
        unclean_shutdown_detected: !clean_shutdown_flag,
        latest_healthy_slot,
        recovered_tx_count,
        discarded_corrupt_tail_bytes,
        slots: evaluated_slots,
    }
}

pub(crate) fn restore_from_slot(
    slots: &BTreeMap<u16, HotBackupSlotRecord>,
    wal_frames: &[WalDeltaFrame],
    wal_base_crc32c: u32,
    raw_wal_tail_corrupt_bytes: u64,
    target_slot: u16,
) -> Result<RestoredPayloadBundle, HotBackupError> {
    let record = slots
        .get(&target_slot)
        .ok_or(HotBackupError::SlotNotFound {
            slot_index: target_slot,
        })?;
    record.verify_record()?;

    let (valid_wal_count, inline_discarded_bytes) =
        validate_wal_frames_prefix(wal_frames, wal_base_crc32c);
    let discarded_corrupt_tail_bytes =
        raw_wal_tail_corrupt_bytes.saturating_add(inline_discarded_bytes);
    let valid_wal = &wal_frames[..valid_wal_count];

    let mut replayed_wal_frames = Vec::new();
    let mut final_lsn = record.meta.tx_lsn_end;
    let mut combined_crc32c = crc32c_update(0, &record.payload);
    let mut combined_fnv64 = fnv1a_64(&record.payload);

    for frame in valid_wal {
        if frame.lsn > record.meta.tx_lsn_end {
            combined_crc32c = crc32c_update(combined_crc32c, &frame.payload);
            combined_fnv64 = fnv1a_64_update(combined_fnv64, &frame.payload);
            final_lsn = frame.lsn;
            replayed_wal_frames.push(frame.clone());
        }
    }

    let mut slot_meta = record.meta.clone();
    slot_meta.integrity = if discarded_corrupt_tail_bytes > 0 {
        BackupSlotIntegrity::TailTruncatedRecovered
    } else {
        BackupSlotIntegrity::VerifiedIntact
    };

    let replayed_tx_count = u32::try_from(replayed_wal_frames.len()).unwrap_or(u32::MAX);

    Ok(RestoredPayloadBundle {
        slot_meta,
        base_payload: record.payload.clone(),
        replayed_wal_frames,
        replayed_tx_count,
        final_lsn,
        combined_crc32c,
        combined_fnv64,
        discarded_corrupt_tail_bytes,
    })
}
