use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, SegmentedDesc, TextStyle, ui_key,
};
use unbound_daw_core::diff::{DiffOverlaySnapshot, GhostChangeKind};
use unbound_daw_core::id::{ClipId, TrackId};
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::PPQ;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::tracks::build_track_header_list;
use crate::views::viewmodel::{
    ClipDragMode, LoopBraceDragMode, MAX_FRAME_PRIMITIVES_BUDGET, QuantizeGrid, TimelineViewState,
    WorkspaceAction, compute_bar_ruler_step, track_accent_bar_token, track_color_token,
};

pub const TIMELINE_RULER_HEIGHT_PX: f32 = 32.0;
pub const TIMELINE_LOOP_LANE_HEIGHT_PX: f32 = 14.0;
pub const LOOP_BRACE_HANDLE_PX: f32 = 8.0;
pub const CLIP_RESIZE_HANDLE_PX: f32 = 8.0;

pub const KEY_TIMELINE_ROOT: u64 = 0xD2C0_0001;
pub const KEY_TIMELINE_CANVAS: u64 = 0xD2C0_0002;
pub const KEY_TIMELINE_QUANTIZE: u64 = 0xD2C0_0003;
pub const KEY_TIMELINE_SPLIT_BTN: u64 = 0xD2C0_0004;
pub const KEY_TIMELINE_DUP_BTN: u64 = 0xD2C0_0005;
pub const KEY_TIMELINE_DEL_BTN: u64 = 0xD2C0_0006;

