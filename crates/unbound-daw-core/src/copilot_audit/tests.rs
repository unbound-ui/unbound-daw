use std::collections::{BTreeMap, BTreeSet};

use crate::copilot_audit::diff::{DiffChangeKind, compute_dry_run_diff};
use crate::copilot_audit::engine::CopilotAuditEngine;
use crate::copilot_audit::ledger::{CopilotAuditLedger, GENESIS_HASH};
use crate::copilot_audit::policy::{
    CopilotGuardrailPolicy, PolicyEvaluationContext, QuotaPolicy, QuotaTracker,
};
use crate::copilot_audit::rollback::{RollbackCheckpointRegistry, RollbackTokenStatus};
use crate::copilot_audit::types::{
    ActionMutation, AuditError, CopilotActionEnvelope, EntityState, GuardrailViolation,
    PolicyDecisionKind, ProjectStateSnapshot, RiskTier,
};

fn sample_snapshot() -> ProjectStateSnapshot {
    ProjectStateSnapshot::new(10)
        .with_metadata("project_name", "DemoSong")
        .with_entity(
            "track-bass",
            EntityState::new("track", Some("track-bass".to_owned()))
                .with_attribute("gain_db", "-3.0")
                .with_attribute("pan", "0.0"),
        )
        .with_entity(
            "track-master",
            EntityState::new("master_bus", Some("track-master".to_owned()))
                .with_attribute("limiter_ceiling_dbtp", "-1.0"),
        )
}

fn make_envelope(
    action_id: &str,
    tool_name: &str,
    risk_tier: RiskTier,
    timestamp_ms: u64,
    dry_run: bool,
    confirmation: Option<&str>,
    mutations: Vec<ActionMutation>,
) -> CopilotActionEnvelope {
    CopilotActionEnvelope {
        action_id: action_id.to_owned(),
        session_id: "sess-01".to_owned(),
        actor_id: "copilot-agent".to_owned(),
        tool_name: tool_name.to_owned(),
        declared_risk_tier: risk_tier,
        timestamp_ms,
        expected_revision: 10,
        idempotency_key: format!("idem-{action_id}"),
        dry_run,
        explicit_confirmation_token: confirmation.map(str::to_owned),
        mutations,
        parameters: BTreeMap::new(),
    }
}

#[test]
fn read_only_action_allowed_without_confirmation() -> Result<(), AuditError> {
    let policy = CopilotGuardrailPolicy::default();
    let tracker = QuotaTracker::new();
    let envelope = make_envelope(
        "act-ro-1",
        "daw_inspect_mix",
        RiskTier::ReadOnly,
        1_000,
        false,
        None,
        Vec::new(),
    );

    let decision = policy.evaluate_action(
        &envelope,
        PolicyEvaluationContext {
            current_revision: 10,
            dry_run_report: None,
            quota_tracker: &tracker,
        },
    )?;

    assert_eq!(decision.kind, PolicyDecisionKind::Allowed);
    assert_eq!(decision.effective_risk_tier, RiskTier::ReadOnly);
    assert!(decision.violations.is_empty());
    Ok(())
}

#[test]
fn read_only_envelope_with_mutations_rejected() {
    let envelope = make_envelope(
        "act-bad-ro",
        "daw_inspect_mix",
        RiskTier::ReadOnly,
        1_000,
        false,
        None,
        vec![ActionMutation::UpdateAttribute {
            entity_id: "track-bass".to_owned(),
            key: "gain_db".to_owned(),
            new_value: "-5.0".to_owned(),
        }],
    );

    let err = envelope.validate_fields();
    assert!(matches!(
        err,
        Err(AuditError::ReadOnlyContainsMutations {
            mutation_count: 1,
            ..
        })
    ));
}

