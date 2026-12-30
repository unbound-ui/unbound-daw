pub mod copy;
pub mod layout;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use copy::{
    UI_COPY_CATALOG, filter_label_zh, format_dc_offset_zh, format_label_zh, format_lra_zh,
    format_lufs_dbtp_zh, format_page_indicator_zh, format_sample_spec_zh, format_silence_window_zh,
    format_summary_counts_zh, severity_label_zh, sign_off_state_label_zh,
};
pub use layout::{
    MasterDeliveryLayout, compute_master_delivery_layout, hit_test_master_delivery_console,
};
pub use render::{
    MasterDeliveryRenderStats, build_master_delivery_console_commands,
    build_master_delivery_console_commands_with_stats,
};
pub use state::{
    MASTER_DELIVERY_COMBINED_BUDGET_LIMIT, MASTER_DELIVERY_CONSOLE_MAX_PRIMITIVES,
    MASTER_DELIVERY_MAX_VISIBLE_ROWS, MasterDeliveryAction, MasterDeliveryConsoleState,
    MasterDeliveryEvent, MasterDeliveryFormat, MasterDeliverySummaryCounts, MasterQcFindingItem,
    MasterSignOffState, MasterTrackQcRow, QcFilterMode, QcIssueSeverity, build_sample_findings,
    build_sample_rows,
};
pub use theme_bridge::MasterDeliveryColors;
