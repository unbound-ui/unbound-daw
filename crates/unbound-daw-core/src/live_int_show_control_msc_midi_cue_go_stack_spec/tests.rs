use super::{
    ConsoleRole, CueDefinition, CueStackState, MscCommand, MscCommandFormat, MscCueAddress,
    MscDeviceId, MscFrame, MscShowController, MscSpecError, RedundancyDecision,
    RedundancyLockoutConfig, RedundancyState, SmpteFrameRate, SmpteTimecode, SubsystemKind,
    SubsystemZone, TriggerIngressEvent, ZoneEndpointConfig, ZoneRouteState,
};
use std::collections::BTreeSet;

fn build_standard_controller() -> Result<MscShowController, MscSpecError> {
    let config = RedundancyLockoutConfig {
        double_go_lockout_ms: 800,
        mirror_dedup_window_ms: 250,
        heartbeat_timeout_ms: 1500,
        strict_standby_isolation: true,
    };
    let mut ctrl = MscShowController::new(
        config,
        String::from("FOH-MAIN-01"),
        String::from("FOH-BACKUP-02"),
    )?;

    let mut lighting_groups = BTreeSet::new();
    lighting_groups.insert(1);
    ctrl.router_mut().register_zone(ZoneEndpointConfig {
        zone: SubsystemZone::MainStageLighting,
        device_id: MscDeviceId::Individual(0x01),
        group_ids: lighting_groups.clone(),
        accepted_formats: BTreeSet::new(),
        state: ZoneRouteState::Online,
        preserve_on_estop: false,
    })?;

    ctrl.router_mut().register_zone(ZoneEndpointConfig {
        zone: SubsystemZone::HouseLighting,
        device_id: MscDeviceId::Individual(0x02),
        group_ids: lighting_groups,
        accepted_formats: BTreeSet::new(),
        state: ZoneRouteState::Online,
        preserve_on_estop: true,
    })?;

    let mut sound_groups = BTreeSet::new();
    sound_groups.insert(2);
    ctrl.router_mut().register_zone(ZoneEndpointConfig {
        zone: SubsystemZone::FrontOfHouseSound,
        device_id: MscDeviceId::Individual(0x10),
        group_ids: sound_groups.clone(),
        accepted_formats: BTreeSet::new(),
        state: ZoneRouteState::Online,
        preserve_on_estop: false,
    })?;

    ctrl.router_mut().register_zone(ZoneEndpointConfig {
        zone: SubsystemZone::StageMonitorSound,
        device_id: MscDeviceId::Individual(0x11),
        group_ids: sound_groups,
        accepted_formats: BTreeSet::new(),
        state: ZoneRouteState::Online,
        preserve_on_estop: false,
    })?;

    ctrl.router_mut().register_zone(ZoneEndpointConfig {
        zone: SubsystemZone::StagePyro,
        device_id: MscDeviceId::Individual(0x60),
        group_ids: BTreeSet::new(),
        accepted_formats: BTreeSet::new(),
        state: ZoneRouteState::Online,
        preserve_on_estop: false,
    })?;

    let mut opening_zones = BTreeSet::new();
    opening_zones.insert(SubsystemZone::MainStageLighting);
    opening_zones.insert(SubsystemZone::FrontOfHouseSound);
    ctrl.register_cue(CueDefinition {
        cue_number: String::from("1.0"),
        cue_list: String::from("1"),
        cue_path: None,
        title: String::from("开场序幕灯光与主扩音响"),
        target_zones: opening_zones,
        fade_duration_ms: 2500,
        requires_safety_arm: false,
        allow_double_go_override: false,
        auto_follow_cue: None,
    })?;

    let mut verse_zones = BTreeSet::new();
    verse_zones.insert(SubsystemZone::FrontOfHouseSound);
    verse_zones.insert(SubsystemZone::StageMonitorSound);
    ctrl.register_cue(CueDefinition {
        cue_number: String::from("2.5"),
        cue_list: String::from("1"),
        cue_path: None,
        title: String::from("主歌音响返听切换"),
        target_zones: verse_zones,
        fade_duration_ms: 1200,
        requires_safety_arm: false,
        allow_double_go_override: true,
        auto_follow_cue: None,
    })?;

    let mut pyro_zones = BTreeSet::new();
    pyro_zones.insert(SubsystemZone::StagePyro);
    pyro_zones.insert(SubsystemZone::MainStageLighting);
    ctrl.register_cue(CueDefinition {
        cue_number: String::from("3.0"),
        cue_list: String::from("1"),
        cue_path: None,
        title: String::from("副歌高潮烟火齐射"),
        target_zones: pyro_zones,
        fade_duration_ms: 300,
        requires_safety_arm: true,
        allow_double_go_override: false,
        auto_follow_cue: None,
    })?;

    ctrl.update_heartbeat(ConsoleRole::Primary, 1000, true);
    ctrl.update_heartbeat(ConsoleRole::Backup, 1000, true);
    Ok(ctrl)
}

