use super::*;

fn fader_controller(id: u64, priority: u8) -> ControllerDescriptor {
    ControllerDescriptor {
        id: ControllerId(id),
        kind: ControllerKind::HardwareMotorFader,
        priority,
        supports_touch_sense: true,
    }
}

fn mouse_controller(id: u64, priority: u8) -> ControllerDescriptor {
    ControllerDescriptor {
        id: ControllerId(id),
        kind: ControllerKind::UiMouseDrag,
        priority,
        supports_touch_sense: true,
    }
}

fn assert_close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "数值不匹配：actual={actual}, expected={expected}, tolerance={tolerance}"
    );
}

#[test]
fn read_mode_ignores_touch_and_preserves_baseline() -> Result<(), AutomationModeError> {
    let config = AutomationLaneConfig::normalized_default(LaneId(1), AutomationWriteMode::Read);
    let baseline = [
        AutomationPoint {
            position_samples: 0,
            value: 0.2,
        },
        AutomationPoint {
            position_samples: 1000,
            value: 0.8,
        },
    ];
    let mut lane = AutomationLaneMachine::new(config, &baseline)?;
    lane.register_controller(fader_controller(10, 100))?;

    let stopped_decision = lane.touch_down(ControllerId(10), 0.9)?;
    assert_eq!(
        stopped_decision,
        TouchArbitrationDecision::Ignored {
            active_controller_id: None,
            reason: ArbitrationRejectReason::TransportNotRunning,
        }
    );

    lane.start_transport(0)?;
    assert_eq!(lane.snapshot().phase, LaneWritePhase::Reading);
    assert_close(lane.advance_playhead(500)?, 0.5, 1e-6);

    let read_decision = lane.touch_down(ControllerId(10), 0.95)?;
    assert_eq!(
        read_decision,
        TouchArbitrationDecision::Ignored {
            active_controller_id: None,
            reason: ArbitrationRejectReason::ModeIsReadOnly,
        }
    );

    let summary = lane.stop_transport_and_commit()?;
    assert_eq!(summary.mode_before_stop, AutomationWriteMode::Read);
    assert_eq!(summary.mode_after_stop, AutomationWriteMode::Read);
    assert!(summary.committed_ranges.is_empty());
    assert_eq!(lane.committed_points(), baseline);
    Ok(())
}

#[test]
fn touch_mode_returns_along_linear_slope_and_commits_pass() -> Result<(), AutomationModeError> {
    let mut config =
        AutomationLaneConfig::normalized_default(LaneId(2), AutomationWriteMode::Touch);
    config.return_slope = ReturnSlopeSpec::linear(1000, 0.0001);
    config.thinning_value_epsilon = 0.0001;
    config.thinning_min_interval_samples = 10;

    let baseline = [
        AutomationPoint {
            position_samples: 0,
            value: 0.2,
        },
        AutomationPoint {
            position_samples: 5000,
            value: 0.2,
        },
    ];
    let mut lane = AutomationLaneMachine::new(config, &baseline)?;
    lane.register_controller(fader_controller(1, 90))?;

    lane.start_transport(0)?;
    assert_eq!(lane.snapshot().phase, LaneWritePhase::ArmedWaitingTouch);
    assert_close(lane.advance_playhead(1000)?, 0.2, 1e-6);

    let granted = lane.touch_down(ControllerId(1), 0.8)?;
    assert_eq!(
        granted,
        TouchArbitrationDecision::Granted {
            controller_id: ControllerId(1),
            preempted: None,
        }
    );
    assert_eq!(lane.snapshot().phase, LaneWritePhase::Touching);
    assert_close(lane.advance_playhead(1500)?, 0.8, 1e-6);

    lane.touch_up(ControllerId(1))?;
    assert_eq!(lane.snapshot().phase, LaneWritePhase::ReturningToCurve);

    assert_close(lane.advance_playhead(2000)?, 0.5, 1e-6);
    assert_eq!(lane.snapshot().phase, LaneWritePhase::ReturningToCurve);

    assert_close(lane.advance_playhead(2500)?, 0.2, 1e-6);
    assert_eq!(lane.snapshot().phase, LaneWritePhase::ArmedWaitingTouch);

    let summary = lane.stop_transport_and_commit()?;
    assert_eq!(summary.committed_ranges, vec![(1000, 2500)]);
    assert_close(lane.evaluate_committed_at(1250), 0.8, 1e-4);
    assert_close(lane.evaluate_committed_at(2000), 0.5, 1e-4);
    assert_close(lane.evaluate_committed_at(3000), 0.2, 1e-4);
    Ok(())
}

