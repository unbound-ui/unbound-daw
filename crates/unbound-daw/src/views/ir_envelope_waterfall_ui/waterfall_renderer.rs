use unbound_daw_core::acoustic_ir_synthesizer::WaterfallSlice;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::ir_envelope_waterfall_ui::copy::{
    COPY_EMPTY_WATERFALL_HINT, COPY_WATERFALL_FREQ_AXIS, COPY_WATERFALL_HEADING,
    COPY_WATERFALL_LEVEL_AXIS, COPY_WATERFALL_TIME_AXIS, format_duration_ms,
    format_waterfall_summary,
};
use crate::views::ir_envelope_waterfall_ui::state::MAX_WATERFALL_PRIMITIVES;
use crate::views::ir_envelope_waterfall_ui::theme_bridge::IrCanvasColors;

const MAX_RENDERED_SLICES: usize = 24;
const WATERFALL_BANDS: usize = 32;
const FLOOR_DB: f32 = -96.0;

const FREQ_TICKS: [(f32, &str); 9] = [
    (0.0, "63 Hz"),
    (0.125, "125 Hz"),
    (0.25, "250 Hz"),
    (0.375, "500 Hz"),
    (0.5, "1 kHz"),
    (0.625, "2 kHz"),
    (0.75, "4 kHz"),
    (0.875, "8 kHz"),
    (1.0, "16 kHz"),
];

const DB_TICKS: [(f32, &str); 5] = [
    (1.0, "0 dB"),
    (0.75, "-24"),
    (0.5, "-48"),
    (0.25, "-72"),
    (0.0, "-96"),
];

pub fn push_waterfall_commands(
    rect: Rect,
    slices: &[WaterfallSlice],
    colors: &IrCanvasColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: IrCanvasColors::draw2d(colors.panel_bg),
        stroke: IrCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let max_time_ms = slices.last().map_or(0.0, |s| s.time_ms);
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 210.0, 18.0),
        COPY_WATERFALL_HEADING,
        11.5,
        IrCanvasColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 240.0,
            rect.origin.y + 9.0,
            228.0,
            16.0,
        ),
        format_waterfall_summary(slices.len(), max_time_ms),
        9.5,
        IrCanvasColors::draw2d(colors.text_secondary),
    ));

    let plot = Rect::new(
        rect.origin.x + 48.0,
        rect.origin.y + 30.0,
        (rect.size.x - 74.0).max(120.0),
        (rect.size.y - 58.0).max(80.0),
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: IrCanvasColors::draw2d(colors.plot_bg),
        stroke: IrCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let proj = WaterfallProjection::new(plot);

    push_perspective_grid(&proj, plot, max_time_ms, colors, cmds);

    if slices.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                plot.origin.x + plot.size.x * 0.5 - 70.0,
                plot.origin.y + plot.size.y * 0.5 - 8.0,
                140.0,
                18.0,
            ),
            COPY_EMPTY_WATERFALL_HINT,
            11.0,
            IrCanvasColors::draw2d(colors.text_secondary),
        ));
    } else {
        let sampled_indices = sample_slice_indices(slices.len(), MAX_RENDERED_SLICES);
        let denom = sampled_indices.len().saturating_sub(1).max(1) as f32;

        for (draw_order, &slice_idx) in sampled_indices.iter().enumerate().rev() {
            let depth_norm = (draw_order as f32) / denom;
            let slice = &slices[slice_idx];
            push_single_waterfall_slice(&proj, slice, depth_norm, colors, cmds);
        }
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(
            plot.origin.x + plot.size.x * 0.5 - 32.0,
            rect.origin.y + rect.size.y - 16.0,
            64.0,
            14.0,
        ),
        COPY_WATERFALL_FREQ_AXIS,
        9.0,
        IrCanvasColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 8.0, plot.origin.y + 4.0, 38.0, 14.0),
        COPY_WATERFALL_LEVEL_AXIS,
        8.5,
        IrCanvasColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            plot.origin.x + plot.size.x - 52.0,
            plot.origin.y + 4.0,
            50.0,
            14.0,
        ),
        COPY_WATERFALL_TIME_AXIS,
        8.5,
        IrCanvasColors::draw2d(colors.text_secondary),
    ));

    let count = cmds.len().saturating_sub(start_len);
    if count > MAX_WATERFALL_PRIMITIVES {
        cmds.truncate(start_len + MAX_WATERFALL_PRIMITIVES);
        MAX_WATERFALL_PRIMITIVES
    } else {
        count
    }
}

