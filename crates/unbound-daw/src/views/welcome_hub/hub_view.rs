use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, DividerDesc, RawNodeDesc, Role, ScrollViewConfig,
    TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::tracks::is_dark_theme;
use crate::views::welcome_hub::copy::{
    COPY_ACC_CONTENT, COPY_ACC_HERO_BANNER, COPY_ACC_NAV_RAIL, COPY_ACC_ROOT, COPY_ACTION_DISMISS,
    COPY_ACTION_NEW_BLANK, COPY_ACTION_OPEN_LOCAL, COPY_BRAND_SUBTITLE, COPY_BRAND_TAGLINE,
    COPY_BRAND_TITLE, COPY_CATEGORY_ALL, COPY_DEMO_BTN_OPEN, COPY_DEMO_BTN_OPEN_AND_PLAY,
    COPY_DEMO_OFFLINE_BADGE, COPY_FILTER_CLEAR_BTN, COPY_FILTER_EMPTY_DESC,
    COPY_FILTER_EMPTY_TITLE, COPY_FILTER_SEARCH_LABEL, COPY_NAV_DEMO_SONGS, COPY_NAV_QUICK_START,
    COPY_NAV_RECENT_PROJECTS, COPY_NAV_TEMPLATES, COPY_QUICK_DEMOS_HEADER,
    COPY_QUICK_RECENT_HEADER, COPY_QUICK_TEMPLATES_HEADER, COPY_RECENT_BTN_OPEN,
    COPY_RECENT_BTN_PIN, COPY_RECENT_BTN_PRUNE_MISSING, COPY_RECENT_BTN_REMOVE,
    COPY_RECENT_BTN_UNPIN, COPY_RECENT_EMPTY_DESC, COPY_RECENT_EMPTY_TITLE,
    COPY_RECENT_MISSING_BADGE, COPY_RECENT_PINNED_BADGE, COPY_SECTION_DEMOS_SUBTITLE,
    COPY_SECTION_DEMOS_TITLE, COPY_SECTION_QUICK_SUBTITLE, COPY_SECTION_QUICK_TITLE,
    COPY_SECTION_RECENT_SUBTITLE, COPY_SECTION_RECENT_TITLE, COPY_SECTION_TEMPLATES_SUBTITLE,
    COPY_SECTION_TEMPLATES_TITLE, COPY_STARTUP_TOGGLE_OFF, COPY_STARTUP_TOGGLE_ON,
    COPY_TEMPLATE_BTN_CREATE, COPY_THEME_DARK, COPY_THEME_LIGHT, abbreviate_project_path,
    format_bar_count, format_bpm_and_signature, format_nav_with_count, format_relative_timestamp,
    format_track_count,
};
use crate::views::welcome_hub::demo_projects::{DemoSongDescriptor, demo_song_catalog};
use crate::views::welcome_hub::recent_store::RecentProjectEntry;
use crate::views::welcome_hub::state::WelcomeHubState;
use crate::views::welcome_hub::templates::{
    ProjectTemplateDescriptor, TemplateCategory, template_catalog,
};
use crate::views::welcome_hub::types::{
    KEY_WELCOME_ACTION_BLANK, KEY_WELCOME_ACTION_DISMISS, KEY_WELCOME_ACTION_OPEN_LOCAL,
    KEY_WELCOME_CONTENT_SCROLL, KEY_WELCOME_DEMO_CARD_BASE, KEY_WELCOME_DEMO_OPEN_BASE,
    KEY_WELCOME_DEMO_PLAY_BASE, KEY_WELCOME_HERO_BANNER, KEY_WELCOME_NAV_RAIL,
    KEY_WELCOME_RECENT_CARD_BASE, KEY_WELCOME_RECENT_OPEN_BASE, KEY_WELCOME_RECENT_PIN_BASE,
    KEY_WELCOME_RECENT_PRUNE_BTN, KEY_WELCOME_RECENT_REMOVE_BASE, KEY_WELCOME_ROOT,
    KEY_WELCOME_SEARCH_CLEAR_BTN, KEY_WELCOME_STARTUP_TOGGLE, KEY_WELCOME_STATUS_LINE,
    KEY_WELCOME_TAB_BASE, KEY_WELCOME_TEMPLATE_CARD_BASE, KEY_WELCOME_TEMPLATE_CATEGORY_BASE,
    KEY_WELCOME_TEMPLATE_CREATE_BASE, WelcomeHubAction, WelcomeHubTab, WelcomeHubViewportMetrics,
    indexed_welcome_key, welcome_hub_key,
};

const QUICK_SEARCH_TAGS: [&str; 5] = ["电子舞曲", "流行", "复古", "管弦", "空白"];

