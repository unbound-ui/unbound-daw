use std::collections::BTreeMap;
use std::num::NonZeroU64;

use crate::drum_beat_studio::groove::apply_groove_to_hit;
use crate::drum_beat_studio::sample_selector::{select_sample_slot, splitmix64};
use crate::drum_beat_studio::types::validate_pattern_step_count;
use crate::drum_beat_studio::{
    DrumBeatStudioError, DrumBeatStudioState, MAX_GATE_BP, MAX_PROBABILITY_BP, MAX_RATCHET_COUNT,
    MAX_SWING_BP, MIN_GATE_BP, MIN_SWING_BP, PadId, PatternId, RatchetVelocityCurve,
    ScheduledDrumHit,
};
use crate::id::{ClipId, NoteId};
use crate::model::{MidiClip, MidiNote, MidiVelocity};
use crate::patch::NonEmptyString;
use crate::timebase::{PPQ, Tick, TickDuration};

pub fn compile_pattern_to_hits(
    state: &DrumBeatStudioState,
    pattern_id: PatternId,
    bar_count: u32,
) -> Result<Vec<ScheduledDrumHit>, DrumBeatStudioError> {
    if bar_count == 0 {
        return Err(DrumBeatStudioError::InvalidBarCount(bar_count));
    }
    let pattern = state
        .patterns
        .get(&pattern_id)
        .ok_or(DrumBeatStudioError::PatternNotFound(pattern_id))?;
    validate_pattern_step_count(pattern.step_count)?;

    let step_ticks = pattern.step_division.ticks_per_step();
    let step_count_usize = usize::from(pattern.step_count);
    let pattern_ticks = step_ticks.saturating_mul(u64::from(pattern.step_count));
    let max_micro_ticks = i32::try_from(step_ticks / 2).unwrap_or(i32::MAX);
    let clamped_swing = state.global_swing_bp.clamp(MIN_SWING_BP, MAX_SWING_BP);

    let any_solo = pattern.lanes.iter().any(|(pad_id, lane)| {
        let pad_solo = state.pads.get(pad_id).is_some_and(|p| p.soloed);
        lane.lane_solo || pad_solo
    });

    let active_groove = state
        .active_groove_id
        .and_then(|gid| state.groove_library.get(&gid));

    let mut rr_counters: BTreeMap<PadId, u64> = BTreeMap::new();
    let mut hits = Vec::new();

    for bar_index in 0..bar_count {
        let bar_start_tick = u64::from(bar_index).saturating_mul(pattern_ticks);

        for (&pad_id, lane) in &pattern.lanes {
            let Some(pad) = state.pads.get(&pad_id) else {
                continue;
            };
            let is_muted = lane.lane_mute || pad.muted;
            let is_soloed = lane.lane_solo || pad.soloed;
            if is_muted || (any_solo && !is_soloed) {
                continue;
            }

            let step_limit = step_count_usize.min(lane.steps.len());
            for step_index in 0..step_limit {
                let Some(cell) = lane.steps.get(step_index) else {
                    continue;
                };
                if !cell.active || cell.probability_bp == 0 {
                    continue;
                }

                let prob = cell.probability_bp.min(MAX_PROBABILITY_BP);
                if prob < MAX_PROBABILITY_BP {
                    let hash_input = pattern.pattern_seed
                        ^ (u64::from(bar_index) << 32)
                        ^ (u64::from(pad_id.get()) << 16)
                        ^ (step_index as u64);
                    let roll = (splitmix64(hash_input) % u64::from(MAX_PROBABILITY_BP)) as u16;
                    if roll >= prob {
                        continue;
                    }
                }

                let nominal_tick =
                    bar_start_tick.saturating_add((step_index as u64).saturating_mul(step_ticks));
                let swing_offset = if step_index % 2 == 1 {
                    (i64::from(clamped_swing) * (step_ticks as i64)) / 10_000
                } else {
                    0
                };
                let micro_offset = i64::from(
                    cell.micro_timing_ticks
                        .clamp(-max_micro_ticks, max_micro_ticks),
                );
                let pre_groove_tick_i128 = (i128::from(nominal_tick)
                    + i128::from(swing_offset)
                    + i128::from(micro_offset))
                .max(0);
                let pre_groove_tick =
                    Tick::new(u64::try_from(pre_groove_tick_i128).unwrap_or(u64::MAX));
                let base_vel = cell.velocity.clamp(1, 127);

                let (start_tick, grooved_vel) = if let Some(groove) = active_groove {
                    apply_groove_to_hit(pre_groove_tick, base_vel, step_index, groove)
                } else {
                    (pre_groove_tick, base_vel)
                };

                let ratchet_count = cell.ratchet_count.clamp(1, MAX_RATCHET_COUNT);
                let sub_step_ticks = (step_ticks / u64::from(ratchet_count)).max(1);
                let gate_bp = cell.gate_bp.clamp(MIN_GATE_BP, MAX_GATE_BP);
                let duration_raw =
                    (sub_step_ticks.saturating_mul(u64::from(gate_bp)) / 10_000).max(1);
                let Ok(duration_ticks) = TickDuration::new(duration_raw) else {
                    continue;
                };

                for r in 0..ratchet_count {
                    let hit_tick = Tick::new(
                        start_tick
                            .get()
                            .saturating_add(u64::from(r).saturating_mul(sub_step_ticks)),
                    );
                    let sub_vel =
                        compute_ratchet_velocity(grooved_vel, r, ratchet_count, cell.ratchet_curve);
                    let Ok(midi_vel) = MidiVelocity::new(sub_vel) else {
                        continue;
                    };

                    let counter = rr_counters.entry(pad_id).or_insert(0);
                    let rr_seed = pattern.pattern_seed
                        ^ (u64::from(bar_index) << 24)
                        ^ ((step_index as u64) << 8)
                        ^ u64::from(r);
                    let (layer_index, rr_slot_index) =
                        match select_sample_slot(pad, sub_vel, *counter, rr_seed) {
                            Some(selected) => (selected.layer_index, selected.rr_slot_index),
                            None => (0, 0),
                        };
                    *counter = counter.saturating_add(1);

                    hits.push(ScheduledDrumHit {
                        tick: hit_tick,
                        pad_id,
                        midi_pitch: pad.midi_pitch,
                        velocity: midi_vel,
                        duration_ticks,
                        choke_group: pad.choke_group,
                        layer_index,
                        rr_slot_index,
                    });
                }
            }
        }
    }

    hits.sort_by_key(|h| {
        (
            h.tick,
            h.pad_id.get(),
            h.midi_pitch.get(),
            h.layer_index,
            h.rr_slot_index,
        )
    });

    Ok(hits)
}

