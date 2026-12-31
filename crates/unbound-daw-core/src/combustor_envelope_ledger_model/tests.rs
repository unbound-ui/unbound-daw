use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::combustor_envelope_ledger_model::{
    COMBUSTOR_ENVELOPE_EXTRA_KEY, COMBUSTOR_ENVELOPE_SCHEMA_VERSION, CombustorEnvelopeError,
    CombustorEnvelopeLedgerModel, CombustorEnvelopeThresholds, CombustorOperatingPointRecord,
    EnvelopeProtectionGrade, FuelStagingActionStatus, MAX_ENVELOPE_LEDGER_RECORDS,
    ProtectionStandardProfile, evaluate_operating_point, export_combustor_envelope_csv,
    validate_envelope_thresholds,
};

fn sample_thresholds() -> CombustorEnvelopeThresholds {
    CombustorEnvelopeThresholds {
        rumble_warn_kpa_rms: 2.5,
        humming_warn_kpa_rms: 4.5,
        screech_warn_kpa_rms: 1.8,
        runback_pressure_kpa_rms: 7.5,
        trip_pressure_kpa_rms: 12.0,
        rayleigh_precursor_limit: 0.35,
        lean_blowout_equiv_floor: 0.52,
    }
}

fn sample_record(
    record_id: u64,
    condition_zh: &str,
    dominant_freq_hz: f64,
    dynamic_pressure_kpa_rms: f64,
    equivalence_ratio: f64,
    normalized_rayleigh_index: f64,
    lco_growth_rate_per_s: f64,
) -> CombustorOperatingPointRecord {
    CombustorOperatingPointRecord {
        record_id,
        operating_condition_zh: String::from(condition_zh),
        load_pct: 85.0,
        equivalence_ratio,
        pilot_fuel_split_pct: 12.5,
        dominant_freq_hz,
        dynamic_pressure_kpa_rms,
        normalized_rayleigh_index,
        lco_growth_rate_per_s,
        action_status: FuelStagingActionStatus::MonitoringOnly,
        operator_note_zh: String::from("巡检自动采集"),
    }
}

fn sample_ledger() -> CombustorEnvelopeLedgerModel {
    let mut records = BTreeMap::new();
    records.insert(1, sample_record(1, "稳态基荷", 180.0, 2.0, 0.65, 0.12, 0.1));
    records.insert(
        2,
        sample_record(2, "中频嗡鸣前兆", 240.0, 5.2, 0.60, 0.28, 0.4),
    );
    records.insert(
        3,
        sample_record(3, "贫燃熄火边缘", 150.0, 3.0, 0.48, 0.42, 0.9),
    );
    records.insert(
        4,
        sample_record(4, "高幅极限环", 310.0, 12.8, 0.58, 0.76, 2.2),
    );
    CombustorEnvelopeLedgerModel {
        schema_version: COMBUSTOR_ENVELOPE_SCHEMA_VERSION,
        campaign_code: String::from("GT-2026-Q4-01"),
        standard: ProtectionStandardProfile::Iso3977HeavyDutyTurbine,
        thresholds: sample_thresholds(),
        records,
        checksum_fnv1a_64: 0,
    }
}

#[test]
fn three_band_warn_threshold_dispatch() -> Result<(), CombustorEnvelopeError> {
    let thresholds = sample_thresholds();

    let rumble_safe = sample_record(10, "低频安全", 45.0, 2.4, 0.65, 0.10, 0.0);
    let rumble_watch = sample_record(11, "低频轰鸣", 45.0, 2.6, 0.65, 0.10, 0.0);
    assert_eq!(
        evaluate_operating_point(&rumble_safe, &thresholds)?.grade,
        EnvelopeProtectionGrade::NominalSafeEnvelope
    );
    assert_eq!(
        evaluate_operating_point(&rumble_watch, &thresholds)?.grade,
        EnvelopeProtectionGrade::PrecursorWatch
    );

    let humming_safe = sample_record(20, "中频安全", 220.0, 4.4, 0.65, 0.10, 0.0);
    let humming_watch = sample_record(21, "中频嗡鸣", 220.0, 4.6, 0.65, 0.10, 0.0);
    assert_eq!(
        evaluate_operating_point(&humming_safe, &thresholds)?.grade,
        EnvelopeProtectionGrade::NominalSafeEnvelope
    );
    assert_eq!(
        evaluate_operating_point(&humming_watch, &thresholds)?.grade,
        EnvelopeProtectionGrade::PrecursorWatch
    );

    let screech_safe = sample_record(30, "高频安全", 1_200.0, 1.7, 0.65, 0.10, 0.0);
    let screech_watch = sample_record(31, "高频尖啸", 1_200.0, 1.9, 0.65, 0.10, 0.0);
    assert_eq!(
        evaluate_operating_point(&screech_safe, &thresholds)?.grade,
        EnvelopeProtectionGrade::NominalSafeEnvelope
    );
    assert_eq!(
        evaluate_operating_point(&screech_watch, &thresholds)?.grade,
        EnvelopeProtectionGrade::PrecursorWatch
    );
    Ok(())
}

