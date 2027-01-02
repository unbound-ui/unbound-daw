use super::*;

fn build_chunk(id: [u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + body.len() + 1);
    out.extend_from_slice(&id);
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(body);
    if body.len() % 2 == 1 {
        out.push(0);
    }
    out
}

fn build_comm_body(
    channels: u16,
    frames: u32,
    sample_size: u16,
    sample_rate_hz: f64,
    compression_tag: [u8; 4],
    compression_name: &str,
) -> Vec<u8> {
    let rate_raw = match encode_extended_80_be(sample_rate_hz) {
        Ok(raw) => raw,
        Err(_) => [0; 10],
    };
    let mut body = Vec::new();
    body.extend_from_slice(&channels.to_be_bytes());
    body.extend_from_slice(&frames.to_be_bytes());
    body.extend_from_slice(&sample_size.to_be_bytes());
    body.extend_from_slice(&rate_raw);
    body.extend_from_slice(&compression_tag);
    let name_bytes = compression_name.as_bytes();
    body.push(name_bytes.len() as u8);
    body.extend_from_slice(name_bytes);
    if (1 + name_bytes.len()) % 2 == 1 {
        body.push(0);
    }
    body
}

fn build_aiff_c(chunks: &[([u8; 4], Vec<u8>)]) -> Vec<u8> {
    let mut payload = Vec::new();
    payload.extend_from_slice(b"AIFC");
    for (id, body) in chunks {
        payload.extend_from_slice(&build_chunk(*id, body));
    }
    let mut out = Vec::with_capacity(8 + payload.len());
    out.extend_from_slice(b"FORM");
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(&payload);
    out
}

#[test]
fn parse_valid_sowt_16bit_stereo() {
    let fver = AiffCParseSpec::version_1_timestamp().to_be_bytes().to_vec();
    let comm = build_comm_body(2, 48_000, 16, 48_000.0, *b"sowt", "PCM Little");
    let ssnd = vec![0, 0, 0, 0, 0, 0, 0, 0, 0x01, 0x02, 0x03, 0x04];
    let data = build_aiff_c(&[(*b"FVER", fver), (*b"COMM", comm), (*b"SSND", ssnd)]);

    let report = parse_aiff_c_header(&data, &AiffCParseSpec::new());
    assert!(report.is_ok());
    let Ok(report) = report else {
        return;
    };
    assert!(report.fver.is_version_1());
    assert_eq!(report.comm.num_channels, 2);
    assert_eq!(report.comm.num_sample_frames, 48_000);
    assert_eq!(report.comm.sample_size, 16);
    assert_eq!(report.comm.compression_type, CompressionType::Sowt);
    assert_eq!(report.comm.compression_name, "PCM Little");
    assert!((report.comm.sample_rate_hz - 48_000.0).abs() < 1e-6);
    assert_eq!(report.comm.frame_bytes(), Ok(4));
    assert_eq!(report.comm.payload_bytes(), Ok(192_000));
    assert!((report.comm.duration_seconds() - 1.0).abs() < 1e-9);
    assert!(report.has_ssnd);
    assert!(report.ssnd_data_offset.is_some());
    assert_eq!(report.seen_order, vec![*b"FVER", *b"COMM", *b"SSND"]);
    assert!(report.unknown_chunks.is_empty());
}

