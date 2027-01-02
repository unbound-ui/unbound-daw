use super::{
    AuxDataChannelSpec, ChannelDirection, ChannelMapping, ClockRole, ClockSyncState, EthernetSpeed,
    FailoverReason, LinkHealth, LinkMode, PortDiagnostics, PortId, RedundancyMode,
    SampleRateProfile, SpecError, SuperMacLinkSpec, classify_port_health,
    is_valid_clock_transition, validate_aux_data, validate_cable_length, validate_channel_capacity,
    validate_port_speed,
};

fn build_supermac_48ch() -> SuperMacLinkSpec {
    let aux = AuxDataChannelSpec {
        enabled: true,
        baud_rate_bps: 1_000_000,
        vlan_tag: Some(10),
    };
    let ports = vec![
        PortDiagnostics::healthy_default(PortId::PrimaryA, LinkMode::SuperMac, 30),
        PortDiagnostics::healthy_default(PortId::RedundantB, LinkMode::SuperMac, 35),
    ];
    match SuperMacLinkSpec::new(
        "FOH-StageBox-A",
        LinkMode::SuperMac,
        RedundancyMode::MirroredFailover,
        SampleRateProfile::Rate48k,
        48,
        48,
        3,
        ClockRole::Master,
        aux,
        ports,
    ) {
        Ok(spec) => spec,
        Err(err) => {
            assert!(
                err.to_string().is_empty(),
                "创建标准 48 通道链路失败：{}",
                err
            );
            loop {}
        }
    }
}

#[test]
fn test_supermac_48ch_48k_valid() {
    let spec = build_supermac_48ch();
    assert_eq!(spec.tx_channels, 48);
    assert_eq!(spec.rx_channels, 48);
    assert_eq!(spec.active_port, PortId::PrimaryA);
    assert_eq!(spec.clock.state, ClockSyncState::Unlocked);
}

#[test]
fn test_supermac_96k_channel_capacity_limit() {
    assert!(
        validate_channel_capacity(LinkMode::SuperMac, SampleRateProfile::Rate96k, 24, 24).is_ok()
    );
    let res = validate_channel_capacity(LinkMode::SuperMac, SampleRateProfile::Rate96k, 25, 24);
    assert!(matches!(res, Err(SpecError::InvalidChannelCount(_))));
    let res_zero = validate_channel_capacity(LinkMode::SuperMac, SampleRateProfile::Rate48k, 0, 0);
    assert!(matches!(res_zero, Err(SpecError::InvalidChannelCount(_))));
}

#[test]
fn test_hypermac_requires_gigabit_speed() {
    assert!(validate_port_speed(LinkMode::HyperMac, EthernetSpeed::Link1Gbps).is_ok());
    let res = validate_port_speed(LinkMode::HyperMac, EthernetSpeed::Link100Mbps);
    assert!(matches!(res, Err(SpecError::InvalidPortSpeed(_))));
    assert!(
        validate_channel_capacity(LinkMode::HyperMac, SampleRateProfile::Rate48k, 192, 192).is_ok()
    );
}

#[test]
fn test_cable_length_validation() {
    assert!(validate_cable_length(1).is_ok());
    assert!(validate_cable_length(100).is_ok());
    assert!(matches!(
        validate_cable_length(0),
        Err(SpecError::InvalidCableLength(_))
    ));
    assert!(matches!(
        validate_cable_length(101),
        Err(SpecError::InvalidCableLength(_))
    ));
}

#[test]
fn test_aux_data_validation() {
    let valid = AuxDataChannelSpec {
        enabled: true,
        baud_rate_bps: 5_000_000,
        vlan_tag: Some(100),
    };
    assert!(validate_aux_data(&valid).is_ok());

    let bad_baud = AuxDataChannelSpec {
        enabled: true,
        baud_rate_bps: 5_000_001,
        vlan_tag: None,
    };
    assert!(matches!(
        validate_aux_data(&bad_baud),
        Err(SpecError::InvalidAuxDataSpec(_))
    ));

    let bad_vlan = AuxDataChannelSpec {
        enabled: false,
        baud_rate_bps: 0,
        vlan_tag: Some(4095),
    };
    assert!(matches!(
        validate_aux_data(&bad_vlan),
        Err(SpecError::InvalidAuxDataSpec(_))
    ));
}

