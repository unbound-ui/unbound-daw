use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::orchestral_conductor_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_BTN_AUTO_DIVISI, COPY_COL_ALLOC, COPY_COL_RANGE,
    COPY_COL_SECTION, COPY_COL_STATUS, COPY_EMPTY_CONFLICTS, COPY_EMPTY_DIVISI, COPY_EXPR_DYNAMICS,
    COPY_EXPR_EXPRESSION, COPY_EXPR_VIBRATO, COPY_PANEL_TITLE, COPY_PRESET_PREFIX,
    COPY_REGION_CONFLICTS_TITLE, COPY_REGION_DIVISI_TITLE, COPY_REGION_EXPR_TITLE,
    COPY_REGION_MICS_TITLE, MIC_CHANNEL_LABELS_ZH, conflict_severity_label_zh,
    format_conflict_badge, format_decay_seconds, format_divisi_alloc, format_percent_norm,
    zone_status_label_zh,
};
use crate::views::orchestral_conductor_ui::state::{
    Draw2dContext, Draw2dRect, MAX_VISIBLE_CONFLICT_CARDS, MAX_VISIBLE_DIVISI_ROWS,
    MIC_FADER_CHANNEL_COUNT, ORCHESTRAL_CONDUCTOR_MAX_PRIMITIVES, OrchestralConductorLayoutMetrics,
    OrchestralConductorRenderStats, OrchestralConductorUiState, sanitize_unit,
};
use crate::views::orchestral_conductor_ui::theme_bridge::OrchestralConductorColors;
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

pub const KEY_ORCHESTRAL_CONDUCTOR_ROOT: u64 = canvas_key("daw_orchestral_conductor_root");
pub const KEY_ORCHESTRAL_CONDUCTOR_CANVAS: u64 = canvas_key("daw_orchestral_conductor_canvas");

pub struct OrchestralConductorView;

