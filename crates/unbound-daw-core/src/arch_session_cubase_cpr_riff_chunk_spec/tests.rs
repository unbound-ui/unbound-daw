use super::*;

fn build_chunk(tag: [u8; 4], payload: &[u8], pad_even: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + payload.len() + 1);
    out.extend_from_slice(&tag);
    let size = match u32::try_from(payload.len()) {
        Ok(value) => value,
        Err(_) => 0,
    };
    out.extend_from_slice(&encode_be_u32(size));
    out.extend_from_slice(payload);
    if pad_even && payload.len() % 2 == 1 {
        out.push(0);
    }
    out
}

fn build_container(tag: [u8; 4], form_type: [u8; 4], children: &[Vec<u8>]) -> Vec<u8> {
    let mut payload = Vec::new();
    payload.extend_from_slice(&form_type);
    for child in children {
        payload.extend_from_slice(child);
    }
    build_chunk(tag, &payload, true)
}

fn make_track(
    track_index: u32,
    name: &str,
    parent_track_index: Option<u32>,
    channel_count: u16,
) -> CprTrackNodeSpec {
    let chunk_tag = match ChunkTag::from_bytes(*b"TRCK") {
        Ok(tag) => tag,
        Err(_) => ChunkTag([b'T', b'R', b'C', b'K']),
    };
    CprTrackNodeSpec {
        track_index,
        name: name.to_string(),
        chunk_tag,
        parent_track_index,
        channel_count,
    }
}

#[test]
fn be_u32_round_trip_and_truncation() {
    let sample = 0x12_34_56_78_u32;
    let encoded = encode_be_u32(sample);
    assert_eq!(encoded, [0x12, 0x34, 0x56, 0x78]);
    assert_eq!(decode_be_u32(&encoded), Ok(sample));
    assert!(matches!(
        decode_be_u32(&[0x01, 0x02]),
        Err(CprChunkSpecError::TruncatedBeU32 { available: 2 })
    ));
}

#[test]
fn valid_nested_riff_chunk_and_track_summary() -> Result<(), CprChunkSpecError> {
    let leaf_a = build_chunk(*b"HDR ", &[0x00, 0x01, 0x02], true);
    let leaf_b = build_chunk(*b"DATA", &[0xAA, 0xBB, 0xCC, 0xDD], true);
    let list = build_container(*b"LIST", *b"TRKS", &[leaf_b]);
    let root = build_container(*b"RIFX", *b"CPR ", &[leaf_a, list]);

    let tag = validate_chunk_tag(*b"TRCK")?;
    let tracks = vec![
        CprTrackNodeSpec {
            track_index: 0,
            name: "主总线".to_string(),
            chunk_tag: tag,
            parent_track_index: None,
            channel_count: 2,
        },
        CprTrackNodeSpec {
            track_index: 1,
            name: "人声轨".to_string(),
            chunk_tag: tag,
            parent_track_index: Some(0),
            channel_count: 1,
        },
    ];
    let mut limits = CprSpecLimits::default();
    limits.require_contiguous_track_indices = true;

    let value = validate_cpr_document(&root, &tracks, &limits)?;
    assert_eq!(value.root_tag, "RIFX");
    assert_eq!(value.total_chunks, 4);
    assert_eq!(value.max_observed_depth, 3);
    assert_eq!(value.track_count, 2);
    assert_eq!(value.root_track_count, 1);
    let text = format_summary_zh(&value);
    assert!(text.contains("根块=RIFX"));
    assert!(text.contains("音轨数=2"));
    Ok(())
}

#[test]
fn rejects_empty_and_invalid_tag() {
    let limits = CprSpecLimits::default();
    assert_eq!(
        parse_and_validate_cpr_chunks(&[], &limits),
        Err(CprChunkSpecError::EmptyData)
    );
    let err = validate_chunk_tag([0x00, b'A', b'B', b'C']);
    assert!(matches!(
        err,
        Err(CprChunkSpecError::InvalidChunkTag { .. })
    ));
    if let Err(detail) = err {
        assert!(detail.to_string().contains("非法的四字节块标识"));
    }
}

