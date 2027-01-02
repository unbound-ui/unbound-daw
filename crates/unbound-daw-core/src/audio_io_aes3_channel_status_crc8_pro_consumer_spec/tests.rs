use super::{
    Aes3Error, AudioContentFlag, ChannelMode, ChannelStatusMode, ClockAccuracy, CrcPolicy,
    CrcStatus, LockStatus, PreEmphasis, SampleRateCode, audit_channel_status_blocks,
    compute_aes3_crc8, decode_pre_emphasis, expected_block_bits, expected_block_bytes,
    pack_lsb_first_bits, parse_channel_status_bits, parse_channel_status_block,
    stamp_professional_crc, unpack_lsb_first_bits, verify_aes3_crc8,
};

fn build_pro_block(byte0: u8, byte1: u8, byte2: u8) -> [u8; 24] {
    let mut block = [0u8; 24];
    block[0] = byte0;
    block[1] = byte1;
    block[2] = byte2;
    let _ = stamp_professional_crc(&mut block);
    block
}

#[test]
fn dimensions_match_aes3_192_bit_block() {
    assert_eq!(expected_block_bytes(), 24);
    assert_eq!(expected_block_bits(), 192);
}

#[test]
fn professional_crc8_valid_and_detects_single_bit_flip() {
    let byte0 = 0x01 | (0b110 << 2) | (0b01 << 6);
    let mut block = build_pro_block(byte0, 0x04, 0x01 | (0b101 << 3));
    let expected = compute_aes3_crc8(&block[..23]);
    assert_eq!(block[23], expected);
    assert_eq!(
        verify_aes3_crc8(&block),
        CrcStatus::Valid {
            expected,
            actual: expected,
        }
    );

    block[7] ^= 0x08;
    match verify_aes3_crc8(&block) {
        CrcStatus::Invalid {
            expected: e,
            actual: a,
        } => {
            assert_ne!(e, a);
        }
        _ => assert!(false),
    }
}

#[test]
fn parse_professional_50_15_emphasis_48k_stereo_24bit() -> Result<(), Aes3Error> {
    let byte0 = 0x01 | (0b110 << 2) | (0b01 << 6);
    let byte1 = 0x04;
    let byte2 = 0b001 | (0b101 << 3);
    let block = build_pro_block(byte0, byte1, byte2);

    let parsed = parse_channel_status_block(&block, CrcPolicy::RequiredForProfessional)?;
    assert_eq!(parsed.mode, ChannelStatusMode::Professional);
    assert_eq!(parsed.content, AudioContentFlag::LinearPcm);
    assert_eq!(parsed.pre_emphasis, PreEmphasis::MicroSec50_15);
    assert_eq!(parsed.lock_status, LockStatus::Locked);
    assert_eq!(parsed.sample_rate, SampleRateCode::Hz48000);
    assert_eq!(parsed.channel_mode, ChannelMode::Stereophonic);
    assert_eq!(parsed.max_word_length_bits, Some(24));
    assert_eq!(parsed.source_word_length_bits, Some(24));
    assert_eq!(parsed.copyright_asserted, None);
    assert_eq!(parsed.clock_accuracy, ClockAccuracy::NotApplicable);
    assert!(matches!(parsed.crc_status, CrcStatus::Valid { .. }));
    Ok(())
}

#[test]
fn parse_professional_ccitt_j17_unlocked_44k1_non_audio() -> Result<(), Aes3Error> {
    let byte0 = 0x01 | 0x02 | (0b111 << 2) | 0x20 | (0b10 << 6);
    let block = build_pro_block(byte0, 0x02, 0b000 | (0b011 << 3));

    let parsed = parse_channel_status_block(&block, CrcPolicy::StrictAllModes)?;
    assert_eq!(parsed.content, AudioContentFlag::NonAudioData);
    assert_eq!(parsed.pre_emphasis, PreEmphasis::CcittJ17);
    assert_eq!(parsed.lock_status, LockStatus::Unlocked);
    assert_eq!(parsed.sample_rate, SampleRateCode::Hz44100);
    assert_eq!(parsed.channel_mode, ChannelMode::SingleChannel);
    assert_eq!(parsed.max_word_length_bits, Some(20));
    assert_eq!(parsed.source_word_length_bits, Some(16));
    Ok(())
}

#[test]
fn parse_professional_pre_emphasis_all_codes() {
    let pro = ChannelStatusMode::Professional;
    assert_eq!(
        decode_pre_emphasis(pro, 0x01 | (0b000 << 2)),
        PreEmphasis::NotIndicated
    );
    assert_eq!(
        decode_pre_emphasis(pro, 0x01 | (0b100 << 2)),
        PreEmphasis::None
    );
    assert_eq!(
        decode_pre_emphasis(pro, 0x01 | (0b110 << 2)),
        PreEmphasis::MicroSec50_15
    );
    assert_eq!(
        decode_pre_emphasis(pro, 0x01 | (0b111 << 2)),
        PreEmphasis::CcittJ17
    );
    assert_eq!(
        decode_pre_emphasis(pro, 0x01 | (0b010 << 2)),
        PreEmphasis::Reserved(0b010)
    );
}

