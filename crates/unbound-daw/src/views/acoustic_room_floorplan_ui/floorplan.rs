use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::acoustic_room_floorplan_ui::copy::{
    COPY_DIRECT_LEGEND, COPY_FIRST_ORDER_LEGEND, COPY_HIGHER_ORDER_LEGEND, COPY_LISTENER_LABEL,
    COPY_SOURCE_LABEL, COPY_SUBTITLE_FLOORPLAN, format_meter_tick, format_ray_summary,
};
use crate::views::acoustic_room_floorplan_ui::state::{
    AcousticRoomFloorplanState, FloorplanLayoutMetrics, MAX_EARLY_REFLECTION_RAYS, WallFace,
};
use crate::views::acoustic_room_floorplan_ui::theme_bridge::AcousticFloorplanColors;

pub fn push_floorplan_commands(
    state: &AcousticRoomFloorplanState,
    layout: &FloorplanLayoutMetrics,
    colors: &AcousticFloorplanColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let card = layout.floorplan_card_rect;
    let plot = layout.floorplan_plot_rect;
    if card.size.x <= 1.0 || card.size.y <= 1.0 {
        return 0;
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [8.0; 4],
        fill: AcousticFloorplanColors::draw2d(colors.card_bg),
        stroke: AcousticFloorplanColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 12.0, card.origin.y + 8.0, 260.0, 18.0),
        COPY_SUBTITLE_FLOORPLAN,
        12.0,
        AcousticFloorplanColors::draw2d(colors.text_primary),
    ));

    let summary = format_ray_summary(state.rays.len(), state.placement.listener_yaw_deg);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            (card.origin.x + card.size.x - 220.0).max(card.origin.x + 260.0),
            card.origin.y + 9.0,
            208.0,
            16.0,
        ),
        summary,
        10.0,
        AcousticFloorplanColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: AcousticFloorplanColors::draw2d(colors.plot_bg),
        stroke: AcousticFloorplanColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let plan = layout.room_plan_rect(&state.room);
    if plan.size.x <= 1.0 || plan.size.y <= 1.0 {
        return cmds.len().saturating_sub(start_len);
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: plan,
        radii: [3.0; 4],
        fill: AcousticFloorplanColors::draw2d(colors.panel_bg),
        stroke: AcousticFloorplanColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let grid_cols = 4usize;
    let grid_rows = 4usize;
    for col in 0..=grid_cols {
        let frac = (col as f32) / (grid_cols as f32);
        let gx = plan.origin.x + plan.size.x * frac;
        if col > 0 && col < grid_cols {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(gx, plan.origin.y + 2.0),
                end: Vec2::new(gx, plan.origin.y + plan.size.y - 2.0),
                color: AcousticFloorplanColors::draw2d(colors.grid_minor),
                width: 1.0,
                opacity: 0.55,
            });
        }
        let meter_val = state.room.length_m * f64::from(frac);
        cmds.push(Draw2dCommand::text(
            Rect::new(gx - 18.0, plan.origin.y + plan.size.y + 14.0, 38.0, 14.0),
            format_meter_tick(meter_val),
            9.0,
            AcousticFloorplanColors::draw2d(colors.text_secondary),
        ));
    }

    for row in 0..=grid_rows {
        let frac = (row as f32) / (grid_rows as f32);
        let gy = plan.origin.y + plan.size.y * frac;
        if row > 0 && row < grid_rows {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(plan.origin.x + 2.0, gy),
                end: Vec2::new(plan.origin.x + plan.size.x - 2.0, gy),
                color: AcousticFloorplanColors::draw2d(colors.grid_minor),
                width: 1.0,
                opacity: 0.55,
            });
        }
        let meter_val = state.room.width_m * f64::from(frac);
        cmds.push(Draw2dCommand::text(
            Rect::new(plan.origin.x - 38.0, gy - 6.0, 34.0, 13.0),
            format_meter_tick(meter_val),
            9.0,
            AcousticFloorplanColors::draw2d(colors.text_secondary),
        ));
    }

    push_wall_segments(state, plan, colors, cmds);
    push_reflection_rays(state, layout, colors, cmds);
    push_source_and_listener(state, layout, colors, cmds);
    push_floorplan_legend(plot, colors, cmds);

    cmds.len().saturating_sub(start_len)
}

