use std::collections::{BTreeMap, BTreeSet};

use super::codec::compute_pava_plan_checksum;
use super::types::{
    ConflictPolicy, EvacuationPhase, LineSupervisionStatus, MAX_PAGING_SOURCES, MAX_PAVA_ZONES,
    PAVA_ZONE_PRIORITY_SCHEMA_VERSION, PagingPriorityClass, PagingSourceRequest,
    PavaSystemArbitrationReport, PavaZonePriorityError, PavaZonePriorityPlan, PavaZoneSpec,
    ZoneArbitrationOutcome,
};

pub fn default_priority_rank(priority_class: PagingPriorityClass) -> u8 {
    match priority_class {
        PagingPriorityClass::BackgroundMusic => 10,
        PagingPriorityClass::ScheduledAnnouncement => 30,
        PagingPriorityClass::LivePagingStation => 50,
        PagingPriorityClass::AlertPhasedEvacuation => 70,
        PagingPriorityClass::EmergencyEvacuation => 90,
        PagingPriorityClass::FiremanMicrophone => 100,
    }
}

pub fn default_pava_zone_priority_plan(facility_name: impl Into<String>) -> PavaZonePriorityPlan {
    let default_zones = [
        ("zone_01", "候机大厅"),
        ("zone_02", "登机廊桥"),
        ("zone_03", "商业连廊"),
        ("zone_04", "地下车库"),
    ];
    let mut zones = BTreeMap::new();
    let mut all_zone_ids = BTreeSet::new();
    for (zone_id, zone_name) in default_zones {
        all_zone_ids.insert(zone_id.to_string());
        zones.insert(
            zone_id.to_string(),
            PavaZoneSpec {
                zone_id: zone_id.to_string(),
                zone_name: zone_name.to_string(),
                line_voltage_v: 100.0,
                nominal_impedance_ohm: 20.0,
                measured_impedance_ohm: 20.0,
                line_a_status: LineSupervisionStatus::Nominal,
                line_b_status: LineSupervisionStatus::Nominal,
                spare_amp_available: true,
                muted_non_emergency: false,
            },
        );
    }

    let mut requests = BTreeMap::new();
    requests.insert(
        "src_bgm".to_string(),
        PagingSourceRequest {
            source_id: "src_bgm".to_string(),
            source_name: "背景音乐".to_string(),
            priority_class: PagingPriorityClass::BackgroundMusic,
            priority_rank: default_priority_rank(PagingPriorityClass::BackgroundMusic),
            conflict_policy: ConflictPolicy::PreemptLowerPriority,
            override_all_zones: false,
            target_zones: all_zone_ids,
            active: true,
        },
    );

    let mut paging_targets = BTreeSet::new();
    paging_targets.insert("zone_01".to_string());
    requests.insert(
        "src_paging".to_string(),
        PagingSourceRequest {
            source_id: "src_paging".to_string(),
            source_name: "值班室寻呼话筒".to_string(),
            priority_class: PagingPriorityClass::LivePagingStation,
            priority_rank: default_priority_rank(PagingPriorityClass::LivePagingStation),
            conflict_policy: ConflictPolicy::QueueUntilFree,
            override_all_zones: false,
            target_zones: paging_targets,
            active: false,
        },
    );

    let mut plan = PavaZonePriorityPlan {
        schema_version: PAVA_ZONE_PRIORITY_SCHEMA_VERSION,
        facility_name: facility_name.into(),
        phase: EvacuationPhase::NormalStandby,
        impedance_tolerance_ratio: 0.20,
        zones,
        requests,
        checksum_fnv1a_64: 0,
    };
    plan.checksum_fnv1a_64 = compute_pava_plan_checksum(&plan);
    plan
}

