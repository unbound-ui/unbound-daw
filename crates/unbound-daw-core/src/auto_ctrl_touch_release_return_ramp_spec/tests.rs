use super::*;

fn default_config(curve: ReturnCurveKind) -> ReturnRampConfig {
    ReturnRampConfig {
        return_ms: 200.0,
        curve,
        max_jump_delta: 0.25,
        continuity_epsilon: 1e-6,
    }
}

fn flat_track(value: f64) -> Result<UnderlyingTrack, ReturnRampError> {
    UnderlyingTrack::new(vec![
        TrackPoint {
            time_ms: 0.0,
            value,
        },
        TrackPoint {
            time_ms: 2_000.0,
            value,
        },
    ])
}

#[test]
fn config_duration_bounds_validate_correctly() {
    let valid_low = ReturnRampConfig {
        return_ms: 1.0,
        curve: ReturnCurveKind::Linear,
        max_jump_delta: 0.5,
        continuity_epsilon: 1e-6,
    };
    assert!(valid_low.validate().is_ok());

    let valid_high = ReturnRampConfig {
        return_ms: 10_000.0,
        curve: ReturnCurveKind::SmootherStep,
        max_jump_delta: 1.0,
        continuity_epsilon: 0.0,
    };
    assert!(valid_high.validate().is_ok());

    let too_short = ReturnRampConfig {
        return_ms: 0.5,
        curve: ReturnCurveKind::Linear,
        max_jump_delta: 0.5,
        continuity_epsilon: 1e-6,
    };
    let err_short = too_short.validate();
    assert!(matches!(
        err_short,
        Err(ReturnRampError::DurationOutOfRange { .. })
    ));
    if let Err(e) = err_short {
        assert!(e.to_string().contains("回落时长超出允许边界"));
    }

    let too_long = ReturnRampConfig {
        return_ms: 10_001.0,
        curve: ReturnCurveKind::SmoothStep,
        max_jump_delta: 0.5,
        continuity_epsilon: 1e-6,
    };
    assert!(matches!(
        too_long.validate(),
        Err(ReturnRampError::DurationOutOfRange { .. })
    ));

    let nan_dur = ReturnRampConfig {
        return_ms: f64::NAN,
        curve: ReturnCurveKind::Linear,
        max_jump_delta: 0.5,
        continuity_epsilon: 1e-6,
    };
    assert!(matches!(
        nan_dur.validate(),
        Err(ReturnRampError::InvalidDuration { .. })
    ));
}

#[test]
fn linear_and_s_curves_interpolate_with_expected_weights() {
    let linear_q = eval_curve_weight(ReturnCurveKind::Linear, 0.25);
    assert_eq!(linear_q, Ok(0.25));

    let smooth_q = eval_curve_weight(ReturnCurveKind::SmoothStep, 0.25);
    if let Ok(w) = smooth_q {
        assert!((w - 0.15625).abs() < 1e-9);
    } else {
        assert!(false);
    }

    let smoother_mid = eval_curve_weight(ReturnCurveKind::SmootherStep, 0.5);
    if let Ok(w) = smoother_mid {
        assert!((w - 0.5).abs() < 1e-9);
    } else {
        assert!(false);
    }

    let smoother_q = eval_curve_weight(ReturnCurveKind::SmootherStep, 0.25);
    if let Ok(w) = smoother_q {
        assert!(w < 0.15625);
        assert!(w > 0.0);
    } else {
        assert!(false);
    }

    assert!(matches!(
        eval_curve_weight(ReturnCurveKind::Linear, 1.2),
        Err(ReturnRampError::ValueOutOfRange { .. })
    ));
}

