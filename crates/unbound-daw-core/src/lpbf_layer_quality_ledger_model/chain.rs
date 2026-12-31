use std::collections::BTreeMap;

use super::entry::{
    FNV1A_64_OFFSET_BASIS, FNV1A_64_PRIME, LayerQualityRecord, LpbfLedgerError, MAX_LEDGER_LAYERS,
};

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

fn push_u32(buffer: &mut Vec<u8>, value: u32) {
    buffer.extend_from_slice(&value.to_le_bytes());
}

fn push_u64(buffer: &mut Vec<u8>, value: u64) {
    buffer.extend_from_slice(&value.to_le_bytes());
}

fn push_f32(buffer: &mut Vec<u8>, value: f32) {
    buffer.extend_from_slice(&value.to_bits().to_le_bytes());
}

pub fn compute_record_chain_hash(record: &LayerQualityRecord) -> u64 {
    let mut payload = Vec::with_capacity(41);
    push_u64(&mut payload, record.prev_chain_hash);
    push_u32(&mut payload, record.layer_index);
    push_f32(&mut payload, record.layer_height_mm);
    push_f32(&mut payload, record.estimated_density_pct);
    push_u32(&mut payload, record.keyhole_porosity_count);
    push_u32(&mut payload, record.lof_event_count);
    push_u32(&mut payload, record.spatter_burst_count);
    push_u32(&mut payload, record.recoater_alert_count);
    payload.push(record.disposition.chain_code());
    fnv1a_64(&payload)
}

pub fn verify_records_chain(
    layers: &BTreeMap<u32, LayerQualityRecord>,
    head_chain_hash: u64,
) -> Result<(), LpbfLedgerError> {
    if layers.len() > MAX_LEDGER_LAYERS {
        return Err(LpbfLedgerError::LedgerCapacityExceeded);
    }

    let mut expected_prev = FNV1A_64_OFFSET_BASIS;
    let mut previous_layer: Option<u32> = None;

    for (key, record) in layers {
        if *key != record.layer_index {
            return Err(LpbfLedgerError::ChainIntegrityBroken);
        }
        if let Some(prev_idx) = previous_layer
            && record.layer_index <= prev_idx
        {
            return Err(LpbfLedgerError::ChainIntegrityBroken);
        }
        if record.prev_chain_hash != expected_prev {
            return Err(LpbfLedgerError::ChainIntegrityBroken);
        }
        let recomputed = compute_record_chain_hash(record);
        if recomputed != record.record_chain_hash {
            return Err(LpbfLedgerError::ChainIntegrityBroken);
        }
        expected_prev = recomputed;
        previous_layer = Some(record.layer_index);
    }

    if head_chain_hash != expected_prev {
        return Err(LpbfLedgerError::ChainIntegrityBroken);
    }

    Ok(())
}
