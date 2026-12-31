use std::collections::BTreeMap;

use unbound_daw_core::audio_clip::WaveformPeaks;
use unbound_daw_core::automix::AutoMixSessionSnapshot;
use unbound_daw_core::diff::DiffOverlaySnapshot;
use unbound_daw_core::id::{AudioAssetId, TrackId};
use unbound_daw_core::midi_record::MidiRecordingSnapshot;
use unbound_daw_core::model::{Project, Track};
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
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use crate::views::timeline::automation::push_automation_overlays_for_tokens;
use crate::views::timeline::ghost::{
    push_automix_track_ghost_overlays_for_tokens, push_clip_ghost_overlays,
    push_frozen_track_waveform_overlays_for_tokens, push_midi_record_overdub_ghost_for_tokens,
};
use crate::views::timeline::waveform::push_track_audio_clips_for_tokens;
use crate::views::timeline::{
    KEY_TIMELINE_CANVAS, TIMELINE_LOOP_LANE_HEIGHT_PX, TIMELINE_RULER_HEIGHT_PX,
};
use crate::views::viewmodel::{
    MAX_FRAME_PRIMITIVES_BUDGET, TimelineViewState, compute_bar_ruler_step,
};

pub const KEY_TIMELINE_LAYER_CACHE_ID: u64 = KEY_TIMELINE_CANVAS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TakeLaneSummaryOverlay {
    pub track_id: TrackId,
    pub take_count: usize,
    pub expanded: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossfadeSeamOverlay {
    pub track_id: TrackId,
    pub seam_tick: u64,
    pub half_width_ticks: u64,
}

fn tokens_for_dark_flag(is_dark: bool) -> &'static StudioThemeTokens {
    StudioThemeTokens::for_theme(if is_dark {
        DawThemeId::Dark
    } else {
        DawThemeId::Light
    })
}

