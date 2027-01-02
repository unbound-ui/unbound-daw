use super::{
    AiffCompressionKind, AiffExtended80, AiffFormType, AiffSpecError, bytes_per_sample,
    classify_compression, encode_extended80_sample_rate, format_chunk_id, parse_comm_chunk,
    parse_extended80, parse_ssnd_chunk, validate_aiff_bytes, validate_pcm_alignment,
    validate_sample_rate_80,
};

fn build_chunk(id: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + payload.len() + (payload.len() & 1));
    out.extend_from_slice(id);
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(payload);
    if (payload.len() & 1) == 1 {
        out.push(0);
    }
    out
}

fn build_form(form_type: &[u8; 4], chunks: &[Vec<u8>]) -> Vec<u8> {
    let body_len: usize = chunks.iter().map(|c| c.len()).sum();
    let form_size = (4 + body_len) as u32;
    let mut out = Vec::with_capacity(12 + body_len);
    out.extend_from_slice(b"FORM");
    out.extend_from_slice(&form_size.to_be_bytes());
    out.extend_from_slice(form_type);
    for c in chunks {
        out.extend_from_slice(c);
    }
    out
}

fn build_comm_payload(channels: u16, frames: u32, bits: u16, rate_hz: f64) -> Vec<u8> {
    let mut p = Vec::with_capacity(18);
    p.extend_from_slice(&channels.to_be_bytes());
    p.extend_from_slice(&frames.to_be_bytes());
    p.extend_from_slice(&bits.to_be_bytes());
    let rate = match encode_extended80_sample_rate(rate_hz) {
        Ok(r) => r,
        Err(_) => [0_u8; 10],
    };
    p.extend_from_slice(&rate);
    p
}

fn build_ssnd_payload(offset: u32, block_size: u32, pcm_len: usize) -> Vec<u8> {
    let mut p = Vec::with_capacity(8 + pcm_len);
    p.extend_from_slice(&offset.to_be_bytes());
    p.extend_from_slice(&block_size.to_be_bytes());
    p.resize(8 + pcm_len, 0x11);
    p
}

#[test]
fn extended80_roundtrip_common_rates() {
    let rates = [
        8_000.0, 22_050.0, 44_100.0, 48_000.0, 96_000.0, 192_000.0, 384_000.0,
    ];
    for hz in rates {
        let encoded = match encode_extended80_sample_rate(hz) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "编码失败: {e}");
                return;
            }
        };
        let decoded = match validate_sample_rate_80(encoded) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "解码失败: {e}");
                return;
            }
        };
        assert!((decoded - hz).abs() < 1e-6);
    }
}

#[test]
fn extended80_known_44100_bytes() {
    let raw: [u8; 10] = [0x40, 0x0E, 0xAC, 0x44, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    let ext = parse_extended80(raw);
    assert!(!ext.sign());
    assert_eq!(ext.exponent(), 0x400E);
    let hz = match ext.to_sample_rate_hz() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "解析失败: {e}");
            return;
        }
    };
    assert!((hz - 44_100.0).abs() < 1e-9);
}

