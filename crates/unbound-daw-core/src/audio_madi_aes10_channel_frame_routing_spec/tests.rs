use super::{
    MadiChannelMode, MadiClockEvent, MadiClockState, MadiError, MadiFrame, MadiFrameMode,
    MadiLinkRole, MadiPortEndpoint, MadiPortKind, MadiPortState, MadiRoutingMatrix, MadiSampleRate,
    MadiSampleWord, MadiStatusBits, audio_24bit_bounds, calculate_channel_capacity,
    decode_4b5b_symbol, decode_nrzi, encode_4b5b_nibble, encode_nrzi, map_physical_slot_to_smux,
    map_smux_to_physical_slot, sync_jk_pattern,
};

fn build_sample_words(count: usize) -> Vec<MadiSampleWord> {
    let mut words = Vec::with_capacity(count);
    for ch in 0..count {
        let audio = if ch % 2 == 0 {
            (ch as i32) * 1024
        } else {
            -((ch as i32) * 2048 + 1)
        };
        let status = MadiStatusBits {
            active: true,
            valid: ch % 3 != 0,
            user: ch % 5 == 0,
            channel_status: ch % 4 == 0,
        };
        words.push(MadiSampleWord {
            audio_24bit: audio,
            status,
        });
    }
    words
}

#[test]
fn roundtrip_4b5b_and_nrzi() {
    for nibble in 0u8..=15u8 {
        let sym = encode_4b5b_nibble(nibble);
        let decoded = decode_4b5b_symbol(sym, nibble as usize);
        assert_eq!(decoded, Ok(nibble));
    }
    assert!(matches!(
        decode_4b5b_symbol(0b00000, 3),
        Err(MadiError::InvalidSymbol5b {
            symbol: 0b00000,
            position: 3
        })
    ));

    let bits = vec![true, false, false, true, true, false, true, false, true];
    let encoded_false = encode_nrzi(&bits, false);
    assert_eq!(decode_nrzi(&encoded_false, false), bits);
    let encoded_true = encode_nrzi(&bits, true);
    assert_eq!(decode_nrzi(&encoded_true, true), bits);
}

#[test]
fn frame_roundtrip_56_and_64_channels() {
    assert_eq!(MadiSampleRate::Rate48k.hz(), 48_000);
    assert_eq!(MadiSampleRate::Rate96k.hz(), 96_000);
    assert_eq!(MadiSampleRate::Rate192k.hz(), 192_000);

    for mode in [MadiChannelMode::Channels56, MadiChannelMode::Channels64] {
        let count = mode.base_channel_count();
        let words = build_sample_words(count);
        let frame = MadiFrame::new(
            mode,
            MadiSampleRate::Rate48k,
            MadiFrameMode::Legacy48k,
            42,
            words.clone(),
        );
        assert!(frame.is_ok());
        if let Ok(built) = frame {
            let wire = built.encode_wire_nrzi(false);
            assert!(wire.is_ok());
            if let Ok(line) = wire {
                let decoded = MadiFrame::decode_wire_nrzi(
                    &line,
                    false,
                    mode,
                    MadiSampleRate::Rate48k,
                    MadiFrameMode::Legacy48k,
                    42,
                );
                assert_eq!(decoded, Ok(built));
            }
        }
    }
}

#[test]
fn sample_word_bounds_and_parity_error() {
    let (min_val, max_val) = audio_24bit_bounds();
    assert!(MadiSampleWord::new(min_val, MadiStatusBits::default()).is_ok());
    assert!(MadiSampleWord::new(max_val, MadiStatusBits::default()).is_ok());
    assert!(matches!(
        MadiSampleWord::new(min_val - 1, MadiStatusBits::default()),
        Err(MadiError::SampleOutOfRange { .. })
    ));
    assert!(matches!(
        MadiSampleWord::new(max_val + 1, MadiStatusBits::default()),
        Err(MadiError::SampleOutOfRange { .. })
    ));

    let word = MadiSampleWord {
        audio_24bit: -123_456,
        status: MadiStatusBits::default(),
    };
    let encoded = word.encode_subframe();
    assert!(encoded.is_ok());
    if let Ok(subframe) = encoded {
        assert_eq!(MadiSampleWord::decode_subframe(0, subframe), Ok(word));
        let flipped = subframe ^ 1;
        assert!(matches!(
            MadiSampleWord::decode_subframe(0, flipped),
            Err(MadiError::InvalidParity { channel: 0, .. })
        ));
    }
}

