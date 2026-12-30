use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::line_array_coverage_ui::copy::{
    COPY_ANGLE_FRONT, COPY_ANGLE_LEFT, COPY_ANGLE_REAR, COPY_ANGLE_RIGHT, COPY_FRONT_LOBE_LABEL,
    COPY_POLAR_SECTION_TITLE, COPY_REAR_CANCEL_LABEL, format_db_ring, format_polar_summary,
};
use crate::views::line_array_coverage_ui::state::{
    CoverageLayoutMetrics, LineArrayCoverageViewState, POLAR_BIN_COUNT,
};
use crate::views::line_array_coverage_ui::theme_bridge::LineArrayCoverageColors;

pub fn push_polar_canvas_commands(
    state: &LineArrayCoverageViewState,
    layout: &CoverageLayoutMetrics,
    colors: &LineArrayCoverageColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let card = layout.polar_card_rect;
    let plot = layout.polar_plot_rect;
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
        Rect::new(card.origin.x + 12.0, card.origin.y + 8.0, 170.0, 16.0),
        COPY_POLAR_SECTION_TITLE,
        12.0,
        LineArrayCoverageColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: LineArrayCoverageColors::draw2d(colors.plot_bg),
        stroke: LineArrayCoverageColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let center_x = plot.origin.x + plot.size.x * 0.5;
    let center_y = plot.origin.y + plot.size.y * 0.5;
    let max_radius = (plot.size.x.min(plot.size.y) * 0.37).max(16.0);

    let ring_levels = [0.0_f32, -6.0, -12.0, -18.0, -24.0];
    for (idx, &db_level) in ring_levels.iter().enumerate() {
        let ratio = ((db_level + 24.0) / 24.0).clamp(0.16, 1.0);
        let radius = max_radius * ratio;
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(center_x, center_y),
            radius,
            fill: LineArrayCoverageColors::transparent(),
            stroke: LineArrayCoverageColors::draw2d(if idx == 0 {
                colors.grid_major
            } else {
                colors.grid_minor
            }),
            stroke_width: if idx == 0 { 1.2 } else { 0.8 },
            opacity: if idx == 0 { 0.9 } else { 0.55 },
        });
        if idx == 1 || idx == 2 {
            cmds.push(Draw2dCommand::text(
                Rect::new(center_x + 4.0, center_y - radius + 2.0, 46.0, 12.0),
                format_db_ring(db_level),
                8.5,
                LineArrayCoverageColors::draw2d(colors.text_secondary),
            ));
        }
    }

    for spoke in 0..8usize {
        let angle_rad = (spoke as f32) * (std::f32::consts::PI / 4.0);
        let ex = center_x + angle_rad.sin() * max_radius;
        let ey = center_y - angle_rad.cos() * max_radius;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(center_x, center_y),
            end: Vec2::new(ex, ey),
            color: LineArrayCoverageColors::draw2d(colors.grid_minor),
            width: if spoke % 2 == 0 { 1.0 } else { 0.7 },
            opacity: if spoke % 2 == 0 { 0.7 } else { 0.4 },
        });
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(center_x - 24.0, center_y - max_radius - 16.0, 52.0, 13.0),
        COPY_ANGLE_FRONT,
        9.0,
        LineArrayCoverageColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(center_x + max_radius + 4.0, center_y - 6.0, 50.0, 13.0),
        COPY_ANGLE_RIGHT,
        9.0,
        LineArrayCoverageColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(center_x - 28.0, center_y + max_radius + 4.0, 62.0, 13.0),
        COPY_ANGLE_REAR,
        9.0,
        LineArrayCoverageColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(center_x - max_radius - 52.0, center_y - 6.0, 50.0, 13.0),
        COPY_ANGLE_LEFT,
        9.0,
        LineArrayCoverageColors::draw2d(colors.text_secondary),
    ));

    let bin_limit = state.polar_bins.len().min(POLAR_BIN_COUNT);
    if bin_limit >= 3 {
        let mut pts = Vec::with_capacity(bin_limit);
        for (idx, bin) in state.polar_bins.iter().take(bin_limit).enumerate() {
            let rad = bin.azimuth_deg.to_radians();
            let norm = ((bin.spl_rel_db + 24.0) / 24.0).clamp(0.08, 1.0);
            let r = max_radius * norm;
            let px = center_x + rad.sin() * r;
            let py = center_y - rad.cos() * r;
            pts.push(Vec2::new(px, py));

            if idx % 6 == 0 {
                let marker_color = if !(90.0..=270.0).contains(&bin.azimuth_deg) {
                    colors.polar_main_lobe
                } else {
                    colors.polar_rear_ref
                };
                cmds.push(Draw2dCommand::Circle {
                    center: Vec2::new(px, py),
                    radius: 2.6,
                    fill: LineArrayCoverageColors::draw2d(marker_color),
                    stroke: LineArrayCoverageColors::transparent(),
                    stroke_width: 0.0,
                    opacity: 0.95,
                });
            }
        }
        cmds.push(Draw2dCommand::Polyline {
            points: pts,
            color: LineArrayCoverageColors::draw2d(colors.polar_main_lobe),
            width: 2.0,
            closed: true,
            opacity: 0.95,
        });
    }

    let footer_y = plot.origin.y + plot.size.y + 6.0;
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(card.origin.x + 18.0, footer_y + 7.0),
        radius: 3.5,
        fill: LineArrayCoverageColors::draw2d(colors.polar_main_lobe),
        stroke: LineArrayCoverageColors::transparent(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 26.0, footer_y, 64.0, 14.0),
        COPY_FRONT_LOBE_LABEL,
        9.5,
        LineArrayCoverageColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(card.origin.x + 96.0, footer_y + 7.0),
        radius: 3.5,
        fill: LineArrayCoverageColors::draw2d(colors.polar_rear_ref),
        stroke: LineArrayCoverageColors::transparent(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 104.0, footer_y, 82.0, 14.0),
        COPY_REAR_CANCEL_LABEL,
        9.5,
        LineArrayCoverageColors::draw2d(colors.text_secondary),
    ));

    let summary = format_polar_summary(state.front_to_back_ratio_db, state.polar_bins.len());
    cmds.push(Draw2dCommand::text(
        Rect::new(
            (card.origin.x + card.size.x - 162.0).max(card.origin.x + 12.0),
            card.origin.y + 9.0,
            150.0,
            14.0,
        ),
        summary,
        9.5,
        LineArrayCoverageColors::draw2d(colors.text_secondary),
    ));

    cmds.len().saturating_sub(start_len)
}
