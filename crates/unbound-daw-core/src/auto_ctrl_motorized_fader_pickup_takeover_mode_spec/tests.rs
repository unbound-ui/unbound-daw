use super::*;

fn default_pickup_config(hardware_kind: HardwareControlKind) -> TakeoverConfig {
    match TakeoverConfig::new(TakeoverMode::Pickup, hardware_kind, 0.02, 0.005, 0.1, 1.0) {
        Ok(cfg) => cfg,
        Err(_) => TakeoverConfig {
            mode: TakeoverMode::Pickup,
            hardware_kind,
            pickup_tolerance: 0.02,
            servo_deadband: 0.005,
            max_servo_step: 0.1,
            relative_sensitivity: 1.0,
        },
    }
}

fn default_scaling_config() -> TakeoverConfig {
    TakeoverConfig {
        mode: TakeoverMode::ValueScaling,
        hardware_kind: HardwareControlKind::NonMotorizedFader,
        pickup_tolerance: 0.015,
        servo_deadband: 0.005,
        max_servo_step: 0.1,
        relative_sensitivity: 1.0,
    }
}

fn assert_approx(actual: f64, target: f64, eps: f64) {
    assert!(
        (actual - target).abs() <= eps,
        "数值断言失败：实际 {actual}，目标 {target}，允许误差 {eps}"
    );
}

#[test]
fn config_validation_rejects_invalid_values() {
    assert!(matches!(
        TakeoverConfig::new(
            TakeoverMode::Pickup,
            HardwareControlKind::AbsoluteKnob,
            -0.01,
            0.005,
            0.1,
            1.0,
        ),
        Err(TakeoverError::InvalidTolerance { .. })
    ));
    assert!(matches!(
        TakeoverConfig::new(
            TakeoverMode::Pickup,
            HardwareControlKind::AbsoluteKnob,
            0.02,
            0.5,
            0.1,
            1.0,
        ),
        Err(TakeoverError::InvalidServoDeadband { .. })
    ));
    assert!(matches!(
        TakeoverConfig::new(
            TakeoverMode::Pickup,
            HardwareControlKind::AbsoluteKnob,
            0.02,
            0.005,
            0.0,
            1.0,
        ),
        Err(TakeoverError::InvalidServoStep { .. })
    ));
    assert!(matches!(
        TakeoverConfig::new(
            TakeoverMode::Relative,
            HardwareControlKind::RelativeEncoder,
            0.02,
            0.005,
            0.1,
            5.0,
        ),
        Err(TakeoverError::InvalidRelativeSensitivity { .. })
    ));
    assert!(matches!(
        TakeoverConfig::new(
            TakeoverMode::Pickup,
            HardwareControlKind::RelativeEncoder,
            0.02,
            0.005,
            0.1,
            1.0,
        ),
        Err(TakeoverError::IncompatibleHardwareMode { .. })
    ));
}

