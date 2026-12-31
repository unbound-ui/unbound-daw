use std::collections::BTreeMap;

use unbound_daw_core::audio_clip::{AudioClip, AudioFadeCurve, WaveformPeakLevel, WaveformPeaks};
use unbound_daw_core::id::AudioAssetId;
use unbound_daw_core::model::{Project, Track};
use unbound_daw_core::peak_pyramid::{PeakLodBucket, PeakPyramid, query_peak_columns_into};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::render_culling_lod::merge_waveform_peaks_lod;
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use crate::views::timeline::CLIP_RESIZE_HANDLE_PX;
use crate::views::viewmodel::{MAX_FRAME_PRIMITIVES_BUDGET, TimelineViewState};

pub const WAVEFORM_MIN_BAR_STEP_PX: f32 = 2.0;
const FADE_CURVE_SEGMENTS: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PeakViewportRenderStats {
    pub selected_lod_tier: usize,
    pub columns_drawn: usize,
    pub buckets_visited: usize,
    pub primitives_emitted: usize,
}

fn tokens_for_dark_flag(is_dark: bool) -> &'static StudioThemeTokens {
    StudioThemeTokens::for_theme(if is_dark {
        DawThemeId::Dark
    } else {
        DawThemeId::Light
    })
}

#[allow(clippy::too_many_arguments)]
pub fn push_track_audio_clips_with_pyramids(
    cmds: &mut Vec<Draw2dCommand>,
    project: &Project,
    track: &Track,
    lane_y: f32,
    lane_h: f32,
    view_state: &TimelineViewState,
    vis_start: u64,
    vis_end: u64,
    canvas_w: f32,
    pyramid_cache: Option<&BTreeMap<AudioAssetId, PeakPyramid>>,
    waveform_cache: Option<&BTreeMap<AudioAssetId, WaveformPeaks>>,
    is_dark: bool,
    clip_budget: usize,
    draw_rms_core: bool,
    scratch: &mut Vec<PeakLodBucket>,
) -> PeakViewportRenderStats {
    push_track_audio_clips_with_pyramids_for_tokens(
        cmds,
        project,
        track,
        lane_y,
        lane_h,
        view_state,
        vis_start,
        vis_end,
        canvas_w,
        pyramid_cache,
        waveform_cache,
        tokens_for_dark_flag(is_dark),
        clip_budget,
        draw_rms_core,
        scratch,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn push_track_audio_clips_with_pyramids_for_tokens(
    cmds: &mut Vec<Draw2dCommand>,
    project: &Project,
    track: &Track,
    lane_y: f32,
    lane_h: f32,
    view_state: &TimelineViewState,
    vis_start: u64,
    vis_end: u64,
    canvas_w: f32,
    pyramid_cache: Option<&BTreeMap<AudioAssetId, PeakPyramid>>,
    waveform_cache: Option<&BTreeMap<AudioAssetId, WaveformPeaks>>,
    tokens: &StudioThemeTokens,
    clip_budget: usize,
    draw_rms_core: bool,
    scratch: &mut Vec<PeakLodBucket>,
) -> PeakViewportRenderStats {
    let mut agg = PeakViewportRenderStats::default();
    if track.audio_clips.is_empty() {
        return agg;
    }
    let start_cmds = cmds.len();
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
    let wave_draw = if track.mute {
        Draw2dColor::Token(Token::OUTLINE)
    } else {
        tokens.waveform.peak_stroke.with_alpha(220).to_draw2d()
    };
    let rms_draw = if track.mute {
        Draw2dColor::Token(Token::OUTLINE)
    } else {
        tokens.waveform.rms_fill.with_alpha(190).to_draw2d()
    };
    let fade_shade = tokens.surface.canvas.with_alpha(142).to_draw2d();

    let visible_count = track
        .audio_clips
        .values()
        .filter(|clip| {
            let s = clip.start.get();
            let e = s.saturating_add(clip.duration.get());
            e > vis_start && s < vis_end
        })
        .count()
        .max(1);
    let per_clip_bars = (clip_budget / visible_count).clamp(8, 128);

    for clip in track.audio_clips.values() {
        if cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 24 {
            break;
        }
        if let Some(pyramid) = pyramid_cache.and_then(|m| m.get(&clip.asset_id)) {
            let clip_stats = push_single_audio_clip_with_pyramid(
                cmds,
                project,
                track.mute || clip.muted,
                clip,
                lane_y,
                lane_h,
                view_state,
                vis_start,
                vis_end,
                canvas_w,
                pyramid,
                color_draw,
                top_bar_draw,
                wave_draw,
                rms_draw,
                fade_shade,
                tokens,
                per_clip_bars,
                draw_rms_core,
                scratch,
            );
            agg.selected_lod_tier = clip_stats.selected_lod_tier;
            agg.columns_drawn = agg.columns_drawn.saturating_add(clip_stats.columns_drawn);
            agg.buckets_visited = agg
                .buckets_visited
                .saturating_add(clip_stats.buckets_visited);
        } else {
            push_single_audio_clip(
                cmds,
                project,
                track.mute || clip.muted,
                clip,
                lane_y,
                lane_h,
                view_state,
                vis_start,
                vis_end,
                canvas_w,
                waveform_cache.and_then(|m| m.get(&clip.asset_id)),
                color_draw,
                top_bar_draw,
                wave_draw,
                fade_shade,
                tokens,
                per_clip_bars,
            );
        }
    }

    agg.primitives_emitted = cmds.len().saturating_sub(start_cmds);
    agg
}

#[allow(clippy::too_many_arguments)]
fn push_single_audio_clip_with_pyramid(
    cmds: &mut Vec<Draw2dCommand>,
    project: &Project,
    muted: bool,
    clip: &AudioClip,
    lane_y: f32,
    lane_h: f32,
    view_state: &TimelineViewState,
    vis_start: u64,
    vis_end: u64,
    canvas_w: f32,
    pyramid: &PeakPyramid,
    color_draw: Draw2dColor,
    top_bar_draw: Draw2dColor,
    wave_draw: Draw2dColor,
    rms_draw: Draw2dColor,
    fade_shade: Draw2dColor,
    tokens: &StudioThemeTokens,
    max_bars: usize,
    draw_rms_core: bool,
    scratch: &mut Vec<PeakLodBucket>,
) -> PeakViewportRenderStats {
    let mut stats = PeakViewportRenderStats::default();
    let clip_start = clip.start.get();
    let clip_dur = clip.duration.get();
    let clip_end = clip_start.saturating_add(clip_dur);
    if clip_end <= vis_start || clip_start >= vis_end {
        return stats;
    }

    let x0 = view_state.tick_to_x(clip_start).max(5.0);
    let x1 = view_state.tick_to_x(clip_end).min(canvas_w - 1.0);
    let cw = (x1 - x0).max(4.0);
    let cy = lane_y + 3.0;
    let ch = (lane_h - 6.0).max(12.0);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(x0, cy, cw, ch),
        radii: [4.0; 4],
        fill: if muted {
            Draw2dColor::Token(Token::DISABLED)
        } else {
            color_draw
        },
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 0.85,
        opacity: if muted { 0.45 } else { 0.78 },
    });
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(x0 + 1.0, cy + 1.0, (cw - 2.0).max(2.0), 3.0),
        fill: top_bar_draw,
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 0.95,
    });

    let wave_top = cy + 5.0;
    let wave_h = (ch - 8.0).max(6.0);
    let center_y = wave_top + wave_h * 0.5;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(x0 + 2.0, center_y),
        end: Vec2::new(x1 - 2.0, center_y),
        color: wave_draw,
        width: 0.65,
        opacity: 0.28,
    });

    if cw >= 10.0 && pyramid.total_frames > 0 {
        stats = push_peak_pyramid_waveform_bars(
            cmds,
            project,
            clip,
            pyramid,
            x0,
            x1,
            center_y,
            wave_h * 0.46,
            view_state,
            wave_draw,
            rms_draw,
            max_bars,
            draw_rms_core,
            scratch,
        );
    }

    push_fade_overlays(
        cmds,
        clip,
        x0,
        x1,
        cy,
        ch,
        view_state,
        fade_shade,
        top_bar_draw,
        tokens,
    );

    if cw >= CLIP_RESIZE_HANDLE_PX * 3.0 && cmds.len() < MAX_FRAME_PRIMITIVES_BUDGET - 6 {
        let edge_draw = tokens.border.strong.to_draw2d();
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(x0 + 1.0, cy + 4.0, 2.0, (ch - 8.0).max(4.0)),
            fill: edge_draw,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.65,
        });
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(x1 - 3.0, cy + 4.0, 2.0, (ch - 8.0).max(4.0)),
            fill: edge_draw,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.65,
        });
    }

    stats
}

