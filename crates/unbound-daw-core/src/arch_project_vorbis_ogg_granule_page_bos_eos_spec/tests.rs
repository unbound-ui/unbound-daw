use super::{
    GranulePosition, OggPageHeaderFlags, OggVorbisSpecError, SampleTruncationRequest,
    audit_ogg_stream, binary_search_granule_page, build_granule_anchors, build_ogg_page_bytes,
    compute_ogg_crc32, compute_sample_truncation_plan, parse_ogg_page_header,
    parse_ogg_page_verified, parse_vorbis_id_header,
};

fn build_vorbis_id_packet(channels: u8, sample_rate: u32, bs0_exp: u8, bs1_exp: u8) -> Vec<u8> {
    let mut packet = Vec::with_capacity(30);
    packet.push(0x01);
    packet.extend_from_slice(b"vorbis");
    packet.extend_from_slice(&0u32.to_le_bytes());
    packet.push(channels);
    packet.extend_from_slice(&sample_rate.to_le_bytes());
    packet.extend_from_slice(&0i32.to_le_bytes());
    packet.extend_from_slice(&128_000i32.to_le_bytes());
    packet.extend_from_slice(&0i32.to_le_bytes());
    packet.push((bs1_exp << 4) | (bs0_exp & 0x0F));
    packet.push(0x01);
    packet
}

#[test]
fn test_parse_valid_bos_page_and_crc() -> Result<(), OggVorbisSpecError> {
    let id_packet = build_vorbis_id_packet(2, 48_000, 8, 11);
    let flags = OggPageHeaderFlags {
        continuation: false,
        bos: true,
        eos: false,
    };
    let page = build_ogg_page_bytes(
        flags,
        GranulePosition::Sample(0),
        0x1122_3344,
        0,
        &[30],
        &id_packet,
    )?;
    let parsed = parse_ogg_page_verified(&page)?;
    assert_eq!(parsed.version, 0);
    assert!(parsed.flags.bos);
    assert!(!parsed.flags.eos);
    assert!(!parsed.flags.continuation);
    assert_eq!(parsed.granule_position, GranulePosition::Sample(0));
    assert_eq!(parsed.bitstream_serial_number, 0x1122_3344);
    assert_eq!(parsed.page_sequence_number, 0);
    assert_eq!(parsed.completed_packets, 1);
    assert_eq!(parsed.packet_lengths, vec![30]);
    assert!(!parsed.continues_into_next_page);
    let vorbis_id = parse_vorbis_id_header(&page[parsed.header_len..parsed.total_page_len])?;
    assert_eq!(vorbis_id.channels, 2);
    assert_eq!(vorbis_id.sample_rate, 48_000);
    assert_eq!(vorbis_id.blocksize_0, 256);
    assert_eq!(vorbis_id.blocksize_1, 2048);
    Ok(())
}

#[test]
fn test_crc_mismatch_and_invalid_header_errors() -> Result<(), OggVorbisSpecError> {
    let flags = OggPageHeaderFlags {
        continuation: false,
        bos: true,
        eos: true,
    };
    let mut page = build_ogg_page_bytes(flags, GranulePosition::Sample(1024), 7, 0, &[4], b"test")?;
    let last_idx = page.len() - 1;
    page[last_idx] ^= 0xFF;
    let err = parse_ogg_page_verified(&page);
    assert!(matches!(err, Err(OggVorbisSpecError::CrcMismatch { .. })));
    let bad_crc_text = match err {
        Err(e) => e.to_string(),
        Ok(_) => String::new(),
    };
    assert!(bad_crc_text.contains("CRC-32"));
    assert!(matches!(
        parse_ogg_page_header(b"BADS00000000000000000000000"),
        Err(OggVorbisSpecError::InvalidCapturePattern { .. })
    ));
    assert!(matches!(
        OggPageHeaderFlags::from_byte(0x08),
        Err(OggVorbisSpecError::ReservedHeaderFlagsSet { flags: 0x08 })
    ));
    assert!(matches!(
        GranulePosition::from_raw_bytes((-2i64).to_le_bytes()),
        Err(OggVorbisSpecError::InvalidGranulePosition { raw: -2 })
    ));
    assert_eq!(
        GranulePosition::from_raw_bytes((-1i64).to_le_bytes())?,
        GranulePosition::Unknown
    );
    assert!(compute_ogg_crc32(b"short").is_err());
    Ok(())
}