pub fn build_arrangement_timeline_view(
    project: &Project,
    view_state: &TimelineViewState,
    playhead_tick: u64,
    header_width_px: f32,
    canvas_width: f32,
    canvas_height: f32,
    view: &mut ViewBuilder<'_>,
) {
    build_arrangement_timeline_view_with_diff(
        project,
        view_state,
        playhead_tick,
        header_width_px,
        canvas_width,
        canvas_height,
        None,
        view,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn build_arrangement_timeline_view_with_diff(
    project: &Project,
    view_state: &TimelineViewState,
    playhead_tick: u64,
    header_width_px: f32,
    canvas_width: f32,
    canvas_height: f32,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    view: &mut ViewBuilder<'_>,
) {
    let root_desc = RawNodeDesc::container()
        .width(Dim::percent(100.0))
        .height(Dim::percent(100.0))
        .gap(6.0);
    view.container(KEY_TIMELINE_ROOT, root_desc, |root| {
        let toolbar_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .height(Dim::px(28.0))
            .gap(8.0);
        root.container(ui_key!("daw_tl_toolbar"), toolbar_desc, |bar| {
            bar.text(
                ui_key!("daw_tl_title"),
                "编曲时间轴",
                TextStyle::sized(13.0),
            );

            let q_seg =
                SegmentedDesc::new(Rect::ZERO, &["1/4", "1/8", "1/16", "1/32", "1/8T", "1/16T"])
                    .with_selected(view_state.quantize_grid.index());
            bar.segmented_action(KEY_TIMELINE_QUANTIZE, q_seg, |idx| {
                WorkspaceAction::SetTimelineQuantize(QuantizeGrid::from_index(idx))
            });
            bar.declare_semantic(KEY_TIMELINE_QUANTIZE, Role::RadioGroup, "时间轴量化精度");

            if let (Some(track_id), Some(clip_id)) =
                (view_state.selected_track_id, view_state.selected_clip_id)
            {
                let split_btn = ButtonDesc::new(Rect::ZERO, "切分")
                    .with_variant(ButtonVariant::Secondary)
                    .compact()
                    .with_accessible_name("在播放头切分选中片段");
                bar.button_action(
                    KEY_TIMELINE_SPLIT_BTN,
                    split_btn,
                    WorkspaceAction::SplitMidiClip {
                        track_id,
                        clip_id,
                        split_tick: playhead_tick,
                    },
                );

                if let Some(clip) = project
                    .tracks
                    .get(&track_id)
                    .and_then(|t| t.clips.get(&clip_id))
                {
                    let target_start = clip.start.get().saturating_add(clip.duration.get());
                    let dup_btn = ButtonDesc::new(Rect::ZERO, "复制")
                        .with_variant(ButtonVariant::Secondary)
                        .compact()
                        .with_accessible_name("复制选中片段");
                    bar.button_action(
                        KEY_TIMELINE_DUP_BTN,
                        dup_btn,
                        WorkspaceAction::DuplicateMidiClip {
                            track_id,
                            source_clip_id: clip_id,
                            target_start_tick: target_start,
                        },
                    );
                }

                let del_btn = ButtonDesc::new(Rect::ZERO, "删除片段")
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name("删除选中片段");
                bar.button_action(
                    KEY_TIMELINE_DEL_BTN,
                    del_btn,
                    WorkspaceAction::RemoveMidiClip { track_id, clip_id },
                );
            }

            if project.loop_enabled
                && let Some(range) = project.loop_region
            {
                let bars = (range.end().get().saturating_sub(range.start().get()))
                    / (PPQ * u64::from(project.timebase.time_signature().numerator().max(1)));
                bar.badge(
                    ui_key!("daw_tl_loop_badge"),
                    BadgeDesc::label(format!("循环 {} 小节", bars.max(1))),
                );
            }
        });

        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .flex_grow(1.0)
            .gap(6.0);
        root.container(ui_key!("daw_tl_body"), body_desc, |row| {
            let track_refs: Vec<_> = project.tracks.values().collect();
            build_track_header_list(
                &track_refs,
                view_state.selected_track_id,
                header_width_px,
                row,
            );

            let commands = build_timeline_draw_commands_with_diff(
                project,
                view_state,
                playhead_tick,
                canvas_width,
                canvas_height,
                diff_overlay,
            );
            row.canvas_draw_list(
                KEY_TIMELINE_CANVAS,
                Some(Vec2::new(canvas_width, canvas_height)),
                commands,
            );
            row.declare_semantic(KEY_TIMELINE_CANVAS, Role::Canvas, "多轨编曲时间轴画布");
        });
    });
}

pub fn build_timeline_draw_commands(
    project: &Project,
    view_state: &TimelineViewState,
    playhead_tick: u64,
    canvas_width: f32,
    canvas_height: f32,
) -> Vec<Draw2dCommand> {
    build_timeline_draw_commands_with_diff(
        project,
        view_state,
        playhead_tick,
        canvas_width,
        canvas_height,
        None,
    )
}

pub fn build_timeline_draw_commands_with_diff(
    project: &Project,
    view_state: &TimelineViewState,
    playhead_tick: u64,
    canvas_width: f32,
    canvas_height: f32,
    diff_overlay: Option<&DiffOverlaySnapshot>,
) -> Vec<Draw2dCommand> {
    let w = canvas_width.max(64.0);
    let h = canvas_height.max(64.0);
    let mut cmds = Vec::with_capacity(288);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [4.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(1.0, 1.0, w - 2.0, TIMELINE_RULER_HEIGHT_PX),
        fill: Draw2dColor::Token(Token::HEADER_BG),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(1.0, TIMELINE_LOOP_LANE_HEIGHT_PX),
        end: Vec2::new(w - 1.0, TIMELINE_LOOP_LANE_HEIGHT_PX),
        color: Draw2dColor::Token(Token::DIVIDER),
        width: 0.75,
        opacity: 0.65,
    });

    let (vis_start, vis_end) = view_state.visible_tick_range(w);
    let beats_per_bar = u64::from(project.timebase.time_signature().numerator().max(1));
    let beat_ticks = PPQ;
    let bar_ticks = beat_ticks.saturating_mul(beats_per_bar).max(PPQ);
    let bar_width_px = bar_ticks as f32 * view_state.pixels_per_tick;
    let bar_label_step = compute_bar_ruler_step(bar_width_px);

    let first_beat = (vis_start / beat_ticks) * beat_ticks;
    let mut tick = first_beat;
    while tick <= vis_end && cmds.len() < MAX_FRAME_PRIMITIVES_BUDGET - 96 {
        let x = view_state.tick_to_x(tick);
        if x >= 0.0 && x <= w {
            let is_bar = tick.is_multiple_of(bar_ticks);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(
                    x,
                    if is_bar {
                        TIMELINE_LOOP_LANE_HEIGHT_PX
                    } else {
                        TIMELINE_RULER_HEIGHT_PX - 6.0
                    },
                ),
                end: Vec2::new(x, h),
                color: Draw2dColor::Token(Token::GRID),
                width: if is_bar { 1.1 } else { 0.6 },
                opacity: if is_bar { 0.85 } else { 0.30 },
            });
            if is_bar {
                let bar_index = tick / bar_ticks;
                if bar_index.is_multiple_of(bar_label_step) && x + 18.0 <= w {
                    let bar_num = bar_index + 1;
                    cmds.push(
                        Draw2dCommand::text(
                            Rect::new(x + 4.0, TIMELINE_LOOP_LANE_HEIGHT_PX + 1.0, 36.0, 16.0),
                            bar_num.to_string(),
                            10.5,
                            Draw2dColor::Token(Token::ON_SURFACE),
                        )
                        .with_opacity(0.9),
                    );
                }
            }
        }
        tick = tick.saturating_add(beat_ticks);
    }

    let is_previewing_loop = view_state.loop_drag_preview.is_some();
    let loop_bounds = view_state
        .loop_drag_preview
        .map(|p| (p.start_tick, p.end_tick, true))
        .or_else(|| {
            project
                .loop_region
                .map(|r| (r.start().get(), r.end().get(), project.loop_enabled))
        });

    if let Some((ls, le, enabled)) = loop_bounds
        && le > vis_start
        && ls < vis_end
    {
        let x0 = view_state.tick_to_x(ls).clamp(1.0, w - 1.0);
        let x1 = view_state.tick_to_x(le).clamp(1.0, w - 1.0);
        if x1 > x0 + 2.0 {
            let brace_tone = if is_previewing_loop {
                Token::WARNING
            } else if enabled {
                Token::PRIMARY
            } else {
                Token::OUTLINE_STRONG
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(x0, 2.0, x1 - x0, TIMELINE_LOOP_LANE_HEIGHT_PX - 4.0),
                radii: [2.0; 4],
                fill: Draw2dColor::Token(brace_tone),
                stroke: Draw2dColor::Token(if is_previewing_loop {
                    Token::ON_PRIMARY
                } else {
                    Token::NONE
                }),
                stroke_width: if is_previewing_loop { 1.0 } else { 0.0 },
                opacity: if enabled { 0.85 } else { 0.45 },
            });
            let cap_w = 4.0_f32.min((x1 - x0) * 0.25);
            if cap_w >= 2.0 {
                cmds.push(Draw2dCommand::Rect {
                    rect: Rect::new(x0, 2.0, cap_w, TIMELINE_LOOP_LANE_HEIGHT_PX - 4.0),
                    fill: Draw2dColor::Token(Token::ON_PRIMARY),
                    stroke: Draw2dColor::Token(Token::NONE),
                    stroke_width: 0.0,
                    opacity: 0.9,
                });
                cmds.push(Draw2dCommand::Rect {
                    rect: Rect::new(x1 - cap_w, 2.0, cap_w, TIMELINE_LOOP_LANE_HEIGHT_PX - 4.0),
                    fill: Draw2dColor::Token(Token::ON_PRIMARY),
                    stroke: Draw2dColor::Token(Token::NONE),
                    stroke_width: 0.0,
                    opacity: 0.9,
                });
            }
        }
    }

    let tracks: Vec<_> = project.tracks.values().collect();
    let lane_area_h = (h - TIMELINE_RULER_HEIGHT_PX).max(1.0);
    let visible_tracks = view_state.visible_track_range(tracks.len(), lane_area_h);

    for track_idx in visible_tracks.clone() {
        if cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 48 {
            break;
        }
        let track = tracks[track_idx];
        let lane_y = TIMELINE_RULER_HEIGHT_PX
            + (track_idx as f32 * view_state.track_height_px - view_state.scroll_y_px);
        let lane_h = view_state.track_height_px;
        if lane_y + lane_h < TIMELINE_RULER_HEIGHT_PX || lane_y > h {
            continue;
        }

        let is_selected_track = view_state.selected_track_id == Some(track.id);
        let lane_fill = if is_selected_track {
            Token::SURFACE_RAISED
        } else if track_idx % 2 == 1 {
            Token::SURFACE
        } else {
            Token::SURFACE_SUNKEN
        };
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(1.0, lane_y.max(TIMELINE_RULER_HEIGHT_PX), w - 2.0, lane_h),
            fill: Draw2dColor::Token(lane_fill),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.55,
        });

        let color_token = if track.mute {
            Token::DISABLED
        } else {
            track_color_token(track.color_index)
        };
        let top_bar_token = if track.mute {
            Token::DISABLED
        } else {
            track_accent_bar_token(track.color_index)
        };
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(1.0, lane_y.max(TIMELINE_RULER_HEIGHT_PX), 4.0, lane_h - 1.0),
            fill: Draw2dColor::Token(color_token),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(1.0, lane_y + lane_h),
            end: Vec2::new(w - 1.0, lane_y + lane_h),
            color: Draw2dColor::Token(Token::DIVIDER),
            width: 0.75,
            opacity: 0.7,
        });

        for clip in track.clips.values() {
            if cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 24 {
                break;
            }
            let (clip_start, clip_dur, overlap_warn) = match view_state.drag_preview {
                Some(drag) if drag.track_id == track.id && drag.clip_id == clip.id => (
                    drag.preview_start_tick,
                    drag.preview_duration_ticks,
                    drag.overlap_conflict,
                ),
                _ => (clip.start.get(), clip.duration.get(), false),
            };
            let clip_end = clip_start.saturating_add(clip_dur);
            if clip_end <= vis_start || clip_start >= vis_end {
                continue;
            }

            let x0 = view_state.tick_to_x(clip_start).max(5.0);
            let x1 = view_state.tick_to_x(clip_end).min(w - 1.0);
            let cw = (x1 - x0).max(4.0);
            let cy = lane_y + 3.0;
            let ch = (lane_h - 6.0).max(12.0);
            let is_selected_clip = view_state.selected_clip_id == Some(clip.id);

            let stroke_token = if overlap_warn {
                Token::ERROR
            } else if is_selected_clip {
                Token::ON_PRIMARY
            } else {
                Token::OUTLINE
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(x0, cy, cw, ch),
                radii: [4.0; 4],
                fill: Draw2dColor::Token(color_token),
                stroke: Draw2dColor::Token(stroke_token),
                stroke_width: if overlap_warn || is_selected_clip {
                    1.5
                } else {
                    0.75
                },
                opacity: if overlap_warn { 0.65 } else { 0.88 },
            });
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(x0 + 1.0, cy + 1.0, (cw - 2.0).max(2.0), 3.0),
                fill: Draw2dColor::Token(top_bar_token),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 0.95,
            });

            if cw >= 16.0 && !clip.notes.is_empty() {
                let mut drawn_notes = 0usize;
                for note in clip.notes.values() {
                    if drawn_notes >= 24 || cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 16 {
                        break;
                    }
                    let abs_start = clip_start.saturating_add(note.start_offset.get());
                    let abs_end = abs_start.saturating_add(note.duration.get());
                    if abs_end <= vis_start || abs_start >= vis_end {
                        continue;
                    }
                    let nx = view_state.tick_to_x(abs_start).clamp(x0 + 2.0, x1 - 2.0);
                    let nw = (view_state.tick_to_x(abs_end) - nx).clamp(2.0, (x1 - nx).max(2.0));
                    let pitch_norm = ((f32::from(note.pitch.get()) - 36.0) / 48.0).clamp(0.0, 1.0);
                    let ny = cy + 6.0 + (1.0 - pitch_norm) * (ch - 12.0).max(2.0);
                    cmds.push(Draw2dCommand::Rect {
                        rect: Rect::new(nx, ny, nw, 2.5),
                        fill: Draw2dColor::Token(Token::ON_PRIMARY),
                        stroke: Draw2dColor::Token(Token::NONE),
                        stroke_width: 0.0,
                        opacity: 0.85,
                    });
                    drawn_notes += 1;
                }
            }
        }
    }

    if let Some(overlay) = diff_overlay {
        push_clip_ghost_overlays(
            &mut cmds,
            &tracks,
            visible_tracks,
            view_state,
            overlay,
            vis_start,
            vis_end,
            w,
            h,
        );
    }

    if playhead_tick >= vis_start
        && playhead_tick <= vis_end
        && cmds.len() < MAX_FRAME_PRIMITIVES_BUDGET
    {
        let px = view_state.tick_to_x(playhead_tick).clamp(1.0, w - 1.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(px, 0.0),
            end: Vec2::new(px, h),
            color: Draw2dColor::Token(Token::WARNING),
            width: 2.0,
            opacity: 1.0,
        });
    }

    cmds
}

