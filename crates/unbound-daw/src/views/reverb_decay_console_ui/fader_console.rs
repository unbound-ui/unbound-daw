use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::reverb_decay_console_ui::copy::{
    COPY_SECTION_FADER_HINT, COPY_SECTION_FADER_TITLE, fader_label, format_fader_value,
};
use crate::views::reverb_decay_console_ui::state::{
    ConsoleFaderId, ReverbDecayConsoleAction, ReverbDecayConsoleLayoutMetrics,
    ReverbDecayConsoleState,
};
use crate::views::reverb_decay_console_ui::theme_bridge::ReverbDecayConsoleColors;

fn rect_contains(rect: Rect, point: Vec2) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

pub fn render_fader_console(
    state: &ReverbDecayConsoleState,
    layout: &ReverbDecayConsoleLayoutMetrics,
    colors: &ReverbDecayConsoleColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let panel = layout.fader_panel_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: ReverbDecayConsoleColors::draw2d(colors.panel_bg),
        stroke: ReverbDecayConsoleColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 12.0, panel.origin.y + 10.0, 180.0, 20.0),
        COPY_SECTION_FADER_TITLE,
        13.0,
        ReverbDecayConsoleColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 196.0, panel.origin.y + 12.0, 420.0, 18.0),
        COPY_SECTION_FADER_HINT,
        10.5,
        ReverbDecayConsoleColors::draw2d(colors.text_secondary),
    ));

    let params = &state.active_snapshot().params;
    let defaults = &state.active_preset().defaults;

    for (idx, fader) in ConsoleFaderId::ALL.iter().enumerate() {
        let strip = layout.fader_strips[idx];
        let is_selected = state.selected_fader == Some(*fader);
        let accent = colors.fader_accent(idx);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: strip.card_rect,
            radii: [6.0; 4],
            fill: ReverbDecayConsoleColors::draw2d(if is_selected {
                colors.selection_fill
            } else {
                colors.card_bg
            }),
            stroke: ReverbDecayConsoleColors::draw2d(if is_selected {
                colors.selection_border
            } else {
                colors.border_subtle
            }),
            stroke_width: if is_selected { 1.5 } else { 1.0 },
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                strip.card_rect.origin.x + 8.0,
                strip.card_rect.origin.y + 5.0,
                (strip.card_rect.size.x - 16.0).max(24.0),
                4.0,
            ),
            radii: [2.0; 4],
            fill: ReverbDecayConsoleColors::draw2d(accent),
            stroke: ReverbDecayConsoleColors::draw2d(accent),
            stroke_width: 0.5,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                strip.card_rect.origin.x + 6.0,
                strip.card_rect.origin.y + 13.0,
                (strip.card_rect.size.x - 12.0).max(32.0),
                18.0,
            ),
            fader_label(*fader),
            11.5,
            ReverbDecayConsoleColors::draw2d(colors.text_primary),
        ));

        let track = strip.track_rect;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: track,
            radii: [4.0; 4],
            fill: ReverbDecayConsoleColors::draw2d(colors.meter_track),
            stroke: ReverbDecayConsoleColors::draw2d(colors.control_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        for tick_idx in 0..5 {
            let frac = (tick_idx as f32) / 4.0;
            let ty = track.origin.y + frac * track.size.y;
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(track.origin.x - 10.0, ty),
                end: Vec2::new(track.origin.x - 3.0, ty),
                color: ReverbDecayConsoleColors::draw2d(colors.divider),
                width: 1.0,
                opacity: 1.0,
            });
        }

        let default_norm = defaults.fader_norm(*fader);
        let default_y = track.origin.y + (1.0 - default_norm) * track.size.y;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(track.origin.x + track.size.x + 3.0, default_y),
            end: Vec2::new(track.origin.x + track.size.x + 11.0, default_y),
            color: ReverbDecayConsoleColors::draw2d(colors.text_secondary),
            width: 1.5,
            opacity: 1.0,
        });

        let norm = params.fader_norm(*fader);
        let fill_h = (norm * track.size.y).max(2.0);
        let fill_y = track.origin.y + track.size.y - fill_h;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(track.origin.x + 1.0, fill_y, track.size.x - 2.0, fill_h),
            radii: [3.0; 4],
            fill: ReverbDecayConsoleColors::draw2d(accent),
            stroke: ReverbDecayConsoleColors::draw2d(accent),
            stroke_width: 0.5,
            opacity: 1.0,
        });

        let cap_w = 28.0f32;
        let cap_h = 14.0f32;
        let cap_x = track.origin.x + (track.size.x - cap_w) * 0.5;
        let cap_y = (track.origin.y + (1.0 - norm) * track.size.y - cap_h * 0.5)
            .clamp(track.origin.y, track.origin.y + track.size.y - cap_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(cap_x, cap_y, cap_w, cap_h),
            radii: [3.0; 4],
            fill: ReverbDecayConsoleColors::draw2d(colors.overlay_bg),
            stroke: ReverbDecayConsoleColors::draw2d(if is_selected {
                colors.focus_ring
            } else {
                colors.border_strong
            }),
            stroke_width: 1.2,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(cap_x + 4.0, cap_y + cap_h * 0.5),
            end: Vec2::new(cap_x + cap_w - 4.0, cap_y + cap_h * 0.5),
            color: ReverbDecayConsoleColors::draw2d(accent),
            width: 2.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::RoundedRect {
            rect: strip.readout_rect,
            radii: [4.0; 4],
            fill: ReverbDecayConsoleColors::draw2d(colors.lcd_bg),
            stroke: ReverbDecayConsoleColors::draw2d(colors.lcd_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        let value_text = format_fader_value(*fader, params.fader_value(*fader));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                strip.readout_rect.origin.x + 5.0,
                strip.readout_rect.origin.y + 6.0,
                (strip.readout_rect.size.x - 8.0).max(24.0),
                16.0,
            ),
            &value_text,
            11.0,
            ReverbDecayConsoleColors::draw2d(colors.lcd_digits),
        ));
    }

    cmds.len().saturating_sub(start_len)
}

#[must_use]
pub fn hit_test_fader_console(
    layout: &ReverbDecayConsoleLayoutMetrics,
    point: Vec2,
) -> Option<ReverbDecayConsoleAction> {
    for (idx, fader) in ConsoleFaderId::ALL.iter().enumerate() {
        let strip = layout.fader_strips[idx];
        if rect_contains(strip.card_rect, point) {
            if point.y >= strip.track_rect.origin.y - 6.0
                && point.y <= strip.track_rect.origin.y + strip.track_rect.size.y + 6.0
            {
                let rel = (1.0
                    - ((point.y - strip.track_rect.origin.y) / strip.track_rect.size.y.max(1.0)))
                .clamp(0.0, 1.0);
                return Some(ReverbDecayConsoleAction::SetFaderNorm {
                    fader: *fader,
                    norm: rel,
                });
            }
            if rect_contains(strip.readout_rect, point) {
                return Some(ReverbDecayConsoleAction::ResetFaderDefault(*fader));
            }
            return Some(ReverbDecayConsoleAction::SelectFader(*fader));
        }
    }
    None
}
