use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::{
    ArchingRiskGrade, MAX_ARCHING_LEDGER_RECORDS, SILO_ARCHING_MODEL_EXTRA_KEY,
    SILO_ARCHING_MODEL_SCHEMA_VERSION, SiloArchingError, SiloArchingFlowSafetyModel,
    SiloArchingThresholds, SiloFlowPhase, SiloMitigationStatus, SiloWallMicroseismicRecord,
    evaluate_wall_arching_risk, export_silo_arching_csv, fnv1a_64,
};

fn standard_thresholds() -> SiloArchingThresholds {
    SiloArchingThresholds {
        stick_slip_watch_per_min: 6.0,
        stick_slip_halt_per_min: 18.0,
        asymmetry_warn_ratio: 1.25,
        asymmetry_halt_ratio: 1.55,
        moisture_cake_risk_pct: 15.5,
        b_value_drop_threshold: 0.85,
    }
}

fn make_record(
    record_id: u64,
    silo_zone_zh: &str,
    flow_phase: SiloFlowPhase,
    stick_slip_rate_per_min: f64,
    wall_pressure_asymmetry_ratio: f64,
    grain_moisture_pct: f64,
    microseismic_b_value: f64,
    peak_wall_accel_g: f64,
) -> SiloWallMicroseismicRecord {
    SiloWallMicroseismicRecord {
        record_id,
        silo_zone_zh: String::from(silo_zone_zh),
        flow_phase,
        stick_slip_rate_per_min,
        wall_pressure_asymmetry_ratio,
        grain_moisture_pct,
        microseismic_b_value,
        peak_wall_accel_g,
        status: SiloMitigationStatus::MonitoringOnly,
        keeper_note_zh: String::from("常规巡检记录"),
    }
}

#[test]
fn four_arching_risk_grades_escalation() {
    let thresholds = standard_thresholds();

    let nominal_rec = make_record(
        1,
        "一号立筒仓北侧上段",
        SiloFlowPhase::StaticStorage,
        2.5,
        1.05,
        12.4,
        1.30,
        0.04,
    );
    let nominal_res = evaluate_wall_arching_risk(&nominal_rec, &thresholds);
    assert!(matches!(
        nominal_res
            .as_ref()
            .map(|v| (v.grade, v.max_discharge_hold_min)),
        Ok((ArchingRiskGrade::FlowNominal, 720))
    ));

    let watch_by_rate = make_record(
        2,
        "一号立筒仓南侧中段",
        SiloFlowPhase::GrainLoading,
        6.0,
        1.10,
        13.0,
        1.20,
        0.09,
    );
    let watch_rate_res = evaluate_wall_arching_risk(&watch_by_rate, &thresholds);
    assert!(matches!(
        watch_rate_res
            .as_ref()
            .map(|v| (v.grade, v.max_discharge_hold_min)),
        Ok((ArchingRiskGrade::CohesionWatch, 120))
    ));

    let watch_by_cake_and_b = make_record(
        3,
        "二号立筒仓西侧锥斗",
        SiloFlowPhase::StaticStorage,
        3.0,
        1.10,
        15.5,
        0.85,
        0.08,
    );
    let watch_cake_res = evaluate_wall_arching_risk(&watch_by_cake_and_b, &thresholds);
    assert!(matches!(
        watch_cake_res
            .as_ref()
            .map(|v| (v.grade, v.max_discharge_hold_min)),
        Ok((ArchingRiskGrade::CohesionWatch, 120))
    ));

    let warning_by_asym = make_record(
        4,
        "二号立筒仓东侧锥斗",
        SiloFlowPhase::FunnelDischarge,
        10.0,
        1.25,
        14.2,
        1.05,
        0.18,
    );
    let warning_asym_res = evaluate_wall_arching_risk(&warning_by_asym, &thresholds);
    assert!(matches!(
        warning_asym_res
            .as_ref()
            .map(|v| (v.grade, v.max_discharge_hold_min)),
        Ok((ArchingRiskGrade::ArchingWarning, 30))
    ));

    let warning_by_high_rate_high_b = make_record(
        5,
        "三号立筒仓下锥口",
        SiloFlowPhase::MassFlowDischarge,
        18.0,
        1.18,
        13.8,
        1.15,
        0.24,
    );
    let warning_rate_res = evaluate_wall_arching_risk(&warning_by_high_rate_high_b, &thresholds);
    assert!(matches!(
        warning_rate_res
            .as_ref()
            .map(|v| (v.grade, v.max_discharge_hold_min)),
        Ok((ArchingRiskGrade::ArchingWarning, 30))
    ));

    let halt_rec = make_record(
        6,
        "三号立筒仓偏心卸料口",
        SiloFlowPhase::FunnelDischarge,
        22.0,
        1.62,
        16.8,
        0.72,
        0.48,
    );
    let halt_res = evaluate_wall_arching_risk(&halt_rec, &thresholds);
    assert!(matches!(
        halt_res
            .as_ref()
            .map(|v| (v.grade, v.max_discharge_hold_min)),
        Ok((ArchingRiskGrade::EmergencyHaltDischarge, 5))
    ));
}

