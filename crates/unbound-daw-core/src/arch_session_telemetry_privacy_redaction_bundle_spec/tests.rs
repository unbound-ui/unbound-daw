use super::*;

#[test]
fn policy_validation_rejects_short_salt_and_bad_prefix_len() {
    let short = RedactionPolicy::strict("1234567");
    let err = TelemetryPrivacyRedactor::new(short).err();
    assert!(matches!(
        err,
        Some(RedactionError::InvalidSaltLength { actual: 7, min: 8 })
    ));

    let mut bad_prefix = RedactionPolicy::balanced("valid-salt-value-01");
    bad_prefix.hash_prefix_len = 2;
    let err2 = TelemetryPrivacyRedactor::new(bad_prefix).err();
    assert!(matches!(err2, Some(RedactionError::PolicyViolation { .. })));
}

#[test]
fn anonymizes_unix_macos_linux_and_windows_user_paths() {
    let redactor =
        TelemetryPrivacyRedactor::new(RedactionPolicy::balanced("salt-balanced-001")).ok();
    assert!(redactor.is_some());
    if let Some(r) = redactor {
        let (mac, c1, _) = r.anonymize_path("/Users/alice/Documents/session.udaw");
        assert_eq!(mac, "<USER_HOME>/Documents/session.udaw");
        assert_eq!(c1, 1);

        let (linux, c2, _) = r.anonymize_path("/home/bob/projects/mix/audio.wav");
        assert_eq!(linux, "<USER_HOME>/projects/mix/audio.wav");
        assert_eq!(c2, 1);

        let (root, c3, _) = r.anonymize_path("/root/.config/daw.toml");
        assert_eq!(root, "<ROOT_HOME>/.config/daw.toml");
        assert_eq!(c3, 1);

        let (win_bs, c4, had_win) =
            r.anonymize_path(r"C:\Users\charlie\AppData\Local\UnboundDAW\crash.log");
        assert_eq!(win_bs, r"<USER_HOME>\AppData\Local\UnboundDAW\crash.log");
        assert_eq!(c4, 1);
        assert!(had_win);

        let (win_fs, c5, had_win2) = r.anonymize_path("D:/Users/diana/Music/take1.wav");
        assert_eq!(win_fs, "<USER_HOME>/Music/take1.wav");
        assert_eq!(c5, 1);
        assert!(had_win2);
    }
}

#[test]
fn strict_mode_uses_deterministic_salted_path_aliases() {
    let r1 = TelemetryPrivacyRedactor::new(RedactionPolicy::strict("salt-alpha-1234")).ok();
    let r2 = TelemetryPrivacyRedactor::new(RedactionPolicy::strict("salt-alpha-1234")).ok();
    let r3 = TelemetryPrivacyRedactor::new(RedactionPolicy::strict("salt-bravo-9999")).ok();
    if let (Some(a), Some(b), Some(c)) = (r1, r2, r3) {
        let (p1, _, _) = a.anonymize_path("/home/alice/project.udaw");
        let (p2, _, _) = b.anonymize_path("/home/alice/project.udaw");
        let (p3, _, _) = c.anonymize_path("/home/alice/project.udaw");
        assert_eq!(p1, p2);
        assert_ne!(p1, p3);
        assert!(!p1.contains("alice"));
        assert!(p1.starts_with("<USER_HOME_"));
    } else {
        assert!(false);
    }
}

#[test]
fn respects_allowed_path_roots() {
    let mut policy = RedactionPolicy::balanced("salt-allowlist-01");
    policy
        .allowed_path_roots
        .insert(String::from("/home/ci-public/"));
    if let Ok(redactor) = TelemetryPrivacyRedactor::new(policy) {
        let (kept, count, _) = redactor.anonymize_path("/home/ci-public/fixtures/sine.wav");
        assert_eq!(kept, "/home/ci-public/fixtures/sine.wav");
        assert_eq!(count, 0);

        let (scrubbed, count2, _) = redactor.anonymize_path("/home/private-user/track.wav");
        assert_eq!(scrubbed, "<USER_HOME>/track.wav");
        assert_eq!(count2, 1);
    } else {
        assert!(false);
    }
}

#[test]
fn scrubs_bearer_jwt_api_keys_and_private_keys() {
    let redactor = TelemetryPrivacyRedactor::new(RedactionPolicy::strict("salt-cred-0001")).ok();
    if let Some(r) = redactor {
        let raw = concat!(
            "Authorization: Bearer abcDEF1234567890xyz ",
            "jwt=eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJ1c2VyMSJ9.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c ",
            "key=sk-1234567890abcdef123456 ",
            "-----BEGIN RSA PRIVATE KEY-----\nMIIEowIBAAKCAQEA\n-----END RSA PRIVATE KEY-----"
        );
        let (cleaned, findings) = r.scrub_text("debug_log", raw);
        assert!(!cleaned.contains("abcDEF1234567890xyz"));
        assert!(!cleaned.contains("eyJhbGciOiJIUzI1NiJ9"));
        assert!(!cleaned.contains("sk-1234567890abcdef123456"));
        assert!(!cleaned.contains("MIIEowIBAAKCAQEA"));
        assert!(cleaned.contains("<REDACTED_PRIVATE_KEY>"));
        assert!(cleaned.contains("<REDACTED_TOKEN>"));
        assert!(cleaned.contains("<REDACTED_JWT>"));
        assert!(cleaned.contains("<REDACTED_API_KEY>"));
        assert!(findings.len() >= 4);
    } else {
        assert!(false);
    }
}

