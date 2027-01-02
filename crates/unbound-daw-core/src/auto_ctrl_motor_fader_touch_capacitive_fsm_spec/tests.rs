use std::collections::BTreeMap;

use super::{
    AutomationMode, CalibrationStatus, FaderFrameInput, FaultKind, MotorFaderTouchController,
    ServoCommand, TakeoverAction, TouchFsmConfig, TouchFsmError, TouchFsmState,
};

fn base_input(dt_ms: f64, cap: f64, pos: f64, target: f64) -> FaderFrameInput {
    FaderFrameInput {
        dt_ms,
        touch_capacitance: cap,
        fader_pos_norm: pos,
        automation_target_norm: target,
        motor_current_norm: 0.1,
        automation_mode: AutomationMode::Touch,
        transport_playing: true,
    }
}

fn new_ctrl() -> Result<MotorFaderTouchController, TouchFsmError> {
    let mut ctrl = MotorFaderTouchController::new(TouchFsmConfig::default())?;
    ctrl.register_channel(1, 0.5)?;
    Ok(ctrl)
}

#[test]
fn config_validation_rejects_inverted_hysteresis() {
    let mut cfg = TouchFsmConfig::default();
    cfg.press_threshold = 0.4;
    cfg.release_threshold = 0.4;
    let err = cfg.validate();
    assert!(matches!(err, Err(TouchFsmError::InvalidConfig { .. })));
}

#[test]
fn config_validation_rejects_non_finite_and_zero_values() {
    let mut cfg = TouchFsmConfig::default();
    cfg.press_debounce_ms = 0.0;
    assert!(cfg.validate().is_err());

    let mut cfg2 = TouchFsmConfig::default();
    cfg2.servo_fight_duration_ms = f64::NAN;
    assert!(cfg2.validate().is_err());

    let mut cfg3 = TouchFsmConfig::default();
    cfg3.baseline_alpha = 0.8;
    assert!(cfg3.validate().is_err());

    let mut cfg4 = TouchFsmConfig::default();
    cfg4.max_audit_entries = 0;
    assert!(cfg4.validate().is_err());
}

#[test]
fn channel_registration_and_unregistration_behave_strictly() -> Result<(), TouchFsmError> {
    let mut ctrl = new_ctrl()?;
    assert_eq!(ctrl.channel_count(), 1);
    let dup = ctrl.register_channel(1, 0.2);
    assert!(matches!(
        dup,
        Err(TouchFsmError::ChannelAlreadyRegistered { channel_id: 1 })
    ));
    let missing = ctrl.channel_state(99);
    assert!(matches!(
        missing,
        Err(TouchFsmError::UnknownChannel { channel_id: 99 })
    ));
    ctrl.unregister_channel(1)?;
    assert_eq!(ctrl.channel_count(), 0);
    Ok(())
}

#[test]
fn debounce_filters_short_capacitive_glitch() -> Result<(), TouchFsmError> {
    let mut ctrl = new_ctrl()?;
    let o1 = ctrl.step_channel(1, base_input(5.0, 0.9, 0.5, 0.5))?;
    assert_eq!(o1.state, TouchFsmState::DebouncePress);
    assert!(!o1.touch_confirmed);
    assert!(o1.motor_enabled);

    let o2 = ctrl.step_channel(1, base_input(5.0, 0.1, 0.5, 0.5))?;
    assert_eq!(o2.state, TouchFsmState::Idle);
    assert!(!o2.touch_confirmed);
    assert_eq!(ctrl.audit_log().len(), 2);
    Ok(())
}

#[test]
fn sustained_press_confirms_touch_and_disables_motor() -> Result<(), TouchFsmError> {
    let mut ctrl = new_ctrl()?;
    let o1 = ctrl.step_channel(1, base_input(5.0, 0.85, 0.5, 0.5))?;
    assert_eq!(o1.state, TouchFsmState::DebouncePress);

    let o2 = ctrl.step_channel(1, base_input(6.0, 0.85, 0.5, 0.5))?;
    assert_eq!(o2.state, TouchFsmState::DebouncePress);

    let o3 = ctrl.step_channel(1, base_input(6.0, 0.85, 0.52, 0.5))?;
    assert_eq!(o3.state, TouchFsmState::TouchHeld);
    assert!(o3.touch_confirmed);
    assert!(!o3.motor_enabled);
    assert_eq!(o3.servo_command, ServoCommand::Disabled);
    assert_eq!(o3.takeover_action, TakeoverAction::BeginWrite);

    let o4 = ctrl.step_channel(1, base_input(10.0, 0.9, 0.65, 0.5))?;
    assert_eq!(o4.state, TouchFsmState::TouchHeld);
    assert_eq!(
        o4.takeover_action,
        TakeoverAction::WriteValue { value_norm: 0.65 }
    );
    Ok(())
}

