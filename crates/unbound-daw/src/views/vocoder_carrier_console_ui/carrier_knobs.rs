use std::f32::consts::PI;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::palette::Rgba8;
use crate::views::vocoder_carrier_console_ui::copy::{
    COPY_CHORD_HOLD, COPY_FREEZE, COPY_OCTAVE_LABEL, COPY_RESET_MATRIX, COPY_SIBILANCE_LABEL,
    carrier_name_zh, carrier_subtitle_zh, format_knob_value_zh, format_octave_label_zh,
    knob_label_zh, sibilance_mode_name_zh,
};
use crate::views::vocoder_carrier_console_ui::state::{
    CONSOLE_CARRIER_COUNT, CONSOLE_MODE_COUNT, CONSOLE_SIBILANCE_COUNT, VocoderConsoleAction,
    VocoderConsoleLayout, VocoderConsoleViewState, VocoderKnobKind, knob_action_for, rect_contains,
};
use crate::views::vocoder_carrier_console_ui::theme_bridge::VocoderConsoleThemeColors;

pub const CARRIER_SECTION_MAX_PRIMITIVES: usize = 320;
pub const KNOB_SECTION_MAX_PRIMITIVES: usize = 450;

pub fn push_carrier_and_sibilance_section(
    cmds: &mut Vec<Draw2dCommand>,
    state: &VocoderConsoleViewState,
    layout: &VocoderConsoleLayout,
    colors: &VocoderConsoleThemeColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.mid_panel_rect,
        radii: [8.0; 4],
        fill: VocoderConsoleThemeColors::draw2d(colors.panel_bg),
        stroke: VocoderConsoleThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let active_carrier = (state.active_carrier_index as usize) % CONSOLE_CARRIER_COUNT;
    for (idx, card) in layout.carrier_cards.iter().enumerate() {
        let selected = idx == active_carrier;
        let accent = colors.carrier_accents[idx];
        let fill = if selected {
            colors.selection_fill
        } else {
            colors.card_bg
        };
        let stroke = if selected {
            accent
        } else {
            colors.control_border
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: *card,
            radii: [7.0; 4],
            fill: VocoderConsoleThemeColors::draw2d(fill),
            stroke: VocoderConsoleThemeColors::draw2d(stroke),
            stroke_width: if selected { 1.8 } else { 1.0 },
            opacity: 1.0,
        });

        let scope_w = (card.size.x * 0.34).clamp(42.0, 66.0);
        let scope_h = (card.size.y - 10.0).max(24.0);
        let scope_rect = Rect::new(
            card.origin.x + card.size.x - 6.0 - scope_w,
            card.origin.y + 5.0,
            scope_w,
            scope_h,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: scope_rect,
            radii: [4.0; 4],
            fill: VocoderConsoleThemeColors::draw2d(colors.lcd_bg),
            stroke: VocoderConsoleThemeColors::draw2d(if selected {
                accent
            } else {
                colors.lcd_border
            }),
            stroke_width: 0.9,
            opacity: 1.0,
        });

        let mid_y = scope_rect.origin.y + scope_rect.size.y * 0.5;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(scope_rect.origin.x + 3.0, mid_y),
            end: Vec2::new(scope_rect.origin.x + scope_rect.size.x - 3.0, mid_y),
            color: VocoderConsoleThemeColors::draw2d(colors.divider),
            width: 0.7,
            opacity: 0.65,
        });

        cmds.push(Draw2dCommand::Polyline {
            points: carrier_wave_points(idx, scope_rect),
            color: VocoderConsoleThemeColors::draw2d(if selected {
                accent
            } else {
                colors.curve_line
            }),
            width: if selected { 1.8 } else { 1.3 },
            closed: false,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(card.origin.x + 11.0, card.origin.y + 13.0),
            radius: 3.5,
            fill: VocoderConsoleThemeColors::draw2d(if selected {
                accent
            } else {
                colors.meter_track_bg
            }),
            stroke: VocoderConsoleThemeColors::draw2d(colors.border_strong),
            stroke_width: 0.8,
            opacity: 1.0,
        });

        let text_w = (scope_rect.origin.x - card.origin.x - 22.0).max(36.0);
        let text_color = colors.best_readable_text_on(fill);
        cmds.push(Draw2dCommand::text(
            Rect::new(card.origin.x + 19.0, card.origin.y + 6.0, text_w, 16.0),
            carrier_name_zh(idx as u8),
            11.0,
            VocoderConsoleThemeColors::draw2d(text_color),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                card.origin.x + 10.0,
                card.origin.y + (card.size.y - 19.0).max(22.0),
                text_w + 8.0,
                14.0,
            ),
            carrier_subtitle_zh(idx as u8),
            9.5,
            VocoderConsoleThemeColors::draw2d(colors.text_secondary),
        ));
    }

    cmds.push(Draw2dCommand::text(
        inset_text_rect(layout.octave_label_rect, 2.0, 4.0),
        COPY_OCTAVE_LABEL,
        10.0,
        VocoderConsoleThemeColors::draw2d(colors.text_secondary),
    ));

    let cur_oct = state.carrier_octave_shift.clamp(-2, 2);
    for (idx, btn) in layout.octave_btns.iter().enumerate() {
        let oct = (idx as i8) - 2;
        let selected = oct == cur_oct;
        let fill = if selected {
            colors.accent_primary
        } else {
            colors.card_bg
        };
        let stroke = if selected {
            colors.focus_ring
        } else {
            colors.control_border
        };
        let text_color = if selected {
            colors.best_readable_text_on(fill)
        } else {
            colors.text_primary
        };
        push_pill_button(
            cmds,
            *btn,
            &format_octave_label_zh(oct),
            fill,
            stroke,
            text_color,
            10.0,
        );
    }

    let chord_fill = if state.chord_hold_enabled {
        colors.status_success
    } else {
        colors.card_bg
    };
    let chord_stroke = if state.chord_hold_enabled {
        colors.focus_ring
    } else {
        colors.control_border
    };
    let chord_text = if state.chord_hold_enabled {
        colors.best_readable_text_on(chord_fill)
    } else {
        colors.text_primary
    };
    push_pill_button(
        cmds,
        layout.chord_hold_btn,
        COPY_CHORD_HOLD,
        chord_fill,
        chord_stroke,
        chord_text,
        10.0,
    );

    cmds.push(Draw2dCommand::text(
        inset_text_rect(layout.sibilance_label_rect, 2.0, 4.0),
        COPY_SIBILANCE_LABEL,
        10.0,
        VocoderConsoleThemeColors::draw2d(colors.text_secondary),
    ));

    let active_sib = (state.active_sibilance_index as usize) % CONSOLE_SIBILANCE_COUNT;
    for (idx, btn) in layout.sibilance_btns.iter().enumerate() {
        let selected = idx == active_sib;
        let fill = if selected {
            colors.selection_fill
        } else {
            colors.card_bg
        };
        let stroke = if selected {
            colors.selection_border
        } else {
            colors.control_border
        };
        let text_color = colors.best_readable_text_on(fill);
        push_pill_button(
            cmds,
            *btn,
            sibilance_mode_name_zh(idx as u8),
            fill,
            stroke,
            text_color,
            10.0,
        );
    }

    let freeze_fill = if state.freeze_enabled {
        colors.status_warning
    } else {
        colors.card_bg
    };
    let freeze_stroke = if state.freeze_enabled {
        colors.focus_ring
    } else {
        colors.control_border
    };
    let freeze_text = if state.freeze_enabled {
        colors.best_readable_text_on(freeze_fill)
    } else {
        colors.text_primary
    };
    push_pill_button(
        cmds,
        layout.freeze_btn,
        COPY_FREEZE,
        freeze_fill,
        freeze_stroke,
        freeze_text,
        10.0,
    );

    push_pill_button(
        cmds,
        layout.reset_matrix_btn,
        COPY_RESET_MATRIX,
        colors.overlay_bg,
        colors.border_strong,
        colors.text_primary,
        10.0,
    );
}

