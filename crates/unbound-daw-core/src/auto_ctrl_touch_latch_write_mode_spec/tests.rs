use super::{
    AutomationMode, AutomationPoint, LaneWritePolicy, OverwriteBoundaryMode, OverwriteBoundarySpec,
    ReleaseSlopeCurve, ReleaseSlopeSpec, TouchLatchWriteEngine, TouchLatchWriteError, TouchState,
    evaluate_release_value, is_within_boundary, ms_to_samples, sample_base_curve, validate_policy,
};

fn default_policy(lane_id: &str, mode: AutomationMode) -> LaneWritePolicy {
    LaneWritePolicy {
        lane_id: lane_id.to_string(),
        mode,
        sample_rate_hz: 48_000,
        release_slope: ReleaseSlopeSpec {
            curve: ReleaseSlopeCurve::Linear,
            return_time_ms: 200,
            max_slope_per_sec: 10.0,
            snap_epsilon: 0.001,
        },
        boundary: OverwriteBoundarySpec {
            mode: OverwriteBoundaryMode::HardCut,
            punch_start_sample: None,
            punch_end_sample: None,
            guard_samples: 0,
            preserve_outside_punch: true,
        },
        auto_safe_after_write_pass: true,
    }
}

fn flat_curve(value: f64) -> Vec<AutomationPoint> {
    vec![
        AutomationPoint {
            sample_pos: 0,
            value,
        },
        AutomationPoint {
            sample_pos: 100_000,
            value,
        },
    ]
}

#[test]
fn test_mode_labels_and_capabilities() {
    assert_eq!(AutomationMode::Read.label_zh(), "读取");
    assert_eq!(AutomationMode::Touch.label_zh(), "触碰");
    assert_eq!(AutomationMode::Latch.label_zh(), "锁存");
    assert_eq!(AutomationMode::Write.label_zh(), "写入");

    assert!(!AutomationMode::Read.allows_takeover());
    assert!(AutomationMode::Touch.allows_takeover());
    assert!(AutomationMode::Latch.allows_takeover());
    assert!(AutomationMode::Write.allows_takeover());

    assert!(!AutomationMode::Read.writes_without_touch());
    assert!(!AutomationMode::Touch.writes_without_touch());
    assert!(!AutomationMode::Latch.writes_without_touch());
    assert!(AutomationMode::Write.writes_without_touch());
}

#[test]
fn test_read_mode_never_writes_on_touch() -> Result<(), TouchLatchWriteError> {
    let mut engine = TouchLatchWriteEngine::new();
    engine.register_lane(
        default_policy("vol_1", AutomationMode::Read),
        flat_curve(0.4),
    )?;
    engine.begin_transport_pass(0);

    let decision = engine.touch_down("vol_1", 1_000, 0.9)?;
    assert!(!decision.is_writing);
    assert!(!decision.emit_point);
    assert!((decision.output_value - 0.4).abs() < 1e-9);
    assert_eq!(decision.next_state, TouchState::Idle);
    Ok(())
}

#[test]
fn test_touch_mode_takeover_and_linear_release_slope() -> Result<(), TouchLatchWriteError> {
    let mut engine = TouchLatchWriteEngine::new();
    engine.register_lane(
        default_policy("vol_2", AutomationMode::Touch),
        flat_curve(0.2),
    )?;
    engine.begin_transport_pass(0);

    let down = engine.touch_down("vol_2", 1_000, 0.8)?;
    assert!(down.is_writing);
    assert!((down.output_value - 0.8).abs() < 1e-9);

    let moved = engine.touch_move("vol_2", 2_000, 0.6)?;
    assert!(moved.is_writing);
    assert!((moved.output_value - 0.6).abs() < 1e-9);

    let up = engine.touch_up("vol_2", 4_000, 0.6)?;
    assert!(up.is_writing);
    assert!(matches!(up.next_state, TouchState::Releasing { .. }));

    let return_samples = ms_to_samples(200, 48_000);
    assert_eq!(return_samples, 9_600);

    let mid = engine.advance_sample("vol_2", 4_000 + return_samples / 2)?;
    assert!(mid.is_writing);
    assert!((mid.output_value - 0.4).abs() < 1e-6);

    let done = engine.advance_sample("vol_2", 4_000 + return_samples)?;
    assert!(!done.is_writing);
    assert_eq!(done.next_state, TouchState::Idle);
    assert!((done.output_value - 0.2).abs() < 1e-9);
    Ok(())
}

