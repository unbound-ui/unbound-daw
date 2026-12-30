use std::f32::consts::PI;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::epno_voicing_console_ui::copy::{format_knob_value_zh, knob_label_zh};
use crate::views::epno_voicing_console_ui::state::{
    EpnoConsoleIntent, EpnoConsoleLayout, EpnoConsoleState, EpnoKnobId, rect_contains,
};
use crate::views::epno_voicing_console_ui::theme_bridge::EpnoConsoleThemeColors;

pub const VOICING_KNOBS_MAX_PRIMITIVES: usize = 450;

pub fn push_voicing_knobs_section(
    cmds: &mut Vec<Draw2dCommand>,
    state: &EpnoConsoleState,
    layout: &EpnoConsoleLayout,
    colors: &EpnoConsoleThemeColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.knob_panel_rect,
        radii: [8.0; 4],
        fill: EpnoConsoleThemeColors::draw2d(colors.panel_bg),
        stroke: EpnoConsoleThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let active = state.active();

    for (idx, knob) in EpnoKnobId::ALL.iter().enumerate() {
        let card = layout.knob_cards[idx];
        let dial_rect = layout.knob_dial_rects[idx];
        let val = active.knob_value(*knob);
        let norm = knob.normalize(val);
        let knob_accent = colors.knob_accents[idx];

        cmds.push(Draw2dCommand::RoundedRect {
            rect: card,
            radii: [7.0; 4],
            fill: EpnoConsoleThemeColors::draw2d(colors.card_bg),
            stroke: EpnoConsoleThemeColors::draw2d(colors.border_subtle),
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
            11.0,
            EpnoConsoleThemeColors::draw2d(colors.text_primary),
        ));

        let cx = dial_rect.origin.x + dial_rect.size.x * 0.5;
        let cy = dial_rect.origin.y + dial_rect.size.y * 0.5;
        let outer_r = (dial_rect.size.x.min(dial_rect.size.y) * 0.42).clamp(16.0, 44.0);
        let arc_r = outer_r + 4.0;
        let cap_r = outer_r * 0.72;

        let start_deg = 135.0_f32;
        let sweep_deg = 270.0_f32;

        cmds.push(Draw2dCommand::Polyline {
            points: arc_points(cx, cy, arc_r, start_deg, start_deg + sweep_deg, 17),
            color: EpnoConsoleThemeColors::draw2d(colors.meter_track_bg),
            width: 3.4,
            closed: false,
            opacity: 1.0,
        });

        let val_deg = start_deg + norm * sweep_deg;
        if (val_deg - start_deg).abs() > 1.0 {
            let arc_color = if idx == 3 {
                colors.accent_primary
            } else {
                knob_accent
            };
            cmds.push(Draw2dCommand::Polyline {
                points: arc_points(cx, cy, arc_r, start_deg, val_deg, 13),
                color: EpnoConsoleThemeColors::draw2d(arc_color),
                width: 3.6,
                closed: false,
                opacity: 1.0,
            });
        }

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: outer_r,
            fill: EpnoConsoleThemeColors::draw2d(colors.panel_bg),
            stroke: EpnoConsoleThemeColors::draw2d(colors.border_strong),
            stroke_width: 1.4,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: cap_r,
            fill: EpnoConsoleThemeColors::draw2d(colors.overlay_bg),
            stroke: EpnoConsoleThemeColors::draw2d(colors.border_subtle),
            stroke_width: 0.9,
            opacity: 1.0,
        });

        let angle_rad = val_deg * PI / 180.0;
        let inner_pt = Vec2::new(
            cx + (cap_r * 0.28) * angle_rad.cos(),
            cy + (cap_r * 0.28) * angle_rad.sin(),
        );
        let outer_pt = Vec2::new(
            cx + (outer_r * 0.88) * angle_rad.cos(),
            cy + (outer_r * 0.88) * angle_rad.sin(),
        );
        cmds.push(Draw2dCommand::Line {
            start: inner_pt,
            end: outer_pt,
            color: EpnoConsoleThemeColors::draw2d(colors.accent_primary),
            width: 2.3,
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
                color: EpnoConsoleThemeColors::draw2d(colors.border_strong),
                width: 1.0,
                opacity: 0.85,
            });
        }

        let lcd_h = 24.0_f32;
        let lcd_rect = Rect::new(
            card.origin.x + 8.0,
            card.origin.y + card.size.y - lcd_h - 6.0,
            (card.size.x - 16.0).max(28.0),
            lcd_h,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: lcd_rect,
            radii: [4.0; 4],
            fill: EpnoConsoleThemeColors::draw2d(colors.lcd_bg),
            stroke: EpnoConsoleThemeColors::draw2d(colors.lcd_border),
            stroke_width: 0.9,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                lcd_rect.origin.x + 6.0,
                lcd_rect.origin.y + 4.0,
                (lcd_rect.size.x - 12.0).max(16.0),
                lcd_h - 8.0,
            ),
            format_knob_value_zh(*knob, val),
            10.5,
            EpnoConsoleThemeColors::draw2d(colors.lcd_digits),
        ));
    }
}

#[must_use]
pub fn hit_test_voicing_knobs(
    layout: &EpnoConsoleLayout,
    x: f32,
    y: f32,
) -> Option<EpnoConsoleIntent> {
    for (idx, card) in layout.knob_cards.iter().enumerate() {
        if rect_contains(*card, x, y) {
            let knob = EpnoKnobId::ALL[idx];
            let norm = (1.0 - (y - card.origin.y) / card.size.y.max(1.0)).clamp(0.0, 1.0);
            return Some(EpnoConsoleIntent::SetKnobValue {
                knob,
                value: knob.from_normalized(norm),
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
