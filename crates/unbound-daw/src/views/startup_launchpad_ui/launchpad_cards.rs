use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::startup_launchpad_ui::copy::{
    COPY_BTN_AUDITION_DEMO, COPY_BTN_BOOTSTRAP_DEMO, COPY_BTN_CREATE_PROJECT,
    COPY_BTN_OPEN_PROJECT, COPY_BTN_PIN_OFF, COPY_BTN_PIN_ON, COPY_BTN_STOP_AUDITION,
    COPY_GALLERY_EMPTY, COPY_ONBOARDING_START_BTN, COPY_RECENT_EMPTY, format_demo_loudness_badge,
    format_recent_meta, format_tempo_signature_badge,
};
use crate::views::startup_launchpad_ui::state::{
    DemoProjectCardVm, LaunchpadNavSection, MAX_VISIBLE_GALLERY_CARDS, OnboardingTrackPreviewVm,
    RecentProjectCardVm, StartupLaunchpadAction, StartupLaunchpadState, TemplateCardVm,
    TemplateCategoryFilter,
};
use crate::views::startup_launchpad_ui::theme_bridge::LaunchpadThemeColors;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchpadHitTarget {
    NavSection(LaunchpadNavSection),
    CategoryFilter(TemplateCategoryFilter),
    ClearSearch,
    ToggleShowOnStartup,
    DismissLaunchpad,
    SelectCard(String),
    TogglePinTemplate(String),
    CreateFromTemplate(String),
    OpenRecentProject(String),
    ToggleDemoAudition(String),
    BootstrapDemoProject(String),
    StartOnboardingTrack(String),
}

impl LaunchpadHitTarget {
    #[must_use]
    pub fn into_action(self) -> StartupLaunchpadAction {
        match self {
            Self::NavSection(section) => StartupLaunchpadAction::SelectNavSection(section),
            Self::CategoryFilter(category) => StartupLaunchpadAction::SelectCategory(category),
            Self::ClearSearch => StartupLaunchpadAction::ClearSearchQuery,
            Self::ToggleShowOnStartup => StartupLaunchpadAction::ToggleShowOnStartup,
            Self::DismissLaunchpad => StartupLaunchpadAction::DismissLaunchpad,
            Self::SelectCard(id) => StartupLaunchpadAction::SelectCard(id),
            Self::TogglePinTemplate(id) => StartupLaunchpadAction::TogglePinTemplate(id),
            Self::CreateFromTemplate(id) => StartupLaunchpadAction::CreateProjectFromTemplate(id),
            Self::OpenRecentProject(id) => StartupLaunchpadAction::OpenRecentProject(id),
            Self::ToggleDemoAudition(id) => StartupLaunchpadAction::ToggleDemoAudition(id),
            Self::BootstrapDemoProject(id) => StartupLaunchpadAction::StartDemoBootstrap(id),
            Self::StartOnboardingTrack(id) => StartupLaunchpadAction::StartOnboardingTrack(id),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaunchpadHitRegion {
    pub rect: Rect,
    pub target: LaunchpadHitTarget,
}

impl LaunchpadHitRegion {
    #[must_use]
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.rect.origin.x
            && x <= self.rect.origin.x + self.rect.size.x
            && y >= self.rect.origin.y
            && y <= self.rect.origin.y + self.rect.size.y
    }
}

fn push_empty_state_card(
    rect: Rect,
    message: &str,
    colors: &LaunchpadThemeColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let box_h = 84.0_f32.min(rect.size.y);
    let box_rect = Rect::new(rect.origin.x, rect.origin.y, rect.size.x, box_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: box_rect,
        radii: [8.0; 4],
        fill: LaunchpadThemeColors::draw2d(colors.card_bg),
        stroke: LaunchpadThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            box_rect.origin.x + 16.0,
            box_rect.origin.y + 30.0,
            (box_rect.size.x - 32.0).max(120.0),
            20.0,
        ),
        message,
        12.0,
        LaunchpadThemeColors::draw2d(colors.text_secondary),
    ));
}

