use super::{
    BasicUmid, BextChunk, BextLoudness, BextUmidError, BextVersion, CodingHistoryEntry,
    ExtendedUmid, OriginationDate, OriginationTime, SourcePack, Umid, UmidMaterialKind,
};

fn sample_material() -> [u8; 16] {
    [
        0x10, 0x21, 0x32, 0x43, 0x54, 0x65, 0x76, 0x87, 0x98, 0xA9, 0xBA, 0xCB, 0xDC, 0xED, 0xFE,
        0x0F,
    ]
}

fn sample_v2_chunk() -> BextChunk {
    let basic = match BasicUmid::default_audio(7, sample_material()) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            loop {}
        }
    };
    let date = match OriginationDate::new(2024, 2, 29) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            loop {}
        }
    };
    let time = match OriginationTime::new(14, 35, 59) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            loop {}
        }
    };
    BextChunk {
        description: "Studio Master Recording".to_string(),
        originator: "Unbound DAW".to_string(),
        originator_reference: "UBDAW202402290001".to_string(),
        origination_date: date,
        origination_time: time,
        time_reference: 48_000 * 3600,
        version: BextVersion::V2,
        umid: Umid::Basic(basic),
        loudness: BextLoudness {
            loudness_value: -2300,
            loudness_range: 700,
            max_true_peak_level: -100,
            max_momentary_loudness: -1800,
            max_short_term_loudness: -2000,
        },
        coding_history: "A=PCM,F=48000,W=24,M=stereo,T=UnboundDAW\r\n".to_string(),
    }
}

#[test]
fn bext_v2_riff_roundtrip_and_strict_audit() {
    let chunk = sample_v2_chunk();
    let report = match chunk.validate() {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(report.is_strictly_compliant());
    assert!(report.has_umid);
    assert!(!report.is_extended_umid);
    assert_eq!(report.history_entry_count, 1);

    let encoded = match chunk.encode_riff_chunk() {
        Ok(bytes) => bytes,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let decoded = match BextChunk::decode_riff_chunk(&encoded) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(decoded, chunk);
    assert_eq!(decoded.loudness.integrated_lufs(), Some(-23.0));
    let secs = match decoded.time_reference_seconds(48_000) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!((secs - 3600.0).abs() < 1e-9);
}

#[test]
fn bext_odd_payload_padding_validation() {
    let mut chunk = sample_v2_chunk();
    chunk.coding_history = "A=PCM,F=48000,W=24,M=mono".to_string();
    let encoded = match chunk.encode_riff_chunk() {
        Ok(bytes) => bytes,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(encoded.len() % 2, 0);
    assert!(BextChunk::decode_riff_chunk(&encoded).is_ok());

    let missing_pad = &encoded[..encoded.len() - 1];
    assert_eq!(
        BextChunk::decode_riff_chunk(missing_pad),
        Err(BextUmidError::MissingPaddingByte)
    );

    let mut bad_pad = encoded.clone();
    if let Some(last) = bad_pad.last_mut() {
        *last = 0x5A;
    }
    assert_eq!(
        BextChunk::decode_riff_chunk(&bad_pad),
        Err(BextUmidError::NonZeroPaddingByte { value: 0x5A })
    );
}

#[test]
fn umid_basic_and_extended_urn_roundtrip() {
    let basic = match BasicUmid::default_audio(42, sample_material()) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(basic.instance_value(), 42);
    assert_eq!(basic.material_kind(), UmidMaterialKind::Data);

    let umid_basic = Umid::Basic(basic.clone());
    let urn_basic = match umid_basic.format_urn() {
        Some(s) => s,
        None => {
            assert!(false, "expected urn");
            return;
        }
    };
    assert_eq!(Umid::parse_urn(&urn_basic), Ok(umid_basic));

    let source_pack = SourcePack {
        time_date: [0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08],
        spatial_coords: [0u8; 12],
        country: *b"CN  ",
        organization: *b"UBDW",
        user: *b"ST01",
    };
    assert!(source_pack.is_populated());
    let umid_ext = Umid::Extended(ExtendedUmid { basic, source_pack });
    let urn_ext = match umid_ext.format_urn() {
        Some(s) => s,
        None => {
            assert!(false, "expected extended urn");
            return;
        }
    };
    assert_eq!(Umid::parse_urn(&urn_ext), Ok(umid_ext));
}

#[test]
fn umid_rejects_invalid_label_length_and_zero_material() {
    let mut bytes = [0u8; 64];
    bytes[0..12].copy_from_slice(&[
        0x06, 0x0A, 0x2B, 0x34, 0x01, 0x01, 0x01, 0x05, 0x01, 0x01, 0x0F, 0x20,
    ]);
    bytes[12] = 0x13;
    assert_eq!(
        Umid::from_bytes(&bytes),
        Err(BextUmidError::ZeroMaterialNumber)
    );

    bytes[16..32].copy_from_slice(&sample_material());
    bytes[12] = 0x22;
    assert_eq!(
        Umid::from_bytes(&bytes),
        Err(BextUmidError::InvalidUmidLengthByte { length_byte: 0x22 })
    );

    bytes[12] = 0x13;
    bytes[40] = 0x01;
    assert_eq!(
        Umid::from_bytes(&bytes),
        Err(BextUmidError::UnexpectedExtendedUmidTrailingBytes)
    );

    bytes[40] = 0x00;
    bytes[0] = 0xFF;
    assert_eq!(
        Umid::from_bytes(&bytes),
        Err(BextUmidError::InvalidUmidUniversalLabel)
    );
}

#[test]
fn version_constraints_and_calendar_validation() {
    let mut v0 = sample_v2_chunk();
    v0.version = BextVersion::V0;
    assert_eq!(v0.validate(), Err(BextUmidError::UmidDisallowedInV0));

    v0.umid = Umid::Absent;
    assert_eq!(
        v0.validate(),
        Err(BextUmidError::LoudnessDisallowedBeforeV2 { version: 0 })
    );

    v0.loudness = BextLoudness::zeroed();
    let v0_report = match v0.validate() {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(v0_report.is_strictly_compliant());

    assert_eq!(
        OriginationDate::parse("2023-02-29"),
        Err(BextUmidError::InvalidCalendarDate {
            year: 2023,
            month: 2,
            day: 29,
        })
    );
    assert!(OriginationDate::parse("2024-02-29").is_ok());
    assert_eq!(
        OriginationTime::parse("24:00:00"),
        Err(BextUmidError::InvalidTimeValue {
            hour: 24,
            minute: 0,
            second: 0,
        })
    );
}

#[test]
fn reserved_region_coding_history_and_zh_errors() {
    let chunk = sample_v2_chunk();
    let mut payload = match chunk.encode_payload() {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    payload[430] = 0x09;
    let err = match BextChunk::decode_payload(&payload) {
        Ok(_) => {
            assert!(false, "expected reserved region error");
            return;
        }
        Err(e) => e,
    };
    assert_eq!(
        err,
        BextUmidError::ReservedRegionNotZero {
            offset: 430,
            value: 0x09
        }
    );
    assert!(err.message_zh().contains("保留区"));

    let entry = match CodingHistoryEntry::parse_line("A=PCM,F=96000,W=32,M=stereo,T=Main") {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(entry.coding_algorithm, "PCM");
    assert_eq!(entry.sample_rate_hz, Some(96_000));
    assert_eq!(entry.word_length, Some(32));
}
