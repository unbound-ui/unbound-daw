use std::collections::BTreeMap;

use super::{
    ClipGainBatchRegistry, ClipGainEnvelope, ClipGainEnvelopeError, ClipId, ClipSeverityLevel,
    EnvelopeNodeId, GainCurveKind, GainEnvelopeNode, GainStagePosition, NormalizationMode,
    NormalizationRequest, NormalizationTargetPreset, PreFxClipPolicy, SourcePeakPoint, TrackId,
    apply_normalization_plan, audit_clip_pre_fx, classify_severity, curve_label_zh, db_to_linear,
    default_normalization_request, default_thresholds, linear_to_db, max_clips_per_batch,
    max_nodes_per_clip, normalization_mode_label_zh, plan_clip_normalization, policy_label_zh,
    preset_target_db, severity_label_zh, stage_label_zh, validate_sample_rate, validate_thresholds,
};

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn sample_peaks() -> Vec<SourcePeakPoint> {
    vec![
        SourcePeakPoint {
            tick: 0,
            peak_dbfs: -18.0,
            true_peak_dbtp: Some(-17.8),
            rms_dbfs: Some(-24.0),
        },
        SourcePeakPoint {
            tick: 480,
            peak_dbfs: -9.0,
            true_peak_dbtp: Some(-8.6),
            rms_dbfs: Some(-15.0),
        },
        SourcePeakPoint {
            tick: 960,
            peak_dbfs: -3.0,
            true_peak_dbtp: Some(-2.5),
            rms_dbfs: Some(-11.0),
        },
    ]
}

#[test]
fn db_and_linear_conversion_roundtrip() {
    let cases = [-60.0, -24.0, -6.0, 0.0, 6.0, 12.0];
    for db in cases {
        let lin = db_to_linear(db);
        let back = linear_to_db(lin, -96.0);
        assert!(approx_eq(db, back, 1e-6));
    }
    assert_eq!(db_to_linear(-96.0), 0.0);
    assert_eq!(db_to_linear(f64::NAN), 0.0);
    assert_eq!(linear_to_db(0.0, -90.0), -90.0);
}

#[test]
fn zh_labels_are_non_empty_and_localized() {
    assert_eq!(severity_label_zh(ClipSeverityLevel::Safe), "安全");
    assert_eq!(
        severity_label_zh(ClipSeverityLevel::HeadroomWarning),
        "余量预警"
    );
    assert_eq!(
        severity_label_zh(ClipSeverityLevel::NearClipCritical),
        "临近削波"
    );
    assert_eq!(
        severity_label_zh(ClipSeverityLevel::HardClipOverload),
        "硬削波过载"
    );
    assert_eq!(
        stage_label_zh(GainStagePosition::PreFxClipGain),
        "效果器前片段增益"
    );
    assert_eq!(curve_label_zh(GainCurveKind::SCurve), "S 型平滑");
    assert_eq!(
        normalization_mode_label_zh(NormalizationMode::TruePeakDbTp),
        "真峰值 dBTP"
    );
    assert_eq!(
        policy_label_zh(PreFxClipPolicy::BlockCommitOnOverload),
        "过载时阻止提交"
    );
}

#[test]
fn envelope_validation_rejects_invalid_ranges_and_duplicates() {
    let thresholds = default_thresholds();
    let bad_span = ClipGainEnvelope::new(ClipId(1), TrackId(1), 500, 500, 0.0);
    assert!(matches!(
        bad_span,
        Err(ClipGainEnvelopeError::InvalidClipSpan { .. })
    ));

    let mut env = ClipGainEnvelope::new(ClipId(1), TrackId(2), 0, 1000, 0.0).ok();
    assert!(env.is_some());
    if let Some(ref mut e) = env {
        let out_of_range = GainEnvelopeNode {
            id: EnvelopeNodeId(1),
            tick: 1200,
            gain_db: 0.0,
            curve_out: GainCurveKind::Linear,
            tension: 0.0,
            locked: false,
        };
        assert!(matches!(
            e.upsert_node(out_of_range, &thresholds),
            Err(ClipGainEnvelopeError::NodeTickOutOfRange { .. })
        ));

        let ok_node = GainEnvelopeNode {
            id: EnvelopeNodeId(1),
            tick: 200,
            gain_db: 3.0,
            curve_out: GainCurveKind::Linear,
            tension: 0.0,
            locked: false,
        };
        assert!(e.upsert_node(ok_node, &thresholds).is_ok());

        let dup_id = GainEnvelopeNode {
            id: EnvelopeNodeId(1),
            tick: 400,
            gain_db: 1.0,
            curve_out: GainCurveKind::Linear,
            tension: 0.0,
            locked: false,
        };
        assert!(matches!(
            e.upsert_node(dup_id, &thresholds),
            Err(ClipGainEnvelopeError::DuplicateNodeId(1))
        ));

        let bad_gain = GainEnvelopeNode {
            id: EnvelopeNodeId(2),
            tick: 600,
            gain_db: 30.0,
            curve_out: GainCurveKind::Linear,
            tension: 0.0,
            locked: false,
        };
        assert!(matches!(
            e.upsert_node(bad_gain, &thresholds),
            Err(ClipGainEnvelopeError::GainOutOfRange { .. })
        ));

        let bad_tension = GainEnvelopeNode {
            id: EnvelopeNodeId(3),
            tick: 600,
            gain_db: 0.0,
            curve_out: GainCurveKind::SCurve,
            tension: 1.5,
            locked: false,
        };
        assert!(matches!(
            e.upsert_node(bad_tension, &thresholds),
            Err(ClipGainEnvelopeError::InvalidCurveTension { .. })
        ));
    }
}

