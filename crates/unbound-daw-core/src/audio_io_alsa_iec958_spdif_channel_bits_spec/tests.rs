use super::{
    AudioContentType, ChannelStatusBlock, ChannelStatusMode, ChannelStatusRegistry, ClockAccuracy,
    ConsumerCategory, ConsumerEmphasis, ConsumerStatus, Iec958Error, ProfessionalChannelMode,
    ProfessionalEmphasis, ProfessionalStatus, SampleRate, WordLength, compute_aes3_crc8,
    default_consumer_pcm_bytes, default_professional_pcm_bytes, verify_aes3_crc8,
};

#[test]
fn consumer_round_trip_48k_24bit() {
    let status = ConsumerStatus::default_pcm_48k_24bit();
    let block = match ChannelStatusBlock::encode_consumer(&status) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "编码失败: {err}");
            return;
        }
    };
    assert_eq!(block.mode(), ChannelStatusMode::Consumer);
    assert!(!block.is_non_audio());
    assert_eq!(block.decode_consumer(), Ok(status));
}

#[test]
fn consumer_non_pcm_passthrough_and_emphasis() {
    let status = ConsumerStatus {
        content_type: AudioContentType::NonPcm,
        copy_permitted: false,
        emphasis: ConsumerEmphasis::FiftyFifteenUs,
        category: ConsumerCategory::CompactDisc,
        is_original: false,
        source_number: 3,
        channel_number: 7,
        sample_rate: SampleRate::Hz44100,
        clock_accuracy: ClockAccuracy::Level1,
        max_word_length_24: false,
        word_length: WordLength::Bits16,
        original_sample_rate: SampleRate::Hz44100,
    };
    let raw = match status.encode_bytes() {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "编码失败: {err}");
            return;
        }
    };
    let block = match ChannelStatusBlock::from_slice(&raw) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "解析失败: {err}");
            return;
        }
    };
    assert!(block.is_non_audio());
    assert_eq!(block.decode_consumer(), Ok(status));
}

#[test]
fn consumer_rejects_invalid_reserved_fields() {
    let mut bad_mode = [0u8; 24];
    bad_mode[0] = 0x40;
    assert_eq!(
        ConsumerStatus::decode_bytes(&bad_mode),
        Err(Iec958Error::InvalidConsumerMode { raw_mode: 1 })
    );

    let mut bad_emph = [0u8; 24];
    bad_emph[0] = 0x10;
    assert_eq!(
        ConsumerStatus::decode_bytes(&bad_emph),
        Err(Iec958Error::ReservedConsumerEmphasis { raw_emphasis: 0x10 })
    );

    let mut bad_fs = [0u8; 24];
    bad_fs[3] = 0x0F;
    assert_eq!(
        ConsumerStatus::decode_bytes(&bad_fs),
        Err(Iec958Error::ReservedConsumerSampleRate { raw_fs: 0x0F })
    );

    let mut bad_clock = [0u8; 24];
    bad_clock[3] = 0x30;
    assert_eq!(
        ConsumerStatus::decode_bytes(&bad_clock),
        Err(Iec958Error::ReservedConsumerClockAccuracy)
    );

    let mut bad_b3_res = [0u8; 24];
    bad_b3_res[3] = 0x80;
    assert_eq!(
        ConsumerStatus::decode_bytes(&bad_b3_res),
        Err(Iec958Error::ReservedConsumerByte3Bits { raw_bits: 0x80 })
    );

    let mut bad_word = [0u8; 24];
    bad_word[4] = 0x06;
    assert_eq!(
        ConsumerStatus::decode_bytes(&bad_word),
        Err(Iec958Error::ReservedConsumerWordLength { raw_word: 0x03 })
    );
}

