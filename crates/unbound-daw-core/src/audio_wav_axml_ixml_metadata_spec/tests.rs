use std::collections::BTreeMap;

use super::{
    AlignmentIssueKind, AxmlDocument, IxmlDocument, MetadataSpecError, RiffChunk, SpeedMetadata,
    TimecodeFlag, TimecodeRate, TrackEntry, TrackFunction, TrackList,
    check_multitrack_slate_alignment, decode_axml_riff_chunk, decode_ixml_riff_chunk,
    decode_riff_chunk_sequence, encode_axml_riff_chunk, encode_ixml_riff_chunk,
    encode_riff_chunk_sequence, escape_xml_text, merge_monophonic_ixml_tracks, unescape_xml_text,
    validate_xml_security,
};

fn build_sample_ixml() -> Result<IxmlDocument, MetadataSpecError> {
    let speed = SpeedMetadata::standard_broadcast(
        TimecodeRate::fps_29_97(),
        TimecodeFlag::DropFrame,
        48_000,
        24,
        1_728_000_000,
    )?;
    let track_list = TrackList::new(vec![
        TrackEntry {
            channel_index: 1,
            interleave_index: 1,
            name: String::from("主混音 <L&R>"),
            function: TrackFunction::MixMono,
        },
        TrackEntry {
            channel_index: 2,
            interleave_index: 2,
            name: String::from("挑杆 \"主麦\""),
            function: TrackFunction::Boom,
        },
        TrackEntry {
            channel_index: 3,
            interleave_index: 3,
            name: String::from("胸麦'主角'"),
            function: TrackFunction::Lavalier,
        },
    ])?;
    let mut extra_tags = BTreeMap::new();
    extra_tags.insert(String::from("USER_LOCATION"), String::from("摄影棚 A-2"));
    Ok(IxmlDocument {
        ixml_version: String::from("1.5"),
        project: String::from("夜航船"),
        scene: String::from("12A"),
        take: String::from("04"),
        tape: String::from("DAY03"),
        circled: true,
        file_uid: Some(String::from("SND-20270101-0004")),
        ubits: Some(String::from("01012027")),
        note: Some(String::from("同期对白清晰 & 现场空调已关")),
        speed,
        track_list,
        extra_tags,
    })
}

fn build_sample_axml() -> AxmlDocument {
    let mut properties = BTreeMap::new();
    properties.insert(String::from("BROADCAST_PROFILE"), String::from("EBU-R128"));
    properties.insert(
        String::from("RECORDING_GEAR"),
        String::from("SoundDevices 888"),
    );
    AxmlDocument {
        schema_urn: String::from("urn:ebu:metadata-schema:ebuCore_2012"),
        document_id: String::from("AXML-DOC-001"),
        title: String::from("夜航船 第12A场 第4镜"),
        creator: Some(String::from("同期录音组")),
        description: Some(String::from("主对白与环境声 <原始母带>")),
        isrc: Some(String::from("CN-A01-27-00012")),
        originator_reference: Some(String::from("UBDAW20270101001")),
        properties,
    }
}

#[test]
fn ixml_xml_and_riff_roundtrip_preserves_all_fields() -> Result<(), MetadataSpecError> {
    let doc = build_sample_ixml()?;
    let xml = doc.to_xml()?;
    assert!(xml.contains("&lt;L&amp;R&gt;"));
    assert!(xml.contains("&quot;主麦&quot;"));
    assert!(xml.contains("&apos;主角&apos;"));

    let parsed = IxmlDocument::from_xml(&xml)?;
    assert_eq!(parsed, doc);

    let riff_bytes = encode_ixml_riff_chunk(&doc)?;
    assert_eq!(riff_bytes.len() % 2, 0);
    assert_eq!(&riff_bytes[0..4], b"iXML");

    let decoded = decode_ixml_riff_chunk(&riff_bytes)?;
    assert_eq!(decoded, doc);

    let name_map = decoded.track_list.channel_name_map();
    assert_eq!(name_map.get(&1).map(String::as_str), Some("主混音 <L&R>"));
    assert_eq!(name_map.get(&2).map(String::as_str), Some("挑杆 \"主麦\""));
    assert_eq!(name_map.get(&3).map(String::as_str), Some("胸麦'主角'"));

    let func_map = decoded.track_list.function_map();
    assert_eq!(func_map.get(&2), Some(&TrackFunction::Boom));
    assert_eq!(
        decoded
            .track_list
            .find_by_channel_index(3)
            .map(|t| t.name.as_str()),
        Some("胸麦'主角'")
    );
    Ok(())
}

