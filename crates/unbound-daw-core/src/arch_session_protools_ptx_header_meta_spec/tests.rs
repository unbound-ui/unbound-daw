use super::*;
use std::collections::BTreeMap;

fn build_raw_header(
    endianness: PtxEndianness,
    major: u8,
    minor: u8,
    revision: u8,
    xor_key_seed: u8,
    header_bytes: u16,
    sample_rate_hz: u32,
) -> Vec<u8> {
    let mut raw = Vec::with_capacity(28);
    raw.extend_from_slice(b"\x030010111100101011");
    raw.push(match endianness {
        PtxEndianness::LittleEndian => 0x00,
        PtxEndianness::BigEndian => 0x01,
    });
    raw.push(major);
    raw.push(minor);
    raw.push(revision);
    raw.push(xor_key_seed);
    match endianness {
        PtxEndianness::LittleEndian => {
            raw.extend_from_slice(&header_bytes.to_le_bytes());
            raw.extend_from_slice(&sample_rate_hz.to_le_bytes());
        }
        PtxEndianness::BigEndian => {
            raw.extend_from_slice(&header_bytes.to_be_bytes());
            raw.extend_from_slice(&sample_rate_hz.to_be_bytes());
        }
    }
    raw
}

fn sample_valid_document() -> PtxHeaderMetaDocument {
    let mut assets = BTreeMap::new();
    let _ = assets.insert(String::from("lead_vocal.wav"), 48_000);
    let _ = assets.insert(String::from("drum_bus.wav"), 48_000);
    PtxHeaderMetaDocument {
        header: PtxHeaderSignature {
            major: 12,
            minor: 8,
            revision: 3,
            endianness: PtxEndianness::LittleEndian,
            xor_key_seed: 0x5A,
            declared_header_bytes: 32,
            declared_sample_rate_hz: 48_000,
        },
        block_table: PtxBlockOffsetTable {
            file_total_bytes: 4096,
            header_end_offset: 32,
            entries: vec![
                PtxBlockOffsetEntry {
                    block_id: 1,
                    kind: PtxBlockKind::SessionHeader,
                    offset: 32,
                    byte_len: 512,
                    depth: 0,
                    checksum: 0x1122_3344,
                },
                PtxBlockOffsetEntry {
                    block_id: 2,
                    kind: PtxBlockKind::SampleRateConfig,
                    offset: 64,
                    byte_len: 128,
                    depth: 1,
                    checksum: 0x2233_4455,
                },
                PtxBlockOffsetEntry {
                    block_id: 3,
                    kind: PtxBlockKind::TempoTimebase,
                    offset: 192,
                    byte_len: 128,
                    depth: 1,
                    checksum: 0x3344_5566,
                },
                PtxBlockOffsetEntry {
                    block_id: 4,
                    kind: PtxBlockKind::TrackLayout,
                    offset: 544,
                    byte_len: 1024,
                    depth: 0,
                    checksum: 0x4455_6677,
                },
            ],
        },
        sample_rate_spec: PtxSessionSampleRateSpec {
            header_rate_hz: 48_000,
            block_rate_hz: 48_000,
            bit_depth: PtxBitDepth::Bit24,
            pull_factor: PtxPullFactor::None,
            timecode_rate: PtxTimecodeRate::Fps24,
            session_length_samples: 48_000 * 180,
        },
        referenced_asset_rates_hz: assets,
        policy: PtxValidationPolicy::default(),
    }
}

#[test]
fn parse_little_and_big_endian_headers_succeed() {
    let le_raw = build_raw_header(PtxEndianness::LittleEndian, 10, 3, 9, 0x3C, 32, 48_000);
    let le_parsed = parse_ptx_header_bytes(&le_raw);
    assert_eq!(
        le_parsed,
        Ok(PtxHeaderSignature {
            major: 10,
            minor: 3,
            revision: 9,
            endianness: PtxEndianness::LittleEndian,
            xor_key_seed: 0x3C,
            declared_header_bytes: 32,
            declared_sample_rate_hz: 48_000,
        })
    );

    let be_raw = build_raw_header(PtxEndianness::BigEndian, 18, 4, 0, 0xA5, 64, 96_000);
    let be_parsed = parse_ptx_header_bytes(&be_raw);
    assert_eq!(
        be_parsed,
        Ok(PtxHeaderSignature {
            major: 18,
            minor: 4,
            revision: 0,
            endianness: PtxEndianness::BigEndian,
            xor_key_seed: 0xA5,
            declared_header_bytes: 64,
            declared_sample_rate_hz: 96_000,
        })
    );
}

#[test]
fn parse_header_rejects_short_bad_magic_and_bad_flags() {
    let short_err = parse_ptx_header_bytes(&[0x03; 10]);
    assert_eq!(
        short_err,
        Err(PtxHeaderMetaError::HeaderTooShort {
            min_bytes: 28,
            actual_bytes: 10,
        })
    );

    let mut bad_magic = build_raw_header(PtxEndianness::LittleEndian, 12, 0, 0, 1, 28, 48_000);
    bad_magic[0] = 0xFF;
    assert_eq!(
        parse_ptx_header_bytes(&bad_magic),
        Err(PtxHeaderMetaError::InvalidMagicBytes)
    );

    let mut bad_endian = build_raw_header(PtxEndianness::LittleEndian, 12, 0, 0, 1, 28, 48_000);
    bad_endian[17] = 0x09;
    assert_eq!(
        parse_ptx_header_bytes(&bad_endian),
        Err(PtxHeaderMetaError::InvalidEndiannessFlag(0x09))
    );

    let bad_ver = build_raw_header(PtxEndianness::LittleEndian, 9, 0, 0, 1, 28, 48_000);
    assert_eq!(
        parse_ptx_header_bytes(&bad_ver),
        Err(PtxHeaderMetaError::UnsupportedMajorVersion(9))
    );
}

