use super::*;
use std::collections::BTreeMap;

fn sample_basic_umid() -> Umid {
    let mut bytes = [0u8; 32];
    bytes[0] = 0x06;
    bytes[1] = 0x0A;
    bytes[2] = 0x2B;
    bytes[3] = 0x34;
    bytes[12] = 0x13;
    bytes[13] = 0x00;
    bytes[14] = 0x00;
    bytes[15] = 0x01;
    bytes[16] = 0xDE;
    bytes[17] = 0xAD;
    bytes[18] = 0xBE;
    bytes[19] = 0xEF;
    bytes[31] = 0x42;
    Umid::Basic(bytes)
}

fn sample_chunk() -> BextChunk {
    let mut entry = BTreeMap::new();
    entry.insert(String::from("A"), String::from("PCM"));
    entry.insert(String::from("F"), String::from("48000"));
    entry.insert(String::from("W"), String::from("24"));
    entry.insert(String::from("M"), String::from("stereo"));
    entry.insert(String::from("T"), String::from("UnboundDAW"));
    BextChunk {
        description: String::from("Dialogue Take 03"),
        originator: String::from("UnboundDAW"),
        originator_reference: String::from("UBDAW202701020001"),
        origination_date: OriginationDate::new(2027, 1, 2).ok(),
        origination_time: OriginationTime::new(13, 15, 40).ok(),
        time_reference: TimeReference::from_parts(0x1234_5678, 0x0000_0002),
        version: BwfVersion::V2,
        umid: sample_basic_umid(),
        loudness: LoudnessMetadata {
            loudness_value_c_lufs: Some(-2300),
            loudness_range_c_lu: Some(720),
            max_true_peak_c_dbtp: Some(-150),
            max_momentary_c_lufs: Some(-1680),
            max_short_term_c_lufs: Some(-1920),
        },
        coding_history: CodingHistory {
            records: vec![entry],
        },
    }
}

#[test]
fn roundtrip_bext_payload_and_riff_chunk() {
    let original = sample_chunk();
    let payload = original.encode_payload();
    assert!(payload.is_ok());
    let Ok(payload_bytes) = payload else {
        return;
    };
    assert!(payload_bytes.len() >= BextChunk::fixed_payload_len());

    let decoded = BextChunk::decode_payload(&payload_bytes, true);
    assert_eq!(decoded, Ok(original.clone()));

    let chunk = original.encode_riff_chunk();
    assert!(chunk.is_ok());
    let Ok(chunk_bytes) = chunk else {
        return;
    };
    assert_eq!(chunk_bytes.len() % 2, 0);
    assert_eq!(&chunk_bytes[0..4], b"bext");
    let decoded_chunk = BextChunk::decode_riff_chunk(&chunk_bytes, true);
    assert_eq!(decoded_chunk, Ok(original));
}

#[test]
fn time_reference_split_and_sample_rate_conversion() {
    let tr = TimeReference::from_parts(0xFFFF_FFFE, 0x0000_0005);
    assert_eq!(tr.low(), 0xFFFF_FFFE);
    assert_eq!(tr.high(), 0x0000_0005);
    assert_eq!(tr.samples_since_midnight, 0x0000_0005_FFFF_FFFE);

    let from_tc = TimeReference::from_timecode(1, 0, 0, 12, 24, 1, 48_000);
    assert!(from_tc.is_ok());
    let Ok(tc_ref) = from_tc else {
        return;
    };
    assert_eq!(tc_ref.samples_since_midnight, 3600 * 48_000 + 24_000);

    let hms = tc_ref.to_hms_ms(48_000);
    assert_eq!(hms, Ok((1, 0, 0, 500)));

    let resampled = tc_ref.convert_sample_rate(48_000, 96_000);
    assert_eq!(
        resampled.map(|r| r.samples_since_midnight),
        Ok(tc_ref.samples_since_midnight * 2)
    );
    assert!(matches!(
        tc_ref.to_seconds_f64(0),
        Err(BextError::InvalidSampleRate(0))
    ));
}

#[test]
fn umid_basic_extended_and_hex_parsing() {
    let basic = sample_basic_umid();
    assert!(basic.has_smpte_universal_label());
    assert_eq!(basic.length_indicator(), Some(0x13));
    assert_eq!(basic.instance_number(), Some([0x00, 0x00, 0x01]));
    assert!(basic.material_number().is_some());

    let hex = basic.to_hex_upper();
    assert_eq!(hex.len(), 64);
    assert_eq!(Umid::parse_hex(&hex), Ok(basic));

    let mut ext_bytes = [0u8; 64];
    ext_bytes[0..4].copy_from_slice(&[0x06, 0x0A, 0x2B, 0x34]);
    ext_bytes[63] = 0x99;
    let ext = Umid::from_fixed_bytes(&ext_bytes);
    assert!(matches!(ext, Umid::Extended(_)));
    assert_eq!(Umid::parse_hex(&ext.to_hex_upper()), Ok(ext));

    assert!(matches!(
        Umid::parse_hex("ABCD"),
        Err(BextError::InvalidUmidLength(2))
    ));
    assert!(matches!(
        Umid::parse_hex("ZZ"),
        Err(BextError::InvalidUmidHex(_))
    ));
}

