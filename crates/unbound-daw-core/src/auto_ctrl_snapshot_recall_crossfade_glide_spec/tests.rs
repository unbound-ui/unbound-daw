use super::{
    CrossfadeConfig, GlideCurveShape, MixerSnapshot, ParameterDescriptor, ParameterDomain,
    ParameterRecallPolicy, RetargetPolicy, SnapshotCrossfadeError, SnapshotRecallCrossfadeEngine,
    SnapshotScopeMode, TransitionPhase, equal_power_gains, evaluate_cubic_bezier,
    evaluate_curve_shape, interpolate_domain_value, ms_to_samples, validate_config,
};
use std::collections::{BTreeMap, BTreeSet};

fn make_linear_param(
    id: &str,
    group: &str,
    min_v: f64,
    max_v: f64,
    default_v: f64,
) -> ParameterDescriptor {
    ParameterDescriptor {
        id: id.to_string(),
        group: group.to_string(),
        domain: ParameterDomain::Linear,
        min_value: min_v,
        max_value: max_v,
        default_value: default_v,
        step_size: None,
        policy: ParameterRecallPolicy::default(),
    }
}

fn make_engine() -> Result<SnapshotRecallCrossfadeEngine, SnapshotCrossfadeError> {
    let mut engine = SnapshotRecallCrossfadeEngine::new(CrossfadeConfig::default())?;
    engine.register_parameter(make_linear_param("ch1.fader", "drums", 0.0, 1.0, 0.2))?;
    engine.register_parameter(ParameterDescriptor {
        id: "ch1.gain_db".to_string(),
        group: "drums".to_string(),
        domain: ParameterDomain::Decibel,
        min_value: -60.0,
        max_value: 12.0,
        default_value: -6.0,
        step_size: None,
        policy: ParameterRecallPolicy::default(),
    })?;
    engine.register_parameter(ParameterDescriptor {
        id: "ch1.eq_freq".to_string(),
        group: "eq".to_string(),
        domain: ParameterDomain::FrequencyLog,
        min_value: 20.0,
        max_value: 20_000.0,
        default_value: 100.0,
        step_size: None,
        policy: ParameterRecallPolicy::default(),
    })?;
    engine.register_parameter(ParameterDescriptor {
        id: "ch1.mute".to_string(),
        group: "drums".to_string(),
        domain: ParameterDomain::BooleanToggle,
        min_value: 0.0,
        max_value: 1.0,
        default_value: 0.0,
        step_size: Some(1.0),
        policy: ParameterRecallPolicy::default(),
    })?;
    Ok(engine)
}

#[test]
fn test_validate_config_rejects_bad_inputs() {
    let bad_sr = CrossfadeConfig {
        sample_rate_hz: 0.0,
        ..CrossfadeConfig::default()
    };
    assert!(matches!(
        validate_config(&bad_sr),
        Err(SnapshotCrossfadeError::InvalidSampleRate(_))
    ));

    let bad_dur = CrossfadeConfig {
        default_duration_ms: 999_999.0,
        ..CrossfadeConfig::default()
    };
    assert!(matches!(
        validate_config(&bad_dur),
        Err(SnapshotCrossfadeError::InvalidDuration(_))
    ));

    let bad_thresh = CrossfadeConfig {
        discrete_switch_threshold: 1.5,
        ..CrossfadeConfig::default()
    };
    assert!(matches!(
        validate_config(&bad_thresh),
        Err(SnapshotCrossfadeError::InvalidConfig(_))
    ));
}

#[test]
fn test_chinese_error_messages() {
    let err = SnapshotCrossfadeError::SnapshotNotFound("verse_a".to_string());
    let msg = err.to_string();
    assert!(msg.contains("未找到混音快照"));
    assert!(msg.contains("verse_a"));
    assert!(
        SnapshotCrossfadeError::EmptySnapshotId
            .to_string()
            .contains("不能为空")
    );
}

