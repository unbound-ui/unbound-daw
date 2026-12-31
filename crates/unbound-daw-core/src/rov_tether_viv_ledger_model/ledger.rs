use std::collections::BTreeMap;

use super::physics::fnv1a_64;
use super::types::{
    FNV1A_64_OFFSET_BASIS, ROV_TETHER_VIV_LEDGER_KEY, RovTetherVivLedgerModel, VivLedgerEntry,
    VivLockInState,
};

fn lock_in_state_tag(state: VivLockInState) -> u8 {
    match state {
        VivLockInState::Quiescent => 0,
        VivLockInState::Transition => 1,
        VivLockInState::CrossFlowLockIn => 2,
        VivLockInState::InLineLockIn => 3,
        VivLockInState::CriticalFatigue => 4,
    }
}

fn push_f64_canonical(buf: &mut Vec<u8>, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    buf.extend_from_slice(&normalized.to_bits().to_le_bytes());
}

fn push_entry_payload(buf: &mut Vec<u8>, entry: &VivLedgerEntry) {
    buf.extend_from_slice(&entry.entry_id.to_le_bytes());
    buf.extend_from_slice(&entry.timestamp_ms.to_le_bytes());
    buf.extend_from_slice(&entry.segment_id.to_le_bytes());
    push_f64_canonical(buf, entry.current_speed_m_s);
    push_f64_canonical(buf, entry.shedding_freq_hz);
    push_f64_canonical(buf, entry.reduced_velocity);
    push_f64_canonical(buf, entry.rms_strain_micro);
    buf.extend_from_slice(&entry.cycle_count.to_le_bytes());
    push_f64_canonical(buf, entry.incremental_damage);
    push_f64_canonical(buf, entry.cumulative_damage);
    buf.push(lock_in_state_tag(entry.lock_in_state));
    buf.extend_from_slice(&entry.prev_chain_hash.to_le_bytes());
}

fn compute_entry_hash(entry: &VivLedgerEntry) -> u64 {
    let mut buf = Vec::with_capacity(96);
    push_entry_payload(&mut buf, entry);
    fnv1a_64(&buf)
}

fn compute_model_checksum(model: &RovTetherVivLedgerModel) -> u64 {
    let mut buf = Vec::with_capacity(128 + model.entries.len() * 104);
    buf.extend_from_slice(&model.schema_version.to_le_bytes());
    buf.extend_from_slice(&(model.tether_tag.len() as u64).to_le_bytes());
    buf.extend_from_slice(model.tether_tag.as_bytes());
    buf.extend_from_slice(&(model.segments.len() as u64).to_le_bytes());
    for seg in &model.segments {
        buf.extend_from_slice(&seg.segment_id.to_le_bytes());
        push_f64_canonical(&mut buf, seg.outer_diameter_m);
        push_f64_canonical(&mut buf, seg.strouhal_number);
        push_f64_canonical(&mut buf, seg.natural_freq_hz);
        push_f64_canonical(&mut buf, seg.sn_slope_m);
        push_f64_canonical(&mut buf, seg.sn_intercept_a);
        push_f64_canonical(&mut buf, seg.design_fatigue_limit);
    }
    buf.extend_from_slice(&(model.entries.len() as u64).to_le_bytes());
    for entry in &model.entries {
        push_entry_payload(&mut buf, entry);
        buf.extend_from_slice(&entry.entry_hash.to_le_bytes());
    }
    fnv1a_64(&buf)
}

fn validate_entry_fields(entry: &VivLedgerEntry) -> Result<(), String> {
    if !entry.current_speed_m_s.is_finite() || entry.current_speed_m_s < 0.0 {
        return Err("台账海流速度必须为非负有限实数".to_string());
    }
    if !entry.shedding_freq_hz.is_finite() || entry.shedding_freq_hz < 0.0 {
        return Err("台账涡脱频率必须为非负有限实数".to_string());
    }
    if !entry.reduced_velocity.is_finite() || entry.reduced_velocity < 0.0 {
        return Err("台账约化速度必须为非负有限实数".to_string());
    }
    if !entry.rms_strain_micro.is_finite() || entry.rms_strain_micro < 0.0 {
        return Err("台账均方根应变必须为非负有限实数".to_string());
    }
    if !entry.incremental_damage.is_finite() || entry.incremental_damage < 0.0 {
        return Err("台账增量疲劳损伤必须为非负有限实数".to_string());
    }
    if !entry.cumulative_damage.is_finite() || entry.cumulative_damage < 0.0 {
        return Err("台账累积疲劳损伤必须为非负有限实数".to_string());
    }
    Ok(())
}

