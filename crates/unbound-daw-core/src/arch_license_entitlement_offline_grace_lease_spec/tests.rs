use super::*;

fn sample_envelope(
    edition: LicenseEdition,
    issued: u64,
    expires: u64,
    seq: u64,
) -> OfflineLeaseEnvelope {
    let mut env = OfflineLeaseEnvelope {
        lease_id: "LEASE-2027-0167".to_string(),
        account_id: "ACCT-STUDIO-01".to_string(),
        edition,
        issued_at_unix_sec: issued,
        expires_at_unix_sec: expires,
        soft_grace_secs: 7 * SECONDS_PER_DAY,
        hard_grace_secs: 14 * SECONDS_PER_DAY,
        max_clock_skew_secs: 600,
        max_offline_restarts: 5,
        sequence_no: seq,
        device_binding: DeviceBinding {
            device_id: "DEV-WORKSTATION-A".to_string(),
            hardware_fingerprint_hash: 0x1a2b_3c4d_5e6f_7788,
            platform_tag: "windows-x86_64".to_string(),
            seat_index: 0,
            max_seats: 3,
        },
        entitled_features: FeatureKey::default_entitlements(edition),
        signature_hash: 0,
    };
    env.sign();
    env
}

fn ok_or_err_msg<T, E: fmt::Display>(res: Result<T, E>) -> Result<T, String> {
    res.map_err(|e| e.to_string())
}

#[test]
fn test_active_expiring_soft_hard_and_exhausted_transitions() -> Result<(), String> {
    let issued = 1_700_000_000;
    let expires = issued + 30 * SECONDS_PER_DAY;
    let env = sample_envelope(LicenseEdition::Studio, issued, expires, 1);
    let policy = GracePolicy::studio_default();
    let mut ctrl = ok_or_err_msg(OfflineLeaseController::new(env, policy, issued))?;

    assert_eq!(ctrl.current_decision().state, LeaseState::Active);
    assert_eq!(
        ctrl.current_decision().degrade_mode,
        DegradeMode::FullActive
    );
    assert!(!ctrl.current_decision().should_prompt_online_refresh);

    let expiring =
        ok_or_err_msg(ctrl.tick_offline(expires - 3 * SECONDS_PER_DAY, 0, false, false))?;
    assert_eq!(expiring.state, LeaseState::ExpiringSoon);
    assert_eq!(expiring.degrade_mode, DegradeMode::FullActive);
    assert!(expiring.should_prompt_online_refresh);

    let soft = ok_or_err_msg(ctrl.tick_offline(expires + SECONDS_PER_DAY, 0, false, false))?;
    assert_eq!(soft.state, LeaseState::InSoftGrace);
    assert_eq!(soft.degrade_mode, DegradeMode::SoftGrace);
    assert_eq!(
        soft.effective_gates.get(&FeatureKey::HighResExport),
        Some(&FeatureGateLevel::Allowed)
    );

    let hard = ok_or_err_msg(ctrl.tick_offline(expires + 8 * SECONDS_PER_DAY, 0, false, false))?;
    assert_eq!(hard.state, LeaseState::InHardGrace);
    assert_eq!(hard.degrade_mode, DegradeMode::HardGrace);
    assert_eq!(
        hard.effective_gates.get(&FeatureKey::HighResExport),
        Some(&FeatureGateLevel::Watermarked)
    );
    assert_eq!(
        hard.effective_gates.get(&FeatureKey::UnlimitedTracks),
        Some(&FeatureGateLevel::QuantityCapped(64))
    );
    assert_eq!(
        hard.effective_gates.get(&FeatureKey::CloudProjectSync),
        Some(&FeatureGateLevel::ReadOnly)
    );

    let exhausted =
        ok_or_err_msg(ctrl.tick_offline(expires + 25 * SECONDS_PER_DAY, 0, false, false))?;
    assert_eq!(exhausted.state, LeaseState::GraceExhausted);
    assert_eq!(exhausted.degrade_mode, DegradeMode::OfflineReadOnly);
    assert_eq!(
        exhausted
            .effective_gates
            .get(&FeatureKey::ProjectOpenReadOnly),
        Some(&FeatureGateLevel::Allowed)
    );
    assert_eq!(
        exhausted.effective_gates.get(&FeatureKey::ProjectSaveSafe),
        Some(&FeatureGateLevel::Allowed)
    );
    assert_eq!(
        exhausted
            .effective_gates
            .get(&FeatureKey::MacroScriptEngine),
        Some(&FeatureGateLevel::Blocked)
    );
    Ok(())
}

