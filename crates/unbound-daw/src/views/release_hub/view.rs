use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, DividerDesc, RawNodeDesc, Role, ScrollViewConfig,
    TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::release_hub::copy::{
    COPY_RH_A11Y_BUDGET_CANVAS, COPY_RH_A11Y_DIAG_CARD, COPY_RH_A11Y_HEALTH_CANVAS,
    COPY_RH_A11Y_HEALTH_CARD, COPY_RH_A11Y_ROOT, COPY_RH_A11Y_UPDATE_CARD, COPY_RH_ABOUT_COPYRIGHT,
    COPY_RH_ABOUT_LICENSE, COPY_RH_ABOUT_UPDATER, COPY_RH_BADGE_OFFLINE,
    COPY_RH_BADGE_PRIVACY_GUARD, COPY_RH_BTN_CHECK_UPDATE, COPY_RH_BTN_DOWNLOAD_UPDATE,
    COPY_RH_BTN_EXPORT_BUNDLE, COPY_RH_BTN_REFRESH_HEALTH, COPY_RH_BTN_RESTART_APPLY,
    COPY_RH_BTN_RETRY_UPDATE, COPY_RH_BTN_TOGGLE_PREVIEW_HIDE, COPY_RH_BTN_TOGGLE_PREVIEW_SHOW,
    COPY_RH_BUDGET_BAR_LABEL, COPY_RH_HEALTH_BAR_LABEL, COPY_RH_PRIVACY_RULE_ENV,
    COPY_RH_PRIVACY_RULE_HOME, COPY_RH_PRIVACY_RULE_PROJECT, COPY_RH_PRIVACY_RULE_ZERO_MEDIA,
    COPY_RH_SECTION_ABOUT, COPY_RH_SECTION_DIAGNOSTICS, COPY_RH_SECTION_HEALTH,
    COPY_RH_SECTION_PRESET, COPY_RH_SECTION_PREVIEW, COPY_RH_SECTION_PRIVACY_RULES,
    COPY_RH_SECTION_UPDATE, COPY_RH_SUBTITLE, COPY_RH_TAB_ABOUT, COPY_RH_TAB_DIAGNOSTICS,
    COPY_RH_TAB_HEALTH, COPY_RH_TAB_OVERVIEW, COPY_RH_THEME_DARK, COPY_RH_THEME_LIGHT,
    COPY_RH_TITLE, COPY_RH_UPDATE_CHECKING, COPY_RH_UPDATE_IDLE, COPY_RH_UPDATE_SIGNATURE_OK,
    COPY_RH_UPDATE_SIGNATURE_PENDING, COPY_RH_UPDATE_UP_TO_DATE, COPY_RH_UPDATE_VERIFYING,
    channel_label, format_bundle_budget, format_download_progress, format_entry_meta,
    format_ready_to_restart, format_update_available, format_version_badge, health_level_label,
    latency_preset_label,
};
use crate::views::release_hub::diagnostics::MAX_DIAGNOSTICS_BUNDLE_BYTES;
use crate::views::release_hub::state::ReleaseHubState;
use crate::views::release_hub::types::{
    AudioLatencyPreset, HealthLevel, KEY_RELEASE_HUB_ABOUT_CARD, KEY_RELEASE_HUB_BODY_GRID,
    KEY_RELEASE_HUB_BUDGET_CANVAS, KEY_RELEASE_HUB_CHANNEL_BASE, KEY_RELEASE_HUB_CHECK_UPDATE_BTN,
    KEY_RELEASE_HUB_DIAG_CARD, KEY_RELEASE_HUB_DOWNLOAD_BTN, KEY_RELEASE_HUB_EXPORT_DIAG_BTN,
    KEY_RELEASE_HUB_HEADER, KEY_RELEASE_HUB_HEALTH_CANVAS, KEY_RELEASE_HUB_HEALTH_CARD,
    KEY_RELEASE_HUB_HEALTH_ROW_BASE, KEY_RELEASE_HUB_LEFT_COL, KEY_RELEASE_HUB_PRESET_BASE,
    KEY_RELEASE_HUB_PREVIEW_ROW_BASE, KEY_RELEASE_HUB_REFRESH_HEALTH_BTN,
    KEY_RELEASE_HUB_RESTART_BTN, KEY_RELEASE_HUB_RIGHT_COL, KEY_RELEASE_HUB_ROOT,
    KEY_RELEASE_HUB_SCROLL, KEY_RELEASE_HUB_STATUS_LINE, KEY_RELEASE_HUB_TAB_BASE,
    KEY_RELEASE_HUB_TAB_ROW, KEY_RELEASE_HUB_TOGGLE_PREVIEW_BTN, KEY_RELEASE_HUB_UPDATE_CARD,
    ReleaseChannel, ReleaseHubAction, ReleaseHubTab, ReleaseHubViewportMetrics, UpdateStage,
    indexed_release_hub_key, release_hub_key,
};
use crate::views::tracks::is_dark_theme;