#[test]
fn parse_valid_fl32_and_fl64_uppercase_and_lowercase() {
    let fver = AiffCParseSpec::version_1_timestamp().to_be_bytes().to_vec();
    let comm_fl32 = build_comm_body(2, 96_000, 32, 96_000.0, *b"FL32", "32-bit float");
    let data_fl32 = build_aiff_c(&[(*b"FVER", fver.clone()), (*b"COMM", comm_fl32)]);
    let report_fl32 = parse_aiff_c_header(&data_fl32, &AiffCParseSpec::new());
    assert!(report_fl32.is_ok());
    if let Ok(r) = report_fl32 {
        assert_eq!(r.comm.compression_type, CompressionType::Fl32);
        assert!(r.comm.compression_type.is_float());
        assert!(!r.comm.compression_type.is_little_endian());
        assert_eq!(r.comm.frame_bytes(), Ok(8));
    }

    let comm_fl64 = build_comm_body(1, 44_100, 64, 44_100.0, *b"fl64", "64-bit float");
    let data_fl64 = build_aiff_c(&[(*b"FVER", fver), (*b"COMM", comm_fl64)]);
    let strict_spec = AiffCParseSpec::new().with_uppercase_float_tags(false);
    let report_fl64 = parse_aiff_c_header(&data_fl64, &strict_spec);
    assert!(report_fl64.is_ok());
    if let Ok(r) = report_fl64 {
        assert_eq!(r.comm.compression_type, CompressionType::Fl64);
        assert_eq!(r.comm.frame_bytes(), Ok(8));
        assert!((r.comm.sample_rate_hz - 44_100.0).abs() < 1e-6);
    }
}

#[test]
fn reject_uppercase_fl32_when_disallowed() {
    let fver = AiffCParseSpec::version_1_timestamp().to_be_bytes().to_vec();
    let comm = build_comm_body(2, 100, 32, 48_000.0, *b"FL32", "float");
    let data = build_aiff_c(&[(*b"FVER", fver), (*b"COMM", comm)]);
    let spec = AiffCParseSpec::new().with_uppercase_float_tags(false);
    assert_eq!(
        parse_aiff_c_header(&data, &spec),
        Err(AiffCError::UnsupportedCompression(*b"FL32"))
    );
}

#[test]
fn reject_invalid_fver_size_and_timestamp() {
    assert_eq!(
        parse_fver_body(&[0, 1, 2], true),
        Err(AiffCError::InvalidFverSize(3))
    );
    assert_eq!(
        parse_fver_body(&0x1234_5678_u32.to_be_bytes(), true),
        Err(AiffCError::UnsupportedFverTimestamp(0x1234_5678))
    );
    let relaxed = parse_fver_body(&0x1234_5678_u32.to_be_bytes(), false);
    assert!(relaxed.is_ok());
    if let Ok(fver) = relaxed {
        assert!(!fver.is_version_1());
    }
}

#[test]
fn reject_missing_and_duplicate_required_chunks() {
    let fver = AiffCParseSpec::version_1_timestamp().to_be_bytes().to_vec();
    let comm = build_comm_body(1, 10, 16, 44_100.0, *b"sowt", "");

    let no_fver = build_aiff_c(&[(*b"COMM", comm.clone())]);
    assert_eq!(
        parse_aiff_c_header(&no_fver, &AiffCParseSpec::new()),
        Err(AiffCError::MissingFverChunk)
    );

    let no_comm = build_aiff_c(&[(*b"FVER", fver.clone())]);
    assert_eq!(
        parse_aiff_c_header(&no_comm, &AiffCParseSpec::new()),
        Err(AiffCError::MissingCommChunk)
    );

    let dup_fver = build_aiff_c(&[
        (*b"FVER", fver.clone()),
        (*b"FVER", fver.clone()),
        (*b"COMM", comm.clone()),
    ]);
    assert_eq!(
        parse_aiff_c_header(&dup_fver, &AiffCParseSpec::new()),
        Err(AiffCError::DuplicateChunk(*b"FVER"))
    );

    let dup_comm = build_aiff_c(&[(*b"FVER", fver), (*b"COMM", comm.clone()), (*b"COMM", comm)]);
    assert_eq!(
        parse_aiff_c_header(&dup_comm, &AiffCParseSpec::new()),
        Err(AiffCError::DuplicateChunk(*b"COMM"))
    );
}

#[test]
fn enforce_fver_before_comm_when_configured() {
    let fver = AiffCParseSpec::version_1_timestamp().to_be_bytes().to_vec();
    let comm = build_comm_body(2, 10, 24, 48_000.0, *b"sowt", "");
    let data = build_aiff_c(&[(*b"COMM", comm), (*b"FVER", fver)]);
    assert!(parse_aiff_c_header(&data, &AiffCParseSpec::new()).is_ok());

    let strict = AiffCParseSpec::new().with_fver_before_comm(true);
    assert_eq!(
        parse_aiff_c_header(&data, &strict),
        Err(AiffCError::FverAfterComm)
    );
}

