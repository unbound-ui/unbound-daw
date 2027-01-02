use super::*;
use std::collections::BTreeMap;

fn make_fader_cmd(
    id: u64,
    track: &str,
    gesture_id: u64,
    ts: u64,
    before_db_milli: i64,
    after_db_milli: i64,
) -> JournalCommand {
    let key = CoalescingKey::new(CommandDomain::MixerParameter, track, "gain_db", gesture_id);
    let target = format!("{track}.gain_db");
    JournalCommand::new(
        id,
        CommandDomain::MixerParameter,
        ts,
        format!("调节轨道 {track} 推子"),
        vec![CommandDelta::new(
            target,
            ParameterValue::ScalarMilli(before_db_milli),
            ParameterValue::ScalarMilli(after_db_milli),
        )],
    )
    .with_coalescing(CoalescingMode::SameKeyWithinWindow, key)
}

fn make_initial_mixer_state() -> BTreeMap<String, ParameterValue> {
    let mut state = BTreeMap::new();
    state.insert(
        String::from("trk_1.gain_db"),
        ParameterValue::ScalarMilli(0),
    );
    state.insert(
        String::from("trk_1.pan"),
        ParameterValue::NormalizedMicro(0),
    );
    state.insert(String::from("trk_1.mute"), ParameterValue::Toggle(false));
    state.insert(
        String::from("trk_2.gain_db"),
        ParameterValue::ScalarMilli(-6000),
    );
    state
}

fn assert_chinese_error(err: &JournalError) {
    let text = err.to_string();
    assert!(!text.is_empty());
    let has_cjk = text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c));
    assert!(has_cjk, "错误信息必须包含简体中文: {text}");
}

#[test]
fn test_config_validation_and_chinese_errors() {
    let mut cfg = JournalConfig::default();
    cfg.budget.max_total_bytes = 128;
    let res = UndoRedoJournalEngine::new(cfg);
    assert!(res.is_err());
    if let Err(err) = res {
        assert_chinese_error(&err);
    }

    let mut cfg2 = JournalConfig::default();
    cfg2.coalescing.max_continuous_span_ms = 100;
    cfg2.coalescing.default_window_ms = 500;
    let res2 = UndoRedoJournalEngine::new(cfg2);
    assert!(res2.is_err());
    if let Err(err) = res2 {
        assert_chinese_error(&err);
    }

    let mut cfg3 = JournalConfig::default();
    cfg3.budget.high_watermark_permille = 600;
    cfg3.budget.low_watermark_permille = 800;
    let res3 = UndoRedoJournalEngine::new(cfg3);
    assert!(res3.is_err());
    if let Err(err) = res3 {
        assert_chinese_error(&err);
    }

    let mut cfg4 = JournalConfig::default();
    cfg4.max_transaction_depth = 0;
    let res4 = UndoRedoJournalEngine::new(cfg4);
    assert!(res4.is_err());
    if let Err(err) = res4 {
        assert_chinese_error(&err);
    }

    let mut engine = match UndoRedoJournalEngine::new(JournalConfig::default()) {
        Ok(e) => e,
        Err(_) => return,
    };
    let bad_cmd = JournalCommand::new(0, CommandDomain::MixerParameter, 10, "无效命令", vec![]);
    if let Err(err) = engine.execute_command(bad_cmd) {
        assert_chinese_error(&err);
    } else {
        assert!(false);
    }
}

