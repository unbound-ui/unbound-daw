use super::*;

fn sample_descriptor(
    unique_id: u16,
    mac_last: u8,
    traffic_class: AvbTrafficClass,
    sample_rate_hz: u32,
    channels: u16,
    format: AvtpStreamFormat,
    rank_emergency: bool,
) -> SrpStreamDescriptor {
    SrpStreamDescriptor {
        stream_id: AvbStreamId::new([0x00, 0x1B, 0x21, 0xAA, 0xBB, 0xCC], unique_id),
        dest_mac: [0x91, 0xE0, 0xF0, 0x00, 0xFE, mac_last],
        vlan_id: traffic_class.default_vlan_id(),
        traffic_class,
        sample_rate_hz,
        channels,
        format,
        rank_emergency,
        max_hops: traffic_class.max_hops(),
        overhead_bytes: SrpStreamDescriptor::default_overhead_bytes(),
    }
}

#[test]
fn traffic_class_constants_match_ieee_8021ba() {
    assert_eq!(AvbTrafficClass::ClassA.observation_interval_us(), 125);
    assert_eq!(AvbTrafficClass::ClassA.max_transit_time_us(), 2_000);
    assert_eq!(AvbTrafficClass::ClassA.default_pcp(), 3);
    assert_eq!(AvbTrafficClass::ClassA.frames_per_second(), 8_000);
    assert_eq!(AvbTrafficClass::ClassA.max_hops(), 7);

    assert_eq!(AvbTrafficClass::ClassB.observation_interval_us(), 250);
    assert_eq!(AvbTrafficClass::ClassB.max_transit_time_us(), 50_000);
    assert_eq!(AvbTrafficClass::ClassB.default_pcp(), 2);
    assert_eq!(AvbTrafficClass::ClassB.frames_per_second(), 4_000);
    assert_eq!(AvbTrafficClass::ClassB.max_hops(), 7);
}

#[test]
fn stream_id_roundtrip() {
    let mac = [0x00, 0x1B, 0x21, 0x3C, 0x4D, 0x5E];
    let id = AvbStreamId::new(mac, 0x0102);
    assert_eq!(id.mac_bytes(), mac);
    assert_eq!(id.unique_id(), 0x0102);
    assert_eq!(AvbStreamId::from_u64(id.as_u64()), id);
    assert_eq!(format!("{}", id), "001B213C4D5E0102");
}

#[test]
fn bandwidth_math_for_48k_8ch_pcm24_class_a() {
    let desc = sample_descriptor(
        1,
        1,
        AvbTrafficClass::ClassA,
        48_000,
        8,
        AvtpStreamFormat::Pcm24,
        false,
    );
    assert_eq!(desc.samples_per_interval(), Ok(6));
    assert_eq!(desc.payload_bytes_per_frame(), Ok(144));
    assert_eq!(desc.wire_bytes_per_frame(), Ok(228));
    assert_eq!(desc.required_bandwidth_bps(), Ok(14_592_000));
    assert_eq!(desc.required_idle_slope_bps(), Ok(14_592_000));
}

#[test]
fn payload_exceeds_mtu_for_96k_16ch_float32_class_b() {
    let desc = sample_descriptor(
        2,
        2,
        AvbTrafficClass::ClassB,
        96_000,
        16,
        AvtpStreamFormat::Float32,
        false,
    );
    assert_eq!(desc.samples_per_interval(), Ok(24));
    assert_eq!(
        desc.payload_bytes_per_frame(),
        Err(AvbReservationError::PayloadExceedsMtu {
            payload_bytes: 1_536,
            mtu_bytes: 1_500
        })
    );
    assert!(matches!(
        desc.validate(),
        Err(AvbReservationError::PayloadExceedsMtu {
            payload_bytes: 1_536,
            mtu_bytes: 1_500
        })
    ));
}

