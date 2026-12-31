#[allow(dead_code)]
#[path = "../src/macro_action_runner/mod.rs"]
mod macro_action_runner;

use macro_action_runner::{
    DEFAULT_MAX_LOG_ENTRIES, DEFAULT_MAX_STEPS, HARD_MAX_STEPS, MacroActionKind, MacroActionRunner,
    MacroRunnerError, MacroState, MacroStep, RunMode, RunnerConfig, RunnerPhase, StepOutcome,
    StepPhase,
};

fn make_runner(config: RunnerConfig) -> Result<MacroActionRunner, String> {
    MacroActionRunner::new(config).map_err(|err| format!("初始化宏动作执行器失败：{err}"))
}

fn run_ok(
    runner: &mut MacroActionRunner,
    state: &mut MacroState,
    steps: &[MacroStep],
) -> Result<macro_action_runner::RunSummary, String> {
    runner
        .run(state, steps)
        .map_err(|err| format!("宏动作执行器返回意外错误：{err}"))
}

fn set_step(id: &str, label: &str, key: &str, value: &str, reversible: bool) -> MacroStep {
    MacroStep::new(
        id,
        label,
        MacroActionKind::SetKey {
            key: key.to_owned(),
            value: value.to_owned(),
        },
        reversible,
    )
}

fn remove_step(id: &str, label: &str, key: &str, reversible: bool) -> MacroStep {
    MacroStep::new(
        id,
        label,
        MacroActionKind::RemoveKey {
            key: key.to_owned(),
        },
        reversible,
    )
}

fn copy_step(id: &str, label: &str, from_key: &str, to_key: &str, reversible: bool) -> MacroStep {
    MacroStep::new(
        id,
        label,
        MacroActionKind::CopyKey {
            from_key: from_key.to_owned(),
            to_key: to_key.to_owned(),
        },
        reversible,
    )
}

fn tag_step(id: &str, label: &str, key: &str, tag: &str, reversible: bool) -> MacroStep {
    MacroStep::new(
        id,
        label,
        MacroActionKind::AppendTag {
            key: key.to_owned(),
            tag: tag.to_owned(),
        },
        reversible,
    )
}

fn inc_step(id: &str, label: &str, key: &str, delta: i64, reversible: bool) -> MacroStep {
    MacroStep::new(
        id,
        label,
        MacroActionKind::IncrementCounter {
            key: key.to_owned(),
            delta,
        },
        reversible,
    )
}

fn assert_step(id: &str, label: &str, key: &str, required_value: &str) -> MacroStep {
    MacroStep::new(
        id,
        label,
        MacroActionKind::AssertEquals {
            key: key.to_owned(),
            required_value: required_value.to_owned(),
        },
        true,
    )
}

fn fail_step(id: &str, label: &str, reason: &str) -> MacroStep {
    MacroStep::new(
        id,
        label,
        MacroActionKind::FailInjected {
            reason: reason.to_owned(),
        },
        true,
    )
}

#[test]
fn step_limit_exact_boundary_succeeds_without_rollback() -> Result<(), String> {
    let mut state = MacroState::new();
    let steps = vec![
        set_step("s1", "设置速度", "bpm", "120", true),
        set_step("s2", "设置拍号", "meter", "4/4", true),
        inc_step("s3", "递增计数", "rev", 2, true),
    ];
    let config = RunnerConfig {
        max_steps: 3,
        ..RunnerConfig::default()
    };
    let mut runner = make_runner(config)?;
    let summary = run_ok(&mut runner, &mut state, &steps)?;

    assert_eq!(summary.final_phase, RunnerPhase::Completed);
    assert_eq!(summary.total_planned, 3);
    assert_eq!(summary.executed_steps, 3);
    assert_eq!(summary.rolled_back_steps, 0);
    assert_eq!(summary.skipped_steps, 0);
    assert_eq!(summary.failed_step_index, None);
    assert_eq!(summary.aborted_reason, None);
    assert_eq!(state.get("bpm"), Some("120"));
    assert_eq!(state.get("meter"), Some("4/4"));
    assert_eq!(state.get("rev"), Some("2"));
    Ok(())
}

