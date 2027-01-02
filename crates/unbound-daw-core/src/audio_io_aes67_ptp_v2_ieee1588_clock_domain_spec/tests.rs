use std::collections::BTreeMap;

use super::{
    Aes67ComplianceTier, Aes67Encoding, Aes67PacketTime, Aes67SampleRate, Aes67StreamProfile,
    BmcaComparisonOutcome, BmcaDecisionFactor, ClockAccuracyClass, ClockDomainSpecError,
    ClockIdentity, ClockQuality, GrandmasterDataset, PortIdentity, PtpAnnounceDataset,
    PtpPortState, PtpTimestamp, RtpAlignmentConfig, RtpAlignmentStatus, announce_timeout_ns,
    compare_announce_datasets, compare_grandmaster_datasets, compute_reference_rtp_timestamp,
    default_aes67_ptp_domain, default_max_rtp_payload_bytes, elect_best_master_clock,
    evaluate_rtp_clock_drift, is_announce_expired, validate_aes67_stream_profile,
    verify_aes67_clock_domain_snapshot, verify_rtp_timestamp_alignment,
};

fn sample_announce(
    domain_number: u8,
    priority1: u8,
    clock_class: u8,
    clock_accuracy: u8,
    variance: u16,
    priority2: u8,
    gm_id: [u8; 8],
    steps_removed: u16,
    sender_id: [u8; 8],
    sender_port: u16,
    receiver_port: u16,
    last_rx_ns: u128,
) -> Result<PtpAnnounceDataset, ClockDomainSpecError> {
    let sender_port_identity = PortIdentity::new(ClockIdentity::new(sender_id), sender_port)?;
    Ok(PtpAnnounceDataset {
        domain_number,
        grandmaster: GrandmasterDataset::new(
            priority1,
            ClockQuality::new(clock_class, clock_accuracy, variance),
            priority2,
            ClockIdentity::new(gm_id),
        ),
        steps_removed,
        sender_port_identity,
        receiver_port_number: receiver_port,
        log_announce_interval: 1,
        announce_receipt_timeout: 3,
        last_announce_rx_ns: last_rx_ns,
        current_utc_offset_secs: 37,
        utc_offset_valid: true,
        ptp_timescale: true,
    })
}

#[test]
fn bmca_total_order_all_six_grandmaster_fields() {
    let base = GrandmasterDataset::new(
        128,
        ClockQuality::new(6, 0x21, 0x4E5D),
        128,
        ClockIdentity::new([0x00, 0x1D, 0xC1, 0xFF, 0xFE, 0x00, 0x00, 0x10]),
    );

    let better_p1 = GrandmasterDataset::new(
        127,
        ClockQuality::new(248, 0xFE, 0xFFFF),
        255,
        ClockIdentity::new([0xFF; 8]),
    );
    assert_eq!(
        compare_grandmaster_datasets(&better_p1, &base),
        BmcaComparisonOutcome::FirstBetter {
            factor: BmcaDecisionFactor::Priority1,
            by_topology: false,
        }
    );

    let better_class = GrandmasterDataset::new(
        128,
        ClockQuality::new(6, 0x21, 0x4E5D),
        128,
        base.grandmaster_identity,
    );
    let worse_class = GrandmasterDataset::new(
        128,
        ClockQuality::new(7, 0x20, 0x0001),
        1,
        ClockIdentity::new([0x00; 8]),
    );
    assert_eq!(
        compare_grandmaster_datasets(&better_class, &worse_class),
        BmcaComparisonOutcome::FirstBetter {
            factor: BmcaDecisionFactor::ClockClass,
            by_topology: false,
        }
    );

    let better_acc = GrandmasterDataset::new(
        128,
        ClockQuality::new(6, 0x20, 0xFFFF),
        128,
        base.grandmaster_identity,
    );
    assert_eq!(
        compare_grandmaster_datasets(&base, &better_acc),
        BmcaComparisonOutcome::SecondBetter {
            factor: BmcaDecisionFactor::ClockAccuracy,
            by_topology: false,
        }
    );

    let better_var = GrandmasterDataset::new(
        128,
        ClockQuality::new(6, 0x21, 0x4000),
        128,
        base.grandmaster_identity,
    );
    assert_eq!(
        compare_grandmaster_datasets(&better_var, &base),
        BmcaComparisonOutcome::FirstBetter {
            factor: BmcaDecisionFactor::OffsetScaledLogVariance,
            by_topology: false,
        }
    );

    let better_p2 = GrandmasterDataset::new(
        128,
        ClockQuality::new(6, 0x21, 0x4E5D),
        120,
        ClockIdentity::new([0xFF; 8]),
    );
    assert_eq!(
        compare_grandmaster_datasets(&better_p2, &base),
        BmcaComparisonOutcome::FirstBetter {
            factor: BmcaDecisionFactor::Priority2,
            by_topology: false,
        }
    );

    let better_id = GrandmasterDataset::new(
        128,
        ClockQuality::new(6, 0x21, 0x4E5D),
        128,
        ClockIdentity::new([0x00, 0x1D, 0xC1, 0xFF, 0xFE, 0x00, 0x00, 0x09]),
    );
    assert_eq!(
        compare_grandmaster_datasets(&better_id, &base),
        BmcaComparisonOutcome::FirstBetter {
            factor: BmcaDecisionFactor::GrandmasterIdentity,
            by_topology: false,
        }
    );

    assert_eq!(
        compare_grandmaster_datasets(&base, &base),
        BmcaComparisonOutcome::Equivalent
    );
    assert!(base < worse_class);
    assert_eq!(
        base.clock_quality.accuracy_class(),
        ClockAccuracyClass::Within100Ns
    );
}

