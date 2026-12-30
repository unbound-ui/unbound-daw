use core::f32::consts::{FRAC_PI_2, TAU};

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::loudness_radar_canvas_ui::copy::{
    COPY_RADAR_CENTER_TITLE, COPY_RADAR_LEGEND_COMFORT, COPY_RADAR_LEGEND_OVERLOAD,
    COPY_RADAR_LEGEND_TARGET, COPY_RADAR_PANEL_SUBTITLE, COPY_RADAR_PANEL_TITLE,
    COPY_RADAR_SWEEP_NOTE, format_lufs_readout, format_scale_lufs_tick,
};
use crate::views::loudness_radar_canvas_ui::state::{
    LoudnessRadarCanvasLayout, LoudnessRadarCanvasState, RADAR_CANVAS_MAX_PRIMITIVES,
    normalize_lufs,
};
use crate::views::loudness_radar_canvas_ui::theme_bridge::LoudnessRadarColors;

#[must_use]
pub fn push_radar_canvas_commands(
    state: &LoudnessRadarCanvasState,
    layout: &LoudnessRadarCanvasLayout,
    colors: &LoudnessRadarColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let panel = layout.radar_panel_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: LoudnessRadarColors::draw2d(colors.panel_bg),
        stroke: LoudnessRadarColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 14.0, panel.origin.y + 10.0, 200.0, 18.0),
        COPY_RADAR_PANEL_TITLE,
        13.0,
        LoudnessRadarColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            panel.origin.x + 14.0,
            panel.origin.y + 28.0,
            panel.size.x - 28.0,
            14.0,
        ),
        COPY_RADAR_PANEL_SUBTITLE,
        9.5,
        LoudnessRadarColors::draw2d(colors.text_secondary),
    ));

    let dial_top = panel.origin.y + 50.0;
    let dial_bottom = panel.origin.y + panel.size.y - 44.0;
    let dial_h = (dial_bottom - dial_top).max(180.0);
    let dial_w = (panel.size.x - 28.0).max(180.0);
    let outer_r = (dial_w.min(dial_h) * 0.46).max(70.0);
    let inner_r = outer_r * 0.30;
    let center = Vec2::new(panel.origin.x + panel.size.x * 0.5, dial_top + dial_h * 0.5);

    cmds.push(Draw2dCommand::Circle {
        center,
        radius: outer_r + 8.0,
        fill: LoudnessRadarColors::draw2d(colors.plot_bg),
        stroke: LoudnessRadarColors::draw2d(colors.border_strong),
        stroke_width: 1.4,
        opacity: 1.0,
    });

    let target = state.readout.target_lufs;
    let band = state.readout.comfort_band_half_lu;
    let band_outer_r = lufs_to_radius(target + band, inner_r, outer_r);
    let band_inner_r = lufs_to_radius(target - band, inner_r, outer_r);

    cmds.push(Draw2dCommand::Circle {
        center,
        radius: band_outer_r,
        fill: LoudnessRadarColors::draw2d(colors.accent_soft),
        stroke: LoudnessRadarColors::draw2d(colors.radar_comfort),
        stroke_width: 0.9,
        opacity: 0.34,
    });
    cmds.push(Draw2dCommand::Circle {
        center,
        radius: band_inner_r,
        fill: LoudnessRadarColors::draw2d(colors.plot_bg),
        stroke: LoudnessRadarColors::draw2d(colors.border_subtle),
        stroke_width: 0.8,
        opacity: 0.88,
    });

    let grid_levels = [-42.0_f32, -36.0, -30.0, -24.0, -18.0, -12.0];
    for level in grid_levels {
        let r = lufs_to_radius(level, inner_r, outer_r);
        cmds.push(Draw2dCommand::Circle {
            center,
            radius: r,
            fill: LoudnessRadarColors::draw2d(colors.plot_bg),
            stroke: LoudnessRadarColors::draw2d(colors.grid_minor),
            stroke_width: 0.8,
            opacity: 0.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center,
            radius: r,
            fill: LoudnessRadarColors::draw2d(colors.canvas_bg),
            stroke: LoudnessRadarColors::draw2d(colors.grid_major),
            stroke_width: 0.7,
            opacity: 0.32,
        });
    }

    for spoke in 0..12 {
        let theta = -FRAC_PI_2 + spoke as f32 * (TAU / 12.0);
        let cos_t = theta.cos();
        let sin_t = theta.sin();
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(center.x + cos_t * inner_r, center.y + sin_t * inner_r),
            end: Vec2::new(center.x + cos_t * outer_r, center.y + sin_t * outer_r),
            color: LoudnessRadarColors::draw2d(colors.grid_minor),
            width: if spoke % 3 == 0 { 1.1 } else { 0.7 },
            opacity: if spoke % 3 == 0 { 0.65 } else { 0.38 },
        });
    }

    let slice_count = state.radar_slices.len();
    if slice_count > 0 {
        let step_angle = TAU / slice_count as f32;
        let head = state.sweep_head_index % slice_count;
        for (idx, slice) in state.radar_slices.iter().enumerate() {
            let age = (head + slice_count - idx) % slice_count;
            let decay = 1.0 - (age as f32 / slice_count as f32) * 0.72;
            let theta = -FRAC_PI_2 + idx as f32 * step_angle;
            let cos_t = theta.cos();
            let sin_t = theta.sin();

            let r_short = lufs_to_radius(slice.short_term_lufs, inner_r, outer_r);
            let bar_color = if slice.exceeded_target {
                colors.radar_overload
            } else if slice.short_term_lufs > target + band * 0.5 {
                colors.radar_warn
            } else if slice.short_term_lufs >= target - band {
                colors.radar_comfort
            } else {
                colors.radar_safe
            };

            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(
                    center.x + cos_t * (inner_r + 2.0),
                    center.y + sin_t * (inner_r + 2.0),
                ),
                end: Vec2::new(center.x + cos_t * r_short, center.y + sin_t * r_short),
                color: LoudnessRadarColors::draw2d(bar_color),
                width: 3.4,
                opacity: decay.clamp(0.24, 0.96),
            });

            if slice.exceeded_target {
                let next_theta = theta + step_angle;
                let rim_r = outer_r + 4.5;
                cmds.push(Draw2dCommand::Line {
                    start: Vec2::new(center.x + cos_t * rim_r, center.y + sin_t * rim_r),
                    end: Vec2::new(
                        center.x + next_theta.cos() * rim_r,
                        center.y + next_theta.sin() * rim_r,
                    ),
                    color: LoudnessRadarColors::draw2d(colors.radar_overload),
                    width: 3.2,
                    opacity: 0.95,
                });
            }

            if idx % 2 == 0 {
                let r_mom = lufs_to_radius(slice.momentary_lufs, inner_r, outer_r);
                cmds.push(Draw2dCommand::Circle {
                    center: Vec2::new(center.x + cos_t * r_mom, center.y + sin_t * r_mom),
                    radius: 1.8,
                    fill: LoudnessRadarColors::draw2d(if slice.exceeded_target {
                        colors.radar_overload
                    } else {
                        colors.curve_momentary
                    }),
                    stroke: LoudnessRadarColors::draw2d(colors.plot_bg),
                    stroke_width: 0.0,
                    opacity: decay.clamp(0.3, 0.95),
                });
            }
        }

        let needle_theta = -FRAC_PI_2 + head as f32 * step_angle;
        let tip = Vec2::new(
            center.x + needle_theta.cos() * (outer_r + 2.0),
            center.y + needle_theta.sin() * (outer_r + 2.0),
        );
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(
                center.x + needle_theta.cos() * inner_r,
                center.y + needle_theta.sin() * inner_r,
            ),
            end: tip,
            color: LoudnessRadarColors::draw2d(colors.radar_needle),
            width: 2.2,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: tip,
            radius: 3.8,
            fill: LoudnessRadarColors::draw2d(colors.radar_needle),
            stroke: LoudnessRadarColors::draw2d(colors.plot_bg),
            stroke_width: 1.0,
            opacity: 1.0,
        });
    }

    let target_r = lufs_to_radius(target, inner_r, outer_r);
    draw_ring_polyline(
        cmds,
        center,
        target_r,
        36,
        colors.target_baseline,
        1.8,
        0.92,
    );

    let tick_labels = [-42.0_f32, -30.0, -18.0, -12.0];
    for level in tick_labels {
        let r = lufs_to_radius(level, inner_r, outer_r);
        cmds.push(Draw2dCommand::text(
            Rect::new(center.x + 4.0, center.y - r - 6.0, 32.0, 12.0),
            format_scale_lufs_tick(level),
            9.0,
            LoudnessRadarColors::draw2d(colors.scale_text),
        ));
    }

    cmds.push(Draw2dCommand::Circle {
        center,
        radius: inner_r,
        fill: LoudnessRadarColors::draw2d(colors.lcd_bg),
        stroke: LoudnessRadarColors::draw2d(if state.readout.loudness_over_latched {
            colors.status_error
        } else {
            colors.lcd_border
        }),
        stroke_width: 1.6,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            center.x - inner_r + 6.0,
            center.y - 18.0,
            inner_r * 2.0 - 12.0,
            14.0,
        ),
        COPY_RADAR_CENTER_TITLE,
        9.5,
        LoudnessRadarColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            center.x - inner_r + 4.0,
            center.y - 1.0,
            inner_r * 2.0 - 8.0,
            20.0,
        ),
        format_lufs_readout(state.readout.integrated_lufs),
        12.5,
        LoudnessRadarColors::draw2d(if state.readout.loudness_over_latched {
            colors.status_error
        } else {
            colors.lcd_digits
        }),
    ));

    let legend_y = panel.origin.y + panel.size.y - 26.0;
    let mut lx = panel.origin.x + 14.0;
    let legend_items = [
        (colors.radar_comfort, COPY_RADAR_LEGEND_COMFORT),
        (colors.target_baseline, COPY_RADAR_LEGEND_TARGET),
        (colors.radar_overload, COPY_RADAR_LEGEND_OVERLOAD),
    ];
    for (dot_color, label) in legend_items {
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(lx + 4.0, legend_y + 6.0),
            radius: 4.0,
            fill: LoudnessRadarColors::draw2d(dot_color),
            stroke: LoudnessRadarColors::draw2d(colors.border_subtle),
            stroke_width: 0.6,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(lx + 12.0, legend_y, 76.0, 14.0),
            label,
            9.5,
            LoudnessRadarColors::draw2d(colors.text_secondary),
        ));
        lx += 92.0;
    }
    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + panel.size.x - 108.0, legend_y, 96.0, 14.0),
        COPY_RADAR_SWEEP_NOTE,
        9.0,
        LoudnessRadarColors::draw2d(colors.scale_text),
    ));

    let used = cmds.len().saturating_sub(start_len);
    if used > RADAR_CANVAS_MAX_PRIMITIVES {
        cmds.truncate(start_len + RADAR_CANVAS_MAX_PRIMITIVES);
        RADAR_CANVAS_MAX_PRIMITIVES
    } else {
        used
    }
}

fn draw_ring_polyline(
    cmds: &mut Vec<Draw2dCommand>,
    center: Vec2,
    radius: f32,
    segments: usize,
    color: crate::views::studio_theme::palette::Rgba8,
    width: f32,
    opacity: f32,
) {
    let step = TAU / segments as f32;
    for i in 0..segments {
        let a0 = -FRAC_PI_2 + i as f32 * step;
        let a1 = a0 + step;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(center.x + a0.cos() * radius, center.y + a0.sin() * radius),
            end: Vec2::new(center.x + a1.cos() * radius, center.y + a1.sin() * radius),
            color: LoudnessRadarColors::draw2d(color),
            width,
            opacity,
        });
    }
}

#[must_use]
fn lufs_to_radius(lufs: f32, inner_r: f32, outer_r: f32) -> f32 {
    let norm = normalize_lufs(lufs);
    inner_r + norm * (outer_r - inner_r)
}