pub fn push_template_gallery_cards(
    state: &StartupLaunchpadState,
    grid_rect: Rect,
    columns: usize,
    colors: &LaunchpadThemeColors,
    cmds: &mut Vec<Draw2dCommand>,
    hits: &mut Vec<LaunchpadHitRegion>,
) -> usize {
    let start_len = cmds.len();
    let templates = state.filtered_templates();
    if templates.is_empty() {
        push_empty_state_card(grid_rect, COPY_GALLERY_EMPTY, colors, cmds);
        return cmds.len().saturating_sub(start_len);
    }

    let cols = columns.clamp(2, 4);
    let gap = 10.0_f32;
    let card_w =
        ((grid_rect.size.x - gap * (cols.saturating_sub(1) as f32)) / (cols as f32)).max(160.0);
    let visible_count = templates.len().min(MAX_VISIBLE_GALLERY_CARDS);
    let rows = visible_count.div_ceil(cols).max(1);
    let card_h = ((grid_rect.size.y - gap * (rows.saturating_sub(1) as f32)) / (rows as f32))
        .clamp(108.0, 168.0);

    for (idx, tpl) in templates.iter().take(MAX_VISIBLE_GALLERY_CARDS).enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let x = grid_rect.origin.x + (col as f32) * (card_w + gap);
        let y = grid_rect.origin.y + (row as f32) * (card_h + gap);
        if y + card_h > grid_rect.origin.y + grid_rect.size.y + 1.0 {
            break;
        }
        let card_rect = Rect::new(x, y, card_w, card_h);
        push_single_template_card(state, tpl, card_rect, colors, cmds, hits);
    }

    cmds.len().saturating_sub(start_len)
}

fn push_single_template_card(
    state: &StartupLaunchpadState,
    tpl: &TemplateCardVm,
    card_rect: Rect,
    colors: &LaunchpadThemeColors,
    cmds: &mut Vec<Draw2dCommand>,
    hits: &mut Vec<LaunchpadHitRegion>,
) {
    let selected = state.selected_card_id == tpl.template_id;
    let pinned = state.is_template_pinned(&tpl.template_id);
    let swatch = LaunchpadThemeColors::track_swatch(colors.theme_id, tpl.accent_slot as usize);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: card_rect,
        radii: [8.0; 4],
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
        stroke_width: if selected { 1.5 } else { 1.0 },
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            card_rect.origin.x + 1.0,
            card_rect.origin.y + 1.0,
            (card_rect.size.x - 2.0).max(40.0),
            4.0,
        ),
        radii: [4.0, 4.0, 0.0, 0.0],
        fill: LaunchpadThemeColors::draw2d(swatch),
        stroke: LaunchpadThemeColors::draw2d(swatch),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let pin_w = 50.0_f32;
    let pin_rect = Rect::new(
        card_rect.origin.x + card_rect.size.x - pin_w - 8.0,
        card_rect.origin.y + 10.0,
        pin_w,
        20.0,
    );

    cmds.push(Draw2dCommand::text(
        Rect::new(
            card_rect.origin.x + 10.0,
            card_rect.origin.y + 11.0,
            (card_rect.size.x - pin_w - 22.0).max(70.0),
            18.0,
        ),
        tpl.title_zh.clone(),
        12.0,
        LaunchpadThemeColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: pin_rect,
        radii: [4.0; 4],
        fill: LaunchpadThemeColors::draw2d(if pinned {
            colors.accent_primary
        } else {
            colors.panel_bg
        }),
        stroke: LaunchpadThemeColors::draw2d(if pinned {
            colors.accent_primary
        } else {
            colors.border_subtle
        }),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            pin_rect.origin.x + 6.0,
            pin_rect.origin.y + 3.0,
            pin_w - 10.0,
            14.0,
        ),
        if pinned {
            COPY_BTN_PIN_ON
        } else {
            COPY_BTN_PIN_OFF
        },
        10.0,
        LaunchpadThemeColors::draw2d(if pinned {
            colors.text_on_accent
        } else {
            colors.text_secondary
        }),
    ));

    let badge_text = format_tempo_signature_badge(
        tpl.bpm_milli,
        tpl.time_sig_num,
        tpl.time_sig_den,
        tpl.total_track_count,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            card_rect.origin.x + 10.0,
            card_rect.origin.y + 34.0,
            (card_rect.size.x - 20.0).max(80.0),
            16.0,
        ),
        badge_text,
        10.0,
        LaunchpadThemeColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            card_rect.origin.x + 10.0,
            card_rect.origin.y + 52.0,
            (card_rect.size.x - 20.0).max(80.0),
            16.0,
        ),
        tpl.subtitle_zh.clone(),
        10.0,
        LaunchpadThemeColors::draw2d(colors.text_secondary),
    ));

    let footer_y = card_rect.origin.y + card_rect.size.y - 30.0;
    let btn_w = 78.0_f32;
    let create_rect = Rect::new(
        card_rect.origin.x + card_rect.size.x - btn_w - 8.0,
        footer_y,
        btn_w,
        22.0,
    );

    cmds.push(Draw2dCommand::text(
        Rect::new(
            card_rect.origin.x + 10.0,
            footer_y + 4.0,
            (card_rect.size.x - btn_w - 24.0).max(60.0),
            14.0,
        ),
        tpl.recommended_studio_tab_zh.clone(),
        10.0,
        LaunchpadThemeColors::draw2d(colors.text_primary),
    ));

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
            btn_w - 16.0,
            14.0,
        ),
        COPY_BTN_CREATE_PROJECT,
        10.0,
        LaunchpadThemeColors::draw2d(colors.text_on_accent),
    ));

    hits.push(LaunchpadHitRegion {
        rect: pin_rect,
        target: LaunchpadHitTarget::TogglePinTemplate(tpl.template_id.clone()),
    });
    hits.push(LaunchpadHitRegion {
        rect: create_rect,
        target: LaunchpadHitTarget::CreateFromTemplate(tpl.template_id.clone()),
    });
    hits.push(LaunchpadHitRegion {
        rect: card_rect,
        target: LaunchpadHitTarget::SelectCard(tpl.template_id.clone()),
    });
}

