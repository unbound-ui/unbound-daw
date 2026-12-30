use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::startup_launchpad_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_BOOTSTRAP_IDLE, COPY_BOOTSTRAP_PLAYING,
    COPY_BOOTSTRAP_READY, COPY_BOOTSTRAP_SYNTHESIZING, COPY_BOOTSTRAP_VERIFYING,
    COPY_BTN_AUDITION_DEMO, COPY_BTN_BOOTSTRAP_DEMO, COPY_BTN_CLOSE_LAUNCHPAD,
    COPY_BTN_CREATE_PROJECT, COPY_BTN_STOP_AUDITION, COPY_CATEGORY_SECTION_TITLE,
    COPY_DETAIL_BOOTSTRAP_HEADING, COPY_DETAIL_BUS_STAGE_MASTER, COPY_DETAIL_BUS_STAGE_SUBBUS,
    COPY_DETAIL_BUS_STAGE_TRACKS, COPY_DETAIL_BUS_TOPOLOGY_HEADING, COPY_DETAIL_EMPTY_SELECTION,
    COPY_DETAIL_TITLE_DEMO, COPY_DETAIL_TITLE_RECENT, COPY_DETAIL_TITLE_TEMPLATE,
    COPY_DETAIL_TRACKS_HEADING, COPY_DETAIL_WAVEFORM_HEADING, COPY_LAUNCHPAD_SUBTITLE,
    COPY_LAUNCHPAD_TITLE, COPY_NAV_SECTION_TITLE, COPY_ONBOARDING_CARD_DESC,
    COPY_ONBOARDING_CARD_TITLE, COPY_ONBOARDING_START_BTN, COPY_SEARCH_CLEAR,
    COPY_SEARCH_PLACEHOLDER, COPY_STARTUP_TOGGLE_LABEL, COPY_STARTUP_TOGGLE_OFF,
    COPY_STARTUP_TOGGLE_ON, format_bootstrap_progress_percent, format_bus_summary,
    format_gallery_count, format_recent_meta, format_tempo_signature_badge, format_track_gain_db,
};
use crate::views::startup_launchpad_ui::launchpad_cards::{
    LaunchpadHitRegion, LaunchpadHitTarget, push_demo_gallery_cards, push_onboarding_gallery_cards,
    push_recent_gallery_cards, push_template_gallery_cards,
};
use crate::views::startup_launchpad_ui::state::{
    DEMO_WAVEFORM_BAR_COUNT, DemoBootstrapStage, LaunchpadNavSection,
    MAX_DETAIL_TRACK_PREVIEW_ROWS, MAX_VISIBLE_GALLERY_CARDS, STARTUP_LAUNCHPAD_MAX_PRIMITIVES,
    StartupLaunchpadAction, StartupLaunchpadState, TemplateCategoryFilter,
};
use crate::views::startup_launchpad_ui::theme_bridge::LaunchpadThemeColors;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

const fn canvas_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_LAUNCHPAD_ROOT: u64 = canvas_key("daw_startup_launchpad_root");
pub const KEY_LAUNCHPAD_CANVAS: u64 = canvas_key("daw_startup_launchpad_canvas");

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaunchpadLayoutMetrics {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub left_nav_rect: Rect,
    pub center_gallery_rect: Rect,
    pub right_detail_rect: Rect,
    pub gallery_columns: usize,
}

