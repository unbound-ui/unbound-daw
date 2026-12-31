pub mod copy;
pub mod layout;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::{
    UI_COPY_CATALOG, format_blocker_count_zh, format_crc32_zh, format_finding_location_zh,
    format_lufs_tp_zh, format_ratio_zh, format_sha256_short_zh, format_size_bytes_zh,
};
pub use layout::{
    DdpVerifyHitTarget, DdpVerifyPanelLayout, MIN_PANEL_HEIGHT, MIN_PANEL_WIDTH,
    compute_ddp_verify_layout, hit_test_ddp_verify_panel,
};
pub use render::{
    DdpVerifyRenderStats, build_ddp_verify_checklist_commands,
    build_ddp_verify_checklist_commands_with_stats,
};
pub use state::{
    ChecklistGateVerdict, ChecklistIssueSeverity, ChecklistVerdict, DDP_EXPECTED_FILE_COUNT,
    DDP_PLATFORM_TARGET_COUNT, DDP_VERIFY_CHECKLIST_MAX_PRIMITIVES,
    DDP_VERIFY_COMBINED_BUDGET_LIMIT, DDP_VERIFY_MAX_VISIBLE_FINDINGS, DdpChecklistFinding,
    DdpChecklistSummaryCounts, DdpFileCheckRow, DdpFileKind, DdpIntegrityStatus, DdpVerifyAction,
    DdpVerifyChecklistState, DdpVerifyEvent, DeliveryPlatformTarget, FindingFilterMode,
    MASTER_DELIVERY_CONSOLE_BUDGET_REF, PlatformLoudnessSummary,
};
