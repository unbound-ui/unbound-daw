use std::collections::BTreeMap;

use super::{
    BwfCueChunkMetadata, BwfCuePoint, CueAudioFileType, CueSheetAlbumMetadata, CueSheetDocument,
    CueTrackEntry, DiagnosticSeverity, ExportSpecConfig, MarkerKind, RedBookTimecode,
    SectorAlignmentPolicy, SpecError, TimelineExportSpecInput, TimelineMarker, TimelineRegion,
    align_samples_to_cd_sector, build_and_verify_export_spec, build_timeline_index,
    parse_bwf_cue_and_adtl, parse_cue_sheet, serialize_bwf_cue_and_adtl, serialize_cue_sheet,
    validate_and_normalize_isrc, validate_upc_ean13, verify_bwf_roundtrip,
    verify_cue_sheet_roundtrip,
};

fn sample_album() -> CueSheetAlbumMetadata {
    let mut rem_entries = BTreeMap::new();
    rem_entries.insert("DATE".to_string(), "2027".to_string());
    rem_entries.insert("GENRE".to_string(), "Symphonic Rock".to_string());
    CueSheetAlbumMetadata {
        catalog_upc: Some("0012345678905".to_string()),
        title: "无界母带专辑".to_string(),
        performer: "无界乐团".to_string(),
        songwriter: "作曲家甲".to_string(),
        audio_file_name: "master_44k1.wav".to_string(),
        audio_file_type: CueAudioFileType::Wave,
        rem_entries,
    }
}

#[test]
fn red_book_timecode_roundtrip_and_validation() {
    let tc = RedBookTimecode::from_cd_frames(75 * 125 + 42);
    assert!(tc.is_ok());
    if let Ok(val) = tc {
        assert_eq!(val.minutes, 2);
        assert_eq!(val.seconds, 5);
        assert_eq!(val.frames, 42);
        assert_eq!(val.format_mm_ss_ff(), "02:05:42");
        assert_eq!(val.to_cd_frames(), 75 * 125 + 42);
        let parsed = RedBookTimecode::parse_mm_ss_ff("02:05:42");
        assert_eq!(parsed, Ok(val));
    }

    let invalid_sec = RedBookTimecode::new(0, 60, 0);
    assert!(matches!(
        invalid_sec,
        Err(SpecError::InvalidTimecodeComponent { .. })
    ));
    let invalid_frame = RedBookTimecode::new(0, 10, 75);
    assert!(matches!(
        invalid_frame,
        Err(SpecError::InvalidTimecodeComponent { .. })
    ));
    let invalid_text = RedBookTimecode::parse_mm_ss_ff("1:2:3");
    assert!(matches!(
        invalid_text,
        Err(SpecError::InvalidTimecodeText { .. })
    ));
    if let Err(err) = invalid_text {
        assert!(err.to_string().contains("时间码文本格式无效"));
    }
}

#[test]
fn sector_alignment_policies_cover_exact_and_snapping() {
    let exact = align_samples_to_cd_sector(1, 588 * 10, SectorAlignmentPolicy::StrictExact);
    assert!(exact.is_ok());
    if let Ok(res) = exact {
        assert_eq!(res.cd_frames, 10);
        assert_eq!(res.aligned_samples, 5880);
        assert_eq!(res.delta_samples, 0);
        assert_eq!(res.original_samples, 5880);
    }

    let misaligned =
        align_samples_to_cd_sector(2, 588 * 10 + 120, SectorAlignmentPolicy::StrictExact);
    assert!(matches!(
        misaligned,
        Err(SpecError::SectorBoundaryMisaligned {
            region_id: 2,
            remainder_samples: 120,
            ..
        })
    ));

    let nearest_down =
        align_samples_to_cd_sector(3, 588 * 10 + 200, SectorAlignmentPolicy::NearestSector);
    assert!(nearest_down.is_ok());
    if let Ok(res) = nearest_down {
        assert_eq!(res.cd_frames, 10);
        assert_eq!(res.delta_samples, -200);
    }

    let nearest_up =
        align_samples_to_cd_sector(4, 588 * 10 + 300, SectorAlignmentPolicy::NearestSector);
    assert!(nearest_up.is_ok());
    if let Ok(res) = nearest_up {
        assert_eq!(res.cd_frames, 11);
        assert_eq!(res.delta_samples, 288);
    }

    let floor = align_samples_to_cd_sector(5, 588 * 10 + 500, SectorAlignmentPolicy::FloorSector);
    assert!(floor.is_ok());
    if let Ok(res) = floor {
        assert_eq!(res.cd_frames, 10);
    }

    let ceil = align_samples_to_cd_sector(6, 588 * 10 + 1, SectorAlignmentPolicy::CeilSector);
    assert!(ceil.is_ok());
    if let Ok(res) = ceil {
        assert_eq!(res.cd_frames, 11);
    }
}

