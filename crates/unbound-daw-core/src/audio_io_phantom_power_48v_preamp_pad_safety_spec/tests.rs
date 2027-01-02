use super::{
    ChannelId, ConnectorType, HardwareFault, InterlockError, InterlockPolicy, MicrophoneProfile,
    PadAttenuation, PhantomPadInterlockController, PhantomState, PlugState, PreampPolarity,
    SafetyEvent, SafetySeverity,
};

fn build_controller() -> Result<PhantomPadInterlockController, InterlockError> {
    PhantomPadInterlockController::new(InterlockPolicy::default())
}

#[test]
fn policy_validation_rejects_invalid_ranges() {
    let mut bad_ramp = InterlockPolicy::default();
    bad_ramp.ramp_up_ms = 0;
    assert!(matches!(
        PhantomPadInterlockController::new(bad_ramp),
        Err(InterlockError::InvalidPolicy(_))
    ));

    let mut bad_voltage = InterlockPolicy::default();
    bad_voltage.min_safe_voltage_v = 55.0;
    assert!(bad_voltage.validate().is_err());

    let mut bad_budget = InterlockPolicy::default();
    bad_budget.total_bank_current_budget_ma = 5.0;
    assert!(bad_budget.validate().is_err());

    let mut bad_gain = InterlockPolicy::default();
    bad_gain.gain_step_db = 0.0;
    assert!(bad_gain.validate().is_err());

    let mut bad_unplug = InterlockPolicy::default();
    bad_unplug.unplug_safe_voltage_v = 45.0;
    assert!(bad_unplug.validate().is_err());

    let mut bad_clip = InterlockPolicy::default();
    bad_clip.clip_consecutive_frames = 0;
    assert!(bad_clip.validate().is_err());

    let mut bad_thermal = InterlockPolicy::default();
    bad_thermal.thermal_warning_c = -10.0;
    assert!(bad_thermal.validate().is_err());

    let mut bad_log = InterlockPolicy::default();
    bad_log.max_event_log_len = 0;
    assert!(bad_log.validate().is_err());
}

#[test]
fn phantom_enable_ramp_up_and_disable_ramp_down() -> Result<(), InterlockError> {
    let mut ctrl = build_controller()?;
    let ch1 = ChannelId(1);
    ctrl.register_channel(
        ch1,
        "主唱".to_string(),
        ConnectorType::Xlr,
        PlugState::XlrPlugged,
        MicrophoneProfile::CondenserActive,
    )?;

    let plan = ctrl.request_phantom_enable(ch1, 100)?;
    assert_eq!(plan.target_state, PhantomState::On);
    assert_eq!(plan.duration_ms, 500);
    assert!(ctrl.channel(ch1)?.auto_muted_by_interlock);
    assert!(ctrl.channel(ch1)?.is_effectually_muted());

    assert!(matches!(
        ctrl.request_phantom_enable(ch1, 200),
        Err(InterlockError::TransitionInProgress { .. })
    ));

    let mid = ctrl.tick(250, 350);
    assert!(mid.is_empty());
    assert_eq!(ctrl.channel(ch1)?.phantom_state, PhantomState::RampingUp);
    assert!((ctrl.channel(ch1)?.phantom_voltage_v - 24.0).abs() < 1e-6);

    let done = ctrl.tick(250, 600);
    assert_eq!(ctrl.channel(ch1)?.phantom_state, PhantomState::On);
    assert!((ctrl.channel(ch1)?.phantom_voltage_v - 48.0).abs() < 1e-6);
    assert!(!ctrl.channel(ch1)?.auto_muted_by_interlock);
    assert!(
        done.iter()
            .any(|e| matches!(e, SafetyEvent::PhantomEnabled { channel, .. } if *channel == ch1))
    );
    assert!(
        done.iter()
            .any(|e| matches!(e, SafetyEvent::AutoMuteReleased { channel, .. } if *channel == ch1))
    );

    let idempotent = ctrl.request_phantom_enable(ch1, 650)?;
    assert_eq!(idempotent.duration_ms, 0);

    let down = ctrl.request_phantom_disable(ch1, 700)?;
    assert_eq!(down.target_state, PhantomState::Off);
    assert_eq!(down.duration_ms, 1500);
    assert_eq!(ctrl.channel(ch1)?.phantom_state, PhantomState::RampingDown);

    let _ = ctrl.tick(1500, 2200);
    assert_eq!(ctrl.channel(ch1)?.phantom_state, PhantomState::Off);
    assert_eq!(ctrl.channel(ch1)?.phantom_voltage_v, 0.0);

    let off_idempotent = ctrl.request_phantom_disable(ch1, 2300)?;
    assert_eq!(off_idempotent.duration_ms, 0);
    Ok(())
}

