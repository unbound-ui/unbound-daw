use super::*;

fn sample_metadata() -> Result<DeliveryMetadata, MetadataError> {
    let mut meta = DeliveryMetadata::new("星夜序曲", "晨曦乐团");
    meta.album = Some("第一乐章".to_string());
    meta.isrc = Some(IsrcCode::parse("cn-a01-26-00042")?);
    meta.upc = Some(UpcCode::parse("036000291452")?);
    meta.copyright = Some("© 2026 晨曦唱片".to_string());
    meta.phonographic_copyright = Some("℗ 2026 晨曦录音室".to_string());
    meta.publisher = Some("声景发行".to_string());
    meta.genre = Some("管弦电子".to_string());
    meta.bpm = Some(BpmValue::from_f64(124.5)?);
    meta.musical_key = Some(MusicalKey::parse("Db minor")?);
    meta.comment = Some("母带终版 \"A\"".to_string());
    meta.insert_custom_tag("z_role", "master")?;
    meta.insert_custom_tag("a_batch", "w2")?;
    Ok(meta)
}

#[test]
fn isrc_validation_and_formatting() -> Result<(), MetadataError> {
    let code = IsrcCode::parse("us-rc1-25-00123")?;
    assert_eq!(code.as_str(), "USRC12500123");
    assert_eq!(code.to_formatted(), "US-RC1-25-00123");

    let compact = IsrcCode::parse("GBAYE0601498")?;
    assert_eq!(compact.as_str(), "GBAYE0601498");

    assert!(IsrcCode::parse("US-RC1-25-0012").is_err());
    assert!(IsrcCode::parse("12-RC1-25-00123").is_err());
    assert!(IsrcCode::parse("US-R*1-25-00123").is_err());
    assert!(IsrcCode::parse("US-RC1-2A-00123").is_err());
    Ok(())
}

#[test]
fn upc_and_ean13_gs1_validation() -> Result<(), MetadataError> {
    let upc_a = UpcCode::parse("036000291452")?;
    assert_eq!(upc_a.as_str(), "036000291452");
    assert!(!upc_a.is_ean13());

    let ean13 = UpcCode::parse("4006381333931")?;
    assert_eq!(ean13.as_str(), "4006381333931");
    assert!(ean13.is_ean13());

    let spaced = UpcCode::parse("4006 3813-3393 1")?;
    assert_eq!(spaced.as_str(), "4006381333931");

    assert!(UpcCode::parse("036000291453").is_err());
    assert!(UpcCode::parse("4006381333932").is_err());
    assert!(UpcCode::parse("12345").is_err());
    assert!(UpcCode::parse("03600029145A").is_err());
    Ok(())
}

#[test]
fn copyright_validation_rules() {
    assert!(validate_copyright("copyright", "© 2026 示例厂牌").is_ok());
    assert!(validate_copyright("copyright", "℗ 2025 Studio").is_ok());
    assert!(validate_copyright("copyright", "(C) 2026 Label").is_ok());
    assert!(validate_copyright("copyright", "纯权利人名称").is_ok());

    assert!(validate_copyright("copyright", "   ").is_err());
    assert!(validate_copyright("copyright", "©").is_err());
    assert!(validate_copyright("copyright", "(C) 2026").is_err());
    assert!(validate_copyright("copyright", "© 1899 古老唱片").is_err());
    assert!(validate_copyright("copyright", "© 2026 含换行\n厂牌").is_err());

    let too_long = "音".repeat(90);
    assert!(too_long.len() > MAX_COPYRIGHT_BYTES);
    assert!(matches!(
        validate_copyright("copyright", &too_long),
        Err(MetadataError::FieldTooLong { .. })
    ));
}

#[test]
fn bpm_validation_and_formatting() -> Result<(), MetadataError> {
    let min = BpmValue::from_centi(MIN_BPM_CENTI)?;
    assert_eq!(min.to_canonical_string(), "20.00");
    let max = BpmValue::from_centi(MAX_BPM_CENTI)?;
    assert_eq!(max.to_canonical_string(), "400.00");
    let frac = BpmValue::from_f64(128.75)?;
    assert_eq!(frac.centi(), 12_875);
    assert_eq!(frac.to_canonical_string(), "128.75");
    assert!((frac.to_f64() - 128.75).abs() < 1e-9);

    assert!(BpmValue::from_centi(1_999).is_err());
    assert!(BpmValue::from_centi(40_001).is_err());
    assert!(BpmValue::from_f64(f64::NAN).is_err());
    assert!(BpmValue::from_f64(f64::INFINITY).is_err());
    assert!(BpmValue::from_f64(19.99).is_err());
    assert!(BpmValue::from_f64(400.01).is_err());
    Ok(())
}

