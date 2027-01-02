use super::*;
use std::collections::BTreeSet;

fn power_of_two_range() -> AsioBufferSizeRange {
    AsioBufferSizeRange {
        min_size: 32,
        max_size: 2048,
        preferred_size: 128,
        granularity: -1,
    }
}

fn valid_time_info(
    system_time_ns: u64,
    sample_position: u64,
    sample_rate_hz: f64,
) -> AsioTimeInfoSnapshot {
    let mut info_flags = BTreeSet::new();
    info_flags.insert(AsioTimeInfoFlag::SystemTimeValid);
    info_flags.insert(AsioTimeInfoFlag::SamplePositionValid);
    info_flags.insert(AsioTimeInfoFlag::SampleRateValid);
    info_flags.insert(AsioTimeInfoFlag::SpeedValid);

    let mut tc_flags = BTreeSet::new();
    tc_flags.insert(AsioTimeCodeFlag::TimeCodeValid);
    tc_flags.insert(AsioTimeCodeFlag::TimeCodeRunning);
    tc_flags.insert(AsioTimeCodeFlag::TimeCodeOnspeed);
    tc_flags.insert(AsioTimeCodeFlag::TimeCodeSpeedValid);

    AsioTimeInfoSnapshot {
        raw_info_flags: AsioTimeInfoFlag::encode_flags(&info_flags),
        raw_time_code_flags: AsioTimeCodeFlag::encode_flags(&tc_flags),
        system_time_ns,
        sample_position,
        sample_rate_hz,
        speed_ratio: 1.0,
        time_code_samples: sample_position,
        time_code_speed: 1.0,
    }
}

#[test]
fn buffer_size_range_validation_and_enumeration() -> Result<(), AsioBufferSwitchError> {
    let pow2 = power_of_two_range();
    pow2.validate()?;
    let sizes = pow2.enumerate_supported_sizes()?;
    assert!(sizes.contains(&32));
    assert!(sizes.contains(&128));
    assert!(sizes.contains(&2048));
    assert!(!sizes.contains(&96));
    assert_eq!(pow2.nearest_supported_size(190)?, 128);
    assert_eq!(pow2.nearest_supported_size(200)?, 256);

    let linear = AsioBufferSizeRange {
        min_size: 48,
        max_size: 240,
        preferred_size: 96,
        granularity: 48,
    };
    linear.validate()?;
    assert!(linear.is_supported_size(144));
    assert!(!linear.is_supported_size(128));

    let fixed = AsioBufferSizeRange {
        min_size: 256,
        max_size: 256,
        preferred_size: 256,
        granularity: 0,
    };
    fixed.validate()?;
    assert_eq!(fixed.enumerate_supported_sizes()?.len(), 1);

    let broken = AsioBufferSizeRange {
        min_size: 64,
        max_size: 512,
        preferred_size: 192,
        granularity: -1,
    };
    assert!(matches!(
        broken.validate(),
        Err(AsioBufferSwitchError::InvalidBufferSizeRange { .. })
    ));
    Ok(())
}

#[test]
fn double_buffer_index_alternation_and_duplicate_detection() -> Result<(), AsioBufferSwitchError> {
    let mut tracker = DoubleBufferFlipTracker::new();
    assert_eq!(
        tracker.record_switch(0, true, 0)?,
        DoubleBufferIndex::BufferA
    );
    assert_eq!(tracker.expected_next(), Some(DoubleBufferIndex::BufferB));
    assert_eq!(
        tracker.record_switch(1, false, 0)?,
        DoubleBufferIndex::BufferB
    );
    assert_eq!(
        tracker.record_switch(0, true, 0)?,
        DoubleBufferIndex::BufferA
    );
    assert_eq!(tracker.switch_count(), 3);
    assert_eq!(tracker.direct_process_count(), 2);
    assert_eq!(tracker.deferred_process_count(), 1);

    let dup_err = tracker.record_switch(0, true, 0);
    assert!(matches!(
        dup_err,
        Err(AsioBufferSwitchError::DoubleBufferFlipSequenceBroken {
            expected: DoubleBufferIndex::BufferB,
            actual: DoubleBufferIndex::BufferA,
            consecutive_duplicates: 1,
        })
    ));

    let oob_err = tracker.record_switch(2, true, 0);
    assert!(matches!(
        oob_err,
        Err(AsioBufferSwitchError::InvalidDoubleBufferIndex { raw_index: 2 })
    ));
    Ok(())
}

