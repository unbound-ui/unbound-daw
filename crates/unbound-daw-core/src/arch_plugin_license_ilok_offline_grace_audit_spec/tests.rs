use super::*;

fn sample_record(plugin_id: &str, backend: LicenseBackend, base_epoch_s: u64) -> LicenseRecord {
    let mut tags = BTreeSet::new();
    tags.insert("mixing".to_string());
    tags.insert("mastering".to_string());
    LicenseRecord {
        plugin_id: plugin_id.to_string(),
        vendor_id: "vendor.acme.audio".to_string(),
        seat_id: "seat-001".to_string(),
        backend,
        last_online_epoch_s: base_epoch_s,
        last_observed_epoch_s: base_epoch_s,
        emergency_extensions_used: 0,
        revoked: false,
        dongle_attached: true,
        policy: GracePolicy::default(),
        tags,
    }
}

#[test]
fn policy_validation_and_presets() {
    assert!(GracePolicy::default().validate().is_ok());
    assert!(GracePolicy::enterprise_default().validate().is_ok());
    assert!(GracePolicy::studio_airgapped().validate().is_ok());

    let zero_base = GracePolicy {
        base_grace_seconds: 0,
        ..GracePolicy::default()
    };
    assert!(matches!(
        zero_base.validate(),
        Err(PluginLicenseError::InvalidGracePolicy(_))
    ));

    let bad_lead = GracePolicy {
        base_grace_seconds: 100,
        warning_lead_seconds: 100,
        ..GracePolicy::default()
    };
    assert!(matches!(
        bad_lead.validate(),
        Err(PluginLicenseError::InvalidGracePolicy(_))
    ));

    let bad_ext = GracePolicy {
        max_emergency_extensions: 1,
        emergency_extension_seconds: 0,
        ..GracePolicy::default()
    };
    assert!(matches!(
        bad_ext.validate(),
        Err(PluginLicenseError::InvalidGracePolicy(_))
    ));
}

#[test]
fn grace_lifecycle_transitions_and_heartbeat_reset() {
    let t0 = 1_700_000_000;
    let mut auditor = OfflineGraceAuditor::new(64);
    assert!(
        auditor
            .register(sample_record("acme.eq", LicenseBackend::IlokCloud, t0), t0)
            .is_ok()
    );

    let eval_online = auditor.evaluate("acme.eq", t0);
    assert!(eval_online.is_ok());
    if let Ok(e) = eval_online {
        assert_eq!(e.state, OfflineGraceState::VerifiedOnline);
        assert!(e.can_load_plugin);
        assert!(e.state.allows_load());
        assert!(!e.requires_prompt);
    }

    let t_grace = t0 + 5 * SECONDS_PER_DAY;
    let eval_grace = auditor.evaluate_and_audit("acme.eq", t_grace);
    assert!(eval_grace.is_ok());
    if let Ok(e) = eval_grace {
        assert_eq!(e.state, OfflineGraceState::InGracePeriod);
        assert!(e.can_load_plugin);
        assert!(e.can_offline_bounce);
        assert_eq!(e.remaining_grace_seconds, 9 * SECONDS_PER_DAY);
    }

    let t_warn = t0 + 13 * SECONDS_PER_DAY;
    let eval_warn = auditor.evaluate_and_audit("acme.eq", t_warn);
    assert!(eval_warn.is_ok());
    if let Ok(e) = eval_warn {
        assert_eq!(e.state, OfflineGraceState::GraceExpiringSoon);
        assert!(e.can_load_plugin);
        assert!(e.requires_prompt);
        assert_eq!(e.remaining_grace_seconds, SECONDS_PER_DAY);
    }

    let t_exp = t0 + 15 * SECONDS_PER_DAY;
    let eval_exp = auditor.evaluate_and_audit("acme.eq", t_exp);
    assert!(eval_exp.is_ok());
    if let Ok(e) = eval_exp {
        assert_eq!(e.state, OfflineGraceState::GraceExpired);
        assert!(!e.can_load_plugin);
        assert!(!e.state.allows_load());
        assert_eq!(e.overdue_seconds, SECONDS_PER_DAY);
    }

    let ext = auditor.grant_emergency_extension("acme.eq", t_exp, "巡演现场断网应急");
    assert!(ext.is_ok());
    if let Ok(e) = ext {
        assert_eq!(e.state, OfflineGraceState::GraceExpiringSoon);
        assert!(e.can_load_plugin);
        assert_eq!(e.remaining_grace_seconds, SECONDS_PER_DAY);
    }

    let t_online = t0 + 16 * SECONDS_PER_DAY;
    let hb = auditor.record_online_heartbeat("acme.eq", t_online);
    assert!(hb.is_ok());
    if let Ok(e) = hb {
        assert_eq!(e.state, OfflineGraceState::VerifiedOnline);
        assert_eq!(e.remaining_grace_seconds, 14 * SECONDS_PER_DAY);
    }

    assert!(auditor.verify_audit_chain().is_ok());
}

