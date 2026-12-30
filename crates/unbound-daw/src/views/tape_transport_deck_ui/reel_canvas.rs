use std::f32::consts::TAU;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::tape_transport_deck_ui::copy::{
    COPY_HEAD_BRIDGE_LABEL, COPY_HEAD_ERASE, COPY_HEAD_RECORD, COPY_HEAD_REPRODUCE,
    COPY_REEL_LEFT_LABEL, COPY_REEL_PANEL_TITLE, COPY_REEL_RIGHT_LABEL, COPY_TENSION_LEFT_LABEL,
    COPY_TENSION_RIGHT_LABEL,
};
use crate::views::tape_transport_deck_ui::state::{
    REEL_CANVAS_MAX_PRIMITIVES, TapeTransportDeckLayout, TapeTransportDeckState, TapeTransportMode,
};
use crate::views::tape_transport_deck_ui::theme_bridge::TapeDeckColors;

pub fn push_reel_canvas_commands(
    state: &TapeTransportDeckState,
    layout: &TapeTransportDeckLayout,
    colors: &TapeDeckColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let panel = layout.reel_panel_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: TapeDeckColors::draw2d(colors.panel_bg),
        stroke: TapeDeckColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 14.0, panel.origin.y + 10.0, 180.0, 18.0),
        COPY_REEL_PANEL_TITLE,
        13.0,
        TapeDeckColors::draw2d(colors.text_primary),
    ));

    let mode_text = format!(
        "{} · {}",
        state.transport_mode.label_zh(),
        state.speed.label()
    );
    let badge_w = 138.0;
    let badge_rect = Rect::new(
        panel.origin.x + panel.size.x - badge_w - 12.0,
        panel.origin.y + 8.0,
        badge_w,
        22.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [11.0; 4],
        fill: TapeDeckColors::draw2d(match state.transport_mode {
            TapeTransportMode::Recording => colors.status_error_soft,
            TapeTransportMode::Playing => colors.selection_fill,
            TapeTransportMode::Rewinding | TapeTransportMode::FastForward => {
                colors.status_warning_soft
            }
            TapeTransportMode::Stopped => colors.card_bg,
        }),
        stroke: TapeDeckColors::draw2d(match state.transport_mode {
            TapeTransportMode::Recording => colors.status_error,
            TapeTransportMode::Playing => colors.selection_border,
            TapeTransportMode::Rewinding | TapeTransportMode::FastForward => colors.status_warning,
            TapeTransportMode::Stopped => colors.border_strong,
        }),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 10.0,
            badge_rect.origin.y + 4.0,
            badge_rect.size.x - 20.0,
            14.0,
        ),
        mode_text,
        10.0,
        TapeDeckColors::draw2d(colors.text_primary),
    ));

    let well_rect = Rect::new(
        panel.origin.x + 12.0,
        panel.origin.y + 36.0,
        panel.size.x - 24.0,
        (panel.size.y - 48.0).max(150.0),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: well_rect,
        radii: [6.0; 4],
        fill: TapeDeckColors::draw2d(colors.plot_bg),
        stroke: TapeDeckColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let max_reel_r = (well_rect.size.y * 0.36)
        .min(well_rect.size.x * 0.21)
        .max(46.0);
    let reel_cy = well_rect.origin.y + max_reel_r + 18.0;
    let left_cx = well_rect.origin.x + well_rect.size.x * 0.25;
    let right_cx = well_rect.origin.x + well_rect.size.x * 0.75;
    let left_center = Vec2::new(left_cx, reel_cy);
    let right_center = Vec2::new(right_cx, reel_cy);

    let guide_y = well_rect.origin.y + well_rect.size.y - 46.0;
    let left_tension_pos = Vec2::new(well_rect.origin.x + well_rect.size.x * 0.14, guide_y - 12.0);
    let left_guide_pos = Vec2::new(well_rect.origin.x + well_rect.size.x * 0.30, guide_y + 4.0);
    let right_guide_pos = Vec2::new(well_rect.origin.x + well_rect.size.x * 0.70, guide_y + 4.0);
    let right_tension_pos = Vec2::new(well_rect.origin.x + well_rect.size.x * 0.86, guide_y - 12.0);

    let bridge_w = (well_rect.size.x * 0.32).clamp(150.0, 240.0);
    let bridge_h = 34.0;
    let bridge_rect = Rect::new(
        well_rect.origin.x + (well_rect.size.x - bridge_w) * 0.5,
        guide_y - 16.0,
        bridge_w,
        bridge_h,
    );

    let left_tape_r = max_reel_r * (0.42 + 0.46 * state.left_tape_ratio.clamp(0.0, 1.0));
    let right_tape_r = max_reel_r * (0.42 + 0.46 * state.right_tape_ratio.clamp(0.0, 1.0));

    let path_points = [
        Vec2::new(left_cx - left_tape_r * 0.78, reel_cy + left_tape_r * 0.62),
        left_tension_pos,
        left_guide_pos,
        Vec2::new(bridge_rect.origin.x, guide_y + 2.0),
        Vec2::new(bridge_rect.origin.x + bridge_rect.size.x, guide_y + 2.0),
        right_guide_pos,
        right_tension_pos,
        Vec2::new(
            right_cx + right_tape_r * 0.78,
            reel_cy + right_tape_r * 0.62,
        ),
    ];

    for pair in path_points.windows(2) {
        cmds.push(Draw2dCommand::Line {
            start: pair[0],
            end: pair[1],
            color: TapeDeckColors::draw2d(colors.tape_ribbon),
            width: 2.0,
            opacity: 0.92,
        });
    }

    let left_pivot = Vec2::new(left_tension_pos.x - 16.0, left_tension_pos.y + 22.0);
    let right_pivot = Vec2::new(right_tension_pos.x + 16.0, right_tension_pos.y + 22.0);
    push_tension_arm(cmds, left_pivot, left_tension_pos, colors);
    push_tension_arm(cmds, right_pivot, right_tension_pos, colors);

    push_guide_roller(cmds, left_guide_pos, 9.0, colors);
    push_guide_roller(cmds, right_guide_pos, 9.0, colors);

    push_nab_reel(
        cmds,
        left_center,
        max_reel_r,
        state.left_tape_ratio,
        state.reel_angle_left_rad,
        colors,
    );
    push_nab_reel(
        cmds,
        right_center,
        max_reel_r,
        state.right_tape_ratio,
        state.reel_angle_right_rad,
        colors,
    );

    cmds.push(Draw2dCommand::text(
        Rect::new(left_cx - 48.0, reel_cy - max_reel_r - 15.0, 96.0, 14.0),
        COPY_REEL_LEFT_LABEL,
        10.0,
        TapeDeckColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(right_cx - 48.0, reel_cy - max_reel_r - 15.0, 96.0, 14.0),
        COPY_REEL_RIGHT_LABEL,
        10.0,
        TapeDeckColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            left_tension_pos.x - 24.0,
            left_tension_pos.y + 24.0,
            60.0,
            12.0,
        ),
        COPY_TENSION_LEFT_LABEL,
        9.0,
        TapeDeckColors::draw2d(colors.scale_text),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            right_tension_pos.x - 32.0,
            right_tension_pos.y + 24.0,
            60.0,
            12.0,
        ),
        COPY_TENSION_RIGHT_LABEL,
        9.0,
        TapeDeckColors::draw2d(colors.scale_text),
    ));

    push_head_bridge(cmds, bridge_rect, state, colors);

    let emitted = cmds.len().saturating_sub(start_len);
    if emitted > REEL_CANVAS_MAX_PRIMITIVES {
        cmds.truncate(start_len + REEL_CANVAS_MAX_PRIMITIVES);
        return REEL_CANVAS_MAX_PRIMITIVES;
    }
    emitted
}

