use super::markov_walker::SplitMix64;

pub fn derive_lane_seed(
    master_seed: u64,
    lane_idx: u8,
    bar_index: u32,
    variation_slot: super::VariationSlotId,
) -> u64 {
    let mut bytes = [0u8; 14];
    bytes[0..8].copy_from_slice(&master_seed.to_le_bytes());
    bytes[8] = lane_idx;
    bytes[9..13].copy_from_slice(&bar_index.to_le_bytes());
    bytes[13] = variation_slot.as_u8();
    crate::autosave::fnv1a_64(&bytes)
}

pub const fn effective_evolution_bar(bar_index: u32, evolution_cycle_bars: u32) -> u32 {
    if evolution_cycle_bars == 0 {
        bar_index
    } else {
        bar_index % evolution_cycle_bars
    }
}

pub fn effective_mutation_amount(
    base_mutation: f32,
    bar_index: u32,
    evolution: &super::EvolutionInput,
) -> f32 {
    let clamped_base = if base_mutation.is_finite() {
        base_mutation.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let drift = if evolution.drift_strength.is_finite() {
        evolution.drift_strength.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if evolution.evolution_cycle_bars <= 1 || drift <= 0.0 {
        return clamped_base;
    }
    let pos = effective_evolution_bar(bar_index, evolution.evolution_cycle_bars);
    let phase = (pos as f32) / ((evolution.evolution_cycle_bars - 1) as f32);
    (clamped_base + phase * drift * (1.0 - clamped_base)).clamp(0.0, 1.0)
}

pub fn mutate_rhythm_pattern(
    base: &[bool],
    mutation_amount: f32,
    freeze_rhythm: bool,
    rng: &mut SplitMix64,
) -> Vec<bool> {
    if freeze_rhythm || mutation_amount <= 0.0 || !mutation_amount.is_finite() {
        return base.to_vec();
    }
    let p = mutation_amount.clamp(0.0, 1.0);
    let mut out = base.to_vec();
    for step in &mut out {
        if rng.next_f32_unit() < p * 0.5 {
            *step = !*step;
        }
    }
    out
}

pub fn mutate_pitch_offset(mutation_amount: f32, freeze_pitch: bool, rng: &mut SplitMix64) -> i32 {
    if freeze_pitch || mutation_amount <= 0.0 || !mutation_amount.is_finite() {
        return 0;
    }
    let p = mutation_amount.clamp(0.0, 1.0);
    if rng.next_f32_unit() >= p {
        return 0;
    }
    let span = ((p * 12.0).round() as i32).max(1);
    let raw = (rng.next_u64() % ((span as u64) * 2 + 1)) as i32;
    raw - span
}

pub fn mutate_velocity(
    base_velocity: u8,
    mutation_amount: f32,
    freeze_velocity: bool,
    rng: &mut SplitMix64,
) -> u8 {
    let safe_base = base_velocity.clamp(1, 127);
    if freeze_velocity || mutation_amount <= 0.0 || !mutation_amount.is_finite() {
        return safe_base;
    }
    let p = mutation_amount.clamp(0.0, 1.0);
    let span = (p * 40.0).round() as i32;
    if span <= 0 {
        return safe_base;
    }
    let delta = ((rng.next_u64() % ((span as u64) * 2 + 1)) as i32) - span;
    (i32::from(safe_base) + delta).clamp(1, 127) as u8
}

pub fn mutate_probability(
    base_prob: f32,
    mutation_amount: f32,
    freeze_probability: bool,
    rng: &mut SplitMix64,
) -> f32 {
    let safe_base = if base_prob.is_finite() {
        base_prob.clamp(0.0, 1.0)
    } else {
        1.0
    };
    if freeze_probability || mutation_amount <= 0.0 || !mutation_amount.is_finite() {
        return safe_base;
    }
    let p = mutation_amount.clamp(0.0, 1.0);
    let delta = (rng.next_f32_unit() * 2.0 - 1.0) * p * 0.5;
    (safe_base + delta).clamp(0.0, 1.0)
}
