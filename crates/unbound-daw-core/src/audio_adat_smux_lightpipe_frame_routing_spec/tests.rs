use super::{
    AdatError, AdatFrame, AdatPortMonitor, AdatRoutingMatrix, FrameErrorKind, PortSyncState,
    RouteDirection, SampleRate, SmuxMode, UserBits, audit_links, detect_smux_phase_drift,
    frame_bits_len, frame_bytes_len, max_sample_24bit, min_sample_24bit, nrzi_encode,
    pack_single_frame, pack_smux2_frame, pack_smux4_frame, physical_channel_count,
    unpack_single_frame, unpack_smux2_frame, unpack_smux4_frame, validate_smux_phase,
    verify_nrzi_integrity,
};

#[test]
fn frame_geometry_and_roundtrip_bits_bytes_nrzi() {
    assert_eq!(frame_bits_len(), 256);
    assert_eq!(frame_bytes_len(), 32);
    assert_eq!(physical_channel_count(), 8);

    let user_bits = UserBits {
        timecode_flag: true,
        reserved: false,
        midi_status: true,
        varispeed_sync: true,
    };
    let samples = [
        min_sample_24bit(),
        max_sample_24bit(),
        0,
        -1,
        1,
        0x12_34_56,
        -0x0A_BC_DE,
        0x55_AA_00,
    ];
    let frame = AdatFrame::new(user_bits, samples).ok();
    assert!(frame.is_some());
    let Some(frame) = frame else { return };

    let bits = frame.encode_bits().ok();
    assert!(bits.is_some());
    let Some(bits) = bits else { return };

    let decoded_bits = AdatFrame::decode_bits(&bits).ok();
    assert_eq!(decoded_bits, Some(frame));

    let bytes = frame.encode_bytes().ok();
    assert!(bytes.is_some());
    let Some(bytes) = bytes else { return };
    let decoded_bytes = AdatFrame::decode_bytes(&bytes).ok();
    assert_eq!(decoded_bytes, Some(frame));

    let nrzi = frame.encode_nrzi(false).ok();
    assert!(nrzi.is_some());
    let Some(nrzi) = nrzi else { return };
    let decoded_nrzi = AdatFrame::decode_nrzi(&nrzi, false).ok();
    assert_eq!(decoded_nrzi, Some(frame));

    let nrzi_high = frame.encode_nrzi(true).ok();
    assert!(nrzi_high.is_some());
    let Some(nrzi_high) = nrzi_high else { return };
    assert_eq!(AdatFrame::decode_nrzi(&nrzi_high, true).ok(), Some(frame));
}

#[test]
fn frame_corruption_detection_and_chinese_errors() {
    let user_bits = UserBits::from_raw(0x0A).ok();
    assert!(user_bits.is_some());
    let Some(user_bits) = user_bits else { return };
    let frame = AdatFrame::new(user_bits, [0; 8]).ok();
    assert!(frame.is_some());
    let Some(frame) = frame else { return };

    let bits = frame.encode_bits().ok();
    assert!(bits.is_some());
    let Some(bits) = bits else { return };

    let mut bad_sync = bits;
    bad_sync[3] = true;
    let err = AdatFrame::decode_bits(&bad_sync).err();
    assert!(matches!(err, Some(AdatError::InvalidFrameSync { .. })));
    if let Some(e) = err {
        assert!(e.to_string().contains("同步字"));
    }

    let mut bad_start = bits;
    bad_start[10] = false;
    let err = AdatFrame::decode_bits(&bad_start).err();
    assert!(matches!(err, Some(AdatError::InvalidStartBit { .. })));
    if let Some(e) = err {
        assert!(e.to_string().contains("起始位"));
    }

    let mut bad_user_stuff = bits;
    bad_user_stuff[15] = false;
    let err = AdatFrame::decode_bits(&bad_user_stuff).err();
    assert!(matches!(err, Some(AdatError::UserStuffBitViolation { .. })));
    if let Some(e) = err {
        assert!(e.to_string().contains("填充位"));
    }

    let mut bad_ch_stuff = bits;
    bad_ch_stuff[16 + 4] = false;
    let err = AdatFrame::decode_bits(&bad_ch_stuff).err();
    assert!(matches!(
        err,
        Some(AdatError::StuffBitViolation {
            channel: 0,
            nibble_index: 0,
            ..
        })
    ));
    if let Some(e) = err {
        assert!(e.to_string().contains("通道 0"));
    }

    let bad_nrzi = nrzi_encode(&[false; 256], false);
    let err = verify_nrzi_integrity(&bad_nrzi, 14).err();
    assert!(matches!(
        err,
        Some(AdatError::NrziRunLengthViolation { .. })
    ));
    if let Some(e) = err {
        assert!(e.to_string().contains("NRZI"));
    }

    let err = AdatFrame::new(user_bits, [max_sample_24bit() + 1, 0, 0, 0, 0, 0, 0, 0]).err();
    assert!(matches!(err, Some(AdatError::SampleOutOfRange24Bit { .. })));
    if let Some(e) = err {
        assert!(e.to_string().contains("24-bit"));
    }

    let err = UserBits::from_raw(0x10).err();
    assert!(matches!(err, Some(AdatError::InvalidUserBits(0x10))));
    if let Some(e) = err {
        assert!(e.to_string().contains("用户位"));
    }
}

