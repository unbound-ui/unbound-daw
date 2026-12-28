use unbound_daw_core::audio_clip::AudioFadeCurve;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::timeline_elastic::{
    CrossfadeOverlapRegion, ElasticClipOverlayModel, ElasticOverlayError,
};
use crate::views::viewmodel::TimelineViewState;

pub const FADE_CURVE_SAMPLE_SEGMENTS: usize = 12;
pub const FADE_HANDLE_RADIUS_PX: f32 = 5.5;
pub const CURVATURE_HANDLE_RADIUS_PX: f32 = 4.5;
pub const MIN_CURVATURE: f32 = -1.0;
pub const MAX_CURVATURE: f32 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FadeHandleGeometry {
    pub fade_in_handle: Vec2,
    pub fade_out_handle: Vec2,
    pub fade_in_curve_handle: Option<Vec2>,
    pub fade_out_curve_handle: Option<Vec2>,
    pub fade_in_width_px: f32,
    pub fade_out_width_px: f32,
}

pub fn evaluate_curved_fade(curve: AudioFadeCurve, curvature: f32, t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    let base = match curve {
        AudioFadeCurve::Linear => x,
        AudioFadeCurve::EqualPower => (x * std::f32::consts::FRAC_PI_2).sin(),
        AudioFadeCurve::Exponential => x * x,
    };
    let c = curvature.clamp(MIN_CURVATURE, MAX_CURVATURE);
    if c.abs() <= 1e-4 {
        return base;
    }
    let exponent = 2.0_f32.powf(-c * 1.5);
    base.clamp(0.0, 1.0).powf(exponent)
}

pub fn compute_fade_handle_geometry(
    model: &ElasticClipOverlayModel,
    clip_rect: Rect,
    view_state: &TimelineViewState,
) -> FadeHandleGeometry {
    let px_per_tick = view_state.pixels_per_tick.max(1e-4);
    let max_w = clip_rect.size.x.max(0.0);
    let fade_in_width_px = ((model.fade_in_ticks as f32) * px_per_tick).clamp(0.0, max_w);
    let fade_out_width_px = ((model.fade_out_ticks as f32) * px_per_tick)
        .clamp(0.0, (max_w - fade_in_width_px).max(0.0));

    let fade_in_x = clip_rect.origin.x + fade_in_width_px;
    let fade_out_x = clip_rect.origin.x + clip_rect.size.x - fade_out_width_px;
    let top_y = clip_rect.origin.y + 6.0;

    let fade_in_curve_handle = if fade_in_width_px >= 12.0 {
        let mid_env = evaluate_curved_fade(model.fade_curve, model.fade_in_curvature, 0.5);
        Some(Vec2::new(
            clip_rect.origin.x + fade_in_width_px * 0.5,
            clip_rect.origin.y + (1.0 - mid_env) * clip_rect.size.y,
        ))
    } else {
        None
    };

    let fade_out_curve_handle = if fade_out_width_px >= 12.0 {
        let mid_env = evaluate_curved_fade(model.fade_curve, model.fade_out_curvature, 0.5);
        Some(Vec2::new(
            fade_out_x + fade_out_width_px * 0.5,
            clip_rect.origin.y + (1.0 - mid_env) * clip_rect.size.y,
        ))
    } else {
        None
    };

    FadeHandleGeometry {
        fade_in_handle: Vec2::new(fade_in_x, top_y),
        fade_out_handle: Vec2::new(fade_out_x, top_y),
        fade_in_curve_handle,
        fade_out_curve_handle,
        fade_in_width_px,
        fade_out_width_px,
    }
}

pub fn preview_fade_in_drag(
    model: &ElasticClipOverlayModel,
    candidate_fade_in_ticks: u64,
) -> Result<u64, ElasticOverlayError> {
    if candidate_fade_in_ticks.saturating_add(model.fade_out_ticks) > model.clip_duration_ticks {
        return Err(ElasticOverlayError::FadeExceedsClipDuration {
            fade_in_ticks: candidate_fade_in_ticks,
            fade_out_ticks: model.fade_out_ticks,
            clip_duration_ticks: model.clip_duration_ticks,
        });
    }
    Ok(candidate_fade_in_ticks)
}