pub fn validate_pava_plan(plan: &PavaZonePriorityPlan) -> Result<(), PavaZonePriorityError> {
    if plan.schema_version != PAVA_ZONE_PRIORITY_SCHEMA_VERSION {
        return Err(PavaZonePriorityError::UnsupportedSchemaVersion {
            expected: PAVA_ZONE_PRIORITY_SCHEMA_VERSION,
            actual: plan.schema_version,
        });
    }
    if plan.zones.is_empty() || plan.zones.len() > MAX_PAVA_ZONES {
        return Err(PavaZonePriorityError::InvalidZoneCount);
    }
    if plan.requests.len() > MAX_PAGING_SOURCES {
        return Err(PavaZonePriorityError::TooManyPagingSources);
    }
    if !plan.impedance_tolerance_ratio.is_finite()
        || !(0.05..=0.50).contains(&plan.impedance_tolerance_ratio)
    {
        return Err(PavaZonePriorityError::InvalidImpedanceTolerance);
    }
    for (zone_key, zone) in &plan.zones {
        let voltage_ok = zone.line_voltage_v.is_finite() && zone.line_voltage_v > 0.0;
        let nominal_ok = zone.nominal_impedance_ohm.is_finite() && zone.nominal_impedance_ohm > 0.0;
        let measured_ok =
            zone.measured_impedance_ohm.is_finite() && zone.measured_impedance_ohm > 0.0;
        if !voltage_ok || !nominal_ok || !measured_ok {
            return Err(PavaZonePriorityError::InvalidLineParameter {
                zone_id: zone_key.clone(),
            });
        }
    }
    for (req_key, req) in &plan.requests {
        for target_zone_id in &req.target_zones {
            if !plan.zones.contains_key(target_zone_id) {
                return Err(PavaZonePriorityError::UnknownTargetZone {
                    source_id: req_key.clone(),
                    zone_id: target_zone_id.clone(),
                });
            }
        }
    }
    Ok(())
}

fn is_emergency_priority(priority_class: PagingPriorityClass) -> bool {
    matches!(
        priority_class,
        PagingPriorityClass::AlertPhasedEvacuation
            | PagingPriorityClass::EmergencyEvacuation
            | PagingPriorityClass::FiremanMicrophone
    )
}

fn is_line_faulted(status: LineSupervisionStatus) -> bool {
    matches!(
        status,
        LineSupervisionStatus::OpenCircuitFault
            | LineSupervisionStatus::ShortCircuitFault
            | LineSupervisionStatus::EarthLeakageFault
    )
}

fn is_impedance_out_of_tolerance(zone: &PavaZoneSpec, tolerance_ratio: f64) -> bool {
    let deviation = (zone.measured_impedance_ohm - zone.nominal_impedance_ohm).abs();
    deviation / zone.nominal_impedance_ohm > tolerance_ratio
}

fn priority_class_name(priority_class: PagingPriorityClass) -> &'static str {
    match priority_class {
        PagingPriorityClass::BackgroundMusic => "BackgroundMusic",
        PagingPriorityClass::ScheduledAnnouncement => "ScheduledAnnouncement",
        PagingPriorityClass::LivePagingStation => "LivePagingStation",
        PagingPriorityClass::AlertPhasedEvacuation => "AlertPhasedEvacuation",
        PagingPriorityClass::EmergencyEvacuation => "EmergencyEvacuation",
        PagingPriorityClass::FiremanMicrophone => "FiremanMicrophone",
    }
}

fn escape_csv_field(field: &str) -> String {
    if field.contains([',', '"', '\n', '\r']) {
        let escaped = field.replace('"', "\"\"");
        format!("\"{escaped}\"")
    } else {
        field.to_string()
    }
}

