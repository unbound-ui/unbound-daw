#[path = "../src/delivery_metadata_tagger/mod.rs"]
mod delivery_metadata_tagger;

use std::collections::BTreeMap;
use std::error::Error;

use delivery_metadata_tagger::{
    ArchiveEntry, ArchiveManifest, DELIVERY_METADATA_EXTRA_FIELD_KEY,
    DELIVERY_METADATA_SCHEMA_VERSION, DeliveryMetadata, DeliveryMetadataError, FilenameTemplate,
    KeyMode, KeyRoot, MAX_BPM, MAX_COPYRIGHT_YEAR, MAX_CUSTOM_FIELDS, MAX_DISC_NUMBER,
    MAX_JSON_DEPTH, MAX_ORIGINATOR_REF_BYTES, MAX_RELATIVE_PATH_BYTES, MAX_RENDERED_FILENAME_BYTES,
    MAX_TEMPLATE_BYTES, MAX_TEXT_FIELD_BYTES, MAX_TRACK_NUMBER, MIN_BPM, MIN_COPYRIGHT_YEAR,
    MusicalKey, TrackSequence, build_archive_manifest, fnv1a_64, fnv1a_64_hex,
    normalize_and_validate_isrc, normalize_and_validate_upc, render_filename, sha256, sha256_hex,
    validate_bpm, validate_safe_relative_path, validate_single_filename,
};

fn contains_han(text: &str) -> bool {
    text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}

fn assert_chinese_error(err: &DeliveryMetadataError) {
    let message = err.to_string();
    assert!(!message.is_empty());
    assert!(contains_han(&message));
    assert!(err.source().is_none());
}

fn sample_metadata() -> DeliveryMetadata {
    let mut custom_fields = BTreeMap::new();
    custom_fields.insert("producer".to_string(), "林知夏".to_string());
    custom_fields.insert("album_mood".to_string(), "静谧".to_string());
    custom_fields.insert("mastering_note".to_string(), "模拟磁带润色".to_string());
    DeliveryMetadata {
        schema_version: DELIVERY_METADATA_SCHEMA_VERSION,
        title: "潮汐回响".to_string(),
        artist: "星海乐团".to_string(),
        album: "夜航集".to_string(),
        sequence: TrackSequence {
            track_number: 3,
            total_tracks: 12,
            disc_number: 1,
            total_discs: 2,
        },
        isrc: Some("cn-a1b-26-00042".to_string()),
        upc: Some("036000-291452".to_string()),
        bpm: Some(124.5),
        musical_key: Some(MusicalKey::new(KeyRoot::A, KeyMode::Minor)),
        engineer: "陈序".to_string(),
        copyright_holder: "星海唱片有限公司".to_string(),
        copyright_year: Some(2026),
        originator_ref: "UBD-2026-0003".to_string(),
        custom_fields,
    }
}

#[test]
fn suite_isrc_validation_normalization_and_errors() -> Result<(), DeliveryMetadataError> {
    assert_eq!(
        normalize_and_validate_isrc("cn-a1b-26-00042")?,
        "CNA1B2600042"
    );
    assert_eq!(
        normalize_and_validate_isrc("  us-rc1-76-07839  ")?,
        "USRC17607839"
    );
    assert_eq!(normalize_and_validate_isrc("USRC17607839")?, "USRC17607839");
    assert_eq!(normalize_and_validate_isrc("jp0002500001")?, "JP0002500001");
    assert_eq!(normalize_and_validate_isrc("GBAYE0601498")?, "GBAYE0601498");

    let invalid_cases = [
        "",
        "USRC176",
        "USRC176078390",
        "12RC17607839",
        "U1RC17607839",
        "US_C17607839",
        "US!C17607839",
        "USRC1760783X",
        "USRC17A07839",
    ];
    for raw in invalid_cases {
        let Err(err) = normalize_and_validate_isrc(raw) else {
            return Err(DeliveryMetadataError::InvalidIsrcFormat {
                value: raw.to_string(),
                reason: "预期失败但通过了校验".to_string(),
            });
        };
        assert!(matches!(
            err,
            DeliveryMetadataError::InvalidIsrcFormat { .. }
        ));
        assert_chinese_error(&err);
    }
    Ok(())
}

