use super::fsm::{AutomationLaneFsm, AutomationModeBank};
use super::rdp::{max_vertical_error_against, thin_recorded_points};
use super::types::{
    AutomationCurveShape, AutomationEvalInput, AutomationEvalSource, AutomationFsmConfig,
    AutomationFsmError, AutomationMode, AutomationPassState, AutomationRecordedPoint,
    AutomationTargetRef, AutomationWritePhase, TrimCombineMode,
};

fn make_target(lane_id: u64) -> AutomationTargetRef {
    AutomationTargetRef {
        lane_id,
        target_key: format!("track:{lane_id}:gain_db"),
    }
}

#[test]
fn config_validation_reports_chinese_errors() {
    let mut cfg = AutomationFsmConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.min_value = 1.0;
    cfg.max_value = 0.0;
    let err = cfg.validate().err();
    assert!(matches!(err, Some(AutomationFsmError::InvalidRange { .. })));
    if let Some(e) = err {
        assert!(e.to_string().contains("自动化值域无效"));
    }

    let mut cfg = AutomationFsmConfig::default();
    cfg.touch_return_ms = -5.0;
    let err = cfg.validate().err();
    assert!(matches!(
        err,
        Some(AutomationFsmError::InvalidTouchReturnMs(_))
    ));

    let mut cfg = AutomationFsmConfig::default();
    cfg.rdp_tolerance = -0.1;
    let err = cfg.validate().err();
    assert!(matches!(
        err,
        Some(AutomationFsmError::InvalidRdpTolerance(_))
    ));

    let mut cfg = AutomationFsmConfig::default();
    cfg.max_pass_points = 0;
    let err = cfg.validate().err();
    assert!(matches!(
        err,
        Some(AutomationFsmError::InvalidMaxPassPoints)
    ));

    let mut cfg = AutomationFsmConfig::default();
    cfg.sample_rate_hz = 0.0;
    let err = cfg.validate().err();
    assert!(matches!(
        err,
        Some(AutomationFsmError::InvalidSampleRate(_))
    ));

    let mut cfg = AutomationFsmConfig::default();
    cfg.fallback_mode_after_write = AutomationMode::Write;
    let err = cfg.validate().err();
    assert!(matches!(
        err,
        Some(AutomationFsmError::InvalidFallbackMode(
            AutomationMode::Write
        ))
    ));
}

#[test]
fn read_mode_follows_lane_and_never_records() -> Result<(), AutomationFsmError> {
    let mut fsm = AutomationLaneFsm::new(make_target(1), AutomationFsmConfig::default(), 0.2)?;
    fsm.on_transport_start(0);
    assert_eq!(fsm.phase(), AutomationWritePhase::Following);

    fsm.on_touch_down(100, 0.8)?;
    let out = fsm.step_eval(
        AutomationEvalInput {
            tick: 120,
            base_lane_value: Some(0.35),
            static_param_value: 0.1,
            macro_value: Some(0.5),
            mod_offset: 0.0,
            manual_override_value: Some(0.8),
        },
        10.0,
    )?;
    assert!(!out.wrote_point);
    assert_eq!(out.source, AutomationEvalSource::ManualOverride);
    assert!((out.value - 0.8).abs() < 1e-6);

    fsm.on_touch_up(150)?;
    let out2 = fsm.step_eval(
        AutomationEvalInput {
            tick: 200,
            base_lane_value: Some(0.35),
            static_param_value: 0.1,
            macro_value: Some(0.5),
            mod_offset: 0.0,
            manual_override_value: None,
        },
        10.0,
    )?;
    assert!(!out2.wrote_point);
    assert_eq!(out2.source, AutomationEvalSource::AutomationLane);
    assert!((out2.value - 0.35).abs() < 1e-6);

    let commit = fsm.on_transport_stop()?;
    assert!(commit.is_none());
    Ok(())
}