#[test]
fn smux_single_2_4_roundtrip_and_rate_checks() {
    let ub = UserBits::from_raw(0x05).ok();
    assert!(ub.is_some());
    let Some(ub) = ub else { return };

    let single_samples = [10, -20, 30, -40, 50, -60, 70, -80];
    let f1 = pack_single_frame(SampleRate::Hz48000, ub, &single_samples).ok();
    assert!(f1.is_some());
    let Some(f1) = f1 else { return };
    assert_eq!(
        unpack_single_frame(SampleRate::Hz48000, &f1).ok(),
        Some(single_samples)
    );

    let even = [100, 200, 300, 400];
    let odd = [-101, -202, -303, -404];
    let f2 = pack_smux2_frame(SampleRate::Hz96000, ub, &even, &odd).ok();
    assert!(f2.is_some());
    let Some(f2) = f2 else { return };
    assert_eq!(f2.samples, [100, -101, 200, -202, 300, -303, 400, -404]);
    assert_eq!(
        unpack_smux2_frame(SampleRate::Hz96000, &f2).ok(),
        Some((even, odd))
    );

    let quads = [[11, 12, 13, 14], [-21, -22, -23, -24]];
    let f4 = pack_smux4_frame(SampleRate::Hz192000, ub, &quads).ok();
    assert!(f4.is_some());
    let Some(f4) = f4 else { return };
    assert_eq!(f4.samples, [11, 12, 13, 14, -21, -22, -23, -24]);
    assert_eq!(
        unpack_smux4_frame(SampleRate::Hz192000, &f4).ok(),
        Some(quads)
    );

    assert!(pack_smux2_frame(SampleRate::Hz48000, ub, &even, &odd).is_err());
    assert!(pack_smux4_frame(SampleRate::Hz96000, ub, &quads).is_err());
    let err = SampleRate::from_hz(32_000).err();
    assert!(matches!(err, Some(AdatError::InvalidSampleRate(32_000))));
    if let Some(e) = err {
        assert!(e.to_string().contains("采样率"));
    }

    assert_eq!(
        SmuxMode::Single.slots_for_logical_channel(7).ok(),
        Some(vec![7])
    );
    assert_eq!(
        SmuxMode::Smux2.slots_for_logical_channel(2).ok(),
        Some(vec![4, 5])
    );
    assert_eq!(
        SmuxMode::Smux4.slots_for_logical_channel(1).ok(),
        Some(vec![4, 5, 6, 7])
    );
    assert!(SmuxMode::Smux4.slots_for_logical_channel(2).is_err());
}

#[test]
fn smux_phase_drift_detection() {
    let aligned = detect_smux_phase_drift(SmuxMode::Smux2, 0, 0).ok();
    assert!(aligned.is_some());
    if let Some(r) = aligned {
        assert!(r.aligned);
        assert_eq!(r.drift_slots, 0);
    }

    let drifted = detect_smux_phase_drift(SmuxMode::Smux4, 1, 3).ok();
    assert!(drifted.is_some());
    if let Some(r) = drifted {
        assert!(!r.aligned);
        assert_eq!(r.drift_slots, 2);
    }

    let err = validate_smux_phase(SmuxMode::Smux4, 0, 0, 2).err();
    assert!(matches!(
        err,
        Some(AdatError::SmuxPhaseDrift {
            logical_channel: 0,
            expected_phase: 0,
            observed_phase: 2
        })
    ));
    if let Some(e) = err {
        assert!(e.to_string().contains("相位漂移"));
    }
}

