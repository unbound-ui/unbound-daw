use super::*;

#[test]
fn extended80_known_standard_vectors() -> Result<(), AiffSpecError> {
    let cases: &[(f64, [u8; 10])] = &[
        (
            8000.0,
            [0x40, 0x0B, 0xFA, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        ),
        (
            11025.0,
            [0x40, 0x0C, 0xAC, 0x44, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        ),
        (
            22050.0,
            [0x40, 0x0D, 0xAC, 0x44, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        ),
        (
            44100.0,
            [0x40, 0x0E, 0xAC, 0x44, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        ),
        (
            48000.0,
            [0x40, 0x0E, 0xBB, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        ),
        (
            96000.0,
            [0x40, 0x0F, 0xBB, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        ),
        (
            192000.0,
            [0x40, 0x10, 0xBB, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        ),
    ];

    for &(hz, expected_bytes) in cases {
        let encoded = Extended80::from_sample_rate_hz(hz)?;
        assert_eq!(encoded.to_be_bytes(), expected_bytes);
        let decoded = Extended80::from_be_bytes(expected_bytes).to_sample_rate_hz()?;
        assert!((decoded - hz).abs() < 1e-12);
    }
    Ok(())
}

#[test]
fn extended80_rejects_invalid_encodings() {
    let nan = Extended80::from_be_bytes([0x7F, 0xFF, 0xC0, 0, 0, 0, 0, 0, 0, 1]);
    assert!(nan.is_nan());
    assert!(nan.to_sample_rate_hz().is_err());

    let inf = Extended80::from_be_bytes([0x7F, 0xFF, 0x80, 0, 0, 0, 0, 0, 0, 0]);
    assert!(inf.is_inf());
    assert!(inf.to_sample_rate_hz().is_err());

    let neg = Extended80::from_be_bytes([0xC0, 0x0E, 0xAC, 0x44, 0, 0, 0, 0, 0, 0]);
    assert!(neg.sign());
    assert!(neg.to_sample_rate_hz().is_err());

    let zero = Extended80::from_be_bytes([0; 10]);
    assert!(zero.is_zero());
    assert!(zero.to_sample_rate_hz().is_err());

    let bad_j_bit = Extended80::from_be_bytes([0x40, 0x0E, 0x2C, 0x44, 0, 0, 0, 0, 0, 0]);
    assert!(!bad_j_bit.is_normal());
    assert!(bad_j_bit.to_sample_rate_hz().is_err());

    assert!(Extended80::from_sample_rate_hz(0.5).is_err());
    assert!(Extended80::from_sample_rate_hz(2_000_000.0).is_err());
    assert!(Extended80::from_sample_rate_hz(f64::NAN).is_err());
}

#[test]
fn pstring_even_padding_roundtrip() -> Result<(), AiffSpecError> {
    let even_name = "not compressed";
    let enc_even = encode_pstring(even_name)?;
    assert_eq!(enc_even.len() % 2, 0);
    let (dec_even, consumed_even) = decode_pstring(&enc_even)?;
    assert_eq!(dec_even, even_name);
    assert_eq!(consumed_even, enc_even.len());

    let odd_name = "PCM";
    let enc_odd = encode_pstring(odd_name)?;
    assert_eq!(enc_odd.len(), 4);
    let (dec_odd, consumed_odd) = decode_pstring(&enc_odd)?;
    assert_eq!(dec_odd, odd_name);
    assert_eq!(consumed_odd, 4);

    let empty = encode_pstring("")?;
    assert_eq!(empty, vec![0, 0]);
    let (dec_empty, consumed_empty) = decode_pstring(&empty)?;
    assert_eq!(dec_empty, "");
    assert_eq!(consumed_empty, 2);
    Ok(())
}

#[test]
fn aiff_container_roundtrip_and_audit() -> Result<(), AiffSpecError> {
    let comm = CommChunk {
        num_channels: 2,
        num_sample_frames: 3,
        sample_size: 16,
        sample_rate_ext: Extended80::from_sample_rate_hz(44100.0)?,
        compression_type: None,
        compression_name: None,
    };
    let pcm = vec![
        0x00, 0x01, 0x00, 0x02, 0x00, 0x03, 0x00, 0x04, 0x00, 0x05, 0x00, 0x06,
    ];
    let ssnd = SsndChunk {
        offset: 0,
        block_size: 0,
        sound_data: pcm,
    };
    let container = AiffContainer {
        form_type: AiffFormType::Aiff,
        comm,
        ssnd: Some(ssnd),
        extra_chunks: BTreeMap::new(),
    };
    let encoded = encode_aiff(&container)?;
    let decoded = decode_aiff(&encoded)?;
    assert_eq!(decoded, container);

    let report = audit_aiff_container(&encoded)?;
    assert_eq!(report.form_type, AiffFormType::Aiff);
    assert_eq!(report.num_channels, 2);
    assert_eq!(report.sample_size, 16);
    assert_eq!(report.num_sample_frames, 3);
    assert_eq!(report.frame_size_bytes, 4);
    assert!((report.sample_rate_hz - 44100.0).abs() < 1e-12);
    assert!(report.ssnd_present);
    assert!(report.alignment_ok);
    assert!(report.warnings.is_empty());
    Ok(())
}

#[test]
fn aifc_container_with_fver_and_odd_chunk_pad() -> Result<(), AiffSpecError> {
    let mut extra = BTreeMap::new();
    extra.insert("FVER".to_string(), vec![vec![0xA2, 0x80, 0x51, 0x40]]);
    extra.insert("NAME".to_string(), vec![b"Odd".to_vec()]);
    let comm = CommChunk {
        num_channels: 1,
        num_sample_frames: 2,
        sample_size: 32,
        sample_rate_ext: Extended80::from_sample_rate_hz(96000.0)?,
        compression_type: Some(CompressionType::Fl32),
        compression_name: Some("32-bit float".to_string()),
    };
    let ssnd = SsndChunk {
        offset: 4,
        block_size: 4,
        sound_data: vec![0, 0, 0, 0, 0x3F, 0x80, 0, 0, 0xBF, 0x80, 0, 0],
    };
    let container = AiffContainer {
        form_type: AiffFormType::Aifc,
        comm,
        ssnd: Some(ssnd),
        extra_chunks: extra,
    };
    let encoded = encode_aiff(&container)?;
    let decoded = decode_aiff(&encoded)?;
    assert_eq!(decoded, container);

    let report = audit_aiff_container(&encoded)?;
    assert_eq!(report.form_type, AiffFormType::Aifc);
    assert_eq!(report.chunk_counts.get("NAME"), Some(&1));
    assert_eq!(report.chunk_counts.get("FVER"), Some(&1));
    assert!(report.alignment_ok);
    assert!(report.warnings.is_empty());
    Ok(())
}

#[test]
fn parse_chunk_headers_rejects_nonzero_pad() -> Result<(), AiffSpecError> {
    let mut raw = encode_chunk(FourCc::from_bytes(*b"NAME")?, b"abc")?;
    let last_idx = raw.len() - 1;
    raw[last_idx] = 0x55;
    let err = parse_chunk_headers(&raw);
    assert!(matches!(err, Err(AiffSpecError::InvalidPadByte { .. })));
    Ok(())
}

#[test]
fn ssnd_alignment_validation_and_file_offset() -> Result<(), AiffSpecError> {
    let ssnd = SsndChunk {
        offset: 8,
        block_size: 8,
        sound_data: vec![0_u8; 16],
    };
    assert!(ssnd.validate_alignment(4).is_ok());
    assert_eq!(ssnd.aligned_data_start(100)?, 116);

    let bad_block = SsndChunk {
        offset: 3,
        block_size: 8,
        sound_data: vec![0_u8; 15],
    };
    assert!(matches!(
        bad_block.validate_alignment(4),
        Err(AiffSpecError::InvalidSsndAlignment { .. })
    ));

    let bad_frame = SsndChunk {
        offset: 0,
        block_size: 0,
        sound_data: vec![0_u8; 10],
    };
    assert!(matches!(
        bad_frame.validate_alignment(4),
        Err(AiffSpecError::InvalidSsndAlignment { .. })
    ));
    Ok(())
}

#[test]
fn decode_rejects_duplicate_and_missing_comm() -> Result<(), AiffSpecError> {
    let empty_form = b"FORM\x00\x00\x00\x04AIFF";
    assert!(matches!(
        decode_aiff(empty_form),
        Err(AiffSpecError::MissingChunk { .. })
    ));

    let comm = CommChunk {
        num_channels: 1,
        num_sample_frames: 0,
        sample_size: 16,
        sample_rate_ext: Extended80::from_sample_rate_hz(48000.0)?,
        compression_type: None,
        compression_name: None,
    };
    let comm_chunk = encode_chunk(FourCc::comm(), &comm.encode(AiffFormType::Aiff)?)?;
    let mut body = Vec::new();
    body.extend_from_slice(b"AIFF");
    body.extend_from_slice(&comm_chunk);
    body.extend_from_slice(&comm_chunk);
    let mut dup = Vec::new();
    dup.extend_from_slice(b"FORM");
    dup.extend_from_slice(&(body.len() as u32).to_be_bytes());
    dup.extend_from_slice(&body);
    assert!(matches!(
        decode_aiff(&dup),
        Err(AiffSpecError::DuplicateChunk { .. })
    ));
    Ok(())
}