#[test]
fn hot_switch_full_lifecycle_from_control_panel() -> Result<(), AsioBufferSwitchError> {
    let policy = AsioHotSwitchPolicy {
        max_drain_callbacks: 2,
        ..AsioHotSwitchPolicy::default()
    };
    let initial_latencies = AsioLatencyPair {
        input_frames: 128,
        output_frames: 256,
    };
    let mut ctrl = AsioControlPanelBufferSwitchController::new(
        power_of_two_range(),
        policy,
        initial_latencies,
    )?;
    ctrl.start(128, 48_000)?;

    let d1 = ctrl.on_buffer_switch_time_info(0, true, &valid_time_info(1_000_000, 0, 48_000.0))?;
    assert_eq!(d1.buffer_index, DoubleBufferIndex::BufferA);
    assert!(!d1.mute_output);
    assert!(!d1.ready_for_reallocation);

    let d2 =
        ctrl.on_buffer_switch_time_info(1, true, &valid_time_info(3_666_667, 128, 48_000.0))?;
    assert_eq!(d2.buffer_index, DoubleBufferIndex::BufferB);
    assert_eq!(d2.time_audit.sample_delta, Some(128));
    assert!(!d2.time_audit.requires_resync);

    ctrl.handle_driver_message(AsioDriverMessage::BufferSizeChange {
        requested_size: 256,
        host_supports_hot_change: true,
    })?;
    assert!(matches!(
        ctrl.state(),
        AsioSwitchState::PendingHotSwitch {
            current_size: 128,
            target_size: 256,
            require_full_reset: false,
            ..
        }
    ));

    ctrl.begin_drain()?;
    let drain_1 =
        ctrl.on_buffer_switch_time_info(0, true, &valid_time_info(6_333_334, 256, 48_000.0))?;
    assert!(drain_1.mute_output);
    assert!(!drain_1.ready_for_reallocation);

    let drain_2 =
        ctrl.on_buffer_switch_time_info(1, true, &valid_time_info(9_000_001, 384, 48_000.0))?;
    assert!(drain_2.mute_output);
    assert!(drain_2.ready_for_reallocation);
    assert!(matches!(
        ctrl.state(),
        AsioSwitchState::ReallocatingBuffers {
            target_size: 256,
            ..
        }
    ));

    ctrl.commit_buffer_reallocation(AsioLatencyPair {
        input_frames: 256,
        output_frames: 512,
    })?;
    assert_eq!(
        ctrl.state(),
        &AsioSwitchState::Running {
            buffer_size: 256,
            sample_rate_hz: 48_000,
        }
    );

    let after =
        ctrl.on_buffer_switch_time_info(0, true, &valid_time_info(20_000_000, 1024, 48_000.0))?;
    assert_eq!(after.buffer_index, DoubleBufferIndex::BufferA);
    assert!(!after.mute_output);

    let summary = ctrl.status_summary();
    assert_eq!(summary.active_buffer_size, 256);
    assert_eq!(summary.total_hot_switches_committed, 1);
    assert_eq!(summary.total_switches, 5);
    assert_eq!(summary.latencies.round_trip_frames(), 768);
    Ok(())
}

#[test]
fn time_info_and_time_code_flag_validation_rejects_invalid_combinations() {
    let policy = AsioHotSwitchPolicy::default();
    let mut baseline = TimeInfoBaseline::default();

    let mut bad_reserved = valid_time_info(1_000, 0, 48_000.0);
    bad_reserved.raw_info_flags |= 1 << 7;
    assert!(matches!(
        validate_time_info(&bad_reserved, 48_000, 128, &policy, &mut baseline),
        Err(AsioBufferSwitchError::UnknownTimeInfoFlagBits { unknown_bits: 128 })
    ));

    let mut bad_tc_dep = valid_time_info(1_000, 0, 48_000.0);
    bad_tc_dep.raw_time_code_flags = AsioTimeCodeFlag::TimeCodeRunning.bit();
    assert!(matches!(
        validate_time_info(&bad_tc_dep, 48_000, 128, &policy, &mut baseline),
        Err(AsioBufferSwitchError::DependentTimeCodeFlagsWithoutValid { .. })
    ));

    let mut conflict_tc = valid_time_info(1_000, 0, 48_000.0);
    let mut conflict_set = BTreeSet::new();
    conflict_set.insert(AsioTimeCodeFlag::TimeCodeValid);
    conflict_set.insert(AsioTimeCodeFlag::TimeCodeRunning);
    conflict_set.insert(AsioTimeCodeFlag::TimeCodeStill);
    conflict_tc.raw_time_code_flags = AsioTimeCodeFlag::encode_flags(&conflict_set);
    assert!(matches!(
        validate_time_info(&conflict_tc, 48_000, 128, &policy, &mut baseline),
        Err(AsioBufferSwitchError::ConflictingTimeCodeState { .. })
    ));

    let mut bad_rev_speed = valid_time_info(1_000, 0, 48_000.0);
    let mut rev_set = BTreeSet::new();
    rev_set.insert(AsioTimeCodeFlag::TimeCodeValid);
    rev_set.insert(AsioTimeCodeFlag::TimeCodeRunning);
    rev_set.insert(AsioTimeCodeFlag::TimeCodeReverse);
    rev_set.insert(AsioTimeCodeFlag::TimeCodeSpeedValid);
    bad_rev_speed.raw_time_code_flags = AsioTimeCodeFlag::encode_flags(&rev_set);
    bad_rev_speed.time_code_speed = 1.0;
    assert!(matches!(
        validate_time_info(&bad_rev_speed, 48_000, 128, &policy, &mut baseline),
        Err(AsioBufferSwitchError::InvalidTimeCodeSpeed { .. })
    ));

    let mut rate_mismatch = valid_time_info(1_000, 0, 96_000.0);
    assert!(matches!(
        validate_time_info(&rate_mismatch, 48_000, 128, &policy, &mut baseline),
        Err(AsioBufferSwitchError::SampleRateMismatchWithoutChangeFlag { .. })
    ));

    rate_mismatch.raw_info_flags |= AsioTimeInfoFlag::SampleRateChanged.bit();
    let ok_rate_change = validate_time_info(&rate_mismatch, 48_000, 128, &policy, &mut baseline);
    assert!(matches!(
        ok_rate_change,
        Ok(AsioTimeInfoAudit {
            requires_sample_rate_reconfig: true,
            ..
        })
    ));
}

