use std::collections::{BTreeMap, BTreeSet};

use super::{
    ClockAnchor, GraceAuditSummary, LicenseTier, OfflineGraceError, OfflineGracePolicy,
    OfflineGraceState, OfflineLeaseToken, RevocationEntry, RevocationReason, TokenRevocationList,
    TrustedKeyEntry, TrustedKeyStore, evaluate_offline_lease, sha256,
};

const TEST_KEY_ID: &str = "key-studio-2026-01";
const TEST_SECRET_HEX: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const TEST_ALT_SECRET_HEX: &str =
    "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";
const TEST_LICENSEE_HEX: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const TEST_DIGEST_HEX: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn sample_key_store() -> TrustedKeyStore {
    let mut store = TrustedKeyStore::new();
    let res = store.insert(TrustedKeyEntry {
        key_id: TEST_KEY_ID.to_string(),
        shared_secret_hex: TEST_SECRET_HEX.to_string(),
        not_before_unix_s: 1_000,
        not_after_unix_s: 20_000_000,
        revoked: false,
    });
    assert!(res.is_ok());
    store
}

fn sample_token(issued: u64, expires: u64, seq: u64) -> OfflineLeaseToken {
    let mut token = OfflineLeaseToken {
        token_id: "tok-0001".to_string(),
        plugin_id: "com.unbound.eq_pro".to_string(),
        licensee_fingerprint_hex: TEST_LICENSEE_HEX.to_string(),
        key_id: TEST_KEY_ID.to_string(),
        tier: LicenseTier::Studio,
        issued_at_unix_s: issued,
        expires_at_unix_s: expires,
        lease_seq: seq,
        max_offline_grace_s: 5 * 86_400,
        feature_bits: 0x0f,
        plugin_digest_hex: TEST_DIGEST_HEX.to_string(),
        signature_hex: "0".repeat(64),
    };
    let res = token.sign_with_key_hex(TEST_SECRET_HEX);
    assert!(res.is_ok());
    token
}

fn sample_crl(seq: u64, issued: u64, expires: u64) -> TokenRevocationList {
    let mut crl = TokenRevocationList {
        crl_seq: seq,
        issued_at_unix_s: issued,
        expires_at_unix_s: expires,
        signer_key_id: TEST_KEY_ID.to_string(),
        revoked_keys: BTreeSet::new(),
        revoked_tokens: BTreeMap::new(),
        revoked_plugin_digests: BTreeSet::new(),
        signature_hex: "0".repeat(64),
    };
    let res = crl.sign_with_key_hex(TEST_SECRET_HEX);
    assert!(res.is_ok());
    crl
}

#[test]
fn sha256_matches_standard_vector() {
    let digest = sha256(b"abc");
    let expected = [
        0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae, 0x22,
        0x23, 0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61, 0xf2, 0x00,
        0x15, 0xad,
    ];
    assert_eq!(digest, expected);
}

#[test]
fn active_lease_passes_and_advances_anchor() {
    let keys = sample_key_store();
    let policy = OfflineGracePolicy::default();
    let token = sample_token(10_000, 100_000, 4);
    let crl = sample_crl(2, 10_000, 500_000);
    let anchor = ClockAnchor::initial(15_000);

    let report = evaluate_offline_lease(&token, &crl, &keys, &policy, &anchor, 50_000);
    assert!(report.is_ok());
    let report = report.unwrap_or_else(|_| unreachable!());
    assert_eq!(report.state, OfflineGraceState::Active);
    assert_eq!(report.remaining_lease_s, 50_000);
    assert_eq!(report.effective_grace_window_s, 5 * 86_400);
    assert_eq!(report.next_anchor.last_observed_unix_s, 50_000);
    assert_eq!(report.next_anchor.last_lease_seq, 4);
    assert_eq!(report.next_anchor.last_crl_seq, 2);

    let json = report.to_canonical_json();
    assert!(json.contains("\"state\":\"active\""));
    assert!(json.contains("\"tier\":\"studio\""));
}

