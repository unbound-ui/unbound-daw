use super::*;

fn setup_controller() -> PreampRecallController {
    let mut ctrl = PreampRecallController::default();
    let rail = PhantomRailBudget::iec_61938_default(1, 200, 4).unwrap_or_else(|e| {
        let _ = e;
        PhantomRailBudget {
            bank_id: 1,
            nominal_voltage_mv: IEC_61938_NOMINAL_MV,
            measured_voltage_mv: IEC_61938_NOMINAL_MV,
            min_operating_voltage_mv: IEC_61938_MIN_MV,
            max_operating_voltage_mv: IEC_61938_MAX_MV,
            max_total_current_ma_tenth: 200,
            max_active_channels: 4,
            active_draw_ma_tenth: 0,
            active_channels: BTreeSet::new(),
            overcurrent_tripped: false,
        }
    });
    let _ = ctrl.register_rail(rail);
    ctrl
}

fn make_channel(
    id: u32,
    name: &str,
    connector: InputConnectorKind,
    mic: MicrophoneClass,
) -> PreampChannelState {
    PreampChannelState::new(id, name.to_string(), 1, connector, mic).unwrap_or_else(|_| {
        PreampChannelState {
            channel_id: id,
            label: "默认通道".to_string(),
            bank_id: 1,
            connector,
            mic_class: mic,
            gain_db_tenth: 0,
            trim_db_tenth: 0,
            pad: PadAttenuationDb::Off,
            phantom: PhantomPowerState::Off,
            polarity: PolarityState::Normal,
            impedance: ImpedancePreset::Standard1500Ohm,
            hpf: HighPassFilterSpec::default(),
            muted: true,
            phantom_safe_lock: false,
            recall_safe: false,
            phantom_confirmed: false,
            external_patchbay_lock: false,
            estimated_draw_ma_tenth: mic.typical_draw_ma_tenth(),
            link_mode: ChannelLinkMode::Independent,
            link_group_id: None,
            revision: 1,
        }
    })
}

fn register_studio(ctrl: &mut PreampRecallController, id: u32, name: &str, mic: MicrophoneClass) {
    let ch = make_channel(id, name, InputConnectorKind::XlrBalanced, mic);
    let res = ctrl.register_channel(ch, PreampCapabilities::standard_studio_dca());
    assert!(res.is_ok());
}

