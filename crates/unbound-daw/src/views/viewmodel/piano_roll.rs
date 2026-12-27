use std::collections::BTreeSet;

use unbound_daw_core::id::{ClipId, NoteId, TrackId};
use unbound_daw_core::model::MidiClip;

use crate::views::viewmodel::{
    DEFAULT_PIANO_ROW_HEIGHT_PX, DEFAULT_VELOCITY_LANE_HEIGHT_PX, QuantizeGrid, WorkspaceAction,
    apply_signed_delta,
};

pub const DEFAULT_PIANO_SCROLL_TOP_PITCH: u8 = 84;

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteUpdateSpec {
    pub note_id: NoteId,
    pub start_offset: Option<u64>,
    pub duration: Option<u64>,
    pub pitch: Option<u8>,
    pub velocity: Option<u8>,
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
            scroll_top_pitch: DEFAULT_PIANO_SCROLL_TOP_PITCH,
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

    pub fn center_on_clip_notes(&mut self, clip: &MidiClip, viewport_height_px: f32) {
        if clip.notes.is_empty() {
            self.scroll_top_pitch = self.scroll_top_pitch.clamp(24, 127);
            return;
        }
        let mut min_pitch = u8::MAX;
        let mut max_pitch = 0_u8;
        for note in clip.notes.values() {
            let p = note.pitch.get();
            min_pitch = min_pitch.min(p);
            max_pitch = max_pitch.max(p);
        }
        let centroid = (i32::from(min_pitch) + i32::from(max_pitch)) / 2;
        let h = viewport_height_px.max(120.0);
        let vel_h = self.velocity_lane_height_px.clamp(36.0, h * 0.35);
        let grid_h = (h - vel_h - 2.0).max(48.0);
        let row_h = self.row_height_px.max(6.0);
        let visible_rows = (grid_h / row_h).floor() as i32;
        let half_rows = (visible_rows / 2).max(1);
        let target_top = (centroid + half_rows).clamp(24, 127) as u8;
        self.scroll_top_pitch = target_top;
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