pub fn push_demo_gallery_cards(
    state: &StartupLaunchpadState,
    grid_rect: Rect,
    colors: &LaunchpadThemeColors,
    cmds: &mut Vec<Draw2dCommand>,
    hits: &mut Vec<LaunchpadHitRegion>,
) -> usize {
    let start_len = cmds.len();
    let demos = state.filtered_demos();
    if demos.is_empty() {
        push_empty_state_card(grid_rect, COPY_GALLERY_EMPTY, colors, cmds);
        return cmds.len().saturating_sub(start_len);
    }

    let gap = 12.0_f32;
    let card_h = ((grid_rect.size.y - gap * 2.0) / 3.0).clamp(112.0, 176.0);

    for (idx, demo) in demos.iter().enumerate() {
        let y = grid_rect.origin.y + (idx as f32) * (card_h + gap);
        if y + card_h > grid_rect.origin.y + grid_rect.size.y + 1.0 {
            break;
        }
        let card_rect = Rect::new(grid_rect.origin.x, y, grid_rect.size.x, card_h);
        push_single_demo_card(state, demo, card_rect, colors, cmds, hits);
    }

    cmds.len().saturating_sub(start_len)
}

fn push_single_demo_card(
    state: &StartupLaunchpadState,
    demo: &DemoProjectCardVm,
    card_rect: Rect,
    colors: &LaunchpadThemeColors,
    cmds: &mut Vec<Draw2dCommand>,
    hits: &mut Vec<LaunchpadHitRegion>,
) {
    let selected = state.selected_card_id == demo.demo_id;
    let playing = state.demo_bootstrap.audition_playing
        && state.demo_bootstrap.active_demo_id.as_deref() == Some(demo.demo_id.as_str());
    let swatch = LaunchpadThemeColors::track_swatch(colors.theme_id, demo.accent_slot as usize);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: card_rect,
        radii: [8.0; 4],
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
        stroke_width: if selected { 1.5 } else { 1.0 },
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            card_rect.origin.x + 1.0,
            card_rect.origin.y + 10.0,
            4.0,
            (card_rect.size.y - 20.0).max(32.0),
        ),
        radii: [2.0; 4],
        fill: LaunchpadThemeColors::draw2d(swatch),
        stroke: LaunchpadThemeColors::draw2d(swatch),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            card_rect.origin.x + 16.0,
            card_rect.origin.y + 12.0,
            (card_rect.size.x - 240.0).max(120.0),
            20.0,
        ),
        demo.title_zh.clone(),
        13.0,
        LaunchpadThemeColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            card_rect.origin.x + 16.0,
            card_rect.origin.y + 36.0,
            (card_rect.size.x - 32.0).max(140.0),
            16.0,
        ),
        format_demo_loudness_badge(demo.bpm_milli, demo.total_bars, demo.tracks.len()),
        10.0,
        LaunchpadThemeColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            card_rect.origin.x + 16.0,
            card_rect.origin.y + 56.0,
            (card_rect.size.x - 32.0).max(140.0),
            16.0,
        ),
        demo.subtitle_zh.clone(),
        10.0,
        LaunchpadThemeColors::draw2d(colors.text_secondary),
    ));

    let btn_y = card_rect.origin.y + card_rect.size.y - 34.0;
    let audition_w = 112.0_f32;
    let bootstrap_w = 136.0_f32;
    let audition_rect = Rect::new(card_rect.origin.x + 16.0, btn_y, audition_w, 24.0);
    let bootstrap_rect = Rect::new(
        audition_rect.origin.x + audition_w + 10.0,
        btn_y,
        bootstrap_w,
        24.0,
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: audition_rect,
        radii: [5.0; 4],
        fill: LaunchpadThemeColors::draw2d(if playing {
            colors.status_success
        } else {
            colors.accent_primary
        }),
        stroke: LaunchpadThemeColors::draw2d(if playing {
            colors.status_success
        } else {
            colors.accent_primary
        }),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            audition_rect.origin.x + 10.0,
            audition_rect.origin.y + 5.0,
            audition_w - 16.0,
            14.0,
        ),
        if playing {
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
            bootstrap_rect.origin.x + 10.0,
            bootstrap_rect.origin.y + 5.0,
            bootstrap_w - 16.0,
            14.0,
        ),
        COPY_BTN_BOOTSTRAP_DEMO,
        10.0,
        LaunchpadThemeColors::draw2d(colors.text_primary),
    ));

    hits.push(LaunchpadHitRegion {
        rect: audition_rect,
        target: LaunchpadHitTarget::ToggleDemoAudition(demo.demo_id.clone()),
    });
    hits.push(LaunchpadHitRegion {
        rect: bootstrap_rect,
        target: LaunchpadHitTarget::BootstrapDemoProject(demo.demo_id.clone()),
    });
    hits.push(LaunchpadHitRegion {
        rect: card_rect,
        target: LaunchpadHitTarget::SelectCard(demo.demo_id.clone()),
    });
}

