use super::{
    AuditSeverity, CdTimecode, CueAuditPolicy, CueFileEntry, CueFileType, CueSheet, CueTrack,
    CueTrackFlag, CueTrackMode, EdlAuditPolicy, EdlDocument, EdlEvent, EdlTrackChannel,
    EdlTransition, ExportSpecError, FcmMode, MarkerKind, SampleRoundingMode, SessionMarker,
    SmpteFrameRate, SmpteTimecode, convert_markers_to_cue_sheet, convert_markers_to_edl,
    fnv1a64_bytes, validate_catalog_number, validate_isrc_code,
};

fn make_cd_tc(minutes: u32, seconds: u8, frames: u8) -> CdTimecode {
    match CdTimecode::new(minutes, seconds, frames) {
        Ok(tc) => tc,
        Err(err) => {
            assert!(false, "创建 CD 时间码失败: {}", err);
            CdTimecode::zero()
        }
    }
}

fn make_smpte(
    hours: u8,
    minutes: u8,
    seconds: u8,
    frames: u8,
    rate: SmpteFrameRate,
) -> SmpteTimecode {
    match SmpteTimecode::new(hours, minutes, seconds, frames, rate) {
        Ok(tc) => tc,
        Err(err) => {
            assert!(false, "创建 SMPTE 时间码失败: {}", err);
            SmpteTimecode::zero(rate)
        }
    }
}

#[test]
fn cd_timecode_75fps_roundtrip_and_sampling() {
    let tc = make_cd_tc(12, 34, 56);
    let total = match tc.to_total_frames() {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "总帧数换算失败: {}", err);
            0
        }
    };
    assert_eq!(total, (12 * 60 + 34) * 75 + 56);
    assert_eq!(CdTimecode::from_total_frames(total), Ok(tc));
    assert_eq!(tc.format_mm_ss_ff(), "12:34:56");
    assert_eq!(CdTimecode::parse("12:34:56"), Ok(tc));

    let sample_at_2s = 44_100 * 2;
    assert_eq!(
        CdTimecode::from_sample(sample_at_2s, 44_100, SampleRoundingMode::Floor),
        Ok(make_cd_tc(0, 2, 0))
    );
    assert_eq!(
        CdTimecode::from_sample(44_100 * 65 + 588 * 10, 44_100, SampleRoundingMode::Nearest),
        Ok(make_cd_tc(1, 5, 10))
    );

    assert!(matches!(
        CdTimecode::new(0, 60, 0),
        Err(ExportSpecError::InvalidCdTimecode { .. })
    ));
    assert!(matches!(
        CdTimecode::new(0, 0, 75),
        Err(ExportSpecError::InvalidCdTimecode { .. })
    ));
    assert!(matches!(
        CdTimecode::from_sample(100, 0, SampleRoundingMode::Floor),
        Err(ExportSpecError::InvalidSampleRate { .. })
    ));
}

#[test]
fn cue_sheet_red_book_export_with_index_00_and_01() {
    let mut sheet = CueSheet::new(
        Some("测试母带专辑".to_string()),
        Some("独立音乐人".to_string()),
    );
    assert!(sheet.set_catalog("1234567890123").is_ok());
    assert!(sheet.add_rem("DATE", "2027").is_ok());

    let mut t1 = match CueTrack::new_audio(1, make_cd_tc(0, 2, 0)) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "创建音轨 1 失败: {}", err);
            return;
        }
    };
    assert!(t1.set_index(0, make_cd_tc(0, 0, 0)).is_ok());
    t1.title = Some("序曲".to_string());
    assert!(t1.set_isrc("CNABC2700001").is_ok());
    t1.flags.insert(CueTrackFlag::Pre);

    let mut t2 = match CueTrack::new_audio(2, make_cd_tc(0, 12, 0)) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "创建音轨 2 失败: {}", err);
            return;
        }
    };
    assert!(t2.set_index(0, make_cd_tc(0, 10, 0)).is_ok());
    t2.title = Some("主旋律".to_string());
    assert!(t2.set_isrc("CNABC2700002").is_ok());

    sheet.files.push(CueFileEntry {
        file_name: "master.wav".to_string(),
        file_type: CueFileType::Wave,
        tracks: vec![t1, t2],
    });

    let policy = CueAuditPolicy::default();
    let report = sheet.audit(&policy);
    assert!(report.is_valid());
    assert_eq!(report.warning_count(), 0);

    let exported = match sheet.export_cue_sheet(&policy) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "导出 CUE 失败: {}", err);
            return;
        }
    };
    assert!(exported.contains("CATALOG 1234567890123\n"));
    assert!(exported.contains("REM DATE 2027\n"));
    assert!(exported.contains("FILE \"master.wav\" WAVE\n"));
    assert!(exported.contains("  TRACK 01 AUDIO\n"));
    assert!(exported.contains("    INDEX 00 00:00:00\n"));
    assert!(exported.contains("    INDEX 01 00:02:00\n"));
    assert!(exported.contains("    INDEX 00 00:10:00\n"));
    assert!(exported.contains("    INDEX 01 00:12:00\n"));
    assert_eq!(report.checksum_fnv1a64, fnv1a64_bytes(exported.as_bytes()));
}

