use super::{
    AutoCommitPolicy, AutoEventKind, AutoModeEvent, AutoRecordError, AutoRecordMachine,
    AutoRecordMode, AutoWritePhase, AutomationPointSample, CommitHistory,
    DEFAULT_RETURN_DURATION_MS, DEFAULT_SAMPLE_RATE_HZ, ReturnSlopeCurve, ReturnSlopeSpec,
    SUBNORMAL_FLUSH_THRESHOLD, TransitionAction, clamp_sanitized, flush_subnormal,
    lookup_transition, transition_table,
};

fn base_lane() -> Vec<AutomationPointSample> {
    vec![
        AutomationPointSample::new(0, 0.25, false),
        AutomationPointSample::new(480, 0.50, false),
        AutomationPointSample::new(960, 0.75, false),
    ]
}

fn default_machine(mode: AutoRecordMode) -> Result<AutoRecordMachine, AutoRecordError> {
    AutoRecordMachine::new(
        mode,
        0.25,
        base_lane(),
        ReturnSlopeSpec::default(),
        AutoCommitPolicy::default(),
    )
}

#[test]
fn mode_metadata_and_capabilities() {
    assert_eq!(AutoRecordMode::ALL.len(), 6);
    assert_eq!(AutoRecordMode::Off.code(), "off");
    assert_eq!(AutoRecordMode::Read.code(), "read");
    assert_eq!(AutoRecordMode::Write.code(), "write");
    assert_eq!(AutoRecordMode::Touch.code(), "touch");
    assert_eq!(AutoRecordMode::Latch.code(), "latch");
    assert_eq!(AutoRecordMode::Trim.code(), "trim");

    assert_eq!(AutoRecordMode::Off.to_string(), "关闭");
    assert_eq!(AutoRecordMode::Read.to_string(), "读取");
    assert_eq!(AutoRecordMode::Write.to_string(), "覆写");
    assert_eq!(AutoRecordMode::Touch.to_string(), "轻触");
    assert_eq!(AutoRecordMode::Latch.to_string(), "锁定");
    assert_eq!(AutoRecordMode::Trim.to_string(), "微调");

    assert!(!AutoRecordMode::Off.allows_playback_read());
    assert!(AutoRecordMode::Read.allows_playback_read());
    assert!(!AutoRecordMode::Read.allows_write_capture());
    assert!(AutoRecordMode::Write.allows_write_capture());
    assert!(AutoRecordMode::Touch.allows_write_capture());
    assert!(AutoRecordMode::Latch.allows_write_capture());
    assert!(AutoRecordMode::Trim.allows_write_capture());
    assert!(AutoRecordMode::Trim.is_relative_trim());
    assert!(!AutoRecordMode::Touch.is_relative_trim());
}

#[test]
fn transition_table_covers_all_modes() {
    let table = transition_table();
    assert!(table.len() >= 30);
    for mode in AutoRecordMode::ALL {
        assert!(
            table.iter().any(|rule| rule.mode == mode),
            "模式缺少状态转移规则"
        );
    }
    let touch_enter = lookup_transition(
        AutoRecordMode::Touch,
        AutoWritePhase::Reading,
        AutoEventKind::FaderTouched,
    );
    assert!(matches!(
        touch_enter.map(|r| (r.to, r.action)),
        Some((AutoWritePhase::Writing, TransitionAction::BeginWritePass))
    ));
    let latch_release = lookup_transition(
        AutoRecordMode::Latch,
        AutoWritePhase::LatchedWriting,
        AutoEventKind::FaderReleased,
    );
    assert!(matches!(
        latch_release.map(|r| (r.to, r.action)),
        Some((
            AutoWritePhase::LatchedWriting,
            TransitionAction::HoldLastValue
        ))
    ));
}

#[test]
fn write_mode_records_and_falls_back_on_stop() -> Result<(), AutoRecordError> {
    let mut machine = default_machine(AutoRecordMode::Write)?;
    let start = machine.apply_event(100, 0.3, AutoModeEvent::PlaybackStarted)?;
    assert_eq!(start.phase, AutoWritePhase::Writing);
    assert!(machine.is_playing());
    assert!(start.phase.is_capturing());

    let moved = machine.apply_event(200, 0.3, AutoModeEvent::FaderMoved { value: 0.65 })?;
    assert_eq!(moved.output_value, 0.65);

    let released = machine.apply_event(300, 0.3, AutoModeEvent::FaderReleased)?;
    assert_eq!(released.phase, AutoWritePhase::Writing);
    assert!(!machine.is_touched());

    let stopped = machine.apply_event(400, 0.5, AutoModeEvent::PlaybackStopped)?;
    assert!(!machine.is_playing());
    assert_eq!(stopped.mode, AutoRecordMode::Touch);
    assert_eq!(stopped.phase, AutoWritePhase::ArmedIdle);

    let receipt = match stopped.committed {
        Some(r) => r,
        None => {
            assert!(false, "停止播放应提交录制段落");
            return Ok(());
        }
    };
    assert_eq!(receipt.mode, AutoRecordMode::Write);
    assert_eq!(receipt.fallback_mode, Some(AutoRecordMode::Touch));
    assert_eq!(receipt.committed_points, 3);
    assert_eq!(machine.history().undo_len(), 1);
    assert_eq!(machine.history().redo_len(), 0);
    Ok(())
}