#[test]
fn test_latch_mode_holds_after_release_until_transport_stop() -> Result<(), TouchLatchWriteError> {
    let mut engine = TouchLatchWriteEngine::new();
    engine.register_lane(
        default_policy("pan_1", AutomationMode::Latch),
        flat_curve(0.5),
    )?;
    engine.begin_transport_pass(0);

    engine.touch_down("pan_1", 500, 0.85)?;
    let up = engine.touch_up("pan_1", 1_500, 0.85)?;
    assert!(up.is_writing);
    assert!(matches!(
        up.next_state,
        TouchState::Latched {
            latch_start_sample: 1_500,
            ..
        }
    ));

    let hold = engine.advance_sample("pan_1", 25_000)?;
    assert!(hold.is_writing);
    assert!((hold.output_value - 0.85).abs() < 1e-9);

    let transitions = engine.end_transport_pass();
    assert!(transitions.is_empty());
    assert_eq!(engine.lane_state("pan_1"), Some(&TouchState::Idle));

    let segments =
        engine
            .recorded_segments("pan_1")
            .ok_or_else(|| TouchLatchWriteError::LaneNotFound {
                lane_id: "pan_1".to_string(),
            })?;
    assert_eq!(segments.len(), 1);
    assert_eq!(segments[0].start_sample, 500);
    assert_eq!(segments[0].end_sample, 25_000);
    Ok(())
}

#[test]
fn test_write_mode_auto_safe_downgrades_to_touch() -> Result<(), TouchLatchWriteError> {
    let mut engine = TouchLatchWriteEngine::new();
    engine.register_lane(
        default_policy("send_1", AutomationMode::Write),
        flat_curve(0.3),
    )?;
    engine.begin_transport_pass(1_000);

    let adv = engine.advance_sample("send_1", 2_000)?;
    assert!(adv.is_writing);
    assert!((adv.output_value - 0.3).abs() < 1e-9);

    let transitions = engine.end_transport_pass();
    assert_eq!(transitions.get("send_1"), Some(&AutomationMode::Touch));
    let policy =
        engine
            .lane_policy("send_1")
            .ok_or_else(|| TouchLatchWriteError::LaneNotFound {
                lane_id: "send_1".to_string(),
            })?;
    assert_eq!(policy.mode, AutomationMode::Touch);
    Ok(())
}

#[test]
fn test_release_slope_curves_and_max_slope_clamp() -> Result<(), TouchLatchWriteError> {
    let exp_spec = ReleaseSlopeSpec {
        curve: ReleaseSlopeCurve::Exponential,
        return_time_ms: 1000,
        max_slope_per_sec: 10.0,
        snap_epsilon: 0.0005,
    };
    let (exp_val, exp_done) = evaluate_release_value(&exp_spec, 48_000, 0, 1.0, 12_000, 0.0)?;
    assert!(!exp_done);
    assert!(exp_val < 0.5);

    let s_spec = ReleaseSlopeSpec {
        curve: ReleaseSlopeCurve::SCurve,
        return_time_ms: 1000,
        max_slope_per_sec: 10.0,
        snap_epsilon: 0.0005,
    };
    let (s_half, s_done) = evaluate_release_value(&s_spec, 48_000, 0, 1.0, 24_000, 0.0)?;
    assert!(!s_done);
    assert!((s_half - 0.5).abs() < 1e-6);

    let clamped_spec = ReleaseSlopeSpec {
        curve: ReleaseSlopeCurve::Linear,
        return_time_ms: 1000,
        max_slope_per_sec: 0.2,
        snap_epsilon: 0.0005,
    };
    let (clamped_val, clamped_done) =
        evaluate_release_value(&clamped_spec, 48_000, 0, 1.0, 24_000, 0.0)?;
    assert!(!clamped_done);
    assert!((clamped_val - 0.9).abs() < 1e-6);
    Ok(())
}