#[test]
fn detect_missing_sync_and_corrupted_frame() {
    let words = build_sample_words(56);
    let built = MadiFrame::new(
        MadiChannelMode::Channels56,
        MadiSampleRate::Rate48k,
        MadiFrameMode::Legacy48k,
        1,
        words,
    );
    assert!(built.is_ok());
    if let Ok(frame) = built {
        let encoded = frame.encode_wire_nrzi(false);
        assert!(encoded.is_ok());
        if let Ok(mut line) = encoded {
            assert_eq!(sync_jk_pattern(), 0b11000_10001);
            line[0] = !line[0];
            assert!(matches!(
                MadiFrame::decode_wire_nrzi(
                    &line,
                    false,
                    MadiChannelMode::Channels56,
                    MadiSampleRate::Rate48k,
                    MadiFrameMode::Legacy48k,
                    1,
                ),
                Err(MadiError::MissingSyncSymbol)
            ));

            line[0] = !line[0];
            line.pop();
            assert!(matches!(
                MadiFrame::decode_wire_nrzi(
                    &line,
                    false,
                    MadiChannelMode::Channels56,
                    MadiSampleRate::Rate48k,
                    MadiFrameMode::Legacy48k,
                    1,
                ),
                Err(MadiError::CorruptedFrame { .. })
            ));
        }
    }
}

#[test]
fn multispeed_halving_and_smux_mapping() {
    let cases = [
        (
            MadiChannelMode::Channels64,
            MadiSampleRate::Rate48k,
            MadiFrameMode::Legacy48k,
            64,
        ),
        (
            MadiChannelMode::Channels56,
            MadiSampleRate::Rate48k,
            MadiFrameMode::Legacy48k,
            56,
        ),
        (
            MadiChannelMode::Channels64,
            MadiSampleRate::Rate96k,
            MadiFrameMode::Smux,
            32,
        ),
        (
            MadiChannelMode::Channels56,
            MadiSampleRate::Rate96k,
            MadiFrameMode::HighSpeed,
            28,
        ),
        (
            MadiChannelMode::Channels64,
            MadiSampleRate::Rate192k,
            MadiFrameMode::Smux,
            16,
        ),
        (
            MadiChannelMode::Channels56,
            MadiSampleRate::Rate192k,
            MadiFrameMode::Smux,
            14,
        ),
    ];

    for (mode, rate, frame_mode, target_channels) in cases {
        let cap = calculate_channel_capacity(mode, rate, frame_mode);
        assert!(cap.is_ok());
        if let Ok(c) = cap {
            assert_eq!(c.logical_channels, target_channels);
            for ch in 0..c.logical_channels {
                for sub in 0..c.sub_samples_per_channel {
                    let slot = map_smux_to_physical_slot(&c, ch, sub);
                    assert!(slot.is_ok());
                    if let Ok(phys) = slot {
                        assert_eq!(map_physical_slot_to_smux(&c, phys), Ok((ch, sub)));
                    }
                }
            }
            assert!(matches!(
                map_smux_to_physical_slot(&c, c.logical_channels, 0),
                Err(MadiError::ChannelOutOfBounds { .. })
            ));
        }
    }

    assert!(matches!(
        calculate_channel_capacity(
            MadiChannelMode::Channels64,
            MadiSampleRate::Rate48k,
            MadiFrameMode::Smux,
        ),
        Err(MadiError::UnsupportedModeCombination { .. })
    ));
}

