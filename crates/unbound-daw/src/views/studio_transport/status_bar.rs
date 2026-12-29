use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, DividerDesc, RawNodeDesc, Role, TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::bridge::EngineStatus;
use crate::views::studio_transport::copy::{
    COPY_ACC_LOAD_BAR, COPY_ACC_STATUS_BAR, COPY_COMMAND_PALETTE, COPY_ENGINE_OFFLINE,
    COPY_ENGINE_READY, COPY_LOAD_CRITICAL, COPY_LOAD_NORMAL, COPY_LOAD_WARNING, COPY_PERF_DETAIL,
    COPY_THEME_DARK, COPY_THEME_LIGHT, format_load_and_underrun, format_sample_rate_and_buffer,
    format_voices_and_history,
};
use crate::views::studio_transport::state::{
    KEY_STUDIO_CMD_PALETTE_BTN, KEY_STUDIO_LOAD_CANVAS, KEY_STUDIO_PERF_DETAIL_BTN,
    KEY_STUDIO_STATUS_BAR, KEY_STUDIO_WORKSPACE_PREVIEW, StudioTransportAction,
    StudioTransportState, StudioViewportMetrics, studio_transport_key,
};
use crate::views::studio_transport::transport_bar::build_studio_transport_bar;
use crate::views::tracks::is_dark_theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusLoadLevel {
    Normal,
    Warning,
    Critical,
}

pub fn classify_status_load(load_percent: f32, underrun_count: u32) -> StatusLoadLevel {
    if underrun_count > 0 || load_percent >= 85.0 {
        StatusLoadLevel::Critical
    } else if load_percent >= 65.0 {
        StatusLoadLevel::Warning
    } else {
        StatusLoadLevel::Normal
    }
}

pub fn build_status_load_bar_commands(
    load_percent: f32,
    level: StatusLoadLevel,
    dark: bool,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let bg = if dark {
        Draw2dColor::Rgba([20, 24, 34, 255])
    } else {
        Draw2dColor::Rgba([232, 236, 244, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([54, 62, 80, 255])
    } else {
        Draw2dColor::Rgba([190, 198, 212, 255])
    };
    let fill = match level {
        StatusLoadLevel::Normal => {
            if dark {
                Draw2dColor::Rgba([62, 202, 138, 255])
            } else {
                Draw2dColor::Rgba([28, 152, 96, 255])
            }
        }
        StatusLoadLevel::Warning => {
            if dark {
                Draw2dColor::Rgba([242, 184, 58, 255])
            } else {
                Draw2dColor::Rgba([208, 136, 18, 255])
            }
        }
        StatusLoadLevel::Critical => {
            if dark {
                Draw2dColor::Rgba([242, 84, 84, 255])
            } else {
                Draw2dColor::Rgba([206, 44, 44, 255])
            }
        }
    };
    let warn_mark = if dark {
        Draw2dColor::Rgba([246, 198, 92, 200])
    } else {
        Draw2dColor::Rgba([192, 128, 22, 200])
    };

    let ratio = (load_percent / 100.0).clamp(0.0, 1.0);
    let inner_w = (width - 4.0).max(0.0);
    let inner_h = (height - 4.0).max(2.0);
    let fill_w = inner_w * ratio;

    let mut cmds = Vec::with_capacity(4);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, width, height),
        radius: 4.0,
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    if fill_w > 0.5 {
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(2.0, 2.0, fill_w, inner_h),
            fill,
            stroke: fill,
            stroke_width: 0.0,
            opacity: 0.94,
        });
    }
    let warn_x = width * 0.65;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(warn_x, 1.5),
        end: Vec2::new(warn_x, (height - 1.5).max(1.5)),
        color: warn_mark,
        width: 1.0,
        opacity: 0.85,
    });
    cmds
}

