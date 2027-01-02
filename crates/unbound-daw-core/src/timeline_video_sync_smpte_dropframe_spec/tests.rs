use super::*;

#[test]
fn metadata_and_constants_match_smpte_2997_df() {
    assert_eq!(spec_version(), 1);
    assert_eq!(spec_key(), "timeline_video_sync_smpte_dropframe_spec_v1");
    assert_eq!(frames_per_ten_minutes_df(), 17_982);
    assert_eq!(frames_per_hour_df(), 107_892);
    assert_eq!(frames_per_day_df(), 2_589_408);
    assert_eq!(frames_per_day_ndf(), 2_592_000);
    assert_eq!(DropFrameMode::DropFrame2997.separator(), ';');
    assert_eq!(DropFrameMode::NonDropFrame30.separator(), ':');
    assert_eq!(DropFrameMode::DropFrame2997.label_zh(), "29.97 丢帧");
    assert_eq!(DropFrameMode::NonDropFrame30.label_zh(), "30 非丢帧");
}

#[test]
fn minute_boundaries_skip_00_and_01_except_tenth_minute() -> Result<(), DropFrameError> {
    let f_59_29 = SmpteTimecode::from_frame_index_df(1_799)?;
    assert_eq!(f_59_29.format_canonical(), "00:00:59;29");

    let f_01_02 = SmpteTimecode::from_frame_index_df(1_800)?;
    assert_eq!(f_01_02.format_canonical(), "00:01:00;02");

    let f_09_59_29 = SmpteTimecode::from_frame_index_df(17_981)?;
    assert_eq!(f_09_59_29.format_canonical(), "00:09:59;29");

    let f_10_00_00 = SmpteTimecode::from_frame_index_df(17_982)?;
    assert_eq!(f_10_00_00.format_canonical(), "00:10:00;00");

    let f_10_00_01 = SmpteTimecode::from_frame_index_df(17_983)?;
    assert_eq!(f_10_00_01.format_canonical(), "00:10:00;01");

    let f_10_00_02 = SmpteTimecode::from_frame_index_df(17_984)?;
    assert_eq!(f_10_00_02.format_canonical(), "00:10:00;02");

    let f_one_hour = SmpteTimecode::from_frame_index_df(frames_per_hour_df())?;
    assert_eq!(f_one_hour.format_canonical(), "01:00:00;00");

    let f_last = SmpteTimecode::from_frame_index_df(frames_per_day_df() - 1)?;
    assert_eq!(f_last.format_canonical(), "23:59:59;29");
    Ok(())
}

#[test]
fn dropped_labels_are_rejected_with_chinese_error() {
    let err = SmpteTimecode::new_df(0, 1, 0, 0);
    assert!(matches!(
        err,
        Err(DropFrameError::DroppedTimecodeLabel { .. })
    ));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("非法丢帧时间码标签"));
        assert!(msg.contains("00:01:00;00"));
    }

    let err_01 = SmpteTimecode::new_df(1, 23, 0, 1);
    assert!(matches!(
        err_01,
        Err(DropFrameError::DroppedTimecodeLabel { .. })
    ));

    assert!(SmpteTimecode::new_df(0, 0, 0, 0).is_ok());
    assert!(SmpteTimecode::new_df(0, 10, 0, 1).is_ok());
    assert!(SmpteTimecode::new_df(2, 50, 0, 0).is_ok());
    assert!(SmpteTimecode::new_ndf(0, 1, 0, 0).is_ok());
}

#[test]
fn parse_format_and_mode_conversion_roundtrip() -> Result<(), DropFrameError> {
    let parsed_df = SmpteTimecode::parse_with_mode("01:12:34;29", DropFrameMode::DropFrame2997)?;
    assert_eq!(parsed_df.format_canonical(), "01:12:34;29");
    let frame = parsed_df.to_frame_index()?;
    let rebuilt = SmpteTimecode::from_frame_index_df(frame)?;
    assert_eq!(parsed_df, rebuilt);

    let ndf = parsed_df.convert_mode(DropFrameMode::NonDropFrame30)?;
    assert_eq!(ndf.mode, DropFrameMode::NonDropFrame30);
    assert_eq!(ndf.to_frame_index()?, frame);
    assert_eq!(ndf.convert_mode(DropFrameMode::DropFrame2997)?, parsed_df);

    let mismatch = SmpteTimecode::parse_with_mode("00:05:00:00", DropFrameMode::DropFrame2997);
    assert!(matches!(
        mismatch,
        Err(DropFrameError::SeparatorModeMismatch {
            expected: ';',
            actual: ':'
        })
    ));

    let bad = SmpteTimecode::parse_strict("00-00-00;00");
    assert!(matches!(
        bad,
        Err(DropFrameError::InvalidTimecodeFormat { .. })
    ));
    Ok(())
}

