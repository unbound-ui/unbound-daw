use std::collections::BTreeSet;

use super::{
    ChannelId, ChannelInterlockConfig, FaultKind, InputMode, InterlockController, InterlockError,
    InterlockEventKind, PadState, PhantomState, PreampGainRange,
};

fn default_config(raw_id: u16, mode: InputMode) -> Result<ChannelInterlockConfig, InterlockError> {
    Ok(ChannelInterlockConfig {
        channel_id: ChannelId::new(raw_id)?,
        input_mode: mode,
        gain_range: PreampGainRange {
            min_db_tenths: 0,
            max_db_tenths: 600,
            step_db_tenths: 10,
        },
        default_pad: PadState::Bypassed,
        mute_settle_ms: 50,
        charge_ramp_ms: 200,
        discharge_ramp_ms: 250,
        max_safe_gain_during_toggle_db_tenths: 120,
        max_effective_input_db_tenths: 180,
        overcurrent_limit_ma_tenths: 100,
        undervoltage_min_mv: 45_000,
        overvoltage_max_mv: 50_000,
        cable_presence_required: true,
        auto_pad_on_clip: true,
        link_group_id: None,
    })
}

fn new_controller() -> Result<InterlockController, InterlockError> {
    InterlockController::new(64)
}

#[test]
fn channel_id_and_config_validation() -> Result<(), InterlockError> {
    assert!(matches!(
        ChannelId::new(0),
        Err(InterlockError::InvalidChannelId(0))
    ));
    assert!(matches!(
        ChannelId::new(257),
        Err(InterlockError::InvalidChannelId(257))
    ));
    assert!(matches!(
        InterlockController::new(0),
        Err(InterlockError::InvalidConfig(_))
    ));

    let mut cfg = default_config(1, InputMode::Mic)?;
    cfg.gain_range.step_db_tenths = 0;
    assert!(matches!(
        cfg.validate(),
        Err(InterlockError::InvalidConfig(_))
    ));

    let mut cfg = default_config(1, InputMode::Mic)?;
    cfg.gain_range.min_db_tenths = 500;
    cfg.gain_range.max_db_tenths = 400;
    assert!(matches!(
        cfg.validate(),
        Err(InterlockError::InvalidConfig(_))
    ));

    let mut cfg = default_config(1, InputMode::Mic)?;
    cfg.gain_range.step_db_tenths = 7;
    assert!(matches!(
        cfg.validate(),
        Err(InterlockError::InvalidConfig(_))
    ));

    let mut cfg = default_config(1, InputMode::Mic)?;
    cfg.mute_settle_ms = 0;
    assert!(matches!(
        cfg.validate(),
        Err(InterlockError::InvalidConfig(_))
    ));

    let mut cfg = default_config(1, InputMode::Mic)?;
    cfg.charge_ramp_ms = 0;
    assert!(matches!(
        cfg.validate(),
        Err(InterlockError::InvalidConfig(_))
    ));

    let mut cfg = default_config(1, InputMode::Mic)?;
    cfg.max_safe_gain_during_toggle_db_tenths = 700;
    assert!(matches!(
        cfg.validate(),
        Err(InterlockError::InvalidConfig(_))
    ));

    let mut cfg = default_config(1, InputMode::Mic)?;
    cfg.overcurrent_limit_ma_tenths = 200;
    assert!(matches!(
        cfg.validate(),
        Err(InterlockError::InvalidConfig(_))
    ));

    let mut cfg = default_config(1, InputMode::Mic)?;
    cfg.undervoltage_min_mv = 40_000;
    assert!(matches!(
        cfg.validate(),
        Err(InterlockError::InvalidConfig(_))
    ));

    Ok(())
}

