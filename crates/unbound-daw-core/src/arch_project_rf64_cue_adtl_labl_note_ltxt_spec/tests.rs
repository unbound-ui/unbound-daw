use super::*;

#[test]
fn roundtrip_encode_decode_with_even_padding() {
    let policy = NormalizationPolicy::default();
    let list = AdtlList {
        labels: vec![
            LablEntry {
                cue_point_id: 1,
                text: String::from("主歌开始"),
            },
            LablEntry {
                cue_point_id: 2,
                text: String::from("ABC"),
            },
        ],
        notes: vec![NoteEntry {
            cue_point_id: 1,
            text: String::from("第一行\r\n第二行"),
        }],
        labeled_texts: vec![LtxtEntry {
            cue_point_id: 1,
            sample_length: 48000,
            purpose_id: *b"rgn ",
            country: 1,
            language: 9,
            dialect: 1,
            code_page: 65001,
            text: String::from("副歌区间"),
        }],
        unknown_subchunks: vec![UnknownSubchunk {
            chunk_id: *b"file",
            data: vec![1, 2, 3],
        }],
    };

    let encoded = encode_adtl_chunk(&list, &policy);
    assert!(encoded.is_ok());
    let bytes = match encoded {
        Ok(b) => b,
        Err(_) => return,
    };
    assert_eq!(&bytes[0..4], b"LIST");
    assert_eq!(&bytes[8..12], b"adtl");

    let decoded = decode_adtl_chunk(&bytes, &policy);
    assert!(decoded.is_ok());
    let roundtrip = match decoded {
        Ok(d) => d,
        Err(_) => return,
    };
    assert_eq!(roundtrip.labels.len(), 2);
    assert_eq!(roundtrip.labels[0].text, "主歌开始");
    assert_eq!(roundtrip.labels[1].text, "ABC");
    assert_eq!(roundtrip.notes[0].text, "第一行\n第二行");
    assert_eq!(roundtrip.labeled_texts[0].purpose_id, *b"rgn ");
    assert_eq!(roundtrip.labeled_texts[0].sample_length, 48000);
    assert_eq!(roundtrip.unknown_subchunks.len(), 1);
    assert_eq!(roundtrip.unknown_subchunks[0].data, vec![1, 2, 3]);
}

#[test]
fn encoding_normalization_bom_cp1252_and_control_chars() {
    let mut policy = NormalizationPolicy::default();
    policy.line_ending = LineEndingPolicy::Lf;
    policy.trim_outer_whitespace = true;

    let raw_utf8 = b"\xEF\xBB\xBF  hello\x07\r\nworld\r!\0\0";
    let norm = normalize_text_bytes(raw_utf8, TextEncoding::Utf8, &policy);
    assert!(norm.is_ok());
    if let Ok(res) = norm {
        assert_eq!(res.value, "hello\nworld\n!");
        assert!(res.stripped_bom);
        assert_eq!(res.removed_control_chars, 1);
        assert_eq!(res.line_endings_normalized, 2);
    }

    let raw_cp1252 = b"\x80 12.5 \x96 OK\0";
    let cp_res = normalize_text_bytes(raw_cp1252, TextEncoding::Windows1252, &policy);
    assert!(cp_res.is_ok());
    if let Ok(res) = cp_res {
        assert_eq!(res.value, "\u{20AC} 12.5 \u{2013} OK");
    }

    let ascii_err = normalize_text_bytes(b"ok\x81", TextEncoding::Ascii, &policy);
    assert!(matches!(
        ascii_err,
        Err(AdtlSpecError::InvalidAsciiByte {
            byte: 0x81,
            offset: 2
        })
    ));
}

#[test]
fn reject_invalid_headers_and_bad_padding() {
    let policy = NormalizationPolicy::default();
    let short = decode_adtl_chunk(b"LIST\x04", &policy);
    assert!(matches!(short, Err(AdtlSpecError::ChunkTooShort { .. })));

    let wrong_list = decode_adtl_chunk(b"RIFF\x04\x00\x00\x00adtl", &policy);
    assert!(matches!(
        wrong_list,
        Err(AdtlSpecError::InvalidListFourCc { .. })
    ));

    let wrong_type = decode_adtl_chunk(b"LIST\x04\x00\x00\x00INFO", &policy);
    assert!(matches!(
        wrong_type,
        Err(AdtlSpecError::InvalidListType { .. })
    ));

    let mut bad_pad = Vec::new();
    bad_pad.extend_from_slice(b"adtl");
    bad_pad.extend_from_slice(b"labl");
    bad_pad.extend_from_slice(&5u32.to_le_bytes());
    bad_pad.extend_from_slice(&1u32.to_le_bytes());
    bad_pad.push(b'A');
    bad_pad.push(0xFF);
    let pad_err = decode_adtl_payload(&bad_pad, &policy);
    assert!(matches!(
        pad_err,
        Err(AdtlSpecError::NonZeroPaddingByte { byte: 0xFF, .. })
    ));
}

