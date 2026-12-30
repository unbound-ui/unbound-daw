pub mod engine;
pub mod error;
pub mod eval_bench;
pub mod plan;
pub mod schema;

#[cfg(test)]
mod tests;

pub use engine::{
    AutoApproveAllGate, ConfirmationGate, CopilotWorkflowEngine, DeterministicMockExecutor,
    DryRunReport, DryRunStepPreview, ScriptedConfirmationGate, StepConfirmationDecision,
    StepExecutionRecord, StrictPolicyGate, TrackContextSnapshot, WorkflowExecutionReport,
    WorkflowExecutionStatus, WorkflowProjectContext, WorkflowStepExecutor, step_needs_confirmation,
};
pub use error::CopilotWorkflowError;
pub use eval_bench::{
    EvalBenchSummary, EvalCase, EvalCaseCategory, EvalCaseResult, EvalExpectation,
    default_daw_eval_cases, run_offline_eval_bench,
};
pub use plan::{
    ConfirmationPolicy, CopilotWorkflowPlan, MAX_WORKFLOW_STEPS, WorkflowPrecondition,
    WorkflowRiskLevel, WorkflowStep,
};
pub use schema::{
    ParamFieldSpec, ParamFieldType, SchemaViolation, SchemaViolationKind, ToolParamSchema,
    ToolSchemaRegistry, validate_tool_arguments,
};
