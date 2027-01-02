use super::*;

fn sample_payload_entry(
    raw_path: &str,
    payload: &[u8],
    method: CompressionMethod,
) -> ArchiveActualEntry {
    ArchiveActualEntry {
        raw_path: raw_path.to_string(),
        compressed_size_bytes: (payload.len() as u64).max(1),
        actual_size_bytes: payload.len() as u64,
        actual_crc32: crc32_ieee(payload),
        actual_sha256_hex: Some(sha256_hex(payload)),
        compression_method: method,
        is_symlink: false,
        is_directory: false,
        encrypted: false,
        mtime_unix_sec: 1_767_312_000,
        payload_bytes: Some(payload.to_vec()),
    }
}

#[test]
fn path_normalization_handles_cross_platform_separators_and_roles() {
    let policy = PathPolicy::default();
    let norm = match normalize_bundle_path(".\\Audio\\\\Stems/./Kick_01.wav", &policy) {
        Ok(p) => p,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(norm, "Audio/Stems/Kick_01.wav");
    assert_eq!(
        ArchiveEntryRole::classify_path(&norm),
        ArchiveEntryRole::AudioAsset
    );
    assert_eq!(
        ArchiveEntryRole::classify_path("project.udaw"),
        ArchiveEntryRole::ProjectFile
    );
    assert_eq!(
        ArchiveEntryRole::classify_path("manifest.udm"),
        ArchiveEntryRole::Manifest
    );
    assert_eq!(
        ArchiveEntryRole::classify_path("midi/lead.mid"),
        ArchiveEntryRole::MidiAsset
    );
    assert_eq!(
        ArchiveEntryRole::classify_path("presets/synth.fxp"),
        ArchiveEntryRole::PresetData
    );
    assert_eq!(
        ArchiveEntryRole::classify_path("cache/kick.pkf"),
        ArchiveEntryRole::PeakCache
    );
}

#[test]
fn path_normalization_rejects_unsafe_and_reserved_paths() {
    let policy = PathPolicy::default();
    assert_eq!(
        normalize_bundle_path("", &policy),
        Err(PathError::EmptyPath)
    );
    assert_eq!(
        normalize_bundle_path("./.", &policy),
        Err(PathError::EmptyPath)
    );
    assert_eq!(
        normalize_bundle_path("/etc/passwd", &policy),
        Err(PathError::AbsoluteUnixPath)
    );
    assert_eq!(
        normalize_bundle_path("C:\\Users\\demo\\a.wav", &policy),
        Err(PathError::WindowsDrivePrefix)
    );
    assert_eq!(
        normalize_bundle_path("\\\\server\\share\\a.wav", &policy),
        Err(PathError::UncPathPrefix)
    );
    assert_eq!(
        normalize_bundle_path("audio/../../escape.wav", &policy),
        Err(PathError::ParentTraversal)
    );
    assert!(matches!(
        normalize_bundle_path("audio/bad\0name.wav", &policy),
        Err(PathError::ControlCharacter('\0'))
    ));
    assert!(matches!(
        normalize_bundle_path("audio/bad?.wav", &policy),
        Err(PathError::InvalidWindowsChar('?'))
    ));
    assert!(matches!(
        normalize_bundle_path("audio/CON.wav", &policy),
        Err(PathError::ReservedDeviceName(_))
    ));
    assert!(matches!(
        normalize_bundle_path("audio/com1", &policy),
        Err(PathError::ReservedDeviceName(_))
    ));
    assert!(matches!(
        normalize_bundle_path("audio/trailing. ", &policy),
        Err(PathError::TrailingDotOrSpace(_))
    ));
    let tight = PathPolicy {
        max_path_bytes: 12,
        max_segment_bytes: 8,
        max_depth: 2,
        reject_windows_reserved_names: true,
        reject_trailing_dot_or_space: true,
    };
    assert!(matches!(
        normalize_bundle_path("a/b/c.wav", &tight),
        Err(PathError::DepthExceeded { .. })
    ));
    assert!(matches!(
        normalize_bundle_path("a/very_long_segment.wav", &tight),
        Err(PathError::SegmentTooLong { .. })
    ));
    assert!(matches!(
        normalize_bundle_path("dir/123456789", &tight),
        Err(PathError::SegmentTooLong { .. })
    ));
    assert!(matches!(
        normalize_bundle_path("dir123/file123", &tight),
        Err(PathError::PathTooLong { .. })
    ));
}

#[test]
fn checksum_primitives_match_standard_vectors() {
    assert_eq!(crc32_ieee(b"123456789"), 0xcbf4_3926);
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(fnv1a_64(b"unbound-daw"), fnv1a_64(b"unbound-daw"));
    assert_ne!(fnv1a_64(b"unbound-daw"), fnv1a_64(b"unbound-ui"));
}

#[test]
fn manifest_canonical_roundtrip_and_strict_parser_errors() {
    let policy = PathPolicy::default();
    let entries = vec![
        sample_payload_entry(
            "audio\\kick.wav",
            b"RIFF_KICK_DATA",
            CompressionMethod::Deflate,
        ),
        sample_payload_entry(
            "project.udaw",
            b"DAW_PROJECT_STATE",
            CompressionMethod::Stored,
        ),
    ];
    let mut manifest = match build_manifest_from_entries(
        "bundle-001",
        "DemoSong",
        "0.9.0",
        1_767_312_000,
        SourcePlatform::Windows,
        &entries,
        &policy,
    ) {
        Ok(m) => m,
        Err(err) => return assert_eq!(err, ""),
    };
    manifest
        .metadata
        .insert("sample_rate".to_string(), "48000".to_string());

    let text = manifest.canonical_text();
    let parsed = match ArchiveManifest::parse_canonical_text(&text, &policy) {
        Ok(m) => m,
        Err(err) => return assert_eq!(err, ""),
    };
    assert_eq!(parsed.bundle_id, "bundle-001");
    assert_eq!(parsed.total_declared_files, 2);
    assert_eq!(parsed.digest_sha256_hex(), manifest.digest_sha256_hex());
    assert_eq!(parsed.entries[0].normalized_path, "audio/kick.wav");
    assert_eq!(parsed.entries[1].normalized_path, "project.udaw");

    assert!(ArchiveManifest::parse_canonical_text("BAD_MAGIC", &policy).is_err());
    let tampered = text.replace("total_declared_files=2", "total_declared_files=9");
    assert!(ArchiveManifest::parse_canonical_text(&tampered, &policy).is_err());
    let bad_ver = text.replace("schema_version=1", "schema_version=99");
    assert!(ArchiveManifest::parse_canonical_text(&bad_ver, &policy).is_err());
}

#[test]
fn verify_archive_bundle_succeeds_for_clean_bundle() {
    let policy = VerificationPolicy {
        require_sha256: true,
        require_manifest_entry: true,
        ..VerificationPolicy::default()
    };
    let entries = vec![
        sample_payload_entry("manifest.udm", b"MANIFEST_STUB", CompressionMethod::Stored),
        sample_payload_entry("project.udaw", b"PROJECT_BODY", CompressionMethod::Deflate),
        sample_payload_entry(
            "Audio\\Snare.wav",
            b"SNARE_PCM_BYTES",
            CompressionMethod::Deflate,
        ),
    ];
    let manifest = match build_manifest_from_entries(
        "bundle-ok",
        "CleanProject",
        "0.9.0",
        1_767_312_100,
        SourcePlatform::MacOs,
        &entries,
        &policy.path_policy,
    ) {
        Ok(m) => m,
        Err(err) => return assert_eq!(err, ""),
    };
    let report = verify_archive_bundle(&manifest, &entries, &policy);
    assert!(report.passed);
    assert_eq!(report.status, VerificationStatus::Verified);
    assert_eq!(report.stats.matched_count, 3);
    assert!(report.issues.is_empty());
    assert!(report.summary_text().contains("校验通过"));
}

#[test]
fn verify_archive_bundle_detects_case_collision_and_zip_bomb() {
    let policy = VerificationPolicy {
        max_compression_ratio: 10.0,
        ..VerificationPolicy::default()
    };
    let mut bomb = sample_payload_entry("audio/huge.wav", b"abcd", CompressionMethod::Deflate);
    bomb.compressed_size_bytes = 1;
    bomb.actual_size_bytes = 500;
    bomb.payload_bytes = None;

    let upper = sample_payload_entry("Audio/Vocal.wav", b"vocal-1", CompressionMethod::Deflate);
    let lower = sample_payload_entry("audio/vocal.wav", b"vocal-2", CompressionMethod::Deflate);

    let manifest = match build_manifest_from_entries(
        "bundle-sec",
        "SecurityTest",
        "0.9.0",
        1_767_312_200,
        SourcePlatform::Linux,
        &[upper.clone()],
        &policy.path_policy,
    ) {
        Ok(m) => m,
        Err(err) => return assert_eq!(err, ""),
    };

    let mut symlink = sample_payload_entry("link.wav", b"x", CompressionMethod::Stored);
    symlink.is_symlink = true;
    let mut encrypted = sample_payload_entry("secret.wav", b"y", CompressionMethod::Stored);
    encrypted.encrypted = true;

    let report = verify_archive_bundle(
        &manifest,
        &[upper, lower, bomb, symlink, encrypted],
        &policy,
    );
    assert!(!report.passed);
    assert_eq!(report.status, VerificationStatus::Failed);
    assert!(report.stats.case_collision_count >= 1);
    assert!(report.stats.zip_bomb_flag_count >= 1);
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == IssueCode::SymlinkRejected)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == IssueCode::EncryptedEntryRejected)
    );

    let actions = plan_bundle_remediation(&report);
    assert!(
        actions
            .iter()
            .any(|a| a.kind == RemediationKind::AbortZipBomb)
    );
    assert!(
        actions
            .iter()
            .any(|a| a.kind == RemediationKind::RenameCaseCollision)
    );
    assert!(
        actions
            .iter()
            .any(|a| a.kind == RemediationKind::RejectUnsafeEntry)
    );
}