#[test]
fn step_limit_exceeded_rolls_back_all_executed_steps_and_counts_skipped() -> Result<(), String> {
    let mut state = MacroState::new();
    state.set("bpm", "90");
    state.set("obsolete", "keep_me");
    let initial_state = state.clone();
    let initial_hash = state.state_hash();

    let steps = vec![
        set_step("s1", "修改速度", "bpm", "130", true),
        remove_step("s2", "移除旧键", "obsolete", true),
        copy_step("s3", "复制速度", "bpm", "bpm_copy", true),
        tag_step("s4", "追加标签", "tags", "master", true),
        set_step("s5", "越界触发点", "never_written", "1", true),
        set_step("s6", "后续跳过项一", "skip_a", "1", true),
        set_step("s7", "后续跳过项二", "skip_b", "1", true),
    ];
    let config = RunnerConfig {
        max_steps: 4,
        rollback_on_step_limit: true,
        ..RunnerConfig::default()
    };
    let mut runner = make_runner(config)?;
    let summary = run_ok(&mut runner, &mut state, &steps)?;

    assert_eq!(summary.final_phase, RunnerPhase::RolledBack);
    assert_eq!(summary.total_planned, 7);
    assert_eq!(summary.executed_steps, 4);
    assert_eq!(summary.rolled_back_steps, 4);
    assert_eq!(summary.rollback_failures, 0);
    assert_eq!(summary.skipped_steps, 2);
    assert_eq!(summary.failed_step_index, Some(4));
    assert_eq!(summary.initial_state_hash, initial_hash);
    assert_eq!(summary.final_state_hash, initial_hash);
    assert_eq!(state, initial_state);
    assert!(
        summary
            .aborted_reason
            .as_deref()
            .is_some_and(|text| text.contains("触发步进上限保护") && text.contains("上限为 4 步"))
    );

    let rollback_ids: Vec<&str> = summary
        .entries
        .iter()
        .filter(|entry| entry.phase == StepPhase::Rollback)
        .map(|entry| entry.action_id.as_str())
        .collect();
    assert_eq!(rollback_ids, vec!["s4", "s3", "s2", "s1"]);
    Ok(())
}

#[test]
fn step_limit_without_rollback_preserves_partial_mutations_and_fails() -> Result<(), String> {
    let mut state = MacroState::new();
    state.set("rev", "1");

    let steps = vec![
        inc_step("s1", "第一次递增", "rev", 1, true),
        inc_step("s2", "第二次递增", "rev", 5, true),
        inc_step("s3", "越界步骤", "rev", 10, true),
    ];
    let config = RunnerConfig {
        max_steps: 2,
        rollback_on_step_limit: false,
        ..RunnerConfig::default()
    };
    let mut runner = make_runner(config)?;
    let summary = run_ok(&mut runner, &mut state, &steps)?;

    assert_eq!(summary.final_phase, RunnerPhase::Failed);
    assert_eq!(summary.executed_steps, 2);
    assert_eq!(summary.rolled_back_steps, 0);
    assert_eq!(summary.rollback_failures, 0);
    assert_eq!(summary.skipped_steps, 0);
    assert_eq!(summary.failed_step_index, Some(2));
    assert_eq!(state.get("rev"), Some("7"));
    assert_ne!(summary.final_state_hash, summary.initial_state_hash);
    assert!(
        summary
            .entries
            .iter()
            .all(|entry| entry.phase != StepPhase::Rollback)
    );
    Ok(())
}