fn compute_ratchet_velocity(
    base_velocity: u8,
    sub_index: u8,
    ratchet_count: u8,
    curve: RatchetVelocityCurve,
) -> u8 {
    let base = u32::from(base_velocity.clamp(1, 127));
    if ratchet_count <= 1 {
        return base_velocity.clamp(1, 127);
    }
    let denom = u32::from(ratchet_count - 1);
    let idx = u32::from(sub_index);
    let factor_bp: u32 = match curve {
        RatchetVelocityCurve::Flat => 10_000,
        RatchetVelocityCurve::RampUp => 5_000 + (5_000 * idx) / denom,
        RatchetVelocityCurve::RampDown => 10_000 - (5_000 * idx) / denom,
        RatchetVelocityCurve::ExponentialUp => 4_000 + (6_000 * idx * idx) / (denom * denom),
        RatchetVelocityCurve::ExponentialDown => {
            let rev = denom - idx;
            4_000 + (6_000 * rev * rev) / (denom * denom)
        }
    };
    let scaled = (base * factor_bp + 5_000) / 10_000;
    u8::try_from(scaled.clamp(1, 127)).unwrap_or(1)
}

pub fn bake_hits_to_midi_clip(hits: &[ScheduledDrumHit], clip_name: String) -> MidiClip {
    let resolved_name = NonEmptyString::new(clip_name).unwrap_or_else(|_| {
        NonEmptyString::new("鼓机律动片段").unwrap_or_else(|_| match NonEmptyString::new("鼓机") {
            Ok(s) => s,
            Err(_) => unreachable!(),
        })
    });

    let mut notes = BTreeMap::new();
    let mut max_end_tick: u64 = 0;

    for (idx, hit) in hits.iter().enumerate() {
        let note_id = NoteId::new((idx as u64).saturating_add(1));
        let end_tick = hit.tick.get().saturating_add(hit.duration_ticks.get());
        if end_tick > max_end_tick {
            max_end_tick = end_tick;
        }
        notes.insert(
            note_id,
            MidiNote {
                id: note_id,
                start_offset: hit.tick,
                duration: hit.duration_ticks,
                pitch: hit.midi_pitch,
                velocity: hit.velocity,
                extra_fields: BTreeMap::new(),
            },
        );
    }

    let total_ticks = if max_end_tick == 0 {
        PPQ * 4
    } else {
        max_end_tick
    };
    let duration = TickDuration::new(total_ticks)
        .unwrap_or_else(|_| TickDuration::from_non_zero(NonZeroU64::MIN));

    MidiClip {
        id: ClipId::new(1),
        name: resolved_name,
        start: Tick::ZERO,
        duration,
        notes,
        extra_fields: BTreeMap::new(),
    }
}