#[test]
fn cue_sheet_audit_detects_red_book_violations() {
    let mut sheet = CueSheet::new(Some("Bad\"Title".to_string()), None);
    sheet.catalog = Some("12345".to_string());

    let mut t1 = match CueTrack::new_audio(1, make_cd_tc(0, 1, 0)) {
        Ok(t) => t,
        Err(_) => return,
    };
    assert!(t1.set_index(0, make_cd_tc(0, 0, 0)).is_ok());
    t1.isrc = Some("BAD-ISRC".to_string());
    t1.mode = CueTrackMode::Mode1Bytes2352;

    let t3 = match CueTrack::new_audio(3, make_cd_tc(0, 3, 0)) {
        Ok(t) => t,
        Err(_) => return,
    };

    let mut t4 = match CueTrack::new_audio(4, make_cd_tc(0, 10, 0)) {
        Ok(t) => t,
        Err(_) => return,
    };
    t4.indices.clear();

    sheet.files.push(CueFileEntry {
        file_name: "disc.wav".to_string(),
        file_type: CueFileType::Wave,
        tracks: vec![t1, t3, t4],
    });

    let report = sheet.audit(&CueAuditPolicy::default());
    assert!(!report.is_valid());
    assert!(report.issues.iter().any(|i| i.code == "CUE_TITLE_INVALID"));
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == "CUE_CATALOG_INVALID")
    );
    assert!(report.issues.iter().any(|i| i.code == "CUE_ISRC_INVALID"));
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == "CUE_INDEX01_MISSING")
    );
    assert!(report.issues.iter().any(|i| i.code == "CUE_TRACK_GAP"));
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == "CUE_INITIAL_PREGAP_SHORT")
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == "CUE_TRACK_TOO_SHORT")
    );
    assert!(report.issues.iter().any(|i| i.code == "CUE_NON_AUDIO_MODE"));
    assert!(validate_catalog_number("9999999999999").is_ok());
    assert!(validate_isrc_code("USRC17607839").is_ok());
    assert!(sheet.export_cue_sheet(&CueAuditPolicy::default()).is_err());
}

#[test]
fn smpte_drop_frame_2997_and_5994_validation() {
    let rate_df = SmpteFrameRate::Fps2997Drop;
    assert!(matches!(
        SmpteTimecode::new(0, 1, 0, 0, rate_df),
        Err(ExportSpecError::InvalidSmpteTimecode { .. })
    ));
    assert!(matches!(
        SmpteTimecode::new(0, 1, 0, 1, rate_df),
        Err(ExportSpecError::InvalidSmpteTimecode { .. })
    ));
    assert!(SmpteTimecode::new(0, 1, 0, 2, rate_df).is_ok());
    assert!(SmpteTimecode::new(0, 10, 0, 0, rate_df).is_ok());

    let tc_min1 = make_smpte(0, 1, 0, 2, rate_df);
    let f = match tc_min1.to_total_frames(rate_df) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(f, 1_800);
    assert_eq!(SmpteTimecode::from_total_frames(f, rate_df), Ok(tc_min1));
    assert_eq!(tc_min1.format_smpte(), "00:01:00;02");
    assert_eq!(SmpteTimecode::parse("00:01:00;02", rate_df), Ok(tc_min1));
    assert!(matches!(
        SmpteTimecode::parse("00:01:00:02", rate_df),
        Err(ExportSpecError::FcmMismatch { .. })
    ));

    let rate_5994_df = SmpteFrameRate::Fps5994Drop;
    assert!(SmpteTimecode::new(0, 2, 0, 3, rate_5994_df).is_err());
    assert!(SmpteTimecode::new(0, 2, 0, 4, rate_5994_df).is_ok());
    assert_eq!(rate_df.frames_per_hour_exact(), 107_892);
}