#[test]
fn lean_blowout_and_rayleigh_runback_escalation() -> Result<(), CombustorEnvelopeError> {
    let thresholds = sample_thresholds();
    let lean_rayleigh = sample_record(40, "贫燃耦合", 200.0, 2.2, 0.50, 0.40, 0.5);
    let verdict = evaluate_operating_point(&lean_rayleigh, &thresholds)?;
    assert_eq!(verdict.grade, EnvelopeProtectionGrade::LoadRunbackTuning);
    assert_eq!(verdict.max_hold_seconds, 30);
    assert!((verdict.recommended_pilot_delta_pct - 3.0).abs() <= f64::EPSILON);

    let pressure_runback = sample_record(41, "压力超包线", 200.0, 8.2, 0.65, 0.20, 0.2);
    let verdict_p = evaluate_operating_point(&pressure_runback, &thresholds)?;
    assert_eq!(verdict_p.grade, EnvelopeProtectionGrade::LoadRunbackTuning);

    let lean_only = sample_record(42, "单纯贫燃", 200.0, 2.0, 0.50, 0.10, 0.0);
    assert_eq!(
        evaluate_operating_point(&lean_only, &thresholds)?.grade,
        EnvelopeProtectionGrade::NominalSafeEnvelope
    );
    Ok(())
}

#[test]
fn emergency_trip_and_invalid_threshold_order() -> Result<(), CombustorEnvelopeError> {
    let thresholds = sample_thresholds();
    let trip_pressure = sample_record(50, "高幅跳机", 300.0, 12.1, 0.60, 0.10, 0.2);
    let verdict_p = evaluate_operating_point(&trip_pressure, &thresholds)?;
    assert_eq!(
        verdict_p.grade,
        EnvelopeProtectionGrade::EmergencyTripProtection
    );
    assert_eq!(verdict_p.max_hold_seconds, 3);

    let trip_growth = sample_record(51, "增长率跳机", 300.0, 8.0, 0.60, 0.50, 1.8);
    let verdict_g = evaluate_operating_point(&trip_growth, &thresholds)?;
    assert_eq!(
        verdict_g.grade,
        EnvelopeProtectionGrade::EmergencyTripProtection
    );
    assert_eq!(verdict_g.max_hold_seconds, 3);

    let mut inverted = thresholds;
    inverted.runback_pressure_kpa_rms = inverted.humming_warn_kpa_rms;
    assert_eq!(
        validate_envelope_thresholds(&inverted),
        Err(CombustorEnvelopeError::InvalidThresholdOrder)
    );

    let mut inverted_trip = thresholds;
    inverted_trip.trip_pressure_kpa_rms = inverted_trip.runback_pressure_kpa_rms - 0.5;
    assert_eq!(
        validate_envelope_thresholds(&inverted_trip),
        Err(CombustorEnvelopeError::InvalidThresholdOrder)
    );

    let mut bad_metric = sample_record(52, "非法指标", 200.0, 2.0, 0.60, 1.5, 0.0);
    assert_eq!(
        evaluate_operating_point(&bad_metric, &thresholds),
        Err(CombustorEnvelopeError::InvalidOperatingPointMetric)
    );
    bad_metric.normalized_rayleigh_index = 0.2;
    bad_metric.dominant_freq_hz = 0.0;
    assert_eq!(
        evaluate_operating_point(&bad_metric, &thresholds),
        Err(CombustorEnvelopeError::InvalidOperatingPointMetric)
    );
    Ok(())
}