#[test]
fn blocks_unsafe_connectors_ribbon_line_and_unknown_mic() -> Result<(), InterlockError> {
    let mut ctrl = build_controller()?;
    ctrl.register_channel(
        ChannelId(1),
        "线路".to_string(),
        ConnectorType::TrsLine,
        PlugState::TrsPlugged,
        MicrophoneProfile::CondenserActive,
    )?;
    ctrl.register_channel(
        ChannelId(2),
        "乐器".to_string(),
        ConnectorType::TsInstrument,
        PlugState::TsPlugged,
        MicrophoneProfile::DynamicMovingCoil,
    )?;
    ctrl.register_channel(
        ChannelId(3),
        "铝带".to_string(),
        ConnectorType::Xlr,
        PlugState::XlrPlugged,
        MicrophoneProfile::RibbonPassive,
    )?;
    ctrl.register_channel(
        ChannelId(4),
        "复合".to_string(),
        ConnectorType::ComboXlrTrs,
        PlugState::XlrPlugged,
        MicrophoneProfile::LineSource,
    )?;
    ctrl.register_channel(
        ChannelId(5),
        "未知".to_string(),
        ConnectorType::Xlr,
        PlugState::XlrPlugged,
        MicrophoneProfile::Unknown,
    )?;

    assert!(matches!(
        ctrl.request_phantom_enable(ChannelId(1), 0),
        Err(InterlockError::ConnectorIncompatibleWith48v { .. })
    ));
    assert!(matches!(
        ctrl.request_phantom_enable(ChannelId(2), 0),
        Err(InterlockError::ConnectorIncompatibleWith48v { .. })
    ));
    assert!(matches!(
        ctrl.request_phantom_enable(ChannelId(3), 0),
        Err(InterlockError::PassiveRibbonBlocked { .. })
    ));
    assert!(matches!(
        ctrl.request_phantom_enable(ChannelId(4), 0),
        Err(InterlockError::LineSourceBlocked { .. })
    ));
    assert!(matches!(
        ctrl.request_phantom_enable(ChannelId(5), 0),
        Err(InterlockError::UnknownMicRequiresAck { .. })
    ));

    ctrl.set_microphone_profile(ChannelId(5), MicrophoneProfile::Unknown, true, 10)?;
    assert!(ctrl.request_phantom_enable(ChannelId(5), 20).is_ok());

    assert!(
        format!(
            "{}",
            InterlockError::PassiveRibbonBlocked {
                channel: ChannelId(3)
            }
        )
        .contains("无源铝带话筒")
    );
    Ok(())
}

#[test]
fn requires_manual_mute_when_auto_mute_disabled() -> Result<(), InterlockError> {
    let mut policy = InterlockPolicy::default();
    policy.auto_mute_during_transition = false;
    policy.require_mute_before_48v_toggle = true;
    let mut ctrl = PhantomPadInterlockController::new(policy)?;
    let ch1 = ChannelId(1);
    ctrl.register_channel(
        ch1,
        "播客".to_string(),
        ConnectorType::Xlr,
        PlugState::XlrPlugged,
        MicrophoneProfile::CondenserActive,
    )?;

    assert!(matches!(
        ctrl.request_phantom_enable(ch1, 0),
        Err(InterlockError::MuteRequiredBeforeTransition { .. })
    ));
    ctrl.set_muted(ch1, true)?;
    let plan = ctrl.request_phantom_enable(ch1, 10)?;
    assert_eq!(plan.mute_hold_ms, 0);
    let _ = ctrl.tick(500, 510);

    ctrl.set_muted(ch1, false)?;
    assert!(matches!(
        ctrl.request_phantom_disable(ch1, 520),
        Err(InterlockError::MuteRequiredBeforeTransition { .. })
    ));
    Ok(())
}

#[test]
fn enforces_bank_current_budget_and_emergency_all_off() -> Result<(), InterlockError> {
    let mut policy = InterlockPolicy::default();
    policy.total_bank_current_budget_ma = 20.0;
    policy.max_channel_current_ma = 10.0;
    let mut ctrl = PhantomPadInterlockController::new(policy)?;

    for i in 1..=3 {
        ctrl.register_channel(
            ChannelId(i),
            format!("输入{}", i),
            ConnectorType::Xlr,
            PlugState::XlrPlugged,
            MicrophoneProfile::RibbonActive,
        )?;
    }

    assert!(ctrl.request_phantom_enable(ChannelId(1), 0).is_ok());
    assert!(ctrl.request_phantom_enable(ChannelId(2), 0).is_ok());
    assert_eq!(ctrl.bank_headroom_ma(), 0.0);

    let advisories = ctrl.evaluate_channel_advisories(ChannelId(3))?;
    assert!(
        advisories
            .iter()
            .any(|a| a.severity == SafetySeverity::Warning)
    );

    assert!(matches!(
        ctrl.request_phantom_enable(ChannelId(3), 0),
        Err(InterlockError::BankCurrentBudgetExceeded { .. })
    ));

    let affected = ctrl.emergency_all_off(100);
    assert_eq!(affected, 2);
    assert_eq!(
        ctrl.channel(ChannelId(1))?.phantom_state,
        PhantomState::RampingDown
    );
    assert_eq!(
        ctrl.channel(ChannelId(2))?.phantom_state,
        PhantomState::RampingDown
    );
    assert_eq!(ctrl.active_phantom_channels().len(), 0);
    Ok(())
}

