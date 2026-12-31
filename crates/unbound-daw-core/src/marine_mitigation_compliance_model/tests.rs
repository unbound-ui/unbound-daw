use super::*;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

fn sample_threshold() -> ExposureThresholdSpec {
    ExposureThresholdSpec {
        pts_sel_cum_db: 185.0,
        tts_sel_cum_db: 170.0,
        pts_spl_pk_db: 218.0,
        tts_spl_pk_db: 212.0,
    }
}

fn sample_event(
    event_id: u64,
    range_m: f64,
    exclusion_m: f64,
    sel_db: f64,
    spl_pk_db: f64,
) -> MitigationEventEntry {
    MitigationEventEntry {
        event_id,
        timestamp_utc_secs: 1_735_600_000 + event_id as i64 * 60,
        species_label_zh: String::from("瓶鼻海豚"),
        estimated_range_meters: range_m,
        exclusion_radius_meters: exclusion_m,
        measured_sel_cum_db: sel_db,
        measured_spl_pk_db: spl_pk_db,
        action: MitigationAction::PreWatchActive,
        review_state: LedgerReviewState::PendingAudit,
        operator_note_zh: String::from("水听器阵列自动检测"),
    }
}

#[test]
fn pts_tts_threshold_decision_matrix() {
    let threshold = sample_threshold();

    let normal = sample_event(1, 1200.0, 500.0, 160.0, 200.0);
    let outcome_normal = evaluate_mitigation_event(&normal, &threshold);
    assert!(outcome_normal.is_ok());
    if let Ok(outcome) = outcome_normal {
        assert!(!outcome.pts_exceeded);
        assert!(!outcome.tts_exceeded);
        assert!(!outcome.inside_exclusion_zone);
        assert_eq!(outcome.recommended_action, MitigationAction::ContinueNormal);
    }

    let tts_sel = sample_event(2, 1200.0, 500.0, 170.0, 205.0);
    let outcome_tts_sel = evaluate_mitigation_event(&tts_sel, &threshold);
    assert!(outcome_tts_sel.is_ok());
    if let Ok(outcome) = outcome_tts_sel {
        assert!(!outcome.pts_exceeded);
        assert!(outcome.tts_exceeded);
        assert!(!outcome.inside_exclusion_zone);
        assert_eq!(
            outcome.recommended_action,
            MitigationAction::SoftStartRampUp
        );
    }

    let tts_pk = sample_event(3, 1200.0, 500.0, 165.0, 212.0);
    let outcome_tts_pk = evaluate_mitigation_event(&tts_pk, &threshold);
    assert!(outcome_tts_pk.is_ok());
    if let Ok(outcome) = outcome_tts_pk {
        assert!(!outcome.pts_exceeded);
        assert!(outcome.tts_exceeded);
        assert_eq!(
            outcome.recommended_action,
            MitigationAction::SoftStartRampUp
        );
    }

    let pts_sel = sample_event(4, 1200.0, 500.0, 185.0, 205.0);
    let outcome_pts_sel = evaluate_mitigation_event(&pts_sel, &threshold);
    assert!(outcome_pts_sel.is_ok());
    if let Ok(outcome) = outcome_pts_sel {
        assert!(outcome.pts_exceeded);
        assert!(outcome.tts_exceeded);
        assert_eq!(
            outcome.recommended_action,
            MitigationAction::ImmediateShutdown
        );
    }

    let pts_pk = sample_event(5, 1200.0, 500.0, 160.0, 218.0);
    let outcome_pts_pk = evaluate_mitigation_event(&pts_pk, &threshold);
    assert!(outcome_pts_pk.is_ok());
    if let Ok(outcome) = outcome_pts_pk {
        assert!(outcome.pts_exceeded);
        assert!(outcome.tts_exceeded);
        assert_eq!(
            outcome.recommended_action,
            MitigationAction::ImmediateShutdown
        );
    }
}

