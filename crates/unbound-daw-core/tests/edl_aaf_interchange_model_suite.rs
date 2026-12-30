#[path = "../src/edl_aaf_interchange_model/mod.rs"]
mod edl_aaf_interchange_model;

use std::collections::{BTreeMap, BTreeSet};

use edl_aaf_interchange_model::{
    ConformChangeKind, EDL_AAF_SCHEMA_KEY, EditEventNumber, FoleyLayerKind, FoleyLayerMarker,
    FoleyMarkerId, InterchangeDocument, InterchangeEditEvent, InterchangeError, InterchangeFormat,
    MAX_FOLEY_MARKERS, MAX_INTERCHANGE_EVENTS, TrackLaneKind, TransitionKind, compute_conform_diff,
    decode_aaf_manifest_json, encode_aaf_manifest_json, export_cmx3600_edl, parse_cmx3600_edl,
};

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

struct SpanPair {
    src: (u64, u64),
    rec: (u64, u64),
}

fn make_event(
    no: u32,
    reel: &str,
    lane: TrackLaneKind,
    channel_mask: u16,
    transition: TransitionKind,
    spans: SpanPair,
    labels: (&str, &str),
) -> InterchangeEditEvent {
    InterchangeEditEvent {
        event_no: EditEventNumber(no),
        reel: reel.to_string(),
        lane,
        channel_mask,
        transition,
        src_in_frames: spans.src.0,
        src_out_frames: spans.src.1,
        rec_in_frames: spans.rec.0,
        rec_out_frames: spans.rec.1,
        clip_name: labels.0.to_string(),
        comment: labels.1.to_string(),
    }
}

fn make_rich_document(format: InterchangeFormat, drop_frame: bool) -> InterchangeDocument {
    let mut events = BTreeMap::new();
    events.insert(
        EditEventNumber(1),
        make_event(
            1,
            "REEL_A",
            TrackLaneKind::Video,
            1,
            TransitionKind::Cut,
            SpanPair {
                src: (0, 48),
                rec: (86_400, 86_448),
            },
            ("SEQ01_V", "锁画主镜头\n保留参考场记"),
        ),
    );
    events.insert(
        EditEventNumber(2),
        make_event(
            2,
            "REEL_B",
            TrackLaneKind::Dialogue,
            1,
            TransitionKind::Cut,
            SpanPair {
                src: (24, 96),
                rec: (86_448, 86_520),
            },
            ("DX_MAIN", "对白主轨"),
        ),
    );
    events.insert(
        EditEventNumber(3),
        make_event(
            3,
            "REEL_C",
            TrackLaneKind::Adr,
            3,
            TransitionKind::Dissolve {
                duration_frames: 12,
            },
            SpanPair {
                src: (100, 220),
                rec: (86_520, 86_640),
            },
            ("ADR_HERO", "补录叠化"),
        ),
    );
    events.insert(
        EditEventNumber(4),
        make_event(
            4,
            "REEL_D",
            TrackLaneKind::Foley,
            4,
            TransitionKind::Wipe {
                code: 5,
                duration_frames: 8,
            },
            SpanPair {
                src: (48, 144),
                rec: (86_640, 86_736),
            },
            ("FOLEY_WALK", "拟音划像"),
        ),
    );
    events.insert(
        EditEventNumber(5),
        make_event(
            5,
            "REEL_E",
            TrackLaneKind::Ambience,
            8,
            TransitionKind::Cut,
            SpanPair {
                src: (0, 120),
                rec: (86_736, 86_856),
            },
            ("AMB_RAIN", ""),
        ),
    );
    events.insert(
        EditEventNumber(6),
        make_event(
            6,
            "REEL_F",
            TrackLaneKind::Music,
            16,
            TransitionKind::Dissolve {
                duration_frames: 24,
            },
            SpanPair {
                src: (72, 192),
                rec: (86_856, 86_976),
            },
            ("MUS_THEME", "配乐切入"),
        ),
    );

    let mut foley_markers = BTreeMap::new();
    foley_markers.insert(
        FoleyMarkerId(1),
        FoleyLayerMarker {
            marker_id: FoleyMarkerId(1),
            rec_frame: 86_410,
            duration_frames: 12,
            layer: FoleyLayerKind::Footsteps,
            ucs_category: "FOOT_BOOT".to_string(),
            label: "石板路脚步".to_string(),
            confirmed: true,
        },
    );
    foley_markers.insert(
        FoleyMarkerId(2),
        FoleyLayerMarker {
            marker_id: FoleyMarkerId(2),
            rec_frame: 86_460,
            duration_frames: 6,
            layer: FoleyLayerKind::Cloth,
            ucs_category: "CLOTH_COAT".to_string(),
            label: "大衣 摩擦".to_string(),
            confirmed: false,
        },
    );
    foley_markers.insert(
        FoleyMarkerId(3),
        FoleyLayerMarker {
            marker_id: FoleyMarkerId(3),
            rec_frame: 86_520,
            duration_frames: 18,
            layer: FoleyLayerKind::Props,
            ucs_category: "PROP_DOOR".to_string(),
            label: "木门开启".to_string(),
            confirmed: true,
        },
    );
    foley_markers.insert(
        FoleyMarkerId(4),
        FoleyLayerMarker {
            marker_id: FoleyMarkerId(4),
            rec_frame: 86_600,
            duration_frames: 4,
            layer: FoleyLayerKind::Impacts,
            ucs_category: "IMP_METAL".to_string(),
            label: "金属撞击".to_string(),
            confirmed: true,
        },
    );
    foley_markers.insert(
        FoleyMarkerId(5),
        FoleyLayerMarker {
            marker_id: FoleyMarkerId(5),
            rec_frame: 86_700,
            duration_frames: 0,
            layer: FoleyLayerKind::Custom,
            ucs_category: "CUST_FOLEY".to_string(),
            label: "环境细响".to_string(),
            confirmed: false,
        },
    );

    let mut source_reels = BTreeSet::new();
    for reel in ["REEL_A", "REEL_B", "REEL_C", "REEL_D", "REEL_E", "REEL_F"] {
        source_reels.insert(reel.to_string());
    }

    let (fps_num, fps_den) = if drop_frame { (30_000, 1_001) } else { (24, 1) };

    InterchangeDocument {
        schema_key: EDL_AAF_SCHEMA_KEY.to_string(),
        format,
        title: "FILMAUDIO_SUITE_V1".to_string(),
        drop_frame,
        fps_num,
        fps_den,
        events,
        foley_markers,
        source_reels,
    }
}