#[test]
fn reverse_undo_restores_chained_mutations_in_exact_lifo_order() -> Result<(), String> {
    let mut state = MacroState::new();
    state.set("gain", "0.0");
    state.set("tags", "vocal");
    state.set("legacy", "present");
    let initial_state = state.clone();
    let initial_hash = state.state_hash();

    let steps = vec![
        set_step("u1", "第一次改增益", "gain", "-1.5", true),
        set_step("u2", "第二次改增益", "gain", "-6.0", true),
        tag_step("u3", "追加去重标签", "tags", "vocal", true),
        tag_step("u4", "追加新标签", "tags", "comp", true),
        remove_step("u5", "删除已有键", "legacy", true),
        remove_step("u6", "删除不存在键", "ghost", true),
        copy_step("u7", "复制增益", "gain", "gain_backup", true),
        assert_step("u8", "校验复制值", "gain_backup", "-6.0"),
        inc_step("u9", "递增计数", "edits", 3, true),
        fail_step("u10", "注入失败", "下游总线过载"),
    ];
    let mut runner = make_runner(RunnerConfig::default())?;
    let summary = run_ok(&mut runner, &mut state, &steps)?;

    assert_eq!(summary.final_phase, RunnerPhase::RolledBack);
    assert_eq!(summary.executed_steps, 9);
    assert_eq!(summary.rolled_back_steps, 9);
    assert_eq!(summary.rollback_failures, 0);
    assert_eq!(summary.failed_step_index, Some(9));
    assert_eq!(state, initial_state);
    assert_eq!(summary.final_state_hash, initial_hash);

    let rollback_entries: Vec<(&str, usize, StepOutcome)> = summary
        .entries
        .iter()
        .filter(|entry| entry.phase == StepPhase::Rollback)
        .map(|entry| (entry.action_id.as_str(), entry.step_index, entry.outcome))
        .collect();
    assert_eq!(
        rollback_entries,
        vec![
            ("u9", 8, StepOutcome::RolledBack),
            ("u8", 7, StepOutcome::RolledBack),
            ("u7", 6, StepOutcome::RolledBack),
            ("u6", 5, StepOutcome::RolledBack),
            ("u5", 4, StepOutcome::RolledBack),
            ("u4", 3, StepOutcome::RolledBack),
            ("u3", 2, StepOutcome::RolledBack),
            ("u2", 1, StepOutcome::RolledBack),
            ("u1", 0, StepOutcome::RolledBack),
        ]
    );

    let rollback_chain: Vec<&macro_action_runner::RunLogEntry> = summary
        .entries
        .iter()
        .filter(|entry| entry.phase == StepPhase::Rollback)
        .collect();
    for pair in rollback_chain.windows(2) {
        assert_eq!(pair[0].state_hash_after, pair[1].state_hash_before);
    }
    assert_eq!(
        rollback_chain[rollback_chain.len() - 1].state_hash_after,
        initial_hash
    );
    Ok(())
}

#[test]
fn mixed_reversible_and_non_reversible_undo_continues_all_entries() -> Result<(), String> {
    let mut state = MacroState::new();
    state.set("a", "orig_a");
    state.set("b", "orig_b");
    state.set("c", "orig_c");

    let steps = vec![
        set_step("m1", "可逆改甲", "a", "new_a", true),
        set_step("m2", "不可逆改乙", "b", "locked_b", false),
        set_step("m3", "可逆改丙", "c", "new_c", true),
        fail_step("m4", "触发故障", ""),
    ];
    let mut runner = make_runner(RunnerConfig::default())?;
    let summary = run_ok(&mut runner, &mut state, &steps)?;

    assert_eq!(summary.final_phase, RunnerPhase::Failed);
    assert_eq!(summary.executed_steps, 3);
    assert_eq!(summary.rolled_back_steps, 2);
    assert_eq!(summary.rollback_failures, 1);
    assert_eq!(state.get("a"), Some("orig_a"));
    assert_eq!(state.get("b"), Some("locked_b"));
    assert_eq!(state.get("c"), Some("orig_c"));
    assert!(
        summary
            .aborted_reason
            .as_deref()
            .is_some_and(|text| text.contains("触发注入失败"))
    );

    let outcomes: Vec<(&str, StepOutcome)> = summary
        .entries
        .iter()
        .filter(|entry| entry.phase == StepPhase::Rollback)
        .map(|entry| (entry.action_id.as_str(), entry.outcome))
        .collect();
    assert_eq!(
        outcomes,
        vec![
            ("m3", StepOutcome::RolledBack),
            ("m2", StepOutcome::RollbackFailed),
            ("m1", StepOutcome::RolledBack),
        ]
    );
    Ok(())
}

