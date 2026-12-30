pub mod copy;

#[cfg(test)]
mod tests;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use crate::views::timestretch_editor_ui::copy::{
    COPY_BADGE_ACTIVE, COPY_BADGE_BYPASS, COPY_BTN_REDO, COPY_BTN_RESET, COPY_BTN_UNDO,
    COPY_EMPTY_ANCHORS, COPY_EMPTY_WAVEFORM, COPY_PRESET_DOUBLE, COPY_PRESET_HALF,
    COPY_PRESET_ONE_HALF, COPY_PRESET_QUARTER_FAST, COPY_PRESET_THREE_QUARTER, COPY_PRESET_UNITY,
    COPY_SECTION_ANCHORS, COPY_SECTION_PRESETS, COPY_SECTION_RATIO, COPY_SECTION_WAVEFORM,
    COPY_SUBTITLE, COPY_TITLE, COPY_TOGGLE_FORMANT_OFF, COPY_TOGGLE_FORMANT_ON,
    COPY_TOGGLE_GUARD_OFF, COPY_TOGGLE_GUARD_ON, COPY_WAVEFORM_ORIGINAL, COPY_WAVEFORM_STRETCHED,
    format_anchor_summary, format_latency_label, format_ratio_label,
};

pub const MIN_STRETCH_RATIO: f64 = 0.25;
pub const MAX_STRETCH_RATIO: f64 = 4.00;
pub const MAX_VISIBLE_ANCHORS: usize = 16;
pub const MAX_VISIBLE_WAVEFORM_BARS: usize = 32;
pub const MAX_TIMESTRETCH_EDITOR_PRIMITIVES: usize = 1150;
pub const STRETCH_PRESET_COUNT: usize = 6;
pub const STRETCH_PRESET_RATIOS: [f64; STRETCH_PRESET_COUNT] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0];

const PRESET_LABELS: [&str; STRETCH_PRESET_COUNT] = [
    COPY_PRESET_HALF,
    COPY_PRESET_THREE_QUARTER,
    COPY_PRESET_UNITY,
    COPY_PRESET_QUARTER_FAST,
    COPY_PRESET_ONE_HALF,
    COPY_PRESET_DOUBLE,
];

const MIN_VIEWPORT_W: f32 = 640.0;
const MIN_VIEWPORT_H: f32 = 420.0;
const OUTER_PAD: f32 = 12.0;
const SECTION_GAP: f32 = 8.0;
const HEADER_H: f32 = 52.0;
const RATIO_BAR_H: f32 = 68.0;
const ANCHOR_PANEL_H: f32 = 110.0;
const FOOTER_H: f32 = 44.0;
const ANCHOR_HIT_HALF_W: f32 = 10.0;

