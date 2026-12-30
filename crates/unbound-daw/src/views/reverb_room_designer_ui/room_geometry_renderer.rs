use unbound_daw_core::convolution_reverb_studio::{
    AcousticRoomSpec, MAX_ROOM_HEIGHT_M, MAX_ROOM_LENGTH_M, MAX_ROOM_WIDTH_M, MIN_ROOM_HEIGHT_M,
    MIN_ROOM_LENGTH_M, MIN_ROOM_WIDTH_M,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::reverb_room_designer_ui::copy::{
    COPY_DIM_HEIGHT, COPY_DIM_LENGTH, COPY_DIM_WIDTH, COPY_DIRECT_RAY_LEGEND,
    COPY_GEOMETRY_HEADING, COPY_LISTENER_LABEL, COPY_REFLECTION_RAY_LEGEND, COPY_SOURCE_LABEL,
    COPY_WALL_NAMES, format_meters, format_room_summary,
};
use crate::views::reverb_room_designer_ui::state::RoomDesignerLayoutMetrics;
use crate::views::reverb_room_designer_ui::theme_bridge::RoomDesignerColors;

pub fn push_room_geometry_tab_commands(
    room: &AcousticRoomSpec,
    selected_wall_index: usize,
    metrics: &RoomDesignerLayoutMetrics,
    colors: &RoomDesignerColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let ws = metrics.main_workspace_rect;
    cmds.push(Draw2dCommand::text(
        Rect::new(
            ws.origin.x + 12.0,
            ws.origin.y + 10.0,
            (ws.size.x * 0.55).max(160.0),
            18.0,
        ),
        COPY_GEOMETRY_HEADING,
        12.0,
        RoomDesignerColors::draw2d(colors.text_primary),
    ));

    let summary = format_room_summary(room.length_m, room.width_m, room.height_m);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            ws.origin.x + ws.size.x - 270.0,
            ws.origin.y + 11.0,
            258.0,
            16.0,
        ),
        summary,
        10.0,
        RoomDesignerColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.room_canvas_rect,
        radii: [8.0; 4],
        fill: RoomDesignerColors::draw2d(colors.plot_bg),
        stroke: RoomDesignerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let plan = metrics.room_plan_rect(room);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: plan,
        radii: [4.0; 4],
        fill: RoomDesignerColors::draw2d(colors.card_bg),
        stroke: RoomDesignerColors::draw2d(colors.border_strong),
        stroke_width: 1.5,
        opacity: 1.0,
    });

    for step in 1..4 {
        let frac = (step as f32) / 4.0;
        let gx = plan.origin.x + plan.size.x * frac;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(gx, plan.origin.y + 2.0),
            end: Vec2::new(gx, plan.origin.y + plan.size.y - 2.0),
            color: RoomDesignerColors::draw2d(colors.grid_minor),
            width: 1.0,
            opacity: 0.7,
        });
        let gy = plan.origin.y + plan.size.y * frac;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plan.origin.x + 2.0, gy),
            end: Vec2::new(plan.origin.x + plan.size.x - 2.0, gy),
            color: RoomDesignerColors::draw2d(colors.grid_minor),
            width: 1.0,
            opacity: 0.7,
        });
    }

    push_selected_wall_highlight(plan, selected_wall_index, colors, cmds);

    cmds.push(Draw2dCommand::text(
        Rect::new(
            plan.origin.x - 30.0,
            plan.origin.y + plan.size.y * 0.5 - 7.0,
            28.0,
            14.0,
        ),
        COPY_WALL_NAMES[0],
        9.5,
        RoomDesignerColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            plan.origin.x + plan.size.x + 4.0,
            plan.origin.y + plan.size.y * 0.5 - 7.0,
            28.0,
            14.0,
        ),
        COPY_WALL_NAMES[1],
        9.5,
        RoomDesignerColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            plan.origin.x + plan.size.x * 0.5 - 16.0,
            plan.origin.y - 16.0,
            32.0,
            14.0,
        ),
        COPY_WALL_NAMES[2],
        9.5,
        RoomDesignerColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            plan.origin.x + plan.size.x * 0.5 - 16.0,
            plan.origin.y + plan.size.y + 4.0,
            32.0,
            14.0,
        ),
        COPY_WALL_NAMES[3],
        9.5,
        RoomDesignerColors::draw2d(colors.text_secondary),
    ));

    let src_px = RoomDesignerLayoutMetrics::room_meters_to_px(
        plan,
        room,
        room.source_pos_m[0],
        room.source_pos_m[1],
    );
    let lis_px = RoomDesignerLayoutMetrics::room_meters_to_px(
        plan,
        room,
        room.listener_pos_m[0],
        room.listener_pos_m[1],
    );
    let src_v = Vec2::new(src_px[0], src_px[1]);
    let lis_v = Vec2::new(lis_px[0], lis_px[1]);

    let bounces = compute_first_order_bounces(plan, room);
    for bounce in bounces {
        let bounce_v = Vec2::new(bounce[0], bounce[1]);
        cmds.push(Draw2dCommand::Line {
            start: src_v,
            end: bounce_v,
            color: RoomDesignerColors::draw2d(colors.reflection_ray),
            width: 1.2,
            opacity: 0.72,
        });
        cmds.push(Draw2dCommand::Line {
            start: bounce_v,
            end: lis_v,
            color: RoomDesignerColors::draw2d(colors.reflection_ray),
            width: 1.2,
            opacity: 0.72,
        });
        cmds.push(Draw2dCommand::Circle {
            center: bounce_v,
            radius: 3.0,
            fill: RoomDesignerColors::draw2d(colors.reflection_ray),
            stroke: RoomDesignerColors::draw2d(colors.border_strong),
            stroke_width: 0.8,
            opacity: 0.9,
        });
    }

    cmds.push(Draw2dCommand::Line {
        start: src_v,
        end: lis_v,
        color: RoomDesignerColors::draw2d(colors.direct_ray),
        width: 2.2,
        opacity: 0.95,
    });

    cmds.push(Draw2dCommand::Circle {
        center: src_v,
        radius: 14.0,
        fill: RoomDesignerColors::draw2d(colors.source_ring.with_alpha(45)),
        stroke: RoomDesignerColors::draw2d(colors.source_ring),
        stroke_width: 1.0,
        opacity: 0.9,
    });
    cmds.push(Draw2dCommand::Circle {
        center: src_v,
        radius: 7.5,
        fill: RoomDesignerColors::draw2d(colors.source_fill),
        stroke: RoomDesignerColors::draw2d(colors.text_on_accent),
        stroke_width: 1.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(src_v.x - 16.0, src_v.y - 26.0, 38.0, 14.0),
        COPY_SOURCE_LABEL,
        9.5,
        RoomDesignerColors::draw2d(colors.text_primary),
    ));

    let ear_offset = 6.5_f32;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(lis_v.x, lis_v.y - ear_offset),
        end: Vec2::new(lis_v.x, lis_v.y + ear_offset),
        color: RoomDesignerColors::draw2d(colors.listener_ring),
        width: 2.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: lis_v,
        radius: 8.0,
        fill: RoomDesignerColors::draw2d(colors.listener_fill),
        stroke: RoomDesignerColors::draw2d(colors.text_on_accent),
        stroke_width: 1.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(lis_v.x, lis_v.y - ear_offset),
        radius: 3.0,
        fill: RoomDesignerColors::draw2d(colors.listener_ring),
        stroke: RoomDesignerColors::draw2d(colors.border_strong),
        stroke_width: 0.8,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(lis_v.x, lis_v.y + ear_offset),
        radius: 3.0,
        fill: RoomDesignerColors::draw2d(colors.listener_ring),
        stroke: RoomDesignerColors::draw2d(colors.border_strong),
        stroke_width: 0.8,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(lis_v.x - 24.0, lis_v.y + 11.0, 56.0, 14.0),
        COPY_LISTENER_LABEL,
        9.5,
        RoomDesignerColors::draw2d(colors.text_primary),
    ));

    let legend_y = metrics.room_canvas_rect.origin.y + metrics.room_canvas_rect.size.y - 18.0;
    let legend_x = metrics.room_canvas_rect.origin.x + 12.0;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(legend_x, legend_y + 6.0),
        end: Vec2::new(legend_x + 16.0, legend_y + 6.0),
        color: RoomDesignerColors::draw2d(colors.direct_ray),
        width: 2.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(legend_x + 20.0, legend_y, 48.0, 14.0),
        COPY_DIRECT_RAY_LEGEND,
        9.0,
        RoomDesignerColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(legend_x + 76.0, legend_y + 6.0),
        end: Vec2::new(legend_x + 92.0, legend_y + 6.0),
        color: RoomDesignerColors::draw2d(colors.reflection_ray),
        width: 1.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(legend_x + 96.0, legend_y, 58.0, 14.0),
        COPY_REFLECTION_RAY_LEGEND,
        9.0,
        RoomDesignerColors::draw2d(colors.text_secondary),
    ));

    let dims = [
        (
            COPY_DIM_LENGTH,
            room.length_m,
            MIN_ROOM_LENGTH_M,
            MAX_ROOM_LENGTH_M,
        ),
        (
            COPY_DIM_WIDTH,
            room.width_m,
            MIN_ROOM_WIDTH_M,
            MAX_ROOM_WIDTH_M,
        ),
        (
            COPY_DIM_HEIGHT,
            room.height_m,
            MIN_ROOM_HEIGHT_M,
            MAX_ROOM_HEIGHT_M,
        ),
    ];
    for (idx, (label, val, min_v, max_v)) in dims.iter().copied().enumerate() {
        let slider = metrics.dim_slider_rects[idx];
        let norm = ((val - min_v) / (max_v - min_v).max(1e-6)).clamp(0.0, 1.0) as f32;
        push_horizontal_slider_card(slider, label, &format_meters(val), norm, colors, cmds);
    }
}

