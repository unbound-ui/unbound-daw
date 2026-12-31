use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::template_marketplace_ui::copy::{
    COPY_BADGE_PINNED, COPY_BADGE_VERIFIED, COPY_BTN_CANCEL_QUEUE, COPY_BTN_CLEAR_FILTERS,
    COPY_BTN_CLOSE_DETAIL, COPY_BTN_INSTALL, COPY_BTN_NEXT_PAGE, COPY_BTN_OPEN, COPY_BTN_PIN,
    COPY_BTN_PREV_PAGE, COPY_BTN_RETRY, COPY_BTN_UNINSTALL, COPY_BTN_UNPIN, COPY_BTN_UPDATE,
    COPY_CATEGORY_HEADER, COPY_DEP_MISSING, COPY_DEP_OPTIONAL, COPY_DEP_READY, COPY_DEP_REQUIRED,
    COPY_DETAIL_AUTHOR_PREFIX, COPY_DETAIL_DEPS_EMPTY, COPY_DETAIL_DEPS_HEADER,
    COPY_DETAIL_DIGEST_FAIL, COPY_DETAIL_DIGEST_HEADER, COPY_DETAIL_DIGEST_OK, COPY_DETAIL_EMPTY,
    COPY_DETAIL_MIN_APP_PREFIX, COPY_DETAIL_TITLE, COPY_DETAIL_VERSION_PREFIX, COPY_GRID_EMPTY,
    COPY_LIC_ALL, COPY_MARKETPLACE_SUBTITLE, COPY_MARKETPLACE_TITLE, COPY_META_BPM_UNIT,
    COPY_META_TRACK_UNIT, COPY_NAV_HEADER, COPY_QUEUE_EMPTY_SHORT, COPY_QUEUE_STRIP_PREFIX,
    COPY_SEARCH_PLACEHOLDER, category_label_zh, format_archive_size_zh, format_download_count_zh,
    format_page_indicator_zh, format_price_zh, format_rating_zh, format_result_count_zh,
    install_state_label_zh, license_label_zh, nav_section_label_zh, sort_key_label_zh,
};
use crate::views::template_marketplace_ui::layout::{
    MarketplaceLayout, clamp_rect, compute_marketplace_layout,
};
use crate::views::template_marketplace_ui::state::{
    MARKETPLACE_QUEUE_MAX_VISIBLE_ROWS, MarketplaceInstallState, MarketplaceListingVm,
    TEMPLATE_MARKETPLACE_MAX_PRIMITIVES, TemplateMarketplaceState,
};
use crate::views::template_marketplace_ui::theme_bridge::MarketplaceThemeColors;

pub const KEY_MARKETPLACE_ROOT: &str = "template_marketplace_ui.root";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarketplaceRenderStats {
    pub frame_primitives: usize,
    pub toolbar_primitives: usize,
    pub nav_primitives: usize,
    pub grid_primitives: usize,
    pub detail_primitives: usize,
    pub status_primitives: usize,
    pub total_primitives: usize,
    pub visible_card_count: usize,
}

fn rounded_box(
    rect: Rect,
    radius: f32,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
) -> Draw2dCommand {
    Draw2dCommand::RoundedRect {
        rect,
        radii: [radius; 4],
        fill,
        stroke,
        stroke_width,
        opacity: 1.0,
    }
}

fn state_accent_color(
    state: MarketplaceInstallState,
    colors: &MarketplaceThemeColors,
) -> Draw2dColor {
    match state {
        MarketplaceInstallState::Installed => MarketplaceThemeColors::draw2d(colors.status_success),
        MarketplaceInstallState::UpdateAvailable
        | MarketplaceInstallState::Queued
        | MarketplaceInstallState::Downloading
        | MarketplaceInstallState::Verifying => {
            MarketplaceThemeColors::draw2d(colors.status_warning)
        }
        MarketplaceInstallState::VerificationFailed => {
            MarketplaceThemeColors::draw2d(colors.status_error)
        }
        MarketplaceInstallState::Available => MarketplaceThemeColors::draw2d(colors.accent_primary),
    }
}

