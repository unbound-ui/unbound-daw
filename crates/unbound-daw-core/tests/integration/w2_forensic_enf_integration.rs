use std::collections::BTreeMap;

use unbound_daw_core::NonEmptyString;
use unbound_daw_core::forensic_custody_case_model::{
    CustodyActionKind, EnhancementRecipeSnapshot, FORENSIC_CUSTODY_SCHEMA_KEY,
    FORENSIC_CUSTODY_SCHEMA_VERSION, ForensicCustodyError, ForensicVerificationStatus,
    append_custody_event, audit_custody_chain, compute_custody_plan_checksum,
    default_forensic_custody_case_plan, deserialize_custody_plan, export_custody_court_csv,
    serialize_custody_plan,
};
use unbound_daw_core::forensic_enf_auth_model::{
    EnfSamplePoint, FORENSIC_ENF_SCHEMA_KEY, FORENSIC_ENF_SCHEMA_VERSION, ForensicAuthVerdict,
    ForensicEnfAuthPlan, PowerGridNominalStandard, TamperAnomalyKind,
    analyze_forensic_enf_authenticity, compute_enf_plan_checksum, default_enf_detection_thresholds,
    deserialize_enf_auth_plan, export_enf_auth_report_csv, match_enf_against_grid_reference,
    nominal_frequency_hz, serialize_enf_auth_plan,
};
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

fn build_grid_reference(count: usize, base_hz: f64) -> Vec<f64> {
    let mut series = Vec::with_capacity(count);
    for idx in 0..count {
        let t = idx as f64;
        let drift =
            (t * 0.037).sin() * 0.025 + (t * 0.091).cos() * 0.015 + (t * 0.011).sin() * 0.01;
        series.push(base_hz + drift);
    }
    series
}

fn build_enf_samples(reference_hz: &[f64], offset: usize, len: usize) -> Vec<EnfSamplePoint> {
    let mut points = Vec::with_capacity(len);
    for idx in 0..len {
        let freq_hz = reference_hz[offset + idx];
        points.push(EnfSamplePoint {
            frame_index: idx as u32,
            time_sec: idx as f64 * 1.0,
            freq_hz,
            phase_rad: (idx as f64 * 0.05).sin() * 0.08,
            snr_db: 22.0,
            noise_floor_dbfs: -68.0,
            dc_offset_linear: 0.0005,
        });
    }
    points
}

