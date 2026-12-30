use std::collections::BTreeMap;

use serde_json::json;

use super::engine::{
    AutoApproveAllGate, CopilotWorkflowEngine, DeterministicMockExecutor, ScriptedConfirmationGate,
    StepConfirmationDecision, StrictPolicyGate, TrackContextSnapshot, WorkflowExecutionStatus,
    WorkflowProjectContext,
};
use super::error::CopilotWorkflowError;
use super::eval_bench::{default_daw_eval_cases, run_offline_eval_bench};
use super::plan::{
    ConfirmationPolicy, CopilotWorkflowPlan, MAX_WORKFLOW_STEPS, WorkflowPrecondition,
    WorkflowRiskLevel, WorkflowStep,
};
use super::schema::{SchemaViolationKind, ToolSchemaRegistry};

fn ensure(cond: bool, msg: &str) -> Result<(), String> {
    if cond { Ok(()) } else { Err(msg.to_string()) }
}

fn sample_context() -> WorkflowProjectContext {
    WorkflowProjectContext::new(5, 120.0, -1.2)
        .with_track(TrackContextSnapshot::new("trk_kick", "底鼓").with_gain_db(-1.0))
        .with_track(TrackContextSnapshot::new("trk_bass", "贝斯").with_gain_db(-2.0))
        .with_track(TrackContextSnapshot::new("trk_vocal", "主唱"))
        .with_track(TrackContextSnapshot::new("trk_frozen", "冻结音轨").with_frozen(true))
}

#[test]
fn test_plan_structure_rejects_empty_plan_id() -> Result<(), String> {
    let plan =
        CopilotWorkflowPlan::new("   ", "空计划测试", ConfirmationPolicy::AutoApproveReadOnly)
            .with_step(WorkflowStep::new(
                "s1",
                "体检",
                "daw_copilot_mix_diagnose",
                json!({}),
                WorkflowRiskLevel::ReadOnly,
            ));
    ensure(
        matches!(
            plan.validate_structure(),
            Err(CopilotWorkflowError::EmptyPlanId)
        ),
        "空白 plan_id 应被拒绝",
    )
}

#[test]
fn test_plan_structure_rejects_empty_steps() -> Result<(), String> {
    let plan = CopilotWorkflowPlan::new(
        "p_empty",
        "无步骤测试",
        ConfirmationPolicy::AutoApproveReadOnly,
    );
    ensure(
        matches!(
            plan.validate_structure(),
            Err(CopilotWorkflowError::EmptySteps)
        ),
        "空步骤列表应被拒绝",
    )
}

#[test]
fn test_plan_structure_rejects_too_many_steps() -> Result<(), String> {
    let mut plan = CopilotWorkflowPlan::new(
        "p_many",
        "超限步骤",
        ConfirmationPolicy::AutoApproveReadOnly,
    );
    for idx in 0..=MAX_WORKFLOW_STEPS {
        plan = plan.with_step(WorkflowStep::new(
            &format!("s_{idx}"),
            "体检",
            "daw_copilot_mix_diagnose",
            json!({}),
            WorkflowRiskLevel::ReadOnly,
        ));
    }
    ensure(
        matches!(
            plan.validate_structure(),
            Err(CopilotWorkflowError::TooManySteps { .. })
        ),
        "超过最大步骤数应被拒绝",
    )
}

#[test]
fn test_plan_structure_rejects_duplicate_step_ids() -> Result<(), String> {
    let plan =
        CopilotWorkflowPlan::new("p_dup", "重复步骤", ConfirmationPolicy::AutoApproveReadOnly)
            .with_step(WorkflowStep::new(
                "s1",
                "步骤1",
                "daw_copilot_mix_diagnose",
                json!({}),
                WorkflowRiskLevel::ReadOnly,
            ))
            .with_step(WorkflowStep::new(
                "s1",
                "步骤2",
                "daw_render_telemetry",
                json!({}),
                WorkflowRiskLevel::ReadOnly,
            ));
    ensure(
        matches!(
            plan.validate_structure(),
            Err(CopilotWorkflowError::DuplicateStepId { .. })
        ),
        "重复 step_id 应被拒绝",
    )
}

