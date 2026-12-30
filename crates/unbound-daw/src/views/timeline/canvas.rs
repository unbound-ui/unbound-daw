use std::collections::BTreeMap;

use unbound_daw_core::audio_clip::WaveformPeaks;
use unbound_daw_core::automix::AutoMixSessionSnapshot;
use unbound_daw_core::diff::DiffOverlaySnapshot;
use unbound_daw_core::id::AudioAssetId;
use unbound_daw_core::midi_record::MidiRecordingSnapshot;
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::PPQ;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::render_culling_lod::{SpatialSpan, SpatialTickIndex, compute_adaptive_grid_step};
use crate::views::render_hidpi_snap::{
    BaselineAligner, HiDpiScaleContext, PixelSnapper, TextAnchorKind,
};
use crate::views::render_layer_cache::{
    CacheFingerprint, CacheFingerprintInput, CachedCanvasLayers, LayeredDrawCache,
};
use crate::views::timeline::automation::push_automation_overlays_with_theme;
use crate::views::timeline::ghost::{
    push_automix_track_ghost_overlays, push_clip_ghost_overlays, push_midi_record_overdub_ghost,
};
use crate::views::timeline::waveform::push_track_audio_clips;
use crate::views::timeline::{
    KEY_TIMELINE_CANVAS, TIMELINE_LOOP_LANE_HEIGHT_PX, TIMELINE_RULER_HEIGHT_PX,
};
use crate::views::viewmodel::{
    MAX_FRAME_PRIMITIVES_BUDGET, TimelineViewState, compute_bar_ruler_step, track_accent_bar_draw,
    track_color_draw,
};

pub const KEY_TIMELINE_LAYER_CACHE_ID: u64 = KEY_TIMELINE_CANVAS;

