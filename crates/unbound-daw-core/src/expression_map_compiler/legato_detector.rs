use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{CompileError, CompiledMapBlueprint, LegatoConfig, TimelineNoteInput};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LegatoTransition {
    pub from_note_index: usize,
    pub to_note_index: usize,
    pub from_note_id: u64,
    pub to_note_id: u64,
    pub overlap_ticks: u64,
    pub interval_semitones: u8,
    pub injected_slot_id: u32,
    pub trimmed_from_duration_ticks: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LegatoDetectionResult {
    pub transitions: Vec<LegatoTransition>,
    pub effective_durations: BTreeMap<usize, u64>,
    pub injected_slots: BTreeMap<usize, u32>,
}

pub struct LegatoOverlapDetector;

impl LegatoOverlapDetector {
    pub fn detect(
        notes: &[TimelineNoteInput],
        blueprint: &CompiledMapBlueprint,
        config: &LegatoConfig,
    ) -> Result<LegatoDetectionResult, CompileError> {
        if !config.enabled || notes.len() < 2 {
            return Ok(LegatoDetectionResult::default());
        }

        let Some(legato_slot_id) = config
            .target_legato_slot_id
            .or(blueprint.default_legato_slot_id)
        else {
            return Ok(LegatoDetectionResult::default());
        };

        let Some(legato_slot) = blueprint.slots.get(&legato_slot_id) else {
            return Err(CompileError::UnknownSlotId(legato_slot_id));
        };

        if !legato_slot.legato_eligible {
            return Err(CompileError::InvalidLegatoConfig {
                reason: format!("slot {legato_slot_id} is not marked legato_eligible"),
            });
        }

        let mut per_channel: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        for (idx, note) in notes.iter().enumerate() {
            per_channel.entry(note.channel).or_default().push(idx);
        }

        let mut transitions = Vec::new();
        let mut effective_durations = BTreeMap::new();
        let mut injected_slots = BTreeMap::new();

        for indices in per_channel.values_mut() {
            indices.sort_by(|&a, &b| {
                notes[a]
                    .start_tick
                    .cmp(&notes[b].start_tick)
                    .then_with(|| notes[a].pitch.cmp(&notes[b].pitch))
                    .then_with(|| notes[a].note_id.cmp(&notes[b].note_id))
                    .then_with(|| a.cmp(&b))
            });

            for pair in indices.windows(2) {
                let from_idx = pair[0];
                let to_idx = pair[1];
                let from_note = &notes[from_idx];
                let to_note = &notes[to_idx];

                if to_note.start_tick <= from_note.start_tick {
                    continue;
                }

                let from_duration = effective_durations
                    .get(&from_idx)
                    .copied()
                    .unwrap_or(from_note.duration_ticks);
                let from_end = from_note.start_tick.saturating_add(from_duration);

                if to_note.start_tick >= from_end {
                    continue;
                }

                let overlap_ticks = from_end - to_note.start_tick;
                if overlap_ticks < config.min_overlap_ticks {
                    continue;
                }

                let interval_semitones = from_note.pitch.abs_diff(to_note.pitch);
                if interval_semitones > config.max_legato_interval_semitones {
                    continue;
                }

                let trimmed_from_duration_ticks = if let Some(max_overlap) =
                    config.legato_trim_ticks
                {
                    if overlap_ticks > max_overlap {
                        let target_end = to_note.start_tick.saturating_add(max_overlap);
                        let new_duration = target_end.saturating_sub(from_note.start_tick).max(1);
                        effective_durations.insert(from_idx, new_duration);
                        Some(new_duration)
                    } else {
                        None
                    }
                } else {
                    None
                };

                injected_slots.insert(to_idx, legato_slot_id);
                transitions.push(LegatoTransition {
                    from_note_index: from_idx,
                    to_note_index: to_idx,
                    from_note_id: from_note.note_id,
                    to_note_id: to_note.note_id,
                    overlap_ticks,
                    interval_semitones,
                    injected_slot_id: legato_slot_id,
                    trimmed_from_duration_ticks,
                });
            }
        }

        transitions.sort_by(|a, b| {
            notes[a.to_note_index]
                .start_tick
                .cmp(&notes[b.to_note_index].start_tick)
                .then_with(|| a.from_note_index.cmp(&b.from_note_index))
                .then_with(|| a.to_note_index.cmp(&b.to_note_index))
        });

        Ok(LegatoDetectionResult {
            transitions,
            effective_durations,
            injected_slots,
        })
    }
}
