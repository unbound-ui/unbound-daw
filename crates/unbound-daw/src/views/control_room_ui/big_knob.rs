use std::f32::consts::PI;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role, TextStyle};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::control_room_ui::copy::{
    COPY_ACC_BIG_KNOB, COPY_KNOB_HINT_GESTURE, COPY_KNOB_LABEL_MAIN, COPY_SECTION_BIG_KNOB,
    format_db_readout, format_dim_status, format_trim_readout,
};
use crate::views::control_room_ui::theme_bridge::ControlRoomColors;
use crate::views::control_room_ui::view_model::{
    ControlRoomAction, ControlRoomViewState, MASTER_LEVEL_MAX_DB, MASTER_LEVEL_MIN_DB,
};

pub const MAX_BIG_KNOB_PRIMITIVES: usize = 260;

const KNOB_START_ANGLE: f32 = 0.75 * PI;
const KNOB_SWEEP_ANGLE: f32 = 1.5 * PI;
const KNOB_TICK_COUNT: usize = 29;
const KNOB_ARC_SEGMENTS: usize = 24;

const fn knob_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_CR_BIG_KNOB_PANEL: u64 = knob_key("daw_cr_big_knob_panel");
pub const KEY_CR_BIG_KNOB_CANVAS: u64 = knob_key("daw_cr_big_knob_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BigKnobHitTarget {
    Dial,
    LcdReset,
    OutputBar,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BigKnobMetrics {
    pub width: f32,
    pub height: f32,
    pub center: Vec2,
    pub halo_radius: f32,
    pub outer_radius: f32,
    pub inner_radius: f32,
    pub lcd_rect: Rect,
    pub status_rect: Rect,
    pub level_bar_rect: Rect,
}

impl BigKnobMetrics {
    pub fn new(width: f32, height: f32) -> Self {
        let w = width.max(240.0);
        let h = height.max(200.0);
        let bottom_block_h = (h * 0.34).clamp(96.0, 140.0);
        let dial_area_h = (h - bottom_block_h - 24.0).max(100.0);
        let max_r = (w.min(dial_area_h) * 0.42).clamp(44.0, 108.0);
        let center = Vec2::new(w * 0.5, 22.0 + dial_area_h * 0.5);
        let halo_radius = max_r + 8.0;
        let outer_radius = max_r * 0.78;
        let inner_radius = max_r * 0.62;

        let lcd_y = (center.y + halo_radius + 14.0).min(h - bottom_block_h + 4.0);
        let lcd_rect = Rect::new(14.0, lcd_y, (w - 28.0).max(120.0), 40.0);
        let status_rect = Rect::new(14.0, lcd_y + 46.0, (w - 28.0).max(120.0), 24.0);
        let level_bar_rect = Rect::new(14.0, lcd_y + 76.0, (w - 28.0).max(120.0), 14.0);

        Self {
            width: w,
            height: h,
            center,
            halo_radius,
            outer_radius,
            inner_radius,
            lcd_rect,
            status_rect,
            level_bar_rect,
        }
    }

    pub fn angle_for_norm(norm: f32) -> f32 {
        KNOB_START_ANGLE + norm.clamp(0.0, 1.0) * KNOB_SWEEP_ANGLE
    }
}

fn rect_has_point(rect: Rect, point: Vec2) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

pub fn hit_test_big_knob(point: Vec2, width: f32, height: f32) -> Option<BigKnobHitTarget> {
    let metrics = BigKnobMetrics::new(width, height);
    let dx = point.x - metrics.center.x;
    let dy = point.y - metrics.center.y;
    if dx * dx + dy * dy <= (metrics.halo_radius + 6.0) * (metrics.halo_radius + 6.0) {
        return Some(BigKnobHitTarget::Dial);
    }
    if rect_has_point(metrics.lcd_rect, point) {
        return Some(BigKnobHitTarget::LcdReset);
    }
    if rect_has_point(metrics.level_bar_rect, point) {
        return Some(BigKnobHitTarget::OutputBar);
    }
    None
}

pub fn drag_delta_to_master_action(delta_y_px: f32, shift_held: bool) -> ControlRoomAction {
    let db_per_px = if shift_held { 0.05 } else { 0.35 };
    let delta_db = -delta_y_px * db_per_px;
    ControlRoomAction::NudgeMasterLevelDb {
        delta_db,
        fine: false,
    }
}

pub fn wheel_steps_to_master_action(steps: f32, shift_held: bool) -> ControlRoomAction {
    let delta_db = steps * if shift_held { 0.1 } else { 1.0 };
    ControlRoomAction::NudgeMasterLevelDb {
        delta_db,
        fine: false,
    }
}

pub fn build_big_knob_draw_commands(
    state: &ControlRoomViewState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let metrics = BigKnobMetrics::new(width, height);
    let colors = ControlRoomColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(112);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, metrics.width, metrics.height),
        radii: [10.0; 4],
        fill: ControlRoomColors::draw2d(colors.canvas_bg),
        stroke: ControlRoomColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(14.0, 8.0, (metrics.width - 28.0).max(100.0), 16.0),
        format!(
            "{} · {}",
            COPY_KNOB_LABEL_MAIN,
            state.active_slot.label_zh()
        ),
        11.0,
        ControlRoomColors::draw2d(colors.text_secondary),
    ));

    let effective_dim = state.effective_dim_db();
    let halo_color = if state.mute_active {
        colors.status_error
    } else if state.talkback.is_effectively_active() {
        colors.status_info
    } else if effective_dim < -0.1 {
        colors.status_warning
    } else {
        colors.accent_primary
    };

    cmds.push(Draw2dCommand::Circle {
        center: metrics.center,
        radius: metrics.halo_radius,
        fill: ControlRoomColors::draw2d(colors.panel_bg),
        stroke: ControlRoomColors::draw2d(halo_color),
        stroke_width: if state.mute_active || effective_dim < -0.1 {
            2.5
        } else {
            1.5
        },
        opacity: 1.0,
    });

    let norm = state.normalized_master_level();
    let tick_inner = metrics.outer_radius + 4.0;
    let tick_outer_major = metrics.halo_radius - 3.0;
    let tick_outer_minor = metrics.halo_radius - 5.5;

    for idx in 0..KNOB_TICK_COUNT {
        let t = idx as f32 / (KNOB_TICK_COUNT - 1) as f32;
        let angle = BigKnobMetrics::angle_for_norm(t);
        let cos_a = angle.cos();
        let sin_a = angle.sin();
        let is_major = idx % 4 == 0;
        let outer = if is_major {
            tick_outer_major
        } else {
            tick_outer_minor
        };
        let active = !state.mute_active && t <= norm + 0.001;
        let tick_color = if active {
            halo_color
        } else {
            colors.border_strong
        };
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(
                metrics.center.x + tick_inner * cos_a,
                metrics.center.y + tick_inner * sin_a,
            ),
            end: Vec2::new(
                metrics.center.x + outer * cos_a,
                metrics.center.y + outer * sin_a,
            ),
            color: ControlRoomColors::draw2d(tick_color),
            width: if is_major { 2.0 } else { 1.1 },
            opacity: if active { 1.0 } else { 0.55 },
        });
    }

    let arc_r = metrics.outer_radius + 2.0;
    let lit_segments = ((norm * KNOB_ARC_SEGMENTS as f32).round() as usize).min(KNOB_ARC_SEGMENTS);
    if !state.mute_active && lit_segments > 0 {
        for seg in 0..lit_segments {
            let t0 = seg as f32 / KNOB_ARC_SEGMENTS as f32;
            let t1 = (seg + 1) as f32 / KNOB_ARC_SEGMENTS as f32;
            let a0 = BigKnobMetrics::angle_for_norm(t0);
            let a1 = BigKnobMetrics::angle_for_norm(t1);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(
                    metrics.center.x + arc_r * a0.cos(),
                    metrics.center.y + arc_r * a0.sin(),
                ),
                end: Vec2::new(
                    metrics.center.x + arc_r * a1.cos(),
                    metrics.center.y + arc_r * a1.sin(),
                ),
                color: ControlRoomColors::draw2d(halo_color),
                width: 3.0,
                opacity: 0.92,
            });
        }
    }

    cmds.push(Draw2dCommand::Circle {
        center: metrics.center,
        radius: metrics.outer_radius,
        fill: ControlRoomColors::draw2d(colors.card_bg),
        stroke: ControlRoomColors::draw2d(colors.border_strong),
        stroke_width: 1.5,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Circle {
        center: metrics.center,
        radius: metrics.inner_radius,
        fill: ControlRoomColors::draw2d(colors.overlay_bg),
        stroke: ControlRoomColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pointer_angle = BigKnobMetrics::angle_for_norm(norm);
    let p_cos = pointer_angle.cos();
    let p_sin = pointer_angle.sin();
    let pointer_start = Vec2::new(
        metrics.center.x + (metrics.inner_radius * 0.25) * p_cos,
        metrics.center.y + (metrics.inner_radius * 0.25) * p_sin,
    );
    let pointer_end = Vec2::new(
        metrics.center.x + (metrics.outer_radius - 5.0) * p_cos,
        metrics.center.y + (metrics.outer_radius - 5.0) * p_sin,
    );
    cmds.push(Draw2dCommand::Line {
        start: pointer_start,
        end: pointer_end,
        color: ControlRoomColors::draw2d(halo_color),
        width: 3.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: pointer_end,
        radius: 3.5,
        fill: ControlRoomColors::draw2d(halo_color),
        stroke: ControlRoomColors::draw2d(colors.lcd_bg),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.lcd_rect,
        radii: [6.0; 4],
        fill: ControlRoomColors::draw2d(colors.lcd_bg),
        stroke: ControlRoomColors::draw2d(colors.lcd_border),
        stroke_width: 1.2,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.lcd_rect.origin.x + 10.0,
            metrics.lcd_rect.origin.y + 5.0,
            (metrics.lcd_rect.size.x - 20.0).max(80.0),
            18.0,
        ),
        format_db_readout(state.master_level_db, state.mute_active),
        14.5,
        ControlRoomColors::draw2d(if state.mute_active {
            colors.status_error
        } else {
            colors.lcd_digits
        }),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.lcd_rect.origin.x + 10.0,
            metrics.lcd_rect.origin.y + 23.0,
            (metrics.lcd_rect.size.x - 20.0).max(80.0),
            13.0,
        ),
        format!(
            "{} · {}",
            format_trim_readout(state.active_slot_item().trim_db),
            state.active_slot.output_pair_label()
        ),
        10.0,
        ControlRoomColors::draw2d(colors.lcd_label),
    ));

    let status_fill = if state.mute_active {
        colors.status_error_soft
    } else if effective_dim < -0.1 {
        colors.status_warning_soft
    } else {
        colors.accent_soft
    };
    let status_border = if state.mute_active {
        colors.status_error
    } else if effective_dim < -0.1 {
        colors.status_warning
    } else {
        colors.accent_primary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.status_rect,
        radii: [5.0; 4],
        fill: ControlRoomColors::draw2d(status_fill),
        stroke: ControlRoomColors::draw2d(status_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.status_rect.origin.x + 8.0,
            metrics.status_rect.origin.y + 4.0,
            (metrics.status_rect.size.x - 16.0).max(80.0),
            15.0,
        ),
        format_dim_status(effective_dim, state.mute_active),
        10.5,
        ControlRoomColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.level_bar_rect,
        radii: [4.0; 4],
        fill: ControlRoomColors::draw2d(colors.meter_track),
        stroke: ControlRoomColors::draw2d(colors.border_subtle),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    let eff_norm = ((state.effective_output_db() - MASTER_LEVEL_MIN_DB)
        / (MASTER_LEVEL_MAX_DB - MASTER_LEVEL_MIN_DB))
        .clamp(0.0, 1.0);
    if !state.mute_active && eff_norm > 0.01 {
        let fill_w = (metrics.level_bar_rect.size.x - 4.0) * eff_norm;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                metrics.level_bar_rect.origin.x + 2.0,
                metrics.level_bar_rect.origin.y + 2.0,
                fill_w.max(2.0),
                (metrics.level_bar_rect.size.y - 4.0).max(4.0),
            ),
            radii: [3.0; 4],
            fill: ControlRoomColors::draw2d(halo_color),
            stroke: ControlRoomColors::draw2d(halo_color),
            stroke_width: 0.0,
            opacity: 0.9,
        });
    }

    if metrics.level_bar_rect.origin.y + 28.0 <= metrics.height {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                14.0,
                metrics.level_bar_rect.origin.y + 18.0,
                (metrics.width - 28.0).max(100.0),
                14.0,
            ),
            COPY_KNOB_HINT_GESTURE,
            9.5,
            ControlRoomColors::draw2d(colors.text_secondary),
        ));
    }

    cmds
}

pub fn build_big_knob_panel(
    state: &ControlRoomViewState,
    width: f32,
    height: f32,
    view: &mut ViewBuilder<'_>,
) {
    let colors = ControlRoomColors::for_theme(state.theme_id);
    let panel_w = width.max(240.0);
    let panel_h = height.max(220.0);
    let canvas_h = (panel_h - 28.0).max(190.0);

    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(panel_w))
        .height(Dim::px(panel_h))
        .fill_rgba(colors.card_bg.to_rgba_array())
        .gap(6.0);

    view.container(KEY_CR_BIG_KNOB_PANEL, panel_desc, |panel| {
        panel.text(
            knob_key("daw_cr_big_knob_heading"),
            COPY_SECTION_BIG_KNOB,
            TextStyle::sized(13.5),
        );
        let cmds = build_big_knob_draw_commands(state, panel_w, canvas_h);
        panel.canvas_draw_list(
            KEY_CR_BIG_KNOB_CANVAS,
            Some(Vec2::new(panel_w, canvas_h)),
            cmds,
        );
        panel.declare_semantic(KEY_CR_BIG_KNOB_CANVAS, Role::Slider, COPY_ACC_BIG_KNOB);
    });
}
