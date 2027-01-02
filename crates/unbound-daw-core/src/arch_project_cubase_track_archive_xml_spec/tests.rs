use std::collections::BTreeMap;

use super::{
    ArchiveSpec, ErrorCode, EventKind, FrameRateSpec, MediaFileRef, TempoMap, TempoSegment,
    TimeBaseKind, Timecode, TrackEventSpec, TrackKind, TrackSpec, WarningCode, XmlNode,
    XmlNodeKind, convert_event_time_base, escape_xml, export_node_xml, is_supported_bit_depth,
    is_supported_sample_rate, samples_to_ticks, samples_to_timecode, ticks_to_samples,
    timecode_to_samples, unescape_xml, validate_archive, validate_media_path, validate_sha256_hex,
    validate_xml_tree,
};

fn build_valid_root() -> XmlNode {
    XmlNode::new(XmlNodeKind::TrackList2, "root")
        .with_attr("version", "2.0")
        .with_child(
            XmlNode::new(XmlNodeKind::List, "track")
                .with_class("MAudioTrackEvent")
                .with_child(XmlNode::new(XmlNodeKind::StringValue, "Name").with_value("主唱")),
        )
}

fn build_valid_media(media_id: &str) -> MediaFileRef {
    MediaFileRef {
        media_id: media_id.to_string(),
        file_name: "vocal_take1.wav".to_string(),
        relative_path: "Audio/vocal_take1.wav".to_string(),
        sample_rate_hz: 48_000,
        channel_count: 2,
        bit_depth: 24,
        duration_samples: 480_000,
        checksum_sha256: Some(
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".to_string(),
        ),
        outside_project_dir: false,
    }
}

fn build_valid_archive() -> Result<ArchiveSpec, String> {
    let tempo_map = TempoMap::constant(120_000).map_err(|e| e.message)?;
    let mut media_pool = BTreeMap::new();
    media_pool.insert("m1".to_string(), build_valid_media("m1"));
    Ok(ArchiveSpec {
        version_major: 2,
        version_minor: 0,
        sample_rate_hz: 48_000,
        ppq_resolution: 480,
        frame_rate: FrameRateSpec::Fps25,
        default_time_base: TimeBaseKind::Linear,
        tempo_map,
        root_node: build_valid_root(),
        tracks: vec![TrackSpec {
            track_id: "t1".to_string(),
            name: "主唱轨".to_string(),
            kind: TrackKind::Audio,
            time_base: TimeBaseKind::Linear,
            channel_count: 2,
            volume_db_milli: 0,
            pan_milli: 0,
            muted: false,
            solo: false,
            events: vec![TrackEventSpec {
                event_id: "e1".to_string(),
                name: "副歌".to_string(),
                kind: EventKind::AudioClip,
                time_base: TimeBaseKind::Linear,
                start_pos: 0,
                length: 96_000,
                offset: 0,
                media_ref_id: Some("m1".to_string()),
                gain_db_milli: 0,
                fade_in_samples: 256,
                fade_out_samples: 256,
            }],
        }],
        media_pool,
    })
}

#[test]
fn xml_tree_validation_accepts_valid_and_rejects_invalid() {
    let root = build_valid_root();
    assert_eq!(validate_xml_tree(&root), Ok(3));

    let bad_root = XmlNode::new(XmlNodeKind::List, "wrong");
    assert_eq!(
        validate_xml_tree(&bad_root).map_err(|e| e.code),
        Err(ErrorCode::InvalidRootNode)
    );

    let bad_leaf = XmlNode::new(XmlNodeKind::TrackList2, "root").with_child(
        XmlNode::new(XmlNodeKind::Int, "leaf")
            .with_child(XmlNode::new(XmlNodeKind::StringValue, "illegal")),
    );
    assert_eq!(
        validate_xml_tree(&bad_leaf).map_err(|e| e.code),
        Err(ErrorCode::InvalidContainerContent)
    );

    let empty_name = XmlNode::new(XmlNodeKind::TrackList2, "   ");
    assert_eq!(
        validate_xml_tree(&empty_name).map_err(|e| e.code),
        Err(ErrorCode::InvalidNodeName)
    );
}