#[test]
fn axml_xml_and_riff_roundtrip_preserves_all_fields() -> Result<(), MetadataSpecError> {
    let doc = build_sample_axml();
    let xml = doc.to_xml()?;
    assert!(xml.contains("&lt;原始母带&gt;"));

    let parsed = AxmlDocument::from_xml(&xml)?;
    assert_eq!(parsed, doc);

    let riff_bytes = encode_axml_riff_chunk(&doc)?;
    assert_eq!(riff_bytes.len() % 2, 0);
    assert_eq!(&riff_bytes[0..4], b"axml");

    let decoded = decode_axml_riff_chunk(&riff_bytes)?;
    assert_eq!(decoded, doc);
    Ok(())
}

#[test]
fn riff_odd_payload_enforces_two_byte_even_alignment() -> Result<(), MetadataSpecError> {
    let odd_chunk = RiffChunk::new(*b"iXML", b"12345".to_vec())?;
    let encoded = odd_chunk.encode()?;
    assert_eq!(encoded.len(), 14);
    assert_eq!(encoded[13], 0x00);

    let (decoded, consumed) = RiffChunk::decode(&encoded)?;
    assert_eq!(consumed, 14);
    assert_eq!(decoded, odd_chunk);

    let mut corrupted = encoded.clone();
    corrupted[13] = 0xFF;
    let err = RiffChunk::decode(&corrupted);
    assert!(matches!(err, Err(MetadataSpecError::RiffChunkError { .. })));

    let even_chunk = RiffChunk::new(*b"axml", b"ABCD".to_vec())?;
    let seq_bytes = encode_riff_chunk_sequence(&[odd_chunk.clone(), even_chunk.clone()])?;
    assert_eq!(seq_bytes.len(), 14 + 12);
    let decoded_seq = decode_riff_chunk_sequence(&seq_bytes)?;
    assert_eq!(decoded_seq, vec![odd_chunk, even_chunk]);
    Ok(())
}

#[test]
fn timecode_rate_fraction_and_drop_frame_validation() -> Result<(), MetadataSpecError> {
    let parsed_23976 = TimecodeRate::from_ixml_fraction("24000/1001")?;
    assert_eq!(parsed_23976, TimecodeRate::fps_23_976());
    assert!(!parsed_23976.supports_drop_frame());

    let parsed_5994 = TimecodeRate::from_ixml_fraction("60000/1001")?;
    assert_eq!(parsed_5994, TimecodeRate::fps_59_94());
    assert!(parsed_5994.supports_drop_frame());

    let equiv_25 = TimecodeRate::new(50, 2)?;
    assert_eq!(equiv_25.normalized(), TimecodeRate::fps_25());

    let df_on_25 = SpeedMetadata::standard_broadcast(
        TimecodeRate::fps_25(),
        TimecodeFlag::DropFrame,
        48_000,
        24,
        0,
    );
    assert!(matches!(
        df_on_25,
        Err(MetadataSpecError::DropFrameRateMismatch {
            numerator: 25,
            denominator: 1
        })
    ));

    let bad_zero = TimecodeRate::new(24, 0);
    assert!(matches!(
        bad_zero,
        Err(MetadataSpecError::InvalidTimecodeRate { .. })
    ));

    let mut varispeed = SpeedMetadata::standard_broadcast(
        TimecodeRate::fps_24(),
        TimecodeFlag::NonDropFrame,
        48_000,
        24,
        4_294_967_296 + 123,
    )?;
    assert!(!varispeed.is_varispeed());
    assert_eq!(varispeed.timestamp_samples_since_midnight(), 4_294_967_419);
    varispeed.current_speed = TimecodeRate::fps_25();
    assert!(varispeed.is_varispeed());
    varispeed.set_timestamp_samples_since_midnight(9_000_000_000);
    assert_eq!(varispeed.timestamp_samples_since_midnight(), 9_000_000_000);
    Ok(())
}

