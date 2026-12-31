use super::{
    DispatchReviewStatus, IntegrityStandardProfile, LeakEventObservation, LeakSeverityGrade,
    MAX_LEAK_DISPATCH_RECORDS, PIPE_INTEGRITY_EXTRA_KEY, PipeIntegrityError,
    PipeIntegrityThresholds, PipeLeakIntegrityModel, evaluate_leak_integrity,
    export_pipe_dispatch_csv, fnv1a_64, rank_assessments_by_risk, review_status_label_zh,
    validate_integrity_thresholds,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

fn sample_thresholds() -> PipeIntegrityThresholds {
    PipeIntegrityThresholds {
        min_coherence_score: 0.65,
        min_psr_db: 8.0,
        inspect_leak_rate_lpm: 2.0,
        excavation_leak_rate_lpm: 12.0,
        emergency_leak_rate_lpm: 45.0,
        high_pressure_mpa_guard: 1.6,
    }
}

fn sample_observation(
    event_id: u64,
    coherence: f64,
    psr_db: f64,
    pressure_mpa: f64,
    leak_rate_lpm: f64,
) -> LeakEventObservation {
    LeakEventObservation {
        event_id,
        corridor_segment_zh: String::from("一号主干供水管段"),
        estimated_chainage_m: 142.5,
        uncertainty_m: 0.85,
        peak_coherence: coherence,
        peak_to_sidelobe_db: psr_db,
        acoustic_rms_dbfs: -32.4,
        operating_pressure_mpa: pressure_mpa,
        estimated_leak_rate_lpm: leak_rate_lpm,
        review_status: DispatchReviewStatus::PendingVerification,
        dispatcher_note_zh: String::from("等待现场听音复核"),
    }
}

fn has_standalone_word(source: &str, word: &str) -> bool {
    let bytes = source.as_bytes();
    let target = word.as_bytes();
    let mut start = 0;
    while start + target.len() <= bytes.len() {
        if &bytes[start..start + target.len()] == target {
            let left_ok = start == 0
                || !(bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_');
            let right_idx = start + target.len();
            let right_ok = right_idx == bytes.len()
                || !(bytes[right_idx].is_ascii_alphanumeric() || bytes[right_idx] == b'_');
            if left_ok && right_ok {
                return true;
            }
        }
        start += 1;
    }
    false
}

#[test]
fn low_coherence_and_psr_filter_guard() {
    let thresholds = sample_thresholds();
    let low_coh = sample_observation(1, 0.52, 12.0, 2.2, 60.0);
    let low_psr = sample_observation(2, 0.88, 6.5, 2.2, 60.0);

    let res_coh = evaluate_leak_integrity(&low_coh, &thresholds);
    assert!(res_coh.is_ok());
    if let Ok(eval) = res_coh {
        assert_eq!(eval.severity, LeakSeverityGrade::NormalMonitor);
        assert_eq!(eval.response_sla_hours, 168);
        assert!(eval.verdict_zh.contains("置信度"));
    }

    let res_psr = evaluate_leak_integrity(&low_psr, &thresholds);
    assert!(res_psr.is_ok());
    if let Ok(eval) = res_psr {
        assert_eq!(eval.severity, LeakSeverityGrade::NormalMonitor);
        assert_eq!(eval.response_sla_hours, 168);
    }
}

#[test]
fn four_tier_severity_and_high_pressure_escalation() {
    let thresholds = sample_thresholds();

    let normal = sample_observation(10, 0.85, 11.0, 0.6, 1.2);
    let inspect = sample_observation(11, 0.85, 11.0, 0.6, 4.5);
    let excavate = sample_observation(12, 0.85, 11.0, 0.6, 18.0);
    let hp_escalate = sample_observation(13, 0.85, 11.0, 1.6, 12.0);
    let emergency = sample_observation(14, 0.85, 11.0, 0.6, 50.0);

    let cases = [
        (&normal, LeakSeverityGrade::NormalMonitor, 168_u16),
        (&inspect, LeakSeverityGrade::ScheduledInspect, 72_u16),
        (&excavate, LeakSeverityGrade::PriorityExcavation, 24_u16),
        (&hp_escalate, LeakSeverityGrade::EmergencyIsolation, 2_u16),
        (&emergency, LeakSeverityGrade::EmergencyIsolation, 2_u16),
    ];

    for (obs, expected_grade, expected_sla) in cases {
        let outcome = evaluate_leak_integrity(obs, &thresholds);
        assert!(outcome.is_ok());
        if let Ok(eval) = outcome {
            assert_eq!(eval.severity, expected_grade);
            assert_eq!(eval.response_sla_hours, expected_sla);
            let expected_annual = obs.estimated_leak_rate_lpm * 60.0 * 24.0 * 365.0 / 1000.0;
            assert!((eval.annual_loss_m3 - expected_annual).abs() <= 1.0e-9);
        }
    }
}

#[test]
fn invalid_threshold_order_rejection() {
    let mut bad = sample_thresholds();
    bad.excavation_leak_rate_lpm = bad.inspect_leak_rate_lpm;
    assert_eq!(
        validate_integrity_thresholds(&bad),
        Err(PipeIntegrityError::InvalidThresholdOrder)
    );

    let mut bad_emergency = sample_thresholds();
    bad_emergency.emergency_leak_rate_lpm = bad_emergency.excavation_leak_rate_lpm - 1.0;
    assert_eq!(
        validate_integrity_thresholds(&bad_emergency),
        Err(PipeIntegrityError::InvalidThresholdOrder)
    );

    let mut bad_coh = sample_thresholds();
    bad_coh.min_coherence_score = 1.2;
    assert_eq!(
        validate_integrity_thresholds(&bad_coh),
        Err(PipeIntegrityError::InvalidThresholdOrder)
    );

    let mut bad_psr = sample_thresholds();
    bad_psr.min_psr_db = f64::NAN;
    assert_eq!(
        validate_integrity_thresholds(&bad_psr),
        Err(PipeIntegrityError::InvalidThresholdOrder)
    );

    let mut bad_hp = sample_thresholds();
    bad_hp.high_pressure_mpa_guard = 0.0;
    assert_eq!(
        validate_integrity_thresholds(&bad_hp),
        Err(PipeIntegrityError::InvalidThresholdOrder)
    );
}

#[test]
fn invalid_observation_metrics_rejection() {
    let thresholds = sample_thresholds();

    let mut nan_chainage = sample_observation(1, 0.8, 10.0, 0.5, 5.0);
    nan_chainage.estimated_chainage_m = f64::NAN;
    assert_eq!(
        evaluate_leak_integrity(&nan_chainage, &thresholds),
        Err(PipeIntegrityError::InvalidObservationMetric)
    );

    let mut neg_unc = sample_observation(2, 0.8, 10.0, 0.5, 5.0);
    neg_unc.uncertainty_m = -0.1;
    assert_eq!(
        evaluate_leak_integrity(&neg_unc, &thresholds),
        Err(PipeIntegrityError::InvalidObservationMetric)
    );

    let mut bad_coh = sample_observation(3, 1.05, 10.0, 0.5, 5.0);
    bad_coh.peak_coherence = 1.05;
    assert_eq!(
        evaluate_leak_integrity(&bad_coh, &thresholds),
        Err(PipeIntegrityError::InvalidObservationMetric)
    );

    let mut inf_rate = sample_observation(4, 0.8, 10.0, 0.5, f64::INFINITY);
    inf_rate.estimated_leak_rate_lpm = f64::INFINITY;
    assert_eq!(
        evaluate_leak_integrity(&inf_rate, &thresholds),
        Err(PipeIntegrityError::InvalidObservationMetric)
    );
}

#[test]
fn csv_export_utf8_headers_and_column_alignment() {
    let mut model = PipeLeakIntegrityModel::default_municipal_patrol();
    model.thresholds = sample_thresholds();
    assert!(
        model
            .upsert_event(sample_observation(101, 0.82, 10.5, 0.5, 4.0))
            .is_ok()
    );
    assert!(
        model
            .upsert_event(sample_observation(102, 0.91, 13.0, 2.0, 16.0))
            .is_ok()
    );

    let csv_res = export_pipe_dispatch_csv(&model);
    assert!(csv_res.is_ok());
    if let Ok(csv) = csv_res {
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(
            lines[0],
            "事件编号,管段名称,定位里程_米,不确定度_米,相干度,峰旁瓣比_分贝,估算漏量_升每分,响应时限_小时,处置等级"
        );
        for line in &lines {
            assert_eq!(line.split(',').count(), 9);
        }
        assert!(lines[1].ends_with(",72,计划复核"));
        assert!(lines[2].ends_with(",2,应急隔离"));
    }
}

#[test]
fn csv_field_escaping_preserves_column_count() {
    let mut model = PipeLeakIntegrityModel::default_municipal_patrol();
    model.thresholds = sample_thresholds();
    let mut obs = sample_observation(201, 0.88, 12.0, 0.5, 18.0);
    obs.corridor_segment_zh = String::from("东区,主干\"甲\"段");
    assert!(model.upsert_event(obs).is_ok());

    let csv_res = export_pipe_dispatch_csv(&model);
    assert!(csv_res.is_ok());
    if let Ok(csv) = csv_res {
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[1].contains("\"东区,主干\"\"甲\"\"段\""));
    }
}

#[test]
fn fnv1a_64_codec_roundtrip_and_tamper() {
    assert_eq!(PIPE_INTEGRITY_EXTRA_KEY, "pipe_leak_integrity_model_v1");
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);

    let mut events = BTreeMap::new();
    events.insert(1, sample_observation(1, 0.86, 11.4, 0.7, 8.2));
    events.insert(2, sample_observation(2, 0.92, 14.1, 1.9, 20.5));
    let mut model = PipeLeakIntegrityModel {
        schema_version: 1,
        patrol_batch_code: String::from("城区管网夜巡批次"),
        standard: IntegrityStandardProfile::Api1130LongHaulLiquid,
        thresholds: sample_thresholds(),
        events,
        checksum_fnv1a_64: 0,
    };

    let digest = model.recompute_checksum();
    assert!(digest.is_ok());
    assert!(model.verify_checksum().is_ok());

    let encoded = model.to_extra_field_json();
    assert!(encoded.is_ok());
    if let Ok(payload) = encoded {
        let decoded = PipeLeakIntegrityModel::from_extra_field_json(&payload);
        assert!(decoded.is_ok());
        if let Ok(restored) = decoded {
            assert_eq!(restored, model);
        }

        let tampered = payload.replace("城区管网夜巡批次", "城区管网误改批次");
        assert_ne!(tampered, payload);
        let tamper_res = PipeLeakIntegrityModel::from_extra_field_json(&tampered);
        assert!(matches!(
            tamper_res,
            Err(PipeIntegrityError::ChecksumMismatch { .. })
        ));
    }
}

