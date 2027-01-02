use super::*;

fn sample_candidate(
    clock_id: u64,
    domain: u8,
    priority1: u8,
    clock_class: u8,
    clock_accuracy: u8,
    variance: u16,
    priority2: u8,
    steps_removed: u16,
    preferred_master: bool,
    gm_capable: bool,
) -> PtpAnnounceCandidate {
    PtpAnnounceCandidate {
        clock_id,
        domain,
        priority1,
        quality: ClockQuality::new(clock_class, clock_accuracy, variance),
        priority2,
        steps_removed,
        port_number: 1,
        preferred_master,
        gm_capable,
    }
}

#[test]
fn bmca_selects_lowest_priority1_and_assigns_roles() -> Result<(), PtpAudioError> {
    let candidates = vec![
        sample_candidate(
            0x001B_C501_0000_0002,
            0,
            128,
            248,
            0x22,
            0x4E5D,
            128,
            1,
            false,
            true,
        ),
        sample_candidate(
            0x001B_C501_0000_0001,
            0,
            64,
            248,
            0x22,
            0x4E5D,
            128,
            0,
            false,
            true,
        ),
        sample_candidate(
            0x001B_C501_0000_0003,
            0,
            128,
            248,
            0x22,
            0x4E5D,
            128,
            2,
            false,
            false,
        ),
    ];
    let decision = evaluate_bmca(0, &candidates)?;
    assert_eq!(decision.grandmaster_id, 0x001B_C501_0000_0001);
    assert_eq!(decision.backup_master_id, Some(0x001B_C501_0000_0002));
    assert_eq!(decision.tie_breaker, BmcaTieBreaker::Priority1);
    assert_eq!(
        decision.roles.get(&0x001B_C501_0000_0001),
        Some(&PtpPortRole::Master)
    );
    assert_eq!(
        decision.roles.get(&0x001B_C501_0000_0002),
        Some(&PtpPortRole::Passive)
    );
    assert_eq!(
        decision.roles.get(&0x001B_C501_0000_0003),
        Some(&PtpPortRole::Slave)
    );
    Ok(())
}

#[test]
fn bmca_breaks_ties_by_quality_and_clock_id() -> Result<(), PtpAudioError> {
    let by_class = vec![
        sample_candidate(0xAA, 1, 128, 248, 0x21, 100, 128, 0, false, true),
        sample_candidate(0xBB, 1, 128, 6, 0x21, 100, 128, 0, false, true),
    ];
    let d1 = evaluate_bmca(1, &by_class)?;
    assert_eq!(d1.grandmaster_id, 0xBB);
    assert_eq!(d1.tie_breaker, BmcaTieBreaker::ClockClass);

    let by_accuracy = vec![
        sample_candidate(0xAA, 1, 128, 6, 0x23, 100, 128, 0, false, true),
        sample_candidate(0xBB, 1, 128, 6, 0x20, 100, 128, 0, false, true),
    ];
    let d2 = evaluate_bmca(1, &by_accuracy)?;
    assert_eq!(d2.grandmaster_id, 0xBB);
    assert_eq!(d2.tie_breaker, BmcaTieBreaker::ClockAccuracy);

    let by_id = vec![
        sample_candidate(0x0200, 1, 128, 6, 0x20, 100, 128, 0, false, true),
        sample_candidate(0x0100, 1, 128, 6, 0x20, 100, 128, 0, false, true),
    ];
    let d3 = evaluate_bmca(1, &by_id)?;
    assert_eq!(d3.grandmaster_id, 0x0100);
    assert_eq!(d3.tie_breaker, BmcaTieBreaker::ClockIdentity);
    Ok(())
}

#[test]
fn bmca_prefers_dante_preferred_master_flag() -> Result<(), PtpAudioError> {
    let candidates = vec![
        sample_candidate(0x01, 0, 10, 6, 0x20, 10, 10, 0, false, true),
        sample_candidate(0x02, 0, 128, 248, 0xFE, 900, 128, 1, true, true),
    ];
    let decision = evaluate_bmca(0, &candidates)?;
    assert_eq!(decision.grandmaster_id, 0x02);
    Ok(())
}