#[test]
fn clock_rollback_detection_blocks_load_and_extension() {
    let t0 = 1_700_000_000;
    let mut auditor = OfflineGraceAuditor::new(32);
    let reg = auditor.register(
        sample_record("acme.comp", LicenseBackend::IlokMachine, t0),
        t0,
    );
    assert!(reg.is_ok());

    let t_forward = t0 + 3 * SECONDS_PER_DAY;
    assert!(auditor.evaluate_and_audit("acme.comp", t_forward).is_ok());

    let t_back = t_forward - 1_000;
    let eval_rb = auditor.evaluate_and_audit("acme.comp", t_back);
    assert!(eval_rb.is_ok());
    if let Ok(e) = eval_rb {
        assert_eq!(e.state, OfflineGraceState::ClockRollbackSuspected);
        assert!(!e.can_load_plugin);
        assert!(!e.can_offline_bounce);
    }

    let ext_err = auditor.grant_emergency_extension("acme.comp", t_back, "尝试绕过");
    assert!(matches!(
        ext_err,
        Err(PluginLicenseError::EmergencyExtensionDenied(_))
    ));

    let hb_err = auditor.record_online_heartbeat("acme.comp", t_back);
    assert!(matches!(
        hb_err,
        Err(PluginLicenseError::ClockRollback { .. })
    ));
}

#[test]
fn dongle_presence_and_offline_bounce_and_revocation() {
    let t0 = 1_700_000_000;
    let mut auditor = OfflineGraceAuditor::new(64);
    let reg = auditor.register(
        sample_record("acme.reverb", LicenseBackend::IlokUsbDongle, t0),
        t0,
    );
    assert!(reg.is_ok());
    assert!(LicenseBackend::IlokUsbDongle.requires_dongle());
    assert!(!LicenseBackend::VendorKeyfile.requires_dongle());
    assert!(!LicenseBackend::OfflineChallengeResponse.requires_dongle());

    assert_eq!(
        auditor.record_offline_bounce("acme.reverb", t0 + 60),
        Ok(true)
    );

    let detached = auditor.set_dongle_attached("acme.reverb", false, t0 + 120);
    assert!(detached.is_ok());
    if let Ok(e) = detached {
        assert_eq!(e.state, OfflineGraceState::GraceExpired);
        assert!(!e.can_load_plugin);
    }
    assert!(matches!(
        auditor.record_offline_bounce("acme.reverb", t0 + 120),
        Err(PluginLicenseError::GraceExpired { .. })
    ));

    let reattached = auditor.set_dongle_attached("acme.reverb", true, t0 + 180);
    assert!(reattached.is_ok());
    if let Ok(e) = reattached {
        assert_eq!(e.state, OfflineGraceState::InGracePeriod);
        assert!(e.can_load_plugin);
    }

    assert!(
        auditor
            .revoke("acme.reverb", t0 + 240, "席位迁移收回")
            .is_ok()
    );
    assert!(matches!(
        auditor.record_online_heartbeat("acme.reverb", t0 + 300),
        Err(PluginLicenseError::LicenseRevoked(_))
    ));
    assert!(matches!(
        auditor.grant_emergency_extension("acme.reverb", t0 + 300, "申请恢复"),
        Err(PluginLicenseError::LicenseRevoked(_))
    ));
    assert!(matches!(
        auditor.record_offline_bounce("acme.reverb", t0 + 300),
        Err(PluginLicenseError::LicenseRevoked(_))
    ));
}

