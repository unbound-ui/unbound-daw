use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

use super::{
    ConflictPolicy, EvacuationPhase, LineSupervisionStatus, MAX_PAGING_SOURCES, MAX_PAVA_ZONES,
    PAVA_ZONE_PRIORITY_SCHEMA_KEY, PAVA_ZONE_PRIORITY_SCHEMA_VERSION, PagingPriorityClass,
    PagingSourceRequest, PavaZonePriorityError, PavaZoneSpec, arbitrate_pava_zones,
    compute_pava_plan_checksum, default_pava_zone_priority_plan, default_priority_rank,
    deserialize_pava_plan, export_pava_arbitration_csv, serialize_pava_plan, validate_pava_plan,
};

fn build_request(
    source_id: &str,
    source_name: &str,
    priority_class: PagingPriorityClass,
    conflict_policy: ConflictPolicy,
    override_all_zones: bool,
    zones: &[&str],
    active: bool,
) -> PagingSourceRequest {
    let mut target_zones = BTreeSet::new();
    for zone_id in zones {
        target_zones.insert((*zone_id).to_string());
    }
    PagingSourceRequest {
        source_id: source_id.to_string(),
        source_name: source_name.to_string(),
        priority_class,
        priority_rank: default_priority_rank(priority_class),
        conflict_policy,
        override_all_zones,
        target_zones,
        active,
    }
}

#[test]
fn six_level_priority_preemption_and_override() -> Result<(), PavaZonePriorityError> {
    assert_eq!(PAVA_ZONE_PRIORITY_SCHEMA_KEY, "pava_zone_priority_model_v1");
    assert_eq!(PAVA_ZONE_PRIORITY_SCHEMA_VERSION, 1);
    assert!(
        default_priority_rank(PagingPriorityClass::FiremanMicrophone)
            > default_priority_rank(PagingPriorityClass::EmergencyEvacuation)
    );
    assert!(
        default_priority_rank(PagingPriorityClass::EmergencyEvacuation)
            > default_priority_rank(PagingPriorityClass::AlertPhasedEvacuation)
    );
    assert!(
        default_priority_rank(PagingPriorityClass::AlertPhasedEvacuation)
            > default_priority_rank(PagingPriorityClass::LivePagingStation)
    );
    assert!(
        default_priority_rank(PagingPriorityClass::LivePagingStation)
            > default_priority_rank(PagingPriorityClass::ScheduledAnnouncement)
    );
    assert!(
        default_priority_rank(PagingPriorityClass::ScheduledAnnouncement)
            > default_priority_rank(PagingPriorityClass::BackgroundMusic)
    );

    let mut plan = default_pava_zone_priority_plan("枢纽航站楼");
    plan.phase = EvacuationPhase::EmergencyEvacuate;
    if let Some(zone_1) = plan.zones.get_mut("zone_01") {
        zone_1.muted_non_emergency = true;
    }
    if let Some(zone_2) = plan.zones.get_mut("zone_02") {
        zone_2.muted_non_emergency = true;
    }

    plan.requests.insert(
        "src_evac".to_string(),
        build_request(
            "src_evac",
            "自动紧急疏散",
            PagingPriorityClass::EmergencyEvacuation,
            ConflictPolicy::QueueUntilFree,
            false,
            &["zone_01"],
            true,
        ),
    );
    plan.requests.insert(
        "src_paging".to_string(),
        build_request(
            "src_paging",
            "人工寻呼站",
            PagingPriorityClass::LivePagingStation,
            ConflictPolicy::QueueUntilFree,
            false,
            &["zone_01", "zone_03"],
            true,
        ),
    );
    plan.requests.insert(
        "src_fireman".to_string(),
        build_request(
            "src_fireman",
            "消防控制室强切话筒",
            PagingPriorityClass::FiremanMicrophone,
            ConflictPolicy::PreemptLowerPriority,
            true,
            &[],
            true,
        ),
    );
    plan.requests.insert(
        "src_reject".to_string(),
        build_request(
            "src_reject",
            "定时广播",
            PagingPriorityClass::ScheduledAnnouncement,
            ConflictPolicy::RejectIfBusy,
            false,
            &["zone_03"],
            true,
        ),
    );

    let report = arbitrate_pava_zones(&plan)?;
    assert_eq!(report.total_zones, 4);
    assert_eq!(report.active_emergency_zones, 4);
    assert!(report.en54_supervision_compliant);

    let out_z1 = report.zone_outcomes.get("zone_01");
    assert!(out_z1.is_some());
    if let Some(z1) = out_z1 {
        assert_eq!(z1.winning_source_id.as_deref(), Some("src_fireman"));
        assert_eq!(
            z1.winning_priority_class,
            Some(PagingPriorityClass::FiremanMicrophone)
        );
        assert!(z1.override_mute_bypassed);
        assert!(!z1.ducked_bgm);
        assert_eq!(z1.queued_source_ids, vec!["src_evac".to_string()]);
    }

    let out_z3 = report.zone_outcomes.get("zone_03");
    assert!(out_z3.is_some());
    if let Some(z3) = out_z3 {
        assert_eq!(z3.winning_source_id.as_deref(), Some("src_fireman"));
        assert!(z3.ducked_bgm);
        assert!(!z3.override_mute_bypassed);
        assert_eq!(z3.queued_source_ids, vec!["src_paging".to_string()]);
    }

    Ok(())
}

