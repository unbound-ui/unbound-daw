pub mod fsm;
pub mod rdp;
pub mod types;

#[cfg(test)]
mod tests;

pub use fsm::{AutomationLaneFsm, AutomationModeBank};
pub use rdp::{max_vertical_error_against, thin_recorded_points};
pub use types::{
    AutomationCurveShape, AutomationEvalInput, AutomationEvalOutput, AutomationEvalSource,
    AutomationFsmConfig, AutomationFsmError, AutomationLaneSnapshot, AutomationMode,
    AutomationPassCommit, AutomationPassState, AutomationRecordedPoint, AutomationTargetRef,
    AutomationWritePhase, DEFAULT_EPSILON, DEFAULT_MAX_PASS_POINTS, DEFAULT_RDP_TOLERANCE,
    DEFAULT_SAMPLE_RATE_HZ, DEFAULT_TOUCH_RETURN_MS, SUBNORMAL_FLUSH_THRESHOLD, TrimCombineMode,
};
