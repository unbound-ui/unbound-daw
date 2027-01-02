use super::{
    ChannelLayoutPreset, ContainerPackingKind, ExclusiveModePolicy, FormatCompatibilityVerdict,
    SpeakerBit, WasapiExclusiveFormatError, WaveFormatExtensibleSpec, WaveFormatSubType,
    audit_format_candidates, bytes_to_frames_exact, check_exclusive_mix_compatibility,
    decode_channel_mask, encode_wave_format_extensible_le, expected_avg_bytes_per_sec,
    expected_block_align, frames_to_bytes, parse_wave_format_extensible_le,
    validate_exclusive_format, validate_int_padding_samples,
};

fn stereo_24_in_32_48k() -> WaveFormatExtensibleSpec {
    WaveFormatExtensibleSpec {
        format_tag: 0xFFFE,
        channels: 2,
        samples_per_sec: 48_000,
        avg_bytes_per_sec: 384_000,
        block_align: 8,
        bits_per_sample: 32,
        cb_size: 22,
        valid_bits_per_sample: 24,
        channel_mask: ChannelLayoutPreset::Stereo.channel_mask(),
        sub_format: WaveFormatSubType::Pcm,
    }
}

#[test]
fn validates_stereo_24_in_32_pcm() {
    let policy = ExclusiveModePolicy::standard();
    let spec = stereo_24_in_32_48k();
    let report = match validate_exclusive_format(&spec, &policy) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    assert_eq!(report.channels, 2);
    assert_eq!(report.samples_per_sec, 48_000);
    assert_eq!(report.block_align, 8);
    assert_eq!(report.container_bits, 32);
    assert_eq!(report.valid_bits, 24);
    assert_eq!(report.padding_bits, 8);
    assert_eq!(report.packing, ContainerPackingKind::PaddedContainer);
    assert_eq!(report.layout_preset, Some(ChannelLayoutPreset::Stereo));
    assert_eq!(
        report.active_speakers,
        vec![SpeakerBit::FrontLeft, SpeakerBit::FrontRight]
    );
    assert_eq!(report.speaker_counts.get("前左"), Some(&1));
    assert_eq!(report.speaker_counts.get("前右"), Some(&1));
    assert!(report.channel_bit_positions.contains(&0));
    assert!(report.channel_bit_positions.contains(&1));
}

#[test]
fn validates_surround_71_ieee_float() {
    let policy = ExclusiveModePolicy::standard();
    let spec = WaveFormatExtensibleSpec {
        format_tag: 0xFFFE,
        channels: 8,
        samples_per_sec: 96_000,
        avg_bytes_per_sec: 3_072_000,
        block_align: 32,
        bits_per_sample: 32,
        cb_size: 22,
        valid_bits_per_sample: 32,
        channel_mask: ChannelLayoutPreset::Surround71.channel_mask(),
        sub_format: WaveFormatSubType::IeeeFloat,
    };
    let report = match validate_exclusive_format(&spec, &policy) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    assert_eq!(report.packing, ContainerPackingKind::TightlyPacked);
    assert_eq!(report.layout_preset, Some(ChannelLayoutPreset::Surround71));
    assert_eq!(report.active_speakers.len(), 8);
}

#[test]
fn rejects_invalid_header_and_alignment() {
    let policy = ExclusiveModePolicy::standard();
    let mut bad_tag = stereo_24_in_32_48k();
    bad_tag.format_tag = 0x0001;
    assert_eq!(
        validate_exclusive_format(&bad_tag, &policy),
        Err(WasapiExclusiveFormatError::InvalidFormatTag { actual: 0x0001 })
    );

    let mut bad_cb = stereo_24_in_32_48k();
    bad_cb.cb_size = 18;
    assert_eq!(
        validate_exclusive_format(&bad_cb, &policy),
        Err(WasapiExclusiveFormatError::InvalidCbSize { actual: 18 })
    );

    let mut bad_align = stereo_24_in_32_48k();
    bad_align.block_align = 6;
    assert_eq!(
        validate_exclusive_format(&bad_align, &policy),
        Err(WasapiExclusiveFormatError::BlockAlignMismatch {
            expected: 8,
            actual: 6,
        })
    );

    let mut bad_rate = stereo_24_in_32_48k();
    bad_rate.avg_bytes_per_sec = 192_000;
    assert_eq!(
        validate_exclusive_format(&bad_rate, &policy),
        Err(WasapiExclusiveFormatError::AvgBytesPerSecMismatch {
            expected: 384_000,
            actual: 192_000,
        })
    );
}

#[test]
fn rejects_invalid_channel_mask_and_valid_bits() {
    let policy = ExclusiveModePolicy::standard();
    let mut unknown_bit = stereo_24_in_32_48k();
    unknown_bit.channel_mask = 0x0004_0001;
    assert_eq!(
        validate_exclusive_format(&unknown_bit, &policy),
        Err(WasapiExclusiveFormatError::UnknownChannelMaskBits {
            mask: 0x0004_0001,
            unknown_bits: 0x0004_0000,
        })
    );

    let mut count_mismatch = stereo_24_in_32_48k();
    count_mismatch.channel_mask = ChannelLayoutPreset::Mono.channel_mask();
    assert_eq!(
        validate_exclusive_format(&count_mismatch, &policy),
        Err(WasapiExclusiveFormatError::ChannelMaskCountMismatch {
            mask_bits: 1,
            channels: 2,
        })
    );

    let mut invalid_bits = stereo_24_in_32_48k();
    invalid_bits.valid_bits_per_sample = 36;
    assert_eq!(
        validate_exclusive_format(&invalid_bits, &policy),
        Err(WasapiExclusiveFormatError::InvalidValidBitDepth {
            valid: 36,
            container: 32,
        })
    );
}