#[allow(clippy::too_many_arguments)]
pub fn push_peak_pyramid_waveform_bars(
    cmds: &mut Vec<Draw2dCommand>,
    project: &Project,
    clip: &AudioClip,
    pyramid: &PeakPyramid,
    x0: f32,
    x1: f32,
    center_y: f32,
    half_amp_px: f32,
    view_state: &TimelineViewState,
    wave_draw: Draw2dColor,
    rms_draw: Draw2dColor,
    max_bars: usize,
    draw_rms_core: bool,
    scratch: &mut Vec<PeakLodBucket>,
) -> PeakViewportRenderStats {
    let start_cmds = cmds.len();
    let cw = (x1 - x0).max(1.0);
    let step_px = (cw / max_bars.max(1) as f32).max(WAVEFORM_MIN_BAR_STEP_PX);
    let col_count = ((cw / step_px).floor() as usize).clamp(1, max_bars);
    let sample_rate = f64::from(pyramid.sample_rate_hz.max(8_000));
    let bpm = f64::from(project.timebase.bpm_milli().get()) / 1_000.0;
    let frames_per_tick =
        sample_rate * 60.0 / (bpm.max(20.0) * f64::from(unbound_daw_core::timebase::PPQ as u32));
    let clip_start = clip.start.get();
    let clip_dur = clip.duration.get().max(1);
    let t_start = view_state.x_to_tick(x0).saturating_sub(clip_start);
    let t_end = view_state
        .x_to_tick(x1)
        .saturating_sub(clip_start)
        .max(t_start.saturating_add(1));
    let f_start = clip
        .source_offset_frames
        .saturating_add((t_start as f64 * frames_per_tick).floor().max(0.0) as u64);
    let f_span = (((t_end.saturating_sub(t_start)) as f64) * frames_per_tick)
        .ceil()
        .max(1.0) as u64;

    let query_stats = query_peak_columns_into(pyramid, f_start, f_span, col_count, scratch);
    let linear_gain = 10.0_f32
        .powf((clip.gain_db.get() as f32) / 20.0)
        .clamp(0.1, 2.0);
    let bar_w = (step_px - 0.6).max(1.2);
    let mut columns_drawn = 0usize;

    for (col, bucket) in scratch.iter().enumerate() {
        if cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 12 {
            break;
        }
        let col_x = x0 + col as f32 * step_px;
        let t_col = view_state.x_to_tick(col_x).saturating_sub(clip_start);
        let mut fade_mul = 1.0_f32;
        if clip.fade_in_ticks > 0 && t_col < clip.fade_in_ticks {
            let frac = t_col as f32 / clip.fade_in_ticks as f32;
            fade_mul *= evaluate_fade_envelope(clip.fade_curve, frac);
        }
        let remain = clip_dur.saturating_sub(t_col);
        if clip.fade_out_ticks > 0 && remain < clip.fade_out_ticks {
            let frac = remain as f32 / clip.fade_out_ticks as f32;
            fade_mul *= evaluate_fade_envelope(clip.fade_curve, frac);
        }

        let scale = linear_gain * fade_mul;
        let peak_amp = (bucket
            .max_l
            .abs()
            .max(bucket.min_l.abs())
            .max(bucket.max_r.abs())
            .max(bucket.min_r.abs())
            * scale)
            .clamp(0.0, 1.0);
        let half_h = (peak_amp * half_amp_px).max(0.75);
        let top = center_y - half_h;
        let bar_h = (half_h * 2.0).max(1.5);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(col_x, top, bar_w, bar_h),
            fill: wave_draw,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.88,
        });
        columns_drawn = columns_drawn.saturating_add(1);

        if draw_rms_core && cmds.len() < MAX_FRAME_PRIMITIVES_BUDGET - 12 {
            let rms_amp = (bucket.rms_l.max(bucket.rms_r) * scale).clamp(0.0, peak_amp);
            if rms_amp > 0.02 {
                let rms_half_h = (rms_amp * half_amp_px).max(0.5);
                cmds.push(Draw2dCommand::Rect {
                    rect: Rect::new(col_x, center_y - rms_half_h, bar_w, rms_half_h * 2.0),
                    fill: rms_draw,
                    stroke: Draw2dColor::Token(Token::NONE),
                    stroke_width: 0.0,
                    opacity: 0.55,
                });
            }
        }
    }

    PeakViewportRenderStats {
        selected_lod_tier: query_stats.selected_level,
        columns_drawn,
        buckets_visited: query_stats.buckets_visited,
        primitives_emitted: cmds.len().saturating_sub(start_cmds),
    }
}