#[test]
fn grace_period_and_warning_states_work() {
    let keys = sample_key_store();
    let policy = OfflineGracePolicy::default();
    let token = sample_token(10_000, 100_000, 1);
    let crl = sample_crl(1, 10_000, 1_000_000);
    let anchor = ClockAnchor::initial(10_000);

    let period_now = 100_000 + 86_400;
    let rep_period = evaluate_offline_lease(&token, &crl, &keys, &policy, &anchor, period_now);
    assert!(matches!(
        rep_period,
        Ok(ref r) if matches!(r.state, OfflineGraceState::GracePeriod { remaining_grace_s } if remaining_grace_s == 4 * 86_400)
    ));

    let warn_now = 100_000 + 4 * 86_400 + 3_600;
    let rep_warn = evaluate_offline_lease(&token, &crl, &keys, &policy, &anchor, warn_now);
    assert!(matches!(
        rep_warn,
        Ok(ref r) if matches!(r.state, OfflineGraceState::GraceWarning { remaining_grace_s } if remaining_grace_s == 82_800)
    ));
}

#[test]
fn grace_exhausted_is_rejected() {
    let keys = sample_key_store();
    let policy = OfflineGracePolicy::default();
    let token = sample_token(10_000, 100_000, 1);
    let crl = sample_crl(1, 10_000, 1_000_000);
    let anchor = ClockAnchor::initial(10_000);

    let now = 100_000 + 5 * 86_400 + 1;
    let err = evaluate_offline_lease(&token, &crl, &keys, &policy, &anchor, now);
    assert_eq!(err, Err(OfflineGraceError::OfflineGraceExhausted));
}

#[test]
fn tampered_token_signature_is_rejected() {
    let keys = sample_key_store();
    let policy = OfflineGracePolicy::default();
    let mut token = sample_token(10_000, 100_000, 1);
    token.feature_bits = 0x1f;
    let crl = sample_crl(1, 10_000, 500_000);
    let anchor = ClockAnchor::initial(10_000);

    let err = evaluate_offline_lease(&token, &crl, &keys, &policy, &anchor, 20_000);
    assert_eq!(err, Err(OfflineGraceError::InvalidTokenSignature));
}

#[test]
fn wrong_key_crl_signature_is_rejected() {
    let keys = sample_key_store();
    let policy = OfflineGracePolicy::default();
    let token = sample_token(10_000, 100_000, 1);
    let mut crl = sample_crl(1, 10_000, 500_000);
    let _ = crl.sign_with_key_hex(TEST_ALT_SECRET_HEX);
    let anchor = ClockAnchor::initial(10_000);

    let err = evaluate_offline_lease(&token, &crl, &keys, &policy, &anchor, 20_000);
    assert_eq!(err, Err(OfflineGraceError::InvalidRevocationSignature));
}

#[test]
fn revoked_token_and_plugin_digest_are_rejected() {
    let keys = sample_key_store();
    let policy = OfflineGracePolicy::default();
    let token = sample_token(10_000, 100_000, 1);
    let anchor = ClockAnchor::initial(10_000);

    let mut crl_tok = sample_crl(3, 10_000, 500_000);
    crl_tok.revoked_tokens.insert(
        token.token_id.clone(),
        RevocationEntry {
            token_id: token.token_id.clone(),
            plugin_id: token.plugin_id.clone(),
            revoked_at_unix_s: 15_000,
            reason: RevocationReason::LicenseRefunded,
        },
    );
    let _ = crl_tok.sign_with_key_hex(TEST_SECRET_HEX);
    let err = evaluate_offline_lease(&token, &crl_tok, &keys, &policy, &anchor, 20_000);
    assert_eq!(
        err,
        Err(OfflineGraceError::TokenRevoked {
            reason: RevocationReason::LicenseRefunded,
        })
    );

    let mut crl_dig = sample_crl(4, 10_000, 500_000);
    crl_dig
        .revoked_plugin_digests
        .insert(TEST_DIGEST_HEX.to_string());
    let _ = crl_dig.sign_with_key_hex(TEST_SECRET_HEX);
    let err2 = evaluate_offline_lease(&token, &crl_dig, &keys, &policy, &anchor, 20_000);
    assert_eq!(err2, Err(OfflineGraceError::PluginDigestRevoked));
}