#[test]
fn test_channel_assign_conflict_and_remove() {
    let mut spec = build_supermac_48ch();
    let ch1 = ChannelMapping {
        channel_index: 1,
        direction: ChannelDirection::Transmit,
        slot_label: "Main-L".to_string(),
        enabled: true,
    };
    assert!(spec.assign_channel(ch1.clone()).is_ok());
    assert!(matches!(
        spec.assign_channel(ch1),
        Err(SpecError::ChannelConflict(_))
    ));

    let oob = ChannelMapping {
        channel_index: 49,
        direction: ChannelDirection::Receive,
        slot_label: "Out".to_string(),
        enabled: true,
    };
    assert!(matches!(
        spec.assign_channel(oob),
        Err(SpecError::ChannelOutOfRange(_))
    ));

    let removed = spec.remove_channel(ChannelDirection::Transmit, 1);
    assert!(removed.is_ok());
    let missing = spec.remove_channel(ChannelDirection::Transmit, 1);
    assert!(matches!(missing, Err(SpecError::ChannelNotFound(_))));
}

#[test]
fn test_classify_port_health_levels() {
    let mut diag = PortDiagnostics::healthy_default(PortId::PrimaryA, LinkMode::SuperMac, 20);
    assert_eq!(
        classify_port_health(LinkMode::SuperMac, &diag),
        (LinkHealth::Healthy, FailoverReason::None)
    );

    diag.crc_errors = 15;
    assert_eq!(
        classify_port_health(LinkMode::SuperMac, &diag),
        (LinkHealth::Degraded, FailoverReason::ExcessiveCrcErrors)
    );

    diag.crc_errors = 120;
    assert_eq!(
        classify_port_health(LinkMode::SuperMac, &diag),
        (LinkHealth::Failed, FailoverReason::ExcessiveCrcErrors)
    );

    diag.link_up = false;
    assert_eq!(
        classify_port_health(LinkMode::SuperMac, &diag),
        (LinkHealth::Down, FailoverReason::LinkLoss)
    );
}

#[test]
fn test_clock_state_transitions_and_eval() {
    assert!(is_valid_clock_transition(
        ClockSyncState::Unlocked,
        ClockSyncState::Acquiring
    ));
    assert!(!is_valid_clock_transition(
        ClockSyncState::Unlocked,
        ClockSyncState::Locked
    ));

    let mut spec = build_supermac_48ch();
    let locked = spec.evaluate_clock_sync(120, 0, Some(PortId::PrimaryA));
    assert_eq!(locked, Ok(ClockSyncState::Locked));

    let holdover = spec.evaluate_clock_sync(500, 1, Some(PortId::PrimaryA));
    assert_eq!(holdover, Ok(ClockSyncState::Holdover));

    let fault = spec.evaluate_clock_sync(1_200, 4, Some(PortId::PrimaryA));
    assert_eq!(fault, Ok(ClockSyncState::Fault));
}

#[test]
fn test_redundant_failover_success() {
    let mut spec = build_supermac_48ch();
    assert!(
        spec.evaluate_clock_sync(80, 0, Some(PortId::PrimaryA))
            .is_ok()
    );

    let mut broken = PortDiagnostics::healthy_default(PortId::PrimaryA, LinkMode::SuperMac, 30);
    broken.link_up = false;
    assert_eq!(spec.update_port_diagnostics(broken), Ok(LinkHealth::Down));

    let switched = spec.evaluate_failover(None);
    assert_eq!(switched, Ok(Some(PortId::RedundantB)));
    assert_eq!(spec.active_port, PortId::RedundantB);
    assert_eq!(spec.failover_history.len(), 1);
    assert_eq!(spec.failover_history[0].reason, FailoverReason::LinkLoss);
}

#[test]
fn test_redundant_failover_no_healthy_backup() {
    let mut spec = build_supermac_48ch();
    let mut broken_a = PortDiagnostics::healthy_default(PortId::PrimaryA, LinkMode::SuperMac, 30);
    broken_a.crc_errors = 150;
    assert_eq!(
        spec.update_port_diagnostics(broken_a),
        Ok(LinkHealth::Failed)
    );

    let mut broken_b = PortDiagnostics::healthy_default(PortId::RedundantB, LinkMode::SuperMac, 35);
    broken_b.frame_drops = 60;
    assert_eq!(
        spec.update_port_diagnostics(broken_b),
        Ok(LinkHealth::Failed)
    );

    let res = spec.evaluate_failover(None);
    assert!(matches!(res, Err(SpecError::NoHealthyBackup(_))));
}

