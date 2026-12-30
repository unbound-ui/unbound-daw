use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use crate::views::timeline_ripple_toolbar_ui::copy::UI_COPY_CATALOG;
use crate::views::timeline_ripple_toolbar_ui::state::{
    RippleToolbarAction, RippleToolbarRect, RippleToolbarRenderStats, RippleToolbarViewState,
    ToolbarFadeShape, ToolbarScopeMode,
};

pub const MAX_RIPPLE_TOOLBAR_PRIMITIVES: usize = 1150;
pub const CURVE_SAMPLE_SEGMENTS: usize = 24;
pub const SLOT_SCOPE_OFF: usize = 0;
pub const SLOT_SCOPE_SINGLE: usize = 1;
pub const SLOT_SCOPE_GROUP: usize = 2;
pub const SLOT_SCOPE_ALL: usize = 3;
pub const SLOT_FADE_LINEAR: usize = 4;
pub const SLOT_FADE_EQUAL_POWER: usize = 5;
pub const SLOT_FADE_LOGARITHMIC: usize = 6;
pub const SLOT_FADE_EXPONENTIAL: usize = 7;
pub const SLOT_FADE_SCURVE: usize = 8;
pub const SLOT_TENSION_SLIDER: usize = 9;
pub const SLOT_PROTECT_TOGGLE: usize = 10;
pub const SLOT_UNDO_BUTTON: usize = 11;
pub const SLOT_CURVE_PREVIEW: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RippleToolbarThemeColors {
    pub theme_id: DawThemeId,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub overlay_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub control_border: Rgba8,
    pub divider: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_error: Rgba8,
}

impl RippleToolbarThemeColors {
    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        Self {
            theme_id: tokens.id,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            overlay_bg: tokens.surface.overlay,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            control_border: tokens.border.control_border,
            divider: tokens.border.divider,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_error: tokens.status.error,
        }
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }
}

#[must_use]
pub const fn resolve_theme_id(active_theme_index: usize) -> DawThemeId {
    DawThemeId::ALL[active_theme_index % DawThemeId::ALL.len()]
}

#[must_use]
pub fn scope_label(scope: ToolbarScopeMode) -> &'static str {
    match scope {
        ToolbarScopeMode::Off => UI_COPY_CATALOG.scope_off,
        ToolbarScopeMode::SingleTrack => UI_COPY_CATALOG.scope_single,
        ToolbarScopeMode::LockedGroup => UI_COPY_CATALOG.scope_group,
        ToolbarScopeMode::AllUnlockedTracks => UI_COPY_CATALOG.scope_all,
    }
}

#[must_use]
pub fn fade_label(shape: ToolbarFadeShape) -> &'static str {
    match shape {
        ToolbarFadeShape::Linear => UI_COPY_CATALOG.fade_linear,
        ToolbarFadeShape::EqualPower => UI_COPY_CATALOG.fade_equal_power,
        ToolbarFadeShape::Logarithmic => UI_COPY_CATALOG.fade_logarithmic,
        ToolbarFadeShape::Exponential => UI_COPY_CATALOG.fade_exponential,
        ToolbarFadeShape::SCurve => UI_COPY_CATALOG.fade_scurve,
    }
}

#[must_use]
pub fn sample_fade_curve(shape: ToolbarFadeShape, tension_normalized: f32, progress: f32) -> f32 {
    let t = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let tension = if tension_normalized.is_finite() {
        tension_normalized.clamp(0.0, 1.0)
    } else {
        0.5
    };
    let raw = match shape {
        ToolbarFadeShape::Linear => t,
        ToolbarFadeShape::EqualPower => (t * core::f32::consts::FRAC_PI_2).sin(),
        ToolbarFadeShape::Logarithmic => {
            let k = 1.0 + tension * 8.0;
            (1.0 + k * t).ln() / (1.0 + k).ln()
        }
        ToolbarFadeShape::Exponential => {
            let power = 1.5 + tension * 3.0;
            t.powf(power)
        }
        ToolbarFadeShape::SCurve => {
            let s = t * t * (3.0 - 2.0 * t);
            let blend = 0.35 + tension * 0.65;
            s * blend + t * (1.0 - blend)
        }
    };
    raw.clamp(0.0, 1.0)
}

