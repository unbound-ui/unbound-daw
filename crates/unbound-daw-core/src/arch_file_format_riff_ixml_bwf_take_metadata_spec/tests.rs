use std::collections::BTreeMap;

use super::{
    IxmlDocument, IxmlError, IxmlFileSet, IxmlRationalRate, IxmlSpeed, IxmlTakePatch,
    IxmlTimecodeFlag, IxmlTrack, IxmlTrackList, extract_ixml_chunk, extract_riff_chunk_index,
    parse_ixml_bytes, parse_ixml_from_wav, parse_ixml_str, patch_ixml_in_wav, remove_ixml_chunk,
    serialize_ixml, upsert_ixml_chunk, validate_document,
};

fn build_wav(chunks: &[([u8; 4], &[u8])]) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(b"WAVE");
    for (id, payload) in chunks {
        body.extend_from_slice(id);
        let len = payload.len() as u32;
        body.extend_from_slice(&len.to_le_bytes());
        body.extend_from_slice(payload);
        if (payload.len() & 1) == 1 {
            body.push(0);
        }
    }
    let mut out = Vec::with_capacity(8 + body.len());
    out.extend_from_slice(b"RIFF");
    let riff_size = body.len() as u32;
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(&body);
    out
}

fn sample_ixml() -> &'static str {
    concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
        "<BWFXML>",
        "<IXML_VERSION>1.5</IXML_VERSION>",
        "<PROJECT>NIGHT_HARBOR</PROJECT>",
        "<SCENE>12A</SCENE>",
        "<TAKE>04</TAKE>",
        "<TAPE>ROLL_03</TAPE>",
        "<CIRCLED>TRUE</CIRCLED>",
        "<WILD_TRACK>FALSE</WILD_TRACK>",
        "<UBITS>260512AA</UBITS>",
        "<NOTE>Boom &amp; Lav &lt;clean&gt;</NOTE>",
        "<SPEED>",
        "<MASTER_SPEED>24000/1001</MASTER_SPEED>",
        "<CURRENT_SPEED>24000/1001</CURRENT_SPEED>",
        "<TIMECODE_RATE>24000/1001</TIMECODE_RATE>",
        "<TIMECODE_FLAG>NDF</TIMECODE_FLAG>",
        "<FILE_SAMPLE_RATE>48000</FILE_SAMPLE_RATE>",
        "<AUDIO_BIT_DEPTH>24</AUDIO_BIT_DEPTH>",
        "<TIMESTAMP_SAMPLES_SINCE_MIDNIGHT_HI>1</TIMESTAMP_SAMPLES_SINCE_MIDNIGHT_HI>",
        "<TIMESTAMP_SAMPLES_SINCE_MIDNIGHT_LO>2048</TIMESTAMP_SAMPLES_SINCE_MIDNIGHT_LO>",
        "<TIMESTAMP_SAMPLE_RATE>48000</TIMESTAMP_SAMPLE_RATE>",
        "</SPEED>",
        "<FILE_SET>",
        "<TOTAL_FILES>2</TOTAL_FILES>",
        "<FILE_SET_INDEX>1</FILE_SET_INDEX>",
        "<FAMILY_NAME>DAY03</FAMILY_NAME>",
        "</FILE_SET>",
        "<TRACK_LIST>",
        "<TRACK_COUNT>2</TRACK_COUNT>",
        "<TRACK><CHANNEL_INDEX>1</CHANNEL_INDEX><INTERLEAVE_INDEX>1</INTERLEAVE_INDEX><NAME>Mix</NAME><FUNCTION>MIX</FUNCTION></TRACK>",
        "<TRACK><CHANNEL_INDEX>2</CHANNEL_INDEX><INTERLEAVE_INDEX>2</INTERLEAVE_INDEX><NAME>Boom 1</NAME><FUNCTION>BOOM</FUNCTION></TRACK>",
        "</TRACK_LIST>",
        "<CUSTOM_VENDOR>SOUNDDEV</CUSTOM_VENDOR>",
        "</BWFXML>"
    )
}

