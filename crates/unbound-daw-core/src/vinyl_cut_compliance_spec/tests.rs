use super::{
    ComplianceSeverity, CutComplianceThresholds, RiaaCurveConstants, TrackCutTelemetry,
    VinylHazardKind, evaluate_vinyl_cut_compliance, format_work_order_checklist_zh,
};

fn healthy_track(track_id: &str, side_label: &str, duration_sec: f64) -> TrackCutTelemetry {
    TrackCutTelemetry {
        track_id: track_id.to_string(),
        side_label: side_label.to_string(),
        duration_sec,
        peak_hf_acceleration_norm: 0.55,
        estimated_tracing_distortion_pct: 1.4,
        sub_bass_correlation: 0.72,
        vertical_excursion_db: -6.5,
        inner_linear_velocity_mm_s: 260.0,
    }
}

#[test]
fn riaa_reference_frequency_unity_gain() {
    let curve = RiaaCurveConstants::STANDARD;
    assert!(curve.pre_emphasis_gain_db(1000.0).abs() <= 0.05);
    assert!(curve.de_emphasis_gain_db(1000.0).abs() <= 0.05);
}

#[test]
fn riaa_pre_de_complementarity_full_band() {
    let curve = RiaaCurveConstants::STANDARD;
    let freqs = [
        20.0, 31.5, 50.0, 100.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 12000.0, 16000.0,
        20000.0,
    ];
    for freq in freqs {
        let sum = curve.pre_emphasis_gain_db(freq) + curve.de_emphasis_gain_db(freq);
        assert!(sum.abs() <= 0.01);
    }
}

#[test]
fn riaa_standard_endpoint_polarity() {
    let curve = RiaaCurveConstants::STANDARD;
    assert!(curve.pre_emphasis_gain_db(20.0) < -18.0);
    assert!(curve.de_emphasis_gain_db(20.0) > 18.0);
    assert!(curve.pre_emphasis_gain_db(20000.0) > 18.0);
    assert!(curve.de_emphasis_gain_db(20000.0) < -18.0);
}

#[test]
fn riaa_invalid_frequency_returns_zero() {
    let curve = RiaaCurveConstants::STANDARD;
    assert_eq!(curve.pre_emphasis_gain_db(0.0), 0.0);
    assert_eq!(curve.de_emphasis_gain_db(-100.0), 0.0);
    assert_eq!(curve.pre_emphasis_gain_db(f64::NAN), 0.0);
    assert_eq!(curve.de_emphasis_gain_db(f64::INFINITY), 0.0);
}

#[test]
fn passing_program_is_ready_for_lacquer_cut() {
    let telemetry = [
        healthy_track("A1", "Side A", 240.0),
        healthy_track("A2", "Side A", 260.0),
        healthy_track("B1", "Side B", 250.0),
        healthy_track("B2", "Side B", 270.0),
    ];
    let report = evaluate_vinyl_cut_compliance(&telemetry, &CutComplianceThresholds::default());
    assert_eq!(report.overall_severity, ComplianceSeverity::Pass);
    assert!(report.ready_for_lacquer_cut);
    assert!(report.findings.is_empty());
    assert_eq!(report.checklist_items.len(), 6);
    assert!(
        report
            .checklist_items
            .iter()
            .all(|item| item.status == ComplianceSeverity::Pass)
    );
}

#[test]
fn sibilance_acceleration_triggers_warning_and_critical() {
    let mut warn = healthy_track("A1", "Side A", 200.0);
    warn.peak_hf_acceleration_norm = 0.92;
    let warn_report = evaluate_vinyl_cut_compliance(&[warn], &CutComplianceThresholds::default());
    assert!(warn_report.ready_for_lacquer_cut);
    assert!(warn_report.findings.iter().any(|f| {
        f.hazard == VinylHazardKind::SibilanceAcceleration
            && f.severity == ComplianceSeverity::Warning
            && f.remediation_zh.contains("去嘶")
    }));

    let mut crit = healthy_track("A2", "Side A", 200.0);
    crit.peak_hf_acceleration_norm = 1.08;
    let crit_report = evaluate_vinyl_cut_compliance(&[crit], &CutComplianceThresholds::default());
    assert!(!crit_report.ready_for_lacquer_cut);
    assert!(crit_report.findings.iter().any(|f| {
        f.hazard == VinylHazardKind::SibilanceAcceleration
            && f.severity == ComplianceSeverity::Critical
    }));
}