#[test]
fn test_single_mode_rejects_failover() {
    let aux = AuxDataChannelSpec {
        enabled: false,
        baud_rate_bps: 0,
        vlan_tag: None,
    };
    let ports = vec![PortDiagnostics::healthy_default(
        PortId::PrimaryA,
        LinkMode::SuperMac,
        15,
    )];
    let mut spec = match SuperMacLinkSpec::new(
        "Single-Link",
        LinkMode::SuperMac,
        RedundancyMode::Single,
        SampleRateProfile::Rate48k,
        24,
        24,
        3,
        ClockRole::Slave,
        aux,
        ports,
    ) {
        Ok(s) => s,
        Err(err) => {
            assert!(err.to_string().is_empty(), "创建单链路失败：{}", err);
            return;
        }
    };

    let res = spec.evaluate_failover(Some(FailoverReason::ManualSwitchover));
    assert!(matches!(res, Err(SpecError::NoHealthyBackup(_))));
}

#[test]
fn test_latency_and_evaluation_report() {
    let mut spec = build_supermac_48ch();
    assert!(
        spec.evaluate_clock_sync(90, 0, Some(PortId::PrimaryA))
            .is_ok()
    );
    assert!(
        spec.assign_channel(ChannelMapping {
            channel_index: 1,
            direction: ChannelDirection::Transmit,
            slot_label: "Stage-1".to_string(),
            enabled: true,
        })
        .is_ok()
    );
    assert!(
        spec.assign_channel(ChannelMapping {
            channel_index: 1,
            direction: ChannelDirection::Receive,
            slot_label: "Monitor-1".to_string(),
            enabled: true,
        })
        .is_ok()
    );

    let report = match spec.evaluate_report() {
        Ok(r) => r,
        Err(err) => {
            assert!(err.to_string().is_empty(), "生成报告失败：{}", err);
            return;
        }
    };
    assert_eq!(report.overall_health, LinkHealth::Healthy);
    assert_eq!(report.clock_state, ClockSyncState::Locked);
    assert!(report.redundancy_available);
    assert_eq!(report.duplex_channels_total, 96);
    assert!(report.switchover_within_budget);
    assert!(report.effective_latency_us > 62.0 && report.effective_latency_us < 63.0);
    assert_eq!(report.active_directions.len(), 2);
    assert!(report.issues.is_empty());
}

#[test]
fn test_error_messages_are_chinese() {
    let err = SpecError::InvalidCableLength("120米".to_string());
    assert!(err.to_string().contains("网线长度超出物理上限"));
    let err2 = SpecError::NoHealthyBackup("无可用备份".to_string());
    assert!(err2.to_string().contains("无可用健康冗余备份端口"));
}

#[test]
fn test_empty_link_name_rejected() {
    let aux = AuxDataChannelSpec {
        enabled: false,
        baud_rate_bps: 0,
        vlan_tag: None,
    };
    let ports = vec![PortDiagnostics::healthy_default(
        PortId::PrimaryA,
        LinkMode::SuperMac,
        10,
    )];
    let res = SuperMacLinkSpec::new(
        "   ",
        LinkMode::SuperMac,
        RedundancyMode::Single,
        SampleRateProfile::Rate48k,
        16,
        16,
        3,
        ClockRole::Master,
        aux,
        ports,
    );
    assert!(matches!(res, Err(SpecError::EmptyLinkName(_))));
}

#[test]
fn test_missing_redundant_port_rejected() {
    let aux = AuxDataChannelSpec {
        enabled: false,
        baud_rate_bps: 0,
        vlan_tag: None,
    };
    let ports = vec![PortDiagnostics::healthy_default(
        PortId::PrimaryA,
        LinkMode::SuperMac,
        10,
    )];
    let res = SuperMacLinkSpec::new(
        "Missing-B",
        LinkMode::SuperMac,
        RedundancyMode::MirroredFailover,
        SampleRateProfile::Rate48k,
        48,
        48,
        3,
        ClockRole::Master,
        aux,
        ports,
    );
    assert!(matches!(res, Err(SpecError::PortNotFound(_))));
}