#[derive(Debug, Clone, PartialEq)]
pub struct TransientAnchorMarker {
    pub source_pos: f32,
    pub target_pos: f32,
    pub locked: bool,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimeStretchEditorViewModel {
    pub theme_id: DawThemeId,
    pub clip_display_name: String,
    pub stretch_ratio: f64,
    pub preserve_formants: bool,
    pub transient_guard_enabled: bool,
    pub bypass: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub latency_ms: f32,
    pub anchors: Vec<TransientAnchorMarker>,
    pub original_peaks: Vec<f32>,
    pub stretched_peaks: Vec<f32>,
}

impl Default for TimeStretchEditorViewModel {
    fn default() -> Self {
        Self {
            theme_id: DawThemeId::Dark,
            clip_display_name: String::new(),
            stretch_ratio: 1.0,
            preserve_formants: true,
            transient_guard_enabled: true,
            bypass: false,
            can_undo: false,
            can_redo: false,
            latency_ms: 12.0,
            anchors: Vec::new(),
            original_peaks: Vec::new(),
            stretched_peaks: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeStretchHitTarget {
    RatioSlider,
    PresetButton(usize),
    AnchorMarker(usize),
    UndoButton,
    RedoButton,
    ResetButton,
    FormantToggle,
    TransientGuardToggle,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AnchorHitRect {
    pub index: usize,
    pub rect: Rect,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimeStretchEditorLayout {
    pub viewport_w: f32,
    pub viewport_h: f32,
    pub header_rect: Rect,
    pub ratio_panel_rect: Rect,
    pub ratio_slider_rect: Rect,
    pub preset_rects: [Rect; STRETCH_PRESET_COUNT],
    pub anchor_panel_rect: Rect,
    pub anchor_rail_rect: Rect,
    pub anchor_hits: Vec<AnchorHitRect>,
    pub waveform_panel_rect: Rect,
    pub footer_rect: Rect,
    pub undo_button_rect: Rect,
    pub redo_button_rect: Rect,
    pub reset_button_rect: Rect,
    pub formant_toggle_rect: Rect,
    pub guard_toggle_rect: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeStretchRenderStats {
    pub total_primitives: usize,
    pub visible_anchors: usize,
    pub visible_waveform_bars: usize,
    pub budget_ok: bool,
}

fn transparent_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

#[must_use]
pub fn sanitize_viewport(viewport_w: f32, viewport_h: f32) -> (f32, f32) {
    let w = if viewport_w.is_finite() {
        viewport_w.max(MIN_VIEWPORT_W)
    } else {
        MIN_VIEWPORT_W
    };
    let h = if viewport_h.is_finite() {
        viewport_h.max(MIN_VIEWPORT_H)
    } else {
        MIN_VIEWPORT_H
    };
    (w, h)
}

#[must_use]
pub fn clamp_stretch_ratio(ratio: f64) -> f64 {
    if ratio.is_finite() {
        ratio.clamp(MIN_STRETCH_RATIO, MAX_STRETCH_RATIO)
    } else {
        1.0
    }
}

#[must_use]
pub fn ratio_to_normalized(ratio: f64) -> f32 {
    let clamped = clamp_stretch_ratio(ratio);
    let span = MAX_STRETCH_RATIO - MIN_STRETCH_RATIO;
    if span <= 0.0 {
        return 0.0;
    }
    ((clamped - MIN_STRETCH_RATIO) / span).clamp(0.0, 1.0) as f32
}

#[must_use]
pub fn normalized_to_ratio(norm: f32) -> f64 {
    let clamped = if norm.is_finite() {
        norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let span = MAX_STRETCH_RATIO - MIN_STRETCH_RATIO;
    clamp_stretch_ratio(MIN_STRETCH_RATIO + f64::from(clamped) * span)
}

fn sanitize_unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    if !x.is_finite() || !y.is_finite() {
        return false;
    }
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

fn push_rounded_rect(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    radius: f32,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [radius; 4],
        fill,
        stroke,
        stroke_width,
        opacity: 1.0,
    });
}

#[must_use]
pub fn compute_layout(
    vm: &TimeStretchEditorViewModel,
    viewport_w: f32,
    viewport_h: f32,
) -> TimeStretchEditorLayout {
    let (w, h) = sanitize_viewport(viewport_w, viewport_h);
    let inner_w = w - OUTER_PAD * 2.0;

    let header_y = OUTER_PAD;
    let header_rect = Rect::new(OUTER_PAD, header_y, inner_w, HEADER_H);

    let ratio_y = header_y + HEADER_H + SECTION_GAP;
    let ratio_panel_rect = Rect::new(OUTER_PAD, ratio_y, inner_w, RATIO_BAR_H);

    let slider_x = OUTER_PAD + 14.0;
    let slider_w = (inner_w * 0.42).max(180.0);
    let ratio_slider_rect = Rect::new(slider_x, ratio_y + 34.0, slider_w, 22.0);

    let presets_x = slider_x + slider_w + 18.0;
    let presets_avail_w = (OUTER_PAD + inner_w - 14.0 - presets_x).max(240.0);
    let preset_gap = 6.0;
    let preset_w = (presets_avail_w - preset_gap * (STRETCH_PRESET_COUNT as f32 - 1.0))
        / STRETCH_PRESET_COUNT as f32;
    let mut preset_rects = [Rect::ZERO; STRETCH_PRESET_COUNT];
    for (idx, slot) in preset_rects.iter_mut().enumerate() {
        let px = presets_x + idx as f32 * (preset_w + preset_gap);
        *slot = Rect::new(px, ratio_y + 30.0, preset_w, 28.0);
    }

    let anchor_y = ratio_y + RATIO_BAR_H + SECTION_GAP;
    let anchor_panel_rect = Rect::new(OUTER_PAD, anchor_y, inner_w, ANCHOR_PANEL_H);
    let rail_x = OUTER_PAD + 14.0;
    let rail_w = inner_w - 28.0;
    let anchor_rail_rect = Rect::new(rail_x, anchor_y + 36.0, rail_w, 56.0);

    let visible_anchors = vm.anchors.len().min(MAX_VISIBLE_ANCHORS);
    let mut anchor_hits = Vec::with_capacity(visible_anchors);
    for (idx, anchor) in vm.anchors.iter().take(visible_anchors).enumerate() {
        let target_x = rail_x + sanitize_unit(anchor.target_pos) * rail_w;
        let hit_x = (target_x - ANCHOR_HIT_HALF_W).max(rail_x);
        anchor_hits.push(AnchorHitRect {
            index: idx,
            rect: Rect::new(hit_x, anchor_rail_rect.origin.y, ANCHOR_HIT_HALF_W * 2.0, 56.0),
        });
    }

    let footer_y = h - OUTER_PAD - FOOTER_H;
    let waveform_y = anchor_y + ANCHOR_PANEL_H + SECTION_GAP;
    let waveform_h = (footer_y - SECTION_GAP - waveform_y).max(110.0);
    let waveform_panel_rect = Rect::new(OUTER_PAD, waveform_y, inner_w, waveform_h);
    let footer_rect = Rect::new(OUTER_PAD, footer_y, inner_w, FOOTER_H);

    let toggle_w = 132.0;
    let formant_toggle_rect = Rect::new(OUTER_PAD + 12.0, footer_y + 8.0, toggle_w, 28.0);
    let guard_toggle_rect = Rect::new(
        OUTER_PAD + 12.0 + toggle_w + 8.0,
        footer_y + 8.0,
        toggle_w,
        28.0,
    );

    let btn_w = 64.0;
    let btn_gap = 6.0;
    let actions_right = OUTER_PAD + inner_w - 12.0;
    let reset_button_rect = Rect::new(actions_right - btn_w, footer_y + 8.0, btn_w, 28.0);
    let redo_button_rect = Rect::new(
        actions_right - btn_w * 2.0 - btn_gap,
        footer_y + 8.0,
        btn_w,
        28.0,
    );
    let undo_button_rect = Rect::new(
        actions_right - btn_w * 3.0 - btn_gap * 2.0,
        footer_y + 8.0,
        btn_w,
        28.0,
    );

    TimeStretchEditorLayout {
        viewport_w: w,
        viewport_h: h,
        header_rect,
        ratio_panel_rect,
        ratio_slider_rect,
        preset_rects,
        anchor_panel_rect,
        anchor_rail_rect,
        anchor_hits,
        waveform_panel_rect,
        footer_rect,
        undo_button_rect,
        redo_button_rect,
        reset_button_rect,
        formant_toggle_rect,
        guard_toggle_rect,
    }
}

#[must_use]
pub fn hit_test(layout: &TimeStretchEditorLayout, x: f32, y: f32) -> Option<TimeStretchHitTarget> {
    if rect_contains(layout.undo_button_rect, x, y) {
        return Some(TimeStretchHitTarget::UndoButton);
    }
    if rect_contains(layout.redo_button_rect, x, y) {
        return Some(TimeStretchHitTarget::RedoButton);
    }
    if rect_contains(layout.reset_button_rect, x, y) {
        return Some(TimeStretchHitTarget::ResetButton);
    }
    if rect_contains(layout.formant_toggle_rect, x, y) {
        return Some(TimeStretchHitTarget::FormantToggle);
    }
    if rect_contains(layout.guard_toggle_rect, x, y) {
        return Some(TimeStretchHitTarget::TransientGuardToggle);
    }
    for (idx, preset_rect) in layout.preset_rects.iter().enumerate() {
        if rect_contains(*preset_rect, x, y) {
            return Some(TimeStretchHitTarget::PresetButton(idx));
        }
    }
    if rect_contains(layout.ratio_slider_rect, x, y) {
        return Some(TimeStretchHitTarget::RatioSlider);
    }
    for anchor_hit in &layout.anchor_hits {
        if rect_contains(anchor_hit.rect, x, y) {
            return Some(TimeStretchHitTarget::AnchorMarker(anchor_hit.index));
        }
    }
    None
}

fn build_header(
    cmds: &mut Vec<Draw2dCommand>,
    tokens: &StudioThemeTokens,
    layout: &TimeStretchEditorLayout,
    vm: &TimeStretchEditorViewModel,
) {
    let rect = layout.header_rect;
    push_rounded_rect(
        cmds,
        rect,
        8.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.strong.to_draw2d(),
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 7.0, rect.size.x * 0.6, 20.0),
        COPY_TITLE,
        14.0,
        tokens.text.primary.to_draw2d(),
    ));
    let subtitle_text = if vm.clip_display_name.trim().is_empty() {
        COPY_SUBTITLE.to_string()
    } else {
        format!("{} · {}", vm.clip_display_name.trim(), COPY_SUBTITLE)
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 28.0, rect.size.x * 0.65, 16.0),
        subtitle_text,
        10.5,
        tokens.text.secondary.to_draw2d(),
    ));
    let badge_w = 108.0;
    let badge_x = rect.origin.x + rect.size.x - badge_w - 12.0;
    let badge_label = if vm.bypass {
        COPY_BADGE_BYPASS
    } else {
        COPY_BADGE_ACTIVE
    };
    let badge_fill = if vm.bypass {
        tokens.surface.card.to_draw2d()
    } else {
        tokens.accent.soft.to_draw2d()
    };
    let badge_stroke = if vm.bypass {
        tokens.border.control_border.to_draw2d()
    } else {
        tokens.accent.primary.to_draw2d()
    };
    push_rounded_rect(
        cmds,
        Rect::new(badge_x, rect.origin.y + 13.0, badge_w, 26.0),
        6.0,
        badge_fill,
        badge_stroke,
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(badge_x + 10.0, rect.origin.y + 18.0, badge_w - 20.0, 16.0),
        badge_label,
        10.5,
        tokens.text.primary.to_draw2d(),
    ));
}

fn build_ratio_panel(
    cmds: &mut Vec<Draw2dCommand>,
    tokens: &StudioThemeTokens,
    layout: &TimeStretchEditorLayout,
    vm: &TimeStretchEditorViewModel,
) {
    let panel = layout.ratio_panel_rect;
    push_rounded_rect(
        cmds,
        panel,
        8.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    let slider = layout.ratio_slider_rect;
    let ratio = clamp_stretch_ratio(vm.stretch_ratio);
    let norm = ratio_to_normalized(ratio);
    cmds.push(Draw2dCommand::text(
        Rect::new(slider.origin.x, panel.origin.y + 8.0, 110.0, 16.0),
        COPY_SECTION_RATIO,
        11.0,
        tokens.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(slider.origin.x + slider.size.x - 86.0, panel.origin.y + 8.0, 86.0, 16.0),
        format_ratio_label(ratio),
        11.5,
        tokens.lcd.primary_digits.to_draw2d(),
    ));
    let track_y = slider.origin.y + 7.0;
    push_rounded_rect(
        cmds,
        Rect::new(slider.origin.x, track_y, slider.size.x, 8.0),
        4.0,
        tokens.acoustic_meter.track_bg.to_draw2d(),
        tokens.border.control_border.to_draw2d(),
        1.0,
    );
    let fill_w = (slider.size.x * norm).max(4.0);
    push_rounded_rect(
        cmds,
        Rect::new(slider.origin.x, track_y, fill_w, 8.0),
        4.0,
        tokens.accent.primary.to_draw2d(),
        transparent_color(),
        0.0,
    );
    let thumb_x = slider.origin.x + slider.size.x * norm;
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(thumb_x, track_y + 4.0),
        radius: 8.0,
        fill: tokens.accent.hover.to_draw2d(),
        stroke: tokens.border.focus_ring.to_draw2d(),
        stroke_width: 1.5,
        opacity: 1.0,
    });

