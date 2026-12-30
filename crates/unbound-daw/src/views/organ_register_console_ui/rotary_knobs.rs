use std::f32::consts::PI;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::organ_register_console_ui::copy::{
    COPY_KNOB_LABELS, COPY_PERCUSSION_TITLE, COPY_ROTARY_TITLE, COPY_SCANNER_LOWER,
    COPY_SCANNER_TITLE, COPY_SCANNER_UPPER, format_knob_value_zh, percussion_enabled_label_zh,
    percussion_fast_label_zh, percussion_harmonic_label_zh, percussion_soft_label_zh,
    rotary_speed_name_zh, rotary_speed_subtitle_zh, scanner_mode_name_zh,
};
use crate::views::organ_register_console_ui::state::{
    ORGAN_ROTARY_SPEED_COUNT, ORGAN_SCANNER_MODE_COUNT, OrganConsoleAction, OrganConsoleLayout,
    OrganConsoleViewState, knob_normalize, rect_contains,
};
use crate::views::organ_register_console_ui::theme_bridge::OrganConsoleThemeColors;

pub const PERFORMANCE_STRIP_MAX_PRIMITIVES: usize = 320;
pub const KNOB_CONSOLE_MAX_PRIMITIVES: usize = 450;

pub fn push_performance_strip(
    cmds: &mut Vec<Draw2dCommand>,
    state: &OrganConsoleViewState,
    layout: &OrganConsoleLayout,
    colors: &OrganConsoleThemeColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.mid_panel_rect,
        radii: [8.0; 4],
        fill: OrganConsoleThemeColors::draw2d(colors.panel_bg),
        stroke: OrganConsoleThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    push_rotary_half_moon_card(cmds, state, layout, colors);
    push_percussion_card(cmds, state, layout, colors);
    push_scanner_card(cmds, state, layout, colors);
}

fn push_rotary_half_moon_card(
    cmds: &mut Vec<Draw2dCommand>,
    state: &OrganConsoleViewState,
    layout: &OrganConsoleLayout,
    colors: &OrganConsoleThemeColors,
) {
    let card = layout.rotary_card_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [7.0; 4],
        fill: OrganConsoleThemeColors::draw2d(colors.card_bg),
        stroke: OrganConsoleThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 10.0, card.origin.y + 6.0, 130.0, 18.0),
        COPY_ROTARY_TITLE,
        10.5,
        OrganConsoleThemeColors::draw2d(colors.text_primary),
    ));

    let active_speed = (state.rotary_speed_index as usize) % ORGAN_ROTARY_SPEED_COUNT;
    let speed_accent = colors.speed_accents[active_speed];

    cmds.push(Draw2dCommand::text(
        Rect::new(
            card.origin.x + card.size.x - 102.0,
            card.origin.y + 6.0,
            92.0,
            18.0,
        ),
        format!(
            "{} · {}",
            rotary_speed_name_zh(active_speed as u8),
            rotary_speed_subtitle_zh(active_speed as u8)
        ),
        9.0,
        OrganConsoleThemeColors::draw2d(colors.text_secondary),
    ));

    let pivot_x = card.origin.x + card.size.x * 0.5;
    let pivot_y = card.origin.y + card.size.y - 44.0;
    let moon_r = ((card.size.y - 68.0).min(card.size.x * 0.24)).max(26.0);

    cmds.push(Draw2dCommand::Polyline {
        points: arc_points(pivot_x, pivot_y, moon_r, 180.0, 360.0, 19),
        color: OrganConsoleThemeColors::draw2d(colors.border_strong),
        width: 5.0,
        closed: false,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Polyline {
        points: arc_points(pivot_x, pivot_y, moon_r - 6.0, 192.0, 348.0, 15),
        color: OrganConsoleThemeColors::draw2d(colors.meter_track_bg),
        width: 3.0,
        closed: false,
        opacity: 1.0,
    });

    let lever_angles = [215.0_f32, 270.0_f32, 325.0_f32];
    for (idx, deg) in lever_angles.iter().enumerate() {
        let rad = deg * PI / 180.0;
        let dot_x = pivot_x + (moon_r - 1.0) * rad.cos();
        let dot_y = pivot_y + (moon_r - 1.0) * rad.sin();
        let is_on = idx == active_speed;
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(dot_x, dot_y),
            radius: if is_on { 5.0 } else { 3.5 },
            fill: OrganConsoleThemeColors::draw2d(if is_on {
                colors.speed_accents[idx]
            } else {
                colors.overlay_bg
            }),
            stroke: OrganConsoleThemeColors::draw2d(colors.border_strong),
            stroke_width: 1.0,
            opacity: 1.0,
        });
    }

    let target_rad = lever_angles[active_speed] * PI / 180.0;
    let tip_x = pivot_x + (moon_r - 6.0) * target_rad.cos();
    let tip_y = pivot_y + (moon_r - 6.0) * target_rad.sin();
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(pivot_x, pivot_y),
        end: Vec2::new(tip_x, tip_y),
        color: OrganConsoleThemeColors::draw2d(speed_accent),
        width: 3.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(pivot_x, pivot_y),
        radius: 6.5,
        fill: OrganConsoleThemeColors::draw2d(colors.overlay_bg),
        stroke: OrganConsoleThemeColors::draw2d(speed_accent),
        stroke_width: 1.6,
        opacity: 1.0,
    });

    for (idx, btn) in layout.rotary_speed_btns.iter().enumerate() {
        let selected = idx == active_speed;
        let accent = colors.speed_accents[idx];
        let fill = if selected {
            colors.selection_fill
        } else {
            colors.panel_bg
        };
        let stroke = if selected {
            accent
        } else {
            colors.control_border
        };
        let text_color = colors.best_readable_text_on(fill);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: *btn,
            radii: [5.0; 4],
            fill: OrganConsoleThemeColors::draw2d(fill),
            stroke: OrganConsoleThemeColors::draw2d(stroke),
            stroke_width: if selected { 1.5 } else { 0.9 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(btn.origin.x + 10.0, btn.origin.y + btn.size.y * 0.5),
            radius: 3.2,
            fill: OrganConsoleThemeColors::draw2d(if selected {
                accent
            } else {
                colors.meter_track_bg
            }),
            stroke: OrganConsoleThemeColors::draw2d(colors.border_strong),
            stroke_width: 0.7,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                btn.origin.x + 17.0,
                btn.origin.y + 6.0,
                (btn.size.x - 22.0).max(26.0),
                (btn.size.y - 10.0).max(12.0),
            ),
            rotary_speed_name_zh(idx as u8),
            9.5,
            OrganConsoleThemeColors::draw2d(text_color),
        ));
    }
}

