use std::collections::{BTreeMap, BTreeSet};

use crate::model::MidiNote;

use super::model::{
    DivisiAssignedNote, DivisiError, DivisiSplitResult, DivisiStrategy, DivisiVoiceLeadingWeights,
    DivisiVoiceTarget, validate_targets,
};

const INF_COST: i64 = i64::MAX / 4;
const MAX_AUTO_VOICING_SUB_PARTS: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RealtimeSliceNote {
    pub pitch: u8,
    pub velocity: u8,
    pub is_continuation: bool,
}

#[derive(Debug, Clone)]
struct VoiceSlot {
    target_idx: usize,
    sub_slot_idx: u8,
    split_penalty: i64,
}

#[derive(Debug, Clone)]
struct IndexedNote {
    start_tick: u64,
    end_tick: u64,
    pitch: u8,
    velocity: u8,
}

#[derive(Debug, Clone)]
pub struct RealtimeDivisiSolver {
    sorted_targets: Vec<DivisiVoiceTarget>,
    strategy: DivisiStrategy,
    weights: DivisiVoiceLeadingWeights,
    last_pitch_by_slot: BTreeMap<(String, u8), u8>,
}

impl RealtimeDivisiSolver {
    pub fn new(
        targets: &[DivisiVoiceTarget],
        strategy: DivisiStrategy,
    ) -> Result<Self, DivisiError> {
        Self::with_weights(targets, strategy, DivisiVoiceLeadingWeights::default())
    }

    pub fn with_weights(
        targets: &[DivisiVoiceTarget],
        strategy: DivisiStrategy,
        weights: DivisiVoiceLeadingWeights,
    ) -> Result<Self, DivisiError> {
        validate_targets(targets)?;
        let mut sorted_targets = targets.to_vec();
        sorted_targets.sort_by(|a, b| {
            a.rank_order
                .cmp(&b.rank_order)
                .then_with(|| a.section_id.cmp(&b.section_id))
        });
        Ok(Self {
            sorted_targets,
            strategy,
            weights,
            last_pitch_by_slot: BTreeMap::new(),
        })
    }

    pub fn reset(&mut self) {
        self.last_pitch_by_slot.clear();
    }

    pub fn strategy(&self) -> DivisiStrategy {
        self.strategy
    }

    pub fn targets(&self) -> &[DivisiVoiceTarget] {
        &self.sorted_targets
    }

    pub fn assign_simultaneity(
        &mut self,
        start_tick: u64,
        duration_ticks: u64,
        active_notes: &[RealtimeSliceNote],
    ) -> (Vec<DivisiAssignedNote>, usize) {
        if active_notes.is_empty() || duration_ticks == 0 {
            return (Vec::new(), 0);
        }

        let deduped = deduplicate_desc(active_notes);
        let slots = build_voice_slots(
            &self.sorted_targets,
            self.strategy,
            deduped.len(),
            &self.weights,
        );
        if slots.is_empty() {
            return (Vec::new(), deduped.len());
        }

        let match_count = deduped.len().min(slots.len());
        let unassignable = deduped.len().saturating_sub(match_count);
        let pairs = solve_monotonic_assignment(
            &deduped,
            &slots,
            &self.sorted_targets,
            &self.last_pitch_by_slot,
            &self.weights,
        );

        let mut grouped: BTreeMap<usize, Vec<(u8, u8)>> = BTreeMap::new();
        for (note_idx, slot_idx) in &pairs {
            if let (Some(note), Some(slot)) = (deduped.get(*note_idx), slots.get(*slot_idx)) {
                grouped
                    .entry(slot.target_idx)
                    .or_default()
                    .push((note.pitch, note.velocity));
            }
        }

        let mut output = Vec::with_capacity(pairs.len());
        for (target_idx, mut items) in grouped {
            let Some(target) = self.sorted_targets.get(target_idx) else {
                continue;
            };
            items.sort_by_key(|a| std::cmp::Reverse(a.0));
            let active_parts = items.len();
            let allocations = distribute_players(target.players, active_parts);

            for (part_idx, ((pitch, velocity), players)) in
                items.into_iter().zip(allocations).enumerate()
            {
                let sub_part_index = part_idx as u8;
                self.last_pitch_by_slot
                    .insert((target.section_id.clone(), sub_part_index), pitch);
                output.push(DivisiAssignedNote {
                    section_id: target.section_id.clone(),
                    sub_part_index,
                    allocated_players: players,
                    pitch,
                    velocity,
                    start_tick,
                    duration_ticks,
                });
            }
        }

        (output, unassignable)
    }
}

