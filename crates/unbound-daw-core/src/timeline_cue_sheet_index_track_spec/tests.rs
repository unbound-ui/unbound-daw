use super::{
    CueFileType, CueSheetError, CueSheetFile, CueSheetSpec, CueTimecode, CueTrackMode,
    CueTrackSpec, FrameAlignmentMode, align_samples_to_frame,
    build_sequential_tracks_from_durations, cd_sample_rate_hz, default_pregap_frames,
    frames_per_second, min_track_length_frames, samples_per_frame, validate_catalog, validate_isrc,
    validate_track_numbering,
};

#[test]
fn constants_match_red_book_spec() {
    assert_eq!(frames_per_second(), 75);
    assert_eq!(cd_sample_rate_hz(), 44_100);
    assert_eq!(samples_per_frame(), 588);
    assert_eq!(min_track_length_frames(), 300);
    assert_eq!(default_pregap_frames(), 150);
}

#[test]
fn timecode_roundtrip_and_parsing() -> Result<(), CueSheetError> {
    let tc = CueTimecode::new(12, 34, 74)?;
    assert_eq!(tc.minutes(), 12);
    assert_eq!(tc.seconds(), 34);
    assert_eq!(tc.frames(), 74);
    assert_eq!(tc.format_mmssff(), "12:34:74");

    let total = tc.total_frames();
    assert_eq!(CueTimecode::from_total_frames(total)?, tc);
    assert_eq!(CueTimecode::parse("12:34:74")?, tc);
    assert_eq!(
        CueTimecode::parse(" 00:02:00 ")?,
        CueTimecode::new(0, 2, 0)?
    );

    assert_eq!(
        CueTimecode::parse("1:02:03"),
        Err(CueSheetError::InvalidTimecodeFormat("1:02:03".to_string()))
    );
    assert_eq!(
        CueTimecode::parse("00:60:00"),
        Err(CueSheetError::SecondOutOfRange(60))
    );
    assert_eq!(
        CueTimecode::parse("00:00:75"),
        Err(CueSheetError::FrameOutOfRange(75))
    );
    assert_eq!(
        CueTimecode::from_total_frames(450_000),
        Err(CueSheetError::FrameOverflow)
    );
    Ok(())
}

#[test]
fn sample_frame_alignment_modes() -> Result<(), CueSheetError> {
    assert_eq!(
        align_samples_to_frame(588, 44_100, FrameAlignmentMode::Floor)?,
        588
    );
    assert_eq!(
        align_samples_to_frame(588, 44_100, FrameAlignmentMode::Ceil)?,
        588
    );
    assert_eq!(
        align_samples_to_frame(589, 44_100, FrameAlignmentMode::Floor)?,
        588
    );
    assert_eq!(
        align_samples_to_frame(589, 44_100, FrameAlignmentMode::Ceil)?,
        1176
    );
    assert_eq!(
        align_samples_to_frame(881, 44_100, FrameAlignmentMode::Nearest)?,
        588
    );
    assert_eq!(
        align_samples_to_frame(882, 44_100, FrameAlignmentMode::Nearest)?,
        1176
    );
    assert_eq!(
        align_samples_to_frame(1000, 48_000, FrameAlignmentMode::Nearest),
        Err(CueSheetError::SampleRateMismatch {
            expected: 44_100,
            actual: 48_000,
        })
    );

    let tc = CueTimecode::from_sample_offset(882, 44_100, FrameAlignmentMode::Nearest)?;
    assert_eq!(tc, CueTimecode::new(0, 0, 2)?);
    assert_eq!(tc.to_sample_offset(44_100)?, 1176);
    Ok(())
}

#[test]
fn timecode_arithmetic_and_overflow() -> Result<(), CueSheetError> {
    let base = CueTimecode::new(0, 59, 70)?;
    let added = base.checked_add_frames(10)?;
    assert_eq!(added, CueTimecode::new(1, 0, 5)?);
    assert_eq!(added.frame_diff(base)?, 10);
    assert_eq!(added.checked_sub_frames(10)?, base);
    assert_eq!(
        CueTimecode::new(0, 0, 1)?.checked_sub_frames(5),
        Err(CueSheetError::FrameOverflow)
    );
    assert_eq!(base.frame_diff(added), Err(CueSheetError::FrameOverflow));
    Ok(())
}

#[test]
fn catalog_isrc_and_track_numbering_validation() -> Result<(), CueSheetError> {
    validate_catalog("0123456789012")?;
    assert!(validate_catalog("12345").is_err());
    assert!(validate_catalog("012345678901A").is_err());

    validate_isrc(1, "CNABC2600001")?;
    assert!(validate_isrc(1, "12ABC2600001").is_err());
    assert!(validate_isrc(1, "CNABC26").is_err());

    validate_track_numbering(&[1, 2, 3])?;
    assert_eq!(
        validate_track_numbering(&[]),
        Err(CueSheetError::EmptyTrackList)
    );
    assert_eq!(
        validate_track_numbering(&[1, 3]),
        Err(CueSheetError::TrackNumberSequenceMismatch {
            expected: 2,
            actual: 3,
        })
    );
    assert_eq!(
        validate_track_numbering(&[1, 1]),
        Err(CueSheetError::DuplicateTrackNumber(1))
    );
    assert_eq!(
        validate_track_numbering(&[0]),
        Err(CueSheetError::InvalidTrackNumber(0))
    );
    Ok(())
}