fn tab_label(tab: ReleaseHubTab) -> &'static str {
    match tab {
        ReleaseHubTab::Overview => COPY_RH_TAB_OVERVIEW,
        ReleaseHubTab::HealthCheck => COPY_RH_TAB_HEALTH,
        ReleaseHubTab::Diagnostics => COPY_RH_TAB_DIAGNOSTICS,
        ReleaseHubTab::About => COPY_RH_TAB_ABOUT,
    }
}

pub fn build_bundle_budget_bar_commands(
    state: &ReleaseHubState,
    canvas_w: f32,
    canvas_h: f32,
) -> Vec<Draw2dCommand> {
    let dark = is_dark_theme(state.theme);
    let bg = if dark {
        Draw2dColor::Rgba([22, 27, 38, 255])
    } else {
        Draw2dColor::Rgba([236, 240, 247, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([58, 68, 86, 255])
    } else {
        Draw2dColor::Rgba([192, 200, 214, 255])
    };
    let ratio = ((state.estimated_bundle_bytes() as f32) / (MAX_DIAGNOSTICS_BUNDLE_BYTES as f32))
        .clamp(0.03, 1.0);
    let fill = if ratio < 0.65 {
        if dark {
            Draw2dColor::Rgba([58, 198, 138, 255])
        } else {
            Draw2dColor::Rgba([26, 148, 96, 255])
        }
    } else if ratio < 0.90 {
        if dark {
            Draw2dColor::Rgba([238, 182, 58, 255])
        } else {
            Draw2dColor::Rgba([202, 132, 18, 255])
        }
    } else if dark {
        Draw2dColor::Rgba([236, 86, 86, 255])
    } else {
        Draw2dColor::Rgba([204, 44, 44, 255])
    };

    let inner_w = (canvas_w - 4.0).max(0.0);
    let inner_h = (canvas_h - 4.0).max(0.0);
    let fill_w = (inner_w * ratio).max(8.0).min(inner_w);

    vec![
        Draw2dCommand::Rect {
            rect: Rect::new(0.0, 0.0, canvas_w, canvas_h),
            fill: bg,
            stroke: border,
            stroke_width: 1.0,
            opacity: 1.0,
        },
        Draw2dCommand::Rect {
            rect: Rect::new(2.0, 2.0, fill_w, inner_h),
            fill,
            stroke: fill,
            stroke_width: 0.0,
            opacity: 0.92,
        },
        Draw2dCommand::Line {
            start: Vec2::new(canvas_w * 0.75, 1.0),
            end: Vec2::new(canvas_w * 0.75, (canvas_h - 1.0).max(1.0)),
            color: border,
            width: 1.2,
            opacity: 0.85,
        },
    ]
}

pub fn build_health_overview_bar_commands(
    state: &ReleaseHubState,
    canvas_w: f32,
    canvas_h: f32,
) -> Vec<Draw2dCommand> {
    let dark = is_dark_theme(state.theme);
    let bg = if dark {
        Draw2dColor::Rgba([22, 27, 38, 255])
    } else {
        Draw2dColor::Rgba([236, 240, 247, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([58, 68, 86, 255])
    } else {
        Draw2dColor::Rgba([192, 200, 214, 255])
    };

    let mut cmds = vec![Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, canvas_w, canvas_h),
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    }];

    let count = state.health_items.len().max(1);
    let gap = 3.0_f32;
    let usable_w = (canvas_w - 4.0 - gap * (count.saturating_sub(1) as f32)).max(1.0);
    let seg_w = usable_w / (count as f32);
    let inner_h = (canvas_h - 4.0).max(1.0);

    for (idx, item) in state.health_items.iter().enumerate() {
        let color = match item.level {
            HealthLevel::Healthy => {
                if dark {
                    Draw2dColor::Rgba([58, 198, 138, 255])
                } else {
                    Draw2dColor::Rgba([26, 148, 96, 255])
                }
            }
            HealthLevel::Warning => {
                if dark {
                    Draw2dColor::Rgba([238, 182, 58, 255])
                } else {
                    Draw2dColor::Rgba([202, 132, 18, 255])
                }
            }
            HealthLevel::Critical => {
                if dark {
                    Draw2dColor::Rgba([236, 86, 86, 255])
                } else {
                    Draw2dColor::Rgba([204, 44, 44, 255])
                }
            }
        };
        let x = 2.0 + (idx as f32) * (seg_w + gap);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(x, 2.0, seg_w, inner_h),
            fill: color,
            stroke: color,
            stroke_width: 0.0,
            opacity: 0.92,
        });
    }

    cmds
}

