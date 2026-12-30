use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::line_array_coverage_ui::copy::{
    COPY_AUDIENCE_SPL, COPY_METRIC_AIR_LOSS, COPY_METRIC_FRONT_SPL, COPY_RIGGING_SAFETY,
    COPY_SPLAY_SECTION,
};
use crate::views::line_array_coverage_ui::state::{
    LineArrayCoverageViewState, MAX_DISPLAY_CABINETS, MAX_DISPLAY_PROBES, MAX_SPLAY_DEG,
};
use crate::views::line_array_coverage_ui::theme_bridge::LineArrayCoverageColors;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RiggingCanvasLayout {
    pub panel_rect: Rect,
    pub plot_rect: Rect,
    pub splay_strip_rect: Rect,
    pub load_bar_rect: Rect,
}

impl RiggingCanvasLayout {
    #[must_use]
    pub fn compute(panel_rect: Rect) -> Self {
        let pad = 12.0;
        let title_h = 26.0;
        let strip_h = (panel_rect.size.y * 0.24).clamp(48.0, 96.0);
        let plot_y = panel_rect.origin.y + title_h + 4.0;
        let plot_h = (panel_rect.size.y - title_h - strip_h - pad * 2.0 - 8.0).max(60.0);
        let plot_w = (panel_rect.size.x - pad * 2.0).max(80.0);
        let strip_y = plot_y + plot_h + 8.0;
        let load_w = (plot_w * 0.28).clamp(88.0, 180.0);
        let splay_w = (plot_w - load_w - 10.0).max(60.0);

        Self {
            panel_rect,
            plot_rect: Rect::new(panel_rect.origin.x + pad, plot_y, plot_w, plot_h),
            splay_strip_rect: Rect::new(panel_rect.origin.x + pad, strip_y, splay_w, strip_h),
            load_bar_rect: Rect::new(
                panel_rect.origin.x + pad + splay_w + 10.0,
                strip_y,
                load_w,
                strip_h,
            ),
        }
    }
}

#[must_use]
fn map_world_to_plot(plot: Rect, world_x: f32, world_z: f32, max_x: f32, max_z: f32) -> Vec2 {
    let sx = (world_x / max_x.max(10.0)).clamp(0.0, 1.0);
    let sz = (world_z / max_z.max(6.0)).clamp(0.0, 1.0);
    Vec2::new(
        plot.origin.x + 16.0 + sx * (plot.size.x - 32.0).max(1.0),
        plot.origin.y + plot.size.y - 18.0 - sz * (plot.size.y - 34.0).max(1.0),
    )
}

#[must_use]
fn map_spl_to_plot_y(plot: Rect, spl_db: f32) -> f32 {
    let norm = ((spl_db - 66.0) / 48.0).clamp(0.0, 1.0);
    plot.origin.y + plot.size.y - 18.0 - norm * (plot.size.y - 34.0).max(1.0)
}