#[test]
fn touch_mode_release_enters_hold_then_motor_return_then_idle() -> Result<(), TouchFsmError> {
    let mut ctrl = new_ctrl()?;
    ctrl.step_channel(1, base_input(10.0, 0.9, 0.5, 0.5))?;
    let held = ctrl.step_channel(1, base_input(10.0, 0.9, 0.7, 0.5))?;
    assert_eq!(held.state, TouchFsmState::TouchHeld);

    let rel1 = ctrl.step_channel(1, base_input(30.0, 0.1, 0.7, 0.5))?;
    assert_eq!(rel1.state, TouchFsmState::DebounceRelease);
    assert!(rel1.touch_confirmed);

    let rel2 = ctrl.step_channel(1, base_input(40.0, 0.1, 0.7, 0.5))?;
    assert_eq!(rel2.state, TouchFsmState::ReleaseHold);
    assert_eq!(
        rel2.takeover_action,
        TakeoverAction::EndWrite {
            return_to_automation: true
        }
    );

    let ret = ctrl.step_channel(1, base_input(130.0, 0.05, 0.7, 0.5))?;
    assert_eq!(ret.state, TouchFsmState::MotorReturn);
    assert!(matches!(
        ret.servo_command,
        ServoCommand::SmoothReturn { .. }
    ));

    let done = ctrl.step_channel(1, base_input(20.0, 0.05, 0.502, 0.5))?;
    assert_eq!(done.state, TouchFsmState::Idle);
    Ok(())
}

#[test]
fn latch_mode_holds_written_value_after_release() -> Result<(), TouchFsmError> {
    let mut ctrl = new_ctrl()?;
    let mut inp = base_input(10.0, 0.9, 0.3, 0.5);
    inp.automation_mode = AutomationMode::Latch;
    ctrl.step_channel(1, inp)?;
    ctrl.step_channel(1, inp)?;
    inp.fader_pos_norm = 0.82;
    let w = ctrl.step_channel(1, inp)?;
    assert_eq!(
        w.takeover_action,
        TakeoverAction::WriteValue { value_norm: 0.82 }
    );

    inp.touch_capacitance = 0.05;
    inp.dt_ms = 35.0;
    ctrl.step_channel(1, inp)?;
    let latched = ctrl.step_channel(1, inp)?;
    assert_eq!(latched.state, TouchFsmState::ReleaseHold);
    assert_eq!(
        latched.takeover_action,
        TakeoverAction::HoldLatched { value_norm: 0.82 }
    );
    let metrics = ctrl.channel_metrics(1)?;
    assert_eq!(metrics.latched_value, Some(0.82));
    Ok(())
}

#[test]
fn servo_fight_protection_triggers_and_recovers_on_cooldown() -> Result<(), TouchFsmError> {
    let mut ctrl = new_ctrl()?;
    let mut fight = base_input(25.0, 0.05, 0.2, 0.8);
    fight.motor_current_norm = 0.95;

    let o1 = ctrl.step_channel(1, fight)?;
    assert_eq!(o1.state, TouchFsmState::Idle);
    assert_eq!(o1.fault, FaultKind::None);

    let o2 = ctrl.step_channel(1, fight)?;
    assert_eq!(o2.state, TouchFsmState::ServoFightGuard);
    assert_eq!(o2.fault, FaultKind::ServoFightDetected);
    assert!(!o2.motor_enabled);
    assert!(matches!(
        o2.servo_command,
        ServoCommand::DampAndRelease { .. }
    ));
    assert!(ctrl.faulted_channels().contains(&1));

    let mut settled = base_input(210.0, 0.05, 0.79, 0.8);
    settled.motor_current_norm = 0.1;
    let recovered = ctrl.step_channel(1, settled)?;
    assert_eq!(recovered.state, TouchFsmState::Idle);
    assert_eq!(recovered.fault, FaultKind::None);
    assert!(!ctrl.faulted_channels().contains(&1));
    Ok(())
}

#[test]
fn servo_fight_guard_allows_manual_clear_and_touch_override() -> Result<(), TouchFsmError> {
    let mut ctrl = new_ctrl()?;
    let mut fight = base_input(50.0, 0.0, 0.1, 0.9);
    fight.motor_current_norm = 0.99;
    let guarded = ctrl.step_channel(1, fight)?;
    assert_eq!(guarded.state, TouchFsmState::ServoFightGuard);

    ctrl.clear_channel_fault(1)?;
    assert_eq!(ctrl.channel_state(1)?, TouchFsmState::Idle);
    assert!(ctrl.faulted_channels().is_empty());

    ctrl.step_channel(1, fight)?;
    assert_eq!(ctrl.channel_state(1)?, TouchFsmState::ServoFightGuard);
    let override_out = ctrl.step_channel(1, base_input(5.0, 0.92, 0.5, 0.9))?;
    assert_eq!(override_out.state, TouchFsmState::DebouncePress);
    Ok(())
}