pub fn split_chord_texture(
    source_notes: &[MidiNote],
    targets: &[DivisiVoiceTarget],
    strategy: DivisiStrategy,
) -> Result<DivisiSplitResult, DivisiError> {
    split_chord_texture_with_weights(
        source_notes,
        targets,
        strategy,
        DivisiVoiceLeadingWeights::default(),
    )
}

pub fn split_chord_texture_with_weights(
    source_notes: &[MidiNote],
    targets: &[DivisiVoiceTarget],
    strategy: DivisiStrategy,
    weights: DivisiVoiceLeadingWeights,
) -> Result<DivisiSplitResult, DivisiError> {
    let mut solver = RealtimeDivisiSolver::with_weights(targets, strategy, weights)?;
    if source_notes.is_empty() {
        return Ok(DivisiSplitResult {
            strategy,
            assigned_notes: Vec::new(),
            unassignable_count: 0,
        });
    }

    let mut indexed = Vec::with_capacity(source_notes.len());
    let mut boundaries = BTreeSet::new();
    for note in source_notes {
        let start_tick = note.start_offset.get();
        let duration = note.duration.get();
        let end_tick = start_tick
            .checked_add(duration)
            .ok_or(DivisiError::TickOverflow)?;
        boundaries.insert(start_tick);
        boundaries.insert(end_tick);
        indexed.push(IndexedNote {
            start_tick,
            end_tick,
            pitch: note.pitch.get(),
            velocity: note.velocity.get(),
        });
    }

    let boundary_vec: Vec<u64> = boundaries.into_iter().collect();
    let mut unassignable_count = 0usize;
    let mut coalesced: Vec<DivisiAssignedNote> = Vec::new();
    let mut active_indices: BTreeMap<(String, u8), usize> = BTreeMap::new();

    for window in boundary_vec.windows(2) {
        let t0 = window[0];
        let t1 = window[1];
        if t1 <= t0 {
            continue;
        }
        let duration = t1 - t0;

        let mut slice_notes = Vec::new();
        let mut reattack_pitches = BTreeSet::new();
        for note in &indexed {
            if note.start_tick <= t0 && t1 <= note.end_tick {
                let is_continuation = note.start_tick < t0;
                if !is_continuation {
                    reattack_pitches.insert(note.pitch);
                }
                slice_notes.push(RealtimeSliceNote {
                    pitch: note.pitch,
                    velocity: note.velocity,
                    is_continuation,
                });
            }
        }

        if slice_notes.is_empty() {
            active_indices.clear();
            continue;
        }

        let (slice_assigned, slice_unassignable) =
            solver.assign_simultaneity(t0, duration, &slice_notes);
        unassignable_count = unassignable_count.saturating_add(slice_unassignable);

        let mut next_active: BTreeMap<(String, u8), usize> = BTreeMap::new();
        for assigned in slice_assigned {
            let key = (assigned.section_id.clone(), assigned.sub_part_index);
            let is_reattack = reattack_pitches.contains(&assigned.pitch);
            if !is_reattack
                && let Some(&prev_idx) = active_indices.get(&key)
                && let Some(prev) = coalesced.get_mut(prev_idx)
                && prev.pitch == assigned.pitch
                && prev.velocity == assigned.velocity
                && prev.allocated_players == assigned.allocated_players
                && prev.start_tick.saturating_add(prev.duration_ticks) == assigned.start_tick
            {
                prev.duration_ticks = prev.duration_ticks.saturating_add(assigned.duration_ticks);
                next_active.insert(key, prev_idx);
            } else {
                let new_idx = coalesced.len();
                coalesced.push(assigned);
                next_active.insert(key, new_idx);
            }
        }
        active_indices = next_active;
    }

    let rank_lookup: BTreeMap<&str, u16> = solver
        .targets()
        .iter()
        .map(|t| (t.section_id.as_str(), t.rank_order))
        .collect();

    coalesced.sort_by(|a, b| {
        a.start_tick
            .cmp(&b.start_tick)
            .then_with(|| {
                let ra = rank_lookup
                    .get(a.section_id.as_str())
                    .copied()
                    .unwrap_or(u16::MAX);
                let rb = rank_lookup
                    .get(b.section_id.as_str())
                    .copied()
                    .unwrap_or(u16::MAX);
                ra.cmp(&rb)
            })
            .then_with(|| a.section_id.cmp(&b.section_id))
            .then_with(|| a.sub_part_index.cmp(&b.sub_part_index))
            .then_with(|| b.pitch.cmp(&a.pitch))
    });

    Ok(DivisiSplitResult {
        strategy,
        assigned_notes: coalesced,
        unassignable_count,
    })
}