#[test]
fn test_equal_power_conservation() -> Result<(), SnapshotCrossfadeError> {
    for i in 0..=100 {
        let t = (i as f64) / 100.0;
        let gains = equal_power_gains(t)?;
        assert!((gains.power_sum - 1.0).abs() < 1e-12);
        assert!(gains.fade_out_gain >= 0.0 && gains.fade_out_gain <= 1.0);
        assert!(gains.fade_in_gain >= 0.0 && gains.fade_in_gain <= 1.0);
    }
    Ok(())
}

#[test]
fn test_curve_shapes_and_bezier_endpoints() -> Result<(), SnapshotCrossfadeError> {
    let curves = [
        GlideCurveShape::Linear,
        GlideCurveShape::EqualPower,
        GlideCurveShape::SCurveSmoothstep,
        GlideCurveShape::SCurveSmootherstep,
        GlideCurveShape::ExponentialIn,
        GlideCurveShape::ExponentialOut,
        GlideCurveShape::Logarithmic,
        GlideCurveShape::CustomBezier {
            x1: 0.42,
            y1: 0.0,
            x2: 0.58,
            y2: 1.0,
        },
    ];
    for curve in curves {
        let start = evaluate_curve_shape(curve, 0.0)?;
        let mid = evaluate_curve_shape(curve, 0.5)?;
        let end = evaluate_curve_shape(curve, 1.0)?;
        assert!(start.abs() < 1e-6);
        assert!((0.0..=1.0).contains(&mid));
        assert!((end - 1.0).abs() < 1e-6);
    }
    assert_eq!(
        evaluate_curve_shape(GlideCurveShape::StepAtMidpoint, 0.49)?,
        0.0
    );
    assert_eq!(
        evaluate_curve_shape(GlideCurveShape::StepAtMidpoint, 0.50)?,
        1.0
    );
    assert!(evaluate_cubic_bezier(1.2, 0.0, 0.5, 1.0, 0.5).is_err());
    Ok(())
}

#[test]
fn test_domain_interpolation_log_and_db() -> Result<(), SnapshotCrossfadeError> {
    let freq_mid = interpolate_domain_value(
        ParameterDomain::FrequencyLog,
        100.0,
        10_000.0,
        0.5,
        0.5,
        20.0,
        20_000.0,
        None,
    )?;
    assert!((freq_mid - 1_000.0).abs() < 1e-6);

    let db_mid = interpolate_domain_value(
        ParameterDomain::Decibel,
        -20.0,
        0.0,
        0.5,
        0.5,
        -60.0,
        12.0,
        None,
    )?;
    assert!(db_mid > -10.0 && db_mid < 0.0);

    let bool_low = interpolate_domain_value(
        ParameterDomain::BooleanToggle,
        0.0,
        1.0,
        0.4,
        0.5,
        0.0,
        1.0,
        Some(1.0),
    )?;
    let bool_high = interpolate_domain_value(
        ParameterDomain::BooleanToggle,
        0.0,
        1.0,
        0.6,
        0.5,
        0.0,
        1.0,
        Some(1.0),
    )?;
    assert_eq!(bool_low, 0.0);
    assert_eq!(bool_high, 1.0);
    Ok(())
}