#[test]
fn test_enum_labels_and_codes() {
    assert_eq!(InputConnectorKind::XlrBalanced.label_zh(), "平衡 XLR 接口");
    assert_eq!(InputConnectorKind::TrsLine.label_zh(), "TRS 线路接口");
    assert_eq!(InputConnectorKind::HiZInstrument.label_zh(), "高阻乐器接口");
    assert_eq!(
        InputConnectorKind::ComboXlrTrs.label_zh(),
        "XLR/TRS 复合接口"
    );
    assert_eq!(
        InputConnectorKind::DanteStageBox.label_zh(),
        "Dante 舞台箱通道"
    );
    assert_eq!(
        InputConnectorKind::MadiStageBox.label_zh(),
        "MADI 舞台箱通道"
    );
    assert_eq!(
        InputConnectorKind::Aes67Network.label_zh(),
        "AES67 网络通道"
    );
    assert!(InputConnectorKind::XlrBalanced.supports_phantom_electrically());
    assert!(!InputConnectorKind::TrsLine.supports_phantom_electrically());
    assert!(!InputConnectorKind::HiZInstrument.supports_phantom_electrically());

    assert_eq!(MicrophoneClass::Dynamic.label_zh(), "动圈话筒");
    assert_eq!(
        MicrophoneClass::RibbonPassive.phantom_safety_level(),
        PhantomSafetyLevel::Blocked
    );
    assert_eq!(
        MicrophoneClass::RibbonActive.phantom_safety_level(),
        PhantomSafetyLevel::Required
    );
    assert_eq!(
        MicrophoneClass::CondenserLargeDiaphragm.typical_draw_ma_tenth(),
        45
    );
    assert_eq!(
        MicrophoneClass::CondenserSmallDiaphragm.typical_draw_ma_tenth(),
        32
    );
    assert_eq!(MicrophoneClass::DirectBoxActive.typical_draw_ma_tenth(), 38);
    assert_eq!(
        MicrophoneClass::DirectBoxPassive.phantom_safety_level(),
        PhantomSafetyLevel::Safe
    );
    assert_eq!(
        MicrophoneClass::LineLevelSource.phantom_safety_level(),
        PhantomSafetyLevel::Blocked
    );
    assert_eq!(
        MicrophoneClass::InstrumentPassive.phantom_safety_level(),
        PhantomSafetyLevel::Blocked
    );
    assert_eq!(
        MicrophoneClass::Unknown.phantom_safety_level(),
        PhantomSafetyLevel::Caution
    );

    assert_eq!(PhantomSafetyLevel::Safe.label_zh(), "安全兼容");
    assert_eq!(PhantomSafetyLevel::Caution.label_zh(), "需确认");
    assert_eq!(PhantomSafetyLevel::Blocked.label_zh(), "禁止供电");
    assert_eq!(PhantomSafetyLevel::Required.label_zh(), "需要 48V");

    assert_eq!(PhantomPowerState::Off.label_zh(), "已关闭");
    assert_eq!(PhantomPowerState::RampingUp.label_zh(), "升压中");
    assert_eq!(PhantomPowerState::On.label_zh(), "已开启");
    assert_eq!(PhantomPowerState::RampingDown.label_zh(), "降压中");
    assert_eq!(PhantomPowerState::FaultLatched.label_zh(), "故障锁存");
    assert_eq!(PhantomPowerState::InterlockLocked.label_zh(), "联锁锁定");
    assert!(PhantomPowerState::On.is_energized());
    assert!(PhantomPowerState::RampingUp.requested_on());
    assert!(!PhantomPowerState::RampingDown.requested_on());

    assert_eq!(PadAttenuationDb::Off.code_id(), 0);
    assert_eq!(PadAttenuationDb::Minus10Db.code_id(), 10);
    assert_eq!(PadAttenuationDb::Minus15Db.code_id(), 15);
    assert_eq!(PadAttenuationDb::Minus20Db.code_id(), 20);
    assert_eq!(PadAttenuationDb::Minus26Db.code_id(), 26);
    assert_eq!(PadAttenuationDb::Minus30Db.code_id(), 30);
    assert_eq!(PadAttenuationDb::Minus20Db.label_zh(), "-20 dB 衰减");

    assert_eq!(ImpedancePreset::Low300Ohm.ohms(), 300);
    assert_eq!(ImpedancePreset::Standard1500Ohm.ohms(), 1_500);
    assert_eq!(ImpedancePreset::Medium3000Ohm.ohms(), 3_000);
    assert_eq!(ImpedancePreset::High10000Ohm.ohms(), 10_000);
    assert_eq!(ImpedancePreset::Instrument1MOhm.ohms(), 1_000_000);
    assert_eq!(ImpedancePreset::Low300Ohm.code_id(), 1);
    assert_eq!(ImpedancePreset::Instrument1MOhm.code_id(), 5);

    assert_eq!(HighPassSlope::Bypass.code_id(), 0);
    assert_eq!(HighPassSlope::Db6PerOct.code_id(), 6);
    assert_eq!(HighPassSlope::Db12PerOct.code_id(), 12);
    assert_eq!(HighPassSlope::Db18PerOct.code_id(), 18);
    assert_eq!(HighPassSlope::Db24PerOct.code_id(), 24);
    assert_eq!(HighPassSlope::Db12PerOct.label_zh(), "12 dB/倍频程");

    assert_eq!(PolarityState::Normal.label_zh(), "正相");
    assert_eq!(PolarityState::Inverted.code_id(), 1);
    assert_eq!(
        PreampHardwareTopology::DigitallyControlledAnalog.label_zh(),
        "数控模拟话放"
    );
    assert_eq!(
        PreampHardwareTopology::StageBoxRemote.label_zh(),
        "远程舞台箱话放"
    );
    assert_eq!(RecallMode::CrossfadeRamp.label_zh(), "斜坡渐变切换");
    assert_eq!(ChannelLinkMode::StereoPaired.label_zh(), "立体声配对");
    assert_eq!(PowerRailHealth::Nominal.label_zh(), "正常");
}