pub fn select_waveform_peak_level(
    peaks: &WaveformPeaks,
    frames_per_pixel: f64,
) -> Option<&WaveformPeakLevel> {
    if peaks.levels.is_empty() {
        return None;
    }
    let target = if frames_per_pixel.is_finite() && frames_per_pixel > 0.0 {
        frames_per_pixel
    } else {
        64.0
    };
    let mut best: Option<&WaveformPeakLevel> = None;
    for level in &peaks.levels {
        if level.buckets.is_empty() || level.frames_per_bucket == 0 {
            continue;
        }
        if f64::from(level.frames_per_bucket) <= target {
            best = match best {
                Some(prev) if prev.frames_per_bucket >= level.frames_per_bucket => Some(prev),
                _ => Some(level),
            };
        }
    }
    best.or_else(|| {
        peaks
            .levels
            .iter()
            .filter(|l| !l.buckets.is_empty() && l.frames_per_bucket > 0)
            .min_by_key(|l| l.frames_per_bucket)
    })
}

pub fn evaluate_fade_envelope(curve: AudioFadeCurve, t: f32) -> f32 {
    let clamped = t.clamp(0.0, 1.0);
    match curve {
        AudioFadeCurve::Linear => clamped,
        AudioFadeCurve::EqualPower => (clamped * std::f32::consts::FRAC_PI_2).sin(),
        AudioFadeCurve::Exponential => clamped * clamped,
    }
}