#[test]
fn test_coalescing_window_merge_break_and_noop_drop() {
    let mut cfg = JournalConfig::default();
    cfg.coalescing.default_window_ms = 300;
    cfg.coalescing.max_continuous_span_ms = 1000;
    cfg.coalescing.max_merges_per_entry = 4;
    cfg.coalescing
        .domain_window_overrides
        .insert(CommandDomain::MixerParameter, 300);
    cfg.checkpoint.auto_checkpoint_enabled = false;

    let mut engine =
        match UndoRedoJournalEngine::with_initial_state(cfg, make_initial_mixer_state()) {
            Ok(e) => e,
            Err(_) => {
                assert!(false);
                return;
            }
        };

    let r1 = match engine.execute_command(make_fader_cmd(1, "trk_1", 10, 100, 0, -1000)) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        r1.outcome,
        CoalescingOutcome::OpenedNewEntry {
            entry_id: 1,
            break_reason: CoalescingBreakReason::EmptyUndoStack,
        }
    );
    assert_eq!(
        engine.lifecycle_state(),
        JournalLifecycleState::CoalescingOpen
    );

    let r2 = match engine.execute_command(make_fader_cmd(2, "trk_1", 10, 250, -1000, -2500)) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        r2.outcome,
        CoalescingOutcome::MergedIntoExisting {
            entry_id: 1,
            merge_count: 2,
        }
    );
    assert_eq!(engine.undo_entries().len(), 1);
    if let Some(entry) = engine.undo_entries().back() {
        assert_eq!(entry.kind, EntryKind::CoalescedGroup);
        assert_eq!(entry.deltas[0].before, ParameterValue::ScalarMilli(0));
        assert_eq!(entry.deltas[0].after, ParameterValue::ScalarMilli(-2500));
        assert_eq!(entry.deltas[0].accumulated_delta, -2500);
    } else {
        assert!(false);
    }

    let r3 = match engine.execute_command(make_fader_cmd(3, "trk_1", 10, 400, -2500, 0)) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        r3.outcome,
        CoalescingOutcome::MergedAndDroppedNoOp {
            dropped_entry_id: 1,
        }
    );
    assert_eq!(engine.undo_entries().len(), 0);
    assert_eq!(engine.lifecycle_state(), JournalLifecycleState::Idle);
    assert_eq!(engine.metrics().total_noop_coalesced_drops, 1);

    let _ = engine.execute_command(make_fader_cmd(4, "trk_1", 20, 500, 0, -500));
    let _ = engine.execute_command(make_fader_cmd(5, "trk_1", 20, 700, -500, -1200));
    let r6 = match engine.execute_command(make_fader_cmd(6, "trk_1", 20, 1200, -1200, -1800)) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        r6.outcome,
        CoalescingOutcome::OpenedNewEntry {
            entry_id: 3,
            break_reason: CoalescingBreakReason::WindowExpired,
        }
    );

    let r7 = match engine.execute_command(make_fader_cmd(7, "trk_1", 21, 1300, -1800, -2000)) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        r7.outcome,
        CoalescingOutcome::OpenedNewEntry {
            entry_id: 4,
            break_reason: CoalescingBreakReason::KeyMismatch,
        }
    );

    assert!(engine.seal_coalescing_window().is_ok());
    assert_eq!(engine.lifecycle_state(), JournalLifecycleState::Idle);

    let r8 = match engine.execute_command(make_fader_cmd(8, "trk_1", 21, 1350, -2000, -2200)) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        r8.outcome,
        CoalescingOutcome::OpenedNewEntry {
            entry_id: 5,
            break_reason: CoalescingBreakReason::PreviousEntrySealed,
        }
    );
    assert!(engine.verify_integrity().is_ok());
}