#[test]
fn test_capabilities_validation_and_quantization() {
    let dca = PreampCapabilities::standard_studio_dca();
    assert!(dca.validate().is_ok());
    assert_eq!(dca.clamp_and_quantize_gain(123), (125, true));
    assert_eq!(dca.clamp_and_quantize_gain(120), (120, false));
    assert_eq!(dca.clamp_and_quantize_gain(-50), (0, true));
    assert_eq!(dca.clamp_and_quantize_gain(900), (720, true));
    assert!(dca.validate_pad(PadAttenuationDb::Minus20Db).is_ok());
    assert!(dca.validate_pad(PadAttenuationDb::Minus26Db).is_err());
    assert!(
        dca.validate_impedance(ImpedancePreset::High10000Ohm)
            .is_ok()
    );
    assert!(
        dca.validate_connector(InputConnectorKind::XlrBalanced)
            .is_ok()
    );
    assert!(
        dca.validate_connector(InputConnectorKind::MadiStageBox)
            .is_err()
    );

    let stage = PreampCapabilities::stagebox_remote_unit();
    assert!(stage.validate().is_ok());
    assert!(stage.validate_pad(PadAttenuationDb::Minus26Db).is_ok());
    assert!(
        stage
            .validate_hpf(&HighPassFilterSpec {
                enabled: true,
                frequency_hz: 80,
                slope: HighPassSlope::Db12PerOct,
            })
            .is_ok()
    );
    assert!(
        stage
            .validate_hpf(&HighPassFilterSpec {
                enabled: true,
                frequency_hz: 10,
                slope: HighPassSlope::Db12PerOct,
            })
            .is_err()
    );
    assert!(
        stage
            .validate_hpf(&HighPassFilterSpec {
                enabled: false,
                frequency_hz: 80,
                slope: HighPassSlope::Db24PerOct,
            })
            .is_err()
    );

    let mut bad = dca.clone();
    bad.min_gain_db_tenth = 500;
    bad.max_gain_db_tenth = 100;
    assert!(matches!(
        bad.validate(),
        Err(RecallSpecError::InvalidGainRange { .. })
    ));

    let mut bad_step = dca.clone();
    bad_step.step_db_tenth = 0;
    assert!(matches!(
        bad_step.validate(),
        Err(RecallSpecError::InvalidGainStep(0))
    ));

    let mut bad_hpf = dca.clone();
    bad_hpf.hpf_min_hz = 300;
    bad_hpf.hpf_max_hz = 100;
    assert!(matches!(
        bad_hpf.validate(),
        Err(RecallSpecError::InvalidHpfRange { .. })
    ));

    let mut bad_ramp = dca;
    bad_ramp.gain_ramp_ms = 0;
    assert!(matches!(
        bad_ramp.validate(),
        Err(RecallSpecError::InvalidRampDuration(0))
    ));
}

