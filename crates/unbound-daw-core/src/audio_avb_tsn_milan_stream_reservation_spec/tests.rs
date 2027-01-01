use super::{
    AafSampleFormat, AafSampleRate, AafStreamFormat, GptpAuditPolicy, GptpClockStatus,
    GptpHealthLevel, LinkAdmissionConfig, MsrpAdmissionController, MsrpEvent, NetworkPlane,
    RedundancyHealth, RedundantStreamPair, ReservationError, ReservationState, SrClass, StreamId,
    StreamReservationSpec, class_a_max_transit_time_us, class_b_max_transit_time_us,
    default_link_speed_bps, default_max_sr_bandwidth_percent, fnv1a_64_bytes,
};

fn make_stream_id(last_byte: u8, unique_id: u16) -> Result<StreamId, String> {
    StreamId::from_mac_and_unique_id([0x02, 0x1A, 0x2B, 0x3C, 0x4D, last_byte], unique_id)
        .map_err(|e| e.to_string())
}

fn make_spec(
    stream_id: StreamId,
    name: &str,
    sr_class: SrClass,
    sample_rate: AafSampleRate,
    sample_format: AafSampleFormat,
    channels: u16,
    plane: NetworkPlane,
    presentation_time_offset_ns: u64,
) -> StreamReservationSpec {
    let samples_per_frame = AafStreamFormat::recommended_samples_per_frame(sample_rate, sr_class);
    StreamReservationSpec {
        stream_id,
        stream_name: name.to_string(),
        format: AafStreamFormat {
            sample_rate,
            sample_format,
            channels,
            samples_per_frame,
            sr_class,
        },
        vlan_id: 2,
        priority_code_point: sr_class.default_pcp(),
        presentation_time_offset_ns,
        network_plane: plane,
    }
}

fn healthy_clock() -> GptpClockStatus {
    GptpClockStatus {
        domain_number: 0,
        grandmaster_id: 0x0011_22FF_FE33_4455,
        phase_offset_ns: 120,
        frequency_offset_ppb: 15,
        path_delay_ns: 320,
        as_capable: true,
        sync_locked: true,
        consecutive_missed_syncs: 0,
    }
}

#[test]
fn test_stream_id_modeling_and_validation() -> Result<(), String> {
    let id = make_stream_id(0x5E, 0x0007)?;
    assert_eq!(id.mac_address(), [0x02, 0x1A, 0x2B, 0x3C, 0x4D, 0x5E]);
    assert_eq!(id.unique_id(), 0x0007);
    assert_eq!(id.format_canonical(), "02:1A:2B:3C:4D:5E:0007");
    assert_eq!(id.to_string(), "02:1A:2B:3C:4D:5E:0007");

    let roundtrip = StreamId::from_u64(id.to_u64()).map_err(|e| e.to_string())?;
    assert_eq!(roundtrip, id);

    let zero_mac = StreamId::from_mac_and_unique_id([0; 6], 1);
    assert!(matches!(
        zero_mac,
        Err(ReservationError::InvalidStreamId(_))
    ));

    let multicast_mac = StreamId::from_mac_and_unique_id([0x01, 0x00, 0x5E, 0x00, 0x00, 0x01], 1);
    assert!(matches!(
        multicast_mac,
        Err(ReservationError::InvalidStreamId(_))
    ));
    Ok(())
}

