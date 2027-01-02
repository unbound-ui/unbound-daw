use std::collections::BTreeMap;

use super::{
    ArchiveEntry, ArchiveManifest, ArchiveVerifierError, ArchiveVerifierPolicy, AssetKind,
    DependencyRef, FindingCategory, FindingSeverity, build_manifest_from_payloads,
    compute_manifest_signature, detect_case_insensitive_collisions, fnv1a_64_bytes, fnv1a_64_hex,
    is_external_absolute_path, normalize_archive_path, sign_manifest, validate_archive_entry_path,
    verify_archive_manifest, verify_manifest_signature,
};

fn build_sample_fixture() -> Result<(ArchiveManifest, BTreeMap<String, Vec<u8>>), String> {
    let project_bytes = b"unbound-daw-project-v1".to_vec();
    let sample_bytes = b"RIFF-PCM-SAMPLE-48K".to_vec();
    let ir_bytes = b"RIFF-IMPULSE-HALL-2S".to_vec();

    let payloads_input = vec![
        (
            "project.udaw".to_string(),
            AssetKind::ProjectFile,
            project_bytes.clone(),
        ),
        (
            "samples/kick.wav".to_string(),
            AssetKind::AudioSample,
            sample_bytes.clone(),
        ),
        (
            "ir/hall.wav".to_string(),
            AssetKind::ImpulseResponse,
            ir_bytes.clone(),
        ),
    ];

    let deps = vec![
        DependencyRef {
            asset_id: "sample-kick".to_string(),
            kind: AssetKind::AudioSample,
            source_path: "/studio/drums/kick.wav".to_string(),
            expected_archive_path: "samples/kick.wav".to_string(),
            required: true,
            embedded: true,
        },
        DependencyRef {
            asset_id: "ir-hall".to_string(),
            kind: AssetKind::ImpulseResponse,
            source_path: "C:\\IR\\hall.wav".to_string(),
            expected_archive_path: "ir/hall.wav".to_string(),
            required: true,
            embedded: true,
        },
    ];

    let manifest =
        build_manifest_from_payloads(1, "交响乐工程", 1_798_000_000, &payloads_input, deps)
            .map_err(|e| e.to_string())?;

    let mut actual_payloads = BTreeMap::new();
    actual_payloads.insert("project.udaw".to_string(), project_bytes);
    actual_payloads.insert("samples/kick.wav".to_string(), sample_bytes);
    actual_payloads.insert("ir/hall.wav".to_string(), ir_bytes);

    Ok((manifest, actual_payloads))
}

#[test]
fn normalize_archive_path_collapses_slashes_and_dots() -> Result<(), String> {
    let double_sep = format!("{}{}", '/', '/');
    let raw = format!("samples{double_sep}.\\drums\\kick.wav");
    let normalized = normalize_archive_path(&raw).map_err(|e| e.to_string())?;
    assert_eq!(normalized, "samples/drums/kick.wav");
    Ok(())
}

#[test]
fn normalize_archive_path_rejects_traversal_and_unsafe_paths() {
    assert!(matches!(
        normalize_archive_path("../secret.wav"),
        Err(ArchiveVerifierError::PathTraversalDetected(_))
    ));
    assert!(matches!(
        normalize_archive_path("samples/../../etc/passwd"),
        Err(ArchiveVerifierError::PathTraversalDetected(_))
    ));
    assert!(matches!(
        normalize_archive_path("/abs/path.wav"),
        Err(ArchiveVerifierError::AbsolutePathRejected(_))
    ));
    assert!(matches!(
        normalize_archive_path("C:\\windows\\system32\\a.wav"),
        Err(ArchiveVerifierError::WindowsDrivePrefixRejected(_))
    ));
    let scheme_path = format!("file:{}{}tmp/a.wav", '/', '/');
    assert!(matches!(
        normalize_archive_path(&scheme_path),
        Err(ArchiveVerifierError::UrlSchemeRejected(_))
    ));
    assert!(matches!(
        normalize_archive_path("samples/dir/"),
        Err(ArchiveVerifierError::DirectoryPathRejected(_))
    ));
    assert!(matches!(
        normalize_archive_path("samples/CON.wav"),
        Err(ArchiveVerifierError::ReservedDeviceNameRejected(_))
    ));
    assert!(matches!(
        normalize_archive_path("samples/bad\0name.wav"),
        Err(ArchiveVerifierError::ControlCharacterInPath(_))
    ));
    assert!(matches!(
        validate_archive_entry_path("   "),
        Err(ArchiveVerifierError::EmptyPath)
    ));
}

