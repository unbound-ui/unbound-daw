use super::{
    AutomationCurve, AutomationMode, AutomationModeError, AutomationPoint,
    AutomationSessionCoordinator, CommitTrigger, GlideCurveShape, GlideRampConfig, GlideRampState,
    LaneAutomationMachine, LaneConfig, LaneWritePhase, ParameterKey, ParameterScaleKind,
    PunchWindow, TouchReleasePolicy, TransportState, TrimMergeStrategy, WriteDowngradePolicy,
    apply_trim_delta,
};
use std::collections::BTreeSet;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn sample_ramp_curve() -> Result<AutomationCurve, AutomationModeError> {
    AutomationCurve::from_points(
        0.2,
        vec![
            AutomationPoint::linear(0, 0.2)?,
            AutomationPoint::linear(1000, 0.8)?,
            AutomationPoint::linear(2000, 0.4)?,
        ],
    )
}

#[test]
fn test_mode_metadata_and_downgrade_targets() {
    let modes = [
        AutomationMode::Off,
        AutomationMode::Read,
        AutomationMode::Touch,
        AutomationMode::Latch,
        AutomationMode::Write,
        AutomationMode::TrimTouch,
        AutomationMode::TrimLatch,
        AutomationMode::Preview,
    ];
    for m in modes {
        assert!(!m.display_name().is_empty());
    }
    assert!(!AutomationMode::Off.reads_existing_curve());
    assert!(AutomationMode::Read.reads_existing_curve());
    assert!(!AutomationMode::Read.can_write_during_playback());
    assert!(AutomationMode::Touch.is_touch_glide_mode());
    assert!(AutomationMode::TrimTouch.is_trim_mode());
    assert!(AutomationMode::TrimLatch.is_latching_mode());
    assert!(AutomationMode::Preview.is_preview_mode());
    assert_eq!(
        WriteDowngradePolicy::DowngradeToTouch.target_mode(),
        AutomationMode::Touch
    );
    assert_eq!(
        WriteDowngradePolicy::DowngradeToLatch.target_mode(),
        AutomationMode::Latch
    );
    assert_eq!(
        WriteDowngradePolicy::DowngradeToRead.target_mode(),
        AutomationMode::Read
    );
    assert_eq!(
        WriteDowngradePolicy::KeepWriteArmed.target_mode(),
        AutomationMode::Write
    );
}

#[test]
fn test_off_and_read_modes_do_not_modify_curve() -> Result<(), AutomationModeError> {
    let curve = sample_ramp_curve()?;
    let cfg_off = LaneConfig::standard(
        1,
        ParameterKey::new(1, 0, 10),
        AutomationMode::Off,
        100.0,
        1000.0,
    )?;
    let mut off_lane = LaneAutomationMachine::new(cfg_off, curve.clone())?;
    off_lane.set_manual_static_value(0.65)?;
    assert_eq!(
        off_lane.on_transport_start(0, None)?.phase,
        LaneWritePhase::BypassedOff
    );
    let mid = off_lane.on_tick(500, None)?;
    assert!(approx_eq(mid.effective_value, 0.65, 1e-9));
    assert!(approx_eq(mid.underlying_value, 0.5, 1e-9));
    assert!(off_lane.on_transport_stop(1000)?.commit_receipt.is_none());

    let cfg_read = LaneConfig::standard(
        2,
        ParameterKey::new(1, 0, 11),
        AutomationMode::Read,
        100.0,
        1000.0,
    )?;
    let mut read_lane = LaneAutomationMachine::new(cfg_read, curve)?;
    read_lane.on_transport_start(0, None)?;
    let touched = read_lane.on_touch_down(500, 0.95, None)?;
    assert_eq!(touched.phase, LaneWritePhase::ReadingOnly);
    assert!(approx_eq(touched.effective_value, 0.5, 1e-9));
    read_lane.on_control_move(600, 0.1, None)?;
    read_lane.on_touch_up(700)?;
    assert!(read_lane.on_transport_stop(1000)?.commit_receipt.is_none());
    assert!(approx_eq(read_lane.curve().evaluate_at(500), 0.5, 1e-9));
    Ok(())
}