pub fn push_rigging_canvas(
    cmds: &mut Vec<Draw2dCommand>,
    layout: RiggingCanvasLayout,
    state: &LineArrayCoverageViewState,
    colors: &LineArrayCoverageColors,
) -> usize {
    let start_len = cmds.len();
    let pr = layout.panel_rect;
    let plot = layout.plot_rect;
    let border_col = colors.border_contrast_color(colors.panel_bg);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: pr,
        radii: [8.0; 4],
        fill: LineArrayCoverageColors::draw2d(colors.panel_bg),
        stroke: LineArrayCoverageColors::draw2d(border_col),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            pr.origin.x + 12.0,
            pr.origin.y + 6.0,
            (pr.size.x - 160.0).max(40.0),
            18.0,
        ),
        COPY_AUDIENCE_SPL,
        12.0,
        LineArrayCoverageColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            pr.origin.x + pr.size.x - 140.0,
            pr.origin.y + 7.0,
            64.0,
            16.0,
        ),
        COPY_METRIC_FRONT_SPL,
        10.0,
        LineArrayCoverageColors::draw2d(colors.curve_1khz),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            pr.origin.x + pr.size.x - 74.0,
            pr.origin.y + 7.0,
            66.0,
            16.0,
        ),
        COPY_METRIC_AIR_LOSS,
        10.0,
        LineArrayCoverageColors::draw2d(colors.curve_8khz),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: LineArrayCoverageColors::draw2d(colors.plot_bg),
        stroke: LineArrayCoverageColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let mut gx = 1usize;
    while gx <= 5 {
        let x = plot.origin.x + plot.size.x * (gx as f32 / 6.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, plot.origin.y + 2.0),
            end: Vec2::new(x, plot.origin.y + plot.size.y - 2.0),
            color: LineArrayCoverageColors::draw2d(colors.grid_minor),
            width: 1.0,
            opacity: 0.4,
        });
        gx += 1;
    }

    let mut gy = 1usize;
    while gy <= 4 {
        let y = plot.origin.y + plot.size.y * (gy as f32 / 5.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x + 2.0, y),
            end: Vec2::new(plot.origin.x + plot.size.x - 2.0, y),
            color: LineArrayCoverageColors::draw2d(colors.grid_minor),
            width: 1.0,
            opacity: 0.4,
        });
        gy += 1;
    }

    let max_x = state
        .probes
        .iter()
        .map(|p| p.distance_x_m)
        .fold(60.0f32, f32::max)
        .max(20.0);
    let max_z = state
        .cabinets
        .iter()
        .map(|c| c.pos_z_m)
        .fold(state.trim_height_m + 3.0, f32::max)
        .max(12.0);

    let probe_count = state.probes.len().min(MAX_DISPLAY_PROBES);
    if probe_count > 0 {
        let col_w = ((plot.size.x - 32.0) / probe_count as f32).clamp(2.0, 12.0);
        let mut line_1k = Vec::with_capacity(probe_count);
        let mut line_8k = Vec::with_capacity(probe_count);
        let mut ear_pts = Vec::with_capacity(probe_count);

        for probe in state.probes.iter().take(probe_count) {
            let ear_pos = map_world_to_plot(plot, probe.distance_x_m, probe.ear_z_m, max_x, max_z);
            let y1 = map_spl_to_plot_y(plot, probe.spl_1khz_db);
            let y8 = map_spl_to_plot_y(plot, probe.spl_8khz_db);
            let heat = colors.spl_heat_color(probe.spl_1khz_db);

            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(
                    ear_pos.x - col_w * 0.42,
                    ear_pos.y - 6.0,
                    col_w * 0.84,
                    12.0,
                ),
                fill: LineArrayCoverageColors::draw2d_alpha(heat, 185),
                stroke: LineArrayCoverageColors::transparent(),
                stroke_width: 0.0,
                opacity: 0.88,
            });

            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(ear_pos.x, y8),
                radius: 2.0,
                fill: LineArrayCoverageColors::draw2d(colors.curve_8khz),
                stroke: LineArrayCoverageColors::transparent(),
                stroke_width: 0.0,
                opacity: 0.85,
            });

            line_1k.push(Vec2::new(ear_pos.x, y1));
            line_8k.push(Vec2::new(ear_pos.x, y8));
            ear_pts.push(ear_pos);
        }

        if ear_pts.len() >= 2 {
            cmds.push(Draw2dCommand::Polyline {
                points: ear_pts,
                color: LineArrayCoverageColors::draw2d(colors.grid_major),
                width: 1.5,
                closed: false,
            });
        }
        if line_1k.len() >= 2 {
            cmds.push(Draw2dCommand::Polyline {
                points: line_1k,
                color: LineArrayCoverageColors::draw2d(colors.curve_1khz),
                width: 2.0,
                closed: false,
            });
        }
        if line_8k.len() >= 2 {
            cmds.push(Draw2dCommand::Polyline {
                points: line_8k,
                color: LineArrayCoverageColors::draw2d(colors.curve_8khz),
                width: 1.4,
                closed: false,
            });
        }
    }

    let anchor_top = map_world_to_plot(plot, 0.0, max_z, max_x, max_z);
    let bumper_pt = map_world_to_plot(plot, 0.0, state.trim_height_m, max_x, max_z);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(bumper_pt.x + 12.0, anchor_top.y),
        end: Vec2::new(bumper_pt.x + 12.0, bumper_pt.y),
        color: LineArrayCoverageColors::draw2d(colors.border_strong),
        width: 1.4,
        opacity: 0.9,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(bumper_pt.x + 28.0, anchor_top.y),
        end: Vec2::new(bumper_pt.x + 28.0, bumper_pt.y),
        color: LineArrayCoverageColors::draw2d(colors.border_strong),
        width: 1.4,
        opacity: 0.9,
    });
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(bumper_pt.x + 6.0, bumper_pt.y - 3.0, 28.0, 5.0),
        fill: LineArrayCoverageColors::draw2d(colors.accent_primary),
        stroke: LineArrayCoverageColors::transparent(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    for cab in state.cabinets.iter().take(MAX_DISPLAY_CABINETS) {
        let pos = map_world_to_plot(plot, cab.pos_x_m, cab.pos_z_m, max_x, max_z);
        let cx = pos.x + 18.0;
        let cy = pos.y;
        let is_selected = state.selected_cabinet == Some(cab.index);
        let box_fill = if is_selected {
            colors.accent_primary
        } else {
            colors.cabinet_fill
        };
        let box_stroke = if is_selected {
            colors.focus_ring
        } else {
            colors.cabinet_accent
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(cx - 7.0, cy - 3.2, 14.0, 6.4),
            radii: [1.5; 4],
            fill: LineArrayCoverageColors::draw2d(box_fill),
            stroke: LineArrayCoverageColors::draw2d(box_stroke),
            stroke_width: if is_selected { 1.6 } else { 0.8 },
            opacity: 0.96,
        });

        let ray_rad = cab.cumulative_tilt_deg.to_radians();
        let ray_len = 22.0 + cab.splay_deg * 1.4;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(cx + 7.0, cy),
            end: Vec2::new(
                (cx + 7.0 + ray_len * ray_rad.cos()).min(plot.origin.x + plot.size.x - 4.0),
                (cy + ray_len * ray_rad.sin()).min(plot.origin.y + plot.size.y - 4.0),
            ),
            color: LineArrayCoverageColors::draw2d_alpha(
                if is_selected {
                    colors.focus_ring
                } else {
                    colors.accent_soft
                },
                140,
            ),
            width: if is_selected { 1.4 } else { 0.9 },
            opacity: 0.72,
        });

        if is_selected {
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(cx, cy),
                radius: 9.5,
                fill: LineArrayCoverageColors::transparent(),
                stroke: LineArrayCoverageColors::draw2d(colors.focus_ring),
                stroke_width: 1.5,
                opacity: 0.95,
            });
        }
    }

    let sr = layout.splay_strip_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: sr,
        radii: [6.0; 4],
        fill: LineArrayCoverageColors::draw2d(colors.card_bg),
        stroke: LineArrayCoverageColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(sr.origin.x + 8.0, sr.origin.y + 4.0, sr.size.x - 16.0, 14.0),
        COPY_SPLAY_SECTION,
        10.0,
        LineArrayCoverageColors::draw2d(colors.text_secondary),
    ));

    let cab_count = state.cabinets.len().min(MAX_DISPLAY_CABINETS);
    if cab_count > 0 {
        let inner_w = (sr.size.x - 16.0).max(16.0);
        let step = inner_w / cab_count as f32;
        let bar_w = (step - 2.0).max(2.0);
        let max_bar_h = (sr.size.y - 26.0).max(10.0);
        let base_y = sr.origin.y + sr.size.y - 6.0;
        let mut idx = 0usize;
        while idx < cab_count {
            let cab = state.cabinets[idx];
            let norm = (cab.splay_deg / MAX_SPLAY_DEG).clamp(0.05, 1.0);
            let h = max_bar_h * norm;
            let bx = sr.origin.x + 8.0 + idx as f32 * step;
            let fill = if state.selected_cabinet == Some(cab.index) {
                colors.accent_primary
            } else {
                colors.cabinet_accent
            };
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(bx, base_y - h, bar_w, h),
                fill: LineArrayCoverageColors::draw2d(fill),
                stroke: LineArrayCoverageColors::transparent(),
                stroke_width: 0.0,
                opacity: 0.95,
            });
            idx += 1;
        }
    }

    let lr = layout.load_bar_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: lr,
        radii: [6.0; 4],
        fill: LineArrayCoverageColors::draw2d(colors.card_bg),
        stroke: LineArrayCoverageColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(lr.origin.x + 8.0, lr.origin.y + 4.0, lr.size.x - 16.0, 14.0),
        COPY_RIGGING_SAFETY,
        10.0,
        LineArrayCoverageColors::draw2d(colors.text_secondary),
    ));

    let gauge_rect = Rect::new(
        lr.origin.x + 8.0,
        lr.origin.y + lr.size.y - 24.0,
        (lr.size.x - 16.0).max(20.0),
        10.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: gauge_rect,
        radii: [4.0; 4],
        fill: LineArrayCoverageColors::draw2d(colors.meter_track_bg),
        stroke: LineArrayCoverageColors::transparent(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let load_norm = (state.safety_factor / 12.0).clamp(0.08, 1.0);
    let load_color = if state.load_compliant {
        colors.status_success
    } else {
        colors.status_error
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            gauge_rect.origin.x,
            gauge_rect.origin.y,
            gauge_rect.size.x * load_norm,
            gauge_rect.size.y,
        ),
        radii: [4.0; 4],
        fill: LineArrayCoverageColors::draw2d(load_color),
        stroke: LineArrayCoverageColors::transparent(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.len().saturating_sub(start_len)
}

#[must_use]
pub fn hit_test_rigging_cabinet(
    layout: RiggingCanvasLayout,
    state: &LineArrayCoverageViewState,
    point: Vec2,
) -> Option<u8> {
    let sr = layout.splay_strip_rect;
    let cab_count = state.cabinets.len().min(MAX_DISPLAY_CABINETS);
    if cab_count > 0
        && point.x >= sr.origin.x + 8.0
        && point.x <= sr.origin.x + sr.size.x - 8.0
        && point.y >= sr.origin.y
        && point.y <= sr.origin.y + sr.size.y
    {
        let inner_w = (sr.size.x - 16.0).max(1.0);
        let rel = ((point.x - (sr.origin.x + 8.0)) / inner_w).clamp(0.0, 0.9999);
        let idx = (rel * cab_count as f32) as usize;
        return state.cabinets.get(idx).map(|c| c.index);
    }

    let plot = layout.plot_rect;
    let max_x = state
        .probes
        .iter()
        .map(|p| p.distance_x_m)
        .fold(60.0f32, f32::max)
        .max(20.0);
    let max_z = state
        .cabinets
        .iter()
        .map(|c| c.pos_z_m)
        .fold(state.trim_height_m + 3.0, f32::max)
        .max(12.0);
    let mut best: Option<(u8, f32)> = None;
    for cab in state.cabinets.iter().take(MAX_DISPLAY_CABINETS) {
        let pos = map_world_to_plot(plot, cab.pos_x_m, cab.pos_z_m, max_x, max_z);
        let dx = point.x - (pos.x + 18.0);
        let dy = point.y - pos.y;
        let dist2 = dx * dx + dy * dy;
        if dist2 <= 196.0 {
            if let Some((_, best_d2)) = best {
                if dist2 < best_d2 {
                    best = Some((cab.index, dist2));
                }
            } else {
                best = Some((cab.index, dist2));
            }
        }
    }
    best.map(|(index, _)| index)
}