fn render_toolbar(
    state: &TemplateMarketplaceState,
    layout: &MarketplaceLayout,
    colors: &MarketplaceThemeColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    let header = layout.header_rect;
    cmds.push(rounded_box(
        header,
        10.0,
        MarketplaceThemeColors::draw2d(colors.panel_bg),
        MarketplaceThemeColors::draw2d(colors.border_subtle),
        1.0,
    ));

    let title_rect = clamp_rect(
        Rect::new(header.origin.x + 12.0, header.origin.y + 8.0, 140.0, 26.0),
        header,
    );
    cmds.push(Draw2dCommand::text(
        title_rect,
        COPY_MARKETPLACE_TITLE,
        15.0,
        MarketplaceThemeColors::draw2d(colors.text_primary),
    ));

    let subtitle_rect = clamp_rect(
        Rect::new(header.origin.x + 148.0, header.origin.y + 11.0, 180.0, 22.0),
        header,
    );
    cmds.push(Draw2dCommand::text(
        subtitle_rect,
        COPY_MARKETPLACE_SUBTITLE,
        11.0,
        MarketplaceThemeColors::draw2d(colors.text_secondary),
    ));

    for (sort_key, rect) in &layout.sort_chips {
        let active = state.query.sort_by == *sort_key;
        let fill = if active {
            MarketplaceThemeColors::draw2d(colors.selection_fill)
        } else {
            MarketplaceThemeColors::draw2d(colors.card_bg)
        };
        let stroke = if active {
            MarketplaceThemeColors::draw2d(colors.selection_border)
        } else {
            MarketplaceThemeColors::draw2d(colors.control_border)
        };
        let text_color = if active {
            MarketplaceThemeColors::draw2d(colors.text_primary)
        } else {
            MarketplaceThemeColors::draw2d(colors.text_secondary)
        };
        cmds.push(rounded_box(*rect, 6.0, fill, stroke, 1.0));
        cmds.push(Draw2dCommand::text(
            clamp_rect(
                Rect::new(
                    rect.origin.x + 6.0,
                    rect.origin.y + 4.0,
                    rect.size.x - 12.0,
                    18.0,
                ),
                *rect,
            ),
            sort_key_label_zh(*sort_key),
            11.0,
            text_color,
        ));
    }

    cmds.push(rounded_box(
        layout.search_rect,
        6.0,
        MarketplaceThemeColors::draw2d(colors.input_bg),
        MarketplaceThemeColors::draw2d(colors.control_border),
        1.0,
    ));
    let search_text = if state.query.keyword.trim().is_empty() {
        COPY_SEARCH_PLACEHOLDER
    } else {
        state.query.keyword.as_str()
    };
    let search_color = if state.query.keyword.trim().is_empty() {
        MarketplaceThemeColors::draw2d(colors.text_disabled)
    } else {
        MarketplaceThemeColors::draw2d(colors.text_primary)
    };
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                layout.search_rect.origin.x + 10.0,
                layout.search_rect.origin.y + 6.0,
                layout.search_rect.size.x - 20.0,
                18.0,
            ),
            layout.search_rect,
        ),
        search_text,
        12.0,
        search_color,
    ));

    for (license_opt, rect) in &layout.license_chips {
        let active = state.query.license == *license_opt;
        let fill = if active {
            MarketplaceThemeColors::draw2d(colors.accent_primary)
        } else {
            MarketplaceThemeColors::draw2d(colors.card_bg)
        };
        let stroke = if active {
            MarketplaceThemeColors::draw2d(colors.focus_ring)
        } else {
            MarketplaceThemeColors::draw2d(colors.border_subtle)
        };
        let text_color = if active {
            MarketplaceThemeColors::draw2d(colors.text_on_accent)
        } else {
            MarketplaceThemeColors::draw2d(colors.text_secondary)
        };
        let label = match license_opt {
            Some(lic) => license_label_zh(*lic),
            None => COPY_LIC_ALL,
        };
        cmds.push(rounded_box(*rect, 6.0, fill, stroke, 1.0));
        cmds.push(Draw2dCommand::text(
            clamp_rect(
                Rect::new(
                    rect.origin.x + 6.0,
                    rect.origin.y + 6.0,
                    rect.size.x - 12.0,
                    18.0,
                ),
                *rect,
            ),
            label,
            11.0,
            text_color,
        ));
    }

    cmds.push(rounded_box(
        layout.clear_btn_rect,
        6.0,
        MarketplaceThemeColors::draw2d(colors.card_elevated_bg),
        MarketplaceThemeColors::draw2d(colors.control_border),
        1.0,
    ));
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                layout.clear_btn_rect.origin.x + 8.0,
                layout.clear_btn_rect.origin.y + 6.0,
                layout.clear_btn_rect.size.x - 16.0,
                18.0,
            ),
            layout.clear_btn_rect,
        ),
        COPY_BTN_CLEAR_FILTERS,
        11.0,
        MarketplaceThemeColors::draw2d(colors.text_primary),
    ));

    cmds.len() - start
}