#[test]
fn test_error_display_chinese_coverage() {
    let samples = vec![
        RecallSpecError::ChannelNotFound(1),
        RecallSpecError::ChannelAlreadyExists(2),
        RecallSpecError::RailNotFound(3),
        RecallSpecError::RailAlreadyExists(4),
        RecallSpecError::SceneNotFound(5),
        RecallSpecError::SceneAlreadyExists(6),
        RecallSpecError::LinkGroupNotFound(7),
        RecallSpecError::EmptyLabel,
        RecallSpecError::InvalidGainRange { min: 10, max: 5 },
        RecallSpecError::InvalidGainStep(0),
        RecallSpecError::InvalidHpfRange { min: 200, max: 100 },
        RecallSpecError::InvalidHpfFrequency {
            freq_hz: 5,
            min: 20,
            max: 400,
        },
        RecallSpecError::UnsupportedPad(PadAttenuationDb::Minus30Db),
        RecallSpecError::UnsupportedImpedance(ImpedancePreset::Instrument1MOhm),
        RecallSpecError::UnsupportedHpfSlope(HighPassSlope::Db24PerOct),
        RecallSpecError::UnsupportedConnector(InputConnectorKind::Aes67Network),
        RecallSpecError::TrimOutOfRange {
            value: 500,
            min: -240,
            max: 240,
        },
        RecallSpecError::PhantomNotSupported(8),
        RecallSpecError::PhantomInterlockBlocked {
            channel_id: 9,
            reasons: vec![InterlockReason::PassiveRibbonProtection],
        },
        RecallSpecError::PhantomConfirmationRequired(10),
        RecallSpecError::PhantomRailBudgetExceeded {
            bank_id: 1,
            requested: 50,
            available: 20,
        },
        RecallSpecError::PhantomRailChannelLimitReached {
            bank_id: 1,
            limit: 4,
        },
        RecallSpecError::PhantomRailVoltageFault {
            bank_id: 1,
            voltage_mv: 39_000,
        },
        RecallSpecError::PhantomFaultLatched(11),
        RecallSpecError::MuteRequiredBeforeSwitch(12),
        RecallSpecError::SceneChecksumMismatch {
            scene_id: 1,
            stored: 1,
            computed: 2,
        },
        RecallSpecError::SceneCapacityExceeded {
            count: 600,
            limit: 512,
        },
        RecallSpecError::EmptyUndoStack,
        RecallSpecError::InvalidRampDuration(0),
        RecallSpecError::InvalidRailWindow {
            min_mv: 50_000,
            max_mv: 40_000,
        },
        RecallSpecError::DuplicateLinkChannel {
            group_id: 1,
            channel_id: 2,
        },
        RecallSpecError::LinkGroupTooSmall(3),
        RecallSpecError::StateInvariantViolation("测试".to_string()),
    ];
    for err in samples {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn test_phantom_interlock_rules_and_unknown_mic() {
    let mut ctrl = setup_controller();
    register_studio(
        &mut ctrl,
        1,
        "主唱电容",
        MicrophoneClass::CondenserLargeDiaphragm,
    );
    register_studio(&mut ctrl, 2, "复古铝带", MicrophoneClass::RibbonPassive);
    register_studio(&mut ctrl, 3, "未知麦", MicrophoneClass::Unknown);
    let trs_ch = make_channel(
        4,
        "键盘线路",
        InputConnectorKind::TrsLine,
        MicrophoneClass::Dynamic,
    );
    assert!(
        ctrl.register_channel(trs_ch, PreampCapabilities::standard_studio_dca())
            .is_ok()
    );

    let res_ribbon = ctrl.request_phantom_power(2, true, 100);
    assert!(matches!(
        res_ribbon,
        Err(RecallSpecError::PhantomInterlockBlocked { .. })
    ));

    let res_trs = ctrl.request_phantom_power(4, true, 101);
    assert!(matches!(
        res_trs,
        Err(RecallSpecError::PhantomInterlockBlocked { .. })
    ));

    let res_unknown = ctrl.request_phantom_power(3, true, 102);
    assert!(matches!(
        res_unknown,
        Err(RecallSpecError::PhantomConfirmationRequired(3))
    ));
    assert!(ctrl.confirm_phantom_unknown_mic(3, true, 103).is_ok());
    assert_eq!(
        ctrl.request_phantom_power(3, true, 104),
        Ok(PhantomPowerState::RampingUp)
    );
    assert_eq!(
        ctrl.advance_phantom_ramp_complete(3, 105),
        Ok(PhantomPowerState::On)
    );

    assert!(ctrl.set_mute(1, false, 106).is_ok());
    assert!(matches!(
        ctrl.request_phantom_power(1, true, 107),
        Err(RecallSpecError::PhantomInterlockBlocked { .. })
    ));
    assert!(ctrl.set_mute(1, true, 108).is_ok());
    assert_eq!(
        ctrl.request_phantom_power(1, true, 109),
        Ok(PhantomPowerState::RampingUp)
    );
    assert_eq!(
        ctrl.advance_phantom_ramp_complete(1, 110),
        Ok(PhantomPowerState::On)
    );
    assert_eq!(ctrl.rail(1).map(|r| r.active_draw_ma_tenth), Ok(45));

    assert!(ctrl.set_phantom_safe_lock(1, true, 111).is_ok());
    assert!(matches!(
        ctrl.request_phantom_power(1, false, 112),
        Err(RecallSpecError::PhantomInterlockBlocked { .. })
    ));
    assert!(ctrl.set_phantom_safe_lock(1, false, 113).is_ok());
    assert_eq!(
        ctrl.request_phantom_power(1, false, 114),
        Ok(PhantomPowerState::RampingDown)
    );
    assert_eq!(
        ctrl.advance_phantom_ramp_complete(1, 115),
        Ok(PhantomPowerState::Off)
    );
    assert_eq!(ctrl.rail(1).map(|r| r.active_draw_ma_tenth), Ok(0));
}

#[test]
fn test_update_mic_class_triggers_emergency_shutdown() {
    let mut ctrl = setup_controller();
    register_studio(
        &mut ctrl,
        1,
        "人声",
        MicrophoneClass::CondenserLargeDiaphragm,
    );
    assert_eq!(
        ctrl.request_phantom_power(1, true, 200),
        Ok(PhantomPowerState::RampingUp)
    );
    assert_eq!(
        ctrl.advance_phantom_ramp_complete(1, 201),
        Ok(PhantomPowerState::On)
    );

    let shutdown = ctrl.update_microphone_class(1, MicrophoneClass::RibbonPassive, 202);
    assert_eq!(shutdown, Ok(true));
    assert_eq!(
        ctrl.channel(1).map(|c| c.phantom),
        Ok(PhantomPowerState::InterlockLocked)
    );
    assert_eq!(ctrl.channel(1).map(|c| c.muted), Ok(true));
    assert_eq!(ctrl.rail(1).map(|r| r.active_draw_ma_tenth), Ok(0));

    assert!(ctrl.clear_channel_fault(1, 203).is_ok());
    assert_eq!(
        ctrl.channel(1).map(|c| c.phantom),
        Ok(PhantomPowerState::Off)
    );
}

#[test]
fn test_rail_health_brownout_and_budget() {
    let mut rail =
        PhantomRailBudget::iec_61938_default(1, 90, 2).unwrap_or_else(|_| PhantomRailBudget {
            bank_id: 1,
            nominal_voltage_mv: IEC_61938_NOMINAL_MV,
            measured_voltage_mv: IEC_61938_NOMINAL_MV,
            min_operating_voltage_mv: IEC_61938_MIN_MV,
            max_operating_voltage_mv: IEC_61938_MAX_MV,
            max_total_current_ma_tenth: 90,
            max_active_channels: 2,
            active_draw_ma_tenth: 0,
            active_channels: BTreeSet::new(),
            overcurrent_tripped: false,
        });
    assert_eq!(rail.health_status(), PowerRailHealth::Nominal);
    assert!(rail.allocate(1, 45).is_ok());
    assert!(rail.allocate(2, 45).is_ok());
    assert!(matches!(
        rail.allocate(3, 10),
        Err(RecallSpecError::PhantomRailChannelLimitReached { .. })
    ));
    rail.release(2, 45);
    assert!(matches!(
        rail.allocate(3, 50),
        Err(RecallSpecError::PhantomRailBudgetExceeded { .. })
    ));
    assert!(rail.set_voltage_window(50_000, 40_000).is_err());
    assert!(rail.set_voltage_window(44_000, 52_000).is_ok());
    rail.measured_voltage_mv = 44_500;
    assert_eq!(rail.health_status(), PowerRailHealth::WarningLow);
    rail.measured_voltage_mv = 51_500;
    assert_eq!(rail.health_status(), PowerRailHealth::WarningHigh);

    let mut ctrl = setup_controller();
    register_studio(
        &mut ctrl,
        1,
        "通道1",
        MicrophoneClass::CondenserSmallDiaphragm,
    );
    assert_eq!(
        ctrl.request_phantom_power(1, true, 300),
        Ok(PhantomPowerState::RampingUp)
    );
    assert_eq!(
        ctrl.advance_phantom_ramp_complete(1, 301),
        Ok(PhantomPowerState::On)
    );
    assert_eq!(
        ctrl.update_rail_voltage(1, 41_000, 302),
        Ok(PowerRailHealth::BrownoutTrip)
    );
    assert_eq!(
        ctrl.channel(1).map(|c| c.phantom),
        Ok(PhantomPowerState::FaultLatched)
    );
    assert!(matches!(
        ctrl.clear_channel_fault(1, 303),
        Err(RecallSpecError::PhantomRailVoltageFault { .. })
    ));
    assert_eq!(
        ctrl.update_rail_voltage(1, 48_000, 304),
        Ok(PowerRailHealth::Nominal)
    );
    assert!(ctrl.clear_channel_fault(1, 305).is_ok());
    assert_eq!(
        ctrl.channel(1).map(|c| c.phantom),
        Ok(PhantomPowerState::Off)
    );
}

#[test]
fn test_gain_pad_compensation_overload_and_ramp() {
    let caps = PreampCapabilities::standard_studio_dca();
    let plan = compute_gain_pad_compensation(
        300,
        PadAttenuationDb::Off,
        300,
        PadAttenuationDb::Minus20Db,
        &caps,
    );
    assert_eq!(plan.pad_transition_db_tenth, -200);
    assert_eq!(plan.target_gain_db_tenth, 500);
    assert!(plan.unity_preserved);

    let overload = assess_pad_overload(120, PadAttenuationDb::Off, &caps, 30);
    assert!(overload.overload_risk);
    assert_eq!(overload.recommended_pad, PadAttenuationDb::Minus10Db);

    let safe = assess_pad_overload(20, PadAttenuationDb::Off, &caps, 30);
    assert!(!safe.overload_risk);
    assert_eq!(safe.recommended_pad, PadAttenuationDb::Off);

    assert!(matches!(
        build_gain_ramp_schedule(1, 0, 200, 0, &caps),
        Err(RecallSpecError::InvalidRampDuration(0))
    ));
    let ramp = build_gain_ramp_schedule(1, 0, 200, 120, &caps);
    assert!(ramp.is_ok());
    if let Ok(r) = ramp {
        assert_eq!(r.duration_ms, 120);
        assert_eq!(r.points.first().map(|p| p.gain_db_tenth), Some(0));
        assert_eq!(r.points.last().map(|p| p.gain_db_tenth), Some(200));
    }
}

#[test]
fn test_link_groups_gain_sync_and_pad_mute_policy() {
    let mut ctrl = setup_controller();
    register_studio(
        &mut ctrl,
        1,
        "Overhead L",
        MicrophoneClass::CondenserSmallDiaphragm,
    );
    register_studio(
        &mut ctrl,
        2,
        "Overhead R",
        MicrophoneClass::CondenserSmallDiaphragm,
    );

    let solo = BTreeSet::from([1]);
    assert!(matches!(
        ctrl.set_link_group(10, solo, ChannelLinkMode::StereoPaired, 400),
        Err(RecallSpecError::LinkGroupTooSmall(10))
    ));
    let pair = BTreeSet::from([1, 2]);
    assert!(
        ctrl.set_link_group(10, pair, ChannelLinkMode::StereoPaired, 401)
            .is_ok()
    );
    assert!(ctrl.set_gain(1, 350, true, 402).is_ok());
    assert_eq!(ctrl.channel(1).map(|c| c.gain_db_tenth), Ok(350));
    assert_eq!(ctrl.channel(2).map(|c| c.gain_db_tenth), Ok(350));

    let mut policy = ctrl.policy().clone();
    policy.require_mute_on_pad_toggle = true;
    ctrl.set_policy(policy, 403);
    assert!(ctrl.set_mute(1, false, 404).is_ok());
    assert!(matches!(
        ctrl.set_pad(1, PadAttenuationDb::Minus20Db, Some(true), 405),
        Err(RecallSpecError::MuteRequiredBeforeSwitch(1))
    ));
    assert!(ctrl.set_mute(1, true, 406).is_ok());
    let plan = ctrl.set_pad(1, PadAttenuationDb::Minus20Db, Some(true), 407);
    assert!(plan.is_ok());
    assert_eq!(
        ctrl.channel(1).map(|c| c.effective_gain_db_tenth()),
        Ok(350)
    );

    assert!(ctrl.dissolve_link_group(10, 408).is_ok());
    assert_eq!(ctrl.channel(1).map(|c| c.link_group_id), Ok(None));
    assert!(matches!(
        ctrl.dissolve_link_group(10, 409),
        Err(RecallSpecError::LinkGroupNotFound(10))
    ));
}

#[test]
fn test_scene_capture_diff_apply_dry_run_and_undo() {
    let mut ctrl = setup_controller();
    register_studio(
        &mut ctrl,
        1,
        "主唱",
        MicrophoneClass::CondenserLargeDiaphragm,
    );
    register_studio(&mut ctrl, 2, "底鼓", MicrophoneClass::Dynamic);

    assert!(ctrl.set_gain(1, 240, false, 500).is_ok());
    assert!(ctrl.set_gain(2, 180, false, 501).is_ok());
    let scene = ctrl.capture_scene(
        101,
        "彩排基准".to_string(),
        1,
        "初始彩排快照".to_string(),
        "录音师".to_string(),
        502,
        BTreeSet::from(["rehearsal".to_string()]),
    );
    assert!(scene.is_ok());
    assert!(ctrl.scene(101).and_then(|s| s.verify_checksum()).is_ok());

    assert!(ctrl.set_gain(1, 400, false, 503).is_ok());
    assert!(ctrl.set_recall_safe(2, true, 504).is_ok());
    let diffs = ctrl.diff_scene(101);
    assert!(diffs.is_ok());
    if let Ok(map) = diffs {
        assert!(map.get(&1).map(|d| d.has_changes).unwrap_or(false));
        assert!(!map.get(&2).map(|d| d.has_changes).unwrap_or(true));
    }

    let dry = ctrl.apply_scene(
        101,
        RecallMode::CrossfadeRamp,
        SceneScopeFilter::AllChannels,
        true,
        505,
    );
    assert!(dry.is_ok());
    assert_eq!(ctrl.channel(1).map(|c| c.gain_db_tenth), Ok(400));

    let report = ctrl.apply_scene(
        101,
        RecallMode::CrossfadeRamp,
        SceneScopeFilter::AllChannels,
        false,
        506,
    );
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.applied_count, 1);
        assert_eq!(r.skipped_safe_count, 1);
        assert_eq!(ctrl.channel(1).map(|c| c.gain_db_tenth), Ok(240));
        assert!(
            r.channel_reports
                .get(&1)
                .and_then(|cr| cr.gain_ramp.as_ref())
                .is_some()
        );
    }

    assert_eq!(ctrl.undo_last_recall(507), Ok(101));
    assert_eq!(ctrl.channel(1).map(|c| c.gain_db_tenth), Ok(400));
    assert!(matches!(
        ctrl.undo_last_recall(508),
        Err(RecallSpecError::EmptyUndoStack)
    ));
}