#[test]
fn professional_round_trip_and_crc_validation() {
    let status = ProfessionalStatus {
        content_type: AudioContentType::LinearPcm,
        emphasis: ProfessionalEmphasis::CcittJ17,
        sample_locked: true,
        sample_rate: SampleRate::Hz96000,
        pull_down: true,
        channel_mode: ProfessionalChannelMode::TwoChannel,
        user_bits_management: 5,
        aux_bits_usage: 2,
        word_length: WordLength::Bits24,
        alignment_level: 1,
        local_sample_address: 0x1234_5678,
        time_of_day_address: 0x9ABC_DEF0,
        reliability_flags: 0x03,
    };
    let mut raw = match status.encode_bytes() {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "编码失败: {err}");
            return;
        }
    };
    assert!(verify_aes3_crc8(&raw));
    let block = match ChannelStatusBlock::from_bytes(raw) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "校验失败: {err}");
            return;
        }
    };
    assert_eq!(block.mode(), ChannelStatusMode::Professional);
    assert_eq!(block.decode_professional(), Ok(status));

    raw[23] ^= 0xFF;
    assert!(!verify_aes3_crc8(&raw));
    let err = ChannelStatusBlock::from_bytes(raw);
    assert!(matches!(
        err,
        Err(Iec958Error::InvalidProfessionalCrc { .. })
    ));
}

#[test]
fn professional_crc_matches_payload_helper() {
    let raw = match default_professional_pcm_bytes(SampleRate::Hz48000, WordLength::Bits24) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "默认编码失败: {err}");
            return;
        }
    };
    let mut prefix = [0u8; 23];
    prefix.copy_from_slice(&raw[0..23]);
    assert_eq!(compute_aes3_crc8(&prefix), raw[23]);
}

#[test]
fn slice_length_and_mode_mismatch_errors() {
    let short = [0u8; 16];
    assert_eq!(
        ChannelStatusBlock::from_slice(&short),
        Err(Iec958Error::InvalidLength { actual: 16 })
    );

    let consumer_raw = match default_consumer_pcm_bytes(SampleRate::Hz48000, WordLength::Bits24) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "默认编码失败: {err}");
            return;
        }
    };
    let pro_raw = match default_professional_pcm_bytes(SampleRate::Hz48000, WordLength::Bits24) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "默认编码失败: {err}");
            return;
        }
    };
    assert_eq!(
        ProfessionalStatus::decode_bytes(&consumer_raw),
        Err(Iec958Error::ModeMismatch {
            expected: ChannelStatusMode::Professional,
            actual: ChannelStatusMode::Consumer,
        })
    );
    assert_eq!(
        ConsumerStatus::decode_bytes(&pro_raw),
        Err(Iec958Error::ModeMismatch {
            expected: ChannelStatusMode::Consumer,
            actual: ChannelStatusMode::Professional,
        })
    );
}

#[test]
fn registry_tracks_passthrough_and_checks_consistency() {
    let mut registry = ChannelStatusRegistry::new();
    assert!(registry.is_empty());

    let pcm_48 = match ChannelStatusBlock::encode_consumer(&ConsumerStatus::default_pcm_48k_24bit())
    {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "编码失败: {err}");
            return;
        }
    };
    let mut non_pcm = ConsumerStatus::default_pcm_48k_24bit();
    non_pcm.content_type = AudioContentType::NonPcm;
    let passthrough = match ChannelStatusBlock::encode_consumer(&non_pcm) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "编码失败: {err}");
            return;
        }
    };

    assert_eq!(registry.register("iec958:0", pcm_48), Ok(()));
    assert_eq!(registry.register("iec958:1", passthrough), Ok(()));
    assert_eq!(registry.len(), 2);
    assert!(registry.passthrough_names().contains("iec958:1"));
    assert_eq!(registry.validate_group_consistency(), Ok(()));

    assert_eq!(
        registry.register("   ", pcm_48),
        Err(Iec958Error::EmptyControlName)
    );
    assert_eq!(
        registry.register("iec958:0", pcm_48),
        Err(Iec958Error::DuplicateControlName {
            name: "iec958:0".to_string(),
        })
    );

    let pro_48 =
        match ChannelStatusBlock::encode_professional(&ProfessionalStatus::default_pcm_48k_24bit())
        {
            Ok(val) => val,
            Err(err) => {
                assert!(false, "编码失败: {err}");
                return;
            }
        };
    assert_eq!(registry.register("aes3:0", pro_48), Ok(()));
    assert!(matches!(
        registry.validate_group_consistency(),
        Err(Iec958Error::RegistryModeConflict { .. })
    ));
}