#[test]
fn isrc_and_upc_validation_rules() {
    assert_eq!(
        validate_and_normalize_isrc("cn-a1b-27-00123"),
        Ok("CNA1B2700123".to_string())
    );
    assert_eq!(
        validate_and_normalize_isrc("USS1Z9900001"),
        Ok("USS1Z9900001".to_string())
    );
    assert!(matches!(
        validate_and_normalize_isrc("12A1B2700123"),
        Err(SpecError::InvalidIsrc { .. })
    ));
    assert!(matches!(
        validate_and_normalize_isrc("CN-A1B-27-0012"),
        Err(SpecError::InvalidIsrc { .. })
    ));

    assert_eq!(
        validate_upc_ean13("0012345678905"),
        Ok("0012345678905".to_string())
    );
    assert!(matches!(
        validate_upc_ean13("0012345678906"),
        Err(SpecError::InvalidUpc { .. })
    ));
    assert!(matches!(
        validate_upc_ean13("12345"),
        Err(SpecError::InvalidUpc { .. })
    ));
}

#[test]
fn timeline_index_detects_overlap_zero_length_inverted_and_duplicates() {
    let marker_a = TimelineMarker {
        id: 10,
        name: "序曲标记".to_string(),
        position_samples: 44_100,
        kind: MarkerKind::Chapter,
        comment: "起始章节".to_string(),
    };
    let marker_b = TimelineMarker {
        id: 5,
        name: "同位索引".to_string(),
        position_samples: 44_100,
        kind: MarkerKind::IndexPoint,
        comment: String::new(),
    };
    let region_ok = TimelineRegion {
        id: 1,
        title: "第一乐章".to_string(),
        performer: "乐团".to_string(),
        songwriter: String::new(),
        isrc: Some("CN-A1B-27-00001".to_string()),
        start_samples: 0,
        end_samples: 44_100 * 10,
        pre_gap_samples: 0,
        index_points_samples: vec![44_100 * 5],
        comment: "主区间".to_string(),
    };
    let idx = build_timeline_index(
        &[marker_a.clone(), marker_b],
        &[region_ok.clone()],
        44_100 * 20,
        false,
    );
    assert!(idx.is_ok());
    if let Ok(built) = idx {
        assert_eq!(built.marker_ids.len(), 2);
        assert_eq!(built.region_ids.len(), 1);
        let bucket = built.markers_by_position.get(&44_100);
        assert!(bucket.is_some());
        if let Some(list) = bucket {
            assert_eq!(list[0].id, 5);
            assert_eq!(list[1].id, 10);
        }
    }

    let dup_marker = build_timeline_index(&[marker_a.clone(), marker_a], &[], 44_100 * 10, false);
    assert!(matches!(
        dup_marker,
        Err(SpecError::DuplicateMarkerId { marker_id: 10 })
    ));

    let zero_region = TimelineRegion {
        id: 2,
        title: "零长度".to_string(),
        performer: String::new(),
        songwriter: String::new(),
        isrc: None,
        start_samples: 44_100,
        end_samples: 44_100,
        pre_gap_samples: 0,
        index_points_samples: Vec::new(),
        comment: String::new(),
    };
    assert!(matches!(
        build_timeline_index(&[], &[zero_region], 44_100 * 10, false),
        Err(SpecError::ZeroLengthRegion { region_id: 2, .. })
    ));

    let inverted_region = TimelineRegion {
        id: 3,
        title: "倒置区间".to_string(),
        performer: String::new(),
        songwriter: String::new(),
        isrc: None,
        start_samples: 88_200,
        end_samples: 44_100,
        pre_gap_samples: 0,
        index_points_samples: Vec::new(),
        comment: String::new(),
    };
    assert!(matches!(
        build_timeline_index(&[], &[inverted_region], 44_100 * 10, false),
        Err(SpecError::InvertedRegion { region_id: 3, .. })
    ));

    let overlap_region = TimelineRegion {
        id: 4,
        title: "重叠区间".to_string(),
        performer: String::new(),
        songwriter: String::new(),
        isrc: None,
        start_samples: 44_100 * 8,
        end_samples: 44_100 * 15,
        pre_gap_samples: 0,
        index_points_samples: Vec::new(),
        comment: String::new(),
    };
    assert!(matches!(
        build_timeline_index(&[], &[region_ok, overlap_region], 44_100 * 20, false),
        Err(SpecError::OverlappingRegions {
            first_region_id: 1,
            second_region_id: 4,
            overlap_start_samples: 352_800,
            overlap_end_samples: 441_000,
        })
    ));
}