#[test]
fn suite_upc_and_ean_check_digit_validation_and_errors() -> Result<(), DeliveryMetadataError> {
    assert_eq!(normalize_and_validate_upc("036000291452")?, "036000291452");
    assert_eq!(normalize_and_validate_upc("036000-291452")?, "036000291452");
    assert_eq!(
        normalize_and_validate_upc(" 012345 678905 ")?,
        "012345678905"
    );
    assert_eq!(
        normalize_and_validate_upc("4006381333931")?,
        "4006381333931"
    );
    assert_eq!(
        normalize_and_validate_upc("5901234-123457")?,
        "5901234123457"
    );

    let invalid_cases = [
        "",
        "12345",
        "03600029145200",
        "036000291453",
        "012345678900",
        "4006381333932",
        "5901234123450",
        "03600029145A",
        "400638133393X",
    ];
    for raw in invalid_cases {
        let Err(err) = normalize_and_validate_upc(raw) else {
            return Err(DeliveryMetadataError::InvalidUpcFormat {
                value: raw.to_string(),
                reason: "预期失败但通过了校验".to_string(),
            });
        };
        assert!(matches!(
            err,
            DeliveryMetadataError::InvalidUpcFormat { .. }
        ));
        assert_chinese_error(&err);
    }
    Ok(())
}

