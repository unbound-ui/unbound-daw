use std::collections::BTreeMap;

use super::{
    AutomationMode, FaderAuditKind, FaderOutputCommand, FaderPickupMode, FaderPickupPhase,
    FaderRawValue, McuFaderBankSpec, McuFaderConfig, McuFaderSpecError, TouchEventKind,
};

fn make_bank(mode: FaderPickupMode, automation: AutomationMode, host_raw: u16) -> McuFaderBankSpec {
    let mut bank = McuFaderBankSpec::new();
    let cfg = McuFaderConfig {
        pickup_mode: mode,
        automation_mode: automation,
        ..McuFaderConfig::default()
    };
    let result = bank.register_channel(0, cfg, host_raw);
    assert!(result.is_ok());
    bank
}

#[test]
fn pitch_bend_round_trip_and_bounds() {
    let samples = [0u16, 1, 127, 128, 8192, 12400, 16383];
    for value in samples {
        let Ok(raw) = FaderRawValue::new(value) else {
            assert!(false, "合法推子值构建失败");
            return;
        };
        let (lsb, msb) = raw.to_pitch_bend();
        let Ok(decoded) = FaderRawValue::from_pitch_bend(lsb, msb) else {
            assert!(false, "音高弯音字节解码失败");
            return;
        };
        assert_eq!(decoded.get(), value);
        let norm = raw.to_normalized();
        let Ok(back) = FaderRawValue::from_normalized(norm) else {
            assert!(false, "归一化值回转失败");
            return;
        };
        assert_eq!(back.get(), value);
    }

    assert_eq!(
        FaderRawValue::new(16384),
        Err(McuFaderSpecError::RawOutOfRange { value: 16384 })
    );
    assert_eq!(
        FaderRawValue::from_pitch_bend(128, 0),
        Err(McuFaderSpecError::InvalidDataByte {
            label: "LSB",
            value: 128
        })
    );
    assert_eq!(
        FaderRawValue::from_pitch_bend(0, 128),
        Err(McuFaderSpecError::InvalidDataByte {
            label: "MSB",
            value: 128
        })
    );
    assert_eq!(
        FaderRawValue::from_normalized(f64::NAN),
        Err(McuFaderSpecError::NormalizedNotFinite)
    );
    assert!(matches!(
        FaderRawValue::from_normalized(1.2),
        Err(McuFaderSpecError::NormalizedOutOfRange { .. })
    ));
}

#[test]
fn touch_note_mapping_and_validation() {
    assert_eq!(McuFaderBankSpec::map_touch_note(0x68), Ok(0));
    assert_eq!(McuFaderBankSpec::map_touch_note(0x70), Ok(8));
    assert_eq!(
        McuFaderBankSpec::map_touch_note(0x67),
        Err(McuFaderSpecError::InvalidTouchNote { note: 0x67 })
    );
    assert_eq!(
        McuFaderBankSpec::map_touch_note(0x71),
        Err(McuFaderSpecError::InvalidTouchNote { note: 0x71 })
    );

    let mut bank = McuFaderBankSpec::new();
    assert!(bank.register_default_bank().is_ok());
    let snap = bank.snapshot();
    assert_eq!(snap.channel_count, 9);

    let press = bank.handle_touch_note(0x68, 127, 100);
    assert!(press.is_ok());
    let release = bank.handle_touch_note(0x68, 0, 200);
    assert!(release.is_ok());
    assert_eq!(
        bank.handle_touch_note(0x68, 128, 250),
        Err(McuFaderSpecError::InvalidDataByte {
            label: "velocity",
            value: 128
        })
    );
}

#[test]
fn value_pickup_locks_until_crossed_then_writes() {
    let mut bank = make_bank(FaderPickupMode::ValuePickup, AutomationMode::Touch, 10000);
    let Ok(initial_cmds) = bank.handle_touch_event(0, TouchEventKind::Press, 100) else {
        assert!(false, "触摸按下失败");
        return;
    };
    assert!(matches!(
        initial_cmds.as_slice(),
        [FaderOutputCommand::SetAutomationWrite {
            channel: 0,
            writing: true
        }]
    ));

    let Ok(_) = bank.handle_touch_event(0, TouchEventKind::Release, 150) else {
        assert!(false, "触摸释放失败");
        return;
    };
    let Ok(_) = bank.handle_host_automation_update(0, 2000, 180) else {
        assert!(false, "宿主更新失败");
        return;
    };

    let Ok(locked_cmds) = bank.handle_touch_event(0, TouchEventKind::Press, 220) else {
        assert!(false, "二次触摸按下失败");
        return;
    };
    assert!(matches!(
        locked_cmds.as_slice(),
        [FaderOutputCommand::RecordPickupLocked {
            channel: 0,
            physical_raw: 10000,
            host_raw: 2000
        }]
    ));

    let Ok(still_locked) = bank.handle_physical_fader(0, 6000, 240) else {
        assert!(false, "未穿越推子移动失败");
        return;
    };
    assert!(matches!(
        still_locked.as_slice(),
        [FaderOutputCommand::RecordPickupLocked { channel: 0, .. }]
    ));

    let Ok(acquired) = bank.handle_physical_fader(0, 1950, 260) else {
        assert!(false, "穿越目标接管失败");
        return;
    };
    assert_eq!(acquired.len(), 3);
    assert!(matches!(
        acquired[0],
        FaderOutputCommand::RecordPickupAcquired {
            channel: 0,
            raw: 1950
        }
    ));
    assert!(matches!(
        acquired[1],
        FaderOutputCommand::SetAutomationWrite {
            channel: 0,
            writing: true
        }
    ));
    assert!(matches!(
        acquired[2],
        FaderOutputCommand::WriteHostValue {
            channel: 0,
            raw: 1950,
            ..
        }
    ));
}

