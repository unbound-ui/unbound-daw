use super::*;

#[test]
fn config_defaults_and_validation() -> Result<(), SpecError> {
    let cfg = AutomationModeConfig::default_config();
    cfg.validate()?;
    assert_eq!(cfg.sample_rate_hz, default_sample_rate_hz());
    assert_eq!(cfg.touch_return_ms, default_touch_return_ms());
    assert_eq!(cfg.return_duration_frames(), 7_200);
    assert_eq!(cfg.max_pass_events, max_pass_events());
    assert_eq!(max_spec_lanes(), 256);

    let mut bad = cfg;
    bad.sample_rate_hz = 100.0;
    assert_eq!(bad.validate(), Err(SpecError::InvalidSampleRate));

    let mut bad = cfg;
    bad.touch_return_ms = -1.0;
    assert_eq!(bad.validate(), Err(SpecError::InvalidReturnDuration));

    let mut bad = cfg;
    bad.return_curve = ReturnCurve::Exponential { tension: f64::NAN };
    assert_eq!(bad.validate(), Err(SpecError::InvalidCurveTension));

    let mut bad = cfg;
    bad.value_min = 1.0;
    bad.value_max = 1.0;
    assert_eq!(bad.validate(), Err(SpecError::InvalidValueRange));

    let mut bad = cfg;
    bad.trim_min = 0.5;
    bad.trim_max = -0.5;
    assert_eq!(bad.validate(), Err(SpecError::InvalidTrimRange));

    let mut bad = cfg;
    bad.max_pass_events = 0;
    assert_eq!(bad.validate(), Err(SpecError::InvalidPassLimit));

    assert!(SpecError::InvalidSampleRate.to_string().contains("采样率"));
    Ok(())
}

#[test]
fn read_mode_ignores_writes_during_playback() -> Result<(), SpecError> {
    let cfg = AutomationModeConfig::default_config();
    let mut fsm = AutomationLaneFsm::new(1, cfg, AutomationMode::Read, 0.25)?;
    let _ = fsm.on_transport(TransportEvent::Play, 0, 0.30)?;
    let out = fsm.on_touch_down(100, 0.90, 0.35)?;
    assert_eq!(out.next_state, WriteActivityState::PlaybackReading);
    assert!((out.output_value - 0.35).abs() < 1e-12);
    assert!(!fsm.has_active_pass());

    let out = fsm.on_value_input(200, 0.10, 0.40)?;
    assert_eq!(out.next_state, WriteActivityState::PlaybackReading);
    assert!((out.output_value - 0.40).abs() < 1e-12);

    let out = fsm.on_transport(TransportEvent::Stop, 300, 0.40)?;
    assert!(out.committed_pass.is_none());
    Ok(())
}

#[test]
fn touch_mode_write_smooth_return_and_commit() -> Result<(), SpecError> {
    let mut cfg = AutomationModeConfig::default_config();
    cfg.sample_rate_hz = 48_000.0;
    cfg.touch_return_ms = 100.0;
    cfg.return_curve = ReturnCurve::Linear;
    let mut fsm = AutomationLaneFsm::new(2, cfg, AutomationMode::Touch, 0.2)?;

    let _ = fsm.on_transport(TransportEvent::Play, 0, 0.2)?;
    let down = fsm.on_touch_down(1_000, 0.8, 0.2)?;
    assert_eq!(down.kind, TransitionKind::EnterTouchWrite);
    assert_eq!(down.next_state, WriteActivityState::TouchWriting);
    assert!((down.output_value - 0.8).abs() < 1e-12);

    let mid = fsm.on_value_input(2_000, 0.6, 0.2)?;
    assert_eq!(mid.next_state, WriteActivityState::TouchWriting);
    assert!((mid.output_value - 0.6).abs() < 1e-12);

    let up = fsm.on_touch_up(3_000, 0.2)?;
    assert_eq!(up.kind, TransitionKind::BeginReturn);
    assert_eq!(up.next_state, WriteActivityState::ReturningToPlayback);
    assert!(fsm.return_smoother_active());

    let half = fsm.step_frame(5_400, 0.2)?;
    assert_eq!(half.next_state, WriteActivityState::ReturningToPlayback);
    assert!((half.output_value - 0.4).abs() < 1e-9);

    let done = fsm.step_frame(7_800, 0.2)?;
    assert_eq!(done.kind, TransitionKind::FinishReturn);
    assert_eq!(done.next_state, WriteActivityState::ArmedWaiting);
    assert!((done.output_value - 0.2).abs() < 1e-9);
    assert!(!fsm.return_smoother_active());
    let pass = done.committed_pass;
    assert!(pass.is_some());
    if let Some(p) = pass {
        assert_eq!(p.lane_id, 2);
        assert_eq!(p.start_frame, 1_000);
        assert_eq!(p.end_frame, 7_800);
        assert!(p.point_count() >= 3);
    }
    assert_eq!(fsm.total_committed_passes(), 1);
    Ok(())
}

