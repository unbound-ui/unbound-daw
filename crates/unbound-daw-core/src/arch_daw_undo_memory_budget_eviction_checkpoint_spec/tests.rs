use super::*;

fn make_entry(
    entry_id: u64,
    parent_id: Option<u64>,
    sequence: u64,
    tier: CheckpointTier,
    estimated_bytes: u64,
) -> UndoEntrySpec {
    UndoEntrySpec {
        entry_id,
        parent_id,
        sequence,
        timestamp_ms: sequence * 1_000,
        label: format!("操作-{entry_id}"),
        kind: if tier.is_checkpoint() {
            UndoCommandKind::SnapshotCheckpoint
        } else {
            UndoCommandKind::ParameterTweak
        },
        tier,
        estimated_bytes,
        delta_bytes: estimated_bytes / 2,
        pinned: false,
        active_cursor: false,
        branch_id: 1,
    }
}

fn tight_policy() -> MemoryBudgetPolicy {
    MemoryBudgetPolicy {
        hard_budget_bytes: 1_000,
        soft_budget_bytes: 600,
        min_retained_recent: 1,
        min_retained_checkpoints: 1,
        protect_active_cursor_chain: true,
        allow_evicting_saved_milestones: false,
        allow_evicting_pinned: false,
        max_entries: 100,
        checkpoint_spacing_ms: 10_000,
        max_delta_chain_depth: 4,
    }
}

#[test]
fn policy_validation_rejects_invalid_bounds() {
    let mut policy = MemoryBudgetPolicy::standard();
    policy.hard_budget_bytes = 0;
    assert!(matches!(
        UndoHistoryBudgetTracker::new(policy),
        Err(UndoBudgetError::InvalidPolicy(_))
    ));

    let mut policy = MemoryBudgetPolicy::standard();
    policy.soft_budget_bytes = policy.hard_budget_bytes + 1;
    assert!(matches!(
        UndoHistoryBudgetTracker::new(policy),
        Err(UndoBudgetError::InvalidPolicy(_))
    ));

    let mut policy = MemoryBudgetPolicy::standard();
    policy.max_entries = 0;
    assert!(matches!(
        UndoHistoryBudgetTracker::new(policy),
        Err(UndoBudgetError::InvalidPolicy(_))
    ));

    let mut policy = MemoryBudgetPolicy::standard();
    policy.max_delta_chain_depth = 0;
    assert!(matches!(
        UndoHistoryBudgetTracker::new(policy),
        Err(UndoBudgetError::InvalidPolicy(_))
    ));
}

#[test]
fn register_entry_enforces_integrity_rules() {
    let mut tracker = match UndoHistoryBudgetTracker::new(tight_policy()) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let mut empty_label = make_entry(1, None, 1, CheckpointTier::Ordinary, 100);
    empty_label.label = "   ".to_string();
    assert!(matches!(
        tracker.register_entry(empty_label),
        Err(UndoBudgetError::EmptyEntryLabel(1))
    ));

    let mut bad_delta = make_entry(1, None, 1, CheckpointTier::Ordinary, 100);
    bad_delta.delta_bytes = 120;
    assert!(matches!(
        tracker.register_entry(bad_delta),
        Err(UndoBudgetError::DeltaLargerThanEstimated {
            entry_id: 1,
            delta_bytes: 120,
            estimated_bytes: 100,
        })
    ));

    let missing_parent = make_entry(2, Some(99), 2, CheckpointTier::Ordinary, 100);
    assert!(matches!(
        tracker.register_entry(missing_parent),
        Err(UndoBudgetError::MissingParentEntry {
            entry_id: 2,
            parent_id: 99,
        })
    ));

    let first = make_entry(1, None, 10, CheckpointTier::Ordinary, 100);
    assert!(tracker.register_entry(first).is_ok());

    let dup = make_entry(1, None, 11, CheckpointTier::Ordinary, 100);
    assert!(matches!(
        tracker.register_entry(dup),
        Err(UndoBudgetError::DuplicateEntryId(1))
    ));

    let bad_seq = make_entry(2, Some(1), 9, CheckpointTier::Ordinary, 100);
    assert!(matches!(
        tracker.register_entry(bad_seq),
        Err(UndoBudgetError::InvalidSequenceOrder {
            entry_id: 2,
            sequence: 9,
            parent_sequence: 10,
        })
    ));
}

