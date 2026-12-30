use unbound_daw_core::PPQ;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::render_culling_lod::spatial::{SpatialTickIndex, ViewportBounds};
use crate::views::viewmodel::track_color_token;

pub const TIMELINE_RULER_BAND_PX: f32 = 28.0;
pub const TIMELINE_DEFAULT_PRIMITIVE_BUDGET: usize = 960;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimelineLodTier {
    Detailed,
    Standard,
    Compact,
    Overview,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridStepPlan {
    pub major_step_ticks: u64,
    pub minor_step_ticks: u64,
    pub label_step_bars: u64,
    pub show_minor_grid: bool,
    pub max_grid_lines: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimelineClipKind {
    Audio,
    Midi,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimelineClipNoteSummary {
    pub start_tick: u64,
    pub end_tick: u64,
    pub pitch: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineClipInput {
    pub clip_id: u64,
    pub track_index: usize,
    pub start_tick: u64,
    pub end_tick: u64,
    pub kind: TimelineClipKind,
    pub color_index: u8,
    pub selected: bool,
    pub waveform_peaks: Vec<f32>,
    pub midi_notes: Vec<TimelineClipNoteSummary>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineTrackInput {
    pub track_index: usize,
    pub color_index: u8,
    pub top_y: f32,
    pub height_px: f32,
    pub muted: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TimelineProtectedOverlays {
    pub playhead_tick: Option<u64>,
    pub selection_ticks: Option<(u64, u64)>,
    pub drag_ghost_rects: Vec<Rect>,
}

impl TimelineProtectedOverlays {
    #[must_use]
    pub fn required_primitive_slots(&self) -> usize {
        let mut slots = 0_usize;
        if self.playhead_tick.is_some() {
            slots += 2;
        }
        if self.selection_ticks.is_some() {
            slots += 1;
        }
        slots += self.drag_ghost_rects.len();
        slots
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaveformLodBar {
    pub x_px: f32,
    pub width_px: f32,
    pub amplitude: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MidiClipDensityCluster {
    pub x_px: f32,
    pub width_px: f32,
    pub min_pitch: u8,
    pub max_pitch: u8,
    pub note_count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimelineLodMetrics {
    pub tier: TimelineLodTier,
    pub visible_tracks: usize,
    pub visible_clips: usize,
    pub merged_clip_groups: usize,
    pub grid_commands: usize,
    pub protected_commands: usize,
    pub total_commands: usize,
}

#[derive(Debug, Clone)]
pub struct TimelineLodOutput {
    pub commands: Vec<Draw2dCommand>,
    pub metrics: TimelineLodMetrics,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimelineLodPlan {
    pub tier: TimelineLodTier,
    pub grid: GridStepPlan,
    pub max_waveform_bars_per_clip: usize,
    pub max_midi_clusters_per_clip: usize,
    pub merge_clips_below_px: f32,
    pub primitive_budget: usize,
}

impl TimelineLodPlan {
    #[must_use]
    pub fn compute(
        viewport: &ViewportBounds,
        beats_per_bar: u32,
        total_tracks: usize,
        primitive_budget: usize,
    ) -> Self {
        let safe_beats = u64::from(beats_per_bar.max(1));
        let bar_ticks = PPQ.saturating_mul(safe_beats).max(PPQ);
        let bar_width_px = bar_ticks as f32 * viewport.pixels_per_tick;

        let tier = if bar_width_px >= 96.0 && total_tracks <= 24 {
            TimelineLodTier::Detailed
        } else if bar_width_px >= 40.0 && total_tracks <= 48 {
            TimelineLodTier::Standard
        } else if bar_width_px >= 18.0 {
            TimelineLodTier::Compact
        } else {
            TimelineLodTier::Overview
        };

        let grid = compute_adaptive_grid_step(bar_ticks, bar_width_px, viewport.width_px);

        let (max_waveform_bars_per_clip, max_midi_clusters_per_clip, merge_clips_below_px) =
            match tier {
                TimelineLodTier::Detailed => (24, 16, 0.0),
                TimelineLodTier::Standard => (10, 8, 2.5),
                TimelineLodTier::Compact => (4, 4, 6.0),
                TimelineLodTier::Overview => (0, 0, 10.0),
            };

        Self {
            tier,
            grid,
            max_waveform_bars_per_clip,
            max_midi_clusters_per_clip,
            merge_clips_below_px,
            primitive_budget: primitive_budget.max(16),
        }
    }

    #[must_use]
    pub fn build_draw_commands(
        &self,
        viewport: &ViewportBounds,
        tracks: &[TimelineTrackInput],
        clip_index: &SpatialTickIndex<TimelineClipInput>,
        overlays: &TimelineProtectedOverlays,
    ) -> TimelineLodOutput {
        let protected_slots = overlays.required_primitive_slots();
        let effective_budget = self.primitive_budget.max(protected_slots);
        let content_budget = effective_budget.saturating_sub(protected_slots);
        let mut cmds = Vec::with_capacity(effective_budget.min(1_024));

        if cmds.len() < content_budget {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(0.0, 0.0, viewport.width_px, viewport.height_px),
                radii: [4.0; 4],
                fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
                stroke: Draw2dColor::Token(Token::OUTLINE),
                stroke_width: 1.0,
                opacity: 1.0,
            });
        }
        if cmds.len() < content_budget {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(
                    1.0,
                    1.0,
                    (viewport.width_px - 2.0).max(1.0),
                    TIMELINE_RULER_BAND_PX.min(viewport.height_px),
                ),
                fill: Draw2dColor::Token(Token::HEADER_BG),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }

        let grid_start = cmds.len();
        push_adaptive_grid(&mut cmds, viewport, self.grid, content_budget);
        let grid_commands = cmds.len().saturating_sub(grid_start);

        let visible_tracks: Vec<&TimelineTrackInput> = tracks
            .iter()
            .filter(|t| viewport.is_y_range_visible(t.top_y, t.top_y + t.height_px))
            .collect();

        let track_band_budget = content_budget.saturating_sub(cmds.len()) / 4;
        if visible_tracks.len() <= track_band_budget {
            for track in &visible_tracks {
                if cmds.len() >= content_budget {
                    break;
                }
                let local_y = track.top_y - viewport.start_y + TIMELINE_RULER_BAND_PX;
                if local_y >= viewport.height_px || local_y + track.height_px <= 0.0 {
                    continue;
                }
                let lane_token = if track.track_index % 2 == 0 {
                    Token::SURFACE
                } else {
                    Token::SURFACE_RAISED
                };
                cmds.push(Draw2dCommand::Rect {
                    rect: Rect::new(
                        1.0,
                        local_y.max(TIMELINE_RULER_BAND_PX),
                        (viewport.width_px - 2.0).max(1.0),
                        track.height_px.max(1.0),
                    ),
                    fill: Draw2dColor::Token(lane_token),
                    stroke: Draw2dColor::Token(Token::NONE),
                    stroke_width: 0.0,
                    opacity: if track.muted { 0.45 } else { 0.85 },
                });
            }
        }

        let visible_spans = clip_index.query_viewport(viewport);
        let mut clips_by_track: Vec<(usize, Vec<&TimelineClipInput>)> = Vec::new();
        for track in &visible_tracks {
            clips_by_track.push((track.track_index, Vec::new()));
        }
        for span in &visible_spans {
            if let Ok(pos) =
                clips_by_track.binary_search_by_key(&span.payload.track_index, |(idx, _)| *idx)
            {
                clips_by_track[pos].1.push(&span.payload);
            }
        }

        let remaining_for_clips = content_budget.saturating_sub(cmds.len());
        let non_empty_tracks = clips_by_track
            .iter()
            .filter(|(_, list)| !list.is_empty())
            .count()
            .max(1);
        let per_track_budget = (remaining_for_clips / non_empty_tracks).max(1);
        let mut merged_clip_groups = 0_usize;

        for (track_index, clips) in &clips_by_track {
            if clips.is_empty() || cmds.len() >= content_budget {
                continue;
            }
            let Some(track) = visible_tracks
                .iter()
                .find(|t| t.track_index == *track_index)
                .copied()
            else {
                continue;
            };
            let local_y = track.top_y - viewport.start_y + TIMELINE_RULER_BAND_PX;
            let clip_h = (track.height_px - 4.0).max(4.0);
            let track_cmd_limit = (cmds.len() + per_track_budget).min(content_budget);
            let merged =
                merge_adjacent_clips(clips, viewport, self.merge_clips_below_px, per_track_budget);
            merged_clip_groups += merged.len();

            for group in &merged {
                if cmds.len() >= track_cmd_limit {
                    break;
                }
                let x0 = group.x_start.clamp(0.0, viewport.width_px);
                let x1 = group.x_end.clamp(0.0, viewport.width_px);
                let w = (x1 - x0).max(1.5);
                let fill_token = track_color_token(group.color_index);
                let stroke_token = if group.any_selected {
                    Token::SELECTION
                } else {
                    Token::OUTLINE
                };
                cmds.push(Draw2dCommand::RoundedRect {
                    rect: Rect::new(x0, local_y + 2.0, w, clip_h),
                    radii: [3.0; 4],
                    fill: Draw2dColor::Token(fill_token),
                    stroke: Draw2dColor::Token(stroke_token),
                    stroke_width: if group.any_selected { 1.5 } else { 1.0 },
                    opacity: if track.muted { 0.45 } else { 0.88 },
                });

                if let Some(single_clip) = group.single_clip
                    && w >= 12.0
                    && cmds.len() + 2 <= track_cmd_limit
                {
                    let inner_budget = track_cmd_limit.saturating_sub(cmds.len());
                    match single_clip.kind {
                        TimelineClipKind::Audio if self.max_waveform_bars_per_clip > 0 => {
                            let bar_budget = self.max_waveform_bars_per_clip.min(inner_budget);
                            let bars = merge_waveform_peaks_lod(
                                &single_clip.waveform_peaks,
                                x0 + 1.0,
                                (w - 2.0).max(1.0),
                                bar_budget,
                            );
                            for bar in bars {
                                if cmds.len() >= track_cmd_limit {
                                    break;
                                }
                                let bar_h = (bar.amplitude * (clip_h - 4.0)).max(1.0);
                                let bar_y = local_y + 2.0 + (clip_h - bar_h) * 0.5;
                                cmds.push(Draw2dCommand::Rect {
                                    rect: Rect::new(bar.x_px, bar_y, bar.width_px, bar_h),
                                    fill: Draw2dColor::Token(Token::ON_PRIMARY),
                                    stroke: Draw2dColor::Token(Token::NONE),
                                    stroke_width: 0.0,
                                    opacity: 0.72,
                                });
                            }
                        }
                        TimelineClipKind::Midi if self.max_midi_clusters_per_clip > 0 => {
                            let cluster_budget = self.max_midi_clusters_per_clip.min(inner_budget);
                            let clusters = aggregate_midi_clip_density(
                                &single_clip.midi_notes,
                                single_clip.start_tick,
                                single_clip.end_tick,
                                x0 + 1.0,
                                (w - 2.0).max(1.0),
                                cluster_budget,
                            );
                            for cluster in clusters {
                                if cmds.len() >= track_cmd_limit {
                                    break;
                                }
                                let pitch_span =
                                    f32::from(cluster.max_pitch.saturating_sub(cluster.min_pitch))
                                        .max(1.0);
                                let norm_top = 1.0 - f32::from(cluster.max_pitch) / 127.0;
                                let band_h = ((pitch_span / 127.0) * (clip_h - 6.0)).max(2.0);
                                let band_y =
                                    local_y + 4.0 + norm_top * (clip_h - 6.0 - band_h).max(0.0);
                                cmds.push(Draw2dCommand::Rect {
                                    rect: Rect::new(cluster.x_px, band_y, cluster.width_px, band_h),
                                    fill: Draw2dColor::Token(Token::ON_PRIMARY),
                                    stroke: Draw2dColor::Token(Token::NONE),
                                    stroke_width: 0.0,
                                    opacity: 0.78,
                                });
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        let protected_start = cmds.len();
        push_protected_timeline_overlays(&mut cmds, viewport, overlays);
        let protected_commands = cmds.len().saturating_sub(protected_start);

        let metrics = TimelineLodMetrics {
            tier: self.tier,
            visible_tracks: visible_tracks.len(),
            visible_clips: visible_spans.len(),
            merged_clip_groups,
            grid_commands,
            protected_commands,
            total_commands: cmds.len(),
        };

        TimelineLodOutput {
            commands: cmds,
            metrics,
        }
    }
}

#[must_use]
pub fn compute_adaptive_grid_step(
    bar_ticks: u64,
    bar_width_px: f32,
    viewport_width_px: f32,
) -> GridStepPlan {
    let safe_bar_ticks = bar_ticks.max(PPQ);
    let safe_bar_w = if bar_width_px.is_finite() {
        bar_width_px.max(0.5)
    } else {
        0.5
    };
    let min_major_px = 48.0_f32;
    let mut bar_mult = 1_u64;
    while (safe_bar_w * bar_mult as f32) < min_major_px && bar_mult < 64 {
        bar_mult = bar_mult.saturating_mul(2);
    }
    let major_step_ticks = safe_bar_ticks.saturating_mul(bar_mult);
    let show_minor_grid = bar_mult == 1 && safe_bar_w >= 88.0;
    let minor_step_ticks = if show_minor_grid {
        PPQ
    } else {
        major_step_ticks
    };
    let label_step_bars = bar_mult;
    let max_grid_lines = ((viewport_width_px / 24.0).ceil() as usize).clamp(8, 64);

    GridStepPlan {
        major_step_ticks,
        minor_step_ticks,
        label_step_bars,
        show_minor_grid,
        max_grid_lines,
    }
}

#[must_use]
pub fn merge_waveform_peaks_lod(
    peaks: &[f32],
    x_start: f32,
    width_px: f32,
    max_bars: usize,
) -> Vec<WaveformLodBar> {
    if peaks.is_empty() || max_bars == 0 || !width_px.is_finite() || width_px <= 0.5 {
        return Vec::new();
    }
    let bar_count = max_bars
        .min(peaks.len())
        .min((width_px / 2.0).floor().max(1.0) as usize)
        .max(1);
    let bar_w = (width_px / bar_count as f32).max(1.0);
    let mut out = Vec::with_capacity(bar_count);

    for idx in 0..bar_count {
        let start = idx * peaks.len() / bar_count;
        let end = ((idx + 1) * peaks.len() / bar_count)
            .max(start + 1)
            .min(peaks.len());
        let mut peak_amp = 0.0_f32;
        for &sample in &peaks[start..end] {
            if sample.is_finite() {
                let abs = sample.abs().clamp(0.0, 1.0);
                if abs > peak_amp {
                    peak_amp = abs;
                }
            }
        }
        out.push(WaveformLodBar {
            x_px: x_start + idx as f32 * bar_w,
            width_px: (bar_w - 0.5).max(1.0),
            amplitude: peak_amp,
        });
    }
    out
}

#[must_use]
pub fn aggregate_midi_clip_density(
    notes: &[TimelineClipNoteSummary],
    clip_start_tick: u64,
    clip_end_tick: u64,
    x_start: f32,
    width_px: f32,
    max_clusters: usize,
) -> Vec<MidiClipDensityCluster> {
    if notes.is_empty() || max_clusters == 0 || !width_px.is_finite() || width_px <= 0.5 {
        return Vec::new();
    }
    let span = clip_end_tick.saturating_sub(clip_start_tick).max(1);
    let bucket_count = max_clusters
        .min((width_px / 3.0).floor().max(1.0) as usize)
        .max(1);
    let bucket_w = (width_px / bucket_count as f32).max(1.0);
    let mut buckets: Vec<(u8, u8, u32)> = vec![(127, 0, 0); bucket_count];

    for note in notes {
        let rel = note
            .start_tick
            .saturating_sub(clip_start_tick)
            .min(span.saturating_sub(1));
        let idx = ((u128::from(rel) * bucket_count as u128) / u128::from(span)) as usize;
        let clamped_idx = idx.min(bucket_count - 1);
        let entry = &mut buckets[clamped_idx];
        entry.0 = entry.0.min(note.pitch);
        entry.1 = entry.1.max(note.pitch);
        entry.2 = entry.2.saturating_add(1);
    }

    let mut out = Vec::with_capacity(bucket_count);
    for (idx, (min_pitch, max_pitch, note_count)) in buckets.into_iter().enumerate() {
        if note_count == 0 {
            continue;
        }
        out.push(MidiClipDensityCluster {
            x_px: x_start + idx as f32 * bucket_w,
            width_px: (bucket_w - 0.5).max(1.0),
            min_pitch,
            max_pitch,
            note_count,
        });
    }
    out
}

struct MergedClipGroup<'a> {
    x_start: f32,
    x_end: f32,
    color_index: u8,
    any_selected: bool,
    single_clip: Option<&'a TimelineClipInput>,
}

fn merge_adjacent_clips<'a>(
    clips: &[&'a TimelineClipInput],
    viewport: &ViewportBounds,
    merge_below_px: f32,
    max_groups: usize,
) -> Vec<MergedClipGroup<'a>> {
    if clips.is_empty() || max_groups == 0 {
        return Vec::new();
    }
    let mut sorted: Vec<&'a TimelineClipInput> = clips.to_vec();
    sorted.sort_by_key(|c| (c.start_tick, c.end_tick));

    let adaptive_gap_px = if sorted.len() > max_groups {
        (viewport.width_px / max_groups as f32).max(merge_below_px)
    } else {
        merge_below_px
    };

    let mut groups: Vec<MergedClipGroup<'a>> = Vec::with_capacity(sorted.len().min(max_groups));
    for clip in sorted {
        let x0 = viewport
            .tick_to_x(clip.start_tick)
            .clamp(0.0, viewport.width_px);
        let x1 = viewport
            .tick_to_x(clip.end_tick)
            .clamp(0.0, viewport.width_px);
        let clipped_end = x1.max(x0 + 1.0);
        let width = clipped_end - x0;

        let should_merge = if let Some(last) = groups.last() {
            let last_w = last.x_end - last.x_start;
            let gap = (x0 - last.x_end).max(0.0);
            groups.len() >= max_groups
                || (adaptive_gap_px > 0.0
                    && gap <= adaptive_gap_px
                    && (width <= adaptive_gap_px || last_w <= adaptive_gap_px))
        } else {
            false
        };

        if should_merge {
            if let Some(last) = groups.last_mut() {
                last.x_end = last.x_end.max(clipped_end);
                last.any_selected = last.any_selected || clip.selected;
                last.single_clip = None;
            }
        } else {
            groups.push(MergedClipGroup {
                x_start: x0,
                x_end: clipped_end,
                color_index: clip.color_index,
                any_selected: clip.selected,
                single_clip: Some(clip),
            });
        }
    }
    groups
}

fn push_adaptive_grid(
    cmds: &mut Vec<Draw2dCommand>,
    viewport: &ViewportBounds,
    grid: GridStepPlan,
    budget: usize,
) {
    let step = if grid.show_minor_grid {
        grid.minor_step_ticks.max(1)
    } else {
        grid.major_step_ticks.max(1)
    };
    let first_tick = (viewport.start_tick / step).saturating_mul(step);
    let mut tick = first_tick;
    let mut drawn_lines = 0_usize;

    while tick <= viewport.end_tick && drawn_lines < grid.max_grid_lines && cmds.len() < budget {
        let x = viewport.tick_to_x(tick);
        if x >= 0.0 && x <= viewport.width_px {
            let is_major = tick.is_multiple_of(grid.major_step_ticks.max(1));
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(
                    x,
                    if is_major {
                        0.0
                    } else {
                        TIMELINE_RULER_BAND_PX
                    },
                ),
                end: Vec2::new(x, viewport.height_px),
                color: Draw2dColor::Token(Token::GRID),
                width: if is_major { 1.0 } else { 0.75 },
                opacity: if is_major { 0.8 } else { 0.3 },
            });
            drawn_lines += 1;

            if is_major && cmds.len() < budget && x + 24.0 <= viewport.width_px {
                let bar_number = (tick / grid.major_step_ticks.max(1))
                    .saturating_mul(grid.label_step_bars)
                    .saturating_add(1);
                cmds.push(
                    Draw2dCommand::text(
                        Rect::new(x + 3.0, 4.0, 32.0, 16.0),
                        bar_number.to_string(),
                        10.0,
                        Draw2dColor::Token(Token::ON_SURFACE),
                    )
                    .with_opacity(0.9),
                );
            }
        }
        tick = tick.saturating_add(step);
    }
}

fn push_protected_timeline_overlays(
    cmds: &mut Vec<Draw2dCommand>,
    viewport: &ViewportBounds,
    overlays: &TimelineProtectedOverlays,
) {
    if let Some((sel_start, sel_end)) = overlays.selection_ticks {
        let x0 = viewport
            .tick_to_x(sel_start.min(sel_end))
            .clamp(0.0, viewport.width_px);
        let x1 = viewport
            .tick_to_x(sel_start.max(sel_end))
            .clamp(0.0, viewport.width_px);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(x0, 0.0, (x1 - x0).max(2.0), viewport.height_px),
            fill: Draw2dColor::Token(Token::SELECTION),
            stroke: Draw2dColor::Token(Token::PRIMARY),
            stroke_width: 1.0,
            opacity: 0.25,
        });
    }

    for ghost in &overlays.drag_ghost_rects {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: *ghost,
            radii: [3.0; 4],
            fill: Draw2dColor::Token(Token::ACCENT_SOFT),
            stroke: Draw2dColor::Token(Token::ACCENT),
            stroke_width: 1.5,
            opacity: 0.72,
        });
    }

    if let Some(playhead_tick) = overlays.playhead_tick {
        let x = viewport
            .tick_to_x(playhead_tick)
            .clamp(0.0, viewport.width_px);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, 0.0),
            end: Vec2::new(x, viewport.height_px),
            color: Draw2dColor::Token(Token::WARNING),
            width: 2.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new((x - 4.0).max(0.0), 0.0, 8.0, 10.0),
            fill: Draw2dColor::Token(Token::WARNING),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
}