#[test]
fn index_gap_and_validation_rules() -> Result<(), CueSheetError> {
    let mut track = CueTrackSpec::new(1, CueTrackMode::Audio)?
        .with_title("序曲")?
        .with_performer("测试乐团")?
        .with_isrc("CNABC2600001")?
        .with_index(0, CueTimecode::new(0, 0, 0)?)?
        .with_index(1, CueTimecode::new(0, 2, 0)?)?;
    track.validate_indexes()?;
    assert_eq!(track.index_00_01_gap_frames()?, 150);
    assert_eq!(track.total_pregap_frames()?, 150);

    let dup = track.clone().with_index(1, CueTimecode::new(0, 3, 0)?);
    assert_eq!(
        dup,
        Err(CueSheetError::DuplicateIndex { track: 1, index: 1 })
    );

    track.indexes.clear();
    track.indexes.insert(0, CueTimecode::new(0, 0, 0)?);
    assert_eq!(
        track.validate_indexes(),
        Err(CueSheetError::MissingPrimaryIndex { track: 1 })
    );

    let equal_gap = CueTrackSpec::new(2, CueTrackMode::Audio)?
        .with_index(0, CueTimecode::new(0, 10, 0)?)?
        .with_index(1, CueTimecode::new(0, 10, 0)?)?;
    assert!(matches!(
        equal_gap.validate_indexes(),
        Err(CueSheetError::NonMonotonicIndexTime {
            track: 2,
            index: 1,
            ..
        })
    ));
    Ok(())
}

#[test]
fn build_render_parse_roundtrip() -> Result<(), CueSheetError> {
    let tracks = build_sequential_tracks_from_durations(&[1800, 2400], &[150, 75])?;
    let mut file = CueSheetFile::new("master.wav", CueFileType::Wave)?;
    file.tracks = tracks;

    let mut sheet = CueSheetSpec::new();
    sheet.catalog = Some("0123456789012".to_string());
    sheet.title = Some("母带专辑".to_string());
    sheet.performer = Some("主创".to_string());
    sheet
        .remarks
        .insert("GENRE".to_string(), "Classical".to_string());
    sheet.files.push(file);

    let summary = sheet.validate(Some(150 + 1800 + 75 + 2400))?;
    assert_eq!(summary.track_count, 2);
    assert_eq!(summary.file_count, 1);
    assert_eq!(summary.total_gap_frames, 225);
    assert!(summary.tracks_with_index_00.contains(&1));
    assert!(summary.tracks_with_index_00.contains(&2));
    assert_eq!(
        summary.track_spans.get(&1).and_then(|s| s.audio_frames),
        Some(1800)
    );
    assert_eq!(
        summary.track_spans.get(&2).and_then(|s| s.audio_frames),
        Some(2400)
    );

    let rendered = sheet.render()?;
    let parsed = CueSheetSpec::parse(&rendered)?;
    assert_eq!(parsed.catalog, sheet.catalog);
    assert_eq!(parsed.title, sheet.title);
    assert_eq!(parsed.files.len(), 1);
    assert_eq!(parsed.files[0].tracks.len(), 2);
    assert_eq!(
        parsed.files[0].tracks[1].index_00(),
        Some(CueTimecode::new(0, 26, 0)?)
    );
    assert_eq!(
        parsed.files[0].tracks[1].index_01(),
        Some(CueTimecode::new(0, 27, 0)?)
    );
    Ok(())
}

#[test]
fn rejects_overlap_and_short_track_and_short_first_pregap() -> Result<(), CueSheetError> {
    assert_eq!(
        build_sequential_tracks_from_durations(&[299], &[150]),
        Err(CueSheetError::TrackTooShort {
            track: 1,
            frames: 299,
            min_frames: 300,
        })
    );
    assert_eq!(
        build_sequential_tracks_from_durations(&[600], &[75]),
        Err(CueSheetError::FirstTrackPregapTooShort {
            frames: 75,
            min_frames: 150,
        })
    );
    assert_eq!(
        build_sequential_tracks_from_durations(&[600, 600], &[150]),
        Err(CueSheetError::MismatchedInputLengths {
            durations: 2,
            pregaps: 1,
        })
    );

    let mut file = CueSheetFile::new("overlap.wav", CueFileType::Wave)?;
    file.tracks.push(
        CueTrackSpec::new(1, CueTrackMode::Audio)?.with_index(1, CueTimecode::new(0, 10, 0)?)?,
    );
    file.tracks.push(
        CueTrackSpec::new(2, CueTrackMode::Audio)?
            .with_index(0, CueTimecode::new(0, 8, 0)?)?
            .with_index(1, CueTimecode::new(0, 12, 0)?)?,
    );
    let mut sheet = CueSheetSpec::new();
    sheet.files.push(file);
    assert!(matches!(
        sheet.validate(None),
        Err(CueSheetError::CrossTrackOverlap {
            previous_track: 1,
            current_track: 2,
            ..
        })
    ));
    Ok(())
}

#[test]
fn error_messages_are_chinese() {
    let err = CueSheetError::MissingPrimaryIndex { track: 3 };
    let msg = err.to_string();
    assert!(msg.contains("曲目 03"));
    assert!(msg.contains("INDEX 01"));
}