#[test]
fn interpolation_curves_and_bypass_behave_deterministically() {
    let thresholds = default_thresholds();
    let mut env = ClipGainEnvelope::new(ClipId(10), TrackId(3), 0, 1000, 2.0).ok();
    if let Some(ref mut e) = env {
        let _ = e.upsert_node(
            GainEnvelopeNode {
                id: EnvelopeNodeId(1),
                tick: 0,
                gain_db: 0.0,
                curve_out: GainCurveKind::Linear,
                tension: 0.0,
                locked: false,
            },
            &thresholds,
        );
        let _ = e.upsert_node(
            GainEnvelopeNode {
                id: EnvelopeNodeId(2),
                tick: 1000,
                gain_db: 10.0,
                curve_out: GainCurveKind::StepHold,
                tension: 0.0,
                locked: false,
            },
            &thresholds,
        );
        assert!(approx_eq(e.evaluate_gain_db_at(0), 2.0, 1e-6));
        assert!(approx_eq(e.evaluate_gain_db_at(500), 7.0, 1e-6));
        assert!(approx_eq(e.evaluate_gain_db_at(1000), 12.0, 1e-6));

        e.bypassed = true;
        assert_eq!(e.evaluate_gain_db_at(500), 0.0);
        assert!(approx_eq(e.evaluate_linear_at(500), 1.0, 1e-6));
    }
}

#[test]
fn pre_fx_audit_detects_warning_critical_and_overload() {
    let thresholds = default_thresholds();
    assert_eq!(
        classify_severity(-10.0, &thresholds),
        ClipSeverityLevel::Safe
    );
    assert_eq!(
        classify_severity(-5.0, &thresholds),
        ClipSeverityLevel::HeadroomWarning
    );
    assert_eq!(
        classify_severity(-0.5, &thresholds),
        ClipSeverityLevel::NearClipCritical
    );
    assert_eq!(
        classify_severity(1.2, &thresholds),
        ClipSeverityLevel::HardClipOverload
    );

    let env = ClipGainEnvelope::new(ClipId(7), TrackId(1), 0, 1200, 4.0);
    assert!(env.is_ok());
    if let Ok(e) = env {
        let report = audit_clip_pre_fx(
            &e,
            &sample_peaks(),
            &thresholds,
            GainStagePosition::PreFxClipGain,
        );
        assert!(report.is_ok());
        if let Ok(r) = report {
            assert_eq!(r.worst_severity, ClipSeverityLevel::HardClipOverload);
            assert_eq!(r.overload_count, 1);
            assert_eq!(r.warning_count, 1);
            assert!(approx_eq(r.max_predicted_pre_fx_db, 1.5, 1e-6));
            assert!(approx_eq(r.recommended_trim_db, -1.5, 1e-6));
            assert_eq!(r.hotspots.len(), 2);
        }
    }
}

