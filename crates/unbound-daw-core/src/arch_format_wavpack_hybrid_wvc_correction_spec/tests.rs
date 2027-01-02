use super::{
    AlignmentStatus, DecodeFallbackMode, FallbackReason, WavPackBlockHeader, WavPackHybridError,
    WavPackHybridValidator,
};

fn build_header(
    magic: [u8; 4],
    ck_size: u32,
    version: u16,
    block_index: u64,
    total_samples: Option<u64>,
    block_samples: u32,
    flags: u32,
    crc: u32,
) -> WavPackBlockHeader {
    WavPackBlockHeader {
        magic,
        ck_size,
        version,
        block_index,
        total_samples,
        block_samples,
        flags,
        crc,
    }
}

fn hybrid_flags(sample_rate_index: u32, mono: bool) -> u32 {
    let mut flags = 0x0000_0001 | 0x0000_0008 | (sample_rate_index << 23);
    if mono {
        flags |= 0x0000_0004;
    }
    flags
}

#[test]
fn header_roundtrip_and_flag_accessors() {
    let flags = hybrid_flags(10, false) | 0x0000_0800 | 0x2000_0000;
    let header = build_header(
        *b"wvpk",
        1024,
        0x0410,
        0x0001_0000_0200,
        Some(0x0002_0000_4000),
        4096,
        flags,
        0xDEAD_BEEF,
    );
    let raw = header.to_bytes();
    let parsed = WavPackBlockHeader::parse(&raw);
    assert_eq!(parsed, Ok(header.clone()));
    assert_eq!(header.total_block_bytes(), 1032);
    assert_eq!(header.bytes_per_sample(), 2);
    assert!(!header.is_mono());
    assert!(header.is_hybrid());
    assert!(!header.is_float());
    assert!(header.is_initial_block());
    assert!(!header.is_final_block());
    assert!(header.has_checksum());
    assert_eq!(header.sample_rate_index(), 10);
    assert_eq!(header.sample_rate_hz(), Some(48000));
    assert_eq!(header.end_sample_index(), Ok(0x0001_0000_1200));
}

#[test]
fn header_rejects_short_magic_and_block_size() {
    assert_eq!(
        WavPackBlockHeader::parse(&[0u8; 16]),
        Err(WavPackHybridError::HeaderTooShort {
            expected: 32,
            actual: 16,
        })
    );

    let bad_magic = build_header(*b"RIFF", 32, 0x0410, 0, Some(100), 100, 0x0008, 0).to_bytes();
    let validator = WavPackHybridValidator::default();
    assert_eq!(
        validator.parse_wvc_header(&bad_magic),
        Err(WavPackHybridError::CorrectionMagicInvalid { actual: *b"RIFF" })
    );

    let too_small = build_header(*b"wvpk", 20, 0x0410, 0, Some(100), 100, 0x0008, 0).to_bytes();
    assert_eq!(
        WavPackBlockHeader::parse(&too_small),
        Err(WavPackHybridError::InvalidBlockSize {
            ck_size: 20,
            min_size: 24,
        })
    );
}

#[test]
fn header_supports_unknown_total_samples() {
    let header = build_header(
        *b"wvpk",
        24,
        0x0407,
        0,
        None,
        2048,
        hybrid_flags(9, true),
        1,
    );
    let raw = header.to_bytes();
    assert_eq!(raw[11], 0xFF);
    let parsed = WavPackBlockHeader::parse(&raw);
    assert_eq!(parsed, Ok(header));
    assert_eq!(
        WavPackBlockHeader::parse(&raw).map(|item| item.sample_rate_hz()),
        Ok(Some(44100))
    );
}

#[test]
fn validator_verifies_aligned_hybrid_stream_pair() {
    let validator = WavPackHybridValidator::default();
    let wv = [
        build_header(
            *b"wvpk",
            64,
            0x0410,
            0,
            Some(8192),
            4096,
            hybrid_flags(10, false),
            11,
        ),
        build_header(
            *b"wvpk",
            64,
            0x0410,
            4096,
            Some(8192),
            4096,
            hybrid_flags(10, false),
            22,
        ),
    ];
    let wvc = [
        build_header(
            *b"wvpk",
            48,
            0x0410,
            0,
            Some(8192),
            4096,
            hybrid_flags(10, false),
            33,
        ),
        build_header(
            *b"wvpk",
            48,
            0x0410,
            4096,
            Some(8192),
            4096,
            hybrid_flags(10, false),
            44,
        ),
    ];
    let report = validator.verify_stream_pair(&wv, Some(&wvc));
    assert!(report.is_ok());
    if let Ok(summary) = report {
        assert_eq!(summary.decode_mode, DecodeFallbackMode::HybridLossless);
        assert_eq!(summary.alignment_status, AlignmentStatus::Aligned);
        assert_eq!(summary.fallback_reason, None);
        assert_eq!(summary.verified_block_count, 2);
        assert_eq!(summary.total_wv_frames, 8192);
        assert_eq!(summary.total_wvc_frames, 8192);
        assert!(summary.missing_wvc_indices.is_empty());
        assert!(summary.extra_wvc_indices.is_empty());
    }
}