#[test]
fn test_touch_mode_glide_return_to_moving_curve() -> Result<(), AutomationModeError> {
    let mut cfg = LaneConfig::standard(
        10,
        ParameterKey::new(2, 0, 1),
        AutomationMode::Touch,
        200.0,
        1000.0,
    )?;
    cfg.glide_config.shape = GlideCurveShape::Linear;
    cfg.commit_thinning_epsilon = 0.0;
    let mut lane = LaneAutomationMachine::new(cfg, sample_ramp_curve()?)?;
    lane.on_transport_start(0, None)?;
    assert_eq!(
        lane.on_touch_down(200, 0.9, None)?.phase,
        LaneWritePhase::WritingAbsolute
    );
    lane.on_tick(300, None)?;
    let up = lane.on_touch_up(400)?;
    assert_eq!(up.phase, LaneWritePhase::GlidingReturnToCurve);
    assert!(up.commit_receipt.is_none());

    let mid = lane.on_tick(500, None)?;
    assert!(approx_eq(mid.underlying_value, 0.5, 1e-9));
    assert!(approx_eq(mid.effective_value, 0.7, 1e-6));

    let end = lane.on_tick(600, None)?;
    assert_eq!(end.phase, LaneWritePhase::ArmedWaitingTouch);
    assert!(approx_eq(end.effective_value, 0.56, 1e-6));
    if let Some(r) = end.commit_receipt {
        assert_eq!(r.trigger, CommitTrigger::TouchGlideCompleted);
        assert_eq!(r.summary.start_tick, 200);
        assert_eq!(r.summary.end_tick, 600);
    } else {
        assert!(end.commit_receipt.is_some());
    }
    assert!(approx_eq(lane.curve().evaluate_at(300), 0.9, 1e-6));
    assert!(approx_eq(lane.curve().evaluate_at(500), 0.7, 1e-6));
    assert!(approx_eq(lane.curve().evaluate_at(1000), 0.8, 1e-6));
    Ok(())
}

#[test]
fn test_touch_immediate_snap_and_proportional_glide() -> Result<(), AutomationModeError> {
    let mut cfg = LaneConfig::standard(
        11,
        ParameterKey::new(2, 0, 2),
        AutomationMode::Touch,
        1000.0,
        1000.0,
    )?;
    cfg.glide_config.release_policy = TouchReleasePolicy::ImmediateSnap;
    let mut snap_lane = LaneAutomationMachine::new(cfg, AutomationCurve::new(0.2)?)?;
    snap_lane.on_transport_start(0, None)?;
    snap_lane.on_touch_down(100, 0.8, None)?;
    let up = snap_lane.on_touch_up(200)?;
    assert_eq!(up.phase, LaneWritePhase::ArmedWaitingTouch);
    assert!(up.commit_receipt.is_some());

    let prop_cfg = GlideRampConfig::new(
        1000.0,
        GlideCurveShape::SCurveSmoothstep,
        TouchReleasePolicy::ProportionalDistanceGlide,
        1000.0,
    )?;
    assert_eq!(
        GlideRampState::start_absolute(100, 0.4, 0.2, prop_cfg).end_tick,
        300
    );
    assert_eq!(
        GlideRampState::start_absolute(100, 1.0, 0.2, prop_cfg).end_tick,
        900
    );
    Ok(())
}

