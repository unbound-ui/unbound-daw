use unbound_daw_core::id::NoteId;
use unbound_daw_core::model::MidiClip;

use crate::views::piano_roll::NOTE_RESIZE_HANDLE_PX;
use crate::views::viewmodel::{DEFAULT_PIANO_KEY_WIDTH_PX, NoteDragMode, PianoRollViewState};

pub fn hit_test_piano_key(
    view_state: &PianoRollViewState,
    pointer_x: f32,
    pointer_y: f32,
    canvas_height: f32,
) -> Option<u8> {
    let vel_h = view_state
        .velocity_lane_height_px
        .clamp(36.0, canvas_height * 0.35);
    let grid_h = (canvas_height - vel_h - 2.0).max(48.0);
    if pointer_x < 0.0
        || pointer_x > DEFAULT_PIANO_KEY_WIDTH_PX
        || pointer_y < 0.0
        || pointer_y > grid_h
    {
        return None;
    }
    Some(view_state.y_to_pitch(pointer_y))
}

pub fn hit_test_piano_note(
    clip: &MidiClip,
    view_state: &PianoRollViewState,
    pointer_x: f32,
    pointer_y: f32,
) -> Option<(NoteId, NoteDragMode)> {
    if pointer_x < DEFAULT_PIANO_KEY_WIDTH_PX {
        return None;
    }
    let grid_x = DEFAULT_PIANO_KEY_WIDTH_PX;
    let row_h = view_state.row_height_px.max(6.0);
    for (&note_id, note) in &clip.notes {
        let nx0 = grid_x + view_state.tick_to_x(note.start_offset.get());
        let nx1 = grid_x
            + view_state.tick_to_x(note.start_offset.get().saturating_add(note.duration.get()));
        let ny0 = view_state.pitch_to_y(note.pitch.get());
        let ny1 = ny0 + row_h;
        if pointer_x >= nx0 && pointer_x <= nx1 && pointer_y >= ny0 && pointer_y <= ny1 {
            let mode = if (nx1 - nx0) >= NOTE_RESIZE_HANDLE_PX * 2.5
                && (nx1 - pointer_x) <= NOTE_RESIZE_HANDLE_PX
            {
                NoteDragMode::ResizeRight
            } else {
                NoteDragMode::Move
            };
            return Some((note_id, mode));
        }
    }
    None
}