#[test]
fn pad_switching_compensates_gain_and_auto_mutes() -> Result<(), InterlockError> {
    let mut ctrl = build_controller()?;
    let ch1 = ChannelId(1);
    ctrl.register_channel(
        ch1,
        "底鼓".to_string(),
        ConnectorType::Xlr,
        PlugState::XlrPlugged,
        MicrophoneProfile::DynamicMovingCoil,
    )?;

    assert_eq!(ctrl.set_gain_db(ch1, 30.2)?, 30.0);
    let compensated = ctrl.set_pad(ch1, PadAttenuation::Pad20Db, true, 100)?;
    assert_eq!(compensated, 50.0);
    assert_eq!(ctrl.channel(ch1)?.effective_gain_db(), 30.0);
    assert!(ctrl.channel(ch1)?.auto_muted_by_interlock);
    assert_eq!(ctrl.channel(ch1)?.last_pad_switch_ms, Some(100));

    let same = ctrl.set_pad(ch1, PadAttenuation::Pad20Db, true, 110)?;
    assert_eq!(same, 50.0);

    let _ = ctrl.tick(80, 180);
    assert!(!ctrl.channel(ch1)?.auto_muted_by_interlock);

    let clamped = ctrl.set_pad(ch1, PadAttenuation::Pad30Db, true, 200)?;
    assert_eq!(clamped, 60.0);
    ctrl.set_polarity(ch1, PreampPolarity::Inverted)?;
    ctrl.set_high_pass(ch1, true)?;
    assert_eq!(ctrl.channel(ch1)?.polarity, PreampPolarity::Inverted);
    assert!(ctrl.channel(ch1)?.high_pass_enabled);
    assert!(matches!(
        ctrl.set_gain_db(ch1, 90.0),
        Err(InterlockError::InvalidGainDb { .. })
    ));
    Ok(())
}

#[test]
fn telemetry_trips_fault_locks_and_requires_discharge_before_clear() -> Result<(), InterlockError> {
    let mut ctrl = build_controller()?;
    let ch1 = ChannelId(1);
    ctrl.register_channel(
        ch1,
        "吊杆".to_string(),
        ConnectorType::Xlr,
        PlugState::XlrPlugged,
        MicrophoneProfile::DirectBoxActive,
    )?;

    ctrl.request_phantom_enable(ch1, 0)?;
    let _ = ctrl.tick(500, 500);

    let events = ctrl.ingest_telemetry(ch1, 48.0, 14.5, -12.0, 40.0, 600)?;
    assert!(
        events
            .iter()
            .any(|e| matches!(e, SafetyEvent::FaultTripped { .. }))
    );
    assert_eq!(ctrl.channel(ch1)?.phantom_state, PhantomState::FaultLocked);
    assert!(ctrl.faulted_channels().contains(&ch1));

    assert!(matches!(
        ctrl.set_pad(ch1, PadAttenuation::Pad10Db, false, 650),
        Err(InterlockError::PadSwitchLockedDuringFault { .. })
    ));
    assert!(matches!(
        ctrl.clear_fault(ch1, 700),
        Err(InterlockError::UnsafeFaultClearVoltage { .. })
    ));

    let _ = ctrl.tick(1500, 2200);
    ctrl.clear_fault(ch1, 2200)?;
    assert_eq!(ctrl.channel(ch1)?.phantom_state, PhantomState::Off);
    assert!(matches!(
        ctrl.clear_fault(ch1, 2210),
        Err(InterlockError::NoActiveFault { .. })
    ));

    ctrl.inject_fault(ch1, HardwareFault::ShortCircuit, 2300)?;
    ctrl.clear_fault(ch1, 2310)?;
    ctrl.inject_fault(ch1, HardwareFault::GroundFault, 2320)?;
    ctrl.clear_fault(ch1, 2330)?;
    assert!(
        ctrl.ingest_telemetry(ch1, f64::NAN, 0.0, -10.0, 30.0, 2340)
            .is_err()
    );
    Ok(())
}

