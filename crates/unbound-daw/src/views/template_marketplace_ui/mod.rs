pub mod copy;
pub mod layout;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use copy::{
    UI_COPY_CATALOG, category_label_zh, format_archive_size_zh, format_download_count_zh,
    format_page_indicator_zh, format_price_zh, format_rating_zh, format_result_count_zh,
    install_state_label_zh, license_label_zh, nav_section_label_zh, sort_key_label_zh,
};
pub use layout::{
    MarketplaceCardSlot, MarketplaceLayout, compute_marketplace_layout, hit_test_marketplace,
};
pub use render::{
    KEY_MARKETPLACE_ROOT, MarketplaceRenderStats, build_template_marketplace_commands,
    build_template_marketplace_commands_with_stats,
};
pub use state::{
    MARKETPLACE_DETAIL_MAX_DEP_ROWS, MARKETPLACE_GRID_COLUMNS, MARKETPLACE_GRID_MAX_VISIBLE_CARDS,
    MARKETPLACE_QUEUE_MAX_VISIBLE_ROWS, MarketplaceAction, MarketplaceCategory,
    MarketplaceDependencyVm, MarketplaceError, MarketplaceInstallState, MarketplaceLicenseTier,
    MarketplaceListingVm, MarketplaceNavSection, MarketplaceQueryVm, MarketplaceSortKey,
    TEMPLATE_MARKETPLACE_MAX_PRIMITIVES, TemplateMarketplaceState,
    build_factory_marketplace_listings, is_valid_sha256_hex,
};
pub use theme_bridge::MarketplaceThemeColors;