pub fn push_knobs_section(
    cmds: &mut Vec<Draw2dCommand>,
    state: &VocoderConsoleViewState,
    layout: &VocoderConsoleLayout,
    colors: &VocoderConsoleThemeColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.knob_panel_rect,
        radii: [8.0; 4],
        fill: VocoderConsoleThemeColors::draw2d(colors.panel_bg),
        stroke: VocoderConsoleThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let mode_accent = colors.mode_accents[(state.active_mode_index as usize) % CONSOLE_MODE_COUNT];

    for (idx, kind) in VocoderKnobKind::ALL.iter().enumerate() {
        let card = layout.knob_cards[idx];
        let dial_rect = layout.knob_dial_rects[idx];
        let val = state.knob_value(*kind);
        let norm = kind.normalize(val);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: card,
            radii: [7.0; 4],
            fill: VocoderConsoleThemeColors::draw2d(colors.card_bg),
            stroke: VocoderConsoleThemeColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                card.origin.x + 8.0,
                card.origin.y + 5.0,
                (card.size.x - 16.0).max(24.0),
                16.0,
            ),
            knob_label_zh(*kind),
            10.5,
            VocoderConsoleThemeColors::draw2d(colors.text_primary),
        ));

        let cx = dial_rect.origin.x + dial_rect.size.x * 0.5;
        let cy = dial_rect.origin.y + dial_rect.size.y * 0.5;
        let outer_r = (dial_rect.size.x.min(dial_rect.size.y) * 0.42).clamp(14.0, 34.0);
        let arc_r = outer_r + 3.5;
        let cap_r = outer_r * 0.72;

        let start_deg = 135.0_f32;
        let sweep_deg = 270.0_f32;

        cmds.push(Draw2dCommand::Polyline {
            points: arc_points(cx, cy, arc_r, start_deg, start_deg + sweep_deg, 17),
            color: VocoderConsoleThemeColors::draw2d(colors.meter_track_bg),
            width: 3.2,
            closed: false,
            opacity: 1.0,
        });

        let val_deg = start_deg + norm * sweep_deg;
        let (active_start, active_end) = if kind.is_bipolar() {
            let center_deg = start_deg + sweep_deg * 0.5;
            if val_deg >= center_deg {
                (center_deg, val_deg)
            } else {
                (val_deg, center_deg)
            }
        } else {
            (start_deg, val_deg)
        };

        if (active_end - active_start).abs() > 1.0 {
            let arc_color = if idx == 2 || idx == 5 {
                colors.accent_primary
            } else {
                mode_accent
            };
            cmds.push(Draw2dCommand::Polyline {
                points: arc_points(cx, cy, arc_r, active_start, active_end, 13),
                color: VocoderConsoleThemeColors::draw2d(arc_color),
                width: 3.4,
                closed: false,
                opacity: 1.0,
            });
        }

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: outer_r,
            fill: VocoderConsoleThemeColors::draw2d(colors.panel_bg),
            stroke: VocoderConsoleThemeColors::draw2d(colors.border_strong),
            stroke_width: 1.4,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: cap_r,
            fill: VocoderConsoleThemeColors::draw2d(colors.overlay_bg),
            stroke: VocoderConsoleThemeColors::draw2d(colors.border_subtle),
            stroke_width: 0.9,
            opacity: 1.0,
        });

        let angle_rad = val_deg * PI / 180.0;
        let inner_pt = Vec2::new(
            cx + (cap_r * 0.30) * angle_rad.cos(),
            cy + (cap_r * 0.30) * angle_rad.sin(),
        );
        let outer_pt = Vec2::new(
            cx + (outer_r * 0.88) * angle_rad.cos(),
            cy + (outer_r * 0.88) * angle_rad.sin(),
        );
        cmds.push(Draw2dCommand::Line {
            start: inner_pt,
            end: outer_pt,
            color: VocoderConsoleThemeColors::draw2d(colors.accent_primary),
            width: 2.2,
            opacity: 1.0,
        });

        for tick_idx in 0..3 {
            let t_deg = start_deg + (tick_idx as f32) * (sweep_deg * 0.5);
            let t_rad = t_deg * PI / 180.0;
            let p0 = Vec2::new(
                cx + (arc_r + 2.0) * t_rad.cos(),
                cy + (arc_r + 2.0) * t_rad.sin(),
            );
            let p1 = Vec2::new(
                cx + (arc_r + 5.0) * t_rad.cos(),
                cy + (arc_r + 5.0) * t_rad.sin(),
            );
            cmds.push(Draw2dCommand::Line {
                start: p0,
                end: p1,
                color: VocoderConsoleThemeColors::draw2d(colors.border_strong),
                width: 1.0,
                opacity: 0.85,
            });
        }

        let lcd_h = 22.0_f32;
        let lcd_rect = Rect::new(
            card.origin.x + 8.0,
            card.origin.y + card.size.y - lcd_h - 6.0,
            (card.size.x - 16.0).max(28.0),
            lcd_h,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: lcd_rect,
            radii: [4.0; 4],
            fill: VocoderConsoleThemeColors::draw2d(colors.lcd_bg),
            stroke: VocoderConsoleThemeColors::draw2d(colors.lcd_border),
            stroke_width: 0.9,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                lcd_rect.origin.x + 6.0,
                lcd_rect.origin.y + 3.0,
                (lcd_rect.size.x - 12.0).max(16.0),
                lcd_h - 6.0,
            ),
            format_knob_value_zh(*kind, val),
            10.0,
            VocoderConsoleThemeColors::draw2d(colors.lcd_digits),
        ));
    }
}

