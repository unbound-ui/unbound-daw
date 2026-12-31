pub mod copy;
pub mod model;
pub mod render;
pub mod theme;

#[cfg(test)]
mod tests;

pub use copy::{HudCopyEntry, UI_COPY_CATALOG, copy_zh_cn, looper_mode_label, sync_status_label};
pub use model::{
    FOLLOW_HUD_JOINT_BUDGET_LIMIT, FOLLOW_HUD_MAX_DRAW_PRIMITIVES, FOLLOW_HUD_MAX_VISIBLE_QUEUE,
    FollowHudRenderReport, FollowHudSnapshot, FollowHudUiError, FollowQueueItemView,
    SCENE_GRID_BUDGET_REFERENCE,
};
pub use render::{build_follow_hud_commands, render_follow_hud_metrics};
pub use theme::FollowHudTheme;