#[test]
fn test_plan_structure_rejects_cyclic_dependency() -> Result<(), String> {
    let plan =
        CopilotWorkflowPlan::new("p_cyc", "循环依赖", ConfirmationPolicy::AutoApproveReadOnly)
            .with_step(
                WorkflowStep::new(
                    "s1",
                    "步骤1",
                    "daw_copilot_mix_diagnose",
                    json!({}),
                    WorkflowRiskLevel::ReadOnly,
                )
                .with_dependency("s2"),
            )
            .with_step(
                WorkflowStep::new(
                    "s2",
                    "步骤2",
                    "daw_render_telemetry",
                    json!({}),
                    WorkflowRiskLevel::ReadOnly,
                )
                .with_dependency("s1"),
            );
    ensure(
        matches!(
            plan.validate_structure(),
            Err(CopilotWorkflowError::CyclicDependency { .. })
        ),
        "循环依赖应被拒绝",
    )
}

#[test]
fn test_plan_topological_order_respects_dependencies() -> Result<(), String> {
    let plan = CopilotWorkflowPlan::new(
        "p_dag",
        "拓扑排序",
        ConfirmationPolicy::ConfirmDestructiveOnly,
    )
    .with_step(
        WorkflowStep::new(
            "s3_final",
            "最后步骤",
            "daw_render_telemetry",
            json!({}),
            WorkflowRiskLevel::ReadOnly,
        )
        .with_dependency("s2_mid"),
    )
    .with_step(
        WorkflowStep::new(
            "s2_mid",
            "中间步骤",
            "daw_set_track_gain",
            json!({"track_id": "trk_bass", "gain_db": -3.0}),
            WorkflowRiskLevel::Mutating,
        )
        .with_dependency("s1_first"),
    )
    .with_step(WorkflowStep::new(
        "s1_first",
        "首步骤",
        "daw_copilot_mix_diagnose",
        json!({}),
        WorkflowRiskLevel::ReadOnly,
    ));

    let order = plan
        .topological_order()
        .map_err(|e| format!("拓扑排序失败：{e}"))?;
    let ids: Vec<&str> = order
        .iter()
        .map(|&i| plan.steps[i].step_id.as_str())
        .collect();
    ensure(
        ids == vec!["s1_first", "s2_mid", "s3_final"],
        "拓扑排序顺序必须满足依赖前置关系",
    )
}

#[test]
fn test_schema_validator_rejects_unknown_fields_and_out_of_range() -> Result<(), String> {
    let registry = ToolSchemaRegistry::default_daw_registry();
    let bad_args = json!({
        "track_id": "trk_kick",
        "gain_db": 24.5,
        "injected_field": "malicious"
    });
    let result = registry.validate("daw_set_track_gain", &bad_args);
    let Err(violations) = result else {
        return Err("非法参数必须触发 Schema 校验失败".to_string());
    };
    let has_unknown = violations
        .iter()
        .any(|v| v.kind == SchemaViolationKind::UnknownField);
    let has_range = violations
        .iter()
        .any(|v| v.kind == SchemaViolationKind::OutOfRange);
    ensure(has_unknown && has_range, "应同时报告未知字段与超界错误")
}

#[test]
fn test_schema_validator_rejects_invalid_enum_and_missing_required() -> Result<(), String> {
    let registry = ToolSchemaRegistry::default_daw_registry();
    let bad_args = json!({
        "style": "hyper_dubstep_unknown",
        "bars": 8
    });
    let result = registry.validate("daw_copilot_accomp_propose", &bad_args);
    let Err(violations) = result else {
        return Err("缺少必填字段与非法枚举应被拦截".to_string());
    };
    let has_enum = violations
        .iter()
        .any(|v| v.kind == SchemaViolationKind::InvalidEnumValue);
    let has_missing = violations
        .iter()
        .any(|v| v.kind == SchemaViolationKind::MissingRequiredField);
    ensure(has_enum && has_missing, "应报告枚举非法与必填字段缺失")
}