#[test]
fn write_mode_overwrites_commits_and_falls_back_to_touch() -> Result<(), AutomationFsmError> {
    let mut fsm = AutomationLaneFsm::new(make_target(2), AutomationFsmConfig::default(), 0.4)?;
    fsm.set_mode(AutomationMode::Write);
    fsm.on_transport_start(0);
    assert_eq!(fsm.phase(), AutomationWritePhase::Overwriting);
    assert_eq!(fsm.pass_state(), AutomationPassState::Recording);

    for i in 1..=10 {
        let out = fsm.step_eval(
            AutomationEvalInput {
                tick: i * 100,
                base_lane_value: Some(0.1),
                static_param_value: 0.1,
                macro_value: None,
                mod_offset: 0.0,
                manual_override_value: Some(0.6),
            },
            5.0,
        )?;
        assert!(out.wrote_point);
        assert!((out.value - 0.6).abs() < 1e-6);
    }

    let commit = fsm.on_transport_stop()?;
    assert!(commit.is_some());
    if let Some(c) = commit {
        assert_eq!(c.mode, AutomationMode::Write);
        assert!(!c.is_trim);
        assert!(c.undo_label.contains("覆写"));
        assert!(!c.points.is_empty());
    }
    assert_eq!(fsm.mode(), AutomationMode::Touch);
    assert_eq!(fsm.phase(), AutomationWritePhase::Idle);
    Ok(())
}

#[test]
fn touch_mode_records_and_smoothly_returns_to_lane() -> Result<(), AutomationFsmError> {
    let mut cfg = AutomationFsmConfig::default();
    cfg.touch_return_ms = 100.0;
    let mut fsm = AutomationLaneFsm::new(make_target(3), cfg, 0.2)?;
    fsm.set_mode(AutomationMode::Touch);
    fsm.on_transport_start(0);

    fsm.on_touch_down(100, 0.9)?;
    assert_eq!(fsm.phase(), AutomationWritePhase::Touching);
    let during = fsm.step_eval(
        AutomationEvalInput {
            tick: 200,
            base_lane_value: Some(0.1),
            static_param_value: 0.1,
            macro_value: None,
            mod_offset: 0.0,
            manual_override_value: Some(0.9),
        },
        10.0,
    )?;
    assert!(during.wrote_point);
    assert!((during.value - 0.9).abs() < 1e-6);

    fsm.on_touch_up(300)?;
    assert_eq!(fsm.phase(), AutomationWritePhase::Returning);

    let mid = fsm.step_eval(
        AutomationEvalInput {
            tick: 400,
            base_lane_value: Some(0.1),
            static_param_value: 0.1,
            macro_value: None,
            mod_offset: 0.0,
            manual_override_value: None,
        },
        50.0,
    )?;
    assert!(mid.wrote_point);
    assert!(mid.value > 0.45 && mid.value < 0.55);

    let done = fsm.step_eval(
        AutomationEvalInput {
            tick: 500,
            base_lane_value: Some(0.1),
            static_param_value: 0.1,
            macro_value: None,
            mod_offset: 0.0,
            manual_override_value: None,
        },
        60.0,
    )?;
    assert_eq!(done.phase, AutomationWritePhase::Following);
    assert!((done.value - 0.1).abs() < 1e-6);

    let commit = fsm.on_transport_stop()?;
    assert!(commit.is_some());
    Ok(())
}

#[test]
fn latch_mode_holds_until_stop_or_disengage() -> Result<(), AutomationFsmError> {
    let mut fsm = AutomationLaneFsm::new(make_target(4), AutomationFsmConfig::default(), 0.2)?;
    fsm.set_mode(AutomationMode::Latch);
    fsm.on_transport_start(0);

    fsm.on_touch_down(100, 0.75)?;
    assert_eq!(fsm.phase(), AutomationWritePhase::Latched);
    fsm.on_touch_up(120)?;
    assert_eq!(fsm.phase(), AutomationWritePhase::Latched);

    let held = fsm.step_eval(
        AutomationEvalInput {
            tick: 200,
            base_lane_value: Some(0.1),
            static_param_value: 0.1,
            macro_value: None,
            mod_offset: 0.0,
            manual_override_value: None,
        },
        10.0,
    )?;
    assert!(held.wrote_point);
    assert!((held.value - 0.75).abs() < 1e-6);

    fsm.disengage_latch();
    assert_eq!(fsm.phase(), AutomationWritePhase::Following);

    let commit = fsm.on_transport_stop()?;
    assert!(commit.is_some());
    Ok(())
}