#[test]
fn touch_mode_re_touch_cancels_return() -> Result<(), SpecError> {
    let mut cfg = AutomationModeConfig::default_config();
    cfg.touch_return_ms = 200.0;
    let mut fsm = AutomationLaneFsm::new(3, cfg, AutomationMode::Touch, 0.1)?;
    let _ = fsm.on_transport(TransportEvent::Play, 0, 0.1)?;
    let _ = fsm.on_touch_down(100, 0.9, 0.1)?;
    let _ = fsm.on_touch_up(200, 0.1)?;
    assert!(fsm.return_smoother_active());

    let resumed = fsm.on_touch_down(500, 0.7, 0.1)?;
    assert_eq!(resumed.kind, TransitionKind::CancelReturnResumeWrite);
    assert_eq!(resumed.next_state, WriteActivityState::TouchWriting);
    assert!(!fsm.return_smoother_active());
    assert!((resumed.output_value - 0.7).abs() < 1e-12);
    Ok(())
}

#[test]
fn latch_mode_holds_after_release_until_stop() -> Result<(), SpecError> {
    let cfg = AutomationModeConfig::default_config();
    let mut fsm = AutomationLaneFsm::new(4, cfg, AutomationMode::Latch, 0.2)?;
    let _ = fsm.on_transport(TransportEvent::Play, 0, 0.2)?;

    let down = fsm.on_touch_down(500, 0.75, 0.2)?;
    assert_eq!(down.kind, TransitionKind::EnterLatchWrite);
    assert_eq!(down.next_state, WriteActivityState::LatchWriting);

    let up = fsm.on_touch_up(1_000, 0.1)?;
    assert_eq!(up.next_state, WriteActivityState::LatchWriting);
    assert!((up.output_value - 0.75).abs() < 1e-12);

    let step = fsm.step_frame(2_000, 0.05)?;
    assert_eq!(step.next_state, WriteActivityState::LatchWriting);
    assert!((step.output_value - 0.75).abs() < 1e-12);

    let stop = fsm.on_transport(TransportEvent::Stop, 3_000, 0.05)?;
    assert_eq!(stop.kind, TransitionKind::CommitPass);
    assert_eq!(stop.next_state, WriteActivityState::ArmedWaiting);
    assert!(stop.committed_pass.is_some());
    Ok(())
}

#[test]
fn write_mode_auto_downgrades_on_stop() -> Result<(), SpecError> {
    let mut cfg = AutomationModeConfig::default_config();
    cfg.write_stop_policy = WriteStopPolicy::DowngradeWriteToLatch;
    let mut fsm = AutomationLaneFsm::new(5, cfg, AutomationMode::Write, 0.5)?;
    let play = fsm.on_transport(TransportEvent::Play, 0, 0.1)?;
    assert_eq!(play.kind, TransitionKind::EnterWrite);
    assert_eq!(play.next_state, WriteActivityState::WriteOverwriting);
    assert!((play.output_value - 0.5).abs() < 1e-12);

    let stop = fsm.on_transport(TransportEvent::Stop, 4_000, 0.1)?;
    assert_eq!(stop.kind, TransitionKind::SafeDowngrade);
    assert_eq!(stop.mode_after, AutomationMode::Latch);
    assert_eq!(fsm.mode(), AutomationMode::Latch);
    assert!(stop.committed_pass.is_some());
    Ok(())
}