#[test]
fn touch_mode_return_slope_and_re_touch() -> Result<(), AutoRecordError> {
    let slope = ReturnSlopeSpec::new(
        DEFAULT_RETURN_DURATION_MS,
        DEFAULT_SAMPLE_RATE_HZ,
        ReturnSlopeCurve::Exponential,
    )?;
    assert_eq!(slope.total_frames(), 7200);
    assert_eq!(slope.evaluate_blend(0), 0.0);
    assert_eq!(slope.evaluate_blend(7200), 1.0);
    let mid = slope.evaluate_value(0.9, 0.3, 3600);
    assert!(mid > 0.3 && mid < 0.9);

    let linear = ReturnSlopeSpec::new(100.0, 1000.0, ReturnSlopeCurve::Linear)?;
    assert!((linear.evaluate_blend(50) - 0.5).abs() < 1e-12);
    let scurve = ReturnSlopeSpec::new(100.0, 1000.0, ReturnSlopeCurve::SCurve)?;
    assert!((scurve.evaluate_blend(50) - 0.5).abs() < 1e-12);

    let mut machine = AutoRecordMachine::new(
        AutoRecordMode::Touch,
        0.3,
        base_lane(),
        linear,
        AutoCommitPolicy::default(),
    )?;
    machine.apply_event(0, 0.3, AutoModeEvent::PlaybackStarted)?;
    assert_eq!(machine.phase(), AutoWritePhase::Reading);

    machine.apply_event(100, 0.3, AutoModeEvent::FaderTouched { value: 0.8 })?;
    assert_eq!(machine.phase(), AutoWritePhase::Writing);
    assert!(machine.is_touched());

    machine.apply_event(120, 0.3, AutoModeEvent::FaderReleased)?;
    assert_eq!(machine.phase(), AutoWritePhase::ReturningToLane);
    assert!(!machine.is_touched());

    let halfway = machine.advance_return_slope(150, 50, 0.2)?;
    assert_eq!(halfway.phase, AutoWritePhase::ReturningToLane);
    assert!((halfway.output_value - 0.5).abs() < 1e-12);

    let finished = machine.advance_return_slope(200, 50, 0.2)?;
    assert_eq!(finished.phase, AutoWritePhase::Reading);
    assert!((finished.output_value - 0.2).abs() < 1e-12);
    assert!(finished.committed.is_some());
    Ok(())
}

#[test]
fn latch_mode_holds_until_stop_or_loop() -> Result<(), AutoRecordError> {
    let mut machine = default_machine(AutoRecordMode::Latch)?;
    machine.apply_event(0, 0.25, AutoModeEvent::PlaybackStarted)?;
    machine.apply_event(100, 0.25, AutoModeEvent::FaderTouched { value: 0.82 })?;
    assert_eq!(machine.phase(), AutoWritePhase::LatchedWriting);

    let released = machine.apply_event(150, 0.25, AutoModeEvent::FaderReleased)?;
    assert_eq!(released.phase, AutoWritePhase::LatchedWriting);
    assert_eq!(released.output_value, 0.82);

    let wrapped = machine.apply_event(480, 0.5, AutoModeEvent::LoopWrapped)?;
    assert_eq!(wrapped.phase, AutoWritePhase::Reading);
    assert!(wrapped.committed.is_some());
    Ok(())
}

#[test]
fn trim_mode_applies_relative_offset_and_returns_to_zero() -> Result<(), AutoRecordError> {
    let linear = ReturnSlopeSpec::new(100.0, 1000.0, ReturnSlopeCurve::Linear)?;
    let mut machine = AutoRecordMachine::new(
        AutoRecordMode::Trim,
        0.4,
        base_lane(),
        linear,
        AutoCommitPolicy::default(),
    )?;
    machine.apply_event(0, 0.4, AutoModeEvent::PlaybackStarted)?;
    assert_eq!(machine.phase(), AutoWritePhase::TrimIdle);

    let touch = machine.apply_event(100, 0.4, AutoModeEvent::FaderTouched { value: 0.1 })?;
    assert_eq!(touch.phase, AutoWritePhase::TrimWriting);
    assert!((touch.output_value - 0.5).abs() < 1e-12);
    assert!((machine.trim_offset() - 0.1).abs() < 1e-12);

    let moved = machine.apply_event(140, 0.4, AutoModeEvent::FaderMoved { value: -0.2 })?;
    assert!((moved.output_value - 0.2).abs() < 1e-12);

    machine.apply_event(160, 0.4, AutoModeEvent::FaderReleased)?;
    assert_eq!(machine.phase(), AutoWritePhase::ReturningToLane);

    let done = machine.advance_return_slope(260, 100, 0.4)?;
    assert_eq!(done.phase, AutoWritePhase::TrimIdle);
    assert_eq!(machine.trim_offset(), 0.0);
    assert!(done.committed.is_some());
    Ok(())
}