pub fn push_recent_gallery_cards(
    state: &StartupLaunchpadState,
    grid_rect: Rect,
    colors: &LaunchpadThemeColors,
    cmds: &mut Vec<Draw2dCommand>,
    hits: &mut Vec<LaunchpadHitRegion>,
) -> usize {
    let start_len = cmds.len();
    let recents = state.filtered_recents();
    if recents.is_empty() {
        push_empty_state_card(grid_rect, COPY_RECENT_EMPTY, colors, cmds);
        return cmds.len().saturating_sub(start_len);
    }

    let gap = 10.0_f32;
    let card_h = 88.0_f32;
    for (idx, recent) in recents.iter().enumerate() {
        let y = grid_rect.origin.y + (idx as f32) * (card_h + gap);
        if y + card_h > grid_rect.origin.y + grid_rect.size.y + 1.0 {
            break;
        }
        let card_rect = Rect::new(grid_rect.origin.x, y, grid_rect.size.x, card_h);
        push_single_recent_card(state, recent, card_rect, colors, cmds, hits);
    }

    cmds.len().saturating_sub(start_len)
}

fn push_single_recent_card(
    state: &StartupLaunchpadState,
    recent: &RecentProjectCardVm,
    card_rect: Rect,
    colors: &LaunchpadThemeColors,
    cmds: &mut Vec<Draw2dCommand>,
    hits: &mut Vec<LaunchpadHitRegion>,
) {
    let selected = state.selected_card_id == recent.project_id;
    let swatch = LaunchpadThemeColors::track_swatch(colors.theme_id, recent.accent_slot as usize);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: card_rect,
        radii: [8.0; 4],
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
        stroke_width: if selected { 1.5 } else { 1.0 },
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            card_rect.origin.x + 1.0,
            card_rect.origin.y + 10.0,
            4.0,
            card_rect.size.y - 20.0,
        ),
        radii: [2.0; 4],
        fill: LaunchpadThemeColors::draw2d(swatch),
        stroke: LaunchpadThemeColors::draw2d(swatch),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let open_w = 82.0_f32;
    let open_rect = Rect::new(
        card_rect.origin.x + card_rect.size.x - open_w - 12.0,
        card_rect.origin.y + 30.0,
        open_w,
        26.0,
    );

    cmds.push(Draw2dCommand::text(
        Rect::new(
            card_rect.origin.x + 16.0,
            card_rect.origin.y + 12.0,
            (card_rect.size.x - open_w - 36.0).max(120.0),
            18.0,
        ),
        recent.title_zh.clone(),
        13.0,
        LaunchpadThemeColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            card_rect.origin.x + 16.0,
            card_rect.origin.y + 34.0,
            (card_rect.size.x - open_w - 36.0).max(120.0),
            16.0,
        ),
        format_recent_meta(recent.bpm_milli, recent.track_count, &recent.last_opened_zh),
        10.0,
        LaunchpadThemeColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            card_rect.origin.x + 16.0,
            card_rect.origin.y + 54.0,
            (card_rect.size.x - open_w - 36.0).max(120.0),
            16.0,
        ),
        recent.subtitle_zh.clone(),
        10.0,
        LaunchpadThemeColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: open_rect,
        radii: [5.0; 4],
        fill: LaunchpadThemeColors::draw2d(colors.accent_primary),
        stroke: LaunchpadThemeColors::draw2d(colors.accent_primary),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            open_rect.origin.x + 12.0,
            open_rect.origin.y + 6.0,
            open_w - 20.0,
            14.0,
        ),
        COPY_BTN_OPEN_PROJECT,
        10.0,
        LaunchpadThemeColors::draw2d(colors.text_on_accent),
    ));

    hits.push(LaunchpadHitRegion {
        rect: open_rect,
        target: LaunchpadHitTarget::OpenRecentProject(recent.project_id.clone()),
    });
    hits.push(LaunchpadHitRegion {
        rect: card_rect,
        target: LaunchpadHitTarget::SelectCard(recent.project_id.clone()),
    });
}

