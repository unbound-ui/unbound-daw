use super::{
    ByteOrder, ChunkId, ContainerFormat, ContainerValidationError, DiagnosticSeverity,
    ExtendedFloatClass, PaddingPolicy, ValidatorConfig, check_caf_64bit_span,
    decode_ieee80_sample_rate, encode_ieee80_sample_rate, even_padded_length,
    inspect_ieee80_extended, read_be_f64, read_be_i64, read_be_u16, read_be_u32, read_be_u64,
    read_chunk_id, sniff_container_format, validate_container,
};

fn push_aiff_chunk(out: &mut Vec<u8>, id: &[u8; 4], payload: &[u8], pad_byte: Option<u8>) {
    out.extend_from_slice(id);
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(payload);
    if payload.len() & 1 == 1
        && let Some(b) = pad_byte
    {
        out.push(b);
    }
}

fn build_aiff_container(
    form_type: &[u8; 4],
    chunks: &[(&[u8; 4], Vec<u8>, Option<u8>)],
) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(form_type);
    for (id, payload, pad_byte) in chunks {
        push_aiff_chunk(&mut body, id, payload, *pad_byte);
    }
    let mut out = Vec::with_capacity(8 + body.len());
    out.extend_from_slice(b"FORM");
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(&body);
    out
}

fn build_aiff_comm_payload(channels: u16, frames: u32, bits: u16, rate_hz: f64) -> Vec<u8> {
    let mut out = Vec::with_capacity(18);
    out.extend_from_slice(&channels.to_be_bytes());
    out.extend_from_slice(&frames.to_be_bytes());
    out.extend_from_slice(&bits.to_be_bytes());
    let encoded = match encode_ieee80_sample_rate(rate_hz) {
        Ok(v) => v,
        Err(_) => [0u8; 10],
    };
    out.extend_from_slice(&encoded);
    out
}

fn build_aiff_ssnd_payload(offset: u32, block_size: u32, audio: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + audio.len());
    out.extend_from_slice(&offset.to_be_bytes());
    out.extend_from_slice(&block_size.to_be_bytes());
    out.extend_from_slice(audio);
    out
}

fn push_caf_chunk(out: &mut Vec<u8>, id: &[u8; 4], signed_size: i64, payload: &[u8]) {
    out.extend_from_slice(id);
    out.extend_from_slice(&signed_size.to_be_bytes());
    out.extend_from_slice(payload);
}

fn build_caf_desc_payload(
    sample_rate: f64,
    format_id: &[u8; 4],
    format_flags: u32,
    bytes_per_packet: u32,
    frames_per_packet: u32,
    channels_per_frame: u32,
    bits_per_channel: u32,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(32);
    out.extend_from_slice(&sample_rate.to_bits().to_be_bytes());
    out.extend_from_slice(format_id);
    out.extend_from_slice(&format_flags.to_be_bytes());
    out.extend_from_slice(&bytes_per_packet.to_be_bytes());
    out.extend_from_slice(&frames_per_packet.to_be_bytes());
    out.extend_from_slice(&channels_per_frame.to_be_bytes());
    out.extend_from_slice(&bits_per_channel.to_be_bytes());
    out
}