#[test]
fn parse_consumer_block_with_pre_emphasis_and_optional_crc() -> Result<(), Aes3Error> {
    let mut block = [0u8; 24];
    block[0] = 0x08 | 0x20;
    block[1] = 0x01;
    block[2] = 0x23;
    block[3] = 0b1010 | (0b01 << 4);
    block[4] = 0x01 | (0b101 << 1);

    let parsed = parse_channel_status_block(&block, CrcPolicy::RequiredForProfessional)?;
    assert_eq!(parsed.mode, ChannelStatusMode::Consumer);
    assert_eq!(parsed.pre_emphasis, PreEmphasis::MicroSec50_15);
    assert_eq!(parsed.copyright_asserted, Some(true));
    assert_eq!(parsed.four_channel_consumer, Some(true));
    assert_eq!(parsed.category_code, Some(0x01));
    assert_eq!(parsed.source_number, Some(0x03));
    assert_eq!(parsed.channel_number, Some(0x02));
    assert_eq!(parsed.sample_rate, SampleRateCode::Hz96000);
    assert_eq!(parsed.clock_accuracy, ClockAccuracy::LevelI);
    assert_eq!(parsed.max_word_length_bits, Some(24));
    assert_eq!(parsed.source_word_length_bits, Some(24));
    assert_eq!(parsed.crc_status, CrcStatus::NotApplicableConsumer);

    let strict_err = parse_channel_status_block(&block, CrcPolicy::StrictAllModes);
    assert!(matches!(strict_err, Err(Aes3Error::CrcMismatch { .. })));
    Ok(())
}

#[test]
fn lsb_first_bit_roundtrip_and_parse_bits() -> Result<(), Aes3Error> {
    let block = build_pro_block(0x01 | (0b100 << 2) | (0b11 << 6), 0x01, 0x01);
    let bits = unpack_lsb_first_bits(&block);
    let repacked = pack_lsb_first_bits(&bits)?;
    assert_eq!(repacked, block);

    let parsed = parse_channel_status_bits(&bits, CrcPolicy::RequiredForProfessional)?;
    assert_eq!(parsed.sample_rate, SampleRateCode::Hz32000);
    assert_eq!(parsed.pre_emphasis, PreEmphasis::None);
    assert_eq!(parsed.channel_mode, ChannelMode::TwoChannel);
    Ok(())
}

#[test]
fn invalid_lengths_and_crc_mismatch_emit_chinese_errors() {
    let short_err = parse_channel_status_block(&[0u8; 10], CrcPolicy::SkipCheck);
    match short_err {
        Err(err) => {
            let msg = err.to_string();
            assert!(msg.contains("长度无效"));
            assert!(msg.contains("24"));
            assert!(msg.contains("10"));
        }
        Ok(_) => assert!(false),
    }

    let bits_err = pack_lsb_first_bits(&[false; 100]);
    match bits_err {
        Err(err) => {
            let msg = err.to_string();
            assert!(msg.contains("比特流长度无效"));
            assert!(msg.contains("192"));
        }
        Ok(_) => assert!(false),
    }

    let mut bad_pro = build_pro_block(0x01, 0x00, 0x00);
    bad_pro[23] ^= 0xFF;
    let crc_err = parse_channel_status_block(&bad_pro, CrcPolicy::RequiredForProfessional);
    match crc_err {
        Err(err) => {
            let msg = err.to_string();
            assert!(msg.contains("CRC-8 校验失败"));
        }
        Ok(_) => assert!(false),
    }
}

#[test]
fn batch_audit_aggregates_modes_crc_and_pre_emphasis() {
    let pro_ok = build_pro_block(0x01 | (0b110 << 2), 0x00, 0x00);
    let mut pro_bad = build_pro_block(0x01 | (0b100 << 2), 0x00, 0x00);
    pro_bad[23] ^= 0x01;
    let mut consumer = [0u8; 24];
    consumer[0] = 0x00;

    let slices: [&[u8]; 3] = [&pro_ok, &pro_bad, &consumer];
    let report = audit_channel_status_blocks(&slices, CrcPolicy::RequiredForProfessional);

    assert_eq!(report.total_blocks, 3);
    assert_eq!(report.professional_blocks, 2);
    assert_eq!(report.consumer_blocks, 1);
    assert_eq!(report.crc_valid_blocks, 1);
    assert_eq!(report.crc_invalid_blocks, 1);
    assert_eq!(report.crc_skipped_blocks, 1);
    assert_eq!(
        report.pre_emphasis_counts.get(&PreEmphasis::MicroSec50_15),
        Some(&1)
    );
    assert_eq!(report.pre_emphasis_counts.get(&PreEmphasis::None), Some(&1));
}