#[test]
fn test_schema_validator_rejects_non_object_root() -> Result<(), String> {
    let registry = ToolSchemaRegistry::default_daw_registry();
    let result = registry.validate("daw_set_tempo", &json!([120.0]));
    let Err(violations) = result else {
        return Err("非对象 JSON 根节点必须被拦截".to_string());
    };
    ensure(
        violations
            .iter()
            .any(|v| v.kind == SchemaViolationKind::NotAnObject),
        "应报告 NotAnObject 违规",
    )
}

#[test]
fn test_dry_run_preview_does_not_mutate_live_context() -> Result<(), String> {
    let engine = CopilotWorkflowEngine::default();
    let ctx = sample_context();
    let plan = CopilotWorkflowPlan::new(
        "p_dry",
        "Dry-Run 预览验证",
        ConfirmationPolicy::ConfirmDestructiveOnly,
    )
    .with_expected_revision(5)
    .with_step(WorkflowStep::new(
        "s1",
        "调整贝斯增益",
        "daw_set_track_gain",
        json!({"track_id": "trk_bass", "gain_db": -4.0}),
        WorkflowRiskLevel::Mutating,
    ))
    .with_step(
        WorkflowStep::new(
            "s2",
            "调整贝斯声像",
            "daw_set_track_pan",
            json!({"track_id": "trk_bass", "pan": 0.0}),
            WorkflowRiskLevel::Mutating,
        )
        .with_dependency("s1"),
    );

    let preview = engine
        .dry_run(&plan, &ctx, &StrictPolicyGate)
        .map_err(|e| format!("Dry-Run 失败：{e}"))?;
    ensure(preview.can_execute_immediately, "预期可直接执行")?;
    ensure(preview.step_previews.len() == 2, "预览应包含 2 个步骤")?;
    ensure(ctx.revision == 5, "Dry-Run 不可修改真实上下文修订号")?;
    let bass = ctx
        .tracks
        .get("trk_bass")
        .ok_or_else(|| "缺失贝斯音轨".to_string())?;
    ensure(
        (bass.gain_db - (-2.0)).abs() < 1e-9,
        "Dry-Run 不可修改音轨增益",
    )
}

#[test]
fn test_precondition_failure_blocks_execution_and_keeps_context_clean() -> Result<(), String> {
    let mut engine = CopilotWorkflowEngine::default();
    let mut ctx = sample_context();
    let initial = ctx.clone();
    let mut exec = DeterministicMockExecutor::new();

    let plan = CopilotWorkflowPlan::new(
        "p_pre",
        "前置条件测试",
        ConfirmationPolicy::ConfirmDestructiveOnly,
    )
    .with_step(
        WorkflowStep::new(
            "s1",
            "不存在音轨前置检查",
            "daw_copilot_mix_diagnose",
            json!({}),
            WorkflowRiskLevel::ReadOnly,
        )
        .with_precondition(WorkflowPrecondition::TrackExists("trk_missing".to_string())),
    );

    let outcome = engine.execute(&plan, &mut ctx, &mut exec, &AutoApproveAllGate);
    ensure(
        matches!(
            outcome,
            Err(CopilotWorkflowError::PreconditionFailed { .. })
        ),
        "前置条件不满足必须报错",
    )?;
    ensure(ctx == initial, "前置条件失败后上下文应保持不变")
}

#[test]
fn test_step_confirmation_gate_pauses_and_rolls_back_prior_steps() -> Result<(), String> {
    let mut engine = CopilotWorkflowEngine::default();
    let mut ctx = sample_context();
    let initial = ctx.clone();
    let mut exec = DeterministicMockExecutor::new();

    let plan = CopilotWorkflowPlan::new(
        "p_confirm_pause",
        "分步确认门禁暂停与回滚",
        ConfirmationPolicy::ConfirmDestructiveOnly,
    )
    .with_step(WorkflowStep::new(
        "s1_gain",
        "调整主唱增益",
        "daw_set_track_gain",
        json!({"track_id": "trk_vocal", "gain_db": 2.0}),
        WorkflowRiskLevel::Mutating,
    ))
    .with_step(
        WorkflowStep::new(
            "s2_delete",
            "删除贝斯轨",
            "daw_remove_track",
            json!({"track_id": "trk_bass"}),
            WorkflowRiskLevel::Destructive,
        )
        .with_dependency("s1_gain"),
    );

    let report = engine
        .execute(&plan, &mut ctx, &mut exec, &StrictPolicyGate)
        .map_err(|e| format!("确认门禁暂停不应返回 Err：{e}"))?;
    ensure(
        report.status == WorkflowExecutionStatus::PausedForConfirmation,
        "应处于 PausedForConfirmation 状态",
    )?;
    ensure(
        report.pending_confirmation_step.as_deref() == Some("s2_delete"),
        "应指出等待确认的步骤为 s2_delete",
    )?;
    ensure(
        report.rolled_back_steps == vec!["s1_gain"],
        "暂停前应自动回滚已执行的 s1_gain",
    )?;
    ensure(ctx == initial, "回滚后上下文应与初始态完全一致")
}

