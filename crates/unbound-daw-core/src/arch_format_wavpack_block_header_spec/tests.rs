use super::*;

fn sample_header(
    block_index: u64,
    block_samples: u32,
    total_samples: u64,
    flags_raw: u32,
) -> WavPackBlockHeader {
    WavPackBlockHeader {
        ck_id: *b"wvpk",
        ck_size: 1024,
        version: 0x0410,
        block_index_u8: (block_index >> 32) as u8,
        total_samples_u8: (total_samples >> 32) as u8,
        total_samples_low: total_samples as u32,
        block_index_low: block_index as u32,
        block_samples,
        flags: WavPackFlags::from_raw(flags_raw),
        crc: 0x1234_5678,
    }
}

#[test]
fn round_trip_encode_and_parse() {
    let flags = 1 | (9 << 23) | (1 << 11) | (1 << 12) | (1 << 4);
    let header = sample_header(0, 4096, 4096, flags);
    let bytes = encode_block_header(&header).ok();
    assert!(bytes.is_some());
    let encoded = bytes.unwrap_or([0u8; 32]);
    assert_eq!(encoded.len(), header_byte_len());
    let parsed = parse_block_header(&encoded);
    assert_eq!(parsed, Ok(header));
    assert_eq!(header.flags.bytes_per_sample(), 2);
    assert_eq!(header.flags.bit_depth(), 16);
    assert_eq!(header.flags.standard_sample_rate(), Some(44_100));
    assert_eq!(header.total_samples(), Some(4096));
    assert_eq!(header.payload_size(), 1000);
}

#[test]
fn rejects_short_buffer_and_bad_magic() {
    assert!(matches!(
        parse_block_header(&[0u8; 16]),
        Err(WavPackHeaderError::BufferTooShort {
            actual: 16,
            expected: 32
        })
    ));
    let mut bad = sample_header(0, 1024, 1024, 1 | (10 << 23) | (1 << 11) | (1 << 12));
    bad.ck_id = *b"RIFF";
    assert_eq!(
        validate_block_header(&bad),
        Err(WavPackHeaderError::InvalidMagic(*b"RIFF"))
    );
}

#[test]
fn rejects_invalid_size_and_version() {
    let mut bad_size = sample_header(0, 1024, 1024, 1 | (10 << 23) | (1 << 11) | (1 << 12));
    bad_size.ck_size = 12;
    assert_eq!(
        validate_block_header(&bad_size),
        Err(WavPackHeaderError::InvalidChunkSize(12))
    );

    let mut bad_ver = sample_header(0, 1024, 1024, 1 | (10 << 23) | (1 << 11) | (1 << 12));
    bad_ver.version = 0x0500;
    assert_eq!(
        validate_block_header(&bad_ver),
        Err(WavPackHeaderError::UnsupportedVersion(0x0500))
    );
}

#[test]
fn validates_flag_conflicts() {
    let reserved = sample_header(0, 512, 512, 1 | (1 << 28));
    assert!(matches!(
        validate_block_header(&reserved),
        Err(WavPackHeaderError::ReservedFlagSet(_))
    ));

    let hybrid_sub = sample_header(0, 512, 512, 1 | (1 << 6));
    assert!(matches!(
        validate_block_header(&hybrid_sub),
        Err(WavPackHeaderError::HybridSubflagWithoutHybrid(_))
    ));

    let mono_joint = sample_header(0, 512, 512, 1 | (1 << 2) | (1 << 4));
    assert!(matches!(
        validate_block_header(&mono_joint),
        Err(WavPackHeaderError::MonoStereoFlagConflict(_))
    ));

    let mono_decorr = sample_header(0, 512, 512, 1 | (1 << 2) | (1 << 5));
    assert!(matches!(
        validate_block_header(&mono_decorr),
        Err(WavPackHeaderError::MonoCrossDecorrConflict(_))
    ));

    let float_int32 = sample_header(0, 512, 512, 3 | (1 << 7) | (1 << 8));
    assert!(matches!(
        validate_block_header(&float_int32),
        Err(WavPackHeaderError::FloatInt32Conflict(_))
    ));

    let narrow_float = sample_header(0, 512, 512, 1 | (1 << 7));
    assert_eq!(
        validate_block_header(&narrow_float),
        Err(WavPackHeaderError::InvalidFloatSampleWidth(2))
    );

    let dsd_hybrid = sample_header(0, 512, 512, 0 | (1 << 29) | (1 << 3));
    assert_eq!(
        validate_block_header(&dsd_hybrid),
        Err(WavPackHeaderError::DsdHybridNotAllowed)
    );
}