#[test]
fn test_coalescing_until_barrier_and_accumulate_delta() {
    let mut cfg = JournalConfig::default();
    cfg.checkpoint.auto_checkpoint_enabled = false;
    cfg.coalescing.max_continuous_span_ms = 20_000;

    let mut engine =
        match UndoRedoJournalEngine::with_initial_state(cfg, make_initial_mixer_state()) {
            Ok(e) => e,
            Err(_) => {
                assert!(false);
                return;
            }
        };

    let key = CoalescingKey::new(CommandDomain::AutomationCurve, "trk_1", "pan", 99);
    let c1 = JournalCommand::new(
        101,
        CommandDomain::AutomationCurve,
        100,
        "声像微调 1",
        vec![CommandDelta::new(
            "trk_1.pan",
            ParameterValue::NormalizedMicro(0),
            ParameterValue::NormalizedMicro(250_000),
        )],
    )
    .with_coalescing(CoalescingMode::SameKeyUntilBarrier, key.clone());

    let c2 = JournalCommand::new(
        102,
        CommandDomain::AutomationCurve,
        5000,
        "声像微调 2",
        vec![CommandDelta::new(
            "trk_1.pan",
            ParameterValue::NormalizedMicro(250_000),
            ParameterValue::NormalizedMicro(600_000),
        )],
    )
    .with_coalescing(CoalescingMode::SameKeyUntilBarrier, key.clone())
    .with_barrier_after(true);

    let c3 = JournalCommand::new(
        103,
        CommandDomain::AutomationCurve,
        5050,
        "声像微调 3",
        vec![CommandDelta::new(
            "trk_1.pan",
            ParameterValue::NormalizedMicro(600_000),
            ParameterValue::NormalizedMicro(800_000),
        )],
    )
    .with_coalescing(CoalescingMode::SameKeyUntilBarrier, key);

    assert!(engine.execute_command(c1).is_ok());
    let res2 = match engine.execute_command(c2) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        res2.outcome,
        CoalescingOutcome::MergedIntoExisting {
            entry_id: 1,
            merge_count: 2,
        }
    );
    assert_eq!(engine.lifecycle_state(), JournalLifecycleState::Idle);

    let res3 = match engine.execute_command(c3) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        res3.outcome,
        CoalescingOutcome::OpenedNewEntry {
            entry_id: 2,
            break_reason: CoalescingBreakReason::PreviousEntrySealed,
        }
    );

    let acc_key = CoalescingKey::new(CommandDomain::MidiNoteEdit, "clip_7", "transpose", 1);
    let a1 = JournalCommand::new(
        104,
        CommandDomain::MidiNoteEdit,
        5100,
        "移调 +2",
        vec![CommandDelta::new(
            "clip_7.transpose",
            ParameterValue::Absent,
            ParameterValue::ScalarMilli(2000),
        )],
    )
    .with_coalescing(CoalescingMode::AccumulateDelta, acc_key.clone());
    let a2 = JournalCommand::new(
        105,
        CommandDomain::MidiNoteEdit,
        5150,
        "移调 +3",
        vec![CommandDelta::new(
            "clip_7.transpose",
            ParameterValue::ScalarMilli(2000),
            ParameterValue::ScalarMilli(5000),
        )],
    )
    .with_coalescing(CoalescingMode::AccumulateDelta, acc_key);

    assert!(engine.execute_command(a1).is_ok());
    let res_a2 = match engine.execute_command(a2) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        res_a2.outcome,
        CoalescingOutcome::MergedIntoExisting {
            entry_id: 3,
            merge_count: 2,
        }
    );
    assert!(engine.undo(5200).is_ok());
    assert_eq!(engine.get_value("clip_7.transpose"), None);
    assert!(engine.redo(5250).is_ok());
    assert_eq!(
        engine.get_value("clip_7.transpose"),
        Some(&ParameterValue::ScalarMilli(5000))
    );
    assert!(engine.verify_integrity().is_ok());
}

