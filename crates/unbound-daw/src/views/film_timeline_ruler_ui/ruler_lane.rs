use unbound_daw_core::film_timecode::{
    ALL_FILM_FRAME_RATES, TimecodeRulerTickKind, generate_timecode_ruler_ticks,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::film_timeline_ruler_ui::copy::{
    COPY_ADD_HITPOINT_LABEL, COPY_DROP_FRAME_BADGE, COPY_FRAME_RATE_LABEL,
    COPY_NON_DROP_FRAME_BADGE, COPY_OFFSET_DEC_LABEL, COPY_OFFSET_INC_LABEL, COPY_RULER_LANE_TITLE,
    COPY_SYNC_FREE_LABEL, COPY_SYNC_LOCKED_LABEL, COPY_VIEW_TITLE, format_frame_offset_badge,
    frame_rate_chip_label, subframe_mode_label,
};
use crate::views::film_timeline_ruler_ui::state::{
    FilmTimelineLayoutMetrics, FilmTimelineRulerState,
};
use crate::views::film_timeline_ruler_ui::theme_bridge::FilmTimelineColors;

pub const MAX_RULER_PRIMITIVES: usize = 320;
const MAX_GENERATED_TICKS: usize = 48;

pub fn push_ruler_and_header_commands(
    state: &FilmTimelineRulerState,
    metrics: &FilmTimelineLayoutMetrics,
    colors: &FilmTimelineColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, metrics.width, metrics.height),
        radii: [10.0; 4],
        fill: FilmTimelineColors::draw2d(colors.canvas_bg),
        stroke: FilmTimelineColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.top_bar_rect,
        radii: [8.0; 4],
        fill: FilmTimelineColors::draw2d(colors.header_bg),
        stroke: FilmTimelineColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.top_bar_rect.origin.x + 10.0,
            metrics.top_bar_rect.origin.y + 11.0,
            metrics.header_width - 14.0,
            18.0,
        ),
        COPY_VIEW_TITLE,
        12.5,
        FilmTimelineColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.lcd_rect,
        radii: [5.0; 4],
        fill: FilmTimelineColors::draw2d(colors.lcd_bg),
        stroke: FilmTimelineColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.lcd_rect.origin.x + 8.0,
            metrics.lcd_rect.origin.y + 6.0,
            metrics.lcd_rect.size.x - 16.0,
            16.0,
        ),
        state.display_playhead_timecode(),
        12.0,
        FilmTimelineColors::draw2d(colors.lcd_digits),
    ));

    push_pill_button(
        metrics.offset_dec_btn,
        COPY_OFFSET_DEC_LABEL,
        false,
        colors,
        cmds,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.offset_badge_rect,
        radii: [4.0; 4],
        fill: FilmTimelineColors::draw2d(colors.panel_bg),
        stroke: FilmTimelineColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.offset_badge_rect.origin.x + 6.0,
            metrics.offset_badge_rect.origin.y + 5.0,
            metrics.offset_badge_rect.size.x - 12.0,
            14.0,
        ),
        format_frame_offset_badge(state.frame_offset),
        9.5,
        FilmTimelineColors::draw2d(colors.text_primary),
    ));
    push_pill_button(
        metrics.offset_inc_btn,
        COPY_OFFSET_INC_LABEL,
        false,
        colors,
        cmds,
    );

    push_pill_button(
        metrics.subframe_btn,
        subframe_mode_label(state.subframe_mode),
        false,
        colors,
        cmds,
    );
    push_pill_button(
        metrics.ltc_btn,
        if state.ltc_locked {
            COPY_SYNC_LOCKED_LABEL
        } else {
            COPY_SYNC_FREE_LABEL
        },
        state.ltc_locked,
        colors,
        cmds,
    );
    push_pill_button(
        metrics.add_hitpoint_btn,
        COPY_ADD_HITPOINT_LABEL,
        true,
        colors,
        cmds,
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.rate_strip_rect,
        radii: [6.0; 4],
        fill: FilmTimelineColors::draw2d(colors.panel_bg),
        stroke: FilmTimelineColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.rate_strip_rect.origin.x + 10.0,
            metrics.rate_strip_rect.origin.y + 7.0,
            metrics.header_width - 14.0,
            16.0,
        ),
        COPY_FRAME_RATE_LABEL,
        10.5,
        FilmTimelineColors::draw2d(colors.text_secondary),
    ));

    for (idx, rate) in ALL_FILM_FRAME_RATES.iter().copied().enumerate() {
        let rect = metrics.rate_chip_rects[idx];
        let active = rate == state.frame_rate;
        push_pill_button(rect, frame_rate_chip_label(rate), active, colors, cmds);
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.ruler_rect,
        radii: [6.0; 4],
        fill: FilmTimelineColors::draw2d(colors.card_bg),
        stroke: FilmTimelineColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.ruler_rect.origin.x + 10.0,
            metrics.ruler_rect.origin.y + 7.0,
            metrics.header_width - 14.0,
            14.0,
        ),
        COPY_RULER_LANE_TITLE,
        10.5,
        FilmTimelineColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.ruler_rect.origin.x + 10.0,
            metrics.ruler_rect.origin.y + 24.0,
            metrics.header_width - 14.0,
            14.0,
        ),
        if state.frame_rate.is_drop_frame() {
            COPY_DROP_FRAME_BADGE
        } else {
            COPY_NON_DROP_FRAME_BADGE
        },
        9.5,
        FilmTimelineColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(metrics.timeline_x, metrics.ruler_rect.origin.y),
        end: Vec2::new(
            metrics.timeline_x,
            metrics.ruler_rect.origin.y + metrics.ruler_rect.size.y,
        ),
        color: FilmTimelineColors::draw2d(colors.border_strong),
        width: 1.0,
        opacity: 0.9,
    });

    let (view_start, view_end) = state.clamped_view_range();
    let ticks = generate_timecode_ruler_ticks(
        view_start,
        view_end,
        metrics.timeline_w,
        state.frame_rate,
        MAX_GENERATED_TICKS,
    )
    .unwrap_or_default();

    let ruler_bottom = metrics.ruler_rect.origin.y + metrics.ruler_rect.size.y;
    let lane_bottom = metrics.hitpoint_lane_rect.origin.y + metrics.hitpoint_lane_rect.size.y;

    for tick in &ticks {
        let x = (metrics.timeline_x + tick.x_px)
            .clamp(metrics.timeline_x, metrics.timeline_x + metrics.timeline_w);
        match tick.kind {
            TimecodeRulerTickKind::Major => {
                cmds.push(Draw2dCommand::Line {
                    start: Vec2::new(x, metrics.ruler_rect.origin.y + 20.0),
                    end: Vec2::new(x, ruler_bottom),
                    color: FilmTimelineColors::draw2d(colors.ruler_major_tick),
                    width: 1.2,
                    opacity: 0.95,
                });
                cmds.push(Draw2dCommand::Line {
                    start: Vec2::new(x, metrics.hitpoint_lane_rect.origin.y),
                    end: Vec2::new(x, lane_bottom),
                    color: FilmTimelineColors::draw2d(colors.ruler_minor_tick),
                    width: 1.0,
                    opacity: 0.35,
                });
                if let Some(label) = &tick.label {
                    let label_x = (x + 3.0).min(metrics.timeline_x + metrics.timeline_w - 72.0);
                    cmds.push(Draw2dCommand::text(
                        Rect::new(label_x, metrics.ruler_rect.origin.y + 5.0, 70.0, 14.0),
                        label.clone(),
                        9.0,
                        FilmTimelineColors::draw2d(colors.text_secondary),
                    ));
                }
            }
            TimecodeRulerTickKind::Minor => {
                cmds.push(Draw2dCommand::Line {
                    start: Vec2::new(x, ruler_bottom - 10.0),
                    end: Vec2::new(x, ruler_bottom),
                    color: FilmTimelineColors::draw2d(colors.ruler_minor_tick),
                    width: 1.0,
                    opacity: 0.75,
                });
            }
        }
    }

    let playhead_x = metrics.frame_to_x(state, state.playhead_frame);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(playhead_x, metrics.ruler_rect.origin.y + 2.0),
        end: Vec2::new(playhead_x, lane_bottom),
        color: FilmTimelineColors::draw2d(colors.playhead),
        width: 1.8,
        opacity: 0.98,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(playhead_x, metrics.ruler_rect.origin.y + 7.0),
        radius: 4.0,
        fill: FilmTimelineColors::draw2d(colors.playhead),
        stroke: FilmTimelineColors::draw2d(colors.canvas_bg),
        stroke_width: 0.75,
        opacity: 1.0,
    });

    cmds.len() - start_len
}

fn push_pill_button(
    rect: Rect,
    label: &str,
    active: bool,
    colors: &FilmTimelineColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let fill = if active {
        colors.accent_primary
    } else {
        colors.card_bg
    };
    let text_color = if active {
        colors.text_on_accent
    } else {
        colors.text_primary
    };
    let stroke = if active {
        colors.accent_primary
    } else {
        colors.border_strong
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [4.0; 4],
        fill: FilmTimelineColors::draw2d(fill),
        stroke: FilmTimelineColors::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 4.0,
            rect.origin.y + ((rect.size.y - 13.0) * 0.5).max(1.0),
            (rect.size.x - 8.0).max(10.0),
            13.0,
        ),
        label,
        9.0,
        FilmTimelineColors::draw2d(text_color),
    ));
}