    if let Some(first_preset) = layout.preset_rects.first() {
        cmds.push(Draw2dCommand::text(
            Rect::new(first_preset.origin.x, panel.origin.y + 8.0, 160.0, 16.0),
            COPY_SECTION_PRESETS,
            11.0,
            tokens.text.secondary.to_draw2d(),
        ));
    }
    for (idx, preset_rect) in layout.preset_rects.iter().enumerate() {
        let target_ratio = STRETCH_PRESET_RATIOS[idx];
        let active = (ratio - target_ratio).abs() < 0.015;
        let fill = if active {
            tokens.accent.primary.to_draw2d()
        } else {
            tokens.surface.card.to_draw2d()
        };
        let stroke = if active {
            tokens.accent.selection_border.to_draw2d()
        } else {
            tokens.border.control_border.to_draw2d()
        };
        let text_color = if active {
            tokens.text.on_accent.to_draw2d()
        } else {
            tokens.text.primary.to_draw2d()
        };
        push_rounded_rect(cmds, *preset_rect, 6.0, fill, stroke, 1.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                preset_rect.origin.x + 6.0,
                preset_rect.origin.y + 6.0,
                preset_rect.size.x - 12.0,
                16.0,
            ),
            PRESET_LABELS[idx],
            10.0,
            text_color,
        ));
    }
}

