use super::{
    BarGatePhase, BarGateRejectReason, LaunchQuantizeGrid, LaunchRequest, LiveSceneTempoBarGate,
    SceneId, SceneLaunchMode, SceneTempoGateError, SceneTempoGatePlan, SceneTempoGateSpec,
    TempoRampCurve, TempoTransitionSpec, TimeSignature, next_quantized_tick,
};

fn build_sample_plan() -> Result<SceneTempoGatePlan, SceneTempoGateError> {
    let mut plan = SceneTempoGatePlan::new(480, 120.0)?;
    let sig_4_4 = TimeSignature::new(4, 4)?;
    let sig_3_4 = TimeSignature::new(3, 4)?;

    let intro = SceneTempoGateSpec {
        scene_id: SceneId(1),
        name: String::from("开场"),
        signature: sig_4_4,
        quantize_grid: LaunchQuantizeGrid::Bar1,
        tempo_transition: TempoTransitionSpec {
            target_bpm: 120.0,
            ramp_beats: 0.0,
            curve: TempoRampCurve::StepImmediate,
            max_delta_bpm_per_bar: 40.0,
        },
        launch_mode: SceneLaunchMode::QueueAtBoundary,
        follow_scene_id: Some(SceneId(2)),
        max_wait_bars: 4,
        allow_exact_boundary_fire: true,
        require_bar_gate_ack: false,
        locked_for_live_safety: false,
    };

    let chorus = SceneTempoGateSpec {
        scene_id: SceneId(2),
        name: String::from("副歌"),
        signature: sig_4_4,
        quantize_grid: LaunchQuantizeGrid::Bar1,
        tempo_transition: TempoTransitionSpec {
            target_bpm: 132.0,
            ramp_beats: 4.0,
            curve: TempoRampCurve::Linear,
            max_delta_bpm_per_bar: 20.0,
        },
        launch_mode: SceneLaunchMode::QueueAtBoundary,
        follow_scene_id: Some(SceneId(3)),
        max_wait_bars: 4,
        allow_exact_boundary_fire: false,
        require_bar_gate_ack: false,
        locked_for_live_safety: false,
    };

    let waltz = SceneTempoGateSpec {
        scene_id: SceneId(3),
        name: String::from("三拍桥段"),
        signature: sig_3_4,
        quantize_grid: LaunchQuantizeGrid::Bar2,
        tempo_transition: TempoTransitionSpec {
            target_bpm: 108.0,
            ramp_beats: 6.0,
            curve: TempoRampCurve::SCurveSmooth,
            max_delta_bpm_per_bar: 30.0,
        },
        launch_mode: SceneLaunchMode::QueueAtBoundary,
        follow_scene_id: None,
        max_wait_bars: 4,
        allow_exact_boundary_fire: true,
        require_bar_gate_ack: true,
        locked_for_live_safety: false,
    };

    let locked = SceneTempoGateSpec {
        scene_id: SceneId(4),
        name: String::from("备份安全场"),
        signature: sig_4_4,
        quantize_grid: LaunchQuantizeGrid::Immediate,
        tempo_transition: TempoTransitionSpec {
            target_bpm: 128.0,
            ramp_beats: 0.0,
            curve: TempoRampCurve::StepImmediate,
            max_delta_bpm_per_bar: 30.0,
        },
        launch_mode: SceneLaunchMode::SwitchImmediately,
        follow_scene_id: None,
        max_wait_bars: 2,
        allow_exact_boundary_fire: true,
        require_bar_gate_ack: false,
        locked_for_live_safety: true,
    };

    plan.insert_scene(intro)?;
    plan.insert_scene(chorus)?;
    plan.insert_scene(waltz)?;
    plan.insert_scene(locked)?;
    plan.pin_scene(SceneId(1))?;
    Ok(plan)
}

#[test]
fn time_signature_and_quantize_boundary() -> Result<(), SceneTempoGateError> {
    let s = TimeSignature::new(4, 4)?;
    assert_eq!(s.ticks_per_beat(480), 480);
    assert_eq!(s.ticks_per_bar(480), 1920);
    assert_eq!(
        next_quantized_tick(100, 480, s, LaunchQuantizeGrid::Bar1, true),
        1920
    );
    assert_eq!(
        next_quantized_tick(1920, 480, s, LaunchQuantizeGrid::Bar1, true),
        1920
    );
    assert_eq!(
        next_quantized_tick(1920, 480, s, LaunchQuantizeGrid::Bar1, false),
        3840
    );
    assert_eq!(
        next_quantized_tick(500, 480, s, LaunchQuantizeGrid::HalfBar, true),
        960
    );
    assert_eq!(
        next_quantized_tick(500, 480, s, LaunchQuantizeGrid::Immediate, true),
        500
    );
    Ok(())
}