#[allow(clippy::too_many_arguments)]
fn push_clip_ghost_overlays(
    cmds: &mut Vec<Draw2dCommand>,
    tracks: &[&unbound_daw_core::model::Track],
    visible_tracks: std::ops::Range<usize>,
    view_state: &TimelineViewState,
    overlay: &DiffOverlaySnapshot,
    vis_start: u64,
    vis_end: u64,
    canvas_w: f32,
    canvas_h: f32,
) {
    for ghost in &overlay.clip_overlays {
        if cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 8 {
            break;
        }
        let Some(track_idx) = tracks.iter().position(|t| t.id == ghost.track_id) else {
            continue;
        };
        if !visible_tracks.contains(&track_idx) {
            continue;
        }
        let lane_y = TIMELINE_RULER_HEIGHT_PX
            + (track_idx as f32 * view_state.track_height_px - view_state.scroll_y_px);
        let lane_h = view_state.track_height_px;
        if lane_y + lane_h < TIMELINE_RULER_HEIGHT_PX || lane_y > canvas_h {
            continue;
        }
        let cy = lane_y + 3.0;
        let ch = (lane_h - 6.0).max(12.0);

        match ghost.change {
            GhostChangeKind::Added => {
                if let (Some(start), Some(dur)) = (ghost.after_start, ghost.after_duration) {
                    let s = start.get();
                    let e = s.saturating_add(dur.get());
                    if e > vis_start && s < vis_end {
                        let x0 = view_state.tick_to_x(s).max(5.0);
                        let x1 = view_state.tick_to_x(e).min(canvas_w - 1.0);
                        let cw = (x1 - x0).max(6.0);
                        cmds.push(Draw2dCommand::RoundedRect {
                            rect: Rect::new(x0, cy, cw, ch),
                            radii: [4.0; 4],
                            fill: Draw2dColor::Token(Token::SUCCESS),
                            stroke: Draw2dColor::Token(Token::SUCCESS),
                            stroke_width: 1.75,
                            opacity: 0.30,
                        });
                        cmds.push(Draw2dCommand::text(
                            Rect::new(x0 + 4.0, cy + 2.0, 14.0, 14.0),
                            "+",
                            11.0,
                            Draw2dColor::Token(Token::ON_PRIMARY),
                        ));
                    }
                }
            }
            GhostChangeKind::Removed => {
                if let (Some(start), Some(dur)) = (ghost.before_start, ghost.before_duration) {
                    let s = start.get();
                    let e = s.saturating_add(dur.get());
                    if e > vis_start && s < vis_end {
                        let x0 = view_state.tick_to_x(s).max(5.0);
                        let x1 = view_state.tick_to_x(e).min(canvas_w - 1.0);
                        let cw = (x1 - x0).max(6.0);
                        cmds.push(Draw2dCommand::RoundedRect {
                            rect: Rect::new(x0, cy, cw, ch),
                            radii: [4.0; 4],
                            fill: Draw2dColor::Token(Token::ERROR),
                            stroke: Draw2dColor::Token(Token::ERROR),
                            stroke_width: 1.5,
                            opacity: 0.25,
                        });
                        cmds.push(Draw2dCommand::Line {
                            start: Vec2::new(x0 + 2.0, cy + ch * 0.5),
                            end: Vec2::new(x0 + cw - 2.0, cy + ch * 0.5),
                            color: Draw2dColor::Token(Token::ERROR),
                            width: 1.5,
                            opacity: 0.85,
                        });
                    }
                }
            }
            GhostChangeKind::Modified => {
                if let (Some(bs), Some(bd)) = (ghost.before_start, ghost.before_duration) {
                    let s0 = bs.get();
                    let e0 = s0.saturating_add(bd.get());
                    if e0 > vis_start && s0 < vis_end {
                        let bx0 = view_state.tick_to_x(s0).max(5.0);
                        let bx1 = view_state.tick_to_x(e0).min(canvas_w - 1.0);
                        let bw = (bx1 - bx0).max(6.0);
                        cmds.push(Draw2dCommand::RoundedRect {
                            rect: Rect::new(bx0, cy, bw, ch),
                            radii: [4.0; 4],
                            fill: Draw2dColor::Token(Token::WARNING),
                            stroke: Draw2dColor::Token(Token::WARNING),
                            stroke_width: 1.25,
                            opacity: 0.22,
                        });
                        if let Some(after_s) = ghost.after_start {
                            let ax0 = view_state
                                .tick_to_x(after_s.get())
                                .clamp(5.0, canvas_w - 1.0);
                            if (ax0 - bx0).abs() > 2.0 {
                                let mid_y = cy + ch * 0.5;
                                cmds.push(Draw2dCommand::Line {
                                    start: Vec2::new(bx0 + bw * 0.5, mid_y),
                                    end: Vec2::new(ax0, mid_y),
                                    color: Draw2dColor::Token(Token::WARNING),
                                    width: 1.5,
                                    opacity: 0.9,
                                });
                            }
                        }
                    }
                }
            }
        }
    }
}

