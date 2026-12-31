use super::{
    BEXT_MIN_BYTES, BEXT_V2_MIN_LOUDNESS_OFFSET, CHANNEL_MASK_5_1, CHANNEL_MASK_STEREO,
    ContainerKind, ContainerPlanInput, FOURCC_BEXT, FOURCC_DATA, FOURCC_DS64, FOURCC_FMT,
    FOURCC_RF64, FOURCC_RIFF, FOURCC_WAVE, HeaderSpecError, KSDATAFORMAT_SUBTYPE_IEEE_FLOAT,
    KSDATAFORMAT_SUBTYPE_PCM, RF64_DEFAULT_SAFETY_MARGIN_BYTES, RIFF_SIZE_PLACEHOLDER,
    SPEAKER_FRONT_CENTER, SPEAKER_FRONT_LEFT, SPEAKER_FRONT_RIGHT, SampleFormatKind, WaveFormatTag,
    compute_rf64_threshold_frames, parse_bext_chunk, parse_fmt_chunk, parse_header_bytes,
    parse_header_prefix, plan_container_format, recommended_channel_mask, validate_channel_mask,
};

fn push_chunk(dst: &mut Vec<u8>, fourcc: [u8; 4], payload: &[u8]) {
    dst.extend_from_slice(&fourcc);
    dst.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    dst.extend_from_slice(payload);
    if !payload.len().is_multiple_of(2) {
        dst.push(0);
    }
}

fn push_chunk_raw_size(dst: &mut Vec<u8>, fourcc: [u8; 4], declared_size: u32, payload: &[u8]) {
    dst.extend_from_slice(&fourcc);
    dst.extend_from_slice(&declared_size.to_le_bytes());
    dst.extend_from_slice(payload);
    if !payload.len().is_multiple_of(2) {
        dst.push(0);
    }
}

fn build_pcm_fmt(channels: u16, sample_rate: u32, bits_per_sample: u16) -> Vec<u8> {
    let block_align = channels * (bits_per_sample / 8);
    let byte_rate = sample_rate * u32::from(block_align);
    let mut out = Vec::with_capacity(16);
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&bits_per_sample.to_le_bytes());
    out
}

fn build_extensible_fmt(
    channels: u16,
    sample_rate: u32,
    bits_per_sample: u16,
    valid_bits: u16,
    channel_mask: u32,
    sub_format: [u8; 16],
) -> Vec<u8> {
    let block_align = channels * (bits_per_sample / 8);
    let byte_rate = sample_rate * u32::from(block_align);
    let mut out = Vec::with_capacity(40);
    out.extend_from_slice(&0xFFFE_u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&bits_per_sample.to_le_bytes());
    out.extend_from_slice(&22_u16.to_le_bytes());
    out.extend_from_slice(&valid_bits.to_le_bytes());
    out.extend_from_slice(&channel_mask.to_le_bytes());
    out.extend_from_slice(&sub_format);
    out
}

fn build_ds64(riff_size: u64, data_size: u64, sample_count: u64) -> Vec<u8> {
    let mut out = Vec::with_capacity(28);
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(&data_size.to_le_bytes());
    out.extend_from_slice(&sample_count.to_le_bytes());
    out.extend_from_slice(&0_u32.to_le_bytes());
    out
}

fn build_bext(
    version: u16,
    date: &str,
    time: &str,
    time_reference: u64,
    coding_history: &str,
) -> Vec<u8> {
    let mut out = vec![0_u8; BEXT_MIN_BYTES];
    out[0..9].copy_from_slice(b"test-desc");
    out[256..266].copy_from_slice(b"unbounddaw");
    let date_bytes = date.as_bytes();
    out[320..320 + date_bytes.len()].copy_from_slice(date_bytes);
    let time_bytes = time.as_bytes();
    out[330..330 + time_bytes.len()].copy_from_slice(time_bytes);
    let low = (time_reference & 0xFFFF_FFFF) as u32;
    let high = (time_reference >> 32) as u32;
    out[338..342].copy_from_slice(&low.to_le_bytes());
    out[342..346].copy_from_slice(&high.to_le_bytes());
    out[346..348].copy_from_slice(&version.to_le_bytes());
    if version >= 2 {
        out[BEXT_V2_MIN_LOUDNESS_OFFSET..BEXT_V2_MIN_LOUDNESS_OFFSET + 2]
            .copy_from_slice(&(-1400_i16).to_le_bytes());
        out[BEXT_V2_MIN_LOUDNESS_OFFSET + 2..BEXT_V2_MIN_LOUDNESS_OFFSET + 4]
            .copy_from_slice(&(650_i16).to_le_bytes());
        out[BEXT_V2_MIN_LOUDNESS_OFFSET + 4..BEXT_V2_MIN_LOUDNESS_OFFSET + 6]
            .copy_from_slice(&(-100_i16).to_le_bytes());
        out[BEXT_V2_MIN_LOUDNESS_OFFSET + 6..BEXT_V2_MIN_LOUDNESS_OFFSET + 8]
            .copy_from_slice(&(-1150_i16).to_le_bytes());
        out[BEXT_V2_MIN_LOUDNESS_OFFSET + 8..BEXT_V2_MIN_LOUDNESS_OFFSET + 10]
            .copy_from_slice(&(-1320_i16).to_le_bytes());
    }
    out.extend_from_slice(coding_history.as_bytes());
    out
}