#[test]
fn rollback_and_stale_crl_guards_reject() {
    let keys = sample_key_store();
    let policy = OfflineGracePolicy::default();
    let token = sample_token(10_000, 100_000, 2);
    let crl = sample_crl(5, 10_000, 500_000);

    let anchor_clock = ClockAnchor {
        last_observed_unix_s: 50_000,
        last_lease_seq: 1,
        last_crl_seq: 1,
    };
    assert_eq!(
        evaluate_offline_lease(&token, &crl, &keys, &policy, &anchor_clock, 40_000),
        Err(OfflineGraceError::ClockRollbackDetected)
    );

    let anchor_crl = ClockAnchor {
        last_observed_unix_s: 20_000,
        last_lease_seq: 1,
        last_crl_seq: 6,
    };
    assert_eq!(
        evaluate_offline_lease(&token, &crl, &keys, &policy, &anchor_crl, 20_000),
        Err(OfflineGraceError::RevocationListRollback)
    );

    let anchor_seq = ClockAnchor {
        last_observed_unix_s: 20_000,
        last_lease_seq: 3,
        last_crl_seq: 1,
    };
    assert_eq!(
        evaluate_offline_lease(&token, &crl, &keys, &policy, &anchor_seq, 20_000),
        Err(OfflineGraceError::LeaseSequenceRollback)
    );

    let old_crl = sample_crl(5, 10_000, 5_000_000);
    let anchor_fresh = ClockAnchor::initial(10_000);
    assert_eq!(
        evaluate_offline_lease(&token, &old_crl, &keys, &policy, &anchor_fresh, 4_000_000),
        Err(OfflineGraceError::RevocationListStale)
    );
}

#[test]
fn revoked_key_and_audit_summary_work() {
    let mut keys = sample_key_store();
    let policy = OfflineGracePolicy::default();
    let token = sample_token(10_000, 100_000, 1);
    let crl = sample_crl(1, 10_000, 500_000);
    let anchor = ClockAnchor::initial(10_000);

    let mut summary = GraceAuditSummary::default();
    if let Ok(rep) = evaluate_offline_lease(&token, &crl, &keys, &policy, &anchor, 20_000) {
        summary.record_ok(&rep);
    }

    assert!(keys.revoke_key(TEST_KEY_ID));
    let err = evaluate_offline_lease(&token, &crl, &keys, &policy, &anchor, 20_000);
    assert_eq!(err, Err(OfflineGraceError::SigningKeyRevoked));
    summary.record_rejected();

    assert_eq!(summary.total_checked, 2);
    assert_eq!(summary.active_count, 1);
    assert_eq!(summary.rejected_count, 1);
    assert_eq!(summary.counts_by_tier.get("studio"), Some(&1));
}

#[test]
fn error_messages_contain_no_ascii_letters() {
    let samples = [
        OfflineGraceError::EmptyIdentifier,
        OfflineGraceError::IdentifierTooLong,
        OfflineGraceError::InvalidIdentifierCharacter,
        OfflineGraceError::InvalidHexLength,
        OfflineGraceError::InvalidHexCharacter,
        OfflineGraceError::InvalidTimeWindow,
        OfflineGraceError::FeatureBitsOutOfRange,
        OfflineGraceError::TrustedKeyCapacityExceeded,
        OfflineGraceError::RevocationCapacityExceeded,
        OfflineGraceError::UnknownSigningKey,
        OfflineGraceError::SigningKeyRevoked,
        OfflineGraceError::SigningKeyExpired,
        OfflineGraceError::SigningKeyNotYetValid,
        OfflineGraceError::InvalidTokenSignature,
        OfflineGraceError::InvalidRevocationSignature,
        OfflineGraceError::TokenRevoked {
            reason: RevocationReason::KeyCompromised,
        },
        OfflineGraceError::PluginDigestRevoked,
        OfflineGraceError::RevocationListRollback,
        OfflineGraceError::RevocationListExpired,
        OfflineGraceError::RevocationListStale,
        OfflineGraceError::ClockRollbackDetected,
        OfflineGraceError::LeaseSequenceRollback,
        OfflineGraceError::LeaseNotYetValid,
        OfflineGraceError::OfflineGraceExhausted,
        OfflineGraceError::InvalidPolicyBounds,
    ];
    for err in &samples {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(!msg.bytes().any(|b| b.is_ascii_alphabetic()));
    }
}