impl LaunchpadLayoutMetrics {
    #[must_use]
    pub fn compute(rect: Rect) -> Self {
        let w = rect.size.x.max(960.0);
        let h = rect.size.y.max(600.0);
        let pad = 16.0_f32;
        let gap = 12.0_f32;
        let header_h = 64.0_f32;

        let root_rect = Rect::new(rect.origin.x, rect.origin.y, w, h);
        let header_rect = Rect::new(
            root_rect.origin.x + pad,
            root_rect.origin.y + pad,
            w - pad * 2.0,
            header_h,
        );

        let body_y = header_rect.origin.y + header_rect.size.y + gap;
        let body_h = (h - pad * 2.0 - header_h - gap).max(360.0);
        let inner_w = (w - pad * 2.0 - gap * 2.0).max(860.0);

        let left_w = (inner_w * 0.19).clamp(216.0, 320.0);
        let right_w = (inner_w * 0.27).clamp(300.0, 460.0);
        let center_w = (inner_w - left_w - right_w).max(340.0);

        let left_nav_rect = Rect::new(root_rect.origin.x + pad, body_y, left_w, body_h);
        let center_gallery_rect = Rect::new(
            left_nav_rect.origin.x + left_w + gap,
            body_y,
            center_w,
            body_h,
        );
        let right_detail_rect = Rect::new(
            center_gallery_rect.origin.x + center_w + gap,
            body_y,
            right_w,
            body_h,
        );

        let gallery_columns = if center_w >= 1120.0 {
            4
        } else if center_w >= 760.0 {
            3
        } else {
            2
        };

        Self {
            root_rect,
            header_rect,
            left_nav_rect,
            center_gallery_rect,
            right_detail_rect,
            gallery_columns,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LaunchpadRenderStats {
    pub header_primitives: usize,
    pub left_nav_primitives: usize,
    pub center_gallery_primitives: usize,
    pub right_detail_primitives: usize,
    pub total_primitives: usize,
}

fn bootstrap_stage_copy(stage: DemoBootstrapStage) -> &'static str {
    match stage {
        DemoBootstrapStage::Idle => COPY_BOOTSTRAP_IDLE,
        DemoBootstrapStage::Synthesizing => COPY_BOOTSTRAP_SYNTHESIZING,
        DemoBootstrapStage::Verifying => COPY_BOOTSTRAP_VERIFYING,
        DemoBootstrapStage::Ready => COPY_BOOTSTRAP_READY,
        DemoBootstrapStage::Playing => COPY_BOOTSTRAP_PLAYING,
    }
}

fn push_header_bar(
    state: &StartupLaunchpadState,
    rect: Rect,
    colors: &LaunchpadThemeColors,
    cmds: &mut Vec<Draw2dCommand>,
    hits: &mut Vec<LaunchpadHitRegion>,
) -> usize {
    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [10.0; 4],
        fill: LaunchpadThemeColors::draw2d(colors.panel_bg),
        stroke: LaunchpadThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 16.0, rect.origin.y + 10.0, 260.0, 22.0),
        COPY_LAUNCHPAD_TITLE,
        15.0,
        LaunchpadThemeColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 16.0, rect.origin.y + 36.0, 420.0, 16.0),
        COPY_LAUNCHPAD_SUBTITLE,
        10.0,
        LaunchpadThemeColors::draw2d(colors.text_secondary),
    ));

    let close_w = 112.0_f32;
    let close_rect = Rect::new(
        rect.origin.x + rect.size.x - close_w - 14.0,
        rect.origin.y + 18.0,
        close_w,
        28.0,
    );

    let search_w = (rect.size.x * 0.28).clamp(220.0, 380.0);
    let search_rect = Rect::new(
        close_rect.origin.x - search_w - 12.0,
        rect.origin.y + 18.0,
        search_w,
        28.0,
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: search_rect,
        radii: [6.0; 4],
        fill: LaunchpadThemeColors::draw2d(colors.card_bg),
        stroke: LaunchpadThemeColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let search_label = if state.search_query.trim().is_empty() {
        COPY_SEARCH_PLACEHOLDER.to_string()
    } else {
        state.search_query.clone()
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            search_rect.origin.x + 10.0,
            search_rect.origin.y + 7.0,
            (search_rect.size.x - 68.0).max(90.0),
            14.0,
        ),
        search_label,
        10.0,
        LaunchpadThemeColors::draw2d(if state.search_query.trim().is_empty() {
            colors.text_secondary
        } else {
            colors.text_primary
        }),
    ));

    if !state.search_query.trim().is_empty() {
        let clear_rect = Rect::new(
            search_rect.origin.x + search_rect.size.x - 56.0,
            search_rect.origin.y + 4.0,
            52.0,
            20.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clear_rect,
            radii: [4.0; 4],
            fill: LaunchpadThemeColors::draw2d(colors.panel_bg),
            stroke: LaunchpadThemeColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                clear_rect.origin.x + 6.0,
                clear_rect.origin.y + 3.0,
                44.0,
                14.0,
            ),
            COPY_SEARCH_CLEAR,
            9.0,
            LaunchpadThemeColors::draw2d(colors.text_secondary),
        ));
        hits.push(LaunchpadHitRegion {
            rect: clear_rect,
            target: LaunchpadHitTarget::ClearSearch,
        });
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: close_rect,
        radii: [6.0; 4],
        fill: LaunchpadThemeColors::draw2d(colors.card_bg),
        stroke: LaunchpadThemeColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            close_rect.origin.x + 12.0,
            close_rect.origin.y + 7.0,
            close_w - 20.0,
            14.0,
        ),
        COPY_BTN_CLOSE_LAUNCHPAD,
        10.0,
        LaunchpadThemeColors::draw2d(colors.text_primary),
    ));

    hits.push(LaunchpadHitRegion {
        rect: close_rect,
        target: LaunchpadHitTarget::DismissLaunchpad,
    });

    cmds.len().saturating_sub(start_len)
}

