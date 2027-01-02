use super::*;

fn ch_set(channels: &[EdlAudioChannel]) -> BTreeSet<EdlAudioChannel> {
    channels.iter().copied().collect()
}

fn make_asset(
    clip_name: &str,
    reel: Option<&str>,
    start_tc: &str,
    duration_frames: u64,
    channels: &[EdlAudioChannel],
) -> MediaAssetSpec {
    MediaAssetSpec {
        clip_name: clip_name.to_string(),
        reel: reel.map(str::to_string),
        start_tc: Timecode::parse(start_tc).unwrap_or(Timecode {
            hours: 0,
            minutes: 0,
            seconds: 0,
            frames: 0,
            drop_frame: false,
        }),
        duration_frames,
        available_channels: ch_set(channels),
    }
}

#[test]
fn parses_cut_and_dissolve_events_with_clip_names() {
    let edl_text = "\
TITLE: DIALOGUE_CONFORM
FCM: NON-DROP FRAME

001  A001     A1        C        01:00:00:00 01:00:05:00 00:00:00:00 00:00:05:00
* FROM CLIP NAME: scene01_boom.wav

002  A002     A1A2      D    012 01:00:10:00 01:00:14:00 00:00:05:00 00:00:09:00
* FROM CLIP NAME: scene02_lav.wav
* COMMENT: keep sync
";
    let doc = match parse_cmx3600_edl(edl_text, EdlFrameRate::Fps25) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(doc.title.as_deref(), Some("DIALOGUE_CONFORM"));
    assert_eq!(doc.fcm, Some(FrameCodeMode::NonDropFrame));
    assert_eq!(doc.frame_rate, EdlFrameRate::Fps25);
    assert_eq!(doc.events.len(), 2);

    let ev1 = &doc.events[0];
    assert_eq!(ev1.event_number, 1);
    assert_eq!(ev1.reel, "A001");
    assert_eq!(ev1.audio_channels, ch_set(&[EdlAudioChannel::A1]));
    assert_eq!(ev1.edit_type, EdlEditType::Cut);
    assert_eq!(ev1.clip_name.as_deref(), Some("scene01_boom.wav"));

    let ev2 = &doc.events[1];
    assert_eq!(ev2.event_number, 2);
    assert_eq!(ev2.reel, "A002");
    assert_eq!(
        ev2.audio_channels,
        ch_set(&[EdlAudioChannel::A1, EdlAudioChannel::A2])
    );
    assert_eq!(
        ev2.edit_type,
        EdlEditType::Dissolve {
            duration_frames: 12
        }
    );
    assert_eq!(ev2.clip_name.as_deref(), Some("scene02_lav.wav"));
    assert_eq!(ev2.comments.len(), 1);
}

