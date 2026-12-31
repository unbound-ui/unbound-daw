use super::{
    HARD_MAX_STEPS, MacroActionKind, MacroActionRunner, MacroRunnerError, MacroState, MacroStep,
    RunMode, RunnerConfig, RunnerPhase, StepOutcome, StepPhase,
};

fn build_happy_path_steps() -> Vec<MacroStep> {
    vec![
        MacroStep::new(
            "macro.tempo",
            "设置工程速度",
            MacroActionKind::SetKey {
                key: "project.bpm".to_owned(),
                value: "128".to_owned(),
            },
            true,
        ),
        MacroStep::new(
            "macro.copy_bpm",
            "复制速度快照",
            MacroActionKind::CopyKey {
                from_key: "project.bpm".to_owned(),
                to_key: "snapshot.bpm".to_owned(),
            },
            true,
        ),
        MacroStep::new(
            "macro.tag",
            "添加标签",
            MacroActionKind::AppendTag {
                key: "project.tags".to_owned(),
                tag: "母带".to_owned(),
            },
            true,
        ),
        MacroStep::new(
            "macro.counter",
            "递增修订计数",
            MacroActionKind::IncrementCounter {
                key: "project.rev".to_owned(),
                delta: 1,
            },
            true,
        ),
        MacroStep::new(
            "macro.assert",
            "校验快照速度",
            MacroActionKind::AssertEquals {
                key: "snapshot.bpm".to_owned(),
                required_value: "128".to_owned(),
            },
            true,
        ),
    ]
}

#[test]
fn execute_happy_path_is_deterministic() -> Result<(), Box<dyn std::error::Error>> {
    let steps = build_happy_path_steps();
    let mut state_a = MacroState::new();
    let mut state_b = MacroState::new();
    state_a.set("project.rev", "4");
    state_b.set("project.rev", "4");

    let mut runner_a = MacroActionRunner::new(RunnerConfig::default())?;
    let mut runner_b = MacroActionRunner::new(RunnerConfig::default())?;

    let summary_a = runner_a.run(&mut state_a, &steps)?;
    let summary_b = runner_b.run(&mut state_b, &steps)?;

    assert_eq!(summary_a.final_phase, RunnerPhase::Completed);
    assert_eq!(summary_a.executed_steps, 5);
    assert_eq!(summary_a.simulated_steps, 0);
    assert_eq!(summary_a.rolled_back_steps, 0);
    assert_eq!(summary_a.skipped_steps, 0);
    assert_eq!(state_a.get("project.bpm"), Some("128"));
    assert_eq!(state_a.get("snapshot.bpm"), Some("128"));
    assert_eq!(state_a.get("project.tags"), Some("母带"));
    assert_eq!(state_a.get("project.rev"), Some("5"));
    assert_eq!(summary_a.log_checksum, summary_b.log_checksum);
    assert_eq!(summary_a.log_hex_checksum, summary_b.log_hex_checksum);
    assert_eq!(summary_a.final_state_hash, summary_b.final_state_hash);
    assert_eq!(summary_a.log_hex_checksum.len(), 16);
    assert!(summary_a.format_compact_zh().contains("状态：已完成"));
    Ok(())
}

#[test]
fn failure_triggers_reverse_rollback_to_initial_state() -> Result<(), Box<dyn std::error::Error>> {
    let mut state = MacroState::new();
    state.set("track.gain", "0.0");
    let initial_hash = state.state_hash();

    let steps = vec![
        MacroStep::new(
            "m1",
            "调整增益",
            MacroActionKind::SetKey {
                key: "track.gain".to_owned(),
                value: "-3.5".to_owned(),
            },
            true,
        ),
        MacroStep::new(
            "m2",
            "新建标记",
            MacroActionKind::SetKey {
                key: "track.flag".to_owned(),
                value: "solo".to_owned(),
            },
            true,
        ),
        MacroStep::new(
            "m3",
            "模拟故障",
            MacroActionKind::FailInjected {
                reason: "DSP 管线忙".to_owned(),
            },
            true,
        ),
        MacroStep::new(
            "m4",
            "不会执行",
            MacroActionKind::SetKey {
                key: "track.after".to_owned(),
                value: "1".to_owned(),
            },
            true,
        ),
    ];

    let mut runner = MacroActionRunner::new(RunnerConfig::default())?;
    let summary = runner.run(&mut state, &steps)?;

    assert_eq!(summary.final_phase, RunnerPhase::RolledBack);
    assert_eq!(summary.executed_steps, 2);
    assert_eq!(summary.rolled_back_steps, 2);
    assert_eq!(summary.rollback_failures, 0);
    assert_eq!(summary.skipped_steps, 1);
    assert_eq!(summary.failed_step_index, Some(2));
    assert_eq!(state.get("track.gain"), Some("0.0"));
    assert_eq!(state.get("track.flag"), None);
    assert_eq!(state.get("track.after"), None);
    assert_eq!(summary.final_state_hash, initial_hash);
    assert!(summary.entries.iter().any(
        |entry| entry.phase == StepPhase::Rollback && entry.outcome == StepOutcome::RolledBack
    ));
    Ok(())
}