fn wrap_container(magic: [u8; 4], riff_size: u32, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(12 + body.len());
    out.extend_from_slice(&magic);
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(&FOURCC_WAVE);
    out.extend_from_slice(body);
    out
}

#[test]
fn parses_standard_riff_pcm_header() {
    let mut body = Vec::new();
    push_chunk(&mut body, FOURCC_FMT, &build_pcm_fmt(2, 48_000, 24));
    let data = [0_u8; 12];
    push_chunk(&mut body, FOURCC_DATA, &data);
    let wav = wrap_container(FOURCC_RIFF, (4 + body.len()) as u32, &body);

    let parsed = parse_header_bytes(&wav);
    assert!(parsed.is_ok());
    if let Ok(spec) = parsed {
        assert_eq!(spec.container, ContainerKind::RiffWave);
        assert_eq!(spec.format.format_tag, WaveFormatTag::Pcm);
        assert_eq!(spec.format.effective_format, SampleFormatKind::IntegerPcm);
        assert_eq!(spec.format.channels, 2);
        assert_eq!(spec.format.sample_rate, 48_000);
        assert_eq!(spec.format.bits_per_sample, 24);
        assert_eq!(spec.format.block_align, 6);
        assert_eq!(spec.format.byte_rate, 288_000);
        assert_eq!(spec.data_size, 12);
        assert_eq!(spec.chunks.len(), 2);
    }
}

#[test]
fn parses_extensible_float_with_valid_channel_mask() {
    let fmt = build_extensible_fmt(
        6,
        96_000,
        32,
        32,
        CHANNEL_MASK_5_1,
        KSDATAFORMAT_SUBTYPE_IEEE_FLOAT,
    );
    let parsed = parse_fmt_chunk(&fmt);
    assert!(parsed.is_ok());
    if let Ok(info) = parsed {
        assert_eq!(info.format_tag, WaveFormatTag::Extensible);
        assert_eq!(info.effective_format, SampleFormatKind::IeeeFloat);
        assert_eq!(info.channel_mask, CHANNEL_MASK_5_1);
        assert_eq!(info.sub_format, Some(KSDATAFORMAT_SUBTYPE_IEEE_FLOAT));
    }
}

#[test]
fn rejects_channel_mask_errors() {
    let reserved = validate_channel_mask(2, 0x8000_0000);
    assert_eq!(
        reserved,
        Err(HeaderSpecError::ChannelMaskReservedBits { mask: 0x8000_0000 })
    );
    if let Err(err) = reserved {
        assert!(err.to_string().contains("保留位"));
    }

    let mismatch = validate_channel_mask(
        2,
        SPEAKER_FRONT_LEFT | SPEAKER_FRONT_RIGHT | SPEAKER_FRONT_CENTER,
    );
    assert_eq!(
        mismatch,
        Err(HeaderSpecError::ChannelMaskCountMismatch {
            mask: SPEAKER_FRONT_LEFT | SPEAKER_FRONT_RIGHT | SPEAKER_FRONT_CENTER,
            mask_bits: 3,
            channels: 2,
        })
    );
    assert_eq!(recommended_channel_mask(2), Some(CHANNEL_MASK_STEREO));
    assert_eq!(recommended_channel_mask(5), None);
}

#[test]
fn rejects_invalid_fmt_block_align_and_byte_rate() {
    let mut bad_align = build_pcm_fmt(2, 48_000, 16);
    bad_align[12..14].copy_from_slice(&6_u16.to_le_bytes());
    let err = parse_fmt_chunk(&bad_align);
    assert_eq!(
        err,
        Err(HeaderSpecError::InvalidBlockAlign {
            declared: 6,
            expected: 4
        })
    );

    let mut bad_rate = build_pcm_fmt(2, 48_000, 16);
    bad_rate[8..12].copy_from_slice(&96_000_u32.to_le_bytes());
    let err = parse_fmt_chunk(&bad_rate);
    assert_eq!(
        err,
        Err(HeaderSpecError::InvalidByteRate {
            declared: 96_000,
            expected: 192_000
        })
    );
}