fn push_left_nav_panel(
    state: &StartupLaunchpadState,
    rect: Rect,
    colors: &LaunchpadThemeColors,
    cmds: &mut Vec<Draw2dCommand>,
    hits: &mut Vec<LaunchpadHitRegion>,
) -> usize {
    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [10.0; 4],
        fill: LaunchpadThemeColors::draw2d(colors.panel_bg),
        stroke: LaunchpadThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let inner_x = rect.origin.x + 12.0;
    let inner_w = (rect.size.x - 24.0).max(160.0);
    let mut cursor_y = rect.origin.y + 12.0;

    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x, cursor_y, inner_w, 16.0),
        COPY_NAV_SECTION_TITLE,
        11.0,
        LaunchpadThemeColors::draw2d(colors.text_secondary),
    ));
    cursor_y += 22.0;

    for section in LaunchpadNavSection::ALL {
        let active = state.active_nav == section;
        let item_rect = Rect::new(inner_x, cursor_y, inner_w, 28.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: item_rect,
            radii: [6.0; 4],
            fill: LaunchpadThemeColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.card_bg
            }),
            stroke: LaunchpadThemeColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                item_rect.origin.x + 10.0,
                item_rect.origin.y + 7.0,
                inner_w - 20.0,
                14.0,
            ),
            section.label_zh(),
            11.0,
            LaunchpadThemeColors::draw2d(if active {
                colors.text_on_accent
            } else {
                colors.text_primary
            }),
        ));
        hits.push(LaunchpadHitRegion {
            rect: item_rect,
            target: LaunchpadHitTarget::NavSection(section),
        });
        cursor_y += 33.0;
    }

    cursor_y += 6.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x, cursor_y, inner_w, 16.0),
        COPY_CATEGORY_SECTION_TITLE,
        11.0,
        LaunchpadThemeColors::draw2d(colors.text_secondary),
    ));
    cursor_y += 20.0;

    let chip_gap = 6.0_f32;
    let chip_w = (inner_w - chip_gap) * 0.5;
    let chip_h = 24.0_f32;
    for (idx, category) in TemplateCategoryFilter::ALL.iter().enumerate() {
        let col = idx % 2;
        let row = idx / 2;
        let cx = inner_x + (col as f32) * (chip_w + chip_gap);
        let cy = cursor_y + (row as f32) * (chip_h + chip_gap);
        let selected = state.active_nav == LaunchpadNavSection::TemplateFoundry
            && state.active_category == *category;
        let chip_rect = Rect::new(cx, cy, chip_w, chip_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: chip_rect,
            radii: [5.0; 4],
            fill: LaunchpadThemeColors::draw2d(if selected {
                colors.accent_soft
            } else {
                colors.card_bg
            }),
            stroke: LaunchpadThemeColors::draw2d(if selected {
                colors.accent_primary
            } else {
                colors.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                chip_rect.origin.x + 8.0,
                chip_rect.origin.y + 5.0,
                chip_w - 12.0,
                14.0,
            ),
            category.label_zh(),
            10.0,
            LaunchpadThemeColors::draw2d(colors.text_primary),
        ));
        hits.push(LaunchpadHitRegion {
            rect: chip_rect,
            target: LaunchpadHitTarget::CategoryFilter(*category),
        });
    }

    let toggle_h = 32.0_f32;
    let toggle_rect = Rect::new(
        inner_x,
        rect.origin.y + rect.size.y - toggle_h - 12.0,
        inner_w,
        toggle_h,
    );

    let onboard_h = 84.0_f32;
    let onboard_y = toggle_rect.origin.y - onboard_h - 10.0;
    if onboard_y > cursor_y + (chip_h + chip_gap) * 4.0 + 4.0 {
        let onboard_rect = Rect::new(inner_x, onboard_y, inner_w, onboard_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: onboard_rect,
            radii: [8.0; 4],
            fill: LaunchpadThemeColors::draw2d(colors.accent_soft),
            stroke: LaunchpadThemeColors::draw2d(colors.accent_primary),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                onboard_rect.origin.x + 10.0,
                onboard_rect.origin.y + 8.0,
                inner_w - 20.0,
                16.0,
            ),
            COPY_ONBOARDING_CARD_TITLE,
            11.0,
            LaunchpadThemeColors::draw2d(colors.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                onboard_rect.origin.x + 10.0,
                onboard_rect.origin.y + 28.0,
                inner_w - 20.0,
                16.0,
            ),
            COPY_ONBOARDING_CARD_DESC,
            9.0,
            LaunchpadThemeColors::draw2d(colors.text_secondary),
        ));
        let start_btn = Rect::new(
            onboard_rect.origin.x + 10.0,
            onboard_rect.origin.y + 52.0,
            inner_w - 20.0,
            22.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: start_btn,
            radii: [5.0; 4],
            fill: LaunchpadThemeColors::draw2d(colors.accent_primary),
            stroke: LaunchpadThemeColors::draw2d(colors.accent_primary),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                start_btn.origin.x + 10.0,
                start_btn.origin.y + 4.0,
                inner_w - 36.0,
                14.0,
            ),
            COPY_ONBOARDING_START_BTN,
            10.0,
            LaunchpadThemeColors::draw2d(colors.text_on_accent),
        ));
        hits.push(LaunchpadHitRegion {
            rect: start_btn,
            target: LaunchpadHitTarget::StartOnboardingTrack("first_sound_5min".to_string()),
        });
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: toggle_rect,
        radii: [6.0; 4],
        fill: LaunchpadThemeColors::draw2d(colors.card_bg),
        stroke: LaunchpadThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            toggle_rect.origin.x + 10.0,
            toggle_rect.origin.y + 9.0,
            (inner_w - 64.0).max(90.0),
            14.0,
        ),
        COPY_STARTUP_TOGGLE_LABEL,
        10.0,
        LaunchpadThemeColors::draw2d(colors.text_primary),
    ));
    let pill_rect = Rect::new(
        toggle_rect.origin.x + toggle_rect.size.x - 52.0,
        toggle_rect.origin.y + 6.0,
        44.0,
        20.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: pill_rect,
        radii: [4.0; 4],
        fill: LaunchpadThemeColors::draw2d(if state.show_launchpad_on_startup {
            colors.accent_primary
        } else {
            colors.panel_bg
        }),
        stroke: LaunchpadThemeColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            pill_rect.origin.x + 6.0,
            pill_rect.origin.y + 3.0,
            36.0,
            14.0,
        ),
        if state.show_launchpad_on_startup {
            COPY_STARTUP_TOGGLE_ON
        } else {
            COPY_STARTUP_TOGGLE_OFF
        },
        9.0,
        LaunchpadThemeColors::draw2d(if state.show_launchpad_on_startup {
            colors.text_on_accent
        } else {
            colors.text_secondary
        }),
    ));
    hits.push(LaunchpadHitRegion {
        rect: toggle_rect,
        target: LaunchpadHitTarget::ToggleShowOnStartup,
    });

    cmds.len().saturating_sub(start_len)
}

