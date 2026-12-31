use std::fs;
use std::path::Path;

use unbound_ui::math::{Rect, Vec2};

use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::template_marketplace_ui::copy::{
    UI_COPY_CATALOG, format_archive_size_zh, format_download_count_zh, format_price_zh,
    format_rating_zh,
};
use crate::views::template_marketplace_ui::layout::{
    compute_marketplace_layout, hit_test_marketplace,
};
use crate::views::template_marketplace_ui::render::build_template_marketplace_commands_with_stats;
use crate::views::template_marketplace_ui::state::{
    MARKETPLACE_GRID_MAX_VISIBLE_CARDS, MarketplaceAction, MarketplaceCategory, MarketplaceError,
    MarketplaceInstallState, MarketplaceLicenseTier, MarketplaceNavSection, MarketplaceSortKey,
    TEMPLATE_MARKETPLACE_MAX_PRIMITIVES, TemplateMarketplaceState, is_valid_sha256_hex,
};
use crate::views::template_marketplace_ui::theme_bridge::MarketplaceThemeColors;

fn assert_rect_within_viewport(rect: Rect, viewport: Vec2) {
    assert!(rect.origin.x.is_finite() && rect.origin.y.is_finite());
    assert!(rect.size.x.is_finite() && rect.size.y.is_finite());
    assert!(rect.origin.x >= -0.5);
    assert!(rect.origin.y >= -0.5);
    assert!(rect.origin.x + rect.size.x <= viewport.x + 0.5);
    assert!(rect.origin.y + rect.size.y <= viewport.y + 0.5);
}

#[test]
fn all_four_themes_render_distinct_surfaces_with_valid_contrast() {
    let mut canvas_colors = Vec::new();
    let viewport = Vec2::new(1920.0, 1080.0);

    for theme_id in DawThemeId::ALL {
        let colors = MarketplaceThemeColors::for_theme(theme_id);
        canvas_colors.push(colors.canvas_bg);
        let ratio = contrast_ratio(colors.text_primary, colors.panel_bg);
        assert!(ratio >= 4.0);

        let state = TemplateMarketplaceState::new(theme_id);
        let (cmds, stats) = build_template_marketplace_commands_with_stats(&state, viewport);
        assert!(!cmds.is_empty());
        assert_eq!(stats.total_primitives, cmds.len());
        assert!(stats.total_primitives <= TEMPLATE_MARKETPLACE_MAX_PRIMITIVES);
    }

    canvas_colors.sort_by_key(|c| (c.r, c.g, c.b, c.a));
    canvas_colors.dedup();
    assert_eq!(canvas_colors.len(), 4);
}

#[test]
fn primitive_budget_holds_across_viewports_and_expanded_drawer() {
    let viewports = [
        Vec2::new(1280.0, 720.0),
        Vec2::new(1920.0, 1080.0),
        Vec2::new(3840.0, 2160.0),
    ];

    for viewport in viewports {
        for detail_open in [false, true] {
            let mut state = TemplateMarketplaceState::new(DawThemeId::Dark);
            state.detail_open = detail_open;
            let (cmds, stats) = build_template_marketplace_commands_with_stats(&state, viewport);
            assert!(stats.visible_card_count <= MARKETPLACE_GRID_MAX_VISIBLE_CARDS);
            assert_eq!(stats.total_primitives, cmds.len());
            assert!(stats.total_primitives <= TEMPLATE_MARKETPLACE_MAX_PRIMITIVES);
        }
    }
}