#[test]
fn monotonicity_jump_and_missing_sync_flags_checks() -> Result<(), AsioBufferSwitchError> {
    let policy = AsioHotSwitchPolicy {
        max_time_code_jump_samples: 512,
        ..AsioHotSwitchPolicy::default()
    };
    let mut baseline = TimeInfoBaseline::default();

    let first = valid_time_info(10_000, 1_000, 48_000.0);
    validate_time_info(&first, 48_000, 128, &policy, &mut baseline)?;

    let backwards_time = valid_time_info(9_999, 1_128, 48_000.0);
    assert!(matches!(
        validate_time_info(&backwards_time, 48_000, 128, &policy, &mut baseline),
        Err(AsioBufferSwitchError::InvalidSystemTime { .. })
    ));

    let backwards_pos = valid_time_info(12_000, 900, 48_000.0);
    assert!(matches!(
        validate_time_info(&backwards_pos, 48_000, 128, &policy, &mut baseline),
        Err(AsioBufferSwitchError::InvalidSamplePosition { .. })
    ));

    let huge_jump = valid_time_info(15_000, 2_000, 48_000.0);
    assert!(matches!(
        validate_time_info(&huge_jump, 48_000, 128, &policy, &mut baseline),
        Err(AsioBufferSwitchError::SamplePositionJumpExceeded {
            delta_samples: 1_000,
            max_allowed_samples: 512,
        })
    ));

    let missing_sync = AsioTimeInfoSnapshot {
        raw_info_flags: AsioTimeInfoFlag::SampleRateValid.bit(),
        raw_time_code_flags: 0,
        system_time_ns: 0,
        sample_position: 0,
        sample_rate_hz: 48_000.0,
        speed_ratio: 1.0,
        time_code_samples: 0,
        time_code_speed: 0.0,
    };
    assert!(matches!(
        validate_time_info(&missing_sync, 48_000, 128, &policy, &mut baseline),
        Err(AsioBufferSwitchError::MissingRequiredTimeInfoForSync { .. })
    ));
    Ok(())
}

#[test]
fn overload_fault_recovery_and_chinese_error_messages() -> Result<(), AsioBufferSwitchError> {
    let policy = AsioHotSwitchPolicy {
        max_consecutive_overloads: 2,
        allow_non_power_of_two: false,
        ..AsioHotSwitchPolicy::default()
    };
    let linear_range = AsioBufferSizeRange {
        min_size: 64,
        max_size: 256,
        preferred_size: 128,
        granularity: 64,
    };
    let mut ctrl = AsioControlPanelBufferSwitchController::new(
        linear_range,
        policy,
        AsioLatencyPair {
            input_frames: 128,
            output_frames: 256,
        },
    )?;
    ctrl.start(128, 48_000)?;

    let non_pow2 = ctrl.handle_driver_message(AsioDriverMessage::BufferSizeChange {
        requested_size: 192,
        host_supports_hot_change: true,
    });
    match non_pow2 {
        Err(err) => {
            assert!(matches!(
                err,
                AsioBufferSwitchError::NonPowerOfTwoDisallowed { requested: 192 }
            ));
            let msg = err.to_string();
            assert!(msg.contains("非二次幂缓冲区大小"));
        }
        Ok(()) => assert!(false),
    }

    ctrl.handle_driver_message(AsioDriverMessage::Overload)?;
    assert!(matches!(ctrl.state(), AsioSwitchState::Running { .. }));
    ctrl.handle_driver_message(AsioDriverMessage::Overload)?;
    assert!(matches!(ctrl.state(), AsioSwitchState::Faulted { .. }));

    let cb_err = ctrl.on_buffer_switch_time_info(0, true, &valid_time_info(1_000, 0, 48_000.0));
    assert!(matches!(
        cb_err,
        Err(AsioBufferSwitchError::InvalidStateTransition { .. })
    ));

    ctrl.recover_from_fault()?;
    assert_eq!(ctrl.state(), &AsioSwitchState::Stopped);
    assert!(!ctrl.audit_log().is_empty());
    Ok(())
}