#[test]
fn reversible_edit_allowed_under_default_policy() -> Result<(), AuditError> {
    let snapshot = sample_snapshot();
    let policy = CopilotGuardrailPolicy::default();
    let tracker = QuotaTracker::new();
    let envelope = make_envelope(
        "act-edit-1",
        "daw_set_track_gain",
        RiskTier::ReversibleEdit,
        2_000,
        false,
        None,
        vec![ActionMutation::UpdateAttribute {
            entity_id: "track-bass".to_owned(),
            key: "gain_db".to_owned(),
            new_value: "-4.5".to_owned(),
        }],
    );

    let diff = compute_dry_run_diff(&snapshot, &envelope, &policy.protected_entities)?;
    let decision = policy.evaluate_action(
        &envelope,
        PolicyEvaluationContext {
            current_revision: snapshot.revision,
            dry_run_report: Some(&diff),
            quota_tracker: &tracker,
        },
    )?;

    assert_eq!(decision.kind, PolicyDecisionKind::Allowed);
    assert_eq!(decision.effective_risk_tier, RiskTier::ReversibleEdit);
    assert_eq!(decision.escalated_from, None);
    Ok(())
}

#[test]
fn destructive_action_requires_confirmation_when_dry_run_present() -> Result<(), AuditError> {
    let snapshot = sample_snapshot();
    let policy = CopilotGuardrailPolicy::default();
    let tracker = QuotaTracker::new();
    let envelope = make_envelope(
        "act-del-1",
        "daw_delete_track",
        RiskTier::Destructive,
        3_000,
        false,
        None,
        vec![ActionMutation::DeleteEntity {
            entity_id: "track-bass".to_owned(),
        }],
    );

    let diff = compute_dry_run_diff(&snapshot, &envelope, &policy.protected_entities)?;
    let decision = policy.evaluate_action(
        &envelope,
        PolicyEvaluationContext {
            current_revision: snapshot.revision,
            dry_run_report: Some(&diff),
            quota_tracker: &tracker,
        },
    )?;

    assert_eq!(decision.kind, PolicyDecisionKind::RequiresConfirmation);
    assert!(
        decision
            .violations
            .contains(&GuardrailViolation::MissingExplicitConfirmation {
                effective_tier: RiskTier::Destructive,
            })
    );
    Ok(())
}

#[test]
fn destructive_action_denied_when_dry_run_missing() -> Result<(), AuditError> {
    let policy = CopilotGuardrailPolicy::default();
    let tracker = QuotaTracker::new();
    let envelope = make_envelope(
        "act-del-nodry",
        "daw_delete_track",
        RiskTier::Destructive,
        3_100,
        false,
        Some("confirm-token-99"),
        vec![ActionMutation::DeleteEntity {
            entity_id: "track-bass".to_owned(),
        }],
    );

    let decision = policy.evaluate_action(
        &envelope,
        PolicyEvaluationContext {
            current_revision: 10,
            dry_run_report: None,
            quota_tracker: &tracker,
        },
    )?;

    assert_eq!(decision.kind, PolicyDecisionKind::Denied);
    assert!(
        decision
            .violations
            .contains(&GuardrailViolation::MissingDryRunForHighRisk {
                effective_tier: RiskTier::Destructive,
            })
    );
    Ok(())
}

#[test]
fn destructive_action_allowed_with_dry_run_and_confirmation() -> Result<(), AuditError> {
    let snapshot = sample_snapshot();
    let policy = CopilotGuardrailPolicy::default();
    let tracker = QuotaTracker::new();
    let envelope = make_envelope(
        "act-del-ok",
        "daw_delete_track",
        RiskTier::Destructive,
        3_200,
        false,
        Some("user-approved-2026"),
        vec![ActionMutation::DeleteEntity {
            entity_id: "track-bass".to_owned(),
        }],
    );

    let diff = compute_dry_run_diff(&snapshot, &envelope, &policy.protected_entities)?;
    let decision = policy.evaluate_action(
        &envelope,
        PolicyEvaluationContext {
            current_revision: snapshot.revision,
            dry_run_report: Some(&diff),
            quota_tracker: &tracker,
        },
    )?;

    assert_eq!(decision.kind, PolicyDecisionKind::Allowed);
    assert_eq!(decision.effective_risk_tier, RiskTier::Destructive);
    Ok(())
}

