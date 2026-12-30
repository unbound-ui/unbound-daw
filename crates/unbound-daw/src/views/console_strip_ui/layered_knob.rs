use std::f32::consts::PI;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::console_strip_ui::state::ConsoleKnobId;
use crate::views::console_strip_ui::theme_bridge::ConsoleStripPalette;
use crate::views::studio_theme::palette::Rgba8;

pub const FINE_DRAG_MULTIPLIER: f32 = 0.1;
pub const WHEEL_COARSE_STEP: f32 = 0.04;

const START_ANGLE_DEG: f32 = 135.0;
const SWEEP_ANGLE_DEG: f32 = 270.0;
const ARC_SEGMENTS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KnobHitZone {
    InnerCore,
    OuterRing,
}

#[derive(Debug, Clone)]
pub enum LayeredKnobKind {
    Concentric {
        outer_norm: f32,
        inner_norm: f32,
        outer_readout: String,
        inner_readout: String,
    },
    Stepped {
        step_index: usize,
        step_count: usize,
        active_label: String,
    },
}

#[derive(Debug, Clone)]
pub struct LayeredKnobSpec {
    pub id: ConsoleKnobId,
    pub title: &'static str,
    pub center: Vec2,
    pub outer_radius: f32,
    pub inner_radius: f32,
    pub kind: LayeredKnobKind,
    pub accent: Rgba8,
    pub hovered_zone: Option<KnobHitZone>,
    pub active_zone: Option<KnobHitZone>,
    pub bypassed: bool,
    pub accessible_name: &'static str,
}

#[must_use]
pub fn hit_test_layered_knob(spec: &LayeredKnobSpec, point: Vec2) -> Option<KnobHitZone> {
    let dx = point.x - spec.center.x;
    let dy = point.y - spec.center.y;
    let dist = (dx * dx + dy * dy).sqrt();
    if dist <= spec.inner_radius {
        Some(KnobHitZone::InnerCore)
    } else if dist <= spec.outer_radius + 3.0 {
        Some(KnobHitZone::OuterRing)
    } else {
        None
    }
}

#[must_use]
pub fn apply_vertical_drag(
    current_norm: f32,
    delta_y_px: f32,
    drag_span_px: f32,
    fine: bool,
) -> f32 {
    if !current_norm.is_finite() || !delta_y_px.is_finite() || drag_span_px <= 0.0 {
        return current_norm.clamp(0.0, 1.0);
    }
    let scale = if fine { FINE_DRAG_MULTIPLIER } else { 1.0 };
    let delta = (-delta_y_px / drag_span_px) * scale;
    (current_norm + delta).clamp(0.0, 1.0)
}

#[must_use]
pub fn apply_wheel_step(current_norm: f32, wheel_steps: f32, fine: bool) -> f32 {
    if !current_norm.is_finite() || !wheel_steps.is_finite() {
        return current_norm.clamp(0.0, 1.0);
    }
    let scale = if fine { FINE_DRAG_MULTIPLIER } else { 1.0 };
    (current_norm + wheel_steps * WHEEL_COARSE_STEP * scale).clamp(0.0, 1.0)
}

#[must_use]
pub fn snap_stepped_detent(norm: f32, step_count: usize) -> usize {
    if step_count <= 1 {
        return 0;
    }
    let clamped = norm.clamp(0.0, 1.0);
    let max_idx = step_count - 1;
    (clamped * max_idx as f32)
        .round()
        .clamp(0.0, max_idx as f32) as usize
}

fn norm_to_radians(norm: f32) -> f32 {
    (START_ANGLE_DEG + norm.clamp(0.0, 1.0) * SWEEP_ANGLE_DEG) * PI / 180.0
}

fn arc_points(center: Vec2, radius: f32, start_norm: f32, end_norm: f32) -> Vec<Vec2> {
    let steps = ARC_SEGMENTS.max(2);
    let mut pts = Vec::with_capacity(steps + 1);
    let a0 = norm_to_radians(start_norm);
    let a1 = norm_to_radians(end_norm);
    for idx in 0..=steps {
        let t = idx as f32 / steps as f32;
        let angle = a0 + (a1 - a0) * t;
        pts.push(Vec2::new(
            center.x + radius * angle.cos(),
            center.y + radius * angle.sin(),
        ));
    }
    pts
}

