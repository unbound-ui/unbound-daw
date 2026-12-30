use unbound_daw_core::film_hitpoint_solver::HitPointImportance;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::film_timeline_ruler_ui::copy::{
    COPY_EMPTY_HITPOINTS, COPY_HITPOINT_LANE_TITLE, COPY_IMPORTANCE_CRITICAL,
    COPY_IMPORTANCE_MAJOR, COPY_IMPORTANCE_MINOR, COPY_STATUS_DOWNBEAT, COPY_STATUS_LOCKED,
    format_hitpoint_summary,
};
use crate::views::film_timeline_ruler_ui::state::{
    FilmHitPointVm, FilmTimelineLayoutMetrics, FilmTimelineRulerState,
};
use crate::views::film_timeline_ruler_ui::theme_bridge::FilmTimelineColors;

pub const MAX_HITPOINT_LANE_PRIMITIVES: usize = 680;
const STAGGER_ROW_COUNT: usize = 3;

#[must_use]
pub fn hitpoint_flag_rect(
    state: &FilmTimelineRulerState,
    metrics: &FilmTimelineLayoutMetrics,
    hp: &FilmHitPointVm,
    visible_index: usize,
    visible_total: usize,
) -> Rect {
    let x = metrics.frame_to_x(state, hp.frame_index);
    let compact = visible_total > 16;
    let flag_w = if compact { 50.0 } else { 96.0 };
    let flag_h = 22.0;
    let row = visible_index % STAGGER_ROW_COUNT;
    let lane_top = metrics.hitpoint_timeline_rect.origin.y + 10.0;
    let avail_h = (metrics.hitpoint_timeline_rect.size.y - 20.0).max(flag_h);
    let row_step = ((avail_h - flag_h) / ((STAGGER_ROW_COUNT - 1) as f32)).max(24.0);
    let y = (lane_top + (row as f32) * row_step).min(
        metrics.hitpoint_timeline_rect.origin.y + metrics.hitpoint_timeline_rect.size.y
            - flag_h
            - 4.0,
    );
    let max_x = metrics.timeline_x + metrics.timeline_w - flag_w - 2.0;
    let clamped_x = (x + 2.0).clamp(
        metrics.timeline_x + 2.0,
        max_x.max(metrics.timeline_x + 2.0),
    );
    Rect::new(clamped_x, y, flag_w, flag_h)
}

