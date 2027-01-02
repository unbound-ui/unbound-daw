use super::{FlacSpecError, SeekPoint, SeekTable, VorbisCommentBlock};
use std::collections::BTreeSet;

#[test]
fn seek_table_roundtrip_and_lookup_floor() {
    let table = SeekTable::new(vec![
        SeekPoint {
            sample_number: 0,
            stream_offset: 0,
            frame_samples: 4096,
        },
        SeekPoint {
            sample_number: 44100,
            stream_offset: 12000,
            frame_samples: 4096,
        },
        SeekPoint {
            sample_number: 88200,
            stream_offset: 25600,
            frame_samples: 4096,
        },
        SeekPoint::placeholder(),
    ]);
    assert_eq!(SeekTable::block_type(), 3);
    assert_eq!(table.validate(Some(100_000), Some(30_000)), Ok(()));

    let encoded = match table.encode() {
        Ok(bytes) => bytes,
        Err(err) => {
            assert!(false, "编码失败: {err}");
            return;
        }
    };
    assert_eq!(encoded.len(), 72);

    let decoded = match SeekTable::parse(&encoded) {
        Ok(parsed) => parsed,
        Err(err) => {
            assert!(false, "解析失败: {err}");
            return;
        }
    };
    assert_eq!(decoded, table);

    assert_eq!(decoded.lookup_floor(0), Some(table.points[0]));
    assert_eq!(decoded.lookup_floor(44099), Some(table.points[0]));
    assert_eq!(decoded.lookup_floor(44100), Some(table.points[1]));
    assert_eq!(decoded.lookup_floor(99999), Some(table.points[2]));
}

#[test]
fn seek_table_rejects_invalid_length_and_ordering() {
    assert!(matches!(
        SeekTable::parse(&[0u8; 17]),
        Err(FlacSpecError::InvalidBlockLength {
            expected_multiple: 18,
            actual: 17
        })
    ));

    let dup = SeekTable::new(vec![
        SeekPoint {
            sample_number: 4096,
            stream_offset: 100,
            frame_samples: 4096,
        },
        SeekPoint {
            sample_number: 4096,
            stream_offset: 200,
            frame_samples: 4096,
        },
    ]);
    assert!(matches!(
        dup.validate(None, None),
        Err(FlacSpecError::DuplicateSeekSample {
            sample_number: 4096,
            index: 1
        })
    ));

    let unsorted = SeekTable::new(vec![
        SeekPoint {
            sample_number: 8192,
            stream_offset: 100,
            frame_samples: 4096,
        },
        SeekPoint {
            sample_number: 4096,
            stream_offset: 200,
            frame_samples: 4096,
        },
    ]);
    assert!(matches!(
        unsorted.validate(None, None),
        Err(FlacSpecError::UnsortedSeekPoints {
            prev_sample: 8192,
            current_sample: 4096,
            index: 1
        })
    ));

    let bad_offset = SeekTable::new(vec![
        SeekPoint {
            sample_number: 0,
            stream_offset: 500,
            frame_samples: 4096,
        },
        SeekPoint {
            sample_number: 4096,
            stream_offset: 500,
            frame_samples: 4096,
        },
    ]);
    assert!(matches!(
        bad_offset.validate(None, None),
        Err(FlacSpecError::NonMonotonicStreamOffset {
            prev_offset: 500,
            current_offset: 500,
            index: 1
        })
    ));
}

#[test]
fn seek_table_rejects_placeholder_before_valid_and_out_of_range() {
    let mid_placeholder = SeekTable::new(vec![
        SeekPoint::placeholder(),
        SeekPoint {
            sample_number: 0,
            stream_offset: 0,
            frame_samples: 4096,
        },
    ]);
    assert!(matches!(
        mid_placeholder.validate(None, None),
        Err(FlacSpecError::PlaceholderBeforeValidPoint { index: 1 })
    ));

    let zero_samples = SeekTable::new(vec![SeekPoint {
        sample_number: 0,
        stream_offset: 0,
        frame_samples: 0,
    }]);
    assert!(matches!(
        zero_samples.validate(None, None),
        Err(FlacSpecError::ZeroFrameSamples { index: 0 })
    ));

    let oob_sample = SeekTable::new(vec![SeekPoint {
        sample_number: 10_000,
        stream_offset: 0,
        frame_samples: 4096,
    }]);
    assert!(matches!(
        oob_sample.validate(Some(10_000), None),
        Err(FlacSpecError::SeekSampleOutOfRange {
            sample_number: 10_000,
            total_samples: 10_000,
            index: 0
        })
    ));

    let oob_offset = SeekTable::new(vec![SeekPoint {
        sample_number: 0,
        stream_offset: 2048,
        frame_samples: 4096,
    }]);
    assert!(matches!(
        oob_offset.validate(Some(5000), Some(2048)),
        Err(FlacSpecError::SeekOffsetOutOfRange {
            stream_offset: 2048,
            audio_bytes_len: 2048,
            index: 0
        })
    ));
}

#[test]
fn seek_table_build_uniform_selects_interval_frames() {
    let frames = vec![
        (0, 0, 1024),
        (1024, 300, 1024),
        (2048, 600, 1024),
        (3072, 950, 1024),
        (4096, 1300, 1024),
        (5120, 1600, 1024),
    ];
    let built = match SeekTable::build_uniform(6144, 2000, &frames) {
        Ok(table) => table,
        Err(err) => {
            assert!(false, "构建失败: {err}");
            return;
        }
    };
    assert_eq!(built.points.len(), 3);
    assert_eq!(built.points[0].sample_number, 0);
    assert_eq!(built.points[1].sample_number, 2048);
    assert_eq!(built.points[2].sample_number, 4096);
    assert_eq!(built.lookup_floor(3500), Some(built.points[1]));
}

