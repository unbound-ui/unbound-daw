use std::f32::consts::PI;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::saturator_topology_console_ui::copy::{
    COPY_BAND_BYPASS, COPY_BAND_MUTE, COPY_BAND_SOLO, band_name_zh, format_knob_value_zh,
    knob_label_zh, topology_name_zh, topology_subtitle_zh,
};
use crate::views::saturator_topology_console_ui::state::{
    CONSOLE_TOPOLOGY_COUNT, ConsoleKnobKind, SaturatorConsoleAction, SaturatorConsoleLayout,
    SaturatorConsoleViewState, knob_action_for, rect_contains,
};
use crate::views::saturator_topology_console_ui::theme_bridge::SaturatorConsoleThemeColors;

pub const TOPOLOGY_SECTION_MAX_PRIMITIVES: usize = 320;
pub const KNOB_SECTION_MAX_PRIMITIVES: usize = 450;

pub fn push_band_and_topology_section(
    cmds: &mut Vec<Draw2dCommand>,
    state: &SaturatorConsoleViewState,
    layout: &SaturatorConsoleLayout,
    colors: &SaturatorConsoleThemeColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.mid_panel_rect,
        radii: [8.0; 4],
        fill: SaturatorConsoleThemeColors::draw2d(colors.panel_bg),
        stroke: SaturatorConsoleThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let active_band_idx = state.active_band_index();
    for (idx, tab) in layout.band_tabs.iter().enumerate() {
        let band = &state.bands[idx];
        let selected = idx == active_band_idx;
        let accent = colors.band_accents[idx];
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
            fill: SaturatorConsoleThemeColors::draw2d(fill),
            stroke: SaturatorConsoleThemeColors::draw2d(stroke),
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
            fill: SaturatorConsoleThemeColors::draw2d(accent),
            stroke: SaturatorConsoleThemeColors::draw2d(accent),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let label = format!(
            "{} · {}",
            band_name_zh(idx as u8),
            topology_name_zh(band.topology_index)
        );
        let text_color = colors.best_readable_text_on(fill);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                tab.origin.x + 13.0,
                tab.origin.y + 5.0,
                (tab.size.x - 86.0).max(40.0),
                (tab.size.y - 10.0).max(12.0),
            ),
            label,
            10.5,
            SaturatorConsoleThemeColors::draw2d(text_color),
        ));

        let led_w = 20.0_f32;
        let led_h = (tab.size.y - 8.0).clamp(14.0, 20.0);
        let led_y = tab.origin.y + (tab.size.y - led_h) * 0.5;
        let leds = [
            (COPY_BAND_BYPASS, band.bypass, colors.status_warning),
            (COPY_BAND_SOLO, band.solo, colors.status_success),
            (COPY_BAND_MUTE, band.mute, colors.status_danger),
        ];
        for (led_idx, (tag, is_on, on_color)) in leds.iter().enumerate() {
            let lx = tab.origin.x + tab.size.x - 6.0 - ((3 - led_idx) as f32) * (led_w + 3.0) + 3.0;
            let led_rect = Rect::new(lx, led_y, led_w, led_h);
            let led_fill = if *is_on {
                *on_color
            } else {
                colors.meter_track_bg
            };
            let led_text = if *is_on {
                colors.best_readable_text_on(*on_color)
            } else {
                colors.text_secondary
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: led_rect,
                radii: [4.0; 4],
                fill: SaturatorConsoleThemeColors::draw2d(led_fill),
                stroke: SaturatorConsoleThemeColors::draw2d(colors.border_subtle),
                stroke_width: 0.7,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    led_rect.origin.x + 4.0,
                    led_rect.origin.y + 1.5,
                    led_w - 8.0,
                    led_h - 3.0,
                ),
                *tag,
                9.0,
                SaturatorConsoleThemeColors::draw2d(led_text),
            ));
        }
    }

    let active_topo = (state.active_band().topology_index as usize) % CONSOLE_TOPOLOGY_COUNT;
    for (idx, btn) in layout.topology_btns.iter().enumerate() {
        let selected = idx == active_topo;
        let accent = colors.topology_accents[idx];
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
            rect: *btn,
            radii: [7.0; 4],
            fill: SaturatorConsoleThemeColors::draw2d(fill),
            stroke: SaturatorConsoleThemeColors::draw2d(stroke),
            stroke_width: if selected { 2.0 } else { 1.0 },
            opacity: 1.0,
        });

        let scope_w = (btn.size.x * 0.34).clamp(44.0, 62.0);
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
            fill: SaturatorConsoleThemeColors::draw2d(colors.lcd_bg),
            stroke: SaturatorConsoleThemeColors::draw2d(if selected {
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
            color: SaturatorConsoleThemeColors::draw2d(colors.divider),
            width: 0.7,
            opacity: 0.65,
        });

        let wave_pts = topology_icon_points(idx, scope_rect);
        cmds.push(Draw2dCommand::Polyline {
            points: wave_pts,
            color: SaturatorConsoleThemeColors::draw2d(if selected {
                accent
            } else {
                colors.curve_line
            }),
            width: if selected { 1.8 } else { 1.3 },
            closed: false,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(btn.origin.x + 11.0, btn.origin.y + 14.0),
            radius: 3.5,
            fill: SaturatorConsoleThemeColors::draw2d(if selected {
                accent
            } else {
                colors.meter_track_bg
            }),
            stroke: SaturatorConsoleThemeColors::draw2d(colors.border_strong),
            stroke_width: 0.8,
            opacity: 1.0,
        });

        let text_w = (scope_rect.origin.x - btn.origin.x - 22.0).max(36.0);
        let text_color = colors.best_readable_text_on(fill);
        cmds.push(Draw2dCommand::text(
            Rect::new(btn.origin.x + 19.0, btn.origin.y + 7.0, text_w, 16.0),
            topology_name_zh(idx as u8),
            11.5,
            SaturatorConsoleThemeColors::draw2d(text_color),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                btn.origin.x + 10.0,
                btn.origin.y + (btn.size.y - 20.0).max(24.0),
                text_w + 8.0,
                14.0,
            ),
            topology_subtitle_zh(idx as u8),
            9.5,
            SaturatorConsoleThemeColors::draw2d(colors.text_secondary),
        ));
    }
}