#[test]
fn audit_chain_tamper_tsv_summary_and_chinese_errors() {
    let t0 = 1_700_000_000;
    let mut auditor = OfflineGraceAuditor::new(16);
    assert!(
        auditor
            .register(sample_record("p1", LicenseBackend::IlokCloud, t0), t0)
            .is_ok()
    );
    assert!(
        auditor
            .register(sample_record("p2", LicenseBackend::VendorKeyfile, t0), t0)
            .is_ok()
    );
    assert_eq!(
        auditor.plugin_ids(),
        vec!["p1".to_string(), "p2".to_string()]
    );

    let dup_err = auditor.register(sample_record("p1", LicenseBackend::IlokCloud, t0), t0);
    assert!(matches!(
        dup_err,
        Err(PluginLicenseError::DuplicatePlugin(_))
    ));

    let summary = auditor.summary(t0);
    assert_eq!(summary.total_plugins, 2);
    assert_eq!(summary.verified_online, 2);
    assert_eq!(summary.in_grace, 0);
    assert_eq!(summary.revoked, 0);
    assert_eq!(summary.total_audit_entries, 2);
    assert!(summary.audit_chain_valid);

    let tsv = auditor.export_audit_tsv();
    assert!(tsv.starts_with("sequence\tepoch_s\tplugin_id\tkind\tseverity\tdigest\tdetail\n"));
    assert!(tsv.contains("plugin_registered"));
    assert_eq!(auditor.audit_entries().len(), 2);

    assert!(
        PluginLicenseError::EmptyPluginId
            .to_string()
            .contains("插件标识")
    );
    assert!(
        PluginLicenseError::EmptyVendorId
            .to_string()
            .contains("厂商标识")
    );
    assert!(
        PluginLicenseError::EmptySeatId
            .to_string()
            .contains("授权席位")
    );
    assert!(
        PluginLicenseError::AuditLimitReached(16)
            .to_string()
            .contains("16")
    );
    assert!(
        PluginLicenseError::AuditIntegrityMismatch { sequence: 1 }
            .to_string()
            .contains("哈希链")
    );

    assert!(auditor.tamper_audit_detail_for_test(0, "被篡改的审计记录"));
    assert!(matches!(
        auditor.verify_audit_chain(),
        Err(PluginLicenseError::AuditIntegrityMismatch { sequence: 1 })
    ));
}

#[test]
fn emergency_extension_limit_and_audit_capacity() {
    let t0 = 1_700_000_000;
    let mut auditor = OfflineGraceAuditor::new(4);
    let mut rec = sample_record("acme.limit", LicenseBackend::OfflineChallengeResponse, t0);
    rec.policy.max_emergency_extensions = 1;
    assert!(auditor.register(rec, t0).is_ok());

    let empty_reason = auditor.grant_emergency_extension("acme.limit", t0 + 10, "   ");
    assert!(matches!(
        empty_reason,
        Err(PluginLicenseError::EmergencyExtensionDenied(_))
    ));

    assert!(
        auditor
            .grant_emergency_extension("acme.limit", t0 + 10, "首次应急")
            .is_ok()
    );
    let second_ext = auditor.grant_emergency_extension("acme.limit", t0 + 20, "二次应急");
    assert!(matches!(
        second_ext,
        Err(PluginLicenseError::EmergencyExtensionDenied(_))
    ));

    assert!(auditor.evaluate_and_audit("acme.limit", t0 + 30).is_ok());
    assert!(auditor.evaluate_and_audit("acme.limit", t0 + 40).is_ok());
    let overflow = auditor.evaluate_and_audit("acme.limit", t0 + 50);
    assert!(matches!(
        overflow,
        Err(PluginLicenseError::AuditLimitReached(4))
    ));
}
