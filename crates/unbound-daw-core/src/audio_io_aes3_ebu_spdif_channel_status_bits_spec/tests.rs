use super::*;

#[test]
fn professional_aes3_round_trip_with_crc_and_pre_emphasis() {
    let cfg = ProfessionalConfig {
        content_kind: AudioContentKind::LinearPcm,
        locked: true,
        pre_emphasis: PreEmphasis::Emphasis50_15Us,
        sample_rate_hz: Some(48_000),
        channel_mode: ChannelMode::Stereophonic,
        aux_bits_use: AuxBitsUse::MainAudioSamples,
        max_word_length: MaxWordLength::Max24Bits,
        effective_word_length: EffectiveWordLength::Bits24,
        source_origin: *b"DAW1",
        destination_origin: *b"OUT1",
    };

    let block = encode_professional_block(&cfg);
    assert!(block.is_ok());
    let Ok(block) = block else {
        return;
    };

    assert!(block.verify_crc());
    assert_eq!(block.format(), FrameFormat::ProfessionalAes3);

    let parsed = parse_channel_status(block);
    assert_eq!(parsed.format, FrameFormat::ProfessionalAes3);
    assert_eq!(parsed.content_kind, AudioContentKind::LinearPcm);
    assert_eq!(parsed.pre_emphasis, PreEmphasis::Emphasis50_15Us);
    assert_eq!(parsed.primary_sample_rate.hz, Some(48_000));
    assert_eq!(
        parsed.extended_sample_rate.and_then(|rate| rate.hz),
        Some(48_000)
    );
    assert_eq!(parsed.channel_mode, ChannelMode::Stereophonic);
    assert_eq!(parsed.effective_word_length, EffectiveWordLength::Bits24);
    assert_eq!(parsed.locked, Some(true));
    assert!(parsed.crc_valid);
    assert_eq!(parsed.source_origin, Some(*b"DAW1"));
    assert_eq!(parsed.destination_origin, Some(*b"OUT1"));

    let diag = diagnose_consistency(
        block,
        Some(FrameFormat::ProfessionalAes3),
        Some(48_000),
        Some(24),
    );
    assert!(diag.compatible);
    assert!(diag.issues.is_empty());
}

#[test]
fn crc8_detects_single_and_multi_bit_corruption() {
    let cfg = ProfessionalConfig::default();
    let Ok(block) = encode_professional_block(&cfg) else {
        assert!(false);
        return;
    };
    let mut corrupted = block;
    let Ok(old_bit) = corrupted.get_bit(12) else {
        assert!(false);
        return;
    };
    assert!(corrupted.set_bit(12, !old_bit).is_ok());
    assert!(!corrupted.verify_crc());

    let diag = diagnose_consistency(
        corrupted,
        Some(FrameFormat::ProfessionalAes3),
        Some(48_000),
        Some(24),
    );
    assert!(!diag.compatible);
    assert!(diag.code_set.contains(&DiagnosticCode::CrcMismatch));
    assert_eq!(
        diag.severity_counts
            .get(&DiagnosticSeverity::Error)
            .copied(),
        Some(1)
    );

    let mut raw = block.into_bytes();
    raw[2] ^= 0xA5;
    let burst_block = ChannelStatusBlock::from_bytes(raw);
    assert!(!burst_block.verify_crc());
    assert_eq!(crc8_polynomial(), 0x1D);
}

#[test]
fn consumer_spdif_scms_and_pre_emphasis_lifecycle() {
    let cfg = ConsumerConfig {
        content_kind: AudioContentKind::LinearPcm,
        pre_emphasis: PreEmphasis::Emphasis50_15Us,
        copyright_free: false,
        original_flag: false,
        category_code: 0x01,
        sample_rate_hz: Some(96_000),
        max_word_length: MaxWordLength::Max24Bits,
        effective_word_length: EffectiveWordLength::Bits20,
        include_crc: true,
    };

    let Ok(block) = encode_consumer_block(&cfg) else {
        assert!(false);
        return;
    };
    let parsed = parse_channel_status(block);
    assert_eq!(parsed.format, FrameFormat::ConsumerSpdif);
    assert_eq!(parsed.pre_emphasis, PreEmphasis::Emphasis50_15Us);
    assert_eq!(parsed.primary_sample_rate.hz, Some(96_000));
    assert_eq!(parsed.effective_word_length, EffectiveWordLength::Bits20);
    assert!(parsed.crc_valid);

    let Some(scms) = parsed.scms else {
        assert!(false);
        return;
    };
    assert_eq!(scms.category_code, 0x01);
    assert_eq!(scms.copy_stage, ScmsCopyStage::CopyOnceAllowed);
    assert!(scms.allows_recording_copy());

    let next_scms = scms.advance_after_copy();
    assert_eq!(next_scms.copy_stage, ScmsCopyStage::NoMoreCopies);
    assert!(!next_scms.allows_recording_copy());

    let mut locked_cfg = cfg;
    locked_cfg.original_flag = true;
    let Ok(locked_block) = encode_consumer_block(&locked_cfg) else {
        assert!(false);
        return;
    };
    let diag = diagnose_consistency(
        locked_block,
        Some(FrameFormat::ConsumerSpdif),
        Some(96_000),
        Some(20),
    );
    assert!(diag.compatible);
    assert!(diag.code_set.contains(&DiagnosticCode::ScmsCopyProhibited));
    assert_eq!(
        diag.severity_counts.get(&DiagnosticSeverity::Info).copied(),
        Some(1)
    );
}