#[test]
fn phantom_enable_disable_full_ramp_and_gain_restore() -> Result<(), InterlockError> {
    let mut ctrl = new_controller()?;
    let ch = ChannelId::new(1)?;
    ctrl.register_channel(default_config(1, InputMode::Mic)?, 10)?;
    assert!(matches!(
        ctrl.register_channel(default_config(1, InputMode::Mic)?, 11),
        Err(InterlockError::ChannelAlreadyExists(1))
    ));

    ctrl.set_cable_connected(ch, true, 20)?;
    ctrl.set_gain_db_tenths(ch, 450, 30)?;
    ctrl.request_phantom_enable(ch, 40)?;

    let st = ctrl.state(ch)?;
    assert_eq!(st.phantom_state, PhantomState::RampMutePending);
    assert!(st.preamp_muted);
    assert_eq!(st.gain_db_tenths, 120);
    assert_eq!(st.saved_gain_before_toggle_db_tenths, Some(450));

    assert!(matches!(
        ctrl.set_mute(ch, false, 45),
        Err(InterlockError::UnmuteBlockedDuringTransition {
            channel: 1,
            state: PhantomState::RampMutePending
        })
    ));
    assert!(matches!(
        ctrl.set_gain_db_tenths(ch, 300, 46),
        Err(InterlockError::PhantomBlockedByGain {
            channel: 1,
            current: 300,
            limit: 120
        })
    ));

    assert_eq!(
        ctrl.advance_stage(ch, 20, 60)?,
        PhantomState::RampMutePending
    );
    assert_eq!(ctrl.advance_stage(ch, 30, 90)?, PhantomState::Charging);
    assert_eq!(ctrl.advance_stage(ch, 100, 190)?, PhantomState::Charging);
    assert_eq!(ctrl.advance_stage(ch, 100, 290)?, PhantomState::On);
    assert_eq!(ctrl.state(ch)?.gain_db_tenths, 450);

    ctrl.set_mute(ch, false, 300)?;
    assert!(matches!(
        ctrl.set_pad(ch, PadState::Attenuated20Db, 310),
        Err(InterlockError::PadSwitchRequiresMute { channel: 1 })
    ));
    assert!(matches!(
        ctrl.request_phantom_disable(ch, 320),
        Err(InterlockError::PhantomBlockedByMute { channel: 1 })
    ));

    ctrl.set_mute(ch, true, 330)?;
    ctrl.set_pad(ch, PadState::Attenuated20Db, 340)?;
    assert_eq!(ctrl.effective_gain_db_tenths(ch)?, 250);

    ctrl.request_phantom_disable(ch, 350)?;
    assert_eq!(ctrl.state(ch)?.phantom_state, PhantomState::Discharging);
    assert_eq!(ctrl.advance_stage(ch, 250, 600)?, PhantomState::Off);
    assert_eq!(ctrl.state(ch)?.gain_db_tenths, 450);
    assert_eq!(ctrl.state(ch)?.measured_voltage_mv, 0);
    assert_eq!(ctrl.config(ch)?.input_mode, InputMode::Mic);

    Ok(())
}