#[test]
fn parse_and_roundtrip_full_document() {
    let parsed = parse_ixml_str(sample_ixml());
    assert!(parsed.is_ok());
    let doc = match parsed {
        Ok(d) => d,
        Err(_) => return,
    };

    assert_eq!(doc.ixml_version.as_deref(), Some("1.5"));
    assert_eq!(doc.project.as_deref(), Some("NIGHT_HARBOR"));
    assert_eq!(doc.scene.as_deref(), Some("12A"));
    assert_eq!(doc.take.as_deref(), Some("04"));
    assert_eq!(doc.tape.as_deref(), Some("ROLL_03"));
    assert_eq!(doc.circled, Some(true));
    assert_eq!(doc.wild_track, Some(false));
    assert_eq!(doc.note.as_deref(), Some("Boom & Lav <clean>"));
    assert_eq!(doc.ubits.as_deref(), Some("260512AA"));
    assert_eq!(
        doc.extra_tags.get("CUSTOM_VENDOR").map(String::as_str),
        Some("SOUNDDEV")
    );

    let summary = doc.build_bwf_sync_summary();
    assert_eq!(summary.slate_label, "S12A-T04*");
    assert_eq!(summary.track_count, 2);
    assert_eq!(summary.timestamp_samples, Some((1u64 << 32) | 2048));
    assert_eq!(summary.timestamp_sample_rate, Some(48000));

    let serialized = serialize_ixml(&doc);
    assert!(serialized.contains("&amp;"));
    assert!(serialized.contains("&lt;clean&gt;"));
    let reparsed = parse_ixml_str(&serialized);
    assert_eq!(reparsed, Ok(doc));
}

#[test]
fn parse_with_bom_and_nul_terminator() {
    let mut raw = vec![0xEF, 0xBB, 0xBF];
    raw.extend_from_slice(sample_ixml().as_bytes());
    raw.push(0);
    raw.extend_from_slice(b"IGNORED_TRAILING");

    let parsed = parse_ixml_bytes(&raw);
    assert!(parsed.is_ok());
    if let Ok(doc) = parsed {
        assert_eq!(doc.scene.as_deref(), Some("12A"));
    }
}