#[test]
fn verify_archive_bundle_handles_checksum_tamper_optional_and_extra_files() {
    let policy = VerificationPolicy {
        allow_extra_unlisted_files: true,
        allow_missing_optional_files: true,
        require_sha256: true,
        ..VerificationPolicy::default()
    };
    let req_entry =
        sample_payload_entry("project.udaw", b"GOOD_PROJECT", CompressionMethod::Stored);
    let opt_entry = sample_payload_entry(
        "cache/peak.pkf",
        b"OPTIONAL_PEAK",
        CompressionMethod::Deflate,
    );
    let mut manifest = match build_manifest_from_entries(
        "bundle-diff",
        "DiffTest",
        "0.9.0",
        1_767_312_300,
        SourcePlatform::Windows,
        &[req_entry.clone(), opt_entry],
        &policy.path_policy,
    ) {
        Ok(m) => m,
        Err(err) => return assert_eq!(err, ""),
    };
    manifest.entries[0].required = false;

    let extra = sample_payload_entry("notes/readme.txt", b"EXTRA", CompressionMethod::Stored);
    let clean_report =
        verify_archive_bundle(&manifest, &[req_entry.clone(), extra.clone()], &policy);
    assert!(clean_report.passed);
    assert_eq!(
        clean_report.status,
        VerificationStatus::VerifiedWithWarnings
    );
    assert_eq!(clean_report.stats.missing_optional_count, 1);
    assert_eq!(clean_report.stats.extra_unlisted_count, 1);

    let mut tampered = req_entry;
    tampered.payload_bytes = Some(b"EVIL_PROJECT".to_vec());
    let fail_report = verify_archive_bundle(&manifest, &[tampered, extra], &policy);
    assert!(!fail_report.passed);
    assert!(
        fail_report
            .issues
            .iter()
            .any(|i| i.code == IssueCode::PayloadDigestMismatch)
    );
    let actions = plan_bundle_remediation(&fail_report);
    assert!(
        actions
            .iter()
            .any(|a| a.kind == RemediationKind::RecomputeChecksum)
    );
}
