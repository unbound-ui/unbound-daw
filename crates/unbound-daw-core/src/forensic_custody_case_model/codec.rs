use crate::forensic_custody_case_model::types::{
    FNV1A_64_OFFSET_BASIS, FORENSIC_CUSTODY_SCHEMA_KEY, FORENSIC_CUSTODY_SCHEMA_VERSION,
    ForensicCustodyCasePlan, ForensicCustodyError, action_kind_code, hash_bool,
    hash_recipe_snapshot, hash_str, hash_u8, hash_u32, hash_u64,
};

pub fn compute_custody_plan_checksum(plan: &ForensicCustodyCasePlan) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    hash_str(&mut hash, FORENSIC_CUSTODY_SCHEMA_KEY);
    hash_u32(&mut hash, plan.schema_version);
    hash_str(&mut hash, &plan.case_number);
    hash_str(&mut hash, &plan.laboratory_name);
    hash_str(&mut hash, &plan.lead_examiner);
    hash_bool(&mut hash, plan.sealed);

    hash_u64(&mut hash, plan.exhibits.len() as u64);
    for (key, exhibit) in &plan.exhibits {
        hash_str(&mut hash, key);
        hash_str(&mut hash, &exhibit.exhibit_id);
        hash_str(&mut hash, &exhibit.exhibit_label);
        hash_str(&mut hash, &exhibit.source_device_info);
        hash_u32(&mut hash, exhibit.sample_rate_hz);
        hash_u8(&mut hash, exhibit.channel_count);
        hash_u64(&mut hash, exhibit.duration_ms);
        hash_u64(&mut hash, exhibit.original_payload_fnv1a_64);
        hash_bool(&mut hash, exhibit.read_only_locked);
        hash_u64(&mut hash, exhibit.tags.len() as u64);
        for tag in &exhibit.tags {
            hash_str(&mut hash, tag);
        }
    }

    hash_u64(&mut hash, plan.ledger.len() as u64);
    for event in &plan.ledger {
        hash_u32(&mut hash, event.seq_index);
        hash_str(&mut hash, &event.exhibit_id);
        hash_u64(&mut hash, event.timestamp_epoch_s);
        hash_str(&mut hash, &event.operator_badge_id);
        hash_u8(&mut hash, action_kind_code(event.action));
        hash_str(&mut hash, &event.summary_zh);
        hash_u64(&mut hash, event.observed_payload_fnv1a_64);
        hash_recipe_snapshot(&mut hash, &event.recipe_snapshot);
        hash_u64(&mut hash, event.prev_link_hash);
        hash_u64(&mut hash, event.link_hash);
    }

    hash
}

pub fn serialize_custody_plan(
    plan: &ForensicCustodyCasePlan,
) -> Result<String, ForensicCustodyError> {
    if plan.schema_version != FORENSIC_CUSTODY_SCHEMA_VERSION {
        return Err(ForensicCustodyError::UnsupportedSchemaVersion {
            expected: FORENSIC_CUSTODY_SCHEMA_VERSION,
            actual: plan.schema_version,
        });
    }

    let mut normalized = plan.clone();
    normalized.checksum_fnv1a_64 = compute_custody_plan_checksum(&normalized);
    serde_json::to_string_pretty(&normalized).map_err(|err| ForensicCustodyError::CodecFailed {
        detail: err.to_string(),
    })
}

pub fn deserialize_custody_plan(
    raw: &str,
) -> Result<ForensicCustodyCasePlan, ForensicCustodyError> {
    let plan: ForensicCustodyCasePlan =
        serde_json::from_str(raw).map_err(|err| ForensicCustodyError::CodecFailed {
            detail: err.to_string(),
        })?;

    if plan.schema_version != FORENSIC_CUSTODY_SCHEMA_VERSION {
        return Err(ForensicCustodyError::UnsupportedSchemaVersion {
            expected: FORENSIC_CUSTODY_SCHEMA_VERSION,
            actual: plan.schema_version,
        });
    }

    let actual_checksum = compute_custody_plan_checksum(&plan);
    if actual_checksum != plan.checksum_fnv1a_64 {
        return Err(ForensicCustodyError::ChecksumMismatch {
            expected: plan.checksum_fnv1a_64,
            actual: actual_checksum,
        });
    }

    Ok(plan)
}