#[test]
fn line_impedance_supervision_and_spare_amp_failover() -> Result<(), PavaZonePriorityError> {
    let mut plan = default_pava_zone_priority_plan("地铁换乘枢纽");
    plan.impedance_tolerance_ratio = 0.15;

    if let Some(zone_1) = plan.zones.get_mut("zone_01") {
        zone_1.measured_impedance_ohm = 24.5;
        zone_1.spare_amp_available = true;
    }
    if let Some(zone_2) = plan.zones.get_mut("zone_02") {
        zone_2.line_a_status = LineSupervisionStatus::OpenCircuitFault;
        zone_2.spare_amp_available = true;
    }

    let report_ok = arbitrate_pava_zones(&plan)?;
    assert_eq!(report_ok.faulted_zones, 2);
    assert_eq!(report_ok.failover_zones, 2);
    assert!(report_ok.en54_supervision_compliant);
    if let Some(z1) = report_ok.zone_outcomes.get("zone_01") {
        assert!(!z1.zone_healthy);
        assert!(z1.failover_engaged);
    }
    if let Some(z2) = report_ok.zone_outcomes.get("zone_02") {
        assert!(!z2.zone_healthy);
        assert!(z2.failover_engaged);
    }

    if let Some(zone_3) = plan.zones.get_mut("zone_03") {
        zone_3.line_a_status = LineSupervisionStatus::ShortCircuitFault;
        zone_3.line_b_status = LineSupervisionStatus::EarthLeakageFault;
        zone_3.spare_amp_available = true;
    }
    let report_dual_fault = arbitrate_pava_zones(&plan)?;
    assert!(!report_dual_fault.en54_supervision_compliant);
    if let Some(z3) = report_dual_fault.zone_outcomes.get("zone_03") {
        assert!(!z3.zone_healthy);
        assert!(!z3.failover_engaged);
    }

    let mut plan_no_spare = default_pava_zone_priority_plan("商业综合体");
    if let Some(zone_1) = plan_no_spare.zones.get_mut("zone_01") {
        zone_1.line_a_status = LineSupervisionStatus::OpenCircuitFault;
        zone_1.spare_amp_available = false;
    }
    let report_no_spare = arbitrate_pava_zones(&plan_no_spare)?;
    assert!(!report_no_spare.en54_supervision_compliant);
    assert_eq!(report_no_spare.failover_zones, 0);

    Ok(())
}

