use super::*;

fn sample_metadata() -> DeliveryMetadata {
    let mut custom_fields = BTreeMap::new();
    custom_fields.insert("producer".to_string(), "林知夏".to_string());
    custom_fields.insert("album_mood".to_string(), "静谧".to_string());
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
        upc: Some("036000291452".to_string()),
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
fn isrc_validation_and_normalization() -> Result<(), DeliveryMetadataError> {
    assert_eq!(
        normalize_and_validate_isrc("cn-a1b-26-00042")?,
        "CNA1B2600042"
    );
    assert_eq!(normalize_and_validate_isrc("USRC17607839")?, "USRC17607839");
    assert!(matches!(
        normalize_and_validate_isrc("USRC176"),
        Err(DeliveryMetadataError::InvalidIsrcFormat { .. })
    ));
    assert!(matches!(
        normalize_and_validate_isrc("12RC17607839"),
        Err(DeliveryMetadataError::InvalidIsrcFormat { .. })
    ));
    assert!(matches!(
        normalize_and_validate_isrc("USRC1760783X"),
        Err(DeliveryMetadataError::InvalidIsrcFormat { .. })
    ));
    Ok(())
}

#[test]
fn upc_and_ean_check_digit_validation() -> Result<(), DeliveryMetadataError> {
    assert_eq!(normalize_and_validate_upc("036000291452")?, "036000291452");
    assert_eq!(normalize_and_validate_upc("036000-291452")?, "036000291452");
    assert_eq!(
        normalize_and_validate_upc("4006381333931")?,
        "4006381333931"
    );
    assert!(matches!(
        normalize_and_validate_upc("036000291453"),
        Err(DeliveryMetadataError::InvalidUpcFormat { .. })
    ));
    assert!(matches!(
        normalize_and_validate_upc("4006381333932"),
        Err(DeliveryMetadataError::InvalidUpcFormat { .. })
    ));
    assert!(matches!(
        normalize_and_validate_upc("12345"),
        Err(DeliveryMetadataError::InvalidUpcFormat { .. })
    ));
    Ok(())
}

#[test]
fn bpm_key_copyright_and_sequence_validation() -> Result<(), DeliveryMetadataError> {
    assert!(validate_bpm(20.0).is_ok());
    assert!(validate_bpm(400.0).is_ok());
    assert!(matches!(
        validate_bpm(f64::NAN),
        Err(DeliveryMetadataError::InvalidBpm { .. })
    ));
    assert!(matches!(
        validate_bpm(f64::INFINITY),
        Err(DeliveryMetadataError::InvalidBpm { .. })
    ));
    assert!(matches!(
        validate_bpm(19.9),
        Err(DeliveryMetadataError::InvalidBpm { .. })
    ));
    assert!(matches!(
        validate_bpm(400.1),
        Err(DeliveryMetadataError::InvalidBpm { .. })
    ));

    assert_eq!(
        MusicalKey::parse("Db minor")?.to_canonical_string(),
        "C# minor"
    );
    assert_eq!(
        MusicalKey::parse("Bb major")?.to_canonical_string(),
        "A# major"
    );
    assert_eq!(MusicalKey::parse("Am")?.to_short_code(), "Am");
    assert!(matches!(
        MusicalKey::parse("H major"),
        Err(DeliveryMetadataError::InvalidMusicalKey { .. })
    ));

    let mut meta = sample_metadata();
    meta.copyright_year = Some(1899);
    assert!(matches!(
        meta.validate(),
        Err(DeliveryMetadataError::InvalidCopyrightYear { .. })
    ));

    let mut meta_seq = sample_metadata();
    meta_seq.sequence.track_number = 15;
    meta_seq.sequence.total_tracks = 12;
    assert!(matches!(
        meta_seq.validate(),
        Err(DeliveryMetadataError::InvalidTrackSequence { .. })
    ));

    let mut meta_disc = sample_metadata();
    meta_disc.sequence.disc_number = 3;
    meta_disc.sequence.total_discs = 2;
    assert!(matches!(
        meta_disc.validate(),
        Err(DeliveryMetadataError::InvalidDiscSequence { .. })
    ));
    Ok(())
}

#[test]
fn filename_template_and_path_traversal_guards() -> Result<(), DeliveryMetadataError> {
    let meta = sample_metadata();
    let tpl = FilenameTemplate::new("{disc}-{track2}_{artist}_{title}_{isrc}.{ext}")?;
    let name = render_filename(&tpl, &meta, "wav")?;
    assert_eq!(name, "1-03_星海乐团_潮汐回响_CNA1B2600042.wav");

    assert!(matches!(
        FilenameTemplate::new("../{title}.{ext}"),
        Err(DeliveryMetadataError::PathTraversalDetected { .. })
    ));
    assert!(matches!(
        FilenameTemplate::new("sub/{title}.{ext}"),
        Err(DeliveryMetadataError::PathTraversalDetected { .. })
    ));
    assert!(matches!(
        FilenameTemplate::new("sub\\{title}.{ext}"),
        Err(DeliveryMetadataError::PathTraversalDetected { .. })
    ));

    let mut bad_meta = sample_metadata();
    bad_meta.title = "非法/名称".to_string();
    assert!(matches!(
        render_filename(&tpl, &bad_meta, "wav"),
        Err(DeliveryMetadataError::PathTraversalDetected { .. })
    ));

    bad_meta.title = "CON".to_string();
    let simple_tpl = FilenameTemplate::new("{title}.{ext}")?;
    assert!(matches!(
        render_filename(&simple_tpl, &bad_meta, "wav"),
        Err(DeliveryMetadataError::PathTraversalDetected { .. })
    ));

    assert_eq!(
        validate_safe_relative_path("stems/01_drums.wav")?,
        "stems/01_drums.wav"
    );
    assert!(matches!(
        validate_safe_relative_path("/etc/passwd"),
        Err(DeliveryMetadataError::PathTraversalDetected { .. })
    ));
    assert!(matches!(
        validate_safe_relative_path("stems/../secret.wav"),
        Err(DeliveryMetadataError::PathTraversalDetected { .. })
    ));
    assert!(matches!(
        validate_safe_relative_path("C:stems/a.wav"),
        Err(DeliveryMetadataError::PathTraversalDetected { .. })
    ));
    Ok(())
}

#[test]
fn deterministic_fnv1a_and_sha256_vectors() {
    assert_eq!(fnv1a_64(b""), 0xcbf29ce484222325);
    assert_eq!(fnv1a_64(b"a"), 0xaf63dc4c8601ec8c);
    assert_eq!(fnv1a_64(b"foobar"), 0x85944171f73967e8);

    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn canonical_json_roundtrip_and_key_order_invariance() -> Result<(), DeliveryMetadataError> {
    let meta_a = sample_metadata();
    let mut meta_b = sample_metadata();
    let mut reordered = BTreeMap::new();
    reordered.insert("album_mood".to_string(), "静谧".to_string());
    reordered.insert("producer".to_string(), "林知夏".to_string());
    meta_b.custom_fields = reordered;

    let json_a = meta_a.to_canonical_json()?;
    let json_b = meta_b.to_canonical_json()?;
    assert_eq!(json_a, json_b);
    assert_eq!(
        meta_a.fingerprint_fnv1a64_hex()?,
        meta_b.fingerprint_fnv1a64_hex()?
    );
    assert_eq!(
        meta_a.fingerprint_sha256_hex()?,
        meta_b.fingerprint_sha256_hex()?
    );

    let decoded = DeliveryMetadata::from_json_str(&json_a)?;
    assert_eq!(decoded, meta_a.normalized()?);
    assert!(json_a.contains(DELIVERY_METADATA_EXTRA_FIELD_KEY));
    Ok(())
}

#[test]
fn archive_manifest_sorting_dedup_and_json_roundtrip() -> Result<(), DeliveryMetadataError> {
    let entry_b = ArchiveEntry::from_payload("stems/vox.wav", b"vocal-bytes", "WAV")?;
    let entry_a = ArchiveEntry::from_payload("stems/drums.wav", b"drum-bytes", "WAV")?;

    let m1 = build_archive_manifest(vec![entry_b.clone(), entry_a.clone()])?;
    let m2 = build_archive_manifest(vec![entry_a.clone(), entry_b.clone()])?;
    assert_eq!(m1, m2);
    assert_eq!(m1.entries[0].relative_path, "stems/drums.wav");
    assert_eq!(m1.entries[1].relative_path, "stems/vox.wav");
    assert_eq!(
        m1.total_bytes,
        (b"vocal-bytes".len() + b"drum-bytes".len()) as u64
    );

    let json = m1.to_canonical_json()?;
    let parsed = ArchiveManifest::from_json_str(&json)?;
    assert_eq!(parsed, m1);

    let dup_err = build_archive_manifest(vec![entry_a.clone(), entry_a]);
    assert!(matches!(
        dup_err,
        Err(DeliveryMetadataError::DuplicateManifestPath { .. })
    ));
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese() {
    let errors = vec![
        DeliveryMetadataError::UnsupportedSchemaVersion {
            required: 1,
            actual: 9,
        },
        DeliveryMetadataError::EmptyField {
            field: "title".to_string(),
        },
        DeliveryMetadataError::PathTraversalDetected {
            value: "../x".to_string(),
        },
        DeliveryMetadataError::InvalidBpm {
            reason: "超出范围".to_string(),
        },
        DeliveryMetadataError::DuplicateManifestPath {
            path: "a.wav".to_string(),
        },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
