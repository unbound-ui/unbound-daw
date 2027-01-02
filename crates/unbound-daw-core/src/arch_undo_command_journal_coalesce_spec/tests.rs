use std::collections::BTreeMap;

use super::{
    CheckpointStatus, CoalesceDecision, CommandInput, CommandKind, DirtySyncState,
    JournalPolicySpec, JournalSpecError, ParamValue, TransactionCommitOutcome, UndoCommandJournal,
};

fn base_state() -> BTreeMap<String, ParamValue> {
    let mut map = BTreeMap::new();
    map.insert("track:1/mixer/fader".to_string(), ParamValue::MilliUnits(0));
    map.insert("track:1/mixer/pan".to_string(), ParamValue::MilliUnits(0));
    map.insert("track:1/mixer/mute".to_string(), ParamValue::Toggle(false));
    map
}

fn fader_cmd(value: i64, timestamp_ms: u64, gesture: Option<u64>, bytes: usize) -> CommandInput {
    CommandInput {
        label: "调整轨道推子增益".to_string(),
        kind: CommandKind::FaderDrag,
        target_path: "track:1/mixer/fader".to_string(),
        after_value: Some(ParamValue::MilliUnits(value)),
        timestamp_ms,
        gesture_session_id: gesture,
        payload_bytes: bytes,
        allow_coalesce: true,
    }
}

#[test]
fn test_policy_validation_rejects_invalid_limits() {
    let mut p1 = JournalPolicySpec::default();
    p1.coalesce_window_ms = 0;
    assert!(matches!(
        p1.validate(),
        Err(JournalSpecError::InvalidPolicy(_))
    ));

    let mut p2 = JournalPolicySpec::default();
    p2.max_coalesce_span_ms = p2.coalesce_window_ms - 1;
    assert!(matches!(
        p2.validate(),
        Err(JournalSpecError::InvalidPolicy(_))
    ));

    let mut p3 = JournalPolicySpec::default();
    p3.max_coalesce_merges = 0;
    assert!(matches!(
        p3.validate(),
        Err(JournalSpecError::InvalidPolicy(_))
    ));

    let mut p4 = JournalPolicySpec::default();
    p4.max_transaction_depth = 0;
    assert!(matches!(
        p4.validate(),
        Err(JournalSpecError::InvalidPolicy(_))
    ));

    let mut p5 = JournalPolicySpec::default();
    p5.memory_budget_bytes = 0;
    assert!(matches!(
        p5.validate(),
        Err(JournalSpecError::InvalidPolicy(_))
    ));
}

#[test]
fn test_fader_drag_coalescing_within_window_and_single_step_undo() -> Result<(), String> {
    let policy = JournalPolicySpec {
        coalesce_window_ms: 300,
        max_coalesce_span_ms: 2_000,
        max_coalesce_merges: 16,
        ..JournalPolicySpec::default()
    };
    let mut journal = UndoCommandJournal::new(policy, base_state()).map_err(|e| e.to_string())?;

    let r1 = journal
        .execute_command(fader_cmd(-150, 1_000, Some(7), 128))
        .map_err(|e| e.to_string())?;
    assert_eq!(r1.decision, CoalesceDecision::RejectedEmptyHistory);

    let r2 = journal
        .execute_command(fader_cmd(-320, 1_120, Some(7), 128))
        .map_err(|e| e.to_string())?;
    assert_eq!(r2.decision, CoalesceDecision::Merged);
    assert_eq!(r2.entry_id, r1.entry_id);

    let r3 = journal
        .execute_command(fader_cmd(-600, 1_300, Some(7), 140))
        .map_err(|e| e.to_string())?;
    assert_eq!(r3.decision, CoalesceDecision::Merged);
    assert_eq!(journal.undo_entries().len(), 1);

    let entry = journal
        .undo_entries()
        .first()
        .ok_or_else(|| "撤销栈缺少合并后的条目".to_string())?;
    assert_eq!(entry.coalesce_count, 3);
    assert_eq!(entry.first_timestamp_ms, 1_000);
    assert_eq!(entry.last_timestamp_ms, 1_300);
    assert_eq!(entry.memory_bytes, 140);
    assert_eq!(
        journal.param("track:1/mixer/fader"),
        Some(&ParamValue::MilliUnits(-600))
    );

    let undo_rep = journal.undo(1).map_err(|e| e.to_string())?;
    assert_eq!(undo_rep.applied_entry_ids.len(), 1);
    assert_eq!(
        journal.param("track:1/mixer/fader"),
        Some(&ParamValue::MilliUnits(0))
    );
    assert_eq!(undo_rep.dirty_sync.state, DirtySyncState::CleanAtSavePoint);
    Ok(())
}