fn push_wall_segments(
    state: &AcousticRoomFloorplanState,
    plan: Rect,
    colors: &AcousticFloorplanColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let wall_defs = [
        (
            WallFace::Front,
            Vec2::new(plan.origin.x, plan.origin.y),
            Vec2::new(plan.origin.x + plan.size.x, plan.origin.y),
            Rect::new(
                plan.origin.x + plan.size.x * 0.5 - 18.0,
                plan.origin.y - 18.0,
                36.0,
                14.0,
            ),
        ),
        (
            WallFace::Back,
            Vec2::new(plan.origin.x, plan.origin.y + plan.size.y),
            Vec2::new(plan.origin.x + plan.size.x, plan.origin.y + plan.size.y),
            Rect::new(
                plan.origin.x + plan.size.x * 0.5 - 18.0,
                plan.origin.y + plan.size.y + 2.0,
                36.0,
                13.0,
            ),
        ),
        (
            WallFace::Left,
            Vec2::new(plan.origin.x, plan.origin.y),
            Vec2::new(plan.origin.x, plan.origin.y + plan.size.y),
            Rect::new(
                plan.origin.x - 36.0,
                plan.origin.y + plan.size.y * 0.5 - 18.0,
                32.0,
                14.0,
            ),
        ),
        (
            WallFace::Right,
            Vec2::new(plan.origin.x + plan.size.x, plan.origin.y),
            Vec2::new(plan.origin.x + plan.size.x, plan.origin.y + plan.size.y),
            Rect::new(
                plan.origin.x + plan.size.x + 5.0,
                plan.origin.y + plan.size.y * 0.5 - 7.0,
                30.0,
                14.0,
            ),
        ),
    ];

    for (face, start, end, label_rect) in wall_defs {
        let preset = state.room.wall_materials[face.index()];
        let is_selected = state.selected_wall == Some(face);
        let wall_color = if is_selected {
            colors.focus_ring
        } else {
            colors.wall_color_for_absorption(preset.avg_absorption())
        };
        cmds.push(Draw2dCommand::Line {
            start,
            end,
            color: AcousticFloorplanColors::draw2d(wall_color),
            width: if is_selected { 5.0 } else { 3.5 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            label_rect,
            face.label(),
            9.5,
            AcousticFloorplanColors::draw2d(if is_selected {
                colors.text_primary
            } else {
                colors.text_secondary
            }),
        ));
    }
}

fn push_reflection_rays(
    state: &AcousticRoomFloorplanState,
    layout: &FloorplanLayoutMetrics,
    colors: &AcousticFloorplanColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let src = layout.meters_to_screen(
        &state.room,
        state.placement.source_pos_m[0],
        state.placement.source_pos_m[1],
    );
    let lst = layout.meters_to_screen(
        &state.room,
        state.placement.listener_pos_m[0],
        state.placement.listener_pos_m[1],
    );
    let src_v = Vec2::new(src[0], src[1]);
    let lst_v = Vec2::new(lst[0], lst[1]);

    for ray in state.rays.iter().take(MAX_EARLY_REFLECTION_RAYS) {
        let mut pts = Vec::with_capacity(ray.bounce_points_m.len() + 2);
        pts.push(src_v);
        for bp in &ray.bounce_points_m {
            let p = layout.meters_to_screen(&state.room, bp[0], bp[1]);
            pts.push(Vec2::new(p[0], p[1]));
        }
        pts.push(lst_v);

        let (ray_color, stroke_w, base_op) = if ray.order <= 1 {
            (colors.first_order_ray, 1.6, 0.82)
        } else {
            (colors.higher_order_ray, 1.0, 0.36)
        };
        let gain_boost = (ray.gain_linear * 1.8).clamp(0.0, 0.16);
        cmds.push(Draw2dCommand::Polyline {
            points: pts,
            color: AcousticFloorplanColors::draw2d(ray_color),
            width: stroke_w,
            closed: false,
            opacity: (base_op + gain_boost).clamp(0.22, 0.96),
        });

        if ray.order == 1
            && let Some(first_bp) = ray.bounce_points_m.first()
        {
            let p = layout.meters_to_screen(&state.room, first_bp[0], first_bp[1]);
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(p[0], p[1]),
                radius: 3.2,
                fill: AcousticFloorplanColors::draw2d(colors.first_order_ray),
                stroke: AcousticFloorplanColors::draw2d(colors.border_strong),
                stroke_width: 0.9,
                opacity: 0.95,
            });
        }
    }

    cmds.push(Draw2dCommand::Line {
        start: src_v,
        end: lst_v,
        color: AcousticFloorplanColors::draw2d(colors.direct_ray),
        width: 2.4,
        opacity: 0.98,
    });
}