fn safe_rect(x: f32, y: f32, width: f32, height: f32) -> RippleToolbarRect {
    let sx = if x.is_finite() { x } else { 0.0 };
    let sy = if y.is_finite() { y } else { 0.0 };
    let sw = if width.is_finite() {
        width.max(0.0)
    } else {
        0.0
    };
    let sh = if height.is_finite() {
        height.max(0.0)
    } else {
        0.0
    };
    RippleToolbarRect::new(sx, sy, sw, sh)
}

fn compute_slots(bounds: &RippleToolbarRect) -> Vec<RippleToolbarRect> {
    let safe_w = if bounds.width.is_finite() {
        bounds.width.max(1.0)
    } else {
        1.0
    };
    let safe_h = if bounds.height.is_finite() {
        bounds.height.max(1.0)
    } else {
        1.0
    };
    let pad = (safe_w * 0.015).clamp(2.0, 10.0);
    let inner_w = (safe_w - pad * 2.0).max(1.0);
    let inner_x = bounds.x + pad;
    let gap = (inner_w * 0.008).clamp(1.0, 6.0);
    let row_gap = (safe_h * 0.06).clamp(2.0, 8.0);
    let header_h = (safe_h * 0.2).clamp(12.0, 22.0);
    let row_h = ((safe_h - pad * 2.0 - header_h - row_gap * 2.0) * 0.5).clamp(14.0, 32.0);
    let row1_y = (bounds.y + pad + header_h + row_gap * 0.5).min(bounds.y + safe_h - row_h);
    let row2_y = (row1_y + row_h + row_gap).min(bounds.y + safe_h - row_h);

    let scope_total_w = (inner_w * 0.48).max(1.0);
    let scope_btn_w = ((scope_total_w - gap * 3.0) / 4.0).max(1.0);
    let mut slots = Vec::with_capacity(13);
    for idx in 0..4 {
        let bx = inner_x + idx as f32 * (scope_btn_w + gap);
        slots.push(safe_rect(bx, row1_y, scope_btn_w, row_h));
    }

    let right_x = inner_x + scope_total_w + gap * 2.0;
    let right_w = (inner_x + inner_w - right_x).max(1.0);
    let action_btn_w = ((right_w - gap) / 2.0).max(1.0);
    let protect_rect = safe_rect(right_x, row1_y, action_btn_w, row_h);
    let undo_rect = safe_rect(right_x + action_btn_w + gap, row1_y, action_btn_w, row_h);

    let fade_total_w = (inner_w * 0.54).max(1.0);
    let fade_btn_w = ((fade_total_w - gap * 4.0) / 5.0).max(1.0);
    for idx in 0..5 {
        let bx = inner_x + idx as f32 * (fade_btn_w + gap);
        slots.push(safe_rect(bx, row2_y, fade_btn_w, row_h));
    }

    let slider_x = inner_x + fade_total_w + gap * 2.0;
    let remain_w = (inner_x + inner_w - slider_x).max(1.0);
    let preview_w = (remain_w * 0.36).clamp(1.0, 96.0);
    let slider_w = (remain_w - preview_w - gap).max(1.0);
    let slider_rect = safe_rect(slider_x, row2_y, slider_w, row_h);
    let preview_rect = safe_rect(slider_x + slider_w + gap, row2_y, preview_w, row_h);

    slots.push(slider_rect);
    slots.push(protect_rect);
    slots.push(undo_rect);
    slots.push(preview_rect);
    slots
}

fn to_draw_rect(r: &RippleToolbarRect) -> Rect {
    Rect::new(r.x, r.y, r.width.max(0.0), r.height.max(0.0))
}

