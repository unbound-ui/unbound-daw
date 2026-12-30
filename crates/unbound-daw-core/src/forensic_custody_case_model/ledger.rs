use crate::forensic_custody_case_model::codec::compute_custody_plan_checksum;
use crate::forensic_custody_case_model::types::{
    CustodyActionKind, CustodyChainAuditReport, CustodyLedgerEvent, EnhancementRecipeSnapshot,
    FNV1A_64_OFFSET_BASIS, ForensicCustodyCasePlan, ForensicCustodyError,
    ForensicVerificationStatus, MAX_CUSTODY_EVENTS, MAX_EVIDENCE_EXHIBITS, action_kind_code,
    action_kind_label_zh, hash_recipe_snapshot, hash_str, hash_u8, hash_u32, hash_u64,
};

pub fn compute_ledger_link_hash(event: &CustodyLedgerEvent) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    hash_str(&mut hash, "forensic_custody_ledger_link_v1");
    hash_u32(&mut hash, event.seq_index);
    hash_str(&mut hash, &event.exhibit_id);
    hash_u64(&mut hash, event.timestamp_epoch_s);
    hash_str(&mut hash, &event.operator_badge_id);
    hash_u8(&mut hash, action_kind_code(event.action));
    hash_str(&mut hash, &event.summary_zh);
    hash_u64(&mut hash, event.observed_payload_fnv1a_64);
    hash_recipe_snapshot(&mut hash, &event.recipe_snapshot);
    hash_u64(&mut hash, event.prev_link_hash);
    hash
}