#[test]
fn bmca_topology_tie_breaking_on_same_grandmaster() -> Result<(), ClockDomainSpecError> {
    let gm_id = [0x00, 0x1B, 0x19, 0xFF, 0xFE, 0x01, 0x02, 0x03];
    let path_a = sample_announce(0, 128, 6, 0x21, 0x4E5D, 128, gm_id, 1, gm_id, 1, 1, 1_000)?;
    let path_b = sample_announce(0, 128, 6, 0x21, 0x4E5D, 128, gm_id, 2, gm_id, 1, 2, 1_000)?;
    assert_eq!(
        compare_announce_datasets(&path_a, &path_b),
        BmcaComparisonOutcome::FirstBetter {
            factor: BmcaDecisionFactor::StepsRemoved,
            by_topology: true,
        }
    );

    let path_c = sample_announce(0, 128, 6, 0x21, 0x4E5D, 128, gm_id, 1, gm_id, 2, 1, 1_000)?;
    assert_eq!(
        compare_announce_datasets(&path_a, &path_c),
        BmcaComparisonOutcome::FirstBetter {
            factor: BmcaDecisionFactor::SenderPortIdentity,
            by_topology: true,
        }
    );

    let path_d = sample_announce(0, 128, 6, 0x21, 0x4E5D, 128, gm_id, 1, gm_id, 1, 2, 1_000)?;
    assert_eq!(
        compare_announce_datasets(&path_a, &path_d),
        BmcaComparisonOutcome::FirstBetter {
            factor: BmcaDecisionFactor::ReceiverPortNumber,
            by_topology: true,
        }
    );
    Ok(())
}

