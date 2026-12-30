use std::f32::consts::TAU;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::euclidean_polyrhythm_wheel_ui::copy::{
    COPY_HEADER_SUBTITLE, COPY_HEADER_TITLE, COPY_HINT_FOOTER, COPY_LBL_ACTIVE_PULSES,
    COPY_LBL_PLAYHEAD, COPY_LBL_VARIATION, COPY_LEGEND_ACTIVE, COPY_LEGEND_OFFSET,
    COPY_LEGEND_PROB, COPY_STATUS_PLAYING, COPY_STATUS_STOPPED, variation_slot_label,
};
use crate::views::euclidean_polyrhythm_wheel_ui::geometry::{
    WheelLayout, polar_point, step_angle_rad,
};
use crate::views::euclidean_polyrhythm_wheel_ui::lane_strip::render_lane_strip;
use crate::views::euclidean_polyrhythm_wheel_ui::theme_adapter::{WheelThemeColors, blend_rgba8};
use crate::views::euclidean_polyrhythm_wheel_ui::{
    EUCLIDEAN_POLYRHYTHM_WHEEL_MAX_PRIMITIVES, EuclideanWheelProps, MAX_WHEEL_LANES,
};
use crate::views::studio_theme::ssot::StudioThemeTokens;

#[must_use]
pub fn render_euclidean_wheel_canvas(
    props: &EuclideanWheelProps,
    tokens: &StudioThemeTokens,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let layout = WheelLayout::compute(width, height);
    let colors = WheelThemeColors::from_tokens(tokens);
    let mut cmds = Vec::with_capacity(EUCLIDEAN_POLYRHYTHM_WHEEL_MAX_PRIMITIVES.min(1280));

    render_header(props, &colors, &layout, &mut cmds);
    render_wheel_panel(props, &colors, &layout, &mut cmds);
    render_lane_strip(props, &colors, &layout, &mut cmds);
    render_footer(&colors, &layout, &mut cmds);

    if cmds.len() > EUCLIDEAN_POLYRHYTHM_WHEEL_MAX_PRIMITIVES {
        cmds.truncate(EUCLIDEAN_POLYRHYTHM_WHEEL_MAX_PRIMITIVES);
    }
    cmds
}

fn render_header(
    props: &EuclideanWheelProps,
    colors: &WheelThemeColors,
    layout: &WheelLayout,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let hdr = layout.header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: hdr,
        radii: [8.0; 4],
        fill: WheelThemeColors::draw2d(colors.card_bg),
        stroke: WheelThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(hdr.origin.x + 14.0, hdr.origin.y + 9.0, 260.0, 24.0),
        COPY_HEADER_TITLE,
        16.0,
        WheelThemeColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(hdr.origin.x + 14.0, hdr.origin.y + 34.0, 360.0, 18.0),
        COPY_HEADER_SUBTITLE,
        11.0,
        WheelThemeColors::draw2d(colors.text_secondary),
    ));

    let slots_left = layout.variation_slot_rects[0].origin.x;
    let lcd_w = 248.0_f32;
    let lcd_x = slots_left - lcd_w - 72.0;
    if lcd_x > hdr.origin.x + 320.0 {
        let lcd_rect = Rect::new(lcd_x, hdr.origin.y + 11.0, lcd_w, 40.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: lcd_rect,
            radii: [6.0; 4],
            fill: WheelThemeColors::draw2d(colors.lcd_bg),
            stroke: WheelThemeColors::draw2d(colors.lcd_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        let status_color = if props.playing {
            colors.status_success
        } else {
            colors.status_warning
        };
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(lcd_rect.origin.x + 14.0, lcd_rect.origin.y + 14.0),
            radius: 4.0,
            fill: WheelThemeColors::draw2d(status_color),
            stroke: WheelThemeColors::draw2d(colors.lcd_bg),
            stroke_width: 0.5,
            opacity: 1.0,
        });
        let status_text = if props.playing {
            COPY_STATUS_PLAYING
        } else {
            COPY_STATUS_STOPPED
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(
                lcd_rect.origin.x + 24.0,
                lcd_rect.origin.y + 5.0,
                lcd_w - 32.0,
                16.0,
            ),
            format!(
                "{} · {:.0} BPM · {}",
                status_text,
                props.bpm.clamp(20.0, 300.0),
                COPY_LBL_PLAYHEAD
            ),
            11.0,
            WheelThemeColors::draw2d(colors.lcd_digits),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                lcd_rect.origin.x + 12.0,
                lcd_rect.origin.y + 21.0,
                lcd_w - 20.0,
                15.0,
            ),
            format!(
                "{} {} · MIDI {}",
                COPY_LBL_ACTIVE_PULSES,
                props.total_active_pulses(),
                props.active_note_count
            ),
            10.0,
            WheelThemeColors::draw2d(colors.lcd_label),
        ));
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(slots_left - 56.0, hdr.origin.y + 22.0, 52.0, 18.0),
        COPY_LBL_VARIATION,
        11.0,
        WheelThemeColors::draw2d(colors.text_secondary),
    ));
    for (idx, rect) in layout.variation_slot_rects.iter().enumerate() {
        let active = (props.variation_slot % 4) as usize == idx;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: *rect,
            radii: [5.0; 4],
            fill: WheelThemeColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.panel_bg
            }),
            stroke: WheelThemeColors::draw2d(if active {
                colors.selection_border
            } else {
                colors.border_strong
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(rect.origin.x + 11.0, rect.origin.y + 7.0, 16.0, 18.0),
            variation_slot_label(idx as u8),
            12.0,
            WheelThemeColors::draw2d(if active {
                colors.text_on_accent
            } else {
                colors.text_secondary
            }),
        ));
    }
}

