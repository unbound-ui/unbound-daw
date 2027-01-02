use super::*;

#[test]
fn drop_frame_29_97_roundtrip_and_skipped_frames() -> Result<(), MarkerExportError> {
    let fps = TimecodeFrameRate::Fps29_97Df;
    let tc_before = frames_to_timecode(1799, fps)?;
    assert_eq!(tc_before.to_string(), "00:00:59;29");
    let tc_after = frames_to_timecode(1800, fps)?;
    assert_eq!(tc_after.to_string(), "00:01:00;02");
    let tc_ten_min = frames_to_timecode(17_982, fps)?;
    assert_eq!(tc_ten_min.to_string(), "00:10:00;00");
    let tc_one_hour = frames_to_timecode(107_892, fps)?;
    assert_eq!(tc_one_hour.to_string(), "01:00:00;00");

    for frame in [0u64, 1799, 1800, 1801, 17_981, 17_982, 107_892, 123_456] {
        let tc = frames_to_timecode(frame, fps)?;
        let parsed = parse_timecode(&tc.to_string(), fps)?;
        let back = timecode_to_frames(parsed, fps)?;
        assert_eq!(back, frame);
    }

    let invalid = parse_timecode("00:01:00;00", fps);
    assert!(matches!(
        invalid,
        Err(MarkerExportError::DroppedFrameInvalid { .. })
    ));
    Ok(())
}

#[test]
fn drop_frame_59_94_roundtrip() -> Result<(), MarkerExportError> {
    let fps = TimecodeFrameRate::Fps59_94Df;
    let tc_before = frames_to_timecode(3599, fps)?;
    assert_eq!(tc_before.to_string(), "00:00:59;59");
    let tc_after = frames_to_timecode(3600, fps)?;
    assert_eq!(tc_after.to_string(), "00:01:00;04");
    let tc_ten_min = frames_to_timecode(35_964, fps)?;
    assert_eq!(tc_ten_min.to_string(), "00:10:00;00");
    let invalid = parse_timecode("00:02:00;03", fps);
    assert!(matches!(
        invalid,
        Err(MarkerExportError::DroppedFrameInvalid { .. })
    ));
    Ok(())
}

#[test]
fn sample_and_frame_conversion_rounding_modes() -> Result<(), MarkerExportError> {
    let sample_rate = 48_000u32;
    let fps = TimecodeFrameRate::Fps25;
    assert_eq!(
        sample_to_frame(48_000, sample_rate, fps, SampleRoundingMode::Floor)?,
        25
    );
    assert_eq!(
        sample_to_frame(1_919, sample_rate, fps, SampleRoundingMode::Floor)?,
        0
    );
    assert_eq!(
        sample_to_frame(1_919, sample_rate, fps, SampleRoundingMode::NearestHalfUp)?,
        1
    );
    assert_eq!(
        sample_to_frame(1, sample_rate, fps, SampleRoundingMode::Ceil)?,
        1
    );
    assert_eq!(
        frame_to_sample(25, sample_rate, fps, SampleRoundingMode::NearestHalfUp)?,
        48_000
    );
    let err = sample_to_frame(0, 1000, fps, SampleRoundingMode::Floor);
    assert!(matches!(
        err,
        Err(MarkerExportError::InvalidSampleRate {
            sample_rate_hz: 1000
        })
    ));
    Ok(())
}

#[test]
fn marker_validation_errors_are_simplified_chinese() -> Result<(), MarkerExportError> {
    let mut set = MarkerExportSet::new("测试工程", 48_000, TimecodeFrameRate::Fps24, 86_400)?;
    let empty_name = ProjectMarker::point(1, "   ", 0);
    let err_empty = set.insert_marker(empty_name);
    assert!(err_empty.is_err());
    if let Err(err) = err_empty {
        assert!(err.to_string().contains("名称不能为空"));
    }

    let mut bad_range = ProjectMarker::point(2, "缺尾区间", 48_000);
    bad_range.kind = MarkerKind::Range;
    let err_missing = set.insert_marker(bad_range);
    assert!(err_missing.is_err());
    if let Err(err) = err_missing {
        assert!(err.to_string().contains("缺少结束采样点"));
    }

    let reversed = ProjectMarker::range(3, "反向区间", 96_000, 48_000);
    let err_reversed = set.insert_marker(reversed);
    assert!(err_reversed.is_err());
    if let Err(err) = err_reversed {
        assert!(err.to_string().contains("早于起始采样点"));
    }

    set.insert_marker(ProjectMarker::point(10, "起点", 0))?;
    let dup = set.insert_marker(ProjectMarker::point(10, "重复", 100));
    assert!(matches!(
        dup,
        Err(MarkerExportError::DuplicateMarkerId { marker_id: 10 })
    ));
    Ok(())
}

