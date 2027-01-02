use super::{
    StudioOneChannelKind, StudioOneChannelRef, StudioOneDocumentMeta, StudioOneMediaPoolRef,
    StudioOneSongXmlDocument, StudioOneTrackKind, StudioOneTrackRef, StudioOneXmlSeverity,
    build_track_routing_index, parse_song_xml_attributes, summarize_validation_report,
    validate_song_meta_xml_line, validate_song_xml_document,
};

fn sample_valid_document() -> StudioOneSongXmlDocument {
    StudioOneSongXmlDocument {
        meta: StudioOneDocumentMeta {
            format_version: "5.2".to_string(),
            host_name: "PreSonus Studio One".to_string(),
            host_version: "6.6.1".to_string(),
            title: "夜晚合成器小样".to_string(),
            sample_rate_hz: 48_000,
            frame_rate_fps: 25.0,
            tempo_bpm: 124.0,
            time_signature_num: 4,
            time_signature_den: 4,
            bit_depth: 24,
        },
        media_pool: vec![
            StudioOneMediaPoolRef {
                media_id: "m-vocal-01".to_string(),
                relative_path: "Media/vocal_take1.wav".to_string(),
                sample_rate_hz: 48_000,
                channel_count: 1,
            },
            StudioOneMediaPoolRef {
                media_id: "m-drum-01".to_string(),
                relative_path: "Media/drums_bus.wav".to_string(),
                sample_rate_hz: 48_000,
                channel_count: 2,
            },
        ],
        channels: vec![
            StudioOneChannelRef {
                channel_id: "ch-main".to_string(),
                name: "Main Out".to_string(),
                kind: StudioOneChannelKind::AudioOutput,
                parent_bus_id: None,
                vca_id: None,
                channel_count: 2,
            },
            StudioOneChannelRef {
                channel_id: "ch-vca-1".to_string(),
                name: "Vocal VCA".to_string(),
                kind: StudioOneChannelKind::AudioVca,
                parent_bus_id: None,
                vca_id: None,
                channel_count: 1,
            },
            StudioOneChannelRef {
                channel_id: "ch-bus-vox".to_string(),
                name: "Vocal Bus".to_string(),
                kind: StudioOneChannelKind::AudioSub,
                parent_bus_id: Some("ch-main".to_string()),
                vca_id: Some("ch-vca-1".to_string()),
                channel_count: 2,
            },
            StudioOneChannelRef {
                channel_id: "ch-drums".to_string(),
                name: "Drums".to_string(),
                kind: StudioOneChannelKind::AudioTrack,
                parent_bus_id: Some("ch-main".to_string()),
                vca_id: None,
                channel_count: 2,
            },
        ],
        tracks: vec![
            StudioOneTrackRef {
                track_id: "tr-folder-vox".to_string(),
                name: "Vocals".to_string(),
                kind: StudioOneTrackKind::Folder,
                parent_folder_id: None,
                output_channel_id: Some("ch-bus-vox".to_string()),
                media_ids: Vec::new(),
                muted: false,
                soloed: false,
            },
            StudioOneTrackRef {
                track_id: "tr-vox-lead".to_string(),
                name: "Lead Vocal".to_string(),
                kind: StudioOneTrackKind::Audio,
                parent_folder_id: Some("tr-folder-vox".to_string()),
                output_channel_id: Some("ch-bus-vox".to_string()),
                media_ids: vec!["m-vocal-01".to_string()],
                muted: false,
                soloed: false,
            },
            StudioOneTrackRef {
                track_id: "tr-drums".to_string(),
                name: "Drums".to_string(),
                kind: StudioOneTrackKind::Audio,
                parent_folder_id: None,
                output_channel_id: Some("ch-drums".to_string()),
                media_ids: vec!["m-drum-01".to_string()],
                muted: false,
                soloed: false,
            },
        ],
    }
}

#[test]
fn valid_document_passes_with_zero_issues() {
    let doc = sample_valid_document();
    let report = validate_song_xml_document(&doc);
    assert!(report.valid);
    assert_eq!(report.error_count, 0);
    assert_eq!(report.warning_count, 0);
    assert_eq!(report.track_count, 3);
    assert_eq!(report.channel_count, 4);
    assert_eq!(report.media_count, 2);
    assert_eq!(report.resolved_media_refs, 2);
    assert!(summarize_validation_report(&report).contains("校验状态：通过"));
}

#[test]
fn kind_tag_and_class_roundtrip() {
    assert_eq!(
        StudioOneTrackKind::parse_xml_tag("AudioTrack"),
        Some(StudioOneTrackKind::Audio)
    );
    assert_eq!(StudioOneTrackKind::Instrument.as_xml_tag(), "MusicTrack");
    assert_eq!(
        StudioOneTrackKind::parse_xml_tag("InstrumentTrack"),
        Some(StudioOneTrackKind::Instrument)
    );
    assert_eq!(StudioOneTrackKind::parse_xml_tag("UnknownTrack"), None);

    assert_eq!(
        StudioOneChannelKind::parse_xml_class("AudioSubChannel"),
        Some(StudioOneChannelKind::AudioSub)
    );
    assert_eq!(
        StudioOneChannelKind::AudioVca.as_xml_class(),
        "AudioVcaChannel"
    );
    assert_eq!(StudioOneChannelKind::parse_xml_class("BadClass"), None);
}

