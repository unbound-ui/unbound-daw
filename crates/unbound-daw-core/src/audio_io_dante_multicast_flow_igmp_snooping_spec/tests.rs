use std::collections::BTreeSet;

use super::{
    BitDepth, ChannelId, CutoverEvent, CutoverPolicy, CutoverStateMachine, DanteMulticastError,
    DeliveryMode, FlowId, FlowPacketConfig, IgmpAction, Igmpv2Config, Igmpv2SnoopingTable,
    MulticastIpAddr, PackingPolicy, PortId, SampleRateHz, TxChannelDemand, pack_multicast_flows,
};

fn subs(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|s| (*s).to_string()).collect()
}

#[test]
fn multicast_ip_validation_and_increment() {
    let ip = MulticastIpAddr::from_dante_octets([239, 69, 0, 1]);
    assert!(ip.is_ok());
    if let Ok(addr) = ip {
        assert_eq!(addr.to_string(), "239.69.0.1");
        let next = addr.next_dante();
        assert!(next.is_ok());
        if let Ok(next_addr) = next {
            assert_eq!(next_addr.octets(), [239, 69, 0, 2]);
        }
    }

    let invalid_net = MulticastIpAddr::from_dante_octets([239, 192, 0, 1]);
    assert_eq!(
        invalid_net,
        Err(DanteMulticastError::InvalidMulticastAddress([
            239, 192, 0, 1
        ]))
    );
    let zero_host = MulticastIpAddr::from_dante_octets([239, 69, 0, 0]);
    assert_eq!(
        zero_host,
        Err(DanteMulticastError::InvalidMulticastAddress([
            239, 69, 0, 0
        ]))
    );
    let last_addr = MulticastIpAddr::from_dante_octets([239, 69, 255, 255]);
    assert!(last_addr.is_ok());
    if let Ok(addr) = last_addr {
        assert_eq!(
            addr.next_dante(),
            Err(DanteMulticastError::MulticastAddressPoolExhausted)
        );
    }
}

#[test]
fn sample_rate_and_bit_depth_validation() {
    assert_eq!(SampleRateHz::from_u32(48_000), Ok(SampleRateHz::Hz48000));
    assert_eq!(SampleRateHz::from_u32(96_000), Ok(SampleRateHz::Hz96000));
    assert!(matches!(
        SampleRateHz::from_u32(32_000),
        Err(DanteMulticastError::InvalidSampleRate(32_000))
    ));
    assert_eq!(BitDepth::from_u8(24), Ok(BitDepth::Bits24));
    assert!(matches!(
        BitDepth::from_u8(20),
        Err(DanteMulticastError::InvalidBitDepth(20))
    ));
}

#[test]
fn flow_packet_bitrate_calculation() {
    let cfg = FlowPacketConfig::standard_48k_24bit();
    assert_eq!(cfg.packets_per_second(), 3_000);
    assert_eq!(cfg.payload_bytes_per_packet(8), Ok(384));
    assert_eq!(cfg.wire_bytes_per_packet(8), Ok(430));
    assert_eq!(cfg.flow_bitrate_bps(8), Ok(10_320_000));
    assert_eq!(cfg.unicast_fanout_bitrate_bps(8, 4), Ok(41_280_000));

    let bad_spp = FlowPacketConfig::new(SampleRateHz::Hz48000, BitDepth::Bits24, 2, 8, 46);
    assert_eq!(
        bad_spp,
        Err(DanteMulticastError::InvalidSamplesPerPacket(2))
    );

    let bad_ch = FlowPacketConfig::new(SampleRateHz::Hz48000, BitDepth::Bits24, 16, 9, 46);
    assert_eq!(
        bad_ch,
        Err(DanteMulticastError::InvalidMaxChannelsPerFlow(9))
    );
}

#[test]
fn pack_multicast_flows_splits_bins_and_saves_bandwidth() {
    let cfg = FlowPacketConfig::standard_48k_24bit();
    let start_ip = match MulticastIpAddr::from_dante_octets([239, 69, 1, 1]) {
        Ok(ip) => ip,
        Err(_) => return,
    };
    let policy = match PackingPolicy::new(cfg, 3, start_ip, 100) {
        Ok(p) => p,
        Err(_) => return,
    };

    let mut demands = Vec::new();
    for ch in 1..=10u16 {
        demands.push(TxChannelDemand {
            device_id: "stagebox-a".to_string(),
            channel_id: ChannelId(ch),
            label: format!("输入 {ch}"),
            group_key: "drum".to_string(),
            subscriber_ids: subs(&["foh", "mon", "broadcast"]),
        });
    }
    demands.push(TxChannelDemand {
        device_id: "stagebox-a".to_string(),
        channel_id: ChannelId(11),
        label: "对讲".to_string(),
        group_key: "talkback".to_string(),
        subscriber_ids: subs(&["foh", "mon"]),
    });

    let report = match pack_multicast_flows(&demands, &policy) {
        Ok(r) => r,
        Err(_) => return,
    };

    assert_eq!(report.unicast_channels.len(), 1);
    assert_eq!(report.multicast_flows.len(), 2);
    assert_eq!(report.multicast_flows[0].flow_id, FlowId(100));
    assert_eq!(report.multicast_flows[0].channels.len(), 8);
    assert_eq!(
        report.multicast_flows[0].multicast_ip.octets(),
        [239, 69, 1, 1]
    );
    assert_eq!(report.multicast_flows[1].flow_id, FlowId(101));
    assert_eq!(report.multicast_flows[1].channels.len(), 2);
    assert_eq!(
        report.multicast_flows[1].multicast_ip.octets(),
        [239, 69, 1, 2]
    );
    assert!(report.total_saved_bps > 0);
    assert!(report.total_effective_bps < report.total_baseline_unicast_bps);
    assert_eq!(report.average_flow_utilization_pct, 62);
}