fn build_caf_file(version: u16, flags: u16, chunks: &[(&[u8; 4], i64, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"caff");
    out.extend_from_slice(&version.to_be_bytes());
    out.extend_from_slice(&flags.to_be_bytes());
    for (id, signed_size, payload) in chunks {
        push_caf_chunk(&mut out, id, *signed_size, payload);
    }
    out
}

#[test]
fn ieee80_extended_sample_rate_roundtrip_and_invalid_states() {
    let rates = [
        8000.0, 22050.0, 44100.0, 48000.0, 88200.0, 96000.0, 176400.0, 192000.0,
    ];
    for rate in rates {
        let encoded = encode_ieee80_sample_rate(rate);
        assert!(encoded.is_ok());
        if let Ok(raw) = encoded {
            let decoded = decode_ieee80_sample_rate(raw);
            assert!(decoded.is_ok());
            if let Ok(val) = decoded {
                assert!((val - rate).abs() < 1e-9);
            }
            let info = inspect_ieee80_extended(raw);
            assert_eq!(info.class, ExtendedFloatClass::Normal);
            assert!(!info.negative);
        }
    }

    let known_44100 = [0x40, 0x0e, 0xac, 0x44, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    assert_eq!(decode_ieee80_sample_rate(known_44100), Ok(44100.0));

    let zero_raw = [0u8; 10];
    assert_eq!(
        inspect_ieee80_extended(zero_raw).class,
        ExtendedFloatClass::Zero
    );
    assert!(matches!(
        decode_ieee80_sample_rate(zero_raw),
        Err(ContainerValidationError::InvalidExtendedFloat { .. })
    ));

    let inf_raw = [0x7f, 0xff, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    assert_eq!(
        inspect_ieee80_extended(inf_raw).class,
        ExtendedFloatClass::Infinity
    );
    assert!(decode_ieee80_sample_rate(inf_raw).is_err());

    let nan_raw = [0x7f, 0xff, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01];
    assert_eq!(
        inspect_ieee80_extended(nan_raw).class,
        ExtendedFloatClass::NaN
    );
    assert!(decode_ieee80_sample_rate(nan_raw).is_err());

    let neg_raw = [0xc0, 0x0e, 0xac, 0x44, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    assert!(decode_ieee80_sample_rate(neg_raw).is_err());

    let subnormal_raw = [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01];
    assert_eq!(
        inspect_ieee80_extended(subnormal_raw).class,
        ExtendedFloatClass::Subnormal
    );
    assert!(decode_ieee80_sample_rate(subnormal_raw).is_err());

    assert!(encode_ieee80_sample_rate(0.0).is_err());
    assert!(encode_ieee80_sample_rate(-48000.0).is_err());
    assert!(encode_ieee80_sample_rate(f64::NAN).is_err());
}

#[test]
fn valid_aiff_and_even_padding_validation() {
    assert_eq!(even_padded_length(5), Some((6, 1)));
    assert_eq!(even_padded_length(6), Some((6, 0)));
    assert_eq!(even_padded_length(u64::MAX), None);

    let comm = build_aiff_comm_payload(2, 4, 16, 44100.0);
    let ssnd = build_aiff_ssnd_payload(
        0,
        0,
        &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16],
    );
    let anno = b"hello".to_vec();

    let clean_aiff = build_aiff_container(
        b"AIFF",
        &[
            (b"COMM", comm.clone(), None),
            (b"ANNO", anno.clone(), Some(0)),
            (b"SSND", ssnd.clone(), None),
        ],
    );
    let config = ValidatorConfig::default();
    let report = validate_container(&clean_aiff, &config);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.format, ContainerFormat::Aiff);
        assert_eq!(r.byte_order, ByteOrder::BigEndian);
        assert_eq!(r.odd_chunk_count, 1);
        assert_eq!(r.total_padding_bytes, 1);
        assert_eq!(r.sample_rate_hz(), Some(44100.0));
        assert_eq!(r.audio_payload_bytes(), Some(16));
        assert!(r.is_clean());
        assert_eq!(r.warning_count(), 0);
        assert!(r.format.requires_even_padding());
        assert!(!r.format.supports_64bit_length());
    }

    let dirty_pad_aiff = build_aiff_container(
        b"AIFF",
        &[
            (b"COMM", comm, None),
            (b"ANNO", anno, Some(0x7f)),
            (b"SSND", ssnd, None),
        ],
    );
    let strict_err = validate_container(&dirty_pad_aiff, &config);
    assert!(matches!(
        strict_err,
        Err(ContainerValidationError::NonZeroPaddingByte { byte: 0x7f, .. })
    ));

    let lenient_cfg = ValidatorConfig {
        padding_policy: PaddingPolicy::AllowNonZeroWithWarning,
        ..ValidatorConfig::default()
    };
    let warn_report = validate_container(&dirty_pad_aiff, &lenient_cfg);
    assert!(warn_report.is_ok());
    if let Ok(r) = warn_report {
        assert_eq!(r.warning_count(), 1);
        assert_eq!(r.diagnostics[0].severity, DiagnosticSeverity::Warning);
    }
}

#[test]
fn valid_aifc_requires_fver_and_compression_type() {
    let mut comm = build_aiff_comm_payload(2, 2, 16, 48000.0);
    comm.extend_from_slice(b"sowt");
    let comp_name = b"PCM16";
    comm.push(comp_name.len() as u8);
    comm.extend_from_slice(comp_name);

    let fver = 0xA280_5140u32.to_be_bytes().to_vec();
    let ssnd = build_aiff_ssnd_payload(0, 0, &[0u8; 8]);

    let aifc = build_aiff_container(
        b"AIFC",
        &[
            (b"FVER", fver, None),
            (b"COMM", comm.clone(), None),
            (b"SSND", ssnd.clone(), None),
        ],
    );
    let cfg = ValidatorConfig::default();
    let report = validate_container(&aifc, &cfg);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.format, ContainerFormat::Aifc);
        assert_eq!(r.aifc_format_version_timestamp, Some(0xA280_5140));
        if let Some(info) = r.aiff_comm {
            assert_eq!(info.compression_type, Some(ChunkId::new(*b"sowt")));
            assert_eq!(info.compression_name.as_deref(), Some("PCM16"));
        }
    }

    let missing_fver =
        build_aiff_container(b"AIFC", &[(b"COMM", comm, None), (b"SSND", ssnd, None)]);
    let err = validate_container(&missing_fver, &cfg);
    assert!(matches!(
        err,
        Err(ContainerValidationError::MissingRequiredChunk { .. })
    ));
}

