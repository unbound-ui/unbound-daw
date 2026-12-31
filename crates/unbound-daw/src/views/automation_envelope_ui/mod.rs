pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    render_automation_envelope_draw2d, render_automation_envelope_draw2d_with_theme,
    render_automation_envelope_with_stats,
};
pub use state::{
    AutomationEnvelopeViewModel, AutomationWriteMode, DEFAULT_BEATS_PER_BAR,
    DEFAULT_TICKS_PER_BEAT, DEFAULT_TOUCH_RETURN_MS, EnvelopeLaneSummary, EnvelopeNode,
    EnvelopeRenderStats, EnvelopeSelectionRange, EnvelopeThinningMetrics, EnvelopeUiError,
    MAX_CURVE_SUBDIVISIONS, MAX_DRAW2D_COMMANDS_BUDGET, MAX_VISIBLE_LANES, MAX_VISIBLE_NODES,
};