#[test]
fn seek_point_decode_checks_eof() {
    assert!(matches!(
        SeekPoint::decode(&[0u8; 4]),
        Err(FlacSpecError::UnexpectedEof {
            needed: 18,
            remaining: 4
        })
    ));
}

#[test]
fn vorbis_comment_roundtrip_and_case_folding() {
    assert_eq!(VorbisCommentBlock::block_type(), 4);
    let mut block = match VorbisCommentBlock::new("unbound-daw 1.0") {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "创建失败: {err}");
            return;
        }
    };
    assert!(block.insert("title", "测试音轨").is_ok());
    assert!(block.insert("artist", "甲").is_ok());
    assert!(block.insert("ARTIST", "乙").is_ok());
    assert!(block.set_unique("tracknumber", "3/12").is_ok());
    assert_eq!(block.entry_count(), 4);
    assert_eq!(block.get_first("TITLE"), Some("测试音轨"));
    assert_eq!(
        block.get_all("artist"),
        Some(&["甲".to_owned(), "乙".to_owned()][..])
    );

    let encoded = match block.encode() {
        Ok(bytes) => bytes,
        Err(err) => {
            assert!(false, "编码失败: {err}");
            return;
        }
    };
    let parsed = match VorbisCommentBlock::parse(&encoded) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "解析失败: {err}");
            return;
        }
    };
    assert_eq!(parsed, block);
    assert_eq!(parsed.keys(), vec!["ARTIST", "TITLE", "TRACKNUMBER"]);

    let mut unique = BTreeSet::new();
    unique.insert("TITLE".to_owned());
    unique.insert("TRACKNUMBER".to_owned());
    assert_eq!(parsed.validate_standard_keys(&unique), Ok(()));
}

#[test]
fn vorbis_comment_validation_errors() {
    let mut block = match VorbisCommentBlock::new("vendor") {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "创建失败: {err}");
            return;
        }
    };
    assert!(matches!(
        block.insert("", "v"),
        Err(FlacSpecError::EmptyFieldName)
    ));
    assert!(matches!(
        block.insert("BAD=NAME", "v"),
        Err(FlacSpecError::InvalidFieldName { .. })
    ));
    assert!(matches!(
        block.insert("中文键", "v"),
        Err(FlacSpecError::InvalidFieldName { .. })
    ));

    assert!(block.insert("TITLE", "A").is_ok());
    assert!(block.insert("title", "B").is_ok());
    let mut unique = BTreeSet::new();
    unique.insert("title".to_owned());
    assert!(matches!(
        block.validate_standard_keys(&unique),
        Err(FlacSpecError::DuplicateUniqueTag { name }) if name == "TITLE"
    ));

    assert!(block.remove("TITLE").is_some());
    assert!(block.set_unique("TRACKNUMBER", "0").is_ok());
    assert!(matches!(
        block.validate_standard_keys(&unique),
        Err(FlacSpecError::InvalidNumericTag { name, value })
            if name == "TRACKNUMBER" && value == "0"
    ));

    assert!(block.set_unique("TRACKNUMBER", "2/abc").is_ok());
    assert!(matches!(
        block.validate_standard_keys(&unique),
        Err(FlacSpecError::InvalidNumericTag { name, value })
            if name == "TRACKNUMBER" && value == "2/abc"
    ));
}

#[test]
fn vorbis_comment_parse_rejects_missing_equals_utf8_and_trailing_bytes() {
    let mut missing_eq = Vec::new();
    missing_eq.extend_from_slice(&3u32.to_le_bytes());
    missing_eq.extend_from_slice(b"app");
    missing_eq.extend_from_slice(&1u32.to_le_bytes());
    missing_eq.extend_from_slice(&5u32.to_le_bytes());
    missing_eq.extend_from_slice(b"NOEQV");
    assert!(matches!(
        VorbisCommentBlock::parse(&missing_eq),
        Err(FlacSpecError::MissingEqualsSeparator { index: 0 })
    ));

    let mut bad_utf8 = Vec::new();
    bad_utf8.extend_from_slice(&2u32.to_le_bytes());
    bad_utf8.extend_from_slice(&[0xFF, 0xFE]);
    bad_utf8.extend_from_slice(&0u32.to_le_bytes());
    assert!(matches!(
        VorbisCommentBlock::parse(&bad_utf8),
        Err(FlacSpecError::InvalidUtf8Field {
            field: "厂商标识"
        })
    ));

    let mut trailing = Vec::new();
    trailing.extend_from_slice(&2u32.to_le_bytes());
    trailing.extend_from_slice(b"ok");
    trailing.extend_from_slice(&0u32.to_le_bytes());
    trailing.push(0x99);
    assert!(matches!(
        VorbisCommentBlock::parse(&trailing),
        Err(FlacSpecError::TrailingBytes { remaining: 1 })
    ));
}

#[test]
fn error_display_messages_are_non_empty_chinese() {
    let err = FlacSpecError::MissingEqualsSeparator { index: 2 };
    let msg = err.to_string();
    assert!(msg.contains("等号分隔符"));
    assert!(msg.contains('2'));
}