pub fn hit_test_loop_brace(
    project: &Project,
    view_state: &TimelineViewState,
    pointer_x: f32,
    pointer_y: f32,
) -> Option<LoopBraceDragMode> {
    if !(0.0..=TIMELINE_LOOP_LANE_HEIGHT_PX).contains(&pointer_y) {
        return None;
    }
    let (ls, le) = view_state
        .loop_drag_preview
        .map(|p| (p.start_tick, p.end_tick))
        .or_else(|| {
            project
                .loop_region
                .map(|r| (r.start().get(), r.end().get()))
        })?;
    let x0 = view_state.tick_to_x(ls);
    let x1 = view_state.tick_to_x(le);
    if pointer_x < x0 - 2.0 || pointer_x > x1 + 2.0 {
        return None;
    }
    if (x1 - x0) >= LOOP_BRACE_HANDLE_PX * 3.0 {
        if pointer_x - x0 <= LOOP_BRACE_HANDLE_PX {
            Some(LoopBraceDragMode::ResizeLeft)
        } else if x1 - pointer_x <= LOOP_BRACE_HANDLE_PX {
            Some(LoopBraceDragMode::ResizeRight)
        } else {
            Some(LoopBraceDragMode::Move)
        }
    } else {
        Some(LoopBraceDragMode::Move)
    }
}