#[test]
fn invalid_time_signature_and_plan_validation() -> Result<(), SceneTempoGateError> {
    assert!(TimeSignature::new(0, 4).is_err());
    assert!(TimeSignature::new(4, 3).is_err());
    assert!(SceneTempoGatePlan::new(8, 120.0).is_err());
    assert!(SceneTempoGatePlan::new(480, 10.0).is_err());

    let mut bad = SceneTempoGatePlan::new(480, 120.0)?;
    let sig = TimeSignature::new(4, 4)?;
    let spec = SceneTempoGateSpec {
        scene_id: SceneId(10),
        name: String::from("悬空联动"),
        signature: sig,
        quantize_grid: LaunchQuantizeGrid::Bar1,
        tempo_transition: TempoTransitionSpec {
            target_bpm: 125.0,
            ramp_beats: 2.0,
            curve: TempoRampCurve::Linear,
            max_delta_bpm_per_bar: 15.0,
        },
        launch_mode: SceneLaunchMode::QueueAtBoundary,
        follow_scene_id: Some(SceneId(999)),
        max_wait_bars: 2,
        allow_exact_boundary_fire: true,
        require_bar_gate_ack: false,
        locked_for_live_safety: false,
    };
    bad.insert_scene(spec)?;
    assert!(matches!(
        bad.validate_integrity(),
        Err(SceneTempoGateError::BrokenFollowScene { .. })
    ));
    Ok(())
}