fn push_header(
    ctx: &mut Draw2dContext,
    layout: &OrchestralConductorLayoutMetrics,
    colors: &OrchestralConductorColors,
    state: &OrchestralConductorUiState,
) -> usize {
    let start_len = ctx.len();
    ctx.push(Draw2dCommand::RoundedRect {
        rect: layout.root_rect,
        radii: [10.0; 4],
        fill: OrchestralConductorColors::draw2d(colors.canvas_bg),
        stroke: OrchestralConductorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    ctx.push(Draw2dCommand::RoundedRect {
        rect: layout.header_rect,
        radii: [8.0; 4],
        fill: OrchestralConductorColors::draw2d(colors.header_bg),
        stroke: OrchestralConductorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    ctx.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 12.0,
            layout.header_rect.origin.y + 11.0,
            240.0,
            18.0,
        ),
        COPY_PANEL_TITLE,
        13.0,
        OrchestralConductorColors::draw2d(colors.text_primary),
    ));

    let preset_text = format!("{COPY_PRESET_PREFIX}：{}", state.active_preset_name_zh);
    ctx.push(Draw2dCommand::RoundedRect {
        rect: layout.preset_button_rect,
        radii: [6.0; 4],
        fill: OrchestralConductorColors::draw2d(colors.card_bg),
        stroke: OrchestralConductorColors::draw2d(colors.border_strong),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    ctx.push(Draw2dCommand::text(
        Rect::new(
            layout.preset_button_rect.origin.x + 8.0,
            layout.preset_button_rect.origin.y + 5.0,
            (layout.preset_button_rect.size.x - 16.0).max(40.0),
            14.0,
        ),
        &preset_text,
        10.5,
        OrchestralConductorColors::draw2d(colors.text_primary),
    ));

    let conflict_badge_text = format_conflict_badge(state.conflicts.len());
    let badge_stroke = if state.conflicts.is_empty() {
        colors.status_success
    } else if state.conflicts.iter().any(|c| c.severity >= 2) {
        colors.status_error
    } else {
        colors.status_warning
    };
    ctx.push(Draw2dCommand::RoundedRect {
        rect: layout.conflict_badge_rect,
        radii: [6.0; 4],
        fill: OrchestralConductorColors::draw2d(colors.card_bg),
        stroke: OrchestralConductorColors::draw2d(badge_stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    ctx.push(Draw2dCommand::text(
        Rect::new(
            layout.conflict_badge_rect.origin.x + 10.0,
            layout.conflict_badge_rect.origin.y + 5.0,
            (layout.conflict_badge_rect.size.x - 16.0).max(32.0),
            14.0,
        ),
        &conflict_badge_text,
        10.5,
        OrchestralConductorColors::draw2d(colors.text_primary),
    ));

    ctx.push(Draw2dCommand::RoundedRect {
        rect: layout.auto_divisi_button_rect,
        radii: [6.0; 4],
        fill: OrchestralConductorColors::draw2d(colors.accent_primary),
        stroke: OrchestralConductorColors::draw2d(colors.selection_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    ctx.push(Draw2dCommand::text(
        Rect::new(
            layout.auto_divisi_button_rect.origin.x + 16.0,
            layout.auto_divisi_button_rect.origin.y + 5.0,
            (layout.auto_divisi_button_rect.size.x - 20.0).max(36.0),
            14.0,
        ),
        COPY_BTN_AUTO_DIVISI,
        10.5,
        OrchestralConductorColors::draw2d(colors.text_on_accent),
    ));

    ctx.len().saturating_sub(start_len)
}

fn push_expression_region(
    ctx: &mut Draw2dContext,
    layout: &OrchestralConductorLayoutMetrics,
    colors: &OrchestralConductorColors,
    state: &OrchestralConductorUiState,
) -> usize {
    let start_len = ctx.len();
    let rect = layout.expression_rect;
    ctx.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: OrchestralConductorColors::draw2d(colors.panel_bg),
        stroke: OrchestralConductorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    ctx.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 10.0, rect.origin.y + 7.0, 160.0, 16.0),
        COPY_REGION_EXPR_TITLE,
        11.5,
        OrchestralConductorColors::draw2d(colors.text_primary),
    ));

    let legend_x = (rect.origin.x + rect.size.x - 160.0).max(rect.origin.x + 170.0);
    ctx.push(Draw2dCommand::Line {
        start: Vec2::new(legend_x, rect.origin.y + 14.0),
        end: Vec2::new(legend_x + 12.0, rect.origin.y + 14.0),
        color: OrchestralConductorColors::draw2d(colors.curve_cc1),
        width: 2.0,
        opacity: 1.0,
    });
    ctx.push(Draw2dCommand::text(
        Rect::new(legend_x + 16.0, rect.origin.y + 7.0, 56.0, 14.0),
        COPY_EXPR_DYNAMICS,
        10.0,
        OrchestralConductorColors::draw2d(colors.text_secondary),
    ));
    ctx.push(Draw2dCommand::Line {
        start: Vec2::new(legend_x + 76.0, rect.origin.y + 14.0),
        end: Vec2::new(legend_x + 88.0, rect.origin.y + 14.0),
        color: OrchestralConductorColors::draw2d(colors.curve_cc11),
        width: 2.0,
        opacity: 1.0,
    });
    ctx.push(Draw2dCommand::text(
        Rect::new(legend_x + 92.0, rect.origin.y + 7.0, 56.0, 14.0),
        COPY_EXPR_EXPRESSION,
        10.0,
        OrchestralConductorColors::draw2d(colors.text_secondary),
    ));

    let plot = layout.expression_plot_rect;
    ctx.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: OrchestralConductorColors::draw2d(colors.lcd_bg),
        stroke: OrchestralConductorColors::draw2d(colors.lcd_border),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    for frac in [0.33f32, 0.66f32] {
        let gy = plot.origin.y + plot.size.y * frac;
        ctx.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x + 4.0, gy),
            end: Vec2::new(plot.origin.x + plot.size.x - 4.0, gy),
            color: OrchestralConductorColors::draw2d(colors.curve_grid),
            width: 0.7,
            opacity: 0.65,
        });
    }

    let inner_w = (plot.size.x - 12.0).max(20.0);
    let inner_h = (plot.size.y - 12.0).max(20.0);
    for idx in 0..31 {
        let x0 = plot.origin.x + 6.0 + (idx as f32 / 31.0) * inner_w;
        let x1 = plot.origin.x + 6.0 + ((idx + 1) as f32 / 31.0) * inner_w;

        let y0_c1 =
            plot.origin.y + plot.size.y - 6.0 - sanitize_unit(state.cc1_history[idx]) * inner_h;
        let y1_c1 =
            plot.origin.y + plot.size.y - 6.0 - sanitize_unit(state.cc1_history[idx + 1]) * inner_h;
        ctx.push(Draw2dCommand::Line {
            start: Vec2::new(x0, y0_c1),
            end: Vec2::new(x1, y1_c1),
            color: OrchestralConductorColors::draw2d(colors.curve_cc1),
            width: 1.8,
            opacity: 1.0,
        });

        let y0_c11 =
            plot.origin.y + plot.size.y - 6.0 - sanitize_unit(state.cc11_history[idx]) * inner_h;
        let y1_c11 = plot.origin.y + plot.size.y
            - 6.0
            - sanitize_unit(state.cc11_history[idx + 1]) * inner_h;
        ctx.push(Draw2dCommand::Line {
            start: Vec2::new(x0, y0_c11),
            end: Vec2::new(x1, y1_c11),
            color: OrchestralConductorColors::draw2d(colors.curve_cc11),
            width: 1.6,
            opacity: 0.95,
        });
    }

    let macros = [
        (
            COPY_EXPR_DYNAMICS,
            sanitize_unit(state.cc1_dynamics),
            colors.curve_cc1,
        ),
        (
            COPY_EXPR_EXPRESSION,
            sanitize_unit(state.cc11_expression),
            colors.curve_cc11,
        ),
        (
            COPY_EXPR_VIBRATO,
            sanitize_unit(state.vibrato_depth),
            colors.curve_vibrato,
        ),
    ];

    for (idx, (label, value, accent)) in macros.into_iter().enumerate() {
        let srect = layout.macro_slider_rects[idx];
        ctx.push(Draw2dCommand::text(
            Rect::new(
                srect.origin.x,
                srect.origin.y - 14.0,
                (srect.size.x - 42.0).max(40.0),
                13.0,
            ),
            label,
            10.0,
            OrchestralConductorColors::draw2d(colors.text_primary),
        ));
        let pct = format_percent_norm(value);
        ctx.push(Draw2dCommand::text(
            Rect::new(
                srect.origin.x + srect.size.x - 38.0,
                srect.origin.y - 14.0,
                38.0,
                13.0,
            ),
            &pct,
            10.0,
            OrchestralConductorColors::draw2d(colors.text_secondary),
        ));
        ctx.push(Draw2dCommand::RoundedRect {
            rect: srect,
            radii: [4.0; 4],
            fill: OrchestralConductorColors::draw2d(colors.fader_track),
            stroke: OrchestralConductorColors::draw2d(colors.border_subtle),
            stroke_width: 0.8,
            opacity: 1.0,
        });
        let fill_w = (srect.size.x * value).max(3.0);
        ctx.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(srect.origin.x, srect.origin.y, fill_w, srect.size.y),
            radii: [4.0; 4],
            fill: OrchestralConductorColors::draw2d(accent),
            stroke: OrchestralConductorColors::draw2d(accent),
            stroke_width: 0.0,
            opacity: 0.92,
        });
        ctx.push(Draw2dCommand::Circle {
            center: Vec2::new(
                srect.origin.x + value * srect.size.x,
                srect.origin.y + srect.size.y * 0.5,
            ),
            radius: 5.0,
            fill: OrchestralConductorColors::draw2d(colors.fader_handle),
            stroke: OrchestralConductorColors::draw2d(colors.border_strong),
            stroke_width: 0.9,
            opacity: 1.0,
        });
    }

    ctx.len().saturating_sub(start_len)
}

fn push_mic_faders_region(
    ctx: &mut Draw2dContext,
    layout: &OrchestralConductorLayoutMetrics,
    colors: &OrchestralConductorColors,
    state: &OrchestralConductorUiState,
) -> usize {
    let start_len = ctx.len();
    let rect = layout.mic_faders_rect;
    ctx.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: OrchestralConductorColors::draw2d(colors.panel_bg),
        stroke: OrchestralConductorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    ctx.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 10.0, rect.origin.y + 7.0, 180.0, 16.0),
        COPY_REGION_MICS_TITLE,
        11.5,
        OrchestralConductorColors::draw2d(colors.text_primary),
    ));

    let pad_x = 10.0;
    let gap = 6.0;
    let avail_w =
        (rect.size.x - pad_x * 2.0 - gap * ((MIC_FADER_CHANNEL_COUNT - 1) as f32)).max(120.0);
    let strip_w = avail_w / (MIC_FADER_CHANNEL_COUNT as f32);
    let strip_y = rect.origin.y + 26.0;
    let strip_h = (rect.size.y - 34.0).max(96.0);

    for channel in 0..MIC_FADER_CHANNEL_COUNT {
        let sx = rect.origin.x + pad_x + (channel as f32) * (strip_w + gap);
        let card = Rect::new(sx, strip_y, strip_w, strip_h);
        ctx.push(Draw2dCommand::RoundedRect {
            rect: card,
            radii: [6.0; 4],
            fill: OrchestralConductorColors::draw2d(colors.card_bg),
            stroke: OrchestralConductorColors::draw2d(colors.border_subtle),
            stroke_width: 0.8,
            opacity: 1.0,
        });
        ctx.push(Draw2dCommand::text(
            Rect::new(sx + 4.0, strip_y + 4.0, (strip_w - 8.0).max(24.0), 14.0),
            MIC_CHANNEL_LABELS_ZH[channel],
            10.0,
            OrchestralConductorColors::draw2d(colors.text_primary),
        ));

        let track = layout.mic_track_rects[channel];
        let val = state.mic_faders.channel_value(channel as u8);
        ctx.push(Draw2dCommand::RoundedRect {
            rect: track,
            radii: [4.0; 4],
            fill: OrchestralConductorColors::draw2d(colors.fader_track),
            stroke: OrchestralConductorColors::draw2d(colors.border_subtle),
            stroke_width: 0.8,
            opacity: 1.0,
        });
        let fill_h = (track.size.y * val).max(2.0);
        ctx.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                track.origin.x + 1.5,
                track.origin.y + track.size.y - fill_h,
                (track.size.x - 3.0).max(2.0),
                fill_h,
            ),
            radii: [3.0; 4],
            fill: OrchestralConductorColors::draw2d(colors.fader_fill),
            stroke: OrchestralConductorColors::draw2d(colors.fader_fill),
            stroke_width: 0.0,
            opacity: 0.9,
        });

        let handle_y = track.origin.y + track.size.y * (1.0 - val);
        ctx.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                track.origin.x - 7.0,
                handle_y - 3.5,
                track.size.x + 14.0,
                7.0,
            ),
            radii: [3.0; 4],
            fill: OrchestralConductorColors::draw2d(colors.fader_handle),
            stroke: OrchestralConductorColors::draw2d(colors.border_strong),
            stroke_width: 0.8,
            opacity: 1.0,
        });

        let readout = if channel == 4 {
            format_decay_seconds(val)
        } else {
            format_percent_norm(val)
        };
        ctx.push(Draw2dCommand::text(
            Rect::new(
                sx + 4.0,
                strip_y + strip_h - 16.0,
                (strip_w - 8.0).max(24.0),
                14.0,
            ),
            &readout,
            9.5,
            OrchestralConductorColors::draw2d(colors.text_secondary),
        ));
    }

    ctx.len().saturating_sub(start_len)
}

