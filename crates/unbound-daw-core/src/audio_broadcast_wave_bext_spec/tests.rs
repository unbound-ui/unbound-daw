use super::{
    BextChunk, BextDate, BextLoudness, BextSpecError, BextTime, BwfTimeReference, FrameRate,
    SmpteTimecode, bext_field_layout, bext_fixed_header_size, bext_loudness_undefined,
    decode_fixed_ascii_field, decode_fixed_utf8_field, encode_fixed_utf8_field,
    truncate_ascii_safe, truncate_utf8_safe,
};

fn sample_chunk_v2() -> BextChunk {
    let mut umid = [0u8; 64];
    umid[0] = 0x06;
    umid[1] = 0x0A;
    BextChunk {
        description: "广播测试音频".to_string(),
        originator: "Unbound DAW".to_string(),
        originator_reference: "UBDAW202612310001".to_string(),
        origination_date: BextDate {
            year: 2026,
            month: 12,
            day: 31,
        },
        origination_time: BextTime {
            hour: 10,
            minute: 20,
            second: 30,
        },
        time_reference: BwfTimeReference::from_parts(0x1234_5678, 0x0000_0002),
        version: 2,
        umid,
        loudness: BextLoudness {
            loudness_value: -2300,
            loudness_range: 700,
            max_true_peak_level: -150,
            max_momentary_loudness: -1800,
            max_short_term_loudness: -2000,
        },
        coding_history: "A=PCM,F=48000,W=24,M=stereo,T=Unbound\r\n".to_string(),
    }
}

#[test]
fn layout_offsets_match_ebu_tech_3285() {
    let layout = bext_field_layout();
    assert_eq!(bext_fixed_header_size(), 602);
    assert_eq!(layout[0].start, 0);
    let mut cursor = 0usize;
    for entry in layout {
        assert_eq!(entry.start, cursor);
        assert!(entry.end > entry.start);
        cursor = entry.end;
    }
    assert_eq!(cursor, bext_fixed_header_size());
}

#[test]
fn chunk_payload_and_riff_roundtrip_v2() {
    let original = sample_chunk_v2();
    let payload = match original.encode_payload() {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(payload.len(), 602 + original.coding_history.len());
    let decoded = match BextChunk::decode_payload(&payload) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(decoded, original);

    let riff = match original.encode_riff_chunk() {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(riff.len() % 2, 0);
    let from_riff = match BextChunk::decode_riff_chunk(&riff) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(from_riff, original);
}

#[test]
fn time_reference_split_and_smpte_roundtrip() {
    let tr = BwfTimeReference::from_parts(0xABCD_1234, 0x0000_0003);
    let (low, high) = tr.split_parts();
    assert_eq!(low, 0xABCD_1234);
    assert_eq!(high, 0x0000_0003);

    let fps25 = FrameRate {
        numerator: 25,
        denominator: 1,
        drop_frame: false,
    };
    let tc = SmpteTimecode {
        hours: 1,
        minutes: 2,
        seconds: 3,
        frames: 4,
        drop_frame: false,
    };
    let samples = match BwfTimeReference::from_smpte(tc, 48000, fps25) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let back = match samples.to_smpte(48000, fps25) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(back, tc);
    assert_eq!(back.format_tc(), "01:02:03:04");

    let fps_df = FrameRate {
        numerator: 30000,
        denominator: 1001,
        drop_frame: true,
    };
    let tc_df = SmpteTimecode {
        hours: 0,
        minutes: 1,
        seconds: 0,
        frames: 2,
        drop_frame: true,
    };
    let samples_df = match BwfTimeReference::from_smpte(tc_df, 48000, fps_df) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let back_df = match samples_df.to_smpte(48000, fps_df) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(back_df, tc_df);
    assert_eq!(back_df.format_tc(), "00:01:00;02");
}

#[test]
fn utf8_and_ascii_truncation_safety() {
    let text = "音频测试ABC";
    assert_eq!(truncate_utf8_safe(text, 0), "");
    assert_eq!(truncate_utf8_safe(text, 2), "");
    assert_eq!(truncate_utf8_safe(text, 3), "音");
    assert_eq!(truncate_utf8_safe(text, 5), "音");
    assert_eq!(truncate_utf8_safe(text, 6), "音频");

    assert_eq!(truncate_ascii_safe("ABC音频", 5), "ABC");
    let encoded = encode_fixed_utf8_field("音频ABC", 7);
    assert_eq!(encoded.len(), 7);
    let decoded = match decode_fixed_utf8_field("Description", &encoded) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(decoded, "音频A");

    let non_ascii = [b'A', 0xE9, b'B'];
    let err = decode_fixed_ascii_field("OriginatorReference", &non_ascii);
    assert!(matches!(
        err,
        Err(BextSpecError::NonAsciiField { byte: 0xE9, .. })
    ));
}

#[test]
fn date_time_and_leap_year_validation() {
    assert!(BextDate::parse_iso("2024-02-29").is_ok());
    assert!(BextDate::parse_iso("2026-02-29").is_err());
    assert!(BextDate::parse_iso("2026-13-01").is_err());
    assert!(BextTime::parse_hms("23:59:59").is_ok());
    assert!(BextTime::parse_hms("24:00:00").is_err());
}

#[test]
fn version_loudness_and_reserved_constraints() {
    let mut v0 = sample_chunk_v2();
    v0.version = 0;
    assert!(matches!(
        v0.validate(),
        Err(BextSpecError::UmidNotAllowedInVersionZero)
    ));
    v0.umid = [0u8; 64];
    assert!(matches!(
        v0.validate(),
        Err(BextSpecError::LoudnessNotAllowedInVersion { version: 0 })
    ));
    v0.loudness = BextLoudness::undefined();
    assert!(v0.validate().is_ok());

    let mut bad_loud = sample_chunk_v2();
    bad_loud.loudness.loudness_value = 100;
    assert!(matches!(
        bad_loud.validate(),
        Err(BextSpecError::LoudnessOutOfRange {
            field: "LoudnessValue",
            ..
        })
    ));

    let mut payload = match sample_chunk_v2().encode_payload() {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    payload[422] = 0x55;
    assert!(matches!(
        BextChunk::decode_payload(&payload),
        Err(BextSpecError::ReservedNotZeroed {
            offset: 422,
            byte: 0x55
        })
    ));

    assert_eq!(bext_loudness_undefined(), 0x7FFF);
}