#[test]
fn touch_mode_re_touch_cancels_return_ramp_and_zero_duration_snaps()
-> Result<(), AutomationModeError> {
    let mut config =
        AutomationLaneConfig::normalized_default(LaneId(3), AutomationWriteMode::Touch);
    config.return_slope = ReturnSlopeSpec {
        duration_samples: 1000,
        curve: ReturnSlopeCurve::SCurve,
        snap_epsilon: 0.0001,
    };
    let baseline = [
        AutomationPoint {
            position_samples: 0,
            value: 0.1,
        },
        AutomationPoint {
            position_samples: 4000,
            value: 0.1,
        },
    ];
    let mut lane = AutomationLaneMachine::new(config, &baseline)?;
    lane.register_controller(fader_controller(2, 80))?;

    lane.start_transport(0)?;
    lane.advance_playhead(500)?;
    lane.touch_down(ControllerId(2), 0.9)?;
    lane.advance_playhead(1000)?;
    lane.touch_up(ControllerId(2))?;
    assert_eq!(lane.snapshot().phase, LaneWritePhase::ReturningToCurve);

    let mid_return = lane.advance_playhead(1500)?;
    assert_close(mid_return, 0.5, 1e-6);

    lane.touch_down(ControllerId(2), 0.7)?;
    assert_eq!(lane.snapshot().phase, LaneWritePhase::Touching);
    assert_close(lane.advance_playhead(2000)?, 0.7, 1e-6);

    let summary = lane.stop_transport_and_commit()?;
    assert_eq!(summary.committed_ranges, vec![(500, 2000)]);
    assert_close(lane.evaluate_committed_at(2000), 0.7, 1e-4);

    let mut snap_config =
        AutomationLaneConfig::normalized_default(LaneId(4), AutomationWriteMode::Touch);
    snap_config.return_slope = ReturnSlopeSpec::linear(0, 0.0001);
    let mut snap_lane = AutomationLaneMachine::new(snap_config, &baseline)?;
    snap_lane.register_controller(fader_controller(2, 80))?;
    snap_lane.start_transport(0)?;
    snap_lane.advance_playhead(500)?;
    snap_lane.touch_down(ControllerId(2), 0.8)?;
    snap_lane.advance_playhead(1000)?;
    snap_lane.touch_up(ControllerId(2))?;
    assert_eq!(
        snap_lane.snapshot().phase,
        LaneWritePhase::ArmedWaitingTouch
    );
    assert_close(snap_lane.evaluate_live_output(1000), 0.1, 1e-6);
    Ok(())
}

#[test]
fn latch_mode_holds_last_value_until_transport_stop() -> Result<(), AutomationModeError> {
    let config = AutomationLaneConfig::normalized_default(LaneId(5), AutomationWriteMode::Latch);
    let baseline = [
        AutomationPoint {
            position_samples: 0,
            value: 0.25,
        },
        AutomationPoint {
            position_samples: 4000,
            value: 0.25,
        },
    ];
    let mut lane = AutomationLaneMachine::new(config, &baseline)?;
    lane.register_controller(fader_controller(3, 85))?;

    lane.start_transport(0)?;
    lane.advance_playhead(800)?;
    lane.touch_down(ControllerId(3), 0.6)?;
    assert_close(
        match lane.move_controller(ControllerId(3), 0.75)? {
            Some(val) => val,
            None => 0.0,
        },
        0.75,
        1e-6,
    );
    lane.advance_playhead(1200)?;
    lane.touch_up(ControllerId(3))?;

    let snap = lane.snapshot();
    assert_eq!(snap.phase, LaneWritePhase::Latched);
    assert_eq!(snap.latched_value, Some(0.75));
    assert_eq!(snap.active_controller, None);

    assert_close(lane.advance_playhead(3000)?, 0.75, 1e-6);
    let summary = lane.stop_transport_and_commit()?;
    assert_eq!(summary.mode_after_stop, AutomationWriteMode::Latch);
    assert_eq!(summary.committed_ranges, vec![(800, 3000)]);
    assert_close(lane.evaluate_committed_at(2500), 0.75, 1e-4);
    assert_close(lane.evaluate_committed_at(0), 0.25, 1e-4);
    Ok(())
}