#[test]
fn layout_rects_stay_within_viewport_bounds() {
    let viewports = [
        Vec2::new(1280.0, 720.0),
        Vec2::new(1920.0, 1080.0),
        Vec2::new(3840.0, 2160.0),
    ];

    for viewport in viewports {
        let layout = compute_marketplace_layout(viewport, true, 9, 6);
        assert_rect_within_viewport(layout.header_rect, viewport);
        assert_rect_within_viewport(layout.search_rect, viewport);
        assert_rect_within_viewport(layout.clear_btn_rect, viewport);
        assert_rect_within_viewport(layout.nav_panel_rect, viewport);
        assert_rect_within_viewport(layout.grid_panel_rect, viewport);
        assert_rect_within_viewport(layout.prev_page_rect, viewport);
        assert_rect_within_viewport(layout.page_indicator_rect, viewport);
        assert_rect_within_viewport(layout.next_page_rect, viewport);
        assert_rect_within_viewport(layout.status_strip_rect, viewport);

        for slot in &layout.card_slots {
            assert_rect_within_viewport(slot.rect, viewport);
            assert_rect_within_viewport(slot.badge_rect, viewport);
            assert_rect_within_viewport(slot.pin_btn_rect, viewport);
            assert_rect_within_viewport(slot.title_rect, viewport);
            assert_rect_within_viewport(slot.meta_rect, viewport);
            assert_rect_within_viewport(slot.footer_rect, viewport);
        }
        if let Some(detail) = layout.detail_panel_rect {
            assert_rect_within_viewport(detail, viewport);
        }
        for dep_rect in &layout.detail_dep_rects {
            assert_rect_within_viewport(*dep_rect, viewport);
        }
    }
}

#[test]
fn filtering_and_deterministic_sorting_work_across_all_keys() {
    let mut state = TemplateMarketplaceState::new(DawThemeId::Dark);
    assert_eq!(state.filtered_listings().len(), 12);

    assert!(state.apply_action(MarketplaceAction::SelectCategory(
        MarketplaceCategory::PopElectronic
    )));
    assert_eq!(state.filtered_listings().len(), 3);

    assert!(state.apply_action(MarketplaceAction::SelectLicense(Some(
        MarketplaceLicenseTier::Free
    ))));
    assert_eq!(state.filtered_listings().len(), 1);
    assert_eq!(state.filtered_listings()[0].id, "tpl-pop-synthwave");

    assert!(state.apply_action(MarketplaceAction::ClearFilters));
    assert!(state.apply_action(MarketplaceAction::SetKeyword("podcast".to_owned())));
    assert_eq!(state.filtered_listings().len(), 1);
    assert_eq!(state.filtered_listings()[0].id, "tpl-podcast-duo");

    assert!(state.apply_action(MarketplaceAction::ClearFilters));
    assert!(state.apply_action(MarketplaceAction::SelectSort(
        MarketplaceSortKey::RatingDesc
    )));
    let ratings: Vec<u16> = state
        .filtered_listings()
        .iter()
        .map(|item| item.rating_milli)
        .collect();
    assert!(ratings.windows(2).all(|w| w[0] >= w[1]));

    assert!(state.apply_action(MarketplaceAction::SelectSort(
        MarketplaceSortKey::DownloadsDesc
    )));
    let downloads: Vec<u64> = state
        .filtered_listings()
        .iter()
        .map(|item| item.download_count)
        .collect();
    assert!(downloads.windows(2).all(|w| w[0] >= w[1]));

    assert!(state.apply_action(MarketplaceAction::SelectSort(
        MarketplaceSortKey::TrackCountAsc
    )));
    let tracks: Vec<u16> = state
        .filtered_listings()
        .iter()
        .map(|item| item.track_count)
        .collect();
    assert!(tracks.windows(2).all(|w| w[0] <= w[1]));

    assert!(state.apply_action(MarketplaceAction::SelectSort(MarketplaceSortKey::PriceAsc)));
    let prices: Vec<u32> = state
        .filtered_listings()
        .iter()
        .map(|item| item.price_cents_usd)
        .collect();
    assert!(prices.windows(2).all(|w| w[0] <= w[1]));
}