#[test]
fn bmca_election_filters_slave_only_expired_and_wrong_domain() -> Result<(), ClockDomainSpecError> {
    let now_ns: u128 = 10_000_000_000;
    let mut candidates = BTreeMap::new();

    candidates.insert(
        String::from("console-gm-primary"),
        sample_announce(
            0,
            128,
            6,
            0x21,
            0x4E5D,
            128,
            [0x00, 0x1D, 0xC1, 0xFF, 0xFE, 0x00, 0x00, 0x01],
            0,
            [0x00, 0x1D, 0xC1, 0xFF, 0xFE, 0x00, 0x00, 0x01],
            1,
            1,
            9_000_000_000,
        )?,
    );
    candidates.insert(
        String::from("console-gm-redundant-port"),
        sample_announce(
            0,
            128,
            6,
            0x21,
            0x4E5D,
            128,
            [0x00, 0x1D, 0xC1, 0xFF, 0xFE, 0x00, 0x00, 0x01],
            1,
            [0x00, 0x1D, 0xC1, 0xFF, 0xFE, 0x00, 0x00, 0x01],
            2,
            2,
            9_000_000_000,
        )?,
    );
    candidates.insert(
        String::from("stagebox-backup"),
        sample_announce(
            0,
            128,
            248,
            0xFE,
            0xFFFF,
            128,
            [0x00, 0x1D, 0xC1, 0xFF, 0xFE, 0x00, 0x00, 0x02],
            0,
            [0x00, 0x1D, 0xC1, 0xFF, 0xFE, 0x00, 0x00, 0x02],
            1,
            3,
            9_500_000_000,
        )?,
    );
    candidates.insert(
        String::from("monitor-slave-only"),
        sample_announce(
            0,
            10,
            255,
            0x20,
            0x1000,
            10,
            [0x00, 0x1D, 0xC1, 0xFF, 0xFE, 0x00, 0x00, 0x03],
            0,
            [0x00, 0x1D, 0xC1, 0xFF, 0xFE, 0x00, 0x00, 0x03],
            1,
            4,
            9_500_000_000,
        )?,
    );
    candidates.insert(
        String::from("expired-gps-gm"),
        sample_announce(
            0,
            64,
            6,
            0x20,
            0x1000,
            64,
            [0x00, 0x1D, 0xC1, 0xFF, 0xFE, 0x00, 0x00, 0x04],
            0,
            [0x00, 0x1D, 0xC1, 0xFF, 0xFE, 0x00, 0x00, 0x04],
            1,
            5,
            1_000_000_000,
        )?,
    );
    candidates.insert(
        String::from("video-domain-127"),
        sample_announce(
            127,
            1,
            6,
            0x20,
            0x1000,
            1,
            [0x00, 0x1D, 0xC1, 0xFF, 0xFE, 0x00, 0x00, 0x05],
            0,
            [0x00, 0x1D, 0xC1, 0xFF, 0xFE, 0x00, 0x00, 0x05],
            1,
            6,
            9_500_000_000,
        )?,
    );

    assert_eq!(announce_timeout_ns(1, 3), 6_000_000_000);
    if let Some(expired_entry) = candidates.get("expired-gps-gm") {
        assert!(is_announce_expired(expired_entry, now_ns));
    } else {
        return Err(ClockDomainSpecError::EmptyAnnounceCandidates);
    }

    let report = elect_best_master_clock(default_aes67_ptp_domain(), now_ns, &candidates)?;
    assert_eq!(report.grandmaster_node_id, "console-gm-primary");
    assert_eq!(report.ranked_candidates.len(), 3);
    assert_eq!(report.ranked_candidates[0].port_state, PtpPortState::Master);
    assert_eq!(
        report.ranked_candidates[0].winning_factor_over_next,
        Some(BmcaDecisionFactor::StepsRemoved)
    );
    assert_eq!(
        report.ranked_candidates[1].port_state,
        PtpPortState::Passive
    );
    assert_eq!(report.ranked_candidates[2].port_state, PtpPortState::Slave);
    assert_eq!(report.excluded_nodes.len(), 3);
    assert!(report.excluded_nodes.contains_key("monitor-slave-only"));
    assert!(report.excluded_nodes.contains_key("expired-gps-gm"));
    assert!(report.excluded_nodes.contains_key("video-domain-127"));
    Ok(())
}

