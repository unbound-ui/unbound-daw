use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::organ_drawbar_rotary_canvas_ui::copy::{
    COPY_TUBE_CLIP_LABEL, COPY_TUBE_LEGEND_DRUM_LP, COPY_TUBE_LEGEND_HORN_HP,
    COPY_TUBE_LEGEND_TRANSFER, COPY_TUBE_METER_L, COPY_TUBE_METER_R, COPY_TUBE_PANEL_TITLE,
    COPY_TUBE_SAFE_LABEL, format_crossover_hz_zh, format_saturation_pct_zh, format_tube_drive_zh,
};
use crate::views::organ_drawbar_rotary_canvas_ui::state::{
    ORGAN_CANVAS_CURVE_POINTS, OrganCanvasViewState,
};
use crate::views::organ_drawbar_rotary_canvas_ui::theme_bridge::OrganCanvasColors;

pub const TUBE_PANEL_MAX_PRIMITIVES: usize = 320;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TubeCrossoverLayout {
    pub panel_rect: Rect,
    pub plot_rect: Rect,
    pub meter_area_rect: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TubeCrossoverStats {
    pub total_primitives: usize,
    pub curve_segments: usize,
}

impl TubeCrossoverLayout {
    #[must_use]
    pub fn compute(panel_rect: Rect) -> Self {
        let header_h = 34.0_f32;
        let footer_h = 28.0_f32;
        let meter_w = 68.0_f32;
        let pad = 14.0_f32;

        let plot_w = (panel_rect.size.x - pad * 2.0 - meter_w - 12.0).max(160.0);
        let plot_h = (panel_rect.size.y - header_h - footer_h - 8.0).max(90.0);

        let plot_rect = Rect::new(
            panel_rect.origin.x + pad,
            panel_rect.origin.y + header_h,
            plot_w,
            plot_h,
        );
        let meter_area_rect = Rect::new(
            plot_rect.origin.x + plot_w + 12.0,
            plot_rect.origin.y,
            meter_w,
            plot_h,
        );

        Self {
            panel_rect,
            plot_rect,
            meter_area_rect,
        }
    }
}

pub fn push_tube_crossover_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &OrganCanvasViewState,
    layout: &TubeCrossoverLayout,
    colors: &OrganCanvasColors,
) -> TubeCrossoverStats {
    let start_len = cmds.len();
    let pr = layout.panel_rect;
    let plot = layout.plot_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: pr,
        radii: [8.0; 4],
        fill: OrganCanvasColors::draw2d(colors.panel_bg),
        stroke: OrganCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(pr.origin.x + 14.0, pr.origin.y + 8.0, 220.0, 18.0),
        COPY_TUBE_PANEL_TITLE,
        12.5,
        OrganCanvasColors::draw2d(colors.text_primary),
    ));

    let legend = [
        (COPY_TUBE_LEGEND_TRANSFER, colors.transfer_curve),
        (COPY_TUBE_LEGEND_HORN_HP, colors.hp_curve),
        (COPY_TUBE_LEGEND_DRUM_LP, colors.lp_curve),
    ];
    let mut lx = pr.origin.x + pr.size.x - 246.0;
    let ly = pr.origin.y + 10.0;
    for (label, col) in legend {
        let cx = lx.max(pr.origin.x + 210.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(cx, ly + 6.0),
            end: Vec2::new(cx + 12.0, ly + 6.0),
            color: OrganCanvasColors::draw2d(col),
            width: 2.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 15.0, ly, 62.0, 14.0),
            label,
            8.5,
            OrganCanvasColors::draw2d(colors.text_secondary),
        ));
        lx += 78.0;
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: OrganCanvasColors::draw2d(colors.plot_bg),
        stroke: OrganCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });

    for g in 1..4 {
        let gx = plot.origin.x + plot.size.x * (g as f32 / 4.0);
        let gy = plot.origin.y + plot.size.y * (g as f32 / 4.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(gx, plot.origin.y + 1.0),
            end: Vec2::new(gx, plot.origin.y + plot.size.y - 1.0),
            color: OrganCanvasColors::draw2d(colors.grid_minor),
            width: 0.8,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x + 1.0, gy),
            end: Vec2::new(plot.origin.x + plot.size.x - 1.0, gy),
            color: OrganCanvasColors::draw2d(colors.grid_minor),
            width: 0.8,
            opacity: 1.0,
        });
    }

    let step = 2_usize;
    let mut curve_segments = 0_usize;

    let mut i = 0_usize;
    while i + step < ORGAN_CANVAS_CURVE_POINTS {
        let j = i + step;
        let t0 = i as f32 / (ORGAN_CANVAS_CURVE_POINTS - 1) as f32;
        let t1 = j as f32 / (ORGAN_CANVAS_CURVE_POINTS - 1) as f32;
        let x0 = plot.origin.x + 2.0 + t0 * (plot.size.x - 4.0);
        let x1 = plot.origin.x + 2.0 + t1 * (plot.size.x - 4.0);

        let tr0 = if state.transfer_curve[i].is_finite() {
            state.transfer_curve[i].clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let tr1 = if state.transfer_curve[j].is_finite() {
            state.transfer_curve[j].clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let ty0 = plot.origin.y + (1.0 - (tr0 * 0.5 + 0.5)) * (plot.size.y - 6.0) + 3.0;
        let ty1 = plot.origin.y + (1.0 - (tr1 * 0.5 + 0.5)) * (plot.size.y - 6.0) + 3.0;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x0, ty0),
            end: Vec2::new(x1, ty1),
            color: OrganCanvasColors::draw2d(colors.transfer_curve),
            width: 2.0,
            opacity: 1.0,
        });

        let hp0 = db_to_norm(state.horn_hp_curve_db[i]);
        let hp1 = db_to_norm(state.horn_hp_curve_db[j]);
        let hy0 = plot.origin.y + (1.0 - hp0) * (plot.size.y - 6.0) + 3.0;
        let hy1 = plot.origin.y + (1.0 - hp1) * (plot.size.y - 6.0) + 3.0;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x0, hy0),
            end: Vec2::new(x1, hy1),
            color: OrganCanvasColors::draw2d(colors.hp_curve),
            width: 1.8,
            opacity: 1.0,
        });

        let lp0 = db_to_norm(state.drum_lp_curve_db[i]);
        let lp1 = db_to_norm(state.drum_lp_curve_db[j]);
        let ly0 = plot.origin.y + (1.0 - lp0) * (plot.size.y - 6.0) + 3.0;
        let ly1 = plot.origin.y + (1.0 - lp1) * (plot.size.y - 6.0) + 3.0;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x0, ly0),
            end: Vec2::new(x1, ly1),
            color: OrganCanvasColors::draw2d(colors.lp_curve),
            width: 1.8,
            opacity: 1.0,
        });

        curve_segments += 3;
        i += step;
    }

    let xover_hz = state.sanitized_crossover_hz();
    let xover_norm = ((xover_hz / 20.0).log10() / 3.0).clamp(0.05, 0.95);
    let xover_x = plot.origin.x + xover_norm * plot.size.x;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(xover_x, plot.origin.y + 2.0),
        end: Vec2::new(xover_x, plot.origin.y + plot.size.y - 2.0),
        color: OrganCanvasColors::draw2d(colors.status_warning),
        width: 1.5,
        opacity: 1.0,
    });
    let label_x = (xover_x + 4.0).min(plot.origin.x + plot.size.x - 98.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(label_x, plot.origin.y + 6.0, 96.0, 14.0),
        format_crossover_hz_zh(xover_hz),
        9.0,
        OrganCanvasColors::draw2d(colors.text_primary),
    ));

    let ma = layout.meter_area_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: ma,
        radii: [6.0; 4],
        fill: OrganCanvasColors::draw2d(colors.card_bg),
        stroke: OrganCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });

    let peak_l = OrganCanvasViewState::sanitized_peak(state.output_peak_l);
    let peak_r = OrganCanvasViewState::sanitized_peak(state.output_peak_r);
    let is_clip = peak_l >= 0.95 || peak_r >= 0.95;

    let led_color = if is_clip {
        colors.status_danger
    } else {
        colors.status_success
    };
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(ma.origin.x + 16.0, ma.origin.y + 13.0),
        radius: 4.5,
        fill: OrganCanvasColors::draw2d(led_color),
        stroke: OrganCanvasColors::draw2d(colors.border_strong),
        stroke_width: 0.8,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            ma.origin.x + 25.0,
            ma.origin.y + 6.0,
            ma.size.x - 30.0,
            14.0,
        ),
        if is_clip {
            COPY_TUBE_CLIP_LABEL
        } else {
            COPY_TUBE_SAFE_LABEL
        },
        8.5,
        OrganCanvasColors::draw2d(colors.text_primary),
    ));

    let bar_top = ma.origin.y + 26.0;
    let bar_h = (ma.size.y - 46.0).max(40.0);
    let bar_w = 16.0_f32;
    let lx_bar = ma.origin.x + 12.0;
    let rx_bar = ma.origin.x + ma.size.x - 12.0 - bar_w;

    push_single_meter(
        cmds,
        Rect::new(lx_bar, bar_top, bar_w, bar_h),
        peak_l,
        COPY_TUBE_METER_L,
        colors,
    );
    push_single_meter(
        cmds,
        Rect::new(rx_bar, bar_top, bar_w, bar_h),
        peak_r,
        COPY_TUBE_METER_R,
        colors,
    );

    let footer_y = pr.origin.y + pr.size.y - 22.0;
    let readout = format!(
        "{} · {}",
        format_tube_drive_zh(state.tube_drive_db),
        format_saturation_pct_zh(state.tube_saturation_ratio),
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(pr.origin.x + 14.0, footer_y, pr.size.x - 28.0, 15.0),
        &readout,
        9.5,
        OrganCanvasColors::draw2d(colors.text_secondary),
    ));

    let max_allowed_len = start_len + TUBE_PANEL_MAX_PRIMITIVES;
    if cmds.len() > max_allowed_len {
        cmds.truncate(max_allowed_len);
    }

    TubeCrossoverStats {
        total_primitives: cmds.len().saturating_sub(start_len),
        curve_segments,
    }
}

fn push_single_meter(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    level: f32,
    label: &str,
    colors: &OrganCanvasColors,
) {
    let x = rect.origin.x;
    let y = rect.origin.y;
    let w = rect.size.x;
    let h = rect.size.y;
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [3.0; 4],
        fill: OrganCanvasColors::draw2d(colors.meter_track),
        stroke: OrganCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 0.7,
        opacity: 1.0,
    });
    let fill_h = (h * level).max(2.0);
    let fill_color = if level >= 0.92 {
        colors.meter_red
    } else if level >= 0.72 {
        colors.meter_yellow
    } else {
        colors.meter_green
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(x + 2.0, y + h - fill_h, w - 4.0, fill_h),
        radii: [2.0; 4],
        fill: OrganCanvasColors::draw2d(fill_color),
        stroke: OrganCanvasColors::draw2d_alpha(fill_color, 0),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(x, y + h + 4.0, w, 14.0),
        label,
        9.0,
        OrganCanvasColors::draw2d(colors.text_secondary),
    ));
}

fn db_to_norm(db: f32) -> f32 {
    if db.is_finite() {
        ((db.clamp(-36.0, 6.0) + 36.0) / 42.0).clamp(0.0, 1.0)
    } else {
        0.0
    }
}
