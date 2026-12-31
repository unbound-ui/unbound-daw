use super::*;

fn sample_fixture() -> Result<
    (
        BundleSignatureManifest,
        BTreeMap<String, (u64, String)>,
        RevocationList,
        VerificationPolicy,
    ),
    BundleSignatureError,
> {
    let payload_a = b"unbound-daw-dsp-plugin-binary";
    let payload_b = b"unbound-daw-preset-bank-v1";
    let hash_a = sha256_hex(payload_a);
    let hash_b = sha256_hex(payload_b);

    let files = vec![
        BundleFileEntry {
            relative_path: "bin/compressor.wasm".to_owned(),
            size_bytes: payload_a.len() as u64,
            sha256_hex: hash_a.clone(),
        },
        BundleFileEntry {
            relative_path: "presets/factory.json".to_owned(),
            size_bytes: payload_b.len() as u64,
            sha256_hex: hash_b.clone(),
        },
    ];
    let merkle_root_hex = compute_manifest_merkle_root(&files)?;

    let mut actual_files = BTreeMap::new();
    actual_files.insert(
        "bin/compressor.wasm".to_owned(),
        (payload_a.len() as u64, hash_a),
    );
    actual_files.insert(
        "presets/factory.json".to_owned(),
        (payload_b.len() as u64, hash_b),
    );

    let now = 1_767_225_600u64;
    let manifest = BundleSignatureManifest {
        schema_version: 1,
        bundle_id: "com.unbound.comp-pro".to_owned(),
        bundle_version: "1.2.0".to_owned(),
        algorithm: SignatureAlgorithm::Ed25519,
        certificate: CertificateInfo {
            cert_id: "cert-2026-001".to_owned(),
            issuer_id: "unbound-root-ca".to_owned(),
            not_before_unix_s: now.saturating_sub(3_600),
            not_after_unix_s: now.saturating_add(86_400 * 30),
            public_key_hex: "a".repeat(64),
        },
        signed_at_unix_s: now.saturating_sub(60),
        nonce_hex: "0123456789abcdef01234567".to_owned(),
        files,
        merkle_root_hex,
        signature_hex: "b".repeat(128),
    };

    let crl = RevocationList {
        sequence: 5,
        issued_at_unix_s: now.saturating_sub(600),
        next_update_unix_s: now.saturating_add(3_600),
        revoked_cert_ids: BTreeSet::new(),
        revoked_bundle_digests: BTreeSet::new(),
    };

    let mut policy = default_policy(now);
    policy.min_crl_sequence = 5;

    Ok((manifest, actual_files, crl, policy))
}

#[test]
fn valid_bundle_passes_verification() -> Result<(), BundleSignatureError> {
    let (manifest, actual, crl, policy) = sample_fixture()?;
    let report = verify_bundle_manifest(&manifest, &actual, &crl, &policy)?;
    assert_eq!(report.bundle_id, "com.unbound.comp-pro");
    assert_eq!(report.cert_id, "cert-2026-001");
    assert_eq!(report.file_count, 2);
    assert_eq!(report.revocation_status, RevocationStatus::Active);
    assert_eq!(report.crl_sequence, 5);
    assert!(report.remaining_validity_s > 0);
    Ok(())
}

