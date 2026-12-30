use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::hot_backup_vault::HOT_BACKUP_SCHEMA_V1;
use crate::hot_backup_vault::crc32c::{crc32c, crc32c_update, fnv1a_64};
use crate::hot_backup_vault::error::HotBackupError;
use crate::hot_backup_vault::recovery::{
    CrashRecoveryPlan, RestoredPayloadBundle, build_recovery_plan, restore_from_slot,
};
use crate::hot_backup_vault::wal_frame::{
    WalDeltaFrame, WalStreamScanResult, decode_wal_stream_with_tail_recovery,
};

pub const SLOT_RECORD_MAGIC: [u8; 4] = *b"UHBV";
pub const SLOT_RECORD_FIXED_OVERHEAD_BYTES: usize = 70;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BackupSlotIntegrity {
    VerifiedIntact,
    TailTruncatedRecovered,
    CorruptedRejected,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotBackupSlotMeta {
    pub slot_index: u16,
    pub generation_seq: u64,
    pub timestamp_unix_ms: u64,
    pub tx_lsn_start: u64,
    pub tx_lsn_end: u64,
    pub payload_bytes: u64,
    pub payload_crc32c: u32,
    pub payload_fnv64: u64,
    pub integrity: BackupSlotIntegrity,
    pub label_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotBackupSlotRecord {
    pub magic: [u8; 4],
    pub schema_version: u32,
    pub meta: HotBackupSlotMeta,
    pub prev_slot_crc32c: u32,
    pub record_crc32c: u32,
    pub pinned: bool,
    pub payload: Vec<u8>,
}

impl HotBackupSlotRecord {
    pub fn from_meta_and_payload(
        mut meta: HotBackupSlotMeta,
        prev_slot_crc32c: u32,
        payload: Vec<u8>,
    ) -> Result<Self, HotBackupError> {
        if payload.is_empty() {
            return Err(HotBackupError::EmptyPayload);
        }
        meta.payload_bytes = payload.len() as u64;
        meta.payload_crc32c = crc32c(&payload);
        meta.payload_fnv64 = fnv1a_64(&payload);
        meta.integrity = BackupSlotIntegrity::VerifiedIntact;
        let mut record = Self {
            magic: SLOT_RECORD_MAGIC,
            schema_version: HOT_BACKUP_SCHEMA_V1,
            meta,
            prev_slot_crc32c,
            record_crc32c: 0,
            pinned: false,
            payload,
        };
        record.record_crc32c = record.compute_record_crc32c();
        Ok(record)
    }

    pub fn storage_bytes(&self) -> u64 {
        (SLOT_RECORD_FIXED_OVERHEAD_BYTES as u64)
            .saturating_add(self.meta.label_zh.len() as u64)
            .saturating_add(self.payload.len() as u64)
    }

    pub fn compute_record_crc32c(&self) -> u32 {
        let mut crc = crc32c_update(0, &self.magic);
        crc = crc32c_update(crc, &self.schema_version.to_le_bytes());
        crc = crc32c_update(crc, &self.meta.slot_index.to_le_bytes());
        crc = crc32c_update(crc, &self.meta.generation_seq.to_le_bytes());
        crc = crc32c_update(crc, &self.meta.timestamp_unix_ms.to_le_bytes());
        crc = crc32c_update(crc, &self.meta.tx_lsn_start.to_le_bytes());
        crc = crc32c_update(crc, &self.meta.tx_lsn_end.to_le_bytes());
        crc = crc32c_update(crc, &self.meta.payload_bytes.to_le_bytes());
        crc = crc32c_update(crc, &self.meta.payload_crc32c.to_le_bytes());
        crc = crc32c_update(crc, &self.meta.payload_fnv64.to_le_bytes());
        crc = crc32c_update(crc, &self.prev_slot_crc32c.to_le_bytes());
        let label_bytes = self.meta.label_zh.as_bytes();
        let label_len = u32::try_from(label_bytes.len()).unwrap_or(u32::MAX);
        crc = crc32c_update(crc, &label_len.to_le_bytes());
        crc = crc32c_update(crc, label_bytes);
        crc32c_update(crc, &self.payload)
    }

    pub fn verify_record(&self) -> Result<(), HotBackupError> {
        if self.magic != SLOT_RECORD_MAGIC {
            return Err(HotBackupError::SlotCorrupted {
                slot_index: self.meta.slot_index,
                reason: "槽位魔数不匹配".to_string(),
            });
        }
        if self.schema_version != HOT_BACKUP_SCHEMA_V1 {
            return Err(HotBackupError::SlotCorrupted {
                slot_index: self.meta.slot_index,
                reason: format!("不支持的槽位版本 {}", self.schema_version),
            });
        }
        if self.payload.is_empty() || self.payload.len() as u64 != self.meta.payload_bytes {
            return Err(HotBackupError::SlotCorrupted {
                slot_index: self.meta.slot_index,
                reason: "槽位载荷长度不一致".to_string(),
            });
        }
        let actual_crc32c = crc32c(&self.payload);
        if actual_crc32c != self.meta.payload_crc32c {
            return Err(HotBackupError::SlotCorrupted {
                slot_index: self.meta.slot_index,
                reason: format!(
                    "载荷 CRC32C 不匹配：期望 {:#010x}，实际 {:#010x}",
                    self.meta.payload_crc32c, actual_crc32c
                ),
            });
        }
        let actual_fnv64 = fnv1a_64(&self.payload);
        if actual_fnv64 != self.meta.payload_fnv64 {
            return Err(HotBackupError::SlotCorrupted {
                slot_index: self.meta.slot_index,
                reason: format!(
                    "载荷 FNV64 不匹配：期望 {:#018x}，实际 {:#018x}",
                    self.meta.payload_fnv64, actual_fnv64
                ),
            });
        }
        let actual_record_crc = self.compute_record_crc32c();
        if actual_record_crc != self.record_crc32c {
            return Err(HotBackupError::SlotCorrupted {
                slot_index: self.meta.slot_index,
                reason: format!(
                    "槽位头部校验不匹配：期望 {:#010x}，实际 {:#010x}",
                    self.record_crc32c, actual_record_crc
                ),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotBackupVaultEngine {
    max_slots: usize,
    max_total_bytes: u64,
    slots: BTreeMap<u16, HotBackupSlotRecord>,
    wal_frames: Vec<WalDeltaFrame>,
    clean_shutdown_flag: bool,
    wal_base_crc32c: u32,
    raw_wal_tail_corrupt_bytes: u64,
}

impl HotBackupVaultEngine {
    pub fn new(max_slots: usize, max_total_bytes: u64) -> Result<Self, HotBackupError> {
        if max_slots == 0 || max_slots > usize::from(u16::MAX) {
            return Err(HotBackupError::InvalidConfig {
                reason: format!("max_slots 必须在 1..={} 范围内", u16::MAX),
            });
        }
        if max_total_bytes == 0 {
            return Err(HotBackupError::InvalidConfig {
                reason: "max_total_bytes 必须大于 0".to_string(),
            });
        }
        Ok(Self {
            max_slots,
            max_total_bytes,
            slots: BTreeMap::new(),
            wal_frames: Vec::new(),
            clean_shutdown_flag: true,
            wal_base_crc32c: 0,
            raw_wal_tail_corrupt_bytes: 0,
        })
    }

    pub fn max_slots(&self) -> usize {
        self.max_slots
    }

    pub fn max_total_bytes(&self) -> u64 {
        self.max_total_bytes
    }

    pub fn slot_count(&self) -> usize {
        self.slots.len()
    }

    pub fn wal_frame_count(&self) -> usize {
        self.wal_frames.len()
    }

    pub fn is_clean_shutdown(&self) -> bool {
        self.clean_shutdown_flag
    }

    pub fn total_used_bytes(&self) -> u64 {
        let slots_bytes: u64 = self
            .slots
            .values()
            .fold(0_u64, |acc, rec| acc.saturating_add(rec.storage_bytes()));
        let wal_bytes: u64 = self.wal_frames.iter().fold(0_u64, |acc, frame| {
            acc.saturating_add(frame.encoded_len() as u64)
        });
        slots_bytes.saturating_add(wal_bytes)
    }

    pub fn set_slot_pinned(&mut self, slot_index: u16, pinned: bool) -> Result<(), HotBackupError> {
        let record = self
            .slots
            .get_mut(&slot_index)
            .ok_or(HotBackupError::SlotNotFound { slot_index })?;
        record.pinned = pinned;
        Ok(())
    }

    pub fn record_snapshot_bytes(
        &mut self,
        generation_seq: u64,
        timestamp_unix_ms: u64,
        payload: &[u8],
        label_zh: &str,
    ) -> Result<HotBackupSlotMeta, HotBackupError> {
        if payload.is_empty() {
            return Err(HotBackupError::EmptyPayload);
        }
        if let Some(latest_gen) = self.latest_generation_seq()
            && generation_seq <= latest_gen
        {
            return Err(HotBackupError::NonMonotonicGeneration {
                provided: generation_seq,
                latest: latest_gen,
            });
        }
        let target_slot_index = self.select_target_slot_index(generation_seq)?;
        let prev_slot_crc32c = self.latest_slot_record_crc32c();
        let tx_lsn_end = self.latest_wal_lsn().unwrap_or(0);
        let tx_lsn_start = self
            .latest_slot_tx_lsn_end()
            .unwrap_or_else(|| self.wal_frames.first().map_or(tx_lsn_end, |f| f.lsn));
        let draft_meta = HotBackupSlotMeta {
            slot_index: target_slot_index,
            generation_seq,
            timestamp_unix_ms,
            tx_lsn_start,
            tx_lsn_end,
            payload_bytes: payload.len() as u64,
            payload_crc32c: 0,
            payload_fnv64: 0,
            integrity: BackupSlotIntegrity::VerifiedIntact,
            label_zh: label_zh.to_string(),
        };
        let record = HotBackupSlotRecord::from_meta_and_payload(
            draft_meta,
            prev_slot_crc32c,
            payload.to_vec(),
        )?;
        let required_bytes = record.storage_bytes();
        if required_bytes > self.max_total_bytes {
            return Err(HotBackupError::PayloadExceedsBudget {
                required_bytes,
                max_total_bytes: self.max_total_bytes,
            });
        }
        self.slots.remove(&target_slot_index);
        self.evict_for_budget(required_bytes, false)?;
        let meta = record.meta.clone();
        self.slots.insert(target_slot_index, record);
        self.clean_shutdown_flag = false;
        Ok(meta)
    }

    pub fn append_wal_tx(&mut self, lsn: u64, delta_payload: &[u8]) -> Result<u32, HotBackupError> {
        if delta_payload.is_empty() {
            return Err(HotBackupError::EmptyPayload);
        }
        if let Some(latest_lsn) = self.latest_wal_lsn()
            && lsn <= latest_lsn
        {
            return Err(HotBackupError::NonMonotonicWalLsn {
                provided: lsn,
                latest: latest_lsn,
            });
        }
        let prev_crc32c = self
            .wal_frames
            .last()
            .map_or(self.wal_base_crc32c, |frame| frame.frame_crc32c);
        let frame = WalDeltaFrame::new(lsn, prev_crc32c, delta_payload.to_vec())?;
        let required_bytes = frame.encoded_len() as u64;
        if required_bytes > self.max_total_bytes {
            return Err(HotBackupError::PayloadExceedsBudget {
                required_bytes,
                max_total_bytes: self.max_total_bytes,
            });
        }
        self.evict_for_budget(required_bytes, true)?;
        let frame_crc32c = frame.frame_crc32c;
        self.wal_frames.push(frame);
        self.clean_shutdown_flag = false;
        Ok(frame_crc32c)
    }

    pub fn mark_clean_shutdown(&mut self) {
        self.clean_shutdown_flag = true;
    }

    pub fn inspect_and_plan_recovery(&self) -> CrashRecoveryPlan {
        build_recovery_plan(
            &self.slots,
            &self.wal_frames,
            self.wal_base_crc32c,
            self.clean_shutdown_flag,
            self.raw_wal_tail_corrupt_bytes,
        )
    }

    pub fn execute_atomic_restore(
        &self,
        target_slot: u16,
    ) -> Result<RestoredPayloadBundle, HotBackupError> {
        restore_from_slot(
            &self.slots,
            &self.wal_frames,
            self.wal_base_crc32c,
            self.raw_wal_tail_corrupt_bytes,
            target_slot,
        )
    }

    pub fn execute_latest_healthy_restore(&self) -> Result<RestoredPayloadBundle, HotBackupError> {
        let plan = self.inspect_and_plan_recovery();
        let target_slot = plan
            .latest_healthy_slot
            .ok_or(HotBackupError::NoHealthySlotAvailable)?;
        self.execute_atomic_restore(target_slot)
    }

    pub fn export_wal_stream(&self) -> Vec<u8> {
        let total_len: usize = self.wal_frames.iter().map(WalDeltaFrame::encoded_len).sum();
        let mut out = Vec::with_capacity(total_len);
        for frame in &self.wal_frames {
            out.extend_from_slice(&frame.encode_bytes());
        }
        out
    }

    pub fn ingest_raw_wal_stream(&mut self, raw_stream: &[u8]) -> WalStreamScanResult {
        let scan = decode_wal_stream_with_tail_recovery(raw_stream, self.wal_base_crc32c, 0);
        self.wal_frames = scan.valid_frames.clone();
        self.raw_wal_tail_corrupt_bytes = scan.discarded_tail_bytes;
        self.clean_shutdown_flag = false;
        scan
    }

    #[cfg(test)]
    pub(crate) fn slots_map_mut(&mut self) -> &mut BTreeMap<u16, HotBackupSlotRecord> {
        &mut self.slots
    }

    #[cfg(test)]
    pub(crate) fn wal_frames_mut(&mut self) -> &mut Vec<WalDeltaFrame> {
        &mut self.wal_frames
    }

    fn latest_generation_seq(&self) -> Option<u64> {
        self.slots.values().map(|rec| rec.meta.generation_seq).max()
    }

    fn latest_slot_record_crc32c(&self) -> u32 {
        self.slots
            .values()
            .max_by_key(|rec| rec.meta.generation_seq)
            .map_or(0, |rec| rec.record_crc32c)
    }

    fn latest_slot_tx_lsn_end(&self) -> Option<u64> {
        self.slots
            .values()
            .max_by_key(|rec| rec.meta.generation_seq)
            .map(|rec| rec.meta.tx_lsn_end)
    }

    fn latest_wal_lsn(&self) -> Option<u64> {
        self.wal_frames.last().map(|frame| frame.lsn)
    }

    fn select_target_slot_index(&self, generation_seq: u64) -> Result<u16, HotBackupError> {
        let max_slots_u64 = self.max_slots as u64;
        let preferred = (generation_seq.saturating_sub(1) % max_slots_u64) as u16;
        if let Some(existing) = self.slots.get(&preferred) {
            if !existing.pinned {
                return Ok(preferred);
            }
        } else if self.slots.len() < self.max_slots {
            return Ok(preferred);
        }

        if self.slots.len() < self.max_slots {
            for candidate in 0..self.max_slots {
                let idx = candidate as u16;
                if !self.slots.contains_key(&idx) {
                    return Ok(idx);
                }
            }
        }

        self.oldest_unpinned_slot_index()
            .ok_or(HotBackupError::AllSlotsPinned)
    }

    fn oldest_unpinned_slot_index(&self) -> Option<u16> {
        self.slots
            .iter()
            .filter(|(_, rec)| !rec.pinned)
            .min_by_key(|(_, rec)| rec.meta.generation_seq)
            .map(|(&idx, _)| idx)
    }

    fn evict_for_budget(
        &mut self,
        incoming_bytes: u64,
        preserve_latest_slot: bool,
    ) -> Result<(), HotBackupError> {
        while self.total_used_bytes().saturating_add(incoming_bytes) > self.max_total_bytes {
            let min_slots_to_keep = usize::from(preserve_latest_slot);
            if self.slots.len() > min_slots_to_keep
                && let Some(oldest_idx) = self.oldest_unpinned_slot_index()
            {
                self.slots.remove(&oldest_idx);
                continue;
            }
            if !self.wal_frames.is_empty() {
                let removed = self.wal_frames.remove(0);
                self.wal_base_crc32c = removed.frame_crc32c;
                continue;
            }
            if let Some(oldest_idx) = self.oldest_unpinned_slot_index() {
                self.slots.remove(&oldest_idx);
                continue;
            }
            return Err(HotBackupError::PayloadExceedsBudget {
                required_bytes: self.total_used_bytes().saturating_add(incoming_bytes),
                max_total_bytes: self.max_total_bytes,
            });
        }
        Ok(())
    }
}