pub fn build_studio_status_bar(
    state: &StudioTransportState,
    metrics: StudioViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let dark = is_dark_theme(state.theme);
    let status = &state.status_bar;
    let load_level = classify_status_load(status.load_percent, status.underrun_count);

    let bar_fill = if load_level == StatusLoadLevel::Critical {
        Token::ACCENT_SOFT.raw()
    } else {
        Token::SURFACE_RAISED.raw()
    };

    let bar_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .fill(bar_fill)
        .padding(Edges::ltrb(
            if metrics.narrow { 6.0 } else { 10.0 },
            4.0,
            if metrics.narrow { 6.0 } else { 10.0 },
            4.0,
        ))
        .gap(if metrics.narrow { 6.0 } else { 10.0 });

    view.container(KEY_STUDIO_STATUS_BAR, bar_desc, |bar| {
        let engine_label = match status.engine_status {
            EngineStatus::Ready => COPY_ENGINE_READY,
            EngineStatus::Offline => COPY_ENGINE_OFFLINE,
        };
        bar.badge(
            studio_transport_key("studio_status_engine_badge"),
            BadgeDesc::label(engine_label),
        );

        if !metrics.narrow {
            bar.text(
                studio_transport_key("studio_status_device_text"),
                status.device_name.clone(),
                TextStyle::sized(11.0),
            );
        }

        bar.badge(
            studio_transport_key("studio_status_audio_cfg_badge"),
            BadgeDesc::label(format_sample_rate_and_buffer(
                status.sample_rate_hz,
                status.buffer_frames,
            )),
        );

        let load_level_label = match load_level {
            StatusLoadLevel::Normal => COPY_LOAD_NORMAL,
            StatusLoadLevel::Warning => COPY_LOAD_WARNING,
            StatusLoadLevel::Critical => COPY_LOAD_CRITICAL,
        };
        bar.badge(
            studio_transport_key("studio_status_load_level_badge"),
            BadgeDesc::label(load_level_label),
        );

        let load_bar_cmds = build_status_load_bar_commands(
            status.load_percent,
            load_level,
            dark,
            metrics.status_load_bar_size.x,
            metrics.status_load_bar_size.y,
        );
        bar.canvas_draw_list(
            KEY_STUDIO_LOAD_CANVAS,
            Some(metrics.status_load_bar_size),
            load_bar_cmds,
        );
        bar.declare_semantic(KEY_STUDIO_LOAD_CANVAS, Role::Canvas, COPY_ACC_LOAD_BAR);

        bar.text(
            studio_transport_key("studio_status_load_text"),
            format_load_and_underrun(status.load_percent, status.underrun_count),
            TextStyle::sized(11.0),
        );

        if !metrics.narrow {
            bar.text(
                studio_transport_key("studio_status_voices_history_text"),
                format_voices_and_history(
                    status.active_voices,
                    status.max_voices,
                    status.history_depth,
                    status.max_history_depth,
                ),
                TextStyle::sized(11.0),
            );
        }

        let theme_label = if dark {
            COPY_THEME_DARK
        } else {
            COPY_THEME_LIGHT
        };
        bar.badge(
            studio_transport_key("studio_status_theme_badge"),
            BadgeDesc::label(theme_label),
        );

        let perf_btn = ButtonDesc::new(Rect::ZERO, COPY_PERF_DETAIL)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_PERF_DETAIL);
        bar.button_action(
            KEY_STUDIO_PERF_DETAIL_BTN,
            perf_btn,
            StudioTransportAction::OpenPerfDetail,
        );
        bar.declare_semantic(KEY_STUDIO_PERF_DETAIL_BTN, Role::Button, COPY_PERF_DETAIL);

        let cmd_btn = ButtonDesc::new(Rect::ZERO, COPY_COMMAND_PALETTE)
            .with_variant(ButtonVariant::Secondary)
            .compact()
            .with_accessible_name(COPY_COMMAND_PALETTE);
        bar.button_action(
            KEY_STUDIO_CMD_PALETTE_BTN,
            cmd_btn,
            StudioTransportAction::OpenCommandPalette,
        );
        bar.declare_semantic(
            KEY_STUDIO_CMD_PALETTE_BTN,
            Role::Button,
            COPY_COMMAND_PALETTE,
        );
    });
    view.declare_semantic(KEY_STUDIO_STATUS_BAR, Role::Group, COPY_ACC_STATUS_BAR);
}

pub fn build_studio_workspace_preview(
    state: &StudioTransportState,
    metrics: StudioViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.width_logical))
        .height(Dim::px(metrics.height_logical))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
        .gap(6.0);

    view.container(KEY_STUDIO_WORKSPACE_PREVIEW, root_desc, |root| {
        build_studio_transport_bar(state, metrics, root);
        root.divider(
            studio_transport_key("studio_preview_div_top"),
            DividerDesc::rule(),
        );

        let body_desc = RawNodeDesc::container()
            .column()
            .width(Dim::percent(100.0))
            .flex_grow(1.0)
            .fill(Token::SURFACE_SUNKEN.raw())
            .padding(Edges::ltrb(12.0, 10.0, 12.0, 10.0))
            .gap(6.0);
        root.container(
            studio_transport_key("studio_preview_body"),
            body_desc,
            |body| {
                body.text(
                    studio_transport_key("studio_preview_title"),
                    state.transport.project_title.clone(),
                    TextStyle::sized(14.0),
                );
                body.text(
                    studio_transport_key("studio_preview_hint"),
                    state.status_bar.status_hint.clone(),
                    TextStyle::sized(12.0),
                );
            },
        );

        root.divider(
            studio_transport_key("studio_preview_div_bottom"),
            DividerDesc::rule(),
        );
        build_studio_status_bar(state, metrics, root);
    });
}
