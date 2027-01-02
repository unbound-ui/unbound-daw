use super::*;

#[test]
fn constants_match_midi_and_internal_ppq_spec() {
    assert_eq!(internal_ppq(), 960);
    assert_eq!(midi_clock_ppqn(), 24);
    assert_eq!(clocks_per_spp(), 6);
    assert_eq!(ticks_per_spp(), 240);
    assert_eq!(ticks_per_clock(), 40);
    assert_eq!(max_spp_value(), 16_383);
}

#[test]
fn spp_14bit_encode_decode_roundtrip() {
    let cases = [0_u16, 1, 127, 128, 255, 256, 1024, 8192, 16_382, 16_383];
    for raw in cases {
        let pos = SppPosition::new(raw);
        assert!(pos.is_ok());
        if let Ok(p) = pos {
            let bytes = p.to_bytes();
            assert_eq!(bytes[0], 0xF2);
            assert!(bytes[1] <= 0x7F);
            assert!(bytes[2] <= 0x7F);
            let decoded = SppPosition::from_slice(&bytes);
            assert_eq!(decoded, Ok(p));
            assert_eq!(p.to_ticks(), u64::from(raw) * 240);
            assert_eq!(p.to_clocks(), u64::from(raw) * 6);
        }
    }
}

#[test]
fn spp_rejects_invalid_bytes_and_overflow() {
    assert_eq!(
        SppPosition::new(16_384),
        Err(SppSpecError::SppOutOfRange {
            value: 16_384,
            max: 16_383,
        })
    );
    assert_eq!(
        SppPosition::from_bytes(0xF3, 0, 0),
        Err(SppSpecError::InvalidStatusByte { actual: 0xF3 })
    );
    assert_eq!(
        SppPosition::from_bytes(0xF2, 0x80, 0),
        Err(SppSpecError::InvalidDataByte {
            field: "LSB",
            actual: 0x80,
        })
    );
    assert_eq!(
        SppPosition::from_bytes(0xF2, 0, 0x90),
        Err(SppSpecError::InvalidDataByte {
            field: "MSB",
            actual: 0x90,
        })
    );
    assert_eq!(
        SppPosition::from_slice(&[0xF2, 0x01]),
        Err(SppSpecError::InvalidMessageLength {
            expected: 3,
            actual: 2,
        })
    );
}

#[test]
fn tick_and_clock_conversions_quantize_accurately() {
    assert_eq!(
        SppPosition::from_ticks_exact(960).map(SppPosition::raw),
        Ok(4)
    );
    assert_eq!(
        SppPosition::from_ticks_exact(100),
        Err(SppSpecError::TickNotAlignedToSpp {
            ticks: 100,
            ticks_per_spp: 240,
        })
    );
    assert_eq!(
        SppPosition::from_ticks_quantized(350, SppRoundingMode::Floor).map(SppPosition::raw),
        Ok(1)
    );
    assert_eq!(
        SppPosition::from_ticks_quantized(360, SppRoundingMode::Nearest).map(SppPosition::raw),
        Ok(2)
    );
    assert_eq!(
        SppPosition::from_ticks_quantized(241, SppRoundingMode::Ceil).map(SppPosition::raw),
        Ok(2)
    );
    assert_eq!(
        SppPosition::from_clocks_floor(20).map(|(p, rem)| (p.raw(), rem)),
        Ok((3, 2))
    );
}

#[test]
fn bar_alignment_and_time_signature_specs() {
    let four_four = SppTimeSignature::common_four_four();
    assert_eq!(four_four.ticks_per_beat(), 960);
    assert_eq!(four_four.ticks_per_bar(), 3840);
    assert_eq!(four_four.spp_per_bar(), Some(16));
    assert_eq!(four_four.clocks_per_bar(), Some(96));

    let pos = SppPosition::new(19);
    assert!(pos.is_ok());
    if let Ok(p) = pos {
        assert!(!is_bar_aligned_spp(p, four_four));
        assert_eq!(previous_bar_start_spp(p, four_four).raw(), 16);
        assert_eq!(
            next_bar_start_spp(p, four_four).map(SppPosition::raw),
            Ok(32)
        );
        assert_eq!(
            align_spp_to_bar(p, four_four, SppRoundingMode::Floor).map(SppPosition::raw),
            Ok(16)
        );
        assert_eq!(
            align_spp_to_bar(p, four_four, SppRoundingMode::Nearest).map(SppPosition::raw),
            Ok(16)
        );
        assert_eq!(
            align_spp_to_bar(p, four_four, SppRoundingMode::Ceil).map(SppPosition::raw),
            Ok(32)
        );
    }

    let three_four = SppTimeSignature::new(3, 4);
    assert!(three_four.is_ok());
    if let Ok(sig) = three_four {
        assert_eq!(sig.spp_per_bar(), Some(12));
        let bar_pos = bar_beat_to_spp(3, 2, 3, sig);
        assert_eq!(bar_pos.clone().map(SppPosition::raw), Ok(30));
        if let Ok(bp) = bar_pos {
            let bb = ticks_to_bar_beat(bp.to_ticks() + 40, sig);
            assert_eq!(bb.bar, 3);
            assert_eq!(bb.beat, 2);
            assert_eq!(bb.sixteenth, 3);
            assert_eq!(bb.residual_ticks, 40);
        }
    }

    let odd_sig = SppTimeSignature::new(5, 32);
    assert!(odd_sig.is_ok());
    if let Ok(sig) = odd_sig {
        assert_eq!(sig.spp_per_bar(), None);
        assert_eq!(
            align_spp_to_bar(SppPosition::zero(), sig, SppRoundingMode::Floor),
            Err(SppSpecError::TimeSignatureNotSppDivisible {
                numerator: 5,
                denominator: 32,
            })
        );
    }
}

