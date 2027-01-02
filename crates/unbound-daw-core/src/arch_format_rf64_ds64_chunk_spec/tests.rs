use super::{
    ChunkSizeSource, ContainerKind, Ds64Chunk, FourCc, PlacementMode, Rf64HeaderSpec,
    Rf64ValidationError, compute_ds64_payload_size, compute_word_aligned_size, decide_placement,
    downgrade_ds64_to_junk_size, encode_ds64_payload, encode_junk_placeholder, is_sentinel_u32,
    needs_rf64_for_size, parse_ds64_payload, resolve_chunk_size_from_table, resolve_rf64_layout,
    validate_data_alignment, validate_placeholder_chunk,
};
use std::collections::BTreeMap;

#[test]
fn roundtrip_ds64_with_extended_table() -> Result<(), String> {
    let mut table = BTreeMap::new();
    table.insert(*b"bext", 602u64);
    table.insert(*b"LIST", (u32::MAX as u64) + 512u64);
    let ds64 = Ds64Chunk {
        riff_size: (u32::MAX as u64) + 4096u64,
        data_size: (u32::MAX as u64) + 1024u64,
        sample_count: 1_073_742_080u64,
        table,
    };
    let encoded = encode_ds64_payload(&ds64).map_err(|e| e.to_string())?;
    assert_eq!(encoded.len(), 28 + 2 * 12);
    let decoded = parse_ds64_payload(&encoded).map_err(|e| e.to_string())?;
    assert_eq!(decoded, ds64);
    Ok(())
}

#[test]
fn reject_ds64_short_payload_and_mismatch() {
    let short = [0u8; 27];
    let err = parse_ds64_payload(&short);
    assert_eq!(
        err,
        Err(Rf64ValidationError::Ds64PayloadTooShort {
            actual: 27,
            min: 28,
        })
    );

    let mut bad = vec![0u8; 28];
    bad[0..8].copy_from_slice(&100u64.to_le_bytes());
    bad[8..16].copy_from_slice(&64u64.to_le_bytes());
    bad[24..28].copy_from_slice(&1u32.to_le_bytes());
    let err2 = parse_ds64_payload(&bad);
    assert_eq!(
        err2,
        Err(Rf64ValidationError::Ds64TableLengthMismatch {
            expected: 40,
            actual: 28,
        })
    );
}

#[test]
fn reject_ds64_duplicate_and_reserved_ids() {
    let mut dup = vec![0u8; 28 + 24];
    dup[0..8].copy_from_slice(&200u64.to_le_bytes());
    dup[8..16].copy_from_slice(&100u64.to_le_bytes());
    dup[24..28].copy_from_slice(&2u32.to_le_bytes());
    dup[28..32].copy_from_slice(b"cue ");
    dup[32..40].copy_from_slice(&40u64.to_le_bytes());
    dup[40..44].copy_from_slice(b"cue ");
    dup[44..52].copy_from_slice(&80u64.to_le_bytes());
    assert_eq!(
        parse_ds64_payload(&dup),
        Err(Rf64ValidationError::Ds64DuplicateChunkId(*b"cue "))
    );

    let mut reserved = vec![0u8; 28 + 12];
    reserved[0..8].copy_from_slice(&200u64.to_le_bytes());
    reserved[8..16].copy_from_slice(&100u64.to_le_bytes());
    reserved[24..28].copy_from_slice(&1u32.to_le_bytes());
    reserved[28..32].copy_from_slice(b"data");
    reserved[32..40].copy_from_slice(&100u64.to_le_bytes());
    assert_eq!(
        parse_ds64_payload(&reserved),
        Err(Rf64ValidationError::Ds64ReservedChunkId(*b"data"))
    );
}

#[test]
fn reject_ds64_riff_smaller_than_data() {
    let ds64 = Ds64Chunk {
        riff_size: 100,
        data_size: 104,
        sample_count: 26,
        table: BTreeMap::new(),
    };
    let err = encode_ds64_payload(&ds64);
    assert_eq!(
        err,
        Err(Rf64ValidationError::Ds64SizeTooSmallForData {
            riff_size: 100,
            data_size: 104,
        })
    );
}