struct WaterfallProjection {
    front_x: f32,
    front_y: f32,
    front_w: f32,
    back_x: f32,
    back_y: f32,
    back_w: f32,
    max_height: f32,
}

impl WaterfallProjection {
    fn new(plot: Rect) -> Self {
        let pad_x = 12.0;
        let pad_bottom = 14.0;
        let pad_top = 18.0;
        let depth_dx = (plot.size.x * 0.14).clamp(24.0, 88.0);
        let depth_dy = (plot.size.y * 0.42).clamp(32.0, 140.0);

        let front_x = plot.origin.x + pad_x;
        let front_w = (plot.size.x - pad_x * 2.0 - depth_dx).max(80.0);
        let front_y = plot.origin.y + plot.size.y - pad_bottom;

        let back_x = front_x + depth_dx;
        let back_w = (front_w * 0.94).max(72.0);
        let back_y = (front_y - depth_dy).max(plot.origin.y + pad_top + 28.0);

        let max_height = (back_y - (plot.origin.y + pad_top)).clamp(28.0, plot.size.y * 0.46);
        Self {
            front_x,
            front_y,
            front_w,
            back_x,
            back_y,
            back_w,
            max_height,
        }
    }

    fn project(&self, freq_norm: f32, depth_norm: f32, level_norm: f32) -> Vec2 {
        let f = freq_norm.clamp(0.0, 1.0);
        let d = depth_norm.clamp(0.0, 1.0);
        let lvl = level_norm.clamp(0.0, 1.0);

        let base_x = self.front_x + (self.back_x - self.front_x) * d;
        let row_w = self.front_w + (self.back_w - self.front_w) * d;
        let base_y = self.front_y + (self.back_y - self.front_y) * d;
        let scale_h = self.max_height * (1.0 - d * 0.16);

        Vec2::new(base_x + f * row_w, base_y - lvl * scale_h)
    }
}