#[test]
fn bmca_rejects_invalid_inputs_with_chinese_errors() {
    let empty_err = evaluate_bmca(0, &[]).err();
    assert_eq!(empty_err, Some(PtpAudioError::EmptyParticipantSet));
    if let Some(err) = empty_err {
        assert!(err.to_string().contains("不能为空"));
    }

    let domain_err = evaluate_bmca(128, &[]).err();
    assert_eq!(
        domain_err,
        Some(PtpAudioError::InvalidDomainNumber { domain: 128 })
    );

    let dup = vec![
        sample_candidate(0x11, 0, 128, 248, 0x22, 100, 128, 0, false, true),
        sample_candidate(0x11, 0, 64, 248, 0x22, 100, 128, 0, false, true),
    ];
    assert_eq!(
        evaluate_bmca(0, &dup).err(),
        Some(PtpAudioError::DuplicateClockIdentity { clock_id: 0x11 })
    );

    let no_gm = vec![sample_candidate(
        0x12, 0, 128, 248, 0x22, 100, 128, 0, false, false,
    )];
    assert_eq!(
        evaluate_bmca(0, &no_gm).err(),
        Some(PtpAudioError::NoGrandmasterEligible)
    );
}

#[test]
fn packet_budget_validates_48k_and_96k_profiles() -> Result<(), PtpAudioError> {
    let spec_48k_1ms = PacketStreamSpec::standard(
        AudioSampleRate::Rate48kHz,
        AudioEncoding::L24,
        PacketTimeUs::Us1000,
        8,
    );
    let r1 = validate_packet_stream_budget(&spec_48k_1ms)?;
    assert_eq!(r1.samples_per_channel_per_packet, 48);
    assert_eq!(r1.bytes_per_packet_payload, 48 * 3 * 8);
    assert_eq!(r1.packets_per_second, 1000);
    assert_eq!(r1.effective_max_channels, 8);

    let spec_48k_125us = PacketStreamSpec::standard(
        AudioSampleRate::Rate48kHz,
        AudioEncoding::L24,
        PacketTimeUs::Us125,
        64,
    );
    let r2 = validate_packet_stream_budget(&spec_48k_125us)?;
    assert_eq!(r2.samples_per_channel_per_packet, 6);
    assert_eq!(r2.effective_max_channels, 64);

    let spec_96k_250us = PacketStreamSpec::standard(
        AudioSampleRate::Rate96kHz,
        AudioEncoding::L24,
        PacketTimeUs::Us250,
        16,
    );
    let r3 = validate_packet_stream_budget(&spec_96k_250us)?;
    assert_eq!(r3.samples_per_channel_per_packet, 24);
    assert_eq!(r3.packets_per_second, 4000);
    assert_eq!(r3.effective_max_channels, 16);

    let over_96k_1ms = PacketStreamSpec::standard(
        AudioSampleRate::Rate96kHz,
        AudioEncoding::L24,
        PacketTimeUs::Us1000,
        5,
    );
    assert_eq!(
        validate_packet_stream_budget(&over_96k_1ms).err(),
        Some(PtpAudioError::ChannelLimitExceeded {
            sample_rate_hz: 96_000,
            packet_time_us: 1000,
            channels: 5,
            max_channels: 4,
        })
    );

    let zero_ch = PacketStreamSpec::standard(
        AudioSampleRate::Rate48kHz,
        AudioEncoding::L16,
        PacketTimeUs::Us250,
        0,
    );
    assert_eq!(
        validate_packet_stream_budget(&zero_ch).err(),
        Some(PtpAudioError::ChannelCountZero)
    );
    Ok(())
}

#[test]
fn packet_budget_rejects_invalid_sample_rate_and_ptime() {
    assert_eq!(
        AudioSampleRate::from_hz(44_100).err(),
        Some(PtpAudioError::UnsupportedSampleRate {
            sample_rate_hz: 44_100
        })
    );
    assert_eq!(
        PacketTimeUs::from_micros(500).err(),
        Some(PtpAudioError::InvalidPacketTimeUs {
            packet_time_us: 500
        })
    );
}