fn render_nav(
    state: &TemplateMarketplaceState,
    layout: &MarketplaceLayout,
    colors: &MarketplaceThemeColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    let nav = layout.nav_panel_rect;
    cmds.push(rounded_box(
        nav,
        10.0,
        MarketplaceThemeColors::draw2d(colors.panel_bg),
        MarketplaceThemeColors::draw2d(colors.border_subtle),
        1.0,
    ));
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                nav.origin.x + 12.0,
                nav.origin.y + 10.0,
                nav.size.x - 24.0,
                18.0,
            ),
            nav,
        ),
        COPY_NAV_HEADER,
        11.0,
        MarketplaceThemeColors::draw2d(colors.text_secondary),
    ));

    for (section, rect) in &layout.nav_items {
        let active = state.query.nav_section == *section;
        let fill = if active {
            MarketplaceThemeColors::draw2d(colors.selection_fill)
        } else {
            MarketplaceThemeColors::draw2d_alpha(colors.card_bg, 0)
        };
        let stroke = if active {
            MarketplaceThemeColors::draw2d(colors.selection_border)
        } else {
            MarketplaceThemeColors::draw2d_alpha(colors.border_subtle, 0)
        };
        cmds.push(rounded_box(*rect, 6.0, fill, stroke, 1.0));
        cmds.push(Draw2dCommand::text(
            clamp_rect(
                Rect::new(
                    rect.origin.x + 8.0,
                    rect.origin.y + 5.0,
                    rect.size.x - 16.0,
                    18.0,
                ),
                *rect,
            ),
            nav_section_label_zh(*section),
            12.0,
            if active {
                MarketplaceThemeColors::draw2d(colors.text_primary)
            } else {
                MarketplaceThemeColors::draw2d(colors.text_secondary)
            },
        ));
    }

    if let Some((_, first_cat_rect)) = layout.category_items.first() {
        let cat_header_rect = clamp_rect(
            Rect::new(
                nav.origin.x + 12.0,
                first_cat_rect.origin.y - 22.0,
                nav.size.x - 24.0,
                18.0,
            ),
            nav,
        );
        cmds.push(Draw2dCommand::text(
            cat_header_rect,
            COPY_CATEGORY_HEADER,
            11.0,
            MarketplaceThemeColors::draw2d(colors.text_secondary),
        ));
    }

    for (category, rect) in &layout.category_items {
        let active = state.query.category == *category;
        let fill = if active {
            MarketplaceThemeColors::draw2d(colors.accent_soft)
        } else {
            MarketplaceThemeColors::draw2d_alpha(colors.card_bg, 0)
        };
        let stroke = if active {
            MarketplaceThemeColors::draw2d(colors.accent_primary)
        } else {
            MarketplaceThemeColors::draw2d_alpha(colors.border_subtle, 0)
        };
        cmds.push(rounded_box(*rect, 6.0, fill, stroke, 1.0));
        cmds.push(Draw2dCommand::text(
            clamp_rect(
                Rect::new(
                    rect.origin.x + 8.0,
                    rect.origin.y + 4.0,
                    rect.size.x - 16.0,
                    18.0,
                ),
                *rect,
            ),
            category_label_zh(*category),
            11.0,
            if active {
                MarketplaceThemeColors::draw2d(colors.text_primary)
            } else {
                MarketplaceThemeColors::draw2d(colors.text_secondary)
            },
        ));
    }

    cmds.len() - start
}

