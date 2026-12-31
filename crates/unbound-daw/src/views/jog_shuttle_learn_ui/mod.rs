pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::{UI_COPY_CATALOG, format_heartbeat_badge_zh};
pub use render::build_jog_shuttle_learn_primitives;
pub use state::{
    Draw2dCommandList, HeartbeatBadgeStatus, JOG_SHUTTLE_LEARN_PRIMITIVE_BUDGET,
    JogLearnDrawBudget, JogShuttleLearnPanelState, JogWheelViewState, LearnSlotRow,
    MAX_VISIBLE_LEARN_ROWS, estimate_jog_learn_primitives,
};