fn push_divisi_region(
    ctx: &mut Draw2dContext,
    layout: &OrchestralConductorLayoutMetrics,
    colors: &OrchestralConductorColors,
    state: &OrchestralConductorUiState,
) -> usize {
    let start_len = ctx.len();
    let rect = layout.divisi_rect;
    ctx.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: OrchestralConductorColors::draw2d(colors.panel_bg),
        stroke: OrchestralConductorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    ctx.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 10.0, rect.origin.y + 7.0, 260.0, 16.0),
        COPY_REGION_DIVISI_TITLE,
        11.5,
        OrchestralConductorColors::draw2d(colors.text_primary),
    ));

    let list = layout.divisi_list_rect;
    let col_y = rect.origin.y + 27.0;
    let col1_w = list.size.x * 0.24;
    let col2_w = list.size.x * 0.28;
    let col3_w = list.size.x * 0.36;
    let col4_w = (list.size.x - col1_w - col2_w - col3_w).max(40.0);

    ctx.push(Draw2dCommand::text(
        Rect::new(list.origin.x + 4.0, col_y, col1_w, 14.0),
        COPY_COL_SECTION,
        10.0,
        OrchestralConductorColors::draw2d(colors.text_secondary),
    ));
    ctx.push(Draw2dCommand::text(
        Rect::new(list.origin.x + col1_w + 4.0, col_y, col2_w, 14.0),
        COPY_COL_ALLOC,
        10.0,
        OrchestralConductorColors::draw2d(colors.text_secondary),
    ));
    ctx.push(Draw2dCommand::text(
        Rect::new(list.origin.x + col1_w + col2_w + 4.0, col_y, col3_w, 14.0),
        COPY_COL_RANGE,
        10.0,
        OrchestralConductorColors::draw2d(colors.text_secondary),
    ));
    ctx.push(Draw2dCommand::text(
        Rect::new(
            list.origin.x + col1_w + col2_w + col3_w + 4.0,
            col_y,
            col4_w,
            14.0,
        ),
        COPY_COL_STATUS,
        10.0,
        OrchestralConductorColors::draw2d(colors.text_secondary),
    ));

    let count = state.divisi_rows.len().min(MAX_VISIBLE_DIVISI_ROWS);
    if count == 0 {
        ctx.push(Draw2dCommand::text(
            Rect::new(list.origin.x + 8.0, list.origin.y + 18.0, 260.0, 16.0),
            COPY_EMPTY_DIVISI,
            11.0,
            OrchestralConductorColors::draw2d(colors.text_secondary),
        ));
        return ctx.len().saturating_sub(start_len);
    }

    let gap = 2.0;
    let row_h =
        ((list.size.y - gap * (count.saturating_sub(1) as f32)) / (count as f32)).clamp(14.0, 26.0);

    for (idx, row) in state.divisi_rows.iter().take(count).enumerate() {
        let ry = list.origin.y + (idx as f32) * (row_h + gap);
        let row_bg = if idx % 2 == 0 {
            colors.card_bg
        } else {
            colors.row_alt_bg
        };
        ctx.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(list.origin.x, ry, list.size.x, row_h),
            radii: [3.0; 4],
            fill: OrchestralConductorColors::draw2d(row_bg),
            stroke: OrchestralConductorColors::draw2d(colors.border_subtle),
            stroke_width: 0.5,
            opacity: 1.0,
        });

        let text_y = ry + (row_h - 12.0).max(0.0) * 0.5;
        ctx.push(Draw2dCommand::text(
            Rect::new(list.origin.x + 4.0, text_y, (col1_w - 6.0).max(24.0), 12.0),
            &row.label_zh,
            10.0,
            OrchestralConductorColors::draw2d(colors.text_primary),
        ));

        let alloc = format_divisi_alloc(
            &row.strategy_label_zh,
            row.players_total,
            row.active_sub_parts,
        );
        ctx.push(Draw2dCommand::text(
            Rect::new(
                list.origin.x + col1_w + 4.0,
                text_y,
                (col2_w - 6.0).max(24.0),
                12.0,
            ),
            &alloc,
            9.5,
            OrchestralConductorColors::draw2d(colors.text_secondary),
        ));

        let bar_x = list.origin.x + col1_w + col2_w + 4.0;
        let bar_w = (col3_w - 12.0).max(40.0);
        let bar_h = (row_h * 0.45).clamp(5.0, 9.0);
        let bar_y = ry + (row_h - bar_h) * 0.5;
        ctx.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bar_x, bar_y, bar_w, bar_h),
            radii: [3.0; 4],
            fill: OrchestralConductorColors::draw2d(colors.range_track),
            stroke: OrchestralConductorColors::draw2d(colors.border_subtle),
            stroke_width: 0.5,
            opacity: 1.0,
        });

        let s_min = f32::from(row.safe_min.min(127)) / 127.0;
        let s_max = f32::from(row.safe_max.max(row.safe_min).min(127)) / 127.0;
        let safe_x = bar_x + s_min * bar_w;
        let safe_w = ((s_max - s_min) * bar_w).max(2.0);
        ctx.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(safe_x, bar_y, safe_w, bar_h),
            radii: [2.0; 4],
            fill: OrchestralConductorColors::draw2d(colors.range_safe),
            stroke: OrchestralConductorColors::draw2d(colors.range_safe),
            stroke_width: 0.0,
            opacity: 0.9,
        });

        let zone_col = colors.zone_color(row.zone_status);
        if let (Some(lo), Some(hi)) = (row.lowest_pitch, row.highest_pitch) {
            let p_lo = f32::from(lo.min(hi).min(127)) / 127.0;
            let p_hi = f32::from(hi.max(lo).min(127)) / 127.0;
            let act_x = bar_x + p_lo * bar_w;
            let act_w = ((p_hi - p_lo) * bar_w).max(3.0);
            ctx.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(act_x, bar_y + 1.0, act_w, (bar_h - 2.0).max(2.0)),
                radii: [2.0; 4],
                fill: OrchestralConductorColors::draw2d(zone_col),
                stroke: OrchestralConductorColors::draw2d(zone_col),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }

        let status_x = list.origin.x + col1_w + col2_w + col3_w + 6.0;
        ctx.push(Draw2dCommand::Circle {
            center: Vec2::new(status_x, ry + row_h * 0.5),
            radius: 3.5,
            fill: OrchestralConductorColors::draw2d(zone_col),
            stroke: OrchestralConductorColors::draw2d(zone_col),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        ctx.push(Draw2dCommand::text(
            Rect::new(status_x + 8.0, text_y, (col4_w - 14.0).max(20.0), 12.0),
            zone_status_label_zh(row.zone_status),
            9.5,
            OrchestralConductorColors::draw2d(colors.text_primary),
        ));
    }

    ctx.len().saturating_sub(start_len)
}