#[test]
fn failure_without_rollback_flag_keeps_state_and_skips_undo() -> Result<(), String> {
    let mut state = MacroState::new();
    let steps = vec![
        set_step("f1", "写入参数", "mode", "analog", true),
        copy_step("f2", "复制不存在源键", "missing_src", "dst", true),
        set_step("f3", "跳过项", "after", "1", true),
    ];
    let config = RunnerConfig {
        rollback_on_failure: false,
        ..RunnerConfig::default()
    };
    let mut runner = make_runner(config)?;
    let summary = run_ok(&mut runner, &mut state, &steps)?;

    assert_eq!(summary.final_phase, RunnerPhase::Failed);
    assert_eq!(summary.executed_steps, 1);
    assert_eq!(summary.rolled_back_steps, 0);
    assert_eq!(summary.skipped_steps, 1);
    assert_eq!(summary.failed_step_index, Some(1));
    assert_eq!(state.get("mode"), Some("analog"));
    assert_eq!(state.get("dst"), None);
    assert!(
        summary
            .aborted_reason
            .as_deref()
            .is_some_and(|text| text.contains("源键「missing_src」不存在"))
    );
    Ok(())
}

#[test]
fn dry_run_has_no_side_effects_across_success_failure_and_step_limit() -> Result<(), String> {
    let mut live_state = MacroState::new();
    live_state.set("bpm", "124");
    live_state.set("tags", "init");
    let snapshot = live_state.clone();
    let initial_hash = live_state.state_hash();

    let happy_steps = vec![
        set_step("d1", "改速度", "bpm", "140", true),
        tag_step("d2", "加标签", "tags", "live", true),
        copy_step("d3", "复制", "bpm", "bpm_dup", true),
        assert_step("d4", "断言", "bpm_dup", "140"),
    ];
    let dry_cfg = RunnerConfig {
        mode: RunMode::DryRun,
        ..RunnerConfig::default()
    };
    let mut runner = make_runner(dry_cfg)?;
    let ok_summary = run_ok(&mut runner, &mut live_state, &happy_steps)?;
    assert_eq!(ok_summary.final_phase, RunnerPhase::DryRunCompleted);
    assert_eq!(ok_summary.executed_steps, 0);
    assert_eq!(ok_summary.simulated_steps, 4);
    assert_eq!(ok_summary.rolled_back_steps, 0);
    assert_eq!(ok_summary.final_state_hash, initial_hash);
    assert_eq!(live_state, snapshot);
    assert_ne!(
        ok_summary.entries[0].state_hash_before,
        ok_summary.entries[0].state_hash_after
    );

    runner.reset();
    let fail_steps = vec![
        set_step("df1", "写入", "temp", "yes", true),
        assert_step("df2", "断言失败", "temp", "no"),
        set_step("df3", "跳过", "never", "1", true),
    ];
    let fail_summary = run_ok(&mut runner, &mut live_state, &fail_steps)?;
    assert_eq!(fail_summary.final_phase, RunnerPhase::Failed);
    assert_eq!(fail_summary.executed_steps, 0);
    assert_eq!(fail_summary.simulated_steps, 1);
    assert_eq!(fail_summary.skipped_steps, 1);
    assert_eq!(fail_summary.rolled_back_steps, 0);
    assert_eq!(fail_summary.final_state_hash, initial_hash);
    assert_eq!(live_state, snapshot);
    assert!(
        fail_summary
            .entries
            .iter()
            .all(|entry| entry.phase == StepPhase::DryRun)
    );

    let limit_cfg = RunnerConfig {
        max_steps: 1,
        mode: RunMode::DryRun,
        rollback_on_step_limit: true,
        ..RunnerConfig::default()
    };
    let mut limit_runner = make_runner(limit_cfg)?;
    let limit_summary = run_ok(&mut limit_runner, &mut live_state, &happy_steps)?;
    assert_eq!(limit_summary.final_phase, RunnerPhase::Failed);
    assert_eq!(limit_summary.executed_steps, 0);
    assert_eq!(limit_summary.simulated_steps, 1);
    assert_eq!(limit_summary.rolled_back_steps, 0);
    assert_eq!(limit_summary.skipped_steps, 2);
    assert_eq!(limit_summary.failed_step_index, Some(1));
    assert_eq!(limit_summary.final_state_hash, initial_hash);
    assert_eq!(live_state, snapshot);
    Ok(())
}

