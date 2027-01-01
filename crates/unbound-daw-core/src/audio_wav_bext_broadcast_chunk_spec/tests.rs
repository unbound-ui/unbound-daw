use super::{
    BextDate, BextErrorKind, BextHeader, BextLoudness, BextTime, BextVersion, LoudnessTriple,
    TimeReference, clamp_ascii_to_slot, loudness_raw_to_units, lu_range_to_raw, lufs_to_raw,
    trim_ascii_slot, true_peak_db_to_raw,
};

fn sample_v2_header() -> BextHeader {
    let mut umid = [0u8; 64];
    umid[0] = 0x06;
    umid[1] = 0x0A;
    umid[11] = 0x13;
    BextHeader {
        description: "Broadcast Master".to_string(),
        originator: "Unbound DAW".to_string(),
        originator_reference: "UBDAW20270101001".to_string(),
        origination_date: BextDate {
            year: 2027,
            month: 1,
            day: 1,
        },
        origination_time: BextTime {
            hour: 12,
            minute: 34,
            second: 56,
        },
        time_reference: TimeReference::from_u64(0x0000_0002_0000_BB80),
        version: BextVersion::V2,
        umid,
        loudness: BextLoudness {
            triple: LoudnessTriple {
                loudness_value: -1400,
                loudness_range: 650,
                max_true_peak_level: -100,
            },
            max_momentary_loudness: -920,
            max_short_term_loudness: -1150,
        },
        coding_history: "A=PCM,F=48000,W=24,M=stereo\r\n".to_string(),
    }
}

#[test]
fn roundtrip_payload_and_riff_chunk_even_and_odd() {
    let odd_header = sample_v2_header();
    assert_eq!(odd_header.coding_history.len() % 2, 1);
    let payload = odd_header.encode_payload();
    assert!(payload.is_ok());
    let Ok(payload_bytes) = payload else { return };
    assert_eq!(payload_bytes.len(), 602 + odd_header.coding_history.len());
    let decoded = BextHeader::decode_payload(&payload_bytes);
    assert_eq!(decoded, Ok(odd_header.clone()));

    let chunk = odd_header.encode_riff_chunk();
    assert!(chunk.is_ok());
    let Ok(mut chunk_bytes) = chunk else { return };
    assert_eq!(chunk_bytes.len() % 2, 0);
    assert_eq!(chunk_bytes[chunk_bytes.len() - 1], 0);
    assert_eq!(
        BextHeader::decode_riff_chunk(&chunk_bytes),
        Ok(odd_header.clone())
    );

    let last = chunk_bytes.len() - 1;
    chunk_bytes[last] = 1;
    let pad_err = BextHeader::decode_riff_chunk(&chunk_bytes);
    assert_eq!(
        pad_err.err().map(|e| e.kind),
        Some(BextErrorKind::InvalidChunkPadding)
    );

    let mut even_header = odd_header;
    even_header.coding_history.push('X');
    assert_eq!(even_header.coding_history.len() % 2, 0);
    let even_chunk = even_header.encode_riff_chunk();
    assert!(even_chunk.is_ok());
    let Ok(even_chunk_bytes) = even_chunk else {
        return;
    };
    assert_eq!(
        even_chunk_bytes.len(),
        8 + 602 + even_header.coding_history.len()
    );
    assert_eq!(
        BextHeader::decode_riff_chunk(&even_chunk_bytes),
        Ok(even_header)
    );
}

#[test]
fn date_time_and_leap_year_validation() {
    assert!(BextDate::new(2024, 2, 29).is_ok());
    assert_eq!(
        BextDate::new(2025, 2, 29).err().map(|e| e.kind),
        Some(BextErrorKind::InvalidDate)
    );
    let parsed_date = BextDate::parse_ascii(b"2024-02-29");
    assert_eq!(
        parsed_date.map(BextDate::format_ascii),
        Ok("2024-02-29".to_string())
    );
    assert_eq!(
        BextDate::parse_ascii(b"2024/02/29").err().map(|e| e.kind),
        Some(BextErrorKind::InvalidDate)
    );

    let parsed_time = BextTime::parse_ascii(b"01:02:03");
    assert_eq!(
        parsed_time
            .as_ref()
            .copied()
            .map(BextTime::to_seconds_of_day),
        Ok(3723)
    );
    assert_eq!(
        parsed_time.map(BextTime::format_ascii),
        Ok("01:02:03".to_string())
    );
    assert_eq!(
        BextTime::new(24, 0, 0).err().map(|e| e.kind),
        Some(BextErrorKind::InvalidTime)
    );
}

