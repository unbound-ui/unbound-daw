use std::collections::BTreeMap;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::notation_canvas_ui::copy::{
    COPY_EMPTY_SCORE, COPY_HINT_DRAG, COPY_LOD_COMPACT, COPY_LOD_FULL, COPY_LOD_SAFE,
    COPY_MEASURE_PREFIX, COPY_MEASURE_SUFFIX, COPY_PLAYHEAD_FOLLOW_OFF, COPY_PLAYHEAD_FOLLOW_ON,
    COPY_SELECTED_SUFFIX, COPY_TITLE_CANVAS, COPY_ZOOM_PREFIX,
};
use crate::views::notation_canvas_ui::glyph_draw2d::{
    RenderLod, push_accidental, push_beam, push_clef, push_jianpu_event, push_ledger_lines,
    push_notehead_and_stem, push_rest, staff_step_to_y,
};
use crate::views::notation_canvas_ui::interaction::{CanvasLayoutMetrics, HEADER_HEIGHT_PX};
use crate::views::notation_canvas_ui::state::{
    DEFAULT_CLEF_GUTTER_SP, MAX_FRAME_PRIMITIVES, NotationCanvasState, midi_to_diatonic_step,
};
use crate::views::notation_canvas_ui::theme_map::NotationCanvasPalette;

#[derive(Debug, Clone, PartialEq)]
pub struct NotationCanvasFrame {
    pub commands: Vec<Draw2dCommand>,
    pub lod: RenderLod,
    pub visible_measures: (usize, usize),
    pub staff_line_count: usize,
    pub primitive_count: usize,
}

#[must_use]
pub fn build_notation_canvas_frame(
    state: &NotationCanvasState,
    origin_x: f32,
    origin_y: f32,
    width_px: f32,
    height_px: f32,
) -> NotationCanvasFrame {
    let palette = NotationCanvasPalette::from_theme(state.theme_id);
    let metrics = CanvasLayoutMetrics::from_state(state, origin_x, origin_y, width_px, height_px);
    let vp = metrics.viewport_window(state.scroll_x_px);
    let visible = vp.visible_measure_range(&state.scene.measures, DEFAULT_CLEF_GUTTER_SP);

    let full_frame = render_with_lod(state, palette, metrics, visible, RenderLod::Full);
    if full_frame.primitive_count <= MAX_FRAME_PRIMITIVES {
        return full_frame;
    }
    let compact_frame = render_with_lod(state, palette, metrics, visible, RenderLod::Compact);
    if compact_frame.primitive_count <= MAX_FRAME_PRIMITIVES {
        return compact_frame;
    }
    let mut safe_frame = render_with_lod(state, palette, metrics, visible, RenderLod::Safe);
    if safe_frame.commands.len() > MAX_FRAME_PRIMITIVES {
        safe_frame.commands.truncate(MAX_FRAME_PRIMITIVES);
        safe_frame.primitive_count = safe_frame.commands.len();
    }
    safe_frame
}

fn lod_label(lod: RenderLod) -> &'static str {
    match lod {
        RenderLod::Full => COPY_LOD_FULL,
        RenderLod::Compact => COPY_LOD_COMPACT,
        RenderLod::Safe => COPY_LOD_SAFE,
    }
}

