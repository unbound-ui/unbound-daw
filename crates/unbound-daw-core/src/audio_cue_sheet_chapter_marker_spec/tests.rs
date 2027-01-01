use super::*;

#[test]
fn timecode_75fps_roundtrip_and_bounds() -> Result<(), CueSheetError> {
    let tc = CueTimecode::new(12, 34, 74)?;
    assert_eq!(tc.format_cue(), "12:34:74");
    assert_eq!(tc.to_total_frames(), 12 * 4500 + 34 * 75 + 74);
    assert_eq!(CueTimecode::from_total_frames(tc.to_total_frames())?, tc);
    assert_eq!(CueTimecode::parse("12:34:74")?, tc);

    let from_sec = CueTimecode::from_seconds_f64(754.9866667)?;
    assert_eq!(from_sec, tc);
    assert!((tc.to_seconds_f64() - (754.0 + 74.0 / 75.0)).abs() < 1e-9);

    let start = CueTimecode::parse("01:10:05")?;
    let end = CueTimecode::parse("03:05:20")?;
    assert_eq!(start.duration_until(end)?, CueTimecode::new(1, 55, 15)?);
    assert!(matches!(
        end.duration_until(start),
        Err(CueSheetError::InvalidDurationRange)
    ));
    assert!(matches!(
        CueTimecode::new(0, 60, 0),
        Err(CueSheetError::InvalidSeconds(60))
    ));
    assert!(matches!(
        CueTimecode::new(0, 0, 75),
        Err(CueSheetError::InvalidFrames(75))
    ));
    assert!(matches!(
        CueTimecode::parse("1:02:03"),
        Err(CueSheetError::InvalidTimecodeFormat(_))
    ));
    Ok(())
}

#[test]
fn isrc_catalog_and_metadata_validation() -> Result<(), CueSheetError> {
    let isrc = Isrc::parse("CNAB12500042")?;
    assert_eq!(isrc.as_str(), "CNAB12500042");
    assert!(matches!(
        Isrc::parse("cnab12500042"),
        Err(CueSheetError::InvalidIsrc(_))
    ));
    assert!(matches!(
        Isrc::parse("CNAB1250004"),
        Err(CueSheetError::InvalidIsrc(_))
    ));

    let catalog = validate_catalog_number("6901234567890")?;
    assert_eq!(catalog, "6901234567890");
    assert!(matches!(
        validate_catalog_number("69012345"),
        Err(CueSheetError::InvalidCatalog(_))
    ));

    assert!(matches!(
        validate_metadata_text("TITLE", "   ", 80),
        Err(CueSheetError::EmptyMetadataField(_))
    ));
    assert!(matches!(
        validate_metadata_text("TITLE", "带\"引号", 80),
        Err(CueSheetError::InvalidMetadataCharacter(_))
    ));
    assert!(matches!(
        validate_metadata_text("TITLE", "长标题测试", 3),
        Err(CueSheetError::MetadataTooLong { .. })
    ));
    Ok(())
}