#[test]
fn custody_case_and_enf_auth_end_to_end_roundtrip_and_tamper_detection() {
    let mut custody =
        default_forensic_custody_case_plan("CASE-2026-1461", "司法声像鉴定中心", "主检鉴定人甲");
    let exhibit_id = "EX-001";
    let original_hash = custody
        .exhibits
        .get(exhibit_id)
        .map(|rec| rec.original_payload_fnv1a_64)
        .unwrap_or(0);

    let recipe = EnhancementRecipeSnapshot {
        nominal_grid_hz: 50,
        notch_harmonics: 4,
        notch_depth_db: -36.0,
        bandpass_low_hz: 300.0,
        bandpass_high_hz: 3400.0,
        presence_boost_db: 3.0,
    };

    assert!(
        append_custody_event(
            &mut custody,
            exhibit_id,
            1_700_000_010,
            "OP-001",
            CustodyActionKind::ExhibitIngested,
            "完成原始检材只读登记",
            original_hash,
            None,
        )
        .is_ok()
    );
    assert!(
        append_custody_event(
            &mut custody,
            exhibit_id,
            1_700_000_020,
            "OP-001",
            CustodyActionKind::WorkingCopyDerived,
            "派生只读工作副本用于鉴真",
            original_hash,
            None,
        )
        .is_ok()
    );
    assert!(
        append_custody_event(
            &mut custody,
            exhibit_id,
            1_700_000_030,
            "OP-002",
            CustodyActionKind::FilterRecipeApplied,
            "应用四阶工频陷波与语音清晰度聚焦",
            original_hash,
            Some(recipe),
        )
        .is_ok()
    );
    assert!(
        append_custody_event(
            &mut custody,
            exhibit_id,
            1_700_000_040,
            "OP-002",
            CustodyActionKind::HashVerified,
            "复核原始检材摘要一致",
            original_hash,
            None,
        )
        .is_ok()
    );

    let audit_res = audit_custody_chain(&custody);
    assert!(audit_res.is_ok());
    if let Ok(report) = audit_res {
        assert!(report.chain_intact);
        assert!(report.all_originals_read_only);
        assert_eq!(report.total_exhibits, 1);
        assert_eq!(report.total_events, 4);
        assert_eq!(report.status, ForensicVerificationStatus::VerifiedIntact);
    }

    let custody_json_res = serialize_custody_plan(&custody);
    assert!(custody_json_res.is_ok());
    let custody_json = custody_json_res.unwrap_or_default();
    let custody_rt = deserialize_custody_plan(&custody_json);
    assert!(custody_rt.is_ok());
    if let Ok(decoded) = custody_rt {
        assert_eq!(
            decoded.checksum_fnv1a_64,
            compute_custody_plan_checksum(&decoded)
        );
        assert_eq!(decoded.schema_version, FORENSIC_CUSTODY_SCHEMA_VERSION);
    }
    assert!(export_custody_court_csv(&custody).is_ok());

    let ref_grid = build_grid_reference(
        600,
        nominal_frequency_hz(PowerGridNominalStandard::Grid50Hz),
    );
    let extracted_points = build_enf_samples(&ref_grid, 180, 60);
    let extracted_hz: Vec<f64> = extracted_points.iter().map(|pt| pt.freq_hz).collect();
    let thresholds = default_enf_detection_thresholds();

    let match_res = match_enf_against_grid_reference(
        &extracted_hz,
        &ref_grid,
        1_700_000_000,
        1.0,
        thresholds.min_ncc_match,
    );
    assert!(match_res.is_ok());
    if let Ok(matched) = match_res {
        assert_eq!(matched.matched_offset_frames, 180);
        assert!(matched.normalized_cross_corr >= 0.95);
        assert!(matched.mean_abs_error_mhz <= 2.0);
        assert!(matched.correlation_confident);
    }

    let mut enf_plan = ForensicEnfAuthPlan {
        schema_version: FORENSIC_ENF_SCHEMA_VERSION,
        exhibit_id: exhibit_id.to_string(),
        region_grid_label: "华东电网基准库".to_string(),
        nominal_standard: PowerGridNominalStandard::Grid50Hz,
        frame_hop_sec: 1.0,
        ref_start_epoch_s: 1_700_000_000,
        reference_grid_hz: ref_grid,
        extracted_enf: extracted_points,
        thresholds,
        checksum_fnv1a_64: 0,
    };
    enf_plan.checksum_fnv1a_64 = compute_enf_plan_checksum(&enf_plan);

    let auth_res = analyze_forensic_enf_authenticity(&enf_plan);
    assert!(auth_res.is_ok());
    if let Ok(report) = auth_res {
        assert_eq!(report.verdict, ForensicAuthVerdict::AuthenticGridMatched);
        assert!(report.anomalies.is_empty());
    }

    let enf_json_res = serialize_enf_auth_plan(&enf_plan);
    assert!(enf_json_res.is_ok());
    let enf_json = enf_json_res.unwrap_or_default();
    let enf_rt = deserialize_enf_auth_plan(&enf_json);
    assert!(enf_rt.is_ok());
    assert!(export_enf_auth_report_csv(&enf_plan).is_ok());

    let project_name = match NonEmptyString::new("ForensicWave2".to_string()) {
        Ok(name) => name,
        Err(_) => return,
    };
    let bpm = match BpmMilli::new(120_000) {
        Ok(val) => val,
        Err(_) => return,
    };
    let sig = match TimeSignature::new(4, BeatUnit::Quarter) {
        Ok(val) => val,
        Err(_) => return,
    };
    let mut project = Project::new(project_name, Timebase::new(bpm, sig));
    project.extra_fields.insert(
        FORENSIC_CUSTODY_SCHEMA_KEY.to_string(),
        serde_json::Value::String(custody_json.clone()),
    );
    project.extra_fields.insert(
        FORENSIC_ENF_SCHEMA_KEY.to_string(),
        serde_json::Value::String(enf_json.clone()),
    );
    assert!(
        project
            .extra_fields
            .contains_key(FORENSIC_CUSTODY_SCHEMA_KEY)
    );
    assert!(project.extra_fields.contains_key(FORENSIC_ENF_SCHEMA_KEY));

    if let Some(ev) = enf_plan.extracted_enf.get_mut(25) {
        ev.freq_hz += 0.25;
        ev.phase_rad += 1.6;
        ev.noise_floor_dbfs += 18.0;
        ev.dc_offset_linear += 0.12;
    }
    enf_plan.checksum_fnv1a_64 = compute_enf_plan_checksum(&enf_plan);
    let tamper_report = analyze_forensic_enf_authenticity(&enf_plan);
    assert!(tamper_report.is_ok());
    if let Ok(report) = tamper_report {
        assert_eq!(report.verdict, ForensicAuthVerdict::SuspectedTampering);
        let counts: &BTreeMap<TamperAnomalyKind, usize> = &report.anomaly_counts;
        assert!(counts.contains_key(&TamperAnomalyKind::EnfFrequencyStep));
        assert!(counts.contains_key(&TamperAnomalyKind::EnfPhaseDiscontinuity));
        assert!(counts.contains_key(&TamperAnomalyKind::NoiseFloorJump));
        assert!(counts.contains_key(&TamperAnomalyKind::DcOffsetShift));
    }

    if let Some(ev) = custody.ledger.get_mut(1) {
        ev.summary_zh = "篡改后的事件摘要".to_string();
    }
    assert!(matches!(
        audit_custody_chain(&custody),
        Err(ForensicCustodyError::ChainLinkBroken { seq_index: 1 })
    ));
}
