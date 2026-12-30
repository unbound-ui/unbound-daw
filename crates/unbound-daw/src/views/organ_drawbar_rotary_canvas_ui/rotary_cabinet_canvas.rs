use std::f32::consts::{FRAC_PI_2, PI};

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::organ_drawbar_rotary_canvas_ui::copy::{
    COPY_ROTARY_DRUM_LABEL, COPY_ROTARY_HORN_LABEL, COPY_ROTARY_MIC_LABEL, COPY_ROTARY_PANEL_TITLE,
    format_drum_rpm_zh, format_horn_rpm_zh, format_mic_angle_zh, rotary_speed_label_zh,
};
use crate::views::organ_drawbar_rotary_canvas_ui::state::{
    ORGAN_MAX_MIC_ANGLE_DEG, ORGAN_MIN_MIC_ANGLE_DEG, OrganCanvasAction, OrganCanvasRotarySpeed,
    OrganCanvasViewState,
};
use crate::views::organ_drawbar_rotary_canvas_ui::theme_bridge::OrganCanvasColors;

pub const ROTARY_PANEL_MAX_PRIMITIVES: usize = 300;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RotaryCabinetLayout {
    pub panel_rect: Rect,
    pub cabinet_center: Vec2,
    pub cabinet_radius: f32,
    pub speed_badge_rect: Rect,
    pub mic_control_rect: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RotaryCabinetStats {
    pub total_primitives: usize,
    pub drum_arc_segments: usize,
}

impl RotaryCabinetLayout {
    #[must_use]
    pub fn compute(panel_rect: Rect) -> Self {
        let header_h = 34.0_f32;
        let info_w = (panel_rect.size.x * 0.40).clamp(150.0, 210.0);
        let disc_area_w = (panel_rect.size.x - info_w - 28.0).max(120.0);
        let disc_area_h = (panel_rect.size.y - header_h - 18.0).max(120.0);
        let radius = (disc_area_w.min(disc_area_h) * 0.45).clamp(46.0, 118.0);
        let center = Vec2::new(
            panel_rect.origin.x + 14.0 + disc_area_w * 0.5,
            panel_rect.origin.y + header_h + disc_area_h * 0.5,
        );

        let info_x = panel_rect.origin.x + panel_rect.size.x - info_w - 14.0;
        let speed_badge_rect = Rect::new(info_x, panel_rect.origin.y + 44.0, info_w, 32.0);
        let mic_control_rect = Rect::new(
            info_x,
            panel_rect.origin.y + panel_rect.size.y - 54.0,
            info_w,
            34.0,
        );

        Self {
            panel_rect,
            cabinet_center: center,
            cabinet_radius: radius,
            speed_badge_rect,
            mic_control_rect,
        }
    }
}

pub fn push_rotary_cabinet_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &OrganCanvasViewState,
    layout: &RotaryCabinetLayout,
    colors: &OrganCanvasColors,
) -> RotaryCabinetStats {
    let start_len = cmds.len();
    let pr = layout.panel_rect;
    let c = layout.cabinet_center;
    let r = layout.cabinet_radius;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: pr,
        radii: [8.0; 4],
        fill: OrganCanvasColors::draw2d(colors.panel_bg),
        stroke: OrganCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            pr.origin.x + 14.0,
            pr.origin.y + 8.0,
            pr.size.x - 28.0,
            18.0,
        ),
        COPY_ROTARY_PANEL_TITLE,
        12.5,
        OrganCanvasColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::Circle {
        center: c,
        radius: r,
        fill: OrganCanvasColors::draw2d(colors.plot_bg),
        stroke: OrganCanvasColors::draw2d(colors.border_strong),
        stroke_width: 1.8,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: c,
        radius: r * 0.78,
        fill: OrganCanvasColors::draw2d_alpha(colors.card_bg, 120),
        stroke: OrganCanvasColors::draw2d(colors.grid_minor),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(c.x - r + 6.0, c.y),
        end: Vec2::new(c.x + r - 6.0, c.y),
        color: OrganCanvasColors::draw2d_alpha(colors.grid_minor, 160),
        width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(c.x, c.y - r + 6.0),
        end: Vec2::new(c.x, c.y + r - 6.0),
        color: OrganCanvasColors::draw2d_alpha(colors.grid_minor, 160),
        width: 0.9,
        opacity: 1.0,
    });

    let mic_deg = state.sanitized_mic_angle_deg();
    let half_rad = (mic_deg * 0.5).to_radians();
    let mic_r = r + 6.0;
    let mic_base = -FRAC_PI_2;
    let mic_l_angle = mic_base - half_rad;
    let mic_r_angle = mic_base + half_rad;
    let mic_l = Vec2::new(
        c.x + mic_r * mic_l_angle.cos(),
        c.y + mic_r * mic_l_angle.sin(),
    );
    let mic_r_pt = Vec2::new(
        c.x + mic_r * mic_r_angle.cos(),
        c.y + mic_r * mic_r_angle.sin(),
    );

    cmds.push(Draw2dCommand::Line {
        start: c,
        end: mic_l,
        color: OrganCanvasColors::draw2d_alpha(colors.mic_sector_color, 180),
        width: 1.4,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: c,
        end: mic_r_pt,
        color: OrganCanvasColors::draw2d_alpha(colors.mic_sector_color, 180),
        width: 1.4,
        opacity: 1.0,
    });

    let sector_segs = 12_usize;
    for s in 0..sector_segs {
        let t0 = s as f32 / sector_segs as f32;
        let t1 = (s + 1) as f32 / sector_segs as f32;
        let a0 = mic_l_angle + (mic_r_angle - mic_l_angle) * t0;
        let a1 = mic_l_angle + (mic_r_angle - mic_l_angle) * t1;
        let ar = r * 0.96;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(c.x + ar * a0.cos(), c.y + ar * a0.sin()),
            end: Vec2::new(c.x + ar * a1.cos(), c.y + ar * a1.sin()),
            color: OrganCanvasColors::draw2d_alpha(colors.mic_sector_color, 190),
            width: 2.2,
            opacity: 1.0,
        });
    }

    cmds.push(Draw2dCommand::Circle {
        center: mic_l,
        radius: 4.5,
        fill: OrganCanvasColors::draw2d(colors.mic_sector_color),
        stroke: OrganCanvasColors::draw2d(colors.canvas_bg),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: mic_r_pt,
        radius: 4.5,
        fill: OrganCanvasColors::draw2d(colors.mic_sector_color),
        stroke: OrganCanvasColors::draw2d(colors.canvas_bg),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let drum_angle = if state.drum_angle_rad.is_finite() {
        state.drum_angle_rad
    } else {
        0.0
    };
    let drum_arc_segs = 16_usize;
    let drum_arc_span = PI * 0.72;
    let drum_r = r * 0.84;
    for s in 0..drum_arc_segs {
        let t0 = s as f32 / drum_arc_segs as f32;
        let t1 = (s + 1) as f32 / drum_arc_segs as f32;
        let a0 = drum_angle - drum_arc_span * 0.5 + drum_arc_span * t0;
        let a1 = drum_angle - drum_arc_span * 0.5 + drum_arc_span * t1;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(c.x + drum_r * a0.cos(), c.y + drum_r * a0.sin()),
            end: Vec2::new(c.x + drum_r * a1.cos(), c.y + drum_r * a1.sin()),
            color: OrganCanvasColors::draw2d(colors.drum_color),
            width: 5.0,
            opacity: 1.0,
        });
    }

    let horn_angle = if state.horn_angle_rad.is_finite() {
        state.horn_angle_rad
    } else {
        0.0
    };
    let horn_len = r * 0.62;
    let horn_tip = Vec2::new(
        c.x + horn_len * horn_angle.cos(),
        c.y + horn_len * horn_angle.sin(),
    );
    let horn_back = Vec2::new(
        c.x - horn_len * 0.55 * horn_angle.cos(),
        c.y - horn_len * 0.55 * horn_angle.sin(),
    );
    cmds.push(Draw2dCommand::Line {
        start: horn_back,
        end: horn_tip,
        color: OrganCanvasColors::draw2d(colors.horn_color),
        width: 7.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: horn_tip,
        radius: 6.5,
        fill: OrganCanvasColors::draw2d(colors.horn_color),
        stroke: OrganCanvasColors::draw2d(colors.canvas_bg),
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: horn_back,
        radius: 4.0,
        fill: OrganCanvasColors::draw2d_alpha(colors.horn_color, 150),
        stroke: OrganCanvasColors::draw2d(colors.canvas_bg),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: c,
        radius: 7.5,
        fill: OrganCanvasColors::draw2d(colors.text_primary),
        stroke: OrganCanvasColors::draw2d(colors.border_strong),
        stroke_width: 1.4,
        opacity: 1.0,
    });

    let badge = layout.speed_badge_rect;
    let badge_fill = match state.rotary_speed {
        OrganCanvasRotarySpeed::BrakeStop => colors.card_bg,
        OrganCanvasRotarySpeed::ChoraleSlow => colors.accent_soft,
        OrganCanvasRotarySpeed::TremoloFast => colors.status_warning,
    };
    let badge_fg = colors.best_readable_text_on(badge_fill);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge,
        radii: [6.0; 4],
        fill: OrganCanvasColors::draw2d(badge_fill),
        stroke: OrganCanvasColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge.origin.x + 10.0,
            badge.origin.y + 8.0,
            badge.size.x - 20.0,
            16.0,
        ),
        rotary_speed_label_zh(state.rotary_speed),
        11.0,
        OrganCanvasColors::draw2d(badge_fg),
    ));

    let info_x = badge.origin.x;
    let info_w = badge.size.x;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(info_x, badge.origin.y + 42.0, info_w, 26.0),
        radii: [5.0; 4],
        fill: OrganCanvasColors::draw2d(colors.card_bg),
        stroke: OrganCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(info_x + 12.0, badge.origin.y + 55.0),
        radius: 4.0,
        fill: OrganCanvasColors::draw2d(colors.horn_color),
        stroke: OrganCanvasColors::draw2d_alpha(colors.horn_color, 0),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(info_x + 22.0, badge.origin.y + 48.0, info_w - 28.0, 15.0),
        format_horn_rpm_zh(state.horn_rpm),
        10.0,
        OrganCanvasColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(info_x, badge.origin.y + 76.0, info_w, 26.0),
        radii: [5.0; 4],
        fill: OrganCanvasColors::draw2d(colors.card_bg),
        stroke: OrganCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(info_x + 12.0, badge.origin.y + 89.0),
        radius: 4.0,
        fill: OrganCanvasColors::draw2d(colors.drum_color),
        stroke: OrganCanvasColors::draw2d_alpha(colors.drum_color, 0),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(info_x + 22.0, badge.origin.y + 82.0, info_w - 28.0, 15.0),
        format_drum_rpm_zh(state.drum_rpm),
        10.0,
        OrganCanvasColors::draw2d(colors.text_primary),
    ));

    let mic_box = layout.mic_control_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: mic_box,
        radii: [5.0; 4],
        fill: OrganCanvasColors::draw2d(colors.card_bg),
        stroke: OrganCanvasColors::draw2d(colors.control_border),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            mic_box.origin.x + 8.0,
            mic_box.origin.y + 4.0,
            mic_box.size.x - 16.0,
            14.0,
        ),
        format_mic_angle_zh(mic_deg),
        9.5,
        OrganCanvasColors::draw2d(colors.text_primary),
    ));
    let bar_x = mic_box.origin.x + 8.0;
    let bar_w = (mic_box.size.x - 16.0).max(40.0);
    let bar_y = mic_box.origin.y + 22.0;
    let bar_norm = ((mic_deg - ORGAN_MIN_MIC_ANGLE_DEG)
        / (ORGAN_MAX_MIC_ANGLE_DEG - ORGAN_MIN_MIC_ANGLE_DEG))
        .clamp(0.0, 1.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(bar_x, bar_y, bar_w, 6.0),
        radii: [3.0; 4],
        fill: OrganCanvasColors::draw2d(colors.plot_bg),
        stroke: OrganCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 0.7,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(bar_x, bar_y, (bar_w * bar_norm).max(6.0), 6.0),
        radii: [3.0; 4],
        fill: OrganCanvasColors::draw2d(colors.mic_sector_color),
        stroke: OrganCanvasColors::draw2d_alpha(colors.mic_sector_color, 0),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(info_x, pr.origin.y + pr.size.y - 18.0, info_w, 12.0),
        COPY_ROTARY_MIC_LABEL,
        8.0,
        OrganCanvasColors::draw2d(colors.text_secondary),
    ));

    let _ = (COPY_ROTARY_HORN_LABEL, COPY_ROTARY_DRUM_LABEL);

    let max_allowed_len = start_len + ROTARY_PANEL_MAX_PRIMITIVES;
    if cmds.len() > max_allowed_len {
        cmds.truncate(max_allowed_len);
    }

    RotaryCabinetStats {
        total_primitives: cmds.len().saturating_sub(start_len),
        drum_arc_segments: drum_arc_segs,
    }
}

fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn hit_test_rotary_cabinet(
    layout: &RotaryCabinetLayout,
    x: f32,
    y: f32,
) -> Option<OrganCanvasAction> {
    if rect_contains(layout.mic_control_rect, x, y) {
        let norm = ((x - layout.mic_control_rect.origin.x)
            / layout.mic_control_rect.size.x.max(1.0))
        .clamp(0.0, 1.0);
        let deg =
            ORGAN_MIN_MIC_ANGLE_DEG + norm * (ORGAN_MAX_MIC_ANGLE_DEG - ORGAN_MIN_MIC_ANGLE_DEG);
        return Some(OrganCanvasAction::AdjustMicAngleDeg(deg));
    }
    if rect_contains(layout.speed_badge_rect, x, y) {
        return Some(OrganCanvasAction::ToggleRotarySpeed);
    }
    let dx = x - layout.cabinet_center.x;
    let dy = y - layout.cabinet_center.y;
    if dx * dx + dy * dy <= layout.cabinet_radius * layout.cabinet_radius {
        return Some(OrganCanvasAction::ToggleRotarySpeed);
    }
    None
}