#[test]
fn test_clock_rollback_tolerance_and_tamper_lock() -> Result<(), String> {
    let issued = 1_700_000_000;
    let expires = issued + 30 * SECONDS_PER_DAY;
    let env = sample_envelope(LicenseEdition::Pro, issued, expires, 1);
    let policy = GracePolicy::studio_default();
    let mut ctrl = ok_or_err_msg(OfflineLeaseController::new(env, policy, issued + 10_000))?;

    let minor = ok_or_err_msg(ctrl.tick_offline(issued + 9_900, 0, false, false))?;
    assert_eq!(minor.state, LeaseState::Active);
    assert_eq!(minor.effective_now_sec, issued + 10_000);

    let tampered = ok_or_err_msg(ctrl.tick_offline(issued + 1_000, 0, false, false))?;
    assert_eq!(tampered.state, LeaseState::ClockRollbackSuspended);
    assert_eq!(tampered.degrade_mode, DegradeMode::ClockTampered);
    assert!(tampered.should_prompt_online_refresh);
    assert_eq!(ctrl.watermark().rollback_events, 1);
    assert_eq!(
        tampered.effective_gates.get(&FeatureKey::ProjectSaveSafe),
        Some(&FeatureGateLevel::Allowed)
    );
    assert_eq!(
        tampered.effective_gates.get(&FeatureKey::MultiTrackRecord),
        Some(&FeatureGateLevel::Blocked)
    );
    Ok(())
}

#[test]
fn test_offline_restart_budget_exhaustion() -> Result<(), String> {
    let issued = 1_700_000_000;
    let expires = issued + 30 * SECONDS_PER_DAY;
    let env = sample_envelope(LicenseEdition::Studio, issued, expires, 1);
    let policy = GracePolicy::studio_default();
    let mut ctrl = ok_or_err_msg(OfflineLeaseController::new(env, policy, issued))?;

    for step in 1..=5 {
        let d = ok_or_err_msg(ctrl.tick_offline(issued + step * 60, 60, true, false))?;
        assert_eq!(d.state, LeaseState::Active);
    }
    let d6 = ok_or_err_msg(ctrl.tick_offline(issued + 6 * 60, 60, true, false))?;
    assert_eq!(d6.state, LeaseState::GraceExhausted);
    assert_eq!(d6.degrade_mode, DegradeMode::OfflineReadOnly);
    assert_eq!(d6.remaining_restarts, 0);
    Ok(())
}

#[test]
fn test_feature_access_quantity_cap_and_recovery_override() -> Result<(), String> {
    let issued = 1_700_000_000;
    let expires = issued + 10 * SECONDS_PER_DAY;
    let env = sample_envelope(LicenseEdition::Studio, issued, expires, 1);
    let policy = GracePolicy::studio_default();
    let mut ctrl = ok_or_err_msg(OfflineLeaseController::new(env, policy, issued))?;

    let _ = ok_or_err_msg(ctrl.tick_offline(expires + 8 * SECONDS_PER_DAY, 0, false, false))?;
    let ok_tracks = ctrl.query_feature(&FeatureAccessRequest {
        feature: FeatureKey::UnlimitedTracks,
        requested_count: Some(32),
        is_existing_project_recovery: false,
    });
    assert!(ok_tracks.allowed);
    assert_eq!(ok_tracks.effective_limit, Some(64));

    let too_many = ctrl.query_feature(&FeatureAccessRequest {
        feature: FeatureKey::UnlimitedTracks,
        requested_count: Some(96),
        is_existing_project_recovery: false,
    });
    assert!(!too_many.allowed);
    assert!(too_many.user_message_zh.contains("96"));

    let _ = ok_or_err_msg(ctrl.revoke(expires + 9 * SECONDS_PER_DAY, "管理员撤销"))?;
    let recovery = ctrl.query_feature(&FeatureAccessRequest {
        feature: FeatureKey::ProjectOpenReadOnly,
        requested_count: None,
        is_existing_project_recovery: true,
    });
    assert!(recovery.allowed);
    let emergency = ctrl.query_feature(&FeatureAccessRequest {
        feature: FeatureKey::StemEmergencyExport,
        requested_count: None,
        is_existing_project_recovery: false,
    });
    assert!(emergency.allowed);
    assert_eq!(emergency.gate_level, FeatureGateLevel::Watermarked);
    Ok(())
}

