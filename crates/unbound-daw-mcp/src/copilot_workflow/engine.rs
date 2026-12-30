use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::error::CopilotWorkflowError;
use super::plan::{
    ConfirmationPolicy, CopilotWorkflowPlan, WorkflowPrecondition, WorkflowRiskLevel, WorkflowStep,
};
use super::schema::ToolSchemaRegistry;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackContextSnapshot {
    pub track_id: String,
    pub name: String,
    pub gain_db: f64,
    pub pan: f64,
    pub frozen: bool,
    pub fx_chain: Vec<String>,
}

impl TrackContextSnapshot {
    pub fn new(track_id: &str, name: &str) -> Self {
        Self {
            track_id: track_id.to_string(),
            name: name.to_string(),
            gain_db: 0.0,
            pan: 0.0,
            frozen: false,
            fx_chain: Vec::new(),
        }
    }

    pub fn with_frozen(mut self, frozen: bool) -> Self {
        self.frozen = frozen;
        self
    }

    pub fn with_gain_db(mut self, gain_db: f64) -> Self {
        self.gain_db = gain_db;
        self
    }

    pub fn with_pan(mut self, pan: f64) -> Self {
        self.pan = pan;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkflowProjectContext {
    pub revision: u64,
    pub tracks: BTreeMap<String, TrackContextSnapshot>,
    pub tempo_bpm: f64,
    pub true_peak_dbtp: f64,
    pub flags: BTreeMap<String, bool>,
}

impl WorkflowProjectContext {
    pub fn new(revision: u64, tempo_bpm: f64, true_peak_dbtp: f64) -> Self {
        Self {
            revision,
            tracks: BTreeMap::new(),
            tempo_bpm,
            true_peak_dbtp,
            flags: BTreeMap::new(),
        }
    }

    pub fn with_track(mut self, track: TrackContextSnapshot) -> Self {
        self.tracks.insert(track.track_id.clone(), track);
        self
    }

    pub fn with_flag(mut self, key: &str, value: bool) -> Self {
        self.flags.insert(key.to_string(), value);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum StepConfirmationDecision {
    Approved,
    Pending,
    Rejected(String),
}

pub trait ConfirmationGate {
    fn decide(&self, step: &WorkflowStep, policy: ConfirmationPolicy) -> StepConfirmationDecision;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct AutoApproveAllGate;

impl ConfirmationGate for AutoApproveAllGate {
    fn decide(
        &self,
        _step: &WorkflowStep,
        _policy: ConfirmationPolicy,
    ) -> StepConfirmationDecision {
        StepConfirmationDecision::Approved
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct StrictPolicyGate;

impl ConfirmationGate for StrictPolicyGate {
    fn decide(&self, step: &WorkflowStep, policy: ConfirmationPolicy) -> StepConfirmationDecision {
        if step_needs_confirmation(step, policy) {
            StepConfirmationDecision::Pending
        } else {
            StepConfirmationDecision::Approved
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ScriptedConfirmationGate {
    decisions: BTreeMap<String, StepConfirmationDecision>,
}

impl ScriptedConfirmationGate {
    pub fn new(decisions: BTreeMap<String, StepConfirmationDecision>) -> Self {
        Self { decisions }
    }

    pub fn with_decision(mut self, step_id: &str, decision: StepConfirmationDecision) -> Self {
        self.decisions.insert(step_id.to_string(), decision);
        self
    }
}

impl ConfirmationGate for ScriptedConfirmationGate {
    fn decide(&self, step: &WorkflowStep, policy: ConfirmationPolicy) -> StepConfirmationDecision {
        if let Some(decision) = self.decisions.get(&step.step_id) {
            return decision.clone();
        }
        if step_needs_confirmation(step, policy) {
            StepConfirmationDecision::Pending
        } else {
            StepConfirmationDecision::Approved
        }
    }
}

pub fn step_needs_confirmation(step: &WorkflowStep, policy: ConfirmationPolicy) -> bool {
    if step.requires_confirmation {
        return true;
    }
    match policy {
        ConfirmationPolicy::AutoApproveReadOnly => step.risk != WorkflowRiskLevel::ReadOnly,
        ConfirmationPolicy::ConfirmMutatingAndDestructive => {
            matches!(
                step.risk,
                WorkflowRiskLevel::Mutating | WorkflowRiskLevel::Destructive
            )
        }
        ConfirmationPolicy::ConfirmDestructiveOnly => step.risk == WorkflowRiskLevel::Destructive,
        ConfirmationPolicy::ConfirmEveryStep => true,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StepExecutionRecord {
    pub step_id: String,
    pub tool_name: String,
    pub summary: String,
    pub previous_context: WorkflowProjectContext,
}

pub trait WorkflowStepExecutor {
    fn execute_step(
        &mut self,
        step: &WorkflowStep,
        context: &mut WorkflowProjectContext,
    ) -> Result<StepExecutionRecord, String>;

    fn rollback_step(
        &mut self,
        step: &WorkflowStep,
        record: &StepExecutionRecord,
        context: &mut WorkflowProjectContext,
    ) -> Result<(), String>;
}

#[derive(Debug, Clone, Default)]
pub struct DeterministicMockExecutor {
    fail_on_steps: BTreeSet<String>,
    fail_rollback_steps: BTreeSet<String>,
}

impl DeterministicMockExecutor {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn fail_step(mut self, step_id: &str) -> Self {
        self.fail_on_steps.insert(step_id.to_string());
        self
    }

    pub fn fail_rollback(mut self, step_id: &str) -> Self {
        self.fail_rollback_steps.insert(step_id.to_string());
        self
    }
}

impl WorkflowStepExecutor for DeterministicMockExecutor {
    fn execute_step(
        &mut self,
        step: &WorkflowStep,
        context: &mut WorkflowProjectContext,
    ) -> Result<StepExecutionRecord, String> {
        if self.fail_on_steps.contains(&step.step_id) {
            return Err(format!("模拟步骤执行故障：{}", step.step_id));
        }

        let previous_context = context.clone();
        let summary = apply_deterministic_tool_effect(step, context)?;

        Ok(StepExecutionRecord {
            step_id: step.step_id.clone(),
            tool_name: step.tool_name.clone(),
            summary,
            previous_context,
        })
    }

    fn rollback_step(
        &mut self,
        step: &WorkflowStep,
        record: &StepExecutionRecord,
        context: &mut WorkflowProjectContext,
    ) -> Result<(), String> {
        if self.fail_rollback_steps.contains(&step.step_id) {
            return Err(format!("模拟步骤回滚故障：{}", step.step_id));
        }
        *context = record.previous_context.clone();
        Ok(())
    }
}

fn apply_deterministic_tool_effect(
    step: &WorkflowStep,
    context: &mut WorkflowProjectContext,
) -> Result<String, String> {
    match step.tool_name.as_str() {
        "daw_copilot_mix_diagnose" => {
            context.flags.insert("mix_diagnosed".to_string(), true);
            Ok("完成混音频谱与动态体检".to_string())
        }
        "daw_copilot_mix_propose" => {
            context.flags.insert("sandbox_ready".to_string(), true);
            context.revision = context.revision.saturating_add(1);
            Ok("已在沙盒槽位生成混音处方方案".to_string())
        }
        "daw_copilot_accomp_propose" => {
            context.flags.insert("sandbox_ready".to_string(), true);
            context.flags.insert("accomp_staged".to_string(), true);
            context.revision = context.revision.saturating_add(1);
            Ok("已在沙盒槽位生成三轨伴奏方案".to_string())
        }
        "daw_copilot_sandbox_inspect" => Ok("已读取沙盒槽位差异与声学指标".to_string()),
        "daw_copilot_sandbox_audition" => {
            context.flags.insert("auditioned".to_string(), true);
            Ok("已切换沙盒盲听试听槽位".to_string())
        }
        "daw_copilot_sandbox_commit_partial" => {
            context.flags.insert("sandbox_committed".to_string(), true);
            context.revision = context.revision.saturating_add(1);
            Ok("已局部采纳沙盒变更并提交修订".to_string())
        }
        "daw_copilot_sandbox_rollback" => {
            context.flags.insert("sandbox_ready".to_string(), false);
            context.revision = context.revision.saturating_add(1);
            Ok("已回滚沙盒候选方案".to_string())
        }
        "daw_set_track_gain" => {
            let track_id = required_str_arg(&step.arguments, "track_id")?;
            let gain_db = required_f64_arg(&step.arguments, "gain_db")?;
            let Some(track) = context.tracks.get_mut(track_id) else {
                return Err(format!("音轨不存在：{track_id}"));
            };
            track.gain_db = gain_db;
            context.revision = context.revision.saturating_add(1);
            Ok(format!("已将音轨 {track_id} 增益调整至 {gain_db:.1} dB"))
        }
        "daw_set_track_pan" => {
            let track_id = required_str_arg(&step.arguments, "track_id")?;
            let pan = required_f64_arg(&step.arguments, "pan")?;
            let Some(track) = context.tracks.get_mut(track_id) else {
                return Err(format!("音轨不存在：{track_id}"));
            };
            track.pan = pan;
            context.revision = context.revision.saturating_add(1);
            Ok(format!("已将音轨 {track_id} 声像调整至 {pan:.2}"))
        }
        "daw_insert_fx_eq" => {
            let track_id = required_str_arg(&step.arguments, "track_id")?;
            let freq_hz = required_f64_arg(&step.arguments, "freq_hz")?;
            let Some(track) = context.tracks.get_mut(track_id) else {
                return Err(format!("音轨不存在：{track_id}"));
            };
            track
                .fx_chain
                .push(format!("fx.parametric_eq@{freq_hz:.0}Hz"));
            context.revision = context.revision.saturating_add(1);
            Ok(format!(
                "已在音轨 {track_id} 插入参数均衡器（{freq_hz:.0} Hz）"
            ))
        }
        "daw_remove_track" => {
            let track_id = required_str_arg(&step.arguments, "track_id")?;
            if context.tracks.remove(track_id).is_none() {
                return Err(format!("音轨不存在：{track_id}"));
            }
            context.revision = context.revision.saturating_add(1);
            Ok(format!("已删除音轨 {track_id}"))
        }
        "daw_set_tempo" => {
            let tempo_bpm = required_f64_arg(&step.arguments, "tempo_bpm")?;
            context.tempo_bpm = tempo_bpm;
            context.revision = context.revision.saturating_add(1);
            Ok(format!("已将工程速度设置为 {tempo_bpm:.1} BPM"))
        }
        "daw_render_telemetry" => {
            context.flags.insert("telemetry_checked".to_string(), true);
            Ok("已完成声学遥测渲染体检".to_string())
        }
        "daw_export_master" => {
            context.flags.insert("master_exported".to_string(), true);
            Ok("已完成母带音频导出".to_string())
        }
        other => Err(format!("不支持的执行工具：{other}")),
    }
}

fn required_str_arg<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("缺少字符串参数：{key}"))
}

fn required_f64_arg(args: &Value, key: &str) -> Result<f64, String> {
    args.get(key)
        .and_then(Value::as_f64)
        .ok_or_else(|| format!("缺少数值参数：{key}"))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DryRunStepPreview {
    pub step_id: String,
    pub tool_name: String,
    pub risk: WorkflowRiskLevel,
    pub requires_confirmation: bool,
    pub confirmation_decision: StepConfirmationDecision,
    pub preconditions_passed: bool,
    pub safety_passed: bool,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DryRunReport {
    pub plan_id: String,
    pub plan_fingerprint: u64,
    pub effective_risk: WorkflowRiskLevel,
    pub execution_order: Vec<String>,
    pub step_previews: Vec<DryRunStepPreview>,
    pub can_execute_immediately: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkflowExecutionStatus {
    Completed,
    IdempotentReplay,
    PausedForConfirmation,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkflowExecutionReport {
    pub plan_id: String,
    pub status: WorkflowExecutionStatus,
    pub executed_steps: Vec<StepExecutionRecord>,
    pub rolled_back_steps: Vec<String>,
    pub final_revision: u64,
    pub plan_fingerprint: u64,
    pub pending_confirmation_step: Option<String>,
}

#[derive(Debug, Clone)]
struct IdempotencyEntry {
    plan_id: String,
    plan_fingerprint: u64,
    report: WorkflowExecutionReport,
}

#[derive(Debug, Clone)]
pub struct CopilotWorkflowEngine {
    schema_registry: ToolSchemaRegistry,
    idempotency_ledger: BTreeMap<String, IdempotencyEntry>,
}

impl Default for CopilotWorkflowEngine {
    fn default() -> Self {
        Self::new(ToolSchemaRegistry::default_daw_registry())
    }
}

impl CopilotWorkflowEngine {
    pub fn new(schema_registry: ToolSchemaRegistry) -> Self {
        Self {
            schema_registry,
            idempotency_ledger: BTreeMap::new(),
        }
    }

    pub fn schema_registry(&self) -> &ToolSchemaRegistry {
        &self.schema_registry
    }

    pub fn dry_run(
        &self,
        plan: &CopilotWorkflowPlan,
        context: &WorkflowProjectContext,
        gate: &dyn ConfirmationGate,
    ) -> Result<DryRunReport, CopilotWorkflowError> {
        plan.validate_structure()?;
        if let Some(expected_rev) = plan.expected_revision
            && expected_rev != context.revision
        {
            return Err(CopilotWorkflowError::RevisionMismatch {
                expected: expected_rev,
                actual: context.revision,
            });
        }

        let order = plan.topological_order()?;
        let mut simulated_context = context.clone();
        let mut mock = DeterministicMockExecutor::new();
        let mut step_previews = Vec::with_capacity(order.len());
        let mut execution_order = Vec::with_capacity(order.len());
        let mut can_execute_immediately = true;

        for idx in order {
            let step = &plan.steps[idx];
            self.validate_step_schema(step)?;
            check_safety_boundaries(step, &simulated_context)?;
            evaluate_preconditions(step, &simulated_context)?;

            let needs_confirm = step_needs_confirmation(step, plan.confirmation_policy);
            let decision = gate.decide(step, plan.confirmation_policy);
            if decision != StepConfirmationDecision::Approved {
                can_execute_immediately = false;
            }

            let note = match mock.execute_step(step, &mut simulated_context) {
                Ok(rec) => rec.summary,
                Err(reason) => {
                    can_execute_immediately = false;
                    reason
                }
            };

            execution_order.push(step.step_id.clone());
            step_previews.push(DryRunStepPreview {
                step_id: step.step_id.clone(),
                tool_name: step.tool_name.clone(),
                risk: step.risk,
                requires_confirmation: needs_confirm,
                confirmation_decision: decision,
                preconditions_passed: true,
                safety_passed: true,
                note,
            });
        }

        Ok(DryRunReport {
            plan_id: plan.plan_id.clone(),
            plan_fingerprint: plan.canonical_fingerprint(),
            effective_risk: plan.effective_risk(),
            execution_order,
            step_previews,
            can_execute_immediately,
        })
    }

    pub fn execute(
        &mut self,
        plan: &CopilotWorkflowPlan,
        context: &mut WorkflowProjectContext,
        executor: &mut dyn WorkflowStepExecutor,
        gate: &dyn ConfirmationGate,
    ) -> Result<WorkflowExecutionReport, CopilotWorkflowError> {
        plan.validate_structure()?;
        let fingerprint = plan.canonical_fingerprint();

        if let Some(key) = &plan.idempotency_key
            && let Some(entry) = self.idempotency_ledger.get(key)
        {
            if entry.plan_fingerprint == fingerprint {
                let mut replay = entry.report.clone();
                replay.status = WorkflowExecutionStatus::IdempotentReplay;
                return Ok(replay);
            }
            return Err(CopilotWorkflowError::IdempotencyConflict {
                key: key.clone(),
                existing_plan_id: entry.plan_id.clone(),
            });
        }

        if let Some(expected_rev) = plan.expected_revision
            && expected_rev != context.revision
        {
            return Err(CopilotWorkflowError::RevisionMismatch {
                expected: expected_rev,
                actual: context.revision,
            });
        }

        let order = plan.topological_order()?;
        for &idx in &order {
            self.validate_step_schema(&plan.steps[idx])?;
        }

        let mut executed_records: Vec<(usize, StepExecutionRecord)> = Vec::new();

        for idx in order {
            let step = &plan.steps[idx];

            if let Err(err) = check_safety_boundaries(step, context) {
                rollback_executed(plan, &executed_records, context, executor)?;
                return Err(err);
            }

            if let Err(err) = evaluate_preconditions(step, context) {
                rollback_executed(plan, &executed_records, context, executor)?;
                return Err(err);
            }

            match gate.decide(step, plan.confirmation_policy) {
                StepConfirmationDecision::Approved => {}
                StepConfirmationDecision::Pending => {
                    let rolled_back =
                        rollback_executed(plan, &executed_records, context, executor)?;
                    return Ok(WorkflowExecutionReport {
                        plan_id: plan.plan_id.clone(),
                        status: WorkflowExecutionStatus::PausedForConfirmation,
                        executed_steps: Vec::new(),
                        rolled_back_steps: rolled_back,
                        final_revision: context.revision,
                        plan_fingerprint: fingerprint,
                        pending_confirmation_step: Some(step.step_id.clone()),
                    });
                }
                StepConfirmationDecision::Rejected(reason) => {
                    rollback_executed(plan, &executed_records, context, executor)?;
                    return Err(CopilotWorkflowError::ConfirmationRejected {
                        step_id: step.step_id.clone(),
                        reason,
                    });
                }
            }

            match executor.execute_step(step, context) {
                Ok(record) => executed_records.push((idx, record)),
                Err(reason) => {
                    let rolled_back =
                        rollback_executed(plan, &executed_records, context, executor)?;
                    return Err(CopilotWorkflowError::StepExecutionFailed {
                        step_id: step.step_id.clone(),
                        reason,
                        rolled_back_steps: rolled_back,
                    });
                }
            }
        }

        let report = WorkflowExecutionReport {
            plan_id: plan.plan_id.clone(),
            status: WorkflowExecutionStatus::Completed,
            executed_steps: executed_records.into_iter().map(|(_, rec)| rec).collect(),
            rolled_back_steps: Vec::new(),
            final_revision: context.revision,
            plan_fingerprint: fingerprint,
            pending_confirmation_step: None,
        };

        if let Some(key) = &plan.idempotency_key {
            self.idempotency_ledger.insert(
                key.clone(),
                IdempotencyEntry {
                    plan_id: plan.plan_id.clone(),
                    plan_fingerprint: fingerprint,
                    report: report.clone(),
                },
            );
        }

        Ok(report)
    }

    fn validate_step_schema(&self, step: &WorkflowStep) -> Result<(), CopilotWorkflowError> {
        let Some(schema) = self.schema_registry.get(&step.tool_name) else {
            return Err(CopilotWorkflowError::UnknownToolSchema {
                tool_name: step.tool_name.clone(),
            });
        };
        if let Err(violations) = super::schema::validate_tool_arguments(schema, &step.arguments) {
            return Err(CopilotWorkflowError::SchemaValidationFailed {
                step_id: step.step_id.clone(),
                tool_name: step.tool_name.clone(),
                violations,
            });
        }
        Ok(())
    }
}

fn rollback_executed(
    plan: &CopilotWorkflowPlan,
    executed_records: &[(usize, StepExecutionRecord)],
    context: &mut WorkflowProjectContext,
    executor: &mut dyn WorkflowStepExecutor,
) -> Result<Vec<String>, CopilotWorkflowError> {
    let mut rolled_back = Vec::with_capacity(executed_records.len());
    for (idx, record) in executed_records.iter().rev() {
        let step = &plan.steps[*idx];
        executor
            .rollback_step(step, record, context)
            .map_err(|reason| CopilotWorkflowError::RollbackFailed {
                step_id: step.step_id.clone(),
                reason,
            })?;
        rolled_back.push(step.step_id.clone());
    }
    Ok(rolled_back)
}

fn evaluate_preconditions(
    step: &WorkflowStep,
    context: &WorkflowProjectContext,
) -> Result<(), CopilotWorkflowError> {
    for pre in &step.preconditions {
        match pre {
            WorkflowPrecondition::MinTrackCount(min) => {
                if context.tracks.len() < *min {
                    return Err(CopilotWorkflowError::PreconditionFailed {
                        step_id: step.step_id.clone(),
                        reason: format!("当前轨道数 {} 低于最小要求 {}", context.tracks.len(), min),
                    });
                }
            }
            WorkflowPrecondition::MaxTrackCount(max) => {
                if context.tracks.len() > *max {
                    return Err(CopilotWorkflowError::PreconditionFailed {
                        step_id: step.step_id.clone(),
                        reason: format!("当前轨道数 {} 超过最大允许 {}", context.tracks.len(), max),
                    });
                }
            }
            WorkflowPrecondition::TrackExists(track_id) => {
                if !context.tracks.contains_key(track_id) {
                    return Err(CopilotWorkflowError::PreconditionFailed {
                        step_id: step.step_id.clone(),
                        reason: format!("前置音轨不存在：{track_id}"),
                    });
                }
            }
            WorkflowPrecondition::TrackNotFrozen(track_id) => {
                if let Some(track) = context.tracks.get(track_id)
                    && track.frozen
                {
                    return Err(CopilotWorkflowError::PreconditionFailed {
                        step_id: step.step_id.clone(),
                        reason: format!("前置音轨处于冻结写保护状态：{track_id}"),
                    });
                }
            }
            WorkflowPrecondition::ExpectedRevision(expected) => {
                if context.revision != *expected {
                    return Err(CopilotWorkflowError::PreconditionFailed {
                        step_id: step.step_id.clone(),
                        reason: format!(
                            "前置工程版本不匹配：期望 {expected}，实际 {}",
                            context.revision
                        ),
                    });
                }
            }
            WorkflowPrecondition::AcousticTruePeakBelowDb(limit_db) => {
                if context.true_peak_dbtp > *limit_db {
                    return Err(CopilotWorkflowError::PreconditionFailed {
                        step_id: step.step_id.clone(),
                        reason: format!(
                            "真峰值 {:.2} dBTP 超过安全门限 {:.2} dBTP",
                            context.true_peak_dbtp, limit_db
                        ),
                    });
                }
            }
            WorkflowPrecondition::StateFlagEquals { key, expected } => {
                let actual = context.flags.get(key).copied().unwrap_or(false);
                if actual != *expected {
                    return Err(CopilotWorkflowError::PreconditionFailed {
                        step_id: step.step_id.clone(),
                        reason: format!("状态标志 {key} 期望 {expected}，实际 {actual}"),
                    });
                }
            }
        }
    }
    Ok(())
}

fn check_safety_boundaries(
    step: &WorkflowStep,
    context: &WorkflowProjectContext,
) -> Result<(), CopilotWorkflowError> {
    if let Some(track_id) = step.arguments.get("track_id").and_then(Value::as_str)
        && step.risk != WorkflowRiskLevel::ReadOnly
        && let Some(track) = context.tracks.get(track_id)
        && track.frozen
    {
        return Err(CopilotWorkflowError::SafetyBoundaryBlocked {
            step_id: step.step_id.clone(),
            rule: "FROZEN_TRACK_WRITE_PROTECT".to_string(),
            reason: format!("禁止对已冻结音轨 {track_id} 执行写操作"),
        });
    }

    if step.tool_name == "daw_copilot_sandbox_commit_partial" && context.true_peak_dbtp > -0.1 {
        return Err(CopilotWorkflowError::SafetyBoundaryBlocked {
            step_id: step.step_id.clone(),
            rule: "ACOUSTIC_TRUE_PEAK_HARD_GATE".to_string(),
            reason: format!(
                "真峰值 {:.2} dBTP 触发硬削波拦截门禁（上限 -0.10 dBTP）",
                context.true_peak_dbtp
            ),
        });
    }

    if step.tool_name == "daw_export_master" && context.true_peak_dbtp > -0.3 {
        return Err(CopilotWorkflowError::SafetyBoundaryBlocked {
            step_id: step.step_id.clone(),
            rule: "MASTER_EXPORT_HEADROOM_GATE".to_string(),
            reason: format!(
                "母带导出真峰值 {:.2} dBTP 超出安全余量（上限 -0.30 dBTP）",
                context.true_peak_dbtp
            ),
        });
    }

    if step.risk == WorkflowRiskLevel::Destructive && !step.requires_confirmation {
        return Err(CopilotWorkflowError::SafetyBoundaryBlocked {
            step_id: step.step_id.clone(),
            rule: "DESTRUCTIVE_CONFIRMATION_MANDATORY".to_string(),
            reason: "破坏性步骤必须显式声明 requires_confirmation = true".to_string(),
        });
    }

    Ok(())
}