#[test]
fn descriptor_validation_rejects_invalid_fields() {
    let mut d = sample_descriptor(
        1,
        1,
        AvbTrafficClass::ClassA,
        48_000,
        2,
        AvtpStreamFormat::Pcm24,
        false,
    );
    d.sample_rate_hz = 32_000;
    assert!(matches!(
        d.validate(),
        Err(AvbReservationError::InvalidSampleRate {
            sample_rate_hz: 32_000
        })
    ));

    d.sample_rate_hz = 48_000;
    d.channels = 0;
    assert!(matches!(
        d.validate(),
        Err(AvbReservationError::InvalidChannelCount { channels: 0 })
    ));

    d.channels = 2;
    d.vlan_id = 0;
    assert!(matches!(
        d.validate(),
        Err(AvbReservationError::InvalidVlanId { vlan_id: 0 })
    ));

    d.vlan_id = 2;
    d.dest_mac = [0x00, 0x11, 0x22, 0x33, 0x44, 0x55];
    assert!(matches!(
        d.validate(),
        Err(AvbReservationError::InvalidDestinationMac { .. })
    ));

    d.dest_mac = [0x91, 0xE0, 0xF0, 0x00, 0xFE, 0x01];
    d.max_hops = 8;
    assert!(matches!(
        d.validate(),
        Err(AvbReservationError::InvalidHopCount {
            hops: 8,
            max_hops: 7
        })
    ));

    d.max_hops = 7;
    d.overhead_bytes = 20;
    assert!(matches!(
        d.validate(),
        Err(AvbReservationError::InvalidOverheadBytes { overhead_bytes: 20 })
    ));
}

#[test]
fn reserve_release_and_duplicate_checks() {
    let mut port = AvbPortBudget::new("eth0", AvbLinkSpeedMbps::Gigabit1000, true, 50_000);
    let desc = sample_descriptor(
        10,
        10,
        AvbTrafficClass::ClassA,
        48_000,
        8,
        AvtpStreamFormat::Pcm24,
        false,
    );
    let rec = port.reserve_stream(desc.clone(), 3);
    assert!(rec.is_ok());

    let dup_id = port.reserve_stream(desc.clone(), 3);
    assert!(matches!(
        dup_id,
        Err(AvbReservationError::SrpRejected {
            code: SrpFailureCode::StreamIdAlreadyInUse,
            ..
        })
    ));

    let mut same_mac = desc.clone();
    same_mac.stream_id = AvbStreamId::new([0x00, 0x1B, 0x21, 0xAA, 0xBB, 0xCC], 11);
    let dup_mac = port.reserve_stream(same_mac, 3);
    assert!(matches!(
        dup_mac,
        Err(AvbReservationError::SrpRejected {
            code: SrpFailureCode::StreamDestinationAddressAlreadyInUse,
            ..
        })
    ));

    assert_eq!(port.reserved_bps_total(), 14_592_000);
    let released = port.release_stream(desc.stream_id);
    assert!(released.is_ok());
    assert_eq!(port.reserved_bps_total(), 0);
    assert!(matches!(
        port.release_stream(desc.stream_id),
        Err(AvbReservationError::StreamNotFound { .. })
    ));
}

#[test]
fn non_avb_port_and_excess_latency_rejected() {
    let mut non_avb = AvbPortBudget::new("eth1", AvbLinkSpeedMbps::Gigabit1000, false, 50_000);
    let desc = sample_descriptor(
        20,
        20,
        AvbTrafficClass::ClassA,
        48_000,
        4,
        AvtpStreamFormat::Pcm24,
        false,
    );
    let res = non_avb.reserve_stream(desc.clone(), 1);
    assert!(matches!(
        res,
        Err(AvbReservationError::SrpRejected {
            code: SrpFailureCode::EgressPortNotAvbCapable,
            ..
        })
    ));

    let mut slow_hop = AvbPortBudget::new("eth2", AvbLinkSpeedMbps::Gigabit1000, true, 1_500_000);
    let res_lat = slow_hop.reserve_stream(desc, 2);
    assert!(matches!(
        res_lat,
        Err(AvbReservationError::SrpRejected {
            code: SrpFailureCode::ReportedLatencyExceedsMax,
            ..
        })
    ));
}