#[test]
fn exclusion_zone_forces_shutdown() {
    let threshold = sample_threshold();

    let boundary = sample_event(10, 500.0, 500.0, 150.0, 190.0);
    let boundary_res = evaluate_mitigation_event(&boundary, &threshold);
    assert!(boundary_res.is_ok());
    if let Ok(outcome) = boundary_res {
        assert!(outcome.inside_exclusion_zone);
        assert!(!outcome.pts_exceeded);
        assert!(!outcome.tts_exceeded);
        assert_eq!(
            outcome.recommended_action,
            MitigationAction::ImmediateShutdown
        );
    }

    let inside = sample_event(11, 240.0, 500.0, 145.0, 180.0);
    let inside_res = evaluate_mitigation_event(&inside, &threshold);
    assert!(inside_res.is_ok());
    if let Ok(outcome) = inside_res {
        assert!(outcome.inside_exclusion_zone);
        assert_eq!(
            outcome.recommended_action,
            MitigationAction::ImmediateShutdown
        );
    }
}

#[test]
fn invalid_threshold_rejection() {
    let event = sample_event(1, 800.0, 500.0, 160.0, 200.0);

    let inverted_sel = ExposureThresholdSpec {
        pts_sel_cum_db: 170.0,
        tts_sel_cum_db: 185.0,
        pts_spl_pk_db: 218.0,
        tts_spl_pk_db: 212.0,
    };
    assert_eq!(
        evaluate_mitigation_event(&event, &inverted_sel),
        Err(MitigationComplianceError::InvalidThreshold)
    );

    let inverted_pk = ExposureThresholdSpec {
        pts_sel_cum_db: 185.0,
        tts_sel_cum_db: 170.0,
        pts_spl_pk_db: 210.0,
        tts_spl_pk_db: 215.0,
    };
    assert_eq!(
        evaluate_mitigation_event(&event, &inverted_pk),
        Err(MitigationComplianceError::InvalidThreshold)
    );

    let non_finite = ExposureThresholdSpec {
        pts_sel_cum_db: f64::NAN,
        tts_sel_cum_db: 170.0,
        pts_spl_pk_db: 218.0,
        tts_spl_pk_db: 212.0,
    };
    assert_eq!(
        evaluate_mitigation_event(&event, &non_finite),
        Err(MitigationComplianceError::InvalidThreshold)
    );

    let non_positive = ExposureThresholdSpec {
        pts_sel_cum_db: 185.0,
        tts_sel_cum_db: 0.0,
        pts_spl_pk_db: 218.0,
        tts_spl_pk_db: 212.0,
    };
    assert_eq!(
        evaluate_mitigation_event(&event, &non_positive),
        Err(MitigationComplianceError::InvalidThreshold)
    );

    let bad_event = sample_event(2, -10.0, 500.0, 160.0, 200.0);
    assert_eq!(
        evaluate_mitigation_event(&bad_event, &sample_threshold()),
        Err(MitigationComplianceError::InvalidEventMeasurement)
    );

    let bad_radius = sample_event(3, 100.0, 0.0, 160.0, 200.0);
    assert_eq!(
        evaluate_mitigation_event(&bad_radius, &sample_threshold()),
        Err(MitigationComplianceError::InvalidEventMeasurement)
    );
}

#[test]
fn csv_export_utf8_headers() {
    let mut events = BTreeMap::new();
    events.insert(1, sample_event(1, 1200.0, 500.0, 162.5, 201.0));
    events.insert(2, sample_event(2, 900.0, 500.0, 172.0, 206.0));
    events.insert(3, sample_event(3, 300.0, 500.0, 186.0, 220.0));

    let mut model = MarineMitigationComplianceModel {
        schema_version: MARINE_MITIGATION_SCHEMA_VERSION,
        permit_code: String::from("OWF-2026-001"),
        framework: ComplianceFramework::Nmfs2024TechnicalGuidance,
        threshold: sample_threshold(),
        events,
        checksum_fnv1a_64: 0,
    };
    assert!(model.recompute_checksum().is_ok());

    let csv_res = export_mitigation_ledger_csv(&model);
    assert!(csv_res.is_ok());
    if let Ok(csv) = csv_res {
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(lines.len(), 4);
        assert_eq!(
            lines[0],
            "事件编号,物种类别,估算距离_米,禁区半径_米,累计声暴露级_分贝,峰值声压级_分贝,处置动作,合规结论"
        );
        for line in &lines {
            assert_eq!(line.split(',').count(), 8);
        }
        assert!(lines[1].contains("正常施工"));
        assert!(lines[2].contains("软启动缓升"));
        assert!(lines[3].contains("立即停工"));
    }
}