#[test]
fn denied_tool_and_allowlist_enforcement() -> Result<(), AuditError> {
    let mut policy = CopilotGuardrailPolicy::default();
    policy.denied_tools.insert("daw_shell_exec".to_owned());
    let mut allowlist = BTreeSet::new();
    allowlist.insert("daw_set_track_gain".to_owned());
    policy.allowed_tools = Some(allowlist);

    let tracker = QuotaTracker::new();
    let denied_env = make_envelope(
        "act-deny-tool",
        "daw_shell_exec",
        RiskTier::ReadOnly,
        4_000,
        false,
        None,
        Vec::new(),
    );

    let decision = policy.evaluate_action(
        &denied_env,
        PolicyEvaluationContext {
            current_revision: 10,
            dry_run_report: None,
            quota_tracker: &tracker,
        },
    )?;

    assert_eq!(decision.kind, PolicyDecisionKind::Denied);
    assert!(
        decision
            .violations
            .contains(&GuardrailViolation::ToolDenied {
                tool_name: "daw_shell_exec".to_owned(),
            })
    );
    assert!(
        decision
            .violations
            .contains(&GuardrailViolation::ToolNotInAllowlist {
                tool_name: "daw_shell_exec".to_owned(),
            })
    );
    Ok(())
}

#[test]
fn protected_entity_blocks_mutation_and_escalates_risk() -> Result<(), AuditError> {
    let snapshot = sample_snapshot();
    let mut policy = CopilotGuardrailPolicy::default();
    policy.protected_entities.insert("track-master".to_owned());

    let tracker = QuotaTracker::new();
    let envelope = make_envelope(
        "act-prot-1",
        "daw_set_master_ceiling",
        RiskTier::ReversibleEdit,
        5_000,
        false,
        Some("confirm-ok"),
        vec![ActionMutation::UpdateAttribute {
            entity_id: "track-master".to_owned(),
            key: "limiter_ceiling_dbtp".to_owned(),
            new_value: "0.0".to_owned(),
        }],
    );

    let diff = compute_dry_run_diff(&snapshot, &envelope, &policy.protected_entities)?;
    assert_eq!(diff.effective_risk_tier, RiskTier::Destructive);

    let decision = policy.evaluate_action(
        &envelope,
        PolicyEvaluationContext {
            current_revision: snapshot.revision,
            dry_run_report: Some(&diff),
            quota_tracker: &tracker,
        },
    )?;

    assert_eq!(decision.kind, PolicyDecisionKind::Denied);
    assert_eq!(decision.escalated_from, Some(RiskTier::ReversibleEdit));
    assert!(
        decision
            .violations
            .contains(&GuardrailViolation::ProtectedEntityTargeted {
                entity_id: "track-master".to_owned(),
            })
    );
    Ok(())
}

#[test]
fn blast_radius_limits_block_oversized_batch() -> Result<(), AuditError> {
    let policy = CopilotGuardrailPolicy {
        max_affected_entities: 1,
        max_mutations_per_action: 1,
        ..Default::default()
    };
    let tracker = QuotaTracker::new();

    let envelope = make_envelope(
        "act-blast",
        "daw_batch_edit",
        RiskTier::ReversibleEdit,
        5_500,
        false,
        None,
        vec![
            ActionMutation::UpdateAttribute {
                entity_id: "track-bass".to_owned(),
                key: "gain_db".to_owned(),
                new_value: "-2.0".to_owned(),
            },
            ActionMutation::UpdateAttribute {
                entity_id: "track-master".to_owned(),
                key: "limiter_ceiling_dbtp".to_owned(),
                new_value: "-1.5".to_owned(),
            },
        ],
    );

    let decision = policy.evaluate_action(
        &envelope,
        PolicyEvaluationContext {
            current_revision: 10,
            dry_run_report: None,
            quota_tracker: &tracker,
        },
    )?;

    assert_eq!(decision.kind, PolicyDecisionKind::Denied);
    assert!(
        decision
            .violations
            .contains(&GuardrailViolation::AffectedEntityLimitExceeded {
                affected: 2,
                limit: 1,
            })
    );
    assert!(
        decision
            .violations
            .contains(&GuardrailViolation::MutationCountLimitExceeded { count: 2, limit: 1 })
    );
    Ok(())
}