pub fn push_onboarding_gallery_cards(
    tracks: &[OnboardingTrackPreviewVm],
    grid_rect: Rect,
    colors: &LaunchpadThemeColors,
    cmds: &mut Vec<Draw2dCommand>,
    hits: &mut Vec<LaunchpadHitRegion>,
) -> usize {
    let start_len = cmds.len();
    let gap = 10.0_f32;
    let card_h = 92.0_f32;

    for (idx, track) in tracks.iter().enumerate() {
        let y = grid_rect.origin.y + (idx as f32) * (card_h + gap);
        if y + card_h > grid_rect.origin.y + grid_rect.size.y + 1.0 {
            break;
        }
        let card_rect = Rect::new(grid_rect.origin.x, y, grid_rect.size.x, card_h);
        let swatch =
            LaunchpadThemeColors::track_swatch(colors.theme_id, track.accent_slot as usize);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: card_rect,
            radii: [8.0; 4],
            fill: LaunchpadThemeColors::draw2d(colors.card_bg),
            stroke: LaunchpadThemeColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                card_rect.origin.x + 1.0,
                card_rect.origin.y + 10.0,
                4.0,
                card_rect.size.y - 20.0,
            ),
            radii: [2.0; 4],
            fill: LaunchpadThemeColors::draw2d(swatch),
            stroke: LaunchpadThemeColors::draw2d(swatch),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let btn_w = 96.0_f32;
        let start_rect = Rect::new(
            card_rect.origin.x + card_rect.size.x - btn_w - 12.0,
            card_rect.origin.y + 32.0,
            btn_w,
            26.0,
        );

        cmds.push(Draw2dCommand::text(
            Rect::new(
                card_rect.origin.x + 16.0,
                card_rect.origin.y + 14.0,
                (card_rect.size.x - btn_w - 36.0).max(120.0),
                18.0,
            ),
            track.title_zh.clone(),
            13.0,
            LaunchpadThemeColors::draw2d(colors.text_primary),
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(
                card_rect.origin.x + 16.0,
                card_rect.origin.y + 38.0,
                (card_rect.size.x - btn_w - 36.0).max(120.0),
                16.0,
            ),
            track.subtitle_zh.clone(),
            10.0,
            LaunchpadThemeColors::draw2d(colors.text_secondary),
        ));

        let progress_label = format!("已完成 {} / {} 步", track.completed_steps, track.step_count);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                card_rect.origin.x + 16.0,
                card_rect.origin.y + 60.0,
                160.0,
                14.0,
            ),
            progress_label,
            10.0,
            LaunchpadThemeColors::draw2d(colors.text_secondary),
        ));

        cmds.push(Draw2dCommand::RoundedRect {
            rect: start_rect,
            radii: [5.0; 4],
            fill: LaunchpadThemeColors::draw2d(colors.accent_primary),
            stroke: LaunchpadThemeColors::draw2d(colors.accent_primary),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                start_rect.origin.x + 10.0,
                start_rect.origin.y + 6.0,
                btn_w - 16.0,
                14.0,
            ),
            COPY_ONBOARDING_START_BTN,
            10.0,
            LaunchpadThemeColors::draw2d(colors.text_on_accent),
        ));

        hits.push(LaunchpadHitRegion {
            rect: start_rect,
            target: LaunchpadHitTarget::StartOnboardingTrack(track.track_id.clone()),
        });
    }

    cmds.len().saturating_sub(start_len)
}