pub fn compute_fade_curve_points(
    x_start: f32,
    width_px: f32,
    top_y: f32,
    height_px: f32,
    curve: AudioFadeCurve,
    is_fade_in: bool,
) -> Vec<Vec2> {
    let mut pts = Vec::with_capacity(FADE_CURVE_SEGMENTS + 1);
    if width_px <= 1.0 || height_px <= 1.0 {
        return pts;
    }
    for i in 0..=FADE_CURVE_SEGMENTS {
        let frac = i as f32 / FADE_CURVE_SEGMENTS as f32;
        let x = x_start + frac * width_px;
        let env = if is_fade_in {
            evaluate_fade_envelope(curve, frac)
        } else {
            evaluate_fade_envelope(curve, 1.0 - frac)
        };
        let y = top_y + (1.0 - env) * height_px;
        pts.push(Vec2::new(x, y));
    }
    pts
}

#[allow(clippy::too_many_arguments)]
pub fn push_track_audio_clips(
    cmds: &mut Vec<Draw2dCommand>,
    project: &Project,
    track: &Track,
    lane_y: f32,
    lane_h: f32,
    view_state: &TimelineViewState,
    vis_start: u64,
    vis_end: u64,
    canvas_w: f32,
    waveform_cache: Option<&BTreeMap<AudioAssetId, WaveformPeaks>>,
    is_dark: bool,
    clip_budget: usize,
) {
    push_track_audio_clips_for_tokens(
        cmds,
        project,
        track,
        lane_y,
        lane_h,
        view_state,
        vis_start,
        vis_end,
        canvas_w,
        waveform_cache,
        tokens_for_dark_flag(is_dark),
        clip_budget,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn push_track_audio_clips_for_tokens(
    cmds: &mut Vec<Draw2dCommand>,
    project: &Project,
    track: &Track,
    lane_y: f32,
    lane_h: f32,
    view_state: &TimelineViewState,
    vis_start: u64,
    vis_end: u64,
    canvas_w: f32,
    waveform_cache: Option<&BTreeMap<AudioAssetId, WaveformPeaks>>,
    tokens: &StudioThemeTokens,
    clip_budget: usize,
) {
    if track.audio_clips.is_empty() {
        return;
    }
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
    let wave_draw = if track.mute {
        Draw2dColor::Token(Token::OUTLINE)
    } else {
        tokens.waveform.peak_stroke.with_alpha(220).to_draw2d()
    };
    let fade_shade = tokens.surface.canvas.with_alpha(142).to_draw2d();

    let visible_count = track
        .audio_clips
        .values()
        .filter(|clip| {
            let s = clip.start.get();
            let e = s.saturating_add(clip.duration.get());
            e > vis_start && s < vis_end
        })
        .count()
        .max(1);
    let per_clip_bars = (clip_budget / visible_count).clamp(8, 128);

    for clip in track.audio_clips.values() {
        if cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 24 {
            break;
        }
        push_single_audio_clip(
            cmds,
            project,
            track.mute || clip.muted,
            clip,
            lane_y,
            lane_h,
            view_state,
            vis_start,
            vis_end,
            canvas_w,
            waveform_cache.and_then(|m| m.get(&clip.asset_id)),
            color_draw,
            top_bar_draw,
            wave_draw,
            fade_shade,
            tokens,
            per_clip_bars,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn push_single_audio_clip(
    cmds: &mut Vec<Draw2dCommand>,
    project: &Project,
    muted: bool,
    clip: &AudioClip,
    lane_y: f32,
    lane_h: f32,
    view_state: &TimelineViewState,
    vis_start: u64,
    vis_end: u64,
    canvas_w: f32,
    peaks: Option<&WaveformPeaks>,
    color_draw: Draw2dColor,
    top_bar_draw: Draw2dColor,
    wave_draw: Draw2dColor,
    fade_shade: Draw2dColor,
    tokens: &StudioThemeTokens,
    max_bars: usize,
) {
    let clip_start = clip.start.get();
    let clip_dur = clip.duration.get();
    let clip_end = clip_start.saturating_add(clip_dur);
    if clip_end <= vis_start || clip_start >= vis_end {
        return;
    }

    let x0 = view_state.tick_to_x(clip_start).max(5.0);
    let x1 = view_state.tick_to_x(clip_end).min(canvas_w - 1.0);
    let cw = (x1 - x0).max(4.0);
    let cy = lane_y + 3.0;
    let ch = (lane_h - 6.0).max(12.0);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(x0, cy, cw, ch),
        radii: [4.0; 4],
        fill: if muted {
            Draw2dColor::Token(Token::DISABLED)
        } else {
            color_draw
        },
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 0.85,
        opacity: if muted { 0.45 } else { 0.78 },
    });
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(x0 + 1.0, cy + 1.0, (cw - 2.0).max(2.0), 3.0),
        fill: top_bar_draw,
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 0.95,
    });

    let wave_top = cy + 5.0;
    let wave_h = (ch - 8.0).max(6.0);
    let center_y = wave_top + wave_h * 0.5;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(x0 + 2.0, center_y),
        end: Vec2::new(x1 - 2.0, center_y),
        color: wave_draw,
        width: 0.65,
        opacity: 0.28,
    });

    if cw >= 10.0
        && let Some(wf) = peaks
        && !wf.is_empty()
    {
        push_waveform_bars(
            cmds,
            project,
            clip,
            wf,
            x0,
            x1,
            center_y,
            wave_h * 0.46,
            view_state,
            wave_draw,
            max_bars,
        );
    }

    push_fade_overlays(
        cmds,
        clip,
        x0,
        x1,
        cy,
        ch,
        view_state,
        fade_shade,
        top_bar_draw,
        tokens,
    );

    if cw >= CLIP_RESIZE_HANDLE_PX * 3.0 && cmds.len() < MAX_FRAME_PRIMITIVES_BUDGET - 6 {
        let edge_draw = tokens.border.strong.to_draw2d();
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(x0 + 1.0, cy + 4.0, 2.0, (ch - 8.0).max(4.0)),
            fill: edge_draw,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.65,
        });
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(x1 - 3.0, cy + 4.0, 2.0, (ch - 8.0).max(4.0)),
            fill: edge_draw,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.65,
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn push_waveform_bars(
    cmds: &mut Vec<Draw2dCommand>,
    project: &Project,
    clip: &AudioClip,
    peaks: &WaveformPeaks,
    x0: f32,
    x1: f32,
    center_y: f32,
    half_amp_px: f32,
    view_state: &TimelineViewState,
    wave_draw: Draw2dColor,
    max_bars: usize,
) {
    let cw = (x1 - x0).max(1.0);
    let step_px = (cw / max_bars.max(1) as f32).max(WAVEFORM_MIN_BAR_STEP_PX);
    let col_count = ((cw / step_px).floor() as usize).clamp(1, max_bars);
    let sample_rate = f64::from(peaks.source_sample_rate_hz.max(8_000));
    let bpm = f64::from(project.timebase.bpm_milli().get()) / 1_000.0;
    let frames_per_tick =
        sample_rate * 60.0 / (bpm.max(20.0) * f64::from(unbound_daw_core::timebase::PPQ as u32));
    let frames_per_px = frames_per_tick / f64::from(view_state.pixels_per_tick.max(1e-4));

    let Some(level) = select_waveform_peak_level(peaks, frames_per_px * f64::from(step_px)) else {
        return;
    };
    let bucket_span = f64::from(level.frames_per_bucket.max(1));
    let clip_start = clip.start.get();
    let clip_dur = clip.duration.get().max(1);
    let linear_gain = 10.0_f32
        .powf((clip.gain_db.get() as f32) / 20.0)
        .clamp(0.1, 2.0);

    let mut raw_amplitudes = Vec::with_capacity(col_count);
    for col in 0..col_count {
        let col_x = x0 + col as f32 * step_px;
        let col_end_x = (col_x + step_px).min(x1);
        let t_start = view_state.x_to_tick(col_x).saturating_sub(clip_start);
        let t_end = view_state.x_to_tick(col_end_x).saturating_sub(clip_start);
        let f_start = clip.source_offset_frames as f64 + t_start as f64 * frames_per_tick;
        let f_end =
            clip.source_offset_frames as f64 + t_end.max(t_start + 1) as f64 * frames_per_tick;
        let b_start = (f_start / bucket_span).floor().max(0.0) as usize;
        let b_end = ((f_end / bucket_span).ceil().max(0.0) as usize)
            .max(b_start + 1)
            .min(level.buckets.len());
        if b_start >= level.buckets.len() {
            raw_amplitudes.push(0.0);
            continue;
        }

        let mut min_v = 0.0_f32;
        let mut max_v = 0.0_f32;
        for bucket in &level.buckets[b_start..b_end] {
            let (lo, hi) = bucket.mono_min_max();
            min_v = min_v.min(lo);
            max_v = max_v.max(hi);
        }

        let mut fade_mul = 1.0_f32;
        if clip.fade_in_ticks > 0 && t_start < clip.fade_in_ticks {
            let frac = t_start as f32 / clip.fade_in_ticks as f32;
            fade_mul *= evaluate_fade_envelope(clip.fade_curve, frac);
        }
        let remain = clip_dur.saturating_sub(t_start);
        if clip.fade_out_ticks > 0 && remain < clip.fade_out_ticks {
            let frac = remain as f32 / clip.fade_out_ticks as f32;
            fade_mul *= evaluate_fade_envelope(clip.fade_curve, frac);
        }

        let scale = linear_gain * fade_mul;
        let peak_amp = (max_v.abs().max(min_v.abs()) * scale).min(1.0);
        raw_amplitudes.push(peak_amp);
    }

    let merged_bars = merge_waveform_peaks_lod(&raw_amplitudes, x0, cw, max_bars);
    for bar in merged_bars {
        if cmds.len() >= MAX_FRAME_PRIMITIVES_BUDGET - 12 {
            break;
        }
        let half_h = (bar.amplitude * half_amp_px).max(0.75);
        let top = center_y - half_h;
        let bar_h = (half_h * 2.0).max(1.5);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(bar.x_px, top, bar.width_px.max(1.2), bar_h),
            fill: wave_draw,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.88,
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn push_fade_overlays(
    cmds: &mut Vec<Draw2dCommand>,
    clip: &AudioClip,
    x0: f32,
    x1: f32,
    cy: f32,
    ch: f32,
    view_state: &TimelineViewState,
    fade_shade: Draw2dColor,
    accent: Draw2dColor,
    tokens: &StudioThemeTokens,
) {
    let cw = x1 - x0;
    let clip_start = clip.start.get();
    let clip_end = clip_start.saturating_add(clip.duration.get());
    let line_draw = tokens.text.primary.to_draw2d();

    if clip.fade_in_ticks > 0 && cmds.len() < MAX_FRAME_PRIMITIVES_BUDGET - 8 {
        let fade_end_x = view_state
            .tick_to_x(clip_start.saturating_add(clip.fade_in_ticks))
            .clamp(x0, x1);
        let fw = (fade_end_x - x0).min(cw);
        if fw >= 4.0 {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(x0, cy + 4.0, fw * 0.5, (ch - 5.0).max(4.0)),
                fill: fade_shade,
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 0.45,
            });
            let pts = compute_fade_curve_points(x0, fw, cy + 4.0, ch - 6.0, clip.fade_curve, true);
            if pts.len() >= 2 {
                cmds.push(Draw2dCommand::Polyline {
                    points: pts,
                    color: line_draw,
                    width: 1.5,
                    closed: false,
                    opacity: 0.92,
                });
            }
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(x0 + fw, cy + 5.0),
                radius: 3.0,
                fill: accent,
                stroke: line_draw,
                stroke_width: 1.0,
                opacity: 0.95,
            });
        }
    }

    if clip.fade_out_ticks > 0 && cmds.len() < MAX_FRAME_PRIMITIVES_BUDGET - 8 {
        let fade_start_x = view_state
            .tick_to_x(clip_end.saturating_sub(clip.fade_out_ticks))
            .clamp(x0, x1);
        let fw = (x1 - fade_start_x).min(cw);
        if fw >= 4.0 {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(
                    fade_start_x + fw * 0.5,
                    cy + 4.0,
                    fw * 0.5,
                    (ch - 5.0).max(4.0),
                ),
                fill: fade_shade,
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 0.45,
            });
            let pts = compute_fade_curve_points(
                fade_start_x,
                fw,
                cy + 4.0,
                ch - 6.0,
                clip.fade_curve,
                false,
            );
            if pts.len() >= 2 {
                cmds.push(Draw2dCommand::Polyline {
                    points: pts,
                    color: line_draw,
                    width: 1.5,
                    closed: false,
                    opacity: 0.92,
                });
            }
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(fade_start_x, cy + 5.0),
                radius: 3.0,
                fill: accent,
                stroke: line_draw,
                stroke_width: 1.0,
                opacity: 0.95,
            });
        }
    }
}