#[test]
fn sysex_codec_roundtrip_go_and_timed_go() -> Result<(), String> {
    let addr = MscCueAddress::new(
        String::from("12.5"),
        Some(String::from("1")),
        Some(String::from("3")),
    )
    .map_err(|e| e.to_string())?;
    let go_frame = MscFrame {
        device_id: MscDeviceId::AllCall,
        command_format: MscCommandFormat::AllTypes,
        command: MscCommand::Go,
        timecode: None,
        cue_address: Some(addr.clone()),
        macro_number: None,
    };
    let encoded = go_frame.encode().map_err(|e| e.to_string())?;
    assert_eq!(encoded[0], 0xF0);
    assert_eq!(encoded[1], 0x7F);
    assert_eq!(encoded[2], 0x7F);
    assert_eq!(encoded[3], 0x02);
    assert_eq!(encoded[4], 0x7F);
    assert_eq!(encoded[5], 0x01);
    assert_eq!(encoded[encoded.len() - 1], 0xF7);

    let decoded = MscFrame::decode(&encoded).map_err(|e| e.to_string())?;
    assert_eq!(decoded, go_frame);

    let tc =
        SmpteTimecode::new(SmpteFrameRate::Fps25, 1, 23, 45, 12, 50).map_err(|e| e.to_string())?;
    let timed_frame = MscFrame {
        device_id: MscDeviceId::Group(2),
        command_format: MscCommandFormat::SoundStandard,
        command: MscCommand::TimedGo,
        timecode: Some(tc),
        cue_address: Some(addr),
        macro_number: None,
    };
    let timed_encoded = timed_frame.encode().map_err(|e| e.to_string())?;
    let timed_decoded = MscFrame::decode(&timed_encoded).map_err(|e| e.to_string())?;
    assert_eq!(timed_decoded, timed_frame);
    Ok(())
}

#[test]
fn sysex_decode_rejects_malformed_frames_with_zh_errors() {
    let short = [0xF0, 0x7F, 0x01, 0x02, 0x01, 0xF7];
    let err_short = MscFrame::decode(&short);
    assert!(matches!(err_short, Err(MscSpecError::FrameTooShort { .. })));
    if let Err(e) = err_short {
        assert!(e.to_string().contains("长度不足"));
    }

    let bad_msb = [0xF0, 0x7F, 0x80, 0x02, 0x01, 0x01, 0xF7];
    let err_msb = MscFrame::decode(&bad_msb);
    assert!(matches!(
        err_msb,
        Err(MscSpecError::InvalidDataByteMsb {
            offset: 2,
            byte: 0x80
        })
    ));

    let bad_hdr = [0xF0, 0x7E, 0x01, 0x02, 0x01, 0x01, 0xF7];
    let err_hdr = MscFrame::decode(&bad_hdr);
    assert!(matches!(
        err_hdr,
        Err(MscSpecError::InvalidUniversalHeader { .. })
    ));

    let bad_cue = [0xF0, 0x7F, 0x7F, 0x02, 0x01, 0x01, b'A', b'1', 0xF7];
    let err_cue = MscFrame::decode(&bad_cue);
    assert!(matches!(
        err_cue,
        Err(MscSpecError::InvalidCueAddress { .. })
    ));
}