#[test]
fn test_stream_audit_continuation_and_eos_rules() -> Result<(), OggVorbisSpecError> {
    let bos_flags = OggPageHeaderFlags {
        continuation: false,
        bos: true,
        eos: false,
    };
    let cont_flags = OggPageHeaderFlags {
        continuation: true,
        bos: false,
        eos: true,
    };
    let body_a = vec![0xAAu8; 255];
    let body_b = vec![0xBBu8; 20];
    let mut stream = Vec::new();
    stream.extend_from_slice(&build_ogg_page_bytes(
        bos_flags,
        GranulePosition::Unknown,
        99,
        0,
        &[255],
        &body_a,
    )?);
    stream.extend_from_slice(&build_ogg_page_bytes(
        cont_flags,
        GranulePosition::Sample(512),
        99,
        1,
        &[20],
        &body_b,
    )?);
    let report = audit_ogg_stream(&stream, true)?;
    assert_eq!(report.pages.len(), 2);
    assert!(report.bos_serials.contains(&99));
    assert!(report.eos_serials.contains(&99));
    let state = match report.bitstreams.get(&99) {
        Some(s) => s,
        None => return Err(OggVorbisSpecError::BitstreamNotFound { serial: 99 }),
    };
    assert!(state.saw_bos);
    assert!(state.saw_eos);
    assert_eq!(state.page_count, 2);
    assert_eq!(state.total_completed_packets, 1);
    assert_eq!(state.total_body_bytes, 275);
    assert_eq!(state.last_valid_granule, Some(512));

    let mut bad_stream = stream;
    bad_stream.extend_from_slice(&build_ogg_page_bytes(
        OggPageHeaderFlags {
            continuation: false,
            bos: false,
            eos: false,
        },
        GranulePosition::Sample(1024),
        99,
        2,
        &[1],
        &[0],
    )?);
    assert!(matches!(
        audit_ogg_stream(&bad_stream, true),
        Err(OggVorbisSpecError::PageAfterEos {
            serial: 99,
            sequence: 2
        })
    ));
    Ok(())
}

#[test]
fn test_stream_audit_rejects_missing_bos_and_regression() -> Result<(), OggVorbisSpecError> {
    let no_bos = build_ogg_page_bytes(
        OggPageHeaderFlags {
            continuation: false,
            bos: false,
            eos: false,
        },
        GranulePosition::Sample(0),
        10,
        0,
        &[1],
        &[1],
    )?;
    assert!(matches!(
        audit_ogg_stream(&no_bos, true),
        Err(OggVorbisSpecError::MissingBosOnFirstPage { serial: 10 })
    ));

    let mut regression = Vec::new();
    regression.extend_from_slice(&build_ogg_page_bytes(
        OggPageHeaderFlags {
            continuation: false,
            bos: true,
            eos: false,
        },
        GranulePosition::Sample(1000),
        10,
        0,
        &[1],
        &[1],
    )?);
    regression.extend_from_slice(&build_ogg_page_bytes(
        OggPageHeaderFlags {
            continuation: false,
            bos: false,
            eos: true,
        },
        GranulePosition::Sample(900),
        10,
        1,
        &[1],
        &[2],
    )?);
    assert!(matches!(
        audit_ogg_stream(&regression, true),
        Err(OggVorbisSpecError::GranuleRegression {
            serial: 10,
            previous: 1000,
            current: 900
        })
    ));
    Ok(())
}

