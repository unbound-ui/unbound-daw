use super::{
    AudioReference, DawprojectSchemaVersion, ManifestError, ManifestLimits, ZipEntryMetadata,
    extract_project_schema_version, normalize_audio_reference_path, normalize_zip_entry_path,
    parse_schema_version, validate_dawproject_manifest,
};

fn sample_entries() -> Vec<ZipEntryMetadata> {
    vec![
        ZipEntryMetadata {
            path: "project.xml".to_string(),
            uncompressed_size: 1024,
            is_directory: false,
        },
        ZipEntryMetadata {
            path: "audio/".to_string(),
            uncompressed_size: 0,
            is_directory: true,
        },
        ZipEntryMetadata {
            path: "audio/kick.wav".to_string(),
            uncompressed_size: 4096,
            is_directory: false,
        },
        ZipEntryMetadata {
            path: "audio/unused.flac".to_string(),
            uncompressed_size: 2048,
            is_directory: false,
        },
    ]
}

fn sample_project_xml() -> &'static str {
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Project version=\"1.0\"></Project>"
}

#[test]
fn valid_manifest_passes_and_reports_unreferenced_audio() {
    let entries = sample_entries();
    let refs = vec![AudioReference {
        raw_path: "./audio/kick.wav".to_string(),
        channel_count: Some(2),
        sample_rate_hz: Some(48_000),
        external: false,
    }];
    let validated = validate_dawproject_manifest(
        &entries,
        sample_project_xml(),
        &refs,
        &ManifestLimits::default(),
    );
    assert!(validated.is_ok());
    if let Ok(manifest) = validated {
        assert_eq!(
            manifest.schema_version,
            DawprojectSchemaVersion { major: 1, minor: 0 }
        );
        assert_eq!(manifest.project_xml_path, "project.xml");
        assert_eq!(manifest.total_referenced_audio_bytes, 4096);
        assert_eq!(
            manifest.resolved_audio_sizes.get("audio/kick.wav"),
            Some(&4096)
        );
        assert!(
            manifest
                .unreferenced_audio_entries
                .contains("audio/unused.flac")
        );
        assert_eq!(manifest.audio_references.len(), 1);
    }
}

#[test]
fn schema_version_parsing_and_extraction() {
    assert_eq!(
        parse_schema_version("1.0"),
        Ok(DawprojectSchemaVersion { major: 1, minor: 0 })
    );
    assert_eq!(
        parse_schema_version(" 2.13 "),
        Ok(DawprojectSchemaVersion {
            major: 2,
            minor: 13
        })
    );
    assert!(matches!(
        parse_schema_version(""),
        Err(ManifestError::MissingSchemaVersion)
    ));
    assert!(matches!(
        parse_schema_version("1.0.0"),
        Err(ManifestError::InvalidSchemaVersion(_))
    ));
    assert!(matches!(
        parse_schema_version("1.x"),
        Err(ManifestError::InvalidSchemaVersion(_))
    ));
    assert_eq!(
        extract_project_schema_version("\u{feff}<Project name='demo' version='1.0'/>"),
        Ok(DawprojectSchemaVersion { major: 1, minor: 0 })
    );
    assert!(matches!(
        extract_project_schema_version("   "),
        Err(ManifestError::EmptyProjectXml)
    ));
    assert!(matches!(
        extract_project_schema_version("<Track version=\"1.0\"/>"),
        Err(ManifestError::InvalidProjectXmlRoot(_))
    ));
    assert!(matches!(
        extract_project_schema_version("<Project name=\"demo\"/>"),
        Err(ManifestError::MissingSchemaVersion)
    ));
}

#[test]
fn rejects_unsupported_schema_version() {
    let entries = sample_entries();
    let result = validate_dawproject_manifest(
        &entries,
        "<Project version=\"1.2\"></Project>",
        &[],
        &ManifestLimits::default(),
    );
    assert!(matches!(
        result,
        Err(ManifestError::UnsupportedSchemaVersion {
            supported_major: 1,
            max_minor: 0,
            ..
        })
    ));
}

#[test]
fn rejects_missing_and_duplicate_zip_entries() {
    let no_xml = vec![ZipEntryMetadata {
        path: "audio/kick.wav".to_string(),
        uncompressed_size: 4096,
        is_directory: false,
    }];
    assert_eq!(
        validate_dawproject_manifest(
            &no_xml,
            sample_project_xml(),
            &[],
            &ManifestLimits::default()
        ),
        Err(ManifestError::MissingProjectXml)
    );

    let dup_entries = vec![
        ZipEntryMetadata {
            path: "project.xml".to_string(),
            uncompressed_size: 1024,
            is_directory: false,
        },
        ZipEntryMetadata {
            path: "project.xml".to_string(),
            uncompressed_size: 512,
            is_directory: false,
        },
    ];
    assert_eq!(
        validate_dawproject_manifest(
            &dup_entries,
            sample_project_xml(),
            &[],
            &ManifestLimits::default()
        ),
        Err(ManifestError::DuplicateZipEntry("project.xml".to_string()))
    );
}

