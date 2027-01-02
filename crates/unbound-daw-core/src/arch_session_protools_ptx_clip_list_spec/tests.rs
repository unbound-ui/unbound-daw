use super::{
    PtxAudioFileFormat, PtxAudioFileRef, PtxClipEntry, PtxClipKind, PtxClipListError,
    PtxClipListIndex, PtxFrameRate, PtxIntegrityIssue, PtxTimecode,
};

fn sample_file(
    id: u64,
    path: &str,
    rate: u32,
    channels: u16,
    total_frames: u64,
) -> PtxAudioFileRef {
    PtxAudioFileRef {
        file_id: id,
        relative_path: path.to_owned(),
        format: PtxAudioFileFormat::Bwf,
        sample_rate_hz: rate,
        bit_depth: 24,
        channels,
        total_frames,
        original_timecode: PtxTimecode::new(1, 0, 0, 0, 0),
        checksum_hex: None,
    }
}

fn sample_clip(id: u64, name: &str, file_id: u64, start: u64, end: u64) -> PtxClipEntry {
    PtxClipEntry {
        clip_id: id,
        name: name.to_owned(),
        file_id,
        kind: PtxClipKind::Subset,
        start_frame: start,
        end_frame: end,
        sync_point_offset_frames: 0,
        user_timecode_offset_samples: 0,
        channel_index: 0,
        is_online: true,
        gain_centi_db: 0,
    }
}

#[test]
fn timecode_drop_frame_validation_and_formatting() {
    let tc_valid = PtxTimecode::new(1, 10, 0, 0, 0);
    assert_eq!(
        tc_valid.format_smpte(PtxFrameRate::Fps2997Drop),
        Ok("01:10:00;00".to_owned())
    );

    let tc_invalid = PtxTimecode::new(1, 1, 0, 1, 0);
    assert!(matches!(
        tc_invalid.validate(PtxFrameRate::Fps2997Drop),
        Err(PtxClipListError::InvalidTimecode(_))
    ));

    let tc_ndf = PtxTimecode::new(0, 1, 0, 0, 0);
    assert_eq!(tc_ndf.to_total_frames(PtxFrameRate::Fps25), Ok(1500));
    assert_eq!(
        tc_ndf.format_smpte(PtxFrameRate::Fps25),
        Ok("00:01:00:00".to_owned())
    );
}

#[test]
fn timecode_drop_frame_total_frames_skips_two_per_non_tenth_minute() {
    let tc_before = PtxTimecode::new(0, 0, 59, 29, 0);
    let tc_after = PtxTimecode::new(0, 1, 0, 2, 0);
    let f_before = tc_before.to_total_frames(PtxFrameRate::Fps2997Drop);
    let f_after = tc_after.to_total_frames(PtxFrameRate::Fps2997Drop);
    assert_eq!(f_before, Ok(1799));
    assert_eq!(f_after, Ok(1800));
}

#[test]
fn register_and_index_lookup_with_clean_integrity() {
    let mut index = PtxClipListIndex::new(
        "混音工程".to_owned(),
        48_000,
        PtxFrameRate::Fps25,
        PtxTimecode::new(1, 0, 0, 0, 0),
    )
    .ok();
    assert!(index.is_some());
    if let Some(ref mut idx) = index {
        let mut f = sample_file(10, "Audio Files/Vocal_01.wav", 48_000, 2, 96_000);
        f.checksum_hex = Some("a1b2c3d4".to_owned());
        assert_eq!(idx.register_audio_file(f), Ok(()));
        assert_eq!(
            idx.register_clip(sample_clip(1, "Vocal_01", 10, 0, 48_000)),
            Ok(())
        );
        assert_eq!(
            idx.register_clip(sample_clip(2, "Vocal_01", 10, 48_000, 96_000)),
            Ok(())
        );

        assert_eq!(idx.clips_for_file(10).len(), 2);
        assert_eq!(idx.clips_by_name("Vocal_01").len(), 2);
        assert!(idx.unused_audio_file_ids().is_empty());

        let report = idx.validate_integrity();
        assert!(report.is_clean());
        assert!(!report.has_blocking_errors());
        assert_eq!(report.online_clips, 2);
        assert_eq!(report.offline_clips, 0);
    }
}

#[test]
fn timeline_offset_and_sync_point_computation() {
    let idx_opt = PtxClipListIndex::new(
        "影视对白".to_owned(),
        48_000,
        PtxFrameRate::Fps24,
        PtxTimecode::new(0, 0, 0, 0, 0),
    );
    assert!(idx_opt.is_ok());
    if let Ok(mut idx) = idx_opt {
        let mut f = sample_file(1, "Audio Files/DX_01.wav", 48_000, 1, 200_000);
        f.original_timecode = PtxTimecode::new(0, 0, 10, 0, 0);
        assert_eq!(idx.register_audio_file(f), Ok(()));

        let mut c = sample_clip(100, "DX_01-01", 1, 1000, 5000);
        c.sync_point_offset_frames = 500;
        c.user_timecode_offset_samples = -200;
        assert_eq!(idx.register_clip(c), Ok(()));

        assert_eq!(idx.compute_clip_timeline_sample(100), Ok(481_300));
        assert_eq!(
            idx.resolve_clip_range_with_offset(100),
            Ok((480_800, 484_800))
        );
    }
}