#[test]
fn suite_constants_and_full_edl_roundtrip_all_lanes_and_layers() -> Result<(), InterchangeError> {
    assert_eq!(EDL_AAF_SCHEMA_KEY, "edl_aaf_interchange_model_v1");
    assert_eq!(MAX_INTERCHANGE_EVENTS, 32_768);
    assert_eq!(MAX_FOLEY_MARKERS, 16_384);

    let doc = make_rich_document(InterchangeFormat::Cmx3600Edl, false);
    let exported = export_cmx3600_edl(&doc)?;
    assert!(exported.contains("TITLE: FILMAUDIO_SUITE_V1"));
    assert!(exported.contains("FCM: NON-DROP FRAME"));
    assert!(exported.contains("* TRACK: Video mask=1"));
    assert!(exported.contains("* TRACK: Dialogue mask=1"));
    assert!(exported.contains("* TRACK: Adr mask=3"));
    assert!(exported.contains("* TRACK: Foley mask=4"));
    assert!(exported.contains("* TRACK: Ambience mask=8"));
    assert!(exported.contains("* TRACK: Music mask=16"));

    let reparsed = parse_cmx3600_edl(&exported, doc.fps_num, doc.fps_den)?;
    assert_eq!(reparsed.schema_key, EDL_AAF_SCHEMA_KEY);
    assert_eq!(reparsed.format, InterchangeFormat::Cmx3600Edl);
    assert_eq!(reparsed.title, doc.title);
    assert!(!reparsed.drop_frame);
    assert_eq!(reparsed.events, doc.events);
    assert_eq!(reparsed.foley_markers, doc.foley_markers);
    assert_eq!(reparsed.source_reels, doc.source_reels);
    Ok(())
}