fn validate_case_metadata_and_exhibits(
    plan: &ForensicCustodyCasePlan,
) -> Result<(), ForensicCustodyError> {
    if plan.case_number.trim().is_empty()
        || plan.laboratory_name.trim().is_empty()
        || plan.lead_examiner.trim().is_empty()
    {
        return Err(ForensicCustodyError::EmptyCaseMetadata);
    }

    if plan.exhibits.is_empty() || plan.exhibits.len() > MAX_EVIDENCE_EXHIBITS {
        return Err(ForensicCustodyError::InvalidExhibitCount);
    }

    for (key, exhibit) in &plan.exhibits {
        if !(8_000..=384_000).contains(&exhibit.sample_rate_hz)
            || !(1..=64).contains(&exhibit.channel_count)
        {
            return Err(ForensicCustodyError::InvalidExhibitAudioSpec {
                exhibit_id: key.clone(),
            });
        }
        if !exhibit.read_only_locked {
            return Err(ForensicCustodyError::ExhibitReadOnlyViolation {
                exhibit_id: key.clone(),
            });
        }
    }

    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn append_custody_event(
    plan: &mut ForensicCustodyCasePlan,
    exhibit_id: impl Into<String>,
    timestamp_epoch_s: u64,
    operator_badge_id: impl Into<String>,
    action: CustodyActionKind,
    summary_zh: impl Into<String>,
    observed_payload_fnv1a_64: u64,
    recipe_snapshot: Option<EnhancementRecipeSnapshot>,
) -> Result<u64, ForensicCustodyError> {
    if plan.sealed {
        return Err(ForensicCustodyError::CaseAlreadySealed);
    }

    validate_case_metadata_and_exhibits(plan)?;

    if plan.ledger.len() >= MAX_CUSTODY_EVENTS {
        return Err(ForensicCustodyError::LedgerCapacityExceeded);
    }

    let exhibit_id = exhibit_id.into();
    let exhibit =
        plan.exhibits
            .get(&exhibit_id)
            .ok_or_else(|| ForensicCustodyError::UnknownExhibit {
                exhibit_id: exhibit_id.clone(),
            })?;

    if !exhibit.read_only_locked {
        return Err(ForensicCustodyError::ExhibitReadOnlyViolation {
            exhibit_id: exhibit_id.clone(),
        });
    }

    if observed_payload_fnv1a_64 != exhibit.original_payload_fnv1a_64 {
        return Err(ForensicCustodyError::ExhibitHashMismatch {
            exhibit_id,
            expected: exhibit.original_payload_fnv1a_64,
            actual: observed_payload_fnv1a_64,
        });
    }

    let seq_index = plan.ledger.len() as u32;
    let prev_link_hash = match plan.ledger.last() {
        Some(prev) => {
            if timestamp_epoch_s < prev.timestamp_epoch_s {
                return Err(ForensicCustodyError::NonMonotonicTimestamp { seq_index });
            }
            prev.link_hash
        }
        None => 0,
    };

    let mut event = CustodyLedgerEvent {
        seq_index,
        exhibit_id,
        timestamp_epoch_s,
        operator_badge_id: operator_badge_id.into(),
        action,
        summary_zh: summary_zh.into(),
        observed_payload_fnv1a_64,
        recipe_snapshot,
        prev_link_hash,
        link_hash: 0,
    };
    let link_hash = compute_ledger_link_hash(&event);
    event.link_hash = link_hash;

    plan.ledger.push(event);
    if action == CustodyActionKind::CourtReportSealed {
        plan.sealed = true;
    }
    plan.checksum_fnv1a_64 = compute_custody_plan_checksum(plan);

    Ok(link_hash)
}

pub fn audit_custody_chain(
    plan: &ForensicCustodyCasePlan,
) -> Result<CustodyChainAuditReport, ForensicCustodyError> {
    validate_case_metadata_and_exhibits(plan)?;

    if plan.ledger.len() > MAX_CUSTODY_EVENTS {
        return Err(ForensicCustodyError::LedgerCapacityExceeded);
    }

    let mut expected_prev_hash = 0_u64;
    let mut prev_timestamp: Option<u64> = None;

    for (idx, event) in plan.ledger.iter().enumerate() {
        let expected_seq = idx as u32;
        if event.seq_index != expected_seq {
            return Err(ForensicCustodyError::ChainLinkBroken {
                seq_index: event.seq_index,
            });
        }

        if let Some(last_ts) = prev_timestamp
            && event.timestamp_epoch_s < last_ts
        {
            return Err(ForensicCustodyError::NonMonotonicTimestamp {
                seq_index: event.seq_index,
            });
        }

        if event.prev_link_hash != expected_prev_hash {
            return Err(ForensicCustodyError::ChainLinkBroken {
                seq_index: event.seq_index,
            });
        }

        let computed_hash = compute_ledger_link_hash(event);
        if computed_hash != event.link_hash {
            return Err(ForensicCustodyError::ChainLinkBroken {
                seq_index: event.seq_index,
            });
        }

        let exhibit = plan.exhibits.get(&event.exhibit_id).ok_or_else(|| {
            ForensicCustodyError::UnknownExhibit {
                exhibit_id: event.exhibit_id.clone(),
            }
        })?;

        if event.observed_payload_fnv1a_64 != exhibit.original_payload_fnv1a_64 {
            return Err(ForensicCustodyError::ExhibitHashMismatch {
                exhibit_id: event.exhibit_id.clone(),
                expected: exhibit.original_payload_fnv1a_64,
                actual: event.observed_payload_fnv1a_64,
            });
        }

        expected_prev_hash = event.link_hash;
        prev_timestamp = Some(event.timestamp_epoch_s);
    }

    let status = if plan.sealed {
        ForensicVerificationStatus::SealedForCourt
    } else {
        ForensicVerificationStatus::VerifiedIntact
    };

    Ok(CustodyChainAuditReport {
        case_number: plan.case_number.clone(),
        total_exhibits: plan.exhibits.len(),
        total_events: plan.ledger.len(),
        chain_intact: true,
        all_originals_read_only: true,
        first_broken_seq: None,
        status,
    })
}

fn escape_csv_field(field: &str) -> String {
    if field.contains(',') || field.contains('"') || field.contains('\n') || field.contains('\r') {
        let escaped = field.replace('"', "\"\"");
        format!("\"{escaped}\"")
    } else {
        field.to_string()
    }
}

pub fn export_custody_court_csv(
    plan: &ForensicCustodyCasePlan,
) -> Result<String, ForensicCustodyError> {
    let _report = audit_custody_chain(plan)?;

    let mut out = String::from(
        "序号,案件编号,检材编号,时间戳秒,操作员警号,操作类型,摘要,实测哈希,前序链哈希,当前链哈希,已封存\n",
    );
    let sealed_label = if plan.sealed { "是" } else { "否" };

    for event in &plan.ledger {
        let row = format!(
            "{},{},{},{},{},{},{},{:016x},{:016x},{:016x},{}\n",
            event.seq_index,
            escape_csv_field(&plan.case_number),
            escape_csv_field(&event.exhibit_id),
            event.timestamp_epoch_s,
            escape_csv_field(&event.operator_badge_id),
            escape_csv_field(action_kind_label_zh(event.action)),
            escape_csv_field(&event.summary_zh),
            event.observed_payload_fnv1a_64,
            event.prev_link_hash,
            event.link_hash,
            sealed_label,
        );
        out.push_str(&row);
    }

    Ok(out)
}