pub fn build_hero_accent_banner_commands(
    theme: ThemeKind,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let dark = is_dark_theme(theme);
    let bg = if dark {
        Draw2dColor::Rgba([22, 27, 40, 255])
    } else {
        Draw2dColor::Rgba([235, 242, 252, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([58, 72, 102, 255])
    } else {
        Draw2dColor::Rgba([186, 202, 226, 255])
    };
    let bar_primary = if dark {
        Draw2dColor::Rgba([56, 189, 248, 225])
    } else {
        Draw2dColor::Rgba([14, 116, 196, 220])
    };
    let bar_secondary = if dark {
        Draw2dColor::Rgba([167, 139, 250, 210])
    } else {
        Draw2dColor::Rgba([109, 74, 214, 200])
    };

    let mut cmds = Vec::with_capacity(42);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, width, height),
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let bar_count = 36usize;
    let margin_x = 12.0_f32;
    let usable_w = (width - margin_x * 2.0).max(40.0);
    let step = usable_w / (bar_count as f32);
    let bar_w = (step * 0.55).clamp(2.0, 8.0);
    let mid_y = height * 0.5;
    let max_half = (height * 0.36).max(4.0);

    for idx in 0..bar_count {
        let phase = (idx as f32) * 0.42;
        let amp = (0.32
            + 0.68 * ((phase.sin() * 0.5 + 0.5) * 0.7 + ((phase * 1.9).cos() * 0.5 + 0.5) * 0.3))
            .clamp(0.18, 1.0);
        let half_h = max_half * amp;
        let x = margin_x + (idx as f32) * step;
        let color = if idx % 3 == 0 {
            bar_secondary
        } else {
            bar_primary
        };
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(x, mid_y - half_h, bar_w, half_h * 2.0),
            fill: color,
            stroke: color,
            stroke_width: 0.0,
            opacity: 0.9,
        });
    }
    cmds
}

pub fn build_template_accent_bar_commands(
    accent_rgb: [u8; 3],
    track_count: usize,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let seg_count = track_count.clamp(1, 6);
    let gap = 3.0_f32;
    let seg_w = ((width - gap * ((seg_count as f32) - 1.0)) / (seg_count as f32)).max(12.0);
    let mut cmds = Vec::with_capacity(seg_count);
    for idx in 0..seg_count {
        let fade = 1.0 - (idx as f32) * 0.12;
        let color = Draw2dColor::Rgba([accent_rgb[0], accent_rgb[1], accent_rgb[2], 255]);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new((idx as f32) * (seg_w + gap), 0.0, seg_w, height),
            fill: color,
            stroke: color,
            stroke_width: 0.0,
            opacity: fade.clamp(0.35, 1.0),
        });
    }
    cmds
}

pub fn build_demo_waveform_preview_commands(
    desc: &DemoSongDescriptor,
    theme: ThemeKind,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let dark = is_dark_theme(theme);
    let bg = if dark {
        Draw2dColor::Rgba([20, 24, 34, 255])
    } else {
        Draw2dColor::Rgba([238, 242, 248, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([54, 62, 82, 255])
    } else {
        Draw2dColor::Rgba([196, 206, 222, 255])
    };
    let fill = Draw2dColor::Rgba([
        desc.accent_rgb[0],
        desc.accent_rgb[1],
        desc.accent_rgb[2],
        235,
    ]);

    let mut cmds = Vec::with_capacity(desc.preview_peaks.len() + 2);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, width, height),
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let count = desc.preview_peaks.len().max(1);
    let pad_x = 8.0_f32;
    let step = ((width - pad_x * 2.0).max(24.0)) / (count as f32);
    let bar_w = (step * 0.58).clamp(2.0, 8.0);
    let mid_y = height * 0.5;
    let max_half = (height * 0.38).max(4.0);

    for (idx, &peak) in desc.preview_peaks.iter().enumerate() {
        let ratio = (f32::from(peak) / 100.0).clamp(0.15, 1.0);
        let half_h = max_half * ratio;
        let x = pad_x + (idx as f32) * step;
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(x, mid_y - half_h, bar_w, half_h * 2.0),
            fill,
            stroke: fill,
            stroke_width: 0.0,
            opacity: 0.92,
        });
    }
    cmds
}

pub fn build_welcome_hub_view(
    state: &WelcomeHubState,
    metrics: WelcomeHubViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let root_desc = RawNodeDesc::container()
        .row()
        .width(Dim::px(metrics.viewport_width))
        .height(Dim::px(metrics.viewport_height))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(
            if metrics.compact { 10.0 } else { 16.0 },
            if metrics.compact { 10.0 } else { 14.0 },
            if metrics.compact { 10.0 } else { 16.0 },
            if metrics.compact { 10.0 } else { 14.0 },
        ))
        .gap(if metrics.compact { 10.0 } else { 16.0 });

    view.container(KEY_WELCOME_ROOT, root_desc, |root| {
        build_nav_rail(state, metrics, root);
        build_main_content(state, metrics, root);
        root.declare_semantic(KEY_WELCOME_ROOT, Role::Group, COPY_ACC_ROOT);
    });
}