#[test]
fn test_step_confirmation_rejection_rolls_back_and_returns_error() -> Result<(), String> {
    let mut engine = CopilotWorkflowEngine::default();
    let mut ctx = sample_context();
    let initial = ctx.clone();
    let mut exec = DeterministicMockExecutor::new();
    let gate = ScriptedConfirmationGate::default().with_decision(
        "s2_delete",
        StepConfirmationDecision::Rejected("用户取消删轨".to_string()),
    );

    let plan = CopilotWorkflowPlan::new(
        "p_confirm_reject",
        "确认拒绝回滚测试",
        ConfirmationPolicy::ConfirmDestructiveOnly,
    )
    .with_step(WorkflowStep::new(
        "s1_gain",
        "调整主唱增益",
        "daw_set_track_gain",
        json!({"track_id": "trk_vocal", "gain_db": 1.0}),
        WorkflowRiskLevel::Mutating,
    ))
    .with_step(
        WorkflowStep::new(
            "s2_delete",
            "删除贝斯轨",
            "daw_remove_track",
            json!({"track_id": "trk_bass"}),
            WorkflowRiskLevel::Destructive,
        )
        .with_dependency("s1_gain"),
    );

    let outcome = engine.execute(&plan, &mut ctx, &mut exec, &gate);
    ensure(
        matches!(
            outcome,
            Err(CopilotWorkflowError::ConfirmationRejected { .. })
        ),
        "确认拒绝应返回 ConfirmationRejected",
    )?;
    ensure(ctx == initial, "确认拒绝后上下文必须完全回滚")
}

#[test]
fn test_automatic_reverse_rollback_on_mid_workflow_failure() -> Result<(), String> {
    let mut engine = CopilotWorkflowEngine::default();
    let mut ctx = sample_context();
    let initial = ctx.clone();
    let mut exec = DeterministicMockExecutor::new().fail_step("s3_fail");

    let plan = CopilotWorkflowPlan::new(
        "p_rb",
        "失败自动回滚",
        ConfirmationPolicy::ConfirmDestructiveOnly,
    )
    .with_step(WorkflowStep::new(
        "s1_tempo",
        "修改速度",
        "daw_set_tempo",
        json!({"tempo_bpm": 128.0}),
        WorkflowRiskLevel::Mutating,
    ))
    .with_step(
        WorkflowStep::new(
            "s2_eq",
            "插入 EQ",
            "daw_insert_fx_eq",
            json!({"track_id": "trk_vocal", "freq_hz": 2500.0, "gain_db": 1.5, "q": 1.4}),
            WorkflowRiskLevel::Mutating,
        )
        .with_dependency("s1_tempo"),
    )
    .with_step(
        WorkflowStep::new(
            "s3_fail",
            "故障步骤",
            "daw_set_track_gain",
            json!({"track_id": "trk_kick", "gain_db": -2.5}),
            WorkflowRiskLevel::Mutating,
        )
        .with_dependency("s2_eq"),
    );

    let outcome = engine.execute(&plan, &mut ctx, &mut exec, &AutoApproveAllGate);
    let Err(CopilotWorkflowError::StepExecutionFailed {
        step_id,
        rolled_back_steps,
        ..
    }) = outcome
    else {
        return Err("应返回 StepExecutionFailed".to_string());
    };
    ensure(step_id == "s3_fail", "失败步骤应为 s3_fail")?;
    ensure(
        rolled_back_steps == vec!["s2_eq", "s1_tempo"],
        "必须按逆序回滚 s2_eq -> s1_tempo",
    )?;
    ensure(ctx == initial, "自动回滚后上下文应与初始态比特级一致")
}