#[test]
fn test_scene_checksum_tamper_detection_and_wait_for_mute() {
    let mut ctrl = setup_controller();
    register_studio(&mut ctrl, 1, "小军鼓", MicrophoneClass::Dynamic);
    let scene = ctrl.capture_scene(
        202,
        "演出预设".to_string(),
        2,
        "主演出场景".to_string(),
        "调音师".to_string(),
        600,
        BTreeSet::new(),
    );
    assert!(scene.is_ok());
    if let Ok(mut tampered) = scene {
        tampered.name = "被篡改场景".to_string();
        assert!(matches!(
            tampered.verify_checksum(),
            Err(RecallSpecError::SceneChecksumMismatch { .. })
        ));
    }

    assert!(ctrl.set_mute(1, false, 601).is_ok());
    let deferred = ctrl.apply_scene(
        202,
        RecallMode::WaitForMute,
        SceneScopeFilter::AllChannels,
        false,
        602,
    );
    assert!(deferred.is_ok());
    if let Ok(r) = deferred {
        assert_eq!(r.deferred_count, 1);
        assert_eq!(r.applied_count, 0);
    }
}

#[test]
fn test_stagebox_protocol_commands_and_diagnostics() {
    let mut ctrl = setup_controller();
    register_studio(&mut ctrl, 1, "贝斯 DI", MicrophoneClass::DirectBoxActive);
    assert!(ctrl.set_gain(1, 300, false, 700).is_ok());
    assert_eq!(
        ctrl.request_phantom_power(1, true, 701),
        Ok(PhantomPowerState::RampingUp)
    );
    assert_eq!(
        ctrl.advance_phantom_ramp_complete(1, 702),
        Ok(PhantomPowerState::On)
    );

    let cmds = ctrl.export_stagebox_commands(1);
    assert!(cmds.is_ok());
    if let Ok(list) = cmds {
        assert_eq!(list.len(), 8);
        assert!(list.iter().all(StageBoxProtocolCommand::verify_checksum));
        if let Some(first) = list.first() {
            let mut corrupted = first.clone();
            corrupted.channel_id = 999;
            assert!(!corrupted.verify_checksum());
        }
    }

    let summary = ctrl.diagnostic_summary();
    assert_eq!(summary.total_channels, 1);
    assert_eq!(summary.phantom_energized_count, 1);
    assert_eq!(summary.total_phantom_draw_ma_tenth, 38);
    assert_eq!(summary.fault_latched_count, 0);
    assert_eq!(
        summary.rail_health_map.get(&1),
        Some(&PowerRailHealth::Nominal)
    );
    assert!(ctrl.verify_invariants().is_ok());
    assert!(!ctrl.audit_log().is_empty());
}
