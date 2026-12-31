use crate::low_alt_uav_incident_model::{
    AirspaceZonePolicy, IncidentDispositionStatus, LowAltUavIncidentModel, MAX_UAV_INCIDENTS,
    UAV_INCIDENT_EXTRA_KEY, UavAcousticIncidentRecord, UavIncidentModelError, UavThreatLevel,
    UavThreatThresholds, evaluate_uav_incident_threat, export_uav_incident_csv, fnv1a_64,
    validate_threat_thresholds,
};
use std::fs;
use std::path::Path;

fn sample_thresholds() -> UavThreatThresholds {
    UavThreatThresholds {
        min_harmonic_count: 3,
        min_comb_snr_db: 10.0,
        min_track_persistence_s: 2.0,
        alert_range_m: 300.0,
        critical_range_m: 120.0,
    }
}

fn sample_incident(incident_id: u64) -> UavAcousticIncidentRecord {
    UavAcousticIncidentRecord {
        incident_id,
        sector_label_zh: String::from("北区围界一扇区"),
        matched_profile_zh: String::from("轻型消费级四旋翼机型"),
        fundamental_bpf_hz: 200.0,
        matched_harmonics: 4,
        comb_snr_db: 14.5,
        doa_azimuth_deg: 24.5,
        estimated_range_m: 180.0,
        track_persistence_s: 3.5,
        disposition: IncidentDispositionStatus::PendingTriage,
        operator_note_zh: String::from("待光电复核"),
    }
}

#[test]
fn low_harmonic_or_snr_routine_guard() -> Result<(), UavIncidentModelError> {
    let thresholds = sample_thresholds();
    let mut low_harmonic = sample_incident(1);
    low_harmonic.matched_harmonics = 2;
    let eval_harmonic = evaluate_uav_incident_threat(
        &low_harmonic,
        AirspaceZonePolicy::CoreNoFlyZone,
        &thresholds,
    )?;
    assert_eq!(eval_harmonic.threat_level, UavThreatLevel::RoutineWatch);
    assert_eq!(eval_harmonic.response_sla_seconds, 300);

    let mut low_snr = sample_incident(2);
    low_snr.comb_snr_db = 9.9;
    let eval_snr = evaluate_uav_incident_threat(
        &low_snr,
        AirspaceZonePolicy::AirportApproachBuffer,
        &thresholds,
    )?;
    assert_eq!(eval_snr.threat_level, UavThreatLevel::RoutineWatch);
    assert_eq!(eval_snr.response_sla_seconds, 300);
    Ok(())
}

#[test]
fn four_tier_threat_and_no_fly_escalation() -> Result<(), UavIncidentModelError> {
    let thresholds = sample_thresholds();

    let mut suspicious = sample_incident(10);
    suspicious.track_persistence_s = 1.0;
    suspicious.estimated_range_m = 450.0;
    let eval_suspicious = evaluate_uav_incident_threat(
        &suspicious,
        AirspaceZonePolicy::GeneralWatchZone,
        &thresholds,
    )?;
    assert_eq!(
        eval_suspicious.threat_level,
        UavThreatLevel::SuspiciousReview
    );
    assert_eq!(eval_suspicious.response_sla_seconds, 120);

    let mut far_no_fly = sample_incident(11);
    far_no_fly.estimated_range_m = 450.0;
    far_no_fly.track_persistence_s = 3.0;
    let eval_no_fly =
        evaluate_uav_incident_threat(&far_no_fly, AirspaceZonePolicy::CoreNoFlyZone, &thresholds)?;
    assert_eq!(eval_no_fly.threat_level, UavThreatLevel::TrackedAlert);
    assert_eq!(eval_no_fly.response_sla_seconds, 45);

    let eval_general_far = evaluate_uav_incident_threat(
        &far_no_fly,
        AirspaceZonePolicy::GeneralWatchZone,
        &thresholds,
    )?;
    assert_eq!(
        eval_general_far.threat_level,
        UavThreatLevel::SuspiciousReview
    );

    let mut critical = sample_incident(12);
    critical.estimated_range_m = 100.0;
    critical.track_persistence_s = 2.0;
    let eval_critical = evaluate_uav_incident_threat(
        &critical,
        AirspaceZonePolicy::SubstationCriticalPerimeter,
        &thresholds,
    )?;
    assert_eq!(
        eval_critical.threat_level,
        UavThreatLevel::CriticalCountermeasure
    );
    assert_eq!(eval_critical.response_sla_seconds, 15);
    Ok(())
}