fn build_nav_rail(
    state: &WelcomeHubState,
    metrics: WelcomeHubViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let rail_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.nav_rail_width_px))
        .height(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(
            if metrics.compact { 10.0 } else { 14.0 },
            if metrics.compact { 10.0 } else { 14.0 },
            if metrics.compact { 10.0 } else { 14.0 },
            if metrics.compact { 10.0 } else { 14.0 },
        ))
        .gap(if metrics.compact { 8.0 } else { 10.0 });

    view.container(KEY_WELCOME_NAV_RAIL, rail_desc, |rail| {
        rail.text(
            welcome_hub_key("daw_welcome_brand_title"),
            COPY_BRAND_TITLE,
            TextStyle::sized(if metrics.compact { 15.0 } else { 18.0 }),
        );
        rail.text(
            welcome_hub_key("daw_welcome_brand_subtitle"),
            COPY_BRAND_SUBTITLE,
            TextStyle::sized(if metrics.compact { 10.0 } else { 11.0 }),
        );

        rail.divider(
            welcome_hub_key("daw_welcome_rail_div_1"),
            DividerDesc::rule(),
        );

        let blank_btn = ButtonDesc::new(Rect::ZERO, COPY_ACTION_NEW_BLANK)
            .with_variant(ButtonVariant::Primary)
            .with_accessible_name(COPY_ACTION_NEW_BLANK);
        rail.button_action(
            KEY_WELCOME_ACTION_BLANK,
            blank_btn,
            WelcomeHubAction::CreateBlankProject,
        );
        rail.declare_semantic(
            KEY_WELCOME_ACTION_BLANK,
            Role::Button,
            COPY_ACTION_NEW_BLANK,
        );

        let open_btn = ButtonDesc::new(Rect::ZERO, COPY_ACTION_OPEN_LOCAL)
            .with_variant(ButtonVariant::Subtle)
            .with_accessible_name(COPY_ACTION_OPEN_LOCAL);
        rail.button_action(
            KEY_WELCOME_ACTION_OPEN_LOCAL,
            open_btn,
            WelcomeHubAction::OpenLocalFileDialog,
        );
        rail.declare_semantic(
            KEY_WELCOME_ACTION_OPEN_LOCAL,
            Role::Button,
            COPY_ACTION_OPEN_LOCAL,
        );

        rail.divider(
            welcome_hub_key("daw_welcome_rail_div_2"),
            DividerDesc::rule(),
        );

        let recent_count = state.recent_store.len();
        let template_count = template_catalog().len();
        let demo_count = demo_song_catalog().len();

        let nav_items = [
            (WelcomeHubTab::QuickStart, COPY_NAV_QUICK_START.to_string()),
            (
                WelcomeHubTab::RecentProjects,
                format_nav_with_count(COPY_NAV_RECENT_PROJECTS, recent_count),
            ),
            (
                WelcomeHubTab::Templates,
                format_nav_with_count(COPY_NAV_TEMPLATES, template_count),
            ),
            (
                WelcomeHubTab::DemoSongs,
                format_nav_with_count(COPY_NAV_DEMO_SONGS, demo_count),
            ),
        ];

        for (tab, label) in nav_items {
            let active = state.active_tab == tab;
            let key = indexed_welcome_key(KEY_WELCOME_TAB_BASE, tab.index());
            let btn = ButtonDesc::new(Rect::ZERO, label.clone())
                .with_variant(if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(label.clone());
            rail.button_action(key, btn, WelcomeHubAction::SelectTab(tab));
            rail.declare_semantic(key, Role::Button, label);
        }

        rail.divider(
            welcome_hub_key("daw_welcome_rail_div_3"),
            DividerDesc::rule(),
        );

        let startup_label = if state.show_on_startup() {
            COPY_STARTUP_TOGGLE_ON
        } else {
            COPY_STARTUP_TOGGLE_OFF
        };
        let startup_btn = ButtonDesc::toggle_button(startup_label, state.show_on_startup())
            .compact()
            .with_accessible_name(startup_label);
        rail.button_action(
            KEY_WELCOME_STARTUP_TOGGLE,
            startup_btn,
            WelcomeHubAction::ToggleShowOnStartup,
        );
        rail.declare_semantic(KEY_WELCOME_STARTUP_TOGGLE, Role::Button, startup_label);

        let dismiss_btn = ButtonDesc::new(Rect::ZERO, COPY_ACTION_DISMISS)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_ACTION_DISMISS);
        rail.button_action(
            KEY_WELCOME_ACTION_DISMISS,
            dismiss_btn,
            WelcomeHubAction::DismissWelcomeHub,
        );
        rail.declare_semantic(
            KEY_WELCOME_ACTION_DISMISS,
            Role::Button,
            COPY_ACTION_DISMISS,
        );

        rail.declare_semantic(KEY_WELCOME_NAV_RAIL, Role::Group, COPY_ACC_NAV_RAIL);
    });
}

fn build_main_content(
    state: &WelcomeHubState,
    metrics: WelcomeHubViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let content_col_desc = RawNodeDesc::container()
        .column()
        .flex_grow(1.0)
        .height(Dim::percent(100.0))
        .fill(Token::SURFACE_SUNKEN.raw())
        .padding(Edges::ltrb(
            if metrics.compact { 10.0 } else { 14.0 },
            if metrics.compact { 8.0 } else { 12.0 },
            if metrics.compact { 10.0 } else { 14.0 },
            if metrics.compact { 8.0 } else { 12.0 },
        ))
        .gap(if metrics.compact { 8.0 } else { 10.0 });

    view.container(
        welcome_hub_key("daw_welcome_main_col"),
        content_col_desc,
        |col| {
            build_content_header(state, metrics, col);

            let scroll_cfg = ScrollViewConfig {
                desc: Some(
                    RawNodeDesc::container()
                        .width(Dim::percent(100.0))
                        .flex_grow(1.0)
                        .padding(Edges::ltrb(0.0, 0.0, 4.0, 6.0)),
                ),
                ..ScrollViewConfig::vertical()
            };

            col.scroll_view(KEY_WELCOME_CONTENT_SCROLL, scroll_cfg, |sv| {
                let inner_desc = RawNodeDesc::container()
                    .column()
                    .width(Dim::percent(100.0))
                    .gap(if metrics.compact { 10.0 } else { 14.0 });
                sv.container(
                    welcome_hub_key("daw_welcome_scroll_inner"),
                    inner_desc,
                    |body| match state.active_tab {
                        WelcomeHubTab::QuickStart => {
                            build_quick_start_section(state, metrics, body)
                        }
                        WelcomeHubTab::RecentProjects => {
                            build_recent_projects_section(state, metrics, body)
                        }
                        WelcomeHubTab::Templates => build_templates_section(state, metrics, body),
                        WelcomeHubTab::DemoSongs => build_demo_songs_section(state, metrics, body),
                    },
                );
            });

            col.declare_semantic(
                welcome_hub_key("daw_welcome_main_col"),
                Role::Group,
                COPY_ACC_CONTENT,
            );
        },
    );
}