#[test]
fn b_value_drop_and_asymmetry_halt_trigger() {
    let thresholds = standard_thresholds();

    let halt_by_asymmetry = make_record(
        10,
        "四号筒仓北壁下段",
        SiloFlowPhase::FunnelDischarge,
        4.0,
        1.55,
        13.0,
        1.40,
        0.35,
    );
    let asym_res = evaluate_wall_arching_risk(&halt_by_asymmetry, &thresholds);
    assert!(matches!(
        asym_res
            .as_ref()
            .map(|v| (v.grade, v.max_discharge_hold_min)),
        Ok((ArchingRiskGrade::EmergencyHaltDischarge, 5))
    ));

    let halt_by_stick_slip_and_b_drop = make_record(
        11,
        "四号筒仓南壁锥斗",
        SiloFlowPhase::FunnelDischarge,
        18.0,
        1.15,
        14.0,
        0.85,
        0.31,
    );
    let b_drop_res = evaluate_wall_arching_risk(&halt_by_stick_slip_and_b_drop, &thresholds);
    assert!(matches!(
        b_drop_res
            .as_ref()
            .map(|v| (v.grade, v.max_discharge_hold_min)),
        Ok((ArchingRiskGrade::EmergencyHaltDischarge, 5))
    ));

    if let Ok(verdict) = b_drop_res {
        assert!(verdict.verdict_zh.contains("停卸"));
        assert!(verdict.verdict_zh.contains("疏通"));
    }
}

#[test]
fn invalid_threshold_order_rejection() {
    let valid_rec = make_record(
        20,
        "一号筒仓中段",
        SiloFlowPhase::StaticStorage,
        2.0,
        1.05,
        12.5,
        1.20,
        0.05,
    );

    let inverted_stick_slip = SiloArchingThresholds {
        stick_slip_watch_per_min: 20.0,
        stick_slip_halt_per_min: 10.0,
        ..standard_thresholds()
    };
    assert_eq!(
        evaluate_wall_arching_risk(&valid_rec, &inverted_stick_slip),
        Err(SiloArchingError::InvalidThresholdOrder)
    );

    let equal_stick_slip = SiloArchingThresholds {
        stick_slip_watch_per_min: 12.0,
        stick_slip_halt_per_min: 12.0,
        ..standard_thresholds()
    };
    assert_eq!(
        evaluate_wall_arching_risk(&valid_rec, &equal_stick_slip),
        Err(SiloArchingError::InvalidThresholdOrder)
    );

    let inverted_asymmetry = SiloArchingThresholds {
        asymmetry_warn_ratio: 1.60,
        asymmetry_halt_ratio: 1.40,
        ..standard_thresholds()
    };
    assert_eq!(
        evaluate_wall_arching_risk(&valid_rec, &inverted_asymmetry),
        Err(SiloArchingError::InvalidThresholdOrder)
    );

    let bad_moisture_threshold = SiloArchingThresholds {
        moisture_cake_risk_pct: 31.0,
        ..standard_thresholds()
    };
    assert_eq!(
        evaluate_wall_arching_risk(&valid_rec, &bad_moisture_threshold),
        Err(SiloArchingError::InvalidThresholdOrder)
    );

    let bad_b_value_threshold = SiloArchingThresholds {
        b_value_drop_threshold: 0.1,
        ..standard_thresholds()
    };
    assert_eq!(
        evaluate_wall_arching_risk(&valid_rec, &bad_b_value_threshold),
        Err(SiloArchingError::InvalidThresholdOrder)
    );

    let nan_threshold = SiloArchingThresholds {
        asymmetry_warn_ratio: f64::NAN,
        ..standard_thresholds()
    };
    assert_eq!(
        SiloArchingFlowSafetyModel::new("DEPOT-01", nan_threshold),
        Err(SiloArchingError::InvalidThresholdOrder)
    );
}