#[test]
fn suite_drop_frame_and_implicit_semicolon_promotion() -> Result<(), InterchangeError> {
    let df_doc = make_rich_document(InterchangeFormat::Cmx3600Edl, true);
    let exported = export_cmx3600_edl(&df_doc)?;
    assert!(exported.contains("FCM: DROP FRAME"));
    assert!(exported.contains(';'));
    let reparsed = parse_cmx3600_edl(&exported, 30_000, 1_001)?;
    assert!(reparsed.drop_frame);
    assert_eq!(reparsed.events, df_doc.events);
    assert_eq!(reparsed.foley_markers, df_doc.foley_markers);

    let implicit = concat!(
        "TITLE: IMPLICIT_DF\n",
        "001  AX  A  C  00:00:00;00 00:00:01;29 01:00:00;00 01:00:01;29\n",
    );
    let parsed_implicit = parse_cmx3600_edl(implicit, 30_000, 1_001)?;
    assert!(parsed_implicit.drop_frame);
    let ev = parsed_implicit.events.get(&EditEventNumber(1));
    assert!(ev.is_some());
    if let Some(item) = ev {
        assert_eq!(item.src_in_frames, 0);
        assert_eq!(item.src_out_frames, 59);
        assert_eq!(item.rec_in_frames, 108_000);
        assert_eq!(item.rec_out_frames, 108_059);
    }
    Ok(())
}

#[test]
fn suite_track_tokens_and_lowercase_transitions_and_defaults() -> Result<(), InterchangeError> {
    let input = concat!(
        "TITLE: TOKENS_AND_DEFAULTS\n",
        "FCM: NON-DROP FRAME\n",
        "* UNRELATED GLOBAL NOTE\n",
        "\n",
        "001  R01  v     c        00:00:00:00 00:00:00:01 00:00:00:00 00:00:00:01\n",
        "002  R02  a     C        00:00:00:00 00:00:01:00 00:00:01:00 00:00:02:00\n",
        "003  R03  aa    d   015  00:00:00:00 00:00:02:00 00:00:02:00 00:00:04:00\n",
        "004  R04  AA/V  w009 004 00:00:00:00 00:00:01:00 00:00:04:00 00:00:05:00\n",
        "005  R05  A16   C        00:00:00:00 00:00:01:00 00:00:05:00 00:00:06:00\n",
        "* FOLEY: id=77 rec=120\n",
    );
    let doc = parse_cmx3600_edl(input, 24, 1)?;
    assert_eq!(doc.events.len(), 5);
    assert_eq!(doc.source_reels.len(), 5);

    if let Some(e1) = doc.events.get(&EditEventNumber(1)) {
        assert_eq!(e1.lane, TrackLaneKind::Video);
        assert_eq!(e1.channel_mask, 0b0001);
        assert_eq!(e1.transition, TransitionKind::Cut);
    } else {
        return Err(InterchangeError::Codec("缺少事件 1".to_string()));
    }
    if let Some(e2) = doc.events.get(&EditEventNumber(2)) {
        assert_eq!(e2.lane, TrackLaneKind::Dialogue);
        assert_eq!(e2.channel_mask, 0b0001);
    } else {
        return Err(InterchangeError::Codec("缺少事件 2".to_string()));
    }
    if let Some(e3) = doc.events.get(&EditEventNumber(3)) {
        assert_eq!(e3.channel_mask, 0b0011);
        assert_eq!(
            e3.transition,
            TransitionKind::Dissolve {
                duration_frames: 15
            }
        );
    } else {
        return Err(InterchangeError::Codec("缺少事件 3".to_string()));
    }
    if let Some(e4) = doc.events.get(&EditEventNumber(4)) {
        assert_eq!(e4.channel_mask, 0b0111);
        assert_eq!(
            e4.transition,
            TransitionKind::Wipe {
                code: 9,
                duration_frames: 4
            }
        );
    } else {
        return Err(InterchangeError::Codec("缺少事件 4".to_string()));
    }
    if let Some(e5) = doc.events.get(&EditEventNumber(5)) {
        assert_eq!(e5.channel_mask, 1_u16 << 15);
    } else {
        return Err(InterchangeError::Codec("缺少事件 5".to_string()));
    }
    if let Some(marker) = doc.foley_markers.get(&FoleyMarkerId(77)) {
        assert_eq!(marker.rec_frame, 120);
        assert_eq!(marker.duration_frames, 0);
        assert_eq!(marker.layer, FoleyLayerKind::Custom);
        assert!(!marker.confirmed);
        assert!(marker.ucs_category.is_empty());
        assert!(marker.label.is_empty());
    } else {
        return Err(InterchangeError::Codec("缺少默认拟音标记 77".to_string()));
    }
    Ok(())
}

