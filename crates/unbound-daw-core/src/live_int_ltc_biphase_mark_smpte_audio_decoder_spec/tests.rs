use super::{
    BiphaseTransitionKind, LtcBiphaseDecoder, LtcDecodeError, LtcDecoderConfig, LtcFrameRate,
    LtcLockState, LtcPlaybackDirection, LtcTimecode, classify_transition_interval,
    decode_ltc_frame_bits, detect_sync_word, encode_ltc_frame_bits, modulate_biphase_mark,
    pack_u16_lsb_first, reverse_audio_buffer, validate_drop_frame_timecode,
};

fn build_multi_frame_bits(
    frames: &[LtcTimecode],
    rate: LtcFrameRate,
) -> Result<Vec<u8>, LtcDecodeError> {
    let mut all = Vec::with_capacity(frames.len() * 80);
    for tc in frames {
        let bits = encode_ltc_frame_bits(tc, rate)?;
        all.extend_from_slice(&bits);
    }
    Ok(all)
}

#[test]
fn round_trip_frame_bits_forward_and_reverse() -> Result<(), LtcDecodeError> {
    let tc = LtcTimecode {
        hours: 13,
        minutes: 45,
        seconds: 58,
        frames: 23,
        drop_frame: false,
        color_frame: true,
        binary_group_flags: [true, false, true],
        user_bits: [0x1, 0x2, 0x3, 0x4, 0xA, 0xB, 0xC, 0xF],
        polarity_correction: false,
    };
    let encoded = encode_ltc_frame_bits(&tc, LtcFrameRate::Fps25)?;
    let decoded_fwd =
        decode_ltc_frame_bits(&encoded, LtcFrameRate::Fps25, LtcPlaybackDirection::Forward)?;
    assert_eq!(decoded_fwd.hours, 13);
    assert_eq!(decoded_fwd.minutes, 45);
    assert_eq!(decoded_fwd.seconds, 58);
    assert_eq!(decoded_fwd.frames, 23);
    assert!(decoded_fwd.color_frame);
    assert_eq!(decoded_fwd.binary_group_flags, [true, false, true]);
    assert_eq!(decoded_fwd.user_bits, tc.user_bits);

    let mut reversed = encoded;
    reversed.reverse();
    let decoded_rev = decode_ltc_frame_bits(
        &reversed,
        LtcFrameRate::Fps25,
        LtcPlaybackDirection::Reverse,
    )?;
    assert_eq!(decoded_rev.hours, 13);
    assert_eq!(decoded_rev.minutes, 45);
    assert_eq!(decoded_rev.seconds, 58);
    assert_eq!(decoded_rev.frames, 23);
    assert_eq!(decoded_rev.user_bits, tc.user_bits);
    Ok(())
}

#[test]
fn detect_sync_word_exact_and_fuzzy() -> Result<(), LtcDecodeError> {
    let tc = LtcTimecode::simple(1, 2, 3, 4, false);
    let encoded = encode_ltc_frame_bits(&tc, LtcFrameRate::Fps30)?;
    let mut fwd_sync = [0u8; 16];
    fwd_sync.copy_from_slice(&encoded[64..80]);
    let m_fwd = detect_sync_word(&fwd_sync, 0).ok_or(LtcDecodeError::InvalidSyncWord)?;
    assert_eq!(m_fwd.direction, LtcPlaybackDirection::Forward);
    assert_eq!(m_fwd.hamming_distance, 0);
    assert_eq!(pack_u16_lsb_first(&fwd_sync)?, 0xBFFC);

    let mut rev_sync = fwd_sync;
    rev_sync.reverse();
    let m_rev = detect_sync_word(&rev_sync, 0).ok_or(LtcDecodeError::InvalidSyncWord)?;
    assert_eq!(m_rev.direction, LtcPlaybackDirection::Reverse);
    assert_eq!(m_rev.hamming_distance, 0);
    assert_eq!(pack_u16_lsb_first(&rev_sync)?, 0x3FFD);

    let mut noisy = fwd_sync;
    noisy[0] ^= 1;
    assert!(detect_sync_word(&noisy, 0).is_none());
    let m_noisy = detect_sync_word(&noisy, 1).ok_or(LtcDecodeError::InvalidSyncWord)?;
    assert_eq!(m_noisy.direction, LtcPlaybackDirection::Forward);
    assert_eq!(m_noisy.hamming_distance, 1);
    Ok(())
}