fn push_center_gallery_panel(
    state: &StartupLaunchpadState,
    rect: Rect,
    columns: usize,
    colors: &LaunchpadThemeColors,
    cmds: &mut Vec<Draw2dCommand>,
    hits: &mut Vec<LaunchpadHitRegion>,
) -> usize {
    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [10.0; 4],
        fill: LaunchpadThemeColors::draw2d(colors.panel_bg),
        stroke: LaunchpadThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let header_title = match state.active_nav {
        LaunchpadNavSection::TemplateFoundry => {
            format!(
                "{} · {}",
                state.active_nav.label_zh(),
                state.active_category.label_zh()
            )
        }
        other => other.label_zh().to_string(),
    };

    let (visible, total) = match state.active_nav {
        LaunchpadNavSection::TemplateFoundry => {
            let list = state.filtered_templates();
            (list.len().min(MAX_VISIBLE_GALLERY_CARDS), list.len())
        }
        LaunchpadNavSection::DemoProjects => {
            let list = state.filtered_demos();
            (list.len(), state.demos.len())
        }
        LaunchpadNavSection::RecentProjects => {
            let list = state.filtered_recents();
            (list.len(), state.recents.len())
        }
        LaunchpadNavSection::QuickOnboarding => {
            (state.onboarding_tracks.len(), state.onboarding_tracks.len())
        }
    };

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 12.0, 260.0, 18.0),
        header_title,
        13.0,
        LaunchpadThemeColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 140.0,
            rect.origin.y + 14.0,
            126.0,
            16.0,
        ),
        format_gallery_count(visible, total),
        10.0,
        LaunchpadThemeColors::draw2d(colors.text_secondary),
    ));

    let grid_rect = Rect::new(
        rect.origin.x + 12.0,
        rect.origin.y + 40.0,
        (rect.size.x - 24.0).max(280.0),
        (rect.size.y - 52.0).max(220.0),
    );

    match state.active_nav {
        LaunchpadNavSection::TemplateFoundry => {
            let _ = push_template_gallery_cards(state, grid_rect, columns, colors, cmds, hits);
        }
        LaunchpadNavSection::DemoProjects => {
            let _ = push_demo_gallery_cards(state, grid_rect, colors, cmds, hits);
        }
        LaunchpadNavSection::RecentProjects => {
            let _ = push_recent_gallery_cards(state, grid_rect, colors, cmds, hits);
        }
        LaunchpadNavSection::QuickOnboarding => {
            let _ = push_onboarding_gallery_cards(
                &state.onboarding_tracks,
                grid_rect,
                colors,
                cmds,
                hits,
            );
        }
    }

    cmds.len().saturating_sub(start_len)
}

