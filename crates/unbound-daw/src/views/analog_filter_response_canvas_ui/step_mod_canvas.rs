use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::analog_filter_response_canvas_ui::copy::{
    COPY_METER_IN_L, COPY_METER_IN_R, COPY_METER_OUT_L, COPY_METER_OUT_R, COPY_METER_SECTION_TITLE,
    COPY_MOD_SCOPE_TITLE, COPY_STEP_NEG_LABEL, COPY_STEP_NUMBERS, COPY_STEP_POS_LABEL,
    COPY_STEP_SEQ_STATUS_OFF, COPY_STEP_SEQ_STATUS_ON, COPY_STEP_SEQ_TITLE, COPY_STEP_ZERO_LABEL,
    COPY_VOWEL_AXIS_TITLE, COPY_VOWEL_LABELS, format_mod_telemetry_zh, format_vowel_readout_zh,
};
use crate::views::analog_filter_response_canvas_ui::state::{
    ANAFILT_CANVAS_MOD_POINTS, ANAFILT_CANVAS_STEP_COUNT, ANAFILT_MAX_VOWEL_MORPH,
    ANAFILT_MIN_VOWEL_MORPH, AnalogFilterCanvasAction, AnalogFilterCanvasViewState,
};
use crate::views::analog_filter_response_canvas_ui::theme_bridge::AnalogFilterCanvasColors;