pub fn push_knobs_section(
    cmds: &mut Vec<Draw2dCommand>,
    state: &SaturatorConsoleViewState,
    layout: &SaturatorConsoleLayout,
    colors: &SaturatorConsoleThemeColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.knob_panel_rect,
        radii: [8.0; 4],
        fill: SaturatorConsoleThemeColors::draw2d(colors.panel_bg),
        stroke: SaturatorConsoleThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let active_band = state.active_band();
    let band_accent = colors.band_accents[state.active_band_index()];

    for (idx, kind) in ConsoleKnobKind::ALL.iter().enumerate() {
        let card = layout.knob_cards[idx];
        let dial_rect = layout.knob_dial_rects[idx];
        let val = active_band.knob_value(*kind);
        let norm = kind.normalize(val);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: card,
            radii: [7.0; 4],
            fill: SaturatorConsoleThemeColors::draw2d(colors.card_bg),
            stroke: SaturatorConsoleThemeColors::draw2d(colors.border_subtle),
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
            SaturatorConsoleThemeColors::draw2d(colors.text_primary),
        ));

        let cx = dial_rect.origin.x + dial_rect.size.x * 0.5;
        let cy = dial_rect.origin.y + dial_rect.size.y * 0.5;
        let outer_r = (dial_rect.size.x.min(dial_rect.size.y) * 0.44).max(16.0);
        let arc_r = outer_r + 3.5;
        let cap_r = outer_r * 0.72;

        let start_deg = 135.0_f32;
        let sweep_deg = 270.0_f32;

        cmds.push(Draw2dCommand::Polyline {
            points: arc_points(cx, cy, arc_r, start_deg, start_deg + sweep_deg, 17),
            color: SaturatorConsoleThemeColors::draw2d(colors.meter_track_bg),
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
            let arc_color = if idx == 0 {
                colors.accent_primary
            } else {
                band_accent
            };
            cmds.push(Draw2dCommand::Polyline {
                points: arc_points(cx, cy, arc_r, active_start, active_end, 13),
                color: SaturatorConsoleThemeColors::draw2d(arc_color),
                width: 3.4,
                closed: false,
                opacity: 1.0,
            });
        }

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: outer_r,
            fill: SaturatorConsoleThemeColors::draw2d(colors.panel_bg),
            stroke: SaturatorConsoleThemeColors::draw2d(colors.border_strong),
            stroke_width: 1.4,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: cap_r,
            fill: SaturatorConsoleThemeColors::draw2d(colors.overlay_bg),
            stroke: SaturatorConsoleThemeColors::draw2d(colors.border_subtle),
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
            color: SaturatorConsoleThemeColors::draw2d(colors.accent_primary),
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
                color: SaturatorConsoleThemeColors::draw2d(colors.border_strong),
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
            fill: SaturatorConsoleThemeColors::draw2d(colors.lcd_bg),
            stroke: SaturatorConsoleThemeColors::draw2d(colors.lcd_border),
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
            SaturatorConsoleThemeColors::draw2d(colors.lcd_digits),
        ));
    }
}

#[must_use]
pub fn hit_test_band_topology_and_knobs(
    state: &SaturatorConsoleViewState,
    layout: &SaturatorConsoleLayout,
    x: f32,
    y: f32,
) -> Option<SaturatorConsoleAction> {
    for (idx, tab) in layout.band_tabs.iter().enumerate() {
        if rect_contains(*tab, x, y) {
            return Some(SaturatorConsoleAction::SelectBand(idx as u8));
        }
    }

    let band = state.active_band_index() as u8;
    for (idx, btn) in layout.topology_btns.iter().enumerate() {
        if rect_contains(*btn, x, y) {
            return Some(SaturatorConsoleAction::SetTopology(band, idx as u8));
        }
    }

    for (idx, card) in layout.knob_cards.iter().enumerate() {
        if rect_contains(*card, x, y) {
            let kind = ConsoleKnobKind::ALL[idx];
            let norm = (1.0 - (y - card.origin.y) / card.size.y.max(1.0)).clamp(0.0, 1.0);
            let value = kind.from_normalized(norm);
            return Some(knob_action_for(band, kind, value));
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

fn topology_icon_points(topo_idx: usize, scope: Rect) -> Vec<Vec2> {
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
        let u = t * 2.0 - 1.0;
        let y_norm = match topo_idx {
            0 => (u * 1.8 + 0.25).tanh() - 0.25_f32.tanh() * 0.5,
            1 => {
                let g = u * 2.8;
                g / (1.0 + g * g).sqrt()
            }
            2 => (u * 1.4 - 0.15 * u * u).clamp(-1.0, 1.0),
            3 => (2.0 / PI) * (PI * 0.5 * u * 2.2).atan(),
            4 => (u * PI * 1.15).sin(),
            _ => (u * 3.0).round() / 3.0,
        };
        let px = x0 + t * w;
        let py = (cy - y_norm.clamp(-1.0, 1.0) * amp)
            .clamp(scope.origin.y + 2.0, scope.origin.y + scope.size.y - 2.0);
        pts.push(Vec2::new(px, py));
    }
    pts
}