#[test]
fn test_ms_to_samples_and_recall_lifecycle() -> Result<(), SnapshotCrossfadeError> {
    assert_eq!(ms_to_samples(100.0, 48_000.0)?, 4_800);
    let mut engine = make_engine()?;
    engine.capture_snapshot("s1".to_string(), "主歌".to_string(), BTreeSet::new())?;

    let mut s2_vals = BTreeMap::new();
    s2_vals.insert("ch1.fader".to_string(), 1.0);
    s2_vals.insert("ch1.gain_db".to_string(), 0.0);
    s2_vals.insert("ch1.eq_freq".to_string(), 10_000.0);
    s2_vals.insert("ch1.mute".to_string(), 1.0);
    engine.store_snapshot(MixerSnapshot {
        id: "s2".to_string(),
        name: "副歌".to_string(),
        values: s2_vals,
        tags: BTreeSet::new(),
        default_glide_ms: Some(100.0),
        default_curve: Some(GlideCurveShape::Linear),
    })?;

    let report = engine.trigger_recall("s2", None, None, None)?;
    assert_eq!(report.started_glides, 4);
    assert_eq!(report.effective_duration_samples, 4_800);
    assert!(!report.queued);

    let mid = engine.advance_frames(2_400)?;
    assert_eq!(mid.phase_after, TransitionPhase::Gliding);
    let fader_mid = engine.current_value("ch1.fader")?;
    assert!((fader_mid - 0.6).abs() < 1e-6);

    let done = engine.advance_frames(2_400)?;
    assert_eq!(done.phase_after, TransitionPhase::Completed);
    assert!((engine.current_value("ch1.fader")? - 1.0).abs() < 1e-9);
    assert!((engine.current_value("ch1.eq_freq")? - 10_000.0).abs() < 1e-6);
    assert_eq!(engine.current_value("ch1.mute")?, 1.0);
    assert_eq!(engine.audit_metrics().total_completed_transitions, 1);
    Ok(())
}

#[test]
fn test_recall_safe_and_diff_report() -> Result<(), SnapshotCrossfadeError> {
    let mut engine = make_engine()?;
    engine.set_recall_safe("ch1.mute", true)?;
    engine.capture_snapshot("a".to_string(), "快照A".to_string(), BTreeSet::new())?;

    let mut b_vals = BTreeMap::new();
    b_vals.insert("ch1.fader".to_string(), 0.9);
    b_vals.insert("ch1.mute".to_string(), 1.0);
    engine.store_snapshot(MixerSnapshot {
        id: "b".to_string(),
        name: "快照B".to_string(),
        values: b_vals,
        tags: BTreeSet::new(),
        default_glide_ms: Some(50.0),
        default_curve: Some(GlideCurveShape::Linear),
    })?;

    let diff = engine.diff_snapshots("a", "b")?;
    assert_eq!(diff.changed_count, 2);
    assert_eq!(diff.safe_blocked_count, 1);

    let rep = engine.trigger_recall("b", None, None, None)?;
    assert_eq!(rep.started_glides, 1);
    assert_eq!(rep.skipped_safe, 1);
    engine.advance_frames(5_000)?;
    assert_eq!(engine.current_value("ch1.mute")?, 0.0);
    assert!((engine.current_value("ch1.fader")? - 0.9).abs() < 1e-9);
    Ok(())
}