#[test]
fn suite_path_traversal_and_filename_template_guards() -> Result<(), DeliveryMetadataError> {
    let meta = sample_metadata();
    let full_tpl = FilenameTemplate::new(
        "{disc}-{track}-{track2}-{track3}_{artist}_{album}_{title}_{isrc}_{upc}_{bpm}_{key}_{year}.{ext}",
    )?;
    let rendered = render_filename(&full_tpl, &meta, ".wav")?;
    assert_eq!(
        rendered,
        "1-3-03-003_星海乐团_夜航集_潮汐回响_CNA1B2600042_036000291452_124_Am_2026.wav"
    );

    let mut sparse = sample_metadata();
    sparse.isrc = None;
    sparse.upc = None;
    sparse.bpm = None;
    sparse.musical_key = None;
    sparse.copyright_year = None;
    let sparse_tpl = FilenameTemplate::new("{track2}_{title}{isrc}{upc}{bpm}{key}{year}.{ext}")?;
    assert_eq!(render_filename(&sparse_tpl, &sparse, "flac")?, "03_潮汐回响.flac");

    let bad_templates_traversal = [
        "../{title}.{ext}",
        "sub/{title}.{ext}",
        "sub\\{title}.{ext}",
        "a..b.{ext}",
    ];
    for pattern in bad_templates_traversal {
        let Err(err) = FilenameTemplate::new(pattern) else {
            return Err(DeliveryMetadataError::PathTraversalDetected {
                value: pattern.to_string(),
            });
        };
        assert!(matches!(
            err,
            DeliveryMetadataError::PathTraversalDetected { .. }
        ));
        assert_chinese_error(&err);
    }

    let long_tpl = "a".repeat(MAX_TEMPLATE_BYTES + 1);
    let bad_templates_new = ["", "   ", long_tpl.as_str(), "{title\n}.{ext}"];
    for pattern in bad_templates_new {
        let Err(err) = FilenameTemplate::new(pattern) else {
            return Err(DeliveryMetadataError::InvalidTemplate {
                reason: "预期模板无效但通过了校验".to_string(),
            });
        };
        assert!(matches!(
            err,
            DeliveryMetadataError::InvalidTemplate { .. }
        ));
        assert_chinese_error(&err);
    }

    let bad_templates_render = ["{title.{ext}", "title}.{ext}", "{unknown}.{ext}"];
    for pattern in bad_templates_render {
        let tpl = FilenameTemplate::new(pattern)?;
        let Err(err) = render_filename(&tpl, &meta, "wav") else {
            return Err(DeliveryMetadataError::InvalidTemplate {
                reason: "预期模板渲染失败但通过了校验".to_string(),
            });
        };
        assert!(matches!(
            err,
            DeliveryMetadataError::InvalidTemplate { .. }
        ));
        assert_chinese_error(&err);
    }

    let title_tpl = FilenameTemplate::new("{title}.{ext}")?;
    let mut bad_meta = sample_metadata();
    for bad_title in ["非法/名称", "非法\\名称", "a..b", "CON", "con", "PRN", "AUX", "NUL", "COM1", "LPT9"] {
        bad_meta.title = bad_title.to_string();
        let Err(err) = render_filename(&title_tpl, &bad_meta, "wav") else {
            return Err(DeliveryMetadataError::PathTraversalDetected {
                value: bad_title.to_string(),
            });
        };
        assert!(matches!(
            err,
            DeliveryMetadataError::PathTraversalDetected { .. }
        ));
        assert_chinese_error(&err);
    }

    for bad_ext in ["wav/..", "a\\b", "..wav", "wa\0v"] {
        let Err(err) = render_filename(&title_tpl, &meta, bad_ext) else {
            return Err(DeliveryMetadataError::PathTraversalDetected {
                value: bad_ext.to_string(),
            });
        };
        assert!(matches!(
            err,
            DeliveryMetadataError::PathTraversalDetected { .. }
        ));
        assert_chinese_error(&err);
    }

    assert!(matches!(
        render_filename(&title_tpl, &meta, "."),
        Err(DeliveryMetadataError::EmptyField { .. })
    ));

    let too_long_name = "x".repeat(MAX_RENDERED_FILENAME_BYTES + 1);
    assert!(matches!(
        validate_single_filename(&too_long_name),
        Err(DeliveryMetadataError::FieldTooLong { .. })
    ));
    for bad_name in [
        ".",
        "..",
        " lead.wav",
        "trail.wav ",
        "trail.",
        "a:b.wav",
        "a*b.wav",
        "a?b.wav",
        "a\"b.wav",
        "a<b.wav",
        "a>b.wav",
        "a|b.wav",
        "con.wav",
    ] {
        let Err(err) = validate_single_filename(bad_name) else {
            return Err(DeliveryMetadataError::PathTraversalDetected {
                value: bad_name.to_string(),
            });
        };
        assert!(matches!(
            err,
            DeliveryMetadataError::PathTraversalDetected { .. }
        ));
        assert_chinese_error(&err);
    }

    assert_eq!(
        validate_safe_relative_path("stems/disc1/01_drums.wav")?,
        "stems/disc1/01_drums.wav"
    );
    assert!(matches!(
        validate_safe_relative_path(""),
        Err(DeliveryMetadataError::EmptyField { .. })
    ));
    let too_long_path = "p".repeat(MAX_RELATIVE_PATH_BYTES + 1);
    assert!(matches!(
        validate_safe_relative_path(&too_long_path),
        Err(DeliveryMetadataError::FieldTooLong { .. })
    ));
    for bad_path in [
        "/etc/passwd",
        "stems/",
        "stems\\a.wav",
        "stems/../secret.wav",
        "stems/CON.wav",
        "C:stems/a.wav",
        "stems/a\0b.wav",
    ] {
        let Err(err) = validate_safe_relative_path(bad_path) else {
            return Err(DeliveryMetadataError::PathTraversalDetected {
                value: bad_path.to_string(),
            });
        };
        assert!(matches!(
            err,
            DeliveryMetadataError::PathTraversalDetected { .. }
        ));
        assert_chinese_error(&err);
    }
    Ok(())
}

