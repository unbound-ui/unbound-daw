use unbound_daw_core::acoustic_ir_synthesizer::Iso3382Metrics;
use unbound_daw_core::convolution_reverb_studio::ConvolutionReverbProjectState;
use unbound_daw_dsp::partitioned_ir_reverb_dsp::ReverbTelemetrySnapshot;
use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::reverb_room_designer_ui::copy::{
    COPY_BAND_LABELS, COPY_ISO_BAND_TITLE, COPY_ISO_C80, COPY_ISO_D50, COPY_ISO_EDT,
    COPY_ISO_HEADING, COPY_ISO_RT60, COPY_TELEMETRY_TITLE, COPY_WALL_NAMES,
    COPY_WALL_OVERVIEW_TITLE, format_alpha, format_db_signed, format_percent, format_seconds,
    format_ts_and_volume,
};
use crate::views::reverb_room_designer_ui::state::{
    MAX_ISO_SIDEBAR_PRIMITIVES, ReverbRoomDesignerUiState, RoomDesignerLayoutMetrics,
};
use crate::views::reverb_room_designer_ui::theme_bridge::RoomDesignerColors;

pub fn push_iso_sidebar_commands(
    project_state: &ConvolutionReverbProjectState,
    metrics_data: &Iso3382Metrics,
    telemetry: &ReverbTelemetrySnapshot,
    ui_state: &ReverbRoomDesignerUiState,
    layout: &RoomDesignerLayoutMetrics,
    colors: &RoomDesignerColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let sb = layout.iso_sidebar_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: sb,
        radii: [8.0; 4],
        fill: RoomDesignerColors::draw2d(colors.panel_bg),
        stroke: RoomDesignerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pad = 12.0_f32;
    let inner_x = sb.origin.x + pad;
    let inner_w = (sb.size.x - pad * 2.0).max(160.0);

    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x, sb.origin.y + 10.0, inner_w, 18.0),
        COPY_ISO_HEADING,
        12.0,
        RoomDesignerColors::draw2d(colors.text_primary),
    ));

    let card_gap = 8.0_f32;
    let card_w = ((inner_w - card_gap) * 0.5).max(80.0);
    let card_h = 54.0_f32;
    let cards_y = sb.origin.y + 34.0;
    let iso_cards = [
        (COPY_ISO_RT60, format_seconds(metrics_data.rt60_t30_s)),
        (COPY_ISO_EDT, format_seconds(metrics_data.edt_s)),
        (COPY_ISO_C80, format_db_signed(metrics_data.clarity_c80_db)),
        (
            COPY_ISO_D50,
            format_percent(metrics_data.definition_d50_pct),
        ),
    ];

    for (idx, (label, value)) in iso_cards.iter().enumerate() {
        let col = idx % 2;
        let row = idx / 2;
        let card_rect = Rect::new(
            inner_x + (col as f32) * (card_w + card_gap),
            cards_y + (row as f32) * (card_h + card_gap),
            card_w,
            card_h,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: card_rect,
            radii: [6.0; 4],
            fill: RoomDesignerColors::draw2d(colors.card_bg),
            stroke: RoomDesignerColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                card_rect.origin.x + 8.0,
                card_rect.origin.y + 7.0,
                card_rect.size.x - 16.0,
                14.0,
            ),
            *label,
            9.5,
            RoomDesignerColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                card_rect.origin.x + 8.0,
                card_rect.origin.y + 26.0,
                card_rect.size.x - 16.0,
                20.0,
            ),
            value.clone(),
            14.5,
            RoomDesignerColors::draw2d(colors.lcd_digits),
        ));
    }

    let lcd_y = cards_y + card_h * 2.0 + card_gap + 8.0;
    let lcd_rect = Rect::new(inner_x, lcd_y, inner_w, 26.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: lcd_rect,
        radii: [5.0; 4],
        fill: RoomDesignerColors::draw2d(colors.lcd_bg),
        stroke: RoomDesignerColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            lcd_rect.origin.x + 8.0,
            lcd_rect.origin.y + 6.0,
            lcd_rect.size.x - 16.0,
            15.0,
        ),
        format_ts_and_volume(
            metrics_data.center_time_ts_ms,
            project_state.room.volume_m3(),
        ),
        10.0,
        RoomDesignerColors::draw2d(colors.lcd_digits),
    ));

    let band_title_y = lcd_y + 34.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x, band_title_y, inner_w, 16.0),
        COPY_ISO_BAND_TITLE,
        10.5,
        RoomDesignerColors::draw2d(colors.text_primary),
    ));

    let chart_y = band_title_y + 20.0;
    let chart_h = ((sb.origin.y + sb.size.y - chart_y - 168.0).clamp(72.0, 140.0)).max(68.0);
    let chart_rect = Rect::new(inner_x, chart_y, inner_w, chart_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: chart_rect,
        radii: [6.0; 4],
        fill: RoomDesignerColors::draw2d(colors.plot_bg),
        stroke: RoomDesignerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let max_rt60 = metrics_data
        .band_rt60_s
        .iter()
        .copied()
        .filter(|v| v.is_finite())
        .fold(2.5_f64, f64::max)
        .max(1.0);
    let bar_gap = 8.0_f32;
    let bar_w = ((chart_rect.size.x - 20.0 - bar_gap * 5.0) / 6.0).max(18.0);
    let bar_area_h = (chart_rect.size.y - 34.0).max(24.0);
    for (idx, rt) in metrics_data.band_rt60_s.iter().copied().enumerate() {
        let bx = chart_rect.origin.x + 10.0 + (idx as f32) * (bar_w + bar_gap);
        let ratio = if rt.is_finite() {
            (rt / max_rt60).clamp(0.05, 1.0) as f32
        } else {
            0.05
        };
        let bh = (bar_area_h * ratio).max(4.0);
        let by = chart_rect.origin.y + 16.0 + (bar_area_h - bh);
        let fill = colors.rt60_bar_color(rt);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bx, by, bar_w, bh),
            radii: [3.0, 3.0, 1.0, 1.0],
            fill: RoomDesignerColors::draw2d(fill),
            stroke: RoomDesignerColors::draw2d(colors.border_subtle),
            stroke_width: 0.5,
            opacity: 0.95,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                bx - 2.0,
                chart_rect.origin.y + chart_rect.size.y - 16.0,
                bar_w + 4.0,
                13.0,
            ),
            COPY_BAND_LABELS[idx],
            8.5,
            RoomDesignerColors::draw2d(colors.text_secondary),
        ));
    }

    let wall_idx = ui_state.selected_wall_index.min(5);
    let wall_y = chart_rect.origin.y + chart_rect.size.y + 10.0;
    let wall_heading = format!(
        "{} · {}",
        COPY_WALL_OVERVIEW_TITLE, COPY_WALL_NAMES[wall_idx]
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x, wall_y, inner_w, 16.0),
        wall_heading,
        10.5,
        RoomDesignerColors::draw2d(colors.text_primary),
    ));

    let wall_box_y = wall_y + 20.0;
    let wall_box_h = 56.0_f32;
    let wall_box = Rect::new(inner_x, wall_box_y, inner_w, wall_box_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: wall_box,
        radii: [6.0; 4],
        fill: RoomDesignerColors::draw2d(colors.card_bg),
        stroke: RoomDesignerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let wall_alpha = project_state.room.walls[wall_idx].alpha;
    let cell_w = ((wall_box.size.x - 16.0) / 6.0).max(24.0);
    for (idx, alpha) in wall_alpha.iter().copied().enumerate() {
        let cx = wall_box.origin.x + 8.0 + (idx as f32) * cell_w;
        cmds.push(Draw2dCommand::text(
            Rect::new(cx, wall_box.origin.y + 6.0, cell_w - 2.0, 13.0),
            COPY_BAND_LABELS[idx],
            8.5,
            RoomDesignerColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(cx, wall_box.origin.y + 22.0, cell_w - 2.0, 14.0),
            format_alpha(alpha),
            10.0,
            RoomDesignerColors::draw2d(colors.text_primary),
        ));
        let bar_fill_w = ((cell_w - 8.0) * (alpha.clamp(0.01, 0.99) as f32)).max(3.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(cx, wall_box.origin.y + 42.0, bar_fill_w, 6.0),
            radii: [3.0; 4],
            fill: RoomDesignerColors::draw2d(colors.absorption_bar_color(alpha)),
            stroke: RoomDesignerColors::draw2d(colors.border_subtle),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    let tele_y = wall_box.origin.y + wall_box.size.y + 10.0;
    let tele_h = (sb.origin.y + sb.size.y - pad - tele_y).clamp(44.0, 68.0);
    let tele_rect = Rect::new(inner_x, tele_y, inner_w, tele_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: tele_rect,
        radii: [6.0; 4],
        fill: RoomDesignerColors::draw2d(colors.card_bg),
        stroke: RoomDesignerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let duck_db = if telemetry.ducking_gain_reduction_db.is_finite() {
        telemetry.ducking_gain_reduction_db.abs().clamp(0.0, 36.0)
    } else {
        0.0
    };
    let tele_summary = format!(
        "{} · 闪避 -{duck_db:.1} dB · 脉冲 {} 采样",
        COPY_TELEMETRY_TITLE, telemetry.active_ir_frames
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            tele_rect.origin.x + 8.0,
            tele_rect.origin.y + 7.0,
            tele_rect.size.x - 16.0,
            15.0,
        ),
        tele_summary,
        9.5,
        RoomDesignerColors::draw2d(colors.text_secondary),
    ));

    let meter_w = (tele_rect.size.x - 16.0).max(60.0);
    let meter_rect = Rect::new(
        tele_rect.origin.x + 8.0,
        tele_rect.origin.y + 27.0,
        meter_w,
        8.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: meter_rect,
        radii: [4.0; 4],
        fill: RoomDesignerColors::draw2d(colors.meter_track),
        stroke: RoomDesignerColors::draw2d(colors.border_subtle),
        stroke_width: 0.5,
        opacity: 1.0,
    });
    let peak_norm = if telemetry.wet_peak_l_db.is_finite() {
        ((telemetry.wet_peak_l_db.max(telemetry.wet_peak_r_db) + 60.0) / 60.0).clamp(0.04, 1.0)
    } else {
        0.04
    };
    let meter_color = if peak_norm > 0.85 {
        colors.meter_red
    } else if peak_norm > 0.65 {
        colors.meter_yellow
    } else {
        colors.meter_green
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            meter_rect.origin.x,
            meter_rect.origin.y,
            (meter_rect.size.x * peak_norm).max(4.0),
            meter_rect.size.y,
        ),
        radii: [4.0; 4],
        fill: RoomDesignerColors::draw2d(meter_color),
        stroke: RoomDesignerColors::draw2d(meter_color),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let drawn = cmds.len().saturating_sub(start_len);
    if drawn > MAX_ISO_SIDEBAR_PRIMITIVES {
        cmds.truncate(start_len + MAX_ISO_SIDEBAR_PRIMITIVES);
        MAX_ISO_SIDEBAR_PRIMITIVES
    } else {
        drawn
    }
}
