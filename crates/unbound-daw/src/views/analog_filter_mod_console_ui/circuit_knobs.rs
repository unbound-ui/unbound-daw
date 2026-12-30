use std::f32::consts::PI;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::analog_filter_mod_console_ui::copy::{
    COPY_MOD_ENV, COPY_MOD_LABEL, COPY_MOD_LFO, COPY_MOD_STEP, COPY_NODE_BYPASS, COPY_NODE_ON,
    COPY_RESPONSE_LABEL, circuit_name_zh, circuit_subtitle_zh, format_knob_value_zh,
    format_mod_toggle_zh, knob_label_zh, node_name_zh, response_name_zh,
};
use crate::views::analog_filter_mod_console_ui::state::{
    AnalogFilterConsoleAction, AnalogFilterConsoleLayout, AnalogFilterConsoleViewState,
    ConsoleCircuitKind, ConsoleKnobId, ConsoleResponseKind, rect_contains,
};
use crate::views::analog_filter_mod_console_ui::theme_bridge::AnalogFilterConsoleThemeColors;

pub const CIRCUIT_MOD_SECTION_MAX_PRIMITIVES: usize = 320;
pub const KNOB_SECTION_MAX_PRIMITIVES: usize = 450;

pub fn push_circuit_response_mod_section(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AnalogFilterConsoleViewState,
    layout: &AnalogFilterConsoleLayout,
    colors: &AnalogFilterConsoleThemeColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.mid_panel_rect,
        radii: [8.0; 4],
        fill: AnalogFilterConsoleThemeColors::draw2d(colors.panel_bg),
        stroke: AnalogFilterConsoleThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let active_node = state.selected_node_index();
    for (idx, tab) in layout.node_tabs.iter().enumerate() {
        let selected = idx == active_node;
        let enabled = state.node_enabled[idx];
        let accent = colors.node_accents[idx];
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
            rect: *tab,
            radii: [6.0; 4],
            fill: AnalogFilterConsoleThemeColors::draw2d(fill),
            stroke: AnalogFilterConsoleThemeColors::draw2d(stroke),
            stroke_width: if selected { 1.6 } else { 0.9 },
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                tab.origin.x + 4.0,
                tab.origin.y + 4.0,
                4.0,
                (tab.size.y - 8.0).max(8.0),
            ),
            radii: [2.0; 4],
            fill: AnalogFilterConsoleThemeColors::draw2d(if enabled {
                accent
            } else {
                colors.meter_track_bg
            }),
            stroke: AnalogFilterConsoleThemeColors::draw2d(accent),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let pill = layout.node_enable_pills[idx];
        let text_w = (pill.origin.x - tab.origin.x - 18.0).max(40.0);
        let text_color = colors.best_readable_text_on(fill);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                tab.origin.x + 13.0,
                tab.origin.y + 5.0,
                text_w,
                (tab.size.y - 10.0).max(12.0),
            ),
            node_name_zh(idx as u8),
            10.5,
            AnalogFilterConsoleThemeColors::draw2d(text_color),
        ));

        let pill_fill = if enabled {
            colors.status_success
        } else {
            colors.meter_track_bg
        };
        let pill_text = if enabled {
            colors.best_readable_text_on(pill_fill)
        } else {
            colors.text_secondary
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: pill,
            radii: [4.0; 4],
            fill: AnalogFilterConsoleThemeColors::draw2d(pill_fill),
            stroke: AnalogFilterConsoleThemeColors::draw2d(colors.border_subtle),
            stroke_width: 0.8,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                pill.origin.x + 6.0,
                pill.origin.y + 2.0,
                (pill.size.x - 12.0).max(10.0),
                (pill.size.y - 4.0).max(10.0),
            ),
            if enabled {
                COPY_NODE_ON
            } else {
                COPY_NODE_BYPASS
            },
            9.5,
            AnalogFilterConsoleThemeColors::draw2d(pill_text),
        ));
    }

    for (idx, kind) in ConsoleCircuitKind::ALL.iter().enumerate() {
        let btn = layout.circuit_btns[idx];
        let selected = state.circuit == *kind;
        let accent = colors.circuit_accents[idx];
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
            rect: btn,
            radii: [7.0; 4],
            fill: AnalogFilterConsoleThemeColors::draw2d(fill),
            stroke: AnalogFilterConsoleThemeColors::draw2d(stroke),
            stroke_width: if selected { 2.0 } else { 1.0 },
            opacity: 1.0,
        });

        let scope_w = (btn.size.x * 0.34).clamp(44.0, 68.0);
        let scope_h = (btn.size.y - 12.0).max(28.0);
        let scope_rect = Rect::new(
            btn.origin.x + btn.size.x - 6.0 - scope_w,
            btn.origin.y + 6.0,
            scope_w,
            scope_h,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: scope_rect,
            radii: [4.0; 4],
            fill: AnalogFilterConsoleThemeColors::draw2d(colors.lcd_bg),
            stroke: AnalogFilterConsoleThemeColors::draw2d(if selected {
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
            color: AnalogFilterConsoleThemeColors::draw2d(colors.divider),
            width: 0.7,
            opacity: 0.65,
        });

        let curve_pts = circuit_icon_points(*kind, scope_rect);
        cmds.push(Draw2dCommand::Polyline {
            points: curve_pts,
            color: AnalogFilterConsoleThemeColors::draw2d(if selected {
                accent
            } else {
                colors.curve_line
            }),
            width: if selected { 1.8 } else { 1.3 },
            closed: false,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(btn.origin.x + 11.0, btn.origin.y + 15.0),
            radius: 3.5,
            fill: AnalogFilterConsoleThemeColors::draw2d(if selected {
                accent
            } else {
                colors.meter_track_bg
            }),
            stroke: AnalogFilterConsoleThemeColors::draw2d(colors.border_strong),
            stroke_width: 0.8,
            opacity: 1.0,
        });

        let text_w = (scope_rect.origin.x - btn.origin.x - 22.0).max(40.0);
        let text_color = colors.best_readable_text_on(fill);
        cmds.push(Draw2dCommand::text(
            Rect::new(btn.origin.x + 19.0, btn.origin.y + 7.0, text_w, 16.0),
            circuit_name_zh(*kind),
            11.0,
            AnalogFilterConsoleThemeColors::draw2d(text_color),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                btn.origin.x + 10.0,
                btn.origin.y + (btn.size.y - 20.0).max(24.0),
                text_w + 8.0,
                14.0,
            ),
            circuit_subtitle_zh(*kind),
            9.5,
            AnalogFilterConsoleThemeColors::draw2d(colors.text_secondary),
        ));
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.response_label_rect.origin.x + 2.0,
            layout.response_label_rect.origin.y + 5.0,
            (layout.response_label_rect.size.x - 4.0).max(20.0),
            (layout.response_label_rect.size.y - 10.0).max(12.0),
        ),
        COPY_RESPONSE_LABEL,
        10.0,
        AnalogFilterConsoleThemeColors::draw2d(colors.text_secondary),
    ));

    for (idx, kind) in ConsoleResponseKind::ALL.iter().enumerate() {
        let btn = layout.response_btns[idx];
        let active = state.response == *kind;
        let fill = if active {
            colors.accent_primary
        } else {
            colors.card_bg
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
            fill: AnalogFilterConsoleThemeColors::draw2d(fill),
            stroke: AnalogFilterConsoleThemeColors::draw2d(stroke),
            stroke_width: if active { 1.3 } else { 0.9 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                btn.origin.x + 6.0,
                btn.origin.y + 4.0,
                (btn.size.x - 12.0).max(16.0),
                (btn.size.y - 8.0).max(12.0),
            ),
            response_name_zh(*kind),
            10.0,
            AnalogFilterConsoleThemeColors::draw2d(text_color),
        ));
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.mod_label_rect.origin.x + 2.0,
            layout.mod_label_rect.origin.y + 5.0,
            (layout.mod_label_rect.size.x - 4.0).max(24.0),
            (layout.mod_label_rect.size.y - 10.0).max(12.0),
        ),
        COPY_MOD_LABEL,
        10.0,
        AnalogFilterConsoleThemeColors::draw2d(colors.text_secondary),
    ));

    let mod_items = [
        (COPY_MOD_ENV, state.env_enabled, colors.status_success),
        (COPY_MOD_LFO, state.lfo_enabled, colors.status_warning),
        (COPY_MOD_STEP, state.step_enabled, colors.accent_primary),
    ];
    for (idx, (label, is_on, on_color)) in mod_items.iter().enumerate() {
        let btn = layout.mod_toggle_btns[idx];
        let fill = if *is_on { *on_color } else { colors.card_bg };
        let stroke = if *is_on {
            colors.focus_ring
        } else {
            colors.control_border
        };
        let text_color = if *is_on {
            colors.best_readable_text_on(fill)
        } else {
            colors.text_primary
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: btn,
            radii: [5.0; 4],
            fill: AnalogFilterConsoleThemeColors::draw2d(fill),
            stroke: AnalogFilterConsoleThemeColors::draw2d(stroke),
            stroke_width: if *is_on { 1.3 } else { 0.9 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                btn.origin.x + 6.0,
                btn.origin.y + 4.0,
                (btn.size.x - 12.0).max(24.0),
                (btn.size.y - 8.0).max(12.0),
            ),
            format_mod_toggle_zh(label, *is_on),
            10.0,
            AnalogFilterConsoleThemeColors::draw2d(text_color),
        ));
    }
}

