use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, ScrollViewConfig, TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::perf_export_hud::a11y::build_a11y_focus_bar;
use crate::views::perf_export_hud::copy::{
    COPY_ACC_HUD_BUDGET_CANVAS, COPY_ACC_HUD_PANEL, COPY_ACC_ROOT_PANEL, COPY_HUD_ALERT_CRITICAL,
    COPY_HUD_ALERT_NORMAL, COPY_HUD_ALERT_PEAK_DESC, COPY_HUD_ALERT_WARNING,
    COPY_HUD_ALERT_XRUN_DESC, COPY_HUD_BTN_RESET_XRUN, COPY_HUD_BTN_SUGGEST_FREEZE,
    COPY_HUD_BUDGET_BAR_LABEL, COPY_HUD_HOTSPOT_EMPTY, COPY_HUD_HOTSPOT_SECTION,
    COPY_HUD_METRIC_BUFFER, COPY_HUD_METRIC_LATENCY, COPY_HUD_METRIC_LOAD,
    COPY_HUD_METRIC_TRUE_PEAK, COPY_HUD_METRIC_VOICES, COPY_HUD_METRIC_XRUN, COPY_HUD_MODE_COMPACT,
    COPY_HUD_MODE_EXPANDED, COPY_HUD_SUBTITLE, COPY_HUD_TITLE, COPY_HUD_TOGGLE_COMPACT,
    COPY_HUD_TOGGLE_EXPAND, COPY_THEME_DARK, COPY_THEME_LIGHT, format_buffer_and_sample_rate,
    format_callback_latency_and_budget, format_hotspot_summary, format_load_percent,
    format_true_peak_db, format_voice_usage, format_xrun_count,
};
use crate::views::perf_export_hud::export_wizard::build_export_wizard_panel;
use crate::views::perf_export_hud::preset_row::build_preset_load_list;
use crate::views::perf_export_hud::state::PerfExportHudState;
use crate::views::perf_export_hud::types::{
    HudAlertLevel, HudDisplayMode, KEY_HUD_BUDGET_CANVAS, KEY_HUD_FREEZE_HOTSPOT_BTN,
    KEY_HUD_HEADER, KEY_HUD_HOTSPOT_LIST, KEY_HUD_HOTSPOT_ROW_BASE, KEY_HUD_PANEL,
    KEY_HUD_RESET_XRUN_BTN, KEY_HUD_TOGGLE_MODE_BTN, KEY_PERF_EXPORT_ROOT, KEY_PERF_EXPORT_SCROLL,
    KEY_STATUS_LINE, PerfExportHudAction, PerfExportViewportMetrics, indexed_perf_key,
    perf_hud_key,
};
use crate::views::tracks::is_dark_theme;

pub fn build_callback_budget_bar_commands(
    state: &PerfExportHudState,
    canvas_w: f32,
    canvas_h: f32,
) -> Vec<Draw2dCommand> {
    let dark = is_dark_theme(state.theme);
    let bg = if dark {
        Draw2dColor::Rgba([22, 26, 36, 255])
    } else {
        Draw2dColor::Rgba([238, 241, 247, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([58, 66, 84, 255])
    } else {
        Draw2dColor::Rgba([196, 204, 218, 255])
    };
    let fill_color = match state.telemetry.alert_level() {
        HudAlertLevel::Normal => {
            if dark {
                Draw2dColor::Rgba([62, 198, 134, 255])
            } else {
                Draw2dColor::Rgba([28, 148, 92, 255])
            }
        }
        HudAlertLevel::Warning => {
            if dark {
                Draw2dColor::Rgba([236, 178, 56, 255])
            } else {
                Draw2dColor::Rgba([204, 132, 18, 255])
            }
        }
        HudAlertLevel::Critical => {
            if dark {
                Draw2dColor::Rgba([236, 82, 82, 255])
            } else {
                Draw2dColor::Rgba([202, 42, 42, 255])
            }
        }
    };
    let warn_mark = if dark {
        Draw2dColor::Rgba([244, 196, 84, 210])
    } else {
        Draw2dColor::Rgba([196, 128, 20, 210])
    };

    let ratio = state.telemetry.budget_ratio().clamp(0.0, 1.0);
    let inner_w = (canvas_w - 4.0).max(0.0);
    let inner_h = (canvas_h - 4.0).max(0.0);
    let fill_w = inner_w * ratio;

    let mut cmds = Vec::with_capacity(4);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, canvas_w, canvas_h),
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    if fill_w > 0.5 {
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(2.0, 2.0, fill_w, inner_h),
            fill: fill_color,
            stroke: fill_color,
            stroke_width: 0.0,
            opacity: 0.92,
        });
    }
    let warn_x = canvas_w * 0.75;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(warn_x, 1.0),
        end: Vec2::new(warn_x, (canvas_h - 1.0).max(1.0)),
        color: warn_mark,
        width: 1.5,
        opacity: 0.9,
    });
    cmds
}