pub fn arbitrate_pava_zones(
    plan: &PavaZonePriorityPlan,
) -> Result<PavaSystemArbitrationReport, PavaZonePriorityError> {
    validate_pava_plan(plan)?;

    let mut zone_outcomes = BTreeMap::new();
    let mut active_emergency_zones = 0usize;
    let mut faulted_zones = 0usize;
    let mut failover_zones = 0usize;
    let mut en54_supervision_compliant = true;

    for (zone_id, zone) in &plan.zones {
        let line_a_fault = is_line_faulted(zone.line_a_status);
        let line_b_fault = is_line_faulted(zone.line_b_status);
        let impedance_fault = is_impedance_out_of_tolerance(zone, plan.impedance_tolerance_ratio);
        let spare_marked = zone.line_a_status == LineSupervisionStatus::SpareAmpActive
            || zone.line_b_status == LineSupervisionStatus::SpareAmpActive;
        let both_lines_faulted = line_a_fault && line_b_fault;
        let any_fault = line_a_fault || line_b_fault || impedance_fault;
        let failover_engaged =
            (any_fault || spare_marked) && zone.spare_amp_available && !both_lines_faulted;
        let zone_healthy = !any_fault;

        if !zone_healthy {
            faulted_zones += 1;
        }
        if failover_engaged {
            failover_zones += 1;
        }
        if both_lines_faulted || (any_fault && !zone.spare_amp_available) {
            en54_supervision_compliant = false;
        }

        let mut eligible: Vec<(&String, &PagingSourceRequest)> = plan
            .requests
            .iter()
            .filter(|(_, req)| {
                if !req.active {
                    return false;
                }
                let targeted = req.override_all_zones || req.target_zones.contains(zone_id);
                if !targeted {
                    return false;
                }
                if zone.muted_non_emergency {
                    req.override_all_zones || is_emergency_priority(req.priority_class)
                } else {
                    true
                }
            })
            .collect();

        eligible.sort_by(|(id_a, req_a), (id_b, req_b)| {
            req_b
                .priority_class
                .cmp(&req_a.priority_class)
                .then_with(|| req_b.priority_rank.cmp(&req_a.priority_rank))
                .then_with(|| req_b.override_all_zones.cmp(&req_a.override_all_zones))
                .then_with(|| id_a.cmp(id_b))
        });

        let (
            winning_source_id,
            winning_priority_class,
            ducked_bgm,
            override_mute_bypassed,
            queued_source_ids,
        ) = if let Some((winner_key, winner)) = eligible.first() {
            let winner_class = winner.priority_class;
            if is_emergency_priority(winner_class) {
                active_emergency_zones += 1;
            }
            let bgm_present = eligible
                .iter()
                .skip(1)
                .any(|(_, req)| req.priority_class == PagingPriorityClass::BackgroundMusic);
            let ducked = bgm_present && winner_class > PagingPriorityClass::BackgroundMusic;
            let mute_bypassed = zone.muted_non_emergency
                && (winner.override_all_zones || is_emergency_priority(winner_class));
            let queued: Vec<String> = eligible
                .iter()
                .skip(1)
                .filter(|(_, req)| req.conflict_policy == ConflictPolicy::QueueUntilFree)
                .map(|(req_key, _)| (*req_key).clone())
                .collect();
            (
                Some((*winner_key).clone()),
                Some(winner_class),
                ducked,
                mute_bypassed,
                queued,
            )
        } else {
            (None, None, false, false, Vec::new())
        };

        zone_outcomes.insert(
            zone_id.clone(),
            ZoneArbitrationOutcome {
                zone_id: zone_id.clone(),
                winning_source_id,
                winning_priority_class,
                ducked_bgm,
                override_mute_bypassed,
                queued_source_ids,
                failover_engaged,
                zone_healthy,
            },
        );
    }

    Ok(PavaSystemArbitrationReport {
        phase: plan.phase,
        total_zones: plan.zones.len(),
        active_emergency_zones,
        faulted_zones,
        failover_zones,
        en54_supervision_compliant,
        zone_outcomes,
    })
}

pub fn export_pava_arbitration_csv(
    plan: &PavaZonePriorityPlan,
) -> Result<String, PavaZonePriorityError> {
    let report = arbitrate_pava_zones(plan)?;
    let mut lines = Vec::with_capacity(report.zone_outcomes.len() + 1);
    lines.push(
        "zone_id,winning_source_id,winning_priority_class,ducked_bgm,override_mute_bypassed,failover_engaged,zone_healthy,queued_source_ids"
            .to_string(),
    );
    for (zone_id, outcome) in &report.zone_outcomes {
        let source_text = outcome.winning_source_id.as_deref().unwrap_or("");
        let class_text = outcome
            .winning_priority_class
            .map(priority_class_name)
            .unwrap_or("");
        let queued_text = outcome.queued_source_ids.join(";");
        let row = format!(
            "{},{},{},{},{},{},{},{}",
            escape_csv_field(zone_id),
            escape_csv_field(source_text),
            escape_csv_field(class_text),
            outcome.ducked_bgm,
            outcome.override_mute_bypassed,
            outcome.failover_engaged,
            outcome.zone_healthy,
            escape_csv_field(&queued_text)
        );
        lines.push(row);
    }
    Ok(lines.join("\n"))
}
