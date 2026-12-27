use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use thiserror::Error;
use unbound_app::prelude::DirtyFlags;
use unbound_daw_core::bus::{Actor, Command, Transaction};
use unbound_daw_core::id::{ClipId, IdAllocator, NoteId, TrackId};
use unbound_daw_core::model::{
    GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use unbound_daw_core::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use unbound_daw_core::timebase::{PPQ, Tick, TickDuration, TickRange};
use unbound_daw_dsp::NODE_KIND_OUTPUT;
use unbound_ui::theme::Token;

use crate::bridge::{SynthParamKey, TransportState};
use crate::views::layout::BottomDrawerTab;

pub const TRACK_COLOR_COUNT: usize = 12;
pub const MAX_TRACK_COLOR_INDEX: u8 = 11;
pub const DEFAULT_PIXELS_PER_TICK: f32 = 0.06;
pub const MIN_PIXELS_PER_TICK: f32 = 0.01;
pub const MAX_PIXELS_PER_TICK: f32 = 0.5;
pub const DEFAULT_TRACK_HEIGHT_PX: f32 = 52.0;
pub const DEFAULT_PIANO_KEY_WIDTH_PX: f32 = 52.0;
pub const DEFAULT_PIANO_ROW_HEIGHT_PX: f32 = 14.0;
pub const DEFAULT_VELOCITY_LANE_HEIGHT_PX: f32 = 72.0;
pub const MAX_FRAME_PRIMITIVES_BUDGET: usize = 4096;

pub fn track_color_token(color_index: u8) -> Token {
    match usize::from(color_index) % TRACK_COLOR_COUNT {
        0 => Token::PRIMARY,
        1 => Token::ACCENT,
        2 => Token::SUCCESS,
        3 => Token::WARNING,
        4 => Token::ERROR,
        5 => Token::SECONDARY,
        6 => Token::PRIMARY_HOVER,
        7 => Token::ACCENT_SOFT,
        8 => Token::SUCCESS_SOFT,
        9 => Token::WARNING_SOFT,
        10 => Token::ERROR_SOFT,
        _ => Token::SECONDARY_SOFT,
    }
}

pub fn track_color_label(color_index: u8) -> &'static str {
    match usize::from(color_index) % TRACK_COLOR_COUNT {
        0 => "主色蓝",
        1 => "强调青",
        2 => "翠绿",
        3 => "琥珀",
        4 => "珊瑚红",
        5 => "次要紫",
        6 => "深钴蓝",
        7 => "柔青",
        8 => "柔绿",
        9 => "柔金",
        10 => "柔红",
        _ => "柔紫",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuantizeGrid {
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    EighthTriplet,
    SixteenthTriplet,
}

impl QuantizeGrid {
    pub const ALL: [Self; 6] = [
        Self::Quarter,
        Self::Eighth,
        Self::Sixteenth,
        Self::ThirtySecond,
        Self::EighthTriplet,
        Self::SixteenthTriplet,
    ];

    pub const fn ticks(self) -> u64 {
        match self {
            Self::Quarter => PPQ,
            Self::Eighth => PPQ / 2,
            Self::Sixteenth => PPQ / 4,
            Self::ThirtySecond => PPQ / 8,
            Self::EighthTriplet => PPQ / 3,
            Self::SixteenthTriplet => PPQ / 6,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Quarter => "1/4",
            Self::Eighth => "1/8",
            Self::Sixteenth => "1/16",
            Self::ThirtySecond => "1/32",
            Self::EighthTriplet => "1/8T",
            Self::SixteenthTriplet => "1/16T",
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::Quarter => 0,
            Self::Eighth => 1,
            Self::Sixteenth => 2,
            Self::ThirtySecond => 3,
            Self::EighthTriplet => 4,
            Self::SixteenthTriplet => 5,
        }
    }

    pub const fn from_index(index: usize) -> Self {
        match index {
            0 => Self::Quarter,
            1 => Self::Eighth,
            2 => Self::Sixteenth,
            3 => Self::ThirtySecond,
            4 => Self::EighthTriplet,
            _ => Self::SixteenthTriplet,
        }
    }

    pub const fn quantize_tick(self, tick: u64) -> u64 {
        let step = self.ticks();
        let half = step / 2;
        tick.saturating_add(half) / step * step
    }

    pub const fn quantize_duration(self, duration: u64) -> u64 {
        let step = self.ticks();
        let snapped = self.quantize_tick(duration);
        if snapped < step { step } else { snapped }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipDragMode {
    Move,
    ResizeLeft,
    ResizeRight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransientClipDrag {
    pub track_id: TrackId,
    pub clip_id: ClipId,
    pub mode: ClipDragMode,
    pub origin_start_tick: u64,
    pub origin_duration_ticks: u64,
    pub preview_start_tick: u64,
    pub preview_duration_ticks: u64,
    pub overlap_conflict: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransientLoopDrag {
    pub start_tick: u64,
    pub end_tick: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineViewState {
    pub pixels_per_tick: f32,
    pub track_height_px: f32,
    pub scroll_x_ticks: u64,
    pub scroll_y_px: f32,
    pub snap_enabled: bool,
    pub quantize_grid: QuantizeGrid,
    pub selected_track_id: Option<TrackId>,
    pub selected_clip_id: Option<ClipId>,
    pub drag_preview: Option<TransientClipDrag>,
    pub loop_drag_preview: Option<TransientLoopDrag>,
}

impl Default for TimelineViewState {
    fn default() -> Self {
        Self {
            pixels_per_tick: DEFAULT_PIXELS_PER_TICK,
            track_height_px: DEFAULT_TRACK_HEIGHT_PX,
            scroll_x_ticks: 0,
            scroll_y_px: 0.0,
            snap_enabled: true,
            quantize_grid: QuantizeGrid::Quarter,
            selected_track_id: None,
            selected_clip_id: None,
            drag_preview: None,
            loop_drag_preview: None,
        }
    }
}

impl TimelineViewState {
    pub fn tick_to_x(&self, tick: u64) -> f32 {
        (tick as f64 - self.scroll_x_ticks as f64) as f32 * self.pixels_per_tick
    }

    pub fn x_to_tick(&self, x: f32) -> u64 {
        let delta = (f64::from(x) / f64::from(self.pixels_per_tick)).round();
        let raw = self.scroll_x_ticks as f64 + delta;
        if raw <= 0.0 { 0 } else { raw as u64 }
    }

    pub fn visible_tick_range(&self, viewport_width: f32) -> (u64, u64) {
        let start = self.scroll_x_ticks;
        let span =
            (f64::from(viewport_width.max(1.0)) / f64::from(self.pixels_per_tick)).ceil() as u64;
        (start, start.saturating_add(span))
    }

    pub fn visible_track_range(&self, total_tracks: usize, viewport_height: f32) -> Range<usize> {
        if total_tracks == 0 || self.track_height_px <= 0.0 {
            return 0..0;
        }
        let first = (self.scroll_y_px.max(0.0) / self.track_height_px).floor() as usize;
        let count = (viewport_height.max(1.0) / self.track_height_px).ceil() as usize + 1;
        let start = first.min(total_tracks);
        let end = first.saturating_add(count).min(total_tracks);
        start..end
    }

    pub fn snap_tick(&self, tick: u64) -> u64 {
        if self.snap_enabled {
            self.quantize_grid.quantize_tick(tick)
        } else {
            tick
        }
    }

    pub fn zoom_by(&mut self, factor: f32) {
        if factor.is_finite() && factor > 0.0 {
            self.pixels_per_tick =
                (self.pixels_per_tick * factor).clamp(MIN_PIXELS_PER_TICK, MAX_PIXELS_PER_TICK);
        }
    }

    pub fn scroll_by(&mut self, delta_ticks: i64, delta_y_px: f32) {
        if delta_ticks < 0 {
            self.scroll_x_ticks = self
                .scroll_x_ticks
                .saturating_sub(delta_ticks.unsigned_abs());
        } else {
            self.scroll_x_ticks = self.scroll_x_ticks.saturating_add(delta_ticks as u64);
        }
        self.scroll_y_px = (self.scroll_y_px + delta_y_px).max(0.0);
    }

    pub fn begin_clip_drag(&mut self, track_id: TrackId, clip: &MidiClip, mode: ClipDragMode) {
        self.selected_track_id = Some(track_id);
        self.selected_clip_id = Some(clip.id);
        self.drag_preview = Some(TransientClipDrag {
            track_id,
            clip_id: clip.id,
            mode,
            origin_start_tick: clip.start.get(),
            origin_duration_ticks: clip.duration.get(),
            preview_start_tick: clip.start.get(),
            preview_duration_ticks: clip.duration.get(),
            overlap_conflict: false,
        });
    }

    pub fn update_clip_drag(&mut self, track: &Track, delta_ticks: i64) {
        let Some(mut drag) = self.drag_preview else {
            return;
        };
        let min_len = self.quantize_grid.ticks();
        match drag.mode {
            ClipDragMode::Move => {
                let raw_start = apply_signed_delta(drag.origin_start_tick, delta_ticks);
                drag.preview_start_tick = self.snap_tick(raw_start);
                drag.preview_duration_ticks = drag.origin_duration_ticks;
            }
            ClipDragMode::ResizeRight => {
                let raw_end = apply_signed_delta(
                    drag.origin_start_tick
                        .saturating_add(drag.origin_duration_ticks),
                    delta_ticks,
                );
                let snapped_end = self.snap_tick(raw_end);
                let new_dur = snapped_end
                    .saturating_sub(drag.origin_start_tick)
                    .max(min_len);
                drag.preview_start_tick = drag.origin_start_tick;
                drag.preview_duration_ticks = new_dur;
            }
            ClipDragMode::ResizeLeft => {
                let origin_end = drag
                    .origin_start_tick
                    .saturating_add(drag.origin_duration_ticks);
                let raw_start = apply_signed_delta(drag.origin_start_tick, delta_ticks);
                let max_start = origin_end.saturating_sub(min_len);
                let snapped_start = self.snap_tick(raw_start).min(max_start);
                drag.preview_start_tick = snapped_start;
                drag.preview_duration_ticks = origin_end.saturating_sub(snapped_start).max(min_len);
            }
        }
        drag.overlap_conflict = check_clip_overlap(
            track,
            Some(drag.clip_id),
            drag.preview_start_tick,
            drag.preview_duration_ticks,
        );
        self.drag_preview = Some(drag);
    }

    pub fn commit_clip_drag(&mut self) -> Option<WorkspaceAction> {
        let drag = self.drag_preview.take()?;
        if drag.overlap_conflict {
            return None;
        }
        if drag.preview_start_tick == drag.origin_start_tick
            && drag.preview_duration_ticks == drag.origin_duration_ticks
        {
            return None;
        }
        Some(WorkspaceAction::MoveMidiClip {
            track_id: drag.track_id,
            clip_id: drag.clip_id,
            start_tick: drag.preview_start_tick,
            duration_ticks: drag.preview_duration_ticks,
        })
    }

    pub fn cancel_clip_drag(&mut self) {
        self.drag_preview = None;
    }

    pub fn begin_loop_drag(&mut self, start_tick: u64, end_tick: u64) {
        let lo = start_tick.min(end_tick);
        let hi = start_tick.max(end_tick).max(lo.saturating_add(PPQ));
        self.loop_drag_preview = Some(TransientLoopDrag {
            start_tick: lo,
            end_tick: hi,
        });
    }

    pub fn update_loop_drag(&mut self, raw_start_tick: u64, raw_end_tick: u64) {
        let s = self.snap_tick(raw_start_tick);
        let e = self.snap_tick(raw_end_tick);
        let lo = s.min(e);
        let hi = s.max(e).max(lo.saturating_add(self.quantize_grid.ticks()));
        self.loop_drag_preview = Some(TransientLoopDrag {
            start_tick: lo,
            end_tick: hi,
        });
    }

    pub fn commit_loop_drag(&mut self, enabled: bool) -> Option<WorkspaceAction> {
        let preview = self.loop_drag_preview.take()?;
        if preview.end_tick <= preview.start_tick {
            return None;
        }
        Some(WorkspaceAction::SetLoopRegion {
            enabled,
            start_tick: Some(preview.start_tick),
            end_tick: Some(preview.end_tick),
        })
    }

    pub fn reconcile_after_track_removal(&mut self, remaining_track_ids: &[TrackId]) {
        if let Some(selected) = self.selected_track_id
            && !remaining_track_ids.contains(&selected)
        {
            self.selected_track_id = remaining_track_ids.first().copied();
            self.selected_clip_id = None;
        }
    }
}

pub fn check_clip_overlap(
    track: &Track,
    ignore_clip_id: Option<ClipId>,
    start_tick: u64,
    duration_ticks: u64,
) -> bool {
    let end_tick = start_tick.saturating_add(duration_ticks);
    for (&clip_id, clip) in &track.clips {
        if Some(clip_id) == ignore_clip_id {
            continue;
        }
        let other_start = clip.start.get();
        let other_end = other_start.saturating_add(clip.duration.get());
        if start_tick < other_end && other_start < end_tick {
            return true;
        }
    }
    false
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteDragMode {
    Move,
    ResizeRight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransientNoteDrag {
    pub mode: NoteDragMode,
    pub delta_tick: i64,
    pub delta_pitch: i16,
    pub duration_delta_tick: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarqueeSelection {
    pub start_tick: u64,
    pub end_tick: u64,
    pub min_pitch: u8,
    pub max_pitch: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PianoRollViewState {
    pub pixels_per_tick: f32,
    pub row_height_px: f32,
    pub scroll_x_ticks: u64,
    pub scroll_top_pitch: u8,
    pub snap_enabled: bool,
    pub quantize_grid: QuantizeGrid,
    pub default_velocity: u8,
    pub velocity_lane_height_px: f32,
    pub selected_notes: BTreeSet<NoteId>,
    pub note_drag: Option<TransientNoteDrag>,
    pub marquee: Option<MarqueeSelection>,
}

impl Default for PianoRollViewState {
    fn default() -> Self {
        Self {
            pixels_per_tick: 0.12,
            row_height_px: DEFAULT_PIANO_ROW_HEIGHT_PX,
            scroll_x_ticks: 0,
            scroll_top_pitch: 84,
            snap_enabled: true,
            quantize_grid: QuantizeGrid::Sixteenth,
            default_velocity: 100,
            velocity_lane_height_px: DEFAULT_VELOCITY_LANE_HEIGHT_PX,
            selected_notes: BTreeSet::new(),
            note_drag: None,
            marquee: None,
        }
    }
}

impl PianoRollViewState {
    pub fn tick_to_x(&self, tick: u64) -> f32 {
        (tick as f64 - self.scroll_x_ticks as f64) as f32 * self.pixels_per_tick
    }

    pub fn x_to_tick(&self, x: f32) -> u64 {
        let delta = (f64::from(x) / f64::from(self.pixels_per_tick)).round();
        let raw = self.scroll_x_ticks as f64 + delta;
        if raw <= 0.0 { 0 } else { raw as u64 }
    }

    pub fn pitch_to_y(&self, pitch: u8) -> f32 {
        (i32::from(self.scroll_top_pitch) - i32::from(pitch)) as f32 * self.row_height_px
    }

    pub fn y_to_pitch(&self, y: f32) -> u8 {
        let rows = (y / self.row_height_px).floor() as i32;
        (i32::from(self.scroll_top_pitch) - rows).clamp(0, 127) as u8
    }

    pub fn visible_tick_range(&self, grid_width: f32) -> (u64, u64) {
        let start = self.scroll_x_ticks;
        let span = (f64::from(grid_width.max(1.0)) / f64::from(self.pixels_per_tick)).ceil() as u64;
        (start, start.saturating_add(span))
    }

    pub fn visible_pitch_range(&self, grid_height: f32) -> (u8, u8) {
        let visible_rows = (grid_height.max(1.0) / self.row_height_px).ceil() as i32 + 1;
        let high = self.scroll_top_pitch.min(127);
        let low = (i32::from(high) - visible_rows).clamp(0, 127) as u8;
        (low, high)
    }

    pub fn snap_tick(&self, tick: u64) -> u64 {
        if self.snap_enabled {
            self.quantize_grid.quantize_tick(tick)
        } else {
            tick
        }
    }

    pub fn select_in_marquee(&mut self, clip: &MidiClip, marquee: MarqueeSelection) {
        self.selected_notes.clear();
        let lo_t = marquee.start_tick.min(marquee.end_tick);
        let hi_t = marquee.start_tick.max(marquee.end_tick);
        let lo_p = marquee.min_pitch.min(marquee.max_pitch);
        let hi_p = marquee.min_pitch.max(marquee.max_pitch);

        for (&note_id, note) in &clip.notes {
            let note_start = note.start_offset.get();
            let note_end = note_start.saturating_add(note.duration.get());
            let pitch = note.pitch.get();
            if note_start <= hi_t && note_end >= lo_t && pitch >= lo_p && pitch <= hi_p {
                self.selected_notes.insert(note_id);
            }
        }
        self.marquee = None;
    }

    pub fn begin_note_drag(&mut self, mode: NoteDragMode) {
        self.note_drag = Some(TransientNoteDrag {
            mode,
            delta_tick: 0,
            delta_pitch: 0,
            duration_delta_tick: 0,
        });
    }

    pub fn update_note_drag(&mut self, delta_tick: i64, delta_pitch: i16) {
        let Some(mut drag) = self.note_drag else {
            return;
        };
        match drag.mode {
            NoteDragMode::Move => {
                drag.delta_tick = delta_tick;
                drag.delta_pitch = delta_pitch;
            }
            NoteDragMode::ResizeRight => {
                drag.duration_delta_tick = delta_tick;
            }
        }
        self.note_drag = Some(drag);
    }

    pub fn commit_note_drag(
        &mut self,
        track_id: TrackId,
        clip: &MidiClip,
    ) -> Option<WorkspaceAction> {
        let drag = self.note_drag.take()?;
        if self.selected_notes.is_empty() {
            return None;
        }
        let clip_dur = clip.duration.get();
        let min_dur = self.quantize_grid.ticks().min(clip_dur).max(1);
        let mut updates = Vec::new();

        for &note_id in &self.selected_notes {
            let Some(note) = clip.notes.get(&note_id) else {
                continue;
            };
            match drag.mode {
                NoteDragMode::Move => {
                    let raw_start = apply_signed_delta(note.start_offset.get(), drag.delta_tick);
                    let max_start = clip_dur.saturating_sub(note.duration.get());
                    let next_start = self.snap_tick(raw_start).min(max_start);
                    let next_pitch =
                        (i16::from(note.pitch.get()) + drag.delta_pitch).clamp(0, 127) as u8;
                    if next_start != note.start_offset.get() || next_pitch != note.pitch.get() {
                        updates.push(NoteUpdateSpec {
                            note_id,
                            start_offset: Some(next_start),
                            duration: None,
                            pitch: Some(next_pitch),
                            velocity: None,
                        });
                    }
                }
                NoteDragMode::ResizeRight => {
                    let raw_dur = apply_signed_delta(note.duration.get(), drag.duration_delta_tick);
                    let max_dur = clip_dur.saturating_sub(note.start_offset.get()).max(1);
                    let snapped = if self.snap_enabled {
                        self.quantize_grid.quantize_duration(raw_dur)
                    } else {
                        raw_dur
                    };
                    let next_dur = snapped.clamp(min_dur, max_dur);
                    if next_dur != note.duration.get() {
                        updates.push(NoteUpdateSpec {
                            note_id,
                            start_offset: None,
                            duration: Some(next_dur),
                            pitch: None,
                            velocity: None,
                        });
                    }
                }
            }
        }

        if updates.is_empty() {
            None
        } else {
            Some(WorkspaceAction::BatchUpdateMidiNotes {
                track_id,
                clip_id: clip.id,
                updates,
            })
        }
    }

    pub fn build_quantize_action(
        &self,
        track_id: TrackId,
        clip: &MidiClip,
    ) -> Option<WorkspaceAction> {
        let clip_dur = clip.duration.get();
        let target_ids: Vec<NoteId> = if self.selected_notes.is_empty() {
            clip.notes.keys().copied().collect()
        } else {
            self.selected_notes.iter().copied().collect()
        };

        let mut updates = Vec::new();
        for note_id in target_ids {
            let Some(note) = clip.notes.get(&note_id) else {
                continue;
            };
            let q_dur = self
                .quantize_grid
                .quantize_duration(note.duration.get())
                .min(clip_dur)
                .max(1);
            let max_start = clip_dur.saturating_sub(q_dur);
            let q_start = self
                .quantize_grid
                .quantize_tick(note.start_offset.get())
                .min(max_start);
            if q_start != note.start_offset.get() || q_dur != note.duration.get() {
                updates.push(NoteUpdateSpec {
                    note_id,
                    start_offset: Some(q_start),
                    duration: Some(q_dur),
                    pitch: None,
                    velocity: None,
                });
            }
        }

        if updates.is_empty() {
            None
        } else {
            Some(WorkspaceAction::BatchUpdateMidiNotes {
                track_id,
                clip_id: clip.id,
                updates,
            })
        }
    }

    pub fn build_velocity_ramp_action(
        &self,
        track_id: TrackId,
        clip: &MidiClip,
        start_tick: u64,
        end_tick: u64,
        start_velocity: u8,
        end_velocity: u8,
    ) -> Option<WorkspaceAction> {
        let lo_t = start_tick.min(end_tick);
        let hi_t = start_tick.max(end_tick);
        let v_start = start_velocity.clamp(1, 127);
        let v_end = end_velocity.clamp(1, 127);

        let mut updates = Vec::new();
        for (&note_id, note) in &clip.notes {
            if !self.selected_notes.is_empty() && !self.selected_notes.contains(&note_id) {
                continue;
            }
            let t = note.start_offset.get();
            if t < lo_t || t > hi_t {
                continue;
            }
            let ratio = if hi_t == lo_t {
                1.0
            } else {
                (t - lo_t) as f32 / (hi_t - lo_t) as f32
            };
            let vel = (f32::from(v_start) + (f32::from(v_end) - f32::from(v_start)) * ratio)
                .round()
                .clamp(1.0, 127.0) as u8;
            if vel != note.velocity.get() {
                updates.push(NoteUpdateSpec {
                    note_id,
                    start_offset: None,
                    duration: None,
                    pitch: None,
                    velocity: Some(vel),
                });
            }
        }

        if updates.is_empty() {
            None
        } else {
            Some(WorkspaceAction::BatchUpdateMidiNotes {
                track_id,
                clip_id: clip.id,
                updates,
            })
        }
    }

    pub fn build_delete_selected_action(
        &self,
        track_id: TrackId,
        clip_id: ClipId,
    ) -> Option<WorkspaceAction> {
        if self.selected_notes.is_empty() {
            return None;
        }
        Some(WorkspaceAction::RemoveMidiNotes {
            track_id,
            clip_id,
            note_ids: self.selected_notes.iter().copied().collect(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteUpdateSpec {
    pub note_id: NoteId,
    pub start_offset: Option<u64>,
    pub duration: Option<u64>,
    pub pitch: Option<u8>,
    pub velocity: Option<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum WorkspaceAction {
    AddTrack {
        name: String,
        color_index: u8,
    },
    RemoveTrack {
        track_id: TrackId,
    },
    SelectTrack {
        track_id: TrackId,
    },
    SetTrackColor {
        track_id: TrackId,
        color_index: u8,
    },
    SetTrackGainDb {
        track_id: TrackId,
        gain_db: f64,
    },
    SetTrackPan {
        track_id: TrackId,
        pan: f64,
    },
    ToggleTrackMute {
        track_id: TrackId,
    },
    ToggleTrackSolo {
        track_id: TrackId,
    },
    SeekTick(u64),
    SetLoopRegion {
        enabled: bool,
        start_tick: Option<u64>,
        end_tick: Option<u64>,
    },
    SelectClip {
        track_id: TrackId,
        clip_id: ClipId,
    },
    AddMidiClip {
        track_id: TrackId,
        name: String,
        start_tick: u64,
        duration_ticks: u64,
    },
    MoveMidiClip {
        track_id: TrackId,
        clip_id: ClipId,
        start_tick: u64,
        duration_ticks: u64,
    },
    RenameMidiClip {
        track_id: TrackId,
        clip_id: ClipId,
        name: String,
    },
    SplitMidiClip {
        track_id: TrackId,
        clip_id: ClipId,
        split_tick: u64,
    },
    DuplicateMidiClip {
        track_id: TrackId,
        source_clip_id: ClipId,
        target_start_tick: u64,
    },
    RemoveMidiClip {
        track_id: TrackId,
        clip_id: ClipId,
    },
    AddMidiNote {
        track_id: TrackId,
        clip_id: ClipId,
        start_offset: u64,
        duration: u64,
        pitch: u8,
        velocity: u8,
    },
    BatchUpdateMidiNotes {
        track_id: TrackId,
        clip_id: ClipId,
        updates: Vec<NoteUpdateSpec>,
    },
    RemoveMidiNotes {
        track_id: TrackId,
        clip_id: ClipId,
        note_ids: Vec<NoteId>,
    },
    LiveNoteOn {
        track_id: TrackId,
        pitch: u8,
        velocity: u8,
    },
    LiveNoteOff {
        track_id: TrackId,
        pitch: u8,
    },
    SetSynthParamFine {
        key: SynthParamKey,
        value: f32,
    },
    ResetSynthParam {
        key: SynthParamKey,
    },
    SetBottomDrawerTab(BottomDrawerTab),
    ToggleBottomDrawer,
    SetBottomDrawerHeight(f32),
    ToggleRightInspector,
    SetTimelineQuantize(QuantizeGrid),
    SetPianoRollQuantize(QuantizeGrid),
    OpenCollabDiff,
    ToggleCollabAbPreview,
    RollbackLastCollab,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ViewModelError {
    #[error("音轨不存在")]
    TrackNotFound,
    #[error("片段不存在")]
    ClipNotFound,
    #[error("音符不存在")]
    NoteNotFound,
    #[error("名称不能为空")]
    EmptyName,
    #[error("区间参数无效")]
    InvalidRange,
    #[error("片段区间与同轨其他片段重叠")]
    ClipOverlap,
    #[error("音符参数无效")]
    InvalidNoteParam,
    #[error("轨道参数无效")]
    InvalidTrackParam,
    #[error("标识分配溢出")]
    IdOverflow,
}

fn make_transaction(
    alloc: &mut IdAllocator,
    actor: Actor,
    label: &str,
    commands: Vec<Command>,
) -> Result<Transaction, ViewModelError> {
    let id = alloc
        .allocate_transaction()
        .map_err(|_| ViewModelError::IdOverflow)?;
    let label = NonEmptyString::new(label).map_err(|_| ViewModelError::EmptyName)?;
    Ok(Transaction {
        id,
        actor,
        label,
        commands,
    })
}

fn build_minimal_output_patch(alloc: &mut IdAllocator) -> Result<PatchGraph, ViewModelError> {
    let out_id = alloc
        .allocate_patch_node()
        .map_err(|_| ViewModelError::IdOverflow)?;
    let kind = NodeKindId::new(NODE_KIND_OUTPUT).map_err(|_| ViewModelError::InvalidTrackParam)?;
    Ok(PatchGraph::new(PatchNode {
        id: out_id,
        kind,
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    }))
}

pub fn compile_workspace_action(
    project: &Project,
    action: &WorkspaceAction,
    actor: Actor,
) -> Result<Option<Transaction>, ViewModelError> {
    let mut alloc = project.id_allocator.clone();

    match action {
        WorkspaceAction::AddTrack { name, color_index } => {
            let track_name =
                NonEmptyString::new(name.clone()).map_err(|_| ViewModelError::EmptyName)?;
            let track_id = alloc
                .allocate_track()
                .map_err(|_| ViewModelError::IdOverflow)?;
            let gain_db = GainDb::new(0.0).map_err(|_| ViewModelError::InvalidTrackParam)?;
            let pan = Pan::new(0.0).map_err(|_| ViewModelError::InvalidTrackParam)?;
            let patch = build_minimal_output_patch(&mut alloc)?;
            let mut commands = vec![Command::AddTrack {
                track_id,
                name: track_name,
                gain_db,
                pan,
                patch,
            }];
            let clamped_color = (*color_index).min(MAX_TRACK_COLOR_INDEX);
            if clamped_color != 0 {
                commands.push(Command::SetTrackColor {
                    track_id,
                    color_index: clamped_color,
                });
            }
            make_transaction(&mut alloc, actor, "新增音轨", commands).map(Some)
        }
        WorkspaceAction::RemoveTrack { track_id } => {
            if !project.tracks.contains_key(track_id) {
                return Err(ViewModelError::TrackNotFound);
            }
            make_transaction(
                &mut alloc,
                actor,
                "删除音轨",
                vec![Command::RemoveTrack {
                    track_id: *track_id,
                }],
            )
            .map(Some)
        }
        WorkspaceAction::SetTrackColor {
            track_id,
            color_index,
        } => {
            if !project.tracks.contains_key(track_id) {
                return Err(ViewModelError::TrackNotFound);
            }
            make_transaction(
                &mut alloc,
                actor,
                "修改轨色",
                vec![Command::SetTrackColor {
                    track_id: *track_id,
                    color_index: (*color_index).min(MAX_TRACK_COLOR_INDEX),
                }],
            )
            .map(Some)
        }
        WorkspaceAction::SetTrackGainDb { track_id, gain_db } => {
            if !project.tracks.contains_key(track_id) {
                return Err(ViewModelError::TrackNotFound);
            }
            let gain = GainDb::new(*gain_db).map_err(|_| ViewModelError::InvalidTrackParam)?;
            make_transaction(
                &mut alloc,
                actor,
                "调节轨道音量",
                vec![Command::SetTrackParams {
                    track_id: *track_id,
                    name: None,
                    mute: None,
                    solo: None,
                    gain_db: Some(gain),
                    pan: None,
                }],
            )
            .map(Some)
        }
        WorkspaceAction::SetTrackPan { track_id, pan } => {
            if !project.tracks.contains_key(track_id) {
                return Err(ViewModelError::TrackNotFound);
            }
            let clamped = Pan::new(*pan).map_err(|_| ViewModelError::InvalidTrackParam)?;
            make_transaction(
                &mut alloc,
                actor,
                "调节轨道声像",
                vec![Command::SetTrackParams {
                    track_id: *track_id,
                    name: None,
                    mute: None,
                    solo: None,
                    gain_db: None,
                    pan: Some(clamped),
                }],
            )
            .map(Some)
        }
        WorkspaceAction::ToggleTrackMute { track_id } => {
            let track = project
                .tracks
                .get(track_id)
                .ok_or(ViewModelError::TrackNotFound)?;
            make_transaction(
                &mut alloc,
                actor,
                "切换静音",
                vec![Command::SetTrackParams {
                    track_id: *track_id,
                    name: None,
                    mute: Some(!track.mute),
                    solo: None,
                    gain_db: None,
                    pan: None,
                }],
            )
            .map(Some)
        }
        WorkspaceAction::ToggleTrackSolo { track_id } => {
            let track = project
                .tracks
                .get(track_id)
                .ok_or(ViewModelError::TrackNotFound)?;
            make_transaction(
                &mut alloc,
                actor,
                "切换独奏",
                vec![Command::SetTrackParams {
                    track_id: *track_id,
                    name: None,
                    mute: None,
                    solo: Some(!track.solo),
                    gain_db: None,
                    pan: None,
                }],
            )
            .map(Some)
        }
        WorkspaceAction::SetLoopRegion {
            enabled,
            start_tick,
            end_tick,
        } => {
            let range = match (start_tick, end_tick) {
                (Some(s), Some(e)) => {
                    let r = TickRange::new(Tick::new(*s), Tick::new(*e))
                        .map_err(|_| ViewModelError::InvalidRange)?;
                    Some(r)
                }
                (None, None) => None,
                _ => return Err(ViewModelError::InvalidRange),
            };
            make_transaction(
                &mut alloc,
                actor,
                "设置循环区间",
                vec![Command::SetLoopRegion {
                    enabled: *enabled,
                    range,
                }],
            )
            .map(Some)
        }
        WorkspaceAction::AddMidiClip {
            track_id,
            name,
            start_tick,
            duration_ticks,
        } => {
            let track = project
                .tracks
                .get(track_id)
                .ok_or(ViewModelError::TrackNotFound)?;
            if check_clip_overlap(track, None, *start_tick, *duration_ticks) {
                return Err(ViewModelError::ClipOverlap);
            }
            let clip_name =
                NonEmptyString::new(name.clone()).map_err(|_| ViewModelError::EmptyName)?;
            let duration =
                TickDuration::new(*duration_ticks).map_err(|_| ViewModelError::InvalidRange)?;
            let clip_id = alloc
                .allocate_clip()
                .map_err(|_| ViewModelError::IdOverflow)?;
            make_transaction(
                &mut alloc,
                actor,
                "新建片段",
                vec![Command::AddMidiClip {
                    track_id: *track_id,
                    clip_id,
                    name: clip_name,
                    start: Tick::new(*start_tick),
                    duration,
                }],
            )
            .map(Some)
        }
        WorkspaceAction::MoveMidiClip {
            track_id,
            clip_id,
            start_tick,
            duration_ticks,
        } => {
            let track = project
                .tracks
                .get(track_id)
                .ok_or(ViewModelError::TrackNotFound)?;
            if !track.clips.contains_key(clip_id) {
                return Err(ViewModelError::ClipNotFound);
            }
            if check_clip_overlap(track, Some(*clip_id), *start_tick, *duration_ticks) {
                return Err(ViewModelError::ClipOverlap);
            }
            let duration =
                TickDuration::new(*duration_ticks).map_err(|_| ViewModelError::InvalidRange)?;
            make_transaction(
                &mut alloc,
                actor,
                "移动片段",
                vec![Command::MoveMidiClip {
                    track_id: *track_id,
                    clip_id: *clip_id,
                    start: Tick::new(*start_tick),
                    duration,
                }],
            )
            .map(Some)
        }
        WorkspaceAction::RenameMidiClip {
            track_id,
            clip_id,
            name,
        } => {
            let track = project
                .tracks
                .get(track_id)
                .ok_or(ViewModelError::TrackNotFound)?;
            if !track.clips.contains_key(clip_id) {
                return Err(ViewModelError::ClipNotFound);
            }
            let clip_name =
                NonEmptyString::new(name.clone()).map_err(|_| ViewModelError::EmptyName)?;
            make_transaction(
                &mut alloc,
                actor,
                "重命名片段",
                vec![Command::RenameMidiClip {
                    track_id: *track_id,
                    clip_id: *clip_id,
                    name: clip_name,
                }],
            )
            .map(Some)
        }
        WorkspaceAction::SplitMidiClip {
            track_id,
            clip_id,
            split_tick,
        } => {
            let track = project
                .tracks
                .get(track_id)
                .ok_or(ViewModelError::TrackNotFound)?;
            let clip = track
                .clips
                .get(clip_id)
                .ok_or(ViewModelError::ClipNotFound)?;
            let clip_start = clip.start.get();
            let clip_end = clip_start.saturating_add(clip.duration.get());
            if *split_tick <= clip_start || *split_tick >= clip_end {
                return Err(ViewModelError::InvalidRange);
            }
            let local_split = *split_tick - clip_start;
            let right_clip_id = alloc
                .allocate_clip()
                .map_err(|_| ViewModelError::IdOverflow)?;
            let mut split_note_ids = BTreeMap::new();
            for (&note_id, note) in &clip.notes {
                let ns = note.start_offset.get();
                let ne = ns.saturating_add(note.duration.get());
                if ns < local_split && ne > local_split {
                    let right_note = alloc
                        .allocate_note()
                        .map_err(|_| ViewModelError::IdOverflow)?;
                    split_note_ids.insert(note_id, right_note);
                }
            }
            make_transaction(
                &mut alloc,
                actor,
                "切分片段",
                vec![Command::SplitMidiClip {
                    track_id: *track_id,
                    clip_id: *clip_id,
                    split_tick: Tick::new(*split_tick),
                    right_clip_id,
                    split_note_ids,
                }],
            )
            .map(Some)
        }
        WorkspaceAction::DuplicateMidiClip {
            track_id,
            source_clip_id,
            target_start_tick,
        } => {
            let track = project
                .tracks
                .get(track_id)
                .ok_or(ViewModelError::TrackNotFound)?;
            let source = track
                .clips
                .get(source_clip_id)
                .ok_or(ViewModelError::ClipNotFound)?;
            if check_clip_overlap(track, None, *target_start_tick, source.duration.get()) {
                return Err(ViewModelError::ClipOverlap);
            }
            let new_clip_id = alloc
                .allocate_clip()
                .map_err(|_| ViewModelError::IdOverflow)?;
            let mut note_id_map = BTreeMap::new();
            for &note_id in source.notes.keys() {
                let cloned_id = alloc
                    .allocate_note()
                    .map_err(|_| ViewModelError::IdOverflow)?;
                note_id_map.insert(note_id, cloned_id);
            }
            make_transaction(
                &mut alloc,
                actor,
                "复制片段",
                vec![Command::DuplicateMidiClip {
                    track_id: *track_id,
                    source_clip_id: *source_clip_id,
                    new_clip_id,
                    target_start: Tick::new(*target_start_tick),
                    note_id_map,
                }],
            )
            .map(Some)
        }
        WorkspaceAction::RemoveMidiClip { track_id, clip_id } => {
            let track = project
                .tracks
                .get(track_id)
                .ok_or(ViewModelError::TrackNotFound)?;
            if !track.clips.contains_key(clip_id) {
                return Err(ViewModelError::ClipNotFound);
            }
            make_transaction(
                &mut alloc,
                actor,
                "删除片段",
                vec![Command::RemoveMidiClip {
                    track_id: *track_id,
                    clip_id: *clip_id,
                }],
            )
            .map(Some)
        }
        WorkspaceAction::AddMidiNote {
            track_id,
            clip_id,
            start_offset,
            duration,
            pitch,
            velocity,
        } => {
            let track = project
                .tracks
                .get(track_id)
                .ok_or(ViewModelError::TrackNotFound)?;
            if !track.clips.contains_key(clip_id) {
                return Err(ViewModelError::ClipNotFound);
            }
            let note_id = alloc
                .allocate_note()
                .map_err(|_| ViewModelError::IdOverflow)?;
            let note = MidiNote {
                id: note_id,
                start_offset: Tick::new(*start_offset),
                duration: TickDuration::new(*duration).map_err(|_| ViewModelError::InvalidRange)?,
                pitch: MidiPitch::new(*pitch).map_err(|_| ViewModelError::InvalidNoteParam)?,
                velocity: MidiVelocity::new(*velocity)
                    .map_err(|_| ViewModelError::InvalidNoteParam)?,
                extra_fields: BTreeMap::new(),
            };
            make_transaction(
                &mut alloc,
                actor,
                "绘制音符",
                vec![Command::AddMidiNote {
                    track_id: *track_id,
                    clip_id: *clip_id,
                    note,
                }],
            )
            .map(Some)
        }
        WorkspaceAction::BatchUpdateMidiNotes {
            track_id,
            clip_id,
            updates,
        } => {
            let track = project
                .tracks
                .get(track_id)
                .ok_or(ViewModelError::TrackNotFound)?;
            let clip = track
                .clips
                .get(clip_id)
                .ok_or(ViewModelError::ClipNotFound)?;
            if updates.is_empty() {
                return Ok(None);
            }
            let mut commands = Vec::with_capacity(updates.len());
            for spec in updates {
                let mut updated = clip
                    .notes
                    .get(&spec.note_id)
                    .cloned()
                    .ok_or(ViewModelError::NoteNotFound)?;
                if let Some(s) = spec.start_offset {
                    updated.start_offset = Tick::new(s);
                }
                if let Some(d) = spec.duration {
                    updated.duration =
                        TickDuration::new(d).map_err(|_| ViewModelError::InvalidRange)?;
                }
                if let Some(p) = spec.pitch {
                    updated.pitch =
                        MidiPitch::new(p).map_err(|_| ViewModelError::InvalidNoteParam)?;
                }
                if let Some(v) = spec.velocity {
                    updated.velocity =
                        MidiVelocity::new(v).map_err(|_| ViewModelError::InvalidNoteParam)?;
                }
                commands.push(Command::UpdateMidiNote {
                    track_id: *track_id,
                    clip_id: *clip_id,
                    note: updated,
                });
            }
            make_transaction(&mut alloc, actor, "编辑音符", commands).map(Some)
        }
        WorkspaceAction::RemoveMidiNotes {
            track_id,
            clip_id,
            note_ids,
        } => {
            let track = project
                .tracks
                .get(track_id)
                .ok_or(ViewModelError::TrackNotFound)?;
            if !track.clips.contains_key(clip_id) {
                return Err(ViewModelError::ClipNotFound);
            }
            if note_ids.is_empty() {
                return Ok(None);
            }
            let commands = note_ids
                .iter()
                .map(|&note_id| Command::RemoveMidiNote {
                    track_id: *track_id,
                    clip_id: *clip_id,
                    note_id,
                })
                .collect();
            make_transaction(&mut alloc, actor, "删除音符", commands).map(Some)
        }
        WorkspaceAction::SelectTrack { .. }
        | WorkspaceAction::SeekTick(_)
        | WorkspaceAction::SelectClip { .. }
        | WorkspaceAction::LiveNoteOn { .. }
        | WorkspaceAction::LiveNoteOff { .. }
        | WorkspaceAction::SetSynthParamFine { .. }
        | WorkspaceAction::ResetSynthParam { .. }
        | WorkspaceAction::SetBottomDrawerTab(_)
        | WorkspaceAction::ToggleBottomDrawer
        | WorkspaceAction::SetBottomDrawerHeight(_)
        | WorkspaceAction::ToggleRightInspector
        | WorkspaceAction::SetTimelineQuantize(_)
        | WorkspaceAction::SetPianoRollQuantize(_)
        | WorkspaceAction::OpenCollabDiff
        | WorkspaceAction::ToggleCollabAbPreview
        | WorkspaceAction::RollbackLastCollab => Ok(None),
    }
}

#[derive(Debug, Clone, Default)]
pub struct FrameInvalidationTracker {
    last_playhead_tick: u64,
    last_was_active: bool,
    layout_generation: u64,
}

impl FrameInvalidationTracker {
    pub fn evaluate_tick(
        &mut self,
        transport: TransportState,
        playhead_tick: u64,
        meters_active: bool,
    ) -> DirtyFlags {
        let is_playing = transport == TransportState::Playing;
        let playhead_moved = playhead_tick != self.last_playhead_tick;
        let is_active = is_playing || meters_active || playhead_moved;
        let needs_paint = is_active || self.last_was_active;

        self.last_playhead_tick = playhead_tick;
        self.last_was_active = is_active;

        if needs_paint {
            DirtyFlags::PAINT
        } else {
            DirtyFlags::NONE
        }
    }

    pub fn notify_layout_change(&mut self) -> DirtyFlags {
        self.layout_generation = self.layout_generation.saturating_add(1);
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }

    pub fn layout_generation(&self) -> u64 {
        self.layout_generation
    }
}

fn apply_signed_delta(base: u64, delta: i64) -> u64 {
    if delta < 0 {
        base.saturating_sub(delta.unsigned_abs())
    } else {
        base.saturating_add(delta as u64)
    }
}