#[test]
fn continue_resume_policies_and_clock_progression() {
    let sig = SppTimeSignature::common_four_four();
    let mut state = SppTransportState::new(sig, ContinueResumePolicy::NextClockPulse);
    let target = SppPosition::new(8);
    assert!(target.is_ok());
    if let Ok(p) = target {
        assert_eq!(
            state
                .handle_raw_message(&p.to_bytes())
                .map(SppPosition::raw),
            Ok(8)
        );
    }
    assert_eq!(state.run_state(), TransportRunState::Stopped);
    assert_eq!(
        state.handle_raw_message(&[0xFB]).map(SppPosition::raw),
        Ok(8)
    );
    assert_eq!(state.run_state(), TransportRunState::ArmedForContinue);
    assert_eq!(state.pending_continue_ticks(), Some(1920));

    assert_eq!(
        state.handle_raw_message(&[0xF8]).map(SppPosition::raw),
        Ok(8)
    );
    assert_eq!(state.run_state(), TransportRunState::Playing);
    assert_eq!(state.pending_continue_ticks(), None);

    for _ in 0..6 {
        let _ = state.handle_raw_message(&[0xF8]);
    }
    assert_eq!(state.current_ticks(), 1920 + 240);
    assert_eq!(state.current_spp().raw(), 9);
    assert_eq!(
        state.handle_raw_message(&[0xFC]).map(SppPosition::raw),
        Ok(9)
    );
    assert_eq!(state.run_state(), TransportRunState::Stopped);

    state.set_continue_policy(ContinueResumePolicy::NextBarBoundary);
    assert_eq!(
        state.handle_raw_message(&[0xFB]).map(SppPosition::raw),
        Ok(9)
    );
    assert_eq!(state.run_state(), TransportRunState::ArmedForContinue);
    assert_eq!(state.pending_continue_ticks(), Some(3840));
    assert_eq!(
        state.handle_raw_message(&[0xF8]).map(SppPosition::raw),
        Ok(16)
    );
    assert_eq!(state.run_state(), TransportRunState::Playing);
    assert_eq!(
        state.handle_raw_message(&[0xFB]),
        Err(SppSpecError::InvalidContinueState { state: "播放中" })
    );
}

#[test]
fn start_resets_position_and_bookmarks_stay_sorted() {
    let mut state = SppTransportState::new(
        SppTimeSignature::common_four_four(),
        ContinueResumePolicy::Immediate,
    );
    let b1 = SppPosition::new(16);
    let b2 = SppPosition::new(20);
    assert!(b1.is_ok() && b2.is_ok());
    if let (Ok(p1), Ok(p2)) = (b1, b2) {
        assert!(state.add_bookmark(10, "副歌入口".to_string(), p1).is_ok());
        assert!(state.add_bookmark(2, "前奏衔接".to_string(), p2).is_ok());
        assert_eq!(
            state.add_bookmark(10, "重复标识".to_string(), p1),
            Err(SppSpecError::DuplicateBookmark { id: 10 })
        );
        assert_eq!(
            state.add_bookmark(3, "   ".to_string(), p1),
            Err(SppSpecError::EmptyBookmarkLabel)
        );
    }

    let list = state.list_bookmarks();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].id, 2);
    assert_eq!(list[1].id, 10);

    assert_eq!(state.jump_to_bookmark(10).map(SppPosition::raw), Ok(16));
    let snap = state.snapshot();
    assert_eq!(snap.bar_beat.bar, 2);
    assert_eq!(snap.bar_beat.beat, 1);
    assert_eq!(snap.bar_beat.sixteenth, 1);
    assert!(snap.aligned_bar_spps.contains(&16));
    assert!(!snap.aligned_bar_spps.contains(&20));

    assert_eq!(
        state.handle_raw_message(&[0xFA]).map(SppPosition::raw),
        Ok(0)
    );
    assert_eq!(state.current_ticks(), 0);
    assert_eq!(state.run_state(), TransportRunState::Playing);
}

#[test]
fn error_messages_are_chinese() {
    let err = SppSpecError::InvalidStatusByte { actual: 0xEE };
    let msg = err.to_string();
    assert!(msg.contains("无效的 MIDI 状态字节"));
    let err2 = SppSpecError::BookmarkNotFound { id: 42 };
    assert!(err2.to_string().contains("未找到指定的 SPP 书签"));
}