#[test]
fn scrubs_query_secrets_and_kv_password_assignments() {
    let redactor = TelemetryPrivacyRedactor::new(RedactionPolicy::balanced("salt-query-0002")).ok();
    if let Some(r) = redactor {
        let url_sample = concat!(
            "https:",
            "/",
            "/",
            "api.example.invalid/upload?token=tok_secret_987654&mode=fast&api_key=k_12345678"
        );
        let (cleaned_url, _) = r.scrub_text("endpoint", url_sample);
        assert!(!cleaned_url.contains("tok_secret_987654"));
        assert!(!cleaned_url.contains("k_12345678"));
        assert!(cleaned_url.contains("mode=fast"));
        assert!(cleaned_url.contains("<REDACTED_SECRET>"));

        let kv_sample = "db password=\"s3cr3t!pass\" retry=3";
        let (cleaned_kv, _) = r.scrub_text("config", kv_sample);
        assert!(!cleaned_kv.contains("s3cr3t!pass"));
        assert!(cleaned_kv.contains("retry=3"));
    } else {
        assert!(false);
    }
}

#[test]
fn scrubs_emails_ips_and_mac_addresses() {
    let balanced = TelemetryPrivacyRedactor::new(RedactionPolicy::balanced("salt-pii-0003")).ok();
    let diagnostic =
        TelemetryPrivacyRedactor::new(RedactionPolicy::diagnostic("salt-pii-0003")).ok();
    if let (Some(b), Some(d)) = (balanced, diagnostic) {
        let sample = "user=alice.smith@example.org ip=192.168.12.34 mac=aa:bb:cc:dd:ee:ff";
        let (cb, _) = b.scrub_text("net", sample);
        assert!(!cb.contains("alice.smith@example.org"));
        assert!(!cb.contains("192.168.12.34"));
        assert!(!cb.contains("aa:bb:cc:dd:ee:ff"));
        assert!(cb.contains("<EMAIL>"));
        assert!(cb.contains("<IP_ADDR>"));
        assert!(cb.contains("<MAC_ADDR>"));

        let (cd, _) = d.scrub_text("net", sample);
        assert!(!cd.contains("alice.smith@example.org"));
        assert!(!cd.contains("aa:bb:cc:dd:ee:ff"));
        assert!(cd.contains("192.168.12.34"));
    } else {
        assert!(false);
    }
}

#[test]
fn scrubs_known_usernames_hostnames_and_custom_rules() {
    let mut policy = RedactionPolicy::strict("salt-custom-0004");
    policy.known_usernames.insert(String::from("PengJiaXu"));
    policy
        .known_hostnames
        .insert(String::from("WORKSTATION-09"));
    let add_res = policy.add_custom_rule(CustomRedactionRule {
        id: String::from("rule.serial"),
        pattern_literal: String::from("SN-2027-SECRET-99"),
        case_insensitive: true,
        category: SensitiveCategory::CustomRule,
        action: RedactionAction::Mask,
        replacement: String::from("<REDACTED_SERIAL>"),
    });
    assert!(add_res.is_ok());

    if let Ok(r) = TelemetryPrivacyRedactor::new(policy) {
        let raw = "owner=pengjiaxu host=workstation-09 device=sn-2027-secret-99";
        let (cleaned, findings) = r.scrub_text("meta", raw);
        assert!(!cleaned.to_ascii_lowercase().contains("pengjiaxu"));
        assert!(!cleaned.to_ascii_lowercase().contains("workstation-09"));
        assert!(!cleaned.to_ascii_lowercase().contains("sn-2027-secret-99"));
        assert!(cleaned.contains("<REDACTED_SERIAL>"));
        assert_eq!(findings.len(), 3);
    } else {
        assert!(false);
    }
}