#[test]
fn cue_sheet_export_parse_roundtrip_idempotent() -> Result<(), CueSheetError> {
    let sample = CueSheet {
        catalog: Some("6901234567890".to_string()),
        title: Some("夜航电台精选".to_string()),
        performer: Some("无界乐队".to_string()),
        songwriter: Some("林舟".to_string()),
        rem_fields: vec![
            ("DATE".to_string(), "2026".to_string()),
            ("COMMENT".to_string(), "母带 44.1kHz".to_string()),
        ],
        files: vec![CueFile {
            name: "master_album.wav".to_string(),
            format: AudioFileFormat::Wave,
            tracks: vec![
                CueTrack {
                    number: 1,
                    mode: TrackMode::Audio,
                    title: Some("序曲".to_string()),
                    performer: Some("无界乐队".to_string()),
                    songwriter: None,
                    isrc: Some(Isrc::parse("CNAB12600001")?),
                    flags: vec![TrackFlag::Dcp],
                    pregap: None,
                    postgap: None,
                    indexes: vec![TrackIndex {
                        number: 1,
                        position: CueTimecode::new(0, 0, 0)?,
                    }],
                },
                CueTrack {
                    number: 2,
                    mode: TrackMode::Audio,
                    title: Some("海风回响".to_string()),
                    performer: Some("无界乐队".to_string()),
                    songwriter: Some("苏遥".to_string()),
                    isrc: Some(Isrc::parse("CNAB12600002")?),
                    flags: vec![TrackFlag::Pre, TrackFlag::Scms],
                    pregap: Some(CueTimecode::new(0, 2, 0)?),
                    postgap: Some(CueTimecode::new(0, 1, 0)?),
                    indexes: vec![
                        TrackIndex {
                            number: 0,
                            position: CueTimecode::new(3, 10, 0)?,
                        },
                        TrackIndex {
                            number: 1,
                            position: CueTimecode::new(3, 12, 0)?,
                        },
                    ],
                },
            ],
        }],
    };

    let exported = sample.export_cue_text()?;
    let parsed = CueSheet::parse_cue_text(&exported.replace('\n', "\r\n"))?;
    assert_eq!(parsed, sample);
    assert_eq!(parsed.export_cue_text()?, exported);
    assert_eq!(parsed.fingerprint_fnv1a64()?, sample.fingerprint_fnv1a64()?);
    Ok(())
}

#[test]
fn rejects_non_increasing_time_indexes_and_missing_index01() -> Result<(), CueSheetError> {
    let non_increasing = "\
PERFORMER \"测试\"
TITLE \"专辑\"
FILE \"a.wav\" WAVE
  TRACK 01 AUDIO
    TITLE \"第一轨\"
    INDEX 01 00:00:00
  TRACK 02 AUDIO
    TITLE \"第二轨\"
    INDEX 01 00:00:00
";
    assert!(matches!(
        CueSheet::parse_cue_text(non_increasing),
        Err(CueSheetError::TimeIndexNotIncreasing { track: 2, .. })
    ));

    let missing_01 = "\
FILE \"a.wav\" WAVE
  TRACK 01 AUDIO
    INDEX 00 00:00:00
";
    assert!(matches!(
        CueSheet::parse_cue_text(missing_01),
        Err(CueSheetError::MissingIndex01(1))
    ));

    let duplicate_flag = "\
FILE \"a.wav\" WAVE
  TRACK 01 AUDIO
    FLAGS DCP DCP
    INDEX 01 00:00:00
";
    assert!(matches!(
        CueSheet::parse_cue_text(duplicate_flag),
        Err(CueSheetError::DuplicateTrackFlag { track: 1, .. })
    ));
    Ok(())
}

#[test]
fn podcast_chapter_marker_roundtrip() -> Result<(), CueSheetError> {
    let chapters = vec![
        ChapterMarker {
            index: 1,
            title: "开场与本期主题".to_string(),
            start: CueTimecode::new(0, 0, 0)?,
            performer: Some("主播甲".to_string()),
            isrc: Some(Isrc::parse("CNZZ92600001")?),
        },
        ChapterMarker {
            index: 2,
            title: "空间音频工作流拆解".to_string(),
            start: CueTimecode::new(8, 45, 30)?,
            performer: Some("嘉宾乙".to_string()),
            isrc: None,
        },
        ChapterMarker {
            index: 3,
            title: "听众问答与结语".to_string(),
            start: CueTimecode::new(24, 12, 5)?,
            performer: None,
            isrc: None,
        },
    ];

    let sheet = CueSheet::from_chapter_markers(
        "音频工程漫谈",
        "制作组",
        "episode_42.flac",
        AudioFileFormat::Flac,
        &chapters,
    )?;
    let extracted = sheet.to_chapter_markers()?;
    assert_eq!(extracted, chapters);

    let text = format_podcast_chapters(&chapters)?;
    let reparsed = parse_podcast_chapters(&text)?;
    assert_eq!(reparsed.len(), 3);
    assert_eq!(reparsed[1].start, CueTimecode::new(8, 45, 30)?);
    assert_eq!(reparsed[1].title, "空间音频工作流拆解");
    assert_eq!(format_podcast_chapters(&reparsed)?, text);
    Ok(())
}