fn build_update_card(state: &ReleaseHubState, view: &mut ViewBuilder<'_>) {
    let card_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(14.0, 12.0, 14.0, 12.0))
        .gap(8.0);
    view.container(KEY_RELEASE_HUB_UPDATE_CARD, card_desc, |card| {
        let title_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        card.container(
            release_hub_key("daw_rh_update_title_row"),
            title_row,
            |row| {
                row.text(
                    release_hub_key("daw_rh_update_title"),
                    COPY_RH_SECTION_UPDATE,
                    TextStyle::sized(14.0),
                );
                row.badge(
                    release_hub_key("daw_rh_version_badge"),
                    BadgeDesc::label(format_version_badge(&state.current_version, state.channel)),
                );
            },
        );

        let channel_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        card.container(release_hub_key("daw_rh_channel_row"), channel_row, |row| {
            for (idx, channel) in ReleaseChannel::ALL.iter().copied().enumerate() {
                let selected = state.channel == channel;
                let btn = ButtonDesc::new(Rect::ZERO, channel_label(channel))
                    .with_variant(if selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(channel_label(channel));
                row.button_action(
                    indexed_release_hub_key(KEY_RELEASE_HUB_CHANNEL_BASE, idx),
                    btn,
                    ReleaseHubAction::SelectChannel(channel),
                );
            }
        });

        let stage_box = RawNodeDesc::container()
            .column()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_SUNKEN.raw())
            .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
            .gap(6.0);
        card.container(
            release_hub_key("daw_rh_update_stage_box"),
            stage_box,
            |box_v| match &state.update_stage {
                UpdateStage::Idle => {
                    box_v.text(
                        release_hub_key("daw_rh_stage_text"),
                        COPY_RH_UPDATE_IDLE,
                        TextStyle::sized(12.0),
                    );
                }
                UpdateStage::Checking => {
                    box_v.text(
                        release_hub_key("daw_rh_stage_text"),
                        COPY_RH_UPDATE_CHECKING,
                        TextStyle::sized(12.0),
                    );
                }
                UpdateStage::UpToDate => {
                    box_v.text(
                        release_hub_key("daw_rh_stage_text"),
                        COPY_RH_UPDATE_UP_TO_DATE,
                        TextStyle::sized(12.0),
                    );
                }
                UpdateStage::UpdateAvailable {
                    latest_version,
                    release_notes_summary,
                    delta_patch_bytes,
                    full_package_bytes,
                    signature_verified,
                } => {
                    box_v.text(
                        release_hub_key("daw_rh_stage_text"),
                        format_update_available(
                            latest_version,
                            *delta_patch_bytes,
                            *full_package_bytes,
                        ),
                        TextStyle::sized(12.0),
                    );
                    box_v.text(
                        release_hub_key("daw_rh_stage_notes"),
                        release_notes_summary.clone(),
                        TextStyle::sized(11.0),
                    );
                    box_v.badge(
                        release_hub_key("daw_rh_stage_sig"),
                        BadgeDesc::label(if *signature_verified {
                            COPY_RH_UPDATE_SIGNATURE_OK
                        } else {
                            COPY_RH_UPDATE_SIGNATURE_PENDING
                        }),
                    );
                }
                UpdateStage::Downloading {
                    progress_percent, ..
                } => {
                    box_v.text(
                        release_hub_key("daw_rh_stage_text"),
                        format_download_progress(*progress_percent),
                        TextStyle::sized(12.0),
                    );
                }
                UpdateStage::Verifying { .. } => {
                    box_v.text(
                        release_hub_key("daw_rh_stage_text"),
                        COPY_RH_UPDATE_VERIFYING,
                        TextStyle::sized(12.0),
                    );
                }
                UpdateStage::ReadyToRestart { target_version } => {
                    box_v.text(
                        release_hub_key("daw_rh_stage_text"),
                        format_ready_to_restart(target_version),
                        TextStyle::sized(12.0),
                    );
                }
                UpdateStage::Error { message } => {
                    box_v.text(
                        release_hub_key("daw_rh_stage_text"),
                        message.clone(),
                        TextStyle::sized(12.0),
                    );
                }
            },
        );

        let action_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        card.container(
            release_hub_key("daw_rh_update_actions"),
            action_row,
            |row| {
                let check_label = if matches!(state.update_stage, UpdateStage::Error { .. }) {
                    COPY_RH_BTN_RETRY_UPDATE
                } else {
                    COPY_RH_BTN_CHECK_UPDATE
                };
                let check_btn = ButtonDesc::new(Rect::ZERO, check_label)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(check_label);
                row.button_action(
                    KEY_RELEASE_HUB_CHECK_UPDATE_BTN,
                    check_btn,
                    ReleaseHubAction::CheckForUpdates,
                );

                if matches!(state.update_stage, UpdateStage::UpdateAvailable { .. }) {
                    let dl_btn = ButtonDesc::new(Rect::ZERO, COPY_RH_BTN_DOWNLOAD_UPDATE)
                        .with_variant(ButtonVariant::Primary)
                        .compact()
                        .with_accessible_name(COPY_RH_BTN_DOWNLOAD_UPDATE);
                    row.button_action(
                        KEY_RELEASE_HUB_DOWNLOAD_BTN,
                        dl_btn,
                        ReleaseHubAction::StartUpdateDownload,
                    );
                } else if matches!(state.update_stage, UpdateStage::ReadyToRestart { .. }) {
                    let restart_btn = ButtonDesc::new(Rect::ZERO, COPY_RH_BTN_RESTART_APPLY)
                        .with_variant(ButtonVariant::Primary)
                        .compact()
                        .with_accessible_name(COPY_RH_BTN_RESTART_APPLY);
                    row.button_action(
                        KEY_RELEASE_HUB_RESTART_BTN,
                        restart_btn,
                        ReleaseHubAction::RequestRestartToApply,
                    );
                }
            },
        );

        card.declare_semantic(
            KEY_RELEASE_HUB_UPDATE_CARD,
            Role::Group,
            COPY_RH_A11Y_UPDATE_CARD,
        );
    });
}