#[test]
fn validate_sample_size_and_channel_limits() {
    let fver = AiffCParseSpec::version_1_timestamp().to_be_bytes().to_vec();
    let bad_fl32_bits = build_comm_body(2, 10, 16, 48_000.0, *b"fl32", "");
    let data = build_aiff_c(&[(*b"FVER", fver.clone()), (*b"COMM", bad_fl32_bits)]);
    assert_eq!(
        parse_aiff_c_header(&data, &AiffCParseSpec::new()),
        Err(AiffCError::InvalidSampleSize {
            compression: CompressionType::Fl32,
            sample_size: 16,
        })
    );

    let zero_ch = build_comm_body(0, 10, 16, 48_000.0, *b"sowt", "");
    let data_ch = build_aiff_c(&[(*b"FVER", fver), (*b"COMM", zero_ch)]);
    assert_eq!(
        parse_aiff_c_header(&data_ch, &AiffCParseSpec::new()),
        Err(AiffCError::InvalidChannelCount {
            channels: 0,
            max_channels: 64,
        })
    );
}

#[test]
fn extended_80_roundtrip_and_invalid_values() {
    for rate in [8_000.0, 22_050.0, 44_100.0, 48_000.0, 96_000.0, 192_000.0] {
        let encoded = encode_extended_80_be(rate);
        assert!(encoded.is_ok());
        if let Ok(raw) = encoded {
            let decoded = decode_extended_80_be(raw);
            assert!(decoded.is_ok());
            if let Ok(val) = decoded {
                assert!((val - rate).abs() < 1e-6);
            }
        }
    }
    assert!(decode_extended_80_be([0; 10]).is_err());
    assert!(decode_extended_80_be([0x80, 0x0E, 0xAC, 0x44, 0, 0, 0, 0, 0, 0]).is_err());
    assert!(decode_extended_80_be([0x7F, 0xFF, 0x80, 0, 0, 0, 0, 0, 0, 0]).is_err());
}

#[test]
fn decode_sample_helpers_and_unknown_chunks() {
    assert_eq!(decode_sample_sowt_16_le([0x01, 0x00]), 1);
    assert_eq!(decode_sample_sowt_16_le([0xFF, 0xFF]), -1);
    assert_eq!(decode_sample_sowt_24_le([0x00, 0x00, 0x80]), -8_388_608);
    assert_eq!(decode_sample_fl32_be(1.5_f32.to_be_bytes()), 1.5_f32);
    assert_eq!(decode_sample_fl64_be((-2.25_f64).to_be_bytes()), -2.25_f64);

    let fver = AiffCParseSpec::version_1_timestamp().to_be_bytes().to_vec();
    let comm = build_comm_body(2, 10, 16, 48_000.0, *b"sowt", "LE");
    let data = build_aiff_c(&[
        (*b"FVER", fver),
        (*b"JUNK", vec![1, 2, 3]),
        (*b"COMM", comm),
    ]);
    let report = parse_aiff_c_header(&data, &AiffCParseSpec::new());
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(r.unknown_chunks.contains(b"JUNK"));
        assert!(r.chunk_index.contains_key(b"JUNK"));
    }
}

#[test]
fn error_messages_are_chinese_and_descriptive() {
    let err = AiffCError::MissingFverChunk;
    assert!(err.to_string().contains("FVER"));
    let err2 = AiffCError::InvalidFormId(*b"RIFF");
    assert!(err2.to_string().contains("RIFF"));
    assert!(err2.to_string().contains("无效"));
    let err3 = AiffCError::InvalidPstringLength {
        declared: 10,
        remaining: 2,
    };
    assert!(err3.to_string().contains("压缩名称长度"));
}