#[test]
fn batch_validation_capacity_and_risk_ranking() {
    let mut empty_batch = PipeLeakIntegrityModel::default_municipal_patrol();
    empty_batch.patrol_batch_code = String::from("   ");
    assert_eq!(
        empty_batch.validate(),
        Err(PipeIntegrityError::EmptyPatrolBatchCode)
    );

    let mut capped = PipeLeakIntegrityModel::default_municipal_patrol();
    capped.thresholds = sample_thresholds();
    for id in 1..=(MAX_LEAK_DISPATCH_RECORDS as u64) {
        assert!(
            capped
                .upsert_event(sample_observation(id, 0.85, 10.0, 0.4, 3.0))
                .is_ok()
        );
    }
    assert_eq!(
        capped.upsert_event(sample_observation(999, 0.85, 10.0, 0.4, 3.0)),
        Err(PipeIntegrityError::EventCapacityExceeded)
    );

    let mut ranked_model = PipeLeakIntegrityModel::default_municipal_patrol();
    ranked_model.thresholds = sample_thresholds();
    assert!(
        ranked_model
            .upsert_event(sample_observation(1, 0.85, 10.0, 0.4, 1.0))
            .is_ok()
    );
    assert!(
        ranked_model
            .upsert_event(sample_observation(2, 0.85, 10.0, 0.4, 22.0))
            .is_ok()
    );
    assert!(
        ranked_model
            .upsert_event(sample_observation(3, 0.85, 10.0, 2.0, 15.0))
            .is_ok()
    );
    let updated = ranked_model.update_review_status(
        3,
        DispatchReviewStatus::ValveIsolated,
        String::from("现场已完成紧急关阀"),
    );
    assert_eq!(updated, Ok(true));
    assert_eq!(
        review_status_label_zh(DispatchReviewStatus::ValveIsolated),
        "已关阀隔离"
    );

    let ranked = rank_assessments_by_risk(&ranked_model);
    assert!(ranked.is_ok());
    if let Ok(list) = ranked {
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].event_id, 3);
        assert_eq!(list[1].event_id, 2);
        assert_eq!(list[2].event_id, 1);
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("pipe_leak_integrity_model");
    let entries = fs::read_dir(&dir);
    assert!(entries.is_ok());

    let line_comment = ["/", "/"].concat();
    let block_open = ["/", "*"].concat();
    let block_close = ["*", "/"].concat();
    let kw_unsafe = ["un", "safe"].concat();
    let kw_extern = ["ex", "tern"].concat();
    let ty_hashmap = ["Hash", "Map"].concat();
    let ty_hashset = ["Hash", "Set"].concat();
    let call_unwrap = ["un", "wrap("].concat();
    let call_expect = ["ex", "pect("].concat();
    let mac_panic = ["pan", "ic!("].concat();
    let mac_todo = ["to", "do!("].concat();
    let mac_unimpl = ["unimple", "mented!("].concat();
    let kw_gen = ["g", "en"].concat();
    let color_rgba = ["Draw2dColor::", "Rgba"].concat();

    let forbidden_substrings = [
        line_comment,
        block_open,
        block_close,
        ty_hashmap,
        ty_hashset,
        call_unwrap,
        call_expect,
        mac_panic,
        mac_todo,
        mac_unimpl,
        color_rgba,
    ];
    let forbidden_words = [kw_unsafe, kw_extern, kw_gen];

    let mut inspected = 0usize;
    if let Ok(read_dir) = entries {
        for item in read_dir.flatten() {
            let path = item.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
                continue;
            }
            inspected += 1;
            let content = fs::read_to_string(&path);
            assert!(content.is_ok());
            if let Ok(text) = content {
                for token in &forbidden_substrings {
                    assert!(
                        !text.contains(token.as_str()),
                        "forbidden token detected in {}: {}",
                        path.display(),
                        token
                    );
                }
                for word in &forbidden_words {
                    assert!(
                        !has_standalone_word(&text, word.as_str()),
                        "forbidden word detected in {}: {}",
                        path.display(),
                        word
                    );
                }
            }
        }
    }
    assert!(inspected >= 5);
}