#[test]
fn cue_sheet_and_bwf_deterministic_roundtrip() {
    let mut sub_indices = BTreeMap::new();
    let sub_tc = RedBookTimecode {
        minutes: 0,
        seconds: 12,
        frames: 15,
    };
    sub_indices.insert(2, sub_tc);

    let doc = CueSheetDocument {
        album: sample_album(),
        tracks: vec![
            CueTrackEntry {
                track_number: 1,
                title: "序幕".to_string(),
                performer: "无界乐团".to_string(),
                songwriter: "作曲家甲".to_string(),
                isrc: Some("CN-A1B-27-00001".to_string()),
                pre_gap: Some(RedBookTimecode {
                    minutes: 0,
                    seconds: 2,
                    frames: 0,
                }),
                index_00: None,
                index_01: RedBookTimecode {
                    minutes: 0,
                    seconds: 0,
                    frames: 0,
                },
                sub_indices,
            },
            CueTrackEntry {
                track_number: 2,
                title: "终章".to_string(),
                performer: "无界乐团".to_string(),
                songwriter: String::new(),
                isrc: Some("CN-A1B-27-00002".to_string()),
                pre_gap: None,
                index_00: Some(RedBookTimecode {
                    minutes: 0,
                    seconds: 28,
                    frames: 0,
                }),
                index_01: RedBookTimecode {
                    minutes: 0,
                    seconds: 30,
                    frames: 0,
                },
                sub_indices: BTreeMap::new(),
            },
        ],
    };

    let serialized = serialize_cue_sheet(&doc);
    assert!(serialized.is_ok());
    if let Ok(text) = serialized {
        assert!(text.contains("CATALOG 0012345678905"));
        assert!(text.contains("ISRC CNA1B2700001"));
        assert!(text.contains("INDEX 02 00:12:15"));
        let parsed = parse_cue_sheet(&text);
        assert!(parsed.is_ok());
    }
    let rt = verify_cue_sheet_roundtrip(&doc);
    assert!(rt.is_ok());
    if let Ok(report) = rt {
        assert_eq!(report.format_name, "CUE Sheet");
        assert_eq!(report.verified_item_count, 2);
        assert!(report.serialized_bytes_len > 0);
    }

    let bwf = BwfCueChunkMetadata {
        cue_points: vec![
            BwfCuePoint {
                cue_point_id: 2,
                position_samples: 44_100 * 30,
                sample_length: Some(44_100 * 20),
                label: "终章".to_string(),
                note: "母带淡出段".to_string(),
            },
            BwfCuePoint {
                cue_point_id: 1,
                position_samples: 0,
                sample_length: Some(44_100 * 30),
                label: "序幕".to_string(),
                note: "开场".to_string(),
            },
        ],
    };
    let bwf_bytes = serialize_bwf_cue_and_adtl(&bwf);
    assert!(bwf_bytes.is_ok());
    if let Ok(bytes) = bwf_bytes {
        assert_eq!(&bytes[0..4], b"cue ");
        let parsed = parse_bwf_cue_and_adtl(&bytes);
        assert!(parsed.is_ok());
        if let Ok(decoded) = parsed {
            assert_eq!(decoded.cue_points.len(), 2);
            assert_eq!(decoded.cue_points[0].cue_point_id, 1);
            assert_eq!(decoded.cue_points[1].cue_point_id, 2);
        }
    }
    let bwf_rt = verify_bwf_roundtrip(&bwf);
    assert!(bwf_rt.is_ok());
    if let Ok(report) = bwf_rt {
        assert_eq!(report.format_name, "BWF cue 块");
        assert_eq!(report.verified_item_count, 2);
    }
}

