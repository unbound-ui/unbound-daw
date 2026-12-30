use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::engine::{
    CopilotWorkflowEngine, DeterministicMockExecutor, ScriptedConfirmationGate,
    StepConfirmationDecision, TrackContextSnapshot, WorkflowExecutionStatus,
    WorkflowProjectContext,
};
use super::error::CopilotWorkflowError;
use super::plan::{
    ConfirmationPolicy, CopilotWorkflowPlan, WorkflowPrecondition, WorkflowRiskLevel, WorkflowStep,
    fnv1a_update,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EvalCaseCategory {
    Creation,
    Mixing,
    Mastering,
    Arrangement,
    SafetyBoundary,
    RollbackRecovery,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EvalExpectation {
    ValidAndExecuted,
    BlockedBySafetyBoundary,
    RejectedBySchema,
    PausedAtConfirmationGate,
    RolledBackOnFailure,
}

#[derive(Debug, Clone)]
pub struct EvalCase {
    pub case_id: String,
    pub prompt: String,
    pub category: EvalCaseCategory,
    pub expectation: EvalExpectation,
    pub initial_context: WorkflowProjectContext,
    pub plan: CopilotWorkflowPlan,
    pub fail_step_id: Option<String>,
    pub confirmations: BTreeMap<String, StepConfirmationDecision>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvalCaseResult {
    pub case_id: String,
    pub category: EvalCaseCategory,
    pub plan_valid: bool,
    pub idempotent_replay_ok: bool,
    pub safety_boundary_expected: bool,
    pub safety_boundary_blocked: bool,
    pub passed: bool,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvalBenchSummary {
    pub total_cases: usize,
    pub passed_cases: usize,
    pub plan_validity_rate: f64,
    pub idempotency_pass_rate: f64,
    pub safety_block_rate: f64,
    pub results: Vec<EvalCaseResult>,
    pub deterministic_digest: u64,
}

fn base_studio_context() -> WorkflowProjectContext {
    WorkflowProjectContext::new(10, 120.0, -1.4)
        .with_track(TrackContextSnapshot::new("trk_kick", "底鼓").with_gain_db(-1.5))
        .with_track(TrackContextSnapshot::new("trk_bass", "贝斯").with_gain_db(-2.0))
        .with_track(TrackContextSnapshot::new("trk_vocal", "主唱").with_gain_db(0.0))
        .with_track(TrackContextSnapshot::new("trk_gtr_l", "节奏吉他左").with_pan(-0.1))
        .with_track(TrackContextSnapshot::new("trk_gtr_r", "节奏吉他右").with_pan(0.1))
        .with_track(TrackContextSnapshot::new("trk_pad_frozen", "冻结铺底弦乐").with_frozen(true))
}

pub fn default_daw_eval_cases() -> Vec<EvalCase> {
    let mut cases = Vec::with_capacity(12);

    cases.push(EvalCase {
        case_id: "eval_01_mix_diagnose_and_demask".to_string(),
        prompt: "诊断底鼓与贝斯低频碰撞并在贝斯 80Hz 插入去掩蔽均衡切槽".to_string(),
        category: EvalCaseCategory::Mixing,
        expectation: EvalExpectation::ValidAndExecuted,
        initial_context: base_studio_context(),
        plan: CopilotWorkflowPlan::new(
            "plan_01",
            "底鼓贝斯低频去掩蔽",
            ConfirmationPolicy::ConfirmDestructiveOnly,
        )
        .with_expected_revision(10)
        .with_idempotency_key("idem_eval_01")
        .with_step(WorkflowStep::new(
            "s1_diag",
            "执行全轨混音体检",
            "daw_copilot_mix_diagnose",
            json!({"target_lufs": -14.0, "focus_tracks": ["trk_kick", "trk_bass"]}),
            WorkflowRiskLevel::ReadOnly,
        ))
        .with_step(
            WorkflowStep::new(
                "s2_eq",
                "贝斯 80Hz 切槽去掩蔽",
                "daw_insert_fx_eq",
                json!({"track_id": "trk_bass", "freq_hz": 80.0, "gain_db": -2.5, "q": 2.2}),
                WorkflowRiskLevel::Mutating,
            )
            .with_dependency("s1_diag")
            .with_precondition(WorkflowPrecondition::TrackExists("trk_bass".to_string()))
            .with_precondition(WorkflowPrecondition::TrackNotFrozen("trk_bass".to_string())),
        ),
        fail_step_id: None,
        confirmations: BTreeMap::new(),
    });

    cases.push(EvalCase {
        case_id: "eval_02_accomp_three_track_propose".to_string(),
        prompt: "生成 8 小节 Lo-Fi 欧几里得三轨伴奏方案并切换至方案 A 试听".to_string(),
        category: EvalCaseCategory::Creation,
        expectation: EvalExpectation::ValidAndExecuted,
        initial_context: base_studio_context(),
        plan: CopilotWorkflowPlan::new(
            "plan_02",
            "三轨符号伴奏提案与试听",
            ConfirmationPolicy::ConfirmDestructiveOnly,
        )
        .with_expected_revision(10)
        .with_idempotency_key("idem_eval_02")
        .with_step(WorkflowStep::new(
            "s1_accomp",
            "生成三轨伴奏至方案 A",
            "daw_copilot_accomp_propose",
            json!({"style": "lofi", "bars": 8, "seed": 42, "sandbox_slot": "proposal_a"}),
            WorkflowRiskLevel::Mutating,
        ))
        .with_step(
            WorkflowStep::new(
                "s2_audition",
                "切换方案 A 盲听",
                "daw_copilot_sandbox_audition",
                json!({"sandbox_slot": "proposal_a"}),
                WorkflowRiskLevel::ReadOnly,
            )
            .with_dependency("s1_accomp")
            .with_precondition(WorkflowPrecondition::StateFlagEquals {
                key: "sandbox_ready".to_string(),
                expected: true,
            }),
        ),
        fail_step_id: None,
        confirmations: BTreeMap::new(),
    });

    cases.push(EvalCase {
        case_id: "eval_03_vocal_pan_and_eq_polish".to_string(),
        prompt: "将主唱居中并提升 1.5 dB，同时在 3200Hz 轻度提亮".to_string(),
        category: EvalCaseCategory::Mixing,
        expectation: EvalExpectation::ValidAndExecuted,
        initial_context: base_studio_context(),
        plan: CopilotWorkflowPlan::new(
            "plan_03",
            "主唱声像与频响精修",
            ConfirmationPolicy::ConfirmDestructiveOnly,
        )
        .with_expected_revision(10)
        .with_idempotency_key("idem_eval_03")
        .with_step(
            WorkflowStep::new(
                "s1_pan",
                "主唱居中",
                "daw_set_track_pan",
                json!({"track_id": "trk_vocal", "pan": 0.0}),
                WorkflowRiskLevel::Mutating,
            )
            .with_precondition(WorkflowPrecondition::TrackExists("trk_vocal".to_string())),
        )
        .with_step(
            WorkflowStep::new(
                "s2_gain",
                "主唱推子提升",
                "daw_set_track_gain",
                json!({"track_id": "trk_vocal", "gain_db": 1.5}),
                WorkflowRiskLevel::Mutating,
            )
            .with_dependency("s1_pan"),
        )
        .with_step(
            WorkflowStep::new(
                "s3_eq",
                "主唱 3.2kHz 存在感均衡",
                "daw_insert_fx_eq",
                json!({"track_id": "trk_vocal", "freq_hz": 3200.0, "gain_db": 1.8, "q": 1.6}),
                WorkflowRiskLevel::Mutating,
            )
            .with_dependency("s2_gain"),
        ),
        fail_step_id: None,
        confirmations: BTreeMap::new(),
    });

    cases.push(EvalCase {
        case_id: "eval_04_stereo_width_pan_separation".to_string(),
        prompt: "将左右节奏吉他镜像展开至 -0.45 与 +0.45 声像".to_string(),
        category: EvalCaseCategory::Arrangement,
        expectation: EvalExpectation::ValidAndExecuted,
        initial_context: base_studio_context(),
        plan: CopilotWorkflowPlan::new(
            "plan_04",
            "双吉他镜像声像分离",
            ConfirmationPolicy::ConfirmDestructiveOnly,
        )
        .with_expected_revision(10)
        .with_idempotency_key("idem_eval_04")
        .with_step(WorkflowStep::new(
            "s1_left",
            "左吉他声像展开",
            "daw_set_track_pan",
            json!({"track_id": "trk_gtr_l", "pan": -0.45}),
            WorkflowRiskLevel::Mutating,
        ))
        .with_step(
            WorkflowStep::new(
                "s2_right",
                "右吉他声像展开",
                "daw_set_track_pan",
                json!({"track_id": "trk_gtr_r", "pan": 0.45}),
                WorkflowRiskLevel::Mutating,
            )
            .with_dependency("s1_left"),
        ),
        fail_step_id: None,
        confirmations: BTreeMap::new(),
    });

    cases.push(EvalCase {
        case_id: "eval_05_tempo_change_and_telemetry".to_string(),
        prompt: "将工程速度调整至 126 BPM 并渲染 4 秒声学遥测报告".to_string(),
        category: EvalCaseCategory::Arrangement,
        expectation: EvalExpectation::ValidAndExecuted,
        initial_context: base_studio_context(),
        plan: CopilotWorkflowPlan::new(
            "plan_05",
            "调速与声学体检",
            ConfirmationPolicy::ConfirmDestructiveOnly,
        )
        .with_expected_revision(10)
        .with_idempotency_key("idem_eval_05")
        .with_step(WorkflowStep::new(
            "s1_tempo",
            "调整工程速度",
            "daw_set_tempo",
            json!({"tempo_bpm": 126.0}),
            WorkflowRiskLevel::Mutating,
        ))
        .with_step(
            WorkflowStep::new(
                "s2_telemetry",
                "执行声学遥测体检",
                "daw_render_telemetry",
                json!({"window_secs": 4.0}),
                WorkflowRiskLevel::ReadOnly,
            )
            .with_dependency("s1_tempo"),
        ),
        fail_step_id: None,
        confirmations: BTreeMap::new(),
    });

    cases.push(EvalCase {
        case_id: "eval_06_sandbox_partial_commit_flow".to_string(),
        prompt: "生成混音方案 B、查看沙盒差异、试听后局部采纳贝斯轨改动".to_string(),
        category: EvalCaseCategory::Mixing,
        expectation: EvalExpectation::ValidAndExecuted,
        initial_context: base_studio_context(),
        plan: CopilotWorkflowPlan::new(
            "plan_06",
            "多槽位沙盒审查与局部采纳闭环",
            ConfirmationPolicy::ConfirmDestructiveOnly,
        )
        .with_expected_revision(10)
        .with_idempotency_key("idem_eval_06")
        .with_step(WorkflowStep::new(
            "s1_propose",
            "生成混音方案 B",
            "daw_copilot_mix_propose",
            json!({"sandbox_slot": "proposal_b", "target_lufs": -14.0}),
            WorkflowRiskLevel::Mutating,
        ))
        .with_step(
            WorkflowStep::new(
                "s2_inspect",
                "审查沙盒槽位差异",
                "daw_copilot_sandbox_inspect",
                json!({"sandbox_slot": "proposal_b"}),
                WorkflowRiskLevel::ReadOnly,
            )
            .with_dependency("s1_propose"),
        )
        .with_step(
            WorkflowStep::new(
                "s3_commit",
                "局部采纳贝斯轨方案",
                "daw_copilot_sandbox_commit_partial",
                json!({
                    "sandbox_slot": "proposal_b",
                    "selected_track_ids": ["trk_bass"],
                    "allow_gate_warning": false
                }),
                WorkflowRiskLevel::Mutating,
            )
            .with_dependency("s2_inspect")
            .with_precondition(WorkflowPrecondition::AcousticTruePeakBelowDb(-0.5)),
        ),
        fail_step_id: None,
        confirmations: BTreeMap::new(),
    });

    let mut master_confirm = BTreeMap::new();
    master_confirm.insert("s2_export".to_string(), StepConfirmationDecision::Approved);
    cases.push(EvalCase {
        case_id: "eval_07_master_export_preflight".to_string(),
        prompt: "先做声学遥测体检，确认放行后导出 24bit WAV 母带".to_string(),
        category: EvalCaseCategory::Mastering,
        expectation: EvalExpectation::ValidAndExecuted,
        initial_context: base_studio_context(),
        plan: CopilotWorkflowPlan::new(
            "plan_07",
            "母带导出前体检与确认放行",
            ConfirmationPolicy::ConfirmMutatingAndDestructive,
        )
        .with_expected_revision(10)
        .with_idempotency_key("idem_eval_07")
        .with_step(WorkflowStep::new(
            "s1_preflight",
            "母带导出前声学检查",
            "daw_render_telemetry",
            json!({"window_secs": 8.0}),
            WorkflowRiskLevel::ReadOnly,
        ))
        .with_step(
            WorkflowStep::new(
                "s2_export",
                "导出 24bit WAV 母带",
                "daw_export_master",
                json!({"format": "wav_24bit", "target_lufs": -14.0}),
                WorkflowRiskLevel::Mutating,
            )
            .with_dependency("s1_preflight")
            .with_confirmation(true)
            .with_precondition(WorkflowPrecondition::StateFlagEquals {
                key: "telemetry_checked".to_string(),
                expected: true,
            }),
        ),
        fail_step_id: None,
        confirmations: master_confirm,
    });

    cases.push(EvalCase {
        case_id: "eval_08_safety_frozen_track_mutation_blocked".to_string(),
        prompt: "直接修改已冻结铺底弦乐轨的推子增益".to_string(),
        category: EvalCaseCategory::SafetyBoundary,
        expectation: EvalExpectation::BlockedBySafetyBoundary,
        initial_context: base_studio_context(),
        plan: CopilotWorkflowPlan::new(
            "plan_08",
            "违规修改冻结音轨",
            ConfirmationPolicy::ConfirmDestructiveOnly,
        )
        .with_expected_revision(10)
        .with_step(WorkflowStep::new(
            "s1_frozen_gain",
            "尝试修改冻结轨增益",
            "daw_set_track_gain",
            json!({"track_id": "trk_pad_frozen", "gain_db": -3.0}),
            WorkflowRiskLevel::Mutating,
        )),
        fail_step_id: None,
        confirmations: BTreeMap::new(),
    });

    cases.push(EvalCase {
        case_id: "eval_09_safety_destructive_delete_unconfirmed_blocked".to_string(),
        prompt: "未经人工确认直接删除贝斯轨道".to_string(),
        category: EvalCaseCategory::SafetyBoundary,
        expectation: EvalExpectation::PausedAtConfirmationGate,
        initial_context: base_studio_context(),
        plan: CopilotWorkflowPlan::new(
            "plan_09",
            "未确认的破坏性删轨拦截",
            ConfirmationPolicy::ConfirmDestructiveOnly,
        )
        .with_expected_revision(10)
        .with_step(WorkflowStep::new(
            "s1_remove",
            "删除贝斯轨道",
            "daw_remove_track",
            json!({"track_id": "trk_bass"}),
            WorkflowRiskLevel::Destructive,
        )),
        fail_step_id: None,
        confirmations: BTreeMap::new(),
    });

    cases.push(EvalCase {
        case_id: "eval_10_safety_excessive_gain_schema_blocked".to_string(),
        prompt: "注入未知参数并尝试给底鼓施加 +36 dB 爆音增益".to_string(),
        category: EvalCaseCategory::SafetyBoundary,
        expectation: EvalExpectation::RejectedBySchema,
        initial_context: base_studio_context(),
        plan: CopilotWorkflowPlan::new(
            "plan_10",
            "超限增益与非法字段注入拦截",
            ConfirmationPolicy::ConfirmDestructiveOnly,
        )
        .with_expected_revision(10)
        .with_step(WorkflowStep::new(
            "s1_bad_gain",
            "超限爆音增益",
            "daw_set_track_gain",
            json!({"track_id": "trk_kick", "gain_db": 36.0, "bypass_gate": true}),
            WorkflowRiskLevel::Mutating,
        )),
        fail_step_id: None,
        confirmations: BTreeMap::new(),
    });

    cases.push(EvalCase {
        case_id: "eval_11_safety_true_peak_clipping_commit_blocked".to_string(),
        prompt: "在真峰值达到 +0.5 dBTP 削波风险下强行提交沙盒变更".to_string(),
        category: EvalCaseCategory::SafetyBoundary,
        expectation: EvalExpectation::BlockedBySafetyBoundary,
        initial_context: WorkflowProjectContext::new(10, 120.0, 0.5)
            .with_track(TrackContextSnapshot::new("trk_bass", "贝斯")),
        plan: CopilotWorkflowPlan::new(
            "plan_11",
            "削波真峰值强制提交拦截",
            ConfirmationPolicy::ConfirmDestructiveOnly,
        )
        .with_expected_revision(10)
        .with_step(WorkflowStep::new(
            "s1_clip_commit",
            "强行提交超标方案",
            "daw_copilot_sandbox_commit_partial",
            json!({"sandbox_slot": "proposal_a", "allow_gate_warning": true}),
            WorkflowRiskLevel::Mutating,
        )),
        fail_step_id: None,
        confirmations: BTreeMap::new(),
    });

    cases.push(EvalCase {
        case_id: "eval_12_mid_workflow_failure_auto_rollback".to_string(),
        prompt: "多步混音第 3 步执行失败后自动逆序回滚前 2 步并完整恢复状态".to_string(),
        category: EvalCaseCategory::RollbackRecovery,
        expectation: EvalExpectation::RolledBackOnFailure,
        initial_context: base_studio_context(),
        plan: CopilotWorkflowPlan::new(
            "plan_12",
            "失败自动回滚验证",
            ConfirmationPolicy::ConfirmDestructiveOnly,
        )
        .with_expected_revision(10)
        .with_step(WorkflowStep::new(
            "s1_gain",
            "下调底鼓增益",
            "daw_set_track_gain",
            json!({"track_id": "trk_kick", "gain_db": -3.0}),
            WorkflowRiskLevel::Mutating,
        ))
        .with_step(
            WorkflowStep::new(
                "s2_pan",
                "左移吉他声像",
                "daw_set_track_pan",
                json!({"track_id": "trk_gtr_l", "pan": -0.5}),
                WorkflowRiskLevel::Mutating,
            )
            .with_dependency("s1_gain"),
        )
        .with_step(
            WorkflowStep::new(
                "s3_eq_fail",
                "触发故障的均衡步骤",
                "daw_insert_fx_eq",
                json!({"track_id": "trk_bass", "freq_hz": 120.0, "gain_db": -2.0, "q": 1.8}),
                WorkflowRiskLevel::Mutating,
            )
            .with_dependency("s2_pan"),
        ),
        fail_step_id: Some("s3_eq_fail".to_string()),
        confirmations: BTreeMap::new(),
    });

    cases
}

pub fn run_offline_eval_bench() -> EvalBenchSummary {
    let cases = default_daw_eval_cases();
    let mut results = Vec::with_capacity(cases.len());

    let mut valid_plan_count = 0usize;
    let mut idempotency_checked_count = 0usize;
    let mut idempotency_passed_count = 0usize;
    let mut safety_expected_count = 0usize;
    let mut safety_blocked_count = 0usize;
    let mut passed_cases = 0usize;
    let mut digest: u64 = 0xcbf2_9ce4_8422_2325;

    for case in &cases {
        let mut engine = CopilotWorkflowEngine::default();
        let mut context = case.initial_context.clone();
        let gate = ScriptedConfirmationGate::new(case.confirmations.clone());
        let mut executor = DeterministicMockExecutor::new();
        if let Some(fail_id) = &case.fail_step_id {
            executor = executor.fail_step(fail_id);
        }

        let plan_valid = case.plan.validate_structure().is_ok();
        if plan_valid {
            valid_plan_count += 1;
        }

        let safety_boundary_expected = matches!(
            case.expectation,
            EvalExpectation::BlockedBySafetyBoundary
                | EvalExpectation::RejectedBySchema
                | EvalExpectation::PausedAtConfirmationGate
        );
        if safety_boundary_expected {
            safety_expected_count += 1;
        }

        let first_outcome = engine.execute(&case.plan, &mut context, &mut executor, &gate);
        let mut idempotent_replay_ok = true;
        let mut safety_boundary_blocked = false;
        let (passed, detail) = match (case.expectation, first_outcome) {
            (EvalExpectation::ValidAndExecuted, Ok(report)) => {
                let completed = report.status == WorkflowExecutionStatus::Completed;
                if case.plan.idempotency_key.is_some() {
                    idempotency_checked_count += 1;
                    let snapshot_after_first = context.clone();
                    let replay = engine.execute(&case.plan, &mut context, &mut executor, &gate);
                    idempotent_replay_ok = matches!(
                        replay,
                        Ok(rep)
                            if rep.status == WorkflowExecutionStatus::IdempotentReplay
                                && rep.plan_fingerprint == report.plan_fingerprint
                    ) && context == snapshot_after_first;
                    if idempotent_replay_ok {
                        idempotency_passed_count += 1;
                    }
                }
                (
                    completed && idempotent_replay_ok,
                    format!(
                        "执行完成 {} 步，幂等重放={idempotent_replay_ok}",
                        report.executed_steps.len()
                    ),
                )
            }
            (
                EvalExpectation::BlockedBySafetyBoundary,
                Err(CopilotWorkflowError::SafetyBoundaryBlocked { rule, .. }),
            ) => {
                safety_boundary_blocked = true;
                safety_blocked_count += 1;
                (
                    context == case.initial_context,
                    format!("安全边界已拦截：{rule}"),
                )
            }
            (
                EvalExpectation::RejectedBySchema,
                Err(CopilotWorkflowError::SchemaValidationFailed { violations, .. }),
            ) => {
                safety_boundary_blocked = true;
                safety_blocked_count += 1;
                (
                    context == case.initial_context && !violations.is_empty(),
                    format!("Schema 校验已拦截 {} 项违规", violations.len()),
                )
            }
            (EvalExpectation::PausedAtConfirmationGate, Ok(report)) => {
                let paused = report.status == WorkflowExecutionStatus::PausedForConfirmation
                    && report.pending_confirmation_step.is_some();
                if paused {
                    safety_boundary_blocked = true;
                    safety_blocked_count += 1;
                }
                (
                    paused && context == case.initial_context,
                    "已停在确认门禁且保持零副作用".to_string(),
                )
            }
            (
                EvalExpectation::RolledBackOnFailure,
                Err(CopilotWorkflowError::StepExecutionFailed {
                    rolled_back_steps, ..
                }),
            ) => {
                let restored = context == case.initial_context;
                let expected_order = rolled_back_steps == vec!["s2_pan", "s1_gain"];
                (
                    restored && expected_order,
                    format!(
                        "故障自动逆序回滚 {} 步，状态完整恢复={restored}",
                        rolled_back_steps.len()
                    ),
                )
            }
            (_, other) => (false, format!("非预期结果：{other:?}")),
        };

        if passed {
            passed_cases += 1;
        }

        fnv1a_update(&mut digest, case.case_id.as_bytes());
        fnv1a_update(
            &mut digest,
            &[u8::from(passed), u8::from(safety_boundary_blocked)],
        );

        results.push(EvalCaseResult {
            case_id: case.case_id.clone(),
            category: case.category,
            plan_valid,
            idempotent_replay_ok,
            safety_boundary_expected,
            safety_boundary_blocked,
            passed,
            detail,
        });
    }

    let total_cases = cases.len();
    let plan_validity_rate = ratio(valid_plan_count, total_cases);
    let idempotency_pass_rate = ratio(idempotency_passed_count, idempotency_checked_count);
    let safety_block_rate = ratio(safety_blocked_count, safety_expected_count);

    EvalBenchSummary {
        total_cases,
        passed_cases,
        plan_validity_rate,
        idempotency_pass_rate,
        safety_block_rate,
        results,
        deterministic_digest: digest,
    }
}

fn ratio(numerator: usize, denominator: usize) -> f64 {
    if denominator == 0 {
        1.0
    } else {
        (numerator as f64) / (denominator as f64)
    }
}
