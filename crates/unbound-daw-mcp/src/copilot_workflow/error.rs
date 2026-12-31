use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::plan::WorkflowRiskLevel;
use super::schema::SchemaViolation;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Error)]
pub enum CopilotWorkflowError {
    #[error("工作流计划 ID 不能为空")]
    EmptyPlanId,
    #[error("工作流步骤列表不能为空")]
    EmptySteps,
    #[error("工作流步骤数量超限：实际 {actual}，上限 {max}")]
    TooManySteps { actual: usize, max: usize },
    #[error("工作流存在重复步骤 ID：{step_id}")]
    DuplicateStepId { step_id: String },
    #[error("步骤 {step_id} 引用了不存在的前置依赖步骤：{depends_on}")]
    UnknownDependency { step_id: String, depends_on: String },
    #[error("工作流依赖图存在循环依赖，涉及步骤：{cycle_step_id}")]
    CyclicDependency { cycle_step_id: String },
    #[error("步骤 {step_id} 前置条件校验失败：{reason}")]
    PreconditionFailed { step_id: String, reason: String },
    #[error("未注册的 MCP 工具 Schema：{tool_name}")]
    UnknownToolSchema { tool_name: String },
    #[error("步骤 {step_id} 工具 {tool_name} 参数 Schema 校验失败")]
    SchemaValidationFailed {
        step_id: String,
        tool_name: String,
        violations: Vec<SchemaViolation>,
    },
    #[error("步骤 {step_id} 需要人工确认门禁（风险等级：{risk:?}）：{reason}")]
    ConfirmationRequired {
        step_id: String,
        risk: WorkflowRiskLevel,
        reason: String,
    },
    #[error("步骤 {step_id} 已被确认门禁拒绝：{reason}")]
    ConfirmationRejected { step_id: String, reason: String },
    #[error("步骤 {step_id} 触发安全边界拦截（规则 {rule}）：{reason}")]
    SafetyBoundaryBlocked {
        step_id: String,
        rule: String,
        reason: String,
    },
    #[error("步骤 {step_id} 执行失败（{reason}），已自动回滚 {} 个步骤", rolled_back_steps.len())]
    StepExecutionFailed {
        step_id: String,
        reason: String,
        rolled_back_steps: Vec<String>,
    },
    #[error("步骤 {step_id} 自动回滚失败：{reason}")]
    RollbackFailed { step_id: String, reason: String },
    #[error("工程修订版本冲突：期望 {expected}，实际 {actual}")]
    RevisionMismatch { expected: u64, actual: u64 },
    #[error("幂等键 {key} 已绑定至不同计划（已有计划 {existing_plan_id}）")]
    IdempotencyConflict {
        key: String,
        existing_plan_id: String,
    },
}
