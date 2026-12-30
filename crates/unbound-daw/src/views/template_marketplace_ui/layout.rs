use unbound_ui::math::{Rect, Vec2};

use crate::views::template_marketplace_ui::state::{
    MARKETPLACE_DETAIL_MAX_DEP_ROWS, MARKETPLACE_GRID_COLUMNS, MARKETPLACE_GRID_MAX_VISIBLE_CARDS,
    MarketplaceAction, MarketplaceCategory, MarketplaceInstallState, MarketplaceLicenseTier,
    MarketplaceNavSection, MarketplaceSortKey, TemplateMarketplaceState,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarketplaceCardSlot {
    pub index: usize,
    pub rect: Rect,
    pub badge_rect: Rect,
    pub title_rect: Rect,
    pub meta_rect: Rect,
    pub footer_rect: Rect,
    pub pin_btn_rect: Rect,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MarketplaceLayout {
    pub viewport: Rect,
    pub header_rect: Rect,
    pub search_rect: Rect,
    pub clear_btn_rect: Rect,
    pub license_chips: Vec<(Option<MarketplaceLicenseTier>, Rect)>,
    pub sort_chips: Vec<(MarketplaceSortKey, Rect)>,
    pub nav_panel_rect: Rect,
    pub nav_items: Vec<(MarketplaceNavSection, Rect)>,
    pub category_items: Vec<(MarketplaceCategory, Rect)>,
    pub grid_panel_rect: Rect,
    pub card_slots: Vec<MarketplaceCardSlot>,
    pub prev_page_rect: Rect,
    pub page_indicator_rect: Rect,
    pub next_page_rect: Rect,
    pub detail_panel_rect: Option<Rect>,
    pub detail_close_rect: Option<Rect>,
    pub detail_primary_btn_rect: Option<Rect>,
    pub detail_secondary_btn_rect: Option<Rect>,
    pub detail_dep_rects: Vec<Rect>,
    pub status_strip_rect: Rect,
}

#[must_use]
pub fn point_in_rect(point: Vec2, rect: Rect) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn clamp_rect(rect: Rect, bounds: Rect) -> Rect {
    let min_x = bounds.origin.x;
    let min_y = bounds.origin.y;
    let max_x = bounds.origin.x + bounds.size.x;
    let max_y = bounds.origin.y + bounds.size.y;
    let x = rect.origin.x.clamp(min_x, max_x);
    let y = rect.origin.y.clamp(min_y, max_y);
    let w = rect.size.x.clamp(0.0, (max_x - x).max(0.0));
    let h = rect.size.y.clamp(0.0, (max_y - y).max(0.0));
    Rect::new(x, y, w, h)
}

#[must_use]
pub fn compute_marketplace_layout(
    viewport_size: Vec2,
    detail_open: bool,
    visible_card_count: usize,
    dep_count: usize,
) -> MarketplaceLayout {
    let vw = viewport_size.x.max(640.0);
    let vh = viewport_size.y.max(400.0);
    let viewport = Rect::new(0.0, 0.0, vw, vh);

    let pad = 12.0;
    let gap = 10.0;
    let header_h = 84.0;
    let status_h = 34.0;
    let footer_pager_h = 34.0;

    let header_rect = clamp_rect(Rect::new(pad, pad, vw - pad * 2.0, header_h), viewport);
    let body_top = header_rect.origin.y + header_rect.size.y + gap;
    let status_strip_rect = clamp_rect(
        Rect::new(pad, vh - pad - status_h, vw - pad * 2.0, status_h),
        viewport,
    );
    let body_h = (status_strip_rect.origin.y - gap - body_top).max(160.0);

    let search_w = (header_rect.size.x * 0.30).clamp(180.0, 360.0);
    let search_rect = clamp_rect(
        Rect::new(
            header_rect.origin.x + 12.0,
            header_rect.origin.y + 42.0,
            search_w,
            30.0,
        ),
        header_rect,
    );
    let clear_w = 78.0;
    let clear_btn_rect = clamp_rect(
        Rect::new(
            header_rect.origin.x + header_rect.size.x - clear_w - 12.0,
            header_rect.origin.y + 42.0,
            clear_w,
            30.0,
        ),
        header_rect,
    );

    let lic_options: [Option<MarketplaceLicenseTier>; 5] = [
        None,
        Some(MarketplaceLicenseTier::Free),
        Some(MarketplaceLicenseTier::Educational),
        Some(MarketplaceLicenseTier::Pro),
        Some(MarketplaceLicenseTier::Studio),
    ];
    let mut license_chips = Vec::with_capacity(lic_options.len());
    let mut chip_x = search_rect.origin.x + search_rect.size.x + 12.0;
    let chip_w = 64.0;
    for opt in lic_options {
        let r = clamp_rect(
            Rect::new(chip_x, header_rect.origin.y + 42.0, chip_w, 30.0),
            header_rect,
        );
        license_chips.push((opt, r));
        chip_x += chip_w + 6.0;
    }

    let mut sort_chips = Vec::with_capacity(MarketplaceSortKey::ALL.len());
    let sort_w = 74.0;
    let total_sort_w = MarketplaceSortKey::ALL.len() as f32 * (sort_w + 6.0);
    let mut sort_x = (header_rect.origin.x + header_rect.size.x - total_sort_w - 12.0)
        .max(header_rect.origin.x + 220.0);
    for key in MarketplaceSortKey::ALL {
        let r = clamp_rect(
            Rect::new(sort_x, header_rect.origin.y + 8.0, sort_w, 26.0),
            header_rect,
        );
        sort_chips.push((key, r));
        sort_x += sort_w + 6.0;
    }

    let nav_w = (vw * 0.14).clamp(160.0, 220.0);
    let nav_panel_rect = clamp_rect(Rect::new(pad, body_top, nav_w, body_h), viewport);

    let mut nav_items = Vec::with_capacity(MarketplaceNavSection::ALL.len());
    let mut nav_y = nav_panel_rect.origin.y + 34.0;
    for section in MarketplaceNavSection::ALL {
        let r = clamp_rect(
            Rect::new(
                nav_panel_rect.origin.x + 8.0,
                nav_y,
                nav_panel_rect.size.x - 16.0,
                28.0,
            ),
            nav_panel_rect,
        );
        nav_items.push((section, r));
        nav_y += 32.0;
    }

    let mut category_items = Vec::with_capacity(MarketplaceCategory::ALL.len());
    let mut cat_y = nav_y + 30.0;
    for category in MarketplaceCategory::ALL {
        let r = clamp_rect(
            Rect::new(
                nav_panel_rect.origin.x + 8.0,
                cat_y,
                nav_panel_rect.size.x - 16.0,
                26.0,
            ),
            nav_panel_rect,
        );
        category_items.push((category, r));
        cat_y += 30.0;
    }

    let detail_w = if detail_open {
        (vw * 0.24).clamp(270.0, 380.0)
    } else {
        0.0
    };
    let grid_x = nav_panel_rect.origin.x + nav_panel_rect.size.x + gap;
    let grid_w = (vw - pad - grid_x - if detail_open { detail_w + gap } else { 0.0 }).max(240.0);
    let grid_panel_rect = clamp_rect(Rect::new(grid_x, body_top, grid_w, body_h), viewport);

    let clamped_cards = visible_card_count.min(MARKETPLACE_GRID_MAX_VISIBLE_CARDS);
    let cols = MARKETPLACE_GRID_COLUMNS;
    let rows = MARKETPLACE_GRID_MAX_VISIBLE_CARDS.div_ceil(cols);
    let card_pad = 10.0;
    let card_gap = 10.0;
    let inner_w = (grid_panel_rect.size.x - card_pad * 2.0 - card_gap * (cols as f32 - 1.0))
        .max(cols as f32 * 40.0);
    let card_w = inner_w / cols as f32;
    let pager_top = grid_panel_rect.origin.y + grid_panel_rect.size.y - footer_pager_h - 6.0;
    let inner_h =
        (pager_top - grid_panel_rect.origin.y - card_pad * 2.0 - card_gap * (rows as f32 - 1.0))
            .max(rows as f32 * 40.0);
    let card_h = inner_h / rows as f32;

    let mut card_slots = Vec::with_capacity(clamped_cards);
    for idx in 0..clamped_cards {
        let col = idx % cols;
        let row = idx / cols;
        let x = grid_panel_rect.origin.x + card_pad + col as f32 * (card_w + card_gap);
        let y = grid_panel_rect.origin.y + card_pad + row as f32 * (card_h + card_gap);
        let rect = clamp_rect(Rect::new(x, y, card_w, card_h), grid_panel_rect);
        let badge_rect = clamp_rect(Rect::new(x + 10.0, y + 10.0, 68.0, 20.0), rect);
        let pin_btn_rect = clamp_rect(
            Rect::new(x + rect.size.x - 58.0, y + 10.0, 48.0, 20.0),
            rect,
        );
        let title_rect = clamp_rect(
            Rect::new(x + 10.0, y + 36.0, (rect.size.x - 20.0).max(0.0), 22.0),
            rect,
        );
        let meta_rect = clamp_rect(
            Rect::new(x + 10.0, y + 60.0, (rect.size.x - 20.0).max(0.0), 20.0),
            rect,
        );
        let footer_rect = clamp_rect(
            Rect::new(
                x + 10.0,
                (y + rect.size.y - 26.0).max(y + 78.0),
                (rect.size.x - 20.0).max(0.0),
                18.0,
            ),
            rect,
        );
        card_slots.push(MarketplaceCardSlot {
            index: idx,
            rect,
            badge_rect,
            title_rect,
            meta_rect,
            footer_rect,
            pin_btn_rect,
        });
    }

    let pager_btn_w = 76.0;
    let prev_page_rect = clamp_rect(
        Rect::new(
            grid_panel_rect.origin.x + 12.0,
            pager_top,
            pager_btn_w,
            26.0,
        ),
        grid_panel_rect,
    );
    let next_page_rect = clamp_rect(
        Rect::new(
            grid_panel_rect.origin.x + grid_panel_rect.size.x - pager_btn_w - 12.0,
            pager_top,
            pager_btn_w,
            26.0,
        ),
        grid_panel_rect,
    );
    let page_indicator_rect = clamp_rect(
        Rect::new(
            prev_page_rect.origin.x + prev_page_rect.size.x + 8.0,
            pager_top,
            (next_page_rect.origin.x - prev_page_rect.origin.x - prev_page_rect.size.x - 16.0)
                .max(40.0),
            26.0,
        ),
        grid_panel_rect,
    );

    let (
        detail_panel_rect,
        detail_close_rect,
        detail_primary_btn_rect,
        detail_secondary_btn_rect,
        detail_dep_rects,
    ) = if detail_open {
        let panel = clamp_rect(
            Rect::new(vw - pad - detail_w, body_top, detail_w, body_h),
            viewport,
        );
        let close_rect = clamp_rect(
            Rect::new(
                panel.origin.x + panel.size.x - 62.0,
                panel.origin.y + 10.0,
                52.0,
                24.0,
            ),
            panel,
        );
        let half_w = ((panel.size.x - 32.0) * 0.5).max(80.0);
        let btn_y = panel.origin.y + panel.size.y - 44.0;
        let primary_rect = clamp_rect(Rect::new(panel.origin.x + 12.0, btn_y, half_w, 32.0), panel);
        let secondary_rect = clamp_rect(
            Rect::new(
                panel.origin.x + 20.0 + half_w,
                btn_y,
                (panel.size.x - 32.0 - half_w).max(60.0),
                32.0,
            ),
            panel,
        );
        let max_deps = dep_count.min(MARKETPLACE_DETAIL_MAX_DEP_ROWS);
        let mut dep_rects = Vec::with_capacity(max_deps);
        let mut dep_y = panel.origin.y + 218.0;
        for _ in 0..max_deps {
            if dep_y + 28.0 > btn_y - 8.0 {
                break;
            }
            dep_rects.push(clamp_rect(
                Rect::new(panel.origin.x + 12.0, dep_y, panel.size.x - 24.0, 24.0),
                panel,
            ));
            dep_y += 28.0;
        }
        (
            Some(panel),
            Some(close_rect),
            Some(primary_rect),
            Some(secondary_rect),
            dep_rects,
        )
    } else {
        (None, None, None, None, Vec::new())
    };

    MarketplaceLayout {
        viewport,
        header_rect,
        search_rect,
        clear_btn_rect,
        license_chips,
        sort_chips,
        nav_panel_rect,
        nav_items,
        category_items,
        grid_panel_rect,
        card_slots,
        prev_page_rect,
        page_indicator_rect,
        next_page_rect,
        detail_panel_rect,
        detail_close_rect,
        detail_primary_btn_rect,
        detail_secondary_btn_rect,
        detail_dep_rects,
        status_strip_rect,
    }
}

#[must_use]
pub fn hit_test_marketplace(
    state: &TemplateMarketplaceState,
    viewport_size: Vec2,
    point: Vec2,
) -> Option<MarketplaceAction> {
    let page_items = state.visible_page_listings();
    let dep_count = state
        .selected_listing()
        .map_or(0, |item| item.dependencies.len());
    let layout = compute_marketplace_layout(
        viewport_size,
        state.detail_open,
        page_items.len(),
        dep_count,
    );

    if point_in_rect(point, layout.clear_btn_rect) {
        return Some(MarketplaceAction::ClearFilters);
    }
    for (lic, rect) in &layout.license_chips {
        if point_in_rect(point, *rect) {
            return Some(MarketplaceAction::SelectLicense(*lic));
        }
    }
    for (sort, rect) in &layout.sort_chips {
        if point_in_rect(point, *rect) {
            return Some(MarketplaceAction::SelectSort(*sort));
        }
    }
    for (nav, rect) in &layout.nav_items {
        if point_in_rect(point, *rect) {
            return Some(MarketplaceAction::SelectNav(*nav));
        }
    }
    for (cat, rect) in &layout.category_items {
        if point_in_rect(point, *rect) {
            return Some(MarketplaceAction::SelectCategory(*cat));
        }
    }
    if point_in_rect(point, layout.prev_page_rect) {
        return Some(MarketplaceAction::PrevPage);
    }
    if point_in_rect(point, layout.next_page_rect) {
        return Some(MarketplaceAction::NextPage);
    }
    for slot in &layout.card_slots {
        if let Some(item) = page_items.get(slot.index) {
            if point_in_rect(point, slot.pin_btn_rect) {
                return Some(MarketplaceAction::TogglePin(item.id.clone()));
            }
            if point_in_rect(point, slot.rect) {
                return Some(MarketplaceAction::SelectListing(item.id.clone()));
            }
        }
    }
    if let Some(close_rect) = layout.detail_close_rect
        && point_in_rect(point, close_rect)
    {
        return Some(MarketplaceAction::CloseDetail);
    }
    if let Some(selected) = state.selected_listing() {
        let install_state = state.install_state_of(&selected.id);
        if let Some(primary) = layout.detail_primary_btn_rect
            && point_in_rect(point, primary)
        {
            return Some(match install_state {
                MarketplaceInstallState::Installed => {
                    MarketplaceAction::OpenTemplate(selected.id.clone())
                }
                MarketplaceInstallState::UpdateAvailable => {
                    MarketplaceAction::RequestInstall(selected.id.clone())
                }
                MarketplaceInstallState::Queued => {
                    MarketplaceAction::CancelQueued(selected.id.clone())
                }
                MarketplaceInstallState::VerificationFailed => {
                    MarketplaceAction::RetryVerification(selected.id.clone())
                }
                MarketplaceInstallState::Available
                | MarketplaceInstallState::Downloading
                | MarketplaceInstallState::Verifying => {
                    MarketplaceAction::RequestInstall(selected.id.clone())
                }
            });
        }
        if let Some(secondary) = layout.detail_secondary_btn_rect
            && point_in_rect(point, secondary)
        {
            return Some(match install_state {
                MarketplaceInstallState::Installed | MarketplaceInstallState::UpdateAvailable => {
                    MarketplaceAction::Uninstall(selected.id.clone())
                }
                _ => MarketplaceAction::TogglePin(selected.id.clone()),
            });
        }
    }
    None
}