pub fn push_hitpoint_lane_commands(
    state: &FilmTimelineRulerState,
    metrics: &FilmTimelineLayoutMetrics,
    colors: &FilmTimelineColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.hitpoint_lane_rect,
        radii: [8.0; 4],
        fill: FilmTimelineColors::draw2d(colors.panel_bg),
        stroke: FilmTimelineColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let header_rect = Rect::new(
        metrics.hitpoint_lane_rect.origin.x + 6.0,
        metrics.hitpoint_lane_rect.origin.y + 6.0,
        metrics.header_width - 8.0,
        (metrics.hitpoint_lane_rect.size.y - 12.0).max(40.0),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: header_rect,
        radii: [6.0; 4],
        fill: FilmTimelineColors::draw2d(colors.card_bg),
        stroke: FilmTimelineColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            header_rect.origin.x + 8.0,
            header_rect.origin.y + 8.0,
            header_rect.size.x - 16.0,
            16.0,
        ),
        COPY_HITPOINT_LANE_TITLE,
        11.0,
        FilmTimelineColors::draw2d(colors.text_primary),
    ));

    let visible = state.visible_hitpoints_sorted();
    let locked_count = visible.iter().filter(|hp| hp.locked).count();
    cmds.push(Draw2dCommand::text(
        Rect::new(
            header_rect.origin.x + 8.0,
            header_rect.origin.y + 26.0,
            header_rect.size.x - 16.0,
            14.0,
        ),
        format_hitpoint_summary(visible.len(), locked_count),
        9.0,
        FilmTimelineColors::draw2d(colors.text_secondary),
    ));

    let legend_items = [
        (colors.hitpoint_critical, COPY_IMPORTANCE_CRITICAL),
        (colors.hitpoint_major, COPY_IMPORTANCE_MAJOR),
        (colors.hitpoint_minor, COPY_IMPORTANCE_MINOR),
        (colors.hitpoint_locked, COPY_STATUS_LOCKED),
        (colors.hitpoint_downbeat, COPY_STATUS_DOWNBEAT),
    ];
    for (idx, (dot_color, label)) in legend_items.iter().enumerate() {
        let row_y = header_rect.origin.y + 46.0 + (idx as f32) * 16.0;
        if row_y + 12.0 > header_rect.origin.y + header_rect.size.y {
            break;
        }
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(header_rect.origin.x + 12.0, row_y + 6.0),
            radius: 3.5,
            fill: FilmTimelineColors::draw2d(*dot_color),
            stroke: FilmTimelineColors::draw2d(colors.card_bg),
            stroke_width: 0.5,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                header_rect.origin.x + 20.0,
                row_y,
                header_rect.size.x - 26.0,
                13.0,
            ),
            *label,
            8.5,
            FilmTimelineColors::draw2d(colors.text_secondary),
        ));
    }

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(metrics.timeline_x, metrics.hitpoint_lane_rect.origin.y),
        end: Vec2::new(
            metrics.timeline_x,
            metrics.hitpoint_lane_rect.origin.y + metrics.hitpoint_lane_rect.size.y,
        ),
        color: FilmTimelineColors::draw2d(colors.border_strong),
        width: 1.0,
        opacity: 0.9,
    });

    if visible.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                metrics.timeline_x + 18.0,
                metrics.hitpoint_timeline_rect.origin.y
                    + metrics.hitpoint_timeline_rect.size.y * 0.45,
                metrics.timeline_w - 36.0,
                16.0,
            ),
            COPY_EMPTY_HITPOINTS,
            10.5,
            FilmTimelineColors::draw2d(colors.text_secondary),
        ));
        return cmds.len() - start_len;
    }

    let lane_top = metrics.hitpoint_timeline_rect.origin.y + 4.0;
    let lane_bottom =
        metrics.hitpoint_timeline_rect.origin.y + metrics.hitpoint_timeline_rect.size.y - 4.0;
    let compact = visible.len() > 16;

    for (idx, hp) in visible.iter().enumerate() {
        let x = metrics.frame_to_x(state, hp.frame_index);
        let accent = colors.importance_color(hp.importance);
        let is_selected = state
            .selected_hitpoint_id
            .as_deref()
            .is_some_and(|sel| sel == hp.id);

        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, lane_top),
            end: Vec2::new(x, lane_bottom),
            color: FilmTimelineColors::draw2d(accent),
            width: if is_selected { 2.0 } else { 1.1 },
            opacity: if is_selected { 1.0 } else { 0.72 },
        });

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(x, lane_top + 4.0),
            radius: match hp.importance {
                HitPointImportance::Critical => 4.0,
                HitPointImportance::Major => 3.2,
                HitPointImportance::Minor => 2.6,
            },
            fill: FilmTimelineColors::draw2d(accent),
            stroke: FilmTimelineColors::draw2d(colors.panel_bg),
            stroke_width: 0.75,
            opacity: 1.0,
        });

        let flag = hitpoint_flag_rect(state, metrics, hp, idx, visible.len());
        let flag_fill = if is_selected {
            colors.selection_fill
        } else {
            colors.card_bg
        };
        let flag_stroke = if is_selected {
            colors.focus_ring
        } else {
            accent
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: flag,
            radii: [4.0; 4],
            fill: FilmTimelineColors::draw2d(flag_fill),
            stroke: FilmTimelineColors::draw2d(flag_stroke),
            stroke_width: if is_selected { 1.8 } else { 1.0 },
            opacity: 0.96,
        });

        let mut dot_right_x = flag.origin.x + flag.size.x - 6.0;
        if hp.locked {
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(dot_right_x, flag.origin.y + flag.size.y * 0.5),
                radius: 2.6,
                fill: FilmTimelineColors::draw2d(colors.hitpoint_locked),
                stroke: FilmTimelineColors::draw2d(flag_fill),
                stroke_width: 0.5,
                opacity: 1.0,
            });
            dot_right_x -= 7.0;
        }
        if hp.force_downbeat {
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(dot_right_x, flag.origin.y + flag.size.y * 0.5),
                radius: 2.6,
                fill: FilmTimelineColors::draw2d(colors.hitpoint_downbeat),
                stroke: FilmTimelineColors::draw2d(flag_fill),
                stroke_width: 0.5,
                opacity: 1.0,
            });
        }

        let display_title = if compact {
            format!("#{:02}", idx + 1)
        } else {
            hp.title.clone()
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(
                flag.origin.x + 5.0,
                flag.origin.y + 4.0,
                (flag.size.x - 20.0).max(16.0),
                14.0,
            ),
            display_title,
            8.5,
            FilmTimelineColors::draw2d(colors.text_primary),
        ));
    }

    cmds.len() - start_len
}
