use std::f32::consts::FRAC_PI_2;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::line_array_coverage_ui::copy::{
    COPY_ANGLE_FRONT, COPY_ANGLE_LEFT, COPY_ANGLE_REAR, COPY_ANGLE_RIGHT, COPY_FRONT_LOBE,
    COPY_METRIC_FBR, COPY_POLAR_TITLE, COPY_REAR_REJECTION,
};
use crate::views::line_array_coverage_ui::state::{
    LineArrayCoverageViewState, MAX_DISPLAY_POLAR_BINS,
};
use crate::views::line_array_coverage_ui::theme_bridge::LineArrayCoverageColors;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PolarCanvasLayout {
    pub panel_rect: Rect,
    pub plot_rect: Rect,
    pub center: Vec2,
    pub radius: f32,
}

impl PolarCanvasLayout {
    #[must_use]
    pub fn compute(panel_rect: Rect) -> Self {
        let pad = 12.0;
        let title_h = 26.0;
        let footer_h = 34.0;
        let plot_y = panel_rect.origin.y + title_h + 4.0;
        let plot_w = (panel_rect.size.x - pad * 2.0).max(80.0);
        let plot_h = (panel_rect.size.y - title_h - footer_h - pad * 2.0).max(80.0);
        let plot_rect = Rect::new(panel_rect.origin.x + pad, plot_y, plot_w, plot_h);
        let center = Vec2::new(
            plot_rect.origin.x + plot_rect.size.x * 0.5,
            plot_rect.origin.y + plot_rect.size.y * 0.5,
        );
        let radius = (plot_rect.size.x.min(plot_rect.size.y) * 0.39).max(24.0);
        Self {
            panel_rect,
            plot_rect,
            center,
            radius,
        }
    }
}

#[must_use]
fn polar_point(center: Vec2, radius: f32, azimuth_deg: f32, spl_rel_db: f32) -> Vec2 {
    let norm = ((spl_rel_db + 36.0) / 36.0).clamp(0.05, 1.0);
    let r = radius * norm;
    let theta = azimuth_deg.to_radians() - FRAC_PI_2;
    Vec2::new(center.x + r * theta.cos(), center.y + r * theta.sin())
}

pub fn push_polar_canvas(
    cmds: &mut Vec<Draw2dCommand>,
    layout: PolarCanvasLayout,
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
            pr.size.x - 24.0,
            18.0,
        ),
        COPY_POLAR_TITLE,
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

    let ring_scales = [0.25f32, 0.5, 0.75, 1.0];
    for scale in ring_scales {
        cmds.push(Draw2dCommand::Circle {
            center: layout.center,
            radius: layout.radius * scale,
            fill: LineArrayCoverageColors::transparent(),
            stroke: LineArrayCoverageColors::draw2d(if scale >= 0.99 {
                colors.grid_major
            } else {
                colors.grid_minor
            }),
            stroke_width: if scale >= 0.99 { 1.3 } else { 0.9 },
            opacity: 0.7,
        });
    }

    let mut spoke = 0usize;
    while spoke < 8 {
        let theta = (spoke as f32 * 45.0).to_radians() - FRAC_PI_2;
        let end = Vec2::new(
            layout.center.x + layout.radius * theta.cos(),
            layout.center.y + layout.radius * theta.sin(),
        );
        cmds.push(Draw2dCommand::Line {
            start: layout.center,
            end,
            color: LineArrayCoverageColors::draw2d(if spoke % 2 == 0 {
                colors.grid_major
            } else {
                colors.grid_minor
            }),
            width: 0.9,
            opacity: 0.55,
        });
        spoke += 1;
    }

    let bin_count = state.polar_bins.len().min(MAX_DISPLAY_POLAR_BINS);
    if bin_count > 0 {
        let mut lobe_pts = Vec::with_capacity(bin_count);
        for bin in state.polar_bins.iter().take(bin_count) {
            let pt = polar_point(
                layout.center,
                layout.radius,
                bin.azimuth_deg,
                bin.spl_rel_db,
            );
            let is_rear = (150.0..=210.0).contains(&bin.azimuth_deg);
            let dot_color = if is_rear {
                colors.polar_rear
            } else {
                colors.polar_stroke
            };
            cmds.push(Draw2dCommand::Circle {
                center: pt,
                radius: 2.0,
                fill: LineArrayCoverageColors::draw2d(dot_color),
                stroke: LineArrayCoverageColors::transparent(),
                stroke_width: 0.0,
                opacity: 0.92,
            });
            lobe_pts.push(pt);
        }

        if lobe_pts.len() >= 3 {
            cmds.push(Draw2dCommand::Polyline {
                points: lobe_pts,
                color: LineArrayCoverageColors::draw2d(colors.polar_stroke),
                width: 2.0,
                closed: true,
            });
        }
    }

    let label_offset = layout.radius + 12.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.center.x - 28.0,
            layout.center.y - label_offset - 8.0,
            56.0,
            14.0,
        ),
        COPY_ANGLE_FRONT,
        9.5,
        LineArrayCoverageColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.center.x + label_offset - 4.0,
            layout.center.y - 7.0,
            48.0,
            14.0,
        ),
        COPY_ANGLE_RIGHT,
        9.5,
        LineArrayCoverageColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.center.x - 28.0,
            layout.center.y + label_offset - 4.0,
            56.0,
            14.0,
        ),
        COPY_ANGLE_REAR,
        9.5,
        LineArrayCoverageColors::draw2d(colors.polar_rear),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.center.x - label_offset - 44.0,
            layout.center.y - 7.0,
            48.0,
            14.0,
        ),
        COPY_ANGLE_LEFT,
        9.5,
        LineArrayCoverageColors::draw2d(colors.text_secondary),
    ));

    let footer_y = plot.origin.y + plot.size.y + 8.0;
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(pr.origin.x + 18.0, footer_y + 7.0),
        radius: 4.0,
        fill: LineArrayCoverageColors::draw2d(colors.polar_stroke),
        stroke: LineArrayCoverageColors::transparent(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(pr.origin.x + 26.0, footer_y, 64.0, 14.0),
        COPY_FRONT_LOBE,
        10.0,
        LineArrayCoverageColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(pr.origin.x + 98.0, footer_y + 7.0),
        radius: 4.0,
        fill: LineArrayCoverageColors::draw2d(colors.polar_rear),
        stroke: LineArrayCoverageColors::transparent(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(pr.origin.x + 106.0, footer_y, 82.0, 14.0),
        COPY_REAR_REJECTION,
        10.0,
        LineArrayCoverageColors::draw2d(colors.text_primary),
    ));

    let fbr_label = format!("{COPY_METRIC_FBR} {:.1} dB", state.front_to_back_ratio_db);
    cmds.push(Draw2dCommand::text(
        Rect::new(pr.origin.x + pr.size.x - 104.0, footer_y, 94.0, 14.0),
        &fbr_label,
        10.0,
        LineArrayCoverageColors::draw2d(colors.accent_primary),
    ));

    cmds.len().saturating_sub(start_len)
}
