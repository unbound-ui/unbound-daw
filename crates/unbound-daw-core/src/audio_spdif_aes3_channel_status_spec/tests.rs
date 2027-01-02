use super::{
    AudioContentType, BiphaseStreamValidator, ChannelStatusBlock, ChannelStatusError,
    ChannelStatusFormat, ConsumerChannelStatus, ConsumerClockAccuracy, ConsumerPreEmphasis,
    DigitalAudioReference, Iec60958Subframe, ProfessionalChannelMode, ProfessionalChannelStatus,
    ProfessionalPreEmphasis, ProfessionalUserBitsMode, SamplingFrequency, ScmsCopyPolicy,
    ScmsStatus, SubframePreamble, ValidationErrorKind, WordLengthSpec, compute_aes3_crc8,
    verify_aes3_crc8,
};

fn build_wire_stream_for_blocks(
    channel_a: &[u8; 24],
    channel_b: &[u8; 24],
    initial_level: bool,
) -> Vec<u64> {
    let mut frames = Vec::with_capacity(384);
    let mut level = initial_level;
    for frame_idx in 0..192usize {
        let byte_idx = frame_idx / 8;
        let bit_idx = frame_idx % 8;
        let c_a = ((channel_a[byte_idx] >> bit_idx) & 1) != 0;
        let c_b = ((channel_b[byte_idx] >> bit_idx) & 1) != 0;

        let preamble_a = if frame_idx == 0 {
            SubframePreamble::B
        } else {
            SubframePreamble::M
        };
        let sf_a = Iec60958Subframe::new_with_even_parity(
            preamble_a,
            (frame_idx as u32) * 257,
            false,
            frame_idx % 2 == 0,
            c_a,
        );
        let (wire_a, next_level) = sf_a.encode_biphase(level);
        level = next_level;
        frames.push(wire_a);

        let sf_b = Iec60958Subframe::new_with_even_parity(
            SubframePreamble::W,
            ((frame_idx as u32) * 513) & 0x00FF_FFFF,
            false,
            frame_idx % 3 == 0,
            c_b,
        );
        let (wire_b, next_level_b) = sf_b.encode_biphase(level);
        level = next_level_b;
        frames.push(wire_b);
    }
    frames
}

#[test]
fn consumer_spdif_round_trip_and_scms_policies() -> Result<(), String> {
    let status = ConsumerChannelStatus {
        content_type: AudioContentType::LinearPcm,
        pre_emphasis: ConsumerPreEmphasis::PreEmphasis50Us15UsTwoChannel,
        scms: ScmsStatus::from_bits(false, true, 0x01),
        source_number: 3,
        channel_number: 1,
        sampling_frequency: SamplingFrequency::Hz96000,
        clock_accuracy: ConsumerClockAccuracy::Level1High,
        word_length: WordLengthSpec::Exact {
            max_bits: 24,
            active_bits: 24,
        },
        original_sampling_frequency_code: 0x0D,
        raw_tail: [0u8; 19],
    };
    assert_eq!(status.scms.policy, ScmsCopyPolicy::CopyOncePermitted);
    assert_eq!(status.sampling_frequency.to_hz(), Some(96_000));
    assert_eq!(status.word_length.max_bits(), 24);
    assert_eq!(status.word_length.active_bits(), Some(24));

    let block = ChannelStatusBlock::Consumer(status.clone());
    assert_eq!(block.format(), ChannelStatusFormat::ConsumerSpdif);
    let encoded = block.encode().map_err(|e| e.to_string())?;
    let decoded = ChannelStatusBlock::decode(&encoded).map_err(|e| e.to_string())?;
    assert_eq!(decoded, ChannelStatusBlock::Consumer(status));

    let unlimited = ScmsStatus::from_bits(true, false, 0x00);
    assert_eq!(unlimited.policy, ScmsCopyPolicy::CopyPermittedUnlimited);

    let prohibited = ScmsStatus::from_bits(false, false, 0x01);
    assert_eq!(prohibited.policy, ScmsCopyPolicy::CopyProhibited);

    let all_rates = [
        (SamplingFrequency::Hz22050, Some(22_050)),
        (SamplingFrequency::Hz24000, Some(24_000)),
        (SamplingFrequency::Hz32000, Some(32_000)),
        (SamplingFrequency::Hz44100, Some(44_100)),
        (SamplingFrequency::Hz48000, Some(48_000)),
        (SamplingFrequency::Hz88200, Some(88_200)),
        (SamplingFrequency::Hz96000, Some(96_000)),
        (SamplingFrequency::Hz176400, Some(176_400)),
        (SamplingFrequency::Hz192000, Some(192_000)),
        (SamplingFrequency::Hz768000, Some(768_000)),
        (SamplingFrequency::NotIndicated, None),
        (SamplingFrequency::UserDefined, None),
        (SamplingFrequency::Reserved(0x05), None),
    ];
    for (freq, hz) in all_rates {
        assert_eq!(freq.to_hz(), hz);
    }
    Ok(())
}