#[test]
fn multi_port_routing_conflicts_and_dynamic_rate_switch() {
    let matrix = AdatRoutingMatrix::new(4, SampleRate::Hz48000).ok();
    assert!(matrix.is_some());
    let Some(mut matrix) = matrix else { return };
    assert_eq!(matrix.total_logical_channels(), 32);

    let mapped_in = matrix.auto_map_linear(RouteDirection::Input, 0).ok();
    assert!(mapped_in.is_some());
    assert_eq!(matrix.routes(RouteDirection::Input).len(), 32);

    let ep_conflict = matrix.assign_route(RouteDirection::Input, 0, 0, 99).err();
    assert!(matches!(
        ep_conflict,
        Some(AdatError::RouteEndpointConflict { .. })
    ));

    assert!(matrix.remove_route(RouteDirection::Input, 8).is_ok());
    let bus_conflict = matrix.assign_route(RouteDirection::Input, 1, 0, 0).err();
    assert!(matches!(
        bus_conflict,
        Some(AdatError::RouteBusConflict { .. })
    ));
    assert!(matrix.assign_route(RouteDirection::Input, 1, 0, 8).is_ok());

    let plan_2x = matrix.apply_sample_rate_switch(SampleRate::Hz96000);
    assert_eq!(plan_2x.capacity_before, 32);
    assert_eq!(plan_2x.capacity_after, 16);
    assert_eq!(plan_2x.preserved_input_buses.len(), 16);
    assert_eq!(plan_2x.dropped_input_buses.len(), 16);
    assert_eq!(matrix.routes(RouteDirection::Input).len(), 16);

    let plan_4x = matrix.apply_sample_rate_switch(SampleRate::Hz192000);
    assert_eq!(plan_4x.capacity_before, 16);
    assert_eq!(plan_4x.capacity_after, 8);
    assert_eq!(plan_4x.preserved_input_buses.len(), 8);
    assert_eq!(plan_4x.dropped_input_buses.len(), 8);
    assert_eq!(matrix.routes(RouteDirection::Input).len(), 8);

    let bad_ports = AdatRoutingMatrix::new(0, SampleRate::Hz48000).err();
    assert!(matches!(
        bad_ports,
        Some(AdatError::PortCountOutOfRange { count: 0 })
    ));
}

#[test]
fn link_sync_state_machine_and_health_audit() {
    let mut m0 = AdatPortMonitor::new(0, SmuxMode::Smux2);
    let mut m1 = AdatPortMonitor::new(1, SmuxMode::Smux2);

    assert_eq!(m0.snapshot().state, PortSyncState::NoLight);
    m0.on_signal_detected();
    m1.on_signal_detected();
    assert_eq!(m0.snapshot().state, PortSyncState::SyncUnlocked);

    for _ in 0..4 {
        m0.on_frame_result(true, SmuxMode::Smux2, None);
        m1.on_frame_result(true, SmuxMode::Smux2, None);
    }
    let healthy_report = audit_links(&[m0.clone(), m1.clone()]);
    assert!(healthy_report.healthy);
    assert_eq!(healthy_report.locked_ports, 2);
    assert_eq!(healthy_report.total_errors, 0);
    assert!(healthy_report.summary_zh.contains("健康"));

    m1.set_sample_offset(3);
    m1.on_frame_result(false, SmuxMode::Smux2, Some(FrameErrorKind::StuffBitError));
    m0.on_frame_result(true, SmuxMode::Smux4, None);

    let degraded = audit_links(&[m0, m1]);
    assert!(!degraded.healthy);
    assert_eq!(degraded.mismatch_ports, 1);
    assert_eq!(degraded.unlocked_ports, 1);
    assert_eq!(degraded.max_sample_offset_delta, 3);
    assert_eq!(degraded.total_errors, 1);
    assert!(degraded.summary_zh.contains("存在异常"));
}
