pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::{UI_COPY_CATALOG, copy_text};
pub use render::build_stipa_ans_monitor_commands;
pub use state::{
    STIPA_ANS_MONITOR_DRAW2D_BUDGET, STIPA_MONITOR_BAND_COUNT, StipaAnsMonitorAction,
    StipaAnsMonitorRenderStats, StipaAnsMonitorState, StipaOctaveBarVm,
    VOICEALARM_COMBINED_DRAW2D_BUDGET, reduce_stipa_ans_monitor_action,
    sample_stipa_ans_monitor_state,
};
