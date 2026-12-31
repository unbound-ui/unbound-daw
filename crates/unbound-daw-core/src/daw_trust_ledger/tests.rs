use std::collections::BTreeSet;

use super::{
    DOMAIN_ARCHIVE_V1, DOMAIN_EXTENSION_V1, DOMAIN_REVOCATION_V1, KeyTrustTier, PublicKeyEntry,
    RevocationListPayload, TrustDomain, TrustLedgerError, TrustedKeyLedger,
    compute_merkle_root_sha256, ed25519_public_key_from_seed, hex_encode, sha256_hex,
    sign_domain_envelope, sign_revocation_list, validate_fixed_hex, verify_domain_envelope,
};

fn make_ledger_with_root_and_publisher() -> (TrustedKeyLedger, [u8; 32], [u8; 32]) {
    let root_seed = [0x11_u8; 32];
    let pub_seed = [0x22_u8; 32];
    let mut ledger = TrustedKeyLedger::new();
    let root_res = ledger.register_key(PublicKeyEntry {
        key_id: "root-2027".to_string(),
        publisher_name_zh: "官方安全根中心".to_string(),
        public_key: ed25519_public_key_from_seed(&root_seed),
        tier: KeyTrustTier::OfficialRoot,
        not_before_unix_s: 1_700_000_000,
        not_after_unix_s: 1_900_000_000,
    });
    assert!(root_res.is_ok());
    let pub_res = ledger.register_key(PublicKeyEntry {
        key_id: "pub-audio-01".to_string(),
        publisher_name_zh: "星澜声学扩展工坊".to_string(),
        public_key: ed25519_public_key_from_seed(&pub_seed),
        tier: KeyTrustTier::PublisherVerified,
        not_before_unix_s: 1_700_000_000,
        not_after_unix_s: 1_850_000_000,
    });
    assert!(pub_res.is_ok());
    (ledger, root_seed, pub_seed)
}

#[test]
fn domain_constants_match_spec_and_are_distinct() {
    assert_eq!(DOMAIN_EXTENSION_V1, b"UBDAW-EXT-SIGN-V1\0");
    assert_eq!(DOMAIN_ARCHIVE_V1, b"UBDAW-ARC-SIGN-V1\0");
    assert_eq!(DOMAIN_REVOCATION_V1, b"UBDAW-CRL-SIGN-V1\0");
    assert_ne!(DOMAIN_EXTENSION_V1, DOMAIN_ARCHIVE_V1);
    assert_ne!(DOMAIN_EXTENSION_V1, DOMAIN_REVOCATION_V1);
    assert_ne!(DOMAIN_ARCHIVE_V1, DOMAIN_REVOCATION_V1);
}

#[test]
fn valid_domain_envelope_verifies_successfully() {
    let (ledger, _root_seed, pub_seed) = make_ledger_with_root_and_publisher();
    let payload = b"whitebox-eq-manifest-v1";
    let merkle = compute_merkle_root_sha256(&[
        ("dsp.json".to_string(), sha256_hex(b"dsp")),
        ("meta.json".to_string(), sha256_hex(b"meta")),
    ]);
    let envelope = match sign_domain_envelope(
        TrustDomain::ExtensionV1,
        "pub-audio-01",
        &pub_seed,
        1_750_000_000,
        payload,
        &merkle,
    ) {
        Ok(env) => env,
        Err(err) => {
            assert_eq!(err.message_zh(), "");
            return;
        }
    };
    let receipt = verify_domain_envelope(
        &ledger,
        TrustDomain::ExtensionV1,
        &envelope,
        payload,
        1_760_000_000,
    );
    assert!(receipt.is_ok());
    if let Ok(r) = receipt {
        assert_eq!(r.domain, TrustDomain::ExtensionV1);
        assert_eq!(r.key_id, "pub-audio-01");
        assert_eq!(r.tier, KeyTrustTier::PublisherVerified);
    }
}

