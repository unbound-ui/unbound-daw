use super::{
    BankStepDirection, ChannelDescriptor, ChannelKind, FaderBankConfig, FaderBankError,
    FaderBankFilter, FaderBankState, FaderCalibration, FaderPickupMode, FaderTouchState,
    MCU_PITCHBEND_MAX, PickupCatchState, sanitize_norm,
};

fn make_channels(count: u32) -> Vec<ChannelDescriptor> {
    let mut out = Vec::new();
    for i in 0..count {
        let kind = match i % 4 {
            0 => ChannelKind::Audio,
            1 => ChannelKind::Instrument,
            2 => ChannelKind::Bus,
            _ => ChannelKind::Vca,
        };
        let label = format!("CH{i}");
        out.push(ChannelDescriptor::new(i + 1, kind, i % 3 == 0, &label));
    }
    out
}

#[test]
fn config_and_calibration_validation_reject_invalid_values() {
    let mut cfg = FaderBankConfig::default_mcu_8ch();
    cfg.bank_size = 0;
    assert!(matches!(
        cfg.validate(),
        Err(FaderBankError::InvalidBankSize { .. })
    ));

    let mut cfg_win = FaderBankConfig::default_mcu_8ch();
    cfg_win.pickup_window_norm = f64::NAN;
    assert!(matches!(
        cfg_win.validate(),
        Err(FaderBankError::InvalidPickupWindow { .. })
    ));

    let mut cal = FaderCalibration::mcu_default();
    cal.taper_exponent = -1.0;
    assert!(matches!(
        cal.validate(),
        Err(FaderBankError::InvalidTaperExponent { .. })
    ));

    let err_text = FaderBankError::InvalidBankSize { found: 0, max: 32 }.to_string();
    assert!(err_text.contains("推子组宽度无效"));
}

#[test]
fn calibration_roundtrip_within_one_lsb() {
    let cal = FaderCalibration::mcu_default();
    for step in [0u16, 1, 2048, 8192, 12288, 16382, MCU_PITCHBEND_MAX] {
        let Ok(norm) = cal.raw_to_norm(step) else {
            assert!(false);
            return;
        };
        let Ok(back) = cal.norm_to_raw(norm) else {
            assert!(false);
            return;
        };
        assert!(back.abs_diff(step) <= 1);
    }
}

#[test]
fn bank_paging_and_wrap_behave_deterministically() {
    let mut cfg = FaderBankConfig::default_mcu_8ch();
    cfg.wrap_pages = true;
    let Ok(mut state) =
        FaderBankState::new(cfg, FaderCalibration::mcu_default(), make_channels(20))
    else {
        assert!(false);
        return;
    };

    assert_eq!(state.page_count(), 3);
    assert_eq!(state.current_page(), 0);
    assert_eq!(state.offset(), 0);
    assert_eq!(state.visible_channels().len(), 8);

    assert_eq!(state.step_bank(BankStepDirection::BankNext), 8);
    assert_eq!(state.step_bank(BankStepDirection::BankNext), 12);
    assert_eq!(state.step_bank(BankStepDirection::BankNext), 0);
    assert_eq!(state.step_bank(BankStepDirection::BankPrev), 12);
    assert_eq!(state.step_bank(BankStepDirection::NudgeNext), 0);
    assert_eq!(state.step_bank(BankStepDirection::NudgePrev), 12);

    assert!(state.jump_to_page(1).is_ok());
    assert_eq!(state.offset(), 8);
    assert!(matches!(
        state.jump_to_page(9),
        Err(FaderBankError::InvalidBankPage { .. })
    ));
}

#[test]
fn filter_and_focus_channel_align_visible_strip() {
    let cfg = FaderBankConfig::default_mcu_8ch();
    let Ok(mut state) =
        FaderBankState::new(cfg, FaderCalibration::mcu_default(), make_channels(24))
    else {
        assert!(false);
        return;
    };

    assert!(state.focus_channel(18).is_ok());
    assert_eq!(state.offset(), 16);
    assert_eq!(state.channel_to_strip(18), Some(1));
    assert_eq!(state.strip_to_channel(1), Ok(Some(18)));

    state.set_filter(FaderBankFilter::AudioOnly);
    assert_eq!(state.filtered_count(), 6);
    assert_eq!(state.offset(), 0);
    assert!(matches!(
        state.strip_to_channel(8),
        Err(FaderBankError::StripOutOfRange { .. })
    ));
}

