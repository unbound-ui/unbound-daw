use std::collections::BTreeMap;

use unbound_daw_core::id::{ClipId, NoteId};
use unbound_daw_core::model::{MidiClip, MidiNote, MidiPitch, MidiVelocity};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{Tick, TickDuration};

use super::config::{
    AudioToMidiConfig, AudioToMidiError, AudioToMidiPreview, PreviewNoteSummary, QuantizeGrid,
    RawNoteEvent,
};

pub fn quantize_tick(tick: u64, grid: QuantizeGrid, strength: f64) -> u64 {
    let Some(grid_ticks) = grid.grid_ticks() else {
        return tick;
    };
    let clamped_strength = if strength.is_finite() {
        strength.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if clamped_strength <= 0.0 || grid_ticks == 0 {
        return tick;
    }
    let tick_u128 = u128::from(tick);
    let grid_u128 = u128::from(grid_ticks);
    let nearest_u128 = ((tick_u128 + grid_u128 / 2) / grid_u128) * grid_u128;
    let nearest = u64::try_from(nearest_u128).unwrap_or(u64::MAX);
    let delta = (nearest as f64) - (tick as f64);
    let shifted = (tick as f64) + clamped_strength * delta;
    if !shifted.is_finite() || shifted <= 0.0 {
        0
    } else if shifted >= (u64::MAX as f64) {
        u64::MAX
    } else {
        shifted.round() as u64
    }
}

pub(crate) fn postprocess_notes(
    raw_notes: Vec<RawNoteEvent>,
    config: &AudioToMidiConfig,
) -> Vec<RawNoteEvent> {
    let mut processed: Vec<RawNoteEvent> = raw_notes
        .into_iter()
        .filter(|n| n.duration_ticks >= config.min_note_duration_ticks)
        .map(|mut n| {
            n.start_tick =
                quantize_tick(n.start_tick, config.quantize_grid, config.quantize_strength);
            n.pitch = n.pitch.min(127);
            n.velocity = n.velocity.clamp(1, 127);
            n
        })
        .collect();

    processed.sort_by(|a, b| {
        a.start_tick
            .cmp(&b.start_tick)
            .then_with(|| a.pitch.cmp(&b.pitch))
            .then_with(|| b.velocity.cmp(&a.velocity))
            .then_with(|| b.duration_ticks.cmp(&a.duration_ticks))
    });

    let mut resolved: Vec<RawNoteEvent> = Vec::with_capacity(processed.len());
    let mut last_by_pitch: BTreeMap<u8, usize> = BTreeMap::new();

    for note in processed {
        if let Some(&prev_idx) = last_by_pitch.get(&note.pitch) {
            let prev = &mut resolved[prev_idx];
            if prev.start_tick == note.start_tick {
                if note.velocity > prev.velocity
                    || (note.velocity == prev.velocity && note.duration_ticks > prev.duration_ticks)
                {
                    *prev = note;
                }
                continue;
            }
            let prev_end = prev.start_tick.saturating_add(prev.duration_ticks);
            if prev_end > note.start_tick {
                prev.duration_ticks = note.start_tick.saturating_sub(prev.start_tick).max(1);
            }
        }
        let next_idx = resolved.len();
        last_by_pitch.insert(note.pitch, next_idx);
        resolved.push(note);
    }

    resolved
}

pub(crate) fn build_midi_clip_and_preview(
    notes: &[RawNoteEvent],
    audio_total_ticks: u64,
    duration_seconds: f64,
    transient_count: usize,
    config: &AudioToMidiConfig,
) -> Result<(MidiClip, AudioToMidiPreview), AudioToMidiError> {
    let mut max_end_tick = audio_total_ticks.max(1);
    for n in notes {
        let end = n.start_tick.saturating_add(n.duration_ticks);
        if end > max_end_tick {
            max_end_tick = end;
        }
    }

    let mut clip_notes: BTreeMap<NoteId, MidiNote> = BTreeMap::new();
    let mut preview_notes: Vec<PreviewNoteSummary> = Vec::with_capacity(notes.len());
    let mut min_pitch: Option<u8> = None;
    let mut max_pitch: Option<u8> = None;

    for (idx, raw) in notes.iter().enumerate() {
        let note_id = NoteId::new((idx as u64) + 1);
        let pitch = MidiPitch::new(raw.pitch)?;
        let velocity = MidiVelocity::new(raw.velocity)?;
        let duration = TickDuration::new(raw.duration_ticks.max(1))?;
        let midi_note = MidiNote {
            id: note_id,
            start_offset: Tick::new(raw.start_tick),
            duration,
            pitch,
            velocity,
            extra_fields: BTreeMap::new(),
        };
        clip_notes.insert(note_id, midi_note);
        preview_notes.push(PreviewNoteSummary {
            start_tick: raw.start_tick,
            duration_ticks: duration.get(),
            pitch: raw.pitch,
            velocity: raw.velocity,
        });
        min_pitch = Some(match min_pitch {
            Some(prev) => prev.min(raw.pitch),
            None => raw.pitch,
        });
        max_pitch = Some(match max_pitch {
            Some(prev) => prev.max(raw.pitch),
            None => raw.pitch,
        });
    }

    let clip = MidiClip {
        id: ClipId::new(1),
        name: NonEmptyString::new(config.mode.default_clip_name())?,
        start: Tick::ZERO,
        duration: TickDuration::new(max_end_tick)?,
        notes: clip_notes,
        extra_fields: BTreeMap::new(),
    };
    clip.validate()?;

    let preview = AudioToMidiPreview {
        mode: config.mode,
        duration_seconds,
        total_ticks: max_end_tick,
        note_count: preview_notes.len(),
        transient_count,
        min_pitch,
        max_pitch,
        notes: preview_notes,
    };

    Ok((clip, preview))
}