#[test]
fn calibration_lock_updates_baseline_and_rejects_excessive_drift() -> Result<(), TouchFsmError> {
    let mut ctrl = new_ctrl()?;
    ctrl.begin_calibration_lock(1)?;
    assert!(ctrl.locked_channels().contains(&1));
    assert_eq!(ctrl.channel_state(1)?, TouchFsmState::CalibrationLock);

    let locked_step = ctrl.step_channel(1, base_input(10.0, 0.95, 0.5, 0.5))?;
    assert_eq!(locked_step.state, TouchFsmState::CalibrationLock);
    assert!(!locked_step.motor_enabled);

    let bad = ctrl.finish_calibration_lock(1, 0.45);
    assert!(matches!(bad, Err(TouchFsmError::ServoFault { .. })));
    assert!(ctrl.faulted_channels().contains(&1));

    ctrl.finish_calibration_lock(1, 0.08)?;
    assert!(!ctrl.locked_channels().contains(&1));
    assert!(!ctrl.faulted_channels().contains(&1));
    let m = ctrl.channel_metrics(1)?;
    assert_eq!(m.calibration_status, CalibrationStatus::Tracking);
    assert!((m.baseline_capacitance - 0.08).abs() < 1e-6);
    Ok(())
}

#[test]
fn batch_step_and_summary_cover_multiple_channels() -> Result<(), TouchFsmError> {
    let mut ctrl = MotorFaderTouchController::new(TouchFsmConfig::default())?;
    ctrl.register_channel(10, 0.2)?;
    ctrl.register_channel(20, 0.6)?;

    let mut batch = BTreeMap::new();
    batch.insert(10, base_input(20.0, 0.9, 0.25, 0.2));
    batch.insert(20, base_input(20.0, 0.1, 0.6, 0.6));

    let res = ctrl.step_batch(&batch)?;
    assert_eq!(res.len(), 2);
    assert_eq!(res[&10].state, TouchFsmState::DebouncePress);
    assert_eq!(res[&20].state, TouchFsmState::Idle);

    let out2 = ctrl.step_channel(10, base_input(20.0, 0.9, 0.3, 0.2))?;
    assert_eq!(out2.state, TouchFsmState::TouchHeld);

    let summary = ctrl.export_summary();
    assert_eq!(summary.total_channels, 2);
    assert_eq!(summary.active_touch_channels, 1);
    assert_eq!(summary.faulted_channels, 0);
    assert!(summary.total_transitions >= 2);
    Ok(())
}

#[test]
fn write_mode_release_triggers_punch_out() -> Result<(), TouchFsmError> {
    let mut ctrl = new_ctrl()?;
    let mut inp = base_input(10.0, 0.9, 0.4, 0.5);
    inp.automation_mode = AutomationMode::Write;
    ctrl.step_channel(1, inp)?;
    ctrl.step_channel(1, inp)?;
    assert_eq!(ctrl.channel_state(1)?, TouchFsmState::TouchHeld);

    inp.touch_capacitance = 0.05;
    inp.dt_ms = 35.0;
    ctrl.step_channel(1, inp)?;
    let out = ctrl.step_channel(1, inp)?;
    assert_eq!(out.takeover_action, TakeoverAction::TriggerPunchOut);
    assert_eq!(out.state, TouchFsmState::ReleaseHold);
    Ok(())
}

#[test]
fn invalid_frame_input_returns_chinese_error() -> Result<(), TouchFsmError> {
    let mut ctrl = new_ctrl()?;
    let bad_dt = base_input(0.0, 0.1, 0.5, 0.5);
    let err = ctrl.step_channel(1, bad_dt);
    assert!(matches!(err, Err(TouchFsmError::InvalidInput { .. })));

    let bad_cap = base_input(10.0, 1.5, 0.5, 0.5);
    let err2 = ctrl.step_channel(1, bad_cap);
    assert!(matches!(err2, Err(TouchFsmError::InvalidInput { .. })));
    Ok(())
}

#[test]
fn reset_all_clears_active_states_and_faults() -> Result<(), TouchFsmError> {
    let mut ctrl = new_ctrl()?;
    let mut fight = base_input(50.0, 0.0, 0.1, 0.9);
    fight.motor_current_norm = 0.95;
    ctrl.step_channel(1, fight)?;
    assert_eq!(ctrl.channel_state(1)?, TouchFsmState::ServoFightGuard);
    ctrl.reset_all();
    assert_eq!(ctrl.channel_state(1)?, TouchFsmState::Idle);
    assert!(ctrl.faulted_channels().is_empty());
    assert!(ctrl.locked_channels().is_empty());
    Ok(())
}