#[test]
fn redact_bundle_drops_high_risk_keys_and_exports_manifest() {
    let redactor = TelemetryPrivacyRedactor::new(RedactionPolicy::strict("salt-bundle-0005")).ok();
    let input_res = TelemetryBundleInput::new("diag.bundle-2027.01", 2, 1_798_864_800_000);
    if let (Some(r), Ok(mut input)) = (redactor, input_res) {
        assert!(
            input
                .insert_entry(
                    "env.github_token",
                    TelemetryEntryKind::EnvVar,
                    "ghp_1234567890abcdef1234567890",
                )
                .is_ok()
        );
        assert!(
            input
                .insert_entry(
                    "session.path",
                    TelemetryEntryKind::FilePath,
                    "/Users/mixer/Studio/demo.udaw",
                )
                .is_ok()
        );
        assert!(
            input
                .insert_entry(
                    "audio.sample_rate",
                    TelemetryEntryKind::DiagnosticMeta,
                    "48000",
                )
                .is_ok()
        );
        assert!(
            input
                .insert_attachment("crash.log", "Contact dev@studio.example from 10.0.0.42",)
                .is_ok()
        );

        let bundle = r.redact_bundle(&input);
        assert!(bundle.is_ok());
        if let Ok(b) = bundle {
            assert!(!b.entries.contains_key("env.github_token"));
            assert_eq!(b.audit.dropped_entries, 1);
            assert!(b.audit.verified_clean);
            assert!(r.verify_bundle_clean(&b).is_ok());
            assert_eq!(b.bundle_digest_hex.len(), 32);

            let manifest = r.export_canonical_manifest(&b);
            assert!(manifest.contains("bundle_id=diag.bundle-2027.01"));
            assert!(manifest.contains("privacy_level=strict"));
            assert!(manifest.contains("verified_clean=true"));
            assert!(manifest.contains("dropped_entries=1"));
            assert!(!manifest.contains("ghp_1234567890abcdef1234567890"));
            assert!(!manifest.contains("dev@studio.example"));
            assert!(!manifest.contains("10.0.0.42"));
        }
    } else {
        assert!(false);
    }
}

#[test]
fn verify_bundle_clean_detects_tampered_residual_secret() {
    let redactor =
        TelemetryPrivacyRedactor::new(RedactionPolicy::balanced("salt-tamper-0006")).ok();
    let input_res = TelemetryBundleInput::new("diag-tamper-01", 1, 1000);
    if let (Some(r), Ok(mut input)) = (redactor, input_res) {
        assert!(
            input
                .insert_entry("log.main", TelemetryEntryKind::LogMessage, "ok")
                .is_ok()
        );
        if let Ok(mut bundle) = r.redact_bundle(&input) {
            assert!(r.verify_bundle_clean(&bundle).is_ok());
            if let Some(entry) = bundle.entries.get_mut("log.main") {
                entry.value = String::from("leaked sk-1234567890abcdef123456");
            }
            let err = r.verify_bundle_clean(&bundle).err();
            assert!(matches!(
                err,
                Some(RedactionError::ResidualSensitiveData { .. })
            ));
        } else {
            assert!(false);
        }
    } else {
        assert!(false);
    }
}

#[test]
fn enforces_entry_count_and_payload_limits() {
    let mut policy = RedactionPolicy::balanced("salt-limit-0007");
    policy.max_entries = 1;
    let r1 = TelemetryPrivacyRedactor::new(policy).ok();
    let input1 = TelemetryBundleInput::new("limit-test-1", 1, 10);
    if let (Some(r), Ok(mut input)) = (r1, input1) {
        assert!(
            input
                .insert_entry("a", TelemetryEntryKind::LogMessage, "1")
                .is_ok()
        );
        assert!(
            input
                .insert_entry("b", TelemetryEntryKind::LogMessage, "2")
                .is_ok()
        );
        let err = r.redact_bundle(&input).err();
        assert!(matches!(
            err,
            Some(RedactionError::EntryCountExceeded {
                actual: 2,
                limit: 1
            })
        ));
    } else {
        assert!(false);
    }

    let mut policy2 = RedactionPolicy::balanced("salt-limit-0008");
    policy2.max_payload_bytes = 5;
    let r2 = TelemetryPrivacyRedactor::new(policy2).ok();
    let input2 = TelemetryBundleInput::new("limit-test-2", 1, 10);
    if let (Some(r), Ok(mut input)) = (r2, input2) {
        assert!(
            input
                .insert_entry("key", TelemetryEntryKind::LogMessage, "123456")
                .is_ok()
        );
        let err = r.redact_bundle(&input).err();
        assert!(matches!(
            err,
            Some(RedactionError::PayloadSizeExceeded { .. })
        ));
    } else {
        assert!(false);
    }
}

#[test]
fn error_messages_are_chinese_and_bundle_id_validation_works() {
    let bad = TelemetryBundleInput::new("bad id with spaces", 1, 1);
    assert!(matches!(bad, Err(RedactionError::InvalidBundleId(_))));
    if let Err(err) = bad {
        let msg = err.to_string();
        assert!(msg.contains("无效的遥测包标识"));
    }

    let dup_res = TelemetryBundleInput::new("dup-check-01", 1, 1);
    if let Ok(mut input) = dup_res {
        assert!(
            input
                .insert_entry("same", TelemetryEntryKind::LogMessage, "v1")
                .is_ok()
        );
        let err = input.insert_entry("same", TelemetryEntryKind::LogMessage, "v2");
        assert!(matches!(err, Err(RedactionError::DuplicateEntry { .. })));
    } else {
        assert!(false);
    }
}