#[test]
fn drop_frame_2997_roundtrip_and_skip_validation() {
    let rate = EdlFrameRate::Fps2997Df;
    let samples = [
        "00:00:00;00",
        "00:00:59;29",
        "00:01:00;02",
        "00:09:59;29",
        "00:10:00;00",
        "01:00:00;00",
        "23:59:59;29",
    ];
    for raw in samples {
        let tc = match Timecode::parse(raw) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
        let frame = match tc.to_frame_index(rate) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
        let back = match Timecode::from_frame_index(frame, rate) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
        assert_eq!(back.to_string(), raw);
    }

    let invalid = match Timecode::parse("00:01:00;00") {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(matches!(
        invalid.to_frame_index(rate),
        Err(EdlError::InvalidTimecode { .. })
    ));
}

#[test]
fn drop_frame_5994_and_midnight_rollover_span() {
    let rate = EdlFrameRate::Fps5994Df;
    let start = match Timecode::parse("23:59:59;00") {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let end = match Timecode::parse("00:00:01;00") {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let (span, crossed) = match Timecode::span_frames(start, end, rate, true) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(crossed);
    assert_eq!(span, 120);

    let disallowed = Timecode::span_frames(start, end, rate, false);
    assert!(matches!(
        disallowed,
        Err(EdlError::MidnightRolloverDisallowed { .. })
    ));
}

#[test]
fn converts_between_df_and_ndf_timecodes() {
    let tc_df = match Timecode::parse("00:01:00;02") {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let tc_ndf = match tc_df.convert_rate(EdlFrameRate::Fps2997Df, EdlFrameRate::Fps2997Ndf) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(tc_ndf.to_string(), "00:01:00:00");
    assert!(!tc_ndf.drop_frame);
}

#[test]
fn detects_offline_overlap_duration_and_bounds_conflicts() {
    let edl_text = "\
TITLE: CONFORM_CHECK
FCM: NON-DROP FRAME

001  R001  A1    C  01:00:00:00 01:00:04:00 00:00:00:00 00:00:04:00
* FROM CLIP NAME: valid_a1.wav

002  R002  A1    C  01:00:00:00 01:00:03:00 00:00:02:00 00:00:05:00
* FROM CLIP NAME: valid_a1.wav

003  R003  A2    C  01:00:00:00 01:00:02:00 00:00:10:00 00:00:12:00
* FROM CLIP NAME: missing.wav

004  R004  A3    C  01:00:00:00 01:00:10:00 00:00:20:00 00:00:30:00
* FROM CLIP NAME: short_clip.wav

005  R005  A4    C  01:00:00:00 01:00:02:00 00:00:40:00 00:00:43:00
* FROM CLIP NAME: mismatch_clip.wav
";
    let doc = match parse_cmx3600_edl(edl_text, EdlFrameRate::Fps25) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let mut media = BTreeMap::new();
    media.insert(
        "valid_a1.wav".to_string(),
        make_asset(
            "valid_a1.wav",
            Some("R001"),
            "01:00:00:00",
            500,
            &[EdlAudioChannel::A1],
        ),
    );
    media.insert(
        "short_clip.wav".to_string(),
        make_asset(
            "short_clip.wav",
            Some("R004"),
            "01:00:00:00",
            100,
            &[EdlAudioChannel::A3],
        ),
    );
    media.insert(
        "mismatch_clip.wav".to_string(),
        make_asset(
            "mismatch_clip.wav",
            Some("R005"),
            "01:00:00:00",
            500,
            &[EdlAudioChannel::A4],
        ),
    );

    let report = match plan_audio_conform(&doc, &media, &ConformOptions::default()) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    assert_eq!(report.total_events, 5);
    assert_eq!(report.matched_events, 3);
    assert!(report.offline_clips.contains("missing.wav"));
    assert!(report.conflict_event_numbers.contains(&1));
    assert!(report.conflict_event_numbers.contains(&2));
    assert!(report.conflict_event_numbers.contains(&3));
    assert!(report.conflict_event_numbers.contains(&4));
    assert!(report.conflict_event_numbers.contains(&5));

    let kinds: BTreeSet<ConformIssueKind> = report.issues.iter().map(|i| i.kind).collect();
    assert!(kinds.contains(&ConformIssueKind::ChannelOverlapConflict));
    assert!(kinds.contains(&ConformIssueKind::OfflineMedia));
    assert!(kinds.contains(&ConformIssueKind::SourceRangeOutOfBounds));
    assert!(kinds.contains(&ConformIssueKind::DurationMismatch));
}

#[test]
fn rejects_invalid_channel_orphan_clip_and_empty_doc() {
    assert!(matches!(
        parse_cmx3600_edl("   ", EdlFrameRate::Fps24),
        Err(EdlError::EmptyDocument)
    ));
    assert!(matches!(
        parse_cmx3600_edl("* FROM CLIP NAME: orphan.wav", EdlFrameRate::Fps24),
        Err(EdlError::OrphanClipName { .. })
    ));
    let bad_ch = "001 R001 A5 C 00:00:00:00 00:00:01:00 00:00:00:00 00:00:01:00";
    assert!(matches!(
        parse_cmx3600_edl(bad_ch, EdlFrameRate::Fps24),
        Err(EdlError::InvalidChannelToken { .. })
    ));
}