#[test]
fn parses_rf64_with_ds64_and_bwf_v2_header_prefix() {
    let ds64_payload = build_ds64(5_000_000_000, 4_999_999_000, 833_333_166);
    let bext_payload = build_bext(
        2,
        "2026-12-31",
        "23:59:58",
        48_000 * 90,
        "A=PCM,F=48000,W=24",
    );
    let fmt_payload = build_extensible_fmt(
        2,
        48_000,
        24,
        24,
        CHANNEL_MASK_STEREO,
        KSDATAFORMAT_SUBTYPE_PCM,
    );

    let mut body = Vec::new();
    push_chunk(&mut body, FOURCC_DS64, &ds64_payload);
    push_chunk(&mut body, FOURCC_BEXT, &bext_payload);
    push_chunk(&mut body, FOURCC_FMT, &fmt_payload);
    push_chunk_raw_size(&mut body, FOURCC_DATA, RIFF_SIZE_PLACEHOLDER, &[0_u8; 8]);
    let rf64 = wrap_container(FOURCC_RF64, RIFF_SIZE_PLACEHOLDER, &body);

    let parsed = parse_header_prefix(&rf64);
    assert!(parsed.is_ok());
    if let Ok(spec) = parsed {
        assert_eq!(spec.container, ContainerKind::Rf64Wave);
        assert_eq!(spec.declared_container_size, 5_000_000_000);
        assert_eq!(spec.data_size, 4_999_999_000);
        assert!(spec.ds64.is_some());
        if let Some(bwf) = spec.bwf {
            assert_eq!(bwf.version, 2);
            assert_eq!(bwf.description, "test-desc");
            assert_eq!(bwf.originator, "unbounddaw");
            assert_eq!(bwf.coding_history, "A=PCM,F=48000,W=24");
            assert!(bwf.timestamp.is_some());
            if let Some(ts) = bwf.timestamp {
                assert_eq!(ts.year, 2026);
                assert_eq!(ts.month, 12);
                assert_eq!(ts.day, 31);
                let secs = ts.to_seconds(48_000);
                assert_eq!(secs, Ok(90.0));
            }
            assert!(bwf.loudness.is_some());
            if let Some(loud) = bwf.loudness {
                assert_eq!(loud.loudness_value_c_lufs, -1400);
                assert_eq!(loud.max_true_peak_c_dbtp, -100);
            }
        }
    }
}

#[test]
fn rejects_rf64_when_ds64_not_first() {
    let mut body = Vec::new();
    push_chunk(&mut body, FOURCC_FMT, &build_pcm_fmt(2, 48_000, 16));
    push_chunk(&mut body, FOURCC_DS64, &build_ds64(100, 16, 4));
    push_chunk(&mut body, FOURCC_DATA, &[0_u8; 16]);
    let wav = wrap_container(FOURCC_RF64, RIFF_SIZE_PLACEHOLDER, &body);

    let err = parse_header_bytes(&wav);
    assert_eq!(
        err,
        Err(HeaderSpecError::Rf64Ds64NotFirst { found: FOURCC_FMT })
    );
}

#[test]
fn rejects_fmt_after_data_and_duplicate_chunks() {
    let mut body = Vec::new();
    push_chunk(&mut body, FOURCC_DATA, &[0_u8; 8]);
    push_chunk(&mut body, FOURCC_FMT, &build_pcm_fmt(2, 44_100, 16));
    let wav = wrap_container(FOURCC_RIFF, (4 + body.len()) as u32, &body);
    assert_eq!(
        parse_header_bytes(&wav),
        Err(HeaderSpecError::FormatChunkAfterData)
    );

    let mut dup_body = Vec::new();
    push_chunk(&mut dup_body, FOURCC_FMT, &build_pcm_fmt(2, 44_100, 16));
    push_chunk(&mut dup_body, FOURCC_FMT, &build_pcm_fmt(2, 44_100, 16));
    push_chunk(&mut dup_body, FOURCC_DATA, &[0_u8; 8]);
    let dup_wav = wrap_container(FOURCC_RIFF, (4 + dup_body.len()) as u32, &dup_body);
    assert_eq!(
        parse_header_bytes(&dup_wav),
        Err(HeaderSpecError::DuplicateChunk { fourcc: FOURCC_FMT })
    );
}