fn deduplicate_desc(notes: &[RealtimeSliceNote]) -> Vec<RealtimeSliceNote> {
    let mut by_pitch: BTreeMap<u8, RealtimeSliceNote> = BTreeMap::new();
    for &note in notes {
        by_pitch
            .entry(note.pitch)
            .and_modify(|existing| {
                if note.velocity > existing.velocity {
                    existing.velocity = note.velocity;
                }
                if !note.is_continuation {
                    existing.is_continuation = false;
                }
            })
            .or_insert(note);
    }
    by_pitch.into_values().rev().collect()
}

fn build_voice_slots(
    sorted_targets: &[DivisiVoiceTarget],
    strategy: DivisiStrategy,
    active_note_count: usize,
    weights: &DivisiVoiceLeadingWeights,
) -> Vec<VoiceSlot> {
    let mut slots = Vec::new();
    for (target_idx, target) in sorted_targets.iter().enumerate() {
        let cap = match strategy {
            DivisiStrategy::Unison => 1,
            DivisiStrategy::DivisiA2 => 2.min(target.players),
            DivisiStrategy::DivisiA3 => 3.min(target.players),
            DivisiStrategy::DivisiByDesk => target.effective_desks().min(target.players),
            DivisiStrategy::SectionAutoVoicing => {
                if active_note_count <= sorted_targets.len() {
                    1
                } else {
                    target.players.min(MAX_AUTO_VOICING_SUB_PARTS)
                }
            }
        };
        for sub_idx in 0..cap {
            let split_penalty = match strategy {
                DivisiStrategy::SectionAutoVoicing => {
                    weights.sub_split_penalty.saturating_mul(sub_idx as i64)
                }
                _ => 0,
            };
            slots.push(VoiceSlot {
                target_idx,
                sub_slot_idx: sub_idx,
                split_penalty,
            });
        }
    }
    slots
}

fn single_assignment_cost(
    target: &DivisiVoiceTarget,
    slot: &VoiceSlot,
    pitch: u8,
    last_pitch_by_slot: &BTreeMap<(String, u8), u8>,
    weights: &DivisiVoiceLeadingWeights,
) -> i64 {
    let center_dist = (pitch as i64 - target.safe_center() as i64).abs();
    let step_cost = match last_pitch_by_slot
        .get(&(target.section_id.clone(), slot.sub_slot_idx))
        .or_else(|| last_pitch_by_slot.get(&(target.section_id.clone(), 0)))
    {
        Some(&prev) => weights
            .step_weight
            .saturating_mul((pitch as i64 - prev as i64).abs()),
        None => 0,
    };
    let range_penalty = if pitch < target.playable_min || pitch > target.playable_max {
        let overflow = if pitch < target.playable_min {
            (target.playable_min - pitch) as i64
        } else {
            (pitch - target.playable_max) as i64
        };
        weights
            .out_of_range_penalty
            .saturating_add(overflow.saturating_mul(50))
    } else if pitch < target.safe_min || pitch > target.safe_max {
        weights.extreme_range_penalty
    } else {
        0
    };

    step_cost
        .saturating_add(weights.center_weight.saturating_mul(center_dist))
        .saturating_add(range_penalty)
        .saturating_add(slot.split_penalty)
}