#[test]
fn xml_tree_depth_limit_enforced() {
    let mut node = XmlNode::new(XmlNodeKind::Obj, "deep");
    for idx in 0..35 {
        node = XmlNode::new(XmlNodeKind::List, format!("lvl_{}", idx)).with_child(node);
    }
    let root = XmlNode::new(XmlNodeKind::TrackList2, "root").with_child(node);
    assert_eq!(
        validate_xml_tree(&root).map_err(|e| e.code),
        Err(ErrorCode::XmlDepthExceeded)
    );
}

#[test]
fn tempo_map_and_tick_sample_conversions() -> Result<(), String> {
    assert!(TempoMap::new(vec![]).is_err());
    assert!(
        TempoMap::new(vec![TempoSegment {
            start_tick: 10,
            bpm_milli: 120_000,
        }])
        .is_err()
    );
    assert!(
        TempoMap::new(vec![
            TempoSegment {
                start_tick: 0,
                bpm_milli: 120_000,
            },
            TempoSegment {
                start_tick: 0,
                bpm_milli: 140_000,
            },
        ])
        .is_err()
    );

    let tempo = TempoMap::new(vec![
        TempoSegment {
            start_tick: 0,
            bpm_milli: 120_000,
        },
        TempoSegment {
            start_tick: 480,
            bpm_milli: 60_000,
        },
    ])
    .map_err(|e| e.message)?;
    assert_eq!(tempo.bpm_milli_at_tick(0), 120_000);
    assert_eq!(tempo.bpm_milli_at_tick(479), 120_000);
    assert_eq!(tempo.bpm_milli_at_tick(480), 60_000);

    let samples = ticks_to_samples(960, 480, 48_000, &tempo).map_err(|e| e.message)?;
    assert_eq!(samples, 72_000);
    let back_ticks = samples_to_ticks(72_000, 480, 48_000, &tempo).map_err(|e| e.message)?;
    assert_eq!(back_ticks, 960);
    Ok(())
}

#[test]
fn timecode_conversions_include_drop_frame() -> Result<(), String> {
    let tc_25 =
        samples_to_timecode(48_000 * 65, 48_000, FrameRateSpec::Fps25).map_err(|e| e.message)?;
    assert_eq!(tc_25.to_string(), "00:01:05:00");
    let back_25 =
        timecode_to_samples(tc_25, 48_000, FrameRateSpec::Fps25).map_err(|e| e.message)?;
    assert_eq!(back_25, 48_000 * 65);

    let df_valid = Timecode {
        hours: 0,
        minutes: 1,
        seconds: 0,
        frames: 2,
        drop_frame: true,
    };
    assert_eq!(df_valid.to_string(), "00:01:00;02");
    let df_samples =
        timecode_to_samples(df_valid, 48_000, FrameRateSpec::Fps2997Drop).map_err(|e| e.message)?;
    let df_back = samples_to_timecode(df_samples, 48_000, FrameRateSpec::Fps2997Drop)
        .map_err(|e| e.message)?;
    assert_eq!(df_back, df_valid);

    let df_illegal = Timecode {
        hours: 0,
        minutes: 1,
        seconds: 0,
        frames: 0,
        drop_frame: true,
    };
    assert_eq!(
        timecode_to_samples(df_illegal, 48_000, FrameRateSpec::Fps2997Drop).map_err(|e| e.code),
        Err(ErrorCode::InvalidTimecode)
    );
    Ok(())
}

#[test]
fn event_time_base_conversion_roundtrip() -> Result<(), String> {
    let tempo = TempoMap::constant(120_000).map_err(|e| e.message)?;
    let event = TrackEventSpec {
        event_id: "ev1".to_string(),
        name: "乐句".to_string(),
        kind: EventKind::MidiPart,
        time_base: TimeBaseKind::Musical,
        start_pos: 480,
        length: 960,
        offset: 0,
        media_ref_id: None,
        gain_db_milli: 0,
        fade_in_samples: 0,
        fade_out_samples: 0,
    };
    let linear = convert_event_time_base(&event, TimeBaseKind::Linear, 480, 48_000, &tempo)
        .map_err(|e| e.message)?;
    assert_eq!(linear.time_base, TimeBaseKind::Linear);
    assert_eq!(linear.start_pos, 24_000);
    assert_eq!(linear.length, 48_000);
    let musical = convert_event_time_base(&linear, TimeBaseKind::Musical, 480, 48_000, &tempo)
        .map_err(|e| e.message)?;
    assert_eq!(musical.start_pos, 480);
    assert_eq!(musical.length, 960);
    Ok(())
}

