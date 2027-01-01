use super::{
    AudioDataFormat, AuxBitsUsage, ChannelStatusAuditor, ChannelStatusBlock, ChannelStatusError,
    ChannelStatusMode, ClockAccuracy, ConsumerChannelStatus, DiagnosticCode, ParityMode,
    PreEmphasisMode, ProfessionalChannelStatus, SampleWordLength, SamplingFrequency, ScmsState,
    ScmsTransitionAction, ScmsTransitionEvent, SubframePreamble, apply_subframe_parity,
    compute_aes3_crc8, compute_fnv1a_64, compute_subframe_parity_bit, detect_subframe_preamble,
    encode_bmc_bits, validate_bmc_stream, validate_scms_transition, verify_aes3_crc8,
    verify_subframe_parity,
};

fn sample_consumer_block() -> ConsumerChannelStatus {
    ConsumerChannelStatus {
        audio_format: AudioDataFormat::LinearPcm,
        copyright_not_asserted: false,
        pre_emphasis: PreEmphasisMode::Emphasis50Us15Us,
        mode_bits: 0,
        category_code: 0x01,
        original_generation_bit: true,
        source_number: 2,
        channel_number: 1,
        sampling_frequency: SamplingFrequency::Rate48000,
        clock_accuracy: ClockAccuracy::Level1High,
        max_word_length_24bit: true,
        word_length: SampleWordLength::Bits24,
        original_sampling_frequency_code: 0x0D,
        cgms_a_bits: 0b01,
    }
}

fn sample_professional_block() -> ProfessionalChannelStatus {
    ProfessionalChannelStatus {
        audio_format: AudioDataFormat::LinearPcm,
        pre_emphasis: PreEmphasisMode::None,
        source_sampling_unlocked: false,
        sampling_frequency: SamplingFrequency::Rate96000,
        channel_mode: super::ProfessionalChannelMode::Stereophonic,
        user_bits_management: 0x01,
        aux_bits_usage: AuxBitsUsage::Maximum24BitMainAudio,
        word_length: SampleWordLength::Bits24,
        alignment_level_bits: 0b01,
        reference_signal_bits: 0b01,
        multichannel_mode_byte: 0x00,
        origin_ascii: *b"DAW1",
        destination_ascii: *b"OUT2",
        local_sample_address: 0x0001_2345,
        time_of_day_sample_address: 0x00AB_CDEF,
        reliability_flags: 0x00,
        crc8: 0x00,
    }
}

#[test]
fn consumer_spdif_roundtrip_and_non_pcm_flags() -> Result<(), String> {
    let mut consumer = sample_consumer_block();
    consumer.audio_format = AudioDataFormat::NonPcmCompressed;
    consumer.set_scms_state(ScmsState::CopyNoMore);
    assert_eq!(consumer.scms_state(), ScmsState::CopyNoMore);

    let block = ChannelStatusBlock::Consumer(consumer.clone());
    assert_eq!(block.mode(), ChannelStatusMode::Consumer);
    assert_eq!(block.audio_format(), AudioDataFormat::NonPcmCompressed);
    assert_eq!(block.sampling_frequency().frequency_hz(), Some(48_000));
    assert_eq!(block.audio_format().label_zh(), "非 PCM 压缩流");

    let raw = block.encode().map_err(|e| e.to_string())?;
    assert_eq!(raw[0] & 0x01, 0);
    assert_eq!((raw[0] >> 1) & 0x01, 1);

    let decoded = ChannelStatusBlock::decode(&raw).map_err(|e| e.to_string())?;
    assert_eq!(decoded, ChannelStatusBlock::Consumer(consumer));
    Ok(())
}

#[test]
fn professional_aes3_roundtrip_and_crc8_detection() -> Result<(), String> {
    let mut pro = sample_professional_block();
    let block = ChannelStatusBlock::Professional(pro.clone());
    assert_eq!(block.mode(), ChannelStatusMode::Professional);
    assert_eq!(block.sampling_frequency().frequency_hz(), Some(96_000));

    let raw = block.encode().map_err(|e| e.to_string())?;
    assert_eq!(raw[0] & 0x01, 1);
    assert!(verify_aes3_crc8(&raw).map_err(|e| e.to_string())?);

    pro.crc8 = raw[23];
    let decoded = ChannelStatusBlock::decode(&raw).map_err(|e| e.to_string())?;
    assert_eq!(decoded, ChannelStatusBlock::Professional(pro));

    let mut corrupted = raw;
    corrupted[7] ^= 0x04;
    assert!(!verify_aes3_crc8(&corrupted).map_err(|e| e.to_string())?);
    let err = ChannelStatusBlock::decode(&corrupted);
    assert!(matches!(
        err,
        Err(ChannelStatusError::Aes3CrcMismatch { .. })
    ));
    Ok(())
}