fn render_grid(
    state: &TemplateMarketplaceState,
    page_items: &[&MarketplaceListingVm],
    layout: &MarketplaceLayout,
    colors: &MarketplaceThemeColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    let grid = layout.grid_panel_rect;
    cmds.push(rounded_box(
        grid,
        10.0,
        MarketplaceThemeColors::draw2d(colors.panel_bg),
        MarketplaceThemeColors::draw2d(colors.border_subtle),
        1.0,
    ));

    if page_items.is_empty() {
        cmds.push(Draw2dCommand::text(
            clamp_rect(
                Rect::new(
                    grid.origin.x + 24.0,
                    grid.origin.y + 48.0,
                    grid.size.x - 48.0,
                    28.0,
                ),
                grid,
            ),
            COPY_GRID_EMPTY,
            13.0,
            MarketplaceThemeColors::draw2d(colors.text_secondary),
        ));
    } else {
        for slot in &layout.card_slots {
            let Some(item) = page_items.get(slot.index) else {
                continue;
            };
            let selected = state.selected_id.as_deref() == Some(item.id.as_str());
            let install_state = state.install_state_of(&item.id);
            let pinned = state.is_pinned(&item.id);
            let badge_color = state_accent_color(install_state, colors);

            cmds.push(rounded_box(
                slot.rect,
                8.0,
                if selected {
                    MarketplaceThemeColors::draw2d(colors.card_elevated_bg)
                } else {
                    MarketplaceThemeColors::draw2d(colors.card_bg)
                },
                if selected {
                    MarketplaceThemeColors::draw2d(colors.focus_ring)
                } else {
                    MarketplaceThemeColors::draw2d(colors.border_subtle)
                },
                if selected { 1.5 } else { 1.0 },
            ));

            cmds.push(rounded_box(
                slot.badge_rect,
                4.0,
                badge_color,
                badge_color,
                0.0,
            ));
            cmds.push(Draw2dCommand::text(
                clamp_rect(
                    Rect::new(
                        slot.badge_rect.origin.x + 6.0,
                        slot.badge_rect.origin.y + 2.0,
                        slot.badge_rect.size.x - 12.0,
                        16.0,
                    ),
                    slot.badge_rect,
                ),
                install_state_label_zh(install_state),
                10.0,
                MarketplaceThemeColors::draw2d(colors.text_on_accent),
            ));

            cmds.push(rounded_box(
                slot.pin_btn_rect,
                4.0,
                if pinned {
                    MarketplaceThemeColors::draw2d(colors.accent_soft)
                } else {
                    MarketplaceThemeColors::draw2d(colors.panel_bg)
                },
                if pinned {
                    MarketplaceThemeColors::draw2d(colors.accent_primary)
                } else {
                    MarketplaceThemeColors::draw2d(colors.control_border)
                },
                1.0,
            ));
            cmds.push(Draw2dCommand::text(
                clamp_rect(
                    Rect::new(
                        slot.pin_btn_rect.origin.x + 6.0,
                        slot.pin_btn_rect.origin.y + 2.0,
                        slot.pin_btn_rect.size.x - 12.0,
                        16.0,
                    ),
                    slot.pin_btn_rect,
                ),
                if pinned {
                    COPY_BADGE_PINNED
                } else {
                    COPY_BTN_PIN
                },
                10.0,
                MarketplaceThemeColors::draw2d(colors.text_primary),
            ));

            cmds.push(Draw2dCommand::text(
                slot.title_rect,
                item.title.as_str(),
                13.0,
                MarketplaceThemeColors::draw2d(colors.text_primary),
            ));

            let meta_line = format!(
                "{} · {} {} · {} {}",
                category_label_zh(item.category),
                item.track_count,
                COPY_META_TRACK_UNIT,
                item.bpm,
                COPY_META_BPM_UNIT,
            );
            cmds.push(Draw2dCommand::text(
                slot.meta_rect,
                meta_line,
                11.0,
                MarketplaceThemeColors::draw2d(colors.text_secondary),
            ));

            let footer_line = format!(
                "{} · {} · {}",
                license_label_zh(item.license),
                format_price_zh(item.price_cents_usd),
                format_rating_zh(item.rating_milli),
            );
            cmds.push(Draw2dCommand::text(
                slot.footer_rect,
                footer_line,
                10.0,
                MarketplaceThemeColors::draw2d(colors.text_secondary),
            ));
        }
    }

    cmds.push(rounded_box(
        layout.prev_page_rect,
        6.0,
        MarketplaceThemeColors::draw2d(colors.card_bg),
        MarketplaceThemeColors::draw2d(colors.control_border),
        1.0,
    ));
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                layout.prev_page_rect.origin.x + 12.0,
                layout.prev_page_rect.origin.y + 4.0,
                layout.prev_page_rect.size.x - 24.0,
                18.0,
            ),
            layout.prev_page_rect,
        ),
        COPY_BTN_PREV_PAGE,
        11.0,
        MarketplaceThemeColors::draw2d(colors.text_primary),
    ));

    let total_pages = state.total_pages();
    let result_count = state.filtered_listings().len();
    let pager_label = format!(
        "{} · {}",
        format_page_indicator_zh(state.page_index, total_pages),
        format_result_count_zh(result_count),
    );
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                layout.page_indicator_rect.origin.x + 6.0,
                layout.page_indicator_rect.origin.y + 4.0,
                layout.page_indicator_rect.size.x - 12.0,
                18.0,
            ),
            layout.page_indicator_rect,
        ),
        pager_label,
        11.0,
        MarketplaceThemeColors::draw2d(colors.text_secondary),
    ));

    cmds.push(rounded_box(
        layout.next_page_rect,
        6.0,
        MarketplaceThemeColors::draw2d(colors.card_bg),
        MarketplaceThemeColors::draw2d(colors.control_border),
        1.0,
    ));
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                layout.next_page_rect.origin.x + 12.0,
                layout.next_page_rect.origin.y + 4.0,
                layout.next_page_rect.size.x - 24.0,
                18.0,
            ),
            layout.next_page_rect,
        ),
        COPY_BTN_NEXT_PAGE,
        11.0,
        MarketplaceThemeColors::draw2d(colors.text_primary),
    ));

    cmds.len() - start
}