fn push_percussion_card(
    cmds: &mut Vec<Draw2dCommand>,
    state: &OrganConsoleViewState,
    layout: &OrganConsoleLayout,
    colors: &OrganConsoleThemeColors,
) {
    let card = layout.percussion_card_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [7.0; 4],
        fill: OrganConsoleThemeColors::draw2d(colors.card_bg),
        stroke: OrganConsoleThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 10.0, card.origin.y + 6.0, 120.0, 18.0),
        COPY_PERCUSSION_TITLE,
        10.5,
        OrganConsoleThemeColors::draw2d(colors.text_primary),
    ));

    let paddles = [
        (
            percussion_enabled_label_zh(state.percussion_enabled),
            state.percussion_enabled,
            colors.accent_primary,
        ),
        (
            percussion_soft_label_zh(state.percussion_soft),
            state.percussion_soft,
            colors.status_success,
        ),
        (
            percussion_fast_label_zh(state.percussion_fast),
            state.percussion_fast,
            colors.status_warning,
        ),
        (
            percussion_harmonic_label_zh(state.percussion_third),
            state.percussion_third,
            colors.accent_hover,
        ),
    ];

    for (idx, (label, is_on, accent)) in paddles.iter().enumerate() {
        let rect = layout.percussion_paddles[idx];
        let fill = if *is_on {
            colors.selection_fill
        } else {
            colors.panel_bg
        };
        let stroke = if *is_on {
            *accent
        } else {
            colors.control_border
        };
        let text_color = colors.best_readable_text_on(fill);
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: OrganConsoleThemeColors::draw2d(fill),
            stroke: OrganConsoleThemeColors::draw2d(stroke),
            stroke_width: if *is_on { 1.5 } else { 0.9 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                rect.origin.x + 5.0,
                rect.origin.y + 6.0,
                4.0,
                (rect.size.y - 12.0).max(8.0),
            ),
            radii: [2.0; 4],
            fill: OrganConsoleThemeColors::draw2d(if *is_on {
                *accent
            } else {
                colors.meter_track_bg
            }),
            stroke: OrganConsoleThemeColors::draw2d(colors.border_subtle),
            stroke_width: 0.5,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 14.0,
                rect.origin.y + (rect.size.y - 16.0) * 0.5,
                (rect.size.x - 20.0).max(28.0),
                16.0,
            ),
            *label,
            10.0,
            OrganConsoleThemeColors::draw2d(text_color),
        ));
    }
}