pub fn hit_test_timeline_clip(
    project: &Project,
    view_state: &TimelineViewState,
    pointer_x: f32,
    pointer_y: f32,
) -> Option<(TrackId, ClipId, ClipDragMode)> {
    if pointer_y < TIMELINE_RULER_HEIGHT_PX {
        return None;
    }
    let track_idx = ((pointer_y - TIMELINE_RULER_HEIGHT_PX + view_state.scroll_y_px)
        / view_state.track_height_px)
        .floor();
    if track_idx < 0.0 {
        return None;
    }
    let track = project.tracks.values().nth(track_idx as usize)?;
    for clip in track.clips.values() {
        let x0 = view_state.tick_to_x(clip.start.get());
        let x1 = view_state.tick_to_x(clip.start.get().saturating_add(clip.duration.get()));
        if pointer_x >= x0 && pointer_x <= x1 {
            let mode = if (x1 - x0) >= CLIP_RESIZE_HANDLE_PX * 3.0 {
                if pointer_x - x0 <= CLIP_RESIZE_HANDLE_PX {
                    ClipDragMode::ResizeLeft
                } else if x1 - pointer_x <= CLIP_RESIZE_HANDLE_PX {
                    ClipDragMode::ResizeRight
                } else {
                    ClipDragMode::Move
                }
            } else {
                ClipDragMode::Move
            };
            return Some((track.id, clip.id, mode));
        }
    }
    None
}