#[test]
fn dry_run_diff_computes_deterministic_entries_and_digest() -> Result<(), AuditError> {
    let snapshot = sample_snapshot();
    let protected = BTreeSet::new();
    let envelope = make_envelope(
        "act-diff-1",
        "daw_mix_prescription",
        RiskTier::ReversibleEdit,
        6_000,
        true,
        None,
        vec![
            ActionMutation::CreateEntity {
                entity_id: "fx-eq-1".to_owned(),
                state: EntityState::new("parametric_eq", Some("track-bass".to_owned()))
                    .with_attribute("freq_hz", "80.0"),
            },
            ActionMutation::UpdateAttribute {
                entity_id: "track-bass".to_owned(),
                key: "gain_db".to_owned(),
                new_value: "-5.5".to_owned(),
            },
            ActionMutation::RemoveAttribute {
                entity_id: "track-bass".to_owned(),
                key: "pan".to_owned(),
            },
        ],
    );

    let report_a = compute_dry_run_diff(&snapshot, &envelope, &protected)?;
    let report_b = compute_dry_run_diff(&snapshot, &envelope, &protected)?;

    assert_eq!(report_a, report_b);
    assert_eq!(report_a.base_revision, 10);
    assert_eq!(report_a.projected_revision, 11);
    assert_eq!(report_a.created_entity_count, 1);
    assert_eq!(report_a.deleted_entity_count, 0);
    assert_eq!(report_a.attribute_change_count, 2);
    assert_eq!(report_a.entries.len(), 3);
    assert_eq!(
        report_a.entries[0].change_kind,
        DiffChangeKind::EntityCreated
    );
    assert_eq!(
        report_a.entries[1].change_kind,
        DiffChangeKind::AttributeModified
    );
    assert_eq!(report_a.entries[1].before_value.as_deref(), Some("-3.0"));
    assert_eq!(report_a.entries[1].after_value.as_deref(), Some("-5.5"));
    assert_eq!(
        report_a.entries[2].change_kind,
        DiffChangeKind::AttributeRemoved
    );
    assert_ne!(
        report_a.base_snapshot_hash,
        report_a.projected_snapshot_hash
    );
    assert_eq!(report_a.diff_digest.len(), 64);
    Ok(())
}

#[test]
fn dry_run_escalates_undeclared_deletion_to_destructive() -> Result<(), AuditError> {
    let snapshot = sample_snapshot();
    let protected = BTreeSet::new();
    let envelope = make_envelope(
        "act-sneaky-del",
        "daw_cleanup",
        RiskTier::ReversibleEdit,
        6_500,
        true,
        None,
        vec![ActionMutation::DeleteEntity {
            entity_id: "track-bass".to_owned(),
        }],
    );

    let report = compute_dry_run_diff(&snapshot, &envelope, &protected)?;
    assert!(report.has_destructive_changes());
    assert_eq!(report.deleted_entity_count, 1);
    assert_eq!(report.effective_risk_tier, RiskTier::Destructive);
    Ok(())
}