#[test]
fn write_mode_overwrites_pass_and_applies_post_stop_fallback() -> Result<(), AutomationModeError> {
    let fallbacks = [
        (WritePostStopFallback::ToTouch, AutomationWriteMode::Touch),
        (WritePostStopFallback::ToLatch, AutomationWriteMode::Latch),
        (WritePostStopFallback::ToRead, AutomationWriteMode::Read),
        (WritePostStopFallback::StayWrite, AutomationWriteMode::Write),
    ];

    for (idx, (fallback, expected_mode)) in fallbacks.into_iter().enumerate() {
        let mut config = AutomationLaneConfig::normalized_default(
            LaneId(10 + idx as u64),
            AutomationWriteMode::Write,
        );
        config.write_post_stop_fallback = fallback;
        let baseline = [
            AutomationPoint {
                position_samples: 0,
                value: 0.2,
            },
            AutomationPoint {
                position_samples: 1000,
                value: 0.9,
            },
            AutomationPoint {
                position_samples: 2000,
                value: 0.4,
            },
        ];
        let mut lane = AutomationLaneMachine::new(config, &baseline)?;
        lane.register_controller(fader_controller(4, 90))?;

        lane.start_transport(0)?;
        assert_eq!(lane.snapshot().phase, LaneWritePhase::OverwritingPass);
        assert_close(lane.advance_playhead(1500)?, 0.2, 1e-6);

        let summary = lane.stop_transport_and_commit()?;
        assert_eq!(summary.mode_before_stop, AutomationWriteMode::Write);
        assert_eq!(summary.mode_after_stop, expected_mode);
        assert_eq!(lane.config().mode, expected_mode);
        assert_close(lane.evaluate_committed_at(1000), 0.2, 1e-4);
        assert_close(lane.evaluate_committed_at(2000), 0.4, 1e-4);
    }
    Ok(())
}

#[test]
fn trim_mode_bakes_relative_offset_with_clamp_and_release_modes() -> Result<(), AutomationModeError>
{
    let mut config =
        AutomationLaneConfig::normalized_default(LaneId(20), AutomationWriteMode::Trim);
    config.trim_release_behavior = TrimReleaseBehavior::HoldOffsetUntilStop;
    config.thinning_value_epsilon = 0.0001;
    config.thinning_min_interval_samples = 1;

    let baseline = [
        AutomationPoint {
            position_samples: 0,
            value: 0.3,
        },
        AutomationPoint {
            position_samples: 1000,
            value: 0.6,
        },
        AutomationPoint {
            position_samples: 2000,
            value: 0.9,
        },
    ];
    let mut lane = AutomationLaneMachine::new(config, &baseline)?;
    lane.register_controller(fader_controller(5, 90))?;

    lane.start_transport(0)?;
    lane.touch_down(ControllerId(5), 0.2)?;
    assert_close(lane.evaluate_live_output(0), 0.5, 1e-6);
    lane.touch_up(ControllerId(5))?;
    assert_eq!(lane.snapshot().phase, LaneWritePhase::Latched);
    assert_close(lane.snapshot().active_trim_offset, 0.2, 1e-6);

    assert_close(lane.advance_playhead(1000)?, 0.8, 1e-6);
    assert_close(lane.advance_playhead(2000)?, 1.0, 1e-6);

    let summary = lane.stop_transport_and_commit()?;
    assert_eq!(summary.committed_ranges, vec![(0, 2000)]);
    assert_close(lane.evaluate_committed_at(0), 0.5, 1e-4);
    assert_close(lane.evaluate_committed_at(1000), 0.8, 1e-4);
    assert_close(lane.evaluate_committed_at(2000), 1.0, 1e-4);

    let mut return_config =
        AutomationLaneConfig::normalized_default(LaneId(21), AutomationWriteMode::Trim);
    return_config.trim_release_behavior = TrimReleaseBehavior::ReturnToZeroOffset;
    return_config.return_slope = ReturnSlopeSpec::linear(1000, 0.0001);
    let mut return_lane = AutomationLaneMachine::new(return_config, &baseline)?;
    return_lane.register_controller(fader_controller(5, 90))?;
    return_lane.start_transport(0)?;
    return_lane.touch_down(ControllerId(5), 0.2)?;
    return_lane.advance_playhead(500)?;
    return_lane.touch_up(ControllerId(5))?;
    assert_eq!(
        return_lane.snapshot().phase,
        LaneWritePhase::ReturningToCurve
    );
    assert_close(return_lane.advance_playhead(1000)?, 0.7, 1e-6);
    assert_close(return_lane.snapshot().active_trim_offset, 0.1, 1e-6);
    assert_close(return_lane.advance_playhead(1500)?, 0.75, 1e-6);
    assert_eq!(
        return_lane.snapshot().phase,
        LaneWritePhase::ArmedWaitingTouch
    );
    Ok(())
}