#[test]
fn xml_entity_escaping_and_security_guards() -> Result<(), MetadataSpecError> {
    let original = "A & B < C > \"D\" 'E'";
    let escaped = escape_xml_text(original)?;
    assert_eq!(escaped, "A &amp; B &lt; C &gt; &quot;D&quot; &apos;E&apos;");
    assert_eq!(unescape_xml_text(&escaped)?, original);
    assert_eq!(unescape_xml_text("&#65;&#x42;")?, "AB");

    let xxe_entity = unescape_xml_text("&secret;");
    assert!(matches!(
        xxe_entity,
        Err(MetadataSpecError::XmlEntityError { .. })
    ));

    let unclosed_entity = unescape_xml_text("abc &amp");
    assert!(matches!(
        unclosed_entity,
        Err(MetadataSpecError::XmlEntityError { .. })
    ));

    let ctrl_char = escape_xml_text("abc\u{0007}def");
    assert!(matches!(
        ctrl_char,
        Err(MetadataSpecError::XmlEntityError { .. })
    ));

    let doctype_xml = "<!DOCTYPE BWFXML [<!ENTITY xxe SYSTEM \"file:etc\">]><BWFXML></BWFXML>";
    assert!(matches!(
        validate_xml_security(doctype_xml),
        Err(MetadataSpecError::XmlEntityError { .. })
    ));
    assert!(matches!(
        IxmlDocument::from_xml(doctype_xml),
        Err(MetadataSpecError::XmlEntityError { .. })
    ));
    Ok(())
}

#[test]
fn track_list_rejects_duplicates_and_non_contiguous_interleave() {
    let dup_ch = TrackList::new(vec![
        TrackEntry {
            channel_index: 1,
            interleave_index: 1,
            name: String::from("轨1"),
            function: TrackFunction::Boom,
        },
        TrackEntry {
            channel_index: 1,
            interleave_index: 2,
            name: String::from("轨2"),
            function: TrackFunction::Lavalier,
        },
    ]);
    assert!(matches!(
        dup_ch,
        Err(MetadataSpecError::DuplicateChannelIndex { channel_index: 1 })
    ));

    let gap_interleave = TrackList::new(vec![
        TrackEntry {
            channel_index: 1,
            interleave_index: 1,
            name: String::from("轨1"),
            function: TrackFunction::Boom,
        },
        TrackEntry {
            channel_index: 2,
            interleave_index: 3,
            name: String::from("轨2"),
            function: TrackFunction::Lavalier,
        },
    ]);
    assert!(matches!(
        gap_interleave,
        Err(MetadataSpecError::InvalidTrackIndex { .. })
    ));
}

