use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::{
    COMPLIANCE_EXTRA_FIELD_KEY, COMPLIANCE_SCHEMA_VERSION, COMPLIANCE_TEMPLATE_COUNT,
    ComplianceDefectClass, InspectionActionKind, PdComplianceError, PdComplianceLedgerSnapshot,
    PdComplianceTemplate, PdSeverityLevel, PrpdFeatureVector, TdoaAnchor, build_ledger_entry,
    built_in_compliance_templates, classify_prpd_features, evaluate_severity, solve_tdoa_3d,
};

fn make_test_project() -> Result<Project, String> {
    let bpm = BpmMilli::new(120_000).map_err(|err| err.to_string())?;
    let ts = TimeSignature::new(4, BeatUnit::Quarter).map_err(|err| err.to_string())?;
    let name = NonEmptyString::new("变电站局放监测工程").map_err(|err| err.to_string())?;
    Ok(Project::new(name, Timebase::new(bpm, ts)))
}

fn has_cjk_char(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

fn has_ascii_alpha(text: &str) -> bool {
    text.chars().any(|ch| ch.is_ascii_alphabetic())
}

fn synthetic_feature_for(class: ComplianceDefectClass) -> PrpdFeatureVector {
    match class {
        ComplianceDefectClass::InternalVoid => PrpdFeatureVector {
            positive_peak_phase_deg: 46.0,
            negative_peak_phase_deg: 226.0,
            positive_negative_ratio: 1.02,
            phase_cluster_spread_deg: 48.0,
            charge_skewness: 0.22,
            charge_kurtosis: 3.1,
            repetition_rate_pps: 85.0,
            peak_apparent_charge_pc: 160.0,
        },
        ComplianceDefectClass::SurfaceCreeping => PrpdFeatureVector {
            positive_peak_phase_deg: 62.0,
            negative_peak_phase_deg: 242.0,
            positive_negative_ratio: 1.48,
            phase_cluster_spread_deg: 88.0,
            charge_skewness: 1.35,
            charge_kurtosis: 4.9,
            repetition_rate_pps: 110.0,
            peak_apparent_charge_pc: 240.0,
        },
        ComplianceDefectClass::CoronaTip => PrpdFeatureVector {
            positive_peak_phase_deg: 90.0,
            negative_peak_phase_deg: 270.0,
            positive_negative_ratio: 0.14,
            phase_cluster_spread_deg: 16.0,
            charge_skewness: -0.08,
            charge_kurtosis: 5.6,
            repetition_rate_pps: 260.0,
            peak_apparent_charge_pc: 65.0,
        },
        ComplianceDefectClass::FloatingPotential => PrpdFeatureVector {
            positive_peak_phase_deg: 80.0,
            negative_peak_phase_deg: 260.0,
            positive_negative_ratio: 1.01,
            phase_cluster_spread_deg: 11.0,
            charge_skewness: -0.18,
            charge_kurtosis: 7.8,
            repetition_rate_pps: 48.0,
            peak_apparent_charge_pc: 680.0,
        },
        ComplianceDefectClass::FreeMetallicParticle => PrpdFeatureVector {
            positive_peak_phase_deg: 112.0,
            negative_peak_phase_deg: 292.0,
            positive_negative_ratio: 0.98,
            phase_cluster_spread_deg: 148.0,
            charge_skewness: 2.25,
            charge_kurtosis: 2.0,
            repetition_rate_pps: 24.0,
            peak_apparent_charge_pc: 95.0,
        },
    }
}

#[test]
fn classify_five_distinct_pd_defects() -> Result<(), String> {
    let classes = [
        ComplianceDefectClass::InternalVoid,
        ComplianceDefectClass::SurfaceCreeping,
        ComplianceDefectClass::CoronaTip,
        ComplianceDefectClass::FloatingPotential,
        ComplianceDefectClass::FreeMetallicParticle,
    ];

    let mut correct = 0usize;
    for expected in classes {
        let features = synthetic_feature_for(expected);
        let result = classify_prpd_features(&features).map_err(|err| err.to_string())?;
        if result.predicted_defect == expected {
            correct += 1;
        }
        let sum_scores: f32 = result.defect_scores.iter().sum();
        assert!(
            (sum_scores - 1.0).abs() < 1e-4,
            "score sum must be 1.0, got {sum_scores}"
        );
        assert!(result.confidence_pct > 50.0 && result.confidence_pct <= 100.0);
        assert!(has_cjk_char(&result.summary_zh));
        assert!(!has_ascii_alpha(&result.summary_zh));
    }
    assert_eq!(correct, 5);
    Ok(())
}

#[test]
fn tdoa_3d_localization_accuracy() -> Result<(), String> {
    let true_source = [1.35f32, 0.82f32, 1.18f32];
    let speed_m_s = 1420.0f32;
    let sensor_coords = [
        [0.0f32, 0.0, 0.0],
        [2.6, 0.0, 0.1],
        [0.1, 2.2, 0.2],
        [0.2, 0.1, 2.4],
        [2.5, 2.1, 2.3],
    ];
    let t0_us = 120.0f32;
    let mut anchors = Vec::with_capacity(sensor_coords.len());
    for pos in sensor_coords {
        let dx = true_source[0] - pos[0];
        let dy = true_source[1] - pos[1];
        let dz = true_source[2] - pos[2];
        let dist = (dx * dx + dy * dy + dz * dz).sqrt();
        let arrival_time_us = t0_us + (dist / speed_m_s) * 1_000_000.0;
        anchors.push(TdoaAnchor {
            pos_m: pos,
            arrival_time_us,
        });
    }

    let result =
        solve_tdoa_3d(&anchors, speed_m_s, [1.0, 1.0, 1.0]).map_err(|err| err.to_string())?;
    assert!(result.converged);
    assert!(result.iterations > 0);
    assert!(
        result.residual_rmse_m <= 0.05,
        "residual_rmse_m={}",
        result.residual_rmse_m
    );

    let err_x = result.source_pos_m[0] - true_source[0];
    let err_y = result.source_pos_m[1] - true_source[1];
    let err_z = result.source_pos_m[2] - true_source[2];
    let pos_err = (err_x * err_x + err_y * err_y + err_z * err_z).sqrt();
    assert!(pos_err <= 0.08, "pos_err={pos_err}");
    Ok(())
}

#[test]
fn tdoa_rejects_degenerate_and_insufficient_anchors() {
    let few_anchors = [
        TdoaAnchor {
            pos_m: [0.0, 0.0, 0.0],
            arrival_time_us: 10.0,
        },
        TdoaAnchor {
            pos_m: [1.0, 0.0, 0.0],
            arrival_time_us: 20.0,
        },
        TdoaAnchor {
            pos_m: [0.0, 1.0, 0.0],
            arrival_time_us: 30.0,
        },
    ];
    assert_eq!(
        solve_tdoa_3d(&few_anchors, 1420.0, [0.5, 0.5, 0.5]),
        Err(PdComplianceError::InsufficientAnchors(3))
    );

    let coplanar = [
        TdoaAnchor {
            pos_m: [0.0, 0.0, 1.0],
            arrival_time_us: 10.0,
        },
        TdoaAnchor {
            pos_m: [2.0, 0.0, 1.0],
            arrival_time_us: 12.0,
        },
        TdoaAnchor {
            pos_m: [0.0, 2.0, 1.0],
            arrival_time_us: 15.0,
        },
        TdoaAnchor {
            pos_m: [2.0, 2.0, 1.0],
            arrival_time_us: 18.0,
        },
    ];
    assert_eq!(
        solve_tdoa_3d(&coplanar, 1420.0, [1.0, 1.0, 1.0]),
        Err(PdComplianceError::DegenerateGeometry)
    );

    let coincident = [
        TdoaAnchor {
            pos_m: [0.0, 0.0, 0.0],
            arrival_time_us: 10.0,
        },
        TdoaAnchor {
            pos_m: [0.0, 0.0, 0.0],
            arrival_time_us: 10.0,
        },
        TdoaAnchor {
            pos_m: [1.0, 0.0, 0.0],
            arrival_time_us: 15.0,
        },
        TdoaAnchor {
            pos_m: [0.0, 1.0, 1.0],
            arrival_time_us: 18.0,
        },
    ];
    assert_eq!(
        solve_tdoa_3d(&coincident, 1420.0, [0.5, 0.5, 0.5]),
        Err(PdComplianceError::DegenerateGeometry)
    );
}

#[test]
fn severity_escalation_matches_thresholds() -> Result<(), String> {
    let tpl = &built_in_compliance_templates()[0];

    let (sev_normal, act_normal) =
        evaluate_severity(tpl, 40.0, 15.0, 2.0).map_err(|err| err.to_string())?;
    assert_eq!(sev_normal, PdSeverityLevel::Normal);
    assert_eq!(act_normal, InspectionActionKind::RoutineMonitoring);

    let (sev_attn, act_attn) =
        evaluate_severity(tpl, 120.0, 20.0, 5.0).map_err(|err| err.to_string())?;
    assert_eq!(sev_attn, PdSeverityLevel::Attention);
    assert_eq!(act_attn, InspectionActionKind::ShortenCycleRetest);

    let (sev_abn, act_abn) =
        evaluate_severity(tpl, 320.0, 80.0, 10.0).map_err(|err| err.to_string())?;
    assert_eq!(sev_abn, PdSeverityLevel::Abnormal);
    assert_eq!(act_abn, InspectionActionKind::JointMultiMethodVerify);

    let (sev_abn_fast, act_abn_fast) =
        evaluate_severity(tpl, 320.0, 80.0, 60.0).map_err(|err| err.to_string())?;
    assert_eq!(sev_abn_fast, PdSeverityLevel::Abnormal);
    assert_eq!(act_abn_fast, InspectionActionKind::PlannedOutageMaintenance);

    let (sev_crit, act_crit) =
        evaluate_severity(tpl, 650.0, 100.0, 12.0).map_err(|err| err.to_string())?;
    assert_eq!(sev_crit, PdSeverityLevel::Critical);
    assert_eq!(act_crit, InspectionActionKind::EmergencyShutdown);

    let (sev_rate_crit, _) =
        evaluate_severity(tpl, 320.0, 250.0, 10.0).map_err(|err| err.to_string())?;
    assert_eq!(sev_rate_crit, PdSeverityLevel::Critical);

    let bad_tpl = PdComplianceTemplate {
        template_id: 999,
        name_zh: String::from("无效阈值模板"),
        standard_ref_zh: String::from("测试规范"),
        attention_pc: 300.0,
        abnormal_pc: 200.0,
        critical_pc: 500.0,
        attention_pps: 50.0,
        critical_pps: 100.0,
    };
    assert_eq!(
        evaluate_severity(&bad_tpl, 100.0, 20.0, 0.0),
        Err(PdComplianceError::InvalidThresholdOrder)
    );
    Ok(())
}

#[test]
fn twelve_templates_unique_and_zh_only() -> Result<(), String> {
    let templates = built_in_compliance_templates();
    assert_eq!(templates.len(), COMPLIANCE_TEMPLATE_COUNT);
    assert_eq!(templates.len(), 12);

    let mut ids = BTreeSet::new();
    for tpl in templates {
        assert!(ids.insert(tpl.template_id), "duplicate template_id");
        assert!(has_cjk_char(&tpl.name_zh));
        assert!(!has_ascii_alpha(&tpl.name_zh));
        assert!(has_cjk_char(&tpl.standard_ref_zh));
        assert!(!has_ascii_alpha(&tpl.standard_ref_zh));
        evaluate_severity(tpl, tpl.attention_pc * 0.5, 1.0, 0.0).map_err(|err| err.to_string())?;
    }
    Ok(())
}

#[test]
fn ledger_entry_determinism() -> Result<(), String> {
    let tpl = &built_in_compliance_templates()[4];
    let features = synthetic_feature_for(ComplianceDefectClass::FloatingPotential);

    let first = build_ledger_entry(
        2026001,
        "1号高压开关柜",
        "10千伏一段03间隔",
        tpl,
        &features,
        80.0,
    )
    .map_err(|err| err.to_string())?;
    let second = build_ledger_entry(
        2026001,
        "1号高压开关柜",
        "10千伏一段03间隔",
        tpl,
        &features,
        80.0,
    )
    .map_err(|err| err.to_string())?;

    assert_eq!(first, second);
    assert_eq!(first.defect_class, ComplianceDefectClass::FloatingPotential);
    assert_eq!(first.severity, PdSeverityLevel::Abnormal);
    assert_eq!(first.action, InspectionActionKind::PlannedOutageMaintenance);
    assert_eq!(first.due_within_days, 3);
    assert!(has_cjk_char(&first.conclusion_zh));
    assert!(!has_ascii_alpha(&first.conclusion_zh));
    Ok(())
}

#[test]
fn extra_fields_roundtrip_and_isolation() -> Result<(), String> {
    let tpl = &built_in_compliance_templates()[0];
    let entry = build_ledger_entry(
        1001,
        "1号主变压器",
        "110千伏主变间隔",
        tpl,
        &synthetic_feature_for(ComplianceDefectClass::InternalVoid),
        12.5,
    )
    .map_err(|err| err.to_string())?;

    let mut snapshot = PdComplianceLedgerSnapshot::new(tpl.template_id);
    snapshot.entries.push(entry);

    let mut project = make_test_project()?;
    project.extra_fields.insert(
        String::from("unrelated_key"),
        serde_json::json!({"ok": true}),
    );

    assert_eq!(
        PdComplianceLedgerSnapshot::load_from_project(&project).map_err(|err| err.to_string())?,
        None
    );

    snapshot
        .save_to_project(&mut project)
        .map_err(|err| err.to_string())?;
    assert!(
        project
            .extra_fields
            .contains_key(COMPLIANCE_EXTRA_FIELD_KEY)
    );
    assert!(project.extra_fields.contains_key("unrelated_key"));

    let encoded = serde_json::to_string(&project).map_err(|err| err.to_string())?;
    let decoded_project: Project = serde_json::from_str(&encoded).map_err(|err| err.to_string())?;
    let restored = PdComplianceLedgerSnapshot::load_from_project(&decoded_project)
        .map_err(|err| err.to_string())?;
    assert_eq!(restored, Some(snapshot));
    assert_eq!(
        decoded_project.extra_fields.get("unrelated_key"),
        Some(&serde_json::json!({"ok": true}))
    );
    Ok(())
}

#[test]
fn tampered_checksum_and_schema_version_rejected() -> Result<(), String> {
    let tpl = &built_in_compliance_templates()[1];
    let mut snapshot = PdComplianceLedgerSnapshot::new(tpl.template_id);
    snapshot.entries.push(
        build_ledger_entry(
            42,
            "2号主变压器",
            "220千伏2号间隔",
            tpl,
            &synthetic_feature_for(ComplianceDefectClass::SurfaceCreeping),
            18.0,
        )
        .map_err(|err| err.to_string())?,
    );

    let mut env = snapshot.to_envelope().map_err(|err| err.to_string())?;
    let orig_checksum = env.fnv1a_checksum;
    env.payload_canonical_json.push(' ');
    let err = PdComplianceLedgerSnapshot::from_envelope(&env);
    assert!(matches!(
        err,
        Err(PdComplianceError::ChecksumMismatch { expected, actual })
            if expected == orig_checksum && actual != orig_checksum
    ));

    let mut bad_ver = snapshot.to_envelope().map_err(|e| e.to_string())?;
    bad_ver.schema_version = COMPLIANCE_SCHEMA_VERSION + 1;
    assert_eq!(
        PdComplianceLedgerSnapshot::from_envelope(&bad_ver),
        Err(PdComplianceError::UnsupportedSchemaVersion(
            COMPLIANCE_SCHEMA_VERSION + 1
        ))
    );

    let error_samples = [
        PdComplianceError::InsufficientAnchors(2),
        PdComplianceError::NonFiniteFeature,
        PdComplianceError::InvalidThresholdOrder,
        PdComplianceError::DegenerateGeometry,
        PdComplianceError::UnsupportedSchemaVersion(9),
        PdComplianceError::ChecksumMismatch {
            expected: 1,
            actual: 2,
        },
        PdComplianceError::InvalidJson(String::from("格式错误")),
    ];
    for sample in error_samples {
        let msg = sample.to_string();
        assert!(has_cjk_char(&msg), "error message must be Chinese: {msg}");
        assert!(
            !has_ascii_alpha(&msg),
            "error message has ASCII alpha: {msg}"
        );
    }
    Ok(())
}

#[test]
fn non_finite_and_boundary_guards() {
    let mut nan_feat = synthetic_feature_for(ComplianceDefectClass::CoronaTip);
    nan_feat.peak_apparent_charge_pc = f32::NAN;
    assert_eq!(
        classify_prpd_features(&nan_feat),
        Err(PdComplianceError::NonFiniteFeature)
    );

    let mut neg_feat = synthetic_feature_for(ComplianceDefectClass::CoronaTip);
    neg_feat.repetition_rate_pps = -1.0;
    assert_eq!(
        classify_prpd_features(&neg_feat),
        Err(PdComplianceError::NonFiniteFeature)
    );

    let tpl = &built_in_compliance_templates()[0];
    assert_eq!(
        evaluate_severity(tpl, f32::INFINITY, 10.0, 0.0),
        Err(PdComplianceError::NonFiniteFeature)
    );
    assert_eq!(
        evaluate_severity(tpl, -5.0, 10.0, 0.0),
        Err(PdComplianceError::NonFiniteFeature)
    );

    let anchors = [
        TdoaAnchor {
            pos_m: [0.0, 0.0, 0.0],
            arrival_time_us: f32::NAN,
        },
        TdoaAnchor {
            pos_m: [2.0, 0.0, 0.0],
            arrival_time_us: 10.0,
        },
        TdoaAnchor {
            pos_m: [0.0, 2.0, 0.0],
            arrival_time_us: 12.0,
        },
        TdoaAnchor {
            pos_m: [0.0, 0.0, 2.0],
            arrival_time_us: 14.0,
        },
    ];
    assert_eq!(
        solve_tdoa_3d(&anchors, 1420.0, [0.5, 0.5, 0.5]),
        Err(PdComplianceError::NonFiniteFeature)
    );
    assert_eq!(
        solve_tdoa_3d(&anchors, 0.0, [0.5, 0.5, 0.5]),
        Err(PdComplianceError::NonFiniteFeature)
    );
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("switchgear_pd_compliance_model");
    let entries = fs::read_dir(&dir).map_err(|err| err.to_string())?;

    let double_slash = ["/", "/"].concat();
    let block_open = ["/", "*"].concat();
    let block_close = ["*", "/"].concat();
    let kw_u = ["un", "safe"].concat();
    let kw_e = ["ex", "tern"].concat();
    let kw_hm = ["Hash", "Map"].concat();
    let kw_hs = ["Hash", "Set"].concat();
    let kw_uw = ["un", "wrap("].concat();
    let kw_ex = ["ex", "pect("].concat();
    let kw_p = ["pa", "nic!"].concat();
    let kw_td = ["to", "do!"].concat();
    let kw_ui = ["unimple", "mented!"].concat();
    let kw_rg = ["Draw2dColor", "::Rgba"].concat();
    let kw_g = ["g", "en"].concat();

    let forbidden_substrings = [
        double_slash,
        block_open,
        block_close,
        kw_u,
        kw_e,
        kw_hm,
        kw_hs,
        kw_uw,
        kw_ex,
        kw_p,
        kw_td,
        kw_ui,
        kw_rg,
    ];

    let mut checked = 0usize;
    for entry_res in entries {
        let entry = entry_res.map_err(|err| err.to_string())?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let content = fs::read_to_string(&path).map_err(|err| err.to_string())?;
        for token in &forbidden_substrings {
            if content.contains(token.as_str()) {
                return Err(format!(
                    "forbidden token {token} found in {}",
                    path.display()
                ));
            }
        }
        for ident in content.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_')) {
            if ident == kw_g {
                return Err(format!("reserved keyword found in {}", path.display()));
            }
        }
        checked += 1;
    }

    assert!(
        checked >= 6,
        "expected at least 6 source files, got {checked}"
    );
    Ok(())
}