#[test]
fn trim_mode_additive_and_multiplicative_and_commits_trim_flag() -> Result<(), AutomationFsmError> {
    let mut cfg = AutomationFsmConfig::default();
    cfg.trim_combine_mode = TrimCombineMode::Additive;
    let mut fsm = AutomationLaneFsm::new(make_target(5), cfg, 0.5)?;
    fsm.set_mode(AutomationMode::Trim);
    fsm.set_trim_offset(0.15);
    fsm.on_transport_start(0);

    let out = fsm.step_eval(
        AutomationEvalInput {
            tick: 100,
            base_lane_value: Some(0.5),
            static_param_value: 0.2,
            macro_value: None,
            mod_offset: 0.0,
            manual_override_value: None,
        },
        10.0,
    )?;
    assert_eq!(out.source, AutomationEvalSource::TrimmedLane);
    assert!((out.value - 0.65).abs() < 1e-6);

    fsm.on_touch_down(150, 0.7)?;
    fsm.on_touch_up(200)?;
    let commit = fsm.on_transport_stop()?;
    assert!(commit.is_some());
    if let Some(c) = commit {
        assert!(c.is_trim);
        assert_eq!(c.mode, AutomationMode::Trim);
    }

    let mut mul_cfg = AutomationFsmConfig::default();
    mul_cfg.trim_combine_mode = TrimCombineMode::Multiplicative;
    let mut mul_fsm = AutomationLaneFsm::new(make_target(6), mul_cfg, 0.5)?;
    mul_fsm.set_mode(AutomationMode::Trim);
    mul_fsm.set_trim_offset(-0.2);
    mul_fsm.on_transport_start(0);
    let mul_out = mul_fsm.step_eval(
        AutomationEvalInput {
            tick: 50,
            base_lane_value: Some(0.5),
            static_param_value: 0.2,
            macro_value: None,
            mod_offset: 0.0,
            manual_override_value: None,
        },
        10.0,
    )?;
    assert!((mul_out.value - 0.4).abs() < 1e-6);
    Ok(())
}

#[test]
fn priority_arbitration_and_non_finite_defense() -> Result<(), AutomationFsmError> {
    let mut fsm = AutomationLaneFsm::new(make_target(7), AutomationFsmConfig::default(), 0.5)?;
    fsm.set_mode(AutomationMode::Off);
    let from_macro = fsm.step_eval(
        AutomationEvalInput {
            tick: 0,
            base_lane_value: Some(0.9),
            static_param_value: 0.2,
            macro_value: Some(0.4),
            mod_offset: 0.1,
            manual_override_value: None,
        },
        10.0,
    )?;
    assert_eq!(from_macro.source, AutomationEvalSource::Macro);
    assert!((from_macro.value - 0.5).abs() < 1e-6);

    let from_static = fsm.step_eval(
        AutomationEvalInput {
            tick: 10,
            base_lane_value: None,
            static_param_value: 0.2,
            macro_value: None,
            mod_offset: f64::NAN,
            manual_override_value: Some(f64::INFINITY),
        },
        10.0,
    )?;
    assert_eq!(from_static.source, AutomationEvalSource::StaticParam);
    assert!((from_static.value - 0.2).abs() < 1e-6);

    let flushed = fsm.step_eval(
        AutomationEvalInput {
            tick: 20,
            base_lane_value: None,
            static_param_value: 1e-40,
            macro_value: None,
            mod_offset: 0.0,
            manual_override_value: None,
        },
        10.0,
    )?;
    assert!(flushed.value.is_finite());
    assert_eq!(flushed.value, 0.0);
    Ok(())
}