#[test]
fn csv_export_utf8_headers_and_alignment() {
    let model_res = SiloArchingFlowSafetyModel::new("DEPOT-NORTH-01", standard_thresholds());
    assert!(model_res.is_ok());
    let Ok(mut model) = model_res else {
        return;
    };

    let rec_a = make_record(
        101,
        "一号立筒仓北侧锥斗",
        SiloFlowPhase::StaticStorage,
        2.5,
        1.05,
        12.4,
        1.30,
        0.045,
    );
    let rec_b = make_record(
        102,
        "二号立筒仓偏心卸料口",
        SiloFlowPhase::FunnelDischarge,
        21.25,
        1.625,
        16.8,
        0.72,
        0.482,
    );
    assert!(model.upsert_record(rec_a).is_ok());
    assert!(model.upsert_record(rec_b).is_ok());

    let csv_res = export_silo_arching_csv(&model);
    assert!(csv_res.is_ok());
    let Ok(csv) = csv_res else {
        return;
    };
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines.len(), 3);
    assert_eq!(
        lines[0],
        "记录编号,仓体区域,作业阶段,黏滑脉冲率,侧压不平衡比,含水率百分比,微震斜率值,峰值加速度,风险等级"
    );
    for line in &lines {
        assert_eq!(line.split(',').count(), 9);
    }
    assert_eq!(
        lines[1],
        "101,一号立筒仓北侧锥斗,静置储粮,2.50,1.050,12.4,1.30,0.045,流动畅通"
    );
    assert_eq!(
        lines[2],
        "102,二号立筒仓偏心卸料口,漏斗流卸料,21.25,1.625,16.8,0.72,0.482,停卸疏通"
    );
}

#[test]
fn fnv1a_64_codec_roundtrip_and_tamper() {
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(
        SILO_ARCHING_MODEL_EXTRA_KEY,
        "silo_arching_flow_safety_model_v1"
    );
    assert_eq!(SILO_ARCHING_MODEL_SCHEMA_VERSION, 1);

    let model_res = SiloArchingFlowSafetyModel::new("DEPOT-EAST-09", standard_thresholds());
    assert!(model_res.is_ok());
    let Ok(mut model) = model_res else {
        return;
    };
    let rec = make_record(
        201,
        "五号立筒仓东壁锥斗",
        SiloFlowPhase::MassFlowDischarge,
        9.2,
        1.30,
        14.6,
        1.02,
        0.19,
    );
    assert!(model.upsert_record(rec).is_ok());
    assert_eq!(model.verify_checksum(), Ok(()));

    let json_res = model.to_json_string();
    assert!(json_res.is_ok());
    let Ok(json) = json_res else {
        return;
    };
    let decoded = SiloArchingFlowSafetyModel::from_json_str(&json);
    assert_eq!(decoded, Ok(model.clone()));

    let mut extra_fields = BTreeMap::new();
    assert_eq!(
        SiloArchingFlowSafetyModel::load_from_extra_fields(&extra_fields),
        Ok(None)
    );
    assert_eq!(model.save_to_extra_fields(&mut extra_fields), Ok(()));
    assert!(extra_fields.contains_key(SILO_ARCHING_MODEL_EXTRA_KEY));
    assert_eq!(
        SiloArchingFlowSafetyModel::load_from_extra_fields(&extra_fields),
        Ok(Some(model.clone()))
    );

    let tampered_json = json.replacen("DEPOT-EAST-09", "DEPOT-EAST-08", 1);
    let tampered_res = SiloArchingFlowSafetyModel::from_json_str(&tampered_json);
    assert!(matches!(
        tampered_res,
        Err(SiloArchingError::ChecksumMismatch { .. })
    ));

    let mut tampered_model = model.clone();
    tampered_model.checksum_fnv1a_64 ^= 1;
    let verify_err = tampered_model.verify_checksum();
    assert!(matches!(
        verify_err,
        Err(SiloArchingError::ChecksumMismatch { expected, actual })
            if expected == (model.checksum_fnv1a_64 ^ 1) && actual == model.checksum_fnv1a_64
    ));
}

