use super::*;

fn stereo_float32_48k() -> WaveFormatExtensible {
    WaveFormatExtensible {
        format_tag: 0xFFFE,
        channels: 2,
        samples_per_sec: 48_000,
        avg_bytes_per_sec: 48_000 * 8,
        block_align: 8,
        bits_per_sample: 32,
        cb_size: 22,
        valid_bits_per_sample: 32,
        channel_mask: 0x0000_0003,
        sub_format: subformat_guid(WasapiSubFormat::IeeeFloat),
    }
}

fn surround51_pcm24_in_32_96k() -> WaveFormatExtensible {
    WaveFormatExtensible {
        format_tag: 0xFFFE,
        channels: 6,
        samples_per_sec: 96_000,
        avg_bytes_per_sec: 96_000 * 24,
        block_align: 24,
        bits_per_sample: 32,
        cb_size: 22,
        valid_bits_per_sample: 24,
        channel_mask: 0x0000_003F,
        sub_format: subformat_guid(WasapiSubFormat::Pcm),
    }
}

#[test]
fn guid_roundtrip_and_canonical_parse() {
    let pcm = subformat_guid(WasapiSubFormat::Pcm);
    let text = pcm.to_canonical_string();
    assert_eq!(text, "00000001-0000-0010-8000-00aa00389b71");
    let parsed = Guid::parse_canonical(&text);
    assert_eq!(parsed, Ok(pcm));

    let raw = pcm.to_le_bytes();
    assert_eq!(Guid::from_le_bytes(raw), pcm);
    assert_eq!(classify_subformat(&pcm), WasapiSubFormat::Pcm);

    let float_guid = subformat_guid(WasapiSubFormat::IeeeFloat);
    assert_eq!(
        float_guid.to_canonical_string(),
        "00000003-0000-0010-8000-00aa00389b71"
    );
    assert_eq!(classify_subformat(&float_guid), WasapiSubFormat::IeeeFloat);
}

#[test]
fn guid_parse_rejects_malformed_inputs() {
    assert!(Guid::parse_canonical("not-a-guid").is_err());
    assert!(Guid::parse_canonical("00000001-0000-0010-8000-00aa00389b7").is_err());
    assert!(Guid::parse_canonical("zzzzzzzz-0000-0010-8000-00aa00389b71").is_err());
}

#[test]
fn speaker_mask_decode_order_and_layout() {
    let mask_51 = 0x0000_003F;
    assert!(!mask_has_reserved_bits(mask_51));
    assert_eq!(mask_active_count(mask_51), 6);
    assert_eq!(classify_speaker_layout(mask_51), SpeakerLayout::Surround51);

    let order = channel_order_map(mask_51);
    assert_eq!(order.get(&SpeakerPosition::FrontLeft), Some(&0));
    assert_eq!(order.get(&SpeakerPosition::FrontRight), Some(&1));
    assert_eq!(order.get(&SpeakerPosition::FrontCenter), Some(&2));
    assert_eq!(order.get(&SpeakerPosition::LowFrequency), Some(&3));
    assert_eq!(order.get(&SpeakerPosition::BackLeft), Some(&4));
    assert_eq!(order.get(&SpeakerPosition::BackRight), Some(&5));

    let set = channel_position_set(0x0000_063F);
    assert_eq!(set.len(), 8);
    assert!(set.contains(&SpeakerPosition::SideLeft));
    assert!(set.contains(&SpeakerPosition::SideRight));
    assert_eq!(
        classify_speaker_layout(0x0000_063F),
        SpeakerLayout::Surround71
    );
    assert!(mask_has_reserved_bits(0x8000_0003));
}

#[test]
fn valid_formats_pass_strict_policy() {
    let stereo = validate_wave_format_extensible(&stereo_float32_48k(), ValidationPolicy::Strict);
    assert_eq!(
        stereo,
        Ok(ValidatedFormatSummary {
            sub_format: WasapiSubFormat::IeeeFloat,
            speaker_layout: SpeakerLayout::Stereo,
            channels: 2,
            samples_per_sec: 48_000,
            container_bits: 32,
            valid_bits: 32,
            active_mask_bits: 2,
            is_packed_valid_bits: true,
        })
    );

    let s51 =
        validate_wave_format_extensible(&surround51_pcm24_in_32_96k(), ValidationPolicy::Strict);
    assert_eq!(
        s51,
        Ok(ValidatedFormatSummary {
            sub_format: WasapiSubFormat::Pcm,
            speaker_layout: SpeakerLayout::Surround51,
            channels: 6,
            samples_per_sec: 96_000,
            container_bits: 32,
            valid_bits: 24,
            active_mask_bits: 6,
            is_packed_valid_bits: false,
        })
    );
}