#[test]
fn placement_and_junk_downgrade_rules() -> Result<(), String> {
    assert_eq!(
        decide_placement(1000, 900, 225, 0),
        PlacementMode::DowngradeToRiffJunk
    );
    assert_eq!(
        decide_placement((u32::MAX as u64) + 1, 900, 225, 0),
        PlacementMode::KeepRf64Ds64
    );
    assert_eq!(
        decide_placement(1000, 900, 225, 1),
        PlacementMode::KeepRf64Ds64
    );

    let mut ds64 = Ds64Chunk {
        riff_size: 4096,
        data_size: 2048,
        sample_count: 512,
        table: BTreeMap::new(),
    };
    assert_eq!(
        downgrade_ds64_to_junk_size(&ds64).map_err(|e| e.to_string())?,
        36
    );
    ds64.table.insert(*b"cue ", 64);
    assert_eq!(
        downgrade_ds64_to_junk_size(&ds64).map_err(|e| e.to_string())?,
        48
    );

    let junk = encode_junk_placeholder(28).map_err(|e| e.to_string())?;
    assert_eq!(junk.len(), 36);
    assert_eq!(&junk[0..4], b"JUNK");
    assert_eq!(u32::from_le_bytes([junk[4], junk[5], junk[6], junk[7]]), 28);
    assert!(validate_placeholder_chunk(*b"JUNK", 28, 28).is_ok());
    assert_eq!(
        validate_placeholder_chunk(*b"PAD ", 28, 28),
        Err(Rf64ValidationError::InvalidPlaceholderChunk(*b"PAD "))
    );
    assert_eq!(
        validate_placeholder_chunk(*b"JUNK", 16, 28),
        Err(Rf64ValidationError::PlaceholderTooSmall {
            actual: 16,
            min: 28,
        })
    );
    Ok(())
}

#[test]
fn sentinel_and_alignment_helpers() -> Result<(), String> {
    assert!(is_sentinel_u32(u32::MAX));
    assert!(!is_sentinel_u32(44));
    assert!(needs_rf64_for_size((u32::MAX as u64) + 1));
    assert!(!needs_rf64_for_size(u32::MAX as u64));
    assert_eq!(compute_word_aligned_size(9).map_err(|e| e.to_string())?, 10);
    assert_eq!(
        compute_word_aligned_size(10).map_err(|e| e.to_string())?,
        10
    );
    assert_eq!(compute_ds64_payload_size(3).map_err(|e| e.to_string())?, 64);

    let (frames, padded, pad_needed, end) =
        validate_data_alignment(4096, 15, 5, 3, 512, true).map_err(|e| e.to_string())?;
    assert_eq!(frames, 5);
    assert_eq!(padded, 16);
    assert!(pad_needed);
    assert_eq!(end, 4112);

    assert_eq!(
        validate_data_alignment(4096, 14, 3, 4, 512, true),
        Err(Rf64ValidationError::DataSizeNotBlockAligned {
            data_size: 14,
            block_align: 4,
        })
    );
    assert_eq!(
        validate_data_alignment(4097, 16, 4, 4, 512, true),
        Err(Rf64ValidationError::DataOffsetNotAligned {
            offset: 4097,
            alignment: 512,
        })
    );
    assert_eq!(
        validate_data_alignment(4096, 16, 4, 4, 300, true),
        Err(Rf64ValidationError::InvalidRequiredAlignment(300))
    );
    assert_eq!(
        validate_data_alignment(4096, 16, 9, 4, 512, true),
        Err(Rf64ValidationError::SampleCountMismatch {
            expected: 4,
            actual: 9,
        })
    );
    Ok(())
}