#[test]
fn emergency_stream_preempts_non_emergency_stream() {
    let base = AvbPortBudget::new("eth3", AvbLinkSpeedMbps::FastEthernet100, true, 50_000);
    let mut port = match base.with_limits(75, 50, 25) {
        Ok(p) => p,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };

    let normal_1 = sample_descriptor(
        31,
        31,
        AvbTrafficClass::ClassA,
        48_000,
        16,
        AvtpStreamFormat::Pcm24,
        false,
    );
    let normal_2 = sample_descriptor(
        32,
        32,
        AvbTrafficClass::ClassA,
        48_000,
        16,
        AvtpStreamFormat::Pcm24,
        false,
    );
    assert!(port.reserve_stream(normal_1.clone(), 2).is_ok());
    assert!(port.reserve_stream(normal_2.clone(), 2).is_ok());

    let emergency = sample_descriptor(
        33,
        33,
        AvbTrafficClass::ClassA,
        48_000,
        16,
        AvtpStreamFormat::Pcm24,
        true,
    );
    assert!(port.reserve_stream(emergency.clone(), 2).is_ok());

    let n1_active = port.get_stream(normal_1.stream_id).map(|r| r.active);
    let n2_active = port.get_stream(normal_2.stream_id).map(|r| r.active);
    let em_active = port.get_stream(emergency.stream_id).map(|r| r.active);
    assert_eq!(em_active, Some(true));
    assert!(n1_active == Some(false) || n2_active == Some(false));
}

#[test]
fn listener_state_and_presentation_time_plan() {
    let mut port = AvbPortBudget::new("eth4", AvbLinkSpeedMbps::Gigabit1000, true, 100_000);
    let desc = sample_descriptor(
        40,
        40,
        AvbTrafficClass::ClassA,
        48_000,
        8,
        AvtpStreamFormat::Pcm24,
        false,
    );
    assert!(port.reserve_stream(desc.clone(), 4).is_ok());

    assert!(matches!(
        port.register_listener(desc.stream_id, "   ", SrpListenerState::Ready),
        Err(AvbReservationError::EmptyListenerId)
    ));
    assert!(
        port.register_listener(desc.stream_id, "rx-stage-left", SrpListenerState::Ready)
            .is_ok()
    );
    assert_eq!(
        port.get_stream(desc.stream_id)
            .and_then(|r| r.listener_states.get("rx-stage-left").copied()),
        Some(SrpListenerState::Ready)
    );

    let plan = match port.plan_presentation_time_ns(desc.stream_id, 250_000, 150_000, 100_000) {
        Ok(p) => p,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert!(plan.within_class_budget);
    assert_eq!(
        plan.offset_ns,
        plan.accumulated_latency_ns + 250_000 + 150_000 + 100_000
    );
    assert!(plan.offset_samples > 0);
}

#[test]
fn audit_snapshot_reports_cbs_slopes_and_sorted_ids() {
    let mut port = AvbPortBudget::new("eth5", AvbLinkSpeedMbps::Gigabit1000, true, 50_000);
    let a1 = sample_descriptor(
        102,
        102,
        AvbTrafficClass::ClassA,
        48_000,
        4,
        AvtpStreamFormat::Pcm24,
        false,
    );
    let a2 = sample_descriptor(
        101,
        101,
        AvbTrafficClass::ClassA,
        48_000,
        4,
        AvtpStreamFormat::Pcm24,
        false,
    );
    let b1 = sample_descriptor(
        201,
        201,
        AvbTrafficClass::ClassB,
        48_000,
        8,
        AvtpStreamFormat::Pcm24,
        false,
    );
    assert!(port.reserve_stream(a1.clone(), 2).is_ok());
    assert!(port.reserve_stream(a2.clone(), 2).is_ok());
    assert!(port.reserve_stream(b1.clone(), 2).is_ok());

    let snap = port.audit_snapshot();
    assert_eq!(snap.active_stream_count, 3);
    assert_eq!(snap.class_a_stream_ids.len(), 2);
    assert_eq!(snap.class_b_stream_ids.len(), 1);
    let first_a = snap.class_a_stream_ids.iter().next().copied();
    assert_eq!(first_a, Some(a2.stream_id.as_u64()));
    assert_eq!(
        snap.cbs_idle_slope_class_a_bps + snap.cbs_idle_slope_class_b_bps,
        snap.reserved_total_bps
    );
    assert!(snap.cbs_send_slope_class_a_bps < 0);
    assert!(snap.cbs_send_slope_class_b_bps < 0);
}

#[test]
fn error_messages_are_chinese() {
    let err = AvbReservationError::InvalidSampleRate {
        sample_rate_hz: 11_025,
    };
    assert!(err.to_string().contains("不支持的音频采样率"));
    let rej = AvbReservationError::SrpRejected {
        code: SrpFailureCode::InsufficientBandwidth,
        detail: "测试详情".to_owned(),
    };
    assert!(rej.to_string().contains("SRP预留被拒绝"));
}