fn build_health_card(
    state: &ReleaseHubState,
    metrics: ReleaseHubViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let card_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(14.0, 12.0, 14.0, 12.0))
        .gap(8.0);
    view.container(KEY_RELEASE_HUB_HEALTH_CARD, card_desc, |card| {
        let header = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        card.container(release_hub_key("daw_rh_health_header"), header, |row| {
            row.text(
                release_hub_key("daw_rh_health_title"),
                COPY_RH_SECTION_HEALTH,
                TextStyle::sized(14.0),
            );
            let refresh_btn = ButtonDesc::new(Rect::ZERO, COPY_RH_BTN_REFRESH_HEALTH)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_RH_BTN_REFRESH_HEALTH);
            row.button_action(
                KEY_RELEASE_HUB_REFRESH_HEALTH_BTN,
                refresh_btn,
                ReleaseHubAction::RefreshHealthChecks,
            );
        });

        card.text(
            release_hub_key("daw_rh_health_bar_label"),
            COPY_RH_HEALTH_BAR_LABEL,
            TextStyle::sized(10.0),
        );
        let health_cmds = build_health_overview_bar_commands(
            state,
            metrics.health_bar_size.x,
            metrics.health_bar_size.y,
        );
        card.canvas_draw_list(
            KEY_RELEASE_HUB_HEALTH_CANVAS,
            Some(metrics.health_bar_size),
            health_cmds,
        );
        card.declare_semantic(
            KEY_RELEASE_HUB_HEALTH_CANVAS,
            Role::Canvas,
            COPY_RH_A11Y_HEALTH_CANVAS,
        );

        for (idx, item) in state.health_items.iter().enumerate() {
            let row_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .fill(Token::SURFACE_SUNKEN.raw())
                .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
                .gap(8.0);
            card.container(
                indexed_release_hub_key(KEY_RELEASE_HUB_HEALTH_ROW_BASE, idx),
                row_desc,
                |row| {
                    row.badge(
                        indexed_release_hub_key(release_hub_key("daw_rh_health_lvl"), idx),
                        BadgeDesc::label(health_level_label(item.level)),
                    );
                    let info_col = RawNodeDesc::container().column().flex_grow(1.0).gap(2.0);
                    row.container(
                        indexed_release_hub_key(release_hub_key("daw_rh_health_info"), idx),
                        info_col,
                        |col| {
                            col.text(
                                indexed_release_hub_key(release_hub_key("daw_rh_health_name"), idx),
                                item.title.clone(),
                                TextStyle::sized(12.0),
                            );
                            col.text(
                                indexed_release_hub_key(
                                    release_hub_key("daw_rh_health_detail"),
                                    idx,
                                ),
                                item.detail.clone(),
                                TextStyle::sized(10.0),
                            );
                        },
                    );
                    row.badge(
                        indexed_release_hub_key(release_hub_key("daw_rh_health_metric"), idx),
                        BadgeDesc::label(item.metric_badge.clone()),
                    );
                },
            );
        }

        card.divider(release_hub_key("daw_rh_preset_div"), DividerDesc::rule());
        card.text(
            release_hub_key("daw_rh_preset_title"),
            COPY_RH_SECTION_PRESET,
            TextStyle::sized(12.0),
        );
        let preset_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        card.container(release_hub_key("daw_rh_preset_row"), preset_row, |row| {
            for (idx, preset) in AudioLatencyPreset::ALL.iter().copied().enumerate() {
                let active = state.audio_preset == preset;
                let btn = ButtonDesc::new(Rect::ZERO, latency_preset_label(preset))
                    .with_variant(if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(latency_preset_label(preset));
                row.button_action(
                    indexed_release_hub_key(KEY_RELEASE_HUB_PRESET_BASE, idx),
                    btn,
                    ReleaseHubAction::SelectLatencyPreset(preset),
                );
            }
        });

        card.declare_semantic(
            KEY_RELEASE_HUB_HEALTH_CARD,
            Role::Group,
            COPY_RH_A11Y_HEALTH_CARD,
        );
    });
}