#[test]
fn multitrack_slate_alignment_and_merge_succeeds_for_matching_mono_files()
-> Result<(), MetadataSpecError> {
    let speed = SpeedMetadata::standard_broadcast(
        TimecodeRate::fps_25(),
        TimecodeFlag::NonDropFrame,
        48_000,
        24,
        86_400_000,
    )?;

    let mono_ch3 = IxmlDocument {
        ixml_version: String::from("1.5"),
        project: String::from("晨光"),
        scene: String::from("05B"),
        take: String::from("02"),
        tape: String::from("R01"),
        circled: true,
        file_uid: Some(String::from("UID-CH3")),
        ubits: Some(String::from("AABBCCDD")),
        note: None,
        speed: speed.clone(),
        track_list: TrackList::new(vec![TrackEntry {
            channel_index: 3,
            interleave_index: 1,
            name: String::from("胸麦乙"),
            function: TrackFunction::Lavalier,
        }])?,
        extra_tags: BTreeMap::new(),
    };

    let mono_ch1 = IxmlDocument {
        file_uid: Some(String::from("UID-CH1")),
        track_list: TrackList::new(vec![TrackEntry {
            channel_index: 1,
            interleave_index: 1,
            name: String::from("挑杆主"),
            function: TrackFunction::Boom,
        }])?,
        ..mono_ch3.clone()
    };

    let mono_ch2 = IxmlDocument {
        file_uid: Some(String::from("UID-CH2")),
        track_list: TrackList::new(vec![TrackEntry {
            channel_index: 2,
            interleave_index: 1,
            name: String::from("胸麦甲"),
            function: TrackFunction::Lavalier,
        }])?,
        ..mono_ch3.clone()
    };

    let sources = vec![mono_ch3, mono_ch1, mono_ch2];
    let report = check_multitrack_slate_alignment(&sources);
    assert!(report.is_aligned);
    assert_eq!(report.source_count, 3);
    assert_eq!(report.total_track_count, 3);
    assert_eq!(
        report.merged_channel_names.get(&1).map(String::as_str),
        Some("挑杆主")
    );
    assert_eq!(
        report.merged_channel_names.get(&2).map(String::as_str),
        Some("胸麦甲")
    );
    assert_eq!(
        report.merged_channel_names.get(&3).map(String::as_str),
        Some("胸麦乙")
    );

    let merged = merge_monophonic_ixml_tracks(&sources)?;
    assert_eq!(merged.track_list.tracks.len(), 3);
    assert_eq!(merged.track_list.tracks[0].channel_index, 1);
    assert_eq!(merged.track_list.tracks[0].interleave_index, 1);
    assert_eq!(merged.track_list.tracks[1].channel_index, 2);
    assert_eq!(merged.track_list.tracks[1].interleave_index, 2);
    assert_eq!(merged.track_list.tracks[2].channel_index, 3);
    assert_eq!(merged.track_list.tracks[2].interleave_index, 3);
    Ok(())
}

#[test]
fn multitrack_slate_alignment_detects_conflicts() -> Result<(), MetadataSpecError> {
    let base = build_sample_ixml()?;
    let mut mismatch = base.clone();
    mismatch.scene = String::from("99Z");
    mismatch.speed.file_sample_rate = 96_000;
    mismatch.speed.set_timestamp_samples_since_midnight(12_345);

    let report = check_multitrack_slate_alignment(&[base.clone(), mismatch.clone()]);
    assert!(!report.is_aligned);
    let kinds: Vec<AlignmentIssueKind> = report.issues.iter().map(|i| i.kind).collect();
    assert!(kinds.contains(&AlignmentIssueKind::SceneMismatch));
    assert!(kinds.contains(&AlignmentIssueKind::SampleRateMismatch));
    assert!(kinds.contains(&AlignmentIssueKind::TimestampStartMismatch));
    assert!(kinds.contains(&AlignmentIssueKind::DuplicateChannelAcrossSources));

    let merge_err = merge_monophonic_ixml_tracks(&[base, mismatch]);
    assert!(matches!(
        merge_err,
        Err(MetadataSpecError::AlignmentConflict { .. })
    ));

    let empty_report = check_multitrack_slate_alignment(&[]);
    assert!(!empty_report.is_aligned);
    assert_eq!(
        empty_report.issues[0].kind,
        AlignmentIssueKind::EmptySourceList
    );
    Ok(())
}

#[test]
fn all_error_displays_are_simplified_chinese() {
    let samples = vec![
        MetadataSpecError::EmptyField {
            field: String::from("PROJECT"),
        },
        MetadataSpecError::InvalidTimecodeRate {
            numerator: 0,
            denominator: 1,
        },
        MetadataSpecError::DropFrameRateMismatch {
            numerator: 24,
            denominator: 1,
        },
        MetadataSpecError::InvalidSampleRate {
            field: String::from("FILE_SAMPLE_RATE"),
            value: 100,
        },
        MetadataSpecError::InvalidBitDepth { value: 8 },
        MetadataSpecError::XmlEntityError {
            detail: String::from("测试错误"),
        },
        MetadataSpecError::RiffChunkError {
            detail: String::from("长度不足"),
        },
        MetadataSpecError::AlignmentConflict {
            detail: String::from("场号不一致"),
        },
    ];
    for err in samples {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(
            text.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
    }
}