#[test]
fn log_checksum_and_state_hash_are_deterministic_and_sensitive_to_changes() -> Result<(), String> {
    let mut state_a = MacroState::new();
    state_a.set("z_key", "1");
    state_a.set("a_key", "2");
    state_a.set("m_key", "3");

    let mut state_b = MacroState::new();
    state_b.set("a_key", "2");
    state_b.set("m_key", "3");
    state_b.set("z_key", "1");

    assert_eq!(state_a.state_hash(), state_b.state_hash());
    assert_eq!(state_a.hex_hash(), state_b.hex_hash());
    assert_eq!(state_a.hex_hash().len(), 16);

    let steps = vec![
        set_step("c1", "设键值", "a_key", "20", true),
        tag_step("c2", "加标签", "tags", "stereo", true),
        inc_step("c3", "计数", "cnt", 4, true),
    ];

    let mut r1 = make_runner(RunnerConfig::default())?;
    let mut r2 = make_runner(RunnerConfig::default())?;
    let s1 = run_ok(&mut r1, &mut state_a, &steps)?;
    let s2 = run_ok(&mut r2, &mut state_b, &steps)?;

    assert_eq!(s1.log_checksum, s2.log_checksum);
    assert_eq!(s1.log_hex_checksum, s2.log_hex_checksum);
    assert_eq!(s1.log_hex_checksum, format!("{:016x}", s1.log_checksum));
    assert_eq!(s1.entries, s2.entries);
    for (idx, entry) in s1.entries.iter().enumerate() {
        assert_eq!(entry.seq, idx);
    }

    let mut state_dry = MacroState::new();
    state_dry.set("a_key", "2");
    state_dry.set("m_key", "3");
    state_dry.set("z_key", "1");
    let mut r_dry = make_runner(RunnerConfig {
        mode: RunMode::DryRun,
        ..RunnerConfig::default()
    })?;
    let s_dry = run_ok(&mut r_dry, &mut state_dry, &steps)?;
    assert_ne!(s_dry.log_checksum, s1.log_checksum);

    let mut state_alt = MacroState::new();
    state_alt.set("a_key", "2");
    state_alt.set("m_key", "3");
    state_alt.set("z_key", "1");
    let alt_steps = vec![
        set_step("c1", "设键值", "a_key", "21", true),
        tag_step("c2", "加标签", "tags", "stereo", true),
        inc_step("c3", "计数", "cnt", 4, true),
    ];
    let mut r_alt = make_runner(RunnerConfig::default())?;
    let s_alt = run_ok(&mut r_alt, &mut state_alt, &alt_steps)?;
    assert_ne!(s_alt.log_checksum, s1.log_checksum);

    let compact = s1.format_compact_zh();
    assert!(compact.contains("状态：已完成"));
    assert!(compact.contains("模式：实际执行"));
    assert!(compact.contains(&s1.log_hex_checksum));
    Ok(())
}

