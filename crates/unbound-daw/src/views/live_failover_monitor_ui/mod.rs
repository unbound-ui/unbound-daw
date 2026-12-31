pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::{UI_COPY_CATALOG, copy_text};
pub use render::{render_live_failover_monitor_scene, render_live_failover_monitor_with_tokens};
pub use state::{
    DEFAULT_HUD_HEIGHT_PX, DEFAULT_HUD_WIDTH_PX, Draw2dScene, FailoverEventSeverity,
    FailoverEventVm, FailoverHudAction, FailoverLinkState, FailoverMachineVm,
    LIVE_FAILOVER_HUD_MAX_PRIMITIVES, LIVE_FAILOVER_MAX_EVENTS, LIVE_FAILOVER_MAX_TIMELINE_POINTS,
    LiveFailoverMonitorVm, LiveFailoverRenderStats, MachineHealthStatus, MachineRole,
    TransitionMode, TransitionSampleVm,
};