pub fn draw_layered_knob(
    cmds: &mut Vec<Draw2dCommand>,
    spec: &LayeredKnobSpec,
    palette: ConsoleStripPalette,
) {
    let accent = if spec.bypassed {
        palette.bypass_muted
    } else {
        spec.accent
    };
    let outer_highlighted = matches!(
        spec.active_zone.or(spec.hovered_zone),
        Some(KnobHitZone::OuterRing)
    );
    let inner_highlighted = matches!(
        spec.active_zone.or(spec.hovered_zone),
        Some(KnobHitZone::InnerCore)
    );

    let title_w = (spec.outer_radius * 3.1).max(66.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            spec.center.x - title_w * 0.5,
            spec.center.y - spec.outer_radius - 17.0,
            title_w,
            13.0,
        ),
        spec.title,
        9.5,
        palette.text_secondary.to_draw2d(),
    ));

    match &spec.kind {
        LayeredKnobKind::Concentric {
            outer_norm,
            inner_norm,
            outer_readout,
            inner_readout,
        } => {
            let arc_r = spec.outer_radius + 3.0;
            cmds.push(Draw2dCommand::Polyline {
                points: arc_points(spec.center, arc_r, 0.0, 1.0),
                color: palette.knob_arc_bg.to_draw2d(),
                width: 2.0,
                closed: false,
                opacity: 0.75,
            });
            cmds.push(Draw2dCommand::Polyline {
                points: arc_points(spec.center, arc_r, 0.0, *outer_norm),
                color: if outer_highlighted {
                    palette.knob_outer_active.to_draw2d()
                } else {
                    accent.to_draw2d()
                },
                width: 2.4,
                closed: false,
                opacity: 1.0,
            });

            cmds.push(Draw2dCommand::Circle {
                center: spec.center,
                radius: spec.outer_radius,
                fill: palette.knob_outer_ring.to_draw2d(),
                stroke: if outer_highlighted {
                    palette.focus_ring.to_draw2d()
                } else {
                    palette.chassis_border.to_draw2d()
                },
                stroke_width: if outer_highlighted { 1.8 } else { 1.1 },
                opacity: 1.0,
            });

            let outer_angle = norm_to_radians(*outer_norm);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(
                    spec.center.x + (spec.inner_radius + 1.5) * outer_angle.cos(),
                    spec.center.y + (spec.inner_radius + 1.5) * outer_angle.sin(),
                ),
                end: Vec2::new(
                    spec.center.x + (spec.outer_radius - 1.5) * outer_angle.cos(),
                    spec.center.y + (spec.outer_radius - 1.5) * outer_angle.sin(),
                ),
                color: accent.to_draw2d(),
                width: 2.2,
                opacity: 1.0,
            });

            cmds.push(Draw2dCommand::Circle {
                center: spec.center,
                radius: spec.inner_radius,
                fill: palette.knob_inner_cap.to_draw2d(),
                stroke: if inner_highlighted {
                    palette.knob_inner_active.to_draw2d()
                } else {
                    palette.section_border.to_draw2d()
                },
                stroke_width: if inner_highlighted { 1.9 } else { 1.1 },
                opacity: 1.0,
            });

            let inner_angle = norm_to_radians(*inner_norm);
            cmds.push(Draw2dCommand::Line {
                start: spec.center,
                end: Vec2::new(
                    spec.center.x + (spec.inner_radius - 2.0) * inner_angle.cos(),
                    spec.center.y + (spec.inner_radius - 2.0) * inner_angle.sin(),
                ),
                color: palette.knob_pointer.to_draw2d(),
                width: 2.0,
                opacity: 1.0,
            });

            cmds.push(Draw2dCommand::Circle {
                center: spec.center,
                radius: 2.2,
                fill: accent.to_draw2d(),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });

            cmds.push(Draw2dCommand::text(
                Rect::new(
                    spec.center.x - title_w * 0.5,
                    spec.center.y + spec.outer_radius + 5.0,
                    title_w,
                    12.0,
                ),
                inner_readout.clone(),
                9.2,
                palette.text_primary.to_draw2d(),
            ));

            cmds.push(Draw2dCommand::text(
                Rect::new(
                    spec.center.x - title_w * 0.5,
                    spec.center.y + spec.outer_radius + 17.0,
                    title_w,
                    11.0,
                ),
                outer_readout.clone(),
                8.5,
                palette.text_secondary.to_draw2d(),
            ));
        }
        LayeredKnobKind::Stepped {
            step_index,
            step_count,
            active_label,
        } => {
            let max_idx = (*step_count).saturating_sub(1).max(1);
            let norm = (*step_index).min(max_idx) as f32 / max_idx as f32;

            for idx in 0..(*step_count).max(2) {
                let tick_norm = idx as f32 / max_idx as f32;
                let angle = norm_to_radians(tick_norm);
                let is_active = idx == *step_index;
                cmds.push(Draw2dCommand::Line {
                    start: Vec2::new(
                        spec.center.x + (spec.outer_radius + 1.5) * angle.cos(),
                        spec.center.y + (spec.outer_radius + 1.5) * angle.sin(),
                    ),
                    end: Vec2::new(
                        spec.center.x + (spec.outer_radius + 5.5) * angle.cos(),
                        spec.center.y + (spec.outer_radius + 5.5) * angle.sin(),
                    ),
                    color: if is_active {
                        accent.to_draw2d()
                    } else {
                        palette.knob_detent.to_draw2d()
                    },
                    width: if is_active { 2.4 } else { 1.3 },
                    opacity: 1.0,
                });
            }

            cmds.push(Draw2dCommand::Circle {
                center: spec.center,
                radius: spec.outer_radius - 1.5,
                fill: palette.knob_inner_cap.to_draw2d(),
                stroke: if outer_highlighted || inner_highlighted {
                    palette.focus_ring.to_draw2d()
                } else {
                    palette.chassis_border.to_draw2d()
                },
                stroke_width: 1.4,
                opacity: 1.0,
            });

            let angle = norm_to_radians(norm);
            cmds.push(Draw2dCommand::Line {
                start: spec.center,
                end: Vec2::new(
                    spec.center.x + (spec.outer_radius - 4.0) * angle.cos(),
                    spec.center.y + (spec.outer_radius - 4.0) * angle.sin(),
                ),
                color: accent.to_draw2d(),
                width: 2.3,
                opacity: 1.0,
            });

            cmds.push(Draw2dCommand::text(
                Rect::new(
                    spec.center.x - title_w * 0.5,
                    spec.center.y + spec.outer_radius + 6.0,
                    title_w,
                    12.5,
                ),
                active_label.clone(),
                9.4,
                palette.text_primary.to_draw2d(),
            ));
        }
    }
}