pub fn preview_fade_out_drag(
    model: &ElasticClipOverlayModel,
    candidate_fade_out_ticks: u64,
) -> Result<u64, ElasticOverlayError> {
    if model.fade_in_ticks.saturating_add(candidate_fade_out_ticks) > model.clip_duration_ticks {
        return Err(ElasticOverlayError::FadeExceedsClipDuration {
            fade_in_ticks: model.fade_in_ticks,
            fade_out_ticks: candidate_fade_out_ticks,
            clip_duration_ticks: model.clip_duration_ticks,
        });
    }
    Ok(candidate_fade_out_ticks)
}

pub fn preview_curvature_drag(candidate_curvature: f32) -> Result<f32, ElasticOverlayError> {
    if !candidate_curvature.is_finite() {
        return Err(ElasticOverlayError::InvalidCurvature(candidate_curvature));
    }
    Ok(candidate_curvature.clamp(MIN_CURVATURE, MAX_CURVATURE))
}

pub fn fade_shade_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([10, 14, 24, 148])
    } else {
        Draw2dColor::Rgba([241, 245, 249, 168])
    }
}

pub fn fade_stroke_color(is_dark: bool, active: bool) -> Draw2dColor {
    match (is_dark, active) {
        (true, true) => Draw2dColor::Rgba([56, 189, 248, 255]),
        (true, false) => Draw2dColor::Rgba([148, 210, 255, 225]),
        (false, true) => Draw2dColor::Rgba([2, 132, 199, 255]),
        (false, false) => Draw2dColor::Rgba([3, 105, 161, 220]),
    }
}

pub fn crossfade_fill_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([245, 158, 11, 56])
    } else {
        Draw2dColor::Rgba([217, 119, 6, 42])
    }
}

pub fn crossfade_stroke_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([251, 191, 36, 235])
    } else {
        Draw2dColor::Rgba([180, 83, 9, 230])
    }
}