pub fn push_knobs_section(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AnalogFilterConsoleViewState,
    layout: &AnalogFilterConsoleLayout,
    colors: &AnalogFilterConsoleThemeColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.knob_panel_rect,
        radii: [8.0; 4],
        fill: AnalogFilterConsoleThemeColors::draw2d(colors.panel_bg),
        stroke: AnalogFilterConsoleThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let node_accent = colors.node_accents[state.selected_node_index()];

    for (idx, knob) in ConsoleKnobId::ALL.iter().enumerate() {
        let card = layout.knob_cards[idx];
        let dial_rect = layout.knob_dial_rects[idx];
        let val = state.knob_value(*knob);
        let norm = knob.normalize(val);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: card,
            radii: [7.0; 4],
            fill: AnalogFilterConsoleThemeColors::draw2d(colors.card_bg),
            stroke: AnalogFilterConsoleThemeColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                card.origin.x + 8.0,
                card.origin.y + 6.0,
                (card.size.x - 16.0).max(24.0),
                16.0,
            ),
            knob_label_zh(*knob),
            10.5,
            AnalogFilterConsoleThemeColors::draw2d(colors.text_primary),
        ));

        let cx = dial_rect.origin.x + dial_rect.size.x * 0.5;
        let cy = dial_rect.origin.y + dial_rect.size.y * 0.5;
        let outer_r = (dial_rect.size.x.min(dial_rect.size.y) * 0.42).max(16.0);
        let arc_r = outer_r + 3.5;
        let cap_r = outer_r * 0.72;

        let start_deg = 135.0_f32;
        let sweep_deg = 270.0_f32;

        cmds.push(Draw2dCommand::Polyline {
            points: arc_points(cx, cy, arc_r, start_deg, start_deg + sweep_deg, 17),
            color: AnalogFilterConsoleThemeColors::draw2d(colors.meter_track_bg),
            width: 3.2,
            closed: false,
            opacity: 1.0,
        });

        let val_deg = start_deg + norm * sweep_deg;
        let (active_start, active_end) = if knob.is_bipolar() {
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
            let arc_color = if idx == 0 {
                colors.accent_primary
            } else {
                node_accent
            };
            cmds.push(Draw2dCommand::Polyline {
                points: arc_points(cx, cy, arc_r, active_start, active_end, 13),
                color: AnalogFilterConsoleThemeColors::draw2d(arc_color),
                width: 3.4,
                closed: false,
                opacity: 1.0,
            });
        }

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: outer_r,
            fill: AnalogFilterConsoleThemeColors::draw2d(colors.panel_bg),
            stroke: AnalogFilterConsoleThemeColors::draw2d(colors.border_strong),
            stroke_width: 1.4,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: cap_r,
            fill: AnalogFilterConsoleThemeColors::draw2d(colors.overlay_bg),
            stroke: AnalogFilterConsoleThemeColors::draw2d(colors.border_subtle),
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
            color: AnalogFilterConsoleThemeColors::draw2d(colors.accent_primary),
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
                color: AnalogFilterConsoleThemeColors::draw2d(colors.border_strong),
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
            fill: AnalogFilterConsoleThemeColors::draw2d(colors.lcd_bg),
            stroke: AnalogFilterConsoleThemeColors::draw2d(colors.lcd_border),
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
            format_knob_value_zh(*knob, val),
            10.0,
            AnalogFilterConsoleThemeColors::draw2d(colors.lcd_digits),
        ));
    }
}