fn build_diagnostics_card(
    state: &ReleaseHubState,
    metrics: ReleaseHubViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let card_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(14.0, 12.0, 14.0, 12.0))
        .gap(8.0);
    view.container(KEY_RELEASE_HUB_DIAG_CARD, card_desc, |card| {
        let header = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        card.container(release_hub_key("daw_rh_diag_header"), header, |row| {
            row.text(
                release_hub_key("daw_rh_diag_title"),
                COPY_RH_SECTION_DIAGNOSTICS,
                TextStyle::sized(14.0),
            );
            row.badge(
                release_hub_key("daw_rh_diag_zero_media"),
                BadgeDesc::label(COPY_RH_BADGE_PRIVACY_GUARD),
            );
        });

        card.text(
            release_hub_key("daw_rh_budget_label"),
            format!(
                "{} · {}",
                COPY_RH_BUDGET_BAR_LABEL,
                format_bundle_budget(state.estimated_bundle_bytes(), MAX_DIAGNOSTICS_BUNDLE_BYTES)
            ),
            TextStyle::sized(11.0),
        );
        let budget_cmds = build_bundle_budget_bar_commands(
            state,
            metrics.budget_bar_size.x,
            metrics.budget_bar_size.y,
        );
        card.canvas_draw_list(
            KEY_RELEASE_HUB_BUDGET_CANVAS,
            Some(metrics.budget_bar_size),
            budget_cmds,
        );
        card.declare_semantic(
            KEY_RELEASE_HUB_BUDGET_CANVAS,
            Role::Canvas,
            COPY_RH_A11Y_BUDGET_CANVAS,
        );

        let rules_box = RawNodeDesc::container()
            .column()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_SUNKEN.raw())
            .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
            .gap(4.0);
        card.container(
            release_hub_key("daw_rh_privacy_rules"),
            rules_box,
            |box_v| {
                box_v.text(
                    release_hub_key("daw_rh_rules_heading"),
                    COPY_RH_SECTION_PRIVACY_RULES,
                    TextStyle::sized(12.0),
                );
                for (idx, rule) in [
                    COPY_RH_PRIVACY_RULE_HOME,
                    COPY_RH_PRIVACY_RULE_PROJECT,
                    COPY_RH_PRIVACY_RULE_ENV,
                    COPY_RH_PRIVACY_RULE_ZERO_MEDIA,
                ]
                .iter()
                .enumerate()
                {
                    box_v.text(
                        indexed_release_hub_key(release_hub_key("daw_rh_rule_item"), idx),
                        format!("• {rule}"),
                        TextStyle::sized(11.0),
                    );
                }
            },
        );

        let preview_header = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        card.container(
            release_hub_key("daw_rh_preview_header"),
            preview_header,
            |row| {
                row.text(
                    release_hub_key("daw_rh_preview_title"),
                    COPY_RH_SECTION_PREVIEW,
                    TextStyle::sized(12.0),
                );
                let toggle_label = if state.preview_expanded {
                    COPY_RH_BTN_TOGGLE_PREVIEW_HIDE
                } else {
                    COPY_RH_BTN_TOGGLE_PREVIEW_SHOW
                };
                let toggle_btn = ButtonDesc::new(Rect::ZERO, toggle_label)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(toggle_label);
                row.button_action(
                    KEY_RELEASE_HUB_TOGGLE_PREVIEW_BTN,
                    toggle_btn,
                    ReleaseHubAction::ToggleDiagnosticsPreview,
                );
            },
        );

        if state.preview_expanded {
            for (idx, entry) in state.diagnostics_preview.iter().enumerate() {
                let row_desc = RawNodeDesc::container()
                    .column()
                    .width(Dim::percent(100.0))
                    .fill(Token::SURFACE_SUNKEN.raw())
                    .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
                    .gap(3.0);
                card.container(
                    indexed_release_hub_key(KEY_RELEASE_HUB_PREVIEW_ROW_BASE, idx),
                    row_desc,
                    |item| {
                        let top = RawNodeDesc::container()
                            .row()
                            .width(Dim::percent(100.0))
                            .gap(6.0);
                        item.container(
                            indexed_release_hub_key(release_hub_key("daw_rh_prev_top"), idx),
                            top,
                            |row| {
                                row.text(
                                    indexed_release_hub_key(
                                        release_hub_key("daw_rh_prev_name"),
                                        idx,
                                    ),
                                    entry.file_name.clone(),
                                    TextStyle::sized(11.0),
                                );
                                row.badge(
                                    indexed_release_hub_key(
                                        release_hub_key("daw_rh_prev_meta"),
                                        idx,
                                    ),
                                    BadgeDesc::label(format_entry_meta(
                                        entry.estimated_bytes,
                                        entry.redaction_count,
                                    )),
                                );
                            },
                        );
                        item.text(
                            indexed_release_hub_key(release_hub_key("daw_rh_prev_desc"), idx),
                            entry.description.clone(),
                            TextStyle::sized(10.0),
                        );
                    },
                );
            }
        }

        let export_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        card.container(release_hub_key("daw_rh_export_row"), export_row, |row| {
            let export_btn = ButtonDesc::new(Rect::ZERO, COPY_RH_BTN_EXPORT_BUNDLE)
                .with_variant(ButtonVariant::Primary)
                .compact()
                .with_accessible_name(COPY_RH_BTN_EXPORT_BUNDLE);
            row.button_action(
                KEY_RELEASE_HUB_EXPORT_DIAG_BTN,
                export_btn,
                ReleaseHubAction::ExportDiagnosticsBundle,
            );
        });

        card.declare_semantic(
            KEY_RELEASE_HUB_DIAG_CARD,
            Role::Group,
            COPY_RH_A11Y_DIAG_CARD,
        );
    });
}