#[test]
fn nav_sections_filter_installed_pinned_and_queue() {
    let mut state = TemplateMarketplaceState::new(DawThemeId::Dark);
    assert!(state.apply_action(MarketplaceAction::SelectNav(
        MarketplaceNavSection::Installed
    )));
    assert_eq!(state.filtered_listings().len(), 2);

    assert!(state.apply_action(MarketplaceAction::SelectNav(MarketplaceNavSection::Pinned)));
    assert_eq!(state.filtered_listings().len(), 2);

    assert!(state.apply_action(MarketplaceAction::SelectNav(MarketplaceNavSection::Queue)));
    assert_eq!(state.filtered_listings().len(), 2);
}

#[test]
fn install_state_machine_enforces_valid_transitions_and_dependencies() {
    let mut state = TemplateMarketplaceState::new(DawThemeId::Dark);

    assert_eq!(
        state.transition_install_state("tpl-rock-live", MarketplaceInstallState::Installed),
        Err(MarketplaceError::InvalidTransition {
            from: MarketplaceInstallState::Available,
            to: MarketplaceInstallState::Installed,
        })
    );
    assert_eq!(
        state.transition_install_state("does-not-exist", MarketplaceInstallState::Queued),
        Err(MarketplaceError::UnknownTemplate)
    );

    assert!(!state.apply_action(MarketplaceAction::RequestInstall(
        "tpl-spatial-atmos".to_owned()
    )));
    assert_eq!(
        state.last_error,
        Some(MarketplaceError::MissingRequiredDependency)
    );

    assert!(state.apply_action(MarketplaceAction::RequestInstall(
        "tpl-rock-live".to_owned()
    )));
    assert_eq!(
        state.install_state_of("tpl-rock-live"),
        MarketplaceInstallState::Queued
    );
    assert!(
        state
            .transition_install_state("tpl-rock-live", MarketplaceInstallState::Downloading)
            .is_ok()
    );
    assert!(
        state
            .transition_install_state("tpl-rock-live", MarketplaceInstallState::Verifying)
            .is_ok()
    );
    assert!(
        state
            .transition_install_state("tpl-rock-live", MarketplaceInstallState::Installed)
            .is_ok()
    );
    assert!(state.installed_versions.contains_key("tpl-rock-live"));
    assert!(state.apply_action(MarketplaceAction::OpenTemplate("tpl-rock-live".to_owned())));
    assert_eq!(state.last_opened_id.as_deref(), Some("tpl-rock-live"));
}

#[test]
fn pagination_caps_visible_cards_and_navigates_cleanly() {
    let mut state = TemplateMarketplaceState::new(DawThemeId::Dark);
    assert_eq!(state.total_pages(), 2);
    assert_eq!(
        state.visible_page_listings().len(),
        MARKETPLACE_GRID_MAX_VISIBLE_CARDS
    );
    assert!(!state.apply_action(MarketplaceAction::PrevPage));
    assert!(state.apply_action(MarketplaceAction::NextPage));
    assert_eq!(state.visible_page_listings().len(), 3);
    assert!(!state.apply_action(MarketplaceAction::NextPage));
    assert!(state.apply_action(MarketplaceAction::PrevPage));
    assert_eq!(state.page_index, 0);
}

#[test]
fn hit_testing_maps_controls_and_cards_accurately() {
    let state = TemplateMarketplaceState::new(DawThemeId::Dark);
    let viewport = Vec2::new(1920.0, 1080.0);
    let page_items = state.visible_page_listings();
    let dep_count = state
        .selected_listing()
        .map_or(0, |item| item.dependencies.len());
    let layout =
        compute_marketplace_layout(viewport, state.detail_open, page_items.len(), dep_count);

    let center = |r: Rect| Vec2::new(r.origin.x + r.size.x * 0.5, r.origin.y + r.size.y * 0.5);

    assert_eq!(
        hit_test_marketplace(&state, viewport, center(layout.clear_btn_rect)),
        Some(MarketplaceAction::ClearFilters)
    );
    assert_eq!(
        hit_test_marketplace(&state, viewport, center(layout.next_page_rect)),
        Some(MarketplaceAction::NextPage)
    );
    if let Some((nav, rect)) = layout.nav_items.get(1) {
        assert_eq!(
            hit_test_marketplace(&state, viewport, center(*rect)),
            Some(MarketplaceAction::SelectNav(*nav))
        );
    }
    if let Some(slot) = layout.card_slots.first() {
        assert_eq!(
            hit_test_marketplace(&state, viewport, center(slot.pin_btn_rect)),
            Some(MarketplaceAction::TogglePin(page_items[0].id.clone()))
        );
        assert_eq!(
            hit_test_marketplace(&state, viewport, center(slot.rect)),
            Some(MarketplaceAction::SelectListing(page_items[0].id.clone()))
        );
    }
    if let Some(close_rect) = layout.detail_close_rect {
        assert_eq!(
            hit_test_marketplace(&state, viewport, center(close_rect)),
            Some(MarketplaceAction::CloseDetail)
        );
    }
}