pub fn build_timeline_draw_commands(
    project: &Project,
    view_state: &TimelineViewState,
    playhead_tick: u64,
    canvas_width: f32,
    canvas_height: f32,
) -> Vec<Draw2dCommand> {
    build_timeline_draw_commands_full(
        project,
        view_state,
        playhead_tick,
        canvas_width,
        canvas_height,
        None,
        None,
        None,
        None,
        true,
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
    build_timeline_draw_commands_full(
        project,
        view_state,
        playhead_tick,
        canvas_width,
        canvas_height,
        diff_overlay,
        None,
        None,
        None,
        true,
    )
}

pub fn build_timeline_draw_commands_with_theme(
    project: &Project,
    view_state: &TimelineViewState,
    playhead_tick: u64,
    canvas_width: f32,
    canvas_height: f32,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    is_dark: bool,
) -> Vec<Draw2dCommand> {
    build_timeline_draw_commands_full(
        project,
        view_state,
        playhead_tick,
        canvas_width,
        canvas_height,
        diff_overlay,
        None,
        None,
        None,
        is_dark,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn build_timeline_draw_commands_full(
    project: &Project,
    view_state: &TimelineViewState,
    playhead_tick: u64,
    canvas_width: f32,
    canvas_height: f32,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    waveform_cache: Option<&BTreeMap<AudioAssetId, WaveformPeaks>>,
    midi_recording: Option<&MidiRecordingSnapshot>,
    automix: Option<&AutoMixSessionSnapshot>,
    is_dark: bool,
) -> Vec<Draw2dCommand> {
    build_timeline_draw_commands_scaled(
        project,
        view_state,
        playhead_tick,
        canvas_width,
        canvas_height,
        diff_overlay,
        waveform_cache,
        midi_recording,
        automix,
        is_dark,
        1.0,
        MAX_FRAME_PRIMITIVES_BUDGET,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn build_timeline_draw_commands_scaled(
    project: &Project,
    view_state: &TimelineViewState,
    playhead_tick: u64,
    canvas_width: f32,
    canvas_height: f32,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    waveform_cache: Option<&BTreeMap<AudioAssetId, WaveformPeaks>>,
    midi_recording: Option<&MidiRecordingSnapshot>,
    automix: Option<&AutoMixSessionSnapshot>,
    is_dark: bool,
    scale_factor: f32,
    primitive_budget: usize,
) -> Vec<Draw2dCommand> {
    let mut cmds = Vec::with_capacity(288);
    let budget = primitive_budget.clamp(64, MAX_FRAME_PRIMITIVES_BUDGET);
    let scale_ctx = HiDpiScaleContext::from_raw_sanitized(scale_factor);
    let snapper = PixelSnapper::new(scale_ctx);
    let aligner = BaselineAligner::new(scale_ctx);

    let mut static_bg = Vec::with_capacity(96);
    push_timeline_static_background(
        &mut static_bg,
        project,
        view_state,
        canvas_width,
        canvas_height,
        budget,
        aligner,
    );
    cmds.extend(snapper.snap_draw_commands(&static_bg));

    let mut static_geo = Vec::with_capacity(256);
    push_timeline_static_geometry(
        &mut static_geo,
        project,
        view_state,
        canvas_width,
        canvas_height,
        waveform_cache,
        is_dark,
        budget.saturating_sub(cmds.len()).max(32),
    );
    cmds.extend(snapper.snap_draw_commands(&static_geo));

    let mut dynamic_overlay = Vec::with_capacity(32);
    push_timeline_dynamic_overlay(
        &mut dynamic_overlay,
        project,
        view_state,
        playhead_tick,
        canvas_width,
        canvas_height,
        diff_overlay,
        midi_recording,
        automix,
        is_dark,
    );
    cmds.extend(snapper.snap_draw_commands(&dynamic_overlay));

    cmds
}

#[allow(clippy::too_many_arguments)]
pub fn build_timeline_draw_commands_layered(
    project: &Project,
    view_state: &TimelineViewState,
    playhead_tick: u64,
    canvas_width: f32,
    canvas_height: f32,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    waveform_cache: Option<&BTreeMap<AudioAssetId, WaveformPeaks>>,
    midi_recording: Option<&MidiRecordingSnapshot>,
    automix: Option<&AutoMixSessionSnapshot>,
    is_dark: bool,
    scale_factor: f32,
    primitive_budget: usize,
    project_revision: u64,
    theme_id: u16,
    lod_tier: u8,
    cache: &mut LayeredDrawCache,
) -> Vec<Draw2dCommand> {
    let w = canvas_width.max(64.0);
    let h = canvas_height.max(64.0);
    let budget = primitive_budget.clamp(64, MAX_FRAME_PRIMITIVES_BUDGET);
    let scale_ctx = HiDpiScaleContext::from_raw_sanitized(scale_factor);
    let snapper = PixelSnapper::new(scale_ctx);
    let aligner = BaselineAligner::new(scale_ctx);

    let fingerprint = CacheFingerprint::from_input(CacheFingerprintInput {
        project_revision,
        scroll_x: view_state.scroll_x_ticks as f32,
        scroll_y: view_state.scroll_y_px,
        zoom: view_state.pixels_per_tick,
        width_px: w,
        height_px: h,
        scale_factor: scale_ctx.scale_factor(),
        theme_id,
        lod_tier,
    });
    let bounds = Rect::new(0.0, 0.0, w, h);

    let _ = cache.resolve_frame(
        KEY_TIMELINE_LAYER_CACHE_ID,
        fingerprint,
        bounds,
        |bg_out| {
            let mut raw = Vec::with_capacity(96);
            push_timeline_static_background(&mut raw, project, view_state, w, h, budget, aligner);
            bg_out.extend(snapper.snap_draw_commands(&raw));
        },
        |geo_out| {
            let mut raw = Vec::with_capacity(256);
            push_timeline_static_geometry(
                &mut raw,
                project,
                view_state,
                w,
                h,
                waveform_cache,
                is_dark,
                budget.saturating_sub(96).max(32),
            );
            geo_out.extend(snapper.snap_draw_commands(&raw));
        },
        |dyn_out| {
            let mut raw = Vec::with_capacity(32);
            push_timeline_dynamic_overlay(
                &mut raw,
                project,
                view_state,
                playhead_tick,
                w,
                h,
                diff_overlay,
                midi_recording,
                automix,
                is_dark,
            );
            dyn_out.extend(snapper.snap_draw_commands(&raw));
        },
    );

    cache
        .get(KEY_TIMELINE_LAYER_CACHE_ID)
        .map(CachedCanvasLayers::compose)
        .unwrap_or_default()
}

fn push_timeline_static_background(
    cmds: &mut Vec<Draw2dCommand>,
    project: &Project,
    view_state: &TimelineViewState,
    canvas_width: f32,
    canvas_height: f32,
    primitive_budget: usize,
    aligner: BaselineAligner,
) {
    let w = canvas_width.max(64.0);
    let h = canvas_height.max(64.0);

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
        width: 1.0,
        opacity: 0.65,
    });

    let (vis_start, vis_end) = view_state.visible_tick_range(w);
    let beats_per_bar = u64::from(project.timebase.time_signature().numerator().max(1));
    let beat_ticks = PPQ;
    let bar_ticks = beat_ticks.saturating_mul(beats_per_bar).max(PPQ);
    let bar_width_px = bar_ticks as f32 * view_state.pixels_per_tick;
    let grid_plan = compute_adaptive_grid_step(bar_ticks, bar_width_px, w);
    let bar_label_step = compute_bar_ruler_step(bar_width_px).max(grid_plan.label_step_bars);
    let step_ticks = if grid_plan.show_minor_grid {
        grid_plan.minor_step_ticks.max(beat_ticks)
    } else {
        grid_plan.major_step_ticks.max(bar_ticks)
    };
    let grid_cap = primitive_budget
        .saturating_sub(96)
        .min(grid_plan.max_grid_lines.saturating_mul(2).max(48));

    let first_tick = (vis_start / step_ticks) * step_ticks;
    let mut tick = first_tick;
    while tick <= vis_end && cmds.len() < grid_cap {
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
                width: 1.0,
                opacity: if is_bar { 0.85 } else { 0.30 },
            });
            if is_bar {
                let bar_index = tick / bar_ticks;
                if bar_index.is_multiple_of(bar_label_step) && x + 18.0 <= w {
                    let bar_num = bar_index + 1;
                    let aligned = aligner.align_text_box(
                        Vec2::new(x + 4.0, TIMELINE_LOOP_LANE_HEIGHT_PX + 1.0),
                        36.0,
                        16.0,
                        10.5,
                        TextAnchorKind::RulerTick,
                    );
                    cmds.push(
                        Draw2dCommand::text(
                            aligned.bounds,
                            bar_num.to_string(),
                            aligned.font_size,
                            Draw2dColor::Token(Token::ON_SURFACE),
                        )
                        .with_opacity(0.9),
                    );
                }
            }
        }
        tick = tick.saturating_add(step_ticks);
    }
}