#[test]
fn fnv1a_64_codec_roundtrip() {
    let mut events = BTreeMap::new();
    events.insert(1, sample_event(1, 850.0, 500.0, 168.0, 209.5));

    let mut model = MarineMitigationComplianceModel {
        schema_version: MARINE_MITIGATION_SCHEMA_VERSION,
        permit_code: String::from("JNCC-2026-77"),
        framework: ComplianceFramework::Jncc2020PilingGuidelines,
        threshold: sample_threshold(),
        events,
        checksum_fnv1a_64: 0,
    };
    let digest_res = model.recompute_checksum();
    assert!(digest_res.is_ok());
    assert!(model.verify_checksum().is_ok());

    let json_res = model.to_extra_field_json();
    assert!(json_res.is_ok());
    if let Ok(json) = json_res {
        let decoded_res = MarineMitigationComplianceModel::from_extra_field_json(&json);
        assert!(decoded_res.is_ok());
        if let Ok(decoded) = decoded_res {
            assert_eq!(decoded, model);
        }

        let tampered = json.replace("JNCC-2026-77", "JNCC-2026-78");
        let tampered_res = MarineMitigationComplianceModel::from_extra_field_json(&tampered);
        assert!(matches!(
            tampered_res,
            Err(MitigationComplianceError::ChecksumMismatch { .. })
        ));
    }

    let mut empty_permit = model.clone();
    empty_permit.permit_code = String::from("   ");
    assert_eq!(
        empty_permit.validate(),
        Err(MitigationComplianceError::EmptyPermitCode)
    );

    let mut overflow_model = model;
    for idx in 1..=(MAX_MITIGATION_EVENTS as u64 + 1) {
        overflow_model
            .events
            .insert(idx, sample_event(idx, 1000.0, 500.0, 150.0, 190.0));
    }
    assert_eq!(
        overflow_model.validate(),
        Err(MitigationComplianceError::EventCapacityExceeded)
    );
    assert_eq!(
        MARINE_MITIGATION_EXTRA_KEY,
        "marine_mitigation_compliance_model_v1"
    );
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("marine_mitigation_compliance_model");
    let entries = fs::read_dir(&dir);
    assert!(entries.is_ok());

    let line_comment = concat!("/", "/");
    let block_open = concat!("/", "*");
    let block_close = concat!("*", "/");
    let tok_u = concat!("un", "safe");
    let tok_e = concat!("ex", "tern");
    let tok_tr = concat!("trans", "mute");
    let tok_hm = concat!("Hash", "Map");
    let tok_hs = concat!("Hash", "Set");
    let tok_uw = concat!(".un", "wrap(");
    let tok_ex = concat!(".ex", "pect(");
    let tok_pn = concat!("pa", "nic!");
    let tok_td = concat!("to", "do!");
    let tok_ui = concat!("unimple", "mented!");
    let tok_rg = concat!("Draw2dColor::", "Rgba");
    let tok_g = concat!("g", "en");

    let forbidden = [
        line_comment,
        block_open,
        block_close,
        tok_u,
        tok_e,
        tok_tr,
        tok_hm,
        tok_hs,
        tok_uw,
        tok_ex,
        tok_pn,
        tok_td,
        tok_ui,
        tok_rg,
    ];

    if let Ok(read_dir) = entries {
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("rs") {
                let content = fs::read_to_string(&path).unwrap_or_default();
                for token in forbidden {
                    assert!(
                        !content.contains(token),
                        "file {} contains forbidden token {}",
                        path.display(),
                        token
                    );
                }
                let has_reserved_ident = content
                    .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
                    .any(|word| word == tok_g);
                assert!(
                    !has_reserved_ident,
                    "file {} contains reserved identifier {}",
                    path.display(),
                    tok_g
                );
            }
        }
    }
}