#[must_use]
pub fn hit_test_carrier_and_knobs(
    layout: &VocoderConsoleLayout,
    x: f32,
    y: f32,
) -> Option<VocoderConsoleAction> {
    for (idx, card) in layout.carrier_cards.iter().enumerate() {
        if rect_contains(*card, x, y) {
            return Some(VocoderConsoleAction::SetCarrierSource(idx as u8));
        }
    }
    for (idx, btn) in layout.octave_btns.iter().enumerate() {
        if rect_contains(*btn, x, y) {
            return Some(VocoderConsoleAction::SetCarrierOctave((idx as i8) - 2));
        }
    }
    if rect_contains(layout.chord_hold_btn, x, y) {
        return Some(VocoderConsoleAction::ToggleChordHold);
    }
    for (idx, btn) in layout.sibilance_btns.iter().enumerate() {
        if rect_contains(*btn, x, y) {
            return Some(VocoderConsoleAction::SetSibilanceMode(idx as u8));
        }
    }
    if rect_contains(layout.freeze_btn, x, y) {
        return Some(VocoderConsoleAction::ToggleFreeze);
    }
    if rect_contains(layout.reset_matrix_btn, x, y) {
        return Some(VocoderConsoleAction::ResetBandMatrix);
    }
    for (idx, card) in layout.knob_cards.iter().enumerate() {
        if rect_contains(*card, x, y) {
            let kind = VocoderKnobKind::ALL[idx];
            let norm = (1.0 - (y - card.origin.y) / card.size.y.max(1.0)).clamp(0.0, 1.0);
            return Some(knob_action_for(kind, kind.from_normalized(norm)));
        }
    }
    None
}