#[test]
fn checks_float_requires_full_valid_bits() {
    let policy = ExclusiveModePolicy::standard();
    let spec = WaveFormatExtensibleSpec {
        format_tag: 0xFFFE,
        channels: 2,
        samples_per_sec: 48_000,
        avg_bytes_per_sec: 384_000,
        block_align: 8,
        bits_per_sample: 32,
        cb_size: 22,
        valid_bits_per_sample: 24,
        channel_mask: ChannelLayoutPreset::Stereo.channel_mask(),
        sub_format: WaveFormatSubType::IeeeFloat,
    };
    assert_eq!(
        validate_exclusive_format(&spec, &policy),
        Err(WasapiExclusiveFormatError::InvalidValidBitDepth {
            valid: 24,
            container: 32,
        })
    );
}

#[test]
fn verifies_frame_byte_math_and_padding() {
    assert_eq!(expected_block_align(2, 24), Ok(6));
    assert_eq!(expected_avg_bytes_per_sec(48_000, 6), Ok(288_000));
    assert_eq!(frames_to_bytes(512, 8), Ok(4_096));
    assert_eq!(bytes_to_frames_exact(4_096, 8), Ok(512));
    assert_eq!(
        bytes_to_frames_exact(4_095, 8),
        Err(WasapiExclusiveFormatError::UnalignedBufferLength {
            byte_len: 4_095,
            block_align: 8,
        })
    );
    assert_eq!(
        validate_int_padding_samples(&[0x1234_5600, 0x00FF_0000], 24, 32),
        Ok(())
    );
    assert_eq!(
        validate_int_padding_samples(&[0x1234_5601], 24, 32),
        Err(WasapiExclusiveFormatError::NonZeroPaddingBits {
            index: 0,
            value: 0x1234_5601,
            mask: 0xFF,
        })
    );
}

#[test]
fn checks_mix_compatibility_and_audit() {
    let policy = ExclusiveModePolicy::standard();
    let req = stereo_24_in_32_48k();
    let exact = check_exclusive_mix_compatibility(&req, &req, &policy);
    assert_eq!(exact, Ok(FormatCompatibilityVerdict::ExactMatch));

    let mut fallback_dev = stereo_24_in_32_48k();
    fallback_dev.valid_bits_per_sample = 32;
    assert_eq!(
        check_exclusive_mix_compatibility(&req, &fallback_dev, &policy),
        Ok(FormatCompatibilityVerdict::CompatibleValidBitsFallback {
            target_valid_bits: 32,
        })
    );

    let mut incompatible = stereo_24_in_32_48k();
    incompatible.samples_per_sec = 44_100;
    incompatible.avg_bytes_per_sec = 352_800;
    match check_exclusive_mix_compatibility(&req, &incompatible, &policy) {
        Ok(FormatCompatibilityVerdict::Incompatible { reasons }) => {
            assert!(!reasons.is_empty());
        }
        other => assert!(false, "期望不兼容结论，实际为 {other:?}"),
    }

    let mut bad = stereo_24_in_32_48k();
    bad.sub_format = WaveFormatSubType::Custom([0x11; 16]);
    let summary = audit_format_candidates(&[req, fallback_dev, bad], &policy);
    assert_eq!(summary.total_candidates, 3);
    assert_eq!(summary.accepted_count, 2);
    assert_eq!(summary.rejected_count, 1);
    assert!(summary.accepted_sample_rates.contains(&48_000));
    assert_eq!(summary.packing_counts.get("容器填充封装"), Some(&1));
    assert_eq!(summary.packing_counts.get("紧凑封装"), Some(&1));
}

#[test]
fn roundtrips_le_binary_and_mask_decode() {
    let spec = stereo_24_in_32_48k();
    let encoded = match encode_wave_format_extensible_le(&spec) {
        Ok(bytes) => bytes,
        Err(err) => {
            assert!(false, "编码失败：{err}");
            return;
        }
    };
    let parsed = match parse_wave_format_extensible_le(&encoded) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "解析失败：{err}");
            return;
        }
    };
    assert_eq!(parsed, spec);
    assert_eq!(
        parse_wave_format_extensible_le(&encoded[..20]),
        Err(WasapiExclusiveFormatError::InvalidBufferLength {
            expected: 40,
            actual: 20,
        })
    );
    let mask_speakers = decode_channel_mask(ChannelLayoutPreset::Surround51Side.channel_mask());
    assert_eq!(mask_speakers.len(), 6);
    assert_eq!(mask_speakers[4], SpeakerBit::SideLeft);
    assert_eq!(mask_speakers[5], SpeakerBit::SideRight);
}
