use serde::Serialize;
use std::collections::BTreeMap;

use crate::rf_receiver_fleet_model::fleet::validate_telemetry;
use crate::rf_receiver_fleet_model::types::{
    BackupFrequencyPoolEntry, FailoverEventRecord, ReceiverChannelSlot, RfFleetError,
    RfReceiverFleet,
};

const FNV1A_OFFSET_BASIS_64: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME_64: u64 = 0x0000_0100_0000_01b3;

#[derive(Serialize)]
struct CanonicalFleetPayload<'a> {
    schema_version: u32,
    venue_name: &'a str,
    slots: &'a BTreeMap<String, ReceiverChannelSlot>,
    backup_pool: &'a BTreeMap<String, BackupFrequencyPoolEntry>,
    failover_log: &'a [FailoverEventRecord],
    checksum_fnv1a_64: u64,
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS_64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME_64);
    }
    hash
}

pub fn compute_fleet_checksum(fleet: &RfReceiverFleet) -> u64 {
    let payload = CanonicalFleetPayload {
        schema_version: fleet.schema_version,
        venue_name: &fleet.venue_name,
        slots: &fleet.slots,
        backup_pool: &fleet.backup_pool,
        failover_log: &fleet.failover_log,
        checksum_fnv1a_64: 0,
    };
    match serde_json::to_vec(&payload) {
        Ok(bytes) => fnv1a_64(&bytes),
        Err(_) => 0,
    }
}

pub fn deploy_backup_frequency(
    fleet: &mut RfReceiverFleet,
    slot_id: &str,
) -> Result<FailoverEventRecord, RfFleetError> {
    let (zone_id, previous_freq_khz) = match fleet.slots.get(slot_id) {
        Some(slot) => (slot.zone_id.clone(), slot.assigned_freq_khz),
        None => {
            return Err(RfFleetError::SlotNotFound {
                slot_id: slot_id.to_string(),
            });
        }
    };

    let selected_spare_id = fleet
        .backup_pool
        .iter()
        .find(|(_, entry)| entry.zone_id == zone_id && entry.deployed_to_slot.is_none())
        .map(|(spare_id, _)| spare_id.clone());

    let Some(spare_id) = selected_spare_id else {
        return Err(RfFleetError::NoAvailableBackupSpare {
            zone_id,
            slot_id: slot_id.to_string(),
        });
    };

    let new_freq_khz = match fleet.backup_pool.get_mut(&spare_id) {
        Some(entry) => {
            entry.deployed_to_slot = Some(slot_id.to_string());
            entry.freq_khz
        }
        None => {
            return Err(RfFleetError::NoAvailableBackupSpare {
                zone_id,
                slot_id: slot_id.to_string(),
            });
        }
    };

    if let Some(slot) = fleet.slots.get_mut(slot_id) {
        slot.assigned_freq_khz = new_freq_khz;
    }

    let sequence = fleet
        .failover_log
        .last()
        .map_or(1, |record| record.sequence.saturating_add(1));

    let record = FailoverEventRecord {
        sequence,
        slot_id: slot_id.to_string(),
        previous_freq_khz,
        new_freq_khz,
        spare_id,
    };
    fleet.failover_log.push(record.clone());
    fleet.checksum_fnv1a_64 = compute_fleet_checksum(fleet);
    Ok(record)
}

pub fn serialize_rf_receiver_fleet(fleet: &RfReceiverFleet) -> Result<String, RfFleetError> {
    let checksum = compute_fleet_checksum(fleet);
    let payload = CanonicalFleetPayload {
        schema_version: fleet.schema_version,
        venue_name: &fleet.venue_name,
        slots: &fleet.slots,
        backup_pool: &fleet.backup_pool,
        failover_log: &fleet.failover_log,
        checksum_fnv1a_64: checksum,
    };
    serde_json::to_string(&payload).map_err(|err| RfFleetError::DeserializeFailed {
        detail: err.to_string(),
    })
}

pub fn deserialize_rf_receiver_fleet(raw: &str) -> Result<RfReceiverFleet, RfFleetError> {
    let fleet: RfReceiverFleet =
        serde_json::from_str(raw).map_err(|err| RfFleetError::DeserializeFailed {
            detail: err.to_string(),
        })?;
    let actual = compute_fleet_checksum(&fleet);
    if fleet.checksum_fnv1a_64 != actual {
        return Err(RfFleetError::ChecksumMismatch {
            expected: fleet.checksum_fnv1a_64,
            actual,
        });
    }
    for slot in fleet.slots.values() {
        validate_telemetry(&slot.telemetry)?;
    }
    Ok(fleet)
}