#[test]
fn test_latch_holds_after_release_until_stop_or_punch_out() -> Result<(), AutomationModeError> {
    let curve = sample_ramp_curve()?;
    let cfg = LaneConfig::standard(
        20,
        ParameterKey::new(3, 0, 1),
        AutomationMode::Latch,
        150.0,
        1000.0,
    )?;
    let mut lane = LaneAutomationMachine::new(cfg, curve.clone())?;
    lane.on_transport_start(0, None)?;
    assert!(!lane.on_tick(100, None)?.is_latched);
    lane.on_touch_down(200, 0.75, None)?;
    let rel = lane.on_touch_up(250)?;
    assert!(rel.is_latched && !rel.is_touched);
    assert!(approx_eq(
        lane.on_tick(800, None)?.effective_value,
        0.75,
        1e-9
    ));
    let stop = lane.on_transport_stop(900)?;
    assert!(!stop.is_latched);
    assert!(stop.commit_receipt.is_some());
    assert!(approx_eq(lane.curve().evaluate_at(600), 0.75, 1e-6));

    let mut punched = LaneAutomationMachine::new(cfg, curve)?;
    let punch = PunchWindow::new(100, 500)?;
    punched.on_transport_start(0, Some(punch))?;
    punched.on_tick(150, Some(punch))?;
    punched.on_touch_down(200, 0.9, Some(punch))?;
    punched.on_touch_up(250)?;
    let out = punched.on_tick(500, Some(punch))?;
    assert!(!out.is_latched);
    assert!(out.commit_receipt.is_some());
    if let Some(r) = out.commit_receipt {
        assert_eq!(r.trigger, CommitTrigger::PunchOut);
    }
    assert!(approx_eq(punched.curve().evaluate_at(400), 0.9, 1e-6));
    assert!(approx_eq(punched.curve().evaluate_at(1000), 0.8, 1e-6));
    Ok(())
}

#[test]
fn test_write_overwrites_and_auto_downgrades_on_stop_and_loop() -> Result<(), AutomationModeError> {
    let curve = sample_ramp_curve()?;
    let mut cfg = LaneConfig::standard(
        30,
        ParameterKey::new(4, 0, 1),
        AutomationMode::Write,
        100.0,
        1000.0,
    )?;
    cfg.write_downgrade_policy = WriteDowngradePolicy::DowngradeToTouch;
    let mut lane = LaneAutomationMachine::new(cfg, curve.clone())?;
    lane.set_manual_static_value(0.35)?;
    assert_eq!(
        lane.on_transport_start(0, None)?.phase,
        LaneWritePhase::WritingAbsolute
    );
    lane.on_control_move(400, 0.65, None)?;
    let stop = lane.on_transport_stop(1000)?;
    assert_eq!(lane.mode(), AutomationMode::Touch);
    assert_eq!(stop.mode_downgraded_to, Some(AutomationMode::Touch));
    assert_eq!(lane.downgrade_count(), 1);
    assert!(approx_eq(lane.curve().evaluate_at(800), 0.65, 1e-6));

    assert_eq!(
        lane.on_transport_start(0, None)?.phase,
        LaneWritePhase::ArmedWaitingTouch
    );
    lane.on_tick(800, None)?;
    assert!(lane.on_transport_stop(1000)?.commit_receipt.is_none());

    cfg.write_downgrade_policy = WriteDowngradePolicy::DowngradeToLatch;
    let mut loop_lane = LaneAutomationMachine::new(cfg, curve)?;
    loop_lane.on_transport_start(0, None)?;
    loop_lane.on_control_move(500, 0.9, None)?;
    let wrap = loop_lane.on_loop_wrap(1000, 0, None)?;
    assert_eq!(loop_lane.mode(), AutomationMode::Latch);
    assert_eq!(wrap.mode_downgraded_to, Some(AutomationMode::Latch));
    Ok(())
}

#[test]
fn test_trim_touch_glide_to_zero_and_relative_merge() -> Result<(), AutomationModeError> {
    let mut cfg = LaneConfig::standard(
        40,
        ParameterKey::new(5, 0, 1),
        AutomationMode::TrimTouch,
        200.0,
        1000.0,
    )?;
    cfg.glide_config.shape = GlideCurveShape::Linear;
    cfg.commit_thinning_epsilon = 0.0;
    let mut lane = LaneAutomationMachine::new(cfg, sample_ramp_curve()?)?;
    lane.on_transport_start(0, None)?;
    lane.on_touch_down(200, 0.5, None)?;
    let moved = lane.on_control_move(200, 0.7, None)?;
    assert!(approx_eq(moved.applied_trim_delta, 0.2, 1e-9));
    assert!(approx_eq(moved.effective_value, 0.52, 1e-6));
    lane.on_tick(400, None)?;
    assert_eq!(
        lane.on_touch_up(400)?.phase,
        LaneWritePhase::GlidingTrimDeltaToZero
    );
    assert!(approx_eq(
        lane.on_tick(500, None)?.applied_trim_delta,
        0.1,
        1e-6
    ));
    let done = lane.on_tick(600, None)?;
    assert_eq!(done.phase, LaneWritePhase::ArmedWaitingTouch);
    assert!(done.commit_receipt.is_some());
    assert!(approx_eq(lane.curve().evaluate_at(400), 0.64, 1e-6));
    assert!(approx_eq(lane.curve().evaluate_at(600), 0.56, 1e-6));
    Ok(())
}