fn build_content_header(
    state: &WelcomeHubState,
    metrics: WelcomeHubViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let (title, subtitle) = match state.active_tab {
        WelcomeHubTab::QuickStart => (COPY_SECTION_QUICK_TITLE, COPY_SECTION_QUICK_SUBTITLE),
        WelcomeHubTab::RecentProjects => (COPY_SECTION_RECENT_TITLE, COPY_SECTION_RECENT_SUBTITLE),
        WelcomeHubTab::Templates => (
            COPY_SECTION_TEMPLATES_TITLE,
            COPY_SECTION_TEMPLATES_SUBTITLE,
        ),
        WelcomeHubTab::DemoSongs => (COPY_SECTION_DEMOS_TITLE, COPY_SECTION_DEMOS_SUBTITLE),
    };

    let header_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(12.0, 8.0, 12.0, 8.0))
        .gap(4.0);

    view.container(
        welcome_hub_key("daw_welcome_header"),
        header_desc,
        |header| {
            let top_row = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(8.0);
            header.container(welcome_hub_key("daw_welcome_header_top"), top_row, |row| {
                row.text(
                    welcome_hub_key("daw_welcome_header_title"),
                    title,
                    TextStyle::sized(if metrics.compact { 15.0 } else { 17.0 }),
                );
                row.badge(
                    welcome_hub_key("daw_welcome_theme_badge"),
                    BadgeDesc::label(if is_dark_theme(state.theme) {
                        COPY_THEME_DARK
                    } else {
                        COPY_THEME_LIGHT
                    }),
                );
                row.badge(
                    KEY_WELCOME_STATUS_LINE,
                    BadgeDesc::label(state.status_message.clone()),
                );
            });
            header.text(
                welcome_hub_key("daw_welcome_header_subtitle"),
                subtitle,
                TextStyle::sized(if metrics.compact { 11.0 } else { 12.0 }),
            );
        },
    );
}

fn build_quick_start_section(
    state: &WelcomeHubState,
    metrics: WelcomeHubViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let hero_card = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(12.0, 10.0, 12.0, 10.0))
        .gap(6.0);
    view.container(
        welcome_hub_key("daw_welcome_hero_card"),
        hero_card,
        |hero| {
            hero.text(
                welcome_hub_key("daw_welcome_hero_tagline"),
                COPY_BRAND_TAGLINE,
                TextStyle::sized(if metrics.compact { 12.0 } else { 13.0 }),
            );
            let banner_cmds = build_hero_accent_banner_commands(
                state.theme,
                metrics.hero_banner_size.x,
                metrics.hero_banner_size.y,
            );
            hero.canvas_draw_list(
                KEY_WELCOME_HERO_BANNER,
                Some(metrics.hero_banner_size),
                banner_cmds,
            );
            hero.declare_semantic(KEY_WELCOME_HERO_BANNER, Role::Group, COPY_ACC_HERO_BANNER);
        },
    );

    view.text(
        welcome_hub_key("daw_welcome_quick_recent_title"),
        COPY_QUICK_RECENT_HEADER,
        TextStyle::sized(14.0),
    );
    let recent_entries = state.recent_store.entries();
    if recent_entries.is_empty() {
        build_recent_empty_card(view);
    } else {
        let preview_slice = &recent_entries[..recent_entries.len().min(metrics.grid_columns)];
        build_recent_cards_grid(preview_slice, state.now_unix_secs, metrics, 0, view);
    }

    view.text(
        welcome_hub_key("daw_welcome_quick_templates_title"),
        COPY_QUICK_TEMPLATES_HEADER,
        TextStyle::sized(14.0),
    );
    let featured_templates: Vec<&ProjectTemplateDescriptor> = template_catalog()
        .iter()
        .take(metrics.grid_columns)
        .collect();
    build_template_cards_grid(&featured_templates, metrics, 100, view);

    view.text(
        welcome_hub_key("daw_welcome_quick_demos_title"),
        COPY_QUICK_DEMOS_HEADER,
        TextStyle::sized(14.0),
    );
    build_demo_cards_grid(demo_song_catalog(), state.theme, metrics, 200, view);
}