pub const STEP_SEQ_MAX_PRIMITIVES: usize = 340;
pub const MOD_VOWEL_MAX_PRIMITIVES: usize = 260;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepSeqPanelLayout {
    pub panel_rect: Rect,
    pub plot_rect: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepSeqPanelStats {
    pub total_primitives: usize,
    pub rendered_steps: usize,
    pub glide_segments: usize,
}

impl StepSeqPanelLayout {
    #[must_use]
    pub fn compute(panel_rect: Rect) -> Self {
        let left_margin = 38.0_f32;
        let right_margin = 12.0_f32;
        let top_margin = 34.0_f32;
        let bottom_margin = 22.0_f32;
        let plot_w = (panel_rect.size.x - left_margin - right_margin).max(160.0);
        let plot_h = (panel_rect.size.y - top_margin - bottom_margin).max(76.0);
        let plot_rect = Rect::new(
            panel_rect.origin.x + left_margin,
            panel_rect.origin.y + top_margin,
            plot_w,
            plot_h,
        );
        Self {
            panel_rect,
            plot_rect,
        }
    }

    #[must_use]
    pub fn step_slot_rect(&self, step_index: usize) -> Rect {
        let idx = step_index.min(ANAFILT_CANVAS_STEP_COUNT - 1);
        let pad_x = 6.0_f32;
        let inner_w = (self.plot_rect.size.x - pad_x * 2.0).max(80.0);
        let slot_w = inner_w / (ANAFILT_CANVAS_STEP_COUNT as f32);
        let gap = 3.0_f32;
        let bar_w = (slot_w - gap).max(4.0);
        Rect::new(
            self.plot_rect.origin.x + pad_x + (idx as f32) * slot_w + gap * 0.5,
            self.plot_rect.origin.y + 6.0,
            bar_w,
            (self.plot_rect.size.y - 12.0).max(24.0),
        )
    }

    #[must_use]
    pub fn value_to_y(&self, value: f32) -> f32 {
        let clamped = if value.is_finite() {
            value.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let top = self.plot_rect.origin.y + 6.0;
        let usable_h = (self.plot_rect.size.y - 12.0).max(24.0);
        let norm = (1.0 - clamped) * 0.5;
        top + norm * usable_h
    }

    #[must_use]
    pub fn y_to_value(&self, y: f32) -> f32 {
        let top = self.plot_rect.origin.y + 6.0;
        let usable_h = (self.plot_rect.size.y - 12.0).max(24.0);
        let norm = ((y - top) / usable_h).clamp(0.0, 1.0);
        (1.0 - norm * 2.0).clamp(-1.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModVowelPanelLayout {
    pub panel_rect: Rect,
    pub scope_rect: Rect,
    pub vowel_track_rect: Rect,
    pub meter_rect: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModVowelPanelStats {
    pub total_primitives: usize,
    pub scope_segments: usize,
    pub rendered_meters: usize,
}

impl ModVowelPanelLayout {
    #[must_use]
    pub fn compute(panel_rect: Rect) -> Self {
        let pad_x = 12.0_f32;
        let inner_w = (panel_rect.size.x - pad_x * 2.0).max(160.0);
        let top_y = panel_rect.origin.y + 32.0;
        let avail_h = (panel_rect.size.y - 42.0).max(100.0);

        let scope_h = (avail_h * 0.42).round().max(42.0);
        let vowel_h = 26.0_f32;
        let gap = 10.0_f32;

        let scope_rect = Rect::new(panel_rect.origin.x + pad_x, top_y, inner_w, scope_h);
        let vowel_track_y = scope_rect.origin.y + scope_rect.size.y + 20.0;
        let vowel_track_rect =
            Rect::new(panel_rect.origin.x + pad_x, vowel_track_y, inner_w, vowel_h);
        let meter_y = vowel_track_rect.origin.y + vowel_track_rect.size.y + gap + 14.0;
        let meter_h = (panel_rect.origin.y + panel_rect.size.y - 10.0 - meter_y).max(28.0);
        let meter_rect = Rect::new(panel_rect.origin.x + pad_x, meter_y, inner_w, meter_h);

        Self {
            panel_rect,
            scope_rect,
            vowel_track_rect,
            meter_rect,
        }
    }

    #[must_use]
    pub fn vowel_morph_to_x(&self, morph: f32) -> f32 {
        let clamped = if morph.is_finite() {
            morph.clamp(ANAFILT_MIN_VOWEL_MORPH, ANAFILT_MAX_VOWEL_MORPH)
        } else {
            0.0
        };
        let pad = 14.0_f32;
        let usable_w = (self.vowel_track_rect.size.x - pad * 2.0).max(40.0);
        self.vowel_track_rect.origin.x + pad + (clamped / ANAFILT_MAX_VOWEL_MORPH) * usable_w
    }

    #[must_use]
    pub fn x_to_vowel_morph(&self, x: f32) -> f32 {
        let pad = 14.0_f32;
        let usable_w = (self.vowel_track_rect.size.x - pad * 2.0).max(40.0);
        let norm = ((x - (self.vowel_track_rect.origin.x + pad)) / usable_w).clamp(0.0, 1.0);
        (norm * ANAFILT_MAX_VOWEL_MORPH).clamp(ANAFILT_MIN_VOWEL_MORPH, ANAFILT_MAX_VOWEL_MORPH)
    }
}

fn point_in_rect(x: f32, y: f32, rect: Rect) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn hit_test_step_seq_panel(
    layout: &StepSeqPanelLayout,
    x: f32,
    y: f32,
) -> Option<AnalogFilterCanvasAction> {
    if !point_in_rect(x, y, layout.plot_rect) {
        return None;
    }
    let pad_x = 6.0_f32;
    let inner_w = (layout.plot_rect.size.x - pad_x * 2.0).max(1.0);
    let norm_x = ((x - (layout.plot_rect.origin.x + pad_x)) / inner_w).clamp(0.0, 0.9999);
    let step_index = ((norm_x * (ANAFILT_CANVAS_STEP_COUNT as f32)).floor() as usize)
        .min(ANAFILT_CANVAS_STEP_COUNT - 1);
    let value = layout.y_to_value(y);
    Some(AnalogFilterCanvasAction::SetStepValue {
        step_index: step_index as u8,
        value,
    })
}

#[must_use]
pub fn hit_test_mod_vowel_panel(
    layout: &ModVowelPanelLayout,
    x: f32,
    y: f32,
) -> Option<AnalogFilterCanvasAction> {
    if point_in_rect(x, y, layout.vowel_track_rect) {
        return Some(AnalogFilterCanvasAction::DragVowelMorph(
            layout.x_to_vowel_morph(x),
        ));
    }
    None
}

pub fn push_step_seq_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AnalogFilterCanvasViewState,
    layout: &StepSeqPanelLayout,
    colors: &AnalogFilterCanvasColors,
) -> StepSeqPanelStats {
    let start_len = cmds.len();
    let pr = layout.panel_rect;
    let plot = layout.plot_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: pr,
        radii: [8.0; 4],
        fill: AnalogFilterCanvasColors::draw2d(colors.panel_bg),
        stroke: AnalogFilterCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(pr.origin.x + 12.0, pr.origin.y + 9.0, 170.0, 16.0),
        COPY_STEP_SEQ_TITLE,
        11.0,
        AnalogFilterCanvasColors::draw2d(colors.text_primary),
    ));

    let badge_w = 104.0_f32;
    let badge_rect = Rect::new(
        pr.origin.x + pr.size.x - badge_w - 12.0,
        pr.origin.y + 7.0,
        badge_w,
        19.0,
    );
    let badge_bg = if state.step_seq_enabled {
        colors.accent_primary
    } else {
        colors.card_bg
    };
    let badge_fg = if state.step_seq_enabled {
        colors.best_readable_text_on(badge_bg)
    } else {
        colors.text_secondary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [5.0; 4],
        fill: AnalogFilterCanvasColors::draw2d(badge_bg),
        stroke: AnalogFilterCanvasColors::draw2d(colors.control_border),
        stroke_width: 0.8,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 8.0,
            badge_rect.origin.y + 3.0,
            badge_w - 12.0,
            13.0,
        ),
        if state.step_seq_enabled {
            COPY_STEP_SEQ_STATUS_ON
        } else {
            COPY_STEP_SEQ_STATUS_OFF
        },
        8.8,
        AnalogFilterCanvasColors::draw2d(badge_fg),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: AnalogFilterCanvasColors::draw2d(colors.plot_bg),
        stroke: AnalogFilterCanvasColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let mid_y = layout.value_to_y(0.0);
    let top_y = layout.value_to_y(1.0);
    let bot_y = layout.value_to_y(-1.0);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot.origin.x + 2.0, mid_y),
        end: Vec2::new(plot.origin.x + plot.size.x - 2.0, mid_y),
        color: AnalogFilterCanvasColors::draw2d(colors.grid_major),
        width: 1.1,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot.origin.x + 2.0, top_y),
        end: Vec2::new(plot.origin.x + plot.size.x - 2.0, top_y),
        color: AnalogFilterCanvasColors::draw2d_alpha(colors.grid_minor, 110),
        width: 0.7,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot.origin.x + 2.0, bot_y),
        end: Vec2::new(plot.origin.x + plot.size.x - 2.0, bot_y),
        color: AnalogFilterCanvasColors::draw2d_alpha(colors.grid_minor, 110),
        width: 0.7,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(pr.origin.x + 6.0, top_y - 3.0, 30.0, 12.0),
        COPY_STEP_POS_LABEL,
        8.2,
        AnalogFilterCanvasColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(pr.origin.x + 6.0, mid_y - 6.0, 30.0, 12.0),
        COPY_STEP_ZERO_LABEL,
        8.2,
        AnalogFilterCanvasColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            pr.origin.x + 6.0,
            (bot_y - 10.0).max(top_y + 16.0),
            30.0,
            12.0,
        ),
        COPY_STEP_NEG_LABEL,
        8.2,
        AnalogFilterCanvasColors::draw2d(colors.text_secondary),
    ));

    let active_step = state.clamped_active_step();
    let mut tip_points = [Vec2::ZERO; ANAFILT_CANVAS_STEP_COUNT];
    for idx in 0..ANAFILT_CANVAS_STEP_COUNT {
        let slot = layout.step_slot_rect(idx);
        let raw_val = state.step_values[idx];
        let val = if raw_val.is_finite() {
            raw_val.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let tip_y = layout.value_to_y(val);
        tip_points[idx] = Vec2::new(slot.origin.x + slot.size.x * 0.5, tip_y);

        let is_active = idx == active_step;
        cmds.push(Draw2dCommand::Rect {
            rect: slot,
            fill: AnalogFilterCanvasColors::draw2d_alpha(
                if is_active {
                    colors.selection_fill
                } else {
                    colors.card_bg
                },
                if is_active { 150 } else { 70 },
            ),
            stroke: AnalogFilterCanvasColors::draw2d_alpha(colors.border_subtle, 90),
            stroke_width: 0.6,
            opacity: 1.0,
        });

        let bar_top = tip_y.min(mid_y);
        let bar_h = (tip_y - mid_y).abs().max(2.0);
        let bar_color = if !state.step_seq_enabled {
            colors.text_disabled
        } else if val >= 0.0 {
            colors.step_positive
        } else {
            colors.step_negative
        };
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                slot.origin.x + 1.5,
                bar_top,
                (slot.size.x - 3.0).max(2.0),
                bar_h,
            ),
            fill: AnalogFilterCanvasColors::draw2d_alpha(
                bar_color,
                if is_active { 235 } else { 175 },
            ),
            stroke: AnalogFilterCanvasColors::draw2d(bar_color),
            stroke_width: 0.6,
            opacity: 1.0,
        });

        if is_active {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(
                    slot.origin.x - 1.0,
                    slot.origin.y - 1.0,
                    slot.size.x + 2.0,
                    slot.size.y + 2.0,
                ),
                radii: [3.0; 4],
                fill: AnalogFilterCanvasColors::draw2d_alpha(colors.focus_ring, 0),
                stroke: AnalogFilterCanvasColors::draw2d(colors.focus_ring),
                stroke_width: 1.6,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(slot.origin.x + slot.size.x * 0.5, tip_y),
                radius: 3.2,
                fill: AnalogFilterCanvasColors::draw2d(colors.focus_ring),
                stroke: AnalogFilterCanvasColors::draw2d(colors.canvas_bg),
                stroke_width: 0.8,
                opacity: 1.0,
            });
        }

        cmds.push(Draw2dCommand::text(
            Rect::new(
                slot.origin.x,
                plot.origin.y + plot.size.y + 4.0,
                slot.size.x.max(14.0),
                12.0,
            ),
            COPY_STEP_NUMBERS[idx],
            8.0,
            AnalogFilterCanvasColors::draw2d(if is_active {
                colors.text_primary
            } else {
                colors.text_secondary
            }),
        ));
    }

    let mut glide_segments = 0_usize;
    for idx in 0..(ANAFILT_CANVAS_STEP_COUNT - 1) {
        cmds.push(Draw2dCommand::Line {
            start: tip_points[idx],
            end: tip_points[idx + 1],
            color: AnalogFilterCanvasColors::draw2d(colors.step_glide_line),
            width: 1.5,
            opacity: 1.0,
        });
        glide_segments += 1;
    }

    StepSeqPanelStats {
        total_primitives: cmds.len().saturating_sub(start_len),
        rendered_steps: ANAFILT_CANVAS_STEP_COUNT,
        glide_segments,
    }
}