#[test]
fn test_idempotency_replay_returns_cached_report_without_double_mutation() -> Result<(), String> {
    let mut engine = CopilotWorkflowEngine::default();
    let mut ctx = sample_context();
    let mut exec = DeterministicMockExecutor::new();

    let plan = CopilotWorkflowPlan::new(
        "p_idem",
        "幂等重放",
        ConfirmationPolicy::ConfirmDestructiveOnly,
    )
    .with_expected_revision(5)
    .with_idempotency_key("idem_key_001")
    .with_step(WorkflowStep::new(
        "s1",
        "调整贝斯增益",
        "daw_set_track_gain",
        json!({"track_id": "trk_bass", "gain_db": -3.5}),
        WorkflowRiskLevel::Mutating,
    ));

    let first = engine
        .execute(&plan, &mut ctx, &mut exec, &AutoApproveAllGate)
        .map_err(|e| format!("首次执行失败：{e}"))?;
    let rev_after_first = ctx.revision;
    let second = engine
        .execute(&plan, &mut ctx, &mut exec, &AutoApproveAllGate)
        .map_err(|e| format!("幂等重放失败：{e}"))?;

    ensure(
        first.status == WorkflowExecutionStatus::Completed,
        "首次应为 Completed",
    )?;
    ensure(
        second.status == WorkflowExecutionStatus::IdempotentReplay,
        "第二次应为 IdempotentReplay",
    )?;
    ensure(
        ctx.revision == rev_after_first,
        "幂等重放不可重复递增修订号",
    )
}

#[test]
fn test_idempotency_conflict_rejected_when_plan_differs() -> Result<(), String> {
    let mut engine = CopilotWorkflowEngine::default();
    let mut ctx = sample_context();
    let mut exec = DeterministicMockExecutor::new();

    let plan_a =
        CopilotWorkflowPlan::new("p_a", "计划 A", ConfirmationPolicy::ConfirmDestructiveOnly)
            .with_idempotency_key("shared_idem_key")
            .with_step(WorkflowStep::new(
                "s1",
                "方案 A",
                "daw_set_tempo",
                json!({"tempo_bpm": 122.0}),
                WorkflowRiskLevel::Mutating,
            ));
    let plan_b =
        CopilotWorkflowPlan::new("p_b", "计划 B", ConfirmationPolicy::ConfirmDestructiveOnly)
            .with_idempotency_key("shared_idem_key")
            .with_step(WorkflowStep::new(
                "s1",
                "方案 B",
                "daw_set_tempo",
                json!({"tempo_bpm": 130.0}),
                WorkflowRiskLevel::Mutating,
            ));

    let _ = engine
        .execute(&plan_a, &mut ctx, &mut exec, &AutoApproveAllGate)
        .map_err(|e| format!("计划 A 执行失败：{e}"))?;
    let outcome = engine.execute(&plan_b, &mut ctx, &mut exec, &AutoApproveAllGate);
    ensure(
        matches!(
            outcome,
            Err(CopilotWorkflowError::IdempotencyConflict { .. })
        ),
        "相同幂等键对应不同计划应返回 IdempotencyConflict",
    )
}

#[test]
fn test_safety_boundary_blocks_frozen_track_and_destructive_without_confirm_flag()
-> Result<(), String> {
    let mut engine = CopilotWorkflowEngine::default();
    let mut ctx = sample_context();
    let mut exec = DeterministicMockExecutor::new();

    let frozen_plan = CopilotWorkflowPlan::new(
        "p_f",
        "冻结轨拦截",
        ConfirmationPolicy::ConfirmDestructiveOnly,
    )
    .with_step(WorkflowStep::new(
        "s1",
        "修改冻结轨",
        "daw_set_track_pan",
        json!({"track_id": "trk_frozen", "pan": 0.3}),
        WorkflowRiskLevel::Mutating,
    ));
    let res1 = engine.execute(&frozen_plan, &mut ctx, &mut exec, &AutoApproveAllGate);
    ensure(
        matches!(
            res1,
            Err(CopilotWorkflowError::SafetyBoundaryBlocked { .. })
        ),
        "冻结轨写操作应触发安全边界拦截",
    )?;

    let unsafe_delete = CopilotWorkflowPlan::new(
        "p_d",
        "跳过确认删轨",
        ConfirmationPolicy::ConfirmDestructiveOnly,
    )
    .with_step(
        WorkflowStep::new(
            "s1",
            "无确认标志删轨",
            "daw_remove_track",
            json!({"track_id": "trk_bass"}),
            WorkflowRiskLevel::Destructive,
        )
        .with_confirmation(false),
    );
    let res2 = engine.execute(&unsafe_delete, &mut ctx, &mut exec, &AutoApproveAllGate);
    ensure(
        matches!(
            res2,
            Err(CopilotWorkflowError::SafetyBoundaryBlocked { .. })
        ),
        "破坏性步骤关闭 requires_confirmation 应触发安全边界拦截",
    )
}