#[test]
fn full_first_hour_roundtrip_is_bijective() -> Result<(), DropFrameError> {
    let mut prev = 0u64;
    for frame in 0..frames_per_hour_df() {
        let tc = SmpteTimecode::from_frame_index_df(frame)?;
        let back = tc.to_frame_index()?;
        assert_eq!(back, frame);
        if frame > 0 {
            assert_eq!(back, prev + 1);
        }
        prev = back;
    }
    Ok(())
}

#[test]
fn advance_diff_and_bounds_checks() -> Result<(), DropFrameError> {
    let tc = SmpteTimecode::new_df(0, 0, 59, 29)?;
    let next = tc.advance_frames(1)?;
    assert_eq!(next.format_canonical(), "00:01:00;02");
    assert_eq!(next.diff_frames(&tc)?, 1);

    let back = next.advance_frames(-1)?;
    assert_eq!(back, tc);

    let underflow = SmpteTimecode::new_df(0, 0, 0, 0)?.advance_frames(-1);
    assert_eq!(underflow, Err(DropFrameError::ArithmeticUnderflow));

    let overflow = SmpteTimecode::from_frame_index_df(frames_per_day_df());
    assert!(matches!(
        overflow,
        Err(DropFrameError::FrameIndexOutOfRange { .. })
    ));
    Ok(())
}

#[test]
fn sample_alignment_and_drift_metrics_are_exact() -> Result<(), DropFrameError> {
    assert_eq!(dropped_frames_through_minute(1)?, 2);
    assert_eq!(dropped_frames_through_minute(10)?, 18);
    assert_eq!(dropped_frames_through_minute(60)?, 108);

    let sample_48k = frame_index_to_sample_round(1_000, 48_000)?;
    assert_eq!(sample_48k, 1_601_600);
    assert_eq!(sample_to_frame_index_round(sample_48k, 48_000)?, 1_000);

    let floor_s = frame_index_to_sample_floor(30, 48_000)?;
    assert_eq!(floor_s, 48_048);
    assert_eq!(sample_to_frame_index_floor(floor_s, 48_000)?, 30);

    let dur_ms = real_duration_ms(frames_per_hour_df())?;
    assert!((3_599_900..=3_600_100).contains(&dur_ms));
    let drift_ms = ndf_vs_df_drift_ms(frames_per_hour_df())?;
    assert!((3_590..=3_610).contains(&drift_ms));

    assert_eq!(
        frame_index_to_sample_round(10, 0),
        Err(DropFrameError::InvalidSampleRate { sample_rate_hz: 0 })
    );
    Ok(())
}

#[test]
fn sync_validator_audits_tolerance_and_remaps_rate() -> Result<(), DropFrameError> {
    let offset = 107_892;
    let mut validator = DropFrameSyncValidator::new(48_000, 2, offset)?;

    let tc_a = SmpteTimecode::new_df(1, 0, 0, 0)?;
    let tc_b = SmpteTimecode::new_df(1, 1, 0, 2)?;
    let expected_b = validator.expected_sample_for(&tc_b)?;

    validator.register_marker(SyncMarkerRecord {
        marker_id: 1,
        label: "片头对齐点".to_owned(),
        timecode: tc_a,
        audio_sample: 0,
    })?;
    validator.register_marker(SyncMarkerRecord {
        marker_id: 2,
        label: "第一分钟切点".to_owned(),
        timecode: tc_b,
        audio_sample: expected_b + 5,
    })?;

    assert_eq!(validator.marker_count(), 2);
    assert_eq!(validator.sample_rate_hz(), 48_000);
    assert_eq!(validator.max_drift_samples(), 2);
    assert_eq!(validator.start_offset_frames(), offset);
    assert!(validator.verify_minute_boundary_skip(1, 1)?);
    assert!(validator.verify_minute_boundary_skip(1, 10)?);
    assert_eq!(validator.verified_minutes().len(), 2);

    let report = validator.audit_all()?;
    assert_eq!(report.checked_count, 2);
    assert_eq!(report.aligned_count, 1);
    assert!(report.out_of_tolerance_ids.contains(&2));
    assert_eq!(report.max_abs_drift_samples, 5);
    assert_eq!(
        report.issues.get(&2).map(|issue| issue.delta_samples),
        Some(5)
    );

    let dup = validator.register_marker(SyncMarkerRecord {
        marker_id: 1,
        label: "重复".to_owned(),
        timecode: tc_a,
        audio_sample: 0,
    });
    assert_eq!(dup, Err(DropFrameError::DuplicateMarkerId { marker_id: 1 }));

    let remapped = validator.remap_to_sample_rate(96_000)?;
    let remapped_report = remapped.audit_all()?;
    assert_eq!(remapped_report.aligned_count, 2);
    assert!(remapped_report.out_of_tolerance_ids.is_empty());

    let removed = validator.remove_marker(2)?;
    assert_eq!(removed.marker_id, 2);
    assert_eq!(
        validator.remove_marker(999),
        Err(DropFrameError::MarkerNotFound { marker_id: 999 })
    );
    Ok(())
}