#[test]
fn suite_timecode_boundaries_and_fps_limits() -> Result<(), InterchangeError> {
    let rollover = concat!(
        "TITLE: ROLLOVER\n",
        "001  R1  V  C  99:59:59:23 100:00:00:00 00:00:00:00 00:00:00:01\n",
    );
    let parsed_rollover = parse_cmx3600_edl(rollover, 24, 1)?;
    let exported_rollover = export_cmx3600_edl(&parsed_rollover)?;
    assert!(exported_rollover.contains("99:59:59:23 100:00:00:00"));
    let reparsed_rollover = parse_cmx3600_edl(&exported_rollover, 24, 1)?;
    assert_eq!(reparsed_rollover.events, parsed_rollover.events);

    let fps_min = "001  R1  V  C  00:00:00:00 00:00:01:00 00:00:00:00 00:00:01:00\n";
    assert!(parse_cmx3600_edl(fps_min, 1, 1).is_ok());

    let fps_max = "001  R1  V  C  00:00:00:00 00:00:00:239 00:00:00:00 00:00:00:239\n";
    assert!(parse_cmx3600_edl(fps_max, 240, 1).is_ok());

    assert_eq!(
        parse_cmx3600_edl(fps_max, 241, 1),
        Err(InterchangeError::InvalidFrameRate { num: 241, den: 1 })
    );
    assert_eq!(
        parse_cmx3600_edl(fps_min, 1, 3),
        Err(InterchangeError::InvalidFrameRate { num: 1, den: 3 })
    );

    let bad_cases = [
        (
            "001  R1  V  C  00:00:00:24 00:00:01:00 00:00:00:00 00:00:01:00\n",
            24,
            1,
        ),
        (
            "001  R1  V  C  00:60:00:00 00:60:01:00 00:00:00:00 00:00:01:00\n",
            24,
            1,
        ),
        (
            "001  R1  V  C  00:00:60:00 00:01:01:00 00:00:00:00 00:00:01:00\n",
            24,
            1,
        ),
        (
            "001  R1  V  C  00:00:00:30 00:00:01:00 00:00:00:00 00:00:01:00\n",
            30_000,
            1_001,
        ),
        (
            "001  R1  V  C  00:00:00 00:00:01:00 00:00:00:00 00:00:01:00\n",
            24,
            1,
        ),
        (
            "001  R1  V  C  XX:00:00:00 00:00:01:00 00:00:00:00 00:00:01:00\n",
            24,
            1,
        ),
        (
            "001  R1  V  C  00:XX:00:00 00:00:01:00 00:00:00:00 00:00:01:00\n",
            24,
            1,
        ),
        (
            "001  R1  V  C  00:00:XX:00 00:00:01:00 00:00:00:00 00:00:01:00\n",
            24,
            1,
        ),
        (
            "001  R1  V  C  00:00:00:XX 00:00:01:00 00:00:00:00 00:00:01:00\n",
            24,
            1,
        ),
        (
            "001  R1  V  C  99999999999999999999:00:00:00 00:00:01:00 00:00:00:00 00:00:01:00\n",
            24,
            1,
        ),
    ];

    for (line, fps_num, fps_den) in bad_cases {
        let res = parse_cmx3600_edl(line, fps_num, fps_den);
        assert!(matches!(
            res,
            Err(InterchangeError::EdlParse { line: 1, .. })
        ));
    }
    Ok(())
}