#[test]
fn bounded_pass_buffer_drops_without_failure() -> Result<(), AutomationFsmError> {
    let mut cfg = AutomationFsmConfig::default();
    cfg.max_pass_points = 4;
    let mut fsm = AutomationLaneFsm::new(make_target(8), cfg, 0.5)?;
    fsm.set_mode(AutomationMode::Write);
    fsm.on_transport_start(0);

    for i in 1..=10 {
        fsm.step_eval(
            AutomationEvalInput {
                tick: i * 10,
                base_lane_value: Some(0.1),
                static_param_value: 0.1,
                macro_value: None,
                mod_offset: 0.0,
                manual_override_value: Some(0.5),
            },
            1.0,
        )?;
    }

    let snap = fsm.snapshot();
    assert!(snap.dropped_points > 0);
    let commit = fsm.on_transport_stop()?;
    assert!(commit.is_some());
    if let Some(c) = commit {
        assert!(c.dropped_points > 0);
    }
    Ok(())
}

#[test]
fn rdp_thinning_meets_compression_and_error_gates() {
    let mut raw = Vec::new();
    for i in 0..=250 {
        let t = i as f64 / 250.0;
        let value = (t * std::f64::consts::PI).sin();
        raw.push(AutomationRecordedPoint {
            tick: i * 10,
            value,
            curve: AutomationCurveShape::Linear,
            touch_edge: false,
        });
    }

    let thinned = thin_recorded_points(&raw, 0.01);
    let compression = 1.0 - (thinned.len() as f64 / raw.len() as f64);
    let max_err = max_vertical_error_against(&raw, &thinned);
    assert!(compression >= 0.70, "压缩率不足: {compression}");
    assert!(max_err <= 0.01, "最大垂直误差超标: {max_err}");
}

#[test]
fn loop_wrap_abort_and_mode_bank_lifecycle() -> Result<(), AutomationFsmError> {
    let mut bank = AutomationModeBank::new();
    let lane_a = AutomationLaneFsm::new(make_target(10), AutomationFsmConfig::default(), 0.3)?;
    let lane_b = AutomationLaneFsm::new(make_target(20), AutomationFsmConfig::default(), 0.7)?;
    bank.insert_lane(lane_a)?;
    bank.insert_lane(lane_b)?;
    assert_eq!(bank.lane_count(), 2);

    let dup = bank.insert_lane(AutomationLaneFsm::new(
        make_target(10),
        AutomationFsmConfig::default(),
        0.5,
    )?);
    assert!(matches!(dup, Err(AutomationFsmError::DuplicateLane(10))));

    bank.set_all_mode(AutomationMode::Write);
    bank.on_transport_start(0);
    let wrap_commits = bank.on_loop_wrap(480)?;
    assert_eq!(wrap_commits.len(), 2);

    if let Some(lane) = bank.get_mut(20) {
        lane.abort_active_pass();
        assert_eq!(lane.pass_state(), AutomationPassState::Aborted);
    }

    let stop_commits = bank.on_transport_stop()?;
    assert_eq!(stop_commits.len(), 1);
    assert_eq!(stop_commits[0].lane_id, 10);

    let snaps = bank.snapshots();
    assert_eq!(snaps.len(), 2);
    assert_eq!(snaps[0].lane_id, 10);
    assert_eq!(snaps[1].lane_id, 20);

    bank.disarm_all();
    assert!(bank.get(10).is_some_and(|l| !l.armed()));
    assert!(bank.remove_lane(20)?.target().lane_id == 20);
    assert!(matches!(
        bank.remove_lane(99),
        Err(AutomationFsmError::LaneNotFound(99))
    ));
    Ok(())
}