fn build_recent_projects_section(
    state: &WelcomeHubState,
    metrics: WelcomeHubViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let missing_count = state.recent_store.missing_count();
    if missing_count > 0 {
        let bar_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::ACCENT_SOFT.raw())
            .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
            .gap(8.0);
        view.container(
            welcome_hub_key("daw_welcome_recent_missing_bar"),
            bar_desc,
            |bar| {
                bar.badge(
                    welcome_hub_key("daw_welcome_recent_missing_count"),
                    BadgeDesc::label(format!("发现 {missing_count} 项失效工程路径")),
                );
                let prune_btn = ButtonDesc::new(Rect::ZERO, COPY_RECENT_BTN_PRUNE_MISSING)
                    .with_variant(ButtonVariant::Primary)
                    .compact()
                    .with_accessible_name(COPY_RECENT_BTN_PRUNE_MISSING);
                bar.button_action(
                    KEY_WELCOME_RECENT_PRUNE_BTN,
                    prune_btn,
                    WelcomeHubAction::PruneMissingRecent,
                );
            },
        );
    }

    let entries = state.recent_store.entries();
    if entries.is_empty() {
        build_recent_empty_card(view);
    } else {
        build_recent_cards_grid(entries, state.now_unix_secs, metrics, 0, view);
    }
}

fn build_recent_empty_card(view: &mut ViewBuilder<'_>) {
    let card_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(16.0, 16.0, 16.0, 16.0))
        .gap(8.0);
    view.container(
        welcome_hub_key("daw_welcome_recent_empty"),
        card_desc,
        |card| {
            card.text(
                welcome_hub_key("daw_welcome_recent_empty_title"),
                COPY_RECENT_EMPTY_TITLE,
                TextStyle::sized(15.0),
            );
            card.text(
                welcome_hub_key("daw_welcome_recent_empty_desc"),
                COPY_RECENT_EMPTY_DESC,
                TextStyle::sized(12.0),
            );
            let actions_row = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(8.0);
            card.container(
                welcome_hub_key("daw_welcome_recent_empty_actions"),
                actions_row,
                |row| {
                    let blank_btn = ButtonDesc::new(Rect::ZERO, COPY_ACTION_NEW_BLANK)
                        .with_variant(ButtonVariant::Primary)
                        .compact();
                    row.button_action(
                        welcome_hub_key("daw_welcome_recent_empty_blank_btn"),
                        blank_btn,
                        WelcomeHubAction::CreateBlankProject,
                    );
                    let tmpl_btn = ButtonDesc::new(Rect::ZERO, COPY_NAV_TEMPLATES)
                        .with_variant(ButtonVariant::Subtle)
                        .compact();
                    row.button_action(
                        welcome_hub_key("daw_welcome_recent_empty_tmpl_btn"),
                        tmpl_btn,
                        WelcomeHubAction::SelectTab(WelcomeHubTab::Templates),
                    );
                },
            );
        },
    );
}

fn build_recent_cards_grid(
    entries: &[RecentProjectEntry],
    now_unix_secs: u64,
    metrics: WelcomeHubViewportMetrics,
    key_offset: usize,
    view: &mut ViewBuilder<'_>,
) {
    let cols = metrics.grid_columns.max(1);
    for (row_idx, chunk) in entries.chunks(cols).enumerate() {
        let row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(if metrics.compact { 10.0 } else { 14.0 });
        view.container(
            indexed_welcome_key(
                welcome_hub_key("daw_welcome_recent_row"),
                key_offset + row_idx,
            ),
            row_desc,
            |row| {
                for (col_idx, entry) in chunk.iter().enumerate() {
                    let idx = key_offset + row_idx * cols + col_idx;
                    build_recent_card(entry, now_unix_secs, metrics, idx, row);
                }
            },
        );
    }
}

