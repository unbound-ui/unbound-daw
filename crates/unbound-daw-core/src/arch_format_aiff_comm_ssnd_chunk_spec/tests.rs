use super::{
    AiffChunkSpecError, AiffCompressionKind, AiffFormKind, AiffValidationPolicy, Extended80,
    Extended80Class, FourCc, decode_sample_rate_hz, encode_extended80_from_f64, padded_chunk_len,
    parse_and_validate_aiff,
};

fn push_chunk(buf: &mut Vec<u8>, id: &[u8; 4], payload: &[u8]) {
    buf.extend_from_slice(id);
    buf.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    buf.extend_from_slice(payload);
    if (payload.len() & 1) == 1 {
        buf.push(0);
    }
}

fn build_form(form_type: &[u8; 4], chunks: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(form_type);
    for (id, payload) in chunks {
        push_chunk(&mut body, id, payload);
    }
    let mut out = Vec::with_capacity(8 + body.len());
    out.extend_from_slice(b"FORM");
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(&body);
    out
}

fn build_comm_aiff(channels: u16, frames: u32, bits: u16, sr_bytes: [u8; 10]) -> Vec<u8> {
    let mut out = Vec::with_capacity(18);
    out.extend_from_slice(&channels.to_be_bytes());
    out.extend_from_slice(&frames.to_be_bytes());
    out.extend_from_slice(&bits.to_be_bytes());
    out.extend_from_slice(&sr_bytes);
    out
}

fn build_comm_aifc(
    channels: u16,
    frames: u32,
    bits: u16,
    sr_bytes: [u8; 10],
    compression: &[u8; 4],
    name: &str,
) -> Vec<u8> {
    let mut out = build_comm_aiff(channels, frames, bits, sr_bytes);
    out.extend_from_slice(compression);
    out.push(name.len() as u8);
    out.extend_from_slice(name.as_bytes());
    if name.len().is_multiple_of(2) {
        out.push(0);
    }
    out
}

fn build_ssnd(offset: u32, block_size: u32, audio_bytes: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + offset as usize + audio_bytes);
    out.extend_from_slice(&offset.to_be_bytes());
    out.extend_from_slice(&block_size.to_be_bytes());
    out.resize(8 + offset as usize + audio_bytes, 0x11);
    out
}

