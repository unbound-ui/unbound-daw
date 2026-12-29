use std::collections::BTreeMap;

use crate::id::IdAllocator;
use crate::model::{MidiClip, MidiNote, MidiPitch, MidiVelocity};
use crate::timebase::{PPQ, Tick, TickDuration};

use super::types::{
    EvaluatedStepEvent, MAX_EVALUATED_STEP_EVENTS, MAX_GATE_RATIO, MAX_RATCHET_COUNT,
    MAX_STEP_COUNT, MAX_SWING, MIN_GATE_RATIO, MIN_RATCHET_COUNT, MIN_SWING, RatchetVelocityCurve,
    StepLane, StepLaneId, StepPattern, StepSequencerError,
};
use super::validate::validate_step_pattern_standalone;

const TICKS_PER_STANDARD_BAR: u64 = PPQ * 4;

const fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

pub fn deterministic_step_unit_f64(
    seed: u64,
    lane_id: StepLaneId,
    cycle_idx: u64,
    step_idx: usize,
) -> f64 {
    let mut state = splitmix64(seed);
    state = splitmix64(state ^ lane_id.get().wrapping_mul(0x9E37_79B9_7F4A_7C15));
    state = splitmix64(state ^ cycle_idx.wrapping_mul(0xBF58_476D_1CE4_E5B9));
    state = splitmix64(state ^ (step_idx as u64).wrapping_mul(0x94D0_49BB_1331_11EB));
    let top53 = state >> 11;
    (top53 as f64) * (1.0 / ((1_u64 << 53) as f64))
}

pub fn evaluate_step_events_into(
    lane: &StepLane,
    step_idx: usize,
    cycle_idx: u64,
    seed: u64,
    out: &mut [EvaluatedStepEvent; MAX_EVALUATED_STEP_EVENTS],
) -> usize {
    evaluate_step_events_with_swing_into(lane, 0.0, step_idx, cycle_idx, seed, out)
}

pub fn evaluate_step_events_with_swing_into(
    lane: &StepLane,
    pattern_swing: f64,
    step_idx: usize,
    cycle_idx: u64,
    seed: u64,
    out: &mut [EvaluatedStepEvent; MAX_EVALUATED_STEP_EVENTS],
) -> usize {
    let step_count = lane.step_count as usize;
    if step_count == 0 || step_count > MAX_STEP_COUNT || step_idx >= step_count {
        return 0;
    }

    let cell = lane.steps[step_idx];
    if !cell.active || cell.ratchet_count == 0 {
        return 0;
    }

    if !cell.probability.is_finite() || cell.probability <= 0.0 {
        return 0;
    }
    if cell.probability < 1.0 {
        let roll = deterministic_step_unit_f64(seed, lane.id, cycle_idx, step_idx);
        if roll >= cell.probability {
            return 0;
        }
    }

    let step_ticks = lane.division.ticks_per_step();
    let absolute_step_index = cycle_idx
        .saturating_mul(step_count as u64)
        .saturating_add(step_idx as u64);
    let base_tick = absolute_step_index.saturating_mul(step_ticks);

    let effective_swing = match lane.swing_override {
        Some(v) if v.is_finite() => v.clamp(MIN_SWING, MAX_SWING),
        _ if pattern_swing.is_finite() => pattern_swing.clamp(MIN_SWING, MAX_SWING),
        _ => 0.0,
    };
    let swing_ticks = if absolute_step_index % 2 == 1 && effective_swing > 0.0 {
        ((step_ticks as f64) * 0.5 * effective_swing).round() as i64
    } else {
        0
    };

    let max_micro = lane.division.max_micro_timing_ticks();
    let clamped_micro = cell.micro_timing_ticks.clamp(-max_micro, max_micro);

    let signed_start = i128::from(base_tick) + i128::from(swing_ticks) + i128::from(clamped_micro);
    let start_tick = if signed_start <= 0 {
        0_u64
    } else if signed_start >= i128::from(u64::MAX) {
        u64::MAX
    } else {
        signed_start as u64
    };

    let raw_pitch =
        (i16::from(lane.pitch.get()) + i16::from(cell.pitch_offset)).clamp(0, 127) as u8;
    let pitch = match MidiPitch::new(raw_pitch) {
        Ok(p) => p,
        Err(_) => unreachable!(),
    };

    let ratchet_count = cell
        .ratchet_count
        .clamp(MIN_RATCHET_COUNT, MAX_RATCHET_COUNT);
    let gate_ratio = if cell.gate_ratio.is_finite() {
        cell.gate_ratio.clamp(MIN_GATE_RATIO, MAX_GATE_RATIO)
    } else {
        MIN_GATE_RATIO
    };

    let base_vel = f64::from(cell.velocity.get());
    let mut written = 0_usize;
    let count_u64 = u64::from(ratchet_count);

    for sub_idx in 0..ratchet_count {
        let sub_offset = (u64::from(sub_idx) * step_ticks) / count_u64;
        let next_offset = (u64::from(sub_idx + 1) * step_ticks) / count_u64;
        let sub_span = next_offset.saturating_sub(sub_offset).max(1);
        let sub_start = start_tick.saturating_add(sub_offset);
        let raw_duration = ((sub_span as f64) * gate_ratio).round() as u64;
        let duration_ticks = raw_duration.max(1);
        let duration = match TickDuration::new(duration_ticks) {
            Ok(d) => d,
            Err(_) => unreachable!(),
        };

        let velocity = compute_ratchet_velocity(
            cell.velocity,
            base_vel,
            sub_idx,
            ratchet_count,
            cell.ratchet_curve,
        );

        out[written] = EvaluatedStepEvent {
            start_offset: Tick::new(sub_start),
            duration,
            pitch,
            velocity,
        };
        written += 1;
    }

    written
}