fn build_about_card(state: &ReleaseHubState, view: &mut ViewBuilder<'_>) {
    let card_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(14.0, 12.0, 14.0, 12.0))
        .gap(6.0);
    view.container(KEY_RELEASE_HUB_ABOUT_CARD, card_desc, |card| {
        card.text(
            release_hub_key("daw_rh_about_title"),
            COPY_RH_SECTION_ABOUT,
            TextStyle::sized(14.0),
        );
        card.text(
            release_hub_key("daw_rh_about_ver"),
            format!(
                "{} · {}",
                COPY_RH_ABOUT_COPYRIGHT,
                format_version_badge(&state.current_version, state.channel)
            ),
            TextStyle::sized(12.0),
        );
        card.text(
            release_hub_key("daw_rh_about_updater"),
            COPY_RH_ABOUT_UPDATER,
            TextStyle::sized(11.0),
        );
        card.text(
            release_hub_key("daw_rh_about_license"),
            COPY_RH_ABOUT_LICENSE,
            TextStyle::sized(11.0),
        );
    });
}

pub fn build_release_hub_view(
    state: &ReleaseHubState,
    metrics: ReleaseHubViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.width_px))
        .height(Dim::px(metrics.height_px))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(16.0, 14.0, 16.0, 12.0))
        .gap(10.0);

    view.container(KEY_RELEASE_HUB_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(10.0);
        root.container(KEY_RELEASE_HUB_HEADER, header_desc, |header| {
            let title_col = RawNodeDesc::container().column().flex_grow(1.0).gap(2.0);
            header.container(release_hub_key("daw_rh_title_col"), title_col, |col| {
                col.text(
                    release_hub_key("daw_rh_title"),
                    COPY_RH_TITLE,
                    TextStyle::sized(18.0),
                );
                col.text(
                    release_hub_key("daw_rh_subtitle"),
                    COPY_RH_SUBTITLE,
                    TextStyle::sized(11.0),
                );
            });
            header.badge(
                release_hub_key("daw_rh_offline_badge"),
                BadgeDesc::label(COPY_RH_BADGE_OFFLINE),
            );
            header.badge(
                release_hub_key("daw_rh_theme_badge"),
                BadgeDesc::label(if is_dark_theme(state.theme) {
                    COPY_RH_THEME_DARK
                } else {
                    COPY_RH_THEME_LIGHT
                }),
            );
        });

        let tab_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        root.container(KEY_RELEASE_HUB_TAB_ROW, tab_row_desc, |tabs| {
            for (idx, tab) in ReleaseHubTab::ALL.iter().copied().enumerate() {
                let selected = state.active_tab == tab;
                let btn = ButtonDesc::new(Rect::ZERO, tab_label(tab))
                    .with_variant(if selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(tab_label(tab));
                tabs.button_action(
                    indexed_release_hub_key(KEY_RELEASE_HUB_TAB_BASE, idx),
                    btn,
                    ReleaseHubAction::SelectTab(tab),
                );
            }
        });

        root.divider(release_hub_key("daw_rh_top_div"), DividerDesc::rule());

        let scroll_cfg = ScrollViewConfig {
            desc: Some(
                RawNodeDesc::container()
                    .column()
                    .width(Dim::percent(100.0))
                    .flex_grow(1.0)
                    .gap(10.0),
            ),
            ..ScrollViewConfig::vertical()
        };
        root.scroll_view(KEY_RELEASE_HUB_SCROLL, scroll_cfg, |body| {
            match state.active_tab {
                ReleaseHubTab::Overview => {
                    if metrics.compact {
                        build_update_card(state, body);
                        build_diagnostics_card(state, metrics, body);
                        build_health_card(state, metrics, body);
                    } else {
                        let grid_desc = RawNodeDesc::container()
                            .row()
                            .width(Dim::percent(100.0))
                            .gap(12.0);
                        body.container(KEY_RELEASE_HUB_BODY_GRID, grid_desc, |grid| {
                            let left_desc = RawNodeDesc::container()
                                .column()
                                .width(Dim::percent(49.0))
                                .gap(10.0);
                            grid.container(KEY_RELEASE_HUB_LEFT_COL, left_desc, |left| {
                                build_update_card(state, left);
                                build_health_card(state, metrics, left);
                            });

                            let right_desc = RawNodeDesc::container()
                                .column()
                                .width(Dim::percent(49.0))
                                .gap(10.0);
                            grid.container(KEY_RELEASE_HUB_RIGHT_COL, right_desc, |right| {
                                build_diagnostics_card(state, metrics, right);
                                build_about_card(state, right);
                            });
                        });
                    }
                }
                ReleaseHubTab::HealthCheck => {
                    build_health_card(state, metrics, body);
                }
                ReleaseHubTab::Diagnostics => {
                    build_diagnostics_card(state, metrics, body);
                }
                ReleaseHubTab::About => {
                    build_about_card(state, body);
                }
            }
        });

        let status_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_SUNKEN.raw())
            .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
            .gap(8.0);
        root.container(KEY_RELEASE_HUB_STATUS_LINE, status_desc, |status| {
            status.text(
                release_hub_key("daw_rh_status_text"),
                state.status_notice.clone(),
                TextStyle::sized(11.0),
            );
        });

        root.declare_semantic(KEY_RELEASE_HUB_ROOT, Role::Group, COPY_RH_A11Y_ROOT);
    });
}