pub fn append_ledger_entry(
    model: &mut RovTetherVivLedgerModel,
    mut entry: VivLedgerEntry,
) -> Result<u64, String> {
    if model.schema_version == 0 {
        return Err("模型架构版本号必须大于零".to_string());
    }
    validate_entry_fields(&entry)?;
    let prev_chain_hash = if let Some(last) = model.entries.last() {
        if entry.entry_id <= last.entry_id {
            return Err("台账记录编号必须严格递增".to_string());
        }
        if entry.cumulative_damage < last.cumulative_damage {
            return Err("累积疲劳损伤必须单调不减".to_string());
        }
        last.entry_hash
    } else {
        FNV1A_64_OFFSET_BASIS
    };
    entry.prev_chain_hash = prev_chain_hash;
    let hash = compute_entry_hash(&entry);
    entry.entry_hash = hash;
    model.entries.push(entry);
    model.checksum_fnv1a64 = compute_model_checksum(model);
    Ok(hash)
}

pub fn verify_ledger_chain(model: &RovTetherVivLedgerModel) -> Result<(), String> {
    if model.schema_version == 0 {
        return Err("模型架构版本号无效，必须大于零".to_string());
    }
    let mut expected_prev = FNV1A_64_OFFSET_BASIS;
    let mut prev_damage = 0.0_f64;
    let mut prev_entry_id: Option<u64> = None;
    for (idx, entry) in model.entries.iter().enumerate() {
        validate_entry_fields(entry)?;
        if let Some(last_id) = prev_entry_id
            && entry.entry_id <= last_id
        {
            return Err(format!("第 {idx} 条台账记录编号未保持严格递增"));
        }
        if idx > 0 && entry.cumulative_damage < prev_damage {
            return Err(format!("第 {idx} 条台账记录累积疲劳损伤出现非法回退"));
        }
        if entry.prev_chain_hash != expected_prev {
            return Err(format!("第 {idx} 条台账记录前驱哈希链断裂"));
        }
        let recomputed = compute_entry_hash(entry);
        if entry.entry_hash != recomputed {
            return Err(format!("第 {idx} 条台账记录哈希校验失败，可能已被篡改"));
        }
        expected_prev = entry.entry_hash;
        prev_damage = entry.cumulative_damage;
        prev_entry_id = Some(entry.entry_id);
    }
    let expected_checksum = compute_model_checksum(model);
    if model.checksum_fnv1a64 != expected_checksum {
        return Err("台账模型整体 FNV-1a 校验和不匹配".to_string());
    }
    Ok(())
}

pub fn save_to_extra_fields(
    extra_fields: &mut BTreeMap<String, serde_json::Value>,
    model: &RovTetherVivLedgerModel,
) -> Result<(), String> {
    verify_ledger_chain(model)?;
    let value =
        serde_json::to_value(model).map_err(|err| format!("序列化系缆 VIV 台账失败：{err}"))?;
    extra_fields.insert(ROV_TETHER_VIV_LEDGER_KEY.to_string(), value);
    Ok(())
}

pub fn load_from_extra_fields(
    extra_fields: &BTreeMap<String, serde_json::Value>,
) -> Result<RovTetherVivLedgerModel, String> {
    let raw = extra_fields
        .get(ROV_TETHER_VIV_LEDGER_KEY)
        .ok_or_else(|| "工程扩展字段中缺少系缆 VIV 台账数据".to_string())?;
    let model: RovTetherVivLedgerModel = serde_json::from_value(raw.clone())
        .map_err(|err| format!("反序列化系缆 VIV 台账失败：{err}"))?;
    verify_ledger_chain(&model)?;
    Ok(model)
}