#[test]
fn aes3_crc8_all_single_bit_flips_and_length_error() -> Result<(), String> {
    let block = ChannelStatusBlock::Professional(sample_professional_block());
    let raw = block.encode().map_err(|e| e.to_string())?;
    let crc = compute_aes3_crc8(&raw[..23]).map_err(|e| e.to_string())?;
    assert_eq!(crc, raw[23]);

    for byte_idx in 0..24 {
        for bit_idx in 0..8 {
            let mut mutated = raw;
            mutated[byte_idx] ^= 1_u8 << bit_idx;
            let ok = verify_aes3_crc8(&mutated).map_err(|e| e.to_string())?;
            assert!(!ok);
        }
    }

    let short_err = compute_aes3_crc8(&[0_u8; 10]);
    assert!(matches!(
        short_err,
        Err(ChannelStatusError::InvalidBlockLength { actual: 10 })
    ));
    Ok(())
}

#[test]
fn subframe_even_and_odd_parity_checks() {
    let raw_subframe = 0x15A3_9C70_u32 & 0x7FFF_FFFF;

    let even_word = apply_subframe_parity(raw_subframe, ParityMode::Even);
    assert!(verify_subframe_parity(even_word, ParityMode::Even));
    assert!(!verify_subframe_parity(even_word, ParityMode::Odd));
    assert_eq!(
        compute_subframe_parity_bit(raw_subframe, ParityMode::Even),
        (even_word >> 31) != 0
    );

    let odd_word = apply_subframe_parity(raw_subframe, ParityMode::Odd);
    assert!(verify_subframe_parity(odd_word, ParityMode::Odd));
    assert!(!verify_subframe_parity(odd_word, ParityMode::Even));

    let flipped = even_word ^ (1_u32 << 12);
    assert!(!verify_subframe_parity(flipped, ParityMode::Even));
}

#[test]
fn bmc_encode_validate_and_preamble_detection() -> Result<(), String> {
    let bits = [true, false, false, true, true, false, true, false];
    let encoded = encode_bmc_bits(&bits, false);
    assert_eq!(encoded.len(), bits.len() * 2);

    let report = validate_bmc_stream(&encoded, Some(false)).map_err(|e| e.to_string())?;
    assert!(report.is_valid);
    assert_eq!(report.decoded_bits, bits);

    let mut broken = encoded;
    broken[2] = broken[1];
    let bad_report = validate_bmc_stream(&broken, Some(false)).map_err(|e| e.to_string())?;
    assert!(!bad_report.is_valid);
    assert!(!bad_report.boundary_violation_indices.is_empty());

    let odd_len = validate_bmc_stream(&[true, false, true], Some(false));
    assert!(matches!(
        odd_len,
        Err(ChannelStatusError::InvalidBmcHalfCellLength { length: 3 })
    ));

    for preamble in [
        SubframePreamble::BlockStartZ,
        SubframePreamble::ChannelAX,
        SubframePreamble::ChannelBY,
    ] {
        let pat_low = preamble.bmc_pattern(false);
        assert_eq!(detect_subframe_preamble(&pat_low, false), Some(preamble));
        let pat_high = preamble.bmc_pattern(true);
        assert_eq!(detect_subframe_preamble(&pat_high, true), Some(preamble));
    }
    Ok(())
}

#[test]
fn scms_state_machine_rules() -> Result<(), String> {
    let copy_free = validate_scms_transition(
        ScmsState::CopyFree,
        ScmsState::CopyFree,
        ScmsTransitionAction::RecordDigitalCopy,
    )
    .map_err(|e| e.to_string())?;
    assert!(copy_free.allowed);
    assert_eq!(copy_free.resulting_state, ScmsState::CopyFree);

    let first_copy = validate_scms_transition(
        ScmsState::CopyOnceOriginal,
        ScmsState::CopyNoMore,
        ScmsTransitionAction::RecordDigitalCopy,
    )
    .map_err(|e| e.to_string())?;
    assert!(first_copy.allowed);
    assert_eq!(first_copy.resulting_state, ScmsState::CopyNoMore);

    let pass = validate_scms_transition(
        ScmsState::CopyNoMore,
        ScmsState::CopyNoMore,
        ScmsTransitionAction::PassThrough,
    )
    .map_err(|e| e.to_string())?;
    assert!(pass.allowed);

    let second_copy = validate_scms_transition(
        ScmsState::CopyNoMore,
        ScmsState::CopyNoMore,
        ScmsTransitionAction::RecordDigitalCopy,
    );
    assert!(matches!(
        second_copy,
        Err(ChannelStatusError::IllegalScmsTransition { .. })
    ));

    let strip = validate_scms_transition(
        ScmsState::CopyOnceOriginal,
        ScmsState::CopyFree,
        ScmsTransitionAction::StripCopyright,
    );
    assert!(matches!(
        strip,
        Err(ChannelStatusError::IllegalScmsTransition { .. })
    ));

    let reset = validate_scms_transition(
        ScmsState::CopyNoMore,
        ScmsState::CopyOnceOriginal,
        ScmsTransitionAction::ResetToOriginal,
    );
    assert!(matches!(
        reset,
        Err(ChannelStatusError::IllegalScmsTransition { .. })
    ));
    Ok(())
}