#[test]
fn professional_aes3_round_trip_and_crc8_verification() -> Result<(), String> {
    let mut status = ProfessionalChannelStatus {
        content_type: AudioContentType::LinearPcm,
        pre_emphasis: ProfessionalPreEmphasis::CcittJ17,
        source_locked: true,
        sampling_frequency: SamplingFrequency::Hz192000,
        frequency_pull_down: true,
        channel_mode: ProfessionalChannelMode::Stereophonic,
        user_bits_mode: ProfessionalUserBitsMode::Block192Bit,
        aux_bits_usage: 0b001,
        word_length: WordLengthSpec::Exact {
            max_bits: 24,
            active_bits: 23,
        },
        alignment_level_code: 0b01,
        multi_channel_byte: 0x02,
        reference_signal: DigitalAudioReference::Grade1,
        channel_origin: *b"DAW1",
        channel_destination: *b"OUTA",
        local_sample_address: 0x0012_3456,
        time_of_day_address: 0x00AB_CDEF,
        reliability_flags: 0x10,
        crc8: 0,
    };

    let block = ChannelStatusBlock::Professional(status.clone());
    assert_eq!(block.format(), ChannelStatusFormat::ProfessionalAes3);
    let encoded = block.encode().map_err(|e| e.to_string())?;
    verify_aes3_crc8(&encoded).map_err(|e| e.to_string())?;

    let mut payload = [0u8; 23];
    payload.copy_from_slice(&encoded[..23]);
    let expected_crc = compute_aes3_crc8(&payload);
    assert_eq!(encoded[23], expected_crc);
    status.crc8 = expected_crc;

    let decoded = ChannelStatusBlock::decode(&encoded).map_err(|e| e.to_string())?;
    assert_eq!(decoded, ChannelStatusBlock::Professional(status));

    let mut corrupted = encoded;
    corrupted[14] ^= 0x01;
    let err = match ChannelStatusBlock::decode(&corrupted) {
        Err(e) => e,
        Ok(_) => return Err(String::from("篡改数据后应触发 CRC-8 校验失败")),
    };
    assert!(matches!(err, ChannelStatusError::CrcMismatch { .. }));
    assert!(err.to_string().contains("CRC-8"));
    Ok(())
}

#[test]
fn channel_status_error_messages_are_chinese_and_exhaustive() {
    let err_len = ChannelStatusBlock::decode(&[0u8; 10]);
    assert!(matches!(
        err_len,
        Err(ChannelStatusError::InvalidBlockLength {
            found: 10,
            required: 24
        })
    ));
    if let Err(e) = err_len {
        assert!(e.to_string().contains("通道状态块字节长度无效"));
    }

    let mut bad_mode = [0u8; 24];
    bad_mode[0] = 0b0100_0000;
    let err_mode = ChannelStatusBlock::decode(&bad_mode);
    assert!(matches!(
        err_mode,
        Err(ChannelStatusError::UnsupportedChannelStatusMode { mode_bits: 1 })
    ));
    if let Err(e) = err_mode {
        assert!(e.to_string().contains("不支持的消费级通道状态模式编码"));
    }

    let mut bad_word_len = [0u8; 24];
    bad_word_len[4] = 0b0000_0110;
    let err_word = ChannelStatusBlock::decode(&bad_word_len);
    assert!(matches!(
        err_word,
        Err(ChannelStatusError::InvalidSampleWordLength {
            max_24_bit: false,
            raw_code: 0b011
        })
    ));
    if let Err(e) = err_word {
        assert!(e.to_string().contains("采样字长编码无效"));
    }

    let bad_label = ProfessionalChannelStatus {
        content_type: AudioContentType::NonPcmData,
        pre_emphasis: ProfessionalPreEmphasis::None,
        source_locked: false,
        sampling_frequency: SamplingFrequency::Hz48000,
        frequency_pull_down: false,
        channel_mode: ProfessionalChannelMode::TwoChannel,
        user_bits_mode: ProfessionalUserBitsMode::Default,
        aux_bits_usage: 0,
        word_length: WordLengthSpec::NotIndicated { max_bits: 20 },
        alignment_level_code: 0,
        multi_channel_byte: 0,
        reference_signal: DigitalAudioReference::NotReference,
        channel_origin: [0xFF, b'A', b'B', b'C'],
        channel_destination: *b"DEST",
        local_sample_address: 0,
        time_of_day_address: 0,
        reliability_flags: 0,
        crc8: 0,
    };
    let err_ascii = ChannelStatusBlock::Professional(bad_label).encode();
    assert!(matches!(
        err_ascii,
        Err(ChannelStatusError::NonAsciiChannelLabel {
            field_name: "channel_origin"
        })
    ));
    if let Err(e) = err_ascii {
        assert!(e.to_string().contains("非可见 ASCII"));
    }
}

