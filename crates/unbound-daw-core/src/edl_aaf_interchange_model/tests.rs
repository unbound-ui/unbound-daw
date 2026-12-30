use std::collections::{BTreeMap, BTreeSet};

use crate::edl_aaf_interchange_model::{
    ConformChangeKind, EDL_AAF_SCHEMA_KEY, EditEventNumber, FoleyLayerKind, FoleyLayerMarker,
    FoleyMarkerId, InterchangeDocument, InterchangeEditEvent, InterchangeError, InterchangeFormat,
    MAX_FOLEY_MARKERS, MAX_INTERCHANGE_EVENTS, TrackLaneKind, TransitionKind, compute_conform_diff,
    decode_aaf_manifest_json, encode_aaf_manifest_json, export_cmx3600_edl, parse_cmx3600_edl,
};

fn make_event(
    no: u32,
    reel: &str,
    lane: TrackLaneKind,
    channel_mask: u16,
    transition: TransitionKind,
    src_in: u64,
    src_out: u64,
    rec_in: u64,
    rec_out: u64,
    clip_name: &str,
) -> InterchangeEditEvent {
    InterchangeEditEvent {
        event_no: EditEventNumber(no),
        reel: reel.to_string(),
        lane,
        channel_mask,
        transition,
        src_in_frames: src_in,
        src_out_frames: src_out,
        rec_in_frames: rec_in,
        rec_out_frames: rec_out,
        clip_name: clip_name.to_string(),
        comment: String::new(),
    }
}

fn make_sample_doc() -> InterchangeDocument {
    let mut events = BTreeMap::new();
    events.insert(
        EditEventNumber(1),
        make_event(
            1,
            "REEL001",
            TrackLaneKind::Video,
            1,
            TransitionKind::Cut,
            0,
            48,
            86400,
            86448,
            "SCENE_01_A",
        ),
    );
    events.insert(
        EditEventNumber(2),
        make_event(
            2,
            "REEL002",
            TrackLaneKind::Adr,
            3,
            TransitionKind::Dissolve {
                duration_frames: 12,
            },
            100,
            220,
            86448,
            86568,
            "ADR_HERO_01",
        ),
    );
    events.insert(
        EditEventNumber(3),
        make_event(
            3,
            "REEL003",
            TrackLaneKind::Foley,
            4,
            TransitionKind::Wipe {
                code: 5,
                duration_frames: 8,
            },
            24,
            96,
            86568,
            86640,
            "FOLEY_STEPS_01",
        ),
    );

    let mut foley_markers = BTreeMap::new();
    foley_markers.insert(
        FoleyMarkerId(101),
        FoleyLayerMarker {
            marker_id: FoleyMarkerId(101),
            rec_frame: 86410,
            duration_frames: 16,
            layer: FoleyLayerKind::Footsteps,
            ucs_category: "FOOT_HEEL_CONCRETE".to_string(),
            label: "主角进门脚步".to_string(),
            confirmed: true,
        },
    );
    foley_markers.insert(
        FoleyMarkerId(102),
        FoleyLayerMarker {
            marker_id: FoleyMarkerId(102),
            rec_frame: 86500,
            duration_frames: 24,
            layer: FoleyLayerKind::Props,
            ucs_category: "DOOR_WOOD_CLOSE".to_string(),
            label: "木门关闭".to_string(),
            confirmed: false,
        },
    );

    let mut source_reels = BTreeSet::new();
    source_reels.insert("REEL001".to_string());
    source_reels.insert("REEL002".to_string());
    source_reels.insert("REEL003".to_string());

    InterchangeDocument {
        schema_key: EDL_AAF_SCHEMA_KEY.to_string(),
        format: InterchangeFormat::Cmx3600Edl,
        title: "REEL_LOCK_V1".to_string(),
        drop_frame: false,
        fps_num: 24,
        fps_den: 1,
        events,
        foley_markers,
        source_reels,
    }
}