#[test]
fn test_aaf_format_and_class_a_b_latency_budget() -> Result<(), String> {
    assert_eq!(default_link_speed_bps(), 1_000_000_000);
    assert_eq!(default_max_sr_bandwidth_percent(), 75);
    assert_eq!(class_a_max_transit_time_us(), 2_000);
    assert_eq!(class_b_max_transit_time_us(), 50_000);

    assert_eq!(
        AafSampleRate::from_hz(48_000).map_err(|e| e.to_string())?,
        AafSampleRate::Hz48000
    );
    assert_eq!(
        AafSampleRate::from_hz(96_000).map_err(|e| e.to_string())?,
        AafSampleRate::Hz96000
    );
    assert!(AafSampleRate::from_hz(32_000).is_err());

    let fmt_a = AafStreamFormat {
        sample_rate: AafSampleRate::Hz48000,
        sample_format: AafSampleFormat::Pcm24Bit,
        channels: 8,
        samples_per_frame: 6,
        sr_class: SrClass::ClassA,
    };
    fmt_a.validate(1_500).map_err(|e| e.to_string())?;
    assert_eq!(fmt_a.sample_format.bit_depth(), 24);
    assert_eq!(fmt_a.sample_format.aaf_format_code(), 0x02);
    assert_eq!(fmt_a.audio_payload_bytes(), 192);
    assert_eq!(fmt_a.avtp_payload_total_bytes(), 216);
    assert_eq!(fmt_a.l2_frame_bytes(), 238);
    assert_eq!(fmt_a.wire_frame_bytes(), 258);
    assert_eq!(fmt_a.frames_per_second(), 8_000);
    assert_eq!(fmt_a.bandwidth_bps(), 16_512_000);

    let budget_a = fmt_a.latency_budget(4).map_err(|e| e.to_string())?;
    assert_eq!(budget_a.max_transit_time_us, 2_000);
    assert_eq!(budget_a.observation_interval_us, 125);
    assert_eq!(budget_a.packetization_latency_us, 125);
    assert_eq!(budget_a.per_hop_budget_us, 500);
    assert_eq!(budget_a.total_budget_us, 2_125);

    let fmt_b = AafStreamFormat {
        sample_rate: AafSampleRate::Hz96000,
        sample_format: AafSampleFormat::Float32,
        channels: 8,
        samples_per_frame: 24,
        sr_class: SrClass::ClassB,
    };
    fmt_b.validate(1_500).map_err(|e| e.to_string())?;
    assert_eq!(fmt_b.sample_format.bit_depth(), 32);
    assert_eq!(fmt_b.sample_format.aaf_format_code(), 0x01);
    assert_eq!(fmt_b.frames_per_second(), 4_000);

    let budget_b = fmt_b.latency_budget(5).map_err(|e| e.to_string())?;
    assert_eq!(budget_b.max_transit_time_us, 50_000);
    assert_eq!(budget_b.observation_interval_us, 250);
    assert_eq!(budget_b.packetization_latency_us, 250);
    assert_eq!(budget_b.per_hop_budget_us, 10_000);
    assert_eq!(budget_b.total_budget_us, 50_250);

    assert!(fmt_b.latency_budget(0).is_err());

    let bad_samples = AafStreamFormat {
        sample_rate: AafSampleRate::Hz48000,
        sample_format: AafSampleFormat::Pcm24Bit,
        channels: 8,
        samples_per_frame: 12,
        sr_class: SrClass::ClassA,
    };
    assert!(matches!(
        bad_samples.validate(1_500),
        Err(ReservationError::InvalidAafFormat(_))
    ));

    let oversized = AafStreamFormat {
        sample_rate: AafSampleRate::Hz192000,
        sample_format: AafSampleFormat::Float32,
        channels: 32,
        samples_per_frame: 48,
        sr_class: SrClass::ClassB,
    };
    assert!(matches!(
        oversized.validate(1_500),
        Err(ReservationError::FrameSizeExceeded { .. })
    ));
    Ok(())
}