#[test]
fn test_binary_search_granule_page_and_clamping() -> Result<(), OggVorbisSpecError> {
    let granules = [0u64, 1024, 2048, 4096, 8192, 16_384];
    let mut stream = Vec::new();
    for (seq, &g) in granules.iter().enumerate() {
        let flags = OggPageHeaderFlags {
            continuation: false,
            bos: seq == 0,
            eos: seq + 1 == granules.len(),
        };
        stream.extend_from_slice(&build_ogg_page_bytes(
            flags,
            GranulePosition::Sample(g),
            42,
            seq as u32,
            &[4],
            b"data",
        )?);
    }
    let report = audit_ogg_stream(&stream, true)?;
    let anchors = build_granule_anchors(&report.pages, 42)?;
    assert_eq!(anchors.len(), granules.len());

    let mid = binary_search_granule_page(&anchors, 42, 3500)?;
    assert_eq!(mid.page_granule, 4096);
    assert_eq!(mid.page_sequence_number, 3);
    assert_eq!(mid.pre_roll_page_index, Some(2));
    assert!(!mid.clamped_to_bos);
    assert!(!mid.clamped_to_eos);
    assert!(mid.search_steps <= 4);

    let exact = binary_search_granule_page(&anchors, 42, 8192)?;
    assert_eq!(exact.page_granule, 8192);
    assert_eq!(exact.page_sequence_number, 4);

    let before = binary_search_granule_page(&anchors, 42, 0)?;
    assert_eq!(before.page_sequence_number, 0);
    assert!(before.clamped_to_bos);

    let after = binary_search_granule_page(&anchors, 42, 20_000)?;
    assert_eq!(after.page_sequence_number, 5);
    assert!(after.clamped_to_eos);
    assert!(matches!(
        build_granule_anchors(&report.pages, 999),
        Err(OggVorbisSpecError::BitstreamNotFound { serial: 999 })
    ));
    Ok(())
}

#[test]
fn test_sample_truncation_plan_eos_and_seek() -> Result<(), OggVorbisSpecError> {
    let eos_plan = compute_sample_truncation_plan(SampleTruncationRequest {
        page_start_granule: 48_000,
        page_end_granule: 48_500,
        decoded_frames: 1024,
        sample_rate: 48_000,
        is_first_audio_page: false,
        is_eos: true,
        seek_target_granule: None,
        pre_skip_frames: 0,
    })?;
    assert_eq!(eos_plan.leading_trim_frames, 0);
    assert_eq!(eos_plan.trailing_trim_frames, 524);
    assert_eq!(eos_plan.retained_frames, 500);
    assert_eq!(eos_plan.logical_start_granule, 48_000);
    assert_eq!(eos_plan.logical_end_granule, 48_500);
    assert!(eos_plan.is_eos_truncated);
    assert!(!eos_plan.is_start_trimmed);

    let seek_plan = compute_sample_truncation_plan(SampleTruncationRequest {
        page_start_granule: 0,
        page_end_granule: 960,
        decoded_frames: 1024,
        sample_rate: 48_000,
        is_first_audio_page: true,
        is_eos: true,
        seek_target_granule: Some(300),
        pre_skip_frames: 120,
    })?;
    assert_eq!(seek_plan.trailing_trim_frames, 64);
    assert_eq!(seek_plan.leading_trim_frames, 300);
    assert_eq!(seek_plan.retained_frames, 660);
    assert_eq!(seek_plan.logical_start_granule, 300);
    assert_eq!(seek_plan.logical_end_granule, 960);
    assert!(seek_plan.is_start_trimmed);
    assert!(seek_plan.is_eos_truncated);

    assert!(matches!(
        compute_sample_truncation_plan(SampleTruncationRequest {
            page_start_granule: 500,
            page_end_granule: 100,
            decoded_frames: 64,
            sample_rate: 48_000,
            is_first_audio_page: false,
            is_eos: false,
            seek_target_granule: None,
            pre_skip_frames: 0,
        }),
        Err(OggVorbisSpecError::InvalidTruncationRange {
            start: 500,
            end: 100
        })
    ));
    Ok(())
}