fn push_scanner_card(
    cmds: &mut Vec<Draw2dCommand>,
    state: &OrganConsoleViewState,
    layout: &OrganConsoleLayout,
    colors: &OrganConsoleThemeColors,
) {
    let card = layout.scanner_card_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [7.0; 4],
        fill: OrganConsoleThemeColors::draw2d(colors.card_bg),
        stroke: OrganConsoleThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 10.0, card.origin.y + 6.0, 140.0, 18.0),
        COPY_SCANNER_TITLE,
        10.5,
        OrganConsoleThemeColors::draw2d(colors.text_primary),
    ));

    let routes = [
        (
            layout.scanner_upper_btn,
            COPY_SCANNER_UPPER,
            state.scanner_upper_enabled,
        ),
        (
            layout.scanner_lower_btn,
            COPY_SCANNER_LOWER,
            state.scanner_lower_enabled,
        ),
    ];
    for (btn, label, active) in routes {
        let fill = if active {
            colors.accent_primary
        } else {
            colors.panel_bg
        };
        let stroke = if active {
            colors.focus_ring
        } else {
            colors.control_border
        };
        let text_color = if active {
            colors.best_readable_text_on(fill)
        } else {
            colors.text_primary
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: btn,
            radii: [5.0; 4],
            fill: OrganConsoleThemeColors::draw2d(fill),
            stroke: OrganConsoleThemeColors::draw2d(stroke),
            stroke_width: if active { 1.3 } else { 0.9 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                btn.origin.x + 8.0,
                btn.origin.y + 4.0,
                (btn.size.x - 16.0).max(20.0),
                14.0,
            ),
            label,
            9.0,
            OrganConsoleThemeColors::draw2d(text_color),
        ));
    }

    let active_mode = (state.scanner_mode_index as usize) % ORGAN_SCANNER_MODE_COUNT;
    for (idx, btn) in layout.scanner_mode_btns.iter().enumerate() {
        let selected = idx == active_mode;
        let fill = if selected {
            colors.selection_fill
        } else {
            colors.panel_bg
        };
        let stroke = if selected {
            colors.selection_border
        } else {
            colors.control_border
        };
        let dot_color = if selected {
            if idx == 0 {
                colors.status_danger
            } else if idx <= 3 {
                colors.status_warning
            } else {
                colors.status_success
            }
        } else {
            colors.meter_track_bg
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: *btn,
            radii: [6.0; 4],
            fill: OrganConsoleThemeColors::draw2d(fill),
            stroke: OrganConsoleThemeColors::draw2d(stroke),
            stroke_width: if selected { 1.6 } else { 0.9 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(btn.origin.x + btn.size.x * 0.5, btn.origin.y + 13.0),
            radius: 4.0,
            fill: OrganConsoleThemeColors::draw2d(dot_color),
            stroke: OrganConsoleThemeColors::draw2d(colors.border_strong),
            stroke_width: 0.8,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                btn.origin.x + 4.0,
                btn.origin.y + (btn.size.y * 0.52).max(22.0),
                (btn.size.x - 8.0).max(20.0),
                18.0,
            ),
            scanner_mode_name_zh(idx as u8),
            9.5,
            OrganConsoleThemeColors::draw2d(colors.best_readable_text_on(fill)),
        ));
    }
}