pub fn build_perf_hud_panel(
    state: &PerfExportHudState,
    metrics: PerfExportViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let alert_level = state.telemetry.alert_level();
    let alert_label = match alert_level {
        HudAlertLevel::Normal => COPY_HUD_ALERT_NORMAL,
        HudAlertLevel::Warning => COPY_HUD_ALERT_WARNING,
        HudAlertLevel::Critical => COPY_HUD_ALERT_CRITICAL,
    };
    let mode_badge = match state.hud_mode {
        HudDisplayMode::CompactTopBar => COPY_HUD_MODE_COMPACT,
        HudDisplayMode::ExpandedDetail => COPY_HUD_MODE_EXPANDED,
    };
    let toggle_label = match state.hud_mode {
        HudDisplayMode::CompactTopBar => COPY_HUD_TOGGLE_EXPAND,
        HudDisplayMode::ExpandedDetail => COPY_HUD_TOGGLE_COMPACT,
    };

    let panel_fill = if alert_level == HudAlertLevel::Critical {
        Token::ACCENT_SOFT.raw()
    } else {
        Token::SURFACE_RAISED.raw()
    };

    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(panel_fill)
        .padding(Edges::ltrb(
            if metrics.narrow { 8.0 } else { 12.0 },
            if metrics.narrow { 6.0 } else { 10.0 },
            if metrics.narrow { 8.0 } else { 12.0 },
            if metrics.narrow { 6.0 } else { 10.0 },
        ))
        .gap(if metrics.narrow { 5.0 } else { 8.0 });

    view.container(KEY_HUD_PANEL, panel_desc, |panel| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(if metrics.narrow { 6.0 } else { 10.0 });
        panel.container(KEY_HUD_HEADER, header_desc, |header| {
            header.text(
                perf_hud_key("daw_perf_hud_title_text"),
                COPY_HUD_TITLE,
                TextStyle::sized(if metrics.narrow { 13.0 } else { 15.0 }),
            );
            header.badge(
                perf_hud_key("daw_perf_hud_alert_badge"),
                BadgeDesc::label(alert_label),
            );
            header.badge(
                perf_hud_key("daw_perf_hud_mode_badge"),
                BadgeDesc::label(mode_badge),
            );
            header.badge(
                perf_hud_key("daw_perf_hud_theme_badge"),
                BadgeDesc::label(if is_dark_theme(state.theme) {
                    COPY_THEME_DARK
                } else {
                    COPY_THEME_LIGHT
                }),
            );

            let toggle_btn = ButtonDesc::new(Rect::ZERO, toggle_label)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(toggle_label);
            header.button_action(
                KEY_HUD_TOGGLE_MODE_BTN,
                toggle_btn,
                PerfExportHudAction::ToggleHudDisplayMode,
            );
            header.declare_semantic(KEY_HUD_TOGGLE_MODE_BTN, Role::Button, toggle_label);
        });

        let summary_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(if metrics.narrow { 6.0 } else { 10.0 });
        panel.container(
            perf_hud_key("daw_perf_hud_summary_row"),
            summary_row_desc,
            |row| {
                row.badge(
                    perf_hud_key("daw_perf_hud_load_badge"),
                    BadgeDesc::label(format!(
                        "{} {}",
                        COPY_HUD_METRIC_LOAD,
                        format_load_percent(state.telemetry.cpu_load_percent)
                    )),
                );
                row.badge(
                    perf_hud_key("daw_perf_hud_voices_badge"),
                    BadgeDesc::label(format!(
                        "{} {}",
                        COPY_HUD_METRIC_VOICES,
                        format_voice_usage(
                            state.telemetry.active_voices,
                            state.telemetry.max_voices
                        )
                    )),
                );
                row.badge(
                    perf_hud_key("daw_perf_hud_xrun_badge"),
                    BadgeDesc::label(format!(
                        "{} {}",
                        COPY_HUD_METRIC_XRUN,
                        format_xrun_count(state.telemetry.xrun_count)
                    )),
                );
                row.badge(
                    perf_hud_key("daw_perf_hud_peak_badge"),
                    BadgeDesc::label(format!(
                        "{} {}",
                        COPY_HUD_METRIC_TRUE_PEAK,
                        format_true_peak_db(state.telemetry.master_true_peak_dbtp)
                    )),
                );
            },
        );

        if state.telemetry.has_xrun_alert() || state.telemetry.has_true_peak_alert() {
            let alert_row_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .fill(Token::SURFACE_SUNKEN.raw())
                .padding(Edges::ltrb(8.0, 4.0, 8.0, 4.0))
                .gap(8.0);
            panel.container(
                perf_hud_key("daw_perf_hud_alert_banner"),
                alert_row_desc,
                |banner| {
                    let desc = if state.telemetry.has_xrun_alert() {
                        COPY_HUD_ALERT_XRUN_DESC
                    } else {
                        COPY_HUD_ALERT_PEAK_DESC
                    };
                    banner.text(
                        perf_hud_key("daw_perf_hud_alert_desc"),
                        desc,
                        TextStyle::sized(11.0),
                    );
                    let freeze_btn = ButtonDesc::new(Rect::ZERO, COPY_HUD_BTN_SUGGEST_FREEZE)
                        .with_variant(ButtonVariant::Primary)
                        .compact()
                        .with_accessible_name(COPY_HUD_BTN_SUGGEST_FREEZE);
                    banner.button_action(
                        KEY_HUD_FREEZE_HOTSPOT_BTN,
                        freeze_btn,
                        PerfExportHudAction::TriggerFreezeHotspotSuggestion,
                    );
                    banner.declare_semantic(
                        KEY_HUD_FREEZE_HOTSPOT_BTN,
                        Role::Button,
                        COPY_HUD_BTN_SUGGEST_FREEZE,
                    );
                    if state.telemetry.has_xrun_alert() {
                        let reset_btn = ButtonDesc::new(Rect::ZERO, COPY_HUD_BTN_RESET_XRUN)
                            .with_variant(ButtonVariant::Subtle)
                            .compact()
                            .with_accessible_name(COPY_HUD_BTN_RESET_XRUN);
                        banner.button_action(
                            KEY_HUD_RESET_XRUN_BTN,
                            reset_btn,
                            PerfExportHudAction::ResetXrunCounter,
                        );
                        banner.declare_semantic(
                            KEY_HUD_RESET_XRUN_BTN,
                            Role::Button,
                            COPY_HUD_BTN_RESET_XRUN,
                        );
                    }
                },
            );
        }

        if state.hud_mode == HudDisplayMode::ExpandedDetail {
            panel.text(
                perf_hud_key("daw_perf_hud_subtitle_text"),
                COPY_HUD_SUBTITLE,
                TextStyle::sized(11.0),
            );

            let detail_row_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(if metrics.narrow { 6.0 } else { 12.0 });
            panel.container(
                perf_hud_key("daw_perf_hud_detail_metrics"),
                detail_row_desc,
                |row| {
                    row.text(
                        perf_hud_key("daw_perf_hud_latency_text"),
                        format!(
                            "{}：{}",
                            COPY_HUD_METRIC_LATENCY,
                            format_callback_latency_and_budget(
                                state.telemetry.callback_p99_us,
                                state.telemetry.callback_budget_us
                            )
                        ),
                        TextStyle::sized(11.0),
                    );
                    row.text(
                        perf_hud_key("daw_perf_hud_buffer_text"),
                        format!(
                            "{}：{}",
                            COPY_HUD_METRIC_BUFFER,
                            format_buffer_and_sample_rate(
                                state.telemetry.buffer_frames,
                                state.telemetry.sample_rate_hz
                            )
                        ),
                        TextStyle::sized(11.0),
                    );
                },
            );

            panel.text(
                perf_hud_key("daw_perf_hud_budget_label"),
                COPY_HUD_BUDGET_BAR_LABEL,
                TextStyle::sized(10.0),
            );
            let bar_cmds = build_callback_budget_bar_commands(
                state,
                metrics.budget_bar_size.x,
                metrics.budget_bar_size.y,
            );
            panel.canvas_draw_list(
                KEY_HUD_BUDGET_CANVAS,
                Some(metrics.budget_bar_size),
                bar_cmds,
            );
            panel.declare_semantic(
                KEY_HUD_BUDGET_CANVAS,
                Role::Canvas,
                COPY_ACC_HUD_BUDGET_CANVAS,
            );

            panel.text(
                perf_hud_key("daw_perf_hud_hotspot_title"),
                COPY_HUD_HOTSPOT_SECTION,
                TextStyle::sized(12.0),
            );
            let hotspot_desc = RawNodeDesc::container()
                .column()
                .width(Dim::percent(100.0))
                .gap(4.0);
            panel.container(KEY_HUD_HOTSPOT_LIST, hotspot_desc, |list| {
                if state.telemetry.hotspot_tracks.is_empty() {
                    list.text(
                        perf_hud_key("daw_perf_hud_hotspot_empty"),
                        COPY_HUD_HOTSPOT_EMPTY,
                        TextStyle::sized(11.0),
                    );
                } else {
                    for (idx, track) in state.telemetry.hotspot_tracks.iter().take(4).enumerate() {
                        list.text(
                            indexed_perf_key(KEY_HUD_HOTSPOT_ROW_BASE, idx),
                            format_hotspot_summary(
                                &track.track_name,
                                track.cpu_percent,
                                track.active_voices,
                                track.frozen,
                            ),
                            TextStyle::sized(11.0),
                        );
                    }
                }
            });
        }
    });
    view.declare_semantic(KEY_HUD_PANEL, Role::Group, COPY_ACC_HUD_PANEL);
}