#[test]
fn invalid_threshold_order_rejection() {
    let mut inverted = sample_thresholds();
    inverted.alert_range_m = 100.0;
    inverted.critical_range_m = 120.0;
    assert_eq!(
        validate_threat_thresholds(&inverted),
        Err(UavIncidentModelError::InvalidThreatThreshold)
    );

    let mut equal_radius = sample_thresholds();
    equal_radius.alert_range_m = 120.0;
    equal_radius.critical_range_m = 120.0;
    assert_eq!(
        validate_threat_thresholds(&equal_radius),
        Err(UavIncidentModelError::InvalidThreatThreshold)
    );

    let mut bad_harmonic = sample_thresholds();
    bad_harmonic.min_harmonic_count = 1;
    assert_eq!(
        validate_threat_thresholds(&bad_harmonic),
        Err(UavIncidentModelError::InvalidThreatThreshold)
    );

    let mut bad_snr = sample_thresholds();
    bad_snr.min_comb_snr_db = f64::NAN;
    assert_eq!(
        validate_threat_thresholds(&bad_snr),
        Err(UavIncidentModelError::InvalidThreatThreshold)
    );
}

#[test]
fn invalid_incident_metric_rejection() {
    let thresholds = sample_thresholds();
    let mut bad_bpf = sample_incident(20);
    bad_bpf.fundamental_bpf_hz = 0.0;
    assert_eq!(
        evaluate_uav_incident_threat(&bad_bpf, AirspaceZonePolicy::CoreNoFlyZone, &thresholds),
        Err(UavIncidentModelError::InvalidIncidentMetric)
    );

    let mut bad_azimuth = sample_incident(21);
    bad_azimuth.doa_azimuth_deg = 181.0;
    assert_eq!(
        evaluate_uav_incident_threat(&bad_azimuth, AirspaceZonePolicy::CoreNoFlyZone, &thresholds),
        Err(UavIncidentModelError::InvalidIncidentMetric)
    );

    let mut bad_snr = sample_incident(22);
    bad_snr.comb_snr_db = f64::INFINITY;
    assert_eq!(
        evaluate_uav_incident_threat(&bad_snr, AirspaceZonePolicy::CoreNoFlyZone, &thresholds),
        Err(UavIncidentModelError::InvalidIncidentMetric)
    );

    let mut bad_range = sample_incident(23);
    bad_range.estimated_range_m = -1.0;
    assert_eq!(
        evaluate_uav_incident_threat(&bad_range, AirspaceZonePolicy::CoreNoFlyZone, &thresholds),
        Err(UavIncidentModelError::InvalidIncidentMetric)
    );
}

#[test]
fn csv_export_utf8_nine_column_alignment() -> Result<(), UavIncidentModelError> {
    let mut model = LowAltUavIncidentModel::default_duty_shift();
    let mut critical = sample_incident(101);
    critical.estimated_range_m = 85.0;
    critical.track_persistence_s = 4.0;
    let _ = model.record_incident(critical)?;

    let mut routine = sample_incident(102);
    routine.matched_harmonics = 2;
    let _ = model.record_incident(routine)?;

    let csv = export_uav_incident_csv(&model)?;
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines.len(), 3);
    assert_eq!(
        lines[0],
        "事件编号,防区扇区,疑似机型,基频_赫兹,匹配谐波数,梳状信噪比_分贝,方位角_度,估算距离_米,威胁等级"
    );
    for line in &lines {
        assert_eq!(line.split(',').count(), 9);
    }
    assert!(lines[1].ends_with("紧急处置"));
    assert!(lines[2].ends_with("常规监测"));
    Ok(())
}