#[test]
fn pack_multicast_flows_rejects_duplicate_and_empty_fields() {
    let cfg = FlowPacketConfig::standard_48k_24bit();
    let start_ip = match MulticastIpAddr::from_dante_octets([239, 69, 1, 1]) {
        Ok(ip) => ip,
        Err(_) => return,
    };
    let policy = match PackingPolicy::new(cfg, 2, start_ip, 1) {
        Ok(p) => p,
        Err(_) => return,
    };

    let dup_demands = vec![
        TxChannelDemand {
            device_id: "console-a".to_string(),
            channel_id: ChannelId(1),
            label: "左声道".to_string(),
            group_key: "main".to_string(),
            subscriber_ids: subs(&["rx1", "rx2"]),
        },
        TxChannelDemand {
            device_id: "console-a".to_string(),
            channel_id: ChannelId(1),
            label: "左声道重复".to_string(),
            group_key: "main".to_string(),
            subscriber_ids: subs(&["rx1", "rx2"]),
        },
    ];
    assert!(matches!(
        pack_multicast_flows(&dup_demands, &policy),
        Err(DanteMulticastError::DuplicateChannel { .. })
    ));

    let empty_dev = vec![TxChannelDemand {
        device_id: "   ".to_string(),
        channel_id: ChannelId(1),
        label: "主输出".to_string(),
        group_key: "main".to_string(),
        subscriber_ids: subs(&["rx1"]),
    }];
    assert_eq!(
        pack_multicast_flows(&empty_dev, &policy),
        Err(DanteMulticastError::EmptyDeviceId)
    );
}

#[test]
fn igmpv2_querier_election_and_failover() {
    let cfg = match Igmpv2Config::default_for_ip([192, 168, 10, 50]) {
        Ok(c) => c,
        Err(_) => return,
    };
    let other_present = cfg.other_querier_present_interval_ms();
    assert_eq!(other_present, Ok(255_000));
    assert_eq!(cfg.group_membership_interval_ms(), Ok(260_000));

    let mut table = match Igmpv2SnoopingTable::new(cfg, 0) {
        Ok(t) => t,
        Err(_) => return,
    };
    assert!(table.is_local_querier());

    let higher = table.receive_remote_query([192, 168, 10, 99], 1_000);
    assert_eq!(higher, Ok(None));
    assert!(table.is_local_querier());

    let lower = table.receive_remote_query([192, 168, 10, 10], 2_000);
    assert_eq!(
        lower,
        Ok(Some(IgmpAction::YieldQuerier {
            new_querier_ip: [192, 168, 10, 10]
        }))
    );
    assert!(!table.is_local_querier());
    assert_eq!(table.active_querier_ip(), [192, 168, 10, 10]);

    let before_timeout = table.tick(256_999);
    assert_eq!(before_timeout, Ok(vec![]));
    assert!(!table.is_local_querier());

    let after_timeout = table.tick(257_000);
    assert_eq!(after_timeout, Ok(vec![IgmpAction::AssumeLocalQuerier]));
    assert!(table.is_local_querier());
}