#[test]
fn multi_controller_arbitration_policies_and_handover() -> Result<(), AutomationModeError> {
    let mut config =
        AutomationLaneConfig::normalized_default(LaneId(30), AutomationWriteMode::Touch);
    config.arbitration_policy = ConflictArbitrationPolicy::PriorityThenLatestTouch;
    let mut lane = AutomationLaneMachine::new(config, &[])?;
    lane.register_controller(mouse_controller(10, 40))?;
    lane.register_controller(fader_controller(20, 90))?;
    lane.register_controller(ControllerDescriptor {
        id: ControllerId(30),
        kind: ControllerKind::HardwareEncoder,
        priority: 40,
        supports_touch_sense: true,
    })?;

    lane.start_transport(0)?;
    let d1 = lane.touch_down(ControllerId(10), 0.3)?;
    assert_eq!(
        d1,
        TouchArbitrationDecision::Granted {
            controller_id: ControllerId(10),
            preempted: None,
        }
    );

    let d2 = lane.touch_down(ControllerId(20), 0.8)?;
    assert_eq!(
        d2,
        TouchArbitrationDecision::Granted {
            controller_id: ControllerId(20),
            preempted: Some(ControllerId(10)),
        }
    );
    assert_eq!(lane.snapshot().active_controller, Some(ControllerId(20)));
    assert_eq!(lane.move_controller(ControllerId(10), 0.35)?, None);

    let d3 = lane.touch_down(ControllerId(30), 0.6)?;
    assert_eq!(
        d3,
        TouchArbitrationDecision::Ignored {
            active_controller_id: Some(ControllerId(20)),
            reason: ArbitrationRejectReason::LowerPriorityThanActive,
        }
    );

    lane.touch_up(ControllerId(20))?;
    assert_eq!(lane.snapshot().active_controller, Some(ControllerId(30)));
    assert_close(lane.evaluate_live_output(0), 0.6, 1e-6);

    lane.unregister_controller(ControllerId(30))?;
    assert_eq!(lane.snapshot().active_controller, Some(ControllerId(10)));
    assert_close(lane.evaluate_live_output(0), 0.35, 1e-6);

    let mut lock_config =
        AutomationLaneConfig::normalized_default(LaneId(31), AutomationWriteMode::Touch);
    lock_config.arbitration_policy = ConflictArbitrationPolicy::FirstTouchLock;
    let mut lock_lane = AutomationLaneMachine::new(lock_config, &[])?;
    lock_lane.register_controller(mouse_controller(1, 10))?;
    lock_lane.register_controller(fader_controller(2, 100))?;
    lock_lane.start_transport(0)?;
    lock_lane.touch_down(ControllerId(1), 0.2)?;
    let locked = lock_lane.touch_down(ControllerId(2), 0.9)?;
    assert_eq!(
        locked,
        TouchArbitrationDecision::Ignored {
            active_controller_id: Some(ControllerId(1)),
            reason: ArbitrationRejectReason::LockedByFirstTouch,
        }
    );

    let mut last_wins_config =
        AutomationLaneConfig::normalized_default(LaneId(32), AutomationWriteMode::Touch);
    last_wins_config.arbitration_policy = ConflictArbitrationPolicy::LastTouchWins;
    let mut last_wins_lane = AutomationLaneMachine::new(last_wins_config, &[])?;
    last_wins_lane.register_controller(fader_controller(1, 100))?;
    last_wins_lane.register_controller(ControllerDescriptor {
        id: ControllerId(2),
        kind: ControllerKind::OscRemote,
        priority: 10,
        supports_touch_sense: false,
    })?;
    last_wins_lane.start_transport(0)?;
    last_wins_lane.touch_down(ControllerId(1), 0.4)?;
    let won = last_wins_lane.touch_down(ControllerId(2), 0.7)?;
    assert_eq!(
        won,
        TouchArbitrationDecision::Granted {
            controller_id: ControllerId(2),
            preempted: Some(ControllerId(1)),
        }
    );

    let mut reject_config =
        AutomationLaneConfig::normalized_default(LaneId(33), AutomationWriteMode::Touch);
    reject_config.arbitration_policy = ConflictArbitrationPolicy::RejectOnConflict;
    let mut reject_lane = AutomationLaneMachine::new(reject_config, &[])?;
    reject_lane.register_controller(fader_controller(1, 80))?;
    reject_lane.register_controller(ControllerDescriptor {
        id: ControllerId(2),
        kind: ControllerKind::MidiCcSurface,
        priority: 90,
        supports_touch_sense: true,
    })?;
    reject_lane.start_transport(0)?;
    reject_lane.touch_down(ControllerId(1), 0.4)?;
    let err = reject_lane.touch_down(ControllerId(2), 0.9);
    assert_eq!(
        err,
        Err(AutomationModeError::ControllerConflict {
            active_controller_id: ControllerId(1),
            incoming_controller_id: ControllerId(2),
        })
    );
    Ok(())
}