#[test]
fn time_reference_sample_offset_conversions() {
    let tr = TimeReference::from_seconds(3661.25, 48_000);
    assert!(tr.is_ok());
    let Ok(tr_val) = tr else { return };
    assert_eq!(tr_val.to_u64(), 175_740_000);
    assert_eq!(tr_val.high, 0);
    assert_eq!(tr_val.low, 175_740_000);
    assert_eq!(tr_val.to_seconds(48_000), Ok(3661.25));
    assert_eq!(tr_val.to_millis(48_000), Ok(3_661_250));
    assert_eq!(
        tr_val.to_hms_millis_string(48_000),
        Ok("01:01:01.250".to_string())
    );
    assert_eq!(
        TimeReference::from_seconds(1.0, 0).err().map(|e| e.kind),
        Some(BextErrorKind::InvalidSampleRate)
    );
    assert_eq!(
        tr_val.to_seconds(0).err().map(|e| e.kind),
        Some(BextErrorKind::InvalidSampleRate)
    );
}

#[test]
fn loudness_fixed_point_and_version_rules() {
    assert_eq!(lufs_to_raw(Some(-14.23)), Ok(-1423));
    assert_eq!(lu_range_to_raw(Some(7.5)), Ok(750));
    assert_eq!(true_peak_db_to_raw(Some(-1.05)), Ok(-105));
    assert_eq!(lufs_to_raw(None), Ok(0x7FFF));
    assert_eq!(loudness_raw_to_units(0x7FFF), None);
    assert_eq!(loudness_raw_to_units(-1423), Some(-14.23));
    assert_eq!(
        lufs_to_raw(Some(1.0)).err().map(|e| e.kind),
        Some(BextErrorKind::InvalidLoudnessRange)
    );

    let undef_loudness = BextLoudness::undefined();
    assert!(undef_loudness.validate_for_version(BextVersion::V2).is_ok());

    let mut v0_bad = sample_v2_header();
    v0_bad.version = BextVersion::V0;
    assert_eq!(
        v0_bad.validate().err().map(|e| e.kind),
        Some(BextErrorKind::VersionFieldViolation)
    );

    let mut v1_ok = sample_v2_header();
    v1_ok.version = BextVersion::V1;
    v1_ok.loudness = BextLoudness::zero();
    assert!(v1_ok.validate().is_ok());
    assert!(v1_ok.encode_payload().is_ok());
}

#[test]
fn ascii_trim_and_clamp_boundaries() {
    assert_eq!(trim_ascii_slot(b"ABC   \0\0\0"), b"ABC");
    assert_eq!(trim_ascii_slot(b"XY\0GARBAGE"), b"XY");
    assert_eq!(
        clamp_ascii_to_slot("Hello World", 5),
        Ok("Hello".to_string())
    );
    assert_eq!(clamp_ascii_to_slot("Hi   ", 8), Ok("Hi".to_string()));
    assert_eq!(
        clamp_ascii_to_slot("中文", 8).err().map(|e| e.kind),
        Some(BextErrorKind::InvalidAscii)
    );
}

#[test]
fn error_classification_and_chinese_messages() {
    let short_err = BextHeader::decode_payload(&[0u8; 100]);
    let Some(err) = short_err.err() else {
        assert!(false);
        return;
    };
    assert_eq!(err.kind, BextErrorKind::InvalidLength);
    assert!(err.message_zh().contains("字节"));
    assert_eq!(err.to_string(), err.message_zh());

    let mut raw = match sample_v2_header().encode_payload() {
        Ok(b) => b,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    raw[422] = 0xAA;
    let res_err = BextHeader::decode_payload(&raw);
    assert_eq!(
        res_err.err().map(|e| e.kind),
        Some(BextErrorKind::NonZeroReserved)
    );

    let bad_fourcc = [b'f', b'm', b't', b' ', 0, 0, 0, 0];
    assert_eq!(
        BextHeader::decode_riff_chunk(&bad_fourcc)
            .err()
            .map(|e| e.kind),
        Some(BextErrorKind::InvalidFourCc)
    );
}
