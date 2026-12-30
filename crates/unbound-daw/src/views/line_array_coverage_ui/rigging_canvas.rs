use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::line_array_coverage_ui::copy::{
    COPY_LOAD_OK, COPY_LOAD_OVERLOAD, COPY_LOAD_SAFETY_TITLE, COPY_METRIC_AIR_LOSS,
    COPY_RIGGING_SECTION_TITLE, COPY_SPLAY_BAR_TITLE, format_coverage_summary,
    format_distance_tick, format_height_tick, format_selected_cabinet,
};
use crate::views::line_array_coverage_ui::state::{
    CoverageLayoutMetrics, LineArrayCoverageViewState, MAX_COVERAGE_CABINETS, MAX_COVERAGE_PROBES,
    MAX_SPLAY_DEG,
};
use crate::views::line_array_coverage_ui::theme_bridge::LineArrayCoverageColors;

pub fn push_rigging_and_coverage_commands(
    state: &LineArrayCoverageViewState,
    layout: &CoverageLayoutMetrics,
    colors: &LineArrayCoverageColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let card = layout.rigging_card_rect;
    let plot = layout.rigging_plot_rect;
    if card.size.x <= 1.0 || card.size.y <= 1.0 {
        return 0;
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [8.0; 4],
        fill: LineArrayCoverageColors::draw2d(colors.card_bg),
        stroke: LineArrayCoverageColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 12.0, card.origin.y + 8.0, 180.0, 16.0),
        COPY_RIGGING_SECTION_TITLE,
        12.0,
        LineArrayCoverageColors::draw2d(colors.text_primary),
    ));

    let cov_summary = format_coverage_summary(state.uniformity_std_dev_db, state.probes.len());
    cmds.push(Draw2dCommand::text(
        Rect::new(
            (card.origin.x + card.size.x - 240.0).max(card.origin.x + 180.0),
            card.origin.y + 9.0,
            228.0,
            15.0,
        ),
        cov_summary,
        10.0,
        LineArrayCoverageColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: LineArrayCoverageColors::draw2d(colors.plot_bg),
        stroke: LineArrayCoverageColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let max_dist_m = state
        .probes
        .iter()
        .map(|p| p.distance_x_m)
        .fold(60.0_f32, f32::max)
        .max(10.0);
    let max_height_m = state.trim_height_m.max(14.0);

    for col in 0..=4usize {
        let frac = (col as f32) / 4.0;
        let gx = plot.origin.x + plot.size.x * frac;
        if col > 0 && col < 4 {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(gx, plot.origin.y + 2.0),
                end: Vec2::new(gx, plot.origin.y + plot.size.y - 18.0),
                color: LineArrayCoverageColors::draw2d(colors.grid_minor),
                width: 1.0,
                opacity: 0.5,
            });
        }
        cmds.push(Draw2dCommand::text(
            Rect::new(
                (gx - 18.0).clamp(
                    plot.origin.x + 2.0,
                    (plot.origin.x + plot.size.x - 42.0).max(plot.origin.x + 2.0),
                ),
                plot.origin.y + plot.size.y - 15.0,
                40.0,
                13.0,
            ),
            format_distance_tick(max_dist_m * frac),
            9.0,
            LineArrayCoverageColors::draw2d(colors.text_secondary),
        ));
    }

    for row in 0..=3usize {
        let frac = (row as f32) / 3.0;
        let gy = plot.origin.y + 12.0 + (plot.size.y - 32.0) * (1.0 - frac);
        if row > 0 && row < 3 {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(plot.origin.x + 2.0, gy),
                end: Vec2::new(plot.origin.x + plot.size.x - 2.0, gy),
                color: LineArrayCoverageColors::draw2d(colors.grid_minor),
                width: 1.0,
                opacity: 0.45,
            });
        }
        cmds.push(Draw2dCommand::text(
            Rect::new(plot.origin.x + 6.0, gy - 11.0, 42.0, 12.0),
            format_height_tick(max_height_m * frac),
            9.0,
            LineArrayCoverageColors::draw2d(colors.text_secondary),
        ));
    }

    let array_anchor_x = plot.origin.x + 48.0;
    let floor_y = plot.origin.y + plot.size.y - 20.0;
    let top_y = plot.origin.y + 14.0;
    let usable_h = (floor_y - top_y).max(20.0);
    let usable_w = (plot.origin.x + plot.size.x - array_anchor_x - 14.0).max(20.0);

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(array_anchor_x - 8.0, top_y),
        end: Vec2::new(array_anchor_x + 14.0, top_y),
        color: LineArrayCoverageColors::draw2d(colors.border_strong),
        width: 2.5,
        opacity: 1.0,
    });

    for cab in state.cabinets.iter().take(MAX_COVERAGE_CABINETS) {
        let is_selected = state.selected_cabinet == Some(cab.index);
        let cx = array_anchor_x + cab.pos_x_m * 3.0;
        let cy = floor_y - (cab.pos_z_m.clamp(0.0, max_height_m) / max_height_m) * usable_h;
        let cab_rect = Rect::new(cx - 5.0, cy - 3.0, 12.0, 6.0);
        let fill = if is_selected {
            colors.accent_primary
        } else {
            colors.panel_bg
        };
        let stroke = if is_selected {
            colors.focus_ring
        } else {
            colors.border_strong
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: cab_rect,
            radii: [1.5; 4],
            fill: LineArrayCoverageColors::draw2d(fill),
            stroke: LineArrayCoverageColors::draw2d(stroke),
            stroke_width: if is_selected { 1.4 } else { 0.8 },
            opacity: 1.0,
        });
    }

    let probe_limit = state.probes.len().min(MAX_COVERAGE_PROBES);
    if probe_limit > 0 {
        let bar_w = (usable_w / (probe_limit as f32)).clamp(2.0, 12.0);
        let mut pts_1k = Vec::with_capacity(probe_limit);
        let mut pts_8k = Vec::with_capacity(probe_limit);
        for probe in state.probes.iter().take(probe_limit) {
            let x_frac = (probe.distance_x_m / max_dist_m).clamp(0.0, 1.0);
            let px = array_anchor_x + x_frac * usable_w;
            let norm_1k = ((probe.spl_1khz_db - 75.0) / 40.0).clamp(0.05, 1.0);
            let norm_8k = ((probe.spl_8khz_db - 75.0) / 40.0).clamp(0.05, 1.0);
            let py_1k = floor_y - norm_1k * usable_h * 0.78;
            let py_8k = floor_y - norm_8k * usable_h * 0.78;

            let heat_h = (norm_1k * 16.0).max(4.0);
            let heat_color = colors.spl_heat_color(probe.spl_1khz_db);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(px - bar_w * 0.5, floor_y - heat_h, bar_w, heat_h),
                radii: [1.0; 4],
                fill: LineArrayCoverageColors::draw2d(heat_color),
                stroke: LineArrayCoverageColors::transparent(),
                stroke_width: 0.0,
                opacity: 0.78,
            });
            pts_1k.push(Vec2::new(px, py_1k));
            pts_8k.push(Vec2::new(px, py_8k));
        }

        cmds.push(Draw2dCommand::Polyline {
            points: pts_1k,
            color: LineArrayCoverageColors::draw2d(colors.curve_1khz),
            width: 2.0,
            closed: false,
            opacity: 0.96,
        });
        cmds.push(Draw2dCommand::Polyline {
            points: pts_8k,
            color: LineArrayCoverageColors::draw2d(colors.curve_8khz),
            width: 1.5,
            closed: false,
            opacity: 0.85,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                (plot.origin.x + plot.size.x - 108.0).max(plot.origin.x + 56.0),
                plot.origin.y + 8.0,
                98.0,
                14.0,
            ),
            COPY_METRIC_AIR_LOSS,
            9.0,
            LineArrayCoverageColors::draw2d(colors.curve_8khz),
        ));
    }

    let strip = layout.splay_strip_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: strip,
        radii: [5.0; 4],
        fill: LineArrayCoverageColors::draw2d(colors.panel_bg),
        stroke: LineArrayCoverageColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(strip.origin.x + 8.0, strip.origin.y + 4.0, 120.0, 14.0),
        COPY_SPLAY_BAR_TITLE,
        10.0,
        LineArrayCoverageColors::draw2d(colors.text_primary),
    ));

    if let Some(sel_idx) = state.selected_cabinet
        && let Some(sel_cab) = state.cabinets.iter().find(|c| c.index == sel_idx)
    {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                (strip.origin.x + strip.size.x - 210.0).max(strip.origin.x + 120.0),
                strip.origin.y + 4.0,
                200.0,
                14.0,
            ),
            format_selected_cabinet(
                sel_cab.index,
                sel_cab.splay_deg,
                sel_cab.cumulative_tilt_deg,
            ),
            9.5,
            LineArrayCoverageColors::draw2d(colors.accent_primary),
        ));
    }

    let cab_count = state.cabinets.len().min(MAX_COVERAGE_CABINETS);
    if cab_count > 0 {
        let slot_w = ((strip.size.x - 16.0).max(16.0)) / (cab_count as f32);
        let max_bar_h = (strip.size.y - 26.0).max(10.0);
        for (idx, cab) in state.cabinets.iter().take(cab_count).enumerate() {
            let norm = (cab.splay_deg / MAX_SPLAY_DEG).clamp(0.08, 1.0);
            let bh = norm * max_bar_h;
            let bx = strip.origin.x + 8.0 + (idx as f32) * slot_w + 1.5;
            let by = strip.origin.y + strip.size.y - 6.0 - bh;
            let is_selected = state.selected_cabinet == Some(cab.index);
            let fill = if is_selected {
                colors.accent_primary
            } else {
                colors.status_success
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(bx, by, (slot_w - 3.0).max(2.0), bh),
                radii: [1.5; 4],
                fill: LineArrayCoverageColors::draw2d(fill),
                stroke: LineArrayCoverageColors::transparent(),
                stroke_width: 0.0,
                opacity: if is_selected { 1.0 } else { 0.8 },
            });
        }
    }

    let load = layout.load_bar_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: load,
        radii: [5.0; 4],
        fill: LineArrayCoverageColors::draw2d(colors.lcd_bg),
        stroke: LineArrayCoverageColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(load.origin.x + 8.0, load.origin.y + 7.0, 100.0, 14.0),
        COPY_LOAD_SAFETY_TITLE,
        10.0,
        LineArrayCoverageColors::draw2d(colors.text_primary),
    ));

    let track_x = load.origin.x + 112.0;
    let track_w = (load.size.x - 224.0).max(24.0);
    let track_y = load.origin.y + 10.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(track_x, track_y, track_w, 8.0),
        radii: [4.0; 4],
        fill: LineArrayCoverageColors::draw2d(colors.meter_track),
        stroke: LineArrayCoverageColors::transparent(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    let fill_ratio = (state.safety_factor / 10.0).clamp(0.05, 1.0);
    let status_color = colors.load_status_color(state.load_compliant);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(track_x, track_y, track_w * fill_ratio, 8.0),
        radii: [4.0; 4],
        fill: LineArrayCoverageColors::draw2d(status_color),
        stroke: LineArrayCoverageColors::transparent(),
        stroke_width: 0.0,
        opacity: 0.95,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            (load.origin.x + load.size.x - 102.0).max(track_x + track_w + 6.0),
            load.origin.y + 7.0,
            96.0,
            14.0,
        ),
        if state.load_compliant {
            COPY_LOAD_OK
        } else {
            COPY_LOAD_OVERLOAD
        },
        10.0,
        LineArrayCoverageColors::draw2d(status_color),
    ));

    cmds.len().saturating_sub(start_len)
}
