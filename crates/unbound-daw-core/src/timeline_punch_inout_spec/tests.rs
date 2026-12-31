use super::{
    AbortReason, CrossfadeBudgetConfig, CrossfadeCurve, DEFAULT_CROSSFADE_MS,
    DEFAULT_MAX_OVERLAP_RATIO, LoopTakeSpec, MAX_LOOP_PASSES, PunchError, PunchMachine, PunchMode,
    PunchPhase, PunchWindow, compute_crossfade_budget, validate_loop_take_splits,
};

fn sample_window() -> PunchWindow {
    PunchWindow {
        sample_rate_hz: 48_000,
        timeline_end_frames: 480_000,
        punch_in_frame: 96_000,
        punch_out_frame: 192_000,
        pre_roll_frames: 48_000,
        post_roll_frames: 24_000,
    }
}

#[test]
fn validates_pre_roll_and_post_roll_boundaries() {
    let window = sample_window();
    let validated = window.validate();
    assert!(validated.is_ok());
    if let Ok(v) = validated {
        assert_eq!(v.pre_roll_start_frame(), 48_000);
        assert_eq!(v.post_roll_end_frame(), 216_000);
        assert_eq!(v.punch_duration_frames(), 96_000);
        assert_eq!(v.total_armed_span_frames(), 168_000);
        assert!(v.is_in_pre_roll(48_000));
        assert!(!v.is_in_pre_roll(96_000));
        assert!(v.is_in_punch_zone(96_000));
        assert!(v.is_in_post_roll(192_000));
        assert!(!v.is_in_post_roll(216_000));
    }

    let bad_sr = PunchWindow {
        sample_rate_hz: 1_000,
        ..window
    };
    assert_eq!(bad_sr.validate(), Err(PunchError::InvalidSampleRate));

    let empty_tl = PunchWindow {
        timeline_end_frames: 0,
        ..window
    };
    assert_eq!(empty_tl.validate(), Err(PunchError::EmptyTimeline));

    let bad_range = PunchWindow {
        punch_in_frame: 200_000,
        punch_out_frame: 192_000,
        ..window
    };
    assert_eq!(bad_range.validate(), Err(PunchError::InvalidPunchRange));

    let beyond = PunchWindow {
        punch_out_frame: 500_000,
        ..window
    };
    assert_eq!(beyond.validate(), Err(PunchError::PunchOutBeyondTimeline));

    let underflow = PunchWindow {
        pre_roll_frames: 100_000,
        ..window
    };
    assert_eq!(underflow.validate(), Err(PunchError::PreRollUnderflow));

    let overflow = PunchWindow {
        post_roll_frames: u64::MAX,
        ..window
    };
    assert_eq!(overflow.validate(), Err(PunchError::PostRollOverflow));

    let post_beyond = PunchWindow {
        post_roll_frames: 300_000,
        ..window
    };
    assert_eq!(
        post_beyond.validate(),
        Err(PunchError::PostRollBeyondTimeline)
    );
}

#[test]
fn auto_range_punch_lifecycle_and_mode_switch_guard() -> Result<(), PunchError> {
    let mut machine = PunchMachine::new(PunchMode::AutoRange, sample_window())?;
    assert_eq!(machine.mode(), PunchMode::AutoRange);
    assert_eq!(machine.phase(), PunchPhase::Idle);
    assert_eq!(machine.mode().label_zh(), "自动区间穿插");
    assert_eq!(machine.phase().label_zh(), "空闲");

    machine.set_mode(PunchMode::QuickPunch)?;
    assert_eq!(machine.mode(), PunchMode::QuickPunch);
    assert_eq!(machine.mode().label_zh(), "实时快速穿插");
    assert_eq!(machine.revision(), 1);

    machine.set_mode(PunchMode::AutoRange)?;
    assert_eq!(machine.arm(48_000)?, PunchPhase::PreRolling);
    assert_eq!(
        machine.set_mode(PunchMode::Manual),
        Err(PunchError::ModeSwitchWhileActive)
    );
    assert_eq!(
        machine.advance_to(47_000),
        Err(PunchError::NonMonotonicFrame)
    );

    assert_eq!(machine.advance_to(96_000)?, PunchPhase::Recording);
    assert_eq!(machine.advance_to(192_000)?, PunchPhase::PostRolling);
    assert_eq!(machine.provisional_takes().len(), 1);
    assert_eq!(machine.advance_to(216_000)?, PunchPhase::Committing);
    assert_eq!(machine.commit()?, 1);
    assert_eq!(machine.phase(), PunchPhase::Committed);
    assert_eq!(machine.committed_takes().len(), 1);

    machine.reset()?;
    assert_eq!(machine.phase(), PunchPhase::Idle);
    Ok(())
}

