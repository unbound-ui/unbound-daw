use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::film_timeline_ruler_ui::copy::{
    COPY_NO_ACTIVE_CUE, COPY_PUNCH_FLASHING, COPY_PUNCH_IDLE, COPY_PUNCH_OFF, COPY_PUNCH_ON,
    COPY_STREAMER_BAR_TITLE, COPY_STREAMER_OFF, COPY_STREAMER_ON, format_countdown_readout,
    format_streamer_cue_readout,
};
use crate::views::film_timeline_ruler_ui::state::{
    FilmTimelineLayoutMetrics, FilmTimelineRulerState, PunchFlashState, sanitize_finite,
};
use crate::views::film_timeline_ruler_ui::theme_bridge::FilmTimelineColors;

pub const MAX_STREAMER_PUNCH_PRIMITIVES: usize = 240;

pub fn push_streamer_punch_bar_commands(
    state: &FilmTimelineRulerState,
    metrics: &FilmTimelineLayoutMetrics,
    colors: &FilmTimelineColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.streamer_bar_rect,
        radii: [8.0; 4],
        fill: FilmTimelineColors::draw2d(colors.card_bg),
        stroke: FilmTimelineColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.streamer_bar_rect.origin.x + 10.0,
            metrics.streamer_bar_rect.origin.y + 10.0,
            metrics.header_width - 14.0,
            16.0,
        ),
        COPY_STREAMER_BAR_TITLE,
        11.0,
        FilmTimelineColors::draw2d(colors.text_primary),
    ));

    push_toggle_chip(
        metrics.streamer_toggle_btn,
        if state.streamer_enabled {
            COPY_STREAMER_ON
        } else {
            COPY_STREAMER_OFF
        },
        state.streamer_enabled,
        colors,
        cmds,
    );
    push_toggle_chip(
        metrics.punch_toggle_btn,
        if state.punch_enabled {
            COPY_PUNCH_ON
        } else {
            COPY_PUNCH_OFF
        },
        state.punch_enabled,
        colors,
        cmds,
    );

    let (cue_progress, cue_readout) = match (&state.active_streamer, state.streamer_enabled) {
        (Some(cue), true) if cue.active => {
            let p = cue.progress_at_frame(state.playhead_frame);
            (p, format_streamer_cue_readout(&cue.label, p))
        }
        _ => (0.0, COPY_NO_ACTIVE_CUE.to_string()),
    };

    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.streamer_track_rect.origin.x,
            metrics.streamer_bar_rect.origin.y + 8.0,
            metrics.streamer_track_rect.size.x,
            15.0,
        ),
        cue_readout,
        9.5,
        FilmTimelineColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.streamer_track_rect,
        radii: [6.0; 4],
        fill: FilmTimelineColors::draw2d(colors.streamer_track_bg),
        stroke: FilmTimelineColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for quarter in 1..4 {
        let frac = (quarter as f32) * 0.25;
        let tx = metrics.streamer_track_rect.origin.x + metrics.streamer_track_rect.size.x * frac;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(tx, metrics.streamer_track_rect.origin.y + 3.0),
            end: Vec2::new(
                tx,
                metrics.streamer_track_rect.origin.y + metrics.streamer_track_rect.size.y - 3.0,
            ),
            color: FilmTimelineColors::draw2d(colors.border_subtle),
            width: 1.0,
            opacity: 0.7,
        });
    }

    if state.streamer_enabled && cue_progress > 0.0 {
        let fill_w = (metrics.streamer_track_rect.size.x * cue_progress)
            .clamp(4.0, metrics.streamer_track_rect.size.x);
        let fill_color = if cue_progress >= 0.75 {
            colors.streamer_sweep_imminent
        } else {
            colors.streamer_sweep_active
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                metrics.streamer_track_rect.origin.x,
                metrics.streamer_track_rect.origin.y,
                fill_w,
                metrics.streamer_track_rect.size.y,
            ),
            radii: [6.0; 4],
            fill: FilmTimelineColors::draw2d(fill_color),
            stroke: FilmTimelineColors::draw2d(fill_color),
            stroke_width: 0.5,
            opacity: 0.85,
        });
        let lead_x = (metrics.streamer_track_rect.origin.x + fill_w)
            .min(metrics.streamer_track_rect.origin.x + metrics.streamer_track_rect.size.x - 1.5);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(lead_x, metrics.streamer_track_rect.origin.y - 2.0),
            end: Vec2::new(
                lead_x,
                metrics.streamer_track_rect.origin.y + metrics.streamer_track_rect.size.y + 2.0,
            ),
            color: FilmTimelineColors::draw2d(colors.playhead),
            width: 2.5,
            opacity: 1.0,
        });
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.punch_lamp_rect,
        radii: [6.0; 4],
        fill: FilmTimelineColors::draw2d(colors.panel_bg),
        stroke: FilmTimelineColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let lamp_center = Vec2::new(
        metrics.punch_lamp_rect.origin.x + 26.0,
        metrics.punch_lamp_rect.origin.y + metrics.punch_lamp_rect.size.y * 0.5,
    );
    cmds.push(Draw2dCommand::Circle {
        center: lamp_center,
        radius: 17.0,
        fill: FilmTimelineColors::draw2d(colors.lcd_bg),
        stroke: FilmTimelineColors::draw2d(colors.countdown_ring),
        stroke_width: 1.5,
        opacity: 1.0,
    });

    let (lamp_fill, lamp_opacity, status_label) = if !state.punch_enabled {
        (colors.punch_idle, 0.35, COPY_PUNCH_OFF.to_string())
    } else {
        match state.punch_state {
            PunchFlashState::Idle => (colors.punch_idle, 0.45, COPY_PUNCH_IDLE.to_string()),
            PunchFlashState::PreRoll { remaining_frames } => (
                colors.streamer_sweep_imminent,
                0.85,
                format_countdown_readout(
                    remaining_frames,
                    state.frame_rate.nominal_fps(),
                    state.countdown_beats,
                ),
            ),
            PunchFlashState::Flashing { intensity } => {
                let clamped = sanitize_finite(intensity, 1.0).clamp(0.4, 1.0);
                (colors.punch_flash, clamped, COPY_PUNCH_FLASHING.to_string())
            }
        }
    };

    cmds.push(Draw2dCommand::Circle {
        center: lamp_center,
        radius: 11.0,
        fill: FilmTimelineColors::draw2d(lamp_fill),
        stroke: FilmTimelineColors::draw2d(colors.canvas_bg),
        stroke_width: 1.0,
        opacity: lamp_opacity,
    });

    for beat_idx in 0..4u8 {
        let lit = state.punch_enabled && beat_idx < state.countdown_beats;
        let dot_x = metrics.punch_lamp_rect.origin.x + 54.0 + f32::from(beat_idx) * 14.0;
        let dot_y = metrics.punch_lamp_rect.origin.y + 34.0;
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(dot_x, dot_y),
            radius: 4.0,
            fill: FilmTimelineColors::draw2d(if lit {
                colors.countdown_ring
            } else {
                colors.punch_idle
            }),
            stroke: FilmTimelineColors::draw2d(colors.panel_bg),
            stroke_width: 0.5,
            opacity: if lit { 1.0 } else { 0.4 },
        });
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.punch_lamp_rect.origin.x + 50.0,
            metrics.punch_lamp_rect.origin.y + 9.0,
            metrics.punch_lamp_rect.size.x - 56.0,
            15.0,
        ),
        status_label,
        9.0,
        FilmTimelineColors::draw2d(colors.text_primary),
    ));

    cmds.len() - start_len
}

fn push_toggle_chip(
    rect: Rect,
    label: &str,
    active: bool,
    colors: &FilmTimelineColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let fill = if active {
        colors.accent_primary
    } else {
        colors.panel_bg
    };
    let text_color = if active {
        colors.text_on_accent
    } else {
        colors.text_secondary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [4.0; 4],
        fill: FilmTimelineColors::draw2d(fill),
        stroke: FilmTimelineColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 5.0,
            rect.origin.y + 5.0,
            rect.size.x - 10.0,
            14.0,
        ),
        label,
        9.0,
        FilmTimelineColors::draw2d(text_color),
    ));
}