#[test]
fn mode_and_cable_interlocks() -> Result<(), InterlockError> {
    let mut ctrl = new_controller()?;
    let ch_line = ChannelId::new(2)?;
    let ch_hiz = ChannelId::new(3)?;
    let ch_ribbon = ChannelId::new(4)?;
    let ch_active = ChannelId::new(5)?;

    ctrl.register_channel(default_config(2, InputMode::Line)?, 1)?;
    ctrl.register_channel(default_config(3, InputMode::HiZ)?, 2)?;
    ctrl.register_channel(default_config(4, InputMode::RibbonPassive)?, 3)?;
    ctrl.register_channel(default_config(5, InputMode::RibbonActive)?, 4)?;

    ctrl.set_cable_connected(ch_line, true, 5)?;
    ctrl.set_cable_connected(ch_hiz, true, 6)?;
    ctrl.set_cable_connected(ch_ribbon, true, 7)?;

    assert!(matches!(
        ctrl.request_phantom_enable(ch_line, 10),
        Err(InterlockError::PhantomBlockedByMode {
            channel: 2,
            mode: InputMode::Line
        })
    ));
    assert!(matches!(
        ctrl.request_phantom_enable(ch_hiz, 11),
        Err(InterlockError::PhantomBlockedByMode {
            channel: 3,
            mode: InputMode::HiZ
        })
    ));
    assert!(matches!(
        ctrl.request_phantom_enable(ch_ribbon, 12),
        Err(InterlockError::PhantomBlockedByMode {
            channel: 4,
            mode: InputMode::RibbonPassive
        })
    ));
    assert!(matches!(
        ctrl.request_phantom_enable(ch_active, 13),
        Err(InterlockError::PhantomBlockedByCable { channel: 5 })
    ));

    ctrl.set_cable_connected(ch_active, true, 14)?;
    ctrl.request_phantom_enable(ch_active, 15)?;
    assert!(matches!(
        ctrl.set_input_mode(ch_active, InputMode::Line, 16),
        Err(InterlockError::ModeSwitchWhilePhantomActive {
            channel: 5,
            state: PhantomState::RampMutePending
        })
    ));

    assert!(matches!(
        ctrl.set_input_mode(ChannelId::new(9)?, InputMode::Mic, 17),
        Err(InterlockError::ChannelNotFound(9))
    ));

    ctrl.set_input_mode(ch_line, InputMode::Mic, 18)?;
    assert_eq!(ctrl.config(ch_line)?.input_mode, InputMode::Mic);

    Ok(())
}

#[test]
fn telemetry_faults_auto_pad_and_clear() -> Result<(), InterlockError> {
    let mut ctrl = new_controller()?;
    let ch = ChannelId::new(6)?;
    ctrl.register_channel(default_config(6, InputMode::Mic)?, 1)?;
    ctrl.set_cable_connected(ch, true, 2)?;
    ctrl.set_gain_db_tenths(ch, 300, 3)?;
    ctrl.request_phantom_enable(ch, 4)?;
    ctrl.advance_stage(ch, 50, 54)?;
    ctrl.advance_stage(ch, 200, 254)?;

    assert!(matches!(
        ctrl.ingest_telemetry(ch, 70_000, 40, -100, 260),
        Err(InterlockError::TelemetryOutOfRange { channel: 6, .. })
    ));
    assert!(matches!(
        ctrl.ingest_telemetry(ch, 48_000, 40, 500, 261),
        Err(InterlockError::TelemetryOutOfRange { channel: 6, .. })
    ));

    ctrl.ingest_telemetry(ch, 48_000, 50, 0, 262)?;
    assert_eq!(ctrl.state(ch)?.pad_state, PadState::Attenuated20Db);

    ctrl.ingest_telemetry(ch, 48_000, 50, 100, 263)?;
    assert_eq!(ctrl.state(ch)?.pad_state, PadState::Attenuated30Db);

    assert!(matches!(
        ctrl.clear_fault(ch, 264),
        Err(InterlockError::NoFaultToClear { channel: 6 })
    ));

    assert!(matches!(
        ctrl.ingest_telemetry(ch, 48_000, 130, -100, 265),
        Err(InterlockError::PhantomFaultLocked {
            channel: 6,
            reason: FaultKind::OverCurrent
        })
    ));
    assert!(ctrl.state(ch)?.interlock_locked);
    assert!(matches!(
        ctrl.set_mute(ch, false, 266),
        Err(InterlockError::PhantomFaultLocked {
            channel: 6,
            reason: FaultKind::OverCurrent
        })
    ));

    ctrl.clear_fault(ch, 270)?;
    assert_eq!(ctrl.state(ch)?.phantom_state, PhantomState::Off);
    assert!(!ctrl.state(ch)?.interlock_locked);

    ctrl.request_phantom_enable(ch, 271)?;
    ctrl.advance_stage(ch, 50, 321)?;
    ctrl.advance_stage(ch, 200, 521)?;
    assert!(matches!(
        ctrl.ingest_telemetry(ch, 43_000, 50, -100, 522),
        Err(InterlockError::PhantomFaultLocked {
            channel: 6,
            reason: FaultKind::UnderVoltage
        })
    ));
    ctrl.clear_fault(ch, 523)?;

    ctrl.request_phantom_enable(ch, 524)?;
    ctrl.advance_stage(ch, 50, 574)?;
    ctrl.advance_stage(ch, 200, 774)?;
    assert!(matches!(
        ctrl.ingest_telemetry(ch, 51_000, 50, -100, 775),
        Err(InterlockError::PhantomFaultLocked {
            channel: 6,
            reason: FaultKind::OverVoltage
        })
    ));
    ctrl.clear_fault(ch, 776)?;

    ctrl.request_phantom_enable(ch, 777)?;
    assert!(matches!(
        ctrl.set_cable_connected(ch, false, 778),
        Err(InterlockError::PhantomFaultLocked {
            channel: 6,
            reason: FaultKind::CableDisconnectHot
        })
    ));
    assert!(matches!(
        ctrl.clear_fault(ch, 779),
        Err(InterlockError::PhantomBlockedByCable { channel: 6 })
    ));
    ctrl.set_cable_connected(ch, true, 780)?;
    ctrl.clear_fault(ch, 781)?;

    let ch_ribbon = ChannelId::new(7)?;
    ctrl.register_channel(default_config(7, InputMode::RibbonPassive)?, 790)?;
    assert!(matches!(
        ctrl.ingest_telemetry(ch_ribbon, 12_000, 10, -200, 791),
        Err(InterlockError::PhantomFaultLocked {
            channel: 7,
            reason: FaultKind::RibbonProtectionTrip
        })
    ));

    Ok(())
}