#[test]
fn manual_punch_in_and_out_respects_boundaries() -> Result<(), PunchError> {
    let mut machine = PunchMachine::new(PunchMode::Manual, sample_window())?;
    assert_eq!(machine.mode().label_zh(), "手动穿插");
    assert_eq!(machine.arm(60_000)?, PunchPhase::PreRolling);
    assert_eq!(machine.advance_to(100_000)?, PunchPhase::ArmedWaiting);

    assert_eq!(
        machine.manual_punch_in(90_000),
        Err(PunchError::InvalidManualPunchFrame)
    );
    assert_eq!(machine.manual_punch_in(104_000)?, PunchPhase::Recording);
    assert_eq!(
        machine.manual_punch_out(104_000),
        Err(PunchError::InvalidManualPunchFrame)
    );
    assert_eq!(machine.manual_punch_out(160_000)?, PunchPhase::PostRolling);
    assert_eq!(machine.advance_to(216_000)?, PunchPhase::Committing);
    assert_eq!(machine.commit()?, 1);
    assert_eq!(machine.committed_takes()[0].start_frame, 104_000);
    assert_eq!(machine.committed_takes()[0].end_frame, 160_000);
    Ok(())
}

#[test]
fn loop_take_split_validation_and_generation() -> Result<(), PunchError> {
    let spec = LoopTakeSpec {
        loop_start_frame: 10_000,
        loop_end_frame: 50_000,
        pass_count: 3,
        min_take_frames: 5_000,
    };
    let slices = validate_loop_take_splits(&spec, &[20_000, 35_000])?;
    assert_eq!(slices.len(), 9);
    assert_eq!(slices[0].duration_frames(), 10_000);
    assert!(!slices[0].is_complete_pass);
    assert_eq!(slices[8].pass_index, 2);
    assert_eq!(slices[8].end_frame, 50_000);

    let full_slices = validate_loop_take_splits(&spec, &[])?;
    assert_eq!(full_slices.len(), 3);
    assert!(full_slices[0].is_complete_pass);

    let bad_range = LoopTakeSpec {
        loop_start_frame: 50_000,
        ..spec
    };
    assert_eq!(
        validate_loop_take_splits(&bad_range, &[]),
        Err(PunchError::InvalidLoopRange)
    );

    let too_many_passes = LoopTakeSpec {
        pass_count: MAX_LOOP_PASSES + 1,
        ..spec
    };
    assert_eq!(
        validate_loop_take_splits(&too_many_passes, &[]),
        Err(PunchError::InvalidPassCount)
    );

    assert_eq!(
        validate_loop_take_splits(&spec, &[10_000]),
        Err(PunchError::SplitPointOutOfRange)
    );
    assert_eq!(
        validate_loop_take_splits(&spec, &[30_000, 25_000]),
        Err(PunchError::SplitPointNotAscending)
    );
    assert_eq!(
        validate_loop_take_splits(&spec, &[12_000]),
        Err(PunchError::TakeSliceTooShort)
    );
    Ok(())
}