#[test]
fn curvature_tracing_distortion_triggers_finding() {
    let mut track = healthy_track("B3", "Side B", 210.0);
    track.estimated_tracing_distortion_pct = 4.9;
    let report = evaluate_vinyl_cut_compliance(&[track], &CutComplianceThresholds::default());
    assert!(report.findings.iter().any(|f| {
        f.hazard == VinylHazardKind::CurvatureTracingDistortion
            && f.severity == ComplianceSeverity::Critical
            && f.remediation_zh.contains("曲率追踪失真")
    }));
}

#[test]
fn out_of_phase_low_end_triggers_critical() {
    let mut track = healthy_track("A3", "Side A", 220.0);
    track.sub_bass_correlation = -0.35;
    let report = evaluate_vinyl_cut_compliance(&[track], &CutComplianceThresholds::default());
    assert!(!report.ready_for_lacquer_cut);
    assert!(report.findings.iter().any(|f| {
        f.hazard == VinylHazardKind::OutOfPhaseLowEnd
            && f.severity == ComplianceSeverity::Critical
            && f.remediation_zh.contains("椭圆 EQ")
    }));
}

#[test]
fn vertical_excursion_overload_triggers_finding() {
    let mut track = healthy_track("A4", "Side A", 180.0);
    track.vertical_excursion_db = 0.8;
    let report = evaluate_vinyl_cut_compliance(&[track], &CutComplianceThresholds::default());
    assert!(!report.ready_for_lacquer_cut);
    assert!(report.findings.iter().any(|f| {
        f.hazard == VinylHazardKind::VerticalExcursionOverload
            && f.severity == ComplianceSeverity::Critical
    }));
}

#[test]
fn missing_de_ess_margin_triggers_on_low_inner_velocity() {
    let mut track = healthy_track("B4", "Side B", 240.0);
    track.inner_linear_velocity_mm_s = 195.0;
    track.peak_hf_acceleration_norm = 0.72;
    let report = evaluate_vinyl_cut_compliance(&[track], &CutComplianceThresholds::default());
    assert!(report.findings.iter().any(|f| {
        f.hazard == VinylHazardKind::MissingDeEssMargin
            && f.severity == ComplianceSeverity::Warning
            && f.remediation_zh.contains("去嘶余量")
    }));
}

#[test]
fn side_duration_imbalance_triggers_finding() {
    let telemetry = [
        healthy_track("A1", "Side A", 900.0),
        healthy_track("B1", "Side B", 600.0),
    ];
    let report = evaluate_vinyl_cut_compliance(&telemetry, &CutComplianceThresholds::default());
    assert!(!report.ready_for_lacquer_cut);
    assert!(report.findings.iter().any(|f| {
        f.hazard == VinylHazardKind::SideDurationImbalance
            && f.severity == ComplianceSeverity::Critical
            && f.track_id.is_none()
    }));
}

#[test]
fn side_durations_aggregate_deterministically_with_btree_map() {
    let telemetry = [
        healthy_track("B1", "Side B", 120.5),
        healthy_track("A1", "Side A", 180.0),
        healthy_track("A2", "Side A", 60.5),
    ];
    let report = evaluate_vinyl_cut_compliance(&telemetry, &CutComplianceThresholds::default());
    let keys: Vec<&str> = report.side_durations_sec.keys().map(String::as_str).collect();
    assert_eq!(keys, vec!["Side A", "Side B"]);
    assert_eq!(report.side_durations_sec.get("Side A"), Some(&240.5));
    assert_eq!(report.side_durations_sec.get("Side B"), Some(&120.5));
}

#[test]
fn work_order_checklist_zh_contains_summary_and_remediation() {
    let mut track = healthy_track("A1", "Side A", 210.0);
    track.sub_bass_correlation = -0.2;
    let report = evaluate_vinyl_cut_compliance(&[track], &CutComplianceThresholds::default());
    let text = format_work_order_checklist_zh(&report);
    assert!(text.contains("黑胶漆盘刻录物理合规工单清单"));
    assert!(text.contains("禁止刻录"));
    assert!(text.contains("VM-03"));
    assert!(text.contains("椭圆 EQ"));
}