#[test]
fn routing_conflict_loopback_and_rate_switch() {
    let mut matrix = MadiRoutingMatrix::new();
    let p1 = MadiPortState::new(
        1,
        MadiPortKind::Optical,
        MadiChannelMode::Channels64,
        MadiSampleRate::Rate48k,
        MadiFrameMode::Legacy48k,
    );
    let p2 = MadiPortState::new(
        2,
        MadiPortKind::Optical,
        MadiChannelMode::Channels64,
        MadiSampleRate::Rate48k,
        MadiFrameMode::Legacy48k,
    );
    let p3 = MadiPortState::new(
        3,
        MadiPortKind::Coaxial,
        MadiChannelMode::Channels56,
        MadiSampleRate::Rate48k,
        MadiFrameMode::Legacy48k,
    );
    assert!(p1.is_ok() && p2.is_ok() && p3.is_ok());
    if let (Ok(s1), Ok(s2), Ok(s3)) = (p1, p2, p3) {
        matrix.register_port(s1);
        matrix.register_port(s2);
        matrix.register_port(s3);
    }

    assert!(matrix.port(1).is_some());
    assert!(matrix.port(99).is_none());

    let e1 = MadiPortEndpoint {
        port_id: 1,
        channel: 0,
    };
    let e2 = MadiPortEndpoint {
        port_id: 2,
        channel: 0,
    };
    let e3 = MadiPortEndpoint {
        port_id: 3,
        channel: 0,
    };

    assert!(matrix.add_route(e1, e2).is_ok());
    assert_eq!(matrix.route_count(), 1);
    assert_eq!(matrix.source_for(e2), Some(e1));
    assert!(matches!(
        matrix.add_route(e3, e2),
        Err(MadiError::RouteConflict { .. })
    ));
    assert!(matches!(
        matrix.add_route(e2, e1),
        Err(MadiError::LoopbackDetected { .. })
    ));
    assert!(matches!(
        matrix.add_route(e1, e1),
        Err(MadiError::LoopbackDetected { .. })
    ));
    assert!(matches!(
        matrix.switch_port_sample_rate(1, MadiSampleRate::Rate96k, MadiFrameMode::Smux),
        Err(MadiError::SampleRateSwitchDenied { .. })
    ));
    assert_eq!(matrix.remove_route(e2), Some(e1));
    assert_eq!(matrix.route_count(), 0);
    assert!(
        matrix
            .switch_port_sample_rate(1, MadiSampleRate::Rate96k, MadiFrameMode::Smux)
            .is_ok()
    );

    let e1_b = MadiPortEndpoint {
        port_id: 1,
        channel: 1,
    };
    let e2_b = MadiPortEndpoint {
        port_id: 2,
        channel: 1,
    };
    assert!(matrix.add_bidirectional_pair(e1_b, e2_b).is_ok());
    assert_eq!(matrix.source_for(e2_b), Some(e1_b));
    assert_eq!(matrix.source_for(e1_b), Some(e2_b));
    assert_eq!(matrix.route_count(), 2);
}

#[test]
fn clock_state_machine_redundancy_and_health_digest() {
    let mut matrix = MadiRoutingMatrix::new();
    let p1 = MadiPortState::new(
        10,
        MadiPortKind::Optical,
        MadiChannelMode::Channels64,
        MadiSampleRate::Rate48k,
        MadiFrameMode::Legacy48k,
    );
    let p2 = MadiPortState::new(
        11,
        MadiPortKind::Coaxial,
        MadiChannelMode::Channels64,
        MadiSampleRate::Rate48k,
        MadiFrameMode::Legacy48k,
    );
    assert!(p1.is_ok() && p2.is_ok());
    if let (Ok(mut s1), Ok(mut s2)) = (p1, p2) {
        s1.redundancy_group = Some((1, MadiLinkRole::Primary));
        s2.redundancy_group = Some((1, MadiLinkRole::Backup));
        assert_eq!(
            s1.apply_clock_event(MadiClockEvent::DetectSignal),
            Ok(MadiClockState::Syncing)
        );
        assert_eq!(
            s1.apply_clock_event(MadiClockEvent::AcquireLock),
            Ok(MadiClockState::Locked)
        );
        assert_eq!(
            s1.apply_clock_event(MadiClockEvent::SignalLost),
            Ok(MadiClockState::Holdover)
        );
        assert_eq!(
            s1.apply_clock_event(MadiClockEvent::RecoverLock),
            Ok(MadiClockState::Locked)
        );
        assert_eq!(
            s2.apply_clock_event(MadiClockEvent::DetectSignal),
            Ok(MadiClockState::Syncing)
        );
        assert_eq!(
            s2.apply_clock_event(MadiClockEvent::AcquireLock),
            Ok(MadiClockState::Locked)
        );
        s1.record_decode_result(Some(&MadiError::InvalidParity {
            channel: 0,
            word: 0,
        }));
        s2.record_decode_result(None);
        matrix.register_port(s1);
        matrix.register_port(s2);
    }

    assert_eq!(matrix.select_active_redundant_port(1), Ok(10));
    if let Some(primary) = matrix.port_mut(10) {
        assert_eq!(
            primary.apply_clock_event(MadiClockEvent::HardwareFault),
            Ok(MadiClockState::Fault)
        );
    }
    assert_eq!(matrix.select_active_redundant_port(1), Ok(11));
    if let Some(primary) = matrix.port_mut(10) {
        assert_eq!(
            primary.apply_clock_event(MadiClockEvent::Reset),
            Ok(MadiClockState::Unlocked)
        );
    }

    let report_a = matrix.audit_health();
    let report_b = matrix.audit_health();
    assert_eq!(report_a.total_ports, 2);
    assert_eq!(report_a.healthy_ports, 1);
    assert_eq!(report_a.total_parity_errors, 1);
    assert_eq!(report_a.digest_fnv1a64, report_b.digest_fnv1a64);
    assert_ne!(report_a.digest_fnv1a64, 0);

    let invalid = MadiClockState::Unlocked.transition(MadiClockEvent::AcquireLock);
    assert!(matches!(
        invalid,
        Err(MadiError::InvalidClockTransition { .. })
    ));
}