pub fn build_perf_export_hud_workspace(
    state: &PerfExportHudState,
    metrics: PerfExportViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.width_logical))
        .height(Dim::px(metrics.height_logical))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(
            if metrics.narrow { 8.0 } else { 12.0 },
            if metrics.narrow { 6.0 } else { 10.0 },
            if metrics.narrow { 8.0 } else { 12.0 },
            if metrics.narrow { 6.0 } else { 10.0 },
        ))
        .gap(if metrics.narrow { 6.0 } else { 8.0 });

    view.container(KEY_PERF_EXPORT_ROOT, root_desc, |root| {
        let scroll_cfg = ScrollViewConfig {
            desc: Some(
                RawNodeDesc::container()
                    .column()
                    .width(Dim::percent(100.0))
                    .flex_grow(1.0)
                    .gap(if metrics.narrow { 6.0 } else { 10.0 }),
            ),
            ..ScrollViewConfig::vertical()
        };
        root.scroll_view(KEY_PERF_EXPORT_SCROLL, scroll_cfg, |sv| {
            build_perf_hud_panel(state, metrics, sv);
            build_export_wizard_panel(state, metrics, sv);
            build_preset_load_list(
                &state.preset_rows,
                state.focus_ring.active_widget_key(),
                metrics.narrow,
                PerfExportHudAction::LoadPresetRow,
                sv,
            );
            build_a11y_focus_bar(&state.focus_ring, metrics.narrow, sv);
        });

        root.text(
            KEY_STATUS_LINE,
            state.status_message.clone(),
            TextStyle::sized(11.0),
        );
    });
    view.declare_semantic(KEY_PERF_EXPORT_ROOT, Role::Group, COPY_ACC_ROOT_PANEL);
}
