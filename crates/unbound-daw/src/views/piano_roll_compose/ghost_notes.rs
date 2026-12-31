use std::collections::BTreeSet;

use unbound_daw_core::id::{ClipId, NoteId, TrackId};
use unbound_daw_core::model::{MidiClip, Project};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::piano_roll_compose::scale_fold::ScaleFoldMap;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use crate::views::viewmodel::{
    MAX_FRAME_PRIMITIVES_BUDGET, PianoRollViewState, track_accent_bar_draw, track_color_draw,
};

pub const DEFAULT_GHOST_OPACITY: f32 = 0.30;
pub const MIN_GHOST_OPACITY: f32 = 0.12;
pub const MAX_GHOST_OPACITY: f32 = 0.60;
const DASH_SEGMENT_PX: f32 = 5.0;
const DASH_GAP_PX: f32 = 4.0;
const MAX_DASHES_PER_EDGE: usize = 6;

#[derive(Debug, Clone, PartialEq)]
pub struct GhostNotesConfig {
    pub enabled: bool,
    pub show_all_tracks: bool,
    pub enabled_tracks: BTreeSet<TrackId>,
    pub show_beat_alignment_ticks: bool,
    pub allow_double_click_track_switch: bool,
    pub opacity: f32,
}

impl Default for GhostNotesConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            show_all_tracks: true,
            enabled_tracks: BTreeSet::new(),
            show_beat_alignment_ticks: true,
            allow_double_click_track_switch: true,
            opacity: DEFAULT_GHOST_OPACITY,
        }
    }
}

impl GhostNotesConfig {
    pub fn effective_opacity(&self) -> f32 {
        if self.opacity.is_finite() {
            self.opacity.clamp(MIN_GHOST_OPACITY, MAX_GHOST_OPACITY)
        } else {
            DEFAULT_GHOST_OPACITY
        }
    }

    pub fn is_track_visible(&self, track_id: TrackId, active_track_id: TrackId) -> bool {
        if !self.enabled || track_id == active_track_id {
            return false;
        }
        self.show_all_tracks || self.enabled_tracks.contains(&track_id)
    }

    pub fn toggle_track(
        &mut self,
        project: &Project,
        active_track_id: TrackId,
        target_track_id: TrackId,
    ) {
        if target_track_id == active_track_id {
            return;
        }
        if self.show_all_tracks {
            self.show_all_tracks = false;
            self.enabled_tracks = project
                .tracks
                .keys()
                .copied()
                .filter(|&tid| tid != active_track_id && tid != target_track_id)
                .collect();
            return;
        }
        if !self.enabled_tracks.remove(&target_track_id) {
            self.enabled_tracks.insert(target_track_id);
        }
    }