#[test]
fn crossfade_budget_and_equal_power_curves() -> Result<(), PunchError> {
    let config = CrossfadeBudgetConfig {
        sample_rate_hz: 48_000,
        requested_ms: DEFAULT_CROSSFADE_MS,
        max_overlap_ratio: DEFAULT_MAX_OVERLAP_RATIO,
        left_len_frames: 24_000,
        right_len_frames: 24_000,
        pre_handle_frames: 4_800,
        post_handle_frames: 4_800,
        curve: CrossfadeCurve::EqualPower,
        strict_handles: true,
    };
    let plan = compute_crossfade_budget(&config)?;
    assert_eq!(plan.requested_frames, 480);
    assert_eq!(plan.allocated_frames, 480);
    assert_eq!(plan.half_left_frames, 240);
    assert_eq!(plan.half_right_frames, 240);
    assert!(!plan.clamped_by_segment);
    assert!(!plan.clamped_by_handle);
    assert_eq!(plan.curve.label_zh(), "等功率曲线");

    let (out_gain, in_gain) = CrossfadeCurve::EqualPower.gain_pair(0.5);
    assert!(((out_gain * out_gain + in_gain * in_gain) - 1.0).abs() <= 1e-12);
    assert_eq!(CrossfadeCurve::Linear.label_zh(), "线性曲线");
    assert_eq!(CrossfadeCurve::Linear.gain_pair(0.25), (0.75, 0.25));
    assert_eq!(CrossfadeCurve::SCurve.label_zh(), "平滑曲线");
    assert_eq!(CrossfadeCurve::SCurve.gain_pair(0.5), (0.5, 0.5));

    let clamped = compute_crossfade_budget(&CrossfadeBudgetConfig {
        requested_ms: 40.0,
        left_len_frames: 600,
        right_len_frames: 600,
        pre_handle_frames: 100,
        post_handle_frames: 100,
        strict_handles: false,
        ..config
    })?;
    assert!(clamped.clamped_by_segment);
    assert!(clamped.clamped_by_handle);
    assert_eq!(clamped.allocated_frames, 200);

    let strict_fail = CrossfadeBudgetConfig {
        pre_handle_frames: 10,
        post_handle_frames: 10,
        strict_handles: true,
        ..config
    };
    assert_eq!(
        compute_crossfade_budget(&strict_fail),
        Err(PunchError::InsufficientHandles)
    );

    let bad_ms = CrossfadeBudgetConfig {
        requested_ms: f64::NAN,
        ..config
    };
    assert_eq!(
        compute_crossfade_budget(&bad_ms),
        Err(PunchError::InvalidCrossfadeDuration)
    );

    let bad_ratio = CrossfadeBudgetConfig {
        max_overlap_ratio: 0.8,
        ..config
    };
    assert_eq!(
        compute_crossfade_budget(&bad_ratio),
        Err(PunchError::InvalidOverlapRatio)
    );
    Ok(())
}

#[test]
fn abort_rolls_back_to_exact_snapshot_checksum() -> Result<(), PunchError> {
    let mut machine = PunchMachine::new(PunchMode::AutoRange, sample_window())?;
    assert_eq!(machine.arm(48_000)?, PunchPhase::PreRolling);
    assert_eq!(machine.advance_to(96_000)?, PunchPhase::Recording);
    assert_eq!(machine.advance_to(192_000)?, PunchPhase::PostRolling);
    assert_eq!(machine.advance_to(216_000)?, PunchPhase::Committing);
    assert_eq!(machine.commit()?, 1);
    machine.reset()?;

    let checksum_before = machine.state_checksum();
    let revision_before = machine.revision();

    assert_eq!(machine.arm(48_000)?, PunchPhase::PreRolling);
    assert_eq!(machine.advance_to(96_000)?, PunchPhase::Recording);
    assert_eq!(machine.advance_to(192_000)?, PunchPhase::PostRolling);
    assert_eq!(machine.provisional_takes().len(), 1);

    let report = machine.abort(AbortReason::AudioDeviceUnderrun)?;
    assert_eq!(report.reason.label_zh(), "音频设备欠载");
    assert_eq!(report.discarded_provisional_takes, 1);
    assert_eq!(report.restored_revision, revision_before);
    assert_eq!(report.restored_checksum, checksum_before);
    assert!(report.checksum_matched);
    assert_eq!(machine.phase(), PunchPhase::RolledBack);
    assert_eq!(machine.committed_takes().len(), 1);
    assert_eq!(machine.provisional_takes().len(), 0);
    assert_eq!(machine.abort_count(), 1);
    assert_eq!(
        machine.abort(AbortReason::UserCancelled),
        Err(PunchError::NotInActiveSession)
    );

    let err_display = format!("{}", PunchError::PreRollUnderflow);
    assert!(err_display.contains("预滚"));
    assert_eq!(AbortReason::DiskWriteFailed.label_zh(), "磁盘写入失败");
    Ok(())
}