#[test]
fn test_coalesce_breaks_on_window_span_cap_gesture_target_and_kind() -> Result<(), String> {
    let policy = JournalPolicySpec {
        coalesce_window_ms: 200,
        max_coalesce_span_ms: 350,
        max_coalesce_merges: 2,
        ..JournalPolicySpec::default()
    };
    let mut journal = UndoCommandJournal::new(policy, base_state()).map_err(|e| e.to_string())?;

    let _ = journal
        .execute_command(fader_cmd(100, 1_000, Some(1), 100))
        .map_err(|e| e.to_string())?;
    let merged = journal
        .execute_command(fader_cmd(200, 1_150, Some(1), 100))
        .map_err(|e| e.to_string())?;
    assert_eq!(merged.decision, CoalesceDecision::Merged);

    let cap_break = journal
        .execute_command(fader_cmd(300, 1_250, Some(1), 100))
        .map_err(|e| e.to_string())?;
    assert_eq!(
        cap_break.decision,
        CoalesceDecision::RejectedMergeCapReached
    );

    let window_break = journal
        .execute_command(fader_cmd(400, 1_600, Some(1), 100))
        .map_err(|e| e.to_string())?;
    assert_eq!(
        window_break.decision,
        CoalesceDecision::RejectedWindowExpired
    );

    let gesture_break = journal
        .execute_command(fader_cmd(500, 1_650, Some(2), 100))
        .map_err(|e| e.to_string())?;
    assert_eq!(
        gesture_break.decision,
        CoalesceDecision::RejectedGestureMismatch
    );

    let target_break = journal
        .execute_command(CommandInput {
            label: "调整声像推子".to_string(),
            kind: CommandKind::FaderDrag,
            target_path: "track:1/mixer/pan".to_string(),
            after_value: Some(ParamValue::MilliUnits(-250)),
            timestamp_ms: 1_700,
            gesture_session_id: Some(2),
            payload_bytes: 100,
            allow_coalesce: true,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(
        target_break.decision,
        CoalesceDecision::RejectedTargetMismatch
    );

    let kind_break = journal
        .execute_command(CommandInput {
            label: "切换静音开关".to_string(),
            kind: CommandKind::DiscreteToggle,
            target_path: "track:1/mixer/mute".to_string(),
            after_value: Some(ParamValue::Toggle(true)),
            timestamp_ms: 1_720,
            gesture_session_id: Some(2),
            payload_bytes: 100,
            allow_coalesce: true,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(
        kind_break.decision,
        CoalesceDecision::RejectedNotCoalescible
    );
    assert_eq!(journal.undo_entries().len(), 6);
    Ok(())
}

#[test]
fn test_coalesce_span_limit_and_checkpoint_boundary() -> Result<(), String> {
    let policy = JournalPolicySpec {
        coalesce_window_ms: 300,
        max_coalesce_span_ms: 400,
        max_coalesce_merges: 10,
        ..JournalPolicySpec::default()
    };
    let mut journal = UndoCommandJournal::new(policy, base_state()).map_err(|e| e.to_string())?;

    let _ = journal
        .execute_command(fader_cmd(10, 1_000, Some(9), 100))
        .map_err(|e| e.to_string())?;
    let r2 = journal
        .execute_command(fader_cmd(20, 1_250, Some(9), 100))
        .map_err(|e| e.to_string())?;
    assert_eq!(r2.decision, CoalesceDecision::Merged);

    let span_break = journal
        .execute_command(fader_cmd(30, 1_450, Some(9), 100))
        .map_err(|e| e.to_string())?;
    assert_eq!(span_break.decision, CoalesceDecision::RejectedSpanExceeded);

    let _cp = journal
        .mark_checkpoint("混音初版检查点", 1_460, true)
        .map_err(|e| e.to_string())?;

    let cp_break = journal
        .execute_command(fader_cmd(40, 1_500, Some(9), 100))
        .map_err(|e| e.to_string())?;
    assert_eq!(
        cp_break.decision,
        CoalesceDecision::RejectedCheckpointBoundary
    );
    assert_eq!(journal.undo_entries().len(), 3);
    Ok(())
}

#[test]
fn test_nested_transaction_atomic_commit_and_inner_rollback() -> Result<(), String> {
    let mut journal = UndoCommandJournal::new(JournalPolicySpec::default(), base_state())
        .map_err(|e| e.to_string())?;

    let outer_tx = journal
        .begin_transaction("批量总线重配", 2_000)
        .map_err(|e| e.to_string())?;
    let _ = journal
        .execute_command(fader_cmd(-200, 2_010, Some(1), 120))
        .map_err(|e| e.to_string())?;

    let mid_tx = journal
        .begin_transaction("子总线声像联动", 2_020)
        .map_err(|e| e.to_string())?;
    let _ = journal
        .execute_command(CommandInput {
            label: "声像左移".to_string(),
            kind: CommandKind::KnobTurn,
            target_path: "track:1/mixer/pan".to_string(),
            after_value: Some(ParamValue::MilliUnits(-400)),
            timestamp_ms: 2_030,
            gesture_session_id: Some(2),
            payload_bytes: 120,
            allow_coalesce: true,
        })
        .map_err(|e| e.to_string())?;

    let inner_tx = journal
        .begin_transaction("临时实验性静音", 2_040)
        .map_err(|e| e.to_string())?;
    let _ = journal
        .execute_command(CommandInput {
            label: "开启静音".to_string(),
            kind: CommandKind::DiscreteToggle,
            target_path: "track:1/mixer/mute".to_string(),
            after_value: Some(ParamValue::Toggle(true)),
            timestamp_ms: 2_050,
            gesture_session_id: None,
            payload_bytes: 100,
            allow_coalesce: false,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(journal.active_transaction_depth(), 3);

    let rb = journal
        .rollback_transaction("音频总线验证失败，撤销内层事务")
        .map_err(|e| e.to_string())?;
    assert_eq!(rb.rolled_back_tx_id, inner_tx);
    assert_eq!(rb.restored_key_count, 1);
    assert_eq!(rb.remaining_depth, 2);
    assert_eq!(
        journal.param("track:1/mixer/mute"),
        Some(&ParamValue::Toggle(false))
    );
    assert_eq!(
        journal.param("track:1/mixer/pan"),
        Some(&ParamValue::MilliUnits(-400))
    );

    let mid_outcome = journal
        .commit_transaction(2_060)
        .map_err(|e| e.to_string())?;
    assert!(matches!(
        mid_outcome,
        TransactionCommitOutcome::MergedIntoParent {
            committed_tx_id,
            parent_tx_id,
            remaining_depth: 1,
            merged_mutations: 1
        } if committed_tx_id == mid_tx && parent_tx_id == outer_tx
    ));

    let outer_outcome = journal
        .commit_transaction(2_070)
        .map_err(|e| e.to_string())?;
    match outer_outcome {
        TransactionCommitOutcome::CommittedEntry {
            committed_tx_id,
            mutation_count,
            peak_nested_depth,
            ..
        } => {
            assert_eq!(committed_tx_id, outer_tx);
            assert_eq!(mutation_count, 2);
            assert_eq!(peak_nested_depth, 2);
        }
        other => {
            return Err(format!("预期顶层事务提交为原子条目，实际得到 {:?}", other));
        }
    }

    assert_eq!(journal.undo_entries().len(), 1);
    let _ = journal.undo(1).map_err(|e| e.to_string())?;
    assert_eq!(
        journal.param("track:1/mixer/fader"),
        Some(&ParamValue::MilliUnits(0))
    );
    assert_eq!(
        journal.param("track:1/mixer/pan"),
        Some(&ParamValue::MilliUnits(0))
    );

    let _ = journal.redo(1).map_err(|e| e.to_string())?;
    assert_eq!(
        journal.param("track:1/mixer/fader"),
        Some(&ParamValue::MilliUnits(-200))
    );
    assert_eq!(
        journal.param("track:1/mixer/pan"),
        Some(&ParamValue::MilliUnits(-400))
    );
    Ok(())
}

#[test]
fn test_transaction_guards_depth_limit_and_empty_commit() -> Result<(), String> {
    let policy = JournalPolicySpec {
        max_transaction_depth: 2,
        ..JournalPolicySpec::default()
    };
    let mut journal = UndoCommandJournal::new(policy, base_state()).map_err(|e| e.to_string())?;

    let tx1 = journal
        .begin_transaction("外层事务", 100)
        .map_err(|e| e.to_string())?;
    let _tx2 = journal
        .begin_transaction("内层事务", 110)
        .map_err(|e| e.to_string())?;

    assert!(matches!(
        journal.begin_transaction("超限事务", 120),
        Err(JournalSpecError::TransactionDepthExceeded { max_depth: 2 })
    ));
    assert!(matches!(
        journal.undo(1),
        Err(JournalSpecError::ActiveTransactionBlocksOperation { .. })
    ));
    assert!(matches!(
        journal.mark_checkpoint("事务内检查点", 130, false),
        Err(JournalSpecError::ActiveTransactionBlocksOperation { .. })
    ));

    let _ = journal.commit_transaction(140).map_err(|e| e.to_string())?;
    let empty_outcome = journal.commit_transaction(150).map_err(|e| e.to_string())?;
    assert_eq!(
        empty_outcome,
        TransactionCommitOutcome::EmptySkipped {
            committed_tx_id: tx1
        }
    );
    assert!(journal.undo_entries().is_empty());
    Ok(())
}

#[test]
fn test_memory_budget_eviction_and_checkpoint_anchor_evicted() -> Result<(), String> {
    let policy = JournalPolicySpec {
        memory_budget_bytes: 500,
        protect_checkpoint_from_eviction: true,
        ..JournalPolicySpec::default()
    };
    let mut journal = UndoCommandJournal::new(policy, base_state()).map_err(|e| e.to_string())?;

    let _ = journal
        .execute_command(fader_cmd(-100, 1_000, Some(1), 220))
        .map_err(|e| e.to_string())?;
    let cp = journal
        .mark_checkpoint("版本一保存点", 1_050, true)
        .map_err(|e| e.to_string())?;
    assert_eq!(cp.status, CheckpointStatus::Anchored);

    let _ = journal
        .execute_command(fader_cmd(-200, 2_000, Some(2), 220))
        .map_err(|e| e.to_string())?;
    assert_eq!(journal.total_memory_bytes(), 440);

    let third = journal
        .execute_command(fader_cmd(-300, 3_000, Some(3), 220))
        .map_err(|e| e.to_string())?;
    assert_eq!(third.eviction.evicted_undo_entry_ids, vec![1]);
    assert_eq!(
        third.eviction.evicted_checkpoint_ids,
        vec![cp.checkpoint_id]
    );
    assert!(!third.eviction.warnings_zh.is_empty());
    assert_eq!(third.dirty_sync.state, DirtySyncState::DirtyAnchorEvicted);
    assert_eq!(journal.checkpoints()[0].status, CheckpointStatus::Evicted);
    Ok(())
}

#[test]
fn test_oversized_single_entry_retained_with_warning() -> Result<(), String> {
    let policy = JournalPolicySpec {
        memory_budget_bytes: 200,
        ..JournalPolicySpec::default()
    };
    let mut journal = UndoCommandJournal::new(policy, base_state()).map_err(|e| e.to_string())?;

    let rep = journal
        .execute_command(fader_cmd(-500, 1_000, Some(1), 512))
        .map_err(|e| e.to_string())?;
    assert!(rep.eviction.budget_overflow_retained);
    assert_eq!(journal.undo_entries().len(), 1);
    assert!(!rep.eviction.warnings_zh.is_empty());
    Ok(())
}

#[test]
fn test_redo_branch_audit_and_retention_cap() -> Result<(), String> {
    let policy = JournalPolicySpec {
        max_retained_branches: 2,
        ..JournalPolicySpec::default()
    };
    let mut journal = UndoCommandJournal::new(policy, base_state()).map_err(|e| e.to_string())?;

    let _ = journal
        .execute_command(fader_cmd(-100, 1_000, Some(1), 100))
        .map_err(|e| e.to_string())?;
    let _ = journal
        .execute_command(fader_cmd(-200, 2_000, Some(2), 100))
        .map_err(|e| e.to_string())?;
    let _ = journal.undo(1).map_err(|e| e.to_string())?;

    let b1 = journal
        .execute_command(fader_cmd(-250, 3_000, Some(3), 100))
        .map_err(|e| e.to_string())?;
    assert!(b1.branched_audit.is_some());

    let _ = journal.undo(1).map_err(|e| e.to_string())?;
    let _ = journal
        .execute_command(fader_cmd(-260, 4_000, Some(4), 100))
        .map_err(|e| e.to_string())?;

    let _ = journal.undo(1).map_err(|e| e.to_string())?;
    let _ = journal
        .execute_command(fader_cmd(-270, 5_000, Some(5), 100))
        .map_err(|e| e.to_string())?;

    assert_eq!(journal.branch_audits().len(), 2);
    assert_eq!(journal.branch_audits()[0].branch_id, 2);
    assert_eq!(journal.branch_audits()[1].branch_id, 3);

    let summary = journal.audit_summary();
    assert_eq!(summary.total_diverged_branches, 3);
    assert_eq!(summary.retained_branch_audit_count, 2);
    Ok(())
}

#[test]
fn test_dirty_state_sync_clean_by_state_match_and_timestamp_regression() -> Result<(), String> {
    let mut journal = UndoCommandJournal::new(JournalPolicySpec::default(), base_state())
        .map_err(|e| e.to_string())?;
    assert_eq!(
        journal.dirty_sync_snapshot().state,
        DirtySyncState::CleanAtSavePoint
    );

    let _ = journal
        .execute_command(fader_cmd(-300, 1_000, Some(1), 100))
        .map_err(|e| e.to_string())?;
    assert_eq!(
        journal.dirty_sync_snapshot().state,
        DirtySyncState::DirtyModified
    );

    let _ = journal
        .execute_command(fader_cmd(0, 2_000, Some(2), 100))
        .map_err(|e| e.to_string())?;
    assert_eq!(
        journal.dirty_sync_snapshot().state,
        DirtySyncState::CleanByStateMatch
    );
    assert!(!journal.dirty_sync_snapshot().is_dirty);

    let err = journal.execute_command(fader_cmd(-10, 1_500, Some(3), 100));
    assert!(matches!(
        err,
        Err(JournalSpecError::TimestampRegression {
            previous_ms: 2_000,
            current_ms: 1_500
        })
    ));

    let audit = journal.audit_summary();
    assert!(!audit.diagnostics_zh.is_empty());
    assert_eq!(CommandKind::FaderDrag.display_name_zh(), "推子拖拽");
    assert!(!CoalesceDecision::Merged.description_zh().is_empty());
    Ok(())
}