    pub fn set_all_tracks(&mut self, visible: bool) {
        if visible {
            self.enabled = true;
            self.show_all_tracks = true;
            self.enabled_tracks.clear();
        } else {
            self.show_all_tracks = false;
            self.enabled_tracks.clear();
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhostNoteItem {
    pub source_track_id: TrackId,
    pub source_clip_id: ClipId,
    pub note_id: NoteId,
    pub track_color_index: u8,
    pub local_start_tick: u64,
    pub duration_ticks: u64,
    pub pitch: u8,
    pub velocity: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GhostTrackSwitchTarget {
    pub track_id: TrackId,
    pub clip_id: ClipId,
    pub note_id: NoteId,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GhostOverlayGeometry {
    pub grid_x: f32,
    pub canvas_width: f32,
    pub grid_height: f32,
    pub row_height_px: f32,
    pub scroll_top_row: usize,
    pub is_dark: bool,
}

pub fn collect_cross_track_ghost_notes(
    project: &Project,
    active_track_id: TrackId,
    active_clip: &MidiClip,
    config: &GhostNotesConfig,
    vis_start_tick: u64,
    vis_end_tick: u64,
) -> Vec<GhostNoteItem> {
    if !config.enabled || vis_end_tick <= vis_start_tick {
        return Vec::new();
    }

    let clip_abs_start = active_clip.start.get();
    let clip_abs_end = clip_abs_start.saturating_add(active_clip.duration.get());
    let win_abs_start = clip_abs_start.saturating_add(vis_start_tick);
    let win_abs_end = clip_abs_start
        .saturating_add(vis_end_tick)
        .min(clip_abs_end);
    if win_abs_end <= win_abs_start {
        return Vec::new();
    }

    let mut ghosts = Vec::new();
    for (&track_id, track) in &project.tracks {
        if !config.is_track_visible(track_id, active_track_id) {
            continue;
        }
        for (&clip_id, other_clip) in &track.clips {
            let other_start = other_clip.start.get();
            let other_end = other_start.saturating_add(other_clip.duration.get());
            if other_end <= win_abs_start || other_start >= win_abs_end {
                continue;
            }
            for (&note_id, note) in &other_clip.notes {
                let abs_start = other_start.saturating_add(note.start_offset.get());
                let abs_end = abs_start.saturating_add(note.duration.get());
                if abs_end <= win_abs_start || abs_start >= win_abs_end {
                    continue;
                }
                let clamped_start = abs_start.max(clip_abs_start);
                let clamped_end = abs_end.min(clip_abs_end);
                if clamped_end <= clamped_start {
                    continue;
                }
                ghosts.push(GhostNoteItem {
                    source_track_id: track_id,
                    source_clip_id: clip_id,
                    note_id,
                    track_color_index: track.color_index,
                    local_start_tick: clamped_start.saturating_sub(clip_abs_start),
                    duration_ticks: clamped_end.saturating_sub(clamped_start),
                    pitch: note.pitch.get(),
                    velocity: note.velocity.get(),
                });
            }
        }
    }

    ghosts.sort_by_key(|g| {
        (
            g.local_start_tick,
            g.pitch,
            g.source_track_id.get(),
            g.note_id.get(),
        )
    });
    ghosts
}

fn ghost_note_rect(
    ghost: &GhostNoteItem,
    map: &ScaleFoldMap,
    view_state: &PianoRollViewState,
    geom: GhostOverlayGeometry,
) -> Option<Rect> {
    let row_h = geom.row_height_px.max(6.0);
    let ny = map.pitch_to_y(ghost.pitch, geom.scroll_top_row, row_h)? + 1.5;
    if ny + row_h < 0.0 || ny > geom.grid_height {
        return None;
    }
    let end_t = ghost.local_start_tick.saturating_add(ghost.duration_ticks);
    let x0 = (geom.grid_x + view_state.tick_to_x(ghost.local_start_tick)).max(geom.grid_x + 1.0);
    let x1 = (geom.grid_x + view_state.tick_to_x(end_t)).min(geom.canvas_width - 1.0);
    if x1 <= geom.grid_x + 1.0 || x0 >= geom.canvas_width - 1.0 {
        return None;
    }
    let width = (x1 - x0).max(4.0);
    let height = (row_h - 3.0).max(3.0).min((geom.grid_height - ny).max(0.0));
    if height < 2.0 {
        return None;
    }
    Some(Rect::new(x0, ny, width, height))
}

fn push_dashed_border(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    color: Draw2dColor,
    opacity: f32,
    max_primitives: usize,
) {
    let step = DASH_SEGMENT_PX + DASH_GAP_PX;
    let right = rect.origin.x + rect.width();
    let bottom = rect.origin.y + rect.height();
    let mut x = rect.origin.x;
    let mut dashes = 0usize;
    while x < right
        && dashes < MAX_DASHES_PER_EDGE
        && cmds.len().saturating_add(2) <= max_primitives
    {
        let seg_end = (x + DASH_SEGMENT_PX).min(right);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, rect.origin.y),
            end: Vec2::new(seg_end, rect.origin.y),
            color,
            width: 0.9,
            opacity,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, bottom),
            end: Vec2::new(seg_end, bottom),
            color,
            width: 0.9,
            opacity,
        });
        x += step;
        dashes += 1;
    }
}

#[allow(clippy::too_many_arguments)]
pub fn push_cross_track_ghost_draw_commands_for_theme(
    cmds: &mut Vec<Draw2dCommand>,
    ghosts: &[GhostNoteItem],
    map: &ScaleFoldMap,
    view_state: &PianoRollViewState,
    geom: GhostOverlayGeometry,
    config: &GhostNotesConfig,
    theme_id: DawThemeId,
    max_primitives: usize,
) -> usize {
    let tokens = StudioThemeTokens::for_theme(theme_id);
    push_cross_track_ghost_draw_commands_with_tokens(
        cmds,
        ghosts,
        map,
        view_state,
        geom,
        config,
        tokens,
        max_primitives,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn push_cross_track_ghost_draw_commands_with_tokens(
    cmds: &mut Vec<Draw2dCommand>,
    ghosts: &[GhostNoteItem],
    map: &ScaleFoldMap,
    view_state: &PianoRollViewState,
    geom: GhostOverlayGeometry,
    config: &GhostNotesConfig,
    tokens: &StudioThemeTokens,
    max_primitives: usize,
) -> usize {
    push_cross_track_ghost_draw_commands_inner(
        cmds,
        ghosts,
        map,
        view_state,
        geom,
        config,
        Some(tokens),
        max_primitives,
    )
}

pub fn push_cross_track_ghost_draw_commands(
    cmds: &mut Vec<Draw2dCommand>,
    ghosts: &[GhostNoteItem],
    map: &ScaleFoldMap,
    view_state: &PianoRollViewState,
    geom: GhostOverlayGeometry,
    config: &GhostNotesConfig,
    max_primitives: usize,
) -> usize {
    push_cross_track_ghost_draw_commands_inner(
        cmds,
        ghosts,
        map,
        view_state,
        geom,
        config,
        None,
        max_primitives,
    )
}

#[allow(clippy::too_many_arguments)]
fn push_cross_track_ghost_draw_commands_inner(
    cmds: &mut Vec<Draw2dCommand>,
    ghosts: &[GhostNoteItem],
    map: &ScaleFoldMap,
    view_state: &PianoRollViewState,
    geom: GhostOverlayGeometry,
    config: &GhostNotesConfig,
    tokens: Option<&StudioThemeTokens>,
    max_primitives: usize,
) -> usize {
    if !config.enabled || ghosts.is_empty() {
        return 0;
    }
    let budget = max_primitives.min(MAX_FRAME_PRIMITIVES_BUDGET);
    let fill_opacity = config.effective_opacity();
    let border_opacity = (fill_opacity + 0.18).min(0.75);
    let mut rendered = 0usize;

    for ghost in ghosts {
        if cmds.len() >= budget {
            break;
        }
        let Some(rect) = ghost_note_rect(ghost, map, view_state, geom) else {
            continue;
        };
        let (fill, stroke) = if let Some(t) = tokens {
            let swatch = t.track_swatch(ghost.track_color_index);
            (swatch.fill_draw2d(), swatch.accent_bar_draw2d())
        } else {
            (
                track_color_draw(ghost.track_color_index, geom.is_dark),
                track_accent_bar_draw(ghost.track_color_index, geom.is_dark),
            )
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [2.0; 4],
            fill,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: fill_opacity,
        });

        if rect.width() >= 10.0 && cmds.len().saturating_add(4) <= budget {
            push_dashed_border(cmds, rect, stroke, border_opacity, budget);
        }

        if config.show_beat_alignment_ticks && cmds.len() < budget {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(rect.origin.x, rect.origin.y),
                end: Vec2::new(rect.origin.x, rect.origin.y + rect.height()),
                color: stroke,
                width: 1.2,
                opacity: border_opacity,
            });
        }

        rendered += 1;
    }

    rendered
}

pub fn hit_test_ghost_note_for_double_click(
    ghosts: &[GhostNoteItem],
    map: &ScaleFoldMap,
    view_state: &PianoRollViewState,
    geom: GhostOverlayGeometry,
    config: &GhostNotesConfig,
    local_x: f32,
    local_y: f32,
) -> Option<GhostTrackSwitchTarget> {
    if !config.enabled || !config.allow_double_click_track_switch {
        return None;
    }
    for ghost in ghosts.iter().rev() {
        let Some(rect) = ghost_note_rect(ghost, map, view_state, geom) else {
            continue;
        };
        if local_x >= rect.origin.x
            && local_x <= rect.origin.x + rect.width()
            && local_y >= rect.origin.y
            && local_y <= rect.origin.y + rect.height()
        {
            return Some(GhostTrackSwitchTarget {
                track_id: ghost.source_track_id,
                clip_id: ghost.source_clip_id,
                note_id: ghost.note_id,
            });
        }
    }
    None
}
