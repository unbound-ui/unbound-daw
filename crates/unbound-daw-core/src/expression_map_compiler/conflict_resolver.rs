use std::cmp::Reverse;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    ArticulationMode, ArticulationSpanInput, CompileError, CompiledMapBlueprint,
    MAX_MUTUAL_EXCLUSION_GROUPS, TimelineNoteInput, TriggerAction,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConflictResolutionDiagnostic {
    pub tick: u64,
    pub group_id: u8,
    pub winning_slot_id: u32,
    pub suppressed_slot_ids: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedNoteArticulation {
    pub note_index: usize,
    pub active_slot_ids: Vec<u32>,
    pub slots_to_trigger: Vec<u32>,
    pub primary_slot_id: Option<u32>,
    pub routed_channel: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResolvedTimelinePlan {
    pub notes: Vec<ResolvedNoteArticulation>,
    pub conflict_diagnostics: Vec<ConflictResolutionDiagnostic>,
    pub suppressed_redundant_triggers: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DirectionSpanEntry {
    start_tick: u64,
    end_tick: Option<u64>,
    slot_id: u32,
    priority: u16,
    channel: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct AttributeSpanEntry {
    start_tick: u64,
    end_tick: Option<u64>,
    slot_id: u32,
    group_id: u8,
    channel: Option<u8>,
}

pub fn resolve_articulation_conflicts(
    notes: &[TimelineNoteInput],
    spans: &[ArticulationSpanInput],
    blueprint: &CompiledMapBlueprint,
    legato_injected_slots: &BTreeMap<usize, u32>,
) -> Result<ResolvedTimelinePlan, CompileError> {
    let mut conflict_diagnostics = Vec::new();
    let mut grouped_direction_raw: BTreeMap<(Option<u8>, u8, u64), Vec<DirectionSpanEntry>> =
        BTreeMap::new();
    let mut attribute_spans = Vec::new();

    for span in spans {
        let Some(slot) = blueprint.slots.get(&span.slot_id) else {
            return Err(CompileError::UnknownSlotId(span.slot_id));
        };
        match slot.mode {
            ArticulationMode::Direction => {
                grouped_direction_raw
                    .entry((span.channel, slot.group_id, span.start_tick))
                    .or_default()
                    .push(DirectionSpanEntry {
                        start_tick: span.start_tick,
                        end_tick: span.end_tick,
                        slot_id: slot.id,
                        priority: slot.priority,
                        channel: span.channel,
                    });
            }
            ArticulationMode::Attribute => {
                attribute_spans.push(AttributeSpanEntry {
                    start_tick: span.start_tick,
                    end_tick: span.end_tick,
                    slot_id: slot.id,
                    group_id: slot.group_id,
                    channel: span.channel,
                });
            }
        }
    }

    let mut resolved_directions: BTreeMap<(Option<u8>, u8), Vec<DirectionSpanEntry>> =
        BTreeMap::new();

    for ((ch, group_id, tick), mut candidates) in grouped_direction_raw {
        candidates.sort_by_key(|entry| (Reverse(entry.priority), entry.slot_id));
        if let Some(winner) = candidates.first().copied() {
            if candidates.len() > 1 {
                let suppressed_slot_ids: Vec<u32> =
                    candidates[1..].iter().map(|e| e.slot_id).collect();
                conflict_diagnostics.push(ConflictResolutionDiagnostic {
                    tick,
                    group_id,
                    winning_slot_id: winner.slot_id,
                    suppressed_slot_ids,
                });
            }
            resolved_directions
                .entry((ch, group_id))
                .or_default()
                .push(winner);
        }
    }

    let mut note_order: Vec<usize> = (0..notes.len()).collect();
    note_order.sort_by(|&a, &b| {
        notes[a]
            .start_tick
            .cmp(&notes[b].start_tick)
            .then_with(|| notes[a].channel.cmp(&notes[b].channel))
            .then_with(|| notes[a].pitch.cmp(&notes[b].pitch))
            .then_with(|| notes[a].note_id.cmp(&notes[b].note_id))
            .then_with(|| a.cmp(&b))
    });

    let mut last_emitted_slot: BTreeMap<(u8, u8), u32> = BTreeMap::new();
    let mut suppressed_redundant_triggers = 0usize;
    let mut resolved_notes = Vec::with_capacity(notes.len());

    for note_index in note_order {
        let note = &notes[note_index];

        let mut per_group_attributes: BTreeMap<u8, Vec<(u16, u32)>> = BTreeMap::new();

        for &slot_id in &note.attribute_slot_ids {
            let Some(slot) = blueprint.slots.get(&slot_id) else {
                return Err(CompileError::UnknownSlotId(slot_id));
            };
            per_group_attributes
                .entry(slot.group_id)
                .or_default()
                .push((slot.priority, slot.id));
        }

        for attr_span in &attribute_spans {
            if let Some(span_ch) = attr_span.channel
                && span_ch != note.channel
            {
                continue;
            }
            let in_range = match attr_span.end_tick {
                Some(end_tick) => {
                    note.start_tick >= attr_span.start_tick && note.start_tick < end_tick
                }
                None => note.start_tick == attr_span.start_tick,
            };
            if in_range && let Some(slot) = blueprint.slots.get(&attr_span.slot_id) {
                per_group_attributes
                    .entry(attr_span.group_id)
                    .or_default()
                    .push((slot.priority, slot.id));
            }
        }

        if let Some(&legato_slot_id) = legato_injected_slots.get(&note_index)
            && let Some(slot) = blueprint.slots.get(&legato_slot_id)
        {
            per_group_attributes
                .entry(slot.group_id)
                .or_default()
                .push((slot.priority, slot.id));
        }

        let mut active_by_group: BTreeMap<u8, u32> = BTreeMap::new();

        for group_id in 0..MAX_MUTUAL_EXCLUSION_GROUPS {
            if let Some(mut attr_candidates) = per_group_attributes.remove(&group_id) {
                attr_candidates.sort_by_key(|&(priority, slot_id)| (Reverse(priority), slot_id));
                attr_candidates.dedup_by_key(|entry| entry.1);
                if let Some(&(_, winner_id)) = attr_candidates.first() {
                    if attr_candidates.len() > 1 {
                        let suppressed_slot_ids: Vec<u32> =
                            attr_candidates[1..].iter().map(|e| e.1).collect();
                        conflict_diagnostics.push(ConflictResolutionDiagnostic {
                            tick: note.start_tick,
                            group_id,
                            winning_slot_id: winner_id,
                            suppressed_slot_ids,
                        });
                    }
                    active_by_group.insert(group_id, winner_id);
                    continue;
                }
            }

            if let Some(dir_slot_id) = active_direction_for_group(
                &resolved_directions,
                blueprint,
                note.channel,
                group_id,
                note.start_tick,
            ) {
                active_by_group.insert(group_id, dir_slot_id);
            }
        }

        let mut active_slot_ids = Vec::with_capacity(active_by_group.len());
        let mut slots_to_trigger = Vec::new();

        for (&group_id, &slot_id) in &active_by_group {
            active_slot_ids.push(slot_id);
            let Some(slot) = blueprint.slots.get(&slot_id) else {
                continue;
            };
            let state_key = (note.channel, group_id);
            let prev = last_emitted_slot.get(&state_key).copied();
            if prev == Some(slot_id) && !slot.retrigger_on_same_slot {
                suppressed_redundant_triggers += 1;
            } else {
                slots_to_trigger.push(slot_id);
                last_emitted_slot.insert(state_key, slot_id);
            }
        }

        let primary_slot_id = select_primary_slot(&active_by_group, blueprint);
        let routed_channel = resolve_routed_channel(note.channel, &active_slot_ids, blueprint);

        resolved_notes.push(ResolvedNoteArticulation {
            note_index,
            active_slot_ids,
            slots_to_trigger,
            primary_slot_id,
            routed_channel,
        });
    }

    conflict_diagnostics.sort_by(|a, b| {
        a.tick
            .cmp(&b.tick)
            .then_with(|| a.group_id.cmp(&b.group_id))
            .then_with(|| a.winning_slot_id.cmp(&b.winning_slot_id))
    });

    Ok(ResolvedTimelinePlan {
        notes: resolved_notes,
        conflict_diagnostics,
        suppressed_redundant_triggers,
    })
}

fn active_direction_for_group(
    resolved_directions: &BTreeMap<(Option<u8>, u8), Vec<DirectionSpanEntry>>,
    blueprint: &CompiledMapBlueprint,
    channel: u8,
    group_id: u8,
    tick: u64,
) -> Option<u32> {
    let ch_specific =
        find_latest_active_span(resolved_directions.get(&(Some(channel), group_id)), tick);
    let global = find_latest_active_span(resolved_directions.get(&(None, group_id)), tick);

    let winner = match (ch_specific, global) {
        (Some(c), Some(g)) => {
            if c.start_tick > g.start_tick {
                Some(c)
            } else if g.start_tick > c.start_tick {
                Some(g)
            } else if c.priority > g.priority {
                Some(c)
            } else if g.priority > c.priority {
                Some(g)
            } else {
                Some(c)
            }
        }
        (Some(c), None) => Some(c),
        (None, Some(g)) => Some(g),
        (None, None) => None,
    };

    if let Some(entry) = winner {
        return Some(entry.slot_id);
    }

    blueprint
        .groups
        .get(&group_id)
        .and_then(|group| group.default_slot_id)
}

fn find_latest_active_span(
    entries: Option<&Vec<DirectionSpanEntry>>,
    tick: u64,
) -> Option<DirectionSpanEntry> {
    let entries = entries?;
    let mut candidate: Option<DirectionSpanEntry> = None;
    for &entry in entries {
        if entry.start_tick > tick {
            break;
        }
        let expired = entry.end_tick.is_some_and(|end| tick >= end);
        if !expired {
            candidate = Some(entry);
        } else {
            candidate = None;
        }
    }
    candidate
}

fn select_primary_slot(
    active_by_group: &BTreeMap<u8, u32>,
    blueprint: &CompiledMapBlueprint,
) -> Option<u32> {
    let mut best: Option<(u16, u8, u32)> = None;
    for (&group_id, &slot_id) in active_by_group {
        let Some(slot) = blueprint.slots.get(&slot_id) else {
            continue;
        };
        match best {
            None => best = Some((slot.priority, group_id, slot_id)),
            Some((best_prio, best_group, best_id)) => {
                let better = slot.priority > best_prio
                    || (slot.priority == best_prio && group_id < best_group)
                    || (slot.priority == best_prio && group_id == best_group && slot_id < best_id);
                if better {
                    best = Some((slot.priority, group_id, slot_id));
                }
            }
        }
    }
    best.map(|(_, _, slot_id)| slot_id)
}

fn resolve_routed_channel(
    default_channel: u8,
    active_slot_ids: &[u32],
    blueprint: &CompiledMapBlueprint,
) -> u8 {
    for &slot_id in active_slot_ids {
        if let Some(slot) = blueprint.slots.get(&slot_id) {
            for &trigger in &slot.triggers {
                if let TriggerAction::MidiChannelRoute { channel } = trigger {
                    return channel;
                }
            }
        }
    }
    default_channel
}
