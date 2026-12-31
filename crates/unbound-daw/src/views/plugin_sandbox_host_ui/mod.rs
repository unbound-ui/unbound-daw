pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::{UI_COPY_CATALOG, copy_text, status_badge_label_zh};
pub use render::{
    KEY_SANDBOX_HOST_CANVAS, KEY_SANDBOX_HOST_ROOT, SandboxHostRenderStats, SandboxHostThemeColors,
    build_sandbox_host_commands, build_sandbox_host_commands_with_stats,
    build_sandbox_host_layout_metrics, build_sandbox_host_view, hit_test_sandbox_host,
};
pub use state::{
    HostSlotCardModel, HostSlotStatusBadge, MAX_VISIBLE_PERMISSION_BADGES, MAX_VISIBLE_SLOTS,
    PluginSandboxHostAction, PluginSandboxHostUiState, SANDBOX_HOST_PRIMITIVE_BUDGET,
    SandboxHostLayout, SlotCardRects, apply_sandbox_host_action, sample_sixteen_slot_state,
    visible_slots,
};