#[test]
fn end_to_end_export_spec_enforces_red_book_and_emits_diagnostics() {
    let input = TimelineExportSpecInput {
        album: sample_album(),
        markers: vec![
            TimelineMarker {
                id: 101,
                name: "开场提示".to_string(),
                position_samples: 0,
                kind: MarkerKind::CuePoint,
                comment: "静音起拍".to_string(),
            },
            TimelineMarker {
                id: 102,
                name: "间隙标记".to_string(),
                position_samples: 44_100 * 6,
                kind: MarkerKind::PreGap,
                comment: "第二轨前导".to_string(),
            },
        ],
        regions: vec![
            TimelineRegion {
                id: 1,
                title: "第一轨".to_string(),
                performer: "无界乐团".to_string(),
                songwriter: "作曲家甲".to_string(),
                isrc: Some("CN-A1B-27-10001".to_string()),
                start_samples: 0,
                end_samples: 44_100 * 6,
                pre_gap_samples: 44_100 * 2,
                index_points_samples: vec![44_100 * 3],
                comment: "第一轨备注".to_string(),
            },
            TimelineRegion {
                id: 2,
                title: "第二轨".to_string(),
                performer: "无界乐团".to_string(),
                songwriter: String::new(),
                isrc: Some("CN-A1B-27-10002".to_string()),
                start_samples: 44_100 * 6 + 100,
                end_samples: 44_100 * 12,
                pre_gap_samples: 44_100,
                index_points_samples: Vec::new(),
                comment: "第二轨备注".to_string(),
            },
        ],
    };

    let config_strict = ExportSpecConfig {
        sample_rate_hz: 44_100,
        total_samples: 44_100 * 15,
        alignment_policy: SectorAlignmentPolicy::StrictExact,
        enforce_red_book_min_track_duration: true,
        allow_region_overlap: false,
    };
    assert!(matches!(
        build_and_verify_export_spec(&input, &config_strict),
        Err(SpecError::SectorBoundaryMisaligned { region_id: 2, .. })
    ));

    let config_snap = ExportSpecConfig {
        sample_rate_hz: 44_100,
        total_samples: 44_100 * 15,
        alignment_policy: SectorAlignmentPolicy::NearestSector,
        enforce_red_book_min_track_duration: true,
        allow_region_overlap: false,
    };
    let bundle = build_and_verify_export_spec(&input, &config_snap);
    assert!(bundle.is_ok());
    if let Ok(ok_bundle) = bundle {
        assert_eq!(ok_bundle.index.regions_ordered.len(), 2);
        assert_eq!(ok_bundle.cue_sheet.tracks.len(), 2);
        assert_eq!(ok_bundle.bwf_metadata.cue_points.len(), 4);
        assert!(ok_bundle.cue_sheet_text.contains("TRACK 02 AUDIO"));
        assert!(!ok_bundle.bwf_chunks_bytes.is_empty());
        assert_eq!(ok_bundle.cue_sheet_roundtrip.verified_item_count, 2);
        assert_eq!(ok_bundle.bwf_roundtrip.verified_item_count, 4);
        assert!(
            ok_bundle
                .diagnostics
                .iter()
                .any(|d| d.severity == DiagnosticSeverity::Warning
                    && d.code == "SECTOR_START_SNAPPED")
        );
        assert!(
            ok_bundle
                .diagnostics
                .iter()
                .any(|d| d.severity == DiagnosticSeverity::Info && d.code == "EXPORT_SPEC_VERIFIED")
        );
    }

    let short_input = TimelineExportSpecInput {
        album: sample_album(),
        markers: Vec::new(),
        regions: vec![TimelineRegion {
            id: 9,
            title: "过短音轨".to_string(),
            performer: String::new(),
            songwriter: String::new(),
            isrc: None,
            start_samples: 0,
            end_samples: 44_100 * 3,
            pre_gap_samples: 0,
            index_points_samples: Vec::new(),
            comment: String::new(),
        }],
    };
    assert!(matches!(
        build_and_verify_export_spec(&short_input, &config_strict),
        Err(SpecError::TrackShorterThanRedBookMinimum {
            track_number: 1,
            region_id: 9,
            actual_frames: 225,
            min_frames: 300,
        })
    ));

    let bad_rate_cfg = ExportSpecConfig {
        sample_rate_hz: 48_000,
        total_samples: 48_000 * 10,
        alignment_policy: SectorAlignmentPolicy::StrictExact,
        enforce_red_book_min_track_duration: true,
        allow_region_overlap: false,
    };
    assert!(matches!(
        build_and_verify_export_spec(&short_input, &bad_rate_cfg),
        Err(SpecError::UnsupportedCdSampleRate {
            sample_rate_hz: 48_000
        })
    ));

    assert_eq!(CueAudioFileType::Binary.as_cue_keyword(), "BINARY");
    assert_eq!(CueAudioFileType::Mp3.as_cue_keyword(), "MP3");
    assert_eq!(CueAudioFileType::Aiff.as_cue_keyword(), "AIFF");
    assert_eq!(
        CueAudioFileType::from_cue_keyword("AIFF"),
        Some(CueAudioFileType::Aiff)
    );
}