#[must_use]
pub fn hit_test_circuit_and_knobs(
    layout: &AnalogFilterConsoleLayout,
    x: f32,
    y: f32,
) -> Option<AnalogFilterConsoleAction> {
    for (idx, pill) in layout.node_enable_pills.iter().enumerate() {
        if rect_contains(*pill, x, y) {
            return Some(AnalogFilterConsoleAction::ToggleNodeEnabled(idx as u8));
        }
    }
    for (idx, tab) in layout.node_tabs.iter().enumerate() {
        if rect_contains(*tab, x, y) {
            return Some(AnalogFilterConsoleAction::SelectNode(idx as u8));
        }
    }
    for (idx, kind) in ConsoleCircuitKind::ALL.iter().enumerate() {
        if rect_contains(layout.circuit_btns[idx], x, y) {
            return Some(AnalogFilterConsoleAction::SelectCircuit(*kind));
        }
    }
    for (idx, kind) in ConsoleResponseKind::ALL.iter().enumerate() {
        if rect_contains(layout.response_btns[idx], x, y) {
            return Some(AnalogFilterConsoleAction::SelectResponse(*kind));
        }
    }
    if rect_contains(layout.mod_toggle_btns[0], x, y) {
        return Some(AnalogFilterConsoleAction::ToggleEnvelopeMod);
    }
    if rect_contains(layout.mod_toggle_btns[1], x, y) {
        return Some(AnalogFilterConsoleAction::ToggleLfoMod);
    }
    if rect_contains(layout.mod_toggle_btns[2], x, y) {
        return Some(AnalogFilterConsoleAction::ToggleStepSeqMod);
    }
    for (idx, card) in layout.knob_cards.iter().enumerate() {
        if rect_contains(*card, x, y) {
            let knob = ConsoleKnobId::ALL[idx];
            let normalized = (1.0 - (y - card.origin.y) / card.size.y.max(1.0)).clamp(0.0, 1.0);
            return Some(AnalogFilterConsoleAction::AdjustKnob { knob, normalized });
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

fn circuit_icon_points(kind: ConsoleCircuitKind, scope: Rect) -> Vec<Vec2> {
    let count = 13_usize;
    let pad_x = 4.0_f32;
    let pad_y = 4.0_f32;
    let x0 = scope.origin.x + pad_x;
    let w = (scope.size.x - pad_x * 2.0).max(8.0);
    let cy = scope.origin.y + scope.size.y * 0.5;
    let amp = (scope.size.y * 0.5 - pad_y).max(4.0);

    let mut pts = Vec::with_capacity(count);
    for i in 0..count {
        let t = (i as f32) / ((count - 1) as f32);
        let y_norm = match kind {
            ConsoleCircuitKind::MoogLadder24 => {
                let d = t - 0.52;
                let peak = 0.45 * (-d * d * 24.0).exp();
                let roll = 1.0 / (1.0 + ((t / 0.58).powf(4.0)));
                (roll * 1.4 - 0.7 + peak).clamp(-1.0, 1.0)
            }
            ConsoleCircuitKind::Ms20SallenKey => {
                let d = t - 0.55;
                let spike = 0.95 * (-d * d * 42.0).exp();
                let roll = 1.0 / (1.0 + ((t / 0.60).powf(2.5)));
                (roll * 1.1 - 0.65 + spike).clamp(-1.0, 1.0)
            }
            ConsoleCircuitKind::SemStateVariable => {
                let d = t - 0.5;
                (1.4 * (-d * d * 14.0).exp() - 0.65).clamp(-1.0, 1.0)
            }
            ConsoleCircuitKind::DiodeLadder303 => {
                let d = t - 0.46;
                let acid = 0.85 * (-d * d * 32.0).exp();
                let roll = 1.0 / (1.0 + ((t / 0.52).powf(3.2)));
                (roll * 1.25 - 0.72 + acid).clamp(-1.0, 1.0)
            }
            ConsoleCircuitKind::TripleFormantVowel => {
                let f1 = 0.75 * (-(t - 0.22).powi(2) * 55.0).exp();
                let f2 = 0.85 * (-(t - 0.52).powi(2) * 55.0).exp();
                let f3 = 0.65 * (-(t - 0.80).powi(2) * 65.0).exp();
                ((f1 + f2 + f3) * 1.15 - 0.72).clamp(-1.0, 1.0)
            }
        };
        let px = x0 + t * w;
        let py =
            (cy - y_norm * amp).clamp(scope.origin.y + 2.0, scope.origin.y + scope.size.y - 2.0);
        pts.push(Vec2::new(px, py));
    }
    pts
}