#[test]
fn test_online_renewal_and_sequence_replay_rejection() -> Result<(), String> {
    let issued = 1_700_000_000;
    let expires = issued + 10 * SECONDS_PER_DAY;
    let env_v1 = sample_envelope(LicenseEdition::Studio, issued, expires, 2);
    let policy = GracePolicy::studio_default();
    let mut ctrl = ok_or_err_msg(OfflineLeaseController::new(env_v1, policy, issued))?;

    let _ = ok_or_err_msg(ctrl.tick_offline(issued + 100, 0, false, false))?;
    let _ = ok_or_err_msg(ctrl.tick_offline(issued, 0, false, false))?;

    let replay = sample_envelope(
        LicenseEdition::Studio,
        issued,
        expires + 30 * SECONDS_PER_DAY,
        2,
    );
    let err = ctrl.renew_from_online(replay, issued + 200);
    assert!(matches!(
        err,
        Err(GraceLeaseError::SequenceRegression { .. })
    ));

    let renewed_env = sample_envelope(
        LicenseEdition::Studio,
        issued + 200,
        expires + 60 * SECONDS_PER_DAY,
        3,
    );
    let renewed = ok_or_err_msg(ctrl.renew_from_online(renewed_env, issued + 200))?;
    assert_eq!(renewed.state, LeaseState::Active);
    assert_eq!(renewed.degrade_mode, DegradeMode::FullActive);
    assert_eq!(ctrl.watermark().offline_restart_count, 0);
    Ok(())
}

#[test]
fn test_codec_roundtrip_and_tamper_detection() -> Result<(), String> {
    let issued = 1_700_000_000;
    let expires = issued + 45 * SECONDS_PER_DAY;
    let env = sample_envelope(LicenseEdition::Enterprise, issued, expires, 7);
    let encoded = ok_or_err_msg(encode_lease_text(&env))?;
    let decoded = ok_or_err_msg(decode_lease_text(&encoded))?;
    assert_eq!(decoded, env);

    let tampered = encoded.replace("edition=enterprise", "edition=free");
    let err = decode_lease_text(&tampered);
    assert!(matches!(err, Err(GraceLeaseError::ChecksumMismatch { .. })));
    Ok(())
}

#[test]
fn test_gate_diff_fleet_summary_and_reports() -> Result<(), String> {
    let issued = 1_700_000_000;
    let expires = issued + 20 * SECONDS_PER_DAY;
    let env = sample_envelope(LicenseEdition::Studio, issued, expires, 1);
    let policy = GracePolicy::studio_default();
    let mut ctrl = ok_or_err_msg(OfflineLeaseController::new(env, policy, issued))?;

    let active = ctrl.current_decision().clone();
    let hard = ok_or_err_msg(ctrl.tick_offline(expires + 8 * SECONDS_PER_DAY, 0, false, false))?;
    let diffs = compute_gate_diff(&active, &hard);
    assert!(!diffs.is_empty());
    assert!(
        diffs
            .iter()
            .any(|d| d.feature == FeatureKey::HighResExport && d.is_tightened)
    );

    let fleet = evaluate_fleet_leases(&[active, hard]);
    assert_eq!(fleet.total_seats, 2);
    assert_eq!(fleet.active_count, 1);
    assert_eq!(fleet.grace_count, 1);
    assert_eq!(
        fleet.max_urgency_level,
        LeaseState::InHardGrace.urgency_level()
    );

    let status_report = ctrl.render_status_report_zh();
    assert!(status_report.contains("LEASE-2027-0167"));
    assert!(status_report.contains("硬宽限降级"));
    let audit_report = render_audit_report_zh(ctrl.audit_log());
    assert!(audit_report.contains("初始化控制器"));
    Ok(())
}

#[test]
fn test_validation_errors_are_simplified_chinese() -> Result<(), String> {
    let mut bad = sample_envelope(LicenseEdition::Pro, 1_700_000_000, 1_700_100_000, 1);
    bad.entitled_features.remove(&FeatureKey::ProjectSaveSafe);
    bad.sign();
    match bad.validate() {
        Err(err) => {
            let msg = err.to_string();
            assert!(msg.contains("工程非破坏安全不变量被违反"));
        }
        Ok(()) => return Err("预期缺少安全保底功能时应返回错误".to_string()),
    }

    let mut bad_policy = GracePolicy::studio_default();
    bad_policy
        .hard_grace_caps
        .insert(FeatureKey::ProjectOpenReadOnly, 1);
    match bad_policy.validate() {
        Err(err) => assert!(err.to_string().contains("不能对安全保底功能")),
        Ok(()) => return Err("预期禁止对安全保底功能设置上限".to_string()),
    }

    let unknown = LicenseEdition::from_code("platinum");
    match unknown {
        Err(err) => assert!(err.to_string().contains("未知授权版本代码")),
        Ok(_) => return Err("预期未知版本代码应返回错误".to_string()),
    }
    Ok(())
}