#[test]
fn subframe_biphase_encode_decode_and_fault_injection() -> Result<(), String> {
    let subframes = [
        Iec60958Subframe::new_with_even_parity(SubframePreamble::B, 0x00A5_5A3C, false, true, true),
        Iec60958Subframe::new_with_even_parity(
            SubframePreamble::M,
            0x0012_3456,
            true,
            false,
            false,
        ),
        Iec60958Subframe::new_with_even_parity(
            SubframePreamble::W,
            0x00FF_00FF,
            false,
            false,
            true,
        ),
    ];

    let mut level = false;
    for sf in subframes {
        sf.verify_parity().map_err(|e| e.to_string())?;
        let (wire, next_level) = sf.encode_biphase(level);
        let (decoded, decoded_next_level) =
            Iec60958Subframe::decode_biphase(wire, level).map_err(|e| e.to_string())?;
        assert_eq!(decoded, sf);
        assert_eq!(decoded_next_level, next_level);
        level = next_level;
    }

    let sf = Iec60958Subframe::new_with_even_parity(
        SubframePreamble::M,
        0x0055_AA11,
        false,
        false,
        false,
    );
    let (wire, _) = sf.encode_biphase(false);

    let bad_preamble_wire = wire ^ (1u64 << 63);
    let err_pre = Iec60958Subframe::decode_biphase(bad_preamble_wire, false);
    assert!(matches!(
        err_pre,
        Err(ChannelStatusError::InvalidSubframePreamble { .. })
    ));
    if let Err(e) = err_pre {
        assert!(e.to_string().contains("子帧前导码非法"));
    }

    let bmc_violation_wire = wire ^ (1u64 << 55);
    let err_bmc = Iec60958Subframe::decode_biphase(bmc_violation_wire, false);
    assert!(matches!(
        err_bmc,
        Err(ChannelStatusError::BiphaseMarkViolation { slot_index: 4 })
    ));
    if let Err(e) = err_bmc {
        assert!(e.to_string().contains("双相标码边界跳变违例"));
    }

    let mut parity_broken = sf;
    parity_broken.parity = !parity_broken.parity;
    let (parity_wire, _) = parity_broken.encode_biphase(false);
    let err_par = Iec60958Subframe::decode_biphase(parity_wire, false);
    assert!(matches!(
        err_par,
        Err(ChannelStatusError::SubframeParityError { .. })
    ));
    if let Err(e) = err_par {
        assert!(e.to_string().contains("子帧偶校验失败"));
    }

    Ok(())
}