#[test]
fn test_parse_basic_cmx3600_edl() -> Result<(), InterchangeError> {
    let input = "\
TITLE: TEST_SEQ
FCM: NON-DROP FRAME

001  AX       V     C        00:00:00:00 00:00:02:00 01:00:00:00 01:00:02:00
* FROM CLIP NAME: OPENING_SHOT
* COMMENT: 第一镜锁画
";
    let doc = parse_cmx3600_edl(input, 24, 1)?;
    assert_eq!(doc.title, "TEST_SEQ");
    assert!(!doc.drop_frame);
    assert_eq!(doc.events.len(), 1);
    assert!(doc.source_reels.contains("AX"));
    let ev = doc.events.get(&EditEventNumber(1));
    assert!(ev.is_some());
    if let Some(e) = ev {
        assert_eq!(e.reel, "AX");
        assert_eq!(e.lane, TrackLaneKind::Video);
        assert_eq!(e.src_in_frames, 0);
        assert_eq!(e.src_out_frames, 48);
        assert_eq!(e.rec_in_frames, 86400);
        assert_eq!(e.rec_out_frames, 86448);
        assert_eq!(e.clip_name, "OPENING_SHOT");
        assert_eq!(e.comment, "第一镜锁画");
    }
    Ok(())
}

#[test]
fn test_edl_roundtrip_consistency() -> Result<(), InterchangeError> {
    let original = make_sample_doc();
    let exported = export_cmx3600_edl(&original)?;
    let reparsed = parse_cmx3600_edl(&exported, original.fps_num, original.fps_den)?;
    assert_eq!(reparsed.events.len(), original.events.len());
    assert_eq!(reparsed.source_reels, original.source_reels);
    assert_eq!(reparsed.title, original.title);
    assert_eq!(reparsed.events, original.events);
    assert_eq!(reparsed.foley_markers, original.foley_markers);
    Ok(())
}

#[test]
fn test_drop_frame_edl_roundtrip() -> Result<(), InterchangeError> {
    let input = "\
TITLE: DF_REEL
FCM: DROP FRAME

001  REEL01   A     C        00:00:01;00 00:00:03;15 01:00:00;00 01:00:02;15
* FROM CLIP NAME: DIALOGUE_01
";
    let doc = parse_cmx3600_edl(input, 30000, 1001)?;
    assert!(doc.drop_frame);
    let exported = export_cmx3600_edl(&doc)?;
    assert!(exported.contains("FCM: DROP FRAME"));
    assert!(exported.contains(';'));
    let reparsed = parse_cmx3600_edl(&exported, 30000, 1001)?;
    assert!(reparsed.drop_frame);
    assert_eq!(reparsed.events, doc.events);
    Ok(())
}

#[test]
fn test_track_codes_and_transitions_roundtrip() -> Result<(), InterchangeError> {
    let input = "\
TITLE: TRACKS
FCM: NON-DROP FRAME

001  R1       V     C        00:00:00:00 00:00:01:00 00:00:00:00 00:00:01:00
002  R2       AA    D    010 00:00:00:00 00:00:02:00 00:00:01:00 00:00:03:00
003  R3       A3    W007 005 00:00:00:00 00:00:01:00 00:00:03:00 00:00:04:00
";
    let doc = parse_cmx3600_edl(input, 25, 1)?;
    assert_eq!(doc.events.len(), 3);
    if let Some(ev2) = doc.events.get(&EditEventNumber(2)) {
        assert_eq!(ev2.channel_mask, 0b0011);
        assert_eq!(
            ev2.transition,
            TransitionKind::Dissolve {
                duration_frames: 10
            }
        );
    } else {
        return Err(InterchangeError::Codec("缺少事件 2".to_string()));
    }
    if let Some(ev3) = doc.events.get(&EditEventNumber(3)) {
        assert_eq!(ev3.channel_mask, 0b0100);
        assert_eq!(
            ev3.transition,
            TransitionKind::Wipe {
                code: 7,
                duration_frames: 5
            }
        );
    } else {
        return Err(InterchangeError::Codec("缺少事件 3".to_string()));
    }
    let exported = export_cmx3600_edl(&doc)?;
    let reparsed = parse_cmx3600_edl(&exported, 25, 1)?;
    assert_eq!(reparsed.events, doc.events);
    Ok(())
}

#[test]
fn test_foley_markers_roundtrip_all_layers() -> Result<(), InterchangeError> {
    let mut doc = make_sample_doc();
    doc.foley_markers.insert(
        FoleyMarkerId(103),
        FoleyLayerMarker {
            marker_id: FoleyMarkerId(103),
            rec_frame: 86520,
            duration_frames: 8,
            layer: FoleyLayerKind::Cloth,
            ucs_category: "CLOTH_JACKET".to_string(),
            label: "外套摩擦".to_string(),
            confirmed: true,
        },
    );
    doc.foley_markers.insert(
        FoleyMarkerId(104),
        FoleyLayerMarker {
            marker_id: FoleyMarkerId(104),
            rec_frame: 86540,
            duration_frames: 4,
            layer: FoleyLayerKind::Impacts,
            ucs_category: "IMP_TABLE".to_string(),
            label: "拍桌".to_string(),
            confirmed: true,
        },
    );
    doc.foley_markers.insert(
        FoleyMarkerId(105),
        FoleyLayerMarker {
            marker_id: FoleyMarkerId(105),
            rec_frame: 86560,
            duration_frames: 12,
            layer: FoleyLayerKind::Custom,
            ucs_category: "CUST_MISC".to_string(),
            label: "自定义拟音".to_string(),
            confirmed: false,
        },
    );

    let exported = export_cmx3600_edl(&doc)?;
    let reparsed = parse_cmx3600_edl(&exported, 24, 1)?;
    assert_eq!(reparsed.foley_markers.len(), 5);
    assert_eq!(reparsed.foley_markers, doc.foley_markers);
    Ok(())
}