#[test]
fn normalization_plan_trims_and_preserves_shape() {
    let thresholds = default_thresholds();
    let env_res = ClipGainEnvelope::new(ClipId(9), TrackId(4), 0, 1200, 0.0);
    assert!(env_res.is_ok());
    if let Ok(mut env) = env_res {
        let _ = env.upsert_node(
            GainEnvelopeNode {
                id: EnvelopeNodeId(1),
                tick: 0,
                gain_db: 0.0,
                curve_out: GainCurveKind::SCurve,
                tension: 0.0,
                locked: false,
            },
            &thresholds,
        );
        let _ = env.upsert_node(
            GainEnvelopeNode {
                id: EnvelopeNodeId(2),
                tick: 960,
                gain_db: 4.0,
                curve_out: GainCurveKind::Linear,
                tension: 0.0,
                locked: false,
            },
            &thresholds,
        );

        let request = NormalizationRequest {
            mode: NormalizationMode::TruePeakDbTp,
            preset: NormalizationTargetPreset::MixHeadroom6,
            target_db: preset_target_db(NormalizationTargetPreset::MixHeadroom6),
            max_boost_db: 12.0,
            max_cut_db: 24.0,
            respect_ceiling_db: 0.0,
            preserve_envelope_shape: true,
            policy: PreFxClipPolicy::AutoTrimToCeiling,
        };
        let plan_res = plan_clip_normalization(&env, &sample_peaks(), &thresholds, &request);
        assert!(plan_res.is_ok());
        if let Ok(plan) = plan_res {
            assert!(approx_eq(plan.measured_db, 1.5, 1e-6));
            assert!(approx_eq(plan.applied_delta_db, -7.5, 1e-6));
            assert!(approx_eq(plan.resulting_peak_db, -6.0, 1e-6));
            let applied = apply_normalization_plan(
                &env,
                &plan,
                &thresholds,
                PreFxClipPolicy::AutoTrimToCeiling,
                true,
            );
            assert!(applied.is_ok());
            if let Ok(updated) = applied {
                assert_eq!(updated.nodes.len(), 2);
                assert!(approx_eq(updated.base_gain_db, -7.5, 1e-6));
            }
        }
    }
}

#[test]
fn normalization_blocks_overload_and_rejects_silence() {
    let thresholds = default_thresholds();
    let env_res = ClipGainEnvelope::new(ClipId(12), TrackId(5), 0, 1000, 0.0);
    assert!(env_res.is_ok());
    if let Ok(env) = env_res {
        let silent_peaks = vec![SourcePeakPoint {
            tick: 100,
            peak_dbfs: -96.0,
            true_peak_dbtp: None,
            rms_dbfs: None,
        }];
        let req = default_normalization_request();
        assert!(matches!(
            plan_clip_normalization(&env, &silent_peaks, &thresholds, &req),
            Err(ClipGainEnvelopeError::SilenceCannotNormalize)
        ));

        let block_req = NormalizationRequest {
            mode: NormalizationMode::PeakDbFs,
            preset: NormalizationTargetPreset::Custom,
            target_db: 3.0,
            max_boost_db: 18.0,
            max_cut_db: 18.0,
            respect_ceiling_db: 0.0,
            preserve_envelope_shape: true,
            policy: PreFxClipPolicy::BlockCommitOnOverload,
        };
        assert!(matches!(
            plan_clip_normalization(&env, &sample_peaks(), &thresholds, &block_req),
            Err(ClipGainEnvelopeError::PolicyBlockedOverload { .. })
        ));
    }
}

#[test]
fn batch_registry_summarizes_and_errors_are_chinese() {
    let thresholds = default_thresholds();
    let mut registry = ClipGainBatchRegistry::new();
    assert!(registry.is_empty());

    let env1 = ClipGainEnvelope::new(ClipId(1), TrackId(1), 0, 1200, -10.0);
    let env2 = ClipGainEnvelope::new(ClipId(2), TrackId(1), 0, 1200, 4.0);
    if let (Ok(e1), Ok(e2)) = (env1, env2) {
        assert!(registry.insert_envelope(e1, &thresholds).is_ok());
        assert!(registry.insert_envelope(e2, &thresholds).is_ok());
        assert_eq!(registry.len(), 2);

        let mut profiles = BTreeMap::new();
        profiles.insert(ClipId(1), sample_peaks());
        profiles.insert(ClipId(2), sample_peaks());
        let summary =
            registry.audit_all(&profiles, &thresholds, GainStagePosition::TrackInsertInput);
        assert!(summary.is_ok());
        if let Ok(s) = summary {
            assert_eq!(s.clip_count, 2);
            assert_eq!(s.safe_count, 1);
            assert_eq!(s.overload_count, 1);
        }
    }

    let err = validate_sample_rate(0);
    assert!(matches!(
        err,
        Err(ClipGainEnvelopeError::InvalidSampleRate(0))
    ));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("采样率"));
    }

    let mut bad_thresholds = thresholds;
    bad_thresholds.warning_db = 2.0;
    assert!(validate_thresholds(&bad_thresholds).is_err());
    assert!(max_nodes_per_clip() > 0);
    assert!(max_clips_per_batch() > 0);
}