#[test]
fn resolve_rf64_over_4gb_layout() -> Result<(), String> {
    let aligned_data_size = (u32::MAX as u64) + 129;
    let riff_size = aligned_data_size + 4096;
    let block_align = 4u16;
    let sample_count = aligned_data_size / (block_align as u64);
    let mut table = BTreeMap::new();
    table.insert(*b"LIST", 2048u64);
    let ds64 = Ds64Chunk {
        riff_size,
        data_size: aligned_data_size,
        sample_count,
        table,
    };
    let spec = Rf64HeaderSpec {
        container: ContainerKind::Rf64,
        form_type: *b"WAVE",
        header_riff_size: u32::MAX,
        header_data_size: u32::MAX,
        header_fact_samples: Some(u32::MAX),
        first_chunk_id: *b"ds64",
        first_chunk_size: 40,
        ds64: Some(ds64.clone()),
        data_offset: 4096,
        block_align,
        required_data_alignment: 4096,
    };
    let resolved = resolve_rf64_layout(&spec, true).map_err(|e| e.to_string())?;
    assert_eq!(resolved.placement, PlacementMode::KeepRf64Ds64);
    assert_eq!(resolved.riff_size_source, ChunkSizeSource::Ds64(riff_size));
    assert_eq!(
        resolved.data_size_source,
        ChunkSizeSource::Ds64(aligned_data_size)
    );
    assert_eq!(resolved.frame_count, sample_count);
    assert_eq!(
        resolve_chunk_size_from_table(&ds64, *b"LIST", u32::MAX).map_err(|e| e.to_string())?,
        ChunkSizeSource::Ds64(2048)
    );
    assert_eq!(
        resolve_chunk_size_from_table(&ds64, *b"LIST", 1024).map_err(|e| e.to_string())?,
        ChunkSizeSource::Header32(1024)
    );
    assert_eq!(
        resolve_chunk_size_from_table(&ds64, *b"cue ", u32::MAX),
        Err(Rf64ValidationError::MissingExtendedChunkSize(*b"cue "))
    );
    Ok(())
}

#[test]
fn resolve_riff_downgrade_and_error_cases() -> Result<(), String> {
    let spec = Rf64HeaderSpec {
        container: ContainerKind::Riff,
        form_type: *b"WAVE",
        header_riff_size: 1024,
        header_data_size: 512,
        header_fact_samples: Some(128),
        first_chunk_id: *b"JUNK",
        first_chunk_size: 28,
        ds64: Some(Ds64Chunk {
            riff_size: 1024,
            data_size: 512,
            sample_count: 128,
            table: BTreeMap::new(),
        }),
        data_offset: 64,
        block_align: 4,
        required_data_alignment: 8,
    };
    let resolved = resolve_rf64_layout(&spec, true).map_err(|e| e.to_string())?;
    assert_eq!(resolved.placement, PlacementMode::DowngradeToRiffJunk);
    assert_eq!(resolved.riff_size_source, ChunkSizeSource::Header32(1024));
    assert_eq!(resolved.data_size_source, ChunkSizeSource::Header32(512));
    assert_eq!(resolved.frame_count, 128);
    assert!(!resolved.data_pad_byte_required);

    let mut bad_riff = spec.clone();
    bad_riff.header_riff_size = u32::MAX;
    assert_eq!(
        resolve_rf64_layout(&bad_riff, true),
        Err(Rf64ValidationError::RiffRequiresNonSentinelSizes { field: "riff_size" })
    );

    let mut bad_form = spec.clone();
    bad_form.form_type = *b"AVI ";
    assert_eq!(
        resolve_rf64_layout(&bad_form, true),
        Err(Rf64ValidationError::InvalidFormType(*b"AVI "))
    );

    let mut bad_first = spec;
    bad_first.container = ContainerKind::Rf64;
    bad_first.first_chunk_id = *b"JUNK";
    assert_eq!(
        resolve_rf64_layout(&bad_first, true),
        Err(Rf64ValidationError::Ds64UnexpectedFirstChunk(*b"JUNK"))
    );

    let cc = FourCc::from_bytes(*b"ds64");
    assert!(cc.is_valid_ascii());
    assert_eq!(cc.to_string(), "ds64");
    Ok(())
}

#[test]
fn error_messages_are_chinese() {
    let err = Rf64ValidationError::Ds64Missing;
    let msg = err.to_string();
    assert!(!msg.is_empty());
    assert!(msg.contains("扩展长度表"));
    let err2 = Rf64ValidationError::DataOffsetNotAligned {
        offset: 5,
        alignment: 8,
    };
    assert!(err2.to_string().contains("对齐"));
}
