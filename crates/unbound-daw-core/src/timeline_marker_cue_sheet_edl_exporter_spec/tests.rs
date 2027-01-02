use super::{
    CueAudioFileFormat, CueSheetConfig, EdlConfig, EdlTrackChannel, ExportError, ExportFormat,
    MarkerColorTag, MarkerExportFilter, MarkerKind, Timecode, TimecodeFrameRate, TimelineMarker,
    artifacts_checksum_match, count_cue_tracks, count_edl_events, export_bundle,
    export_cmx3600_edl, export_cue_sheet, format_cue_index_time, sample_to_cd_frames,
};
use std::collections::BTreeSet;

fn make_marker(id: u64, name: &str, kind: MarkerKind, start_sample: u64) -> TimelineMarker {
    TimelineMarker {
        id,
        name: name.to_string(),
        comment: String::new(),
        kind,
        color: MarkerColorTag::Default,
        start_sample,
        duration_samples: 0,
        reel_name: String::new(),
        track_label: String::new(),
        performer: String::new(),
        isrc: String::new(),
        locked: false,
        tags: BTreeSet::new(),
    }
}

#[test]
fn timecode_non_drop_and_drop_frame_accuracy() {
    let tc_ndf = Timecode::from_total_frames(90_000, TimecodeFrameRate::Fps25);
    assert_eq!(
        tc_ndf.as_ref().map(Timecode::format_cmx3600),
        Ok("01:00:00:00".to_string())
    );

    let tc_df_min1 = Timecode::from_total_frames(1_800, TimecodeFrameRate::Fps2997Drop);
    assert_eq!(
        tc_df_min1.as_ref().map(Timecode::format_cmx3600),
        Ok("00:01:00;02".to_string())
    );

    let tc_df_min10 = Timecode::from_total_frames(17_982, TimecodeFrameRate::Fps2997Drop);
    assert_eq!(
        tc_df_min10.as_ref().map(Timecode::format_cmx3600),
        Ok("00:10:00;00".to_string())
    );

    let tc_df_5994 = Timecode::from_total_frames(3_600, TimecodeFrameRate::Fps5994Drop);
    assert_eq!(
        tc_df_5994.as_ref().map(Timecode::format_cmx3600),
        Ok("00:01:00;04".to_string())
    );
}

#[test]
fn cue_sheet_export_sorts_deterministically_and_escapes_quotes() {
    let mut m2 = make_marker(2, "副歌 \"爆发\"", MarkerKind::Section, 48_000 * 65);
    m2.isrc = "usrc17607839".to_string();
    m2.comment = "第二段\n加强鼓组".to_string();
    m2.performer = "客座乐手".to_string();

    let m1 = make_marker(1, "前奏", MarkerKind::Chapter, 0);

    let config = CueSheetConfig {
        album_title: "测试专辑".to_string(),
        album_performer: "主创乐队".to_string(),
        audio_file_name: "final_master.wav".to_string(),
        audio_file_format: CueAudioFileFormat::Wave,
        catalog_number: Some("1234567890123".to_string()),
        sample_rate: 48_000,
        ..CueSheetConfig::default()
    };

    let artifact_a = export_cue_sheet(
        &[m2.clone(), m1.clone()],
        &MarkerExportFilter::default(),
        &config,
    );
    let artifact_b = export_cue_sheet(&[m1, m2], &MarkerExportFilter::default(), &config);
    assert!(artifact_a.is_ok());
    assert!(artifact_b.is_ok());
    if let (Ok(a), Ok(b)) = (artifact_a, artifact_b) {
        assert!(artifacts_checksum_match(&a, &b));
        assert_eq!(a.manifest.format, ExportFormat::CueSheet);
        assert_eq!(a.manifest.exported_count, 2);
        assert_eq!(count_cue_tracks(&a.content), 2);
        assert!(a.content.contains("CATALOG 1234567890123"));
        assert!(a.content.contains("TITLE \"副歌 '爆发'\""));
        assert!(a.content.contains("ISRC USRC17607839"));
        assert!(a.content.contains("INDEX 01 00:00:00"));
        assert!(a.content.contains("INDEX 01 01:05:00"));
        assert!(a.content.contains("REM NOTE \"第二段 加强鼓组\""));
    }
}

#[test]
fn cmx3600_edl_export_sanitizes_reel_and_tracks() {
    let mut m1 = make_marker(10, "开场对白", MarkerKind::AdrLine, 48_000 * 10);
    m1.duration_samples = 48_000 * 4;
    m1.reel_name = "reel-01-extra-long".to_string();
    m1.comment = "保留呼吸声".to_string();
    m1.color = MarkerColorTag::Amber;

    let mut m2 = make_marker(20, "转场提示", MarkerKind::CutPoint, 48_000 * 20);
    m2.track_label = "a1".to_string();

    let config = EdlConfig {
        title: "第一集混音".to_string(),
        frame_rate: TimecodeFrameRate::Fps25,
        sample_rate: 48_000,
        start_timecode_frames: 90_000,
        default_reel: "ax".to_string(),
        track_channel: EdlTrackChannel::Audio12,
        ..EdlConfig::default()
    };

    let res = export_cmx3600_edl(&[m2, m1], &MarkerExportFilter::default(), &config);
    assert!(res.is_ok());
    if let Ok(artifact) = res {
        assert_eq!(artifact.manifest.format, ExportFormat::Cmx3600Edl);
        assert_eq!(artifact.manifest.exported_count, 2);
        assert_eq!(count_edl_events(&artifact.content), 2);
        assert!(artifact.content.contains("TITLE: 第一集混音"));
        assert!(artifact.content.contains("FCM: NON-DROP FRAME"));
        assert!(artifact.content.contains("001  REEL01EX AA   C"));
        assert!(
            artifact
                .content
                .contains("00:00:10:00 00:00:14:00 01:00:10:00 01:00:14:00")
        );
        assert!(artifact.content.contains("002  AX       A1   C"));
        assert!(artifact.content.contains("* FROM CLIP NAME: 开场对白"));
        assert!(
            artifact
                .content
                .contains("* COMMENT: [对白补录] 保留呼吸声")
        );
    }
}