fn render_detail(
    state: &TemplateMarketplaceState,
    layout: &MarketplaceLayout,
    colors: &MarketplaceThemeColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let Some(panel) = layout.detail_panel_rect else {
        return 0;
    };
    let start = cmds.len();
    cmds.push(rounded_box(
        panel,
        10.0,
        MarketplaceThemeColors::draw2d(colors.panel_bg),
        MarketplaceThemeColors::draw2d(colors.border_strong),
        1.0,
    ));

    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(panel.origin.x + 12.0, panel.origin.y + 12.0, 120.0, 20.0),
            panel,
        ),
        COPY_DETAIL_TITLE,
        13.0,
        MarketplaceThemeColors::draw2d(colors.text_primary),
    ));

    if let Some(close_rect) = layout.detail_close_rect {
        cmds.push(rounded_box(
            close_rect,
            6.0,
            MarketplaceThemeColors::draw2d(colors.card_bg),
            MarketplaceThemeColors::draw2d(colors.control_border),
            1.0,
        ));
        cmds.push(Draw2dCommand::text(
            clamp_rect(
                Rect::new(
                    close_rect.origin.x + 10.0,
                    close_rect.origin.y + 3.0,
                    close_rect.size.x - 20.0,
                    18.0,
                ),
                close_rect,
            ),
            COPY_BTN_CLOSE_DETAIL,
            11.0,
            MarketplaceThemeColors::draw2d(colors.text_secondary),
        ));
    }

    let Some(selected) = state.selected_listing() else {
        cmds.push(Draw2dCommand::text(
            clamp_rect(
                Rect::new(
                    panel.origin.x + 12.0,
                    panel.origin.y + 52.0,
                    panel.size.x - 24.0,
                    40.0,
                ),
                panel,
            ),
            COPY_DETAIL_EMPTY,
            12.0,
            MarketplaceThemeColors::draw2d(colors.text_secondary),
        ));
        return cmds.len() - start;
    };

    let install_state = state.install_state_of(&selected.id);
    let content_w = (panel.size.x - 24.0).max(60.0);

    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                panel.origin.x + 12.0,
                panel.origin.y + 44.0,
                content_w,
                22.0,
            ),
            panel,
        ),
        selected.title.as_str(),
        14.0,
        MarketplaceThemeColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                panel.origin.x + 12.0,
                panel.origin.y + 68.0,
                content_w,
                20.0,
            ),
            panel,
        ),
        format!(
            "{}：{} · {}：{}",
            COPY_DETAIL_AUTHOR_PREFIX,
            selected.author,
            COPY_DETAIL_VERSION_PREFIX,
            selected.package_version
        ),
        11.0,
        MarketplaceThemeColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                panel.origin.x + 12.0,
                panel.origin.y + 90.0,
                content_w,
                20.0,
            ),
            panel,
        ),
        format!(
            "{}：{} · {} · {}",
            COPY_DETAIL_MIN_APP_PREFIX,
            selected.min_app_version,
            format_archive_size_zh(selected.archive_bytes),
            format_download_count_zh(selected.download_count)
        ),
        11.0,
        MarketplaceThemeColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                panel.origin.x + 12.0,
                panel.origin.y + 114.0,
                content_w,
                24.0,
            ),
            panel,
        ),
        selected.summary.as_str(),
        11.0,
        MarketplaceThemeColors::draw2d(colors.text_primary),
    ));

    let digest_box = clamp_rect(
        Rect::new(
            panel.origin.x + 12.0,
            panel.origin.y + 144.0,
            content_w,
            42.0,
        ),
        panel,
    );
    let digest_color = if selected.sha256_verified {
        MarketplaceThemeColors::draw2d(colors.status_success)
    } else {
        MarketplaceThemeColors::draw2d(colors.status_error)
    };
    cmds.push(rounded_box(
        digest_box,
        6.0,
        MarketplaceThemeColors::draw2d(colors.card_bg),
        digest_color,
        1.0,
    ));
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                digest_box.origin.x + 8.0,
                digest_box.origin.y + 4.0,
                content_w - 16.0,
                16.0,
            ),
            digest_box,
        ),
        format!(
            "{}：{}",
            COPY_DETAIL_DIGEST_HEADER,
            if selected.sha256_verified {
                COPY_DETAIL_DIGEST_OK
            } else {
                COPY_DETAIL_DIGEST_FAIL
            }
        ),
        11.0,
        digest_color,
    ));
    let digest_short = if selected.sha256_hex.len() >= 16 {
        &selected.sha256_hex[..16]
    } else {
        selected.sha256_hex.as_str()
    };
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                digest_box.origin.x + 8.0,
                digest_box.origin.y + 22.0,
                content_w - 16.0,
                16.0,
            ),
            digest_box,
        ),
        format!("{COPY_BADGE_VERIFIED} {digest_short}"),
        10.0,
        MarketplaceThemeColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                panel.origin.x + 12.0,
                panel.origin.y + 194.0,
                content_w,
                18.0,
            ),
            panel,
        ),
        COPY_DETAIL_DEPS_HEADER,
        11.0,
        MarketplaceThemeColors::draw2d(colors.text_secondary),
    ));

    if selected.dependencies.is_empty() {
        cmds.push(Draw2dCommand::text(
            clamp_rect(
                Rect::new(
                    panel.origin.x + 12.0,
                    panel.origin.y + 218.0,
                    content_w,
                    22.0,
                ),
                panel,
            ),
            COPY_DETAIL_DEPS_EMPTY,
            11.0,
            MarketplaceThemeColors::draw2d(colors.status_success),
        ));
    } else {
        for (idx, dep_rect) in layout.detail_dep_rects.iter().enumerate() {
            let Some(dep) = selected.dependencies.get(idx) else {
                continue;
            };
            let dep_color = if dep.satisfied {
                MarketplaceThemeColors::draw2d(colors.status_success)
            } else if dep.required {
                MarketplaceThemeColors::draw2d(colors.status_error)
            } else {
                MarketplaceThemeColors::draw2d(colors.status_warning)
            };
            cmds.push(rounded_box(
                *dep_rect,
                5.0,
                MarketplaceThemeColors::draw2d(colors.card_bg),
                dep_color,
                1.0,
            ));
            let dep_line = format!(
                "{} · {} · {}",
                dep.display_name,
                if dep.required {
                    COPY_DEP_REQUIRED
                } else {
                    COPY_DEP_OPTIONAL
                },
                if dep.satisfied {
                    COPY_DEP_READY
                } else {
                    COPY_DEP_MISSING
                }
            );
            cmds.push(Draw2dCommand::text(
                clamp_rect(
                    Rect::new(
                        dep_rect.origin.x + 8.0,
                        dep_rect.origin.y + 4.0,
                        dep_rect.size.x - 16.0,
                        16.0,
                    ),
                    *dep_rect,
                ),
                dep_line,
                10.0,
                MarketplaceThemeColors::draw2d(colors.text_primary),
            ));
        }
    }

    if let Some(primary) = layout.detail_primary_btn_rect {
        let primary_label = match install_state {
            MarketplaceInstallState::Installed => COPY_BTN_OPEN,
            MarketplaceInstallState::UpdateAvailable => COPY_BTN_UPDATE,
            MarketplaceInstallState::Queued => COPY_BTN_CANCEL_QUEUE,
            MarketplaceInstallState::VerificationFailed => COPY_BTN_RETRY,
            MarketplaceInstallState::Available
            | MarketplaceInstallState::Downloading
            | MarketplaceInstallState::Verifying => COPY_BTN_INSTALL,
        };
        let btn_fill = state_accent_color(install_state, colors);
        cmds.push(rounded_box(primary, 6.0, btn_fill, btn_fill, 0.0));
        cmds.push(Draw2dCommand::text(
            clamp_rect(
                Rect::new(
                    primary.origin.x + 10.0,
                    primary.origin.y + 7.0,
                    primary.size.x - 20.0,
                    18.0,
                ),
                primary,
            ),
            primary_label,
            12.0,
            MarketplaceThemeColors::draw2d(colors.text_on_accent),
        ));
    }

    if let Some(secondary) = layout.detail_secondary_btn_rect {
        let secondary_label = match install_state {
            MarketplaceInstallState::Installed | MarketplaceInstallState::UpdateAvailable => {
                COPY_BTN_UNINSTALL
            }
            _ => {
                if state.is_pinned(&selected.id) {
                    COPY_BTN_UNPIN
                } else {
                    COPY_BTN_PIN
                }
            }
        };
        cmds.push(rounded_box(
            secondary,
            6.0,
            MarketplaceThemeColors::draw2d(colors.card_elevated_bg),
            MarketplaceThemeColors::draw2d(colors.control_border),
            1.0,
        ));
        cmds.push(Draw2dCommand::text(
            clamp_rect(
                Rect::new(
                    secondary.origin.x + 10.0,
                    secondary.origin.y + 7.0,
                    secondary.size.x - 20.0,
                    18.0,
                ),
                secondary,
            ),
            secondary_label,
            12.0,
            MarketplaceThemeColors::draw2d(colors.text_primary),
        ));
    }

    cmds.len() - start
}