fn push_right_detail_panel(
    state: &StartupLaunchpadState,
    rect: Rect,
    colors: &LaunchpadThemeColors,
    cmds: &mut Vec<Draw2dCommand>,
    hits: &mut Vec<LaunchpadHitRegion>,
) -> usize {
    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [10.0; 4],
        fill: LaunchpadThemeColors::draw2d(colors.panel_bg),
        stroke: LaunchpadThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let inner_x = rect.origin.x + 12.0;
    let inner_w = (rect.size.x - 24.0).max(240.0);
    let mut cursor_y = rect.origin.y + 12.0;

    let section_title = match state.active_nav {
        LaunchpadNavSection::DemoProjects => COPY_DETAIL_TITLE_DEMO,
        LaunchpadNavSection::RecentProjects => COPY_DETAIL_TITLE_RECENT,
        _ => COPY_DETAIL_TITLE_TEMPLATE,
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x, cursor_y, inner_w, 18.0),
        section_title,
        13.0,
        LaunchpadThemeColors::draw2d(colors.text_primary),
    ));
    cursor_y += 24.0;

    if state.active_nav == LaunchpadNavSection::RecentProjects {
        if let Some(recent) = state.selected_recent() {
            let summary_rect = Rect::new(inner_x, cursor_y, inner_w, 72.0);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: summary_rect,
                radii: [8.0; 4],
                fill: LaunchpadThemeColors::draw2d(colors.card_bg),
                stroke: LaunchpadThemeColors::draw2d(colors.border_subtle),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(inner_x + 10.0, cursor_y + 10.0, inner_w - 20.0, 18.0),
                recent.title_zh.clone(),
                12.0,
                LaunchpadThemeColors::draw2d(colors.text_primary),
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(inner_x + 10.0, cursor_y + 32.0, inner_w - 20.0, 16.0),
                format_recent_meta(recent.bpm_milli, recent.track_count, &recent.last_opened_zh),
                10.0,
                LaunchpadThemeColors::draw2d(colors.text_secondary),
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(inner_x + 10.0, cursor_y + 50.0, inner_w - 20.0, 16.0),
                recent.subtitle_zh.clone(),
                10.0,
                LaunchpadThemeColors::draw2d(colors.text_secondary),
            ));
        }
    } else if let Some(tpl) = state.selected_template() {
        let summary_rect = Rect::new(inner_x, cursor_y, inner_w, 68.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: summary_rect,
            radii: [8.0; 4],
            fill: LaunchpadThemeColors::draw2d(colors.card_bg),
            stroke: LaunchpadThemeColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(inner_x + 10.0, cursor_y + 8.0, inner_w - 94.0, 18.0),
            tpl.title_zh.clone(),
            12.0,
            LaunchpadThemeColors::draw2d(colors.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(inner_x + 10.0, cursor_y + 28.0, inner_w - 20.0, 15.0),
            format_tempo_signature_badge(
                tpl.bpm_milli,
                tpl.time_sig_num,
                tpl.time_sig_den,
                tpl.total_track_count,
            ),
            10.0,
            LaunchpadThemeColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(inner_x + 10.0, cursor_y + 46.0, inner_w - 20.0, 15.0),
            format!(
                "调性 {} · 推荐 {}",
                tpl.key_signature_zh, tpl.recommended_studio_tab_zh
            ),
            10.0,
            LaunchpadThemeColors::draw2d(colors.text_secondary),
        ));

        let create_rect = Rect::new(inner_x + inner_w - 82.0, cursor_y + 8.0, 74.0, 22.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: create_rect,
            radii: [5.0; 4],
            fill: LaunchpadThemeColors::draw2d(colors.accent_primary),
            stroke: LaunchpadThemeColors::draw2d(colors.accent_primary),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                create_rect.origin.x + 10.0,
                create_rect.origin.y + 4.0,
                58.0,
                14.0,
            ),
            COPY_BTN_CREATE_PROJECT,
            10.0,
            LaunchpadThemeColors::draw2d(colors.text_on_accent),
        ));
        hits.push(LaunchpadHitRegion {
            rect: create_rect,
            target: LaunchpadHitTarget::CreateFromTemplate(tpl.template_id.clone()),
        });

        cursor_y += 76.0;

        cmds.push(Draw2dCommand::text(
            Rect::new(inner_x, cursor_y, inner_w, 16.0),
            COPY_DETAIL_TRACKS_HEADING,
            11.0,
            LaunchpadThemeColors::draw2d(colors.text_secondary),
        ));
        cursor_y += 18.0;

        let row_h = 20.0_f32;
        let row_gap = 3.0_f32;
        let max_rows_bottom = rect.origin.y + rect.size.y - 210.0;
        for track in tpl.tracks.iter().take(MAX_DETAIL_TRACK_PREVIEW_ROWS) {
            if cursor_y + row_h > max_rows_bottom {
                break;
            }
            let row_rect = Rect::new(inner_x, cursor_y, inner_w, row_h);
            let swatch =
                LaunchpadThemeColors::track_swatch(colors.theme_id, track.color_slot as usize);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: row_rect,
                radii: [4.0; 4],
                fill: LaunchpadThemeColors::draw2d(colors.card_bg),
                stroke: LaunchpadThemeColors::draw2d(colors.border_subtle),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(row_rect.origin.x + 4.0, row_rect.origin.y + 4.0, 4.0, 12.0),
                radii: [2.0; 4],
                fill: LaunchpadThemeColors::draw2d(swatch),
                stroke: LaunchpadThemeColors::draw2d(swatch),
                stroke_width: 0.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    row_rect.origin.x + 14.0,
                    row_rect.origin.y + 3.0,
                    (inner_w - 134.0).max(80.0),
                    14.0,
                ),
                format!("{} · {}", track.title_zh, track.role_tag_zh),
                10.0,
                LaunchpadThemeColors::draw2d(colors.text_primary),
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    row_rect.origin.x + inner_w - 116.0,
                    row_rect.origin.y + 3.0,
                    110.0,
                    14.0,
                ),
                format!(
                    "{} {}",
                    track.bus_name_zh,
                    format_track_gain_db(track.default_gain_db)
                ),
                9.0,
                LaunchpadThemeColors::draw2d(colors.text_secondary),
            ));
            cursor_y += row_h + row_gap;
        }

        cursor_y += 6.0;
        let topology_h = 54.0_f32;
        if cursor_y + topology_h <= rect.origin.y + rect.size.y - 142.0 {
            cmds.push(Draw2dCommand::text(
                Rect::new(inner_x, cursor_y, inner_w, 15.0),
                format!(
                    "{} ({})",
                    COPY_DETAIL_BUS_TOPOLOGY_HEADING,
                    format_bus_summary(tpl.total_track_count, tpl.buses.len())
                ),
                10.0,
                LaunchpadThemeColors::draw2d(colors.text_secondary),
            ));
            cursor_y += 18.0;

            let stage_gap = 8.0_f32;
            let stage_w = (inner_w - stage_gap * 2.0) / 3.0;
            let stage_labels = [
                COPY_DETAIL_BUS_STAGE_TRACKS,
                COPY_DETAIL_BUS_STAGE_SUBBUS,
                COPY_DETAIL_BUS_STAGE_MASTER,
            ];
            for (idx, label) in stage_labels.iter().enumerate() {
                let sx = inner_x + (idx as f32) * (stage_w + stage_gap);
                let srect = Rect::new(sx, cursor_y, stage_w, 28.0);
                cmds.push(Draw2dCommand::RoundedRect {
                    rect: srect,
                    radii: [5.0; 4],
                    fill: LaunchpadThemeColors::draw2d(if idx == 2 {
                        colors.accent_soft
                    } else {
                        colors.card_bg
                    }),
                    stroke: LaunchpadThemeColors::draw2d(if idx == 2 {
                        colors.accent_primary
                    } else {
                        colors.border_strong
                    }),
                    stroke_width: 1.0,
                    opacity: 1.0,
                });
                cmds.push(Draw2dCommand::text(
                    Rect::new(
                        srect.origin.x + 8.0,
                        srect.origin.y + 7.0,
                        stage_w - 14.0,
                        14.0,
                    ),
                    *label,
                    10.0,
                    LaunchpadThemeColors::draw2d(colors.text_primary),
                ));
            }
        }
    } else {
        cmds.push(Draw2dCommand::text(
            Rect::new(inner_x, cursor_y, inner_w, 20.0),
            COPY_DETAIL_EMPTY_SELECTION,
            11.0,
            LaunchpadThemeColors::draw2d(colors.text_secondary),
        ));
    }

    let bootstrap_h = 132.0_f32;
    let bootstrap_rect = Rect::new(
        inner_x,
        rect.origin.y + rect.size.y - bootstrap_h - 12.0,
        inner_w,
        bootstrap_h,
    );
    push_demo_bootstrap_card(state, bootstrap_rect, colors, cmds, hits);

    cmds.len().saturating_sub(start_len)
}