fn push_selected_wall_highlight(
    plan: Rect,
    selected_wall_index: usize,
    colors: &RoomDesignerColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let (start, end) = match selected_wall_index {
        0 => (
            Vec2::new(plan.origin.x, plan.origin.y),
            Vec2::new(plan.origin.x, plan.origin.y + plan.size.y),
        ),
        1 => (
            Vec2::new(plan.origin.x + plan.size.x, plan.origin.y),
            Vec2::new(plan.origin.x + plan.size.x, plan.origin.y + plan.size.y),
        ),
        2 => (
            Vec2::new(plan.origin.x, plan.origin.y),
            Vec2::new(plan.origin.x + plan.size.x, plan.origin.y),
        ),
        3 => (
            Vec2::new(plan.origin.x, plan.origin.y + plan.size.y),
            Vec2::new(plan.origin.x + plan.size.x, plan.origin.y + plan.size.y),
        ),
        _ => return,
    };
    cmds.push(Draw2dCommand::Line {
        start,
        end,
        color: RoomDesignerColors::draw2d(colors.wall_highlight),
        width: 3.5,
        opacity: 1.0,
    });
}

#[must_use]
fn compute_first_order_bounces(plan: Rect, room: &AcousticRoomSpec) -> [[f32; 2]; 4] {
    let l = room.length_m.clamp(MIN_ROOM_LENGTH_M, MAX_ROOM_LENGTH_M);
    let w = room.width_m.clamp(MIN_ROOM_WIDTH_M, MAX_ROOM_WIDTH_M);
    let sx = room.source_pos_m[0].clamp(0.1, l - 0.1);
    let sy = room.source_pos_m[1].clamp(0.1, w - 0.1);
    let lx = room.listener_pos_m[0].clamp(0.1, l - 0.1);
    let ly = room.listener_pos_m[1].clamp(0.1, w - 0.1);

    let t_front = sx / (sx + lx).max(1e-6);
    let front_y = sy + t_front * (ly - sy);

    let d_back_s = (l - sx).max(0.05);
    let d_back_l = (l - lx).max(0.05);
    let t_back = d_back_s / (d_back_s + d_back_l);
    let back_y = sy + t_back * (ly - sy);

    let t_left = sy / (sy + ly).max(1e-6);
    let left_x = sx + t_left * (lx - sx);

    let d_right_s = (w - sy).max(0.05);
    let d_right_l = (w - ly).max(0.05);
    let t_right = d_right_s / (d_right_s + d_right_l);
    let right_x = sx + t_right * (lx - sx);

    [
        RoomDesignerLayoutMetrics::room_meters_to_px(plan, room, 0.0, front_y),
        RoomDesignerLayoutMetrics::room_meters_to_px(plan, room, l, back_y),
        RoomDesignerLayoutMetrics::room_meters_to_px(plan, room, left_x, 0.0),
        RoomDesignerLayoutMetrics::room_meters_to_px(plan, room, right_x, w),
    ]
}