#[test]
fn motor_follow_suppresses_echo_and_ramps_without_fighting_touch() {
    let mut bank = make_bank(FaderPickupMode::MotorFollow, AutomationMode::Touch, 1000);
    let Ok(motor_cmds) = bank.handle_host_automation_update(0, 4000, 100) else {
        assert!(false, "宿主自动化更新失败");
        return;
    };
    assert!(matches!(
        motor_cmds.as_slice(),
        [FaderOutputCommand::SendMotorTarget {
            channel: 0,
            raw: 2024,
            ..
        }]
    ));

    let Ok(echo_cmds) = bank.handle_physical_fader(0, 2000, 120) else {
        assert!(false, "回声抑制阶段移动失败");
        return;
    };
    assert!(echo_cmds.is_empty());

    let Ok(_) = bank.handle_touch_event(0, TouchEventKind::Press, 200) else {
        assert!(false, "触摸接管失败");
        return;
    };
    let Ok(blocked_motor) = bank.handle_host_automation_update(0, 9000, 220) else {
        assert!(false, "触摸期间宿主更新失败");
        return;
    };
    assert!(blocked_motor.is_empty());

    let Ok(release_cmds) = bank.handle_touch_event(0, TouchEventKind::Release, 250) else {
        assert!(false, "释放失败");
        return;
    };
    assert!(release_cmds.iter().any(|cmd| matches!(
        cmd,
        FaderOutputCommand::SetAutomationWrite {
            channel: 0,
            writing: false
        }
    )));

    let Ok(state) = bank.channel_state(0) else {
        assert!(false, "查询通道状态失败");
        return;
    };
    assert_eq!(state.phase, FaderPickupPhase::ReleasedReturning);

    let Ok(tick_cmds) = bank.tick(300) else {
        assert!(false, "归位推进失败");
        return;
    };
    assert!(!tick_cmds.is_empty());
}

#[test]
fn relative_scale_moves_proportionally_without_jump() {
    let mut bank = make_bank(FaderPickupMode::RelativeScale, AutomationMode::Latch, 0);
    let Ok(_) = bank.handle_host_automation_update(0, 8191, 100) else {
        assert!(false, "宿主初始值设置失败");
        return;
    };
    let Ok(_) = bank.handle_touch_event(0, TouchEventKind::Press, 120) else {
        assert!(false, "触摸按下失败");
        return;
    };
    let Ok(cmds) = bank.handle_physical_fader(0, 8192, 140) else {
        assert!(false, "相对缩放移动失败");
        return;
    };
    assert_eq!(cmds.len(), 1);
    let FaderOutputCommand::WriteHostValue { channel, raw, .. } = cmds[0] else {
        assert!(false, "未产生宿主写入命令");
        return;
    };
    assert_eq!(channel, 0);
    assert!(raw > 12000 && raw < 13000);
}

#[test]
fn switch_bank_and_unity_snap_behave_deterministically() {
    let mut bank = McuFaderBankSpec::new();
    assert!(bank.register_default_bank().is_ok());
    assert_eq!(bank.apply_unity_snap(0, 12450), Ok(12400));
    assert_eq!(bank.apply_unity_snap(0, 11000), Ok(11000));

    let mut targets = BTreeMap::new();
    targets.insert(0u8, 12400u16);
    targets.insert(1u8, 4096u16);
    let Ok(cmds) = bank.switch_bank(2, &targets, 500) else {
        assert!(false, "推子组切换失败");
        return;
    };
    assert_eq!(cmds.len(), 9);
    assert_eq!(bank.active_bank(), 2);
    let Ok(ch0) = bank.channel_state(0) else {
        assert!(false, "读取通道 0 失败");
        return;
    };
    assert_eq!(ch0.host_raw, 12400);
    assert_eq!(ch0.phase, FaderPickupPhase::SuppressedEcho);
    assert!(
        bank.audit_log()
            .iter()
            .any(|record| record.kind == FaderAuditKind::BankSwitched)
    );
}

#[test]
fn rejects_invalid_config_timestamp_and_channel() {
    let mut bank = McuFaderBankSpec::new();
    let bad_cfg = McuFaderConfig {
        pickup_tolerance_raw: 0,
        ..McuFaderConfig::default()
    };
    assert_eq!(
        bank.register_channel(0, bad_cfg, 0),
        Err(McuFaderSpecError::InvalidThreshold {
            name: "pickup_tolerance_raw",
            value: 0
        })
    );
    assert_eq!(
        bank.register_channel(9, McuFaderConfig::default(), 0),
        Err(McuFaderSpecError::InvalidChannel { channel: 9 })
    );
    assert!(
        bank.register_channel(0, McuFaderConfig::default(), 100)
            .is_ok()
    );
    assert_eq!(
        bank.register_channel(0, McuFaderConfig::default(), 200),
        Err(McuFaderSpecError::DuplicateChannelConfig { channel: 0 })
    );
    assert!(
        bank.handle_touch_event(0, TouchEventKind::Press, 500)
            .is_ok()
    );
    assert_eq!(
        bank.handle_touch_event(0, TouchEventKind::Release, 499),
        Err(McuFaderSpecError::InvalidTimestamp {
            previous_ms: 500,
            current_ms: 499
        })
    );
    assert_eq!(
        bank.switch_bank(2000, &BTreeMap::new(), 600),
        Err(McuFaderSpecError::InvalidBankOffset { bank: 2000 })
    );
    let err_text = McuFaderSpecError::InvalidChannel { channel: 9 }.to_string();
    assert!(err_text.contains("无效的 MCU 推子通道编号"));
}