#[test]
fn ledger_hash_chain_verifies_valid_sequence() -> Result<(), AuditError> {
    let mut ledger = CopilotAuditLedger::new();
    assert_eq!(ledger.head_hash(), GENESIS_HASH);

    let env1 = make_envelope(
        "act-chain-1",
        "daw_inspect_mix",
        RiskTier::ReadOnly,
        7_000,
        false,
        None,
        Vec::new(),
    );
    let env2 = make_envelope(
        "act-chain-2",
        "daw_set_track_gain",
        RiskTier::ReversibleEdit,
        7_100,
        false,
        None,
        vec![ActionMutation::UpdateAttribute {
            entity_id: "track-bass".to_owned(),
            key: "gain_db".to_owned(),
            new_value: "-4.0".to_owned(),
        }],
    );

    let hash1 = ledger
        .append(
            &env1,
            RiskTier::ReadOnly,
            PolicyDecisionKind::Allowed,
            None,
            None,
        )?
        .entry_hash
        .clone();
    let entry2 = ledger.append(
        &env2,
        RiskTier::ReversibleEdit,
        PolicyDecisionKind::Allowed,
        Some("digest-2".to_owned()),
        Some("chk-2".to_owned()),
    )?;

    assert_eq!(entry2.sequence, 2);
    assert_eq!(entry2.prev_hash, hash1);

    let verification = ledger.verify_chain()?;
    assert!(verification.verified);
    assert_eq!(verification.entry_count, 2);
    assert_eq!(verification.head_hash, ledger.head_hash());
    Ok(())
}

#[test]
fn ledger_detects_payload_tampering() -> Result<(), AuditError> {
    let mut ledger = CopilotAuditLedger::new();
    let env1 = make_envelope(
        "act-tamper-1",
        "daw_inspect_mix",
        RiskTier::ReadOnly,
        8_000,
        false,
        None,
        Vec::new(),
    );
    let _ = ledger.append(
        &env1,
        RiskTier::ReadOnly,
        PolicyDecisionKind::Allowed,
        None,
        None,
    )?;

    ledger.entries_mut()[0].tool_name = "daw_delete_everything".to_owned();

    let err = ledger.verify_chain();
    assert!(matches!(
        err,
        Err(AuditError::EntryHashMismatch { sequence: 1, .. })
    ));
    Ok(())
}

#[test]
fn ledger_detects_broken_prev_hash_and_sequence_gap() -> Result<(), AuditError> {
    let mut ledger = CopilotAuditLedger::new();
    for idx in 1_u64..=2_u64 {
        let env = make_envelope(
            &format!("act-link-{idx}"),
            "daw_inspect_mix",
            RiskTier::ReadOnly,
            8_000 + idx,
            false,
            None,
            Vec::new(),
        );
        let _ = ledger.append(
            &env,
            RiskTier::ReadOnly,
            PolicyDecisionKind::Allowed,
            None,
            None,
        )?;
    }

    let mut broken_chain = ledger.clone();
    broken_chain.entries_mut()[1].prev_hash = GENESIS_HASH.to_owned();
    assert!(matches!(
        broken_chain.verify_chain(),
        Err(AuditError::ChainBroken { sequence: 2, .. })
    ));

    let mut broken_seq = ledger;
    broken_seq.entries_mut()[1].sequence = 99;
    assert!(matches!(
        broken_seq.verify_chain(),
        Err(AuditError::SequenceDiscontinuity {
            index: 1,
            expected: 2,
            actual: 99
        })
    ));
    Ok(())
}

#[test]
fn ledger_canonical_json_roundtrip_verifies() -> Result<(), AuditError> {
    let mut ledger = CopilotAuditLedger::new();
    let env = make_envelope(
        "act-json-1",
        "daw_inspect_mix",
        RiskTier::ReadOnly,
        9_000,
        false,
        None,
        Vec::new(),
    );
    let _ = ledger.append(
        &env,
        RiskTier::ReadOnly,
        PolicyDecisionKind::Allowed,
        Some("digest-abc".to_owned()),
        None,
    )?;

    let encoded = ledger.export_canonical_json()?;
    let decoded = CopilotAuditLedger::import_and_verify_json(&encoded)?;
    assert_eq!(decoded, ledger);
    Ok(())
}