#[must_use]
pub fn build_ripple_toolbar_draw2d(
    bounds: RippleToolbarRect,
    state: &RippleToolbarViewState,
) -> (Vec<Draw2dCommand>, RippleToolbarRenderStats) {
    let colors = RippleToolbarThemeColors::for_theme(resolve_theme_id(state.active_theme_index));
    let slots = compute_slots(&bounds);
    let mut cmds = Vec::with_capacity(96);
    let mut text_count: usize = 0;
    let mut button_count: usize = 0;

    let bg_rect = safe_rect(bounds.x, bounds.y, bounds.width, bounds.height);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: to_draw_rect(&bg_rect),
        radii: [6.0; 4],
        fill: RippleToolbarThemeColors::draw2d(colors.panel_bg),
        stroke: RippleToolbarThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pad = (bg_rect.width * 0.015).clamp(2.0, 10.0);
    let header_y = bg_rect.y + pad * 0.5;
    let title_w = (bg_rect.width * 0.45).max(1.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(bg_rect.x + pad, header_y, title_w, 16.0),
        UI_COPY_CATALOG.title,
        12.0,
        RippleToolbarThemeColors::draw2d(colors.text_primary),
    ));
    text_count += 1;

    let (status_text, status_color) = if state.locked_clip_warning {
        (UI_COPY_CATALOG.status_locked_warning, colors.status_warning)
    } else {
        (UI_COPY_CATALOG.status_ready, colors.status_success)
    };
    let status_w = (bg_rect.width * 0.48).max(1.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(bg_rect.right() - pad - status_w, header_y, status_w, 16.0),
        status_text,
        10.5,
        RippleToolbarThemeColors::draw2d(status_color),
    ));
    text_count += 1;

    let divider_y = header_y + 18.0;
    if divider_y < bg_rect.bottom() {
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(bg_rect.x + pad, divider_y),
            end: Vec2::new((bg_rect.right() - pad).max(bg_rect.x + pad), divider_y),
            color: RippleToolbarThemeColors::draw2d(colors.divider),
            width: 1.0,
            opacity: 1.0,
        });
    }

    for (idx, scope) in ToolbarScopeMode::ALL.iter().copied().enumerate() {
        if let Some(rect) = slots.get(idx) {
            let active = state.scope_mode == scope;
            let (fill, stroke, text_col) = if active {
                let active_fill = match scope {
                    ToolbarScopeMode::LockedGroup => colors.status_warning,
                    ToolbarScopeMode::Off => colors.card_bg,
                    ToolbarScopeMode::SingleTrack | ToolbarScopeMode::AllUnlockedTracks => {
                        colors.accent_primary
                    }
                };
                let active_text = match scope {
                    ToolbarScopeMode::Off => colors.text_primary,
                    _ => colors.text_on_accent,
                };
                (active_fill, colors.selection_border, active_text)
            } else {
                (
                    colors.card_bg,
                    colors.control_border,
                    colors.text_secondary,
                )
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: to_draw_rect(rect),
                radii: [4.0; 4],
                fill: RippleToolbarThemeColors::draw2d(fill),
                stroke: if active {
                    RippleToolbarThemeColors::draw2d(stroke)
                } else {
                    Draw2dColor::Token(Token::NONE)
                },
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(rect.x + 2.0, rect.y + 4.0, (rect.width - 4.0).max(1.0), 14.0),
                scope_label(scope),
                10.5,
                RippleToolbarThemeColors::draw2d(text_col),
            ));
            button_count += 1;
            text_count += 1;
        }
    }

    if let Some(protect_rect) = slots.get(SLOT_PROTECT_TOGGLE) {
        let active = state.ripple_protected;
        let fill = if active {
            colors.accent_soft
        } else {
            colors.card_bg
        };
        let stroke = if active {
            colors.accent_primary
        } else {
            colors.control_border
        };
        let text_col = if active {
            colors.text_primary
        } else {
            colors.text_secondary
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: to_draw_rect(protect_rect),
            radii: [4.0; 4],
            fill: RippleToolbarThemeColors::draw2d(fill),
            stroke: RippleToolbarThemeColors::draw2d(stroke),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                protect_rect.x + 3.0,
                protect_rect.y + 4.0,
                (protect_rect.width - 6.0).max(1.0),
                14.0,
            ),
            UI_COPY_CATALOG.protect_toggle,
            10.5,
            RippleToolbarThemeColors::draw2d(text_col),
        ));
        button_count += 1;
        text_count += 1;
    }

    if let Some(undo_rect) = slots.get(SLOT_UNDO_BUTTON) {
        let enabled = state.pending_undo_count > 0;
        let fill = if enabled {
            colors.selection_fill
        } else {
            colors.overlay_bg
        };
        let text_col = if enabled {
            colors.text_primary
        } else {
            colors.text_disabled
        };
        let label = format!("{} ({})", UI_COPY_CATALOG.undo_button, state.pending_undo_count);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: to_draw_rect(undo_rect),
            radii: [4.0; 4],
            fill: RippleToolbarThemeColors::draw2d(fill),
            stroke: if enabled {
                RippleToolbarThemeColors::draw2d(colors.selection_border)
            } else {
                Draw2dColor::Token(Token::NONE)
            },
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                undo_rect.x + 3.0,
                undo_rect.y + 4.0,
                (undo_rect.width - 6.0).max(1.0),
                14.0,
            ),
            label,
            10.0,
            RippleToolbarThemeColors::draw2d(text_col),
        ));
        button_count += 1;
        text_count += 1;
    }

    for (idx, shape) in ToolbarFadeShape::ALL.iter().copied().enumerate() {
        let slot_idx = SLOT_FADE_LINEAR + idx;
        if let Some(rect) = slots.get(slot_idx) {
            let active = state.fade_shape == shape;
            let fill = if active {
                colors.accent_primary
            } else {
                colors.card_bg
            };
            let text_col = if active {
                colors.text_on_accent
            } else {
                colors.text_secondary
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: to_draw_rect(rect),
                radii: [4.0; 4],
                fill: RippleToolbarThemeColors::draw2d(fill),
                stroke: if active {
                    RippleToolbarThemeColors::draw2d(colors.selection_border)
                } else {
                    Draw2dColor::Token(Token::NONE)
                },
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(rect.x + 2.0, rect.y + 4.0, (rect.width - 4.0).max(1.0), 14.0),
                fade_label(shape),
                10.0,
                RippleToolbarThemeColors::draw2d(text_col),
            ));
            button_count += 1;
            text_count += 1;
        }
    }

    let tension = state.clamped_tension();
    if let Some(slider_rect) = slots.get(SLOT_TENSION_SLIDER) {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: to_draw_rect(slider_rect),
            radii: [4.0; 4],
            fill: RippleToolbarThemeColors::draw2d(colors.lcd_bg),
            stroke: RippleToolbarThemeColors::draw2d(colors.lcd_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        let track_y = slider_rect.y + slider_rect.height * 0.5;
        let track_l = slider_rect.x + 4.0;
        let track_r = (slider_rect.right() - 4.0).max(track_l);
        let knob_x = track_l + (track_r - track_l) * tension;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(track_l, track_y),
            end: Vec2::new(track_r, track_y),
            color: RippleToolbarThemeColors::draw2d(colors.border_strong),
            width: 2.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(track_l, track_y),
            end: Vec2::new(knob_x, track_y),
            color: RippleToolbarThemeColors::draw2d(colors.accent_primary),
            width: 2.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(knob_x, track_y),
            radius: 4.0,
            fill: RippleToolbarThemeColors::draw2d(colors.accent_primary),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        let tension_label = format!("{} {}%", UI_COPY_CATALOG.fade_section_title, (tension * 100.0).round() as i32);
        cmds.push(Draw2dCommand::text(
            Rect::new(slider_rect.x + 4.0, slider_rect.y + 2.0, (slider_rect.width - 8.0).max(1.0), 12.0),
            tension_label,
            8.5,
            RippleToolbarThemeColors::draw2d(colors.text_secondary),
        ));
        text_count += 1;
    }

    let mut curve_sample_count: usize = 0;
    if let Some(preview_rect) = slots.get(SLOT_CURVE_PREVIEW) {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: to_draw_rect(preview_rect),
            radii: [4.0; 4],
            fill: RippleToolbarThemeColors::draw2d(colors.lcd_bg),
            stroke: RippleToolbarThemeColors::draw2d(colors.lcd_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        let px0 = preview_rect.x + 2.0;
        let py0 = preview_rect.y + 2.0;
        let pw = (preview_rect.width - 4.0).max(1.0);
        let ph = (preview_rect.height - 4.0).max(1.0);
        let mut prev_x = px0;
        let mut prev_y = py0 + ph * (1.0 - sample_fade_curve(state.fade_shape, tension, 0.0));
        for step in 1..=CURVE_SAMPLE_SEGMENTS {
            let p = step as f32 / CURVE_SAMPLE_SEGMENTS as f32;
            let cx = px0 + pw * p;
            let cy = py0 + ph * (1.0 - sample_fade_curve(state.fade_shape, tension, p));
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(prev_x, prev_y),
                end: Vec2::new(cx, cy),
                color: RippleToolbarThemeColors::draw2d(colors.accent_primary),
                width: 1.5,
                opacity: 1.0,
            });
            prev_x = cx;
            prev_y = cy;
            curve_sample_count += 1;
        }
    }

    cmds.truncate(MAX_RIPPLE_TOOLBAR_PRIMITIVES);
    let stats = RippleToolbarRenderStats {
        primitive_count: cmds.len(),
        text_count,
        button_count,
        curve_sample_count,
    };
    (cmds, stats)
}