fn build_anchor_track(
    cmds: &mut Vec<Draw2dCommand>,
    tokens: &StudioThemeTokens,
    layout: &TimeStretchEditorLayout,
    vm: &TimeStretchEditorViewModel,
) -> usize {
    let panel = layout.anchor_panel_rect;
    let rail = layout.anchor_rail_rect;
    push_rounded_rect(
        cmds,
        panel,
        8.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 14.0, panel.origin.y + 10.0, 200.0, 16.0),
        COPY_SECTION_ANCHORS,
        11.0,
        tokens.text.primary.to_draw2d(),
    ));
    let visible = vm.anchors.len().min(MAX_VISIBLE_ANCHORS);
    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + panel.size.x - 180.0, panel.origin.y + 10.0, 166.0, 16.0),
        format_anchor_summary(visible, vm.anchors.len()),
        10.5,
        tokens.text.secondary.to_draw2d(),
    ));
    push_rounded_rect(
        cmds,
        rail,
        6.0,
        tokens.surface.canvas.to_draw2d(),
        tokens.border.divider.to_draw2d(),
        1.0,
    );
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(rail.origin.x + 6.0, rail.origin.y + rail.size.y * 0.5),
        end: Vec2::new(rail.origin.x + rail.size.x - 6.0, rail.origin.y + rail.size.y * 0.5),
        color: tokens.timeline.grid_beat.to_draw2d(),
        width: 1.0,
        opacity: 1.0,
    });
    if visible == 0 {
        cmds.push(Draw2dCommand::text(
            Rect::new(rail.origin.x + 12.0, rail.origin.y + 20.0, rail.size.x - 24.0, 16.0),
            COPY_EMPTY_ANCHORS,
            10.5,
            tokens.text.disabled.to_draw2d(),
        ));
        return 0;
    }
    for anchor in vm.anchors.iter().take(visible) {
        let sx = rail.origin.x + sanitize_unit(anchor.source_pos) * rail.size.x;
        let tx = rail.origin.x + sanitize_unit(anchor.target_pos) * rail.size.x;
        let marker_color = if anchor.selected {
            tokens.accent.primary.to_draw2d()
        } else if anchor.locked {
            tokens.status.warning.to_draw2d()
        } else {
            tokens.timeline.playhead.to_draw2d()
        };
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(sx, rail.origin.y + 6.0),
            end: Vec2::new(tx, rail.origin.y + rail.size.y - 6.0),
            color: marker_color,
            width: if anchor.selected { 2.0 } else { 1.25 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(tx, rail.origin.y + 10.0),
            radius: if anchor.selected { 5.0 } else { 4.0 },
            fill: marker_color,
            stroke: tokens.border.focus_ring.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });
    }
    visible
}