#[test]
fn record_capacity_and_keeper_mitigation_flow() {
    let model_res = SiloArchingFlowSafetyModel::new("DEPOT-CAP-01", standard_thresholds());
    assert!(model_res.is_ok());
    let Ok(mut model) = model_res else {
        return;
    };

    for idx in 1..=(MAX_ARCHING_LEDGER_RECORDS as u64) {
        let rec = make_record(
            idx,
            "标准监测区",
            SiloFlowPhase::StaticStorage,
            1.5,
            1.02,
            12.0,
            1.25,
            0.03,
        );
        assert!(model.upsert_record(rec).is_ok());
    }
    assert_eq!(model.records.len(), MAX_ARCHING_LEDGER_RECORDS);

    let overflow_rec = make_record(
        (MAX_ARCHING_LEDGER_RECORDS as u64) + 1,
        "超限监测区",
        SiloFlowPhase::StaticStorage,
        1.5,
        1.02,
        12.0,
        1.25,
        0.03,
    );
    assert_eq!(
        model.upsert_record(overflow_rec),
        Err(SiloArchingError::RecordCapacityExceeded)
    );

    let updated_existing = make_record(
        1,
        "一号锥斗复测",
        SiloFlowPhase::FunnelDischarge,
        19.5,
        1.30,
        15.0,
        0.70,
        0.41,
    );
    let verdict_res = model.upsert_record(updated_existing);
    assert!(matches!(
        verdict_res.map(|v| v.grade),
        Ok(ArchingRiskGrade::EmergencyHaltDischarge)
    ));
    assert_eq!(
        model.highest_risk_grade(),
        Ok(ArchingRiskGrade::EmergencyHaltDischarge)
    );

    let before_sum = model.checksum_fnv1a_64;
    let sign_off = model.update_mitigation_status(
        1,
        SiloMitigationStatus::DischargePaused,
        "保管员已确认暂停卸料并安排疏通",
    );
    assert_eq!(sign_off, Ok(true));
    assert_ne!(model.checksum_fnv1a_64, before_sum);
    assert_eq!(model.verify_checksum(), Ok(()));
    assert_eq!(
        model.update_mitigation_status(9999, SiloMitigationStatus::ArchClearedVerified, "无此记录"),
        Ok(false)
    );
}

#[test]
fn invalid_metrics_and_chinese_error_display() {
    assert_eq!(
        SiloArchingFlowSafetyModel::new("   ", standard_thresholds()),
        Err(SiloArchingError::EmptyDepotCode)
    );

    let thresholds = standard_thresholds();
    let bad_records = [
        make_record(
            1,
            "区1",
            SiloFlowPhase::StaticStorage,
            -0.1,
            1.0,
            12.0,
            1.0,
            0.1,
        ),
        make_record(
            2,
            "区2",
            SiloFlowPhase::StaticStorage,
            1.0,
            f64::INFINITY,
            12.0,
            1.0,
            0.1,
        ),
        make_record(
            3,
            "区3",
            SiloFlowPhase::StaticStorage,
            1.0,
            1.0,
            36.0,
            1.0,
            0.1,
        ),
        make_record(
            4,
            "区4",
            SiloFlowPhase::StaticStorage,
            1.0,
            1.0,
            12.0,
            0.0,
            0.1,
        ),
        make_record(
            5,
            "区5",
            SiloFlowPhase::StaticStorage,
            1.0,
            1.0,
            12.0,
            1.0,
            -0.01,
        ),
    ];
    for rec in &bad_records {
        assert_eq!(
            evaluate_wall_arching_risk(rec, &thresholds),
            Err(SiloArchingError::InvalidMicroseismicMetric)
        );
    }

    let errors = [
        SiloArchingError::EmptyDepotCode,
        SiloArchingError::InvalidThresholdOrder,
        SiloArchingError::InvalidMicroseismicMetric,
        SiloArchingError::RecordCapacityExceeded,
        SiloArchingError::ChecksumMismatch {
            expected: 0x11,
            actual: 0x22,
        },
        SiloArchingError::CodecFailed(String::from("格式错误")),
    ];
    for err in &errors {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(
            text.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("silo_arching_flow_safety_model");
    let raw_forbidden_substrings = [
        ["/", "/"].concat(),
        ["/", "*"].concat(),
        ["*", "/"].concat(),
        ["un", "wrap"].concat(),
        ["pan", "ic!"].concat(),
        ["to", "do!"].concat(),
        ["unimple", "mented!"].concat(),
    ];
    let forbidden_words = [
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["trans", "mute"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["ex", "pect"].concat(),
        ["g", "en"].concat(),
    ];

    let entries = fs::read_dir(&dir);
    assert!(entries.is_ok());
    let mut checked_files = 0usize;
    if let Ok(iter) = entries {
        for item in iter.flatten() {
            let path = item.path();
            if path.extension().and_then(|s| s.to_str()) != Some("rs") {
                continue;
            }
            let content = fs::read_to_string(&path);
            assert!(content.is_ok());
            if let Ok(text) = content {
                for token in &raw_forbidden_substrings {
                    assert!(
                        !text.contains(token.as_str()),
                        "文件 {:?} 命中禁用标记",
                        path.file_name()
                    );
                }
                for word in text.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_') {
                    for forbidden in &forbidden_words {
                        assert_ne!(
                            word,
                            forbidden.as_str(),
                            "文件 {:?} 命中禁用标识",
                            path.file_name()
                        );
                    }
                }
                checked_files += 1;
            }
        }
    }
    assert_eq!(checked_files, 5);
}