#[test]
fn cmx3600_edl_export_and_audit_lifecycle() {
    let rate = SmpteFrameRate::Fps25;
    let mut doc = EdlDocument::new("混合工程剪辑表", rate);
    doc.events.push(EdlEvent {
        event_number: 1,
        reel_name: "REEL001".to_string(),
        channel: EdlTrackChannel::VideoAndAudio12,
        transition: EdlTransition::Cut,
        source_in: make_smpte(0, 0, 0, 0, rate),
        source_out: make_smpte(0, 0, 10, 0, rate),
        record_in: make_smpte(1, 0, 0, 0, rate),
        record_out: make_smpte(1, 0, 10, 0, rate),
        from_clip_name: Some("开场镜头".to_string()),
        source_file: Some("scene01.mov".to_string()),
        speed_fps_millis: None,
        comments: vec!["同期声直出".to_string()],
    });
    doc.events.push(EdlEvent {
        event_number: 2,
        reel_name: "REEL002".to_string(),
        channel: EdlTrackChannel::VideoAndAudio12,
        transition: EdlTransition::Dissolve {
            duration_frames: 25,
        },
        source_in: make_smpte(0, 0, 0, 0, rate),
        source_out: make_smpte(0, 0, 5, 0, rate),
        record_in: make_smpte(1, 0, 9, 0, rate),
        record_out: make_smpte(1, 0, 14, 0, rate),
        from_clip_name: Some("叠化镜头".to_string()),
        source_file: None,
        speed_fps_millis: None,
        comments: Vec::new(),
    });
    doc.events.push(EdlEvent {
        event_number: 3,
        reel_name: "REEL003".to_string(),
        channel: EdlTrackChannel::VideoAndAudio12,
        transition: EdlTransition::Wipe {
            code: 1,
            duration_frames: 15,
        },
        source_in: make_smpte(0, 0, 2, 0, rate),
        source_out: make_smpte(0, 0, 7, 0, rate),
        record_in: make_smpte(1, 0, 13, 10, rate),
        record_out: make_smpte(1, 0, 18, 10, rate),
        from_clip_name: Some("划像镜头".to_string()),
        source_file: None,
        speed_fps_millis: None,
        comments: Vec::new(),
    });

    let policy = EdlAuditPolicy::default();
    let report = doc.audit(&policy);
    assert!(report.is_valid());
    assert_eq!(report.error_count(), 0);

    let text = match doc.export_cmx3600_edl(&policy) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "导出 CMX3600 EDL 失败: {}", err);
            return;
        }
    };
    assert!(text.contains("TITLE: 混合工程剪辑表\n"));
    assert!(text.contains("FCM: NON-DROP FRAME\n"));
    assert!(text.contains(
        "001  REEL001  AA/V  C         00:00:00:00 00:00:10:00 01:00:00:00 01:00:10:00\n"
    ));
    assert!(text.contains(
        "002  REEL002  AA/V  D    025  00:00:00:00 00:00:05:00 01:00:09:00 01:00:14:00\n"
    ));
    assert!(text.contains(
        "003  REEL003  AA/V  W001 015  00:00:02:00 00:00:07:00 01:00:13:10 01:00:18:10\n"
    ));
    assert!(text.contains("* FROM CLIP NAME: 开场镜头\n"));
    assert!(text.contains("* SOURCE FILE: scene01.mov\n"));
    assert!(text.contains("* 同期声直出\n"));
}

