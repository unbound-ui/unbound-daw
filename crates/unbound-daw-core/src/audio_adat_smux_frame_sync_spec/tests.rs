use super::{
    AdatPhysicalFrame, AdatSampleRate, AdatSpecError, ClockFamily, DiagnosticSeverity, SmuxMode,
    SyncPolicy, SyncRecoveryMachine, SyncState, UserBits, decode_nrzi, encode_nrzi,
    find_sync_offset, fold_logical_samples, frame_bit_count, map_logical_to_physical,
    map_physical_to_logical, physical_channel_count, unfold_physical_frame,
    validate_rate_transition,
};

fn build_sample_frame() -> AdatPhysicalFrame {
    let user = UserBits {
        timecode_active: true,
        midi_data_active: false,
        word_clock_locked: true,
        varispeed_active: false,
    };
    let samples = [0, 1, -1, 123_456, -654_321, 8_388_607, -8_388_608, 42_424];
    match AdatPhysicalFrame::new(user, samples) {
        Ok(frame) => frame,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            AdatPhysicalFrame {
                user_bits: UserBits::default(),
                samples: [0; 8],
            }
        }
    }
}

fn rotate_bits_right(bits: &[u8; 32], shift: usize) -> [u8; 32] {
    let mut out = [0u8; 32];
    for idx in 0..256 {
        let byte_idx = idx / 8;
        let bit_in_byte = 7 - (idx % 8);
        let is_one = ((bits[byte_idx] >> bit_in_byte) & 1) != 0;
        if is_one {
            let dst = (idx + shift) % 256;
            let dst_byte = dst / 8;
            let dst_bit = 7 - (dst % 8);
            out[dst_byte] |= 1u8 << dst_bit;
        }
    }
    out
}

#[test]
fn frame_geometry_and_rate_mode_mapping() {
    assert_eq!(frame_bit_count(), 256);
    assert_eq!(physical_channel_count(), 8);

    assert_eq!(AdatSampleRate::Rate44100.expected_mode(), SmuxMode::Base1x);
    assert_eq!(AdatSampleRate::Rate48000.expected_mode(), SmuxMode::Base1x);
    assert_eq!(AdatSampleRate::Rate88200.expected_mode(), SmuxMode::Smux2);
    assert_eq!(AdatSampleRate::Rate96000.expected_mode(), SmuxMode::Smux2);
    assert_eq!(AdatSampleRate::Rate176400.expected_mode(), SmuxMode::Smux4);
    assert_eq!(AdatSampleRate::Rate192000.expected_mode(), SmuxMode::Smux4);

    assert_eq!(
        AdatSampleRate::from_hz(96_000),
        Ok(AdatSampleRate::Rate96000)
    );
    assert_eq!(
        AdatSampleRate::from_hz(64_000),
        Err(AdatSpecError::UnsupportedSampleRate { hz: 64_000 })
    );
    assert_eq!(
        AdatSampleRate::Rate44100.clock_family(),
        ClockFamily::Family44k
    );
    assert_eq!(
        AdatSampleRate::Rate192000.clock_family(),
        ClockFamily::Family48k
    );
}

#[test]
fn smux_fold_and_unfold_roundtrip() {
    let user = UserBits {
        timecode_active: false,
        midi_data_active: true,
        word_clock_locked: true,
        varispeed_active: true,
    };

    let base_inputs = vec![
        vec![10],
        vec![-20],
        vec![30],
        vec![-40],
        vec![50],
        vec![-60],
        vec![70],
        vec![-80],
    ];
    let base_frame = fold_logical_samples(SmuxMode::Base1x, user, &base_inputs);
    assert!(base_frame.is_ok());
    if let Ok(frame) = base_frame {
        assert_eq!(unfold_physical_frame(SmuxMode::Base1x, &frame), base_inputs);
    }

    let smux2_inputs = vec![
        vec![100, 101],
        vec![-200, -201],
        vec![300, 301],
        vec![-400, -401],
    ];
    let smux2_frame = fold_logical_samples(SmuxMode::Smux2, user, &smux2_inputs);
    assert!(smux2_frame.is_ok());
    if let Ok(frame) = smux2_frame {
        assert_eq!(frame.samples, [100, 101, -200, -201, 300, 301, -400, -401]);
        assert_eq!(unfold_physical_frame(SmuxMode::Smux2, &frame), smux2_inputs);
    }

    let smux4_inputs = vec![vec![1, 2, 3, 4], vec![-1, -2, -3, -4]];
    let smux4_frame = fold_logical_samples(SmuxMode::Smux4, user, &smux4_inputs);
    assert!(smux4_frame.is_ok());
    if let Ok(frame) = smux4_frame {
        assert_eq!(frame.samples, [1, 2, 3, 4, -1, -2, -3, -4]);
        assert_eq!(unfold_physical_frame(SmuxMode::Smux4, &frame), smux4_inputs);
    }
}

