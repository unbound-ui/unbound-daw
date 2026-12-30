pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    KEY_AOIP_CLOCK_JITTER_HUD_CANVAS, KEY_AOIP_CLOCK_JITTER_HUD_ROOT,
    build_clock_jitter_hud_commands, build_clock_jitter_hud_commands_with_budget,
    build_clock_jitter_hud_view, handle_redundancy_click,
};
pub use state::{
    AOIP_CLOCK_JITTER_HUD_PRIMITIVE_BUDGET, AoipClockJitterHudLayout, AoipClockJitterHudState,
    ClockJitterHudDrawBudget, JitterHistogramBar, PtpBadgeStatus, RedundancyControlAction,
    RedundancySwitchMode, estimate_clock_jitter_hud_primitives, format_ptp_status_zh,
};
