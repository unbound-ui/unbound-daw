use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::rtpc_transition_panel_ui::copy::{
    COPY_EMPTY_FADERS, COPY_FADER_LEGEND_SMOOTH, COPY_FADER_LEGEND_TARGET, COPY_REGION_A_HINT,
    COPY_REGION_A_TITLE,
};
use crate::views::rtpc_transition_panel_ui::state::{
    MAX_VISIBLE_FADER_SLOTS, REGION_A_MAX_PRIMITIVES, RtpcTransitionPanelState,
};
use crate::views::rtpc_transition_panel_ui::theme_bridge::RtpcPanelColors;

fn curve_eval(mode: usize, x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    match mode % 4 {
        0 => t * t * (3.0 - 2.0 * t),
        1 => t,
        2 => t * t,
        _ => 1.0 - (1.0 - t) * (1.0 - t),
    }
}

pub fn push_rtpc_faders_commands(
    state: &RtpcTransitionPanelState,
    rect: Rect,
    colors: &RtpcPanelColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: RtpcPanelColors::draw2d(colors.panel_bg),
        stroke: RtpcPanelColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 180.0, 18.0),
        COPY_REGION_A_TITLE,
        12.5,
        RtpcPanelColors::draw2d(colors.text_primary),
    ));

    let legend_x = (rect.origin.x + rect.size.x - 150.0).max(rect.origin.x + 200.0);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(legend_x, rect.origin.y + 16.0),
        end: Vec2::new(legend_x + 12.0, rect.origin.y + 16.0),
        color: RtpcPanelColors::draw2d(colors.fader_target_cursor),
        width: 2.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(legend_x + 16.0, rect.origin.y + 9.0, 40.0, 16.0),
        COPY_FADER_LEGEND_TARGET,
        10.5,
        RtpcPanelColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(legend_x + 62.0, rect.origin.y + 16.0),
        end: Vec2::new(legend_x + 74.0, rect.origin.y + 16.0),
        color: RtpcPanelColors::draw2d(colors.fader_smooth_cursor),
        width: 2.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(legend_x + 78.0, rect.origin.y + 9.0, 40.0, 16.0),
        COPY_FADER_LEGEND_SMOOTH,
        10.5,
        RtpcPanelColors::draw2d(colors.text_secondary),
    ));

    if rect.size.x >= 900.0 {
        cmds.push(Draw2dCommand::text(
            Rect::new(rect.origin.x + 148.0, rect.origin.y + 9.0, 260.0, 16.0),
            COPY_REGION_A_HINT,
            10.5,
            RtpcPanelColors::draw2d(colors.text_secondary),
        ));
    }

    let count = state.faders.len().min(MAX_VISIBLE_FADER_SLOTS);
    if count == 0 {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 16.0,
                rect.origin.y + rect.size.y * 0.5 - 8.0,
                260.0,
                18.0,
            ),
            COPY_EMPTY_FADERS,
            11.5,
            RtpcPanelColors::draw2d(colors.text_secondary),
        ));
        return cmds.len().saturating_sub(start_len);
    }

    let pad_x = 12.0;
    let gap = 8.0;
    let strip_y = rect.origin.y + 32.0;
    let strip_h = (rect.size.y - 42.0).max(110.0);
    let avail_w = (rect.size.x - pad_x * 2.0 - gap * (count.saturating_sub(1) as f32)).max(120.0);
    let strip_w = avail_w / (count as f32);

    for (idx, fader) in state.faders.iter().take(count).enumerate() {
        let sx = rect.origin.x + pad_x + (idx as f32) * (strip_w + gap);
        let card_rect = Rect::new(sx, strip_y, strip_w, strip_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: card_rect,
            radii: [6.0; 4],
            fill: RtpcPanelColors::draw2d(colors.card_bg),
            stroke: RtpcPanelColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(sx + 8.0, strip_y + 6.0, (strip_w - 16.0).max(32.0), 16.0),
            &fader.name_zh,
            11.0,
            RtpcPanelColors::draw2d(colors.text_primary),
        ));

        let curve_h = (strip_h * 0.24).clamp(28.0, 44.0);
        let curve_rect = Rect::new(
            sx + 8.0,
            strip_y + 24.0,
            (strip_w - 16.0).max(32.0),
            curve_h,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: curve_rect,
            radii: [4.0; 4],
            fill: RtpcPanelColors::draw2d(colors.lcd_bg),
            stroke: RtpcPanelColors::draw2d(colors.border_subtle),
            stroke_width: 0.8,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(
                curve_rect.origin.x + 2.0,
                curve_rect.origin.y + curve_h * 0.5,
            ),
            end: Vec2::new(
                curve_rect.origin.x + curve_rect.size.x - 2.0,
                curve_rect.origin.y + curve_h * 0.5,
            ),
            color: RtpcPanelColors::draw2d(colors.curve_grid),
            width: 0.7,
            opacity: 0.65,
        });

        let segs = 3usize;
        let inner_cw = (curve_rect.size.x - 8.0).max(16.0);
        let inner_ch = (curve_h - 8.0).max(14.0);
        for s in 0..segs {
            let x0 = (s as f32) / (segs as f32);
            let x1 = ((s + 1) as f32) / (segs as f32);
            let y0 = curve_eval(idx, x0);
            let y1 = curve_eval(idx, x1);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(
                    curve_rect.origin.x + 4.0 + x0 * inner_cw,
                    curve_rect.origin.y + curve_h - 4.0 - y0 * inner_ch,
                ),
                end: Vec2::new(
                    curve_rect.origin.x + 4.0 + x1 * inner_cw,
                    curve_rect.origin.y + curve_h - 4.0 - y1 * inner_ch,
                ),
                color: RtpcPanelColors::draw2d(colors.curve_line),
                width: 1.5,
                opacity: 0.95,
            });
        }

        let target_norm = if fader.value_norm.is_finite() {
            fader.value_norm.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let smooth_norm = if fader.smoothed_norm.is_finite() {
            fader.smoothed_norm.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let dot_y = curve_eval(idx, smooth_norm);
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(
                curve_rect.origin.x + 4.0 + smooth_norm * inner_cw,
                curve_rect.origin.y + curve_h - 4.0 - dot_y * inner_ch,
            ),
            radius: 3.0,
            fill: RtpcPanelColors::draw2d(colors.fader_smooth_cursor),
            stroke: RtpcPanelColors::draw2d(colors.lcd_bg),
            stroke_width: 0.8,
            opacity: 1.0,
        });

        let track_top = curve_rect.origin.y + curve_h + 10.0;
        let readout_h = 20.0;
        let track_h = (strip_y + strip_h - readout_h - 12.0 - track_top).max(36.0);
        let track_w = 10.0;
        let track_x = sx + strip_w * 0.5 - track_w * 0.5;
        let track_rect = Rect::new(track_x, track_top, track_w, track_h);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: track_rect,
            radii: [4.0; 4],
            fill: RtpcPanelColors::draw2d(colors.fader_track),
            stroke: RtpcPanelColors::draw2d(colors.border_subtle),
            stroke_width: 0.8,
            opacity: 1.0,
        });

        for tick in [0.25f32, 0.5, 0.75] {
            let ty = track_top + track_h * (1.0 - tick);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(track_x - 10.0, ty),
                end: Vec2::new(track_x - 3.0, ty),
                color: RtpcPanelColors::draw2d(colors.border_strong),
                width: 0.8,
                opacity: 0.75,
            });
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(track_x + track_w + 3.0, ty),
                end: Vec2::new(track_x + track_w + 10.0, ty),
                color: RtpcPanelColors::draw2d(colors.border_strong),
                width: 0.8,
                opacity: 0.75,
            });
        }

        let fill_h = (track_h * smooth_norm).max(2.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                track_x + 1.5,
                track_top + track_h - fill_h,
                track_w - 3.0,
                fill_h,
            ),
            radii: [3.0; 4],
            fill: RtpcPanelColors::draw2d(colors.fader_fill),
            stroke: RtpcPanelColors::draw2d(colors.fader_fill),
            stroke_width: 0.0,
            opacity: 0.92,
        });

        let smooth_y = track_top + track_h * (1.0 - smooth_norm);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(track_x - 12.0, smooth_y),
            end: Vec2::new(track_x + track_w + 12.0, smooth_y),
            color: RtpcPanelColors::draw2d(colors.fader_smooth_cursor),
            width: 2.2,
            opacity: 1.0,
        });

        let target_y = track_top + track_h * (1.0 - target_norm);
        let handle_rect = Rect::new(track_x - 11.0, target_y - 4.0, track_w + 22.0, 8.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: handle_rect,
            radii: [3.0; 4],
            fill: RtpcPanelColors::draw2d(colors.fader_target_cursor),
            stroke: RtpcPanelColors::draw2d(colors.border_strong),
            stroke_width: 0.8,
            opacity: 1.0,
        });

        let readout_rect = Rect::new(
            sx + 10.0,
            strip_y + strip_h - readout_h - 6.0,
            (strip_w - 20.0).max(32.0),
            readout_h,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: readout_rect,
            radii: [4.0; 4],
            fill: RtpcPanelColors::draw2d(colors.lcd_bg),
            stroke: RtpcPanelColors::draw2d(colors.lcd_border),
            stroke_width: 0.8,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                readout_rect.origin.x + 6.0,
                readout_rect.origin.y + 3.0,
                (readout_rect.size.x - 12.0).max(20.0),
                14.0,
            ),
            &fader.formatted_value,
            10.5,
            RtpcPanelColors::draw2d(colors.lcd_digits),
        ));
    }

    let emitted = cmds.len().saturating_sub(start_len);
    debug_assert!(emitted <= REGION_A_MAX_PRIMITIVES);
    emitted
}