#[test]
fn quota_blocks_session_total_and_destructive_limits() -> Result<(), AuditError> {
    let policy = CopilotGuardrailPolicy {
        quota: QuotaPolicy {
            max_actions_per_session: 3,
            max_destructive_per_session: 1,
            rate_limit_window_ms: 60_000,
            max_actions_per_window: 10,
        },
        ..Default::default()
    };

    let mut tracker = QuotaTracker::new();
    tracker.record_action("sess-01", RiskTier::Destructive, 1_000);
    tracker.record_action("sess-01", RiskTier::ReversibleEdit, 2_000);
    tracker.record_action("sess-01", RiskTier::ReadOnly, 3_000);

    let snapshot = sample_snapshot();
    let env = make_envelope(
        "act-over-quota",
        "daw_delete_track",
        RiskTier::Destructive,
        4_000,
        false,
        Some("confirmed"),
        vec![ActionMutation::DeleteEntity {
            entity_id: "track-bass".to_owned(),
        }],
    );
    let diff = compute_dry_run_diff(&snapshot, &env, &policy.protected_entities)?;
    let decision = policy.evaluate_action(
        &env,
        PolicyEvaluationContext {
            current_revision: snapshot.revision,
            dry_run_report: Some(&diff),
            quota_tracker: &tracker,
        },
    )?;

    assert_eq!(decision.kind, PolicyDecisionKind::Denied);
    assert!(
        decision
            .violations
            .contains(&GuardrailViolation::SessionActionQuotaExceeded { used: 3, limit: 3 })
    );
    assert!(
        decision
            .violations
            .contains(&GuardrailViolation::SessionDestructiveQuotaExceeded { used: 1, limit: 1 })
    );
    Ok(())
}

#[test]
fn sliding_window_rate_limit_blocks_burst_and_recovers() -> Result<(), AuditError> {
    let policy = CopilotGuardrailPolicy {
        quota: QuotaPolicy {
            max_actions_per_session: 100,
            max_destructive_per_session: 10,
            rate_limit_window_ms: 5_000,
            max_actions_per_window: 2,
        },
        ..Default::default()
    };

    let mut tracker = QuotaTracker::new();
    tracker.record_action("sess-01", RiskTier::ReadOnly, 10_000);
    tracker.record_action("sess-01", RiskTier::ReadOnly, 12_000);

    let burst_env = make_envelope(
        "act-burst",
        "daw_inspect_mix",
        RiskTier::ReadOnly,
        14_000,
        false,
        None,
        Vec::new(),
    );
    let blocked = policy.evaluate_action(
        &burst_env,
        PolicyEvaluationContext {
            current_revision: 10,
            dry_run_report: None,
            quota_tracker: &tracker,
        },
    )?;
    assert_eq!(blocked.kind, PolicyDecisionKind::Denied);
    assert!(
        blocked
            .violations
            .contains(&GuardrailViolation::RateLimitExceeded {
                actions_in_window: 2,
                limit: 2,
                window_ms: 5_000,
            })
    );

    let later_env = make_envelope(
        "act-after-window",
        "daw_inspect_mix",
        RiskTier::ReadOnly,
        16_000,
        false,
        None,
        Vec::new(),
    );
    let allowed = policy.evaluate_action(
        &later_env,
        PolicyEvaluationContext {
            current_revision: 10,
            dry_run_report: None,
            quota_tracker: &tracker,
        },
    )?;
    assert_eq!(allowed.kind, PolicyDecisionKind::Allowed);
    Ok(())
}

#[test]
fn rollback_checkpoint_restores_exact_snapshot_and_prevents_replay() -> Result<(), AuditError> {
    let snapshot = sample_snapshot();
    let mut registry = RollbackCheckpointRegistry::new();
    let token = registry.create_checkpoint(
        "chk-batch-1",
        "sess-01",
        &snapshot,
        vec!["act-1".to_owned(), "act-2".to_owned()],
        1_000,
        10_000,
        5,
    )?;
    assert_eq!(token.status_at(5_000), RollbackTokenStatus::Active);

    let report = registry.execute_rollback(&token, "sess-01", 12, 5_000)?;
    assert_eq!(report.restored_revision, 10);
    assert_eq!(report.restored_snapshot, snapshot);
    assert_eq!(report.rolled_back_action_ids.len(), 2);

    let stored =
        registry
            .get_token("chk-batch-1")
            .ok_or_else(|| AuditError::CheckpointNotFound {
                checkpoint_id: "chk-batch-1".to_owned(),
            })?;
    assert_eq!(stored.status_at(5_000), RollbackTokenStatus::Consumed);

    let replay_err = registry.execute_rollback(&token, "sess-01", 12, 5_100);
    assert!(matches!(
        replay_err,
        Err(AuditError::CheckpointAlreadyConsumed { .. })
    ));
    Ok(())
}

