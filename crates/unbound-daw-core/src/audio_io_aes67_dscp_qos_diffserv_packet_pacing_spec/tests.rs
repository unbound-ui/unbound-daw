use super::{
    Aes67PacingScheduler, Aes67QosPacingError, Aes67QosPolicy, DiffServClass, DiffServHeader,
    DscpCodepoint, EcnField, FlowSpec, PacingDecision, PacketTimeProfile, QueuePolicy,
    TokenBucketPacer,
};

fn sample_audio_flow(id: &str, channels: u16, ptime: PacketTimeProfile) -> FlowSpec {
    FlowSpec {
        flow_id: String::from(id),
        traffic_class: DiffServClass::AudioMedia,
        sample_rate_hz: 48_000,
        channel_count: channels,
        bytes_per_sample: 3,
        packet_time: ptime,
        mtu_bytes: 1500,
        vlan_tagged: false,
        dscp: DscpCodepoint::af41(),
    }
}

#[test]
fn dscp_and_diffserv_header_roundtrip() {
    let ef = DscpCodepoint::ef();
    assert_eq!(ef.value(), 46);
    assert_eq!(ef.phb_name(), "EF");
    assert_eq!(ef.default_class(), DiffServClass::PtpClock);

    let header = DiffServHeader::new(ef, EcnField::Ect0);
    let tc = header.to_traffic_class_byte();
    assert_eq!(tc, (46 << 2) | 2);

    let decoded = match DiffServHeader::from_traffic_class_byte(tc) {
        Ok(v) => v,
        Err(err) => return assert!(false, "解码失败: {err}"),
    };
    assert_eq!(decoded, header);

    assert_eq!(
        DscpCodepoint::new(64),
        Err(Aes67QosPacingError::InvalidDscp(64))
    );
    assert_eq!(
        EcnField::from_bits(4),
        Err(Aes67QosPacingError::InvalidEcn(4))
    );
}

#[test]
fn policy_validation_and_presets() {
    let default_policy = Aes67QosPolicy::aes67_default();
    assert!(default_policy.validate().is_ok());

    let strict_policy = Aes67QosPolicy::aes67_strict_media();
    assert!(strict_policy.validate().is_ok());

    let mut duplicate_queue = default_policy.clone();
    duplicate_queue.entries.insert(
        DiffServClass::Scavenger,
        QueuePolicy {
            dscp: DscpCodepoint::cs1(),
            queue_index: 1,
            strict_priority: false,
            weight_bps: 100,
        },
    );
    assert_eq!(
        duplicate_queue.validate(),
        Err(Aes67QosPacingError::DuplicateQueueIndex(1))
    );

    let mut overflow_weight = default_policy.clone();
    if let Some(entry) = overflow_weight.entries.get_mut(&DiffServClass::AudioMedia) {
        entry.weight_bps = 9_500;
    }
    assert!(matches!(
        overflow_weight.validate(),
        Err(Aes67QosPacingError::InvalidWeightSum(_))
    ));
}

#[test]
fn packet_time_alignment_and_flow_sizing() {
    assert_eq!(PacketTimeProfile::Us1000.samples_per_packet(48_000), Ok(48));
    assert_eq!(PacketTimeProfile::Us250.samples_per_packet(96_000), Ok(24));
    assert_eq!(PacketTimeProfile::Us125.samples_per_packet(48_000), Ok(6));
    assert!(matches!(
        PacketTimeProfile::Us125.samples_per_packet(44_100),
        Err(Aes67QosPacingError::InvalidPacketTimeAlignment { .. })
    ));

    let flow = sample_audio_flow("mic-main", 8, PacketTimeProfile::Us1000);
    assert!(flow.validate().is_ok());
    assert_eq!(flow.payload_bytes(), Ok(48 * 8 * 3));
    assert_eq!(flow.ip_packet_bytes(), Ok(48 * 8 * 3 + 40));
    assert_eq!(flow.wire_frame_bytes(), Ok(48 * 8 * 3 + 40 + 18));
    assert_eq!(
        flow.bit_rate_bps(),
        Ok(((48 * 8 * 3 + 40 + 18) * 8 * 1000) as u64)
    );

    let mut too_small_mtu = flow.clone();
    too_small_mtu.mtu_bytes = 500;
    assert!(matches!(
        too_small_mtu.validate(),
        Err(Aes67QosPacingError::InvalidMtu { .. })
    ));
}