#[test]
fn link_group_atomic_toggle_and_snapshot_digest() -> Result<(), InterlockError> {
    let mut ctrl = new_controller()?;
    let ch1 = ChannelId::new(10)?;
    let ch2 = ChannelId::new(11)?;
    let ch3 = ChannelId::new(12)?;

    let mut cfg1 = default_config(10, InputMode::Mic)?;
    cfg1.link_group_id = Some(99);
    ctrl.register_channel(cfg1, 1)?;
    ctrl.register_channel(default_config(11, InputMode::Mic)?, 2)?;
    ctrl.register_channel(default_config(12, InputMode::Line)?, 3)?;

    let mut bad_single = BTreeSet::new();
    bad_single.insert(ch1);
    assert!(matches!(
        ctrl.bind_link_group(1, bad_single, 4),
        Err(InterlockError::LinkGroupMismatch { group_id: 1, .. })
    ));

    let mut bad_mode = BTreeSet::new();
    bad_mode.insert(ch1);
    bad_mode.insert(ch3);
    assert!(matches!(
        ctrl.bind_link_group(1, bad_mode, 5),
        Err(InterlockError::LinkGroupMismatch { group_id: 1, .. })
    ));

    let mut pair = BTreeSet::new();
    pair.insert(ch1);
    pair.insert(ch2);
    ctrl.bind_link_group(1, pair.clone(), 6)?;
    ctrl.bind_link_group(1, pair.clone(), 7)?;
    assert_eq!(ctrl.link_group(1), Some(&pair));

    ctrl.set_cable_connected(ch1, true, 8)?;
    assert!(matches!(
        ctrl.apply_group_phantom(1, true, 9),
        Err(InterlockError::PhantomBlockedByCable { channel: 11 })
    ));
    assert_eq!(ctrl.state(ch1)?.phantom_state, PhantomState::Off);

    ctrl.set_cable_connected(ch2, true, 10)?;
    let digest_before = ctrl.snapshot_digest();
    ctrl.apply_group_phantom(1, true, 11)?;
    let digest_after = ctrl.snapshot_digest();
    assert_ne!(digest_before, digest_after);

    assert_eq!(
        ctrl.state(ch1)?.phantom_state,
        PhantomState::RampMutePending
    );
    assert_eq!(
        ctrl.state(ch2)?.phantom_state,
        PhantomState::RampMutePending
    );
    assert_eq!(ctrl.advance_stage(ch1, 250, 260)?, PhantomState::Charging);
    assert_eq!(ctrl.advance_stage(ch1, 200, 460)?, PhantomState::On);
    assert_eq!(ctrl.advance_stage(ch2, 250, 461)?, PhantomState::Charging);
    assert_eq!(ctrl.advance_stage(ch2, 200, 661)?, PhantomState::On);
    assert_eq!(ctrl.advance_stage(ch2, 10, 662)?, PhantomState::On);

    ctrl.apply_group_phantom(1, false, 700)?;
    assert_eq!(ctrl.state(ch1)?.phantom_state, PhantomState::Discharging);
    assert_eq!(ctrl.state(ch2)?.phantom_state, PhantomState::Discharging);

    assert!(
        ctrl.events()
            .iter()
            .any(|ev| ev.kind == InterlockEventKind::LinkGroupUnbound)
    );

    Ok(())
}