#[test]
fn aes67_media_profile_48k_l24_1ms_and_125us() -> Result<(), ClockDomainSpecError> {
    let mandatory_profile = Aes67StreamProfile {
        sample_rate: Aes67SampleRate::from_hz(48_000)?,
        encoding: Aes67Encoding::L24,
        packet_time: Aes67PacketTime::from_us(1_000)?,
        channel_count: 8,
        rtp_payload_type: 96,
        multicast_ipv4: [239, 69, 1, 10],
        dscp_media: 46,
        dscp_ptp: 46,
        max_rtp_payload_bytes: default_max_rtp_payload_bytes(),
    };
    let report = validate_aes67_stream_profile(&mandatory_profile)?;
    assert_eq!(report.compliance_tier, Aes67ComplianceTier::MandatoryCore);
    assert_eq!(report.samples_per_channel_per_packet, 48);
    assert_eq!(report.rtp_payload_bytes, 1_152);
    assert_eq!(report.udp_payload_bytes, 1_164);
    assert_eq!(report.ip_packet_bytes, 1_192);
    assert_eq!(report.packets_per_second, 1_000);
    assert_eq!(report.audio_bitrate_bps, 9_216_000);
    assert!(report.warnings.is_empty());

    let low_latency_profile = Aes67StreamProfile {
        sample_rate: Aes67SampleRate::Hz48000,
        encoding: Aes67Encoding::L16,
        packet_time: Aes67PacketTime::from_us(125)?,
        channel_count: 8,
        rtp_payload_type: 97,
        multicast_ipv4: [239, 69, 1, 11],
        dscp_media: 34,
        dscp_ptp: 46,
        max_rtp_payload_bytes: default_max_rtp_payload_bytes(),
    };
    let low_latency_report = validate_aes67_stream_profile(&low_latency_profile)?;
    assert_eq!(
        low_latency_report.compliance_tier,
        Aes67ComplianceTier::OptionalLowLatency
    );
    assert_eq!(low_latency_report.samples_per_channel_per_packet, 6);
    assert_eq!(low_latency_report.rtp_payload_bytes, 96);
    assert_eq!(low_latency_report.packets_per_second, 8_000);
    assert!(low_latency_report.warnings.is_empty());

    let oversized = Aes67StreamProfile {
        channel_count: 16,
        ..mandatory_profile
    };
    let err = validate_aes67_stream_profile(&oversized);
    assert_eq!(
        err,
        Err(ClockDomainSpecError::PayloadExceedsMtuLimit {
            payload_bytes: 2_304,
            max_bytes: 1_440,
        })
    );

    let incompatible = Aes67PacketTime::Us125.samples_per_channel(Aes67SampleRate::Hz44100);
    assert_eq!(
        incompatible,
        Err(ClockDomainSpecError::IncompatibleRateAndPacketTime {
            sample_rate_hz: 44_100,
            packet_time_us: 125,
        })
    );
    Ok(())
}

#[test]
fn rtp_ptp_epoch_alignment_and_32bit_wraparound() -> Result<(), ClockDomainSpecError> {
    let config = RtpAlignmentConfig {
        sample_rate: Aes67SampleRate::Hz48000,
        media_clock_offset: 0,
        link_offset_samples: 0,
        warn_phase_error_ns: 25_000,
        max_phase_error_ns: 100_000,
        max_drift_ppm: 50,
    };

    let ptp_ts = PtpTimestamp::new(1_700_000_000, 500_000_000)?;
    assert_eq!(ptp_ts.to_utc_seconds(37), 1_699_999_963);
    let (ref_rtp, cycles) =
        compute_reference_rtp_timestamp(ptp_ts, Aes67SampleRate::Hz48000, 0, 0)?;
    assert!(cycles > 0);

    let locked = verify_rtp_timestamp_alignment(ptp_ts, ref_rtp, &config)?;
    assert_eq!(locked.status, RtpAlignmentStatus::Locked);
    assert_eq!(locked.offset_samples, 0);
    assert_eq!(locked.offset_nanoseconds, 0);

    let two_samples_late =
        verify_rtp_timestamp_alignment(ptp_ts, ref_rtp.wrapping_add(2), &config)?;
    assert_eq!(
        two_samples_late.status,
        RtpAlignmentStatus::WithinToleranceWithWarning
    );
    assert_eq!(two_samples_late.offset_samples, 2);
    assert_eq!(two_samples_late.offset_nanoseconds, 41_666);

    let ten_samples_early =
        verify_rtp_timestamp_alignment(ptp_ts, ref_rtp.wrapping_sub(10), &config)?;
    assert_eq!(ten_samples_early.status, RtpAlignmentStatus::OutOfTolerance);
    assert_eq!(ten_samples_early.offset_samples, -10);
    assert!(ten_samples_early.offset_nanoseconds < -200_000);

    let wrap_config = RtpAlignmentConfig {
        media_clock_offset: u32::MAX - 2,
        ..config
    };
    let epoch_zero = PtpTimestamp::new(0, 0)?;
    let (wrap_ref, _) = compute_reference_rtp_timestamp(
        epoch_zero,
        Aes67SampleRate::Hz48000,
        wrap_config.media_clock_offset,
        0,
    )?;
    assert_eq!(wrap_ref, u32::MAX - 2);
    let across_wrap = verify_rtp_timestamp_alignment(epoch_zero, 1, &wrap_config)?;
    assert_eq!(across_wrap.offset_samples, 4);
    assert_eq!(
        across_wrap.status,
        RtpAlignmentStatus::WithinToleranceWithWarning
    );
    Ok(())
}