#[test]
fn ramp_tracks_moving_underlying_lane_dynamically() {
    let track_res = UnderlyingTrack::new(vec![
        TrackPoint {
            time_ms: 0.0,
            value: 0.2,
        },
        TrackPoint {
            time_ms: 400.0,
            value: 0.6,
        },
    ]);
    let track = match track_res {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let config = default_config(ReturnCurveKind::Linear);
    let ramp = match ActiveReturnRamp::new(100.0, 0.9, &config) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mid_underlying = match track.sample_at(200.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!((mid_underlying - 0.4).abs() < 1e-9);

    let mid_out = match ramp.evaluate_at(200.0, mid_underlying) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!((mid_out - 0.65).abs() < 1e-9);

    let end_underlying = match track.sample_at(300.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!((end_underlying - 0.5).abs() < 1e-9);

    let end_out = match ramp.evaluate_at(300.0, end_underlying) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!((end_out - 0.5).abs() < 1e-9);
}

#[test]
fn retouch_interrupt_captures_current_ramp_value_without_jump() {
    let track = match flat_track(0.2) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let config = default_config(ReturnCurveKind::Linear);
    let mut lane = match TouchReturnLane::new(String::from("volume"), config) {
        Ok(l) => l,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert!(lane.touch_start(0.0, 0.8).is_ok());
    assert!(lane.touch_move(50.0, 0.9).is_ok());
    assert!(lane.touch_release(100.0).is_ok());

    let pre_interrupt = match lane.evaluate(200.0, &track) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!((pre_interrupt - 0.55).abs() < 1e-9);

    let captured = match lane.retouch_interrupt(200.0, &track) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!((captured - pre_interrupt).abs() < 1e-12);
    assert!(matches!(lane.state(), TouchLaneState::Holding { .. }));

    let held = match lane.evaluate(250.0, &track) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!((held - captured).abs() < 1e-12);

    assert!(lane.touch_release(300.0).is_ok());
    let final_out = match lane.evaluate(500.0, &track) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!((final_out - 0.2).abs() < 1e-9);
    assert_eq!(lane.state(), TouchLaneState::Following);
    assert_eq!(lane.events().len(), 6);
}

#[test]
fn continuity_verifier_passes_smooth_ramp_and_detects_step_jump() {
    let track = match flat_track(0.1) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let smooth_cfg = ReturnRampConfig {
        return_ms: 200.0,
        curve: ReturnCurveKind::SmoothStep,
        max_jump_delta: 0.2,
        continuity_epsilon: 1e-6,
    };
    let ramp = match ActiveReturnRamp::new(0.0, 0.9, &smooth_cfg) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let dense_samples = vec![0.0, 25.0, 50.0, 75.0, 100.0, 125.0, 150.0, 175.0, 200.0];
    let report = match verify_ramp_continuity(&ramp, &track, &dense_samples, &smooth_cfg) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(report.sample_count, dense_samples.len());
    assert!(report.max_step_delta <= smooth_cfg.max_jump_delta);
    assert!((report.start_value - 0.9).abs() < 1e-9);
    assert!((report.end_value - 0.1).abs() < 1e-9);

    let strict_cfg = ReturnRampConfig {
        return_ms: 200.0,
        curve: ReturnCurveKind::SmoothStep,
        max_jump_delta: 0.05,
        continuity_epsilon: 1e-6,
    };
    let sparse_samples = vec![0.0, 100.0, 200.0];
    let jump_err = verify_ramp_continuity(&ramp, &track, &sparse_samples, &strict_cfg);
    assert!(matches!(
        jump_err,
        Err(ReturnRampError::StepJumpExceeded { .. })
    ));
    if let Err(e) = jump_err {
        assert!(e.to_string().contains("出现超限跳变"));
    }
}

#[test]
fn invalid_timeline_and_state_transitions_return_chinese_errors() {
    let bad_track = UnderlyingTrack::new(vec![
        TrackPoint {
            time_ms: 100.0,
            value: 0.2,
        },
        TrackPoint {
            time_ms: 100.0,
            value: 0.5,
        },
    ]);
    assert!(matches!(
        bad_track,
        Err(ReturnRampError::UnsortedUnderlyingPoint { .. })
    ));

    let empty_track = UnderlyingTrack::new(Vec::new());
    assert!(matches!(
        empty_track,
        Err(ReturnRampError::EmptyUnderlyingTrack)
    ));

    let config = default_config(ReturnCurveKind::SmootherStep);
    assert!(matches!(
        TouchReturnLane::new(String::from("   "), config),
        Err(ReturnRampError::EmptyLaneId)
    ));

    let mut lane = match TouchReturnLane::new(String::from("pan"), config) {
        Ok(l) => l,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let rel_err = lane.touch_release(10.0);
    assert!(matches!(
        rel_err,
        Err(ReturnRampError::InvalidStateTransition { .. })
    ));
    if let Err(e) = rel_err {
        assert!(e.to_string().contains("不允许执行操作"));
    }

    assert!(lane.touch_start(50.0, 0.5).is_ok());
    let mono_err = lane.touch_move(40.0, 0.6);
    assert!(matches!(
        mono_err,
        Err(ReturnRampError::NonMonotonicTimeline { .. })
    ));
}

#[test]
fn batch_audit_aggregates_passed_and_failed_lanes_deterministically() {
    let track = match flat_track(0.25) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let ok_cfg = ReturnRampConfig {
        return_ms: 200.0,
        curve: ReturnCurveKind::SmootherStep,
        max_jump_delta: 0.3,
        continuity_epsilon: 1e-6,
    };
    let fail_cfg = ReturnRampConfig {
        return_ms: 200.0,
        curve: ReturnCurveKind::Linear,
        max_jump_delta: 0.05,
        continuity_epsilon: 1e-6,
    };
    let ok_ramp = match ActiveReturnRamp::new(0.0, 0.75, &ok_cfg) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let fail_ramp = match ActiveReturnRamp::new(0.0, 0.95, &fail_cfg) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut lanes = BTreeMap::new();
    lanes.insert(
        String::from("lane_alpha"),
        (
            ok_ramp,
            track.clone(),
            vec![0.0, 50.0, 100.0, 150.0, 200.0],
            ok_cfg,
        ),
    );
    lanes.insert(
        String::from("lane_beta"),
        (fail_ramp, track, vec![0.0, 100.0, 200.0], fail_cfg),
    );

    let summary = audit_lanes_continuity(&lanes);
    assert_eq!(summary.total_lanes, 2);
    assert!(summary.passed_lanes.contains("lane_alpha"));
    assert!(summary.failed_lanes.contains_key("lane_beta"));
}