fn compute_ratchet_velocity(
    base: MidiVelocity,
    base_f64: f64,
    sub_idx: u8,
    ratchet_count: u8,
    curve: RatchetVelocityCurve,
) -> MidiVelocity {
    if ratchet_count <= 1 || matches!(curve, RatchetVelocityCurve::Flat) {
        return base;
    }
    let progress = f64::from(sub_idx) / f64::from(ratchet_count - 1);
    let factor = match curve {
        RatchetVelocityCurve::Flat => 1.0,
        RatchetVelocityCurve::RampUp => 0.5 + 0.5 * progress,
        RatchetVelocityCurve::RampDown => 1.0 - 0.5 * progress,
    };
    let scaled = (base_f64 * factor).round().clamp(1.0, 127.0) as u8;
    match MidiVelocity::new(scaled) {
        Ok(v) => v,
        Err(_) => base,
    }
}

pub fn clip_evaluated_event_to_window(
    event: EvaluatedStepEvent,
    window_ticks: u64,
) -> Option<EvaluatedStepEvent> {
    let start = event.start_offset.get();
    if start >= window_ticks {
        return None;
    }
    let remaining = window_ticks - start;
    let clamped_duration = event.duration.get().min(remaining);
    let duration = TickDuration::new(clamped_duration).ok()?;
    Some(EvaluatedStepEvent {
        start_offset: event.start_offset,
        duration,
        pitch: event.pitch,
        velocity: event.velocity,
    })
}

pub fn bake_pattern_to_midi_clip(
    pattern: &StepPattern,
    start_tick: Tick,
    target_bars: u32,
    seed: u64,
    id_allocator: &mut IdAllocator,
) -> Result<MidiClip, StepSequencerError> {
    validate_step_pattern_standalone(pattern)?;
    if target_bars == 0 {
        return Err(StepSequencerError::InvalidTargetBars { value: target_bars });
    }
    let total_ticks = u64::from(target_bars)
        .checked_mul(TICKS_PER_STANDARD_BAR)
        .ok_or(StepSequencerError::TimingOverflow)?;
    let clip_duration =
        TickDuration::new(total_ticks).map_err(|_| StepSequencerError::TimingOverflow)?;
    let _ = start_tick
        .checked_add(clip_duration)
        .ok_or(StepSequencerError::TimingOverflow)?;

    let mut collected: Vec<(u64, StepLaneId, EvaluatedStepEvent)> = Vec::new();
    let placeholder_event = EvaluatedStepEvent {
        start_offset: Tick::ZERO,
        duration: clip_duration,
        pitch: match MidiPitch::new(0) {
            Ok(p) => p,
            Err(_) => unreachable!(),
        },
        velocity: match MidiVelocity::new(1) {
            Ok(v) => v,
            Err(_) => unreachable!(),
        },
    };
    let mut step_buf = [placeholder_event; MAX_EVALUATED_STEP_EVENTS];

    for lane in &pattern.lanes {
        if !pattern.is_lane_audible(lane) {
            continue;
        }
        let step_ticks = lane.division.ticks_per_step();
        let total_steps = total_ticks.div_ceil(step_ticks);
        let lane_len = u64::from(lane.step_count);

        for abs_step in 0..total_steps {
            let cycle_idx = abs_step / lane_len;
            let step_idx = (abs_step % lane_len) as usize;
            let count = evaluate_step_events_with_swing_into(
                lane,
                pattern.swing,
                step_idx,
                cycle_idx,
                seed,
                &mut step_buf,
            );
            for event in step_buf.iter().take(count) {
                if let Some(clipped) = clip_evaluated_event_to_window(*event, total_ticks) {
                    collected.push((clipped.start_offset.get(), lane.id, clipped));
                }
            }
        }
    }

    collected.sort_by_key(|(start, lane_id, ev)| {
        (
            *start,
            *lane_id,
            ev.pitch.get(),
            ev.velocity.get(),
            ev.duration.get(),
        )
    });

    let clip_id = id_allocator
        .allocate_clip()
        .map_err(|_| StepSequencerError::IdAllocationOverflow)?;
    let mut notes = BTreeMap::new();
    for (_, _, ev) in collected {
        let note_id = id_allocator
            .allocate_note()
            .map_err(|_| StepSequencerError::IdAllocationOverflow)?;
        notes.insert(
            note_id,
            MidiNote {
                id: note_id,
                start_offset: ev.start_offset,
                duration: ev.duration,
                pitch: ev.pitch,
                velocity: ev.velocity,
                extra_fields: BTreeMap::new(),
            },
        );
    }

    Ok(MidiClip {
        id: clip_id,
        name: pattern.name.clone(),
        start: start_tick,
        duration: clip_duration,
        notes,
        extra_fields: BTreeMap::new(),
    })
}