#[test]
fn evicts_oldest_ordinary_entries_before_checkpoints() {
    let mut policy = tight_policy();
    policy.min_retained_recent = 1;
    policy.min_retained_checkpoints = 1;
    policy.protect_active_cursor_chain = false;
    let mut tracker = match UndoHistoryBudgetTracker::new(policy) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    assert!(
        tracker
            .register_entry(make_entry(1, None, 1, CheckpointTier::Ordinary, 300))
            .is_ok()
    );
    assert!(
        tracker
            .register_entry(make_entry(
                2,
                Some(1),
                2,
                CheckpointTier::EditMilestone,
                300
            ))
            .is_ok()
    );
    assert!(
        tracker
            .register_entry(make_entry(3, Some(2), 3, CheckpointTier::Ordinary, 300))
            .is_ok()
    );
    assert!(
        tracker
            .register_entry(make_entry(4, Some(3), 4, CheckpointTier::Ordinary, 300))
            .is_ok()
    );
    assert!(tracker.set_active_cursor(4).is_ok());

    let plan = match tracker.apply_eviction() {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    assert!(plan.budget_satisfied);
    assert_eq!(plan.before.total_bytes, 1_200);
    assert_eq!(plan.after.total_bytes, 600);
    assert_eq!(plan.freed_total_bytes, 600);
    assert!(plan.retained_checkpoints.contains(&2));
    assert!(plan.retained_ids.contains(&4));
    assert!(!plan.retained_ids.contains(&1));
    assert!(!plan.retained_ids.contains(&3));
    assert_eq!(tracker.eviction_log().len(), 2);
}

#[test]
fn protects_active_cursor_delta_chain_and_pinned_snapshots() {
    let mut policy = tight_policy();
    policy.hard_budget_bytes = 900;
    policy.soft_budget_bytes = 500;
    policy.min_retained_recent = 0;
    policy.min_retained_checkpoints = 0;
    policy.protect_active_cursor_chain = true;

    let mut tracker = match UndoHistoryBudgetTracker::new(policy) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let mut pinned_old = make_entry(1, None, 1, CheckpointTier::Ordinary, 400);
    pinned_old.pinned = true;
    assert!(tracker.register_entry(pinned_old).is_ok());
    assert!(
        tracker
            .register_entry(make_entry(2, Some(1), 2, CheckpointTier::SessionSave, 400))
            .is_ok()
    );
    assert!(
        tracker
            .register_entry(make_entry(3, Some(2), 3, CheckpointTier::Ordinary, 400))
            .is_ok()
    );
    assert!(tracker.set_active_cursor(3).is_ok());

    let plan = match tracker.plan_eviction() {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    assert!(!plan.budget_satisfied);
    assert_eq!(
        plan.after.pressure,
        UndoBudgetPressureLevel::CriticalUnreclaimable
    );
    assert_eq!(plan.residual_over_budget_bytes, 300);
    assert!(plan.evicted.is_empty());
    assert_eq!(plan.retained_ids.len(), 3);
}

#[test]
fn enforces_entry_count_cap_even_under_byte_budget() {
    let mut policy = tight_policy();
    policy.hard_budget_bytes = 10_000;
    policy.soft_budget_bytes = 8_000;
    policy.max_entries = 2;
    policy.min_retained_recent = 1;
    policy.min_retained_checkpoints = 0;
    policy.protect_active_cursor_chain = false;

    let mut tracker = match UndoHistoryBudgetTracker::new(policy) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    assert!(
        tracker
            .register_entry(make_entry(1, None, 1, CheckpointTier::Ordinary, 100))
            .is_ok()
    );
    assert!(
        tracker
            .register_entry(make_entry(2, Some(1), 2, CheckpointTier::Ordinary, 100))
            .is_ok()
    );
    assert!(
        tracker
            .register_entry(make_entry(3, Some(2), 3, CheckpointTier::Ordinary, 100))
            .is_ok()
    );

    let plan = match tracker.apply_eviction() {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    assert!(plan.budget_satisfied);
    assert_eq!(plan.evicted.len(), 1);
    assert_eq!(plan.evicted[0].entry_id, 1);
    assert_eq!(
        plan.evicted[0].reason,
        EvictionReason::EntryCountCapExceeded
    );
    assert_eq!(tracker.entry_count(), 2);
}

#[test]
fn hard_only_filter_skips_soft_trim() {
    let mut tracker = match UndoHistoryBudgetTracker::new(tight_policy()) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    assert!(
        tracker
            .register_entry(make_entry(1, None, 1, CheckpointTier::Ordinary, 400))
            .is_ok()
    );
    assert!(
        tracker
            .register_entry(make_entry(2, Some(1), 2, CheckpointTier::Ordinary, 400))
            .is_ok()
    );

    let plan = match tracker.apply_eviction_with_reason_filter(true) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    assert!(plan.evicted.is_empty());
    assert_eq!(plan.before.pressure, UndoBudgetPressureLevel::SoftWarning);
    assert!(plan.budget_satisfied);
}

#[test]
fn promote_checkpoint_only_upgrades_and_pin_toggle_updates_snapshot() {
    let mut tracker = match UndoHistoryBudgetTracker::new(tight_policy()) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    assert!(
        tracker
            .register_entry(make_entry(1, None, 1, CheckpointTier::EditMilestone, 200))
            .is_ok()
    );
    assert!(
        tracker
            .promote_checkpoint(1, CheckpointTier::Ordinary)
            .is_ok()
    );
    assert_eq!(
        tracker.entries().get(&1).map(|entry| entry.tier),
        Some(CheckpointTier::EditMilestone)
    );
    assert!(
        tracker
            .promote_checkpoint(1, CheckpointTier::RecoveryAnchor)
            .is_ok()
    );
    assert_eq!(
        tracker.entries().get(&1).map(|entry| entry.tier),
        Some(CheckpointTier::RecoveryAnchor)
    );
    assert!(tracker.set_pinned(1, true).is_ok());

    let snapshot = match tracker.snapshot() {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(snapshot.pinned_count, 1);
    assert_eq!(snapshot.checkpoint_count, 1);
    assert_eq!(snapshot.checkpoint_bytes, 200);
    assert_eq!(snapshot.ordinary_bytes, 0);
}

#[test]
fn periodic_checkpoint_recommendation_respects_spacing_and_depth() {
    let tracker = match UndoHistoryBudgetTracker::new(tight_policy()) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    assert!(tracker.recommend_periodic_checkpoint(None, 0, 0));
    assert!(!tracker.recommend_periodic_checkpoint(Some(1_000), 5_000, 2));
    assert!(tracker.recommend_periodic_checkpoint(Some(1_000), 11_000, 1));
    assert!(tracker.recommend_periodic_checkpoint(Some(1_000), 2_000, 4));
}

#[test]
fn error_display_messages_are_chinese() {
    let err = UndoBudgetError::MissingEntry(42);
    assert_eq!(err.to_string(), "未找到指定的撤销条目：42");
    let err = UndoBudgetError::BudgetOverflow;
    assert!(err.to_string().contains("整数溢出"));
}