#[test]
fn musical_key_parsing_and_camelot() -> Result<(), MetadataError> {
    let k1 = MusicalKey::parse("C")?;
    assert_eq!(k1.to_canonical_string(), "C major");
    assert_eq!(k1.camelot_code(), "8B");

    let k2 = MusicalKey::parse("F#m")?;
    assert_eq!(k2.to_canonical_string(), "F# minor");
    assert_eq!(k2.camelot_code(), "11A");

    let k3 = MusicalKey::parse("Gb minor")?;
    assert_eq!(k3, k2);

    let k4 = MusicalKey::parse("B♭maj")?;
    assert_eq!(k4.to_canonical_string(), "A# major");
    assert_eq!(k4.camelot_code(), "6B");

    assert!(MusicalKey::parse("").is_err());
    assert!(MusicalKey::parse("H major").is_err());
    assert!(MusicalKey::parse("C dorian").is_err());
    assert!(MusicalKey::parse("C\tmajor").is_err());
    assert!(MusicalKey::parse("C major extra text").is_err());
    Ok(())
}

#[test]
fn utf8_length_limits_and_custom_tags() -> Result<(), MetadataError> {
    let exact_title = "歌".repeat(42);
    assert_eq!(exact_title.len(), 126);
    let ok_meta = DeliveryMetadata::new(exact_title, "作者");
    assert!(ok_meta.validate().is_ok());

    let long_title = "歌".repeat(43);
    assert_eq!(long_title.len(), 129);
    let bad_meta = DeliveryMetadata::new(long_title, "作者");
    assert!(matches!(
        bad_meta.validate(),
        Err(MetadataError::FieldTooLong {
            field: "title",
            max_bytes: MAX_TITLE_BYTES,
            actual_bytes: 129,
        })
    ));

    let mut tagged = DeliveryMetadata::new("标题", "作者");
    tagged.insert_custom_tag("batch.id", "001")?;
    assert!(matches!(
        tagged.insert_custom_tag("batch.id", "002"),
        Err(MetadataError::DuplicateCustomTag { .. })
    ));
    assert!(tagged.insert_custom_tag("非法键", "v").is_err());

    let mut full = DeliveryMetadata::new("标题", "作者");
    for i in 0..MAX_CUSTOM_TAGS {
        full.insert_custom_tag(format!("k_{i:02}"), "v")?;
    }
    assert!(matches!(
        full.insert_custom_tag("k_overflow", "v"),
        Err(MetadataError::TooManyCustomTags { .. })
    ));
    Ok(())
}

#[test]
fn deterministic_json_roundtrip_and_ordering() -> Result<(), MetadataError> {
    let meta = sample_metadata()?;
    let encoded_a = encode_json(&meta)?;

    let mut meta_reordered = DeliveryMetadata::new("星夜序曲", "晨曦乐团");
    meta_reordered.album = meta.album.clone();
    meta_reordered.isrc = meta.isrc.clone();
    meta_reordered.upc = meta.upc.clone();
    meta_reordered.copyright = meta.copyright.clone();
    meta_reordered.phonographic_copyright = meta.phonographic_copyright.clone();
    meta_reordered.publisher = meta.publisher.clone();
    meta_reordered.genre = meta.genre.clone();
    meta_reordered.bpm = meta.bpm;
    meta_reordered.musical_key = meta.musical_key;
    meta_reordered.comment = meta.comment.clone();
    meta_reordered.insert_custom_tag("a_batch", "w2")?;
    meta_reordered.insert_custom_tag("z_role", "master")?;

    let encoded_b = encode_json(&meta_reordered)?;
    assert_eq!(encoded_a, encoded_b);

    let decoded = decode_json(&encoded_a)?;
    assert_eq!(decoded, meta);
    assert_eq!(encode_json(&decoded)?, encoded_a);
    Ok(())
}