#[test]
fn origination_date_and_time_validation() {
    assert!(OriginationDate::is_leap_year(2024));
    assert!(!OriginationDate::is_leap_year(2027));
    assert!(OriginationDate::is_leap_year(2000));
    assert!(!OriginationDate::is_leap_year(1900));

    assert!(OriginationDate::parse("2024-02-29").is_ok());
    assert!(matches!(
        OriginationDate::parse("2027-02-29"),
        Err(BextError::InvalidDateValue { .. })
    ));
    assert!(matches!(
        OriginationDate::parse("2027/01/02"),
        Err(BextError::InvalidDateFormat(_))
    ));

    let time = OriginationTime::parse("23:59:59");
    assert!(time.is_ok());
    assert_eq!(time.map(|t| t.seconds_since_midnight()), Ok(86_399));
    assert!(matches!(
        OriginationTime::parse("24:00:00"),
        Err(BextError::InvalidTimeValue { .. })
    ));
}

#[test]
fn loudness_v2_sentinel_and_ebu_r128_checks() {
    let empty = LoudnessMetadata::default();
    assert_eq!(empty.to_raw_fields(BwfVersion::V0), [0; 5]);
    assert_eq!(
        empty.to_raw_fields(BwfVersion::V2),
        [LoudnessMetadata::undefined_sentinel(); 5]
    );

    let compliant = LoudnessMetadata {
        loudness_value_c_lufs: Some(-2310),
        loudness_range_c_lu: Some(600),
        max_true_peak_c_dbtp: Some(-120),
        max_momentary_c_lufs: None,
        max_short_term_c_lufs: None,
    };
    assert_eq!(
        compliant.ebu_r128_violations(-2300, 100, -100),
        Ok(BTreeSet::new())
    );

    let hot = LoudnessMetadata {
        loudness_value_c_lufs: Some(-1800),
        loudness_range_c_lu: Some(400),
        max_true_peak_c_dbtp: Some(10),
        max_momentary_c_lufs: None,
        max_short_term_c_lufs: None,
    };
    let issues = hot.ebu_r128_violations(-2300, 100, -100);
    assert!(issues.is_ok());
    assert_eq!(issues.map(|s| s.len()), Ok(2));

    let invalid = LoudnessMetadata {
        loudness_range_c_lu: Some(-10),
        ..LoudnessMetadata::default()
    };
    assert!(matches!(
        invalid.validate(),
        Err(BextError::InvalidLoudnessRange(-10))
    ));
}

#[test]
fn scan_wav_skips_odd_sized_junk_chunk() {
    let target = sample_chunk();
    let bext_chunk = target.encode_riff_chunk();
    assert!(bext_chunk.is_ok());
    let Ok(bext_bytes) = bext_chunk else {
        return;
    };

    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    let riff_size = (4 + 8 + 4 + bext_bytes.len()) as u32;
    wav.extend_from_slice(&riff_size.to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"JUNK");
    wav.extend_from_slice(&3u32.to_le_bytes());
    wav.extend_from_slice(&[0xAA, 0xBB, 0xCC, 0x00]);
    wav.extend_from_slice(&bext_bytes);

    let scanned = BextChunk::scan_wav_for_bext(&wav, true);
    assert_eq!(scanned, Ok(Some(target)));

    let mut no_bext = Vec::new();
    no_bext.extend_from_slice(b"RIFF");
    no_bext.extend_from_slice(&4u32.to_le_bytes());
    no_bext.extend_from_slice(b"WAVE");
    assert_eq!(BextChunk::scan_wav_for_bext(&no_bext, true), Ok(None));
}

#[test]
fn rejects_non_ascii_and_reserved_violations() {
    let bad = BextChunk {
        description: String::from("中文"),
        ..BextChunk::default()
    };
    assert!(matches!(
        bad.encode_payload(),
        Err(BextError::NonAsciiField { .. })
    ));

    let valid = BextChunk::default();
    let encoded = valid.encode_payload();
    assert!(encoded.is_ok());
    let Ok(mut payload) = encoded else {
        return;
    };
    payload[500] = 0x01;
    assert!(matches!(
        BextChunk::decode_payload(&payload, true),
        Err(BextError::ReservedNotZero(78))
    ));
    assert!(BextChunk::decode_payload(&payload, false).is_ok());
}
