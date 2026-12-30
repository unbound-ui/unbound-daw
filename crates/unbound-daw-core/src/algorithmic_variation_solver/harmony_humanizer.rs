use std::collections::BTreeSet;

use super::markov_walker::SplitMix64;
use crate::timebase::{PPQ, Tick, TickDuration};

pub fn fold_pitch_into_range(mut pitch: i32, min_pitch: u8, max_pitch: u8) -> u8 {
    let low = i32::from(min_pitch.min(max_pitch).min(127));
    let high = i32::from(min_pitch.max(max_pitch).min(127));
    while pitch < low {
        pitch += 12;
    }
    while pitch > high {
        pitch -= 12;
    }
    pitch.clamp(low, high).clamp(0, 127) as u8
}

pub fn resolve_active_pitch_classes(
    scale: &super::ScaleConstraintInput,
    chord: Option<&super::ChordSlotInput>,
) -> BTreeSet<u8> {
    let mut classes = BTreeSet::new();
    if let Some(c) = chord {
        for iv in &c.intervals {
            classes.insert((c.root_pitch_class.wrapping_add(*iv)) % 12);
        }
    }
    if classes.is_empty() {
        for iv in &scale.intervals {
            classes.insert((scale.root_pitch_class.wrapping_add(*iv)) % 12);
        }
    }
    if classes.is_empty() {
        for pc in 0..12u8 {
            classes.insert(pc);
        }
    }
    classes
}

pub fn snap_pitch_to_harmony(
    pitch: i32,
    scale: &super::ScaleConstraintInput,
    chord: Option<&super::ChordSlotInput>,
    min_pitch: u8,
    max_pitch: u8,
    rng: &mut SplitMix64,
) -> u8 {
    let low = min_pitch.min(max_pitch).min(127);
    let high = min_pitch.max(max_pitch).min(127);
    let folded = fold_pitch_into_range(pitch, low, high);
    if !scale.enabled && chord.is_none() {
        return folded;
    }

    let allowed = resolve_active_pitch_classes(scale, chord);
    let chord_tones: BTreeSet<u8> = if let Some(c) = chord {
        c.intervals
            .iter()
            .map(|iv| (c.root_pitch_class.wrapping_add(*iv)) % 12)
            .collect()
    } else {
        scale
            .chord_tones
            .iter()
            .map(|iv| (scale.root_pitch_class.wrapping_add(*iv)) % 12)
            .collect()
    };

    let prefer_chord = rng.next_f32_unit() < scale.chord_tone_weight.clamp(0.0, 1.0);
    let candidates: Vec<u8> = (low..=high)
        .filter(|p| {
            let pc = p % 12;
            if prefer_chord && !chord_tones.is_empty() {
                chord_tones.contains(&pc)
            } else {
                allowed.contains(&pc)
            }
        })
        .collect();

    let search_pool = if !candidates.is_empty() {
        candidates
    } else {
        (low..=high)
            .filter(|p| allowed.contains(&(p % 12)))
            .collect()
    };

    if search_pool.is_empty() {
        return folded;
    }

    let mut best = search_pool[0];
    let mut best_dist = (i32::from(best) - i32::from(folded)).abs();
    for candidate in search_pool.into_iter().skip(1) {
        let dist = (i32::from(candidate) - i32::from(folded)).abs();
        if dist < best_dist {
            best = candidate;
            best_dist = dist;
        }
    }
    best
}

pub fn ms_to_tick_delta(ms: f64, bpm: f64) -> i64 {
    if !ms.is_finite() || !bpm.is_finite() || bpm <= 0.0 {
        return 0;
    }
    let clamped_ms = ms.clamp(-super::MAX_MICRO_TIMING_MS, super::MAX_MICRO_TIMING_MS);
    let ticks_per_sec = (bpm / 60.0) * (PPQ as f64);
    ((clamped_ms / 1000.0) * ticks_per_sec).round() as i64
}

pub fn swing_offset_ticks(step_index: usize, step_duration_ticks: u64, swing_amount: f32) -> i64 {
    if step_index.is_multiple_of(2) || !swing_amount.is_finite() {
        return 0;
    }
    let amt = swing_amount.clamp(0.0, 1.0) as f64;
    ((step_duration_ticks as f64) * amt * 0.333_333_3).round() as i64
}

pub fn apply_velocity_jitter(base_velocity: u8, jitter: u8, rng: &mut SplitMix64) -> u8 {
    let safe_base = base_velocity.clamp(1, 127);
    if jitter == 0 {
        return safe_base;
    }
    let span = i32::from(jitter);
    let offset = ((rng.next_u64() % ((span as u64) * 2 + 1)) as i32) - span;
    (i32::from(safe_base) + offset).clamp(1, 127) as u8
}

pub fn expand_ratchet(
    base_event: &super::SolvedNoteEvent,
    ratchet_count: u8,
) -> Vec<super::SolvedNoteEvent> {
    let count = ratchet_count.clamp(1, 4);
    if count <= 1 {
        return vec![base_event.clone()];
    }
    let total_ticks = base_event.duration_ticks.get();
    let sub_ticks = (total_ticks / u64::from(count)).max(1);
    let mut out = Vec::with_capacity(usize::from(count));
    for idx in 0..count {
        let start = base_event
            .tick
            .get()
            .saturating_add(sub_ticks.saturating_mul(u64::from(idx)));
        let dur_raw = if idx + 1 == count {
            total_ticks
                .saturating_sub(sub_ticks.saturating_mul(u64::from(idx)))
                .max(1)
        } else {
            sub_ticks.max(1)
        };
        let duration_ticks = TickDuration::new(dur_raw)
            .unwrap_or_else(|_| TickDuration::from_non_zero(std::num::NonZeroU64::MIN));
        let vel_decay = idx.saturating_mul(4);
        out.push(super::SolvedNoteEvent {
            lane_index: base_event.lane_index,
            bar_index: base_event.bar_index,
            step_index: base_event.step_index,
            tick: Tick::new(start),
            duration_ticks,
            pitch: base_event.pitch,
            velocity: base_event.velocity.saturating_sub(vel_decay).max(1),
            ratchet_index: idx,
            ratchet_count: count,
            probability_hit: base_event.probability_hit,
            micro_offset_ticks: base_event.micro_offset_ticks,
        });
    }
    out
}