#[test]
fn tampered_payload_and_tampered_signature_bit_are_rejected() {
    let (ledger, _root_seed, pub_seed) = make_ledger_with_root_and_publisher();
    let payload = b"original-archive-header";
    let merkle = sha256_hex(payload);
    let mut envelope = match sign_domain_envelope(
        TrustDomain::ArchiveV1,
        "pub-audio-01",
        &pub_seed,
        1_750_000_000,
        payload,
        &merkle,
    ) {
        Ok(env) => env,
        Err(err) => {
            assert_eq!(err.message_zh(), "");
            return;
        }
    };

    let tampered_payload = b"original-archive-headeR";
    let err = verify_domain_envelope(
        &ledger,
        TrustDomain::ArchiveV1,
        &envelope,
        tampered_payload,
        1_760_000_000,
    );
    assert_eq!(err, Err(TrustLedgerError::PayloadHashMismatch));

    let Ok(mut sig_bytes) = validate_fixed_hex::<64>(&envelope.signature_hex) else {
        assert!(false);
        return;
    };
    sig_bytes[0] ^= 0x01;
    envelope.signature_hex = hex_encode(&sig_bytes);
    let sig_err = verify_domain_envelope(
        &ledger,
        TrustDomain::ArchiveV1,
        &envelope,
        payload,
        1_760_000_000,
    );
    assert_eq!(sig_err, Err(TrustLedgerError::SignatureVerificationFailed));
}

#[test]
fn cross_domain_signature_reuse_is_rejected() {
    let (ledger, _root_seed, pub_seed) = make_ledger_with_root_and_publisher();
    let payload = b"shared-payload-bytes";
    let merkle = sha256_hex(payload);
    let ext_envelope = match sign_domain_envelope(
        TrustDomain::ExtensionV1,
        "pub-audio-01",
        &pub_seed,
        1_750_000_000,
        payload,
        &merkle,
    ) {
        Ok(env) => env,
        Err(err) => {
            assert_eq!(err.message_zh(), "");
            return;
        }
    };

    let err = verify_domain_envelope(
        &ledger,
        TrustDomain::ArchiveV1,
        &ext_envelope,
        payload,
        1_760_000_000,
    );
    assert_eq!(err, Err(TrustLedgerError::DomainMismatch));
}

#[test]
fn unknown_key_and_validity_window_checks() {
    let (ledger, _root_seed, pub_seed) = make_ledger_with_root_and_publisher();
    let payload = b"window-check-payload";
    let merkle = sha256_hex(payload);

    let unknown_env = match sign_domain_envelope(
        TrustDomain::ExtensionV1,
        "unknown-key-99",
        &pub_seed,
        1_750_000_000,
        payload,
        &merkle,
    ) {
        Ok(env) => env,
        Err(err) => {
            assert_eq!(err.message_zh(), "");
            return;
        }
    };
    assert_eq!(
        verify_domain_envelope(
            &ledger,
            TrustDomain::ExtensionV1,
            &unknown_env,
            payload,
            1_760_000_000,
        ),
        Err(TrustLedgerError::UnknownKeyId)
    );

    let valid_env = match sign_domain_envelope(
        TrustDomain::ExtensionV1,
        "pub-audio-01",
        &pub_seed,
        1_750_000_000,
        payload,
        &merkle,
    ) {
        Ok(env) => env,
        Err(err) => {
            assert_eq!(err.message_zh(), "");
            return;
        }
    };
    assert_eq!(
        verify_domain_envelope(
            &ledger,
            TrustDomain::ExtensionV1,
            &valid_env,
            payload,
            1_600_000_000,
        ),
        Err(TrustLedgerError::KeyNotYetValid)
    );
    assert_eq!(
        verify_domain_envelope(
            &ledger,
            TrustDomain::ExtensionV1,
            &valid_env,
            payload,
            1_860_000_000,
        ),
        Err(TrustLedgerError::KeyExpired)
    );
}