#[test]
fn queued_scene_launch_and_linear_tempo_ramp() -> Result<(), SceneTempoGateError> {
    let plan = build_sample_plan()?;
    let mut gate = LiveSceneTempoBarGate::new(plan)?;
    let req = LaunchRequest {
        request_id: 101,
        target_scene_id: SceneId(2),
        issued_at_tick: 1920,
        override_grid: None,
        force_bypass_safety_lock: false,
    };
    let d = gate.request_scene_launch(req)?;
    assert_eq!(d.phase, BarGatePhase::ArmedWaitingBoundary);
    assert_eq!(d.scheduled_fire_tick, 3840);
    assert_eq!(d.wait_ticks, 1920);

    let mid_wait = gate.advance_to_tick(2400)?;
    assert!(mid_wait.is_none());
    assert_eq!(gate.current_bpm(), 120.0);

    let fired = gate.advance_to_tick(3840)?;
    assert!(matches!(fired, Some(item) if item.phase == BarGatePhase::RampingTempo));
    assert_eq!(gate.current_scene_id(), Some(SceneId(2)));

    let mid_ramp = gate.advance_to_tick(4800)?;
    assert!(mid_ramp.is_none());
    assert!((gate.current_bpm() - 126.0).abs() < 1e-6);

    let done = gate.advance_to_tick(5760)?;
    assert!(matches!(done, Some(item) if item.phase == BarGatePhase::ActiveOnScene));
    assert!((gate.current_bpm() - 132.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn bar_gate_ack_and_timeout_rejection() -> Result<(), SceneTempoGateError> {
    let plan = build_sample_plan()?;
    let mut gate = LiveSceneTempoBarGate::new(plan)?;
    let req = LaunchRequest {
        request_id: 202,
        target_scene_id: SceneId(3),
        issued_at_tick: 0,
        override_grid: Some(LaunchQuantizeGrid::Bar1),
        force_bypass_safety_lock: false,
    };
    let _ = gate.request_scene_launch(req)?;
    let at_boundary = gate.advance_to_tick(1440)?;
    assert!(at_boundary.is_none());
    assert_eq!(gate.phase(), BarGatePhase::AwaitingAck);

    let bad_ack = gate.acknowledge_bar_gate(999)?;
    assert_eq!(
        bad_ack.reject_reason,
        Some(BarGateRejectReason::InvalidAckRequest)
    );

    let good_ack = gate.acknowledge_bar_gate(202)?;
    assert_eq!(good_ack.phase, BarGatePhase::RampingTempo);

    let _ = gate.advance_to_tick(4320)?;
    assert_eq!(gate.phase(), BarGatePhase::ActiveOnScene);
    assert!((gate.current_bpm() - 108.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn safety_lock_missing_scene_and_cancel() -> Result<(), SceneTempoGateError> {
    let plan = build_sample_plan()?;
    let mut gate = LiveSceneTempoBarGate::new(plan)?;
    let missing = gate.request_scene_launch(LaunchRequest {
        request_id: 301,
        target_scene_id: SceneId(404),
        issued_at_tick: 100,
        override_grid: None,
        force_bypass_safety_lock: false,
    })?;
    assert_eq!(
        missing.reject_reason,
        Some(BarGateRejectReason::MissingScene)
    );

    let blocked = gate.request_scene_launch(LaunchRequest {
        request_id: 302,
        target_scene_id: SceneId(4),
        issued_at_tick: 100,
        override_grid: None,
        force_bypass_safety_lock: false,
    })?;
    assert_eq!(
        blocked.reject_reason,
        Some(BarGateRejectReason::SafetyLocked)
    );
    assert_eq!(blocked.phase, BarGatePhase::BlockedBySafetyLock);

    let bypass = gate.request_scene_launch(LaunchRequest {
        request_id: 303,
        target_scene_id: SceneId(4),
        issued_at_tick: 100,
        override_grid: None,
        force_bypass_safety_lock: true,
    })?;
    assert_eq!(bypass.phase, BarGatePhase::ActiveOnScene);
    assert!((gate.current_bpm() - 128.0).abs() < 1e-6);

    let _ = gate.request_scene_launch(LaunchRequest {
        request_id: 304,
        target_scene_id: SceneId(2),
        issued_at_tick: 200,
        override_grid: None,
        force_bypass_safety_lock: false,
    })?;
    assert_eq!(gate.cancel_pending_launch(), Some(SceneId(2)));
    assert_eq!(gate.phase(), BarGatePhase::Cancelled);
    assert!(!gate.has_pending_launch());
    Ok(())
}

#[test]
fn summary_report_and_tempo_jump_cap() -> Result<(), SceneTempoGateError> {
    let mut plan = build_sample_plan()?;
    let sig = TimeSignature::new(4, 4)?;
    let fast_jump = SceneTempoGateSpec {
        scene_id: SceneId(5),
        name: String::from("陡升段落"),
        signature: sig,
        quantize_grid: LaunchQuantizeGrid::Bar1,
        tempo_transition: TempoTransitionSpec {
            target_bpm: 180.0,
            ramp_beats: 0.0,
            curve: TempoRampCurve::StepImmediate,
            max_delta_bpm_per_bar: 10.0,
        },
        launch_mode: SceneLaunchMode::QueueAtBoundary,
        follow_scene_id: None,
        max_wait_bars: 2,
        allow_exact_boundary_fire: true,
        require_bar_gate_ack: false,
        locked_for_live_safety: false,
    };
    plan.insert_scene(fast_jump)?;

    let mut gate = LiveSceneTempoBarGate::new(plan)?;
    let rejected = gate.request_scene_launch(LaunchRequest {
        request_id: 401,
        target_scene_id: SceneId(5),
        issued_at_tick: 0,
        override_grid: None,
        force_bypass_safety_lock: false,
    })?;
    assert_eq!(
        rejected.reject_reason,
        Some(BarGateRejectReason::TempoJumpExceedsCap)
    );

    let summary = gate.build_summary_report();
    assert_eq!(summary.total_scenes, 5);
    assert_eq!(summary.pinned_scenes, 1);
    assert_eq!(summary.safety_locked_scenes, 1);
    assert!(summary.audit_count >= 1);
    assert!(gate.validate_plan_integrity().is_ok());
    Ok(())
}

#[test]
fn backward_tick_rejected_and_equal_power_curve_midpoint() -> Result<(), SceneTempoGateError> {
    let plan = build_sample_plan()?;
    let mut gate = LiveSceneTempoBarGate::new(plan)?;
    let _ = gate.advance_to_tick(1000)?;
    assert!(matches!(
        gate.advance_to_tick(500),
        Err(SceneTempoGateError::BackwardTick {
            current: 1000,
            requested: 500
        })
    ));

    let spec = TempoTransitionSpec {
        target_bpm: 140.0,
        ramp_beats: 4.0,
        curve: TempoRampCurve::EqualPowerEaseInOut,
        max_delta_bpm_per_bar: 30.0,
    };
    let mid = spec.evaluate_bpm(100.0, 0.5);
    assert!((mid - 120.0).abs() < 1e-6);
    assert!((spec.evaluate_bpm(100.0, -1.0) - 100.0).abs() < 1e-6);
    assert!((spec.evaluate_bpm(100.0, 2.0) - 140.0).abs() < 1e-6);
    Ok(())
}
