use super::*;

fn build_wav(sample_rate: u32, channels: u16, bits: u16, payload_bytes: usize) -> Vec<u8> {
    let block_align = channels * (bits / 8);
    let byte_rate = sample_rate * u32::from(block_align);
    let data_size = payload_bytes as u32;
    let riff_size = 4u32 + (8 + 16) + (8 + data_size);
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&bits.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_size.to_le_bytes());
    out.resize(out.len() + payload_bytes, 0x11);
    out
}

fn build_rf64(
    sample_rate: u32,
    channels: u16,
    bits: u16,
    declared_data_size: u64,
    actual_payload_bytes: usize,
) -> Vec<u8> {
    let block_align = channels * (bits / 8);
    let byte_rate = sample_rate * u32::from(block_align);
    let sample_count = declared_data_size / u64::from(block_align);
    let riff_size_64 = 4u64 + (8 + 28) + (8 + 16) + (8 + declared_data_size);
    let mut out = Vec::new();
    out.extend_from_slice(b"RF64");
    out.extend_from_slice(&u32::MAX.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"ds64");
    out.extend_from_slice(&28u32.to_le_bytes());
    out.extend_from_slice(&riff_size_64.to_le_bytes());
    out.extend_from_slice(&declared_data_size.to_le_bytes());
    out.extend_from_slice(&sample_count.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&3u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&bits.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&u32::MAX.to_le_bytes());
    out.resize(out.len() + actual_payload_bytes, 0x22);
    out
}

fn build_w64(sample_rate: u32, channels: u16, bits: u16, payload_bytes: usize) -> Vec<u8> {
    let block_align = channels * (bits / 8);
    let byte_rate = sample_rate * u32::from(block_align);
    let fmt_total = 24u64 + 16;
    let data_total = 24u64 + payload_bytes as u64;
    let file_total = 40u64 + fmt_total + data_total;
    let mut out = Vec::new();
    out.extend_from_slice(&W64_GUID_RIFF);
    out.extend_from_slice(&file_total.to_le_bytes());
    out.extend_from_slice(&W64_GUID_WAVE);
    out.extend_from_slice(&W64_GUID_FMT);
    out.extend_from_slice(&fmt_total.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&bits.to_le_bytes());
    out.extend_from_slice(&W64_GUID_DATA);
    out.extend_from_slice(&data_total.to_le_bytes());
    out.resize(out.len() + payload_bytes, 0x33);
    out
}

fn build_aiff(sample_rate: u32, channels: u16, bits: u16, frames: u32) -> Vec<u8> {
    let bytes_per_frame = u32::from(channels) * u32::from(bits / 8);
    let pcm_bytes = frames * bytes_per_frame;
    let ssnd_size = 8 + pcm_bytes;
    let form_size = 4 + (8 + 18) + (8 + ssnd_size);
    let mut out = Vec::new();
    out.extend_from_slice(b"FORM");
    out.extend_from_slice(&form_size.to_be_bytes());
    out.extend_from_slice(b"AIFF");
    out.extend_from_slice(b"COMM");
    out.extend_from_slice(&18u32.to_be_bytes());
    out.extend_from_slice(&channels.to_be_bytes());
    out.extend_from_slice(&frames.to_be_bytes());
    out.extend_from_slice(&bits.to_be_bytes());
    out.extend_from_slice(&encode_ieee80_sample_rate(sample_rate));
    out.extend_from_slice(b"SSND");
    out.extend_from_slice(&ssnd_size.to_be_bytes());
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(&0u32.to_be_bytes());
    out.resize(out.len() + pcm_bytes as usize, 0x44);
    out
}