#[allow(clippy::too_many_arguments)]
fn push_timeline_static_geometry(
    cmds: &mut Vec<Draw2dCommand>,
    project: &Project,
    view_state: &TimelineViewState,
    canvas_width: f32,
    canvas_height: f32,
    waveform_cache: Option<&BTreeMap<AudioAssetId, WaveformPeaks>>,
    is_dark: bool,
    geometry_budget: usize,
) {
    let w = canvas_width.max(64.0);
    let h = canvas_height.max(64.0);
    let (vis_start, vis_end) = view_state.visible_tick_range(w);
    let tracks: Vec<_> = project.tracks.values().collect();
    let lane_area_h = (h - TIMELINE_RULER_HEIGHT_PX).max(1.0);
    let visible_tracks = view_state.visible_track_range(tracks.len(), lane_area_h);
    let visible_track_count = visible_tracks.len().max(1);
    let audio_track_budget = (geometry_budget / 3 / visible_track_count).clamp(16, 128);
    let geo_limit = geometry_budget.saturating_sub(24).max(32);

    for track_idx in visible_tracks.clone() {
        if cmds.len() >= geo_limit {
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

        let color_draw = if track.mute {
            Draw2dColor::Token(Token::DISABLED)
        } else {
            track_color_draw(track.color_index, is_dark)
        };
        let top_bar_draw = if track.mute {
            Draw2dColor::Token(Token::DISABLED)
        } else {
            track_accent_bar_draw(track.color_index, is_dark)
        };
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(1.0, lane_y.max(TIMELINE_RULER_HEIGHT_PX), 4.0, lane_h - 1.0),
            fill: color_draw,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(1.0, lane_y + lane_h),
            end: Vec2::new(w - 1.0, lane_y + lane_h),
            color: Draw2dColor::Token(Token::DIVIDER),
            width: 1.0,
            opacity: 0.7,
        });

        push_track_audio_clips(
            cmds,
            project,
            track,
            lane_y,
            lane_h,
            view_state,
            vis_start,
            vis_end,
            w,
            waveform_cache,
            is_dark,
            audio_track_budget,
        );

        let clip_spans: Vec<SpatialSpan<unbound_daw_core::id::ClipId>> = track
            .clips
            .values()
            .map(|clip| {
                let (cs, cd) = match view_state.drag_preview {
                    Some(drag) if drag.track_id == track.id && drag.clip_id == clip.id => {
                        (drag.preview_start_tick, drag.preview_duration_ticks)
                    }
                    _ => (clip.start.get(), clip.duration.get()),
                };
                SpatialSpan::new(cs, cs.saturating_add(cd), clip.id)
            })
            .collect();
        let clip_index = SpatialTickIndex::from_spans(clip_spans);
        let visible_clip_spans = clip_index.query_range(vis_start, vis_end);

        for span in visible_clip_spans {
            if cmds.len() >= geo_limit {
                break;
            }
            let Some(clip) = track.clips.get(&span.payload) else {
                continue;
            };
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
                fill: color_draw,
                stroke: Draw2dColor::Token(stroke_token),
                stroke_width: if overlap_warn || is_selected_clip {
                    1.5
                } else {
                    1.0
                },
                opacity: if overlap_warn { 0.65 } else { 0.88 },
            });
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(x0 + 1.0, cy + 1.0, (cw - 2.0).max(2.0), 3.0),
                fill: top_bar_draw,
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 0.95,
            });

            if cw >= 16.0 && !clip.notes.is_empty() {
                let max_preview_notes = ((cw / 10.0).floor() as usize).clamp(4, 20);
                let mut drawn_notes = 0usize;
                for note in clip.notes.values() {
                    if drawn_notes >= max_preview_notes || cmds.len() >= geo_limit {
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

    if view_state.automation.visible {
        push_automation_overlays_with_theme(
            cmds,
            project,
            &tracks,
            visible_tracks.clone(),
            view_state,
            vis_start,
            vis_end,
            w,
            h,
            is_dark,
        );
    }

    crate::views::timeline::ghost::push_frozen_track_waveform_overlays(
        cmds,
        &tracks,
        visible_tracks,
        view_state,
        w,
        h,
        is_dark,
    );
}

#[allow(clippy::too_many_arguments)]
fn push_timeline_dynamic_overlay(
    cmds: &mut Vec<Draw2dCommand>,
    project: &Project,
    view_state: &TimelineViewState,
    playhead_tick: u64,
    canvas_width: f32,
    canvas_height: f32,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    midi_recording: Option<&MidiRecordingSnapshot>,
    automix: Option<&AutoMixSessionSnapshot>,
    is_dark: bool,
) {
    let w = canvas_width.max(64.0);
    let h = canvas_height.max(64.0);
    let (vis_start, vis_end) = view_state.visible_tick_range(w);
    let tracks: Vec<_> = project.tracks.values().collect();
    let lane_area_h = (h - TIMELINE_RULER_HEIGHT_PX).max(1.0);
    let visible_tracks = view_state.visible_track_range(tracks.len(), lane_area_h);

    push_loop_brace(cmds, project, view_state, vis_start, vis_end, w);

    if let Some(midi_rec) = midi_recording {
        push_midi_record_overdub_ghost(
            cmds,
            &tracks,
            visible_tracks.clone(),
            view_state,
            midi_rec,
            playhead_tick,
            vis_start,
            vis_end,
            w,
            h,
            is_dark,
        );
    }

    if let Some(mix) = automix {
        push_automix_track_ghost_overlays(
            cmds,
            &tracks,
            visible_tracks.clone(),
            view_state,
            mix,
            w,
            h,
            is_dark,
        );
    }

    if let Some(overlay) = diff_overlay {
        push_clip_ghost_overlays(
            cmds,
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

    if playhead_tick >= vis_start && playhead_tick <= vis_end {
        let px = view_state.tick_to_x(playhead_tick).clamp(1.0, w - 1.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(px, 0.0),
            end: Vec2::new(px, h),
            color: Draw2dColor::Token(Token::WARNING),
            width: 2.0,
            opacity: 1.0,
        });
    }
}

fn push_loop_brace(
    cmds: &mut Vec<Draw2dCommand>,
    project: &Project,
    view_state: &TimelineViewState,
    vis_start: u64,
    vis_end: u64,
    w: f32,
) {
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
                for cap_x in [x0, x1 - cap_w] {
                    cmds.push(Draw2dCommand::Rect {
                        rect: Rect::new(cap_x, 2.0, cap_w, TIMELINE_LOOP_LANE_HEIGHT_PX - 4.0),
                        fill: Draw2dColor::Token(Token::ON_PRIMARY),
                        stroke: Draw2dColor::Token(Token::NONE),
                        stroke_width: 0.0,
                        opacity: 0.9,
                    });
                }
            }
        }
    }
}