#[must_use]
pub fn build_ripple_toolbar_layout(
    bounds: RippleToolbarRect,
    state: &RippleToolbarViewState,
) -> (Vec<RippleToolbarRect>, RippleToolbarRenderStats) {
    let slots = compute_slots(&bounds);
    let (_, stats) = build_ripple_toolbar_draw2d(bounds, state);
    (slots, stats)
}

#[must_use]
pub fn handle_ripple_toolbar_click(
    bounds: RippleToolbarRect,
    _state: &RippleToolbarViewState,
    click_x: f32,
    click_y: f32,
) -> Option<RippleToolbarAction> {
    if !click_x.is_finite() || !click_y.is_finite() {
        return None;
    }
    let slots = compute_slots(&bounds);
    for (idx, scope) in ToolbarScopeMode::ALL.iter().copied().enumerate() {
        if let Some(rect) = slots.get(idx)
            && rect.contains(click_x, click_y)
        {
            return Some(RippleToolbarAction::SelectScope(scope));
        }
    }
    for (idx, shape) in ToolbarFadeShape::ALL.iter().copied().enumerate() {
        if let Some(rect) = slots.get(SLOT_FADE_LINEAR + idx)
            && rect.contains(click_x, click_y)
        {
            return Some(RippleToolbarAction::SelectFadeShape(shape));
        }
    }
    if let Some(slider_rect) = slots.get(SLOT_TENSION_SLIDER)
        && slider_rect.contains(click_x, click_y)
        && slider_rect.width > 0.0
    {
        let ratio = ((click_x - slider_rect.x) / slider_rect.width).clamp(0.0, 1.0);
        let millis = (ratio * 1000.0).round() as i32;
        return Some(RippleToolbarAction::AdjustTensionMillis(millis));
    }
    if let Some(protect_rect) = slots.get(SLOT_PROTECT_TOGGLE)
        && protect_rect.contains(click_x, click_y)
    {
        return Some(RippleToolbarAction::ToggleProtection);
    }
    if let Some(undo_rect) = slots.get(SLOT_UNDO_BUTTON)
        && undo_rect.contains(click_x, click_y)
    {
        return Some(RippleToolbarAction::RequestUndo);
    }
    None
}