fn build_flac(sample_rate: u32, channels: u16, bits: u16, total_samples: u64) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"fLaC");
    out.push(0x80);
    out.extend_from_slice(&[0x00, 0x00, 34]);
    out.extend_from_slice(&4096u16.to_be_bytes());
    out.extend_from_slice(&4096u16.to_be_bytes());
    out.extend_from_slice(&[0x00, 0x00, 0x00]);
    out.extend_from_slice(&[0x00, 0x00, 0x00]);
    let packed = (u64::from(sample_rate & 0x0f_ffff) << 44)
        | (u64::from((channels - 1) & 0x07) << 41)
        | (u64::from((bits - 1) & 0x1f) << 36)
        | (total_samples & 0x0f_ffff_ffff);
    out.extend_from_slice(&packed.to_be_bytes());
    out.extend_from_slice(&[0u8; 16]);
    out.extend_from_slice(&[0xff, 0xf8, 0x69, 0x0c]);
    out
}

fn build_ogg_opus(channels: u8, input_rate: u32, granule: u64) -> Vec<u8> {
    let mut bos = Vec::new();
    bos.extend_from_slice(b"OpusHead");
    bos.push(1);
    bos.push(channels);
    bos.extend_from_slice(&312u16.to_le_bytes());
    bos.extend_from_slice(&input_rate.to_le_bytes());
    bos.extend_from_slice(&0i16.to_le_bytes());
    bos.push(0);

    let mut out = Vec::new();
    out.extend_from_slice(b"OggS");
    out.push(0);
    out.push(0x02);
    out.extend_from_slice(&granule.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.push(1);
    out.push(bos.len() as u8);
    out.extend_from_slice(&bos);
    out
}

fn build_caf(
    sample_rate: f64,
    channels: u32,
    bits: u32,
    data_len: i64,
    actual_payload: usize,
) -> Vec<u8> {
    let bytes_per_packet = channels * (bits / 8);
    let mut out = Vec::new();
    out.extend_from_slice(b"caff");
    out.extend_from_slice(&1u16.to_be_bytes());
    out.extend_from_slice(&0u16.to_be_bytes());
    out.extend_from_slice(b"desc");
    out.extend_from_slice(&32i64.to_be_bytes());
    out.extend_from_slice(&sample_rate.to_bits().to_be_bytes());
    out.extend_from_slice(b"lpcm");
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(&bytes_per_packet.to_be_bytes());
    out.extend_from_slice(&1u32.to_be_bytes());
    out.extend_from_slice(&channels.to_be_bytes());
    out.extend_from_slice(&bits.to_be_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_be_bytes());
    out.extend_from_slice(&0u32.to_be_bytes());
    out.resize(out.len() + actual_payload, 0x55);
    out
}

#[test]
fn sniff_all_supported_formats_and_errors() {
    assert!(matches!(
        sniff_format(&[], None),
        Err(HeaderValidationError::EmptyInput)
    ));
    assert!(matches!(
        sniff_format(b"RI", None),
        Err(HeaderValidationError::HeaderTooShort { .. })
    ));
    assert!(matches!(
        sniff_format(b"NOPE1234567890", None),
        Err(HeaderValidationError::UnknownFormat { .. })
    ));

    let wav = build_wav(48_000, 2, 24, 60);
    let sniff_wav = match sniff_format(&wav, Some("wav")) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(sniff_wav.format, AudioContainerFormat::Wav);
    assert_eq!(sniff_wav.extension_matched, Some(true));

    let mismatch = match sniff_format(&wav, Some("flac")) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(mismatch.extension_matched, Some(false));

    let rf64 = build_rf64(96_000, 2, 32, 64, 64);
    assert_eq!(
        sniff_format(&rf64, Some("rf64")).map(|s| s.format),
        Ok(AudioContainerFormat::Rf64)
    );
    let w64 = build_w64(44_100, 2, 16, 40);
    assert_eq!(
        sniff_format(&w64, Some("w64")).map(|s| s.format),
        Ok(AudioContainerFormat::W64)
    );
    let aiff = build_aiff(44_100, 2, 16, 16);
    assert_eq!(
        sniff_format(&aiff, Some("aiff")).map(|s| s.format),
        Ok(AudioContainerFormat::Aiff)
    );
    let flac = build_flac(96_000, 2, 24, 96_000);
    assert_eq!(
        sniff_format(&flac, Some("flac")).map(|s| s.format),
        Ok(AudioContainerFormat::Flac)
    );
    let ogg = build_ogg_opus(2, 48_000, 48_000);
    assert_eq!(
        sniff_format(&ogg, Some("opus")).map(|s| s.format),
        Ok(AudioContainerFormat::Ogg)
    );
    let caf = build_caf(48_000.0, 2, 24, 4 + 48, 48);
    assert_eq!(
        sniff_format(&caf, Some("caf")).map(|s| s.format),
        Ok(AudioContainerFormat::Caf)
    );
}

#[test]
fn validate_wav_intact_and_truncated_frame_estimation() {
    let policy = ValidationPolicy::default();
    let intact = build_wav(48_000, 2, 24, 480);
    let report = match sniff_and_validate(&intact, None, Some("wav"), &policy) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(!report.has_errors());
    assert!(!report.overflow.has_overflow_risk);
    assert_eq!(
        report.truncation.verdict,
        TruncationRecoveryVerdict::FullyIntact
    );
    assert_eq!(report.truncation.bytes_per_frame, Some(6));
    assert_eq!(report.truncation.readable_frames, Some(80));
    assert_eq!(report.truncation.completion_bps, Some(10_000));

    let truncated = intact[..intact.len() - 10].to_vec();
    let trunc_report = match sniff_and_validate(&truncated, None, Some("wav"), &policy) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(
        trunc_report.truncation.verdict,
        TruncationRecoveryVerdict::RecoverableTruncated
    );
    assert_eq!(trunc_report.truncation.readable_frames, Some(78));
    assert_eq!(trunc_report.truncation.trailing_partial_frame_bytes, 2);
    assert_eq!(trunc_report.truncation.missing_frames, Some(2));
    assert!(trunc_report.is_recoverable());
    assert!(trunc_report.summary_zh().contains("可恢复"));
}

#[test]
fn validate_rf64_w64_and_overflow_assessment() {
    let policy = ValidationPolicy::default();
    let rf64 = build_rf64(96_000, 2, 32, 64, 64);
    let report = match sniff_and_validate(&rf64, None, Some("wav"), &policy) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(!report.has_errors());
    assert_eq!(report.ds64.as_ref().map(|d| d.sample_count), Some(8));
    assert!(!report.overflow.has_overflow_risk);

    let w64 = build_w64(48_000, 2, 16, 64);
    let w64_report = match sniff_and_validate(&w64, None, Some("w64"), &policy) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(!w64_report.has_errors());
    assert_eq!(w64_report.truncation.readable_frames, Some(16));

    let huge_risk = assess_4gb_overflow_risk(
        AudioContainerFormat::Wav,
        Some(1024),
        (u32::MAX as u64) + 512,
        2048,
        None,
    );
    assert!(huge_risk.has_overflow_risk);
    assert_eq!(huge_risk.kind, OverflowRiskKind::ActualFileExceedsU32);
    assert_eq!(huge_risk.recommended_format, AudioContainerFormat::Rf64);

    let placeholder_risk = assess_4gb_overflow_risk(
        AudioContainerFormat::Wav,
        Some((u32::MAX as u64) + 8),
        1024,
        1024,
        None,
    );
    assert_eq!(
        placeholder_risk.kind,
        OverflowRiskKind::U32PlaceholderWithoutRf64
    );

    let wrap_risk = assess_4gb_overflow_risk(
        AudioContainerFormat::Aiff,
        Some(100),
        (1u64 << 31) + 500,
        100,
        None,
    );
    assert_eq!(wrap_risk.kind, OverflowRiskKind::SuspectedU32Wraparound);
    assert_eq!(wrap_risk.recommended_format, AudioContainerFormat::Caf);
}

#[test]
fn validate_aiff_ieee80_flac_ogg_and_caf() {
    for rate in [8_000u32, 44_100, 48_000, 96_000, 192_000] {
        let encoded = encode_ieee80_sample_rate(rate);
        assert_eq!(decode_ieee80_sample_rate(&encoded), Some(rate));
    }

    let policy = ValidationPolicy::default();
    let aiff = build_aiff(44_100, 2, 16, 100);
    let aiff_report = match sniff_and_validate(&aiff, None, Some("aiff"), &policy) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(!aiff_report.has_errors());
    assert_eq!(
        aiff_report.stream_info.as_ref().map(|i| i.sample_rate_hz),
        Some(44_100)
    );
    assert_eq!(aiff_report.truncation.readable_frames, Some(100));

    let flac = build_flac(96_000, 2, 24, 192_000);
    let flac_report = match sniff_and_validate(&flac, None, Some("flac"), &policy) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(!flac_report.has_errors());
    assert_eq!(
        flac_report.stream_info.as_ref().map(|i| i.sample_rate_hz),
        Some(96_000)
    );
    assert_eq!(
        flac_report.stream_info.as_ref().map(|i| i.bits_per_sample),
        Some(24)
    );
    assert_eq!(flac_report.truncation.declared_duration_ms, Some(2_000));

    let ogg = build_ogg_opus(2, 48_000, 96_000);
    let ogg_report = match sniff_and_validate(&ogg, None, Some("opus"), &policy) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(!ogg_report.has_errors());
    assert_eq!(
        ogg_report.stream_info.as_ref().and_then(|i| i.ogg_codec),
        Some(OggCodecKind::Opus)
    );
    assert_eq!(ogg_report.truncation.declared_duration_ms, Some(2_000));

    let caf_stream = build_caf(48_000.0, 2, 24, -1, 30);
    let caf_report = match sniff_and_validate(&caf_stream, None, Some("caf"), &policy) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(!caf_report.has_errors());
    assert_eq!(
        caf_report.truncation.verdict,
        TruncationRecoveryVerdict::StreamingLengthUnknown
    );
    assert_eq!(caf_report.truncation.readable_frames, Some(5));
}

#[test]
fn validate_edge_cases_and_chinese_errors() {
    let partial = estimate_readable_frames(Some(48), 3, 48_000, 2, 24, None);
    assert_eq!(partial.verdict, TruncationRecoveryVerdict::PartialFrameOnly);
    assert_eq!(partial.readable_frames, Some(0));
    assert_eq!(partial.trailing_partial_frame_bytes, 3);

    let none_left = estimate_readable_frames(Some(48), 0, 48_000, 2, 24, None);
    assert_eq!(
        none_left.verdict,
        TruncationRecoveryVerdict::NoReadableFrames
    );
    assert_eq!(none_left.completion_bps, Some(0));

    let unknown_layout = estimate_readable_frames(Some(48), 16, 48_000, 0, 0, None);
    assert_eq!(
        unknown_layout.verdict,
        TruncationRecoveryVerdict::UnknownFrameLayout
    );

    let mut bad_w64 = build_w64(48_000, 2, 16, 8);
    bad_w64[40 + 16..40 + 24].copy_from_slice(&12u64.to_le_bytes());
    let policy = ValidationPolicy::default();
    let bad_report = match sniff_and_validate(&bad_w64, None, Some("w64"), &policy) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(
        bad_report
            .issues
            .iter()
            .any(|i| i.code == IssueCode::ChunkSizeInvalid)
    );

    let mut tiny_policy = ValidationPolicy::default();
    tiny_policy.max_chunks = 1;
    let wav = build_wav(48_000, 2, 16, 16);
    assert!(matches!(
        sniff_and_validate(&wav, None, Some("wav"), &tiny_policy),
        Err(HeaderValidationError::ChunkLimitExceeded { limit: 1 })
    ));

    let err_text = HeaderValidationError::EmptyInput.to_string();
    assert!(err_text.contains("为空"));
}