fn render_with_lod(
    state: &NotationCanvasState,
    palette: NotationCanvasPalette,
    metrics: CanvasLayoutMetrics,
    visible: (usize, usize),
    lod: RenderLod,
) -> NotationCanvasFrame {
    let mut cmds = Vec::with_capacity(256);
    let paper = NotationCanvasPalette::draw(palette.paper_bg);
    let header_bg = NotationCanvasPalette::draw(palette.header_bg);
    let ink = NotationCanvasPalette::draw(palette.ink_primary);
    let ink_sub = NotationCanvasPalette::draw(palette.ink_secondary);
    let staff_col = NotationCanvasPalette::draw(palette.staff_line);
    let barline_col = NotationCanvasPalette::draw(palette.barline);
    let divider_col = NotationCanvasPalette::draw(palette.divider);
    let playhead_col = NotationCanvasPalette::draw(palette.playhead);
    let sel_fill = NotationCanvasPalette::draw(palette.selection_fill);
    let sel_stroke = NotationCanvasPalette::draw(palette.selection_stroke);
    let ghost_col = NotationCanvasPalette::draw(palette.ghost_fill.with_alpha(175));
    let jianpu_accent = NotationCanvasPalette::draw(palette.jianpu_accent);

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(
            metrics.origin_x,
            metrics.origin_y,
            metrics.width_px,
            metrics.height_px,
        ),
        fill: paper,
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(
            metrics.origin_x,
            metrics.origin_y,
            metrics.width_px,
            HEADER_HEIGHT_PX,
        ),
        fill: header_bg,
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(metrics.origin_x, metrics.origin_y + HEADER_HEIGHT_PX),
        end: Vec2::new(
            metrics.origin_x + metrics.width_px,
            metrics.origin_y + HEADER_HEIGHT_PX,
        ),
        color: divider_col,
        width: 1.0,
        opacity: 1.0,
    });

    let follow_label = if state.follow_playhead {
        COPY_PLAYHEAD_FOLLOW_ON
    } else {
        COPY_PLAYHEAD_FOLLOW_OFF
    };
    let zoom_pct = (state.zoom * 100.0).round() as u32;
    let status_summary = format!(
        "{} · {} · {} · {} {}% · {}",
        COPY_TITLE_CANVAS,
        state.view_mode.label(),
        follow_label,
        COPY_ZOOM_PREFIX,
        zoom_pct,
        lod_label(lod),
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.origin_x + 12.0,
            metrics.origin_y + 8.0,
            (metrics.width_px - 200.0).max(120.0),
            20.0,
        ),
        status_summary,
        12.0,
        ink,
    ));

    if !state.selected_event_ids.is_empty() {
        let sel_text = format!(
            "{} {}",
            state.selected_event_ids.len(),
            COPY_SELECTED_SUFFIX
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(
                metrics.origin_x + metrics.width_px - 150.0,
                metrics.origin_y + 8.0,
                138.0,
                20.0,
            ),
            sel_text,
            12.0,
            jianpu_accent,
        ));
    }

    let vp = metrics.viewport_window(state.scroll_x_px);
    let mut staff_line_count = 0usize;

    if state.scene.measures.is_empty() {
        let body = metrics.body_rect();
        cmds.push(Draw2dCommand::text(
            Rect::new(
                body.origin.x + 24.0,
                body.origin.y + 40.0,
                body.size.x - 48.0,
                24.0,
            ),
            COPY_EMPTY_SCORE,
            14.0,
            ink_sub,
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                body.origin.x + 24.0,
                body.origin.y + 68.0,
                body.size.x - 48.0,
                20.0,
            ),
            COPY_HINT_DRAG,
            12.0,
            ink_sub,
        ));
        let count = cmds.len();
        return NotationCanvasFrame {
            commands: cmds,
            lod,
            visible_measures: (0, 0),
            staff_line_count,
            primitive_count: count,
        };
    }

    if state.view_mode.shows_staff() {
        let line_x0 = metrics.origin_x;
        let line_x1 = metrics.origin_x + metrics.width_px;
        for line_idx in 0..5 {
            let y = metrics.staff_top_y + (line_idx as f32) * metrics.sp_px;
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(line_x0, y),
                end: Vec2::new(line_x1, y),
                color: staff_col,
                width: (metrics.sp_px * 0.11).max(1.0),
                opacity: 1.0,
            });
            staff_line_count += 1;
        }
        let clef_x = metrics.origin_x + (metrics.sp_px * 1.4).max(10.0);
        push_clef(
            &mut cmds,
            state.scene.clef,
            clef_x,
            metrics.staff_top_y,
            metrics.sp_px,
            ink,
        );
    }

    let (first_m, last_m) = visible;
    let mut measure_x_sp = state.scene.measure_start_x_sp(first_m);
    let mut beam_groups: BTreeMap<u32, Vec<(f32, f32, u8, Draw2dColor)>> = BTreeMap::new();

    for measure in &state.scene.measures[first_m..last_m] {
        if cmds.len() + 12 >= MAX_FRAME_PRIMITIVES {
            break;
        }
        let m_left_px = vp.sp_to_screen_x(measure_x_sp, metrics.origin_x);
        let m_right_px = vp.sp_to_screen_x(measure_x_sp + measure.width_sp, metrics.origin_x);

        if state.view_mode.shows_staff() {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(m_left_px, metrics.staff_top_y),
                end: Vec2::new(m_left_px, metrics.staff_top_y + 4.0 * metrics.sp_px),
                color: barline_col,
                width: 1.0,
                opacity: 1.0,
            });
        }
        if state.view_mode.shows_jianpu() {
            let j_top = metrics.jianpu_y - metrics.sp_px * 1.1;
            let j_bot = metrics.jianpu_y + metrics.sp_px * 1.2;
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(m_left_px, j_top),
                end: Vec2::new(m_left_px, j_bot),
                color: divider_col,
                width: 1.0,
                opacity: 1.0,
            });
        }

        if lod != RenderLod::Safe {
            let label = format!(
                "{}{}{}",
                COPY_MEASURE_PREFIX, measure.number, COPY_MEASURE_SUFFIX
            );
            let num_y = if state.view_mode.shows_staff() {
                metrics.staff_top_y - metrics.sp_px * 2.4
            } else {
                metrics.jianpu_y - metrics.sp_px * 2.6
            };
            cmds.push(Draw2dCommand::text(
                Rect::new(m_left_px + 4.0, num_y, 72.0, 14.0),
                label,
                10.0,
                ink_sub,
            ));
        }

        for event in &measure.events {
            if cmds.len() + 14 >= MAX_FRAME_PRIMITIVES {
                break;
            }
            let ex_sp = measure_x_sp + event.x_in_measure_sp(measure.width_sp);
            let ex_px = vp.sp_to_screen_x(ex_sp, metrics.origin_x);
            if ex_px < metrics.origin_x - metrics.sp_px * 2.0
                || ex_px > metrics.origin_x + metrics.width_px + metrics.sp_px * 2.0
            {
                continue;
            }
            let selected = state.selected_event_ids.contains(&event.id);
            let event_color = if selected { sel_stroke } else { ink };

            if state.view_mode.shows_staff() {
                let ey_px = staff_step_to_y(metrics.staff_top_y, metrics.sp_px, event.staff_step);
                if selected {
                    cmds.push(Draw2dCommand::RoundedRect {
                        rect: Rect::new(
                            ex_px - metrics.sp_px * 0.9,
                            ey_px - metrics.sp_px * 0.85,
                            metrics.sp_px * 1.8,
                            metrics.sp_px * 1.7,
                        ),
                        radii: [3.0; 4],
                        fill: sel_fill,
                        stroke: sel_stroke,
                        stroke_width: 1.0,
                        opacity: 1.0,
                    });
                }
                if event.is_rest {
                    push_rest(
                        &mut cmds,
                        ex_px,
                        metrics.staff_top_y,
                        event.duration,
                        metrics.sp_px,
                        event_color,
                    );
                } else {
                    if lod == RenderLod::Full {
                        push_ledger_lines(
                            &mut cmds,
                            ex_px,
                            event.staff_step,
                            metrics.staff_top_y,
                            metrics.sp_px,
                            staff_col,
                        );
                        push_accidental(
                            &mut cmds,
                            event.accidental,
                            ex_px,
                            ey_px,
                            metrics.sp_px,
                            event_color,
                        );
                    }
                    let has_beam = event.beam_group.is_some();
                    if let Some((stem_x, stem_end_y)) = push_notehead_and_stem(
                        &mut cmds,
                        ex_px,
                        ey_px,
                        event.staff_step,
                        event.duration,
                        metrics.sp_px,
                        event_color,
                        palette,
                        lod,
                        !has_beam,
                    ) && let Some(group_id) = event.beam_group
                    {
                        beam_groups.entry(group_id).or_default().push((
                            stem_x,
                            stem_end_y,
                            event.duration.beam_count(),
                            event_color,
                        ));
                    }
                }
            }

            if state.view_mode.shows_jianpu() {
                if selected {
                    cmds.push(Draw2dCommand::RoundedRect {
                        rect: Rect::new(
                            ex_px - metrics.sp_px * 0.72,
                            metrics.jianpu_y - metrics.sp_px * 0.9,
                            metrics.sp_px * 1.44,
                            metrics.sp_px * 1.9,
                        ),
                        radii: [3.0; 4],
                        fill: sel_fill,
                        stroke: sel_stroke,
                        stroke_width: 1.0,
                        opacity: 1.0,
                    });
                }
                push_jianpu_event(
                    &mut cmds,
                    ex_px,
                    metrics.jianpu_y,
                    event.jianpu_degree,
                    event.jianpu_octave_shift,
                    event.duration,
                    event.is_rest,
                    metrics.sp_px,
                    if selected { jianpu_accent } else { ink },
                    lod,
                );
            }
        }

        if state.view_mode.shows_staff() && m_right_px <= metrics.origin_x + metrics.width_px + 2.0
        {
            let _ = m_right_px;
        }
        measure_x_sp += measure.width_sp;
    }

    if state.view_mode.shows_staff() && lod != RenderLod::Safe {
        for group in beam_groups.values() {
            if cmds.len() + 4 >= MAX_FRAME_PRIMITIVES {
                break;
            }
            if group.len() >= 2 {
                let first = group[0];
                let last = group[group.len() - 1];
                let beam_count = group.iter().map(|item| item.2).max().unwrap_or(1);
                push_beam(
                    &mut cmds,
                    Vec2::new(first.0, first.1),
                    Vec2::new(last.0, last.1),
                    beam_count,
                    metrics.sp_px,
                    first.3,
                );
            }
        }
    }

    if let Some(drag) = state.drag_session
        && let Some(anchor) = state.scene.find_event(drag.anchor_event_id)
        && anchor.measure_index >= first_m
        && anchor.measure_index < last_m
        && cmds.len() + 8 <= MAX_FRAME_PRIMITIVES
    {
        let m_start = state.scene.measure_start_x_sp(anchor.measure_index);
        let m_w = state
            .scene
            .measures
            .get(anchor.measure_index)
            .map_or(24.0, |m| m.width_sp);
        let gx = vp.sp_to_screen_x(m_start + anchor.x_in_measure_sp(m_w), metrics.origin_x);
        let g_step = midi_to_diatonic_step(drag.current_midi);
        let gy = staff_step_to_y(metrics.staff_top_y, metrics.sp_px, g_step);
        if state.view_mode.shows_staff() {
            let _ = push_notehead_and_stem(
                &mut cmds,
                gx,
                gy,
                g_step,
                anchor.duration,
                metrics.sp_px,
                ghost_col,
                palette,
                RenderLod::Compact,
                false,
            );
        }
        let hint = drag.ghost_hint(state.scene.key_tonic_pc);
        let tip_rect = Rect::new(gx + metrics.sp_px, gy - metrics.sp_px * 2.2, 136.0, 22.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: tip_rect,
            radii: [4.0; 4],
            fill: NotationCanvasPalette::draw(palette.tooltip_bg),
            stroke: NotationCanvasPalette::draw(palette.tooltip_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                tip_rect.origin.x + 6.0,
                tip_rect.origin.y + 3.0,
                124.0,
                16.0,
            ),
            hint,
            11.0,
            ink,
        ));
    }

    let playhead_px = vp.sp_to_screen_x(state.playhead_x_sp, metrics.origin_x);
    if playhead_px >= metrics.origin_x
        && playhead_px <= metrics.origin_x + metrics.width_px
        && cmds.len() < MAX_FRAME_PRIMITIVES
    {
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(playhead_px, metrics.origin_y + HEADER_HEIGHT_PX),
            end: Vec2::new(playhead_px, metrics.origin_y + metrics.height_px),
            color: playhead_col,
            width: 2.0,
            opacity: 1.0,
        });
    }

    let count = cmds.len();
    NotationCanvasFrame {
        commands: cmds,
        lod,
        visible_measures: visible,
        staff_line_count,
        primitive_count: count,
    }
}