#[test]
fn test_msrp_bandwidth_admission_and_overflow_rejection() -> Result<(), String> {
    let config = LinkAdmissionConfig {
        link_speed_bps: 100_000_000,
        max_sr_bandwidth_percent: 75,
        max_class_a_percent: 50,
        max_class_b_percent: 50,
        max_eth_payload_bytes: 1_500,
        max_reconnect_attempts: 3,
    };
    let mut ctrl = MsrpAdmissionController::new(config).map_err(|e| e.to_string())?;
    assert_eq!(ctrl.config().max_sr_bandwidth_bps(), 75_000_000);

    let id1 = make_stream_id(0x01, 1)?;
    let id2 = make_stream_id(0x02, 2)?;
    let id3 = make_stream_id(0x03, 3)?;
    let id4 = make_stream_id(0x04, 4)?;

    let spec1 = make_spec(
        id1,
        "主控台总线A",
        SrClass::ClassA,
        AafSampleRate::Hz48000,
        AafSampleFormat::Pcm24Bit,
        16,
        NetworkPlane::Primary,
        2_000_000,
    );
    let rec1 = ctrl.register_stream(spec1).map_err(|e| e.to_string())?;
    assert_eq!(rec1.bandwidth_bps, 28_800_000);
    assert_eq!(rec1.state, ReservationState::TalkerAdvertise);

    let spec2 = make_spec(
        id2,
        "主控台总线B",
        SrClass::ClassA,
        AafSampleRate::Hz48000,
        AafSampleFormat::Pcm24Bit,
        16,
        NetworkPlane::Primary,
        2_000_000,
    );
    let overflow_class_a = ctrl.register_stream(spec2);
    assert!(matches!(
        overflow_class_a,
        Err(ReservationError::BandwidthExceeded { .. })
    ));
    assert_eq!(ctrl.rejected_reservation_count(), 1);

    let spec3 = make_spec(
        id3,
        "监听回传B类",
        SrClass::ClassB,
        AafSampleRate::Hz48000,
        AafSampleFormat::Float32,
        24,
        NetworkPlane::Primary,
        50_000_000,
    );
    let rec3 = ctrl.register_stream(spec3).map_err(|e| e.to_string())?;
    assert_eq!(rec3.bandwidth_bps, 38_976_000);

    let spec4 = make_spec(
        id4,
        "超额总池B类",
        SrClass::ClassB,
        AafSampleRate::Hz48000,
        AafSampleFormat::Float32,
        8,
        NetworkPlane::Primary,
        50_000_000,
    );
    let overflow_total = ctrl.register_stream(spec4);
    assert!(matches!(
        overflow_total,
        Err(ReservationError::BandwidthExceeded { .. })
    ));
    assert_eq!(ctrl.rejected_reservation_count(), 2);

    let summary = ctrl.bandwidth_summary();
    assert_eq!(summary.class_a_reserved_bps, 28_800_000);
    assert_eq!(summary.class_b_reserved_bps, 38_976_000);
    assert_eq!(summary.total_reserved_bps, 67_776_000);
    assert_eq!(summary.remaining_sr_bandwidth_bps, 7_224_000);
    assert_eq!(summary.utilization_basis_points, 6_777);
    assert_eq!(summary.total_stream_count, 2);

    let released = ctrl.release_stream(id3).map_err(|e| e.to_string())?;
    assert_eq!(released.spec.stream_id, id3);
    assert_eq!(ctrl.bandwidth_summary().class_b_reserved_bps, 0);
    Ok(())
}

#[test]
fn test_duplicate_stream_id_conflict_and_state_machine() -> Result<(), String> {
    let mut ctrl =
        MsrpAdmissionController::new(LinkAdmissionConfig::default()).map_err(|e| e.to_string())?;
    let id = make_stream_id(0x10, 100)?;
    let spec = make_spec(
        id,
        "录音接口上行",
        SrClass::ClassA,
        AafSampleRate::Hz48000,
        AafSampleFormat::Pcm24Bit,
        8,
        NetworkPlane::Primary,
        2_000_000,
    );
    ctrl.register_stream(spec.clone())
        .map_err(|e| e.to_string())?;

    let dup = ctrl.register_stream(spec);
    assert!(matches!(dup, Err(ReservationError::DuplicateStreamId(x)) if x == id));

    assert!(matches!(
        ctrl.transition_stream(id, MsrpEvent::ConfirmReservation),
        Err(ReservationError::InvalidStateTransition { .. })
    ));

    let s1 = ctrl
        .transition_stream(id, MsrpEvent::AttachListenerReady)
        .map_err(|e| e.to_string())?;
    assert_eq!(s1, ReservationState::ListenerReady);

    let s2 = ctrl
        .transition_stream(id, MsrpEvent::ConfirmReservation)
        .map_err(|e| e.to_string())?;
    assert_eq!(s2, ReservationState::ReservationActive);

    let s3 = ctrl
        .transition_stream(id, MsrpEvent::LinkLost)
        .map_err(|e| e.to_string())?;
    assert_eq!(s3, ReservationState::Disconnected);

    let s4 = ctrl
        .transition_stream(id, MsrpEvent::BeginReconnect)
        .map_err(|e| e.to_string())?;
    assert_eq!(s4, ReservationState::Reconnecting);

    let s5 = ctrl
        .transition_stream(id, MsrpEvent::ReconnectSucceeded)
        .map_err(|e| e.to_string())?;
    assert_eq!(s5, ReservationState::ReservationActive);

    let s6 = ctrl
        .transition_stream(id, MsrpEvent::Teardown)
        .map_err(|e| e.to_string())?;
    assert_eq!(s6, ReservationState::Idle);
    assert_eq!(ctrl.bandwidth_summary().total_reserved_bps, 0);

    let s7 = ctrl
        .transition_stream(id, MsrpEvent::AdvertiseTalker)
        .map_err(|e| e.to_string())?;
    assert_eq!(s7, ReservationState::TalkerAdvertise);

    let s8 = ctrl
        .transition_stream(id, MsrpEvent::RejectReservation)
        .map_err(|e| e.to_string())?;
    assert_eq!(s8, ReservationState::ReservationFailed);
    Ok(())
}