#[test]
fn json_decode_rejects_invalid_payloads() {
    assert!(matches!(
        decode_json("{}"),
        Err(MetadataError::JsonMissingField {
            field: "schema_version"
        })
    ));

    let bad_ver = r#"{"schema_version":99,"title":"曲","artist":"人"}"#;
    assert!(matches!(
        decode_json(bad_ver),
        Err(MetadataError::UnsupportedSchemaVersion {
            required_version: 1,
            actual_version: 99,
        })
    ));

    let unknown = r#"{"schema_version":1,"title":"曲","artist":"人","extra":"x"}"#;
    assert!(matches!(
        decode_json(unknown),
        Err(MetadataError::JsonUnknownField { .. })
    ));

    let duplicate = r#"{"schema_version":1,"title":"曲","title":"曲2","artist":"人"}"#;
    assert!(matches!(
        decode_json(duplicate),
        Err(MetadataError::JsonDuplicateField { .. })
    ));

    let trailing = r#"{"schema_version":1,"title":"曲","artist":"人"} trailing"#;
    assert!(matches!(
        decode_json(trailing),
        Err(MetadataError::JsonSyntaxError { .. })
    ));

    let bad_isrc = r#"{"schema_version":1,"title":"曲","artist":"人","isrc":"BAD"}"#;
    assert!(matches!(
        decode_json(bad_isrc),
        Err(MetadataError::InvalidIsrc { .. })
    ));

    let oversized = " ".repeat(MAX_JSON_BYTES + 1);
    assert!(matches!(
        decode_json(&oversized),
        Err(MetadataError::JsonPayloadTooLarge { .. })
    ));
}

#[test]
fn injection_plan_per_format() -> Result<(), MetadataError> {
    let meta = sample_metadata()?;

    let wav = build_injection_plan(&meta, DeliveryFormat::WavBwf)?;
    assert_eq!(wav.format, DeliveryFormat::WavBwf);
    assert_eq!(wav.entries[0].key, "INAM");
    assert_eq!(wav.entries[0].value, "星夜序曲");
    assert!(
        wav.entries
            .iter()
            .any(|e| e.key == "ISRC" && e.value == "CNA012600042")
    );
    assert!(
        wav.entries
            .iter()
            .any(|e| e.key == "X-BPM" && e.value == "124.50")
    );

    let flac = build_injection_plan(&meta, DeliveryFormat::Flac)?;
    assert!(
        flac.entries
            .iter()
            .any(|e| e.key == "TITLE" && e.value == "星夜序曲")
    );
    assert!(
        flac.entries
            .iter()
            .any(|e| e.key == "INITIALKEY" && e.value == "C# minor")
    );
    let custom_pos_a = flac.entries.iter().position(|e| e.key == "A_BATCH");
    let custom_pos_z = flac.entries.iter().position(|e| e.key == "Z_ROLE");
    assert!(custom_pos_a < custom_pos_z);

    let mp3 = build_injection_plan(&meta, DeliveryFormat::Mp3Id3v2)?;
    assert!(mp3.entries.iter().any(|e| e.key == "TIT2"));
    assert!(mp3.entries.iter().any(|e| e.key == "TSRC"));
    assert!(mp3.entries.iter().any(|e| e.key == "TBPM"));
    assert!(mp3.entries.iter().any(|e| e.key == "TKEY"));

    let aac = build_injection_plan(&meta, DeliveryFormat::AacMp4)?;
    assert!(aac.entries.iter().any(|e| e.key == "\u{00a9}nam"));
    assert!(aac.entries.iter().any(|e| e.key == "isrc"));
    assert!(aac.entries.iter().any(|e| e.key == "tmpo"));

    let ogg = build_injection_plan(&meta, DeliveryFormat::OggVorbis)?;
    assert!(
        ogg.entries
            .iter()
            .any(|e| e.key == "UPC" && e.value == "036000291452")
    );
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = MetadataError::EmptyField { field: "title" };
    let msg = err.to_string();
    assert!(msg.contains("不能为空"));
    assert!(
        msg.chars()
            .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
    );

    let err_ver = MetadataError::UnsupportedSchemaVersion {
        required_version: 1,
        actual_version: 2,
    };
    assert!(err_ver.to_string().contains("不支持的数据结构版本"));
}

#[test]
fn delivery_format_parsing_and_display() -> Result<(), MetadataError> {
    assert_eq!(DeliveryFormat::parse("wav")?.as_str(), "wav_bwf");
    assert_eq!(DeliveryFormat::parse("FLAC")?.as_str(), "flac");
    assert_eq!(DeliveryFormat::parse("mp3")?.as_str(), "mp3_id3v2");
    assert_eq!(DeliveryFormat::parse("m4a")?.as_str(), "aac_mp4");
    assert_eq!(DeliveryFormat::parse("ogg")?.as_str(), "ogg_vorbis");
    assert!(matches!(
        DeliveryFormat::parse("aiff"),
        Err(MetadataError::InvalidFormat { .. })
    ));
    Ok(())
}