pub fn push_fade_overlay_commands(
    cmds: &mut Vec<Draw2dCommand>,
    model: &ElasticClipOverlayModel,
    clip_rect: Rect,
    view_state: &TimelineViewState,
    is_dark: bool,
    active_fade_in: bool,
    active_fade_out: bool,
) {
    if clip_rect.size.x <= 2.0 || clip_rect.size.y <= 6.0 {
        return;
    }

    let geom = compute_fade_handle_geometry(model, clip_rect, view_state);
    let shade = fade_shade_color(is_dark);

    if geom.fade_in_width_px > 1.0 {
        push_single_fade_envelope(
            cmds,
            clip_rect.origin.x,
            geom.fade_in_width_px,
            clip_rect.origin.y,
            clip_rect.size.y,
            model.fade_curve,
            model.fade_in_curvature,
            true,
            shade,
            fade_stroke_color(is_dark, active_fade_in),
        );
    }

    if geom.fade_out_width_px > 1.0 {
        push_single_fade_envelope(
            cmds,
            clip_rect.origin.x + clip_rect.size.x - geom.fade_out_width_px,
            geom.fade_out_width_px,
            clip_rect.origin.y,
            clip_rect.size.y,
            model.fade_curve,
            model.fade_out_curvature,
            false,
            shade,
            fade_stroke_color(is_dark, active_fade_out),
        );
    }

    for crossfade in &model.crossfades {
        push_crossfade_overlap(cmds, crossfade, clip_rect, view_state, is_dark);
    }

    push_handle_knob(
        cmds,
        geom.fade_in_handle,
        FADE_HANDLE_RADIUS_PX,
        fade_stroke_color(is_dark, active_fade_in),
        is_dark,
    );
    push_handle_knob(
        cmds,
        geom.fade_out_handle,
        FADE_HANDLE_RADIUS_PX,
        fade_stroke_color(is_dark, active_fade_out),
        is_dark,
    );

    if let Some(curve_pt) = geom.fade_in_curve_handle {
        push_handle_knob(
            cmds,
            curve_pt,
            CURVATURE_HANDLE_RADIUS_PX,
            fade_stroke_color(is_dark, active_fade_in),
            is_dark,
        );
    }
    if let Some(curve_pt) = geom.fade_out_curve_handle {
        push_handle_knob(
            cmds,
            curve_pt,
            CURVATURE_HANDLE_RADIUS_PX,
            fade_stroke_color(is_dark, active_fade_out),
            is_dark,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn push_single_fade_envelope(
    cmds: &mut Vec<Draw2dCommand>,
    x_start: f32,
    width_px: f32,
    top_y: f32,
    height_px: f32,
    curve: AudioFadeCurve,
    curvature: f32,
    is_fade_in: bool,
    shade: Draw2dColor,
    stroke: Draw2dColor,
) {
    let seg_w = width_px / FADE_CURVE_SAMPLE_SEGMENTS as f32;
    let mut prev = Vec2::ZERO;
    for i in 0..=FADE_CURVE_SAMPLE_SEGMENTS {
        let frac = i as f32 / FADE_CURVE_SAMPLE_SEGMENTS as f32;
        let x = x_start + frac * width_px;
        let env = if is_fade_in {
            evaluate_curved_fade(curve, curvature, frac)
        } else {
            evaluate_curved_fade(curve, curvature, 1.0 - frac)
        };
        let y = top_y + (1.0 - env) * height_px;
        let cur = Vec2::new(x, y);
        if i > 0 {
            let shade_h = ((prev.y + cur.y) * 0.5 - top_y).clamp(0.0, height_px);
            if shade_h > 0.5 {
                cmds.push(Draw2dCommand::Rect {
                    rect: Rect::new(prev.x, top_y, seg_w.max(1.0), shade_h),
                    fill: shade,
                    stroke: Draw2dColor::Token(Token::NONE),
                    stroke_width: 0.0,
                    opacity: 0.72,
                });
            }
            cmds.push(Draw2dCommand::Line {
                start: prev,
                end: cur,
                color: stroke,
                width: 1.8,
                opacity: 1.0,
            });
        }
        prev = cur;
    }
}

fn push_crossfade_overlap(
    cmds: &mut Vec<Draw2dCommand>,
    region: &CrossfadeOverlapRegion,
    clip_rect: Rect,
    view_state: &TimelineViewState,
    is_dark: bool,
) {
    if region.end_tick <= region.start_tick {
        return;
    }
    let clip_right = clip_rect.origin.x + clip_rect.size.x;
    let x0 = view_state
        .tick_to_x(region.start_tick)
        .clamp(clip_rect.origin.x, clip_right);
    let x1 = view_state
        .tick_to_x(region.end_tick)
        .clamp(clip_rect.origin.x, clip_right);
    let w = x1 - x0;
    if w <= 1.5 {
        return;
    }

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(x0, clip_rect.origin.y, w, clip_rect.size.y),
        fill: crossfade_fill_color(is_dark),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 0.9,
    });

    let stroke = crossfade_stroke_color(is_dark);
    let steps = 8usize;
    let mut prev_a = Vec2::ZERO;
    let mut prev_b = Vec2::ZERO;
    for i in 0..=steps {
        let frac = i as f32 / steps as f32;
        let x = x0 + frac * w;
        let env_in = evaluate_curved_fade(region.curve, 0.0, frac);
        let env_out = evaluate_curved_fade(region.curve, 0.0, 1.0 - frac);
        let cur_a = Vec2::new(x, clip_rect.origin.y + (1.0 - env_in) * clip_rect.size.y);
        let cur_b = Vec2::new(x, clip_rect.origin.y + (1.0 - env_out) * clip_rect.size.y);
        if i > 0 {
            cmds.push(Draw2dCommand::Line {
                start: prev_a,
                end: cur_a,
                color: stroke,
                width: 1.5,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::Line {
                start: prev_b,
                end: cur_b,
                color: stroke,
                width: 1.5,
                opacity: 1.0,
            });
        }
        prev_a = cur_a;
        prev_b = cur_b;
    }
}

fn push_handle_knob(
    cmds: &mut Vec<Draw2dCommand>,
    center: Vec2,
    radius: f32,
    accent: Draw2dColor,
    is_dark: bool,
) {
    let border = if is_dark {
        Draw2dColor::Rgba([15, 23, 42, 255])
    } else {
        Draw2dColor::Rgba([255, 255, 255, 255])
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            center.x - radius,
            center.y - radius,
            radius * 2.0,
            radius * 2.0,
        ),
        radii: [radius; 4],
        fill: accent,
        stroke: border,
        stroke_width: 1.4,
        opacity: 1.0,
    });
}