#[test]
fn extended80_rejects_invalid_values() {
    let zero = [0_u8; 10];
    assert_eq!(
        validate_sample_rate_80(zero),
        Err(AiffSpecError::ZeroSampleRate)
    );

    let neg: [u8; 10] = [0xC0, 0x0E, 0xAC, 0x44, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    assert_eq!(
        validate_sample_rate_80(neg),
        Err(AiffSpecError::NegativeSampleRate)
    );

    let inf: [u8; 10] = [0x7F, 0xFF, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    assert_eq!(
        validate_sample_rate_80(inf),
        Err(AiffSpecError::NonFiniteSampleRate)
    );

    let nan: [u8; 10] = [0x7F, 0xFF, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01];
    assert_eq!(
        validate_sample_rate_80(nan),
        Err(AiffSpecError::NonFiniteSampleRate)
    );

    let subnormal: [u8; 10] = [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01];
    assert_eq!(
        validate_sample_rate_80(subnormal),
        Err(AiffSpecError::SubnormalSampleRate)
    );

    let unnorm: [u8; 10] = [0x40, 0x0E, 0x2C, 0x44, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    assert_eq!(
        validate_sample_rate_80(unnorm),
        Err(AiffSpecError::NonNormalMantissa)
    );

    let too_high = AiffExtended80::encode_sample_rate(500_000.0);
    assert!(matches!(
        too_high,
        Err(AiffSpecError::SampleRateOutOfRange { .. })
    ));
}

#[test]
fn valid_aiff_full_report() {
    let comm_payload = build_comm_payload(2, 48_000, 24, 48_000.0);
    let ssnd_payload = build_ssnd_payload(0, 0, 48_000 * 2 * 3);
    let data = build_form(
        b"AIFF",
        &[
            build_chunk(b"COMM", &comm_payload),
            build_chunk(b"SSND", &ssnd_payload),
        ],
    );
    let report = match validate_aiff_bytes(&data) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "校验失败: {e}");
            return;
        }
    };
    assert_eq!(report.form_type, AiffFormType::Aiff);
    assert_eq!(report.bytes_per_frame, 6);
    assert_eq!(report.required_pcm_bytes, 288_000);
    assert!((report.duration_seconds - 1.0).abs() < 1e-9);
    assert_eq!(
        report.chunk_order,
        vec![String::from("COMM"), String::from("SSND")]
    );
    assert!(report.seen_ids.contains("COMM"));
    assert!(report.seen_ids.contains("SSND"));
    assert_eq!(report.chunk_counts.get("COMM"), Some(&1));
    assert!(report.warnings.is_empty());
}

#[test]
fn valid_aifc_with_compression_name_and_fver() {
    let mut comm_payload = build_comm_payload(1, 100, 32, 44_100.0);
    comm_payload.extend_from_slice(b"fl32");
    let label = b"IEEE 32-bit float";
    comm_payload.push(label.len() as u8);
    comm_payload.extend_from_slice(label);
    let fver_payload = 0xA280_5140_u32.to_be_bytes();
    let ssnd_payload = build_ssnd_payload(0, 0, 100);
    let data = build_form(
        b"AIFC",
        &[
            build_chunk(b"FVER", &fver_payload),
            build_chunk(b"COMM", &comm_payload),
            build_chunk(b"SSND", &ssnd_payload),
        ],
    );
    let report = match validate_aiff_bytes(&data) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "校验失败: {e}");
            return;
        }
    };
    assert_eq!(report.form_type, AiffFormType::Aifc);
    assert_eq!(report.comm.compression_type, Some(*b"fl32"));
    assert_eq!(
        report.comm.compression_name.as_deref(),
        Some("IEEE 32-bit float")
    );
    assert_eq!(classify_compression(*b"fl32"), AiffCompressionKind::Fl32);
    assert_eq!(classify_compression(*b"sowt"), AiffCompressionKind::Sowt);
    assert_eq!(classify_compression(*b"NONE"), AiffCompressionKind::None);
    assert!(report.warnings.is_empty());
}

#[test]
fn aifc_missing_fver_emits_warning() {
    let mut comm_payload = build_comm_payload(2, 10, 16, 48_000.0);
    comm_payload.extend_from_slice(b"NONE");
    let ssnd_payload = build_ssnd_payload(0, 0, 40);
    let data = build_form(
        b"AIFC",
        &[
            build_chunk(b"COMM", &comm_payload),
            build_chunk(b"SSND", &ssnd_payload),
        ],
    );
    let report = match validate_aiff_bytes(&data) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "校验失败: {e}");
            return;
        }
    };
    assert_eq!(report.warnings.len(), 1);
    assert!(report.warnings[0].contains("FVER"));
}