fn build_recent_card(
    entry: &RecentProjectEntry,
    now_unix_secs: u64,
    metrics: WelcomeHubViewportMetrics,
    idx: usize,
    view: &mut ViewBuilder<'_>,
) {
    let card_fill = if entry.missing {
        Token::ACCENT_SOFT.raw()
    } else {
        Token::SURFACE_RAISED.raw()
    };
    let card_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.card_width_px))
        .fill(card_fill)
        .padding(Edges::ltrb(12.0, 10.0, 12.0, 10.0))
        .gap(6.0);

    view.container(
        indexed_welcome_key(KEY_WELCOME_RECENT_CARD_BASE, idx),
        card_desc,
        |card| {
            let title_row = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(6.0);
            card.container(
                indexed_welcome_key(welcome_hub_key("daw_welcome_recent_title_row"), idx),
                title_row,
                |row| {
                    row.text(
                        indexed_welcome_key(welcome_hub_key("daw_welcome_recent_name"), idx),
                        entry.name.clone(),
                        TextStyle::sized(14.0),
                    );
                    if entry.pinned {
                        row.badge(
                            indexed_welcome_key(welcome_hub_key("daw_welcome_recent_pin_tag"), idx),
                            BadgeDesc::label(COPY_RECENT_PINNED_BADGE),
                        );
                    }
                    if entry.missing {
                        row.badge(
                            indexed_welcome_key(
                                welcome_hub_key("daw_welcome_recent_miss_tag"),
                                idx,
                            ),
                            BadgeDesc::label(COPY_RECENT_MISSING_BADGE),
                        );
                    }
                },
            );

            let meta_row = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(6.0);
            card.container(
                indexed_welcome_key(welcome_hub_key("daw_welcome_recent_meta_row"), idx),
                meta_row,
                |row| {
                    row.badge(
                        indexed_welcome_key(welcome_hub_key("daw_welcome_recent_bpm"), idx),
                        BadgeDesc::label(format_bpm_and_signature(
                            entry.bpm_milli,
                            entry.time_sig_numerator,
                            entry.time_sig_denominator,
                        )),
                    );
                    row.badge(
                        indexed_welcome_key(welcome_hub_key("daw_welcome_recent_tracks"), idx),
                        BadgeDesc::label(format_track_count(entry.track_count)),
                    );
                    row.badge(
                        indexed_welcome_key(welcome_hub_key("daw_welcome_recent_time"), idx),
                        BadgeDesc::label(format_relative_timestamp(
                            entry.last_opened_unix_secs,
                            now_unix_secs,
                        )),
                    );
                },
            );

            let max_chars = if metrics.compact { 34 } else { 44 };
            card.text(
                indexed_welcome_key(welcome_hub_key("daw_welcome_recent_path"), idx),
                abbreviate_project_path(&entry.path, max_chars),
                TextStyle::sized(10.0),
            );

            let actions_row = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(6.0);
            card.container(
                indexed_welcome_key(welcome_hub_key("daw_welcome_recent_actions"), idx),
                actions_row,
                |row| {
                    let open_btn = ButtonDesc::new(Rect::ZERO, COPY_RECENT_BTN_OPEN)
                        .with_variant(if entry.missing {
                            ButtonVariant::Subtle
                        } else {
                            ButtonVariant::Primary
                        })
                        .compact()
                        .with_accessible_name(format!("打开工程 {}", entry.name));
                    row.button_action(
                        indexed_welcome_key(KEY_WELCOME_RECENT_OPEN_BASE, idx),
                        open_btn,
                        WelcomeHubAction::OpenRecentProject(entry.path.clone()),
                    );

                    let pin_label = if entry.pinned {
                        COPY_RECENT_BTN_UNPIN
                    } else {
                        COPY_RECENT_BTN_PIN
                    };
                    let pin_btn = ButtonDesc::new(Rect::ZERO, pin_label)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(format!("{pin_label} {}", entry.name));
                    row.button_action(
                        indexed_welcome_key(KEY_WELCOME_RECENT_PIN_BASE, idx),
                        pin_btn,
                        WelcomeHubAction::TogglePinRecent(entry.path.clone()),
                    );

                    let remove_btn = ButtonDesc::new(Rect::ZERO, COPY_RECENT_BTN_REMOVE)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(format!("移除 {}", entry.name));
                    row.button_action(
                        indexed_welcome_key(KEY_WELCOME_RECENT_REMOVE_BASE, idx),
                        remove_btn,
                        WelcomeHubAction::RemoveRecent(entry.path.clone()),
                    );
                },
            );
        },
    );
}

