use super::{
    Endianness, FormatVersion, HeaderFlags, InvalidationPolicy, InvalidationReason,
    InvalidationVerdict, PeakCacheCodecError, PeakCacheDocument, PeakChunk, PeakFrame,
    QuantizationFormat, SourceFileBinding, VersionCompatibility, VersionPolicy, chunk_magic_bytes,
    compute_crc32, compute_fnv1a64, current_format_version, decode_peak_cache,
    decode_peak_cache_header, decode_peak_cache_with_recovery, decode_peak_frames,
    downsample_peak_frames, encode_peak_cache, encode_peak_frames, evaluate_source_binding,
    file_magic_bytes, footer_magic_bytes,
};

fn sample_binding() -> SourceFileBinding {
    let (fnv, crc) = SourceFileBinding::compute_partial_fingerprint(
        b"RIFF\x24\x00\x00\x00WAVEfmt ",
        b"tail-audio-samples-99887766",
    );
    SourceFileBinding {
        file_size_bytes: 1_048_576,
        modified_unix_ns: 1_750_000_000_000_000_000,
        sample_rate_hz: 48_000,
        channel_count: 2,
        total_source_frames: 240_000,
        head_tail_fnv1a64: fnv,
        content_crc32: crc,
        source_key_fnv1a64: SourceFileBinding::hash_source_key("audio/drums_take01.wav"),
    }
}

fn sample_frames() -> Vec<PeakFrame> {
    let f0 = match PeakFrame::new(-0.75, 0.85, 0.42) {
        Ok(v) => v,
        Err(_) => PeakFrame::silence(),
    };
    let f1 = match PeakFrame::new(-0.25, 0.30, 0.15) {
        Ok(v) => v,
        Err(_) => PeakFrame::silence(),
    };
    let f2 = match PeakFrame::new(-1.0, 1.0, 0.7071) {
        Ok(v) => v,
        Err(_) => PeakFrame::silence(),
    };
    let f3 = PeakFrame::silence();
    vec![f0, f1, f2, f3]
}

fn sample_document(endianness: Endianness, quantization: QuantizationFormat) -> PeakCacheDocument {
    let frames = sample_frames();
    let downsampled = match downsample_peak_frames(&frames, 2) {
        Ok(v) => v,
        Err(_) => Vec::new(),
    };
    PeakCacheDocument {
        version: current_format_version(),
        endianness,
        flags: HeaderFlags::standard_multi_lod().with_strict_monotonic_time(),
        default_quantization: quantization,
        source_binding: sample_binding(),
        chunks: vec![
            PeakChunk {
                lod_samples_per_peak: 256,
                channel_index: 0,
                frame_start_index: 0,
                quantization,
                frames: frames.clone(),
            },
            PeakChunk {
                lod_samples_per_peak: 512,
                channel_index: 1,
                frame_start_index: 0,
                quantization,
                frames: downsampled,
            },
        ],
    }
}