fn render_status_strip(
    state: &TemplateMarketplaceState,
    layout: &MarketplaceLayout,
    colors: &MarketplaceThemeColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    let strip = layout.status_strip_rect;
    cmds.push(rounded_box(
        strip,
        8.0,
        MarketplaceThemeColors::draw2d(colors.panel_bg),
        MarketplaceThemeColors::draw2d(colors.border_subtle),
        1.0,
    ));

    let text = if state.install_queue.is_empty() {
        format!(
            "{}：{} · {} {} · {} {}",
            COPY_QUEUE_STRIP_PREFIX,
            COPY_QUEUE_EMPTY_SHORT,
            nav_section_label_zh(
                crate::views::template_marketplace_ui::state::MarketplaceNavSection::Installed
            ),
            state.installed_count(),
            nav_section_label_zh(
                crate::views::template_marketplace_ui::state::MarketplaceNavSection::Pinned
            ),
            state.pinned_count(),
        )
    } else {
        let preview_count = state
            .install_queue
            .len()
            .min(MARKETPLACE_QUEUE_MAX_VISIBLE_ROWS);
        format!(
            "{}：{} 个排队（展示 {} 项）",
            COPY_QUEUE_STRIP_PREFIX,
            state.queue_count(),
            preview_count,
        )
    };
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                strip.origin.x + 12.0,
                strip.origin.y + 8.0,
                strip.size.x - 24.0,
                18.0,
            ),
            strip,
        ),
        text,
        11.0,
        MarketplaceThemeColors::draw2d(colors.text_secondary),
    ));

    cmds.len() - start
}