#[test]
fn cmx3600_edl_audit_catches_errors() {
    let rate = SmpteFrameRate::Fps25;
    let mut doc = EdlDocument::new("异常剪辑表", rate);
    doc.fcm = FcmMode::DropFrame;
    doc.events.push(EdlEvent {
        event_number: 1,
        reel_name: "TOOLONGREEL".to_string(),
        channel: EdlTrackChannel::Video,
        transition: EdlTransition::Wipe {
            code: 0,
            duration_frames: 0,
        },
        source_in: make_smpte(0, 0, 10, 0, rate),
        source_out: make_smpte(0, 0, 5, 0, rate),
        record_in: make_smpte(0, 0, 0, 0, rate),
        record_out: make_smpte(0, 0, 5, 0, rate),
        from_clip_name: None,
        source_file: None,
        speed_fps_millis: None,
        comments: Vec::new(),
    });
    doc.events.push(EdlEvent {
        event_number: 1,
        reel_name: "bad-rl".to_string(),
        channel: EdlTrackChannel::Video,
        transition: EdlTransition::Cut,
        source_in: make_smpte(0, 0, 0, 0, rate),
        source_out: make_smpte(0, 0, 4, 0, rate),
        record_in: make_smpte(0, 0, 3, 0, rate),
        record_out: make_smpte(0, 0, 8, 0, rate),
        from_clip_name: None,
        source_file: None,
        speed_fps_millis: None,
        comments: Vec::new(),
    });

    let report = doc.audit(&EdlAuditPolicy::default());
    assert!(!report.is_valid());
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.severity == AuditSeverity::Error)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == "EDL_HEADER_FCM_MISMATCH")
    );
    assert!(report.issues.iter().any(|i| i.code == "EDL_REEL_TOO_LONG"));
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == "EDL_EVENT_NUMBER_DUPLICATE")
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == "EDL_REEL_CHARS_INVALID")
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == "EDL_SOURCE_RANGE_INVALID")
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == "EDL_DURATION_MISMATCH")
    );
    assert!(report.issues.iter().any(|i| i.code == "EDL_RECORD_OVERLAP"));
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == "EDL_WIPE_CODE_INVALID")
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == "EDL_TRANSITION_ZERO")
    );
    assert!(doc.export_cmx3600_edl(&EdlAuditPolicy::default()).is_err());
}

#[test]
fn session_markers_convert_to_both_cue_and_edl() {
    let sr = 44_100;
    let markers = vec![
        SessionMarker {
            id: "m1".to_string(),
            kind: MarkerKind::CdTrackStart,
            name: "第一乐章".to_string(),
            start_sample: sr * 2,
            end_sample: None,
            pregap_samples: Some(sr * 2),
            performer: None,
            isrc: Some("CNXYZ2700001".to_string()),
            reel_name: Some("MSTR01".to_string()),
            channel: Some(EdlTrackChannel::Audio12),
            transition: Some(EdlTransition::Cut),
            comments: vec!["母带起点".to_string()],
        },
        SessionMarker {
            id: "m2".to_string(),
            kind: MarkerKind::CdTrackStart,
            name: "第二乐章".to_string(),
            start_sample: sr * 12,
            end_sample: None,
            pregap_samples: Some(sr),
            performer: Some("嘉宾乐手".to_string()),
            isrc: Some("CNXYZ2700002".to_string()),
            reel_name: Some("MSTR02".to_string()),
            channel: Some(EdlTrackChannel::Audio12),
            transition: Some(EdlTransition::Cut),
            comments: Vec::new(),
        },
    ];

    let cue = match convert_markers_to_cue_sheet(
        "交响专辑",
        "交响乐团",
        "symphony.wav",
        CueFileType::Wave,
        sr as u32,
        SampleRoundingMode::Nearest,
        &markers,
    ) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "转换 CUE 失败: {}", err);
            return;
        }
    };
    let cue_text = match cue.export_cue_sheet(&CueAuditPolicy::default()) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "导出 CUE 失败: {}", err);
            return;
        }
    };
    assert!(cue_text.contains("INDEX 00 00:00:00"));
    assert!(cue_text.contains("INDEX 01 00:02:00"));
    assert!(cue_text.contains("INDEX 00 00:11:00"));
    assert!(cue_text.contains("INDEX 01 00:12:00"));

    let edl = match convert_markers_to_edl(
        "交响专辑 EDL",
        sr as u32,
        SmpteFrameRate::Fps25,
        sr * 25,
        SampleRoundingMode::Nearest,
        &markers,
    ) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "转换 EDL 失败: {}", err);
            return;
        }
    };
    let edl_text = match edl.export_cmx3600_edl(&EdlAuditPolicy::default()) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "导出 EDL 失败: {}", err);
            return;
        }
    };
    assert!(
        edl_text.contains(
            "001  MSTR01   AA    C         00:00:02:00 00:00:12:00 00:00:02:00 00:00:12:00"
        )
    );
    assert!(
        edl_text.contains(
            "002  MSTR02   AA    C         00:00:12:00 00:00:25:00 00:00:12:00 00:00:25:00"
        )
    );
}
