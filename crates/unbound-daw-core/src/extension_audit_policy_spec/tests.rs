use super::{
    AuditAction, AuditPolicy, AuditPolicyError, AuditReport, AuditSubject, AuditTargetKind,
    CAP_AUDIO_STEREO_IN, CAP_AUDIO_STEREO_OUT, CAP_BEAT_SYNC_READ, CAP_FORBIDDEN_FILESYSTEM,
    CAP_FORBIDDEN_NETWORK, CAP_MIDI_IN, FindingCode, KeyTrustState, OfflineExpiryAction,
    POLICY_SPEC_VERSION, RiskLevel, evaluate_audit_policy,
};

fn base_trusted_subject() -> AuditSubject {
    AuditSubject {
        target_kind: AuditTargetKind::WhiteboxExtension,
        subject_id: "org.unbound.eq_pro".to_owned(),
        version: "1.2.0".to_owned(),
        declared_caps: CAP_AUDIO_STEREO_IN | CAP_AUDIO_STEREO_OUT | CAP_BEAT_SYNC_READ,
        requested_caps: CAP_AUDIO_STEREO_IN | CAP_AUDIO_STEREO_OUT,
        is_signed: true,
        key_id: "key-release-2026".to_owned(),
        key_state: KeyTrustState::Trusted,
        key_expired_for_seconds: 0,
        crl_seq: 42,
        last_crl_sync_unix_s: 1_790_000_000,
        now_unix_s: 1_790_003_600,
    }
}

#[test]
fn trusted_extension_allows_with_low_risk() {
    let policy = AuditPolicy::commercial_strict();
    let subject = base_trusted_subject();
    let report = match evaluate_audit_policy(&policy, &subject) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    assert_eq!(report.action, AuditAction::Allow);
    assert_eq!(report.risk_level, RiskLevel::Low);
    assert_eq!(report.risk_score, 0);
    assert!(report.findings.is_empty());
}

#[test]
fn forbids_os_privilege_escalation() {
    let policy = AuditPolicy::commercial_strict();
    let mut subject = base_trusted_subject();
    subject.requested_caps |= CAP_FORBIDDEN_FILESYSTEM | CAP_FORBIDDEN_NETWORK;
    let report = match evaluate_audit_policy(&policy, &subject) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    assert_eq!(report.action, AuditAction::Deny);
    assert_eq!(report.risk_level, RiskLevel::Critical);
    assert!(
        report
            .findings
            .iter()
            .any(|item| item.code == FindingCode::ForbiddenPrivilegeRequested)
    );
    assert!(
        report
            .findings
            .iter()
            .any(|item| item.code == FindingCode::UndeclaredCapabilityEscalation)
    );
}

#[test]
fn intercepts_undeclared_capability_escalation() {
    let policy = AuditPolicy::commercial_strict();
    let mut subject = base_trusted_subject();
    subject.requested_caps |= CAP_MIDI_IN;
    let report = match evaluate_audit_policy(&policy, &subject) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    assert_eq!(report.action, AuditAction::Deny);
    assert_eq!(report.risk_level, RiskLevel::Critical);
    assert!(
        report
            .findings
            .iter()
            .any(|item| item.code == FindingCode::UndeclaredCapabilityEscalation)
    );
}

#[test]
fn intercepts_revoked_key_and_crl_rollback() {
    let policy = AuditPolicy::commercial_strict();
    let mut subject = base_trusted_subject();
    subject.key_state = KeyTrustState::Revoked;
    subject.crl_seq = 0;
    let report = match evaluate_audit_policy(&policy, &subject) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    assert_eq!(report.action, AuditAction::Deny);
    assert_eq!(report.risk_level, RiskLevel::Critical);
    assert_eq!(report.risk_score, 100);
    assert!(
        report
            .findings
            .iter()
            .any(|item| item.code == FindingCode::KeyRevoked)
    );
    assert!(
        report
            .findings
            .iter()
            .any(|item| item.code == FindingCode::CrlSequenceRollback)
    );
}