#[test]
fn validate_cues_region_bounds_and_audit() {
    let cues = vec![
        CuePointRef {
            id: 10,
            sample_offset: 1000,
        },
        CuePointRef {
            id: 20,
            sample_offset: 5000,
        },
    ];
    let list = AdtlList {
        labels: vec![
            LablEntry {
                cue_point_id: 10,
                text: String::from("导入"),
            },
            LablEntry {
                cue_point_id: 99,
                text: String::from("孤立"),
            },
        ],
        notes: vec![NoteEntry {
            cue_point_id: 20,
            text: String::from("备注"),
        }],
        labeled_texts: vec![LtxtEntry {
            cue_point_id: 10,
            sample_length: 2000,
            purpose_id: *b"rgn ",
            country: 0,
            language: 0,
            dialect: 0,
            code_page: 65001,
            text: String::from("区段"),
        }],
        unknown_subchunks: Vec::new(),
    };

    let err = validate_against_cues(&list, &cues, 10000);
    assert!(matches!(
        err,
        Err(AdtlSpecError::OrphanCueReference { cue_point_id: 99 })
    ));

    let audit = audit_adtl_list(&list, &cues);
    assert_eq!(audit.label_count, 2);
    assert_eq!(audit.note_count, 1);
    assert_eq!(audit.ltxt_count, 1);
    assert!(audit.orphan_cue_ids.contains(&99));
    assert!(!audit.requires_rf64_ds64);
    assert!(needs_rf64_ds64((u32::MAX as u64) + 1));

    let valid_list = AdtlList {
        labels: vec![LablEntry {
            cue_point_id: 10,
            text: String::from("导入"),
        }],
        notes: Vec::new(),
        labeled_texts: vec![LtxtEntry {
            cue_point_id: 20,
            sample_length: 6000,
            purpose_id: *b"rgn ",
            country: 0,
            language: 0,
            dialect: 0,
            code_page: 65001,
            text: String::from("越界"),
        }],
        unknown_subchunks: Vec::new(),
    };
    let bounds_err = validate_against_cues(&valid_list, &cues, 10000);
    assert!(matches!(
        bounds_err,
        Err(AdtlSpecError::RegionOutOfBounds {
            cue_point_id: 20,
            start: 5000,
            length: 6000,
            total_frames: 10000
        })
    ));
}

#[test]
fn region_annotations_merge_and_fingerprint_determinism() {
    let cues = vec![
        CuePointRef {
            id: 1,
            sample_offset: 0,
        },
        CuePointRef {
            id: 2,
            sample_offset: 4096,
        },
    ];
    let a = AdtlList {
        labels: vec![LablEntry {
            cue_point_id: 2,
            text: String::from("B"),
        }],
        notes: vec![NoteEntry {
            cue_point_id: 1,
            text: String::from("n1"),
        }],
        labeled_texts: Vec::new(),
        unknown_subchunks: Vec::new(),
    };
    let b = AdtlList {
        labels: vec![LablEntry {
            cue_point_id: 1,
            text: String::from("A"),
        }],
        notes: vec![
            NoteEntry {
                cue_point_id: 1,
                text: String::from("n1"),
            },
            NoteEntry {
                cue_point_id: 1,
                text: String::from("n2"),
            },
        ],
        labeled_texts: vec![LtxtEntry {
            cue_point_id: 2,
            sample_length: 512,
            purpose_id: *b"rgn ",
            country: 0,
            language: 0,
            dialect: 0,
            code_page: 65001,
            text: String::from("loop"),
        }],
        unknown_subchunks: Vec::new(),
    };

    let merged = merge_adtl_lists(&a, &b);
    assert_eq!(merged.labels.len(), 2);
    assert_eq!(merged.labels[0].cue_point_id, 1);
    assert_eq!(merged.notes.len(), 2);

    let mut reordered = merged.clone();
    reordered.labels.reverse();
    reordered.notes.reverse();
    assert_eq!(
        deterministic_fingerprint(&merged),
        deterministic_fingerprint(&reordered)
    );

    let regions = build_region_annotations(&merged, &cues);
    assert_eq!(regions.len(), 2);
    assert_eq!(regions[&2].sample_length, Some(512));
    assert_eq!(regions[&1].notes, vec!["n1", "n2"]);
}