#[test]
fn caf_64bit_unknown_length_data_and_overflow_guards() {
    let desc = build_caf_desc_payload(96000.0, b"lpcm", 0, 8, 1, 2, 32);
    let mut data_payload = Vec::new();
    data_payload.extend_from_slice(&0u32.to_be_bytes());
    data_payload.extend_from_slice(&[0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88]);

    let caf_stream = build_caf_file(
        1,
        0,
        &[
            (b"desc", desc.len() as i64, desc.clone()),
            (b"data", -1, data_payload.clone()),
        ],
    );
    let cfg = ValidatorConfig::default();
    let report = validate_container(&caf_stream, &cfg);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.format, ContainerFormat::Caf);
        assert!(r.format.supports_64bit_length());
        assert!(!r.format.requires_even_padding());
        assert!(r.has_64bit_unknown_length_data);
        assert_eq!(r.sample_rate_hz(), Some(96000.0));
        assert_eq!(r.audio_payload_bytes(), Some(8));
        assert_eq!(r.caf_version, Some(1));
        assert_eq!(r.caf_flags, Some(0));
        assert!(r.is_clean());
    }

    let bad_unknown_non_data = build_caf_file(
        1,
        0,
        &[
            (b"desc", -1, desc.clone()),
            (b"data", data_payload.len() as i64, data_payload.clone()),
        ],
    );
    assert!(matches!(
        validate_container(&bad_unknown_non_data, &cfg),
        Err(ContainerValidationError::CafUnknownLengthNotAllowed { .. })
    ));

    let bad_neg_two = build_caf_file(
        1,
        0,
        &[
            (b"desc", desc.len() as i64, desc.clone()),
            (b"data", -2, data_payload.clone()),
        ],
    );
    assert!(matches!(
        validate_container(&bad_neg_two, &cfg),
        Err(ContainerValidationError::InvalidCafNegativeSize {
            signed_size: -2,
            ..
        })
    ));

    let overflow_size = i64::MAX;
    let bad_overflow = build_caf_file(
        1,
        0,
        &[
            (b"desc", desc.len() as i64, desc),
            (b"data", overflow_size, data_payload),
        ],
    );
    assert!(matches!(
        validate_container(&bad_overflow, &cfg),
        Err(ContainerValidationError::ChunkExceedsFileBounds { .. })
    ));

    assert!(matches!(
        check_caf_64bit_span(u64::MAX - 4, 16, ChunkId::new(*b"data"), u64::MAX, true),
        Err(ContainerValidationError::ChunkPayloadOverflow { .. })
    ));
    assert!(matches!(
        check_caf_64bit_span(100, i64::MAX, ChunkId::new(*b"data"), 200, true),
        Err(ContainerValidationError::ChunkExceedsFileBounds { .. })
    ));
    assert_eq!(
        check_caf_64bit_span(100, -1, ChunkId::new(*b"data"), 150, true),
        Ok((38, true))
    );
}

#[test]
fn big_endian_readers_and_error_display_chinese() {
    let buf = [
        0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, b'c', b'a', b'f', b'f',
    ];
    assert_eq!(read_be_u16(&buf, 0), Some(0x0102));
    assert_eq!(read_be_u32(&buf, 0), Some(0x0102_0304));
    assert_eq!(read_be_u64(&buf, 0), Some(0x0102_0304_0506_0708));
    assert_eq!(read_be_i64(&buf, 0), Some(0x0102_0304_0506_0708));
    assert_eq!(
        read_be_f64(&buf, 0),
        Some(f64::from_bits(0x0102_0304_0506_0708))
    );
    assert_eq!(read_chunk_id(&buf, 8), Some(ChunkId::new(*b"caff")));
    assert_eq!(read_be_u64(&buf, 8), None);
    assert_eq!(ByteOrder::BigEndian.label_zh(), "大端序");
    assert_eq!(ByteOrder::LittleEndian.label_zh(), "小端序");
    assert_eq!(ContainerFormat::Caf.label_zh(), "CAF 核心音频容器");

    assert!(sniff_container_format(b"RIFF").is_err());
    let msg = format!(
        "{}",
        ContainerValidationError::InvalidCafNegativeSize {
            chunk_id: ChunkId::new(*b"free"),
            offset: 40,
            signed_size: -9,
        }
    );
    assert!(msg.contains("非法负长度"));
}