#[test]
fn rejects_oversized_chunk_and_missing_padding() {
    let limits = CprSpecLimits::default();
    let mut bad_size = Vec::new();
    bad_size.extend_from_slice(b"DATA");
    bad_size.extend_from_slice(&encode_be_u32(100));
    bad_size.extend_from_slice(&[1, 2, 3, 4]);
    let res = parse_and_validate_cpr_chunks(&bad_size, &limits);
    assert!(matches!(
        res,
        Err(CprChunkSpecError::PayloadOutOfBounds { .. })
    ));

    let unpadded_child = build_chunk(*b"ODD ", &[0x11, 0x22, 0x33], false);
    let unpadded_root = build_container(*b"RIFF", *b"CPR ", &[unpadded_child]);
    let pad_res = parse_and_validate_cpr_chunks(&unpadded_root, &limits);
    assert!(matches!(
        pad_res,
        Err(CprChunkSpecError::MissingPaddingByte { .. })
    ));
}

#[test]
fn rejects_excessive_nesting_depth() {
    let leaf = build_chunk(*b"LEAF", &[0x01, 0x02], true);
    let lvl2 = build_container(*b"LIST", *b"SUB1", &[leaf]);
    let root = build_container(*b"RIFF", *b"CPR ", &[lvl2]);

    let mut limits = CprSpecLimits::default();
    limits.max_depth = 2;
    let res = parse_and_validate_cpr_chunks(&root, &limits);
    assert!(matches!(
        res,
        Err(CprChunkSpecError::MaxDepthExceeded {
            max_depth: 2,
            observed: 3
        })
    ));
}

#[test]
fn rejects_duplicate_and_non_contiguous_track_indices() {
    let limits = CprSpecLimits::default();
    let dup = vec![
        make_track(0, "鼓组", None, 2),
        make_track(0, "贝斯", None, 1),
    ];
    assert_eq!(
        validate_track_nodes(&dup, &limits),
        Err(CprChunkSpecError::DuplicateTrackIndex { track_index: 0 })
    );

    let mut strict = CprSpecLimits::default();
    strict.require_contiguous_track_indices = true;
    let gap = vec![
        make_track(0, "鼓组", None, 2),
        make_track(2, "吉他", None, 2),
    ];
    assert_eq!(
        validate_track_nodes(&gap, &strict),
        Err(CprChunkSpecError::NonContiguousTrackIndex {
            expected: 1,
            found: 2
        })
    );
}

#[test]
fn rejects_missing_self_and_cyclic_parent_tracks() {
    let limits = CprSpecLimits::default();
    let missing = vec![make_track(1, "弦乐", Some(99), 2)];
    assert_eq!(
        validate_track_nodes(&missing, &limits),
        Err(CprChunkSpecError::MissingParentTrack {
            track_index: 1,
            parent_index: 99
        })
    );

    let self_parent = vec![make_track(3, "键盘", Some(3), 2)];
    assert_eq!(
        validate_track_nodes(&self_parent, &limits),
        Err(CprChunkSpecError::SelfParentTrack { track_index: 3 })
    );

    let cycle = vec![
        make_track(1, "总线甲", Some(2), 2),
        make_track(2, "总线乙", Some(1), 2),
    ];
    assert!(matches!(
        validate_track_nodes(&cycle, &limits),
        Err(CprChunkSpecError::TrackParentCycle { .. })
    ));
}

#[test]
fn chinese_error_messages_are_present() {
    let sample_errors = [
        CprChunkSpecError::EmptyData,
        CprChunkSpecError::DuplicateTrackIndex { track_index: 5 },
        CprChunkSpecError::TrackParentCycle { track_index: 2 },
        CprChunkSpecError::InvalidChannelCount { track_index: 4 },
    ];
    for err in sample_errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