fn push_nab_reel(
    cmds: &mut Vec<Draw2dCommand>,
    center: Vec2,
    outer_r: f32,
    tape_ratio: f32,
    angle_rad: f32,
    colors: &TapeDeckColors,
) {
    let ratio = tape_ratio.clamp(0.0, 1.0);
    let tape_r = outer_r * (0.42 + 0.46 * ratio);
    let hub_r = outer_r * 0.34;
    let spindle_r = outer_r * 0.14;

    cmds.push(Draw2dCommand::Circle {
        center,
        radius: outer_r,
        fill: TapeDeckColors::draw2d(colors.reel_metal),
        stroke: TapeDeckColors::draw2d(colors.reel_rim),
        stroke_width: 2.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Circle {
        center,
        radius: tape_r,
        fill: TapeDeckColors::draw2d(colors.tape_pack),
        stroke: TapeDeckColors::draw2d(colors.border_strong),
        stroke_width: 1.2,
        opacity: 0.72,
    });

    let ring_r = tape_r * 0.84;
    if ring_r > hub_r + 3.0 {
        cmds.push(Draw2dCommand::Circle {
            center,
            radius: ring_r,
            fill: TapeDeckColors::draw2d(colors.tape_pack),
            stroke: TapeDeckColors::draw2d(colors.grid_minor),
            stroke_width: 0.8,
            opacity: 0.55,
        });
    }

    cmds.push(Draw2dCommand::Circle {
        center,
        radius: hub_r,
        fill: TapeDeckColors::draw2d(colors.panel_bg),
        stroke: TapeDeckColors::draw2d(colors.reel_rim),
        stroke_width: 1.5,
        opacity: 1.0,
    });

    for idx in 0..3 {
        let base_theta = angle_rad + idx as f32 * (TAU / 3.0);
        let cos_t = base_theta.cos();
        let sin_t = base_theta.sin();

        let p_in = Vec2::new(
            center.x + cos_t * (spindle_r + 2.0),
            center.y + sin_t * (spindle_r + 2.0),
        );
        let p_out = Vec2::new(
            center.x + cos_t * (outer_r - 4.0),
            center.y + sin_t * (outer_r - 4.0),
        );
        cmds.push(Draw2dCommand::Line {
            start: p_in,
            end: p_out,
            color: TapeDeckColors::draw2d(colors.reel_rim),
            width: 3.2,
            opacity: 0.9,
        });

        let win_theta = base_theta + TAU / 6.0;
        let win_r = outer_r * 0.66;
        let win_center = Vec2::new(
            center.x + win_theta.cos() * win_r,
            center.y + win_theta.sin() * win_r,
        );
        cmds.push(Draw2dCommand::Circle {
            center: win_center,
            radius: (outer_r * 0.14).max(6.0),
            fill: TapeDeckColors::draw2d(colors.plot_bg),
            stroke: TapeDeckColors::draw2d(colors.reel_rim),
            stroke_width: 1.0,
            opacity: 0.85,
        });
    }

    cmds.push(Draw2dCommand::Circle {
        center,
        radius: spindle_r,
        fill: TapeDeckColors::draw2d(colors.reel_hub),
        stroke: TapeDeckColors::draw2d(colors.text_primary),
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center,
        radius: (spindle_r * 0.35).max(2.5),
        fill: TapeDeckColors::draw2d(colors.accent_primary),
        stroke: TapeDeckColors::draw2d(colors.accent_primary),
        stroke_width: 0.0,
        opacity: 1.0,
    });
}

fn push_tension_arm(
    cmds: &mut Vec<Draw2dCommand>,
    pivot: Vec2,
    roller: Vec2,
    colors: &TapeDeckColors,
) {
    cmds.push(Draw2dCommand::Line {
        start: pivot,
        end: roller,
        color: TapeDeckColors::draw2d(colors.border_strong),
        width: 3.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: pivot,
        radius: 5.0,
        fill: TapeDeckColors::draw2d(colors.reel_hub),
        stroke: TapeDeckColors::draw2d(colors.text_secondary),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    push_guide_roller(cmds, roller, 7.5, colors);
}

fn push_guide_roller(
    cmds: &mut Vec<Draw2dCommand>,
    center: Vec2,
    radius: f32,
    colors: &TapeDeckColors,
) {
    cmds.push(Draw2dCommand::Circle {
        center,
        radius,
        fill: TapeDeckColors::draw2d(colors.reel_metal),
        stroke: TapeDeckColors::draw2d(colors.reel_rim),
        stroke_width: 1.4,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center,
        radius: radius * 0.36,
        fill: TapeDeckColors::draw2d(colors.text_secondary),
        stroke: TapeDeckColors::draw2d(colors.text_secondary),
        stroke_width: 0.0,
        opacity: 0.9,
    });
}

fn push_head_bridge(
    cmds: &mut Vec<Draw2dCommand>,
    bridge_rect: Rect,
    state: &TapeTransportDeckState,
    colors: &TapeDeckColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bridge_rect,
        radii: [5.0; 4],
        fill: TapeDeckColors::draw2d(colors.head_block),
        stroke: TapeDeckColors::draw2d(colors.border_strong),
        stroke_width: 1.2,
        opacity: 1.0,
    });

    let heads = [
        (COPY_HEAD_ERASE, colors.head_erase, false),
        (
            COPY_HEAD_RECORD,
            colors.head_record,
            state.transport_mode == TapeTransportMode::Recording,
        ),
        (
            COPY_HEAD_REPRODUCE,
            colors.head_reproduce,
            state.transport_mode == TapeTransportMode::Playing
                || state.transport_mode == TapeTransportMode::Recording,
        ),
    ];

    let slot_w = (bridge_rect.size.x - 24.0) / 3.0;
    for (idx, (label, accent, active)) in heads.iter().enumerate() {
        let sx = bridge_rect.origin.x + 8.0 + idx as f32 * (slot_w + 4.0);
        let sy = bridge_rect.origin.y + 6.0;
        let sh = bridge_rect.size.y - 12.0;
        let head_rect = Rect::new(sx, sy, slot_w, sh);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: head_rect,
            radii: [3.0; 4],
            fill: TapeDeckColors::draw2d(colors.card_bg),
            stroke: TapeDeckColors::draw2d(if *active {
                *accent
            } else {
                colors.border_subtle
            }),
            stroke_width: if *active { 1.6 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(sx + 8.0, sy + 4.0, slot_w - 16.0, 14.0),
            *label,
            10.0,
            TapeDeckColors::draw2d(colors.text_primary),
        ));
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(
            bridge_rect.origin.x + (bridge_rect.size.x - 90.0) * 0.5,
            bridge_rect.origin.y - 14.0,
            90.0,
            12.0,
        ),
        COPY_HEAD_BRIDGE_LABEL,
        9.0,
        TapeDeckColors::draw2d(colors.scale_text),
    ));
}