#[test]
fn validator_handles_pure_lossless_without_wvc() {
    let validator = WavPackHybridValidator::default();
    let wv = [build_header(
        *b"wvpk",
        64,
        0x0410,
        0,
        Some(4096),
        4096,
        0x0001 | (10 << 23),
        99,
    )];
    let report = validator.verify_stream_pair(&wv, None);
    assert!(report.is_ok());
    if let Ok(summary) = report {
        assert_eq!(summary.decode_mode, DecodeFallbackMode::PureLossless);
        assert_eq!(summary.alignment_status, AlignmentStatus::NotApplicable);
        assert_eq!(summary.verified_block_count, 1);
    }
}

#[test]
fn validator_falls_back_when_wvc_missing_or_strict_rejects() {
    let wv = [build_header(
        *b"wvpk",
        64,
        0x0410,
        0,
        Some(4096),
        4096,
        hybrid_flags(10, false),
        1,
    )];

    let fallback_validator = WavPackHybridValidator::default();
    let fallback_report = fallback_validator.verify_stream_pair(&wv, None);
    assert!(fallback_report.is_ok());
    if let Ok(summary) = fallback_report {
        assert_eq!(summary.decode_mode, DecodeFallbackMode::LossyFallback);
        assert_eq!(summary.alignment_status, AlignmentStatus::Misaligned);
        assert_eq!(
            summary.fallback_reason,
            Some(FallbackReason::CorrectionFileAbsent)
        );
        assert!(summary.fallback_detail.is_some());
    }

    let strict_validator = WavPackHybridValidator {
        allow_lossy_fallback: false,
        ..WavPackHybridValidator::default()
    };
    assert_eq!(
        strict_validator.verify_stream_pair(&wv, None),
        Err(WavPackHybridError::CorrectionFileMissing)
    );
}

#[test]
fn validator_detects_missing_extra_and_misaligned_blocks() {
    let validator = WavPackHybridValidator::default();
    let wv = [
        build_header(
            *b"wvpk",
            64,
            0x0410,
            0,
            Some(8192),
            4096,
            hybrid_flags(10, false),
            1,
        ),
        build_header(
            *b"wvpk",
            64,
            0x0410,
            4096,
            Some(8192),
            4096,
            hybrid_flags(10, false),
            2,
        ),
    ];
    let wvc_missing = [build_header(
        *b"wvpk",
        48,
        0x0410,
        0,
        Some(8192),
        4096,
        hybrid_flags(10, false),
        1,
    )];
    let report = validator.verify_stream_pair(&wv, Some(&wvc_missing));
    assert!(report.is_ok());
    if let Ok(summary) = report {
        assert_eq!(summary.decode_mode, DecodeFallbackMode::LossyFallback);
        assert_eq!(
            summary.fallback_reason,
            Some(FallbackReason::MissingOrExtraCorrectionBlock)
        );
        assert!(summary.missing_wvc_indices.contains(&4096));
    }

    let wvc_bad_samples = [
        build_header(
            *b"wvpk",
            48,
            0x0410,
            0,
            Some(8192),
            2048,
            hybrid_flags(10, false),
            1,
        ),
        build_header(
            *b"wvpk",
            48,
            0x0410,
            4096,
            Some(8192),
            4096,
            hybrid_flags(10, false),
            2,
        ),
    ];
    let report_samples = validator.verify_stream_pair(&wv, Some(&wvc_bad_samples));
    assert!(report_samples.is_ok());
    if let Ok(summary) = report_samples {
        assert_eq!(summary.decode_mode, DecodeFallbackMode::LossyFallback);
        assert_eq!(
            summary.fallback_reason,
            Some(FallbackReason::BlockSamplesMisaligned)
        );
    }
}

#[test]
fn validator_enforces_crc_when_required() {
    let validator = WavPackHybridValidator {
        allow_lossy_fallback: false,
        require_matching_crc: true,
        ..WavPackHybridValidator::default()
    };
    let wv = build_header(
        *b"wvpk",
        64,
        0x0410,
        0,
        Some(4096),
        4096,
        hybrid_flags(10, false),
        0xAA,
    );
    let wvc = build_header(
        *b"wvpk",
        48,
        0x0410,
        0,
        Some(4096),
        4096,
        hybrid_flags(10, false),
        0xBB,
    );
    assert_eq!(
        validator.verify_block_pair(&wv, &wvc),
        Err(WavPackHybridError::CrcMismatch {
            block_index: 0,
            wv_crc: 0xAA,
            wvc_crc: 0xBB,
        })
    );
}