#[test]
fn rejects_invalid_zip_entry_paths() {
    assert!(matches!(
        normalize_zip_entry_path("/project.xml"),
        Err(ManifestError::InvalidZipEntryPath(_))
    ));
    assert!(matches!(
        normalize_zip_entry_path("audio/../project.xml"),
        Err(ManifestError::InvalidZipEntryPath(_))
    ));
    assert!(matches!(
        normalize_zip_entry_path("audio\\kick.wav"),
        Err(ManifestError::InvalidZipEntryPath(_))
    ));
    assert!(matches!(
        normalize_zip_entry_path("C:/audio/kick.wav"),
        Err(ManifestError::InvalidZipEntryPath(_))
    ));
}

#[test]
fn rejects_unsafe_audio_reference_paths() {
    assert!(matches!(
        normalize_audio_reference_path(""),
        Err(ManifestError::InvalidAudioReferencePath { .. })
    ));
    assert!(matches!(
        normalize_audio_reference_path("/audio/kick.wav"),
        Err(ManifestError::InvalidAudioReferencePath { .. })
    ));
    assert!(matches!(
        normalize_audio_reference_path("../outside.wav"),
        Err(ManifestError::InvalidAudioReferencePath { .. })
    ));
    assert!(matches!(
        normalize_audio_reference_path("file:audio/kick.wav"),
        Err(ManifestError::InvalidAudioReferencePath { .. })
    ));
    assert!(matches!(
        normalize_audio_reference_path("audio/kick.wav?raw=1"),
        Err(ManifestError::InvalidAudioReferencePath { .. })
    ));
    assert!(matches!(
        normalize_audio_reference_path("audio/notes.txt"),
        Err(ManifestError::InvalidAudioReferencePath { .. })
    ));
    assert_eq!(
        normalize_audio_reference_path("./audio/./kick.wav"),
        Ok("audio/kick.wav".to_string())
    );
}

#[test]
fn rejects_duplicate_missing_and_external_audio_refs() {
    let entries = sample_entries();
    let dup_refs = vec![
        AudioReference {
            raw_path: "audio/kick.wav".to_string(),
            channel_count: None,
            sample_rate_hz: None,
            external: false,
        },
        AudioReference {
            raw_path: "./audio/kick.wav".to_string(),
            channel_count: None,
            sample_rate_hz: None,
            external: false,
        },
    ];
    assert_eq!(
        validate_dawproject_manifest(
            &entries,
            sample_project_xml(),
            &dup_refs,
            &ManifestLimits::default()
        ),
        Err(ManifestError::DuplicateAudioReference(
            "audio/kick.wav".to_string()
        ))
    );

    let missing_ref = vec![AudioReference {
        raw_path: "audio/snare.wav".to_string(),
        channel_count: None,
        sample_rate_hz: None,
        external: false,
    }];
    assert_eq!(
        validate_dawproject_manifest(
            &entries,
            sample_project_xml(),
            &missing_ref,
            &ManifestLimits::default()
        ),
        Err(ManifestError::MissingAudioEntry(
            "audio/snare.wav".to_string()
        ))
    );

    let external_ref = vec![AudioReference {
        raw_path: "samples/external.wav".to_string(),
        channel_count: None,
        sample_rate_hz: None,
        external: true,
    }];
    assert_eq!(
        validate_dawproject_manifest(
            &entries,
            sample_project_xml(),
            &external_ref,
            &ManifestLimits::default()
        ),
        Err(ManifestError::ExternalAudioNotAllowed(
            "samples/external.wav".to_string()
        ))
    );

    let relaxed = ManifestLimits {
        allow_external_audio: true,
        ..ManifestLimits::default()
    };
    let ok = validate_dawproject_manifest(&entries, sample_project_xml(), &external_ref, &relaxed);
    assert!(ok.is_ok());
}

#[test]
fn enforces_entry_ref_and_size_limits() {
    let entries = sample_entries();
    let too_many_entries = ManifestLimits {
        max_entries: 2,
        ..ManifestLimits::default()
    };
    assert_eq!(
        validate_dawproject_manifest(&entries, sample_project_xml(), &[], &too_many_entries),
        Err(ManifestError::ExcessiveEntryCount { count: 4, limit: 2 })
    );

    let refs = vec![
        AudioReference {
            raw_path: "audio/kick.wav".to_string(),
            channel_count: None,
            sample_rate_hz: None,
            external: false,
        },
        AudioReference {
            raw_path: "audio/unused.flac".to_string(),
            channel_count: None,
            sample_rate_hz: None,
            external: false,
        },
    ];
    let too_many_refs = ManifestLimits {
        max_audio_references: 1,
        ..ManifestLimits::default()
    };
    assert_eq!(
        validate_dawproject_manifest(&entries, sample_project_xml(), &refs, &too_many_refs),
        Err(ManifestError::ExcessiveAudioReferenceCount { count: 2, limit: 1 })
    );

    let size_limit = ManifestLimits {
        max_total_audio_bytes: 5000,
        ..ManifestLimits::default()
    };
    assert_eq!(
        validate_dawproject_manifest(&entries, sample_project_xml(), &refs, &size_limit),
        Err(ManifestError::TotalAudioSizeExceeded {
            total_bytes: 6144,
            limit_bytes: 5000,
        })
    );
}