pub fn push_mod_vowel_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AnalogFilterCanvasViewState,
    layout: &ModVowelPanelLayout,
    colors: &AnalogFilterCanvasColors,
) -> ModVowelPanelStats {
    let start_len = cmds.len();
    let pr = layout.panel_rect;
    let scope = layout.scope_rect;
    let vowel_rect = layout.vowel_track_rect;
    let meter = layout.meter_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: pr,
        radii: [8.0; 4],
        fill: AnalogFilterCanvasColors::draw2d(colors.panel_bg),
        stroke: AnalogFilterCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(pr.origin.x + 12.0, pr.origin.y + 9.0, 185.0, 16.0),
        COPY_MOD_SCOPE_TITLE,
        11.0,
        AnalogFilterCanvasColors::draw2d(colors.text_primary),
    ));

    let mod_readout = format_mod_telemetry_zh(state.envelope_level, state.lfo_value);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            (pr.origin.x + pr.size.x - 178.0).max(pr.origin.x + 195.0),
            pr.origin.y + 10.0,
            166.0,
            14.0,
        ),
        &mod_readout,
        8.8,
        AnalogFilterCanvasColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: scope,
        radii: [6.0; 4],
        fill: AnalogFilterCanvasColors::draw2d(colors.plot_bg),
        stroke: AnalogFilterCanvasColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let scope_mid_y = scope.origin.y + scope.size.y * 0.5;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(scope.origin.x + 2.0, scope_mid_y),
        end: Vec2::new(scope.origin.x + scope.size.x - 2.0, scope_mid_y),
        color: AnalogFilterCanvasColors::draw2d_alpha(colors.grid_major, 150),
        width: 0.9,
        opacity: 1.0,
    });

    let env_norm = if state.envelope_level.is_finite() {
        state.envelope_level.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let env_y = scope.origin.y + (scope.size.y - 8.0) * (1.0 - env_norm) + 4.0;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(scope.origin.x + 2.0, env_y),
        end: Vec2::new(scope.origin.x + scope.size.x - 2.0, env_y),
        color: AnalogFilterCanvasColors::draw2d_alpha(colors.scope_envelope, 180),
        width: 1.1,
        opacity: 1.0,
    });

    let mut scope_segments = 0_usize;
    let mut last_pt = Vec2::new(scope.origin.x + 4.0, scope_mid_y);
    let inner_scope_w = (scope.size.x - 8.0).max(20.0);
    let half_amp = (scope.size.y * 0.5 - 5.0).max(6.0);
    for idx in 0..(ANAFILT_CANVAS_MOD_POINTS - 1) {
        let v0 = if state.mod_preview[idx].is_finite() {
            state.mod_preview[idx].clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let v1 = if state.mod_preview[idx + 1].is_finite() {
            state.mod_preview[idx + 1].clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let t0 = idx as f32 / (ANAFILT_CANVAS_MOD_POINTS - 1) as f32;
        let t1 = (idx + 1) as f32 / (ANAFILT_CANVAS_MOD_POINTS - 1) as f32;
        let p0 = Vec2::new(
            scope.origin.x + 4.0 + t0 * inner_scope_w,
            scope_mid_y - v0 * half_amp,
        );
        let p1 = Vec2::new(
            scope.origin.x + 4.0 + t1 * inner_scope_w,
            scope_mid_y - v1 * half_amp,
        );
        cmds.push(Draw2dCommand::Line {
            start: p0,
            end: p1,
            color: AnalogFilterCanvasColors::draw2d(colors.scope_trace),
            width: 1.8,
            opacity: 1.0,
        });
        last_pt = p1;
        scope_segments += 1;
    }

    cmds.push(Draw2dCommand::Circle {
        center: last_pt,
        radius: 3.2,
        fill: AnalogFilterCanvasColors::draw2d(colors.scope_trace),
        stroke: AnalogFilterCanvasColors::draw2d(colors.canvas_bg),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    let vowel_morph = state.selected_vowel_morph();
    cmds.push(Draw2dCommand::text(
        Rect::new(vowel_rect.origin.x, vowel_rect.origin.y - 16.0, 120.0, 14.0),
        COPY_VOWEL_AXIS_TITLE,
        9.2,
        AnalogFilterCanvasColors::draw2d(colors.text_primary),
    ));
    let vowel_readout = format_vowel_readout_zh(vowel_morph);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            (vowel_rect.origin.x + vowel_rect.size.x - 140.0).max(vowel_rect.origin.x + 124.0),
            vowel_rect.origin.y - 16.0,
            140.0,
            14.0,
        ),
        &vowel_readout,
        8.8,
        AnalogFilterCanvasColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: vowel_rect,
        radii: [6.0; 4],
        fill: AnalogFilterCanvasColors::draw2d(colors.card_bg),
        stroke: AnalogFilterCanvasColors::draw2d(colors.control_border),
        stroke_width: 0.9,
        opacity: 1.0,
    });

    let cursor_x = layout.vowel_morph_to_x(vowel_morph);
    let track_y = vowel_rect.origin.y + vowel_rect.size.y * 0.5;
    let track_start_x = layout.vowel_morph_to_x(0.0);
    let track_end_x = layout.vowel_morph_to_x(4.0);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(track_start_x, track_y),
        end: Vec2::new(track_end_x, track_y),
        color: AnalogFilterCanvasColors::draw2d(colors.grid_major),
        width: 2.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(track_start_x, track_y),
        end: Vec2::new(cursor_x, track_y),
        color: AnalogFilterCanvasColors::draw2d(colors.vowel_cursor),
        width: 2.6,
        opacity: 1.0,
    });

    for (idx, label) in COPY_VOWEL_LABELS.iter().enumerate() {
        let vx = layout.vowel_morph_to_x(idx as f32);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(vx, vowel_rect.origin.y + 4.0),
            end: Vec2::new(vx, vowel_rect.origin.y + 9.0),
            color: AnalogFilterCanvasColors::draw2d(colors.border_strong),
            width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(vx - 6.0, vowel_rect.origin.y + 11.0, 14.0, 13.0),
            *label,
            8.8,
            AnalogFilterCanvasColors::draw2d(colors.text_primary),
        ));
    }

    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(cursor_x, track_y),
        radius: 6.5,
        fill: AnalogFilterCanvasColors::draw2d(colors.vowel_cursor),
        stroke: AnalogFilterCanvasColors::draw2d(colors.focus_ring),
        stroke_width: 1.3,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(meter.origin.x, meter.origin.y - 15.0, 150.0, 13.0),
        COPY_METER_SECTION_TITLE,
        9.0,
        AnalogFilterCanvasColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: meter,
        radii: [6.0; 4],
        fill: AnalogFilterCanvasColors::draw2d(colors.plot_bg),
        stroke: AnalogFilterCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });

    let channels = [
        (COPY_METER_IN_L, state.input_peak_l, colors.accent_primary),
        (COPY_METER_IN_R, state.input_peak_r, colors.accent_primary),
        (COPY_METER_OUT_L, state.output_peak_l, colors.status_success),
        (COPY_METER_OUT_R, state.output_peak_r, colors.status_success),
    ];

    let row_gap = 2.0_f32;
    let pad_y = 4.0_f32;
    let row_h = ((meter.size.y - pad_y * 2.0 - row_gap * 3.0) / 4.0).max(5.0);
    let label_w = 32.0_f32;
    let bar_x = meter.origin.x + 6.0 + label_w;
    let bar_max_w = (meter.size.x - label_w - 14.0).max(30.0);

    for (idx, (label, peak_raw, fill_color)) in channels.iter().enumerate() {
        let peak = if peak_raw.is_finite() {
            peak_raw.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let ry = meter.origin.y + pad_y + (idx as f32) * (row_h + row_gap);
        cmds.push(Draw2dCommand::text(
            Rect::new(meter.origin.x + 6.0, ry - 1.0, label_w, row_h.max(11.0)),
            *label,
            8.0,
            AnalogFilterCanvasColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(bar_x, ry, bar_max_w, row_h),
            fill: AnalogFilterCanvasColors::draw2d(colors.card_bg),
            stroke: AnalogFilterCanvasColors::draw2d_alpha(colors.border_subtle, 90),
            stroke_width: 0.5,
            opacity: 1.0,
        });
        let level_color = if peak > 0.92 {
            colors.status_danger
        } else if peak > 0.78 {
            colors.status_warning
        } else {
            *fill_color
        };
        let fill_w = (bar_max_w * peak).max(1.5);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(bar_x, ry, fill_w, row_h),
            fill: AnalogFilterCanvasColors::draw2d(level_color),
            stroke: AnalogFilterCanvasColors::draw2d_alpha(level_color, 0),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    ModVowelPanelStats {
        total_primitives: cmds.len().saturating_sub(start_len),
        scope_segments,
        rendered_meters: channels.len(),
    }
}