#[test]
fn suite_invalid_edl_inputs_and_metadata_errors() {
    let cases = [
        ("FCM: UNKNOWN\n", "不支持的帧计数模式"),
        ("001 R1 V C 00:00:00:00\n", "事件行字段数量不足"),
        (
            "ABC R1 V C 00:00:00:00 00:00:01:00 00:00:00:00 00:00:01:00\n",
            "事件编号非法",
        ),
        (
            "001 R1 A0 C 00:00:00:00 00:00:01:00 00:00:00:00 00:00:01:00\n",
            "不支持的轨道标识",
        ),
        (
            "001 R1 A17 C 00:00:00:00 00:00:01:00 00:00:00:00 00:00:01:00\n",
            "不支持的轨道标识",
        ),
        (
            "001 R1 B1 C 00:00:00:00 00:00:01:00 00:00:00:00 00:00:01:00\n",
            "不支持的轨道标识",
        ),
        (
            "001 R1 V K 00:00:00:00 00:00:01:00 00:00:00:00 00:00:01:00\n",
            "不支持的转场类型",
        ),
        (
            "001 R1 V D XYZ 00:00:00:00 00:00:01:00 00:00:00:00 00:00:01:00\n",
            "叠化时长字段非法",
        ),
        (
            "001 R1 V WXYZ 005 00:00:00:00 00:00:01:00 00:00:00:00 00:00:01:00\n",
            "划像编码非法",
        ),
        (
            "001 R1 V W005 XYZ 00:00:00:00 00:00:01:00 00:00:00:00 00:00:01:00\n",
            "划像时长字段非法",
        ),
        (
            "001 R1 A D 010 00:00:00:00 00:00:01:00 00:00:00:00\n",
            "事件行缺少完整的四个时间码",
        ),
        ("* TRACK:\n", "轨道元数据缺少轨道类型"),
        ("* TRACK: UnknownLane\n", "不支持的轨道路由类型"),
        ("* TRACK: Foley mask=xyz\n", "轨道通道掩码非法"),
        ("* FOLEY: rec=10\n", "拟音标记缺少 id 字段"),
        ("* FOLEY: id=10\n", "拟音标记缺少 rec 字段"),
        ("* FOLEY: id=bad rec=10\n", "拟音标记编号非法"),
        ("* FOLEY: id=1 rec=bad\n", "拟音标记帧位非法"),
        ("* FOLEY: id=1 rec=10 dur=bad\n", "拟音标记时长非法"),
        (
            "* FOLEY: id=1 rec=10 layer=BadLayer\n",
            "不支持的拟音层类型",
        ),
        ("* FOLEY: id=1 rec=10 confirmed=maybe\n", "拟音确认状态非法"),
    ];

    for (input, required_zh) in cases {
        let res = parse_cmx3600_edl(input, 24, 1);
        match res {
            Err(err) => {
                let text = err.to_string();
                assert!(contains_cjk(&text));
                assert!(text.contains(required_zh));
            }
            Ok(_) => {
                assert!(res.is_err());
            }
        }
    }
}

#[test]
fn suite_deterministic_aaf_json_hash_and_insertion_order_independence()
-> Result<(), InterchangeError> {
    let doc_a = make_rich_document(InterchangeFormat::AafManifestV1, false);

    let mut events_b = BTreeMap::new();
    for (id, ev) in doc_a.events.iter().rev() {
        events_b.insert(*id, ev.clone());
    }
    let mut markers_b = BTreeMap::new();
    for (id, marker) in doc_a.foley_markers.iter().rev() {
        markers_b.insert(*id, marker.clone());
    }
    let mut reels_b = BTreeSet::new();
    for reel in doc_a.source_reels.iter().rev() {
        reels_b.insert(reel.clone());
    }
    let doc_b = InterchangeDocument {
        schema_key: doc_a.schema_key.clone(),
        format: doc_a.format,
        title: doc_a.title.clone(),
        drop_frame: doc_a.drop_frame,
        fps_num: doc_a.fps_num,
        fps_den: doc_a.fps_den,
        events: events_b,
        foley_markers: markers_b,
        source_reels: reels_b,
    };

    let json_a = encode_aaf_manifest_json(&doc_a)?;
    let hash_a = fnv1a_64(json_a.as_bytes());
    for _ in 0..10 {
        let next = encode_aaf_manifest_json(&doc_a)?;
        assert_eq!(next, json_a);
        assert_eq!(fnv1a_64(next.as_bytes()), hash_a);
    }

    let json_b = encode_aaf_manifest_json(&doc_b)?;
    assert_eq!(json_a, json_b);
    assert_eq!(fnv1a_64(json_a.as_bytes()), fnv1a_64(json_b.as_bytes()));

    let edl_a = export_cmx3600_edl(&doc_a)?;
    let edl_b = export_cmx3600_edl(&doc_b)?;
    assert_eq!(edl_a, edl_b);
    assert_eq!(fnv1a_64(edl_a.as_bytes()), fnv1a_64(edl_b.as_bytes()));

    let decoded = decode_aaf_manifest_json(&json_a)?;
    assert_eq!(decoded, doc_a);

    let mut mutated = doc_a.clone();
    mutated.title = "FILMAUDIO_SUITE_V2".to_string();
    let json_mutated = encode_aaf_manifest_json(&mutated)?;
    assert_ne!(json_mutated, json_a);
    assert_ne!(fnv1a_64(json_mutated.as_bytes()), hash_a);
    Ok(())
}