fn push_perspective_grid(
    proj: &WaterfallProjection,
    plot: Rect,
    max_time_ms: f64,
    colors: &IrCanvasColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let floor_poly = vec![
        proj.project(0.0, 0.0, 0.0),
        proj.project(1.0, 0.0, 0.0),
        proj.project(1.0, 1.0, 0.0),
        proj.project(0.0, 1.0, 0.0),
    ];
    cmds.push(Draw2dCommand::FillPolygon {
        points: floor_poly,
        color: colors.card_bg.with_alpha(96).to_rgba_array(),
        opacity: 1.0,
    });

    for &(lvl, label) in &DB_TICKS {
        let p_left = proj.project(0.0, 1.0, lvl);
        let p_right = proj.project(1.0, 1.0, lvl);
        cmds.push(Draw2dCommand::Line {
            start: p_left,
            end: p_right,
            color: IrCanvasColors::draw2d(colors.grid_minor),
            width: 1.0,
            opacity: 0.7,
        });
        let p_front = proj.project(0.0, 0.0, lvl);
        cmds.push(Draw2dCommand::Line {
            start: p_front,
            end: p_left,
            color: IrCanvasColors::draw2d(colors.grid_minor),
            width: 1.0,
            opacity: 0.45,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(plot.origin.x - 40.0, p_front.y - 6.0, 36.0, 12.0),
            label,
            8.5,
            IrCanvasColors::draw2d(colors.text_secondary),
        ));
    }

    for &(freq_norm, label) in &FREQ_TICKS {
        let p_front = proj.project(freq_norm, 0.0, 0.0);
        let p_back = proj.project(freq_norm, 1.0, 0.0);
        let p_top = proj.project(freq_norm, 1.0, 1.0);
        cmds.push(Draw2dCommand::Line {
            start: p_front,
            end: p_back,
            color: IrCanvasColors::draw2d(colors.grid_minor),
            width: 1.0,
            opacity: 0.65,
        });
        cmds.push(Draw2dCommand::Line {
            start: p_back,
            end: p_top,
            color: IrCanvasColors::draw2d(colors.grid_minor),
            width: 1.0,
            opacity: 0.35,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                p_front.x - 18.0,
                plot.origin.y + plot.size.y + 2.0,
                42.0,
                12.0,
            ),
            label,
            8.5,
            IrCanvasColors::draw2d(colors.text_secondary),
        ));
    }

    let time_marks = [0.0_f32, 0.5, 1.0];
    for &d in &time_marks {
        let p_left = proj.project(0.0, d, 0.0);
        let p_right = proj.project(1.0, d, 0.0);
        cmds.push(Draw2dCommand::Line {
            start: p_left,
            end: p_right,
            color: IrCanvasColors::draw2d(colors.grid_major),
            width: 1.0,
            opacity: 0.55,
        });
        let tick_ms = max_time_ms * f64::from(d);
        cmds.push(Draw2dCommand::text(
            Rect::new(p_right.x + 4.0, p_right.y - 6.0, 44.0, 12.0),
            format_duration_ms(tick_ms),
            8.5,
            IrCanvasColors::draw2d(colors.text_secondary),
        ));
    }
}

fn push_single_waterfall_slice(
    proj: &WaterfallProjection,
    slice: &WaterfallSlice,
    depth_norm: f32,
    colors: &IrCanvasColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let mut ridge_points = Vec::with_capacity(WATERFALL_BANDS);
    let mut peak_level = 0.0_f32;

    for (band_idx, &db) in slice.band_db.iter().enumerate() {
        let freq_norm = (band_idx as f32) / ((WATERFALL_BANDS - 1) as f32);
        let lvl = db_to_waterfall_norm(db);
        if lvl > peak_level {
            peak_level = lvl;
        }
        ridge_points.push(proj.project(freq_norm, depth_norm, lvl));
    }

    let mut skirt = Vec::with_capacity(WATERFALL_BANDS + 2);
    skirt.push(proj.project(0.0, depth_norm, 0.0));
    skirt.extend_from_slice(&ridge_points);
    skirt.push(proj.project(1.0, depth_norm, 0.0));

    let skirt_color = colors.waterfall_skirt_color(depth_norm);
    cmds.push(Draw2dCommand::FillPolygon {
        points: skirt,
        color: skirt_color.to_rgba_array(),
        opacity: 1.0,
    });

    let ridge_color = colors.waterfall_ridge_color(depth_norm, peak_level);
    let stroke_width = if depth_norm < 0.25 { 2.0 } else { 1.4 };
    cmds.push(Draw2dCommand::Polyline {
        points: ridge_points,
        color: IrCanvasColors::draw2d(ridge_color),
        width: stroke_width,
        closed: false,
        opacity: 0.95 - depth_norm * 0.28,
    });
}

#[must_use]
fn sample_slice_indices(total: usize, max_count: usize) -> Vec<usize> {
    if total == 0 || max_count == 0 {
        return Vec::new();
    }
    if total <= max_count {
        return (0..total).collect();
    }
    let denom = (max_count - 1).max(1);
    (0..max_count).map(|i| (i * (total - 1)) / denom).collect()
}

#[must_use]
fn db_to_waterfall_norm(db: f32) -> f32 {
    if !db.is_finite() {
        return 0.0;
    }
    ((db.clamp(FLOOR_DB, 0.0) - FLOOR_DB) / (-FLOOR_DB)).clamp(0.0, 1.0)
}