fn push_demo_bootstrap_card(
    state: &StartupLaunchpadState,
    rect: Rect,
    colors: &LaunchpadThemeColors,
    cmds: &mut Vec<Draw2dCommand>,
    hits: &mut Vec<LaunchpadHitRegion>,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: LaunchpadThemeColors::draw2d(colors.card_bg),
        stroke: LaunchpadThemeColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let active_demo = state.selected_demo();
    let demo_title = active_demo
        .map(|d| d.title_zh.as_str())
        .unwrap_or("霓虹合成器之夜");
    let demo_id = active_demo
        .map(|d| d.demo_id.clone())
        .unwrap_or_else(|| "demo_synthwave_city_night".to_string());

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 10.0,
            rect.origin.y + 8.0,
            rect.size.x - 64.0,
            16.0,
        ),
        format!("{} · {}", COPY_DETAIL_BOOTSTRAP_HEADING, demo_title),
        10.0,
        LaunchpadThemeColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 48.0,
            rect.origin.y + 8.0,
            40.0,
            16.0,
        ),
        format_bootstrap_progress_percent(state.demo_bootstrap.progress_percent),
        10.0,
        LaunchpadThemeColors::draw2d(colors.accent_primary),
    ));

    let track_bar = Rect::new(
        rect.origin.x + 10.0,
        rect.origin.y + 28.0,
        rect.size.x - 20.0,
        8.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: track_bar,
        radii: [4.0; 4],
        fill: LaunchpadThemeColors::draw2d(colors.meter_track),
        stroke: LaunchpadThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let fill_ratio = (state.demo_bootstrap.progress_percent.min(100) as f32) / 100.0;
    let fill_w = (track_bar.size.x * fill_ratio).max(if fill_ratio > 0.0 { 6.0 } else { 0.0 });
    if fill_w > 0.0 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                track_bar.origin.x,
                track_bar.origin.y,
                fill_w,
                track_bar.size.y,
            ),
            radii: [4.0; 4],
            fill: LaunchpadThemeColors::draw2d(if state.demo_bootstrap.audition_playing {
                colors.status_success
            } else {
                colors.accent_primary
            }),
            stroke: LaunchpadThemeColors::draw2d(colors.accent_primary),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 10.0,
            rect.origin.y + 40.0,
            rect.size.x - 20.0,
            14.0,
        ),
        format!(
            "{} · {}",
            COPY_DETAIL_WAVEFORM_HEADING,
            bootstrap_stage_copy(state.demo_bootstrap.stage)
        ),
        9.0,
        LaunchpadThemeColors::draw2d(colors.text_secondary),
    ));

    let wave_rect = Rect::new(
        rect.origin.x + 10.0,
        rect.origin.y + 58.0,
        rect.size.x - 20.0,
        36.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: wave_rect,
        radii: [5.0; 4],
        fill: LaunchpadThemeColors::draw2d(colors.panel_bg),
        stroke: LaunchpadThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let bars = active_demo
        .map(|d| d.waveform_bars)
        .unwrap_or([0.5; DEMO_WAVEFORM_BAR_COUNT]);
    let bar_gap = 2.0_f32;
    let total_gap = bar_gap * ((DEMO_WAVEFORM_BAR_COUNT.saturating_sub(1)) as f32);
    let bar_w = ((wave_rect.size.x - 12.0 - total_gap) / (DEMO_WAVEFORM_BAR_COUNT as f32)).max(2.0);
    let playhead_idx = ((state.demo_bootstrap.playhead_norm.clamp(0.0, 1.0))
        * (DEMO_WAVEFORM_BAR_COUNT as f32)) as usize;

    for (idx, amp) in bars.iter().enumerate() {
        let clamped = amp.clamp(0.12, 1.0);
        let bh = (wave_rect.size.y - 8.0) * clamped;
        let bx = wave_rect.origin.x + 6.0 + (idx as f32) * (bar_w + bar_gap);
        let by = wave_rect.origin.y + (wave_rect.size.y - bh) * 0.5;
        let bar_color = if state.demo_bootstrap.audition_playing && idx <= playhead_idx {
            colors.accent_primary
        } else {
            colors.waveform_fill
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bx, by, bar_w, bh),
            radii: [1.5; 4],
            fill: LaunchpadThemeColors::draw2d(bar_color),
            stroke: LaunchpadThemeColors::draw2d(bar_color),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    let playhead_x = wave_rect.origin.x
        + 6.0
        + (wave_rect.size.x - 12.0) * state.demo_bootstrap.playhead_norm.clamp(0.0, 1.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            playhead_x,
            wave_rect.origin.y + 2.0,
            2.0,
            wave_rect.size.y - 4.0,
        ),
        radii: [1.0; 4],
        fill: LaunchpadThemeColors::draw2d(colors.waveform_playhead),
        stroke: LaunchpadThemeColors::draw2d(colors.waveform_playhead),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let btn_y = rect.origin.y + rect.size.y - 30.0;
    let half_w = (rect.size.x - 28.0) * 0.5;
    let audition_rect = Rect::new(rect.origin.x + 10.0, btn_y, half_w, 22.0);
    let bootstrap_rect = Rect::new(audition_rect.origin.x + half_w + 8.0, btn_y, half_w, 22.0);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: audition_rect,
        radii: [5.0; 4],
        fill: LaunchpadThemeColors::draw2d(if state.demo_bootstrap.audition_playing {
            colors.status_success
        } else {
            colors.accent_primary
        }),
        stroke: LaunchpadThemeColors::draw2d(colors.accent_primary),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            audition_rect.origin.x + 8.0,
            audition_rect.origin.y + 4.0,
            half_w - 14.0,
            14.0,
        ),
        if state.demo_bootstrap.audition_playing {
            COPY_BTN_STOP_AUDITION
        } else {
            COPY_BTN_AUDITION_DEMO
        },
        10.0,
        LaunchpadThemeColors::draw2d(colors.text_on_accent),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: bootstrap_rect,
        radii: [5.0; 4],
        fill: LaunchpadThemeColors::draw2d(colors.panel_bg),
        stroke: LaunchpadThemeColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            bootstrap_rect.origin.x + 8.0,
            bootstrap_rect.origin.y + 4.0,
            half_w - 14.0,
            14.0,
        ),
        COPY_BTN_BOOTSTRAP_DEMO,
        10.0,
        LaunchpadThemeColors::draw2d(colors.text_primary),
    ));

    hits.push(LaunchpadHitRegion {
        rect: audition_rect,
        target: LaunchpadHitTarget::ToggleDemoAudition(demo_id.clone()),
    });
    hits.push(LaunchpadHitRegion {
        rect: bootstrap_rect,
        target: LaunchpadHitTarget::BootstrapDemoProject(demo_id),
    });
}