#[test]
fn test_retarget_crossfade_from_current_and_queue_mode() -> Result<(), SnapshotCrossfadeError> {
    let mut engine = make_engine()?;
    let mut vals_a = BTreeMap::new();
    vals_a.insert("ch1.fader".to_string(), 1.0);
    engine.store_snapshot(MixerSnapshot {
        id: "a".to_string(),
        name: "A".to_string(),
        values: vals_a,
        tags: BTreeSet::new(),
        default_glide_ms: Some(100.0),
        default_curve: Some(GlideCurveShape::Linear),
    })?;
    let mut vals_b = BTreeMap::new();
    vals_b.insert("ch1.fader".to_string(), 0.0);
    engine.store_snapshot(MixerSnapshot {
        id: "b".to_string(),
        name: "B".to_string(),
        values: vals_b,
        tags: BTreeSet::new(),
        default_glide_ms: Some(100.0),
        default_curve: Some(GlideCurveShape::Linear),
    })?;

    engine.trigger_recall("a", None, None, None)?;
    engine.advance_frames(2_400)?;
    let mid_val = engine.current_value("ch1.fader")?;
    assert!((mid_val - 0.6).abs() < 1e-6);

    let retarget = engine.trigger_recall("b", None, None, None)?;
    assert!(retarget.retargeted_from_active);
    let tr = engine.active_transition();
    assert!(tr.is_some());
    if let Some(state) = tr
        && let Some(glide) = state.active_glides.get("ch1.fader")
    {
        assert!((glide.start_value - mid_val).abs() < 1e-9);
    }

    let q_cfg = CrossfadeConfig {
        retarget_policy: RetargetPolicy::QueueAfterCurrent,
        ..CrossfadeConfig::default()
    };
    let mut q_engine = SnapshotRecallCrossfadeEngine::new(q_cfg)?;
    q_engine.register_parameter(make_linear_param("ch1.fader", "drums", 0.0, 1.0, 0.0))?;
    let mut q1 = BTreeMap::new();
    q1.insert("ch1.fader".to_string(), 0.5);
    q_engine.store_snapshot(MixerSnapshot {
        id: "q1".to_string(),
        name: "Q1".to_string(),
        values: q1,
        tags: BTreeSet::new(),
        default_glide_ms: Some(10.0),
        default_curve: Some(GlideCurveShape::Linear),
    })?;
    let mut q2 = BTreeMap::new();
    q2.insert("ch1.fader".to_string(), 1.0);
    q_engine.store_snapshot(MixerSnapshot {
        id: "q2".to_string(),
        name: "Q2".to_string(),
        values: q2,
        tags: BTreeSet::new(),
        default_glide_ms: Some(10.0),
        default_curve: Some(GlideCurveShape::Linear),
    })?;

    q_engine.trigger_recall("q1", None, None, None)?;
    let r2 = q_engine.trigger_recall("q2", None, None, None)?;
    assert!(r2.queued);
    assert_eq!(q_engine.queue_len(), 1);
    let summary = q_engine.advance_frames(480)?;
    assert_eq!(summary.dequeued_next.as_deref(), Some("q2"));
    assert_eq!(q_engine.queue_len(), 0);
    q_engine.advance_frames(480)?;
    assert!((q_engine.current_value("ch1.fader")? - 1.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn test_scope_filtering_and_seek_and_cancel() -> Result<(), SnapshotCrossfadeError> {
    let mut engine = make_engine()?;
    let mut vals = BTreeMap::new();
    vals.insert("ch1.fader".to_string(), 1.0);
    vals.insert("ch1.eq_freq".to_string(), 2_000.0);
    engine.store_snapshot(MixerSnapshot {
        id: "scoped".to_string(),
        name: "局部召回".to_string(),
        values: vals,
        tags: BTreeSet::new(),
        default_glide_ms: Some(100.0),
        default_curve: Some(GlideCurveShape::Linear),
    })?;

    let mut groups = BTreeSet::new();
    groups.insert("eq".to_string());
    let rep = engine.trigger_recall(
        "scoped",
        None,
        None,
        Some(SnapshotScopeMode::OnlyGroups(groups)),
    )?;
    assert_eq!(rep.started_glides, 1);
    let seek_res = engine.seek_normalized(0.5)?;
    assert_eq!(seek_res.phase_after, TransitionPhase::Gliding);
    assert!((engine.current_value("ch1.fader")? - 0.2).abs() < 1e-9);
    assert!(engine.current_value("ch1.eq_freq")? > 100.0);

    let cancelled = engine.cancel_active(true)?;
    assert!(cancelled);
    assert!((engine.current_value("ch1.eq_freq")? - 2_000.0).abs() < 1e-6);
    assert_eq!(engine.audit_metrics().total_cancelled_transitions, 1);
    Ok(())
}

#[test]
fn test_checksum_determinism() -> Result<(), SnapshotCrossfadeError> {
    let mut e1 = make_engine()?;
    let mut e2 = make_engine()?;
    e1.capture_snapshot("s".to_string(), "S".to_string(), BTreeSet::new())?;
    e2.capture_snapshot("s".to_string(), "S".to_string(), BTreeSet::new())?;
    assert_eq!(e1.export_state_checksum(), e2.export_state_checksum());
    Ok(())
}