#[test]
fn diagnostics_catch_sample_rate_conflict_and_word_length_mismatch() {
    let cfg = ProfessionalConfig {
        sample_rate_hz: Some(48_000),
        max_word_length: MaxWordLength::Max24Bits,
        effective_word_length: EffectiveWordLength::Bits24,
        ..ProfessionalConfig::default()
    };
    let Ok(block) = encode_professional_block(&cfg) else {
        assert!(false);
        return;
    };
    let mut raw = block.into_bytes();
    raw[4] = (raw[4] & !(0x0F << 3)) | (0b0010 << 3);
    let mut conflict_block = ChannelStatusBlock::from_bytes(raw);
    conflict_block.update_crc();

    let diag = diagnose_consistency(
        conflict_block,
        Some(FrameFormat::ProfessionalAes3),
        Some(48_000),
        Some(16),
    );
    assert!(!diag.compatible);
    assert!(diag.code_set.contains(&DiagnosticCode::SampleRateConflict));
    assert!(diag.code_set.contains(&DiagnosticCode::SampleRateMismatch));
    assert!(diag.code_set.contains(&DiagnosticCode::WordLengthMismatch));
}

#[test]
fn bit_stream_round_trip_and_diff_blocks() {
    let cfg_a = ConsumerConfig {
        sample_rate_hz: Some(44_100),
        effective_word_length: EffectiveWordLength::Bits16,
        max_word_length: MaxWordLength::Max20Bits,
        ..ConsumerConfig::default()
    };
    let cfg_b = ConsumerConfig {
        sample_rate_hz: Some(48_000),
        effective_word_length: EffectiveWordLength::Bits20,
        max_word_length: MaxWordLength::Max20Bits,
        ..ConsumerConfig::default()
    };
    let Ok(block_a) = encode_consumer_block(&cfg_a) else {
        assert!(false);
        return;
    };
    let Ok(block_b) = encode_consumer_block(&cfg_b) else {
        assert!(false);
        return;
    };

    let bits = block_a.to_bits_lsb_first();
    let Ok(rebuilt) = ChannelStatusBlock::from_bits_lsb_first(&bits) else {
        assert!(false);
        return;
    };
    assert_eq!(rebuilt, block_a);

    let diffs = diff_blocks(block_a, block_b);
    assert!(diffs.contains_key(&3));
    assert!(diffs.contains_key(&4));
    assert_eq!(diffs.len(), 2);
}

#[test]
fn subframe_even_parity_and_error_paths() {
    let base = SubframeControlBits {
        preamble: SubframePreamble::BlockStartB,
        audio_data_24bit: 0x0012_3456,
        validity: false,
        user_data: true,
        channel_status: true,
        parity: false,
    };
    let parity = base.compute_even_parity();
    let valid_frame = SubframeControlBits { parity, ..base };
    assert!(valid_frame.verify_even_parity());

    let bad_frame = SubframeControlBits {
        parity: !parity,
        ..base
    };
    assert!(!bad_frame.verify_even_parity());

    let err_len = ChannelStatusBlock::from_slice(&[0u8; 12]);
    assert_eq!(err_len, Err(ChannelStatusError::InvalidByteLength(12)));
    if let Err(err) = err_len {
        assert!(err.to_string().contains("字节长度无效"));
    }

    let err_cat = encode_consumer_block(&ConsumerConfig {
        category_code: 0x80,
        ..ConsumerConfig::default()
    });
    assert_eq!(err_cat, Err(ChannelStatusError::InvalidCategoryCode(0x80)));

    let err_sr = encode_professional_block(&ProfessionalConfig {
        sample_rate_hz: Some(123_456),
        ..ProfessionalConfig::default()
    });
    assert_eq!(
        err_sr,
        Err(ChannelStatusError::UnsupportedSampleRate(123_456))
    );

    let err_j17 = encode_consumer_block(&ConsumerConfig {
        pre_emphasis: PreEmphasis::CcittJ17,
        ..ConsumerConfig::default()
    });
    assert_eq!(
        err_j17,
        Err(ChannelStatusError::UnsupportedPreEmphasis(
            FrameFormat::ConsumerSpdif,
            PreEmphasis::CcittJ17
        ))
    );
}