#[test]
fn suite_aaf_manifest_error_paths_and_chinese_messages() {
    let mut bad_schema = make_rich_document(InterchangeFormat::AafManifestV1, false);
    bad_schema.schema_key = "unsupported_v99".to_string();
    let enc_err = encode_aaf_manifest_json(&bad_schema);
    assert!(matches!(enc_err, Err(InterchangeError::Codec(_))));
    if let Err(err) = enc_err {
        let text = err.to_string();
        assert!(contains_cjk(&text));
        assert!(text.contains("清单编解码失败"));
        assert!(text.contains("不支持的清单模式标识"));
    }

    let malformed_err = decode_aaf_manifest_json("{not-valid-json");
    assert!(matches!(malformed_err, Err(InterchangeError::Codec(_))));
    if let Err(err) = malformed_err {
        let text = err.to_string();
        assert!(contains_cjk(&text));
        assert!(text.contains("JSON 反序列化失败"));
    }

    let bad_schema_json = concat!(
        "{\"schema_key\":\"bad_v0\",\"format\":\"AafManifestV1\",\"title\":\"t\",",
        "\"drop_frame\":false,\"fps_num\":24,\"fps_den\":1,",
        "\"events\":{},\"foley_markers\":{},\"source_reels\":[]}",
    );
    let dec_schema_err = decode_aaf_manifest_json(bad_schema_json);
    assert!(matches!(dec_schema_err, Err(InterchangeError::Codec(_))));
    if let Err(err) = dec_schema_err {
        assert!(err.to_string().contains("不支持的清单模式标识"));
    }

    let bad_span_json = concat!(
        "{\"schema_key\":\"edl_aaf_interchange_model_v1\",\"format\":\"AafManifestV1\",",
        "\"title\":\"t\",\"drop_frame\":false,\"fps_num\":24,\"fps_den\":1,",
        "\"events\":{\"1\":{\"event_no\":1,\"reel\":\"R1\",\"lane\":\"Video\",",
        "\"channel_mask\":1,\"transition\":\"Cut\",\"src_in_frames\":10,\"src_out_frames\":10,",
        "\"rec_in_frames\":0,\"rec_out_frames\":24,\"clip_name\":\"C1\",\"comment\":\"\"}},",
        "\"foley_markers\":{},\"source_reels\":[\"R1\"]}",
    );
    let dec_span_err = decode_aaf_manifest_json(bad_span_json);
    assert_eq!(
        dec_span_err,
        Err(InterchangeError::InvalidEventSpan {
            event: EditEventNumber(1)
        })
    );
    if let Err(err) = dec_span_err {
        assert!(err.to_string().contains("事件时间范围非法"));
    }
}