#[test]
fn csv_export_escaping_bom_and_formula_sanitization() -> Result<(), MarkerExportError> {
    let mut set = MarkerExportSet::new("母带工程", 48_000, TimecodeFrameRate::Fps25, 90_000)?;
    let mut m1 = ProjectMarker::point(1, "=SUM(A1:A2), \"主歌\"", 0);
    m1.note = "检查低频\n确认响度".to_string();
    m1.tags.insert("mix".to_string());
    m1.tags.insert("vocal".to_string());
    set.insert_marker(m1)?;

    let m2 = ProjectMarker::range(2, "副歌区间", 48_000, 96_000);
    set.insert_marker(m2)?;

    let options = CsvExportOptions {
        include_utf8_bom: true,
        line_ending: LineEnding::CrLf,
        sanitize_formulas: true,
        ..CsvExportOptions::default()
    };
    let artifact = export_markers_csv(&set, &options)?;
    assert_eq!(artifact.record_count, 2);
    assert_eq!(artifact.warning_count, 1);
    assert!(artifact.content.starts_with('\u{feff}'));
    assert!(artifact.content.contains("'=SUM(A1:A2), \"\"主歌\"\""));
    assert!(artifact.content.contains("01:00:00:00"));
    assert!(artifact.content.contains("01:00:01:00"));
    assert!(artifact.content.contains("01:00:02:00"));
    assert!(artifact.content.contains("mix|vocal"));
    assert!(artifact.content.contains("\r\n"));

    let bad_delim = CsvExportOptions {
        delimiter: '"',
        ..CsvExportOptions::default()
    };
    assert!(matches!(
        export_markers_csv(&set, &bad_delim),
        Err(MarkerExportError::InvalidCsvDelimiter)
    ));
    Ok(())
}

#[test]
fn edl_export_cmx3600_and_strict_limits() -> Result<(), MarkerExportError> {
    let mut set = MarkerExportSet::new("配乐交接", 48_000, TimecodeFrameRate::Fps29_97Df, 107_892)?;
    let mut m1 = ProjectMarker::point(1, "片头进场", 0);
    m1.color = MarkerColorTag::Red;
    m1.note = "鼓组切入".to_string();
    set.insert_marker(m1)?;

    let m2 = ProjectMarker::range(2, "追逐段落", 48_000, 144_000);
    set.insert_marker(m2)?;

    let options = EdlExportOptions::default();
    let artifact = export_markers_edl(&set, &options)?;
    assert_eq!(artifact.record_count, 2);
    assert_eq!(artifact.warning_count, 0);
    assert!(artifact.content.contains("TITLE: 配乐交接"));
    assert!(artifact.content.contains("FCM: DROP FRAME"));
    assert!(artifact.content.contains("001  AX       V     C"));
    assert!(artifact.content.contains("01:00:00;00 01:00:00;01"));
    assert!(artifact.content.contains("* FROM CLIP NAME: 片头进场"));
    assert!(
        artifact
            .content
            .contains("* LOC: 01:00:00;00 ResolveColorRed 片头进场")
    );
    assert!(artifact.content.contains("* NOTE: 鼓组切入"));
    assert!(artifact.content.contains("002  AX       V     C"));

    let strict_err = export_markers_edl(
        &set,
        &EdlExportOptions {
            strict_cmx_limits: true,
            max_title_chars: 2,
            ..EdlExportOptions::default()
        },
    );
    assert!(matches!(
        strict_err,
        Err(MarkerExportError::EdlTitleTooLong { .. })
    ));

    let checksum_again = export_markers_edl(&set, &options)?.checksum_fnv1a64;
    assert_eq!(artifact.checksum_fnv1a64, checksum_again);
    Ok(())
}

#[test]
fn audit_detects_collisions_and_subframe_drift() -> Result<(), MarkerExportError> {
    let mut set = MarkerExportSet::new("审计工程", 48_000, TimecodeFrameRate::Fps25, 0)?;
    set.insert_marker(ProjectMarker::point(1, "重叠甲", 10))?;
    set.insert_marker(ProjectMarker::point(2, "重叠乙", 20))?;
    set.insert_marker(ProjectMarker::range(3, "有效区间", 48_000, 96_000))?;

    let report = audit_export_set(&set)?;
    assert_eq!(report.marker_count, 3);
    assert_eq!(report.range_count, 1);
    assert_eq!(report.frame_collision_count, 1);
    assert_eq!(report.max_abs_drift_samples, 20);
    assert_eq!(
        report.frame_collision_groups.get(&0),
        Some(&vec![1u64, 2u64])
    );
    assert!(!report.warnings.is_empty());
    Ok(())
}