#[test]
fn return_slope_curves_and_point_thinning_behave_deterministically() {
    for curve in [
        ReturnSlopeCurve::Linear,
        ReturnSlopeCurve::ExponentialEaseOut,
        ReturnSlopeCurve::SCurve,
    ] {
        assert_close(evaluate_return_factor(0.0, curve), 1.0, 1e-9);
        assert_close(evaluate_return_factor(1.0, curve), 0.0, 1e-9);
        assert_close(evaluate_return_factor(f64::NAN, curve), 0.0, 1e-9);
        let q1 = evaluate_return_factor(0.25, curve);
        let q2 = evaluate_return_factor(0.50, curve);
        let q3 = evaluate_return_factor(0.75, curve);
        assert!(q1 > q2 && q2 > q3);
    }

    let exp_mid = evaluate_return_factor(0.5, ReturnSlopeCurve::ExponentialEaseOut);
    let lin_mid = evaluate_return_factor(0.5, ReturnSlopeCurve::Linear);
    assert!(exp_mid < lin_mid);

    let dense = [
        AutomationPoint {
            position_samples: 0,
            value: 0.0,
        },
        AutomationPoint {
            position_samples: 100,
            value: 0.25,
        },
        AutomationPoint {
            position_samples: 200,
            value: 0.5,
        },
        AutomationPoint {
            position_samples: 300,
            value: 0.75,
        },
        AutomationPoint {
            position_samples: 400,
            value: 1.0,
        },
    ];
    let thinned = thin_automation_points(&dense, 0.001, 64);
    assert_eq!(thinned.len(), 2);
    assert_eq!(thinned[0].position_samples, 0);
    assert_eq!(thinned[1].position_samples, 400);
}