#[test]
fn drop_frame_validation_and_total_frames() -> Result<(), LtcDecodeError> {
    assert_eq!(
        validate_drop_frame_timecode(0, 1, 0, 0, LtcFrameRate::Fps2997Drop),
        Err(LtcDecodeError::InvalidDropFramePosition)
    );
    assert_eq!(
        validate_drop_frame_timecode(0, 1, 0, 1, LtcFrameRate::Fps2997Drop),
        Err(LtcDecodeError::InvalidDropFramePosition)
    );
    assert!(validate_drop_frame_timecode(0, 1, 0, 2, LtcFrameRate::Fps2997Drop).is_ok());
    assert!(validate_drop_frame_timecode(0, 10, 0, 0, LtcFrameRate::Fps2997Drop).is_ok());

    let tc_before = LtcTimecode::simple(0, 0, 59, 29, true);
    let tc_after = LtcTimecode::simple(0, 1, 0, 2, true);
    assert_eq!(
        tc_after.to_total_frames(LtcFrameRate::Fps2997Drop)?
            - tc_before.to_total_frames(LtcFrameRate::Fps2997Drop)?,
        1
    );
    assert_eq!(tc_after.format_display(), "00:01:00;02");
    Ok(())
}

#[test]
fn classify_transition_intervals_within_tolerance() -> Result<(), LtcDecodeError> {
    assert_eq!(
        classify_transition_interval(10.0, 20.0, 0.35)?,
        BiphaseTransitionKind::HalfBitOne
    );
    assert_eq!(
        classify_transition_interval(20.0, 20.0, 0.35)?,
        BiphaseTransitionKind::FullBitZero
    );
    assert_eq!(
        classify_transition_interval(12.5, 20.0, 0.35)?,
        BiphaseTransitionKind::HalfBitOne
    );
    assert_eq!(
        classify_transition_interval(25.0, 20.0, 0.35)?,
        BiphaseTransitionKind::FullBitZero
    );
    assert_eq!(
        classify_transition_interval(40.0, 20.0, 0.35),
        Err(LtcDecodeError::PhaseTransitionOutOfRange)
    );
    Ok(())
}

#[test]
fn decode_forward_audio_stream_and_lock() -> Result<(), LtcDecodeError> {
    let rate = LtcFrameRate::Fps25;
    let frames = vec![
        LtcTimecode::simple(10, 20, 30, 0, false),
        LtcTimecode::simple(10, 20, 30, 1, false),
        LtcTimecode::simple(10, 20, 30, 2, false),
    ];
    let bits = build_multi_frame_bits(&frames, rate)?;
    let audio = modulate_biphase_mark(&bits, 48_000, rate, 0.8)?;
    let cfg = LtcDecoderConfig::default_for(48_000, rate)?;
    let mut decoder = LtcBiphaseDecoder::new(cfg)?;
    let decoded = decoder.process_samples(&audio)?;
    assert_eq!(decoded.len(), 3);
    for (idx, item) in decoded.iter().enumerate() {
        assert_eq!(item.direction, LtcPlaybackDirection::Forward);
        assert_eq!(item.timecode.hours, 10);
        assert_eq!(item.timecode.minutes, 20);
        assert_eq!(item.timecode.seconds, 30);
        assert_eq!(item.timecode.frames, idx as u8);
        assert!(item.parity_even);
    }
    assert_eq!(
        decoder.lock_state(),
        LtcLockState::Locked {
            direction: LtcPlaybackDirection::Forward,
            consecutive_frames: 3,
        }
    );
    assert_eq!(decoder.diagnostics().decoded_frames, 3);
    assert!(decoder.diagnostics().seen_hours.contains(&10));
    Ok(())
}

#[test]
fn decode_reverse_audio_stream() -> Result<(), LtcDecodeError> {
    let rate = LtcFrameRate::Fps24;
    let frames = vec![
        LtcTimecode::simple(2, 3, 4, 10, false),
        LtcTimecode::simple(2, 3, 4, 11, false),
        LtcTimecode::simple(2, 3, 4, 12, false),
    ];
    let bits = build_multi_frame_bits(&frames, rate)?;
    let forward_audio = modulate_biphase_mark(&bits, 48_000, rate, 0.75)?;
    let reverse_audio = reverse_audio_buffer(&forward_audio);
    let cfg = LtcDecoderConfig::default_for(48_000, rate)?;
    let mut decoder = LtcBiphaseDecoder::new(cfg)?;
    let decoded = decoder.process_samples(&reverse_audio)?;
    assert_eq!(decoded.len(), 3);
    assert_eq!(decoded[0].direction, LtcPlaybackDirection::Reverse);
    assert_eq!(decoded[0].timecode.frames, 12);
    assert_eq!(decoded[1].timecode.frames, 11);
    assert_eq!(decoded[2].timecode.frames, 10);
    assert_eq!(decoder.diagnostics().reverse_frames, 3);
    Ok(())
}

#[test]
fn error_messages_are_chinese_and_config_validates() {
    let err = LtcDecoderConfig::default_for(0, LtcFrameRate::Fps30);
    assert_eq!(err, Err(LtcDecodeError::InvalidSampleRate));
    if let Err(e) = err {
        assert_eq!(e.to_string(), "采样率必须大于零");
    }
    let bad_amp = modulate_biphase_mark(&[0, 1], 48_000, LtcFrameRate::Fps25, 1.5);
    assert_eq!(bad_amp, Err(LtcDecodeError::InvalidAmplitude));
}