fn render_wheel_panel(
    props: &EuclideanWheelProps,
    colors: &WheelThemeColors,
    layout: &WheelLayout,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let card = layout.wheel_card_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [10.0; 4],
        fill: WheelThemeColors::draw2d(colors.panel_bg),
        stroke: WheelThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let center = layout.wheel_center;
    cmds.push(Draw2dCommand::Circle {
        center,
        radius: layout.outer_radius + 16.0,
        fill: WheelThemeColors::draw2d(colors.canvas_bg),
        stroke: WheelThemeColors::draw2d(colors.border_strong),
        stroke_width: 1.4,
        opacity: 1.0,
    });

    for tick in 0..12usize {
        let angle = step_angle_rad(tick, 12);
        let p0 = polar_point(center, layout.outer_radius + 10.0, angle);
        let p1 = polar_point(
            center,
            layout.outer_radius + if tick % 3 == 0 { 22.0 } else { 17.0 },
            angle,
        );
        cmds.push(Draw2dCommand::Line {
            start: p0,
            end: p1,
            color: WheelThemeColors::draw2d(if tick % 3 == 0 {
                colors.border_strong
            } else {
                colors.border_subtle
            }),
            width: if tick % 3 == 0 { 1.8 } else { 1.0 },
            opacity: 0.9,
        });
    }

    let cardinal_labels = [("1", 0usize), ("4", 3usize), ("7", 6usize), ("10", 9usize)];
    for (lbl, tick) in cardinal_labels {
        let angle = step_angle_rad(tick, 12);
        let p = polar_point(center, layout.label_radius + 6.0, angle);
        cmds.push(Draw2dCommand::text(
            Rect::new(p.x - 10.0, p.y - 8.0, 22.0, 16.0),
            lbl,
            10.5,
            WheelThemeColors::draw2d(colors.text_secondary),
        ));
    }

    let lane_count = props.lanes.len().min(MAX_WHEEL_LANES);
    for idx in 0..lane_count {
        let lane = &props.lanes[idx];
        let ring = layout.ring_geometry(idx, lane_count);
        let selected = idx == props.selected_lane;
        let base_color = colors.lane_color(idx);
        let ring_color = if selected {
            base_color
        } else {
            colors.grid_minor
        };
        cmds.push(Draw2dCommand::Circle {
            center,
            radius: ring.radius,
            fill: WheelThemeColors::draw2d_alpha(colors.canvas_bg, 0),
            stroke: WheelThemeColors::draw2d(ring_color),
            stroke_width: if selected { 2.0 } else { 1.0 },
            opacity: if lane.muted {
                0.28
            } else if selected {
                0.92
            } else {
                0.55
            },
        });
    }

    for idx in 0..lane_count {
        let lane = &props.lanes[idx];
        let selected = idx == props.selected_lane;
        let ring = layout.ring_geometry(idx, lane_count);
        let base_color = colors.lane_color(idx);
        let pattern = lane.active_pattern();
        let steps = lane.steps.max(1);

        let mut active_points = Vec::with_capacity(lane.pulses);
        for (step, &is_active) in pattern.iter().enumerate() {
            if is_active {
                active_points.push(polar_point(
                    center,
                    ring.radius,
                    step_angle_rad(step, steps),
                ));
            }
        }

        if active_points.len() >= 2 {
            let edge_color = if selected {
                base_color
            } else {
                blend_rgba8(base_color, colors.border_strong, 0.25)
            };
            let edge_opacity = if lane.muted {
                0.18
            } else if selected {
                0.90
            } else {
                0.42
            };
            let edge_width = if selected { 2.0 } else { 1.2 };
            let count = active_points.len();
            for i in 0..count {
                let start = active_points[i];
                let end = active_points[(i + 1) % count];
                cmds.push(Draw2dCommand::Line {
                    start,
                    end,
                    color: WheelThemeColors::draw2d(edge_color),
                    width: edge_width,
                    opacity: edge_opacity,
                });
            }
        }

        let node_max_r = (ring.band_half_width * 0.62).clamp(3.0, 8.5);
        for (step, &is_active) in pattern.iter().enumerate() {
            let angle = step_angle_rad(step, steps);
            let p = polar_point(center, ring.radius, angle);
            let prob = lane.step_probability(step);
            let is_play_step = step == lane.current_step % steps;
            let is_selected_step = selected && step == props.selected_step;

            if is_active {
                let radius = (node_max_r * (0.45 + 0.55 * prob)).max(2.6);
                let fill = if is_play_step && !lane.muted {
                    colors.playhead
                } else {
                    base_color
                };
                let stroke = if is_selected_step {
                    colors.text_primary
                } else {
                    colors.canvas_bg
                };
                let opacity = if lane.muted {
                    0.26
                } else {
                    (0.35 + 0.65 * prob).clamp(0.25, 1.0)
                };
                cmds.push(Draw2dCommand::Circle {
                    center: p,
                    radius,
                    fill: WheelThemeColors::draw2d(fill),
                    stroke: WheelThemeColors::draw2d(stroke),
                    stroke_width: if is_selected_step { 1.8 } else { 0.8 },
                    opacity,
                });
            } else {
                let inactive_r = if selected { 2.3 } else { 1.6 };
                let fill = if is_selected_step {
                    colors.accent_primary
                } else {
                    colors.grid_major
                };
                cmds.push(Draw2dCommand::Circle {
                    center: p,
                    radius: inactive_r,
                    fill: WheelThemeColors::draw2d(fill),
                    stroke: WheelThemeColors::draw2d(colors.canvas_bg),
                    stroke_width: 0.4,
                    opacity: if lane.muted { 0.2 } else { 0.65 },
                });
            }
        }

        if !lane.muted && lane.pulse_hit_flash > 0.12 {
            let hit_p = polar_point(
                center,
                ring.radius,
                step_angle_rad(lane.current_step, steps),
            );
            cmds.push(Draw2dCommand::Circle {
                center: hit_p,
                radius: node_max_r + 3.5 + lane.pulse_hit_flash * 4.0,
                fill: WheelThemeColors::draw2d_alpha(base_color, 0),
                stroke: WheelThemeColors::draw2d(colors.playhead),
                stroke_width: 1.4,
                opacity: (lane.pulse_hit_flash * 0.85).clamp(0.1, 0.9),
            });
        }
    }

    if let Some(selected_lane) = props.lanes.get(props.selected_lane) {
        let handle = layout.rotation_handle_point(
            props.selected_lane,
            lane_count,
            selected_lane.rotation,
            selected_lane.steps,
        );
        cmds.push(Draw2dCommand::Circle {
            center: handle,
            radius: 6.5,
            fill: WheelThemeColors::draw2d(colors.card_bg),
            stroke: WheelThemeColors::draw2d(colors.focus_ring),
            stroke_width: 2.0,
            opacity: 1.0,
        });
    }

    let sweep_angle = -std::f32::consts::FRAC_PI_2 + TAU * props.master_phase.clamp(0.0, 1.0);
    let sweep_start = polar_point(center, layout.inner_radius * 0.72, sweep_angle);
    let sweep_end = polar_point(center, layout.outer_radius + 10.0, sweep_angle);
    cmds.push(Draw2dCommand::Line {
        start: sweep_start,
        end: sweep_end,
        color: WheelThemeColors::draw2d(colors.playhead),
        width: 2.0,
        opacity: 0.92,
    });
    cmds.push(Draw2dCommand::Circle {
        center: sweep_end,
        radius: 3.5,
        fill: WheelThemeColors::draw2d(colors.playhead),
        stroke: WheelThemeColors::draw2d(colors.canvas_bg),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Circle {
        center,
        radius: (layout.inner_radius * 0.70).max(20.0),
        fill: WheelThemeColors::draw2d(colors.lcd_bg),
        stroke: WheelThemeColors::draw2d(colors.lcd_border),
        stroke_width: 1.4,
        opacity: 1.0,
    });
    if let Some(active) = props.active_lane() {
        cmds.push(Draw2dCommand::text(
            Rect::new(center.x - 24.0, center.y - 10.0, 52.0, 20.0),
            format!("{}/{}", active.pulses, active.steps),
            12.0,
            WheelThemeColors::draw2d(colors.lcd_digits),
        ));
    }

    let badge_y = card.origin.y + 10.0;
    let badge_x = card.origin.x + 14.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(badge_x, badge_y, 280.0, 16.0),
        format!(
            "{} · {} · {}",
            COPY_LEGEND_ACTIVE, COPY_LEGEND_PROB, COPY_LEGEND_OFFSET
        ),
        10.0,
        WheelThemeColors::draw2d(colors.text_secondary),
    ));
}

fn render_footer(colors: &WheelThemeColors, layout: &WheelLayout, cmds: &mut Vec<Draw2dCommand>) {
    let ftr = layout.footer_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: ftr,
        radii: [6.0; 4],
        fill: WheelThemeColors::draw2d(colors.card_bg),
        stroke: WheelThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            ftr.origin.x + 14.0,
            ftr.origin.y + 7.0,
            ftr.size.x - 28.0,
            16.0,
        ),
        COPY_HINT_FOOTER,
        10.5,
        WheelThemeColors::draw2d(colors.text_secondary),
    ));
}