#[test]
fn test_trim_latch_clamps_and_commits_on_stop() -> Result<(), AutomationModeError> {
    let mut cfg = LaneConfig::standard(
        41,
        ParameterKey::new(5, 0, 2),
        AutomationMode::TrimLatch,
        100.0,
        1000.0,
    )?;
    cfg.commit_thinning_epsilon = 0.0;
    let mut lane = LaneAutomationMachine::new(cfg, sample_ramp_curve()?)?;
    lane.on_transport_start(0, None)?;
    let trim_in = lane.on_trim_delta_input(500, 0.35, None)?;
    assert!(trim_in.is_latched && approx_eq(trim_in.effective_value, 0.85, 1e-6));
    lane.on_touch_up(600)?;
    assert!(approx_eq(
        lane.on_tick(1000, None)?.effective_value,
        1.0,
        1e-6
    ));
    let stop = lane.on_transport_stop(1500)?;
    if let Some(r) = stop.commit_receipt {
        assert!(r.summary.clipped_count >= 1);
        assert!(approx_eq(r.summary.max_abs_delta, 0.35, 1e-9));
    } else {
        assert!(stop.commit_receipt.is_some());
    }
    assert!(approx_eq(lane.curve().evaluate_at(1000), 1.0, 1e-6));
    assert!(approx_eq(lane.curve().evaluate_at(1500), 0.95, 1e-6));
    Ok(())
}

#[test]
fn test_trim_strategies_and_scales() -> Result<(), AutomationModeError> {
    assert!(approx_eq(
        apply_trim_delta(
            0.6,
            0.5,
            TrimMergeStrategy::HeadroomProportional,
            ParameterScaleKind::Linear
        )
        .0,
        0.8,
        1e-9
    ));
    assert!(approx_eq(
        apply_trim_delta(
            0.6,
            -0.5,
            TrimMergeStrategy::HeadroomProportional,
            ParameterScaleKind::Linear
        )
        .0,
        0.3,
        1e-9
    ));
    assert!(approx_eq(
        apply_trim_delta(
            0.5,
            0.5,
            TrimMergeStrategy::GainRatioScaled,
            ParameterScaleKind::Linear
        )
        .0,
        1.0,
        1e-9
    ));
    let stepped = ParameterScaleKind::DiscreteStepped { steps: 5 }.validate()?;
    assert!(approx_eq(stepped.quantize(0.61), 0.5, 1e-9));
    assert!(approx_eq(stepped.quantize(0.63), 0.75, 1e-9));
    let db = ParameterScaleKind::normalized_to_fader_db(0.75);
    assert!(approx_eq(
        ParameterScaleKind::fader_db_to_normalized(db),
        0.75,
        1e-9
    ));
    assert!(matches!(
        ParameterScaleKind::DiscreteStepped { steps: 1 }.validate(),
        Err(AutomationModeError::InvalidDiscreteSteps(1))
    ));
    Ok(())
}

#[test]
fn test_preview_audition_commit_and_discard() -> Result<(), AutomationModeError> {
    let cfg = LaneConfig::standard(
        50,
        ParameterKey::new(6, 0, 1),
        AutomationMode::Preview,
        100.0,
        1000.0,
    )?;
    let mut lane = LaneAutomationMachine::new(cfg, sample_ramp_curve()?)?;
    lane.on_transport_start(0, None)?;
    assert!(approx_eq(
        lane.on_touch_down(200, 0.88, None)?.effective_value,
        0.88,
        1e-9
    ));
    assert!(lane.on_transport_stop(500)?.commit_receipt.is_none());
    assert!(approx_eq(lane.curve().evaluate_at(200), 0.32, 1e-6));
    let r = lane.commit_preview_to_range(200, 800)?;
    assert_eq!(r.trigger, CommitTrigger::PreviewCommittedToRange);
    assert!(approx_eq(lane.curve().evaluate_at(500), 0.88, 1e-6));
    lane.on_trim_delta_input(500, -0.2, None)?;
    lane.discard_preview(500)?;
    if let Some(b) = lane.preview_buffer() {
        assert!(!b.dirty && !b.use_trim_delta);
    }
    Ok(())
}