#[test]
fn crl_revocation_and_anti_rollback_enforcement() {
    let (mut ledger, root_seed, pub_seed) = make_ledger_with_root_and_publisher();
    let ext_payload = b"revoked-extension-v1";
    let ext_digest = sha256_hex(ext_payload);
    let ext_env = match sign_domain_envelope(
        TrustDomain::ExtensionV1,
        "pub-audio-01",
        &pub_seed,
        1_750_000_000,
        ext_payload,
        &ext_digest,
    ) {
        Ok(env) => env,
        Err(err) => {
            assert_eq!(err.message_zh(), "");
            return;
        }
    };

    let mut bad_crl_keys = BTreeSet::new();
    bad_crl_keys.insert("pub-audio-01".to_string());
    let non_root_crl = match sign_revocation_list(
        "pub-audio-01",
        &pub_seed,
        RevocationListPayload {
            crl_seq: 1,
            issued_at_unix_s: 1_760_000_000,
            revoked_key_ids: bad_crl_keys.clone(),
            revoked_extension_digests: BTreeSet::new(),
        },
    ) {
        Ok(c) => c,
        Err(err) => {
            assert_eq!(err.message_zh(), "");
            return;
        }
    };
    assert_eq!(
        ledger.apply_signed_crl(&non_root_crl, 1_760_000_100),
        Err(TrustLedgerError::CrlSignerNotRoot)
    );

    let mut revoked_digests = BTreeSet::new();
    revoked_digests.insert(ext_digest.clone());
    let crl_v2 = match sign_revocation_list(
        "root-2027",
        &root_seed,
        RevocationListPayload {
            crl_seq: 2,
            issued_at_unix_s: 1_760_000_000,
            revoked_key_ids: bad_crl_keys,
            revoked_extension_digests: revoked_digests,
        },
    ) {
        Ok(c) => c,
        Err(err) => {
            assert_eq!(err.message_zh(), "");
            return;
        }
    };
    assert!(ledger.apply_signed_crl(&crl_v2, 1_760_000_100).is_ok());
    assert_eq!(ledger.latest_crl_seq(), 2);
    assert!(ledger.is_key_revoked("pub-audio-01"));
    assert!(ledger.is_digest_revoked(&ext_digest));

    assert_eq!(
        verify_domain_envelope(
            &ledger,
            TrustDomain::ExtensionV1,
            &ext_env,
            ext_payload,
            1_760_000_200,
        ),
        Err(TrustLedgerError::KeyRevoked)
    );

    assert_eq!(
        ledger.apply_signed_crl(&crl_v2, 1_760_000_300),
        Err(TrustLedgerError::CrlRollbackRejected)
    );

    let crl_v1 = match sign_revocation_list(
        "root-2027",
        &root_seed,
        RevocationListPayload {
            crl_seq: 1,
            issued_at_unix_s: 1_760_000_500,
            revoked_key_ids: BTreeSet::new(),
            revoked_extension_digests: BTreeSet::new(),
        },
    ) {
        Ok(c) => c,
        Err(err) => {
            assert_eq!(err.message_zh(), "");
            return;
        }
    };
    assert_eq!(
        ledger.apply_signed_crl(&crl_v1, 1_760_000_600),
        Err(TrustLedgerError::CrlRollbackRejected)
    );
}

#[test]
fn merkle_root_is_order_independent_and_deterministic() {
    let a = vec![
        ("b.json".to_string(), sha256_hex(b"b")),
        ("a.json".to_string(), sha256_hex(b"a")),
        ("c.json".to_string(), sha256_hex(b"c")),
    ];
    let b = vec![
        ("c.json".to_string(), sha256_hex(b"c")),
        ("b.json".to_string(), sha256_hex(b"b")),
        ("a.json".to_string(), sha256_hex(b"a")),
    ];
    let root_a = compute_merkle_root_sha256(&a);
    let root_b = compute_merkle_root_sha256(&b);
    assert_eq!(root_a.len(), 64);
    assert_eq!(root_a, root_b);
}

#[test]
fn error_messages_are_pure_simplified_chinese() {
    let errors = [
        TrustLedgerError::InvalidKeyId,
        TrustLedgerError::InvalidValidityWindow,
        TrustLedgerError::KeyCapacityExceeded,
        TrustLedgerError::RevokedKeyCapacityExceeded,
        TrustLedgerError::RevokedDigestCapacityExceeded,
        TrustLedgerError::DuplicateKeyId,
        TrustLedgerError::UnknownKeyId,
        TrustLedgerError::KeyRevoked,
        TrustLedgerError::KeyNotYetValid,
        TrustLedgerError::KeyExpired,
        TrustLedgerError::DigestRevoked,
        TrustLedgerError::DomainMismatch,
        TrustLedgerError::InvalidHexFormat,
        TrustLedgerError::InvalidHexLength,
        TrustLedgerError::PayloadHashMismatch,
        TrustLedgerError::SignatureVerificationFailed,
        TrustLedgerError::CrlSignerNotRoot,
        TrustLedgerError::CrlRollbackRejected,
        TrustLedgerError::CrlTimestampRollbackRejected,
        TrustLedgerError::CrlSequenceZeroRejected,
    ];
    for err in errors {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(msg.bytes().all(|b| !b.is_ascii_alphabetic()));
    }
}
