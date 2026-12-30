use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::multiband_exciter_canvas_ui::copy::{
    COPY_DB_TICKS, COPY_HARMONIC_LEGEND_EVEN, COPY_HARMONIC_LEGEND_FUND, COPY_HARMONIC_LEGEND_ODD,
    COPY_HARMONIC_TITLE, COPY_METRIC_AUTO_LEVEL, COPY_METRIC_EVEN_SHARE, COPY_METRIC_ODD_SHARE,
    COPY_METRIC_TOTAL_THD, COPY_TRANSFER_AXIS_IN, COPY_TRANSFER_AXIS_OUT,
    COPY_TRANSFER_LEGEND_BIAS, COPY_TRANSFER_LEGEND_LINEAR, COPY_TRANSFER_LEGEND_NONLINEAR,
    COPY_TRANSFER_TICKS, COPY_TRANSFER_TITLE, format_db_signed_zh, format_harmonic_order_zh,
    format_percent_zh, format_selected_band_readout_zh,
};
use crate::views::multiband_exciter_canvas_ui::state::{
    EXCITER_CANVAS_BAND_COUNT, EXCITER_CANVAS_CURVE_POINTS, EXCITER_CANVAS_HARMONIC_BINS,
    EXCITER_MAX_DB, EXCITER_MIN_DB, ExciterCanvasViewState,
};
use crate::views::multiband_exciter_canvas_ui::theme_bridge::ExciterCanvasColors;

pub const TRANSFER_MAX_PRIMITIVES: usize = 300;
pub const HARMONIC_MAX_PRIMITIVES: usize = 320;