pub struct StartupLaunchpadView;

impl StartupLaunchpadView {
    pub fn render_with_stats(
        cmds: &mut Vec<Draw2dCommand>,
        hits: &mut Vec<LaunchpadHitRegion>,
        rect: Rect,
        theme: &StudioThemeTokens,
        state: &StartupLaunchpadState,
    ) -> LaunchpadRenderStats {
        let start_len = cmds.len();
        let layout = LaunchpadLayoutMetrics::compute(rect);
        let colors = LaunchpadThemeColors::from_tokens(theme);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: layout.root_rect,
            radii: [12.0; 4],
            fill: LaunchpadThemeColors::draw2d(colors.canvas_bg),
            stroke: LaunchpadThemeColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let header_primitives = push_header_bar(state, layout.header_rect, &colors, cmds, hits);
        let left_nav_primitives =
            push_left_nav_panel(state, layout.left_nav_rect, &colors, cmds, hits);
        let center_gallery_primitives = push_center_gallery_panel(
            state,
            layout.center_gallery_rect,
            layout.gallery_columns,
            &colors,
            cmds,
            hits,
        );
        let right_detail_primitives =
            push_right_detail_panel(state, layout.right_detail_rect, &colors, cmds, hits);

        let total_primitives = cmds.len().saturating_sub(start_len);
        debug_assert!(total_primitives <= STARTUP_LAUNCHPAD_MAX_PRIMITIVES);

        LaunchpadRenderStats {
            header_primitives,
            left_nav_primitives,
            center_gallery_primitives,
            right_detail_primitives,
            total_primitives,
        }
    }
}