pub fn push_horizontal_slider_card(
    slider_rect: Rect,
    label: &str,
    value_text: &str,
    norm: f32,
    colors: &RoomDesignerColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let clamped = if norm.is_finite() {
        norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            slider_rect.origin.x,
            slider_rect.origin.y - 16.0,
            slider_rect.size.x * 0.58,
            14.0,
        ),
        label,
        10.0,
        RoomDesignerColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            slider_rect.origin.x + slider_rect.size.x * 0.58,
            slider_rect.origin.y - 16.0,
            slider_rect.size.x * 0.42,
            14.0,
        ),
        value_text,
        10.0,
        RoomDesignerColors::draw2d(colors.text_primary),
    ));

    let track_h = 8.0_f32;
    let track_y = slider_rect.origin.y + (slider_rect.size.y - track_h) * 0.5;
    let track = Rect::new(slider_rect.origin.x, track_y, slider_rect.size.x, track_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: track,
        radii: [4.0; 4],
        fill: RoomDesignerColors::draw2d(colors.slider_track),
        stroke: RoomDesignerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let fill_w = (track.size.x * clamped).max(4.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(track.origin.x, track.origin.y, fill_w, track.size.y),
        radii: [4.0; 4],
        fill: RoomDesignerColors::draw2d(colors.slider_fill),
        stroke: RoomDesignerColors::draw2d(colors.slider_fill),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let knob_x = track.origin.x + track.size.x * clamped;
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(knob_x, track.origin.y + track.size.y * 0.5),
        radius: 6.0,
        fill: RoomDesignerColors::draw2d(colors.text_on_accent),
        stroke: RoomDesignerColors::draw2d(colors.accent_primary),
        stroke_width: 2.0,
        opacity: 1.0,
    });
}