const HARMONIC_DB_GRID: [f32; 5] = [0.0, -15.0, -30.0, -45.0, -60.0];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransferPanelLayout {
    pub panel_rect: Rect,
    pub plot_rect: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransferPanelStats {
    pub total_primitives: usize,
    pub curve_segments: usize,
}

impl TransferPanelLayout {
    #[must_use]
    pub fn compute(panel_rect: Rect) -> Self {
        let left_margin = 44.0_f32;
        let right_margin = 16.0_f32;
        let top_margin = 50.0_f32;
        let bottom_margin = 26.0_f32;
        let plot_w = (panel_rect.size.x - left_margin - right_margin).max(120.0);
        let plot_h = (panel_rect.size.y - top_margin - bottom_margin).max(100.0);
        let plot_rect = Rect::new(
            panel_rect.origin.x + left_margin,
            panel_rect.origin.y + top_margin,
            plot_w,
            plot_h,
        );
        Self {
            panel_rect,
            plot_rect,
        }
    }

    #[must_use]
    pub fn val_to_x(&self, v: f32) -> f32 {
        let clamped = if v.is_finite() {
            v.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let norm = (clamped + 1.0) * 0.5;
        self.plot_rect.origin.x + norm * self.plot_rect.size.x
    }

    #[must_use]
    pub fn val_to_y(&self, v: f32) -> f32 {
        let clamped = if v.is_finite() {
            v.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let norm = (clamped + 1.0) * 0.5;
        self.plot_rect.origin.y + (1.0 - norm) * self.plot_rect.size.y
    }
}

pub fn push_transfer_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ExciterCanvasViewState,
    layout: &TransferPanelLayout,
    colors: &ExciterCanvasColors,
) -> TransferPanelStats {
    let start_len = cmds.len();
    let pr = layout.panel_rect;
    let plot = layout.plot_rect;
    let selected_idx = (state.selected_band as usize).min(EXCITER_CANVAS_BAND_COUNT - 1);
    let band = state.bands[selected_idx];

    cmds.push(Draw2dCommand::RoundedRect {
        rect: pr,
        radii: [8.0; 4],
        fill: ExciterCanvasColors::draw2d(colors.panel_bg),
        stroke: ExciterCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(pr.origin.x + 12.0, pr.origin.y + 8.0, 150.0, 17.0),
        COPY_TRANSFER_TITLE,
        12.0,
        ExciterCanvasColors::draw2d(colors.text_primary),
    ));

    let band_readout = format_selected_band_readout_zh(selected_idx, band.drive_db, band.bias_dc);
    let readout_w = (pr.size.x - 172.0).max(120.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            pr.origin.x + pr.size.x - readout_w - 10.0,
            pr.origin.y + 9.0,
            readout_w,
            15.0,
        ),
        &band_readout,
        9.5,
        ExciterCanvasColors::draw2d(colors.text_secondary),
    ));

    let legend_y = pr.origin.y + 29.0;
    let legend_items = [
        (COPY_TRANSFER_LEGEND_LINEAR, colors.transfer_linear),
        (COPY_TRANSFER_LEGEND_NONLINEAR, colors.transfer_curve),
        (COPY_TRANSFER_LEGEND_BIAS, colors.transfer_bias),
    ];
    let item_w = ((pr.size.x - 24.0) / 3.0).min(110.0);
    for (idx, (label, col)) in legend_items.iter().enumerate() {
        let lx = pr.origin.x + 12.0 + (idx as f32) * item_w;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(lx, legend_y + 6.0),
            end: Vec2::new(lx + 12.0, legend_y + 6.0),
            color: ExciterCanvasColors::draw2d(*col),
            width: 2.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(lx + 16.0, legend_y, (item_w - 18.0).max(40.0), 14.0),
            *label,
            9.0,
            ExciterCanvasColors::draw2d(colors.text_secondary),
        ));
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: ExciterCanvasColors::draw2d(colors.plot_bg),
        stroke: ExciterCanvasColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let grid_vals = [-0.5_f32, 0.0, 0.5];
    for &gv in &grid_vals {
        let is_zero = gv.abs() < 1e-4;
        let col = if is_zero {
            ExciterCanvasColors::draw2d(colors.grid_major)
        } else {
            ExciterCanvasColors::draw2d_alpha(colors.grid_minor, 120)
        };
        let width = if is_zero { 1.1 } else { 0.8 };
        let gx = layout.val_to_x(gv);
        let gy = layout.val_to_y(gv);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(gx, plot.origin.y + 1.0),
            end: Vec2::new(gx, plot.origin.y + plot.size.y - 1.0),
            color: col,
            width,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x + 1.0, gy),
            end: Vec2::new(plot.origin.x + plot.size.x - 1.0, gy),
            color: col,
            width,
            opacity: 1.0,
        });
    }

    let axis_ticks = [-1.0_f32, 0.0, 1.0];
    for (idx, &v) in axis_ticks.iter().enumerate() {
        let ty =
            (layout.val_to_y(v) - 6.0).clamp(plot.origin.y, plot.origin.y + plot.size.y - 12.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(pr.origin.x + 8.0, ty, 32.0, 13.0),
            COPY_TRANSFER_TICKS[idx],
            8.5,
            ExciterCanvasColors::draw2d(colors.text_secondary),
        ));
        let tx =
            (layout.val_to_x(v) - 14.0).clamp(plot.origin.x, plot.origin.x + plot.size.x - 28.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(tx, plot.origin.y + plot.size.y + 4.0, 28.0, 13.0),
            COPY_TRANSFER_TICKS[idx],
            8.5,
            ExciterCanvasColors::draw2d(colors.text_secondary),
        ));
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(plot.origin.x + 4.0, plot.origin.y + 4.0, 56.0, 13.0),
        COPY_TRANSFER_AXIS_OUT,
        8.5,
        ExciterCanvasColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            plot.origin.x + plot.size.x - 56.0,
            plot.origin.y + plot.size.y - 15.0,
            52.0,
            13.0,
        ),
        COPY_TRANSFER_AXIS_IN,
        8.5,
        ExciterCanvasColors::draw2d(colors.text_secondary),
    ));

    let dash_count = 10_usize;
    for d in 0..dash_count {
        let t0 = (d as f32) / (dash_count as f32);
        let t1 = ((d as f32) + 0.55) / (dash_count as f32);
        let v0 = -1.0 + 2.0 * t0;
        let v1 = -1.0 + 2.0 * t1.min(1.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(layout.val_to_x(v0), layout.val_to_y(v0)),
            end: Vec2::new(layout.val_to_x(v1), layout.val_to_y(v1)),
            color: ExciterCanvasColors::draw2d_alpha(colors.transfer_linear, 150),
            width: 1.2,
            opacity: 1.0,
        });
    }

    let mut curve_segments = 0_usize;
    for i in 0..(EXCITER_CANVAS_CURVE_POINTS - 1) {
        let x0_v = -1.0 + 2.0 * (i as f32) / ((EXCITER_CANVAS_CURVE_POINTS - 1) as f32);
        let x1_v = -1.0 + 2.0 * ((i + 1) as f32) / ((EXCITER_CANVAS_CURVE_POINTS - 1) as f32);
        let y0_v = state.transfer_curve_y[i];
        let y1_v = state.transfer_curve_y[i + 1];
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(layout.val_to_x(x0_v), layout.val_to_y(y0_v)),
            end: Vec2::new(layout.val_to_x(x1_v), layout.val_to_y(y1_v)),
            color: ExciterCanvasColors::draw2d(colors.transfer_curve),
            width: 2.3,
            opacity: 1.0,
        });
        curve_segments += 1;
    }

    let mid_idx = EXCITER_CANVAS_CURVE_POINTS / 2;
    let bias_y = layout.val_to_y(state.transfer_curve_y[mid_idx]);
    let zero_x = layout.val_to_x(0.0);
    let zero_y = layout.val_to_y(0.0);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(zero_x, zero_y),
        end: Vec2::new(zero_x, bias_y),
        color: ExciterCanvasColors::draw2d(colors.transfer_bias),
        width: 2.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(
            zero_x.clamp(plot.origin.x + 5.0, plot.origin.x + plot.size.x - 5.0),
            bias_y.clamp(plot.origin.y + 5.0, plot.origin.y + plot.size.y - 5.0),
        ),
        radius: 4.0,
        fill: ExciterCanvasColors::draw2d(colors.transfer_bias),
        stroke: ExciterCanvasColors::draw2d(colors.canvas_bg),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let trail_steps = 5_usize;
    for step in 1..=trail_steps {
        let frac = (step as f32) / ((trail_steps + 1) as f32);
        let tx_v = state.active_point_in * frac;
        let ty_v = state.active_point_out * frac;
        let cx = layout
            .val_to_x(tx_v)
            .clamp(plot.origin.x + 4.0, plot.origin.x + plot.size.x - 4.0);
        let cy = layout
            .val_to_y(ty_v)
            .clamp(plot.origin.y + 4.0, plot.origin.y + plot.size.y - 4.0);
        let alpha = (48_u16 + (step as u16) * 28_u16).min(190) as u8;
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: 2.2,
            fill: ExciterCanvasColors::draw2d_alpha(colors.transfer_point, alpha),
            stroke: ExciterCanvasColors::draw2d_alpha(colors.transfer_point, 0),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    let ap_x = layout
        .val_to_x(state.active_point_in)
        .clamp(plot.origin.x + 7.0, plot.origin.x + plot.size.x - 7.0);
    let ap_y = layout
        .val_to_y(state.active_point_out)
        .clamp(plot.origin.y + 7.0, plot.origin.y + plot.size.y - 7.0);

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(ap_x, plot.origin.y + plot.size.y - 1.0),
        end: Vec2::new(ap_x, ap_y),
        color: ExciterCanvasColors::draw2d_alpha(colors.transfer_point, 110),
        width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot.origin.x + 1.0, ap_y),
        end: Vec2::new(ap_x, ap_y),
        color: ExciterCanvasColors::draw2d_alpha(colors.transfer_point, 110),
        width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(ap_x, ap_y),
        radius: 6.0,
        fill: ExciterCanvasColors::draw2d_alpha(colors.transfer_point, 72),
        stroke: ExciterCanvasColors::draw2d(colors.focus_ring),
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(ap_x, ap_y),
        radius: 3.0,
        fill: ExciterCanvasColors::draw2d(colors.transfer_point),
        stroke: ExciterCanvasColors::draw2d(colors.canvas_bg),
        stroke_width: 0.9,
        opacity: 1.0,
    });

    let total_primitives = cmds.len().saturating_sub(start_len);
    TransferPanelStats {
        total_primitives,
        curve_segments,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HarmonicPanelLayout {
    pub panel_rect: Rect,
    pub metric_rects: [Rect; 4],
    pub plot_rect: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HarmonicPanelStats {
    pub total_primitives: usize,
    pub rendered_bars: usize,
}

impl HarmonicPanelLayout {
    #[must_use]
    pub fn compute(panel_rect: Rect) -> Self {
        let pad_x = 12.0_f32;
        let metric_y = panel_rect.origin.y + 32.0;
        let metric_h = 34.0_f32;
        let metric_gap = 6.0_f32;
        let metric_w = ((panel_rect.size.x - pad_x * 2.0 - metric_gap * 3.0) / 4.0).max(76.0);
        let mut metric_rects = [Rect::ZERO; 4];
        for (idx, slot) in metric_rects.iter_mut().enumerate() {
            let rx = panel_rect.origin.x + pad_x + (idx as f32) * (metric_w + metric_gap);
            *slot = Rect::new(rx, metric_y, metric_w, metric_h);
        }

        let left_margin = 54.0_f32;
        let right_margin = 14.0_f32;
        let plot_top = metric_y + metric_h + 10.0;
        let bottom_margin = 24.0_f32;
        let plot_w = (panel_rect.size.x - left_margin - right_margin).max(160.0);
        let plot_h = (panel_rect.origin.y + panel_rect.size.y - bottom_margin - plot_top).max(80.0);
        let plot_rect = Rect::new(panel_rect.origin.x + left_margin, plot_top, plot_w, plot_h);

        Self {
            panel_rect,
            metric_rects,
            plot_rect,
        }
    }

    #[must_use]
    pub fn db_to_y(&self, db: f32) -> f32 {
        let clamped = if db.is_finite() {
            db.clamp(EXCITER_MIN_DB, EXCITER_MAX_DB)
        } else {
            EXCITER_MIN_DB
        };
        let norm = (clamped - EXCITER_MIN_DB) / (EXCITER_MAX_DB - EXCITER_MIN_DB);
        self.plot_rect.origin.y + (1.0 - norm) * self.plot_rect.size.y
    }
}

pub fn push_harmonic_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ExciterCanvasViewState,
    layout: &HarmonicPanelLayout,
    colors: &ExciterCanvasColors,
) -> HarmonicPanelStats {
    let start_len = cmds.len();
    let pr = layout.panel_rect;
    let plot = layout.plot_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: pr,
        radii: [8.0; 4],
        fill: ExciterCanvasColors::draw2d(colors.panel_bg),
        stroke: ExciterCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(pr.origin.x + 12.0, pr.origin.y + 8.0, 170.0, 17.0),
        COPY_HARMONIC_TITLE,
        12.0,
        ExciterCanvasColors::draw2d(colors.text_primary),
    ));

    let legend_y = pr.origin.y + 10.0;
    let legend_odd_x = pr.origin.x + pr.size.x - 94.0;
    let legend_even_x = legend_odd_x - 96.0;
    let legend_fund_x = legend_even_x - 54.0;

    let legends = [
        (
            legend_fund_x,
            38.0_f32,
            COPY_HARMONIC_LEGEND_FUND,
            colors.harmonic_fundamental,
        ),
        (
            legend_even_x,
            80.0_f32,
            COPY_HARMONIC_LEGEND_EVEN,
            colors.harmonic_even,
        ),
        (
            legend_odd_x,
            80.0_f32,
            COPY_HARMONIC_LEGEND_ODD,
            colors.harmonic_odd,
        ),
    ];
    for (lx, lw, label, col) in legends {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(lx, legend_y + 2.0, 10.0, 10.0),
            radii: [2.0; 4],
            fill: ExciterCanvasColors::draw2d(col),
            stroke: ExciterCanvasColors::draw2d_alpha(col, 0),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(lx + 13.0, legend_y, lw, 14.0),
            label,
            9.0,
            ExciterCanvasColors::draw2d(colors.text_secondary),
        ));
    }

    let metrics = [
        (
            COPY_METRIC_TOTAL_THD,
            format_percent_zh(state.total_thd_pct),
            colors.text_primary,
        ),
        (
            COPY_METRIC_EVEN_SHARE,
            format_percent_zh(state.even_thd_pct),
            colors.harmonic_even,
        ),
        (
            COPY_METRIC_ODD_SHARE,
            format_percent_zh(state.odd_thd_pct),
            colors.harmonic_odd,
        ),
        (
            COPY_METRIC_AUTO_LEVEL,
            format_db_signed_zh(state.auto_level_comp_db),
            colors.status_success,
        ),
    ];

    for (idx, (title, value, accent)) in metrics.iter().enumerate() {
        let mr = layout.metric_rects[idx];
        cmds.push(Draw2dCommand::RoundedRect {
            rect: mr,
            radii: [5.0; 4],
            fill: ExciterCanvasColors::draw2d(colors.card_bg),
            stroke: ExciterCanvasColors::draw2d(colors.border_subtle),
            stroke_width: 0.9,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                mr.origin.x + 8.0,
                mr.origin.y + 4.0,
                (mr.size.x - 16.0).max(20.0),
                13.0,
            ),
            *title,
            8.5,
            ExciterCanvasColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                mr.origin.x + 8.0,
                mr.origin.y + 17.0,
                (mr.size.x - 16.0).max(20.0),
                15.0,
            ),
            value,
            10.5,
            ExciterCanvasColors::draw2d(if idx == 0 {
                colors.text_primary
            } else {
                *accent
            }),
        ));
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: ExciterCanvasColors::draw2d(colors.plot_bg),
        stroke: ExciterCanvasColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for (idx, &db) in HARMONIC_DB_GRID.iter().enumerate() {
        let y = layout.db_to_y(db);
        if idx > 0 && idx + 1 < HARMONIC_DB_GRID.len() {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(plot.origin.x + 1.0, y),
                end: Vec2::new(plot.origin.x + plot.size.x - 1.0, y),
                color: ExciterCanvasColors::draw2d_alpha(colors.grid_minor, 125),
                width: 0.8,
                opacity: 1.0,
            });
        }
        let ly = (y - 6.0).clamp(plot.origin.y - 2.0, plot.origin.y + plot.size.y - 12.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(pr.origin.x + 6.0, ly, 46.0, 13.0),
            COPY_DB_TICKS[idx],
            8.5,
            ExciterCanvasColors::draw2d(colors.text_secondary),
        ));
    }

    let slot_w = plot.size.x / (EXCITER_CANVAS_HARMONIC_BINS as f32);
    let bar_w = (slot_w * 0.62).max(6.0);
    let mut rendered_bars = 0_usize;

    for (i, &db) in state
        .harmonic_db
        .iter()
        .enumerate()
        .take(EXCITER_CANVAS_HARMONIC_BINS)
    {
        let order = i + 1;
        let bar_top = layout.db_to_y(db);
        let bar_bottom = plot.origin.y + plot.size.y - 2.0;
        let bar_h = (bar_bottom - bar_top).max(3.0);
        let bar_x = plot.origin.x + (i as f32) * slot_w + (slot_w - bar_w) * 0.5;

        let bar_color = if order == 1 {
            colors.harmonic_fundamental
        } else if order % 2 == 0 {
            colors.harmonic_even
        } else {
            colors.harmonic_odd
        };

        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                bar_x,
                plot.origin.y + 3.0,
                bar_w,
                (plot.size.y - 5.0).max(4.0),
            ),
            fill: ExciterCanvasColors::draw2d_alpha(colors.grid_minor, 45),
            stroke: ExciterCanvasColors::draw2d_alpha(colors.grid_minor, 0),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bar_x, bar_top, bar_w, bar_h),
            radii: [3.0, 3.0, 0.0, 0.0],
            fill: ExciterCanvasColors::draw2d_alpha(bar_color, 215),
            stroke: ExciterCanvasColors::draw2d(bar_color),
            stroke_width: 0.8,
            opacity: 1.0,
        });

        let cap_h = 2.5_f32.min(bar_h);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(bar_x, bar_top, bar_w, cap_h),
            fill: ExciterCanvasColors::draw2d(colors.text_primary),
            stroke: ExciterCanvasColors::draw2d_alpha(colors.text_primary, 0),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let order_label = format_harmonic_order_zh(order);
        let lw = slot_w.max(18.0);
        let lx = (plot.origin.x + (i as f32) * slot_w)
            .clamp(plot.origin.x, plot.origin.x + plot.size.x - lw);
        cmds.push(Draw2dCommand::text(
            Rect::new(lx, plot.origin.y + plot.size.y + 4.0, lw, 13.0),
            &order_label,
            8.5,
            ExciterCanvasColors::draw2d(colors.text_secondary),
        ));
        rendered_bars += 1;
    }

    let total_primitives = cmds.len().saturating_sub(start_len);
    HarmonicPanelStats {
        total_primitives,
        rendered_bars,
    }
}