fn solve_monotonic_assignment(
    notes_desc: &[RealtimeSliceNote],
    slots: &[VoiceSlot],
    sorted_targets: &[DivisiVoiceTarget],
    last_pitch_by_slot: &BTreeMap<(String, u8), u8>,
    weights: &DivisiVoiceLeadingWeights,
) -> Vec<(usize, usize)> {
    let n = notes_desc.len();
    let m = slots.len();
    if n == 0 || m == 0 {
        return Vec::new();
    }

    if n <= m {
        let mut dp = vec![vec![INF_COST; m + 1]; n + 1];
        let mut take = vec![vec![false; m + 1]; n + 1];
        dp[0].fill(0);
        for i in 1..=n {
            for j in i..=m {
                let skip_slot = dp[i][j - 1];
                let slot = &slots[j - 1];
                let target = &sorted_targets[slot.target_idx];
                let edge_cost = single_assignment_cost(
                    target,
                    slot,
                    notes_desc[i - 1].pitch,
                    last_pitch_by_slot,
                    weights,
                );
                let use_slot = dp[i - 1][j - 1].saturating_add(edge_cost);
                if use_slot < skip_slot {
                    dp[i][j] = use_slot;
                    take[i][j] = true;
                } else {
                    dp[i][j] = skip_slot;
                }
            }
        }

        let mut pairs = Vec::with_capacity(n);
        let mut i = n;
        let mut j = m;
        while i > 0 && j > 0 {
            if take[i][j] {
                pairs.push((i - 1, j - 1));
                i -= 1;
                j -= 1;
            } else {
                j -= 1;
            }
        }
        pairs.reverse();
        pairs
    } else {
        let mut dp = vec![vec![INF_COST; n + 1]; m + 1];
        let mut take = vec![vec![false; n + 1]; m + 1];
        dp[0].fill(0);
        for s in 1..=m {
            let slot = &slots[s - 1];
            let target = &sorted_targets[slot.target_idx];
            for k in s..=n {
                let skip_note = dp[s][k - 1];
                let edge_cost = single_assignment_cost(
                    target,
                    slot,
                    notes_desc[k - 1].pitch,
                    last_pitch_by_slot,
                    weights,
                );
                let use_note = dp[s - 1][k - 1].saturating_add(edge_cost);
                if use_note < skip_note {
                    dp[s][k] = use_note;
                    take[s][k] = true;
                } else {
                    dp[s][k] = skip_note;
                }
            }
        }

        let mut pairs = Vec::with_capacity(m);
        let mut s = m;
        let mut k = n;
        while s > 0 && k > 0 {
            if take[s][k] {
                pairs.push((k - 1, s - 1));
                s -= 1;
                k -= 1;
            } else {
                k -= 1;
            }
        }
        pairs.reverse();
        pairs
    }
}

pub fn distribute_players(total_players: u8, active_parts: usize) -> Vec<u8> {
    if active_parts == 0 || total_players == 0 {
        return Vec::new();
    }
    let parts = active_parts.min(total_players as usize);
    let base = total_players / parts as u8;
    let rem = total_players % parts as u8;
    let mut out = Vec::with_capacity(parts);
    for idx in 0..parts {
        let extra = u8::from((idx as u8) < rem);
        out.push(base + extra);
    }
    out
}
