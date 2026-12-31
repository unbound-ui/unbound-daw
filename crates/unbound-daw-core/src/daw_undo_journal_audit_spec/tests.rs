use super::*;

fn build_chain(entries: Vec<JournalEntry>, anchor_hash: u64) -> Vec<JournalEntry> {
    let mut prev = anchor_hash;
    let mut sealed = Vec::with_capacity(entries.len());
    for entry in entries {
        let item = seal_entry(entry, prev);
        prev = item.entry_hash;
        sealed.push(item);
    }
    sealed
}

fn make_entry(
    tx_seq: u64,
    parent_tx_seq: Option<u64>,
    branch_id: u64,
    op_kind: JournalOpKind,
    idempotency_key: u64,
    payload_bytes: usize,
    payload_hash: u64,
    commit_state: EntryCommitState,
) -> JournalEntry {
    JournalEntry {
        tx_seq,
        parent_tx_seq,
        branch_id,
        op_kind,
        idempotency_key,
        payload_bytes,
        payload_hash,
        prev_hash: 0,
        entry_hash: 0,
        commit_state,
    }
}

fn default_snapshot(policy: &JournalAuditPolicy) -> JournalSnapshot {
    let raw = vec![
        make_entry(
            1,
            None,
            1,
            JournalOpKind::Checkpoint,
            101,
            1024,
            0xaa01,
            EntryCommitState::Committed,
        ),
        make_entry(
            2,
            Some(1),
            1,
            JournalOpKind::EditParam,
            102,
            512,
            0xaa02,
            EntryCommitState::Committed,
        ),
        make_entry(
            3,
            Some(2),
            1,
            JournalOpKind::ClipMove,
            103,
            512,
            0xaa03,
            EntryCommitState::Committed,
        ),
    ];
    let entries = build_chain(raw, policy.anchor_hash);
    JournalSnapshot {
        branches: vec![
            JournalBranchInfo {
                branch_id: 1,
                parent_branch_id: None,
                fork_seq: 0,
                status: BranchStatus::Active,
            },
            JournalBranchInfo {
                branch_id: 2,
                parent_branch_id: Some(1),
                fork_seq: 2,
                status: BranchStatus::Pruned,
            },
        ],
        entries,
        active_branch_id: 1,
        active_cursor_seq: 3,
        evicted_prefix_seq: None,
        evicted_anchor_hash: policy.anchor_hash,
        checkpoint_seq: Some(1),
    }
}

#[test]
fn valid_journal_passes_full_audit() {
    let policy = JournalAuditPolicy::default();
    let snapshot = default_snapshot(&policy);
    let report = audit_journal_snapshot(&snapshot, &policy);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.verified_entries, 3);
        assert_eq!(r.committed_bytes, 2048);
        assert_eq!(r.head_seq, 3);
        assert_eq!(r.active_branch_count, 1);
        assert_eq!(r.pruned_branch_count, 1);
        assert_eq!(r.replay_summary.applied_count, 3);
        assert_eq!(r.replay_summary.skipped_duplicate_count, 0);
        assert!(matches!(r.recovery, RecoveryDisposition::Clean { .. }));
    }
}

#[test]
fn sequence_monotonicity_rejects_duplicate_regression_and_gap() {
    let policy = JournalAuditPolicy::default();

    let dup_entries = build_chain(
        vec![
            make_entry(
                1,
                None,
                1,
                JournalOpKind::EditParam,
                1,
                16,
                11,
                EntryCommitState::Committed,
            ),
            make_entry(
                1,
                Some(1),
                1,
                JournalOpKind::EditParam,
                2,
                16,
                12,
                EntryCommitState::Committed,
            ),
        ],
        policy.anchor_hash,
    );
    assert!(matches!(
        verify_sequence_monotonicity(&dup_entries, &policy, None),
        Err(AuditError::SequenceDuplicate { seq: 1 })
    ));

    let reg_entries = build_chain(
        vec![
            make_entry(
                5,
                None,
                1,
                JournalOpKind::EditParam,
                1,
                16,
                11,
                EntryCommitState::Committed,
            ),
            make_entry(
                4,
                None,
                1,
                JournalOpKind::EditParam,
                2,
                16,
                12,
                EntryCommitState::Committed,
            ),
        ],
        policy.anchor_hash,
    );
    assert!(matches!(
        verify_sequence_monotonicity(&reg_entries, &policy, None),
        Err(AuditError::SequenceRegression {
            seq: 4,
            previous: 5
        })
    ));

    let gap_entries = build_chain(
        vec![
            make_entry(
                1,
                None,
                1,
                JournalOpKind::EditParam,
                1,
                16,
                11,
                EntryCommitState::Committed,
            ),
            make_entry(
                3,
                Some(1),
                1,
                JournalOpKind::EditParam,
                2,
                16,
                12,
                EntryCommitState::Committed,
            ),
        ],
        policy.anchor_hash,
    );
    assert!(matches!(
        verify_sequence_monotonicity(&gap_entries, &policy, None),
        Err(AuditError::SequenceGap {
            required: 2,
            actual: 3
        })
    ));
}