#[test]
fn test_reconnect_limit_enforced() -> Result<(), String> {
    let config = LinkAdmissionConfig {
        max_reconnect_attempts: 2,
        ..LinkAdmissionConfig::default()
    };
    let mut ctrl = MsrpAdmissionController::new(config).map_err(|e| e.to_string())?;
    let id = make_stream_id(0x21, 1)?;
    let spec = make_spec(
        id,
        "舞台箱输入",
        SrClass::ClassA,
        AafSampleRate::Hz48000,
        AafSampleFormat::Pcm24Bit,
        8,
        NetworkPlane::Primary,
        2_000_000,
    );
    ctrl.register_stream(spec).map_err(|e| e.to_string())?;
    ctrl.transition_stream(id, MsrpEvent::AttachListenerReady)
        .map_err(|e| e.to_string())?;
    ctrl.transition_stream(id, MsrpEvent::ConfirmReservation)
        .map_err(|e| e.to_string())?;
    ctrl.transition_stream(id, MsrpEvent::LinkLost)
        .map_err(|e| e.to_string())?;

    ctrl.transition_stream(id, MsrpEvent::BeginReconnect)
        .map_err(|e| e.to_string())?;
    ctrl.transition_stream(id, MsrpEvent::LinkLost)
        .map_err(|e| e.to_string())?;
    ctrl.transition_stream(id, MsrpEvent::BeginReconnect)
        .map_err(|e| e.to_string())?;
    ctrl.transition_stream(id, MsrpEvent::LinkLost)
        .map_err(|e| e.to_string())?;

    let exceeded = ctrl.transition_stream(id, MsrpEvent::BeginReconnect);
    assert!(matches!(
        exceeded,
        Err(ReservationError::ReconnectLimitExceeded {
            attempts: 2,
            limit: 2,
            ..
        })
    ));
    Ok(())
}

#[test]
fn test_milan_redundant_pairing_and_degradation_audit() -> Result<(), String> {
    let mut ctrl =
        MsrpAdmissionController::new(LinkAdmissionConfig::default()).map_err(|e| e.to_string())?;
    let primary_id = make_stream_id(0x31, 1)?;
    let secondary_id = make_stream_id(0x32, 1)?;
    let mismatched_id = make_stream_id(0x33, 2)?;

    ctrl.register_stream(make_spec(
        primary_id,
        "主网母线",
        SrClass::ClassA,
        AafSampleRate::Hz48000,
        AafSampleFormat::Pcm24Bit,
        8,
        NetworkPlane::Primary,
        2_000_000,
    ))
    .map_err(|e| e.to_string())?;
    ctrl.register_stream(make_spec(
        secondary_id,
        "备网母线",
        SrClass::ClassA,
        AafSampleRate::Hz48000,
        AafSampleFormat::Pcm24Bit,
        8,
        NetworkPlane::Secondary,
        2_000_000,
    ))
    .map_err(|e| e.to_string())?;
    ctrl.register_stream(make_spec(
        mismatched_id,
        "备网格式不一致流",
        SrClass::ClassA,
        AafSampleRate::Hz96000,
        AafSampleFormat::Pcm24Bit,
        8,
        NetworkPlane::Secondary,
        2_000_000,
    ))
    .map_err(|e| e.to_string())?;

    let bad_pair = ctrl.register_redundant_pair(
        RedundantStreamPair {
            pair_id: "pair-bad".to_string(),
            primary_stream_id: primary_id,
            secondary_stream_id: mismatched_id,
        },
        0,
    );
    assert!(matches!(
        bad_pair,
        Err(ReservationError::RedundancyPairingError(_))
    ));

    ctrl.register_redundant_pair(
        RedundantStreamPair {
            pair_id: "pair-main".to_string(),
            primary_stream_id: primary_id,
            secondary_stream_id: secondary_id,
        },
        0,
    )
    .map_err(|e| e.to_string())?;

    assert!(matches!(
        ctrl.release_stream(primary_id),
        Err(ReservationError::RedundancyPairingError(_))
    ));

    for sid in [primary_id, secondary_id] {
        ctrl.transition_stream(sid, MsrpEvent::AttachListenerReady)
            .map_err(|e| e.to_string())?;
        ctrl.transition_stream(sid, MsrpEvent::ConfirmReservation)
            .map_err(|e| e.to_string())?;
    }

    let policy = GptpAuditPolicy::default();
    let clock = healthy_clock();
    let report_healthy = ctrl.build_audit_report(&clock, &policy);
    let pair_audit = report_healthy
        .redundant_pairs
        .get("pair-main")
        .ok_or_else(|| "缺少冗余配对审计记录".to_string())?;
    assert_eq!(pair_audit.health, RedundancyHealth::BothActive);
    assert_eq!(pair_audit.presentation_offset_delta_ns, 0);

    ctrl.transition_stream(secondary_id, MsrpEvent::LinkLost)
        .map_err(|e| e.to_string())?;
    let report_degraded = ctrl.build_audit_report(&clock, &policy);
    let degraded_audit = report_degraded
        .redundant_pairs
        .get("pair-main")
        .ok_or_else(|| "缺少降级配对审计记录".to_string())?;
    assert_eq!(degraded_audit.health, RedundancyHealth::DegradedPrimaryOnly);

    ctrl.transition_stream(primary_id, MsrpEvent::LinkLost)
        .map_err(|e| e.to_string())?;
    let report_down = ctrl.build_audit_report(&clock, &policy);
    let down_audit = report_down
        .redundant_pairs
        .get("pair-main")
        .ok_or_else(|| "缺少中断配对审计记录".to_string())?;
    assert_eq!(down_audit.health, RedundancyHealth::BothDown);

    ctrl.unregister_redundant_pair("pair-main")
        .map_err(|e| e.to_string())?;
    ctrl.release_stream(primary_id).map_err(|e| e.to_string())?;
    Ok(())
}