#[test]
fn test_aaf_manifest_json_roundtrip_and_determinism() -> Result<(), InterchangeError> {
    let mut doc = make_sample_doc();
    doc.format = InterchangeFormat::AafManifestV1;
    let first = encode_aaf_manifest_json(&doc)?;
    for _ in 0..10 {
        let next = encode_aaf_manifest_json(&doc)?;
        assert_eq!(next, first);
    }
    let decoded = decode_aaf_manifest_json(&first)?;
    assert_eq!(decoded, doc);
    Ok(())
}

#[test]
fn test_aaf_manifest_rejects_wrong_schema_key() {
    let mut doc = make_sample_doc();
    doc.schema_key = "wrong_schema_v9".to_string();
    let res = encode_aaf_manifest_json(&doc);
    assert!(matches!(res, Err(InterchangeError::Codec(_))));

    let bad_json = "{\"schema_key\":\"wrong_schema_v9\",\"format\":\"AafManifestV1\",\"title\":\"t\",\"drop_frame\":false,\"fps_num\":24,\"fps_den\":1,\"events\":{},\"foley_markers\":{},\"source_reels\":[]}";
    let dec = decode_aaf_manifest_json(bad_json);
    assert!(matches!(dec, Err(InterchangeError::Codec(_))));
}

#[test]
fn test_conform_diff_all_change_kinds() -> Result<(), InterchangeError> {
    let mut baseline = make_sample_doc();
    baseline.events.insert(
        EditEventNumber(4),
        make_event(
            4,
            "REEL004",
            TrackLaneKind::Ambience,
            1,
            TransitionKind::Cut,
            0,
            48,
            86640,
            86688,
            "AMB_ROOM",
        ),
    );
    baseline.events.insert(
        EditEventNumber(5),
        make_event(
            5,
            "REEL005",
            TrackLaneKind::Music,
            1,
            TransitionKind::Cut,
            0,
            48,
            86688,
            86736,
            "MUS_STING",
        ),
    );

    let mut updated = baseline.clone();
    updated.events.remove(&EditEventNumber(1));
    updated.events.insert(
        EditEventNumber(6),
        make_event(
            6,
            "REEL006",
            TrackLaneKind::Dialogue,
            1,
            TransitionKind::Cut,
            0,
            24,
            86736,
            86760,
            "DX_NEW",
        ),
    );
    if let Some(ev2) = updated.events.get_mut(&EditEventNumber(2)) {
        ev2.src_in_frames += 10;
        ev2.src_out_frames += 10;
    }
    if let Some(ev4) = updated.events.get_mut(&EditEventNumber(4)) {
        ev4.rec_in_frames += 24;
        ev4.rec_out_frames += 24;
    }
    if let Some(ev5) = updated.events.get_mut(&EditEventNumber(5)) {
        ev5.rec_out_frames += 12;
    }

    let report = compute_conform_diff(&baseline, &updated)?;
    assert_eq!(report.removed_count, 1);
    assert_eq!(report.added_count, 1);
    assert_eq!(report.slipped_count, 1);
    assert_eq!(report.shifted_count, 1);
    assert_eq!(report.retimed_count, 1);
    assert_eq!(report.items.len(), 5);
    assert!(report.items.iter().any(|item| {
        item.event_no == EditEventNumber(1) && item.kind == ConformChangeKind::Removed
    }));
    assert!(report.items.iter().any(|item| {
        item.event_no == EditEventNumber(6) && item.kind == ConformChangeKind::Added
    }));
    assert!(report.items.iter().any(|item| {
        item.event_no == EditEventNumber(2)
            && item.kind
                == ConformChangeKind::Slipped {
                    delta_src_frames: 10,
                }
    }));
    assert!(report.items.iter().any(|item| {
        item.event_no == EditEventNumber(4)
            && item.kind
                == ConformChangeKind::Shifted {
                    delta_rec_frames: 24,
                }
    }));
    assert!(report.items.iter().any(|item| {
        item.event_no == EditEventNumber(5)
            && item.kind
                == ConformChangeKind::Retimed {
                    old_len_frames: 48,
                    new_len_frames: 60,
                }
    }));
    Ok(())
}