#[test]
fn filter_rules_record_skipped_reasons_in_chinese() {
    let mut locked_cue = make_marker(1, "锁定提示", MarkerKind::Cue, 0);
    locked_cue.locked = true;

    let mut excluded_tag = make_marker(2, "临时草稿", MarkerKind::Cue, 48_000);
    excluded_tag.locked = true;
    excluded_tag.tags.insert("draft".to_string());

    let unlocked_note = make_marker(3, "未锁定备注", MarkerKind::Note, 48_000 * 2);
    let out_of_window = make_marker(4, "超窗提示", MarkerKind::Cue, 48_000 * 100);

    let mut include_kinds = BTreeSet::new();
    include_kinds.insert(MarkerKind::Cue);
    let mut exclude_tags = BTreeSet::new();
    exclude_tags.insert("draft".to_string());

    let filter = MarkerExportFilter {
        include_kinds,
        exclude_tags,
        only_locked: true,
        window_start_sample: Some(0),
        window_end_sample: Some(48_000 * 30),
    };

    let res = export_bundle(
        &[locked_cue, excluded_tag, unlocked_note, out_of_window],
        &filter,
        &CueSheetConfig::default(),
        &EdlConfig::default(),
    );
    assert!(res.is_ok());
    if let Ok(bundle) = res {
        assert_eq!(bundle.cue_sheet.manifest.exported_count, 1);
        assert_eq!(bundle.cue_sheet.manifest.skipped_count, 3);
        assert_eq!(bundle.cmx3600_edl.manifest.exported_count, 1);
        assert_eq!(bundle.cmx3600_edl.manifest.skipped_count, 3);
        assert_eq!(
            bundle
                .cue_sheet
                .manifest
                .skipped_reasons
                .get("命中排除标签"),
            Some(&1)
        );
    }
}

#[test]
fn validation_errors_are_simplified_chinese_and_accurate() {
    let m1 = make_marker(1, "首轨", MarkerKind::Cue, 0);
    let mut bad_isrc = m1.clone();
    bad_isrc.isrc = "INVALID".to_string();

    let err_isrc = export_cue_sheet(
        &[bad_isrc],
        &MarkerExportFilter::default(),
        &CueSheetConfig::default(),
    );
    assert_eq!(err_isrc, Err(ExportError::InvalidIsrc(1)));
    assert!(ExportError::InvalidIsrc(1).to_string().contains("ISRC"));

    let mut dup_a = m1.clone();
    dup_a.id = 7;
    let dup_b = dup_a.clone();
    let err_dup = export_cmx3600_edl(
        &[dup_a, dup_b],
        &MarkerExportFilter::default(),
        &EdlConfig::default(),
    );
    assert_eq!(err_dup, Err(ExportError::DuplicateMarkerId(7)));
    assert!(
        ExportError::DuplicateMarkerId(7)
            .to_string()
            .contains("重复的标记点编号")
    );

    let short_a = make_marker(1, "过短", MarkerKind::Cue, 0);
    let short_b = make_marker(2, "下一轨", MarkerKind::Cue, 48_000 * 2);
    let strict_cue = CueSheetConfig {
        enforce_min_track_duration_frames: true,
        ..CueSheetConfig::default()
    };
    let err_short = export_cue_sheet(
        &[short_a, short_b],
        &MarkerExportFilter::default(),
        &strict_cue,
    );
    assert_eq!(
        err_short,
        Err(ExportError::TrackTooShort {
            marker_id: 1,
            frames: 150
        })
    );

    let bad_cat = CueSheetConfig {
        catalog_number: Some("12345".to_string()),
        ..CueSheetConfig::default()
    };
    assert_eq!(
        export_cue_sheet(&[m1.clone()], &MarkerExportFilter::default(), &bad_cat),
        Err(ExportError::InvalidCatalogNumber)
    );

    let bad_window = MarkerExportFilter {
        window_start_sample: Some(1000),
        window_end_sample: Some(500),
        ..MarkerExportFilter::default()
    };
    assert_eq!(
        export_cmx3600_edl(&[m1], &bad_window, &EdlConfig::default()),
        Err(ExportError::InvalidWindowRange)
    );

    assert_eq!(
        sample_to_cd_frames(48_000, 0),
        Err(ExportError::InvalidSampleRate)
    );
    assert_eq!(
        format_cue_index_time(75 * 60 * 100),
        Err(ExportError::TimecodeHourLimitExceeded)
    );
}