fn push_conflicts_region(
    ctx: &mut Draw2dContext,
    layout: &OrchestralConductorLayoutMetrics,
    colors: &OrchestralConductorColors,
    state: &OrchestralConductorUiState,
) -> usize {
    let start_len = ctx.len();
    let rect = layout.conflicts_rect;
    ctx.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: OrchestralConductorColors::draw2d(colors.panel_bg),
        stroke: OrchestralConductorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    ctx.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 10.0, rect.origin.y + 7.0, 200.0, 16.0),
        COPY_REGION_CONFLICTS_TITLE,
        11.5,
        OrchestralConductorColors::draw2d(colors.text_primary),
    ));

    let list = layout.conflict_list_rect;
    let count = state.conflicts.len().min(MAX_VISIBLE_CONFLICT_CARDS);
    if count == 0 {
        ctx.push(Draw2dCommand::text(
            Rect::new(list.origin.x + 8.0, list.origin.y + 18.0, 220.0, 16.0),
            COPY_EMPTY_CONFLICTS,
            11.0,
            OrchestralConductorColors::draw2d(colors.text_secondary),
        ));
        return ctx.len().saturating_sub(start_len);
    }

    let gap = 4.0;
    let card_h =
        ((list.size.y - gap * (count.saturating_sub(1) as f32)) / (count as f32)).max(24.0);

    for (idx, card) in state.conflicts.iter().take(count).enumerate() {
        let cy = list.origin.y + (idx as f32) * (card_h + gap);
        let selected = state.selected_conflict_index == Some(idx);
        let sev_color = colors.severity_color(card.severity);
        let fill_color = if selected {
            colors.selection_fill
        } else {
            colors.card_bg
        };
        let stroke_color = if selected {
            colors.selection_border
        } else {
            colors.border_subtle
        };

        ctx.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(list.origin.x, cy, list.size.x, card_h),
            radii: [5.0; 4],
            fill: OrchestralConductorColors::draw2d(fill_color),
            stroke: OrchestralConductorColors::draw2d(stroke_color),
            stroke_width: if selected { 1.2 } else { 0.8 },
            opacity: 1.0,
        });
        ctx.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(list.origin.x + 2.0, cy + 3.0, 4.0, (card_h - 6.0).max(8.0)),
            radii: [2.0; 4],
            fill: OrchestralConductorColors::draw2d(sev_color),
            stroke: OrchestralConductorColors::draw2d(sev_color),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let header_line = format!(
            "[{}] {} · {}",
            conflict_severity_label_zh(card.severity),
            card.bar_beat_label_zh,
            card.summary_zh
        );
        ctx.push(Draw2dCommand::text(
            Rect::new(
                list.origin.x + 12.0,
                cy + 3.0,
                (list.size.x - 16.0).max(40.0),
                13.0,
            ),
            &header_line,
            10.0,
            OrchestralConductorColors::draw2d(colors.text_primary),
        ));
        if card_h >= 28.0 {
            ctx.push(Draw2dCommand::text(
                Rect::new(
                    list.origin.x + 12.0,
                    cy + 16.0,
                    (list.size.x - 16.0).max(40.0),
                    12.0,
                ),
                &card.suggestion_zh,
                9.5,
                OrchestralConductorColors::draw2d(colors.text_secondary),
            ));
        }
    }

    ctx.len().saturating_sub(start_len)
}