#[test]
fn telemetry_clip_streak_and_profile_hot_switch_protection() -> Result<(), InterlockError> {
    let mut ctrl = build_controller()?;
    let ch1 = ChannelId(1);
    let ch2 = ChannelId(2);
    ctrl.register_channel(
        ch1,
        "军鼓".to_string(),
        ConnectorType::Xlr,
        PlugState::XlrPlugged,
        MicrophoneProfile::CondenserActive,
    )?;
    ctrl.register_channel(
        ch2,
        "贝斯".to_string(),
        ConnectorType::ComboXlrTrs,
        PlugState::XlrPlugged,
        MicrophoneProfile::DirectBoxPassive,
    )?;

    assert!(matches!(
        ctrl.register_channel(
            ch1,
            "重复".to_string(),
            ConnectorType::Xlr,
            PlugState::XlrPlugged,
            MicrophoneProfile::Unknown
        ),
        Err(InterlockError::DuplicateChannel(_))
    ));

    assert!(ctrl.link_channels(1, &[ch1, ch2]).is_ok());
    assert_eq!(ctrl.linked_groups().len(), 1);
    assert!(ctrl.unlink_group(1));

    let pre_advisories = ctrl.evaluate_channel_advisories(ch1)?;
    assert!(
        pre_advisories
            .iter()
            .any(|a| a.severity == SafetySeverity::Info)
    );

    ctrl.request_phantom_enable(ch1, 0)?;
    let _ = ctrl.tick(500, 500);

    let _ = ctrl.ingest_telemetry(ch1, 48.0, 5.0, -0.1, 35.0, 510)?;
    let _ = ctrl.ingest_telemetry(ch1, 48.0, 5.0, -0.1, 35.0, 520)?;
    let clip_events = ctrl.ingest_telemetry(ch1, 48.0, 5.0, -0.1, 35.0, 530)?;
    assert!(clip_events.iter().any(|e| matches!(
        e,
        SafetyEvent::PadSuggestionIssued {
            suggested: PadAttenuation::Pad10Db,
            ..
        }
    )));

    let post_advisories = ctrl.evaluate_channel_advisories(ch1)?;
    assert!(
        post_advisories
            .iter()
            .any(|a| a.suggested_pad == Some(PadAttenuation::Pad10Db))
    );

    ctrl.set_microphone_profile(ch1, MicrophoneProfile::RibbonPassive, false, 600)?;
    assert_eq!(ctrl.channel(ch1)?.phantom_state, PhantomState::RampingDown);
    let warn_advisories = ctrl.evaluate_channel_advisories(ch1)?;
    assert!(
        warn_advisories
            .iter()
            .any(|a| a.severity == SafetySeverity::Warning)
    );

    ctrl.update_plug_state(ch1, PlugState::Unplugged, 650)?;
    assert!(
        ctrl.events()
            .iter()
            .any(|e| matches!(e, SafetyEvent::HotUnplugWarning { .. }))
    );

    let snap = ctrl.snapshot();
    assert_eq!(snap.total_channels, 2);
    assert_eq!(snap.linked_group_count, 0);
    assert!(snap.event_count > 0);
    assert_eq!(ctrl.policy().nominal_voltage_v, 48.0);
    Ok(())
}

#[test]
fn telemetry_under_voltage_over_voltage_and_thermal_faults() -> Result<(), InterlockError> {
    let mut ctrl = build_controller()?;
    let ch1 = ChannelId(1);
    ctrl.register_channel(
        ch1,
        "环境".to_string(),
        ConnectorType::Xlr,
        PlugState::XlrPlugged,
        MicrophoneProfile::CondenserActive,
    )?;

    ctrl.request_phantom_enable(ch1, 0)?;
    let _ = ctrl.tick(500, 500);

    let uv = ctrl.ingest_telemetry(ch1, 39.0, 5.0, -20.0, 35.0, 510)?;
    assert!(uv.iter().any(|e| matches!(
        e,
        SafetyEvent::FaultTripped {
            fault: HardwareFault::UnderVoltage { .. },
            ..
        }
    )));
    let _ = ctrl.tick(1500, 2010);
    ctrl.clear_fault(ch1, 2010)?;

    let ov = ctrl.ingest_telemetry(ch1, 56.0, 5.0, -20.0, 35.0, 2020)?;
    assert!(ov.iter().any(|e| matches!(
        e,
        SafetyEvent::FaultTripped {
            fault: HardwareFault::OverVoltage { .. },
            ..
        }
    )));
    let _ = ctrl.tick(2000, 4020);
    ctrl.clear_fault(ch1, 4020)?;

    let th = ctrl.ingest_telemetry(ch1, 0.0, 0.0, -20.0, 82.0, 4030)?;
    assert!(th.iter().any(|e| matches!(
        e,
        SafetyEvent::FaultTripped {
            fault: HardwareFault::ThermalWarning { .. },
            ..
        }
    )));
    Ok(())
}