#[test]
fn trim_mode_applies_relative_offset_and_commit_policy() -> Result<(), SpecError> {
    let mut cfg = AutomationModeConfig::default_config();
    cfg.trim_commit_policy = TrimCommitPolicy::KeepOffset;
    cfg.trim_glide_ms = 0.0;
    let mut fsm = AutomationLaneFsm::new(6, cfg, AutomationMode::Trim, 0.5)?;
    let _ = fsm.on_transport(TransportEvent::Play, 0, 0.5)?;

    let down = fsm.on_touch_down(100, 0.7, 0.5)?;
    assert_eq!(down.kind, TransitionKind::EnterTrimWrite);
    assert!((fsm.trim_offset() - 0.2).abs() < 1e-12);
    assert!((down.output_value - 0.7).abs() < 1e-12);

    let up = fsm.on_touch_up(200, 0.4)?;
    assert_eq!(up.next_state, WriteActivityState::TrimReading);
    assert!((up.output_value - 0.6).abs() < 1e-12);

    let _ = fsm.on_transport(TransportEvent::Stop, 300, 0.4)?;
    assert!((fsm.trim_offset() - 0.2).abs() < 1e-12);

    fsm.reset_trim_offset();
    assert!((fsm.trim_offset()).abs() < 1e-12);
    Ok(())
}

#[test]
fn non_finite_and_subnormal_values_are_sanitized() -> Result<(), SpecError> {
    assert_eq!(flush_subnormal(1e-30, 0.5), 0.0);
    assert_eq!(sanitize_finite(f64::NAN, 0.25), 0.25);
    assert_eq!(sanitize_finite(f64::INFINITY, 0.75), 0.75);

    let cfg = AutomationModeConfig::default_config();
    let mut fsm = AutomationLaneFsm::new(7, cfg, AutomationMode::Touch, 0.5)?;
    let _ = fsm.on_transport(TransportEvent::Play, 0, 0.5)?;
    let out = fsm.on_touch_down(10, f64::NAN, f64::NEG_INFINITY)?;
    assert!(out.output_value.is_finite());
    assert!(out.output_value >= cfg.value_min && out.output_value <= cfg.value_max);

    let backward = fsm.step_frame(5, 0.5);
    assert_eq!(backward, Err(SpecError::InvalidSampleFrame));
    Ok(())
}

#[test]
fn bank_multi_lane_operations_and_limits() -> Result<(), SpecError> {
    let cfg = AutomationModeConfig::default_config();
    let mut bank = AutomationModeSpecBank::new(cfg)?;
    bank.register_lane(10, AutomationMode::Touch, 0.2)?;
    bank.register_lane(20, AutomationMode::Latch, 0.4)?;
    assert_eq!(
        bank.register_lane(10, AutomationMode::Read, 0.0),
        Err(SpecError::DuplicateLaneId)
    );
    assert_eq!(bank.lane_count(), 2);

    let mut playback = BTreeMap::new();
    playback.insert(10, 0.2);
    playback.insert(20, 0.4);
    let _ = bank.on_transport_all(TransportEvent::Play, 0, &playback)?;
    if let Some(fsm) = bank.lane_mut(10) {
        let _ = fsm.on_touch_down(100, 0.8, 0.2)?;
    }
    assert_eq!(bank.active_writing_lanes(), vec![10]);

    let _ = bank.set_all_modes(AutomationMode::Read, 200, &playback)?;
    assert!(bank.active_writing_lanes().is_empty());

    bank.remove_lane(20)?;
    assert_eq!(bank.remove_lane(99), Err(SpecError::LaneNotFound));
    assert_eq!(bank.lane_count(), 1);
    Ok(())
}

#[test]
fn return_curves_monotonic_and_bounded() -> Result<(), SpecError> {
    let curves = [
        ReturnCurve::Linear,
        ReturnCurve::EqualPower,
        ReturnCurve::Exponential { tension: 2.5 },
        ReturnCurve::SCurve,
    ];
    for curve in curves {
        curve.validate()?;
        let mut prev = 0.0;
        for step in 0..=20 {
            let t = (step as f64) / 20.0;
            let v = curve.shape(t);
            assert!(v.is_finite());
            assert!(v >= 0.0 && v <= 1.0);
            assert!(v + 1e-12 >= prev);
            prev = v;
        }
        assert!((curve.shape(0.0)).abs() < 1e-12);
        assert!((curve.shape(1.0) - 1.0).abs() < 1e-12);
    }
    Ok(())
}