#[test]
fn test_punch_in_out_boundary_preserves_outside_points() -> Result<(), TouchLatchWriteError> {
    let mut policy = default_policy("eq_gain", AutomationMode::Touch);
    policy.boundary = OverwriteBoundarySpec {
        mode: OverwriteBoundaryMode::PunchInOut,
        punch_start_sample: Some(1_000),
        punch_end_sample: Some(5_000),
        guard_samples: 0,
        preserve_outside_punch: true,
    };
    let base_curve = vec![
        AutomationPoint {
            sample_pos: 0,
            value: 0.1,
        },
        AutomationPoint {
            sample_pos: 2_000,
            value: 0.2,
        },
        AutomationPoint {
            sample_pos: 8_000,
            value: 0.3,
        },
    ];

    assert!(!is_within_boundary(&policy.boundary, 999));
    assert!(is_within_boundary(&policy.boundary, 1_000));
    assert!(is_within_boundary(&policy.boundary, 5_000));
    assert!(!is_within_boundary(&policy.boundary, 5_001));

    let mut engine = TouchLatchWriteEngine::new();
    engine.register_lane(policy, base_curve)?;
    engine.begin_transport_pass(0);

    let before = engine.touch_down("eq_gain", 500, 0.9)?;
    assert!(!before.is_writing);
    assert!(before.reached_boundary);

    let inside = engine.touch_down("eq_gain", 2_000, 0.9)?;
    assert!(inside.is_writing);
    assert!(!inside.reached_boundary);

    let out = engine.touch_move("eq_gain", 6_000, 0.7)?;
    assert!(!out.is_writing);
    assert!(out.reached_boundary);

    engine.end_transport_pass();
    let merged = engine.apply_recorded_overwrites("eq_gain")?;
    assert_eq!(merged.len(), 3);
    assert!((merged[0].value - 0.1).abs() < 1e-9);
    assert!((merged[1].value - 0.9).abs() < 1e-9);
    assert!((merged[2].value - 0.3).abs() < 1e-9);
    Ok(())
}

#[test]
fn test_detect_boundary_overlaps_and_validation_errors() -> Result<(), TouchLatchWriteError> {
    let mut bad_policy = default_policy("", AutomationMode::Touch);
    assert_eq!(
        validate_policy(&bad_policy),
        Err(TouchLatchWriteError::EmptyLaneId)
    );

    bad_policy.lane_id = "ok_lane".to_string();
    bad_policy.sample_rate_hz = 1_000;
    assert!(matches!(
        validate_policy(&bad_policy),
        Err(TouchLatchWriteError::InvalidSampleRate { .. })
    ));

    bad_policy.sample_rate_hz = 48_000;
    bad_policy.boundary.mode = OverwriteBoundaryMode::PunchInOut;
    bad_policy.boundary.punch_start_sample = Some(5_000);
    bad_policy.boundary.punch_end_sample = Some(2_000);
    assert!(matches!(
        validate_policy(&bad_policy),
        Err(TouchLatchWriteError::PunchRangeMismatch { .. })
    ));

    let err_msg = TouchLatchWriteError::TransportStopped.to_string();
    assert!(err_msg.contains("走带处于停止状态"));

    let curve = vec![
        AutomationPoint {
            sample_pos: 0,
            value: 0.0,
        },
        AutomationPoint {
            sample_pos: 1_000,
            value: 1.0,
        },
    ];
    assert!((sample_base_curve(&curve, 500) - 0.5).abs() < 1e-9);

    let mut engine = TouchLatchWriteEngine::new();
    engine.register_lane(default_policy("comp_thr", AutomationMode::Latch), curve)?;
    engine.begin_transport_pass(0);
    engine.touch_down("comp_thr", 1_000, 0.7)?;
    engine.advance_sample("comp_thr", 3_000)?;
    engine.end_transport_pass();

    engine.begin_transport_pass(0);
    engine.touch_down("comp_thr", 2_000, 0.4)?;
    engine.advance_sample("comp_thr", 4_000)?;
    engine.end_transport_pass();

    let overlaps = engine.detect_boundary_overlaps("comp_thr")?;
    assert_eq!(overlaps.len(), 1);
    assert!(overlaps.contains(&(2_000, 3_000)));
    Ok(())
}