pub fn push_knob_console(
    cmds: &mut Vec<Draw2dCommand>,
    state: &OrganConsoleViewState,
    layout: &OrganConsoleLayout,
    colors: &OrganConsoleThemeColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.knob_panel_rect,
        radii: [8.0; 4],
        fill: OrganConsoleThemeColors::draw2d(colors.panel_bg),
        stroke: OrganConsoleThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for (idx, card) in layout.knob_cards.iter().enumerate() {
        let dial_rect = layout.knob_dial_rects[idx];
        let val = state.knob_value(idx as u8);
        let norm = knob_normalize(idx as u8, val);
        let accent = colors.knob_accents[idx];

        cmds.push(Draw2dCommand::RoundedRect {
            rect: *card,
            radii: [7.0; 4],
            fill: OrganConsoleThemeColors::draw2d(colors.card_bg),
            stroke: OrganConsoleThemeColors::draw2d(colors.border_subtle),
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
            COPY_KNOB_LABELS[idx],
            10.5,
            OrganConsoleThemeColors::draw2d(colors.text_primary),
        ));

        let cx = dial_rect.origin.x + dial_rect.size.x * 0.5;
        let cy = dial_rect.origin.y + dial_rect.size.y * 0.5;
        let outer_r = (dial_rect.size.x.min(dial_rect.size.y) * 0.42).max(15.0);
        let arc_r = outer_r + 3.5;
        let cap_r = outer_r * 0.72;

        let start_deg = 135.0_f32;
        let sweep_deg = 270.0_f32;

        cmds.push(Draw2dCommand::Polyline {
            points: arc_points(cx, cy, arc_r, start_deg, start_deg + sweep_deg, 17),
            color: OrganConsoleThemeColors::draw2d(colors.meter_track_bg),
            width: 3.2,
            closed: false,
            opacity: 1.0,
        });

        let val_deg = start_deg + norm * sweep_deg;
        if (val_deg - start_deg).abs() > 1.0 {
            cmds.push(Draw2dCommand::Polyline {
                points: arc_points(cx, cy, arc_r, start_deg, val_deg, 13),
                color: OrganConsoleThemeColors::draw2d(accent),
                width: 3.5,
                closed: false,
                opacity: 1.0,
            });
        }

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: outer_r,
            fill: OrganConsoleThemeColors::draw2d(colors.panel_bg),
            stroke: OrganConsoleThemeColors::draw2d(colors.border_strong),
            stroke_width: 1.4,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: cap_r,
            fill: OrganConsoleThemeColors::draw2d(colors.overlay_bg),
            stroke: OrganConsoleThemeColors::draw2d(colors.border_subtle),
            stroke_width: 0.9,
            opacity: 1.0,
        });

        let angle_rad = val_deg * PI / 180.0;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(
                cx + (cap_r * 0.28) * angle_rad.cos(),
                cy + (cap_r * 0.28) * angle_rad.sin(),
            ),
            end: Vec2::new(
                cx + (outer_r * 0.88) * angle_rad.cos(),
                cy + (outer_r * 0.88) * angle_rad.sin(),
            ),
            color: OrganConsoleThemeColors::draw2d(accent),
            width: 2.3,
            opacity: 1.0,
        });

        for tick_idx in 0..3 {
            let t_deg = start_deg + (tick_idx as f32) * (sweep_deg * 0.5);
            let t_rad = t_deg * PI / 180.0;
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(
                    cx + (arc_r + 2.0) * t_rad.cos(),
                    cy + (arc_r + 2.0) * t_rad.sin(),
                ),
                end: Vec2::new(
                    cx + (arc_r + 5.0) * t_rad.cos(),
                    cy + (arc_r + 5.0) * t_rad.sin(),
                ),
                color: OrganConsoleThemeColors::draw2d(colors.border_strong),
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
            fill: OrganConsoleThemeColors::draw2d(colors.lcd_bg),
            stroke: OrganConsoleThemeColors::draw2d(colors.lcd_border),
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
            format_knob_value_zh(idx as u8, val),
            10.0,
            OrganConsoleThemeColors::draw2d(colors.lcd_digits),
        ));
    }
}

#[must_use]
pub fn hit_test_performance_and_knobs(
    layout: &OrganConsoleLayout,
    x: f32,
    y: f32,
) -> Option<OrganConsoleAction> {
    for (idx, btn) in layout.rotary_speed_btns.iter().enumerate() {
        if rect_contains(*btn, x, y) {
            return Some(OrganConsoleAction::SetRotarySpeed(idx as u8));
        }
    }

    if rect_contains(layout.percussion_paddles[0], x, y) {
        return Some(OrganConsoleAction::TogglePercussionEnabled);
    }
    if rect_contains(layout.percussion_paddles[1], x, y) {
        return Some(OrganConsoleAction::TogglePercussionSoft);
    }
    if rect_contains(layout.percussion_paddles[2], x, y) {
        return Some(OrganConsoleAction::TogglePercussionFast);
    }
    if rect_contains(layout.percussion_paddles[3], x, y) {
        return Some(OrganConsoleAction::TogglePercussionHarmonic);
    }

    if rect_contains(layout.scanner_upper_btn, x, y) {
        return Some(OrganConsoleAction::ToggleScannerUpper);
    }
    if rect_contains(layout.scanner_lower_btn, x, y) {
        return Some(OrganConsoleAction::ToggleScannerLower);
    }
    for (idx, btn) in layout.scanner_mode_btns.iter().enumerate() {
        if rect_contains(*btn, x, y) {
            return Some(OrganConsoleAction::SelectScannerMode(idx as u8));
        }
    }

    for (idx, card) in layout.knob_cards.iter().enumerate() {
        if rect_contains(*card, x, y) {
            let normalized = (1.0 - (y - card.origin.y) / card.size.y.max(1.0)).clamp(0.0, 1.0);
            return Some(OrganConsoleAction::SetKnobNormalized {
                knob_index: idx as u8,
                normalized,
            });
        }
    }

    None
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