#[test]
fn gain_validation_and_error_display_are_simplified_chinese() -> Result<(), InterlockError> {
    let mut ctrl = InterlockController::new(2)?;
    let ch = ChannelId::new(20)?;
    ctrl.register_channel(default_config(20, InputMode::Mic)?, 1)?;
    ctrl.set_gain_db_tenths(ch, 100, 2)?;
    ctrl.set_gain_db_tenths(ch, 200, 3)?;
    assert_eq!(ctrl.events().len(), 2);

    let err_range = ctrl.set_gain_db_tenths(ch, 700, 4);
    assert!(matches!(
        err_range,
        Err(InterlockError::GainOutOfRange { .. })
    ));
    let err_step = ctrl.set_gain_db_tenths(ch, 15, 5);
    assert!(matches!(
        err_step,
        Err(InterlockError::GainStepMismatch { .. })
    ));

    let samples = [
        InterlockError::InvalidChannelId(0),
        InterlockError::ChannelAlreadyExists(1),
        InterlockError::ChannelNotFound(2),
        InterlockError::InvalidConfig("测试配置错误".to_string()),
        InterlockError::GainOutOfRange {
            channel: 1,
            requested: 700,
            min: 0,
            max: 600,
        },
        InterlockError::GainStepMismatch {
            channel: 1,
            requested: 15,
            step: 10,
        },
        InterlockError::PhantomBlockedByMode {
            channel: 1,
            mode: InputMode::RibbonPassive,
        },
        InterlockError::PhantomBlockedByCable { channel: 1 },
        InterlockError::PhantomBlockedByGain {
            channel: 1,
            current: 300,
            limit: 120,
        },
        InterlockError::PhantomBlockedByMute { channel: 1 },
        InterlockError::PhantomTransitionActive {
            channel: 1,
            state: PhantomState::Charging,
        },
        InterlockError::PhantomFaultLocked {
            channel: 1,
            reason: FaultKind::OverCurrent,
        },
        InterlockError::ModeSwitchWhilePhantomActive {
            channel: 1,
            state: PhantomState::On,
        },
        InterlockError::PadSwitchRequiresMute { channel: 1 },
        InterlockError::UnmuteBlockedDuringTransition {
            channel: 1,
            state: PhantomState::Discharging,
        },
        InterlockError::LinkGroupMismatch {
            group_id: 1,
            detail: "不一致".to_string(),
        },
        InterlockError::TelemetryOutOfRange {
            channel: 1,
            detail: "越界".to_string(),
        },
        InterlockError::NoFaultToClear { channel: 1 },
    ];
    for err in samples {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }

    assert!(matches!(
        ctrl.apply_group_phantom(42, true, 10),
        Err(InterlockError::LinkGroupMismatch { group_id: 42, .. })
    ));

    Ok(())
}