#[test]
fn error_display_messages_are_chinese() {
    let errors = vec![
        TakeoverError::InvalidTolerance { value: 0.9 },
        TakeoverError::InvalidServoDeadband { value: -0.1 },
        TakeoverError::InvalidServoStep { value: 0.0 },
        TakeoverError::InvalidRelativeSensitivity { value: 9.0 },
        TakeoverError::NonFiniteNormalizedValue { value: f64::NAN },
        TakeoverError::NormalizedValueOutOfRange { value: 1.5 },
        TakeoverError::IncompatibleHardwareMode {
            hardware_kind: HardwareControlKind::RelativeEncoder,
            mode: TakeoverMode::Jump,
        },
        TakeoverError::ChannelNotFound { channel_id: 7 },
        TakeoverError::ChannelAlreadyExists { channel_id: 7 },
        TakeoverError::BankNotFound { bank_id: 2 },
        TakeoverError::RelativeDeltaNotSupported {
            mode: TakeoverMode::Pickup,
        },
        TakeoverError::AbsoluteInputNotSupported {
            mode: TakeoverMode::Relative,
        },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}

#[test]
fn jump_mode_updates_immediately() {
    let cfg = TakeoverConfig {
        mode: TakeoverMode::Jump,
        hardware_kind: HardwareControlKind::NonMotorizedFader,
        pickup_tolerance: 0.02,
        servo_deadband: 0.005,
        max_servo_step: 0.1,
        relative_sensitivity: 1.0,
    };
    let mut ch = match FaderChannelState::new(1, cfg, 0.2, 0.8) {
        Ok(state) => state,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    assert!(ch.is_locked());
    let events = match ch.apply_absolute_input(0.65) {
        Ok(ev) => ev,
        Err(err) => {
            assert!(false, "输入失败：{err}");
            return;
        }
    };
    assert_approx(ch.parameter_value(), 0.65, 1e-9);
    assert_eq!(events.len(), 1);
    assert!(matches!(
        events[0],
        TakeoverEvent::ParameterUpdated {
            channel_id: 1,
            mode: TakeoverMode::Jump,
            ..
        }
    ));
}

#[test]
fn pickup_mode_blocks_until_band_or_crossing() {
    let cfg = default_pickup_config(HardwareControlKind::NonMotorizedFader);
    let mut ch = match FaderChannelState::new(2, cfg, 0.5, 0.1) {
        Ok(state) => state,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    assert!(!ch.is_locked());
    assert_eq!(ch.last_unlock_reason(), Some(UnlockReason::InitialMismatch));

    let blocked = match ch.apply_absolute_input(0.3) {
        Ok(ev) => ev,
        Err(err) => {
            assert!(false, "输入失败：{err}");
            return;
        }
    };
    assert_approx(ch.parameter_value(), 0.5, 1e-9);
    assert!(!ch.is_locked());
    assert!(matches!(blocked[0], TakeoverEvent::PickupBlocked { .. }));

    let locked = match ch.apply_absolute_input(0.75) {
        Ok(ev) => ev,
        Err(err) => {
            assert!(false, "输入失败：{err}");
            return;
        }
    };
    assert!(ch.is_locked());
    assert_approx(ch.parameter_value(), 0.75, 1e-9);
    assert!(matches!(
        locked[0],
        TakeoverEvent::TakeoverLocked {
            crossed_target: true,
            ..
        }
    ));

    let follow = match ch.apply_absolute_input(0.4) {
        Ok(ev) => ev,
        Err(err) => {
            assert!(false, "输入失败：{err}");
            return;
        }
    };
    assert_approx(ch.parameter_value(), 0.4, 1e-9);
    assert!(matches!(follow[0], TakeoverEvent::ParameterUpdated { .. }));
}

#[test]
fn value_scaling_converges_proportionally_and_locks() {
    let cfg = default_scaling_config();
    let mut ch = match FaderChannelState::new(3, cfg, 0.6, 0.2) {
        Ok(state) => state,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    assert!(matches!(ch.lock_state(), TakeoverLockState::Scaling { .. }));

    let ev1 = match ch.apply_absolute_input(0.6) {
        Ok(ev) => ev,
        Err(err) => {
            assert!(false, "输入失败：{err}");
            return;
        }
    };
    assert_approx(ch.parameter_value(), 0.8, 1e-9);
    assert!(!ev1.is_empty());
    assert!(!ch.is_locked());

    let _ev2 = match ch.apply_absolute_input(1.0) {
        Ok(ev) => ev,
        Err(err) => {
            assert!(false, "输入失败：{err}");
            return;
        }
    };
    assert_approx(ch.parameter_value(), 1.0, 1e-9);
    assert!(ch.is_locked());
}

#[test]
fn relative_encoder_supports_deltas_and_rejects_absolute() {
    let cfg = TakeoverConfig {
        mode: TakeoverMode::Relative,
        hardware_kind: HardwareControlKind::RelativeEncoder,
        pickup_tolerance: 0.02,
        servo_deadband: 0.005,
        max_servo_step: 0.1,
        relative_sensitivity: 0.5,
    };
    let mut ch = match FaderChannelState::new(4, cfg, 0.5, 0.5) {
        Ok(state) => state,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    assert!(matches!(
        ch.apply_absolute_input(0.8),
        Err(TakeoverError::AbsoluteInputNotSupported {
            mode: TakeoverMode::Relative
        })
    ));
    let _ = match ch.apply_relative_delta(0.4) {
        Ok(ev) => ev,
        Err(err) => {
            assert!(false, "相对输入失败：{err}");
            return;
        }
    };
    assert_approx(ch.parameter_value(), 0.7, 1e-9);
    let _ = match ch.apply_relative_delta(2.0) {
        Ok(ev) => ev,
        Err(err) => {
            assert!(false, "相对输入失败：{err}");
            return;
        }
    };
    assert_approx(ch.parameter_value(), 1.0, 1e-9);
}

#[test]
fn motorized_servo_and_touch_mutex_work_together() {
    let cfg = default_pickup_config(HardwareControlKind::MotorizedFader);
    let mut ch = match FaderChannelState::new(5, cfg, 0.2, 0.2) {
        Ok(state) => state,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    let auto_events = match ch.interrupt_by_automation(0.55) {
        Ok(ev) => ev,
        Err(err) => {
            assert!(false, "自动化打断失败：{err}");
            return;
        }
    };
    assert!(!ch.is_locked());
    assert_eq!(
        ch.last_unlock_reason(),
        Some(UnlockReason::AutomationWriteInterrupt)
    );
    assert!(
        auto_events
            .iter()
            .any(|ev| matches!(ev, TakeoverEvent::TakeoverUnlocked { .. }))
    );

    let cmd1 = ch.step_servo();
    assert!(cmd1.drive_enabled);
    assert!(!cmd1.blocked_by_touch);
    assert_approx(ch.hardware_position(), 0.3, 1e-9);

    let touch_events = ch.touch_down();
    assert_eq!(ch.touch_state(), TouchState::Touched);
    assert!(matches!(
        ch.servo_state(),
        MotorServoState::SuspendedByTouch {
            pending_target: Some(_)
        }
    ));
    assert_eq!(touch_events.len(), 1);

    let blocked_cmd = ch.step_servo();
    assert!(!blocked_cmd.drive_enabled);
    assert!(blocked_cmd.blocked_by_touch);
    assert_approx(ch.hardware_position(), 0.3, 1e-9);

    let release_events = ch.touch_up();
    assert_eq!(ch.touch_state(), TouchState::Released);
    assert_eq!(release_events.len(), 1);

    let _ = ch.step_servo();
    let _ = ch.step_servo();
    let final_cmd = ch.step_servo();
    assert!(final_cmd.drive_enabled);
    assert_approx(ch.hardware_position(), 0.55, 1e-9);
    assert!(matches!(ch.servo_state(), MotorServoState::Arrived { .. }));
    assert!(ch.is_locked());

    let settled_cmd = ch.step_servo();
    assert!(!settled_cmd.drive_enabled);
}

#[test]
fn controller_bank_switch_and_touch_tracking() {
    let mut ctrl = TakeoverController::new(0);
    let cfg = default_pickup_config(HardwareControlKind::MotorizedFader);
    assert!(ctrl.register_channel(10, cfg, 0.25, 0.25).is_ok());
    assert!(matches!(
        ctrl.register_channel(10, cfg, 0.25, 0.25),
        Err(TakeoverError::ChannelAlreadyExists { channel_id: 10 })
    ));

    let mut bank1 = BTreeMap::new();
    bank1.insert(10, 0.85);
    assert!(ctrl.define_bank_values(1, bank1).is_ok());
    assert!(matches!(
        ctrl.switch_bank(99),
        Err(TakeoverError::BankNotFound { bank_id: 99 })
    ));

    let evs = match ctrl.switch_bank(1) {
        Ok(events) => events,
        Err(err) => {
            assert!(false, "切换库失败：{err}");
            return;
        }
    };
    assert_eq!(ctrl.active_bank_id(), 1);
    assert!(!evs.is_empty());

    let ch = match ctrl.channel(10) {
        Ok(state) => state,
        Err(err) => {
            assert!(false, "读取通道失败：{err}");
            return;
        }
    };
    assert_approx(ch.parameter_value(), 0.85, 1e-9);
    assert_eq!(ch.last_unlock_reason(), Some(UnlockReason::BankSwitch));
    assert!(!ch.is_locked());

    assert!(ctrl.touch_down(10).is_ok());
    assert!(ctrl.touched_channels().contains(&10));
    let cmds = ctrl.step_all_servos();
    assert!(cmds.get(&10).is_some_and(|cmd| cmd.blocked_by_touch));
    assert!(ctrl.touch_up(10).is_ok());
    assert!(!ctrl.touched_channels().contains(&10));
}

#[test]
fn mode_change_and_recall_trigger_unlock() {
    let cfg = default_pickup_config(HardwareControlKind::AbsoluteKnob);
    let mut ch = match FaderChannelState::new(8, cfg, 0.3, 0.3) {
        Ok(state) => state,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    assert!(ch.is_locked());
    let _ = match ch.recall_parameter(0.9) {
        Ok(ev) => ev,
        Err(err) => {
            assert!(false, "参数召回失败：{err}");
            return;
        }
    };
    assert!(!ch.is_locked());
    assert_eq!(
        ch.last_unlock_reason(),
        Some(UnlockReason::ParameterRecalled)
    );
    let _ = match ch.set_mode(TakeoverMode::ValueScaling) {
        Ok(ev) => ev,
        Err(err) => {
            assert!(false, "模式切换失败：{err}");
            return;
        }
    };
    assert_eq!(ch.config().mode, TakeoverMode::ValueScaling);
    assert_eq!(ch.last_unlock_reason(), Some(UnlockReason::ModeChanged));
    assert!(matches!(ch.lock_state(), TakeoverLockState::Scaling { .. }));
    assert!(matches!(
        ch.apply_relative_delta(0.1),
        Err(TakeoverError::RelativeDeltaNotSupported {
            mode: TakeoverMode::ValueScaling
        })
    ));
}
