pub mod acoustic_preview;
pub mod executor;
pub mod schema;
pub mod types;
pub mod validator;
pub mod window_selector;

#[cfg(test)]
mod tests;

pub use acoustic_preview::{AcousticPreviewSnapshot, render_preview_comparison};
pub use executor::{BatchPlanGateway, approve_macro_plan, preview_macro_plan};
pub use schema::{TOOL_BATCH_PLAN_APPROVE, TOOL_BATCH_PLAN_PREVIEW, batch_plan_tool_descriptors};
pub use types::{
    BatchPlanApproveRequest, BatchPlanApproveResponse, BatchPlanError, BatchPlanPreviewResponse,
    BatchPlanStepReport, DEFAULT_PREVIEW_SAMPLE_RATE_HZ, DEFAULT_PREVIEW_WINDOW_SECS,
    HARD_MAX_PREVIEW_WINDOW_SECS, MAX_PLAN_COMMANDS, MAX_PLAN_STEPS, MAX_PREVIEW_SAMPLE_RATE_HZ,
    MIN_PREVIEW_SAMPLE_RATE_HZ, MacroPlanPhase, MacroPlanStep, MacroPlanSubmission,
    PreviewWindowBounds, PreviewWindowPolicy,
};
pub use validator::{ValidatedMacroPlan, classify_command_risk, validate_macro_plan};
pub use window_selector::select_preview_window;