#[test]
fn counter_errors_log_capacity_and_validation_edges_work() -> Result<(), String> {
    assert_eq!(DEFAULT_MAX_STEPS, 128);
    assert_eq!(HARD_MAX_STEPS, 4_096);
    assert_eq!(DEFAULT_MAX_LOG_ENTRIES, 8_192);

    assert_eq!(
        MacroActionRunner::new(RunnerConfig {
            max_log_entries: 0,
            ..RunnerConfig::default()
        })
        .err(),
        Some(MacroRunnerError::InvalidMaxLogEntries { limit: 0 })
    );

    assert_eq!(
        MacroActionRunner::new(RunnerConfig {
            max_steps: HARD_MAX_STEPS + 1,
            ..RunnerConfig::default()
        })
        .err(),
        Some(MacroRunnerError::InvalidMaxSteps {
            limit: HARD_MAX_STEPS + 1,
            hard_cap: HARD_MAX_STEPS,
        })
    );

    let mut state = MacroState::new();
    let mut cap_runner = make_runner(RunnerConfig {
        max_log_entries: 1,
        ..RunnerConfig::default()
    })?;
    let two_steps = vec![
        set_step("l1", "第一步", "k1", "1", true),
        set_step("l2", "第二步", "k2", "2", true),
    ];
    assert_eq!(
        cap_runner.run(&mut state, &two_steps).err(),
        Some(MacroRunnerError::LogCapacityExceeded { limit: 1 })
    );

    let mut val_runner = make_runner(RunnerConfig::default())?;
    let mut empty_state = MacroState::new();
    assert_eq!(
        val_runner
            .run(&mut empty_state, &[set_step("v1", " ", "k", "v", true)])
            .err(),
        Some(MacroRunnerError::EmptyActionLabel { step_index: 0 })
    );
    assert_eq!(val_runner.phase(), RunnerPhase::Failed);
    assert_eq!(
        val_runner.run(&mut empty_state, &[]).err(),
        Some(MacroRunnerError::RunnerNotIdle {
            current: "已失败"
        })
    );
    val_runner.reset();
    assert_eq!(
        val_runner
            .run(
                &mut empty_state,
                &[copy_step("v2", "空源键", "", "dst", true)]
            )
            .err(),
        Some(MacroRunnerError::EmptyKey { step_index: 0 })
    );
    val_runner.reset();
    assert_eq!(
        val_runner
            .run(
                &mut empty_state,
                &[tag_step("v3", "空标签", "tags", "  ", true)]
            )
            .err(),
        Some(MacroRunnerError::EmptyTag { step_index: 0 })
    );
    val_runner.reset();
    let empty_summary = run_ok(&mut val_runner, &mut empty_state, &[])?;
    assert_eq!(empty_summary.final_phase, RunnerPhase::Completed);
    assert_eq!(empty_summary.total_planned, 0);
    assert_eq!(empty_summary.executed_steps, 0);
    assert!(empty_summary.entries.is_empty());

    let mut bad_num_state = MacroState::new();
    bad_num_state.set("n", "not_int");
    val_runner.reset();
    let parse_summary = run_ok(
        &mut val_runner,
        &mut bad_num_state,
        &[inc_step("n1", "非法整数递增", "n", 1, true)],
    )?;
    assert_eq!(parse_summary.final_phase, RunnerPhase::RolledBack);
    assert!(
        parse_summary
            .aborted_reason
            .as_deref()
            .is_some_and(|text| text.contains("不是合法整数"))
    );

    let mut ovf_state = MacroState::new();
    ovf_state.set("n", &i64::MAX.to_string());
    val_runner.reset();
    let ovf_summary = run_ok(
        &mut val_runner,
        &mut ovf_state,
        &[inc_step("n2", "溢出递增", "n", 1, true)],
    )?;
    assert_eq!(ovf_summary.final_phase, RunnerPhase::RolledBack);
    assert!(
        ovf_summary
            .aborted_reason
            .as_deref()
            .is_some_and(|text| text.contains("整数计数溢出"))
    );
    Ok(())
}