#[test]
fn comm_and_ssnd_validation_errors() {
    let bad_comm_len = vec![0_u8; 16];
    assert!(matches!(
        parse_comm_chunk(AiffFormType::Aiff, &bad_comm_len),
        Err(AiffSpecError::InvalidCommSize { .. })
    ));

    let zero_ch = build_comm_payload(0, 10, 16, 44_100.0);
    assert_eq!(
        parse_comm_chunk(AiffFormType::Aiff, &zero_ch),
        Err(AiffSpecError::InvalidChannelCount(0))
    );

    let bad_bits = build_comm_payload(2, 10, 0, 44_100.0);
    assert_eq!(
        parse_comm_chunk(AiffFormType::Aiff, &bad_bits),
        Err(AiffSpecError::InvalidSampleSizeBits(0))
    );

    let short_ssnd = vec![0_u8; 4];
    assert_eq!(
        parse_ssnd_chunk(&short_ssnd, 32),
        Err(AiffSpecError::InvalidSsndSize(4))
    );

    let unaligned_ssnd = build_ssnd_payload(3, 4, 16);
    assert_eq!(
        parse_ssnd_chunk(&unaligned_ssnd, 32),
        Err(AiffSpecError::InvalidBlockAlignment {
            block_size: 4,
            offset: 3,
        })
    );
}

#[test]
fn container_and_pcm_mismatch_errors() {
    assert!(matches!(
        validate_aiff_bytes(b"FORM"),
        Err(AiffSpecError::FileTooShort { .. })
    ));

    let bad_id = b"RIFF\x00\x00\x00\x04AIFF";
    assert!(matches!(
        validate_aiff_bytes(bad_id),
        Err(AiffSpecError::InvalidFormId(_))
    ));

    let bad_type = b"FORM\x00\x00\x00\x04WAVE";
    assert!(matches!(
        validate_aiff_bytes(bad_type),
        Err(AiffSpecError::UnsupportedFormType(_))
    ));

    let comm_payload = build_comm_payload(2, 100, 16, 44_100.0);
    let ssnd_payload = build_ssnd_payload(0, 0, 10);
    let short_pcm = build_form(
        b"AIFF",
        &[
            build_chunk(b"COMM", &comm_payload),
            build_chunk(b"SSND", &ssnd_payload),
        ],
    );
    assert!(matches!(
        validate_aiff_bytes(&short_pcm),
        Err(AiffSpecError::FrameDataMismatch { .. })
    ));

    let missing_ssnd = build_form(b"AIFF", &[build_chunk(b"COMM", &comm_payload)]);
    assert_eq!(
        validate_aiff_bytes(&missing_ssnd),
        Err(AiffSpecError::MissingRequiredChunk(String::from("SSND")))
    );

    let dup_comm = build_form(
        b"AIFF",
        &[
            build_chunk(b"COMM", &comm_payload),
            build_chunk(b"COMM", &comm_payload),
            build_chunk(b"SSND", &ssnd_payload),
        ],
    );
    assert_eq!(
        validate_aiff_bytes(&dup_comm),
        Err(AiffSpecError::DuplicateRequiredChunk(String::from("COMM")))
    );
}

#[test]
fn utility_helpers_and_chinese_messages() {
    assert_eq!(bytes_per_sample(8), 1);
    assert_eq!(bytes_per_sample(16), 2);
    assert_eq!(bytes_per_sample(20), 3);
    assert_eq!(bytes_per_sample(24), 3);
    assert_eq!(format_chunk_id(*b"COMM"), "COMM");
    assert_eq!(format_chunk_id([b'A', 0x01, b'C', b'D']), "A?CD");

    let comm_payload = build_comm_payload(2, 16, 24, 48_000.0);
    let comm = match parse_comm_chunk(AiffFormType::Aiff, &comm_payload) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "解析失败: {e}");
            return;
        }
    };
    let ssnd_payload = build_ssnd_payload(0, 0, 96);
    let ssnd = match parse_ssnd_chunk(&ssnd_payload, 40) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "解析失败: {e}");
            return;
        }
    };
    assert_eq!(validate_pcm_alignment(&comm, &ssnd), Ok((6, 96)));
    let msg = format!("{}", AiffSpecError::ZeroSampleRate);
    assert!(msg.contains("采样率"));
}