#[test]
fn detect_external_absolute_paths_works() {
    assert!(is_external_absolute_path("/mnt/samples/a.wav"));
    assert!(is_external_absolute_path("D:\\audio\\b.wav"));
    let url = format!("https:{}{}example.com/ir.wav", '/', '/');
    assert!(is_external_absolute_path(&url));
    assert!(!is_external_absolute_path("samples/a.wav"));
}

#[test]
fn detect_case_collisions_identifies_conflicts() {
    let paths = vec![
        "samples/Kick.wav".to_string(),
        "samples/kick.wav".to_string(),
        "ir/hall.wav".to_string(),
    ];
    let collisions = detect_case_insensitive_collisions(&paths);
    assert_eq!(collisions.len(), 1);
    assert_eq!(
        collisions[0],
        (
            "samples/Kick.wav".to_string(),
            "samples/kick.wav".to_string()
        )
    );
}

#[test]
fn fnv1a_signature_roundtrip_and_tamper_detection() -> Result<(), String> {
    let (mut manifest, _) = build_sample_fixture()?;
    assert_eq!(fnv1a_64_bytes(b"hello"), fnv1a_64_bytes(b"hello"));
    assert_eq!(fnv1a_64_hex(b"hello").len(), 16);

    verify_manifest_signature(&manifest).map_err(|e| e.to_string())?;
    let sig_before = compute_manifest_signature(&manifest);

    manifest.project_name = "被篡改工程".to_string();
    assert!(matches!(
        verify_manifest_signature(&manifest),
        Err(ArchiveVerifierError::SignatureMismatch { .. })
    ));

    let sig_after = sign_manifest(&mut manifest);
    assert_ne!(sig_before, sig_after);
    verify_manifest_signature(&manifest).map_err(|e| e.to_string())?;

    manifest.signature_fnv1a64 = None;
    assert!(matches!(
        verify_manifest_signature(&manifest),
        Err(ArchiveVerifierError::SignatureMissing)
    ));
    Ok(())
}

#[test]
fn verify_archive_manifest_passes_clean_self_contained_archive() -> Result<(), String> {
    let (manifest, payloads) = build_sample_fixture()?;
    let report = verify_archive_manifest(&manifest, &payloads, &ArchiveVerifierPolicy::default());
    assert!(report.is_passed());
    assert!(report.signature_valid);
    assert!(report.self_contained);
    assert!(report.missing_assets.is_empty());
    assert!(report.findings.is_empty());
    assert!(report.format_summary_zh().contains("通过"));
    Ok(())
}

#[test]
fn verify_archive_manifest_flags_unbundled_sample_and_ir() -> Result<(), String> {
    let (mut manifest, mut payloads) = build_sample_fixture()?;
    manifest.dependencies[0].embedded = false;
    manifest.dependencies[1].embedded = false;
    payloads.remove("ir/hall.wav");
    sign_manifest(&mut manifest);

    let report = verify_archive_manifest(&manifest, &payloads, &ArchiveVerifierPolicy::default());
    assert!(!report.is_passed());
    assert!(!report.self_contained);
    assert_eq!(report.missing_assets.len(), 1);
    assert_eq!(
        report.missing_assets[0].expected_archive_path,
        "ir/hall.wav"
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.category == FindingCategory::ExternalUnbundledSample)
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.category == FindingCategory::ExternalUnbundledImpulseResponse)
    );
    Ok(())
}

#[test]
fn verify_archive_manifest_detects_checksum_size_and_symlink_issues() -> Result<(), String> {
    let (mut manifest, mut payloads) = build_sample_fixture()?;
    payloads.insert("samples/kick.wav".to_string(), b"CORRUPTED".to_vec());
    manifest.entries.insert(
        "links/evil.wav".to_string(),
        ArchiveEntry {
            archive_path: "links/evil.wav".to_string(),
            kind: AssetKind::Other,
            byte_size: 4,
            content_fnv1a64: fnv1a_64_bytes(b"1234"),
            is_symlink: true,
        },
    );
    payloads.insert("links/evil.wav".to_string(), b"1234".to_vec());
    sign_manifest(&mut manifest);

    let report = verify_archive_manifest(&manifest, &payloads, &ArchiveVerifierPolicy::default());
    assert!(!report.is_passed());
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.category == FindingCategory::ChecksumMismatch)
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.category == FindingCategory::SizeMismatch)
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.category == FindingCategory::SymlinkDisallowed
                && f.severity == FindingSeverity::Critical)
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.category == FindingCategory::OrphanEntry)
    );
    Ok(())
}