#[test]
fn validate_full_document_succeeds_with_nested_blocks() {
    let doc = sample_valid_document();
    let report = validate_ptx_header_meta_spec(&doc);
    let Ok(report) = report else {
        assert!(report.is_ok());
        return;
    };
    assert_eq!(report.version_era, PtxVersionEra::ProTools11To12);
    assert_eq!(report.endianness, PtxEndianness::LittleEndian);
    assert_eq!(
        report.sample_rate_audit.canonical_rate,
        PtxSampleRate::Hz48000
    );
    assert_eq!(report.sample_rate_audit.effective_rate_millihz, 48_000_000);
    assert_eq!(report.block_summary.block_count, 4);
    assert_eq!(report.block_summary.total_top_level_payload_bytes, 1536);
    assert_eq!(report.block_summary.max_observed_depth, 1);
    assert!(report.src_required_assets.is_empty());
    assert!(report.warnings.is_empty());
    assert!(doc.block_table.find_by_id(2).is_some());
    assert_eq!(
        doc.block_table
            .entries_by_kind(PtxBlockKind::TrackLayout)
            .len(),
        1
    );
}

#[test]
fn block_table_rejects_overlap_out_of_bounds_and_missing_core_blocks() {
    let mut doc = sample_valid_document();
    doc.block_table.entries[2].offset = 120;
    assert_eq!(
        validate_ptx_header_meta_spec(&doc),
        Err(PtxHeaderMetaError::OverlappingSiblingBlocks {
            block_id: 3,
            previous_block_id: 2,
        })
    );

    let mut doc_oob = sample_valid_document();
    doc_oob.block_table.entries[3].byte_len = 8000;
    assert_eq!(
        validate_ptx_header_meta_spec(&doc_oob),
        Err(PtxHeaderMetaError::BlockOutOfBounds {
            block_id: 4,
            end_offset: 8544,
            file_total_bytes: 4096,
        })
    );

    let mut doc_child_exceeds = sample_valid_document();
    doc_child_exceeds.block_table.entries[2].byte_len = 500;
    assert_eq!(
        validate_ptx_header_meta_spec(&doc_child_exceeds),
        Err(PtxHeaderMetaError::ChildBlockExceedsParent {
            block_id: 3,
            child_start: 192,
            child_end: 692,
            parent_block_id: 1,
            parent_start: 32,
            parent_end: 544,
        })
    );

    let mut doc_missing = sample_valid_document();
    doc_missing.block_table.entries.remove(1);
    assert_eq!(
        validate_ptx_header_meta_spec(&doc_missing),
        Err(PtxHeaderMetaError::MissingSampleRateConfigBlock)
    );
}

#[test]
fn sample_rate_pull_factor_era_limit_and_asset_src_policy() {
    assert_eq!(
        PtxPullFactor::Down01.effective_rate_millihz(PtxSampleRate::Hz48000),
        47_952_048
    );
    assert_eq!(
        PtxPullFactor::Up01.effective_rate_millihz(PtxSampleRate::Hz48000),
        48_048_000
    );
    assert!(PtxSampleRate::Hz192000.is_high_rate());
    assert!(!PtxSampleRate::Hz44100.is_high_rate());
    assert_eq!(PtxBitDepth::Bit32Float.bits(), 32);

    let mut doc_pt10 = sample_valid_document();
    doc_pt10.header.major = 10;
    doc_pt10.sample_rate_spec.session_length_samples = (u32::MAX as u64) + 1;
    assert_eq!(
        validate_ptx_header_meta_spec(&doc_pt10),
        Err(PtxHeaderMetaError::SessionLengthExceedsEraLimit {
            actual_samples: (u32::MAX as u64) + 1,
            max_samples: u32::MAX as u64,
        })
    );

    let mut doc_src = sample_valid_document();
    let _ = doc_src
        .referenced_asset_rates_hz
        .insert(String::from("fx_riser.wav"), 96_000);
    doc_src.sample_rate_spec.pull_factor = PtxPullFactor::Down01;
    let Ok(report) = validate_ptx_header_meta_spec(&doc_src) else {
        assert!(validate_ptx_header_meta_spec(&doc_src).is_ok());
        return;
    };
    assert!(report.src_required_assets.contains("fx_riser.wav"));
    assert_eq!(report.warnings.len(), 2);

    doc_src.policy.forbid_asset_sample_rate_conversion = true;
    assert_eq!(
        validate_ptx_header_meta_spec(&doc_src),
        Err(PtxHeaderMetaError::AssetSampleRateConversionForbidden {
            asset_name: String::from("fx_riser.wav"),
            asset_rate_hz: 96_000,
            session_rate_hz: 48_000,
        })
    );
}

#[test]
fn block_kind_tags_and_chinese_error_display_are_consistent() {
    let known_tags = [
        0x1001, 0x1002, 0x1004, 0x100B, 0x1015, 0x1028, 0x2030, 0x2067, 0x2628, 0x9999,
    ];
    for tag in known_tags {
        let kind = PtxBlockKind::from_raw_tag(tag);
        assert_eq!(kind.raw_tag(), tag);
    }

    let err = PtxHeaderMetaError::UnsupportedSampleRate(32_000);
    let rendered = format!("{}", err);
    assert!(rendered.contains("不支持的会话采样率"));
    assert!(rendered.contains("32000"));
}