#[test]
fn media_path_and_checksum_validation() {
    assert!(is_supported_sample_rate(48_000));
    assert!(!is_supported_sample_rate(12_345));
    assert!(is_supported_bit_depth(24));
    assert!(!is_supported_bit_depth(12));

    assert!(validate_media_path("kick.wav", "Audio/kick.wav").is_ok());
    assert_eq!(
        validate_media_path("bad:name.wav", "Audio/bad.wav").map_err(|e| e.code),
        Err(ErrorCode::InvalidMediaPath)
    );
    assert_eq!(
        validate_media_path("kick.wav", "../outside/kick.wav").map_err(|e| e.code),
        Err(ErrorCode::InvalidMediaPath)
    );
    assert_eq!(
        validate_media_path("kick.wav", "/abs/kick.wav").map_err(|e| e.code),
        Err(ErrorCode::InvalidMediaPath)
    );

    assert!(validate_sha256_hex(
        "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
    ));
    assert!(!validate_sha256_hex("short"));
}

#[test]
fn archive_validation_happy_path_and_fault_modes() -> Result<(), String> {
    let valid = build_valid_archive()?;
    let report = validate_archive(&valid);
    assert!(report.is_valid);
    assert_eq!(report.xml_node_count, 3);
    assert_eq!(report.track_count, 1);
    assert_eq!(report.event_count, 1);
    assert_eq!(report.media_count, 1);
    assert!(report.orphan_media_ids.is_empty());
    assert!(report.warnings.is_empty());

    let mut faulty = valid.clone();
    faulty
        .media_pool
        .insert("orphan".to_string(), build_valid_media("orphan"));
    faulty.tracks[0].events.push(TrackEventSpec {
        event_id: "e2".to_string(),
        name: "重叠片段".to_string(),
        kind: EventKind::AudioClip,
        time_base: TimeBaseKind::Linear,
        start_pos: 48_000,
        length: 480_000,
        offset: 100,
        media_ref_id: Some("missing_id".to_string()),
        gain_db_milli: 0,
        fade_in_samples: 0,
        fade_out_samples: 0,
    });
    let fault_report = validate_archive(&faulty);
    assert!(!fault_report.is_valid);
    assert!(
        fault_report
            .errors
            .iter()
            .any(|e| e.code == ErrorCode::MissingMediaReference)
    );
    assert!(
        fault_report
            .warnings
            .iter()
            .any(|w| w.code == WarningCode::OrphanMediaEntry)
    );
    assert!(
        fault_report
            .warnings
            .iter()
            .any(|w| w.code == WarningCode::EventOverlapDetected)
    );

    let mut mismatch = build_valid_archive()?;
    if let Some(m) = mismatch.media_pool.get_mut("m1") {
        m.sample_rate_hz = 44_100;
        m.channel_count = 1;
        m.duration_samples = 1_000;
    }
    let mismatch_report = validate_archive(&mismatch);
    assert!(!mismatch_report.is_valid);
    assert!(
        mismatch_report
            .errors
            .iter()
            .any(|e| e.code == ErrorCode::SampleRateMismatch)
    );
    assert!(
        mismatch_report
            .errors
            .iter()
            .any(|e| e.code == ErrorCode::ChannelCountMismatch)
    );
    assert!(
        mismatch_report
            .errors
            .iter()
            .any(|e| e.code == ErrorCode::MediaRangeExceeded)
    );
    Ok(())
}

#[test]
fn xml_escape_unescape_and_export_roundtrip() -> Result<(), String> {
    let raw = "A & B <\"C\"> 'D'";
    let escaped = escape_xml(raw);
    assert_eq!(escaped, "A &amp; B &lt;&quot;C&quot;&gt; &apos;D&apos;");
    let restored = unescape_xml(&escaped).map_err(|e| e.message)?;
    assert_eq!(restored, raw);
    assert_eq!(
        unescape_xml("&unknown;").map_err(|e| e.code),
        Err(ErrorCode::InvalidXmlEscape)
    );
    let xml = export_node_xml(&build_valid_root(), 0);
    assert!(xml.contains("<tracklist2 name=\"root\" version=\"2.0\">"));
    assert!(xml.contains("<string name=\"Name\">主唱</string>"));
    Ok(())
}