#[test]
fn validates_bext_broadcast_timestamp_calendar_rules() {
    let leap_ok = build_bext(1, "2024-02-29", "08:15:30", 0, "");
    assert!(parse_bext_chunk(&leap_ok).is_ok());

    let non_leap_bad = build_bext(1, "2025-02-29", "08:15:30", 0, "");
    assert_eq!(
        parse_bext_chunk(&non_leap_bad),
        Err(HeaderSpecError::InvalidBroadcastDate {
            raw: "2025-02-29".to_owned()
        })
    );

    let bad_time = build_bext(1, "2026-01-01", "24:00:00", 0, "");
    assert_eq!(
        parse_bext_chunk(&bad_time),
        Err(HeaderSpecError::InvalidBroadcastTime {
            raw: "24:00:00".to_owned()
        })
    );
}

#[test]
fn handles_odd_sized_chunk_padding() {
    let mut body = Vec::new();
    push_chunk(&mut body, FOURCC_FMT, &build_pcm_fmt(1, 48_000, 8));
    push_chunk(&mut body, FOURCC_DATA, &[1_u8, 2_u8, 3_u8]);
    let wav = wrap_container(FOURCC_RIFF, (4 + body.len()) as u32, &body);

    let parsed = parse_header_bytes(&wav);
    assert!(parsed.is_ok());
    if let Ok(spec) = parsed {
        assert_eq!(spec.data_size, 3);
        assert_eq!(spec.chunks[1].padded_end, wav.len());
    }
}

#[test]
fn computes_rf64_switch_threshold_and_decision() {
    let threshold_frames =
        compute_rf64_threshold_frames(2, 24, 4_096, RF64_DEFAULT_SAFETY_MARGIN_BYTES);
    assert!(threshold_frames.is_ok());
    if let Ok(max_riff_frames) = threshold_frames {
        let within = plan_container_format(ContainerPlanInput {
            sample_rate: 48_000,
            channels: 2,
            bits_per_sample: 24,
            frame_count: max_riff_frames,
            estimated_metadata_bytes: 4_096,
            safety_margin_bytes: RF64_DEFAULT_SAFETY_MARGIN_BYTES,
        });
        assert!(within.is_ok());
        if let Ok(plan) = within {
            assert_eq!(plan.container, ContainerKind::RiffWave);
            assert!(!plan.requires_rf64_by_margin);
            assert!(!plan.exceeds_hard_riff_limit);
        }

        let switched = plan_container_format(ContainerPlanInput {
            sample_rate: 48_000,
            channels: 2,
            bits_per_sample: 24,
            frame_count: max_riff_frames + 1,
            estimated_metadata_bytes: 4_096,
            safety_margin_bytes: RF64_DEFAULT_SAFETY_MARGIN_BYTES,
        });
        assert!(switched.is_ok());
        if let Ok(plan) = switched {
            assert_eq!(plan.container, ContainerKind::Rf64Wave);
            assert!(plan.requires_rf64_by_margin);
        }
    }

    let overflow_hard = plan_container_format(ContainerPlanInput {
        sample_rate: 96_000,
        channels: 8,
        bits_per_sample: 32,
        frame_count: 150_000_000,
        estimated_metadata_bytes: 1_024,
        safety_margin_bytes: RF64_DEFAULT_SAFETY_MARGIN_BYTES,
    });
    assert!(overflow_hard.is_ok());
    if let Ok(plan) = overflow_hard {
        assert_eq!(plan.container, ContainerKind::Rf64Wave);
        assert!(plan.exceeds_hard_riff_limit);
        assert_eq!(plan.remaining_headroom_bytes, 0);
    }
}

#[test]
fn error_messages_are_simplified_chinese_without_leakage() {
    let errors = [
        HeaderSpecError::BufferTooShort {
            expected: 12,
            actual: 4,
        },
        HeaderSpecError::InvalidRiffMagic { found: *b"BAD!" },
        HeaderSpecError::MissingRequiredChunk { fourcc: FOURCC_FMT },
        HeaderSpecError::InvalidChannelCount { value: 0 },
        HeaderSpecError::InvalidSampleRate { value: 0 },
        HeaderSpecError::SafetyMarginExceedsLimit {
            margin: u64::from(RIFF_SIZE_PLACEHOLDER),
            limit: u64::from(RIFF_SIZE_PLACEHOLDER),
        },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(!msg.contains("Issue"));
        assert!(!msg.contains("ADR-"));
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