#[test]
fn channel_mapping_and_bounds_checks() {
    assert_eq!(map_logical_to_physical(SmuxMode::Base1x, 7), Ok(vec![7]));
    assert_eq!(map_logical_to_physical(SmuxMode::Smux2, 2), Ok(vec![4, 5]));
    assert_eq!(
        map_logical_to_physical(SmuxMode::Smux4, 1),
        Ok(vec![4, 5, 6, 7])
    );
    assert_eq!(
        map_logical_to_physical(SmuxMode::Smux4, 2),
        Err(AdatSpecError::LogicalChannelOutOfBounds {
            channel: 2,
            max_exclusive: 2,
            mode: SmuxMode::Smux4,
        })
    );

    let inv = map_physical_to_logical(SmuxMode::Smux2, 5);
    assert!(inv.is_ok());
    if let Ok(mapping) = inv {
        assert_eq!(mapping.logical_channel, 2);
        assert_eq!(mapping.sample_offset, 1);
        assert_eq!(mapping.physical_channel, 5);
    }
    assert_eq!(
        map_physical_to_logical(SmuxMode::Base1x, 8),
        Err(AdatSpecError::PhysicalChannelOutOfBounds {
            channel: 8,
            max_exclusive: 8,
        })
    );
}

#[test]
fn raw_frame_256bit_and_nrzi_roundtrip() {
    let frame = build_sample_frame();
    let raw = frame.encode_raw_bits();
    assert_eq!(find_sync_offset(&raw), Some(0));

    let decoded = AdatPhysicalFrame::decode_raw_bits(&raw);
    assert_eq!(decoded, Ok(frame));

    let (nrzi_low, end_low) = encode_nrzi(&raw, false);
    let (round_low, decoded_end_low) = decode_nrzi(&nrzi_low, false);
    assert_eq!(round_low, raw);
    assert_eq!(end_low, decoded_end_low);

    let (nrzi_high, end_high) = encode_nrzi(&raw, true);
    let (round_high, decoded_end_high) = decode_nrzi(&nrzi_high, true);
    assert_eq!(round_high, raw);
    assert_eq!(end_high, decoded_end_high);
}

#[test]
fn sample_rate_transition_and_range_validation() {
    assert_eq!(
        validate_rate_transition(
            AdatSampleRate::Rate48000,
            SmuxMode::Base1x,
            AdatSampleRate::Rate96000,
            SmuxMode::Smux2,
            false
        ),
        Ok(())
    );
    assert_eq!(
        validate_rate_transition(
            AdatSampleRate::Rate48000,
            SmuxMode::Base1x,
            AdatSampleRate::Rate88200,
            SmuxMode::Smux2,
            false
        ),
        Err(AdatSpecError::ClockFamilySwitchRejected {
            from_hz: 48_000,
            to_hz: 88_200,
        })
    );
    assert_eq!(
        validate_rate_transition(
            AdatSampleRate::Rate48000,
            SmuxMode::Base1x,
            AdatSampleRate::Rate88200,
            SmuxMode::Smux2,
            true
        ),
        Ok(())
    );
    assert_eq!(
        AdatPhysicalFrame::new(UserBits::default(), [8_388_608, 0, 0, 0, 0, 0, 0, 0]),
        Err(AdatSpecError::SampleValueOutOfRange {
            channel: 0,
            value: 8_388_608,
        })
    );
}

#[test]
fn sync_loss_slip_recovery_and_diagnostic_report() {
    let policy = SyncPolicy {
        lock_threshold: 2,
        loss_threshold: 2,
        recover_threshold: 2,
        max_allowed_slip_bits: 4,
    };
    let created = SyncRecoveryMachine::new(AdatSampleRate::Rate48000, SmuxMode::Base1x, policy);
    assert!(created.is_ok());
    let mut machine = match created {
        Ok(m) => m,
        Err(_) => return,
    };

    let frame = build_sample_frame();
    let raw = frame.encode_raw_bits();

    assert_eq!(machine.state(), SyncState::Unlocked);
    assert!(machine.ingest_raw_frame(&raw).is_ok());
    assert_eq!(machine.state(), SyncState::Acquiring);
    assert!(machine.ingest_raw_frame(&raw).is_ok());
    assert_eq!(machine.state(), SyncState::Locked);

    let slipped = rotate_bits_right(&raw, 6);
    assert_eq!(
        machine.ingest_raw_frame(&slipped),
        Err(AdatSpecError::FrameSlipDetected { offset_bits: 6 })
    );
    assert_eq!(machine.state(), SyncState::Locked);

    let bad_sync = [0xFFu8; 32];
    assert!(machine.ingest_raw_frame(&bad_sync).is_err());
    assert_eq!(machine.state(), SyncState::SyncLoss);

    let loss_report = machine.diagnostic_report();
    assert!(loss_report.has_error());
    assert!(loss_report.render_text().contains("同步丢失"));
    assert!(loss_report.render_text().contains("帧滑移"));

    let (nrzi, _) = encode_nrzi(&raw, false);
    let (res1, _) = machine.ingest_nrzi_frame(&nrzi, false);
    assert!(res1.is_ok());
    assert_eq!(machine.state(), SyncState::Recovering);
    let (res2, _) = machine.ingest_nrzi_frame(&nrzi, false);
    assert!(res2.is_ok());
    assert_eq!(machine.state(), SyncState::Locked);

    let snap = machine.snapshot();
    assert_eq!(snap.state_label, "已锁定");
    assert_eq!(snap.metrics.get("slip_events"), Some(&"1".to_string()));
    assert_eq!(snap.metrics.get("loss_events"), Some(&"1".to_string()));
    assert!(snap.active_flags.contains("帧同步稳定"));
    assert!(snap.active_flags.contains("字时钟已锁定"));

    let report = machine.diagnostic_report();
    assert!(
        report
            .entries
            .iter()
            .any(|e| e.code == "SYNC_STATE" && e.severity == DiagnosticSeverity::Info)
    );
}