#[test]
fn wav_insert_replace_and_remove_ixml_chunk() {
    let fmt_payload = [1u8, 0, 2, 0, 0x80, 0xBB, 0, 0, 0, 0xEE, 2, 0, 4, 0, 16, 0];
    let data_payload = [0x11u8, 0x22, 0x33];
    let wav = build_wav(&[(*b"fmt ", &fmt_payload), (*b"data", &data_payload)]);

    let empty = parse_ixml_from_wav(&wav);
    assert_eq!(empty, Ok(None));

    let doc = match parse_ixml_str(sample_ixml()) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let patched_wav = match patch_ixml_in_wav(&wav, &doc) {
        Ok(buf) => buf,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let extracted = extract_ixml_chunk(&patched_wav);
    assert!(matches!(extracted, Ok(Some(_))));

    let index = extract_riff_chunk_index(&patched_wav);
    assert!(index.is_ok());
    if let Ok(spans) = index {
        let ids: Vec<String> = spans.iter().map(|s| s.id_ascii()).collect();
        assert_eq!(ids, vec!["fmt ", "data", "iXML"]);
    }

    let mut updated = doc.clone();
    let mut track_names = BTreeMap::new();
    track_names.insert(2, String::from("Boom Overhead"));
    track_names.insert(3, String::from("Lav Actor A"));
    let patch = IxmlTakePatch {
        scene: Some(String::from("12B")),
        take: Some(String::from("05")),
        circled: Some(false),
        no_good: Some(true),
        track_names,
        ..IxmlTakePatch::default()
    };
    assert!(updated.apply_take_patch(&patch).is_ok());
    assert_eq!(updated.format_slate_label(), "S12B-T05!");

    let replaced_wav = match patch_ixml_in_wav(&patched_wav, &updated) {
        Ok(buf) => buf,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let reparsed = parse_ixml_from_wav(&replaced_wav);
    assert_eq!(reparsed, Ok(Some(updated)));

    let odd_xml = b"<BWFXML><SCENE>9</SCENE></BWFXML>";
    let odd_wav = match upsert_ixml_chunk(&wav, odd_xml) {
        Ok(buf) => buf,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(odd_wav.len() % 2, 0);

    let stripped = match remove_ixml_chunk(&replaced_wav) {
        Ok(buf) => buf,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(parse_ixml_from_wav(&stripped), Ok(None));
}

#[test]
fn validation_rejects_invalid_track_indices_and_ubits() {
    let dup_doc = IxmlDocument {
        track_list: IxmlTrackList {
            track_count: Some(2),
            tracks: vec![
                IxmlTrack {
                    channel_index: Some(1),
                    interleave_index: Some(1),
                    name: Some(String::from("A")),
                    function: None,
                    extra_tags: BTreeMap::new(),
                },
                IxmlTrack {
                    channel_index: Some(1),
                    interleave_index: Some(2),
                    name: Some(String::from("B")),
                    function: None,
                    extra_tags: BTreeMap::new(),
                },
            ],
        },
        ..IxmlDocument::default()
    };
    assert!(matches!(
        validate_document(&dup_doc),
        Err(IxmlError::ValidationFailed(_))
    ));

    let bad_count = IxmlDocument {
        track_list: IxmlTrackList {
            track_count: Some(4),
            tracks: vec![IxmlTrack {
                channel_index: Some(1),
                ..IxmlTrack::default()
            }],
        },
        ..IxmlDocument::default()
    };
    assert!(matches!(
        validate_document(&bad_count),
        Err(IxmlError::ValidationFailed(_))
    ));

    let bad_file_set = IxmlDocument {
        file_set: Some(IxmlFileSet {
            total_files: Some(2),
            file_set_index: Some(3),
            family_uid: None,
            family_name: None,
        }),
        ..IxmlDocument::default()
    };
    assert!(matches!(
        validate_document(&bad_file_set),
        Err(IxmlError::ValidationFailed(_))
    ));

    let bad_ubits = IxmlDocument {
        ubits: Some(String::from("ZZZZ")),
        ..IxmlDocument::default()
    };
    assert!(matches!(
        validate_document(&bad_ubits),
        Err(IxmlError::InvalidFieldValue { .. })
    ));

    let conflict = IxmlDocument {
        circled: Some(true),
        no_good: Some(true),
        ..IxmlDocument::default()
    };
    assert!(conflict.has_flag_conflict());
}

#[test]
fn speed_and_xml_syntax_error_paths() {
    assert_eq!(IxmlTimecodeFlag::parse_str("df"), Ok(IxmlTimecodeFlag::Df));
    assert!(IxmlTimecodeFlag::parse_str("BAD").is_err());

    let rate = IxmlRationalRate::parse_str("30000/1001");
    assert_eq!(
        rate,
        Ok(IxmlRationalRate {
            numerator: 30000,
            denominator: 1001
        })
    );
    assert!(IxmlRationalRate::parse_str("0/1").is_err());

    let bad_root = parse_ixml_str("<OTHER><SCENE>1</SCENE></OTHER>");
    assert!(matches!(bad_root, Err(IxmlError::UnexpectedRootTag(_))));

    let mismatched = parse_ixml_str("<BWFXML><SCENE>1</TAKE></BWFXML>");
    assert!(matches!(mismatched, Err(IxmlError::XmlSyntax(_))));

    let unclosed = parse_ixml_str("<BWFXML><SCENE>1</BWFXML>");
    assert!(matches!(unclosed, Err(IxmlError::XmlSyntax(_))));

    let bad_riff = extract_riff_chunk_index(b"NOPE0000WAVE");
    assert!(matches!(bad_riff, Err(IxmlError::InvalidRiffHeader(_))));

    let speed = IxmlSpeed {
        timestamp_samples_since_midnight_hi: Some(0),
        timestamp_samples_since_midnight_lo: Some(48000),
        ..IxmlSpeed::default()
    };
    assert_eq!(speed.timestamp_samples_u64(), Some(48000));
}