#[test]
fn token_bucket_pacer_send_delay_and_drop() {
    let mut pacer = match TokenBucketPacer::new(8_000_000, 2_000, 0) {
        Ok(p) => p,
        Err(err) => return assert!(false, "初始化失败: {err}"),
    };

    assert_eq!(
        pacer.evaluate_packet(0, 1_200, true),
        Ok(PacingDecision::SendNow)
    );
    assert_eq!(pacer.available_bytes, 800);

    match pacer.evaluate_packet(0, 1_000, true) {
        Ok(PacingDecision::Delay { wait_ns }) => assert_eq!(wait_ns, 200_000),
        other => return assert!(false, "预期延迟决策，实际: {other:?}"),
    }

    assert!(matches!(
        pacer.evaluate_packet(0, 1_000, false),
        Ok(PacingDecision::Drop { .. })
    ));
    assert!(matches!(
        pacer.evaluate_packet(250_000, 1_000, true),
        Ok(PacingDecision::SendNow)
    ));
    assert!(matches!(
        pacer.evaluate_packet(200_000, 100, true),
        Err(Aes67QosPacingError::TimestampRegression { .. })
    ));
    assert_eq!(pacer.sent_packets, 2);
    assert_eq!(pacer.delayed_packets, 1);
    assert_eq!(pacer.dropped_packets, 1);
}

#[test]
fn scheduler_plans_window_orders_priority_and_audits_jitter() {
    let policy = Aes67QosPolicy::aes67_default();
    let mut scheduler = match Aes67PacingScheduler::new(100_000_000, 10_000, policy) {
        Ok(s) => s,
        Err(err) => return assert!(false, "调度器初始化失败: {err}"),
    };

    let ptp_flow = FlowSpec {
        flow_id: String::from("ptp-master"),
        traffic_class: DiffServClass::PtpClock,
        sample_rate_hz: 48_000,
        channel_count: 1,
        bytes_per_sample: 2,
        packet_time: PacketTimeProfile::Us1000,
        mtu_bytes: 1500,
        vlan_tagged: false,
        dscp: DscpCodepoint::ef(),
    };
    let media_flow = sample_audio_flow("stage-bus", 8, PacketTimeProfile::Us1000);

    assert!(scheduler.register_flow(media_flow, 0).is_ok());
    assert!(scheduler.register_flow(ptp_flow, 0).is_ok());
    assert_eq!(scheduler.flow_count(), 2);

    let packets = match scheduler.plan_window(0, 2_000_000) {
        Ok(p) => p,
        Err(err) => return assert!(false, "窗口规划失败: {err}"),
    };
    assert_eq!(packets.len(), 6);
    assert_eq!(packets[0].flow_id, "ptp-master");
    assert_eq!(packets[0].queue_index, 7);
    assert_eq!(packets[0].tos_byte, 46 << 2);
    assert_eq!(packets[1].flow_id, "stage-bus");
    assert_eq!(packets[1].queue_index, 6);

    let report = match scheduler.audit_pacing_jitter(&packets) {
        Ok(r) => r,
        Err(err) => return assert!(false, "抖动审计失败: {err}"),
    };
    assert!(report.within_budget);
    assert_eq!(report.overall_max_jitter_ns, 0);
    assert_eq!(report.total_packets, 6);

    let snapshot = match scheduler.build_audit_snapshot() {
        Ok(s) => s,
        Err(err) => return assert!(false, "快照生成失败: {err}"),
    };
    assert!(snapshot.policy_valid);
    assert_eq!(snapshot.flow_count, 2);
    assert_eq!(snapshot.queue_counts.get(&7), Some(&1));
    assert_eq!(snapshot.queue_counts.get(&6), Some(&1));
}

#[test]
fn scheduler_enforces_bandwidth_admission_and_flow_removal() {
    let policy = Aes67QosPolicy::aes67_strict_media();
    let mut scheduler = match Aes67PacingScheduler::new(10_000_000, 5_000, policy) {
        Ok(s) => s,
        Err(err) => return assert!(false, "调度器初始化失败: {err}"),
    };

    let flow_a = sample_audio_flow("bus-a", 8, PacketTimeProfile::Us1000);
    assert!(scheduler.register_flow(flow_a, 0).is_ok());

    let flow_b = sample_audio_flow("bus-b", 8, PacketTimeProfile::Us1000);
    assert!(matches!(
        scheduler.register_flow(flow_b, 0),
        Err(Aes67QosPacingError::BandwidthExceeded { .. })
    ));

    let removed = scheduler.remove_flow("bus-a");
    assert!(removed.is_ok());
    assert_eq!(scheduler.flow_count(), 0);
    assert_eq!(scheduler.admission_utilization_bps(), Ok(0));
}

#[test]
fn error_messages_are_localized_in_chinese() {
    let err = Aes67QosPacingError::BandwidthExceeded {
        reserved_bps: 12_000_000,
        link_rate_bps: 10_000_000,
    };
    let text = format!("{err}");
    assert!(text.contains("预留带宽超过链路容量"));
}