#[test]
fn sdp_roundtrip_and_multicast_collision_detection() -> Result<(), PtpAudioError> {
    let session = SdpStreamSession {
        session_id: "1700000001".to_string(),
        session_name: "Studio-Main-Mix".to_string(),
        origin_ip: [192, 168, 10, 20],
        endpoint: MulticastEndpoint {
            ip: [239, 69, 10, 1],
            port: 5004,
        },
        payload_type: 96,
        encoding: AudioEncoding::L24,
        sample_rate: AudioSampleRate::Rate48kHz,
        channels: 8,
        packet_time: PacketTimeUs::Us1000,
        ptp_domain: 0,
        gm_clock_id: 0x001B_C5FF_FE01_0203,
        mediaclk_direct: 0,
        ttl: 32,
    };

    let mut registry = SdpRegistry::new();
    registry.register(session.clone())?;
    assert_eq!(registry.len(), 1);
    assert!(!registry.is_empty());

    let sdp = registry.render_sdp("1700000001")?;
    assert!(sdp.contains("a=clock-domain:PTPv2 0"));
    assert!(sdp.contains("00-1B-C5-FF-FE-01-02-03:0"));
    let parsed = parse_and_validate_sdp(&sdp)?;
    assert_eq!(parsed, session);

    let mut dup_endpoint = session.clone();
    dup_endpoint.session_id = "1700000002".to_string();
    assert_eq!(
        registry.register(dup_endpoint).err(),
        Some(PtpAudioError::MulticastAddressCollision {
            ip: [239, 69, 10, 1],
            port: 5004,
        })
    );

    let removed = registry.remove("1700000001")?;
    assert_eq!(removed.session_name, "Studio-Main-Mix");
    assert!(registry.is_empty());
    Ok(())
}

#[test]
fn multicast_endpoint_validation_rejects_bad_ip_and_port() {
    let bad_ip = MulticastEndpoint {
        ip: [224, 0, 0, 1],
        port: 5004,
    };
    assert_eq!(
        bad_ip.validate().err(),
        Some(PtpAudioError::MulticastIpOutOfRange { ip: [224, 0, 0, 1] })
    );

    let odd_port = MulticastEndpoint {
        ip: [239, 69, 0, 1],
        port: 5005,
    };
    assert_eq!(
        odd_port.validate().err(),
        Some(PtpAudioError::MulticastPortInvalid { port: 5005 })
    );
}

#[test]
fn jitter_buffer_budget_calculation() -> Result<(), PtpAudioError> {
    let cfg = JitterBufferConfig {
        packet_time: PacketTimeUs::Us250,
        network_jitter_us: 300,
        switch_hops: 3,
        per_hop_latency_us: 12,
        safety_factor_permille: 1500,
        min_depth_us: 500,
        max_depth_us: 2000,
    };
    let budget =
        compute_jitter_buffer_budget(&cfg, AudioSampleRate::Rate48kHz, AudioEncoding::L24, 16)?;
    assert_eq!(budget.recommended_depth_us, 1000);
    assert_eq!(budget.packet_slots, 4);
    assert_eq!(budget.samples_per_channel, 48);
    assert_eq!(budget.total_memory_bytes, 48 * 16 * 3);
    assert_eq!(budget.one_way_network_latency_us, 1036);
    assert!(budget.within_limits);
    Ok(())
}

#[test]
fn clock_domain_monitor_desync_degrade_and_recovery_fsm() -> Result<(), PtpAudioError> {
    let mut monitor = ClockDomainMonitor::new(
        0,
        ClockProfile::Aes67PtpV2Default,
        0x1001,
        SyncThresholds::aes67_default(),
        1000,
    )?;
    assert_eq!(monitor.state(), ClockSyncState::Locked);
    assert!(!monitor.is_audio_muted());

    assert_eq!(
        monitor.record_telemetry(0x1001, 6_000, 100, 1100),
        ClockSyncState::Holdover
    );
    assert_eq!(
        monitor.record_telemetry(0x1001, 30_000, 100, 1200),
        ClockSyncState::Degraded
    );
    assert_eq!(
        monitor.record_telemetry(0x1001, 40_000, 2_500, 3700),
        ClockSyncState::LostSync
    );
    assert!(monitor.is_audio_muted());

    assert_eq!(
        monitor.record_telemetry(0x1001, 200, 100, 3800),
        ClockSyncState::Recovering
    );
    assert_eq!(
        monitor.record_telemetry(0x1001, 150, 100, 3900),
        ClockSyncState::Recovering
    );
    assert_eq!(
        monitor.record_telemetry(0x1001, 120, 100, 4000),
        ClockSyncState::Recovering
    );
    assert_eq!(
        monitor.record_telemetry(0x1001, 110, 100, 4100),
        ClockSyncState::Recovering
    );
    assert_eq!(
        monitor.record_telemetry(0x1001, 90, 100, 4200),
        ClockSyncState::Locked
    );
    assert!(!monitor.is_audio_muted());
    assert!(monitor.alerts().len() >= 4);

    assert_eq!(
        monitor.trigger_failover(0x2002, 4300)?,
        ClockSyncState::Holdover
    );
    assert_eq!(monitor.active_gm_id(), 0x2002);
    assert!(monitor.trigger_failover(0x2002, 4400).is_err());
    Ok(())
}