#[test]
fn suite_fnv1a_and_sha256_deterministic_vectors() {
    assert_eq!(fnv1a_64(b""), 0xcbf29ce484222325);
    assert_eq!(fnv1a_64(b"a"), 0xaf63dc4c8601ec8c);
    assert_eq!(fnv1a_64(b"foobar"), 0x85944171f73967e8);
    assert_eq!(
        fnv1a_64(DELIVERY_METADATA_EXTRA_FIELD_KEY.as_bytes()),
        0xe8d74140f98c4f76
    );
    assert_eq!(fnv1a_64_hex(b""), "cbf29ce484222325");
    assert_eq!(fnv1a_64_hex(b"foobar"), "85944171f73967e8");
    assert_eq!(fnv1a_64_hex(b"a").len(), 16);

    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let len_55 = vec![b'a'; 55];
    assert_eq!(
        sha256_hex(&len_55),
        "9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318"
    );
    assert_eq!(
        sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
    let len_64 = vec![b'a'; 64];
    assert_eq!(
        sha256_hex(&len_64),
        "ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb"
    );

    let raw_digest = sha256(b"abc");
    assert_eq!(raw_digest[0], 0xba);
    assert_eq!(raw_digest[1], 0x78);
    assert_eq!(raw_digest[31], 0xad);
    let mut hex_from_raw = String::with_capacity(64);
    for byte in raw_digest {
        hex_from_raw.push_str(&format!("{byte:02x}"));
    }
    assert_eq!(hex_from_raw, sha256_hex(b"abc"));
}

#[test]
fn suite_canonical_json_roundtrip_and_key_order_invariance() -> Result<(), DeliveryMetadataError> {
    let mut meta_a = sample_metadata();
    meta_a.title = "潮汐\"回响\"\\夜航".to_string();
    let mut meta_b = meta_a.clone();
    let mut reordered = BTreeMap::new();
    reordered.insert("mastering_note".to_string(), "模拟磁带润色".to_string());
    reordered.insert("producer".to_string(), "林知夏".to_string());
    reordered.insert("album_mood".to_string(), "静谧".to_string());
    meta_b.custom_fields = reordered;

    let json_a = meta_a.to_canonical_json()?;
    let json_b = meta_b.to_canonical_json()?;
    assert_eq!(json_a, json_b);
    assert!(json_a.contains(DELIVERY_METADATA_EXTRA_FIELD_KEY));
    assert_eq!(meta_a.fingerprint_fnv1a64()?, meta_b.fingerprint_fnv1a64()?);
    assert_eq!(
        meta_a.fingerprint_fnv1a64_hex()?,
        meta_b.fingerprint_fnv1a64_hex()?
    );
    assert_eq!(
        meta_a.fingerprint_sha256_hex()?,
        meta_b.fingerprint_sha256_hex()?
    );
    assert_eq!(
        meta_a.fingerprint_fnv1a64()?,
        fnv1a_64(json_a.as_bytes())
    );
    assert_eq!(
        meta_a.fingerprint_sha256_hex()?,
        sha256_hex(json_a.as_bytes())
    );

    let decoded = DeliveryMetadata::from_json_str(&json_a)?;
    assert_eq!(decoded, meta_a.normalized()?);
    assert_eq!(decoded.to_canonical_json()?, json_a);

    let shuffled = r#"{
        "upc": null,
        "track_number": 1,
        "total_tracks": 1,
        "total_discs": 1,
        "title": "静夜",
        "schema_version": 1,
        "originator_ref": "REF-1",
        "musical_key": "Db minor",
        "isrc": "cn-a1b-26-00001",
        "engineer": "陈序",
        "disc_number": 1,
        "custom_fields": { "b_key": "2", "a_key": "1" },
        "copyright_year": null,
        "copyright_holder": "星海唱片",
        "bpm": null,
        "artist": "星海乐团",
        "album": "单曲"
    }"#;
    let parsed_shuffled = DeliveryMetadata::from_json_str(shuffled)?;
    assert_eq!(parsed_shuffled.isrc.as_deref(), Some("CNA1B2600001"));
    assert_eq!(
        parsed_shuffled.musical_key,
        Some(MusicalKey::new(KeyRoot::CSharp, KeyMode::Minor))
    );
    assert!(parsed_shuffled.upc.is_none());
    assert!(parsed_shuffled.bpm.is_none());
    assert!(parsed_shuffled.copyright_year.is_none());
    let reencoded = parsed_shuffled.to_canonical_json()?;
    assert_eq!(DeliveryMetadata::from_json_str(&reencoded)?, parsed_shuffled);

    assert!(matches!(
        DeliveryMetadata::from_json_str("{invalid"),
        Err(DeliveryMetadataError::JsonSyntax { .. })
    ));
    assert!(matches!(
        DeliveryMetadata::from_json_str(r#"{"schema_version":99}"#),
        Err(DeliveryMetadataError::UnsupportedSchemaVersion { .. })
    ));
    assert!(matches!(
        DeliveryMetadata::from_json_str(r#"{"schema_version":1}"#),
        Err(DeliveryMetadataError::JsonMissingField { .. })
    ));
    let bad_custom_type = shuffled.replace("\"a_key\": \"1\"", "\"a_key\": 123");
    assert!(matches!(
        DeliveryMetadata::from_json_str(&bad_custom_type),
        Err(DeliveryMetadataError::JsonTypeMismatch { .. })
    ));
    let deep_json = format!(
        "{}{}",
        "[".repeat(MAX_JSON_DEPTH + 2),
        "]".repeat(MAX_JSON_DEPTH + 2)
    );
    assert!(matches!(
        DeliveryMetadata::from_json_str(&deep_json),
        Err(DeliveryMetadataError::JsonDepthExceeded { .. })
    ));
    Ok(())
}

#[test]
fn suite_archive_manifest_roundtrip_sorting_and_dedup() -> Result<(), DeliveryMetadataError> {
    let entry_c = ArchiveEntry::from_payload("stems/vox.wav", b"vocal-bytes", " WAV ")?;
    let entry_a = ArchiveEntry::from_payload("master/final.wav", b"master-bytes", "WAV")?;
    let entry_b = ArchiveEntry::from_payload("stems/drums.wav", b"drum-bytes", "WAV")?;
    assert_eq!(entry_c.format_label, "WAV");
    assert_eq!(entry_c.byte_size, b"vocal-bytes".len() as u64);
    assert_eq!(entry_c.fnv1a64_hex, fnv1a_64_hex(b"vocal-bytes"));
    assert_eq!(entry_c.sha256_hex, sha256_hex(b"vocal-bytes"));

    let m1 = build_archive_manifest(vec![entry_c.clone(), entry_a.clone(), entry_b.clone()])?;
    let m2 = build_archive_manifest(vec![entry_b.clone(), entry_c.clone(), entry_a.clone()])?;
    assert_eq!(m1, m2);
    assert_eq!(m1.entries[0].relative_path, "master/final.wav");
    assert_eq!(m1.entries[1].relative_path, "stems/drums.wav");
    assert_eq!(m1.entries[2].relative_path, "stems/vox.wav");
    assert_eq!(
        m1.total_bytes,
        (b"vocal-bytes".len() + b"master-bytes".len() + b"drum-bytes".len()) as u64
    );
    assert_eq!(m1.manifest_fnv1a64_hex, format!("{:016x}", m1.manifest_fnv1a64));
    assert_eq!(m1.manifest_sha256_hex.len(), 64);

    let json = m1.to_canonical_json()?;
    let decoded = ArchiveManifest::from_json_str(&json)?;
    assert_eq!(decoded, m1);

    let empty = build_archive_manifest(Vec::new())?;
    assert_eq!(empty.total_bytes, 0);
    assert_eq!(ArchiveManifest::from_json_str(&empty.to_canonical_json()?)?, empty);

    let dup_err = build_archive_manifest(vec![entry_a.clone(), entry_a]);
    assert!(matches!(
        dup_err,
        Err(DeliveryMetadataError::DuplicateManifestPath { .. })
    ));

    let mut bad_digest = entry_b;
    bad_digest.fnv1a64_hex = "not-hex".to_string();
    assert!(matches!(
        bad_digest.validate(),
        Err(DeliveryMetadataError::InvalidDigestHex { .. })
    ));
    Ok(())
}

#[test]
fn suite_metadata_domain_validation_boundaries() -> Result<(), DeliveryMetadataError> {
    assert!(validate_bpm(MIN_BPM).is_ok());
    assert!(validate_bpm(MAX_BPM).is_ok());
    for bad_bpm in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, MIN_BPM - 0.01, MAX_BPM + 0.01] {
        let Err(err) = validate_bpm(bad_bpm) else {
            return Err(DeliveryMetadataError::InvalidBpm {
                reason: "预期 BPM 越界但通过了校验".to_string(),
            });
        };
        assert!(matches!(err, DeliveryMetadataError::InvalidBpm { .. }));
        assert_chinese_error(&err);
    }

    assert_eq!(MusicalKey::parse("Db minor")?.to_canonical_string(), "C# minor");
    assert_eq!(MusicalKey::parse("Bb major")?.to_canonical_string(), "A# major");
    assert_eq!(MusicalKey::parse("Am")?.to_short_code(), "Am");
    assert!(matches!(
        MusicalKey::parse("H major"),
        Err(DeliveryMetadataError::InvalidMusicalKey { .. })
    ));
    assert!(matches!(
        MusicalKey::parse(""),
        Err(DeliveryMetadataError::InvalidMusicalKey { .. })
    ));

    let mut meta = sample_metadata();
    meta.copyright_year = Some(MIN_COPYRIGHT_YEAR);
    assert!(meta.validate().is_ok());
    meta.copyright_year = Some(MAX_COPYRIGHT_YEAR);
    assert!(meta.validate().is_ok());
    meta.copyright_year = Some(MIN_COPYRIGHT_YEAR - 1);
    assert!(matches!(
        meta.validate(),
        Err(DeliveryMetadataError::InvalidCopyrightYear { .. })
    ));
    meta.copyright_year = Some(MAX_COPYRIGHT_YEAR + 1);
    assert!(matches!(
        meta.validate(),
        Err(DeliveryMetadataError::InvalidCopyrightYear { .. })
    ));

    let mut bad_title = sample_metadata();
    bad_title.title = "   ".to_string();
    assert!(matches!(
        bad_title.validate(),
        Err(DeliveryMetadataError::EmptyField { .. })
    ));
    bad_title.title = "a".repeat(MAX_TEXT_FIELD_BYTES + 1);
    assert!(matches!(
        bad_title.validate(),
        Err(DeliveryMetadataError::FieldTooLong { .. })
    ));
    bad_title.title = "含控制\u{0007}字符".to_string();
    assert!(matches!(
        bad_title.validate(),
        Err(DeliveryMetadataError::ControlCharInField { .. })
    ));

    let mut bad_ref = sample_metadata();
    bad_ref.originator_ref = "R".repeat(MAX_ORIGINATOR_REF_BYTES + 1);
    assert!(matches!(
        bad_ref.validate(),
        Err(DeliveryMetadataError::FieldTooLong { .. })
    ));

    let mut bad_custom = sample_metadata();
    bad_custom.custom_fields.clear();
    for idx in 0..=MAX_CUSTOM_FIELDS {
        bad_custom
            .custom_fields
            .insert(format!("k_{idx}"), "v".to_string());
    }
    assert!(matches!(
        bad_custom.validate(),
        Err(DeliveryMetadataError::TooManyCustomFields { .. })
    ));

    let mut bad_key = sample_metadata();
    bad_key.custom_fields.clear();
    bad_key
        .custom_fields
        .insert("bad key!".to_string(), "v".to_string());
    assert!(matches!(
        bad_key.validate(),
        Err(DeliveryMetadataError::InvalidCustomFieldKey { .. })
    ));

    let mut seq = sample_metadata();
    seq.sequence.track_number = 0;
    assert!(matches!(
        seq.validate(),
        Err(DeliveryMetadataError::InvalidTrackSequence { .. })
    ));
    seq.sequence.track_number = MAX_TRACK_NUMBER + 1;
    seq.sequence.total_tracks = MAX_TRACK_NUMBER + 1;
    assert!(matches!(
        seq.validate(),
        Err(DeliveryMetadataError::InvalidTrackSequence { .. })
    ));
    seq.sequence = TrackSequence {
        track_number: 1,
        total_tracks: 1,
        disc_number: 0,
        total_discs: 1,
    };
    assert!(matches!(
        seq.validate(),
        Err(DeliveryMetadataError::InvalidDiscSequence { .. })
    ));
    seq.sequence.disc_number = MAX_DISC_NUMBER + 1;
    seq.sequence.total_discs = MAX_DISC_NUMBER + 1;
    assert!(matches!(
        seq.validate(),
        Err(DeliveryMetadataError::InvalidDiscSequence { .. })
    ));
    Ok(())
}

#[test]
fn suite_all_error_variants_are_simplified_chinese() {
    let errors = [
        DeliveryMetadataError::UnsupportedSchemaVersion {
            required: 1,
            actual: 9,
        },
        DeliveryMetadataError::EmptyField {
            field: "title".to_string(),
        },
        DeliveryMetadataError::FieldTooLong {
            field: "title".to_string(),
            max_bytes: 256,
            actual_bytes: 300,
        },
        DeliveryMetadataError::ControlCharInField {
            field: "artist".to_string(),
        },
        DeliveryMetadataError::InvalidIsrcFormat {
            value: "BAD".to_string(),
            reason: "长度错误".to_string(),
        },
        DeliveryMetadataError::InvalidUpcFormat {
            value: "123".to_string(),
            reason: "校验位错误".to_string(),
        },
        DeliveryMetadataError::InvalidBpm {
            reason: "超出范围".to_string(),
        },
        DeliveryMetadataError::InvalidMusicalKey {
            value: "H major".to_string(),
        },
        DeliveryMetadataError::InvalidCopyrightYear { year: 1800 },
        DeliveryMetadataError::InvalidTrackSequence {
            track_number: 5,
            total_tracks: 3,
            reason: "越界".to_string(),
        },
        DeliveryMetadataError::InvalidDiscSequence {
            disc_number: 3,
            total_discs: 2,
            reason: "越界".to_string(),
        },
        DeliveryMetadataError::TooManyCustomFields {
            max: 64,
            actual: 65,
        },
        DeliveryMetadataError::InvalidCustomFieldKey {
            key: "bad!".to_string(),
            reason: "包含非法字符".to_string(),
        },
        DeliveryMetadataError::InvalidTemplate {
            reason: "占位符未闭合".to_string(),
        },
        DeliveryMetadataError::PathTraversalDetected {
            value: "../x".to_string(),
        },
        DeliveryMetadataError::TooManyManifestEntries {
            max: 4096,
            actual: 4097,
        },
        DeliveryMetadataError::DuplicateManifestPath {
            path: "a.wav".to_string(),
        },
        DeliveryMetadataError::InvalidDigestHex {
            field: "sha256_hex".to_string(),
            required_len: 64,
            actual_len: 8,
        },
        DeliveryMetadataError::JsonSyntax {
            position: 2,
            message: "预期引号".to_string(),
        },
        DeliveryMetadataError::JsonMissingField {
            field: "title".to_string(),
        },
        DeliveryMetadataError::JsonTypeMismatch {
            field: "bpm".to_string(),
            required: "数字".to_string(),
        },
        DeliveryMetadataError::JsonDepthExceeded { max_depth: 16 },
    ];
    assert_eq!(errors.len(), 22);
    for err in &errors {
        assert_chinese_error(err);
    }
}
