use super::arbiter::validate_pava_plan;
use super::types::{
    ConflictPolicy, EvacuationPhase, LineSupervisionStatus, PAVA_ZONE_PRIORITY_SCHEMA_VERSION,
    PagingPriorityClass, PavaZonePriorityError, PavaZonePriorityPlan,
};

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3;

fn fnv1a_update_bytes(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
}

fn fnv1a_update_str(hash: &mut u64, value: &str) {
    let bytes = value.as_bytes();
    fnv1a_update_bytes(hash, &(bytes.len() as u64).to_le_bytes());
    fnv1a_update_bytes(hash, bytes);
}

fn fnv1a_update_f64(hash: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_update_bytes(hash, &normalized.to_le_bytes());
}

fn fnv1a_update_bool(hash: &mut u64, value: bool) {
    fnv1a_update_bytes(hash, &[u8::from(value)]);
}

fn phase_code(phase: EvacuationPhase) -> u8 {
    match phase {
        EvacuationPhase::NormalStandby => 0,
        EvacuationPhase::AlertPhased => 1,
        EvacuationPhase::EmergencyEvacuate => 2,
        EvacuationPhase::AllClear => 3,
    }
}

fn priority_code(priority_class: PagingPriorityClass) -> u8 {
    match priority_class {
        PagingPriorityClass::BackgroundMusic => 0,
        PagingPriorityClass::ScheduledAnnouncement => 1,
        PagingPriorityClass::LivePagingStation => 2,
        PagingPriorityClass::AlertPhasedEvacuation => 3,
        PagingPriorityClass::EmergencyEvacuation => 4,
        PagingPriorityClass::FiremanMicrophone => 5,
    }
}

fn conflict_code(policy: ConflictPolicy) -> u8 {
    match policy {
        ConflictPolicy::PreemptLowerPriority => 0,
        ConflictPolicy::QueueUntilFree => 1,
        ConflictPolicy::RejectIfBusy => 2,
    }
}

fn supervision_code(status: LineSupervisionStatus) -> u8 {
    match status {
        LineSupervisionStatus::Nominal => 0,
        LineSupervisionStatus::OpenCircuitFault => 1,
        LineSupervisionStatus::ShortCircuitFault => 2,
        LineSupervisionStatus::EarthLeakageFault => 3,
        LineSupervisionStatus::SpareAmpActive => 4,
    }
}

pub fn compute_pava_plan_checksum(plan: &PavaZonePriorityPlan) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    fnv1a_update_bytes(&mut hash, &plan.schema_version.to_le_bytes());
    fnv1a_update_str(&mut hash, &plan.facility_name);
    fnv1a_update_bytes(&mut hash, &[phase_code(plan.phase)]);
    fnv1a_update_f64(&mut hash, plan.impedance_tolerance_ratio);

    fnv1a_update_bytes(&mut hash, &(plan.zones.len() as u64).to_le_bytes());
    for (zone_key, zone) in &plan.zones {
        fnv1a_update_str(&mut hash, zone_key);
        fnv1a_update_str(&mut hash, &zone.zone_id);
        fnv1a_update_str(&mut hash, &zone.zone_name);
        fnv1a_update_f64(&mut hash, zone.line_voltage_v);
        fnv1a_update_f64(&mut hash, zone.nominal_impedance_ohm);
        fnv1a_update_f64(&mut hash, zone.measured_impedance_ohm);
        fnv1a_update_bytes(&mut hash, &[supervision_code(zone.line_a_status)]);
        fnv1a_update_bytes(&mut hash, &[supervision_code(zone.line_b_status)]);
        fnv1a_update_bool(&mut hash, zone.spare_amp_available);
        fnv1a_update_bool(&mut hash, zone.muted_non_emergency);
    }

    fnv1a_update_bytes(&mut hash, &(plan.requests.len() as u64).to_le_bytes());
    for (req_key, req) in &plan.requests {
        fnv1a_update_str(&mut hash, req_key);
        fnv1a_update_str(&mut hash, &req.source_id);
        fnv1a_update_str(&mut hash, &req.source_name);
        fnv1a_update_bytes(&mut hash, &[priority_code(req.priority_class)]);
        fnv1a_update_bytes(&mut hash, &[req.priority_rank]);
        fnv1a_update_bytes(&mut hash, &[conflict_code(req.conflict_policy)]);
        fnv1a_update_bool(&mut hash, req.override_all_zones);
        fnv1a_update_bytes(&mut hash, &(req.target_zones.len() as u64).to_le_bytes());
        for target_zone in &req.target_zones {
            fnv1a_update_str(&mut hash, target_zone);
        }
        fnv1a_update_bool(&mut hash, req.active);
    }

    hash
}

pub fn serialize_pava_plan(plan: &PavaZonePriorityPlan) -> Result<String, PavaZonePriorityError> {
    validate_pava_plan(plan)?;
    let mut stamped = plan.clone();
    stamped.checksum_fnv1a_64 = compute_pava_plan_checksum(&stamped);
    serde_json::to_string_pretty(&stamped).map_err(|err| PavaZonePriorityError::CodecFailed {
        detail: err.to_string(),
    })
}

pub fn deserialize_pava_plan(raw: &str) -> Result<PavaZonePriorityPlan, PavaZonePriorityError> {
    let plan: PavaZonePriorityPlan =
        serde_json::from_str(raw).map_err(|err| PavaZonePriorityError::CodecFailed {
            detail: err.to_string(),
        })?;
    if plan.schema_version != PAVA_ZONE_PRIORITY_SCHEMA_VERSION {
        return Err(PavaZonePriorityError::UnsupportedSchemaVersion {
            expected: PAVA_ZONE_PRIORITY_SCHEMA_VERSION,
            actual: plan.schema_version,
        });
    }
    let actual = compute_pava_plan_checksum(&plan);
    if actual != plan.checksum_fnv1a_64 {
        return Err(PavaZonePriorityError::ChecksumMismatch {
            expected: plan.checksum_fnv1a_64,
            actual,
        });
    }
    validate_pava_plan(&plan)?;
    Ok(plan)
}