#[test]
fn suite_conform_diff_combined_changes_and_ordering() -> Result<(), InterchangeError> {
    let baseline = make_rich_document(InterchangeFormat::Cmx3600Edl, false);
    let empty_report = compute_conform_diff(&baseline, &baseline)?;
    assert_eq!(empty_report.added_count, 0);
    assert_eq!(empty_report.removed_count, 0);
    assert_eq!(empty_report.slipped_count, 0);
    assert_eq!(empty_report.shifted_count, 0);
    assert_eq!(empty_report.retimed_count, 0);
    assert!(empty_report.items.is_empty());

    let mut updated = baseline.clone();
    updated.events.remove(&EditEventNumber(1));
    updated.events.insert(
        EditEventNumber(10),
        make_event(
            10,
            "REEL_NEW",
            TrackLaneKind::Dialogue,
            1,
            TransitionKind::Cut,
            SpanPair {
                src: (0, 24),
                rec: (87_000, 87_024),
            },
            ("DX_ADDED", ""),
        ),
    );
    if let Some(ev2) = updated.events.get_mut(&EditEventNumber(2)) {
        ev2.clip_name.clear();
        ev2.src_in_frames = 14;
        ev2.src_out_frames = 86;
        ev2.rec_in_frames -= 12;
        ev2.rec_out_frames += 6;
    }

    let report = compute_conform_diff(&baseline, &updated)?;
    assert_eq!(report.removed_count, 1);
    assert_eq!(report.added_count, 1);
    assert_eq!(report.retimed_count, 1);
    assert_eq!(report.shifted_count, 1);
    assert_eq!(report.slipped_count, 1);
    assert_eq!(report.items.len(), 5);

    assert_eq!(report.items[0].event_no, EditEventNumber(1));
    assert_eq!(report.items[0].kind, ConformChangeKind::Removed);

    assert_eq!(report.items[1].event_no, EditEventNumber(2));
    assert_eq!(report.items[1].clip_name, "DX_MAIN");
    assert_eq!(
        report.items[1].kind,
        ConformChangeKind::Retimed {
            old_len_frames: 72,
            new_len_frames: 90,
        }
    );
    assert_eq!(report.items[2].event_no, EditEventNumber(2));
    assert_eq!(
        report.items[2].kind,
        ConformChangeKind::Shifted {
            delta_rec_frames: -12
        }
    );
    assert_eq!(report.items[3].event_no, EditEventNumber(2));
    assert_eq!(
        report.items[3].kind,
        ConformChangeKind::Slipped {
            delta_src_frames: -10
        }
    );

    assert_eq!(report.items[4].event_no, EditEventNumber(10));
    assert_eq!(report.items[4].kind, ConformChangeKind::Added);

    let mut invalid_updated = baseline.clone();
    invalid_updated.fps_num = 0;
    assert_eq!(
        compute_conform_diff(&baseline, &invalid_updated),
        Err(InterchangeError::InvalidFrameRate { num: 0, den: 1 })
    );
    Ok(())
}

#[test]
fn suite_capacity_limits_and_all_chinese_error_displays() {
    let mut doc = make_rich_document(InterchangeFormat::Cmx3600Edl, false);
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
                SpanPair {
                    src: (0, 24),
                    rec: (0, 24),
                },
                ("CLIP", ""),
            ),
        );
    }
    let event_err = export_cmx3600_edl(&doc);
    assert_eq!(
        event_err,
        Err(InterchangeError::EventCapacityExceeded {
            max: MAX_INTERCHANGE_EVENTS
        })
    );
    if let Err(err) = event_err {
        assert!(err.to_string().contains("事件数量超出上限"));
    }

    doc.events.clear();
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
    let marker_err = export_cmx3600_edl(&doc);
    assert_eq!(
        marker_err,
        Err(InterchangeError::MarkerCapacityExceeded {
            max: MAX_FOLEY_MARKERS
        })
    );
    if let Err(err) = marker_err {
        assert!(err.to_string().contains("拟音标记数量超出上限"));
    }

    let variants = [
        InterchangeError::InvalidFrameRate { num: 0, den: 1 },
        InterchangeError::EdlParse {
            line: 7,
            reason: "测试错误".to_string(),
        },
        InterchangeError::InvalidEventSpan {
            event: EditEventNumber(3),
        },
        InterchangeError::EventCapacityExceeded {
            max: MAX_INTERCHANGE_EVENTS,
        },
        InterchangeError::MarkerCapacityExceeded {
            max: MAX_FOLEY_MARKERS,
        },
        InterchangeError::Codec("编码异常".to_string()),
    ];
    for variant in variants {
        let msg = variant.to_string();
        assert!(!msg.is_empty());
        assert!(contains_cjk(&msg));
    }
}