#[test]
fn pickup_latch_prevents_jump_until_crossed() {
    let mut cfg = FaderBankConfig::default_mcu_8ch();
    cfg.pickup_mode = FaderPickupMode::PickupLatch;
    cfg.pickup_window_norm = 0.02;
    let Ok(mut state) = FaderBankState::new(cfg, FaderCalibration::mcu_default(), make_channels(8))
    else {
        assert!(false);
        return;
    };

    assert!(state.set_host_norm(1, 0.70).is_ok());
    let Ok(first) = state.apply_hardware_fader(1, 0.20, 100) else {
        assert!(false);
        return;
    };
    assert!(!first.host_updated);
    assert_eq!(first.pickup_state, PickupCatchState::WaitingForCross);
    assert!((first.applied_norm - 0.70).abs() < 1.0e-9);

    let Ok(crossed) = state.apply_hardware_fader(1, 0.75, 110) else {
        assert!(false);
        return;
    };
    assert!(crossed.host_updated);
    assert_eq!(crossed.pickup_state, PickupCatchState::Locked);
    assert!((crossed.applied_norm - 0.75).abs() < 1.0e-9);
}

#[test]
fn value_scaling_approaches_host_and_locks() {
    let mut cfg = FaderBankConfig::default_mcu_8ch();
    cfg.pickup_mode = FaderPickupMode::ValueScaling;
    cfg.pickup_window_norm = 0.02;
    let Ok(mut state) = FaderBankState::new(cfg, FaderCalibration::mcu_default(), make_channels(8))
    else {
        assert!(false);
        return;
    };

    assert!(state.set_host_norm(1, 0.80).is_ok());
    let Ok(mid) = state.apply_hardware_fader(1, 0.50, 100) else {
        assert!(false);
        return;
    };
    assert!(mid.host_updated);
    assert_eq!(mid.pickup_state, PickupCatchState::ScalingCatchUp);
    assert!(mid.applied_norm > 0.80 && mid.applied_norm < 1.0);

    let Ok(top) = state.apply_hardware_fader(1, 1.0, 120) else {
        assert!(false);
        return;
    };
    assert_eq!(top.pickup_state, PickupCatchState::Locked);
    assert!((top.applied_norm - 1.0).abs() < 1.0e-9);
}

#[test]
fn motor_feedback_respects_touch_and_echo_suppression() {
    let cfg = FaderBankConfig::default_mcu_8ch();
    let Ok(mut state) = FaderBankState::new(cfg, FaderCalibration::mcu_default(), make_channels(4))
    else {
        assert!(false);
        return;
    };

    assert!(state.set_host_norm(1, 0.65).is_ok());
    assert!(state.set_touch(1, true, 1000).is_ok());
    assert!(state.plan_motor_feedback(1050).is_empty());

    assert!(state.set_touch(1, false, 1060).is_ok());
    assert!(state.plan_motor_feedback(1100).is_empty());

    let cmds = state.plan_motor_feedback(1200);
    assert_eq!(cmds.len(), 1);
    assert_eq!(cmds[0].channel_id, 1);
    assert_eq!(
        state.slot(1).map(|s| s.touch_state),
        Some(FaderTouchState::MotorMoving)
    );
    assert!(state.plan_motor_feedback(1205).is_empty());
}

#[test]
fn scribble_refresh_and_sanitize_norm_guard_edge_cases() {
    let cfg = FaderBankConfig::default_mcu_8ch();
    let Ok(mut state) = FaderBankState::new(cfg, FaderCalibration::mcu_default(), make_channels(4))
    else {
        assert!(false);
        return;
    };

    assert!(state.should_refresh_scribble(100));
    assert!(!state.should_refresh_scribble(120));
    assert!(state.should_refresh_scribble(133));

    assert_eq!(sanitize_norm(f64::NAN), 0.0);
    assert_eq!(sanitize_norm(f64::INFINITY), 0.0);
    assert_eq!(sanitize_norm(1.0e-30), 0.0);
    assert_eq!(sanitize_norm(1.5), 1.0);
    assert_eq!(sanitize_norm(-0.2), 0.0);
}