#[test]
fn test_gptp_lock_audit_presentation_time_and_deterministic_digest() -> Result<(), String> {
    let mut ctrl =
        MsrpAdmissionController::new(LinkAdmissionConfig::default()).map_err(|e| e.to_string())?;
    let id_ok = make_stream_id(0x41, 1)?;
    let id_low_offset = make_stream_id(0x42, 2)?;

    ctrl.register_stream(make_spec(
        id_ok,
        "正常偏移流",
        SrClass::ClassA,
        AafSampleRate::Hz48000,
        AafSampleFormat::Pcm24Bit,
        8,
        NetworkPlane::Primary,
        2_000_000,
    ))
    .map_err(|e| e.to_string())?;
    ctrl.register_stream(make_spec(
        id_low_offset,
        "欠载偏移流",
        SrClass::ClassA,
        AafSampleRate::Hz48000,
        AafSampleFormat::Pcm24Bit,
        8,
        NetworkPlane::Primary,
        1_000_000,
    ))
    .map_err(|e| e.to_string())?;

    let policy = GptpAuditPolicy::default();
    let ok_clock = healthy_clock();
    let r1 = ctrl.build_audit_report(&ok_clock, &policy);
    let r2 = ctrl.build_audit_report(&ok_clock, &policy);
    assert_eq!(r1.gptp_audit.health, GptpHealthLevel::LockedHealthy);
    assert!(r1.gptp_audit.issues.is_empty());
    assert_eq!(r1.presentation_time_issues.len(), 1);
    assert!(r1.presentation_time_issues.contains_key(&id_low_offset));
    assert_eq!(r1.fnv1a_64_digest, r2.fnv1a_64_digest);
    assert_eq!(r1.digest_hex, r2.digest_hex);
    assert_eq!(r1.digest_hex.len(), 16);

    let fault_clock = GptpClockStatus {
        domain_number: 1,
        grandmaster_id: 0,
        phase_offset_ns: 2_500,
        frequency_offset_ppb: 250,
        path_delay_ns: 1_200,
        as_capable: false,
        sync_locked: false,
        consecutive_missed_syncs: 4,
    };
    let r_fault = ctrl.build_audit_report(&fault_clock, &policy);
    assert_eq!(r_fault.gptp_audit.health, GptpHealthLevel::UnlockedFault);
    assert!(r_fault.gptp_audit.issues.len() >= 6);
    assert_ne!(r_fault.fnv1a_64_digest, r1.fnv1a_64_digest);

    assert_eq!(fnv1a_64_bytes(b""), 0xcbf29ce484222325);
    assert_eq!(fnv1a_64_bytes(b"milan"), fnv1a_64_bytes(b"milan"));
    assert_ne!(fnv1a_64_bytes(b"milan"), fnv1a_64_bytes(b"avb"));
    assert!(ctrl.stream(id_ok).is_some());
    assert_eq!(ctrl.streams().len(), 2);
    Ok(())
}
