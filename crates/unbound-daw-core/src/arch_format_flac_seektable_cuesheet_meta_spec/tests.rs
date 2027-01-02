use super::*;

fn build_seek_point(sample: u64, offset: u64, frames: u16) -> Vec<u8> {
    let mut out = Vec::with_capacity(18);
    out.extend_from_slice(&sample.to_be_bytes());
    out.extend_from_slice(&offset.to_be_bytes());
    out.extend_from_slice(&frames.to_be_bytes());
    out
}

fn build_cue_payload(
    mcn: &str,
    lead_in: u64,
    is_cd: bool,
    tracks: &[(u64, u8, &str, u8, &[(u64, u8)])],
) -> Vec<u8> {
    let mut buf = Vec::new();
    let mut mcn_bytes = [0u8; 128];
    for (i, b) in mcn.bytes().enumerate() {
        mcn_bytes[i] = b;
    }
    buf.extend_from_slice(&mcn_bytes);
    buf.extend_from_slice(&lead_in.to_be_bytes());
    buf.push(if is_cd { 0x80 } else { 0x00 });
    buf.extend_from_slice(&[0u8; 258]);
    buf.push(tracks.len() as u8);
    for &(offset, number, isrc, flags, indices) in tracks {
        buf.extend_from_slice(&offset.to_be_bytes());
        buf.push(number);
        let mut isrc_bytes = [0u8; 12];
        for (i, b) in isrc.bytes().enumerate() {
            isrc_bytes[i] = b;
        }
        buf.extend_from_slice(&isrc_bytes);
        buf.push(flags);
        buf.extend_from_slice(&[0u8; 13]);
        buf.push(indices.len() as u8);
        for &(idx_offset, idx_num) in indices {
            buf.extend_from_slice(&idx_offset.to_be_bytes());
            buf.push(idx_num);
            buf.extend_from_slice(&[0u8; 3]);
        }
    }
    buf
}

fn cd_ctx(total_samples: u64) -> FlacStreamContext {
    FlacStreamContext {
        sample_rate: 44_100,
        total_samples,
        min_block_size: 4096,
        max_block_size: 4096,
        audio_data_len: Some(1_000_000),
    }
}

#[test]
fn parse_header_seektable_and_cuesheet() {
    let h1 = parse_metadata_block_header(&[0x03, 0x00, 0x00, 0x24]);
    assert_eq!(
        h1,
        Ok(MetadataBlockHeader {
            is_last: false,
            block_type: 3,
            length: 36,
        })
    );
    assert_eq!(h1.map(|h| h.kind()), Ok(MetadataBlockKind::SeekTable));

    let h2 = parse_metadata_block_header(&[0x85, 0x00, 0x01, 0xB0]);
    assert_eq!(
        h2,
        Ok(MetadataBlockHeader {
            is_last: true,
            block_type: 5,
            length: 432,
        })
    );
    assert_eq!(h2.map(|h| h.kind()), Ok(MetadataBlockKind::CueSheet));

    assert!(matches!(
        parse_metadata_block_header(&[0x03, 0x00]),
        Err(FlacMetaSpecError::HeaderTruncated { actual: 2 })
    ));
}

#[test]
fn seektable_valid_with_trailing_placeholder() {
    let mut payload = Vec::new();
    payload.extend_from_slice(&build_seek_point(0, 0, 4096));
    payload.extend_from_slice(&build_seek_point(4096, 12_000, 4096));
    payload.extend_from_slice(&build_seek_point(8192, 24_500, 4096));
    payload.extend_from_slice(&build_seek_point(u64::MAX, 0, 0));

    let table = match parse_seektable(&payload) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(table.placeholder_count, 1);

    let summary = validate_seektable(&table, &cd_ctx(16_384));
    assert_eq!(
        summary,
        Ok(SeekTableAuditSummary {
            total_points: 4,
            valid_points: 3,
            placeholder_count: 1,
            first_sample: Some(0),
            last_sample: Some(8192),
            max_frame_samples: 4096,
            coverage_ratio_bps: 5000,
        })
    );

    assert_eq!(
        locate_seek_point(&table, 5000).map(|p| p.sample_number),
        Some(4096)
    );
    assert_eq!(
        locate_seek_point(&table, 9999).map(|p| p.sample_number),
        Some(8192)
    );
}