#[test]
fn rtp_clock_drift_evaluation_handles_wraparound_and_limits() -> Result<(), ClockDomainSpecError> {
    let config = RtpAlignmentConfig {
        sample_rate: Aes67SampleRate::Hz48000,
        media_clock_offset: 0,
        link_offset_samples: 0,
        warn_phase_error_ns: 25_000,
        max_phase_error_ns: 100_000,
        max_drift_ppm: 50,
    };

    let t1 = PtpTimestamp::new(1_700_000_000, 0)?;
    let t2 = PtpTimestamp::new(1_700_000_010, 0)?;
    let start_rtp = u32::MAX - 100_000;
    let exact_end_rtp = start_rtp.wrapping_add(480_000);

    let locked_drift = evaluate_rtp_clock_drift(t1, start_rtp, t2, exact_end_rtp, &config)?;
    assert_eq!(locked_drift.nominal_delta_samples, 480_000);
    assert_eq!(locked_drift.sample_slip, 0);
    assert_eq!(locked_drift.drift_milli_ppm, 0);
    assert!(locked_drift.within_limit);

    let excessive_end_rtp = exact_end_rtp.wrapping_add(50);
    let bad_drift = evaluate_rtp_clock_drift(t1, start_rtp, t2, excessive_end_rtp, &config)?;
    assert_eq!(bad_drift.sample_slip, 50);
    assert!(bad_drift.drift_milli_ppm > 100_000);
    assert!(!bad_drift.within_limit);

    assert_eq!(
        evaluate_rtp_clock_drift(t2, start_rtp, t1, exact_end_rtp, &config),
        Err(ClockDomainSpecError::NonPositiveTimeDelta)
    );
    Ok(())
}

#[test]
fn end_to_end_clock_domain_snapshot_and_chinese_errors() -> Result<(), ClockDomainSpecError> {
    let now_ns = 5_000_000_000u128;
    let mut candidates = BTreeMap::new();
    candidates.insert(
        String::from("master-clock-a"),
        sample_announce(
            0,
            128,
            6,
            0x21,
            0x4E5D,
            128,
            [0x00, 0x1D, 0xC1, 0xFF, 0xFE, 0x10, 0x00, 0x01],
            0,
            [0x00, 0x1D, 0xC1, 0xFF, 0xFE, 0x10, 0x00, 0x01],
            1,
            1,
            4_500_000_000,
        )?,
    );

    let stream = Aes67StreamProfile {
        sample_rate: Aes67SampleRate::Hz48000,
        encoding: Aes67Encoding::L24,
        packet_time: Aes67PacketTime::Us1000,
        channel_count: 8,
        rtp_payload_type: 96,
        multicast_ipv4: [239, 69, 0, 1],
        dscp_media: 46,
        dscp_ptp: 46,
        max_rtp_payload_bytes: 1_440,
    };
    let align_cfg = RtpAlignmentConfig {
        sample_rate: Aes67SampleRate::Hz48000,
        media_clock_offset: 1_024,
        link_offset_samples: 48,
        warn_phase_error_ns: 21_000,
        max_phase_error_ns: 100_000,
        max_drift_ppm: 50,
    };
    let ptp_ts = PtpTimestamp::new(1_750_000_000, 250_000_000)?;
    let (ref_rtp, _) =
        compute_reference_rtp_timestamp(ptp_ts, Aes67SampleRate::Hz48000, 1_024, 48)?;

    let summary = verify_aes67_clock_domain_snapshot(
        0,
        now_ns,
        &candidates,
        &stream,
        ptp_ts,
        ref_rtp,
        &align_cfg,
    )?;
    assert!(summary.is_synchronized_ready);
    assert_eq!(summary.bmca.grandmaster_node_id, "master-clock-a");
    assert_eq!(
        summary.media_profile.compliance_tier,
        Aes67ComplianceTier::MandatoryCore
    );
    assert_eq!(summary.rtp_alignment.status, RtpAlignmentStatus::Locked);

    let domain_err = ClockDomainSpecError::InvalidPtpDomain { domain: 200 };
    assert!(domain_err.to_string().contains("无效的 PTP 域编号"));
    assert_eq!(
        ClockIdentity::new([0x00, 0x1D, 0xC1, 0xFF, 0xFE, 0x10, 0x00, 0x01]).to_string(),
        "00-1D-C1-FF-FE-10-00-01"
    );
    Ok(())
}