#[test]
fn invalid_tag_cb_size_and_alignment_detected() {
    let mut fmt = stereo_float32_48k();
    fmt.format_tag = 0x0003;
    fmt.cb_size = 18;
    fmt.block_align = 4;
    fmt.avg_bytes_per_sec = 96_000;

    let res = validate_wave_format_extensible(&fmt, ValidationPolicy::Strict);
    assert!(res.is_err());
    if let Err(errs) = res {
        let codes: BTreeSet<ValidationIssueCode> = errs.iter().map(|e| e.code).collect();
        assert!(codes.contains(&ValidationIssueCode::InvalidFormatTag));
        assert!(codes.contains(&ValidationIssueCode::InvalidCbSize));
        assert!(codes.contains(&ValidationIssueCode::InvalidBlockAlign));
        assert!(codes.contains(&ValidationIssueCode::InvalidAvgBytesPerSec));
    }
}

#[test]
fn reserved_and_mismatched_channel_mask_rejected() {
    let mut fmt = stereo_float32_48k();
    fmt.channel_mask = 0x8000_0003;
    let res = validate_wave_format_extensible(&fmt, ValidationPolicy::Strict);
    assert!(res.is_err());
    if let Err(errs) = res {
        assert!(
            errs.iter()
                .any(|e| e.code == ValidationIssueCode::ReservedChannelMaskBits)
        );
    }

    fmt.channel_mask = 0x0000_0007;
    let res2 = validate_wave_format_extensible(&fmt, ValidationPolicy::Strict);
    assert!(res2.is_err());
    if let Err(errs) = res2 {
        assert!(
            errs.iter()
                .any(|e| e.code == ValidationIssueCode::ChannelMaskCountMismatch)
        );
    }
}

#[test]
fn zero_channel_mask_respects_policy() {
    let mut fmt = stereo_float32_48k();
    fmt.channel_mask = 0;

    let strict = validate_wave_format_extensible(&fmt, ValidationPolicy::Strict);
    assert!(strict.is_err());
    if let Err(errs) = strict {
        assert!(
            errs.iter()
                .any(|e| e.code == ValidationIssueCode::EmptyChannelMask)
        );
    }

    let allowed = validate_wave_format_extensible(&fmt, ValidationPolicy::AllowZeroChannelMask);
    assert!(allowed.is_ok());
}

#[test]
fn valid_bits_and_subformat_rules_enforced() {
    let mut fmt = stereo_float32_48k();
    fmt.valid_bits_per_sample = 24;
    let res = validate_wave_format_extensible(&fmt, ValidationPolicy::Strict);
    assert!(res.is_err());
    if let Err(errs) = res {
        assert!(
            errs.iter()
                .any(|e| e.code == ValidationIssueCode::SubFormatBitDepthMismatch)
        );
    }

    let mut pcm_overflow = surround51_pcm24_in_32_96k();
    pcm_overflow.valid_bits_per_sample = 40;
    let res2 = validate_wave_format_extensible(&pcm_overflow, ValidationPolicy::Strict);
    assert!(res2.is_err());
    if let Err(errs) = res2 {
        assert!(
            errs.iter()
                .any(|e| e.code == ValidationIssueCode::InvalidValidBitsPerSample)
        );
    }

    let mut unknown = stereo_float32_48k();
    unknown.sub_format = Guid {
        data1: 0xDEAD_BEEF,
        data2: 0x0001,
        data3: 0x0002,
        data4: [1, 2, 3, 4, 5, 6, 7, 8],
    };
    assert!(validate_wave_format_extensible(&unknown, ValidationPolicy::Strict).is_err());
    assert!(
        validate_wave_format_extensible(&unknown, ValidationPolicy::AllowNonStandardSubFormat)
            .is_ok()
    );
}

#[test]
fn normalize_and_compatibility_matrix() {
    let raw = WaveFormatExtensible {
        format_tag: 0,
        channels: 2,
        samples_per_sec: 48_000,
        avg_bytes_per_sec: 0,
        block_align: 0,
        bits_per_sample: 32,
        cb_size: 0,
        valid_bits_per_sample: 0,
        channel_mask: 0,
        sub_format: subformat_guid(WasapiSubFormat::IeeeFloat),
    };
    let normalized = normalize_extensible_format(&raw);
    assert!(normalized.is_ok());
    if let Ok(fmt) = normalized {
        assert_eq!(fmt.format_tag, 0xFFFE);
        assert_eq!(fmt.block_align, 8);
        assert_eq!(fmt.avg_bytes_per_sec, 384_000);
        assert_eq!(fmt.cb_size, 22);
        assert_eq!(fmt.valid_bits_per_sample, 32);
        assert_eq!(fmt.channel_mask, 0x0000_0003);
        assert!(validate_wave_format_extensible(&fmt, ValidationPolicy::Strict).is_ok());
    }

    let entries = [
        ("stereo_f32", stereo_float32_48k()),
        ("surround51_pcm24", surround51_pcm24_in_32_96k()),
    ];
    let matrix = audit_format_compatibility_matrix(&entries, ValidationPolicy::Strict);
    assert_eq!(matrix.len(), 2);
    assert!(matrix.get("stereo_f32").is_some_and(Result::is_ok));
    assert!(matrix.get("surround51_pcm24").is_some_and(Result::is_ok));
}