#[test]
fn extended80_roundtrip_standard_rates() {
    let policy = AiffValidationPolicy::default();
    let rates = [
        8_000.0, 22_050.0, 32_000.0, 44_100.0, 48_000.0, 96_000.0, 192_000.0,
    ];
    for rate in rates {
        let encoded = encode_extended80_from_f64(rate);
        assert!(encoded.is_ok(), "编码失败: {rate}");
        if let Ok(bytes) = encoded {
            let decoded = decode_sample_rate_hz(bytes, &policy);
            assert_eq!(decoded, Ok(rate));
        }
    }
    let known_44100 = [0x40, 0x0E, 0xAC, 0x44, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    assert_eq!(decode_sample_rate_hz(known_44100, &policy), Ok(44_100.0));
}

#[test]
fn extended80_rejects_invalid_encodings() {
    let policy = AiffValidationPolicy::default();
    assert_eq!(
        decode_sample_rate_hz([0; 10], &policy),
        Err(AiffChunkSpecError::SampleRateZero)
    );
    let subnormal = [0x00, 0x00, 0x40, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    assert_eq!(
        decode_sample_rate_hz(subnormal, &policy),
        Err(AiffChunkSpecError::SampleRateSubnormal)
    );
    let unnormal = [0x40, 0x0E, 0x2C, 0x44, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    assert_eq!(
        Extended80::from_be_bytes(unnormal).classify(),
        Extended80Class::Unnormal
    );
    assert_eq!(
        decode_sample_rate_hz(unnormal, &policy),
        Err(AiffChunkSpecError::SampleRateUnnormal)
    );
    let inf = [0x7F, 0xFF, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    assert_eq!(
        decode_sample_rate_hz(inf, &policy),
        Err(AiffChunkSpecError::SampleRateInfinite)
    );
    let nan = [0x7F, 0xFF, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01];
    assert_eq!(
        decode_sample_rate_hz(nan, &policy),
        Err(AiffChunkSpecError::SampleRateNaN)
    );
    let negative = [0xC0, 0x0E, 0xAC, 0x44, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    assert!(matches!(
        decode_sample_rate_hz(negative, &policy),
        Err(AiffChunkSpecError::SampleRateNegative { .. })
    ));
}

#[test]
fn valid_aiff_and_digest_determinism() {
    let policy = AiffValidationPolicy::default();
    let sr = [0x40, 0x0E, 0xBB, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    let comm = build_comm_aiff(2, 16, 24, sr);
    let ssnd = build_ssnd(0, 0, 16 * 2 * 3);
    let file = build_form(b"AIFF", &[(b"COMM", comm), (b"SSND", ssnd)]);
    let report = parse_and_validate_aiff(&file, &policy);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.form_kind, AiffFormKind::Aiff);
        assert_eq!(r.comm.sample_rate_hz, 48_000.0);
        assert_eq!(r.comm.frame_byte_width, 6);
        assert_eq!(r.expected_audio_bytes, 96);
        assert_eq!(r.actual_audio_bytes, 96);
        assert!(r.seen_chunks.contains(&FourCc::comm()));
        assert!(r.seen_chunks.contains(&FourCc::ssnd()));
        assert_eq!(r.summary_digest_hex().len(), 16);
        let r2 = parse_and_validate_aiff(&file, &policy);
        if let Ok(r2_ok) = r2 {
            assert_eq!(r.summary_digest_hex(), r2_ok.summary_digest_hex());
        }
    }
}

#[test]
fn valid_aifc_float32_and_bit_depth_mismatch() {
    let mut policy = AiffValidationPolicy::default();
    policy.require_standard_fver_timestamp = true;
    let sr = [0x40, 0x0F, 0xBB, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    let fver = 0xA280_5140_u32.to_be_bytes().to_vec();
    let comm = build_comm_aifc(2, 8, 32, sr, b"fl32", "IEEE Fl32");
    let ssnd = build_ssnd(8, 8, 8 * 2 * 4);
    let file = build_form(
        b"AIFC",
        &[
            (b"FVER", fver.clone()),
            (b"COMM", comm),
            (b"SSND", ssnd.clone()),
        ],
    );
    let report = parse_and_validate_aiff(&file, &policy);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.form_kind, AiffFormKind::Aifc);
        assert_eq!(r.comm.compression, Some(AiffCompressionKind::Float32));
        assert_eq!(r.comm.compression_name.as_deref(), Some("IEEE Fl32"));
        assert!(r.alignment.file_offset_align_4);
    }

    let bad_comm = build_comm_aifc(2, 8, 24, sr, b"fl32", "Bad");
    let bad_file = build_form(
        b"AIFC",
        &[(b"FVER", fver), (b"COMM", bad_comm), (b"SSND", ssnd)],
    );
    assert!(matches!(
        parse_and_validate_aiff(&bad_file, &policy),
        Err(AiffChunkSpecError::CompressionBitDepthMismatch { .. })
    ));
}

#[test]
fn ssnd_alignment_and_truncation_errors() {
    let policy = AiffValidationPolicy::default();
    let sr = [0x40, 0x0E, 0xAC, 0x44, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    let comm = build_comm_aiff(2, 4, 16, sr);

    let unaligned = build_ssnd(2, 0, 16);
    let f1 = build_form(b"AIFF", &[(b"COMM", comm.clone()), (b"SSND", unaligned)]);
    assert!(matches!(
        parse_and_validate_aiff(&f1, &policy),
        Err(AiffChunkSpecError::SsndOffsetNotFrameAligned { .. })
    ));

    let bad_block = build_ssnd(4, 16, 16);
    let f2 = build_form(b"AIFF", &[(b"COMM", comm.clone()), (b"SSND", bad_block)]);
    assert!(matches!(
        parse_and_validate_aiff(&f2, &policy),
        Err(AiffChunkSpecError::SsndOffsetNotBlockAligned { .. })
    ));

    let truncated = build_ssnd(0, 0, 12);
    let f3 = build_form(b"AIFF", &[(b"COMM", comm.clone()), (b"SSND", truncated)]);
    assert!(matches!(
        parse_and_validate_aiff(&f3, &policy),
        Err(AiffChunkSpecError::SsndPayloadTruncated { .. })
    ));

    let trailing = build_ssnd(0, 0, 20);
    let f4 = build_form(b"AIFF", &[(b"COMM", comm), (b"SSND", trailing)]);
    assert!(matches!(
        parse_and_validate_aiff(&f4, &policy),
        Err(AiffChunkSpecError::SsndTrailingBytesNotAllowed { .. })
    ));
}

#[test]
fn odd_chunk_padding_and_missing_chunk_errors() {
    assert_eq!(padded_chunk_len(5), Some(6));
    assert_eq!(padded_chunk_len(6), Some(6));
    let policy = AiffValidationPolicy::default();
    let sr = [0x40, 0x0E, 0xAC, 0x44, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    let comm = build_comm_aiff(1, 2, 16, sr);
    let file_missing_ssnd = build_form(b"AIFF", &[(b"COMM", comm.clone())]);
    assert_eq!(
        parse_and_validate_aiff(&file_missing_ssnd, &policy),
        Err(AiffChunkSpecError::MissingSsndChunk)
    );

    let mut raw = Vec::new();
    raw.extend_from_slice(b"FORM");
    let body_len = 4 + 8 + 18 + 8 + 1;
    raw.extend_from_slice(&(body_len as u32).to_be_bytes());
    raw.extend_from_slice(b"AIFF");
    raw.extend_from_slice(b"COMM");
    raw.extend_from_slice(&18_u32.to_be_bytes());
    raw.extend_from_slice(&comm);
    raw.extend_from_slice(b"NAME");
    raw.extend_from_slice(&1_u32.to_be_bytes());
    raw.push(b'A');
    assert!(matches!(
        parse_and_validate_aiff(&raw, &policy),
        Err(AiffChunkSpecError::MissingEvenPaddingByte { .. })
    ));
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = AiffChunkSpecError::MissingCommChunk;
    assert!(err.message_zh().contains("COMM"));
    assert!(err.to_string().contains("缺少"));
    let err2 = AiffChunkSpecError::SampleRateUnnormal;
    assert!(err2.message_zh().contains("采样率"));
}