#[test]
fn expired_key_grace_and_exceeded_behavior() {
    let policy = AuditPolicy::studio_offline_friendly();
    let mut in_grace = base_trusted_subject();
    in_grace.key_state = KeyTrustState::Expired;
    in_grace.key_expired_for_seconds = 3600;
    let report_grace = match evaluate_audit_policy(&policy, &in_grace) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    assert_eq!(report_grace.action, AuditAction::AllowWithWarning);
    assert_eq!(report_grace.risk_level, RiskLevel::Medium);
    assert!(
        report_grace
            .findings
            .iter()
            .any(|item| item.code == FindingCode::KeyExpiredInGrace)
    );

    let mut exceeded = base_trusted_subject();
    exceeded.key_state = KeyTrustState::Expired;
    exceeded.key_expired_for_seconds = policy.expired_key_grace_seconds + 60;
    let report_exceeded = match evaluate_audit_policy(&policy, &exceeded) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    assert_eq!(report_exceeded.action, AuditAction::SafeBypass);
    assert_eq!(report_exceeded.risk_level, RiskLevel::High);
    assert!(
        report_exceeded
            .findings
            .iter()
            .any(|item| item.code == FindingCode::KeyExpiredGraceExceeded)
    );
}

#[test]
fn offline_grace_window_active_and_exceeded() {
    let mut policy = AuditPolicy::commercial_strict();
    policy.offline_grace_seconds = 10_000;
    policy.offline_expiry_action = OfflineExpiryAction::ReadOnly;
    policy.block_on_risk_at_least = RiskLevel::Critical;

    let mut active = base_trusted_subject();
    active.target_kind = AuditTargetKind::ProjectArchiveUdawpkg;
    active.last_crl_sync_unix_s = 1_790_000_000;
    active.now_unix_s = 1_790_006_000;
    let report_active = match evaluate_audit_policy(&policy, &active) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    assert_eq!(report_active.action, AuditAction::AllowWithWarning);
    assert!(
        report_active
            .findings
            .iter()
            .any(|item| item.code == FindingCode::OfflineGraceActive)
    );

    let mut expired = active;
    expired.now_unix_s = 1_790_020_000;
    let report_expired = match evaluate_audit_policy(&policy, &expired) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    assert_eq!(report_expired.action, AuditAction::ReadOnly);
    assert!(
        report_expired
            .findings
            .iter()
            .any(|item| item.code == FindingCode::OfflineGraceExceeded)
    );
}

#[test]
fn report_json_round_trip_and_tamper_detection() {
    let policy = AuditPolicy::commercial_strict();
    let mut subject = base_trusted_subject();
    subject.is_signed = false;
    subject.target_kind = AuditTargetKind::ProjectArchiveUdawpkg;
    let original = match evaluate_audit_policy(&policy, &subject) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    let encoded = original.to_json();
    let decoded = match AuditReport::from_json(&encoded) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "反序列化失败：{err}");
            return;
        }
    };
    assert_eq!(decoded, original);

    let tampered = encoded.replace("\"risk_score\":60", "\"risk_score\":0");
    let err = AuditReport::from_json(&tampered);
    assert!(err.is_err());
}

#[test]
fn validates_inputs_with_chinese_errors() {
    let mut bad_policy = AuditPolicy::commercial_strict();
    bad_policy.policy_version = POLICY_SPEC_VERSION + 9;
    let err = evaluate_audit_policy(&bad_policy, &base_trusted_subject());
    assert!(matches!(
        err,
        Err(AuditPolicyError::InvalidPolicyVersion(_))
    ));
    if let Err(msg) = err {
        assert!(msg.to_string().contains("不支持的策略版本"));
    }

    let mut bad_subject = base_trusted_subject();
    bad_subject.subject_id = "   ".to_owned();
    let err2 = evaluate_audit_policy(&AuditPolicy::commercial_strict(), &bad_subject);
    assert!(matches!(err2, Err(AuditPolicyError::EmptyField(_))));
    if let Err(msg) = err2 {
        assert!(msg.to_string().contains("字段不能为空"));
    }
}

#[test]
fn evaluation_is_deterministic_across_runs() {
    let policy = AuditPolicy::commercial_strict();
    let mut subject = base_trusted_subject();
    subject.requested_caps |= CAP_FORBIDDEN_NETWORK;
    subject.key_state = KeyTrustState::Unknown;

    let r1 = match evaluate_audit_policy(&policy, &subject) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    let r2 = match evaluate_audit_policy(&policy, &subject) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    assert_eq!(r1.report_fingerprint, r2.report_fingerprint);
    assert_eq!(r1.to_json(), r2.to_json());
}