#[test]
fn factory_listings_have_valid_sha256_and_copy_catalog_is_complete() {
    let state = TemplateMarketplaceState::new(DawThemeId::Dark);
    for item in &state.listings {
        assert!(is_valid_sha256_hex(&item.sha256_hex));
        assert!(item.rating_milli <= 5000);
    }
    assert!(!is_valid_sha256_hex("short"));
    assert!(!is_valid_sha256_hex(
        "ZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZ"
    ));

    assert!(UI_COPY_CATALOG.len() >= 40);
    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.trim().is_empty());
        assert!(!value.trim().is_empty());
    }
    assert_eq!(format_price_zh(0), "免费");
    assert!(format_rating_zh(4850).contains("4.8"));
    assert!(format_download_count_zh(25_000).contains("2.5"));
    assert!(format_archive_size_zh(4_194_304).contains("4"));
}

#[test]
fn module_sources_obey_repository_redlines() {
    let dir = Path::new("crates/unbound-daw/src/views/template_marketplace_ui");
    let prod_files = [
        "mod.rs",
        "copy.rs",
        "theme_bridge.rs",
        "state.rs",
        "layout.rs",
        "render.rs",
    ];
    let slash_slash = concat!("/", "/");
    let rgba_ctor = concat!("Draw2dColor::", "Rgba");
    let hash_map = concat!("Hash", "Map");
    let hash_set = concat!("Hash", "Set");
    let unwrap_call = concat!(".unwrap", "(");
    let expect_call = concat!(".expect", "(");
    let panic_macro = concat!("panic", "!");
    let todo_macro = concat!("todo", "!");
    let unimpl_macro = concat!("unimplemented", "!");
    let unsafe_kw = concat!("un", "safe");
    let extern_kw = concat!("ex", "tern");

    for file in prod_files {
        let path = dir.join(file);
        let Ok(content) = fs::read_to_string(&path) else {
            let alt = Path::new("src/views/template_marketplace_ui").join(file);
            let Ok(alt_content) = fs::read_to_string(&alt) else {
                panic_free_missing(&path);
                continue;
            };
            assert_no_forbidden(
                file,
                &alt_content,
                &[
                    slash_slash,
                    rgba_ctor,
                    hash_map,
                    hash_set,
                    unwrap_call,
                    expect_call,
                    panic_macro,
                    todo_macro,
                    unimpl_macro,
                    unsafe_kw,
                    extern_kw,
                ],
            );
            continue;
        };
        assert_no_forbidden(
            file,
            &content,
            &[
                slash_slash,
                rgba_ctor,
                hash_map,
                hash_set,
                unwrap_call,
                expect_call,
                panic_macro,
                todo_macro,
                unimpl_macro,
                unsafe_kw,
                extern_kw,
            ],
        );
    }
}

fn assert_no_forbidden(file: &str, content: &str, forbidden: &[&str]) {
    for pattern in forbidden {
        assert!(
            !content.contains(pattern),
            "{file} contains forbidden token {pattern}"
        );
    }
}

fn panic_free_missing(path: &Path) {
    assert!(path.exists(), "missing source file");
}