#[test]
fn csv_export_utf8_headers_and_column_alignment() -> Result<(), CombustorEnvelopeError> {
    let model = sample_ledger();
    let csv = export_combustor_envelope_csv(&model)?;
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines.len(), model.records.len() + 1);
    let expected_header =
        "记录编号,运行工况,负荷百分比,当量比,值班燃料比,主频_赫兹,脉动压力_千帕,瑞利指数,保护等级";
    assert_eq!(lines[0], expected_header);
    assert_eq!(lines[0].split(',').count(), 9);
    for line in &lines[1..] {
        assert_eq!(line.split(',').count(), 9);
    }
    assert!(lines[1].ends_with(",稳态安全"));
    assert!(lines[2].ends_with(",前兆关注"));
    assert!(lines[3].ends_with(",减负荷调优"));
    assert!(lines[4].ends_with(",紧急跳机"));
    Ok(())
}

#[test]
fn fnv1a_64_codec_roundtrip_and_tamper() -> Result<(), CombustorEnvelopeError> {
    assert_eq!(
        COMBUSTOR_ENVELOPE_EXTRA_KEY,
        "combustor_envelope_ledger_model_v1"
    );
    let mut model = sample_ledger();
    let digest = model.recompute_checksum()?;
    assert_ne!(digest, 0);
    let json = model.to_extra_field_json()?;
    let decoded = CombustorEnvelopeLedgerModel::from_extra_field_json(&json)?;
    assert_eq!(decoded, model);

    let tampered = json.replacen("GT-2026-Q4-01", "GT-2026-Q4-02", 1);
    let err = CombustorEnvelopeLedgerModel::from_extra_field_json(&tampered);
    assert!(matches!(
        err,
        Err(CombustorEnvelopeError::ChecksumMismatch { .. })
    ));

    let mut empty_code = model.clone();
    empty_code.campaign_code = String::from("   ");
    assert_eq!(
        empty_code.validate(),
        Err(CombustorEnvelopeError::EmptyCampaignCode)
    );

    let mut overflow = model.clone();
    for id in 100..=(100 + MAX_ENVELOPE_LEDGER_RECORDS as u64) {
        overflow.records.insert(
            id,
            sample_record(id, "批量工况", 200.0, 1.5, 0.65, 0.1, 0.0),
        );
    }
    assert_eq!(
        overflow.validate(),
        Err(CombustorEnvelopeError::RecordCapacityExceeded)
    );
    Ok(())
}

fn contains_ident(source: &str, keyword: &str) -> bool {
    let bytes = source.as_bytes();
    let kw = keyword.as_bytes();
    if kw.is_empty() || bytes.len() < kw.len() {
        return false;
    }
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut idx = 0;
    while idx + kw.len() <= bytes.len() {
        if &bytes[idx..idx + kw.len()] == kw {
            let left_ok = idx == 0 || !is_word(bytes[idx - 1]);
            let right_ok = idx + kw.len() == bytes.len() || !is_word(bytes[idx + kw.len()]);
            if left_ok && right_ok {
                return true;
            }
        }
        idx += 1;
    }
    false
}

#[test]
fn source_hygiene_guard() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("combustor_envelope_ledger_model");
    let slash_slash = ["/", "/"].concat();
    let block_open = ["/", "*"].concat();
    let block_close = ["*", "/"].concat();
    let forbidden_substrings = [
        slash_slash,
        block_open,
        block_close,
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["Draw2dColor::", "Rgba"].concat(),
        [".un", "wrap("].concat(),
        [".ex", "pect("].concat(),
        ["pan", "ic!("].concat(),
        ["to", "do!("].concat(),
        ["unimpl", "emented!("].concat(),
        ["trans", "mute"].concat(),
    ];
    let forbidden_idents = [
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["g", "en"].concat(),
    ];

    let mut file_count = 0usize;
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        file_count += 1;
        let content = fs::read_to_string(&path)?;
        let name = path.display().to_string();
        for pat in &forbidden_substrings {
            assert!(
                !content.contains(pat.as_str()),
                "发现禁用模式 {pat} 于文件 {name}"
            );
        }
        for kw in &forbidden_idents {
            assert!(
                !contains_ident(&content, kw.as_str()),
                "发现禁用标识符 {kw} 于文件 {name}"
            );
        }
    }
    assert!(file_count >= 5);
    Ok(())
}