#[test]
fn validation_rejects_illegal_parameters() {
    let mut plan_empty = default_pava_zone_priority_plan("空分区测试");
    plan_empty.zones = BTreeMap::new();
    assert_eq!(
        validate_pava_plan(&plan_empty),
        Err(PavaZonePriorityError::InvalidZoneCount)
    );

    let mut plan_too_many_zones = default_pava_zone_priority_plan("超上限分区测试");
    plan_too_many_zones.zones.clear();
    for idx in 0..=MAX_PAVA_ZONES {
        let key = format!("z_{idx:02}");
        plan_too_many_zones.zones.insert(
            key.clone(),
            PavaZoneSpec {
                zone_id: key,
                zone_name: "测试分区".to_string(),
                line_voltage_v: 100.0,
                nominal_impedance_ohm: 16.0,
                measured_impedance_ohm: 16.0,
                line_a_status: LineSupervisionStatus::Nominal,
                line_b_status: LineSupervisionStatus::Nominal,
                spare_amp_available: true,
                muted_non_emergency: false,
            },
        );
    }
    assert_eq!(
        validate_pava_plan(&plan_too_many_zones),
        Err(PavaZonePriorityError::InvalidZoneCount)
    );

    let mut plan_too_many_sources = default_pava_zone_priority_plan("超上限音源测试");
    for idx in 0..=MAX_PAGING_SOURCES {
        let key = format!("src_{idx:02}");
        plan_too_many_sources.requests.insert(
            key.clone(),
            build_request(
                &key,
                "测试音源",
                PagingPriorityClass::LivePagingStation,
                ConflictPolicy::QueueUntilFree,
                false,
                &["zone_01"],
                false,
            ),
        );
    }
    assert_eq!(
        validate_pava_plan(&plan_too_many_sources),
        Err(PavaZonePriorityError::TooManyPagingSources)
    );

    let mut plan_bad_line = default_pava_zone_priority_plan("非法阻抗测试");
    if let Some(z1) = plan_bad_line.zones.get_mut("zone_01") {
        z1.measured_impedance_ohm = f64::NAN;
    }
    assert_eq!(
        validate_pava_plan(&plan_bad_line),
        Err(PavaZonePriorityError::InvalidLineParameter {
            zone_id: "zone_01".to_string(),
        })
    );

    let mut plan_bad_tol = default_pava_zone_priority_plan("非法容差测试");
    plan_bad_tol.impedance_tolerance_ratio = 0.01;
    assert_eq!(
        validate_pava_plan(&plan_bad_tol),
        Err(PavaZonePriorityError::InvalidImpedanceTolerance)
    );

    let mut plan_unknown_zone = default_pava_zone_priority_plan("未知分区测试");
    plan_unknown_zone.requests.insert(
        "src_bad".to_string(),
        build_request(
            "src_bad",
            "悬空请求",
            PagingPriorityClass::LivePagingStation,
            ConflictPolicy::PreemptLowerPriority,
            false,
            &["zone_99"],
            true,
        ),
    );
    assert_eq!(
        validate_pava_plan(&plan_unknown_zone),
        Err(PavaZonePriorityError::UnknownTargetZone {
            source_id: "src_bad".to_string(),
            zone_id: "zone_99".to_string(),
        })
    );

    let mut plan_bad_ver = default_pava_zone_priority_plan("版本测试");
    plan_bad_ver.schema_version = 99;
    assert_eq!(
        validate_pava_plan(&plan_bad_ver),
        Err(PavaZonePriorityError::UnsupportedSchemaVersion {
            expected: PAVA_ZONE_PRIORITY_SCHEMA_VERSION,
            actual: 99,
        })
    );
}

#[test]
fn deterministic_codec_roundtrip_tamper_and_csv() -> Result<(), PavaZonePriorityError> {
    let plan = default_pava_zone_priority_plan("中央交通枢纽");
    let encoded_a = serialize_pava_plan(&plan)?;
    let encoded_b = serialize_pava_plan(&plan)?;
    assert_eq!(encoded_a, encoded_b);

    let decoded = deserialize_pava_plan(&encoded_a)?;
    assert_eq!(decoded.checksum_fnv1a_64, compute_pava_plan_checksum(&plan));
    assert_eq!(decoded, plan);

    let tampered = encoded_a.replacen("候机大厅", "候机大斤", 1);
    assert_ne!(tampered, encoded_a);
    let tamper_err = deserialize_pava_plan(&tampered);
    assert!(matches!(
        tamper_err,
        Err(PavaZonePriorityError::ChecksumMismatch { .. })
    ));

    let csv_a = export_pava_arbitration_csv(&plan)?;
    let csv_b = export_pava_arbitration_csv(&plan)?;
    assert_eq!(csv_a, csv_b);
    let lines: Vec<&str> = csv_a.lines().collect();
    assert_eq!(lines.len(), 5);
    assert_eq!(
        lines[0],
        "zone_id,winning_source_id,winning_priority_class,ducked_bgm,override_mute_bypassed,failover_engaged,zone_healthy,queued_source_ids"
    );
    assert!(lines[1].starts_with("zone_01,src_bgm,BackgroundMusic,false,false,false,true,"));
    assert!(lines[4].starts_with("zone_04,src_bgm,BackgroundMusic,false,false,false,true,"));

    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), std::io::Error> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("pava_zone_priority_model");
    let line_comment = concat!("/", "/");
    let block_open = concat!("/", "*");
    let block_close = concat!("*", "/");
    let forbidden_tokens = [
        line_comment,
        block_open,
        block_close,
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap("),
        concat!("ex", "pect("),
        concat!("pan", "ic!"),
        concat!("to", "do!"),
        concat!("unimple", "mented!"),
    ];
    let reserved_kw = concat!("g", "en");

    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let content = fs::read_to_string(&path)?;
        for token in forbidden_tokens {
            assert!(
                !content.contains(token),
                "违禁标记出现在 {:?}: {}",
                path,
                token
            );
        }
        for word in content.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
            assert_ne!(word, reserved_kw, "保留关键字出现在 {:?}", path);
        }
    }

    let types_content = fs::read_to_string(dir.join("types.rs"))?;
    let error_prefix = "#[error(\"";
    let mut found_errors = 0usize;
    for chunk in types_content.split(error_prefix).skip(1) {
        if let Some((msg, _)) = chunk.split_once("\")]") {
            found_errors += 1;
            assert!(
                msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)),
                "错误提示缺少简体中文: {}",
                msg
            );
        }
    }
    assert_eq!(found_errors, 8);

    Ok(())
}