#[test]
fn handles_unknown_total_samples_and_overflow() {
    let flags = 2 | (10 << 23) | (1 << 11) | (1 << 12);
    let unknown = sample_header(0, 2048, 0xFF_FFFF_FFFF, flags);
    assert_eq!(unknown.total_samples(), None);
    assert_eq!(validate_block_header(&unknown), Ok(()));

    let exceeded = sample_header(1000, 1024, 2000, flags);
    assert_eq!(
        validate_block_header(&exceeded),
        Err(WavPackHeaderError::TotalSamplesExceeded {
            end_index: 2024,
            total_samples: 2000,
        })
    );
}

#[test]
fn validates_hybrid_lossy_and_correction_pair() {
    let hybrid_flags = 2 | (1 << 3) | (1 << 6) | (1 << 9) | (10 << 23) | (1 << 11) | (1 << 12);
    let lossy = sample_header(0, 4096, 4096, hybrid_flags);
    let mut correction = sample_header(0, 4096, 4096, hybrid_flags);
    correction.ck_size = 512;

    assert_eq!(lossy.classify_stream(false), WavPackStreamKind::HybridLossy);
    assert_eq!(
        correction.classify_stream(true),
        WavPackStreamKind::HybridCorrection
    );
    assert_eq!(validate_hybrid_pair(&lossy, &correction), Ok(()));

    correction.crc = 0xDEAD_BEEF;
    assert_eq!(
        validate_hybrid_pair(&lossy, &correction),
        Err(WavPackHeaderError::HybridPairMismatch("crc"))
    );

    let non_hybrid = sample_header(0, 4096, 4096, 2 | (10 << 23) | (1 << 11) | (1 << 12));
    assert_eq!(
        validate_hybrid_pair(&non_hybrid, &correction),
        Err(WavPackHeaderError::HybridPairFlagMissing)
    );
}

#[test]
fn validates_block_sequence_and_active_flags() {
    let base_flags = 1 | (10 << 23) | (1 << 4) | (1 << 30);
    let b0 = sample_header(0, 2048, 4096, base_flags | (1 << 11));
    let b1 = sample_header(2048, 2048, 4096, base_flags | (1 << 12));

    let mut validator = WavPackSequenceValidator::new();
    assert_eq!(
        validator.finish(),
        Err(WavPackHeaderError::SequenceNotStarted)
    );
    assert_eq!(validator.push_block(&b0, false), Ok(()));
    assert_eq!(validator.expected_next_index(), 2048);
    assert_eq!(
        validator.finish(),
        Err(WavPackHeaderError::SequenceMissingFinalBlock)
    );
    assert_eq!(validator.push_block(&b1, false), Ok(()));
    assert_eq!(validator.finish(), Ok(2));
    assert_eq!(
        validator
            .stream_kind_counts()
            .get(&WavPackStreamKind::Lossless),
        Some(&2)
    );
    assert!(b0.flags.active_flag_names().contains("initial_block"));
    assert!(b0.flags.active_flag_names().contains("has_checksum"));

    let b2 = sample_header(4096, 128, 4096, base_flags);
    assert_eq!(
        validator.push_block(&b2, false),
        Err(WavPackHeaderError::SequenceAlreadyFinalized)
    );

    let mut gap_validator = WavPackSequenceValidator::new();
    assert_eq!(gap_validator.push_block(&b0, false), Ok(()));
    let bad_gap = sample_header(1024, 1024, 4096, base_flags | (1 << 12));
    assert_eq!(
        gap_validator.push_block(&bad_gap, false),
        Err(WavPackHeaderError::SequenceGap {
            expected: 2048,
            actual: 1024,
        })
    );
}