#[test]
fn sha256_matches_standard_vector() {
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn path_traversal_and_reserved_names_are_rejected() {
    let double_slash = format!("a{}{}b.bin", '/', '/');
    let bad_paths = [
        "",
        "/etc/passwd",
        "presets/",
        "../secret.bin",
        "a/../b.bin",
        "a/./b.bin",
        double_slash.as_str(),
        "a\\b.bin",
        "C:file.bin",
        "dir/CON.json",
        "dir/nul",
        "dir/LPT1.bin",
        "dir/file.",
        "dir/file ",
        "bad\0name.bin",
    ];
    for path in bad_paths {
        assert!(
            validate_relative_path(path).is_err(),
            "应当拒绝非法路径: {path}"
        );
    }
}

#[test]
fn digest_mismatch_and_extra_file_are_rejected() -> Result<(), BundleSignatureError> {
    let (manifest, mut actual, crl, policy) = sample_fixture()?;
    if let Some((_, digest)) = actual.get_mut("bin/compressor.wasm") {
        *digest = "f".repeat(64);
    }
    let err = verify_bundle_manifest(&manifest, &actual, &crl, &policy);
    assert!(matches!(
        err,
        Err(BundleSignatureError::DigestMismatch { .. })
    ));

    let (manifest2, mut actual2, crl2, policy2) = sample_fixture()?;
    actual2.insert("extra/inject.bin".to_owned(), (4, "c".repeat(64)));
    let err2 = verify_bundle_manifest(&manifest2, &actual2, &crl2, &policy2);
    assert!(matches!(
        err2,
        Err(BundleSignatureError::UnlistedExtraFile { .. })
    ));
    Ok(())
}

#[test]
fn missing_file_and_merkle_tamper_are_rejected() -> Result<(), BundleSignatureError> {
    let (manifest, mut actual, crl, policy) = sample_fixture()?;
    actual.remove("presets/factory.json");
    let err = verify_bundle_manifest(&manifest, &actual, &crl, &policy);
    assert!(matches!(
        err,
        Err(BundleSignatureError::MissingActualFile { .. })
    ));

    let (mut manifest2, actual2, crl2, policy2) = sample_fixture()?;
    manifest2.merkle_root_hex = "0".repeat(64);
    let err2 = verify_bundle_manifest(&manifest2, &actual2, &crl2, &policy2);
    assert!(matches!(
        err2,
        Err(BundleSignatureError::MerkleRootMismatch)
    ));
    Ok(())
}

#[test]
fn certificate_validity_and_revocation_are_enforced() -> Result<(), BundleSignatureError> {
    let (mut manifest, actual, crl, policy) = sample_fixture()?;
    manifest.certificate.not_after_unix_s = policy.now_unix_s.saturating_sub(1_000);
    assert!(matches!(
        verify_bundle_manifest(&manifest, &actual, &crl, &policy),
        Err(BundleSignatureError::CertificateExpired)
    ));

    let (mut manifest2, actual2, crl2, policy2) = sample_fixture()?;
    manifest2.certificate.not_before_unix_s = policy2.now_unix_s.saturating_add(1_000);
    assert!(matches!(
        verify_bundle_manifest(&manifest2, &actual2, &crl2, &policy2),
        Err(BundleSignatureError::CertificateNotYetValid)
    ));

    let (manifest3, actual3, mut crl3, policy3) = sample_fixture()?;
    crl3.revoked_cert_ids
        .insert(manifest3.certificate.cert_id.clone());
    assert!(matches!(
        verify_bundle_manifest(&manifest3, &actual3, &crl3, &policy3),
        Err(BundleSignatureError::CertificateRevoked { .. })
    ));

    let (manifest4, actual4, mut crl4, policy4) = sample_fixture()?;
    crl4.revoked_bundle_digests
        .insert(manifest4.merkle_root_hex.clone());
    assert!(matches!(
        verify_bundle_manifest(&manifest4, &actual4, &crl4, &policy4),
        Err(BundleSignatureError::BundleDigestRevoked)
    ));
    Ok(())
}

#[test]
fn crl_rollback_and_replay_window_are_enforced() -> Result<(), BundleSignatureError> {
    let (manifest, actual, mut crl, mut policy) = sample_fixture()?;
    crl.sequence = 4;
    assert!(matches!(
        verify_bundle_manifest(&manifest, &actual, &crl, &policy),
        Err(BundleSignatureError::CrlSequenceRollback {
            current: 4,
            minimum: 5
        })
    ));

    let (mut manifest2, actual2, crl2, policy2) = sample_fixture()?;
    manifest2.signed_at_unix_s = policy2
        .now_unix_s
        .saturating_sub(policy2.max_replay_window_s + 1);
    assert!(matches!(
        verify_bundle_manifest(&manifest2, &actual2, &crl2, &policy2),
        Err(BundleSignatureError::SignatureExpiredReplayWindow)
    ));

    let (mut manifest3, actual3, crl3, policy3) = sample_fixture()?;
    manifest3.signed_at_unix_s = policy3
        .now_unix_s
        .saturating_add(policy3.max_clock_skew_s + 1);
    assert!(matches!(
        verify_bundle_manifest(&manifest3, &actual3, &crl3, &policy3),
        Err(BundleSignatureError::SignatureFromFuture)
    ));

    record_verified_nonce(&mut policy, &manifest.nonce_hex)?;
    let mut fresh_crl = crl;
    fresh_crl.sequence = 5;
    assert!(matches!(
        verify_bundle_manifest(&manifest, &actual, &fresh_crl, &policy),
        Err(BundleSignatureError::ReplayNonceDetected)
    ));
    Ok(())
}

#[test]
fn error_messages_are_pure_simplified_chinese() {
    let samples = [
        BundleSignatureError::UnsupportedSchemaVersion(99),
        BundleSignatureError::InvalidBundleId,
        BundleSignatureError::EmptyFileManifest,
        BundleSignatureError::MerkleRootMismatch,
        BundleSignatureError::CertificateExpired,
        BundleSignatureError::ReplayNonceDetected,
        BundleSignatureError::CrlStale,
        BundleSignatureError::BundleDigestRevoked,
    ];
    for err in samples {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(!msg.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}