#[test]
fn word_length_and_validation_error_messages_are_zh() {
    assert_eq!(SampleWordLength::Bits24.bit_depth(), Some(24));
    assert_eq!(SampleWordLength::Bits16.bit_depth(), Some(16));
    assert_eq!(SampleWordLength::NotIndicated.bit_depth(), None);

    let mut invalid_consumer = sample_consumer_block();
    invalid_consumer.max_word_length_24bit = false;
    invalid_consumer.word_length = SampleWordLength::Bits24;
    let err = ChannelStatusBlock::Consumer(invalid_consumer).encode();
    match err {
        Err(e) => {
            let text = e.to_string();
            assert!(text.contains("最大字长"));
        }
        Ok(_) => assert!(false),
    }

    let mut bad_pre = sample_consumer_block();
    bad_pre.pre_emphasis = PreEmphasisMode::CcittJ17;
    let pre_err = ChannelStatusBlock::Consumer(bad_pre).encode();
    match pre_err {
        Err(e) => assert!(e.to_string().contains("不支持预加重模式")),
        Ok(_) => assert!(false),
    }

    let mut bad_range = sample_consumer_block();
    bad_range.source_number = 0x20;
    let range_err = ChannelStatusBlock::Consumer(bad_range).encode();
    match range_err {
        Err(e) => assert!(e.to_string().contains("超出允许范围")),
        Ok(_) => assert!(false),
    }
}

#[test]
fn deterministic_fnv1a_fingerprint_and_diagnostic_report() -> Result<(), String> {
    let consumer_block = ChannelStatusBlock::Consumer(sample_consumer_block());
    let fp1 = consumer_block
        .fingerprint_fnv1a_64()
        .map_err(|e| e.to_string())?;
    let fp2 = consumer_block
        .fingerprint_fnv1a_64()
        .map_err(|e| e.to_string())?;
    assert_eq!(fp1, fp2);
    assert_eq!(compute_fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);

    let pro_block = ChannelStatusBlock::Professional(sample_professional_block());
    let mut pro_raw = pro_block.encode().map_err(|e| e.to_string())?;
    pro_raw[23] ^= 0xFF;

    let mut auditor = ChannelStatusAuditor::new();
    auditor.inspect_raw_block(0, &pro_raw, Some(48_000));
    auditor.inspect_raw_block(1, &[0_u8; 8], Some(48_000));

    let bad_subframe = apply_subframe_parity(0x0012_3450, ParityMode::Even) ^ 0x10;
    auditor.inspect_subframe_parity(0, bad_subframe, ParityMode::Even);

    auditor.inspect_bmc_stream(2, &[true, true, true, false], Some(true));
    auditor.inspect_scms_transition(
        3,
        ScmsTransitionEvent {
            from: ScmsState::CopyNoMore,
            to: ScmsState::CopyNoMore,
            action: ScmsTransitionAction::RecordDigitalCopy,
        },
    );

    let report = auditor.finalize_report();
    assert!(!report.is_clean());
    assert_eq!(report.inspected_blocks, 2);
    assert_eq!(report.crc_error_count, 1);
    assert_eq!(report.sample_rate_mismatch_count, 1);
    assert_eq!(report.parity_error_count, 1);
    assert!(report.bmc_violation_count >= 1);
    assert_eq!(report.illegal_scms_transition_count, 1);
    assert_eq!(
        report
            .issue_counts_by_code
            .get(&DiagnosticCode::Aes3CrcError),
        Some(&1)
    );
    assert!(report.affected_block_indices.contains(&0));
    assert!(report.affected_block_indices.contains(&3));
    assert!(
        report
            .summary_zh
            .contains("S/PDIF 与 AES3 通道状态诊断报告")
    );
    assert!(report.summary_zh.contains("FNV-1a 指纹"));

    let mut clean_auditor = ChannelStatusAuditor::new();
    let valid_raw = consumer_block.encode().map_err(|e| e.to_string())?;
    clean_auditor.inspect_raw_block(0, &valid_raw, Some(48_000));
    let clean_report = clean_auditor.finalize_report();
    assert!(clean_report.is_clean());
    assert!(clean_report.summary_zh.contains("全部校验通过"));
    Ok(())
}
