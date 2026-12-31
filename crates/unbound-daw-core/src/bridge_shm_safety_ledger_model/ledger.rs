use std::collections::{BTreeMap, BTreeSet};

use super::types::{
    BridgeSafetyLedgerSnapshot, FNV1A_64_OFFSET_BASIS, FNV1A_64_PRIME, MaintenanceActionStatus,
    MemberSafetyRecord, SafetyLedgerError, StructuralConditionGrade,
};

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

pub fn compute_wire_break_ratio(
    cumulative_wire_breaks: u32,
    total_wires: u32,
) -> Result<f64, SafetyLedgerError> {
    if total_wires == 0 {
        if cumulative_wire_breaks == 0 {
            return Ok(0.0);
        }
        return Err(SafetyLedgerError::InvalidWireBreakRatio);
    }
    let ratio = f64::from(cumulative_wire_breaks) / f64::from(total_wires);
    if !(0.0..=1.0).contains(&ratio) || !ratio.is_finite() {
        return Err(SafetyLedgerError::InvalidWireBreakRatio);
    }
    Ok(ratio)
}

pub fn classify_condition_grade(
    health_score: f64,
    wire_break_ratio: f64,
    latest_b_value: f64,
) -> Result<StructuralConditionGrade, SafetyLedgerError> {
    if !(0.0..=100.0).contains(&health_score) || !health_score.is_finite() {
        return Err(SafetyLedgerError::InvalidHealthScore);
    }
    if !(0.0..=1.0).contains(&wire_break_ratio) || !wire_break_ratio.is_finite() {
        return Err(SafetyLedgerError::InvalidWireBreakRatio);
    }
    let grade = if wire_break_ratio >= 0.05 || health_score < 40.0 || latest_b_value < 0.9 {
        StructuralConditionGrade::GradeFive
    } else if wire_break_ratio >= 0.03 || health_score < 55.0 || latest_b_value < 1.1 {
        StructuralConditionGrade::GradeFour
    } else if wire_break_ratio >= 0.015 || health_score < 70.0 || latest_b_value < 1.4 {
        StructuralConditionGrade::GradeThree
    } else if wire_break_ratio > 0.0 || health_score < 85.0 {
        StructuralConditionGrade::GradeTwo
    } else {
        StructuralConditionGrade::GradeOne
    };
    Ok(grade)
}

pub fn build_ledger_snapshot(
    bridge_name: &str,
    records: Vec<MemberSafetyRecord>,
) -> Result<BridgeSafetyLedgerSnapshot, SafetyLedgerError> {
    if records.is_empty() {
        return Err(SafetyLedgerError::EmptyLedger);
    }
    let mut seen_ids = BTreeSet::new();
    let mut grade_counts = BTreeMap::new();
    let mut open_alert_count = 0usize;
    let mut score_sum = 0.0_f64;
    for rec in &records {
        if !seen_ids.insert(rec.member_id.as_str()) {
            return Err(SafetyLedgerError::DuplicateMemberId);
        }
        if !(0.0..=100.0).contains(&rec.health_score) || !rec.health_score.is_finite() {
            return Err(SafetyLedgerError::InvalidHealthScore);
        }
        *grade_counts.entry(rec.condition_grade).or_insert(0) += 1;
        if rec.condition_grade >= StructuralConditionGrade::GradeThree
            && rec.action_status != MaintenanceActionStatus::VerifiedClosed
        {
            open_alert_count += 1;
        }
        score_sum += rec.health_score;
    }
    let mean_health_score = score_sum / records.len() as f64;
    let payload = format!("{bridge_name}:{}:{mean_health_score:.3}", records.len());
    let checksum_fnv1a64 = fnv1a_64(payload.as_bytes());
    Ok(BridgeSafetyLedgerSnapshot {
        bridge_name: bridge_name.to_string(),
        records,
        grade_counts,
        open_alert_count,
        mean_health_score,
        checksum_fnv1a64,
    })
}