impl OrchestralConductorView {
    pub fn render_with_stats(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        theme: &StudioThemeTokens,
        state: &OrchestralConductorUiState,
    ) -> OrchestralConductorRenderStats {
        let start_len = ctx.len();
        let layout = OrchestralConductorLayoutMetrics::compute(rect);
        let colors = OrchestralConductorColors::from_tokens(theme);

        let header_primitives = push_header(ctx, &layout, &colors, state);
        let expression_primitives = push_expression_region(ctx, &layout, &colors, state);
        let mic_faders_primitives = push_mic_faders_region(ctx, &layout, &colors, state);
        let divisi_primitives = push_divisi_region(ctx, &layout, &colors, state);
        let conflicts_primitives = push_conflicts_region(ctx, &layout, &colors, state);

        let total_primitives = ctx.len().saturating_sub(start_len);
        debug_assert!(total_primitives <= ORCHESTRAL_CONDUCTOR_MAX_PRIMITIVES);

        OrchestralConductorRenderStats {
            header_primitives,
            expression_primitives,
            mic_faders_primitives,
            divisi_primitives,
            conflicts_primitives,
            total_primitives,
        }
    }
}

#[must_use]
pub fn render_orchestral_conductor_panel(
    state: &OrchestralConductorUiState,
    theme_id: DawThemeId,
    viewport_width: f32,
    viewport_height: f32,
) -> Vec<Draw2dCommand> {
    let w = if viewport_width.is_finite() {
        viewport_width.max(640.0)
    } else {
        1280.0
    };
    let h = if viewport_height.is_finite() {
        viewport_height.max(480.0)
    } else {
        800.0
    };
    let rect = Rect::new(0.0, 0.0, w, h);
    let theme = StudioThemeTokens::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(384);
    let _ = OrchestralConductorView::render_with_stats(&mut cmds, rect, theme, state);
    cmds
}

pub fn build_orchestral_conductor_view(
    state: &OrchestralConductorUiState,
    theme_id: DawThemeId,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let w = if viewport_size.x.is_finite() {
        viewport_size.x.max(640.0)
    } else {
        1280.0
    };
    let h = if viewport_size.y.is_finite() {
        viewport_size.y.max(480.0)
    } else {
        800.0
    };
    let rect = Rect::new(0.0, 0.0, w, h);
    let theme = StudioThemeTokens::for_theme(theme_id);
    let colors = OrchestralConductorColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(384);
    let stats = OrchestralConductorView::render_with_stats(&mut cmds, rect, theme, state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_ORCHESTRAL_CONDUCTOR_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_ORCHESTRAL_CONDUCTOR_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_ORCHESTRAL_CONDUCTOR_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(
            KEY_ORCHESTRAL_CONDUCTOR_CANVAS,
            Role::Group,
            COPY_ACC_CANVAS,
        );
    });

    stats.total_primitives
}