#[test]
fn test_revision_mismatch_rejected_before_execution() -> Result<(), String> {
    let mut engine = CopilotWorkflowEngine::default();
    let mut ctx = sample_context();
    let mut exec = DeterministicMockExecutor::new();
    let plan = CopilotWorkflowPlan::new(
        "p_rev",
        "版本冲突测试",
        ConfirmationPolicy::ConfirmDestructiveOnly,
    )
    .with_expected_revision(999)
    .with_step(WorkflowStep::new(
        "s1",
        "体检",
        "daw_copilot_mix_diagnose",
        json!({}),
        WorkflowRiskLevel::ReadOnly,
    ));

    let outcome = engine.execute(&plan, &mut ctx, &mut exec, &AutoApproveAllGate);
    ensure(
        matches!(
            outcome,
            Err(CopilotWorkflowError::RevisionMismatch {
                expected: 999,
                actual: 5
            })
        ),
        "修订版本不一致应立即拦截",
    )
}

#[test]
fn test_eval_bench_contains_at_least_ten_cases_and_passes_all() -> Result<(), String> {
    let cases = default_daw_eval_cases();
    ensure(cases.len() >= 10, "离线评测基准必须内置 >=10 个用例")?;

    let summary = run_offline_eval_bench();
    ensure(summary.total_cases >= 10, "总用例数必须 >= 10")?;
    ensure(
        summary.passed_cases == summary.total_cases,
        "全部离线评测用例必须 100% 通过",
    )?;
    ensure(
        (summary.plan_validity_rate - 1.0).abs() < 1e-9,
        "计划结构合法率应为 100%",
    )?;
    ensure(
        (summary.idempotency_pass_rate - 1.0).abs() < 1e-9,
        "幂等重放通过率应为 100%",
    )?;
    ensure(
        (summary.safety_block_rate - 1.0).abs() < 1e-9,
        "安全边界拦截率应为 100%",
    )
}

#[test]
fn test_eval_bench_is_deterministic_across_repeated_runs() -> Result<(), String> {
    let first = run_offline_eval_bench();
    let second = run_offline_eval_bench();
    ensure(
        first.deterministic_digest == second.deterministic_digest,
        "离线评测基准双次运行摘要必须比特级一致",
    )?;
    ensure(first.results == second.results, "双次评测明细必须完全一致")
}

#[test]
fn test_unknown_tool_schema_rejected_by_engine() -> Result<(), String> {
    let mut engine = CopilotWorkflowEngine::default();
    let mut ctx = sample_context();
    let mut exec = DeterministicMockExecutor::new();
    let plan = CopilotWorkflowPlan::new(
        "p_unk",
        "未知工具测试",
        ConfirmationPolicy::AutoApproveReadOnly,
    )
    .with_step(WorkflowStep::new(
        "s1",
        "调用未注册工具",
        "daw_shell_exec_arbitrary",
        json!({}),
        WorkflowRiskLevel::Destructive,
    ));
    let outcome = engine.execute(
        &plan,
        &mut ctx,
        &mut exec,
        &ScriptedConfirmationGate::new(BTreeMap::new()),
    );
    ensure(
        matches!(outcome, Err(CopilotWorkflowError::UnknownToolSchema { .. })),
        "未注册工具必须在 Schema 阶段被拦截",
    )
}