#[must_use]
pub fn build_startup_launchpad_commands(
    state: &StartupLaunchpadState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> (
    Vec<Draw2dCommand>,
    Vec<LaunchpadHitRegion>,
    LaunchpadRenderStats,
) {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(960.0),
        viewport_size.y.max(600.0),
    );
    let theme = StudioThemeTokens::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(512);
    let mut hits = Vec::with_capacity(64);
    let stats = StartupLaunchpadView::render_with_stats(&mut cmds, &mut hits, rect, theme, state);
    (cmds, hits, stats)
}

#[must_use]
pub fn hit_test_launchpad(
    hits: &[LaunchpadHitRegion],
    point: Vec2,
) -> Option<StartupLaunchpadAction> {
    hits.iter()
        .find(|region| region.contains(point.x, point.y))
        .map(|region| region.target.clone().into_action())
}

pub fn build_startup_launchpad_view(
    state: &StartupLaunchpadState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> LaunchpadRenderStats {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(960.0),
        viewport_size.y.max(600.0),
    );
    let theme = StudioThemeTokens::for_theme(state.theme_id);
    let colors = LaunchpadThemeColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(512);
    let mut hits = Vec::with_capacity(64);
    let stats = StartupLaunchpadView::render_with_stats(&mut cmds, &mut hits, rect, theme, state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_LAUNCHPAD_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_LAUNCHPAD_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_LAUNCHPAD_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_LAUNCHPAD_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats
}