fn push_source_and_listener(
    state: &AcousticRoomFloorplanState,
    layout: &FloorplanLayoutMetrics,
    colors: &AcousticFloorplanColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let src = layout.meters_to_screen(
        &state.room,
        state.placement.source_pos_m[0],
        state.placement.source_pos_m[1],
    );
    let src_v = Vec2::new(src[0], src[1]);

    cmds.push(Draw2dCommand::Circle {
        center: src_v,
        radius: 14.0,
        fill: AcousticFloorplanColors::draw2d(colors.source_ring.with_alpha(48)),
        stroke: AcousticFloorplanColors::draw2d(colors.source_ring),
        stroke_width: 1.2,
        opacity: 0.95,
    });
    cmds.push(Draw2dCommand::Circle {
        center: src_v,
        radius: 7.5,
        fill: AcousticFloorplanColors::draw2d(colors.source_marker),
        stroke: AcousticFloorplanColors::draw2d(colors.text_on_accent),
        stroke_width: 1.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(src_v.x - 16.0, src_v.y - 26.0, 34.0, 14.0),
        COPY_SOURCE_LABEL,
        10.0,
        AcousticFloorplanColors::draw2d(colors.text_primary),
    ));

    let lst = layout.meters_to_screen(
        &state.room,
        state.placement.listener_pos_m[0],
        state.placement.listener_pos_m[1],
    );
    let lst_v = Vec2::new(lst[0], lst[1]);
    let yaw_h = layout.listener_yaw_handle_pos(&state.room, &state.placement);
    let yaw_v = Vec2::new(yaw_h[0], yaw_h[1]);

    cmds.push(Draw2dCommand::Circle {
        center: lst_v,
        radius: 14.0,
        fill: AcousticFloorplanColors::draw2d(colors.listener_ring.with_alpha(48)),
        stroke: AcousticFloorplanColors::draw2d(colors.listener_ring),
        stroke_width: 1.2,
        opacity: 0.95,
    });

    cmds.push(Draw2dCommand::Line {
        start: lst_v,
        end: yaw_v,
        color: AcousticFloorplanColors::draw2d(colors.listener_ring),
        width: 2.2,
        opacity: 1.0,
    });

    let yaw_rad = state.placement.listener_yaw_deg.to_radians();
    let wing_left = yaw_rad + 2.55;
    let wing_right = yaw_rad - 2.55;
    let wing_len = 7.5f32;
    cmds.push(Draw2dCommand::Line {
        start: yaw_v,
        end: Vec2::new(
            yaw_v.x + (wing_left.cos() as f32) * wing_len,
            yaw_v.y + (wing_left.sin() as f32) * wing_len,
        ),
        color: AcousticFloorplanColors::draw2d(colors.listener_ring),
        width: 1.8,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: yaw_v,
        end: Vec2::new(
            yaw_v.x + (wing_right.cos() as f32) * wing_len,
            yaw_v.y + (wing_right.sin() as f32) * wing_len,
        ),
        color: AcousticFloorplanColors::draw2d(colors.listener_ring),
        width: 1.8,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Circle {
        center: yaw_v,
        radius: 4.0,
        fill: AcousticFloorplanColors::draw2d(colors.accent_primary),
        stroke: AcousticFloorplanColors::draw2d(colors.text_on_accent),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Circle {
        center: lst_v,
        radius: 7.5,
        fill: AcousticFloorplanColors::draw2d(colors.listener_marker),
        stroke: AcousticFloorplanColors::draw2d(colors.text_on_accent),
        stroke_width: 1.5,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(lst_v.x - 16.0, lst_v.y + 15.0, 34.0, 14.0),
        COPY_LISTENER_LABEL,
        10.0,
        AcousticFloorplanColors::draw2d(colors.text_primary),
    ));
}

fn push_floorplan_legend(
    plot: Rect,
    colors: &AcousticFloorplanColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let items = [
        (COPY_DIRECT_LEGEND, colors.direct_ray),
        (COPY_FIRST_ORDER_LEGEND, colors.first_order_ray),
        (COPY_HIGHER_ORDER_LEGEND, colors.higher_order_ray),
    ];
    let mut cx = plot.origin.x + 12.0;
    let cy = plot.origin.y + 12.0;
    for (label, color) in items {
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: 3.5,
            fill: AcousticFloorplanColors::draw2d(color),
            stroke: AcousticFloorplanColors::draw2d(colors.border_strong),
            stroke_width: 0.6,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 7.0, cy - 6.5, 56.0, 13.0),
            label,
            9.0,
            AcousticFloorplanColors::draw2d(colors.text_secondary),
        ));
        cx += 66.0;
    }
}