#[test]
fn metadata_validation_catches_invalid_fields() {
    let mut doc = sample_valid_document();
    doc.meta.format_version = "bad".to_string();
    doc.meta.sample_rate_hz = 12_345;
    doc.meta.bit_depth = 12;
    doc.meta.tempo_bpm = 900.0;
    doc.meta.frame_rate_fps = 0.0;
    doc.meta.time_signature_num = 0;
    doc.meta.time_signature_den = 3;

    let report = validate_song_xml_document(&doc);
    assert!(!report.valid);
    let codes: Vec<&str> = report.issues.iter().map(|i| i.code.as_str()).collect();
    assert!(codes.contains(&"S1_META_VERSION_INVALID"));
    assert!(codes.contains(&"S1_META_SAMPLE_RATE_UNSUPPORTED"));
    assert!(codes.contains(&"S1_META_BIT_DEPTH_UNSUPPORTED"));
    assert!(codes.contains(&"S1_META_TEMPO_INVALID"));
    assert!(codes.contains(&"S1_META_FRAME_RATE_INVALID"));
    assert!(codes.contains(&"S1_META_TIMESIG_NUM_INVALID"));
    assert!(codes.contains(&"S1_META_TIMESIG_DEN_INVALID"));
}

#[test]
fn media_path_traversal_and_mismatch_detected() {
    let mut doc = sample_valid_document();
    doc.media_pool.push(StudioOneMediaPoolRef {
        media_id: "m-bad-path".to_string(),
        relative_path: "../secret/escape.wav".to_string(),
        sample_rate_hz: 44_100,
        channel_count: 2,
    });
    let report = validate_song_xml_document(&doc);
    assert!(!report.valid);
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == "S1_MEDIA_PATH_INVALID" && i.severity == StudioOneXmlSeverity::Error)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == "S1_MEDIA_SAMPLE_RATE_MISMATCH"
                && i.severity == StudioOneXmlSeverity::Warning)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == "S1_MEDIA_ORPHAN" && i.severity == StudioOneXmlSeverity::Warning)
    );
}

#[test]
fn channel_and_track_cycles_and_missing_refs_detected() {
    let mut doc = sample_valid_document();
    doc.channels.push(StudioOneChannelRef {
        channel_id: "ch-a".to_string(),
        name: "Bus A".to_string(),
        kind: StudioOneChannelKind::AudioSub,
        parent_bus_id: Some("ch-b".to_string()),
        vca_id: Some("ch-main".to_string()),
        channel_count: 2,
    });
    doc.channels.push(StudioOneChannelRef {
        channel_id: "ch-b".to_string(),
        name: "Bus B".to_string(),
        kind: StudioOneChannelKind::AudioSub,
        parent_bus_id: Some("ch-a".to_string()),
        vca_id: None,
        channel_count: 2,
    });
    doc.tracks.push(StudioOneTrackRef {
        track_id: "tr-folder-a".to_string(),
        name: "Folder A".to_string(),
        kind: StudioOneTrackKind::Folder,
        parent_folder_id: Some("tr-folder-b".to_string()),
        output_channel_id: Some("ch-missing".to_string()),
        media_ids: vec!["m-missing".to_string()],
        muted: false,
        soloed: false,
    });
    doc.tracks.push(StudioOneTrackRef {
        track_id: "tr-folder-b".to_string(),
        name: "Folder B".to_string(),
        kind: StudioOneTrackKind::Folder,
        parent_folder_id: Some("tr-folder-a".to_string()),
        output_channel_id: None,
        media_ids: Vec::new(),
        muted: false,
        soloed: false,
    });

    let report = validate_song_xml_document(&doc);
    assert!(!report.valid);
    let codes: Vec<&str> = report.issues.iter().map(|i| i.code.as_str()).collect();
    assert!(codes.contains(&"S1_CHANNEL_BUS_CYCLE"));
    assert!(codes.contains(&"S1_CHANNEL_VCA_KIND_INVALID"));
    assert!(codes.contains(&"S1_TRACK_FOLDER_CYCLE"));
    assert!(codes.contains(&"S1_TRACK_OUTPUT_MISSING"));
    assert!(codes.contains(&"S1_TRACK_MEDIA_MISSING"));
    assert!(codes.contains(&"S1_TRACK_MEDIA_KIND_MISMATCH"));
}

#[test]
fn xml_attribute_and_meta_line_parsing_work() {
    let line = r#"<Song version="5.2" host="PreSonus Studio One" hostVersion="6.6" title="Demo" sampleRate="96000" frameRate="29.97" tempo="118.5" timeSigNum="6" timeSigDen="8" bitDepth="32" />"#;
    let attrs = parse_song_xml_attributes(line);
    assert_eq!(attrs.get("version").map(String::as_str), Some("5.2"));
    assert_eq!(attrs.get("sampleRate").map(String::as_str), Some("96000"));

    let meta = validate_song_meta_xml_line(line);
    assert!(meta.is_ok());
    if let Ok(parsed) = meta {
        assert_eq!(parsed.sample_rate_hz, 96_000);
        assert_eq!(parsed.time_signature_num, 6);
        assert_eq!(parsed.time_signature_den, 8);
        assert_eq!(parsed.bit_depth, 32);
    }

    let missing = validate_song_meta_xml_line(r#"<Song version="5.2" />"#);
    assert!(missing.is_err());
    if let Err(msg) = missing {
        assert!(msg.contains("缺少必需的 XML 属性：sampleRate"));
    }
}

#[test]
fn track_routing_index_groups_and_sorts() {
    let doc = sample_valid_document();
    let index = build_track_routing_index(&doc);
    assert_eq!(
        index.get("ch-bus-vox"),
        Some(&vec![
            "tr-folder-vox".to_string(),
            "tr-vox-lead".to_string()
        ])
    );
    assert_eq!(index.get("ch-drums"), Some(&vec!["tr-drums".to_string()]));
    assert!(!index.contains_key("ch-main"));
}