#[test]
fn hash_chain_detects_tampered_payload_and_broken_link() {
    let policy = JournalAuditPolicy::default();
    let mut snapshot = default_snapshot(&policy);
    if let Some(entry) = snapshot.entries.get_mut(1) {
        entry.payload_hash = 0xffff;
    }
    assert!(matches!(
        verify_hash_chain(&snapshot.entries, policy.anchor_hash),
        Err(AuditError::EntryHashMismatch { seq: 2, .. })
    ));

    let mut broken = default_snapshot(&policy);
    if let Some(entry) = broken.entries.get_mut(2) {
        entry.prev_hash = 0x1234;
    }
    assert!(matches!(
        verify_hash_chain(&broken.entries, policy.anchor_hash),
        Err(AuditError::HashChainBroken { seq: 3, .. })
    ));
}

#[test]
fn branch_pruning_detects_pruned_active_ancestry() {
    let policy = JournalAuditPolicy::default();
    let mut snapshot = default_snapshot(&policy);
    snapshot.branches = vec![
        JournalBranchInfo {
            branch_id: 1,
            parent_branch_id: None,
            fork_seq: 0,
            status: BranchStatus::Pruned,
        },
        JournalBranchInfo {
            branch_id: 2,
            parent_branch_id: Some(1),
            fork_seq: 2,
            status: BranchStatus::Active,
        },
    ];
    snapshot.active_branch_id = 2;
    assert!(matches!(
        verify_branch_pruning_consistency(&snapshot),
        Err(AuditError::PrunedAncestryLeak {
            seq: 0,
            branch_id: 1
        })
    ));
}

#[test]
fn memory_quota_eviction_drops_oldest_committed_prefix() {
    let policy = JournalAuditPolicy {
        max_memory_bytes: 2048,
        max_entries: 10,
        high_watermark_percent: 80,
        low_watermark_percent: 50,
        ..JournalAuditPolicy::default()
    };
    let mut snapshot = default_snapshot(&policy);
    snapshot.checkpoint_seq = Some(2);
    let plan = plan_memory_quota_eviction(&snapshot, &policy);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert!(p.quota_pressure_triggered);
        assert_eq!(p.drop_prefix_count, 1);
        assert_eq!(p.new_evicted_prefix_seq, Some(1));
        assert_eq!(p.retained_bytes, 1024);
        assert_eq!(p.retained_entries, 2);
    }
}

#[test]
fn memory_quota_eviction_blocks_dropping_checkpoint() {
    let policy = JournalAuditPolicy {
        max_memory_bytes: 1500,
        max_entries: 10,
        high_watermark_percent: 80,
        low_watermark_percent: 50,
        ..JournalAuditPolicy::default()
    };
    let snapshot = default_snapshot(&policy);
    assert!(matches!(
        plan_memory_quota_eviction(&snapshot, &policy),
        Err(AuditError::EvictionBoundaryViolation { seq: 1, .. })
    ));
}

#[test]
fn idempotent_replay_skips_matching_duplicates_and_rejects_conflicts() {
    let policy = JournalAuditPolicy::default();
    let entries = build_chain(
        vec![
            make_entry(
                1,
                None,
                1,
                JournalOpKind::EditParam,
                777,
                100,
                0x55aa,
                EntryCommitState::Committed,
            ),
            make_entry(
                2,
                Some(1),
                1,
                JournalOpKind::EditParam,
                777,
                100,
                0x55aa,
                EntryCommitState::Committed,
            ),
        ],
        policy.anchor_hash,
    );
    let replay = audit_idempotent_replay(&entries, policy.anchor_hash);
    assert!(replay.is_ok());
    if let Ok(r) = replay {
        assert_eq!(r.applied_count, 1);
        assert_eq!(r.skipped_duplicate_count, 1);
        assert_eq!(r.applied_seqs, vec![1]);
        assert_eq!(r.skipped_seqs, vec![2]);
    }

    let conflict_entries = build_chain(
        vec![
            make_entry(
                1,
                None,
                1,
                JournalOpKind::EditParam,
                777,
                100,
                0x55aa,
                EntryCommitState::Committed,
            ),
            make_entry(
                2,
                Some(1),
                1,
                JournalOpKind::EditParam,
                777,
                100,
                0x55bb,
                EntryCommitState::Committed,
            ),
        ],
        policy.anchor_hash,
    );
    assert!(matches!(
        audit_idempotent_replay(&conflict_entries, policy.anchor_hash),
        Err(AuditError::IdempotencyConflict {
            key: 777,
            first_seq: 1,
            conflict_seq: 2
        })
    ));
}

#[test]
fn power_loss_recovery_truncates_uncommitted_tail() {
    let policy = JournalAuditPolicy::default();
    let mut snapshot = default_snapshot(&policy);
    let tail_prev = match snapshot.entries.last() {
        Some(e) => e.entry_hash,
        None => 0,
    };
    let tail = seal_entry(
        make_entry(
            4,
            Some(3),
            1,
            JournalOpKind::ClipSplit,
            104,
            256,
            0xaa04,
            EntryCommitState::Truncated,
        ),
        tail_prev,
    );
    snapshot.entries.push(tail);
    let disposition = evaluate_power_loss_recovery(&snapshot, &policy);
    assert!(disposition.is_ok());
    if let Ok(d) = disposition {
        assert!(matches!(
            d,
            RecoveryDisposition::TruncateUncommittedTail {
                rollback_to_seq: 3,
                dropped_count: 1,
                ..
            }
        ));
    }
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = AuditError::SequenceRegression {
        seq: 2,
        previous: 5,
    };
    let text = err.to_string();
    assert!(text.contains("事务序号发生回退"));
}