#[test]
fn rack_coordinates_multiple_lanes_and_validates_errors() -> Result<(), AutomationModeError> {
    let mut rack = AutomationControllerRack::new();
    rack.register_global_controller(fader_controller(100, 95))?;
    rack.add_lane(
        AutomationLaneConfig::normalized_default(LaneId(1), AutomationWriteMode::Latch),
        &[],
    )?;
    rack.add_lane(
        AutomationLaneConfig::normalized_default(LaneId(2), AutomationWriteMode::Write),
        &[],
    )?;

    assert_eq!(
        rack.add_lane(
            AutomationLaneConfig::normalized_default(LaneId(1), AutomationWriteMode::Read),
            &[],
        ),
        Err(AutomationModeError::DuplicateLane { lane_id: LaneId(1) })
    );
    assert_eq!(
        rack.register_global_controller(fader_controller(100, 95)),
        Err(AutomationModeError::DuplicateController {
            controller_id: ControllerId(100),
        })
    );
    assert!(matches!(
        rack.lane(LaneId(999)),
        Err(AutomationModeError::LaneNotFound {
            lane_id: LaneId(999)
        })
    ));

    rack.start_all(0)?;
    rack.lane_mut(LaneId(1))?
        .touch_down(ControllerId(100), 0.9)?;
    let outputs = rack.advance_all(1000)?;
    assert_close(
        match outputs.get(&LaneId(1)) {
            Some(&val) => val,
            None => 0.0,
        },
        0.9,
        1e-6,
    );
    assert_close(
        match outputs.get(&LaneId(2)) {
            Some(&val) => val,
            None => 0.0,
        },
        0.5,
        1e-6,
    );

    rack.lane_mut(LaneId(1))?
        .set_mode(AutomationWriteMode::Read)?;
    assert_eq!(
        rack.lane(LaneId(1))?.snapshot().phase,
        LaneWritePhase::Reading
    );

    let summaries = rack.stop_and_commit_all()?;
    assert_eq!(summaries.len(), 2);
    assert_eq!(
        summaries
            .get(&LaneId(2))
            .map(|summary| summary.mode_after_stop),
        Some(AutomationWriteMode::Touch)
    );
    Ok(())
}

#[test]
fn validation_and_error_messages_are_chinese() {
    let mut bad_range =
        AutomationLaneConfig::normalized_default(LaneId(40), AutomationWriteMode::Read);
    bad_range.min_value = 1.0;
    bad_range.max_value = 0.0;
    let e1 = AutomationLaneMachine::new(bad_range, &[]).err();
    assert!(e1.is_some());

    let mut bad_default =
        AutomationLaneConfig::normalized_default(LaneId(41), AutomationWriteMode::Read);
    bad_default.default_value = 2.0;
    let e2 = AutomationLaneMachine::new(bad_default, &[]).err();
    assert!(e2.is_some());

    let mut bad_eps =
        AutomationLaneConfig::normalized_default(LaneId(42), AutomationWriteMode::Read);
    bad_eps.thinning_value_epsilon = -0.1;
    let e3 = AutomationLaneMachine::new(bad_eps, &[]).err();
    assert!(e3.is_some());

    let unordered = [
        AutomationPoint {
            position_samples: 100,
            value: 0.5,
        },
        AutomationPoint {
            position_samples: 100,
            value: 0.6,
        },
    ];
    let e4 = AutomationLaneMachine::new(
        AutomationLaneConfig::normalized_default(LaneId(43), AutomationWriteMode::Read),
        &unordered,
    )
    .err();
    assert_eq!(e4, Some(AutomationModeError::InvalidBaselineCurve));

    let all_errors = [
        AutomationModeError::InvalidValueRange {
            min_value: 1.0,
            max_value: 0.0,
        },
        AutomationModeError::InvalidDefaultValue {
            value: 2.0,
            min_value: 0.0,
            max_value: 1.0,
        },
        AutomationModeError::NonFiniteInput { value: f64::NAN },
        AutomationModeError::InvalidEpsilon { value: -1.0 },
        AutomationModeError::ControllerNotRegistered {
            controller_id: ControllerId(1),
        },
        AutomationModeError::DuplicateController {
            controller_id: ControllerId(1),
        },
        AutomationModeError::DuplicateLane { lane_id: LaneId(1) },
        AutomationModeError::LaneNotFound { lane_id: LaneId(1) },
        AutomationModeError::PlayheadRegression {
            current_samples: 200,
            requested_samples: 100,
        },
        AutomationModeError::ControllerConflict {
            active_controller_id: ControllerId(1),
            incoming_controller_id: ControllerId(2),
        },
        AutomationModeError::TouchNotHeld {
            controller_id: ControllerId(1),
        },
        AutomationModeError::InvalidBaselineCurve,
    ];
    for err in all_errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