#[test]
fn undo_and_redo_restore_snapshots() -> Result<(), AutoRecordError> {
    let mut machine = default_machine(AutoRecordMode::Touch)?;
    let original = machine.lane_points().to_vec();

    machine.apply_event(0, 0.25, AutoModeEvent::PlaybackStarted)?;
    machine.apply_event(240, 0.25, AutoModeEvent::FaderTouched { value: 0.9 })?;
    machine.apply_event(480, 0.50, AutoModeEvent::FaderMoved { value: 0.1 })?;
    let stopped = machine.apply_event(600, 0.50, AutoModeEvent::PlaybackStopped)?;
    assert!(stopped.committed.is_some());
    let after = machine.lane_points().to_vec();
    assert_ne!(original, after);

    let undone = machine.undo_last_commit();
    assert!(undone.is_some());
    assert_eq!(machine.lane_points(), original.as_slice());
    assert_eq!(machine.history().undo_len(), 0);
    assert_eq!(machine.history().redo_len(), 1);

    let redone = machine.redo_last_commit();
    assert!(redone.is_some());
    assert_eq!(machine.lane_points(), after.as_slice());
    assert_eq!(machine.history().undo_len(), 1);
    assert_eq!(machine.history().redo_len(), 0);
    Ok(())
}

#[test]
fn read_off_and_cancel_and_mode_switch() -> Result<(), AutoRecordError> {
    let mut machine = default_machine(AutoRecordMode::Off)?;
    let off_play = machine.apply_event(0, 0.25, AutoModeEvent::PlaybackStarted)?;
    assert_eq!(off_play.phase, AutoWritePhase::Bypassed);

    let switch_read = machine.apply_event(
        10,
        0.25,
        AutoModeEvent::ModeChanged {
            target: AutoRecordMode::Read,
        },
    )?;
    assert_eq!(switch_read.mode, AutoRecordMode::Read);
    assert_eq!(switch_read.phase, AutoWritePhase::Reading);
    let read_touch = machine.apply_event(20, 0.25, AutoModeEvent::FaderTouched { value: 0.9 })?;
    assert_eq!(read_touch.output_value, 0.25);

    machine.apply_event(
        30,
        0.25,
        AutoModeEvent::ModeChanged {
            target: AutoRecordMode::Write,
        },
    )?;
    machine.apply_event(40, 0.25, AutoModeEvent::PlaybackStarted)?;
    let canceled = machine.apply_event(50, 0.25, AutoModeEvent::CancelPass)?;
    assert_eq!(canceled.phase, AutoWritePhase::ArmedIdle);
    assert_eq!(machine.history().undo_len(), 0);
    Ok(())
}

#[test]
fn sanitization_and_validation_errors_are_chinese() {
    assert_eq!(flush_subnormal(SUBNORMAL_FLUSH_THRESHOLD * 0.1), 0.0);
    assert_eq!(clamp_sanitized(f64::NAN, 0.4, 0.0, 1.0), 0.4);
    assert_eq!(clamp_sanitized(f64::INFINITY, 0.4, 0.0, 1.0), 0.4);
    assert_eq!(clamp_sanitized(2.5, 0.4, 0.0, 1.0), 1.0);
    assert_eq!(clamp_sanitized(-1.5, 0.4, 0.0, 1.0), 0.0);

    let invalid_range = AutoCommitPolicy {
        min_value: 1.0,
        max_value: 0.0,
        ..AutoCommitPolicy::default()
    };
    let err_range = invalid_range.validate();
    assert!(err_range.is_err());
    if let Err(err) = err_range {
        assert!(err.to_string().contains("参数值域无效"));
    }

    let err_dur = ReturnSlopeSpec::new(-1.0, 48_000.0, ReturnSlopeCurve::Linear);
    assert!(err_dur.is_err());
    if let Err(err) = err_dur {
        assert!(err.to_string().contains("回退时长无效"));
    }

    let err_sr = ReturnSlopeSpec::new(100.0, 0.0, ReturnSlopeCurve::Linear);
    assert!(err_sr.is_err());
    if let Err(err) = err_sr {
        assert!(err.to_string().contains("采样率无效"));
    }

    let err_hist = CommitHistory::new(0);
    assert!(err_hist.is_err());
    if let Err(err) = err_hist {
        assert!(err.to_string().contains("撤销历史深度无效"));
    }

    let err_cap = AutoCommitPolicy {
        max_pass_samples: 0,
        ..AutoCommitPolicy::default()
    }
    .validate();
    assert!(err_cap.is_err());
    if let Err(err) = err_cap {
        assert!(err.to_string().contains("单次录制缓冲容量无效"));
    }

    let err_trans = AutoRecordError::UnsupportedTransition {
        mode: AutoRecordMode::Off,
        phase: AutoWritePhase::Bypassed,
        event: AutoEventKind::CancelPass,
    };
    assert!(err_trans.to_string().contains("不支持的状态转移"));
}