#[test]
fn non_reversible_step_reports_rollback_failure() -> Result<(), Box<dyn std::error::Error>> {
    let mut state = MacroState::new();
    let steps = vec![
        MacroStep::new(
            "m1",
            "写入不可逆参数",
            MacroActionKind::SetKey {
                key: "export.stamp".to_owned(),
                value: "locked".to_owned(),
            },
            false,
        ),
        MacroStep::new(
            "m2",
            "断言失败",
            MacroActionKind::AssertEquals {
                key: "export.stamp".to_owned(),
                required_value: "other".to_owned(),
            },
            true,
        ),
    ];

    let mut runner = MacroActionRunner::new(RunnerConfig::default())?;
    let summary = runner.run(&mut state, &steps)?;

    assert_eq!(summary.final_phase, RunnerPhase::Failed);
    assert_eq!(summary.rollback_failures, 1);
    assert_eq!(summary.rolled_back_steps, 0);
    assert_eq!(state.get("export.stamp"), Some("locked"));
    assert!(
        summary
            .entries
            .iter()
            .any(|entry| entry.outcome == StepOutcome::RollbackFailed)
    );
    Ok(())
}

#[test]
fn step_limit_protection_aborts_and_rolls_back() -> Result<(), Box<dyn std::error::Error>> {
    let mut state = MacroState::new();
    state.set("counter", "10");
    let initial_hash = state.state_hash();

    let steps = vec![
        MacroStep::new(
            "s1",
            "递增一",
            MacroActionKind::IncrementCounter {
                key: "counter".to_owned(),
                delta: 1,
            },
            true,
        ),
        MacroStep::new(
            "s2",
            "递增二",
            MacroActionKind::IncrementCounter {
                key: "counter".to_owned(),
                delta: 2,
            },
            true,
        ),
        MacroStep::new(
            "s3",
            "越界步进",
            MacroActionKind::IncrementCounter {
                key: "counter".to_owned(),
                delta: 3,
            },
            true,
        ),
    ];

    let config = RunnerConfig {
        max_steps: 2,
        mode: RunMode::Execute,
        rollback_on_failure: true,
        rollback_on_step_limit: true,
        max_log_entries: 64,
    };
    let mut runner = MacroActionRunner::new(config)?;
    let summary = runner.run(&mut state, &steps)?;

    assert_eq!(summary.final_phase, RunnerPhase::RolledBack);
    assert_eq!(summary.executed_steps, 2);
    assert_eq!(summary.rolled_back_steps, 2);
    assert_eq!(summary.failed_step_index, Some(2));
    assert_eq!(state.get("counter"), Some("10"));
    assert_eq!(summary.final_state_hash, initial_hash);
    assert!(
        summary
            .aborted_reason
            .as_deref()
            .is_some_and(|text| text.contains("触发步进上限保护"))
    );
    Ok(())
}

#[test]
fn dry_run_mode_never_mutates_live_state() -> Result<(), Box<dyn std::error::Error>> {
    let mut state = MacroState::new();
    state.set("project.bpm", "120");
    let initial_hash = state.state_hash();

    let steps = build_happy_path_steps();
    let config = RunnerConfig {
        mode: RunMode::DryRun,
        ..RunnerConfig::default()
    };
    let mut runner = MacroActionRunner::new(config)?;
    let summary = runner.run(&mut state, &steps)?;

    assert_eq!(summary.final_phase, RunnerPhase::DryRunCompleted);
    assert_eq!(summary.mode, RunMode::DryRun);
    assert_eq!(summary.executed_steps, 0);
    assert_eq!(summary.simulated_steps, 5);
    assert_eq!(state.get("project.bpm"), Some("120"));
    assert_eq!(state.get("snapshot.bpm"), None);
    assert_eq!(summary.final_state_hash, initial_hash);
    assert!(
        summary.entries.iter().all(
            |entry| entry.phase == StepPhase::DryRun && entry.outcome == StepOutcome::Simulated
        )
    );
    Ok(())
}

#[test]
fn invalid_config_and_validation_errors_are_chinese() -> Result<(), Box<dyn std::error::Error>> {
    let bad_steps_cfg = RunnerConfig {
        max_steps: 0,
        ..RunnerConfig::default()
    };
    assert_eq!(
        MacroActionRunner::new(bad_steps_cfg).err(),
        Some(MacroRunnerError::InvalidMaxSteps {
            limit: 0,
            hard_cap: HARD_MAX_STEPS,
        })
    );

    let too_many_cfg = RunnerConfig {
        max_steps: HARD_MAX_STEPS + 1,
        ..RunnerConfig::default()
    };
    assert!(
        MacroActionRunner::new(too_many_cfg)
            .err()
            .is_some_and(|err| err.to_string().contains("步进上限配置无效"))
    );

    let mut state = MacroState::new();
    let mut runner = MacroActionRunner::new(RunnerConfig::default())?;
    let invalid_steps = vec![MacroStep::new(
        " ",
        "空编号",
        MacroActionKind::RemoveKey {
            key: "k".to_owned(),
        },
        true,
    )];
    let err = runner.run(&mut state, &invalid_steps).err();
    assert_eq!(err, Some(MacroRunnerError::EmptyActionId { step_index: 0 }));
    assert!(
        err.as_ref()
            .is_some_and(|item| item.to_string().contains("动作编号不能为空"))
    );
    Ok(())
}

#[test]
fn runner_requires_reset_before_reuse() -> Result<(), Box<dyn std::error::Error>> {
    let mut state = MacroState::new();
    let mut runner = MacroActionRunner::new(RunnerConfig::default())?;
    let steps = vec![MacroStep::new(
        "m1",
        "设置值",
        MacroActionKind::SetKey {
            key: "a".to_owned(),
            value: "1".to_owned(),
        },
        true,
    )];
    assert!(runner.run(&mut state, &steps).is_ok());
    assert_eq!(runner.phase(), RunnerPhase::Completed);
    let second = runner.run(&mut state, &steps).err();
    assert_eq!(
        second,
        Some(MacroRunnerError::RunnerNotIdle {
            current: "已完成"
        })
    );
    runner.reset();
    assert_eq!(runner.phase(), RunnerPhase::Idle);
    assert!(runner.run(&mut state, &steps).is_ok());
    Ok(())
}