#[test]
fn seektable_rejects_invalid_sequences() {
    assert!(matches!(
        parse_seektable(&[0u8; 17]),
        Err(FlacMetaSpecError::SeekTableLengthInvalid { actual: 17 })
    ));

    let mut after_ph = Vec::new();
    after_ph.extend_from_slice(&build_seek_point(u64::MAX, 0, 0));
    after_ph.extend_from_slice(&build_seek_point(0, 0, 4096));
    if let Ok(t) = parse_seektable(&after_ph) {
        assert!(matches!(
            validate_seektable(&t, &cd_ctx(16_384)),
            Err(FlacMetaSpecError::SeekPointAfterPlaceholder { index: 1 })
        ));
    }

    let mut non_inc = Vec::new();
    non_inc.extend_from_slice(&build_seek_point(4096, 100, 4096));
    non_inc.extend_from_slice(&build_seek_point(4096, 200, 4096));
    if let Ok(t) = parse_seektable(&non_inc) {
        assert!(matches!(
            validate_seektable(&t, &cd_ctx(16_384)),
            Err(FlacMetaSpecError::SeekSampleNotIncreasing {
                index: 1,
                prev: 4096,
                curr: 4096
            })
        ));
    }

    let mut zero_frames = build_seek_point(0, 0, 0);
    zero_frames.extend_from_slice(&build_seek_point(4096, 100, 4096));
    if let Ok(t) = parse_seektable(&zero_frames) {
        assert!(matches!(
            validate_seektable(&t, &cd_ctx(16_384)),
            Err(FlacMetaSpecError::SeekFrameSamplesZero { index: 0 })
        ));
    }

    let bad_offset = build_seek_point(0, 2_000_000, 4096);
    if let Ok(t) = parse_seektable(&bad_offset) {
        assert!(matches!(
            validate_seektable(&t, &cd_ctx(16_384)),
            Err(FlacMetaSpecError::SeekOffsetOutOfRange {
                index: 0,
                stream_offset: 2_000_000,
                audio_data_len: 1_000_000
            })
        ));
    }
}

#[test]
fn cuesheet_cd_valid_and_combined_audit() {
    let total = 588 * 200;
    let cue_payload = build_cue_payload(
        "1234567890123",
        88_200,
        true,
        &[
            (0, 1, "USRC17607839", 0x00, &[(0, 1)]),
            (588 * 100, 2, "USRC17607840", 0x40, &[(0, 0), (588 * 2, 1)]),
            (total, 170, "", 0x00, &[]),
        ],
    );

    let mut seek_payload = Vec::new();
    seek_payload.extend_from_slice(&build_seek_point(0, 0, 4096));
    seek_payload.extend_from_slice(&build_seek_point(588 * 100, 45_000, 4096));

    let report = audit_seektable_and_cuesheet(&seek_payload, &cue_payload, &cd_ctx(total));
    let report = match report {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    assert!(report.cue_sheet.is_compact_disc);
    assert_eq!(report.cue_sheet.track_count, 3);
    assert_eq!(report.cue_sheet.audio_track_count, 2);
    assert_eq!(report.cue_sheet.index_point_count, 3);
    assert_eq!(report.cue_sheet.lead_out_offset, Some(total));
    assert!(report.aligned_tracks.contains(&1));
    assert!(report.aligned_tracks.contains(&2));
    assert_eq!(report.nearest_seek_by_track.get(&2), Some(&Some(588 * 100)));
}

#[test]
fn cuesheet_rejects_alignment_leadout_and_reserved_errors() {
    let total = 588 * 200;
    let unaligned = build_cue_payload(
        "",
        88_200,
        true,
        &[(10, 1, "", 0x00, &[(0, 1)]), (total, 170, "", 0x00, &[])],
    );
    if let Ok(sheet) = parse_cuesheet(&unaligned) {
        assert!(matches!(
            validate_cuesheet(&sheet, &cd_ctx(total)),
            Err(FlacMetaSpecError::CueCdOffsetNotAligned {
                track_number: 1,
                offset: 10
            })
        ));
    }

    let bad_lead_out = build_cue_payload(
        "",
        88_200,
        true,
        &[(0, 1, "", 0x00, &[(0, 1)]), (total, 255, "", 0x00, &[])],
    );
    if let Ok(sheet) = parse_cuesheet(&bad_lead_out) {
        assert!(matches!(
            validate_cuesheet(&sheet, &cd_ctx(total)),
            Err(FlacMetaSpecError::CueLeadOutMissingOrNotLast { expected: 170 })
        ));
    }

    let mut bad_reserved = build_cue_payload(
        "",
        88_200,
        true,
        &[(0, 1, "", 0x00, &[(0, 1)]), (total, 170, "", 0x00, &[])],
    );
    bad_reserved[150] = 0x01;
    assert!(matches!(
        parse_cuesheet(&bad_reserved),
        Err(FlacMetaSpecError::CueReservedHeaderNonZero { offset: 150 })
    ));

    let err_msg = FlacMetaSpecError::CueCdLeadInTooShort { actual: 44_100 }.to_string();
    assert!(err_msg.contains("前导区"));
}

#[test]
fn cuesheet_non_cd_mode_works() {
    let ctx = FlacStreamContext {
        sample_rate: 96_000,
        total_samples: 100_000,
        min_block_size: 4096,
        max_block_size: 4096,
        audio_data_len: None,
    };
    let payload = build_cue_payload(
        "STUDIO-MASTER",
        0,
        false,
        &[
            (0, 1, "JPAB12345678", 0x00, &[(0, 1), (25_000, 2)]),
            (100_000, 255, "", 0x00, &[]),
        ],
    );
    let sheet = match parse_cuesheet(&payload) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let summary = validate_cuesheet(&sheet, &ctx);
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert!(!s.is_compact_disc);
        assert_eq!(s.lead_out_offset, Some(100_000));
        assert_eq!(s.indices_per_track.get(&1), Some(&2));
    }
}