pub fn build_timeline_draw_commands(
    project: &Project,
    view_state: &TimelineViewState,
    playhead_tick: u64,
    canvas_width: f32,
    canvas_height: f32,
) -> Vec<Draw2dCommand> {
    build_timeline_draw_commands_for_tokens(
        project,
        view_state,
        playhead_tick,
        canvas_width,
        canvas_height,
        None,
        None,
        None,
        None,
        StudioThemeTokens::for_theme(DawThemeId::Dark),
        1.0,
        MAX_FRAME_PRIMITIVES_BUDGET,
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
    build_timeline_draw_commands_for_tokens(
        project,
        view_state,
        playhead_tick,
        canvas_width,
        canvas_height,
        diff_overlay,
        None,
        None,
        None,
        StudioThemeTokens::for_theme(DawThemeId::Dark),
        1.0,
        MAX_FRAME_PRIMITIVES_BUDGET,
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
    build_timeline_draw_commands_for_tokens(
        project,
        view_state,
        playhead_tick,
        canvas_width,
        canvas_height,
        diff_overlay,
        None,
        None,
        None,
        tokens_for_dark_flag(is_dark),
        1.0,
        MAX_FRAME_PRIMITIVES_BUDGET,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn build_timeline_draw_commands_for_theme(
    project: &Project,
    view_state: &TimelineViewState,
    playhead_tick: u64,
    canvas_width: f32,
    canvas_height: f32,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    waveform_cache: Option<&BTreeMap<AudioAssetId, WaveformPeaks>>,
    midi_recording: Option<&MidiRecordingSnapshot>,
    automix: Option<&AutoMixSessionSnapshot>,
    theme_id: DawThemeId,
    scale_factor: f32,
    primitive_budget: usize,
) -> Vec<Draw2dCommand> {
    build_timeline_draw_commands_for_tokens(
        project,
        view_state,
        playhead_tick,
        canvas_width,
        canvas_height,
        diff_overlay,
        waveform_cache,
        midi_recording,
        automix,
        StudioThemeTokens::for_theme(theme_id),
        scale_factor,
        primitive_budget,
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
    build_timeline_draw_commands_for_tokens(
        project,
        view_state,
        playhead_tick,
        canvas_width,
        canvas_height,
        diff_overlay,
        waveform_cache,
        midi_recording,
        automix,
        tokens_for_dark_flag(is_dark),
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
    build_timeline_draw_commands_for_tokens(
        project,
        view_state,
        playhead_tick,
        canvas_width,
        canvas_height,
        diff_overlay,
        waveform_cache,
        midi_recording,
        automix,
        tokens_for_dark_flag(is_dark),
        scale_factor,
        primitive_budget,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn build_timeline_draw_commands_for_tokens(
    project: &Project,
    view_state: &TimelineViewState,
    playhead_tick: u64,
    canvas_width: f32,
    canvas_height: f32,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    waveform_cache: Option<&BTreeMap<AudioAssetId, WaveformPeaks>>,
    midi_recording: Option<&MidiRecordingSnapshot>,
    automix: Option<&AutoMixSessionSnapshot>,
    tokens: &StudioThemeTokens,
    scale_factor: f32,
    primitive_budget: usize,
) -> Vec<Draw2dCommand> {
    let budget = primitive_budget.clamp(64, MAX_FRAME_PRIMITIVES_BUDGET);
    let mut cmds = Vec::with_capacity(budget.min(288));
    let scale_ctx = HiDpiScaleContext::from_raw_sanitized(scale_factor);
    let snapper = PixelSnapper::new(scale_ctx);
    let aligner = BaselineAligner::new(scale_ctx);

    let bg_budget = budget.saturating_sub(24).max(16);
    let mut static_bg = Vec::with_capacity(bg_budget.min(96));
    push_timeline_static_background(
        &mut static_bg,
        project,
        view_state,
        canvas_width,
        canvas_height,
        bg_budget,
        aligner,
        tokens,
    );
    cmds.extend(snapper.snap_draw_commands(&static_bg));
    if cmds.len() > budget {
        cmds.truncate(budget);
        return cmds;
    }

    let geo_budget = budget.saturating_sub(cmds.len()).saturating_sub(8);
    let mut static_geo = Vec::with_capacity(geo_budget.min(256));
    if geo_budget > 0 {
        push_timeline_static_geometry(
            &mut static_geo,
            project,
            view_state,
            canvas_width,
            canvas_height,
            waveform_cache,
            tokens,
            geo_budget,
        );
        static_geo.truncate(geo_budget);
        cmds.extend(snapper.snap_draw_commands(&static_geo));
    }

    let overlay_budget = budget.saturating_sub(cmds.len());
    if overlay_budget > 0 {
        let mut dynamic_overlay = Vec::with_capacity(overlay_budget.min(32));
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
            tokens,
            overlay_budget,
        );
        dynamic_overlay.truncate(overlay_budget);
        cmds.extend(snapper.snap_draw_commands(&dynamic_overlay));
    }

    if cmds.len() > budget {
        cmds.truncate(budget);
    }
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
    let tokens = tokens_for_dark_flag(is_dark);
    build_timeline_draw_commands_layered_with_key(
        project,
        view_state,
        playhead_tick,
        canvas_width,
        canvas_height,
        diff_overlay,
        waveform_cache,
        midi_recording,
        automix,
        tokens,
        scale_factor,
        primitive_budget,
        project_revision,
        theme_id,
        lod_tier,
        cache,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn build_timeline_draw_commands_layered_for_theme(
    project: &Project,
    view_state: &TimelineViewState,
    playhead_tick: u64,
    canvas_width: f32,
    canvas_height: f32,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    waveform_cache: Option<&BTreeMap<AudioAssetId, WaveformPeaks>>,
    midi_recording: Option<&MidiRecordingSnapshot>,
    automix: Option<&AutoMixSessionSnapshot>,
    theme_id: DawThemeId,
    scale_factor: f32,
    primitive_budget: usize,
    project_revision: u64,
    lod_tier: u8,
    cache: &mut LayeredDrawCache,
) -> Vec<Draw2dCommand> {
    let tokens = StudioThemeTokens::for_theme(theme_id);
    build_timeline_draw_commands_layered_with_key(
        project,
        view_state,
        playhead_tick,
        canvas_width,
        canvas_height,
        diff_overlay,
        waveform_cache,
        midi_recording,
        automix,
        tokens,
        scale_factor,
        primitive_budget,
        project_revision,
        theme_id.index() as u16,
        lod_tier,
        cache,
    )
}

#[allow(clippy::too_many_arguments)]
fn build_timeline_draw_commands_layered_with_key(
    project: &Project,
    view_state: &TimelineViewState,
    playhead_tick: u64,
    canvas_width: f32,
    canvas_height: f32,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    waveform_cache: Option<&BTreeMap<AudioAssetId, WaveformPeaks>>,
    midi_recording: Option<&MidiRecordingSnapshot>,
    automix: Option<&AutoMixSessionSnapshot>,
    tokens: &StudioThemeTokens,
    scale_factor: f32,
    primitive_budget: usize,
    project_revision: u64,
    theme_cache_key: u16,
    lod_tier: u8,
    cache: &mut LayeredDrawCache,
) -> Vec<Draw2dCommand> {
    let w = canvas_width.max(64.0);
    let h = canvas_height.max(64.0);
    let budget = primitive_budget.clamp(64, MAX_FRAME_PRIMITIVES_BUDGET);
    let scale_ctx = HiDpiScaleContext::from_raw_sanitized(scale_factor);
    let snapper = PixelSnapper::new(scale_ctx);
    let aligner = BaselineAligner::new(scale_ctx);

    let bg_budget = budget.saturating_sub(24).max(16);
    let geo_budget = budget.saturating_sub(bg_budget.min(96)).saturating_sub(8);
    let overlay_budget = budget.saturating_sub(bg_budget.min(96)).max(16);

    let fingerprint = CacheFingerprint::from_input(CacheFingerprintInput {
        project_revision,
        scroll_x: view_state.scroll_x_ticks as f32,
        scroll_y: view_state.scroll_y_px,
        zoom: view_state.pixels_per_tick,
        width_px: w,
        height_px: h,
        scale_factor: scale_ctx.scale_factor(),
        theme_id: theme_cache_key,
        lod_tier,
    });
    let bounds = Rect::new(0.0, 0.0, w, h);

    let _ = cache.resolve_frame(
        KEY_TIMELINE_LAYER_CACHE_ID,
        fingerprint,
        bounds,
        |bg_out| {
            let mut raw = Vec::with_capacity(bg_budget.min(96));
            push_timeline_static_background(
                &mut raw, project, view_state, w, h, bg_budget, aligner, tokens,
            );
            raw.truncate(bg_budget);
            bg_out.extend(snapper.snap_draw_commands(&raw));
        },
        |geo_out| {
            let mut raw = Vec::with_capacity(geo_budget.min(256));
            push_timeline_static_geometry(
                &mut raw,
                project,
                view_state,
                w,
                h,
                waveform_cache,
                tokens,
                geo_budget,
            );
            raw.truncate(geo_budget);
            geo_out.extend(snapper.snap_draw_commands(&raw));
        },
        |dyn_out| {
            let mut raw = Vec::with_capacity(overlay_budget.min(32));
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
                tokens,
                overlay_budget,
            );
            raw.truncate(overlay_budget);
            dyn_out.extend(snapper.snap_draw_commands(&raw));
        },
    );

    let mut composed = cache
        .get(KEY_TIMELINE_LAYER_CACHE_ID)
        .map(CachedCanvasLayers::compose)
        .unwrap_or_default();
    if composed.len() > budget {
        composed.truncate(budget);
    }
    composed
}

#[allow(clippy::too_many_arguments)]
pub fn push_collapsed_take_badge_overlays(
    cmds: &mut Vec<Draw2dCommand>,
    tracks: &[&Track],
    visible_tracks: std::ops::Range<usize>,
    view_state: &TimelineViewState,
    canvas_w: f32,
    canvas_h: f32,
    overlays: &[TakeLaneSummaryOverlay],
    tokens: &StudioThemeTokens,
    max_cmds: usize,
) {
    let cap = max_cmds.min(MAX_FRAME_PRIMITIVES_BUDGET);
    let badge_fill = tokens.surface.overlay.to_draw2d();
    let badge_stroke = tokens.accent.primary.to_draw2d();
    let badge_text = tokens.text.primary.to_draw2d();

    for summary in overlays {
        if summary.take_count == 0 || cmds.len() + 2 > cap {
            if cmds.len() + 2 > cap {
                break;
            }
            continue;
        }
        let Some(track_idx) = tracks.iter().position(|t| t.id == summary.track_id) else {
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
        let bw = 56.0_f32.min((canvas_w - 16.0).max(32.0));
        let bx = (canvas_w - bw - 8.0).max(8.0);
        let by = lane_y + 4.0;
        let state_glyph = if summary.expanded { "▾" } else { "▸" };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bx, by, bw, 16.0),
            radii: [3.0; 4],
            fill: badge_fill,
            stroke: badge_stroke,
            stroke_width: 1.0,
            opacity: 0.94,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(bx + 4.0, by + 1.0, bw - 8.0, 14.0),
            format!("{state_glyph} {} 版", summary.take_count),
            10.0,
            badge_text,
        ));
    }
}

#[allow(clippy::too_many_arguments)]
pub fn push_crossfade_seam_overlays(
    cmds: &mut Vec<Draw2dCommand>,
    tracks: &[&Track],
    visible_tracks: std::ops::Range<usize>,
    view_state: &TimelineViewState,
    vis_start: u64,
    vis_end: u64,
    canvas_w: f32,
    canvas_h: f32,
    seams: &[CrossfadeSeamOverlay],
    tokens: &StudioThemeTokens,
    max_cmds: usize,
) {
    let cap = max_cmds.min(MAX_FRAME_PRIMITIVES_BUDGET);
    let seam_color = tokens.accent.primary.to_draw2d();
    let cross_color = tokens.text.on_accent.to_draw2d();

    for seam in seams {
        if cmds.len() + 3 > cap {
            break;
        }
        let start = seam.seam_tick.saturating_sub(seam.half_width_ticks);
        let end = seam.seam_tick.saturating_add(seam.half_width_ticks);
        if end < vis_start || start > vis_end {
            continue;
        }
        let Some(track_idx) = tracks.iter().position(|t| t.id == seam.track_id) else {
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
        let sx = view_state
            .tick_to_x(seam.seam_tick)
            .clamp(1.0, canvas_w - 1.0);
        let x0 = view_state.tick_to_x(start).clamp(1.0, sx);
        let x1 = view_state.tick_to_x(end).clamp(sx, canvas_w - 1.0);
        let top = (lane_y + 4.0).max(TIMELINE_RULER_HEIGHT_PX);
        let bot = (lane_y + lane_h - 4.0).min(canvas_h);
        if bot <= top + 2.0 {
            continue;
        }
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x0, bot),
            end: Vec2::new(x1, top),
            color: seam_color,
            width: 1.25,
            opacity: 0.9,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x0, top),
            end: Vec2::new(x1, bot),
            color: cross_color,
            width: 1.25,
            opacity: 0.85,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(sx, top),
            end: Vec2::new(sx, bot),
            color: seam_color,
            width: 1.0,
            opacity: 0.95,
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn push_timeline_static_background(
    cmds: &mut Vec<Draw2dCommand>,
    project: &Project,
    view_state: &TimelineViewState,
    canvas_width: f32,
    canvas_height: f32,
    primitive_budget: usize,
    aligner: BaselineAligner,
    tokens: &StudioThemeTokens,
) {
    let w = canvas_width.max(64.0);
    let h = canvas_height.max(64.0);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [4.0; 4],
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: tokens.border.control_border.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(1.0, 1.0, w - 2.0, TIMELINE_RULER_HEIGHT_PX),
        fill: tokens.timeline.ruler_bg.to_draw2d(),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(1.0, TIMELINE_LOOP_LANE_HEIGHT_PX),
        end: Vec2::new(w - 1.0, TIMELINE_LOOP_LANE_HEIGHT_PX),
        color: tokens.border.divider.to_draw2d(),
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
        .saturating_sub(2)
        .min(grid_plan.max_grid_lines.saturating_mul(2).max(24));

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
                color: if is_bar {
                    tokens.timeline.grid_bar.to_draw2d()
                } else {
                    tokens.timeline.grid_beat.to_draw2d()
                },
                width: 1.0,
                opacity: if is_bar { 0.85 } else { 0.30 },
            });
            if is_bar && cmds.len() < grid_cap {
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
                            tokens.timeline.ruler_text.to_draw2d(),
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
    tokens: &StudioThemeTokens,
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
    let geo_limit = geometry_budget.saturating_sub(4);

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
            tokens.surface.card.to_draw2d()
        } else if track_idx % 2 == 1 {
            tokens.surface.panel.to_draw2d()
        } else {
            tokens.surface.canvas.to_draw2d()
        };
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(1.0, lane_y.max(TIMELINE_RULER_HEIGHT_PX), w - 2.0, lane_h),
            fill: lane_fill,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.55,
        });

        let swatch = tokens.track_swatch(track.color_index);
        let color_draw = if track.mute {
            Draw2dColor::Token(Token::DISABLED)
        } else {
            swatch.fill_draw2d()
        };
        let top_bar_draw = if track.mute {
            Draw2dColor::Token(Token::DISABLED)
        } else {
            swatch.accent_bar_draw2d()
        };
        if cmds.len() < geo_limit {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(1.0, lane_y.max(TIMELINE_RULER_HEIGHT_PX), 4.0, lane_h - 1.0),
                fill: color_draw,
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }

        if cmds.len() < geo_limit {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(1.0, lane_y + lane_h),
                end: Vec2::new(w - 1.0, lane_y + lane_h),
                color: tokens.border.divider.to_draw2d(),
                width: 1.0,
                opacity: 0.7,
            });
        }

        push_track_audio_clips_for_tokens(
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
            tokens,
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
            if cmds.len() + 2 > geo_limit {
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

            let stroke_draw = if overlap_warn {
                tokens.status.error.to_draw2d()
            } else if is_selected_clip {
                tokens.accent.selection_border.to_draw2d()
            } else {
                tokens.border.subtle.to_draw2d()
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(x0, cy, cw, ch),
                radii: [4.0; 4],
                fill: color_draw,
                stroke: stroke_draw,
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
                        fill: tokens.text.on_accent.to_draw2d(),
                        stroke: Draw2dColor::Token(Token::NONE),
                        stroke_width: 0.0,
                        opacity: 0.85,
                    });
                    drawn_notes += 1;
                }
            }
        }
    }

    if view_state.automation.visible && cmds.len() < geometry_budget {
        push_automation_overlays_for_tokens(
            cmds,
            project,
            &tracks,
            visible_tracks.clone(),
            view_state,
            vis_start,
            vis_end,
            w,
            h,
            tokens,
            geometry_budget,
        );
    }

    if cmds.len() < geometry_budget {
        push_frozen_track_waveform_overlays_for_tokens(
            cmds,
            &tracks,
            visible_tracks,
            view_state,
            w,
            h,
            tokens,
        );
    }
    if cmds.len() > geometry_budget {
        cmds.truncate(geometry_budget);
    }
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
    tokens: &StudioThemeTokens,
    overlay_budget: usize,
) {
    if overlay_budget == 0 {
        return;
    }
    let w = canvas_width.max(64.0);
    let h = canvas_height.max(64.0);
    let (vis_start, vis_end) = view_state.visible_tick_range(w);
    let tracks: Vec<_> = project.tracks.values().collect();
    let lane_area_h = (h - TIMELINE_RULER_HEIGHT_PX).max(1.0);
    let visible_tracks = view_state.visible_track_range(tracks.len(), lane_area_h);
    let show_playhead = playhead_tick >= vis_start && playhead_tick <= vis_end;
    let body_cap = overlay_budget.saturating_sub(usize::from(show_playhead));

    if cmds.len() < body_cap {
        push_loop_brace(cmds, project, view_state, vis_start, vis_end, w, tokens);
    }

    if let Some(midi_rec) = midi_recording
        && cmds.len() < body_cap
    {
        push_midi_record_overdub_ghost_for_tokens(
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
            tokens,
        );
    }

    if let Some(mix) = automix
        && cmds.len() < body_cap
    {
        push_automix_track_ghost_overlays_for_tokens(
            cmds,
            &tracks,
            visible_tracks.clone(),
            view_state,
            mix,
            w,
            h,
            tokens,
        );
    }

    if let Some(overlay) = diff_overlay
        && cmds.len() < body_cap
    {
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

    if cmds.len() > body_cap {
        cmds.truncate(body_cap);
    }

    if show_playhead && cmds.len() < overlay_budget {
        let px = view_state.tick_to_x(playhead_tick).clamp(1.0, w - 1.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(px, 0.0),
            end: Vec2::new(px, h),
            color: tokens.timeline.playhead.to_draw2d(),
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
    tokens: &StudioThemeTokens,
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
            let brace_color = if is_previewing_loop {
                tokens.status.warning.to_draw2d()
            } else if enabled {
                tokens.accent.primary.to_draw2d()
            } else {
                tokens.border.strong.to_draw2d()
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(x0, 2.0, x1 - x0, TIMELINE_LOOP_LANE_HEIGHT_PX - 4.0),
                radii: [2.0; 4],
                fill: brace_color,
                stroke: if is_previewing_loop {
                    tokens.text.on_accent.to_draw2d()
                } else {
                    Draw2dColor::Token(Token::NONE)
                },
                stroke_width: if is_previewing_loop { 1.0 } else { 0.0 },
                opacity: if enabled { 0.85 } else { 0.45 },
            });
            let cap_w = 4.0_f32.min((x1 - x0) * 0.25);
            if cap_w >= 2.0 {
                for cap_x in [x0, x1 - cap_w] {
                    cmds.push(Draw2dCommand::Rect {
                        rect: Rect::new(cap_x, 2.0, cap_w, TIMELINE_LOOP_LANE_HEIGHT_PX - 4.0),
                        fill: tokens.text.on_accent.to_draw2d(),
                        stroke: Draw2dColor::Token(Token::NONE),
                        stroke_width: 0.0,
                        opacity: 0.9,
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod theme_w1a_tests {
    use super::*;
    use crate::views::timeline::automation::automation_curve_draw_color_for_theme;
    use unbound_daw_core::model::TrackKind;
    use unbound_daw_core::timebase::Tick;

    fn sample_project() -> Project {
        let mut project = Project::default();
        for idx in 0..8usize {
            let track_id = project.add_track(format!("轨道 {idx}"), TrackKind::Midi);
            if let Some(track) = project.tracks.get_mut(&track_id) {
                track.color_index = idx;
            }
        }
        project
    }

    fn background_fill(cmds: &[Draw2dCommand]) -> Option<Draw2dColor> {
        cmds.first().and_then(|cmd| match cmd {
            Draw2dCommand::RoundedRect { fill, .. } => Some(*fill),
            _ => None,
        })
    }

    #[test]
    fn four_themes_produce_distinct_timeline_colors() {
        let project = sample_project();
        let state = TimelineViewState::default();
        let mut bg_fills = Vec::new();
        let mut curve_colors = Vec::new();

        for theme in DawThemeId::ALL {
            let cmds = build_timeline_draw_commands_for_theme(
                &project,
                &state,
                PPQ,
                960.0,
                480.0,
                None,
                None,
                None,
                None,
                theme,
                1.0,
                MAX_FRAME_PRIMITIVES_BUDGET,
            );
            assert!(cmds.len() <= MAX_FRAME_PRIMITIVES_BUDGET);
            bg_fills.push(background_fill(&cmds));
            curve_colors.push(automation_curve_draw_color_for_theme(true, theme));
        }

        for i in 0..bg_fills.len() {
            for j in (i + 1)..bg_fills.len() {
                assert_ne!(bg_fills[i], bg_fills[j]);
            }
        }
        assert!(curve_colors.len() == 4);
        assert_ne!(
            curve_colors[DawThemeId::Dark.index()],
            curve_colors[DawThemeId::Light.index()]
        );
        assert_ne!(
            curve_colors[DawThemeId::Dark.index()],
            curve_colors[DawThemeId::WarmAnalog.index()]
        );
    }

    #[test]
    fn timeline_respects_strict_primitive_budget() {
        let project = sample_project();
        let state = TimelineViewState::default();

        for budget in [64usize, 128, 256, MAX_FRAME_PRIMITIVES_BUDGET] {
            let cmds = build_timeline_draw_commands_for_theme(
                &project,
                &state,
                PPQ,
                1280.0,
                720.0,
                None,
                None,
                None,
                None,
                DawThemeId::WarmAnalog,
                2.0,
                budget,
            );
            assert!(cmds.len() <= budget);
            assert!(cmds.len() <= MAX_FRAME_PRIMITIVES_BUDGET);

            let mut cache = LayeredDrawCache::default();
            let layered = build_timeline_draw_commands_layered_for_theme(
                &project,
                &state,
                PPQ,
                1280.0,
                720.0,
                None,
                None,
                None,
                None,
                DawThemeId::HighContrast,
                1.5,
                budget,
                1,
                0,
                &mut cache,
            );
            assert!(layered.len() <= budget);
            assert!(layered.len() <= MAX_FRAME_PRIMITIVES_BUDGET);
        }
    }

    #[test]
    fn take_badge_and_crossfade_seam_respect_budget() {
        let project = sample_project();
        let tracks: Vec<&Track> = project.tracks.values().collect();
        let state = TimelineViewState::default();
        let tokens = StudioThemeTokens::for_theme(DawThemeId::WarmAnalog);
        let first_id = tracks[0].id;
        let second_id = tracks[1].id;

        let badges = [
            TakeLaneSummaryOverlay {
                track_id: first_id,
                take_count: 3,
                expanded: false,
            },
            TakeLaneSummaryOverlay {
                track_id: second_id,
                take_count: 5,
                expanded: true,
            },
        ];
        let mut cmds = Vec::new();
        push_collapsed_take_badge_overlays(
            &mut cmds,
            &tracks,
            0..tracks.len(),
            &state,
            800.0,
            400.0,
            &badges,
            tokens,
            2,
        );
        assert_eq!(cmds.len(), 2);

        let seams = [CrossfadeSeamOverlay {
            track_id: first_id,
            seam_tick: Tick::new(PPQ * 2).get(),
            half_width_ticks: 120,
        }];
        let mut seam_cmds = Vec::new();
        push_crossfade_seam_overlays(
            &mut seam_cmds,
            &tracks,
            0..tracks.len(),
            &state,
            0,
            PPQ * 8,
            800.0,
            400.0,
            &seams,
            tokens,
            3,
        );
        assert_eq!(seam_cmds.len(), 3);
    }
}