fn build_templates_section(
    state: &WelcomeHubState,
    metrics: WelcomeHubViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let filter_box = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(6.0);
    view.container(
        welcome_hub_key("daw_welcome_template_filter_box"),
        filter_box,
        |box_view| {
            let cat_row = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(6.0);
            box_view.container(
                welcome_hub_key("daw_welcome_template_cat_row"),
                cat_row,
                |row| {
                    let all_active = state.active_category.is_none();
                    let all_btn = ButtonDesc::new(Rect::ZERO, COPY_CATEGORY_ALL)
                        .with_variant(if all_active {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact();
                    row.button_action(
                        indexed_welcome_key(KEY_WELCOME_TEMPLATE_CATEGORY_BASE, 0),
                        all_btn,
                        WelcomeHubAction::SelectTemplateCategory(None),
                    );
                    for (idx, &category) in TemplateCategory::ALL.iter().enumerate() {
                        let active = state.active_category == Some(category);
                        let btn = ButtonDesc::new(Rect::ZERO, category.label())
                            .with_variant(if active {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Subtle
                            })
                            .compact();
                        row.button_action(
                            indexed_welcome_key(KEY_WELCOME_TEMPLATE_CATEGORY_BASE, idx + 1),
                            btn,
                            WelcomeHubAction::SelectTemplateCategory(Some(category)),
                        );
                    }
                },
            );

            let tag_row = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(6.0);
            box_view.container(
                welcome_hub_key("daw_welcome_template_tag_row"),
                tag_row,
                |row| {
                    row.text(
                        welcome_hub_key("daw_welcome_template_search_lbl"),
                        COPY_FILTER_SEARCH_LABEL,
                        TextStyle::sized(11.0),
                    );
                    for (idx, &tag) in QUICK_SEARCH_TAGS.iter().enumerate() {
                        let active = state.search_query.trim() == tag;
                        let btn = ButtonDesc::new(Rect::ZERO, tag)
                            .with_variant(if active {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Subtle
                            })
                            .compact();
                        row.button_action(
                            indexed_welcome_key(welcome_hub_key("daw_welcome_quick_tag"), idx),
                            btn,
                            WelcomeHubAction::SetSearchQuery(tag.to_string()),
                        );
                    }
                    if !state.search_query.is_empty() || state.active_category.is_some() {
                        let clear_btn = ButtonDesc::new(Rect::ZERO, COPY_FILTER_CLEAR_BTN)
                            .with_variant(ButtonVariant::Subtle)
                            .compact();
                        row.button_action(
                            KEY_WELCOME_SEARCH_CLEAR_BTN,
                            clear_btn,
                            WelcomeHubAction::ClearSearchQuery,
                        );
                    }
                },
            );
        },
    );

    let filtered = state.filtered_templates();
    if filtered.is_empty() {
        let empty_desc = RawNodeDesc::container()
            .column()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_RAISED.raw())
            .padding(Edges::ltrb(16.0, 14.0, 16.0, 14.0))
            .gap(6.0);
        view.container(
            welcome_hub_key("daw_welcome_templates_empty"),
            empty_desc,
            |card| {
                card.text(
                    welcome_hub_key("daw_welcome_templates_empty_title"),
                    COPY_FILTER_EMPTY_TITLE,
                    TextStyle::sized(14.0),
                );
                card.text(
                    welcome_hub_key("daw_welcome_templates_empty_desc"),
                    COPY_FILTER_EMPTY_DESC,
                    TextStyle::sized(12.0),
                );
                let clear_btn = ButtonDesc::new(Rect::ZERO, COPY_FILTER_CLEAR_BTN)
                    .with_variant(ButtonVariant::Primary)
                    .compact();
                card.button_action(
                    welcome_hub_key("daw_welcome_templates_empty_clear"),
                    clear_btn,
                    WelcomeHubAction::ClearSearchQuery,
                );
            },
        );
    } else {
        build_template_cards_grid(&filtered, metrics, 0, view);
    }
}

fn build_template_cards_grid(
    templates: &[&ProjectTemplateDescriptor],
    metrics: WelcomeHubViewportMetrics,
    key_offset: usize,
    view: &mut ViewBuilder<'_>,
) {
    let cols = metrics.grid_columns.max(1);
    for (row_idx, chunk) in templates.chunks(cols).enumerate() {
        let row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(if metrics.compact { 10.0 } else { 14.0 });
        view.container(
            indexed_welcome_key(
                welcome_hub_key("daw_welcome_template_row"),
                key_offset + row_idx,
            ),
            row_desc,
            |row| {
                for (col_idx, desc) in chunk.iter().enumerate() {
                    let idx = key_offset + row_idx * cols + col_idx;
                    build_template_card(desc, metrics, idx, row);
                }
            },
        );
    }
}

fn build_template_card(
    desc: &ProjectTemplateDescriptor,
    metrics: WelcomeHubViewportMetrics,
    idx: usize,
    view: &mut ViewBuilder<'_>,
) {
    let card_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.card_width_px))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(12.0, 10.0, 12.0, 10.0))
        .gap(6.0);

    view.container(
        indexed_welcome_key(KEY_WELCOME_TEMPLATE_CARD_BASE, idx),
        card_desc,
        |card| {
            let accent_cmds = build_template_accent_bar_commands(
                desc.accent_rgb,
                desc.tracks.len(),
                metrics.template_accent_size.x,
                metrics.template_accent_size.y,
            );
            card.canvas_draw_list(
                indexed_welcome_key(welcome_hub_key("daw_welcome_template_accent"), idx),
                Some(metrics.template_accent_size),
                accent_cmds,
            );

            let title_row = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(6.0);
            card.container(
                indexed_welcome_key(welcome_hub_key("daw_welcome_template_title_row"), idx),
                title_row,
                |row| {
                    row.text(
                        indexed_welcome_key(welcome_hub_key("daw_welcome_template_name"), idx),
                        desc.name,
                        TextStyle::sized(14.0),
                    );
                    row.badge(
                        indexed_welcome_key(welcome_hub_key("daw_welcome_template_cat"), idx),
                        BadgeDesc::label(desc.category.label()),
                    );
                },
            );

            let meta_row = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(6.0);
            card.container(
                indexed_welcome_key(welcome_hub_key("daw_welcome_template_meta"), idx),
                meta_row,
                |row| {
                    row.badge(
                        indexed_welcome_key(welcome_hub_key("daw_welcome_template_bpm"), idx),
                        BadgeDesc::label(format_bpm_and_signature(
                            desc.bpm_milli,
                            desc.time_sig_numerator,
                            desc.time_sig_denominator,
                        )),
                    );
                    row.badge(
                        indexed_welcome_key(welcome_hub_key("daw_welcome_template_tracks"), idx),
                        BadgeDesc::label(format_track_count(desc.tracks.len())),
                    );
                },
            );

            card.text(
                indexed_welcome_key(welcome_hub_key("daw_welcome_template_summary"), idx),
                desc.summary,
                TextStyle::sized(11.0),
            );

            let track_preview_row = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(4.0);
            card.container(
                indexed_welcome_key(welcome_hub_key("daw_welcome_template_track_row"), idx),
                track_preview_row,
                |row| {
                    for (t_idx, track) in desc.tracks.iter().take(3).enumerate() {
                        row.badge(
                            indexed_welcome_key(
                                welcome_hub_key("daw_welcome_template_track_chip"),
                                idx * 8 + t_idx,
                            ),
                            BadgeDesc::label(track.name),
                        );
                    }
                },
            );

            let create_btn = ButtonDesc::new(Rect::ZERO, COPY_TEMPLATE_BTN_CREATE)
                .with_variant(ButtonVariant::Primary)
                .compact()
                .with_accessible_name(format!("按模板 {} 新建工程", desc.name));
            card.button_action(
                indexed_welcome_key(KEY_WELCOME_TEMPLATE_CREATE_BASE, idx),
                create_btn,
                WelcomeHubAction::CreateFromTemplate(desc.id),
            );
        },
    );
}

fn build_demo_songs_section(
    state: &WelcomeHubState,
    metrics: WelcomeHubViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    build_demo_cards_grid(demo_song_catalog(), state.theme, metrics, 0, view);
}