#[test]
fn magic_and_checksum_reference_vectors() {
    assert_eq!(file_magic_bytes().len(), 8);
    assert_eq!(chunk_magic_bytes(), *b"PKCK");
    assert_eq!(footer_magic_bytes().len(), 8);
    assert_eq!(compute_crc32(b"123456789"), 0xCBF4_3926);
    assert_eq!(compute_fnv1a64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(compute_fnv1a64(b"foobar"), 0x8594_4171_f739_67e8);
}

#[test]
fn roundtrip_little_and_big_endian_all_quantizations() {
    let modes = [
        (
            Endianness::Little,
            QuantizationFormat::Int8Compact,
            0.02_f32,
        ),
        (Endianness::Big, QuantizationFormat::Int8Compact, 0.02_f32),
        (
            Endianness::Little,
            QuantizationFormat::Int16Symmetric,
            0.0002_f32,
        ),
        (
            Endianness::Big,
            QuantizationFormat::Int16Symmetric,
            0.0002_f32,
        ),
        (Endianness::Little, QuantizationFormat::Float32Full, 0.0_f32),
        (Endianness::Big, QuantizationFormat::Float32Full, 0.0_f32),
    ];

    for (endian, quant, tol) in modes {
        let doc = sample_document(endian, quant);
        let encoded = match encode_peak_cache(&doc) {
            Ok(bytes) => bytes,
            Err(err) => {
                assert!(false, "{}", err);
                return;
            }
        };
        let (decoded, compat) = match decode_peak_cache(&encoded, VersionPolicy::strict_current()) {
            Ok(pair) => pair,
            Err(err) => {
                assert!(false, "{}", err);
                return;
            }
        };
        assert_eq!(compat, VersionCompatibility::ExactMatch);
        assert_eq!(decoded.endianness, endian);
        assert_eq!(decoded.version, doc.version);
        assert_eq!(decoded.flags, doc.flags);
        assert!(decoded.flags.has_rms());
        assert!(decoded.flags.has_multi_lod());
        assert!(decoded.flags.has_extended_fingerprint());
        assert!(decoded.flags.has_strict_monotonic_time());
        assert_eq!(decoded.source_binding, doc.source_binding);
        assert_eq!(decoded.chunks.len(), doc.chunks.len());

        let idx_map = decoded.index_by_lod_and_channel();
        assert_eq!(idx_map.get(&(256, 0)), Some(&vec![0]));
        assert_eq!(idx_map.get(&(512, 1)), Some(&vec![1]));

        for (orig_c, dec_c) in doc.chunks.iter().zip(decoded.chunks.iter()) {
            assert_eq!(orig_c.lod_samples_per_peak, dec_c.lod_samples_per_peak);
            assert_eq!(orig_c.channel_index, dec_c.channel_index);
            assert_eq!(orig_c.quantization, dec_c.quantization);
            assert_eq!(orig_c.frames.len(), dec_c.frames.len());
            for (of, df) in orig_c.frames.iter().zip(dec_c.frames.iter()) {
                assert!((of.min_sample - df.min_sample).abs() <= tol);
                assert!((of.max_sample - df.max_sample).abs() <= tol);
                assert!((of.rms - df.rms).abs() <= tol);
            }
        }
    }
}

#[test]
fn version_policy_matrix_validation() {
    let strict = VersionPolicy::strict_current();
    assert_eq!(
        strict.evaluate(current_format_version()),
        VersionCompatibility::ExactMatch
    );
    assert_eq!(
        strict.evaluate(FormatVersion::new(1, 0)),
        VersionCompatibility::BackwardCompatibleMinor
    );
    assert!(matches!(
        strict.validate(FormatVersion::new(1, 9)),
        Err(PeakCacheCodecError::UnsupportedVersion { .. })
    ));
    assert!(matches!(
        strict.validate(FormatVersion::new(2, 0)),
        Err(PeakCacheCodecError::UnsupportedVersion { .. })
    ));

    let tolerant = VersionPolicy::forward_tolerant_current();
    assert_eq!(
        tolerant.evaluate(FormatVersion::new(1, 5)),
        VersionCompatibility::ForwardCompatibleMinor
    );

    let min_enforced = VersionPolicy {
        reader_version: FormatVersion::new(1, 2),
        min_supported_minor: 1,
        allow_newer_minor: false,
    };
    assert!(matches!(
        min_enforced.validate(FormatVersion::new(1, 0)),
        Err(PeakCacheCodecError::VersionBelowMinimum { .. })
    ));
}

#[test]
fn header_magic_endian_bom_and_checksum_rejection() {
    let doc = sample_document(Endianness::Little, QuantizationFormat::Int16Symmetric);
    let encoded = match encode_peak_cache(&doc) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    let mut bad_magic = encoded.clone();
    bad_magic[0] ^= 0xFF;
    assert!(matches!(
        decode_peak_cache_header(&bad_magic, VersionPolicy::strict_current()),
        Err(PeakCacheCodecError::InvalidFileMagic { .. })
    ));

    let mut bad_endian = encoded.clone();
    bad_endian[8] = 9;
    assert!(matches!(
        decode_peak_cache_header(&bad_endian, VersionPolicy::strict_current()),
        Err(PeakCacheCodecError::InvalidEndiannessTag { tag: 9 })
    ));

    let mut bad_bom = encoded.clone();
    bad_bom[10] = 0xFE;
    bad_bom[11] = 0xFF;
    assert!(matches!(
        decode_peak_cache_header(&bad_bom, VersionPolicy::strict_current()),
        Err(PeakCacheCodecError::EndiannessBomMismatch { .. })
    ));

    let mut bad_header_crc = encoded.clone();
    bad_header_crc[40] ^= 0x01;
    let err = decode_peak_cache_header(&bad_header_crc, VersionPolicy::strict_current());
    assert!(matches!(
        err,
        Err(PeakCacheCodecError::HeaderChecksumMismatch { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("文件头校验失败"));
    }

    let truncated = &encoded[..32];
    assert!(matches!(
        decode_peak_cache_header(truncated, VersionPolicy::strict_current()),
        Err(PeakCacheCodecError::TruncatedBuffer { .. })
    ));
}

#[test]
fn corrupted_chunk_rejected_in_strict_and_isolated_in_recovery() {
    let doc = sample_document(Endianness::Little, QuantizationFormat::Float32Full);
    let encoded = match encode_peak_cache(&doc) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    let mut flipped = encoded.clone();
    let payload_byte_offset = 96 + 40 + 4;
    flipped[payload_byte_offset] ^= 0x80;

    let strict_res = decode_peak_cache(&flipped, VersionPolicy::strict_current());
    assert!(matches!(
        strict_res,
        Err(PeakCacheCodecError::ChunkChecksumMismatch { chunk_index: 0, .. })
    ));
    if let Err(e) = strict_res {
        assert!(e.to_string().contains("数据损坏"));
    }

    let rec = match decode_peak_cache_with_recovery(&flipped, VersionPolicy::strict_current()) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(rec.version_compatibility, VersionCompatibility::ExactMatch);
    assert_eq!(rec.corrupted_chunks.len(), 1);
    assert!(rec.corrupted_chunks.contains_key(&0));
    assert_eq!(rec.document.chunks.len(), 1);
    assert_eq!(rec.document.chunks[0].lod_samples_per_peak, 512);
    assert!(!rec.footer_verified);
}

#[test]
fn footer_corruption_and_trailing_bytes_rejected() {
    let doc = sample_document(Endianness::Big, QuantizationFormat::Int16Symmetric);
    let encoded = match encode_peak_cache(&doc) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    let mut trailing = encoded.clone();
    trailing.push(0xAA);
    assert!(matches!(
        decode_peak_cache(&trailing, VersionPolicy::strict_current()),
        Err(PeakCacheCodecError::TrailingBytesDetected { extra_bytes: 1 })
    ));

    let mut bad_footer_magic = encoded.clone();
    let f_off = bad_footer_magic.len() - 24;
    bad_footer_magic[f_off] = b'X';
    assert!(matches!(
        decode_peak_cache(&bad_footer_magic, VersionPolicy::strict_current()),
        Err(PeakCacheCodecError::InvalidFooterMagic { .. })
    ));

    let mut bad_footer_crc = encoded.clone();
    let last_idx = bad_footer_crc.len() - 1;
    bad_footer_crc[last_idx] ^= 0x01;
    assert!(matches!(
        decode_peak_cache(&bad_footer_crc, VersionPolicy::strict_current()),
        Err(PeakCacheCodecError::FooterChecksumMismatch { .. })
    ));
}

#[test]
fn source_binding_invalidation_rules() {
    let cached = sample_binding();
    let identical = cached;
    assert_eq!(
        evaluate_source_binding(&cached, &identical, InvalidationPolicy::strict()),
        InvalidationVerdict::Valid
    );

    let mut drifted_ts = cached;
    drifted_ts.modified_unix_ns += 5_000_000_000;
    let strict_verdict =
        evaluate_source_binding(&cached, &drifted_ts, InvalidationPolicy::strict());
    assert!(!strict_verdict.is_usable());
    if let InvalidationVerdict::Stale { reasons } = strict_verdict {
        assert!(reasons.contains(&InvalidationReason::TimestampDriftExceeded));
        assert!(
            InvalidationReason::TimestampDriftExceeded
                .description_zh()
                .contains("时间戳")
        );
    } else {
        assert!(false);
    }

    let tolerant_verdict = evaluate_source_binding(
        &cached,
        &drifted_ts,
        InvalidationPolicy::filesystem_tolerant(),
    );
    assert!(tolerant_verdict.is_usable());
    assert_eq!(
        tolerant_verdict,
        InvalidationVerdict::ValidWithTimestampDrift {
            delta_ns: 5_000_000_000
        }
    );

    let mut modified_content = cached;
    modified_content.file_size_bytes += 512;
    modified_content.head_tail_fnv1a64 ^= 0x55AA;
    modified_content.content_crc32 ^= 0x1234;
    modified_content.sample_rate_hz = 44_100;
    modified_content.channel_count = 1;
    modified_content.total_source_frames = 100_000;
    modified_content.source_key_fnv1a64 ^= 0x99;

    let multi_verdict =
        evaluate_source_binding(&cached, &modified_content, InvalidationPolicy::strict());
    if let InvalidationVerdict::Stale { reasons } = multi_verdict {
        assert!(reasons.contains(&InvalidationReason::FileSizeMismatch));
        assert!(reasons.contains(&InvalidationReason::FingerprintMismatch));
        assert!(reasons.contains(&InvalidationReason::ContentCrcMismatch));
        assert!(reasons.contains(&InvalidationReason::SampleRateMismatch));
        assert!(reasons.contains(&InvalidationReason::ChannelCountMismatch));
        assert!(reasons.contains(&InvalidationReason::TotalFramesMismatch));
        assert!(reasons.contains(&InvalidationReason::SourceKeyMismatch));
        for reason in reasons {
            assert!(!reason.description_zh().is_empty());
        }
    } else {
        assert!(false);
    }
}

#[test]
fn frame_validation_and_downsampling_invariants() {
    assert!(matches!(
        PeakFrame::new(f32::NAN, 0.5, 0.2),
        Err(PeakCacheCodecError::NonFiniteSampleValue)
    ));
    assert!(matches!(
        PeakFrame::new(0.5, -0.5, 0.2),
        Err(PeakCacheCodecError::InvertedPeakBounds { .. })
    ));
    assert!(matches!(
        PeakFrame::new(-0.5, 0.5, -0.1),
        Err(PeakCacheCodecError::NegativeRmsValue { .. })
    ));

    let computed = match PeakFrame::from_samples(&[-0.5, 0.5, -0.5, 0.5]) {
        Ok(f) => f,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert!((computed.min_sample - (-0.5)).abs() < 1e-6);
    assert!((computed.max_sample - 0.5).abs() < 1e-6);
    assert!((computed.rms - 0.5).abs() < 1e-6);

    let merged = computed.merge(PeakFrame::silence());
    assert!((merged.min_sample - (-0.5)).abs() < 1e-6);
    assert!((merged.max_sample - 0.5).abs() < 1e-6);

    assert!(matches!(
        downsample_peak_frames(&[computed], 0),
        Err(PeakCacheCodecError::InvalidDownsampleFactor { factor: 0 })
    ));

    let raw = match encode_peak_frames(
        &[computed],
        QuantizationFormat::Int16Symmetric,
        Endianness::Little,
    ) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let dec = match decode_peak_frames(
        &raw,
        1,
        QuantizationFormat::Int16Symmetric,
        Endianness::Little,
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(dec.len(), 1);
    assert!((dec[0].rms - 0.5).abs() < 0.001);

    let flags = HeaderFlags::empty()
        .with_rms()
        .with_multi_lod()
        .with_extended_fingerprint();
    assert!(HeaderFlags::from_bits_checked(flags.bits()).is_ok());
    assert!(matches!(
        HeaderFlags::from_bits_checked(0x8000_0000),
        Err(PeakCacheCodecError::UnknownHeaderFlags { .. })
    ));
}