#[test]
fn test_conform_diff_identical_docs_empty() -> Result<(), InterchangeError> {
    let doc = make_sample_doc();
    let report = compute_conform_diff(&doc, &doc)?;
    assert_eq!(report.added_count, 0);
    assert_eq!(report.removed_count, 0);
    assert_eq!(report.slipped_count, 0);
    assert_eq!(report.shifted_count, 0);
    assert_eq!(report.retimed_count, 0);
    assert!(report.items.is_empty());
    Ok(())
}

#[test]
fn test_invalid_frame_rate_errors() {
    let err1 = parse_cmx3600_edl("TITLE: BAD\n", 0, 1);
    assert_eq!(
        err1,
        Err(InterchangeError::InvalidFrameRate { num: 0, den: 1 })
    );
    if let Err(e) = err1 {
        assert!(e.to_string().contains("不支持的时间基准"));
    }
    let err2 = parse_cmx3600_edl("TITLE: BAD\n", 24, 0);
    assert_eq!(
        err2,
        Err(InterchangeError::InvalidFrameRate { num: 24, den: 0 })
    );
    let err3 = parse_cmx3600_edl("TITLE: BAD\n", 500, 1);
    assert_eq!(
        err3,
        Err(InterchangeError::InvalidFrameRate { num: 500, den: 1 })
    );
}

#[test]
fn test_malformed_edl_reports_exact_line_number() {
    let input = "TITLE: BAD_LINE\nFCM: NON-DROP FRAME\n\nBAD_EVENT_LINE\n";
    let res = parse_cmx3600_edl(input, 24, 1);
    assert!(matches!(res, Err(InterchangeError::EdlParse { line: 4, .. })));
    if let Err(e) = res {
        assert!(e.to_string().contains("EDL 第 4 行解析失败"));
    }
}

#[test]
fn test_invalid_event_span_rejected() {
    let mut doc = make_sample_doc();
    if let Some(ev) = doc.events.get_mut(&EditEventNumber(1)) {
        ev.src_out_frames = ev.src_in_frames;
    }
    let res = export_cmx3600_edl(&doc);
    assert_eq!(
        res,
        Err(InterchangeError::InvalidEventSpan {
            event: EditEventNumber(1)
        })
    );

    let input = "TITLE: BAD_SPAN\n001  AX  V  C  00:00:02:00 00:00:01:00 00:00:00:00 00:00:01:00\n";
    let parsed = parse_cmx3600_edl(input, 24, 1);
    assert_eq!(
        parsed,
        Err(InterchangeError::InvalidEventSpan {
            event: EditEventNumber(1)
        })
    );
}

#[test]
fn test_event_capacity_exceeded() {
    let mut doc = make_sample_doc();
    doc.events.clear();
    for i in 0..=(MAX_INTERCHANGE_EVENTS as u32) {
        doc.events.insert(
            EditEventNumber(i),
            make_event(
                i,
                "REEL",
                TrackLaneKind::Video,
                1,
                TransitionKind::Cut,
                0,
                24,
                0,
                24,
                "CLIP",
            ),
        );
    }
    let res = export_cmx3600_edl(&doc);
    assert_eq!(
        res,
        Err(InterchangeError::EventCapacityExceeded {
            max: MAX_INTERCHANGE_EVENTS
        })
    );
}

#[test]
fn test_marker_capacity_exceeded() {
    let mut doc = make_sample_doc();
    doc.foley_markers.clear();
    for i in 0..=(MAX_FOLEY_MARKERS as u64) {
        doc.foley_markers.insert(
            FoleyMarkerId(i),
            FoleyLayerMarker {
                marker_id: FoleyMarkerId(i),
                rec_frame: i,
                duration_frames: 1,
                layer: FoleyLayerKind::Footsteps,
                ucs_category: "STEP".to_string(),
                label: "脚步".to_string(),
                confirmed: false,
            },
        );
    }
    let res = export_cmx3600_edl(&doc);
    assert_eq!(
        res,
        Err(InterchangeError::MarkerCapacityExceeded {
            max: MAX_FOLEY_MARKERS
        })
    );
}