#[test]
fn biphase_stream_validator_assembles_192_frames_and_counts_errors() -> Result<(), String> {
    let pro_a = ProfessionalChannelStatus {
        content_type: AudioContentType::LinearPcm,
        pre_emphasis: ProfessionalPreEmphasis::None,
        source_locked: true,
        sampling_frequency: SamplingFrequency::Hz48000,
        frequency_pull_down: false,
        channel_mode: ProfessionalChannelMode::Stereophonic,
        user_bits_mode: ProfessionalUserBitsMode::Default,
        aux_bits_usage: 0b001,
        word_length: WordLengthSpec::Exact {
            max_bits: 24,
            active_bits: 24,
        },
        alignment_level_code: 0,
        multi_channel_byte: 0,
        reference_signal: DigitalAudioReference::Grade2,
        channel_origin: *b"MIX1",
        channel_destination: *b"AESL",
        local_sample_address: 48_000,
        time_of_day_address: 96_000,
        reliability_flags: 0,
        crc8: 0,
    };
    let mut pro_b = pro_a.clone();
    pro_b.channel_destination = *b"AESR";

    let raw_a = ChannelStatusBlock::Professional(pro_a)
        .encode()
        .map_err(|e| e.to_string())?;
    let raw_b = ChannelStatusBlock::Professional(pro_b)
        .encode()
        .map_err(|e| e.to_string())?;

    let wire_stream = build_wire_stream_for_blocks(&raw_a, &raw_b, false);
    assert_eq!(wire_stream.len(), 384);

    let mut validator = BiphaseStreamValidator::default();
    let mut completed = Vec::new();
    for &wire in &wire_stream {
        if let Some(pair) = validator
            .push_wire_subframe(wire)
            .map_err(|e| e.to_string())?
        {
            completed.push(pair);
        }
    }

    assert_eq!(completed.len(), 1);
    assert_eq!(completed[0].channel_a_raw, raw_a);
    assert_eq!(completed[0].channel_b_raw, raw_b);
    assert!(completed[0].channel_a_parsed.is_ok());
    assert!(completed[0].channel_b_parsed.is_ok());

    let report = validator.report();
    assert_eq!(report.total_subframes, 384);
    assert_eq!(report.valid_subframes, 384);
    assert_eq!(report.completed_blocks, 1);
    assert_eq!(report.parity_error_count, 0);
    assert_eq!(report.biphase_violation_count, 0);
    assert_eq!(report.preamble_sync_error_count, 0);
    assert_eq!(report.channel_status_error_count, 0);
    assert!(report.is_synced);
    assert_eq!(report.current_frame_index, 0);
    assert_eq!(report.seen_preambles.len(), 3);
    assert!(report.seen_preambles.contains(&SubframePreamble::B));
    assert!(report.seen_preambles.contains(&SubframePreamble::M));
    assert!(report.seen_preambles.contains(&SubframePreamble::W));

    let mut fault_validator = BiphaseStreamValidator::new(false);
    let m_first =
        Iec60958Subframe::new_with_even_parity(SubframePreamble::M, 1, false, false, false);
    let (m_wire, next_lvl) = m_first.encode_biphase(false);
    let err_unsynced = fault_validator.push_wire_subframe(m_wire);
    assert!(matches!(
        err_unsynced,
        Err(ChannelStatusError::UnexpectedPreambleSequence {
            expected: SubframePreamble::B,
            actual: SubframePreamble::M,
            frame_index: 0
        })
    ));
    if let Err(e) = err_unsynced {
        assert!(e.to_string().contains("子帧前导码同步边界错位"));
    }

    let b_sf = Iec60958Subframe::new_with_even_parity(SubframePreamble::B, 2, false, false, false);
    let (b_wire, lvl_after_b) = b_sf.encode_biphase(next_lvl);
    assert!(fault_validator.push_wire_subframe(b_wire).is_ok());

    let mut bad_parity_w =
        Iec60958Subframe::new_with_even_parity(SubframePreamble::W, 3, false, false, false);
    bad_parity_w.parity = !bad_parity_w.parity;
    let (bad_par_wire, lvl_after_par) = bad_parity_w.encode_biphase(lvl_after_b);
    assert!(matches!(
        fault_validator.push_wire_subframe(bad_par_wire),
        Err(ChannelStatusError::SubframeParityError { .. })
    ));

    let good_w =
        Iec60958Subframe::new_with_even_parity(SubframePreamble::W, 4, false, false, false);
    let (bmc_bad_wire, _) = good_w.encode_biphase(lvl_after_par);
    assert!(matches!(
        fault_validator.push_wire_subframe(bmc_bad_wire ^ (1u64 << 55)),
        Err(ChannelStatusError::BiphaseMarkViolation { .. })
    ));

    let fault_report = fault_validator.report();
    assert_eq!(fault_report.preamble_sync_error_count, 1);
    assert_eq!(fault_report.parity_error_count, 1);
    assert_eq!(fault_report.biphase_violation_count, 1);
    assert_eq!(
        fault_report
            .error_breakdown
            .get(&ValidationErrorKind::PreambleSyncDrift),
        Some(&1)
    );
    assert_eq!(
        fault_report
            .error_breakdown
            .get(&ValidationErrorKind::ParityError),
        Some(&1)
    );
    assert_eq!(
        fault_report
            .error_breakdown
            .get(&ValidationErrorKind::BiphaseViolation),
        Some(&1)
    );
    Ok(())
}