fn build_demo_cards_grid(
    demos: &[DemoSongDescriptor],
    theme: ThemeKind,
    metrics: WelcomeHubViewportMetrics,
    key_offset: usize,
    view: &mut ViewBuilder<'_>,
) {
    let cols = metrics.grid_columns.clamp(1, 2);
    for (row_idx, chunk) in demos.chunks(cols).enumerate() {
        let row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(if metrics.compact { 10.0 } else { 14.0 });
        view.container(
            indexed_welcome_key(
                welcome_hub_key("daw_welcome_demo_row"),
                key_offset + row_idx,
            ),
            row_desc,
            |row| {
                for (col_idx, desc) in chunk.iter().enumerate() {
                    let idx = key_offset + row_idx * cols + col_idx;
                    build_demo_card(desc, theme, metrics, idx, row);
                }
            },
        );
    }
}

fn build_demo_card(
    desc: &DemoSongDescriptor,
    theme: ThemeKind,
    metrics: WelcomeHubViewportMetrics,
    idx: usize,
    view: &mut ViewBuilder<'_>,
) {
    let card_w = if metrics.grid_columns >= 2 {
        ((metrics.content_width_px - 38.0) / 2.0).max(metrics.card_width_px)
    } else {
        metrics.card_width_px
    };
    let wave_size = Vec2::new((card_w - 24.0).max(180.0), metrics.demo_waveform_size.y);

    let card_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(card_w))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(12.0, 10.0, 12.0, 10.0))
        .gap(6.0);

    view.container(
        indexed_welcome_key(KEY_WELCOME_DEMO_CARD_BASE, idx),
        card_desc,
        |card| {
            let title_row = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(6.0);
            card.container(
                indexed_welcome_key(welcome_hub_key("daw_welcome_demo_title_row"), idx),
                title_row,
                |row| {
                    row.text(
                        indexed_welcome_key(welcome_hub_key("daw_welcome_demo_title"), idx),
                        desc.title,
                        TextStyle::sized(14.0),
                    );
                    row.badge(
                        indexed_welcome_key(welcome_hub_key("daw_welcome_demo_offline"), idx),
                        BadgeDesc::label(COPY_DEMO_OFFLINE_BADGE),
                    );
                },
            );

            let wave_cmds =
                build_demo_waveform_preview_commands(desc, theme, wave_size.x, wave_size.y);
            card.canvas_draw_list(
                indexed_welcome_key(welcome_hub_key("daw_welcome_demo_wave"), idx),
                Some(wave_size),
                wave_cmds,
            );

            let meta_row = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(6.0);
            card.container(
                indexed_welcome_key(welcome_hub_key("daw_welcome_demo_meta"), idx),
                meta_row,
                |row| {
                    row.badge(
                        indexed_welcome_key(welcome_hub_key("daw_welcome_demo_style"), idx),
                        BadgeDesc::label(desc.style_label),
                    );
                    row.badge(
                        indexed_welcome_key(welcome_hub_key("daw_welcome_demo_bpm"), idx),
                        BadgeDesc::label(format_bpm_and_signature(
                            desc.bpm_milli,
                            desc.time_sig_numerator,
                            desc.time_sig_denominator,
                        )),
                    );
                    row.badge(
                        indexed_welcome_key(welcome_hub_key("daw_welcome_demo_bars"), idx),
                        BadgeDesc::label(format_bar_count(desc.bar_count)),
                    );
                    row.badge(
                        indexed_welcome_key(welcome_hub_key("daw_welcome_demo_tracks"), idx),
                        BadgeDesc::label(format_track_count(desc.track_count)),
                    );
                },
            );

            card.text(
                indexed_welcome_key(welcome_hub_key("daw_welcome_demo_summary"), idx),
                desc.summary,
                TextStyle::sized(11.0),
            );

            let lineup_row = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(4.0);
            card.container(
                indexed_welcome_key(welcome_hub_key("daw_welcome_demo_lineup"), idx),
                lineup_row,
                |row| {
                    for (t_idx, &name) in desc.track_names.iter().enumerate() {
                        row.badge(
                            indexed_welcome_key(
                                welcome_hub_key("daw_welcome_demo_track_chip"),
                                idx * 8 + t_idx,
                            ),
                            BadgeDesc::label(name),
                        );
                    }
                },
            );

            let actions_row = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(8.0);
            card.container(
                indexed_welcome_key(welcome_hub_key("daw_welcome_demo_actions"), idx),
                actions_row,
                |row| {
                    let play_btn = ButtonDesc::new(Rect::ZERO, COPY_DEMO_BTN_OPEN_AND_PLAY)
                        .with_variant(ButtonVariant::Primary)
                        .compact()
                        .with_accessible_name(format!("打开并立即试听 {}", desc.title));
                    row.button_action(
                        indexed_welcome_key(KEY_WELCOME_DEMO_PLAY_BASE, idx),
                        play_btn,
                        WelcomeHubAction::OpenDemoSong {
                            id: desc.id,
                            autoplay: true,
                        },
                    );

                    let open_btn = ButtonDesc::new(Rect::ZERO, COPY_DEMO_BTN_OPEN)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(format!("打开演示曲 {}", desc.title));
                    row.button_action(
                        indexed_welcome_key(KEY_WELCOME_DEMO_OPEN_BASE, idx),
                        open_btn,
                        WelcomeHubAction::OpenDemoSong {
                            id: desc.id,
                            autoplay: false,
                        },
                    );
                },
            );
        },
    );
}