#[test]
fn test_compound_transaction_nesting_savepoint_and_abort() {
    let mut cfg = JournalConfig::default();
    cfg.max_transaction_depth = 2;
    cfg.checkpoint.auto_checkpoint_enabled = false;

    let mut engine =
        match UndoRedoJournalEngine::with_initial_state(cfg, make_initial_mixer_state()) {
            Ok(e) => e,
            Err(_) => {
                assert!(false);
                return;
            }
        };

    let tx1 = match engine.begin_transaction("批量混音调整", CommandDomain::MixerParameter, 100)
    {
        Ok(id) => id,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(tx1, 1);
    assert_eq!(
        engine.lifecycle_state(),
        JournalLifecycleState::TransactionActive
    );

    let blocked_undo = engine.undo(110);
    assert!(blocked_undo.is_err());
    if let Err(err) = blocked_undo {
        assert_chinese_error(&err);
    }

    assert!(
        engine
            .execute_command(make_fader_cmd(1, "trk_1", 1, 120, 0, -2000))
            .is_ok()
    );
    assert!(engine.create_savepoint("sp_after_trk1").is_ok());

    let dup_sp = engine.create_savepoint("sp_after_trk1");
    assert!(dup_sp.is_err());
    if let Err(err) = dup_sp {
        assert_chinese_error(&err);
    }

    assert!(
        engine
            .execute_command(make_fader_cmd(2, "trk_1", 1, 130, -2000, -4000))
            .is_ok()
    );
    assert_eq!(
        engine.get_value("trk_1.gain_db"),
        Some(&ParameterValue::ScalarMilli(-4000))
    );

    let reverted = match engine.rollback_to_savepoint("sp_after_trk1") {
        Ok(n) => n,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(reverted, 1);
    assert_eq!(
        engine.get_value("trk_1.gain_db"),
        Some(&ParameterValue::ScalarMilli(-2000))
    );

    let tx2 = match engine.begin_transaction("子事务静音切换", CommandDomain::TrackRouting, 140)
    {
        Ok(id) => id,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(tx2, 2);

    let depth_err = engine.begin_transaction("超深嵌套事务", CommandDomain::TrackRouting, 145);
    assert!(depth_err.is_err());
    if let Err(err) = depth_err {
        assert_chinese_error(&err);
    }

    let mute_cmd = JournalCommand::new(
        3,
        CommandDomain::TrackRouting,
        150,
        "静音轨道 1",
        vec![CommandDelta::new(
            "trk_1.mute",
            ParameterValue::Toggle(false),
            ParameterValue::Toggle(true),
        )],
    );
    assert!(engine.execute_command(mute_cmd).is_ok());
    let sub_commit = match engine.commit_transaction(160) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(sub_commit.nesting_depth_after, 1);
    assert_eq!(sub_commit.committed_entry_id, None);

    assert!(
        engine
            .execute_command(make_fader_cmd(4, "trk_1", 1, 170, -2000, -3500))
            .is_ok()
    );

    let root_commit = match engine.commit_transaction(180) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(root_commit.nesting_depth_after, 0);
    assert_eq!(root_commit.committed_entry_id, Some(1));
    assert_eq!(root_commit.compacted_delta_count, 2);
    assert_eq!(engine.lifecycle_state(), JournalLifecycleState::Idle);
    assert_eq!(engine.undo_entries().len(), 1);

    assert!(engine.undo(200).is_ok());
    assert_eq!(
        engine.get_value("trk_1.gain_db"),
        Some(&ParameterValue::ScalarMilli(0))
    );
    assert_eq!(
        engine.get_value("trk_1.mute"),
        Some(&ParameterValue::Toggle(false))
    );

    assert!(
        engine
            .begin_transaction("待中止事务", CommandDomain::MixerParameter, 210)
            .is_ok()
    );
    assert!(
        engine
            .execute_command(make_fader_cmd(5, "trk_2", 2, 220, -6000, -1000))
            .is_ok()
    );
    let abort_rep = match engine.abort_transaction(230) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(abort_rep.rolled_back_deltas, 1);
    assert_eq!(
        engine.get_value("trk_2.gain_db"),
        Some(&ParameterValue::ScalarMilli(-6000))
    );
    assert_eq!(engine.lifecycle_state(), JournalLifecycleState::Idle);
    assert!(engine.verify_integrity().is_ok());
}

#[test]
fn test_memory_budget_eviction_and_pinned_protection() {
    let mut cfg = JournalConfig::default();
    cfg.checkpoint.auto_checkpoint_enabled = false;
    cfg.budget.max_total_bytes = 1200;
    cfg.budget.max_checkpoint_bytes = 400;
    cfg.budget.high_watermark_permille = 850;
    cfg.budget.low_watermark_permille = 600;
    cfg.budget.eviction_policy = EvictionPolicy::PreferUnpinnedThenLowPriority;

    let mut engine = match UndoRedoJournalEngine::new(cfg) {
        Ok(e) => e,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let pinned_cmd = JournalCommand::new(
        1,
        CommandDomain::TrackRouting,
        10,
        "关键路由锁定",
        vec![CommandDelta::new(
            "bus.master",
            ParameterValue::Absent,
            ParameterValue::TextLabel(String::from("MainOut")),
        )],
    )
    .with_pinned(true)
    .with_priority(95);
    assert!(engine.execute_command(pinned_cmd).is_ok());

    for idx in 2u64..=8u64 {
        let cmd = JournalCommand::new(
            idx,
            CommandDomain::MixerParameter,
            idx * 10,
            format!("低优先级调节 {idx}"),
            vec![CommandDelta::new(
                format!("k_{idx}"),
                ParameterValue::Absent,
                ParameterValue::ByteBlob(vec![7u8; 64]),
            )],
        )
        .with_priority(20);
        assert!(engine.execute_command(cmd).is_ok());
    }

    let has_pinned = engine.undo_entries().iter().any(|e| e.entry_id == 1);
    assert!(has_pinned);
    assert!(engine.metrics().total_memory_bytes <= 1200);
    assert!(engine.metrics().total_evictions > 0);
    assert!(engine.verify_integrity().is_ok());

    let oversized = JournalCommand::new(
        99,
        CommandDomain::PluginState,
        500,
        "超大插件状态块",
        vec![CommandDelta::new(
            "vst.blob",
            ParameterValue::Absent,
            ParameterValue::ByteBlob(vec![1u8; 2000]),
        )],
    );
    let oversized_res = engine.execute_command(oversized);
    assert!(oversized_res.is_err());
    if let Err(err) = oversized_res {
        assert_chinese_error(&err);
    }

    let mut pin_cfg = JournalConfig::default();
    pin_cfg.checkpoint.auto_checkpoint_enabled = false;
    pin_cfg.budget.max_total_bytes = 700;
    pin_cfg.budget.max_checkpoint_bytes = 200;
    let mut pin_engine = match UndoRedoJournalEngine::new(pin_cfg) {
        Ok(e) => e,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut overflow_hit = false;
    for idx in 1u64..=5u64 {
        let c = JournalCommand::new(
            idx,
            CommandDomain::PluginState,
            idx * 10,
            format!("固定快照 {idx}"),
            vec![CommandDelta::new(
                format!("p_{idx}"),
                ParameterValue::Absent,
                ParameterValue::ByteBlob(vec![9u8; 96]),
            )],
        )
        .with_pinned(true);
        if let Err(err) = pin_engine.execute_command(c) {
            assert_chinese_error(&err);
            overflow_hit = matches!(err, JournalError::PinnedBudgetOverflow { .. });
            break;
        }
    }
    assert!(overflow_hit);
}

#[test]
fn test_checkpoints_branch_invalidation_clean_point_and_checksum() {
    let mut cfg = JournalConfig::default();
    cfg.checkpoint.auto_checkpoint_enabled = true;
    cfg.checkpoint.auto_interval_entries = 2;
    cfg.checkpoint.auto_interval_ms = 0;

    let mut engine =
        match UndoRedoJournalEngine::with_initial_state(cfg, make_initial_mixer_state()) {
            Ok(e) => e,
            Err(_) => {
                assert!(false);
                return;
            }
        };

    assert!(!engine.is_dirty());
    let cp_init = match engine.create_checkpoint("初始工程基线", 10, true) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let c1 = JournalCommand::new(
        1,
        CommandDomain::TrackRouting,
        20,
        "修改推子 1",
        vec![CommandDelta::new(
            "trk_1.gain_db",
            ParameterValue::ScalarMilli(0),
            ParameterValue::ScalarMilli(-3000),
        )],
    );
    let c2 = JournalCommand::new(
        2,
        CommandDomain::TrackRouting,
        30,
        "修改推子 2",
        vec![CommandDelta::new(
            "trk_1.gain_db",
            ParameterValue::ScalarMilli(-3000),
            ParameterValue::ScalarMilli(-6000),
        )],
    );
    assert!(engine.execute_command(c1).is_ok());
    let r2 = match engine.execute_command(c2) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let auto_cp_id = match r2.auto_checkpoint_id {
        Some(id) => id,
        None => {
            assert!(false);
            return;
        }
    };
    assert!(engine.is_dirty());

    let restore_back = match engine.jump_to_checkpoint(cp_init.checkpoint_id, 40) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(restore_back.undone_entries, 2);
    assert_eq!(
        engine.get_value("trk_1.gain_db"),
        Some(&ParameterValue::ScalarMilli(0))
    );
    assert!(!engine.is_dirty());

    let restore_fwd = match engine.jump_to_checkpoint(auto_cp_id, 50) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(restore_fwd.redone_entries, 2);
    assert_eq!(
        engine.get_value("trk_1.gain_db"),
        Some(&ParameterValue::ScalarMilli(-6000))
    );

    assert!(engine.undo(60).is_ok());
    let c3 = JournalCommand::new(
        3,
        CommandDomain::TrackRouting,
        70,
        "分叉新编辑",
        vec![CommandDelta::new(
            "trk_1.gain_db",
            ParameterValue::ScalarMilli(-3000),
            ParameterValue::ScalarMilli(-1500),
        )],
    );
    let r3 = match engine.execute_command(c3) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(r3.cleared_redo_entries, 1);
    assert!(r3.invalidated_checkpoints.contains(&auto_cp_id));
    assert!(!engine.checkpoints().contains_key(&auto_cp_id));

    assert!(
        engine
            .corrupt_checkpoint_checksum_for_audit_test(cp_init.checkpoint_id, 0xdead_beef)
            .is_ok()
    );
    let corrupt_jump = engine.jump_to_checkpoint(cp_init.checkpoint_id, 80);
    assert!(corrupt_jump.is_err());
    if let Err(err) = corrupt_jump {
        assert_chinese_error(&err);
    }
    let integrity_err = engine.verify_integrity();
    assert!(integrity_err.is_err());
    if let Err(err) = integrity_err {
        assert_chinese_error(&err);
    }
}

#[test]
fn test_lifecycle_guards_readonly_timestamps_and_determinism() {
    let mut cfg = JournalConfig::default();
    cfg.checkpoint.auto_checkpoint_enabled = false;

    let mut e1 =
        match UndoRedoJournalEngine::with_initial_state(cfg.clone(), make_initial_mixer_state()) {
            Ok(e) => e,
            Err(_) => {
                assert!(false);
                return;
            }
        };
    let mut e2 = match UndoRedoJournalEngine::with_initial_state(cfg, make_initial_mixer_state()) {
        Ok(e) => e,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert!(
        e1.execute_command(make_fader_cmd(1, "trk_1", 1, 100, 0, -500))
            .is_ok()
    );
    assert!(
        e2.execute_command(make_fader_cmd(1, "trk_1", 1, 100, 0, -500))
            .is_ok()
    );
    assert_eq!(
        e1.compute_journal_fingerprint(),
        e2.compute_journal_fingerprint()
    );

    let ts_err = e1.execute_command(make_fader_cmd(2, "trk_1", 1, 50, -500, -900));
    assert!(ts_err.is_err());
    if let Err(err) = ts_err {
        assert_chinese_error(&err);
    }

    let dup_err = e1.execute_command(make_fader_cmd(1, "trk_1", 1, 150, -500, -900));
    assert!(dup_err.is_err());
    if let Err(err) = dup_err {
        assert_chinese_error(&err);
    }

    assert!(e1.seal_read_only(200).is_ok());
    assert_eq!(e1.lifecycle_state(), JournalLifecycleState::SealedReadOnly);
    let ro_err = e1.execute_command(make_fader_cmd(3, "trk_1", 1, 210, -500, -800));
    assert!(ro_err.is_err());
    if let Err(err) = ro_err {
        assert_chinese_error(&err);
    }
    assert!(e1.metrics().rejected_state_transitions >= 1);

    assert!(e1.reopen_from_read_only(220).is_ok());
    assert_eq!(e1.lifecycle_state(), JournalLifecycleState::Idle);
    assert!(e1.mark_saved_clean_point().is_ok());
    assert!(!e1.is_dirty());
    assert!(e1.verify_integrity().is_ok());
}