fn build_waveform_comparison(
    cmds: &mut Vec<Draw2dCommand>,
    tokens: &StudioThemeTokens,
    layout: &TimeStretchEditorLayout,
    vm: &TimeStretchEditorViewModel,
) -> usize {
    let panel = layout.waveform_panel_rect;
    push_rounded_rect(
        cmds,
        panel,
        8.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 14.0, panel.origin.y + 10.0, 200.0, 16.0),
        COPY_SECTION_WAVEFORM,
        11.0,
        tokens.text.primary.to_draw2d(),
    ));
    let content_x = panel.origin.x + 14.0;
    let content_w = panel.size.x - 28.0;
    let half_gap = 12.0;
    let strip_h = ((panel.size.y - 44.0 - half_gap) * 0.5).max(30.0);
    let orig_y = panel.origin.y + 32.0;
    let stretch_y = orig_y + strip_h + half_gap;

    push_rounded_rect(
        cmds,
        Rect::new(content_x, orig_y, content_w, strip_h),
        6.0,
        tokens.surface.canvas.to_draw2d(),
        tokens.border.divider.to_draw2d(),
        1.0,
    );
    push_rounded_rect(
        cmds,
        Rect::new(content_x, stretch_y, content_w, strip_h),
        6.0,
        tokens.surface.canvas.to_draw2d(),
        tokens.border.divider.to_draw2d(),
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(content_x + 8.0, orig_y + 4.0, 120.0, 14.0),
        COPY_WAVEFORM_ORIGINAL,
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(content_x + 8.0, stretch_y + 4.0, 120.0, 14.0),
        COPY_WAVEFORM_STRETCHED,
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));

    let orig_count = vm.original_peaks.len().min(MAX_VISIBLE_WAVEFORM_BARS);
    let stretch_count = vm.stretched_peaks.len().min(MAX_VISIBLE_WAVEFORM_BARS);
    if orig_count == 0 && stretch_count == 0 {
        cmds.push(Draw2dCommand::text(
            Rect::new(content_x + 12.0, orig_y + strip_h * 0.4, content_w - 24.0, 16.0),
            COPY_EMPTY_WAVEFORM,
            10.5,
            tokens.text.disabled.to_draw2d(),
        ));
        return 0;
    }

    let bar_zone_x = content_x + 100.0;
    let bar_zone_w = (content_w - 112.0).max(80.0);
    let orig_mid = orig_y + strip_h * 0.5;
    let stretch_mid = stretch_y + strip_h * 0.5;
    let max_bar_half_h = (strip_h * 0.38).max(4.0);

    if orig_count > 0 {
        let step = bar_zone_w / orig_count as f32;
        let bar_w = (step * 0.55).max(2.0);
        for (idx, peak) in vm.original_peaks.iter().take(orig_count).enumerate() {
            let amp = sanitize_unit(*peak);
            let half_h = (amp * max_bar_half_h).max(2.0);
            let bx = bar_zone_x + idx as f32 * step;
            push_rounded_rect(
                cmds,
                Rect::new(bx, orig_mid - half_h, bar_w, half_h * 2.0),
                2.0,
                tokens.waveform.fill.to_draw2d(),
                transparent_color(),
                0.0,
            );
        }
    }

    if stretch_count > 0 {
        let step = bar_zone_w / stretch_count as f32;
        let bar_w = (step * 0.55).max(2.0);
        for (idx, peak) in vm.stretched_peaks.iter().take(stretch_count).enumerate() {
            let amp = sanitize_unit(*peak);
            let half_h = (amp * max_bar_half_h).max(2.0);
            let bx = bar_zone_x + idx as f32 * step;
            push_rounded_rect(
                cmds,
                Rect::new(bx, stretch_mid - half_h, bar_w, half_h * 2.0),
                2.0,
                tokens.accent.primary.to_draw2d(),
                transparent_color(),
                0.0,
            );
        }
    }

    orig_count + stretch_count
}