#[test]
fn integrity_detects_missing_file_bounds_channel_offline_unused_and_dup_checksum() {
    let idx_opt = PtxClipListIndex::new(
        "检查工程".to_owned(),
        48_000,
        PtxFrameRate::Fps25,
        PtxTimecode::zero(),
    );
    assert!(idx_opt.is_ok());
    if let Ok(mut idx) = idx_opt {
        let mut f1 = sample_file(1, "Audio Files/A.wav", 48_000, 1, 10_000);
        f1.checksum_hex = Some("deadbeef".to_owned());
        let mut f2 = sample_file(2, "Audio Files/B.wav", 44_100, 1, 10_000);
        f2.checksum_hex = Some("DEADBEEF".to_owned());
        assert_eq!(idx.register_audio_file(f1), Ok(()));
        assert_eq!(idx.register_audio_file(f2), Ok(()));

        let mut c_oob = sample_clip(1, "OOB", 1, 5_000, 12_000);
        c_oob.channel_index = 2;
        c_oob.is_online = false;
        assert_eq!(idx.register_clip(c_oob), Ok(()));

        let c_missing = sample_clip(2, "MissingRef", 99, 0, 100);
        assert_eq!(idx.register_clip(c_missing), Ok(()));

        let report = idx.validate_integrity();
        assert!(report.has_blocking_errors());
        assert_eq!(report.offline_clips, 1);
        assert!(report.issues.iter().any(|i| matches!(
            i,
            PtxIntegrityIssue::MissingAudioFile {
                clip_id: 2,
                file_id: 99
            }
        )));
        assert!(
            report
                .issues
                .iter()
                .any(|i| matches!(i, PtxIntegrityIssue::RangeOutOfBounds { clip_id: 1, .. }))
        );
        assert!(
            report
                .issues
                .iter()
                .any(|i| matches!(i, PtxIntegrityIssue::InvalidChannelIndex { clip_id: 1, .. }))
        );
        assert!(
            report
                .issues
                .iter()
                .any(|i| matches!(i, PtxIntegrityIssue::OfflineClip { clip_id: 1, .. }))
        );
        assert!(
            report
                .issues
                .iter()
                .any(|i| matches!(i, PtxIntegrityIssue::SampleRateMismatch { file_id: 2, .. }))
        );
        assert!(
            report
                .issues
                .iter()
                .any(|i| matches!(i, PtxIntegrityIssue::UnusedAudioFile { file_id: 2, .. }))
        );
        assert!(report.issues.iter().any(|i| matches!(
            i,
            PtxIntegrityIssue::DuplicateChecksum {
                file_id: 2,
                duplicate_of: 1,
                ..
            }
        )));
    }
}

#[test]
fn rejects_invalid_paths_and_supports_relink_and_remove() {
    let idx_opt = PtxClipListIndex::new(
        "路径测试".to_owned(),
        48_000,
        PtxFrameRate::Fps30,
        PtxTimecode::zero(),
    );
    assert!(idx_opt.is_ok());
    if let Ok(mut idx) = idx_opt {
        let abs_file = sample_file(1, "/abs/path.wav", 48_000, 1, 1000);
        assert!(matches!(
            idx.register_audio_file(abs_file),
            Err(PtxClipListError::InvalidRelativePath(_))
        ));
        let traversal = sample_file(2, "Audio Files/../secret.wav", 48_000, 1, 1000);
        assert!(matches!(
            idx.register_audio_file(traversal),
            Err(PtxClipListError::InvalidRelativePath(_))
        ));

        let ok_file = sample_file(3, "Audio Files/Kick.wav", 48_000, 1, 10_000);
        assert_eq!(idx.register_audio_file(ok_file), Ok(()));
        assert_eq!(
            idx.relink_audio_file_path(3, "Audio Files/Drums/Kick_v2.wav".to_owned()),
            Ok(())
        );
        assert_eq!(
            idx.audio_file(3).map(|f| f.relative_path.as_str()),
            Some("Audio Files/Drums/Kick_v2.wav")
        );

        assert_eq!(
            idx.register_clip(sample_clip(5, "Kick", 3, 0, 1000)),
            Ok(())
        );
        assert!(idx.remove_clip(5).is_ok());
        assert!(idx.clips_for_file(3).is_empty());
        assert!(idx.clips_by_name("Kick").is_empty());
    }
}

#[test]
fn negative_timeline_offset_detected_as_blocking_issue() {
    let idx_opt = PtxClipListIndex::new(
        "偏移测试".to_owned(),
        48_000,
        PtxFrameRate::Fps25,
        PtxTimecode::zero(),
    );
    assert!(idx_opt.is_ok());
    if let Ok(mut idx) = idx_opt {
        let mut f = sample_file(1, "Audio Files/Tone.wav", 48_000, 1, 10_000);
        f.original_timecode = PtxTimecode::zero();
        assert_eq!(idx.register_audio_file(f), Ok(()));

        let mut c = sample_clip(1, "Tone", 1, 100, 500);
        c.user_timecode_offset_samples = -500;
        assert_eq!(idx.register_clip(c), Ok(()));

        assert!(matches!(
            idx.compute_clip_timeline_sample(1),
            Err(PtxClipListError::TimelineOffsetUnderflow { .. })
        ));
        let report = idx.validate_integrity();
        assert!(report.issues.iter().any(|i| matches!(
            i,
            PtxIntegrityIssue::NegativeTimelineOffset { clip_id: 1, .. }
        )));
    }
}

#[test]
fn error_display_is_simplified_chinese() {
    let msg = PtxClipListError::EmptySessionName.to_string();
    assert!(msg.contains("工程名称"));
    let msg2 = PtxClipListError::ArithmeticOverflow.to_string();
    assert!(msg2.contains("溢出"));
}