#[test]
fn rollback_checkpoint_rejects_expired_revoked_tampered_and_drifted_tokens()
-> Result<(), AuditError> {
    let snapshot = sample_snapshot();
    let mut registry = RollbackCheckpointRegistry::new();

    let exp_token = registry.create_checkpoint(
        "chk-exp",
        "sess-01",
        &snapshot,
        vec!["act-exp".to_owned()],
        1_000,
        2_000,
        3,
    )?;
    assert_eq!(exp_token.status_at(2_001), RollbackTokenStatus::Expired);
    assert!(matches!(
        registry.execute_rollback(&exp_token, "sess-01", 11, 2_001),
        Err(AuditError::CheckpointExpired { .. })
    ));

    let rev_token = registry.create_checkpoint(
        "chk-rev",
        "sess-01",
        &snapshot,
        vec!["act-rev".to_owned()],
        1_000,
        9_000,
        3,
    )?;
    registry.revoke_checkpoint("chk-rev")?;
    assert!(matches!(
        registry.execute_rollback(&rev_token, "sess-01", 11, 2_000),
        Err(AuditError::CheckpointRevoked { .. })
    ));

    let drift_token = registry.create_checkpoint(
        "chk-drift",
        "sess-01",
        &snapshot,
        vec!["act-drift".to_owned()],
        1_000,
        9_000,
        2,
    )?;
    assert!(matches!(
        registry.execute_rollback(&drift_token, "sess-01", 15, 2_000),
        Err(AuditError::CheckpointRevisionDrift {
            base_revision: 10,
            max_revision: 12,
            current_revision: 15,
            ..
        })
    ));

    let mut tampered = drift_token;
    tampered.expires_at_ms = 999_999;
    assert!(matches!(
        registry.execute_rollback(&tampered, "sess-01", 11, 2_000),
        Err(AuditError::CheckpointTampered { .. })
    ));
    Ok(())
}

#[test]
fn engine_end_to_end_audit_and_atomic_rollback() -> Result<(), AuditError> {
    let snapshot = sample_snapshot();
    let mut engine = CopilotAuditEngine::new(CopilotGuardrailPolicy::default(), 30_000, 5);

    let edit_env = make_envelope(
        "act-e2e-1",
        "daw_set_track_gain",
        RiskTier::ReversibleEdit,
        20_000,
        false,
        None,
        vec![ActionMutation::UpdateAttribute {
            entity_id: "track-bass".to_owned(),
            key: "gain_db".to_owned(),
            new_value: "-6.0".to_owned(),
        }],
    );

    let outcome = engine.evaluate_and_record(&snapshot, &edit_env)?;
    assert!(outcome.decision.is_allowed());
    assert_eq!(outcome.ledger_sequence, 1);
    assert_eq!(outcome.diff_report.projected_revision, 11);

    let checkpoint = outcome
        .checkpoint
        .ok_or_else(|| AuditError::CheckpointNotFound {
            checkpoint_id: "chk-act-e2e-1".to_owned(),
        })?;

    let rollback = engine.execute_rollback(&checkpoint, "sess-01", 11, 25_000)?;
    assert_eq!(rollback.restored_snapshot, snapshot);

    let verification = engine.verify_ledger()?;
    assert!(verification.verified);
    assert_eq!(verification.entry_count, 1);
    Ok(())
}