#[must_use]
pub fn build_template_marketplace_commands(
    state: &TemplateMarketplaceState,
    viewport_size: Vec2,
) -> Vec<Draw2dCommand> {
    build_template_marketplace_commands_with_stats(state, viewport_size).0
}

#[must_use]
pub fn build_template_marketplace_commands_with_stats(
    state: &TemplateMarketplaceState,
    viewport_size: Vec2,
) -> (Vec<Draw2dCommand>, MarketplaceRenderStats) {
    let colors = MarketplaceThemeColors::for_theme(state.theme_id);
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

    let mut cmds = Vec::with_capacity(320);
    cmds.push(Draw2dCommand::Rect {
        rect: layout.viewport,
        fill: MarketplaceThemeColors::draw2d(colors.canvas_bg),
        stroke: MarketplaceThemeColors::draw2d_alpha(colors.canvas_bg, 0),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    let frame_primitives = cmds.len();
    let toolbar_primitives = render_toolbar(state, &layout, &colors, &mut cmds);
    let nav_primitives = render_nav(state, &layout, &colors, &mut cmds);
    let grid_primitives = render_grid(state, &page_items, &layout, &colors, &mut cmds);
    let detail_primitives = render_detail(state, &layout, &colors, &mut cmds);
    let status_primitives = render_status_strip(state, &layout, &colors, &mut cmds);

    if cmds.len() > TEMPLATE_MARKETPLACE_MAX_PRIMITIVES {
        cmds.truncate(TEMPLATE_MARKETPLACE_MAX_PRIMITIVES);
    }

    let stats = MarketplaceRenderStats {
        frame_primitives,
        toolbar_primitives,
        nav_primitives,
        grid_primitives,
        detail_primitives,
        status_primitives,
        total_primitives: cmds.len(),
        visible_card_count: page_items.len(),
    };
    (cmds, stats)
}