#[test]
fn state_machine_load_go_stop_resume_reset_lifecycle() -> Result<(), String> {
    let mut ctrl = build_standard_controller().map_err(|e| e.to_string())?;
    assert_eq!(ctrl.state(), CueStackState::Idle);

    let load_frame = MscFrame {
        device_id: MscDeviceId::AllCall,
        command_format: MscCommandFormat::AllTypes,
        command: MscCommand::Load,
        timecode: None,
        cue_address: Some(
            MscCueAddress::new(String::from("1.0"), Some(String::from("1")), None)
                .map_err(|e| e.to_string())?,
        ),
        macro_number: None,
    };
    let out_load = ctrl
        .process_ingress(TriggerIngressEvent {
            console_id: String::from("FOH-MAIN-01"),
            role: ConsoleRole::Primary,
            timestamp_ms: 1100,
            sequence_id: 1,
            operator_override_double_go: false,
            frame: load_frame,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(out_load.current_state, CueStackState::Loaded);
    assert_eq!(out_load.standby_cue_key.as_deref(), Some("1:1.0"));

    let go_frame = MscFrame {
        device_id: MscDeviceId::AllCall,
        command_format: MscCommandFormat::AllTypes,
        command: MscCommand::Go,
        timecode: None,
        cue_address: None,
        macro_number: None,
    };
    let out_go = ctrl
        .process_ingress(TriggerIngressEvent {
            console_id: String::from("FOH-MAIN-01"),
            role: ConsoleRole::Primary,
            timestamp_ms: 1200,
            sequence_id: 2,
            operator_override_double_go: false,
            frame: go_frame,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(out_go.current_state, CueStackState::Running);
    assert_eq!(out_go.active_cue_key.as_deref(), Some("1:1.0"));
    assert_eq!(out_go.standby_cue_key.as_deref(), Some("1:2.5"));
    assert!(
        out_go
            .routed_zones
            .contains(&SubsystemZone::MainStageLighting)
    );
    assert!(
        out_go
            .routed_zones
            .contains(&SubsystemZone::FrontOfHouseSound)
    );

    let stop_frame = MscFrame {
        device_id: MscDeviceId::AllCall,
        command_format: MscCommandFormat::AllTypes,
        command: MscCommand::Stop,
        timecode: None,
        cue_address: None,
        macro_number: None,
    };
    let out_stop = ctrl
        .process_ingress(TriggerIngressEvent {
            console_id: String::from("FOH-MAIN-01"),
            role: ConsoleRole::Primary,
            timestamp_ms: 1400,
            sequence_id: 3,
            operator_override_double_go: false,
            frame: stop_frame,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(out_stop.current_state, CueStackState::Paused);

    let resume_frame = MscFrame {
        device_id: MscDeviceId::AllCall,
        command_format: MscCommandFormat::AllTypes,
        command: MscCommand::Resume,
        timecode: None,
        cue_address: None,
        macro_number: None,
    };
    let out_resume = ctrl
        .process_ingress(TriggerIngressEvent {
            console_id: String::from("FOH-MAIN-01"),
            role: ConsoleRole::Primary,
            timestamp_ms: 1500,
            sequence_id: 4,
            operator_override_double_go: false,
            frame: resume_frame,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(out_resume.current_state, CueStackState::Running);

    let reset_frame = MscFrame {
        device_id: MscDeviceId::AllCall,
        command_format: MscCommandFormat::AllTypes,
        command: MscCommand::Reset,
        timecode: None,
        cue_address: None,
        macro_number: None,
    };
    let out_reset = ctrl
        .process_ingress(TriggerIngressEvent {
            console_id: String::from("FOH-MAIN-01"),
            role: ConsoleRole::Primary,
            timestamp_ms: 1600,
            sequence_id: 5,
            operator_override_double_go: false,
            frame: reset_frame,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(out_reset.current_state, CueStackState::Idle);
    assert_eq!(out_reset.active_cue_key, None);
    assert_eq!(out_reset.standby_cue_key.as_deref(), Some("1:1.0"));
    Ok(())
}

#[test]
fn double_go_lockout_and_dual_console_mirror_dedup() -> Result<(), String> {
    let mut ctrl = build_standard_controller().map_err(|e| e.to_string())?;
    let go_cue_1 = MscFrame {
        device_id: MscDeviceId::AllCall,
        command_format: MscCommandFormat::AllTypes,
        command: MscCommand::Go,
        timecode: None,
        cue_address: Some(
            MscCueAddress::new(String::from("1.0"), Some(String::from("1")), None)
                .map_err(|e| e.to_string())?,
        ),
        macro_number: None,
    };

    let first = ctrl
        .process_ingress(TriggerIngressEvent {
            console_id: String::from("FOH-MAIN-01"),
            role: ConsoleRole::Primary,
            timestamp_ms: 1100,
            sequence_id: 10,
            operator_override_double_go: false,
            frame: go_cue_1.clone(),
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(first.active_cue_key.as_deref(), Some("1:1.0"));

    let mirror = ctrl
        .process_ingress(TriggerIngressEvent {
            console_id: String::from("FOH-BACKUP-02"),
            role: ConsoleRole::Backup,
            timestamp_ms: 1180,
            sequence_id: 10,
            operator_override_double_go: false,
            frame: go_cue_1,
        })
        .map_err(|e| e.to_string())?;
    assert!(matches!(
        mirror.decision,
        RedundancyDecision::SuppressDuplicateMirror { delta_ms: 80, .. }
    ));
    assert!(mirror.emitted_frames.is_empty());
    assert_eq!(ctrl.active_cue_key(), Some("1:1.0"));

    let rapid_second_go = MscFrame {
        device_id: MscDeviceId::AllCall,
        command_format: MscCommandFormat::AllTypes,
        command: MscCommand::Go,
        timecode: None,
        cue_address: None,
        macro_number: None,
    };
    let blocked = ctrl.process_ingress(TriggerIngressEvent {
        console_id: String::from("FOH-MAIN-01"),
        role: ConsoleRole::Primary,
        timestamp_ms: 1350,
        sequence_id: 11,
        operator_override_double_go: false,
        frame: rapid_second_go.clone(),
    });
    assert!(matches!(
        blocked,
        Err(MscSpecError::DoubleGoLockoutBlocked {
            elapsed_ms: 250,
            lockout_window_ms: 800
        })
    ));

    let override_ok = ctrl
        .process_ingress(TriggerIngressEvent {
            console_id: String::from("FOH-MAIN-01"),
            role: ConsoleRole::Primary,
            timestamp_ms: 1400,
            sequence_id: 12,
            operator_override_double_go: true,
            frame: rapid_second_go,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(override_ok.active_cue_key.as_deref(), Some("1:2.5"));
    Ok(())
}

#[test]
fn standby_split_brain_blocked_until_primary_failover() -> Result<(), String> {
    let mut ctrl = build_standard_controller().map_err(|e| e.to_string())?;
    let go_frame = MscFrame {
        device_id: MscDeviceId::AllCall,
        command_format: MscCommandFormat::SoundStandard,
        command: MscCommand::Go,
        timecode: None,
        cue_address: Some(
            MscCueAddress::new(String::from("2.5"), Some(String::from("1")), None)
                .map_err(|e| e.to_string())?,
        ),
        macro_number: None,
    };

    let split_brain = ctrl.process_ingress(TriggerIngressEvent {
        console_id: String::from("FOH-BACKUP-02"),
        role: ConsoleRole::Backup,
        timestamp_ms: 1200,
        sequence_id: 1,
        operator_override_double_go: false,
        frame: go_frame.clone(),
    });
    assert!(matches!(
        split_brain,
        Err(MscSpecError::StandbySplitBrainBlocked { .. })
    ));

    ctrl.update_heartbeat(ConsoleRole::Backup, 3000, true);
    assert_eq!(ctrl.redundancy_state(3000), RedundancyState::BackupFailover);

    let takeover = ctrl
        .process_ingress(TriggerIngressEvent {
            console_id: String::from("FOH-BACKUP-02"),
            role: ConsoleRole::Backup,
            timestamp_ms: 3000,
            sequence_id: 2,
            operator_override_double_go: false,
            frame: go_frame,
        })
        .map_err(|e| e.to_string())?;
    assert!(matches!(
        takeover.decision,
        RedundancyDecision::Accept {
            effective_role: ConsoleRole::Backup,
            failover_triggered: true
        }
    ));
    assert_eq!(takeover.active_cue_key.as_deref(), Some("1:2.5"));
    assert!(
        takeover
            .routed_zones
            .contains(&SubsystemZone::FrontOfHouseSound)
    );
    assert!(
        takeover
            .routed_zones
            .contains(&SubsystemZone::StageMonitorSound)
    );
    assert!(
        !takeover
            .routed_zones
            .contains(&SubsystemZone::MainStageLighting)
    );
    Ok(())
}

#[test]
fn timed_go_smpte_chase_and_hazardous_safety_interlock() -> Result<(), String> {
    let mut ctrl = build_standard_controller().map_err(|e| e.to_string())?;
    let target_tc = SmpteTimecode::new(SmpteFrameRate::Fps30NonDrop, 0, 1, 30, 0, 0)
        .map_err(|e| e.to_string())?;
    let pyro_timed = MscFrame {
        device_id: MscDeviceId::AllCall,
        command_format: MscCommandFormat::AllTypes,
        command: MscCommand::TimedGo,
        timecode: Some(target_tc),
        cue_address: Some(
            MscCueAddress::new(String::from("3.0"), Some(String::from("1")), None)
                .map_err(|e| e.to_string())?,
        ),
        macro_number: None,
    };

    let unarmed_err = ctrl.process_ingress(TriggerIngressEvent {
        console_id: String::from("FOH-MAIN-01"),
        role: ConsoleRole::Primary,
        timestamp_ms: 1100,
        sequence_id: 1,
        operator_override_double_go: false,
        frame: pyro_timed.clone(),
    });
    assert!(matches!(
        unarmed_err,
        Err(MscSpecError::SafetyArmingRequired { .. })
    ));

    let mut armed_kinds = BTreeSet::new();
    armed_kinds.insert(SubsystemKind::Pyro);
    ctrl.set_safety_arm(true, true, armed_kinds);

    let scheduled = ctrl
        .process_ingress(TriggerIngressEvent {
            console_id: String::from("FOH-MAIN-01"),
            role: ConsoleRole::Primary,
            timestamp_ms: 1200,
            sequence_id: 2,
            operator_override_double_go: false,
            frame: pyro_timed,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(scheduled.current_state, CueStackState::TimedPending);
    assert!(ctrl.pending_timed_cue().is_some());

    let before_tc = SmpteTimecode::new(SmpteFrameRate::Fps30NonDrop, 0, 1, 29, 29, 0)
        .map_err(|e| e.to_string())?;
    let not_yet = ctrl
        .tick_timecode(before_tc, 1300)
        .map_err(|e| e.to_string())?;
    assert!(not_yet.is_none());

    let fired = ctrl
        .tick_timecode(target_tc, 1400)
        .map_err(|e| e.to_string())?;
    assert!(fired.is_some());
    if let Some(outcome) = fired {
        assert_eq!(outcome.current_state, CueStackState::Running);
        assert_eq!(outcome.active_cue_key.as_deref(), Some("1:3.0"));
        assert!(outcome.routed_zones.contains(&SubsystemZone::StagePyro));
        assert!(
            outcome
                .routed_zones
                .contains(&SubsystemZone::MainStageLighting)
        );
    }

    let estop_out = ctrl.engage_estop(1500, String::from("舞台前沿安全光幕被遮断"));
    assert_eq!(estop_out.current_state, CueStackState::EmergencyHalted);
    assert!(
        estop_out
            .routed_zones
            .contains(&SubsystemZone::HouseLighting)
    );
    assert_eq!(
        ctrl.router().endpoint_state(&SubsystemZone::StagePyro),
        Some(ZoneRouteState::SafetyLocked)
    );
    assert!(ctrl.safety_interlock().estop_latched);

    let reset_no_key = ctrl.clear_estop(1600, false);
    assert!(matches!(
        reset_no_key,
        Err(MscSpecError::EmergencyInterlockActive { .. })
    ));

    ctrl.clear_estop(1700, true).map_err(|e| e.to_string())?;
    assert_eq!(ctrl.state(), CueStackState::Idle);
    assert!(!ctrl.safety_interlock().estop_latched);
    Ok(())
}

#[test]
fn subsystem_zone_isolation_and_raw_sysex_ingress() -> Result<(), String> {
    let mut ctrl = build_standard_controller().map_err(|e| e.to_string())?;
    ctrl.router_mut()
        .set_zone_state(&SubsystemZone::MainStageLighting, ZoneRouteState::Isolated)
        .map_err(|e| e.to_string())?;

    let raw_go = MscFrame {
        device_id: MscDeviceId::AllCall,
        command_format: MscCommandFormat::AllTypes,
        command: MscCommand::Go,
        timecode: None,
        cue_address: Some(
            MscCueAddress::new(String::from("1.0"), Some(String::from("1")), None)
                .map_err(|e| e.to_string())?,
        ),
        macro_number: None,
    }
    .encode()
    .map_err(|e| e.to_string())?;

    let out = ctrl
        .process_raw_sysex(
            String::from("FOH-MAIN-01"),
            ConsoleRole::Primary,
            1150,
            99,
            false,
            &raw_go,
        )
        .map_err(|e| e.to_string())?;
    assert!(!out.routed_zones.contains(&SubsystemZone::MainStageLighting));
    assert!(
        out.suppressed_zones
            .contains_key(&SubsystemZone::MainStageLighting)
    );
    assert!(out.routed_zones.contains(&SubsystemZone::FrontOfHouseSound));
    assert!(!ctrl.audit_log().is_empty());
    Ok(())
}