fn build_action_button(
    cmds: &mut Vec<Draw2dCommand>,
    tokens: &StudioThemeTokens,
    rect: Rect,
    label: &str,
    enabled: bool,
) {
    let fill = if enabled {
        tokens.surface.card.to_draw2d()
    } else {
        tokens.surface.canvas.to_draw2d()
    };
    let stroke = if enabled {
        tokens.border.strong.to_draw2d()
    } else {
        tokens.border.subtle.to_draw2d()
    };
    let text_color = if enabled {
        tokens.text.primary.to_draw2d()
    } else {
        tokens.text.disabled.to_draw2d()
    };
    push_rounded_rect(cmds, rect, 6.0, fill, stroke, 1.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 8.0, rect.origin.y + 6.0, rect.size.x - 16.0, 16.0),
        label,
        10.5,
        text_color,
    ));
}

fn build_footer(
    cmds: &mut Vec<Draw2dCommand>,
    tokens: &StudioThemeTokens,
    layout: &TimeStretchEditorLayout,
    vm: &TimeStretchEditorViewModel,
) {
    let rect = layout.footer_rect;
    push_rounded_rect(
        cmds,
        rect,
        8.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    let formant_label = if vm.preserve_formants {
        COPY_TOGGLE_FORMANT_ON
    } else {
        COPY_TOGGLE_FORMANT_OFF
    };
    let guard_label = if vm.transient_guard_enabled {
        COPY_TOGGLE_GUARD_ON
    } else {
        COPY_TOGGLE_GUARD_OFF
    };
    let formant_fill = if vm.preserve_formants {
        tokens.accent.soft.to_draw2d()
    } else {
        tokens.surface.card.to_draw2d()
    };
    let guard_fill = if vm.transient_guard_enabled {
        tokens.status.success_soft.to_draw2d()
    } else {
        tokens.surface.card.to_draw2d()
    };
    push_rounded_rect(
        cmds,
        layout.formant_toggle_rect,
        6.0,
        formant_fill,
        tokens.border.control_border.to_draw2d(),
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.formant_toggle_rect.origin.x + 8.0,
            layout.formant_toggle_rect.origin.y + 6.0,
            layout.formant_toggle_rect.size.x - 16.0,
            16.0,
        ),
        formant_label,
        10.0,
        tokens.text.primary.to_draw2d(),
    ));
    push_rounded_rect(
        cmds,
        layout.guard_toggle_rect,
        6.0,
        guard_fill,
        tokens.border.control_border.to_draw2d(),
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.guard_toggle_rect.origin.x + 8.0,
            layout.guard_toggle_rect.origin.y + 6.0,
            layout.guard_toggle_rect.size.x - 16.0,
            16.0,
        ),
        guard_label,
        10.0,
        tokens.text.primary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.guard_toggle_rect.origin.x + layout.guard_toggle_rect.size.x + 14.0,
            rect.origin.y + 14.0,
            140.0,
            16.0,
        ),
        format_latency_label(vm.latency_ms),
        10.5,
        tokens.text.secondary.to_draw2d(),
    ));
    build_action_button(cmds, tokens, layout.undo_button_rect, COPY_BTN_UNDO, vm.can_undo);
    build_action_button(cmds, tokens, layout.redo_button_rect, COPY_BTN_REDO, vm.can_redo);
    build_action_button(cmds, tokens, layout.reset_button_rect, COPY_BTN_RESET, true);
}