fn push_pill_button(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    fill: Rgba8,
    stroke: Rgba8,
    text_color: Rgba8,
    font_size: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: VocoderConsoleThemeColors::draw2d(fill),
        stroke: VocoderConsoleThemeColors::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        inset_text_rect(rect, 5.0, 4.0),
        label,
        font_size,
        VocoderConsoleThemeColors::draw2d(text_color),
    ));
}

fn inset_text_rect(rect: Rect, pad_x: f32, pad_y: f32) -> Rect {
    Rect::new(
        rect.origin.x + pad_x,
        rect.origin.y + pad_y,
        (rect.size.x - pad_x * 2.0).max(8.0),
        (rect.size.y - pad_y * 2.0).max(10.0),
    )
}

fn arc_points(
    cx: f32,
    cy: f32,
    radius: f32,
    start_deg: f32,
    end_deg: f32,
    segments: usize,
) -> Vec<Vec2> {
    let count = segments.max(2);
    let mut pts = Vec::with_capacity(count);
    for i in 0..count {
        let t = (i as f32) / ((count - 1) as f32);
        let deg = start_deg + (end_deg - start_deg) * t;
        let rad = deg * PI / 180.0;
        pts.push(Vec2::new(cx + radius * rad.cos(), cy + radius * rad.sin()));
    }
    pts
}

fn carrier_wave_points(carrier_idx: usize, scope: Rect) -> Vec<Vec2> {
    let count = 15_usize;
    let pad_x = 4.0_f32;
    let pad_y = 4.0_f32;
    let x0 = scope.origin.x + pad_x;
    let w = (scope.size.x - pad_x * 2.0).max(8.0);
    let cy = scope.origin.y + scope.size.y * 0.5;
    let amp = (scope.size.y * 0.5 - pad_y).max(4.0);

    let mut pts = Vec::with_capacity(count);
    for i in 0..count {
        let t = (i as f32) / ((count - 1) as f32);
        let y_norm = match carrier_idx {
            0 => {
                let p = (t * 2.0) % 1.0;
                p * 2.0 - 1.0
            }
            1 => {
                let p = (t * 2.0) % 1.0;
                if p < 0.38 { 0.85 } else { -0.85 }
            }
            2 => {
                let p1 = ((t * 2.0) % 1.0) * 2.0 - 1.0;
                let p2 = ((t * 2.0 + 0.33) % 1.0) * 2.0 - 1.0;
                (p1 * 0.65 + p2 * 0.45).clamp(-1.0, 1.0)
            }
            3 => {
                let a = (t * PI * 9.0).sin() * 0.55;
                let b = (t * PI * 17.0).cos() * 0.35;
                (a + b).clamp(-1.0, 1.0)
            }
            _ => (t * PI * 4.0).sin() * (0.45 + 0.55 * (t * PI).sin()),
        };
        let px = x0 + t * w;
        let py = (cy - y_norm.clamp(-1.0, 1.0) * amp)
            .clamp(scope.origin.y + 2.0, scope.origin.y + scope.size.y - 2.0);
        pts.push(Vec2::new(px, py));
    }
    pts
}