#[test]
fn igmpv2_membership_leave_and_prune() {
    let cfg = match Igmpv2Config::new([10, 0, 0, 20], 10_000, 2_000, 2, 1_000, false) {
        Ok(c) => c,
        Err(_) => return,
    };
    let group = match MulticastIpAddr::from_dante_octets([239, 69, 2, 10]) {
        Ok(g) => g,
        Err(_) => return,
    };
    let mut table = match Igmpv2SnoopingTable::new(cfg, 0) {
        Ok(t) => t,
        Err(_) => return,
    };
    assert!(table.register_router_port(PortId(24)).is_ok());
    assert_eq!(
        table.register_router_port(PortId(24)),
        Err(DanteMulticastError::DuplicateRouterPort(24))
    );

    assert!(table.handle_membership_report(group, PortId(1), 0).is_ok());
    assert!(table.handle_membership_report(group, PortId(2), 0).is_ok());
    let ports = table.forwarding_ports(group);
    assert!(ports.contains(&PortId(1)));
    assert!(ports.contains(&PortId(2)));
    assert!(ports.contains(&PortId(24)));

    let leave_actions = table.handle_leave_group(group, PortId(1), 1_000);
    assert_eq!(
        leave_actions,
        Ok(vec![IgmpAction::SendGroupSpecificQuery {
            group,
            port: PortId(1),
        }])
    );

    let tick_probe = table.tick(2_000);
    assert_eq!(
        tick_probe,
        Ok(vec![IgmpAction::SendGroupSpecificQuery {
            group,
            port: PortId(1),
        }])
    );

    let tick_prune = table.tick(3_000);
    assert_eq!(
        tick_prune,
        Ok(vec![IgmpAction::PruneGroupPort {
            group,
            port: PortId(1),
        }])
    );
    let remaining = table.forwarding_ports(group);
    assert!(!remaining.contains(&PortId(1)));
    assert!(remaining.contains(&PortId(2)));
    assert_eq!(table.active_group_count(), 1);
}

#[test]
fn igmpv2_fast_leave_removes_group_immediately() {
    let cfg = match Igmpv2Config::new([10, 0, 0, 20], 10_000, 2_000, 2, 1_000, true) {
        Ok(c) => c,
        Err(_) => return,
    };
    let group = match MulticastIpAddr::from_dante_octets([239, 69, 3, 1]) {
        Ok(g) => g,
        Err(_) => return,
    };
    let mut table = match Igmpv2SnoopingTable::new(cfg, 0) {
        Ok(t) => t,
        Err(_) => return,
    };
    assert!(table.handle_membership_report(group, PortId(5), 0).is_ok());
    let actions = table.handle_leave_group(group, PortId(5), 500);
    assert_eq!(
        actions,
        Ok(vec![
            IgmpAction::PruneGroupPort {
                group,
                port: PortId(5),
            },
            IgmpAction::ExpireGroup { group },
        ])
    );
    assert_eq!(table.active_group_count(), 0);
}

#[test]
fn cutover_state_machine_hysteresis_and_make_before_break() {
    let bad_policy = CutoverPolicy::new(2, 2, 500, 1_000, 200, 16);
    assert_eq!(
        bad_policy,
        Err(DanteMulticastError::InvalidThresholdOrder {
            promote: 2,
            demote: 2
        })
    );

    let policy = CutoverPolicy::standard_daw_live();
    let mut sm = CutoverStateMachine::new(policy);
    assert_eq!(sm.state(), DeliveryMode::Unicast);

    assert_eq!(sm.evaluate(2, false, 0), CutoverEvent::NoChange);
    assert_eq!(
        sm.evaluate(3, false, 100),
        CutoverEvent::PromoteTimerStarted
    );
    assert_eq!(sm.evaluate(3, false, 599), CutoverEvent::NoChange);
    assert_eq!(
        sm.evaluate(3, false, 600),
        CutoverEvent::StartDualCastForPromote
    );
    assert!(sm.is_dual_cast_active());
    assert_eq!(sm.evaluate(3, false, 900), CutoverEvent::NoChange);
    assert_eq!(
        sm.evaluate(3, true, 900),
        CutoverEvent::CompletePromoteToMulticast
    );
    assert_eq!(sm.state(), DeliveryMode::Multicast);
    assert!(!sm.is_dual_cast_active());

    assert_eq!(sm.evaluate(2, true, 1_000), CutoverEvent::NoChange);
    assert_eq!(
        sm.evaluate(1, true, 1_100),
        CutoverEvent::DemoteTimerStarted
    );
    assert_eq!(
        sm.evaluate(2, true, 2_000),
        CutoverEvent::DemoteTimerCancelled
    );
    assert_eq!(sm.state(), DeliveryMode::Multicast);

    assert_eq!(
        sm.evaluate(1, true, 3_000),
        CutoverEvent::DemoteTimerStarted
    );
    assert_eq!(
        sm.evaluate(1, true, 6_000),
        CutoverEvent::StartDualCastForDemote
    );
    assert!(sm.is_dual_cast_active());
    assert_eq!(
        sm.evaluate(1, true, 6_250),
        CutoverEvent::CompleteDemoteToUnicast
    );
    assert_eq!(sm.state(), DeliveryMode::Unicast);
    assert_eq!(sm.audit_log().len(), 8);
}

#[test]
fn error_display_messages_are_chinese() {
    let err = DanteMulticastError::InvalidSampleRate(12_345);
    let msg = err.to_string();
    assert!(msg.contains("采样率"));
    let err_pool = DanteMulticastError::MulticastAddressPoolExhausted;
    assert!(err_pool.to_string().contains("地址池"));
}