#[test]
fn fnv1a_64_codec_roundtrip_and_tamper() -> Result<(), UavIncidentModelError> {
    assert_eq!(UAV_INCIDENT_EXTRA_KEY, "low_alt_uav_incident_model_v1");
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);

    let mut model = LowAltUavIncidentModel::default_duty_shift();
    let _ = model.record_incident(sample_incident(7))?;
    assert!(model.update_disposition(
        7,
        IncidentDispositionStatus::OpticsCrossChecked,
        String::from("光电确认目标为消费级四旋翼")
    ));
    assert!(!model.update_disposition(
        999,
        IncidentDispositionStatus::DismissedNonUav,
        String::from("不存在")
    ));
    let digest = model.recompute_checksum()?;
    assert_ne!(digest, 0);

    let json = model.to_extra_field_json()?;
    let decoded = LowAltUavIncidentModel::from_extra_field_json(&json)?;
    assert_eq!(decoded, model);

    let tampered = json.replacen("北区围界一扇区", "北区围界二扇区", 1);
    let err = LowAltUavIncidentModel::from_extra_field_json(&tampered);
    assert!(matches!(
        err,
        Err(UavIncidentModelError::ChecksumMismatch { .. })
    ));
    Ok(())
}

#[test]
fn capacity_exceeded_and_empty_shift_rejection() -> Result<(), UavIncidentModelError> {
    let mut empty_shift = LowAltUavIncidentModel::default_duty_shift();
    empty_shift.duty_shift_code = String::from("   ");
    assert_eq!(
        empty_shift.validate(),
        Err(UavIncidentModelError::EmptyDutyShiftCode)
    );

    let mut full = LowAltUavIncidentModel::default_duty_shift();
    for id in 0..MAX_UAV_INCIDENTS {
        let _ = full.record_incident(sample_incident(id as u64))?;
    }
    assert_eq!(
        full.record_incident(sample_incident(MAX_UAV_INCIDENTS as u64)),
        Err(UavIncidentModelError::IncidentCapacityExceeded)
    );
    Ok(())
}

#[test]
fn source_hygiene_guard() {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let target_dir = Path::new(manifest_dir)
        .join("src")
        .join("low_alt_uav_incident_model");
    let entries = fs::read_dir(&target_dir);
    assert!(entries.is_ok(), "无法读取目标源码目录");
    let Ok(read_dir) = entries else {
        return;
    };

    let forbidden = [
        ["/", "/"].concat(),
        ["/", "*"].concat(),
        ["*", "/"].concat(),
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["un", "wrap("].concat(),
        ["ex", "pect("].concat(),
        ["pa", "nic!"].concat(),
        ["to", "do!"].concat(),
        ["un", "implemented!"].concat(),
        ["trans", "mute"].concat(),
        ["Draw2dColor", "::", "Rgba"].concat(),
    ];
    let reserved_kw = ["g", "en"].concat();

    let mut rs_count = 0usize;
    for entry_result in read_dir {
        let Ok(entry) = entry_result else {
            continue;
        };
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        rs_count += 1;
        let Ok(content) = fs::read_to_string(&path) else {
            assert!(false, "无法读取源码文件");
            return;
        };
        for needle in &forbidden {
            assert!(
                !content.contains(needle.as_str()),
                "源码文件 {:?} 包含禁用词元",
                path
            );
        }
        for token in content.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_') {
            assert!(
                token != reserved_kw.as_str(),
                "源码文件 {:?} 使用保留字",
                path
            );
        }
    }
    assert!(rs_count >= 5, "目录内源码文件数量不足");
}