#[must_use]
pub fn build_timestretch_editor_draw_list(
    vm: &TimeStretchEditorViewModel,
    viewport_w: f32,
    viewport_h: f32,
) -> Vec<Draw2dCommand> {
    let tokens = StudioThemeTokens::for_theme(vm.theme_id);
    let layout = compute_layout(vm, viewport_w, viewport_h);
    let mut cmds = Vec::with_capacity(192);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, layout.viewport_w, layout.viewport_h),
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: transparent_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    build_header(&mut cmds, tokens, &layout, vm);
    build_ratio_panel(&mut cmds, tokens, &layout, vm);
    let _ = build_anchor_track(&mut cmds, tokens, &layout, vm);
    let _ = build_waveform_comparison(&mut cmds, tokens, &layout, vm);
    build_footer(&mut cmds, tokens, &layout, vm);
    cmds
}

#[must_use]
pub fn render_timestretch_editor(
    vm: &TimeStretchEditorViewModel,
    viewport_w: f32,
    viewport_h: f32,
) -> (Vec<Draw2dCommand>, TimeStretchEditorLayout, TimeStretchRenderStats) {
    let tokens = StudioThemeTokens::for_theme(vm.theme_id);
    let layout = compute_layout(vm, viewport_w, viewport_h);
    let mut cmds = Vec::with_capacity(192);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, layout.viewport_w, layout.viewport_h),
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: transparent_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    build_header(&mut cmds, tokens, &layout, vm);
    build_ratio_panel(&mut cmds, tokens, &layout, vm);
    let visible_anchors = build_anchor_track(&mut cmds, tokens, &layout, vm);
    let visible_waveform_bars = build_waveform_comparison(&mut cmds, tokens, &layout, vm);
    build_footer(&mut cmds, tokens, &layout, vm);
    let total_primitives = cmds.len();
    let stats = TimeStretchRenderStats {
        total_primitives,
        visible_anchors,
        visible_waveform_bars,
        budget_ok: total_primitives <= MAX_TIMESTRETCH_EDITOR_PRIMITIVES,
    };
    (cmds, layout, stats)
}
