pub mod engine;
pub mod limiter;
pub mod nodes;
pub mod plan_layout;
pub mod telemetry;

#[cfg(test)]
mod tests;

pub use engine::ModularRackEngine;
pub use limiter::{sanitize_f32, soft_limit_f32};
pub use nodes::NodeRuntimeState;
pub use plan_layout::{
    CompiledCableEdge, CompiledNodeSpec, CompiledPlanLayout, ExecutionSegment,
    ExecutionSegmentKind, MAX_MACROS, MAX_PARAMS_PER_NODE, MAX_PORTS_PER_NODE, MacroBindingSpec,
    MacroCurve, ModularNodeKind, PlanValidationError, SignalDomain, SoftLimiterConfig,
};
pub use telemetry::{
    MAX_TELEMETRY_PORTS, ModularTelemetrySnapshot, PortLevelSnapshot, SCOPE_CAPACITY,
};