#[test]
fn test_session_coordinator_multilane_and_diagnostics() -> Result<(), AutomationModeError> {
    let mut session = AutomationSessionCoordinator::new(48_000)?;
    session.register_lane(
        LaneConfig::standard(
            1,
            ParameterKey::new(1, 0, 1),
            AutomationMode::Touch,
            100.0,
            1000.0,
        )?,
        sample_ramp_curve()?,
    )?;
    session.register_lane(
        LaneConfig::standard(
            2,
            ParameterKey::new(1, 0, 2),
            AutomationMode::Write,
            100.0,
            1000.0,
        )?,
        sample_ramp_curve()?,
    )?;
    session.register_lane(
        LaneConfig::standard(
            3,
            ParameterKey::new(1, 0, 3),
            AutomationMode::Preview,
            100.0,
            1000.0,
        )?,
        sample_ramp_curve()?,
    )?;
    session.start_transport(0, true)?;
    session.touch_down(1, 100, 0.7)?;
    session.move_control(3, 150, 0.92)?;
    session.advance_to(300)?;
    let mid = session.diagnostics();
    assert_eq!(
        (mid.total_lanes, mid.writing_lanes, mid.preview_dirty_lanes),
        (3, 2, 1)
    );
    session.touch_up(1, 350)?;
    assert_eq!(session.diagnostics().gliding_lanes, 1);
    session.stop_transport(500)?;
    let end = session.diagnostics();
    assert_eq!(
        (
            end.transport_state,
            end.total_write_downgrades,
            end.total_commits
        ),
        (TransportState::Stopped, 1, 2)
    );
    assert_eq!(session.commit_all_dirty_previews(100, 400)?.len(), 1);
    assert_eq!(session.commit_history().len(), 3);
    assert_eq!(session.discard_all_previews()?, 1);
    Ok(())
}

#[test]
fn test_curve_sampling_thinning_and_glide_shapes() -> Result<(), AutomationModeError> {
    let mut curve = AutomationCurve::from_points(
        0.0,
        vec![
            AutomationPoint::linear(0, 0.0)?,
            AutomationPoint::linear(500, 0.5)?,
            AutomationPoint::linear(1000, 1.0)?,
        ],
    )?;
    assert_eq!(curve.thin_redundant_points(1e-4, &BTreeSet::new())?, 1);
    assert_eq!(curve.len(), 2);
    for shape in [
        GlideCurveShape::Linear,
        GlideCurveShape::Logarithmic,
        GlideCurveShape::Exponential,
        GlideCurveShape::SCurveSmoothstep,
        GlideCurveShape::AdjustableTension(0.5),
        GlideCurveShape::AdjustableTension(-0.5),
    ] {
        assert!(approx_eq(shape.shape_progress(0.0), 0.0, 1e-9));
        assert!(approx_eq(shape.shape_progress(1.0), 1.0, 1e-9));
        let mid = shape.shape_progress(0.5);
        assert!(mid > 0.0 && mid < 1.0);
    }
    Ok(())
}

#[test]
fn test_validation_and_chinese_error_messages() {
    let errs: Vec<AutomationModeError> = [
        AutomationPoint::linear(0, 1.5).err(),
        AutomationPoint::new(0, 0.5, 2.0).err(),
        PunchWindow::new(500, 500).err(),
        AutomationSessionCoordinator::new(4_000).err(),
        GlideRampConfig::new(
            -1.0,
            GlideCurveShape::Linear,
            TouchReleasePolicy::FixedDurationGlide,
            1000.0,
        )
        .err(),
        GlideRampConfig::new(
            100.0,
            GlideCurveShape::Linear,
            TouchReleasePolicy::FixedDurationGlide,
            0.0,
        )
        .err(),
    ]
    .into_iter()
    .flatten()
    .collect();
    assert_eq!(errs.len(), 6);
    for err in errs {
        let msg = err.to_string();
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
