use crate::drum_beat_studio::{
    DrumPadSpec, RoundRobinMode, SelectedSampleSlot, VelocitySampleLayer,
};

pub fn splitmix64(mut state: u64) -> u64 {
    state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

pub fn select_sample_slot(
    pad: &DrumPadSpec,
    velocity: u8,
    rr_counter: u64,
    seed: u64,
) -> Option<SelectedSampleSlot> {
    if velocity == 0 || velocity > 127 || pad.velocity_layers.is_empty() {
        return None;
    }

    let mut matched_layers: Vec<(usize, &VelocitySampleLayer)> = pad
        .velocity_layers
        .iter()
        .enumerate()
        .filter(|(_, layer)| {
            layer.matches_velocity(velocity) && !layer.round_robin_slots.is_empty()
        })
        .collect();

    if matched_layers.is_empty() {
        return None;
    }

    if pad.round_robin_mode == RoundRobinMode::Off {
        matched_layers.sort_by_key(|(idx, layer)| (layer.span(), *idx));
        let (layer_idx, layer) = matched_layers.first().copied()?;
        let slot = layer.round_robin_slots.first()?;
        let effective_gain_db_centi = pad
            .gain_db_centi
            .saturating_add(layer.gain_db_centi)
            .saturating_add(slot.gain_db_centi);
        return Some(SelectedSampleSlot {
            layer_index: u16::try_from(layer_idx).unwrap_or(u16::MAX),
            rr_slot_index: 0,
            slot: slot.clone(),
            effective_gain_db_centi,
        });
    }

    let mut candidates: Vec<(usize, usize, &VelocitySampleLayer)> = Vec::new();
    for (layer_idx, layer) in matched_layers {
        for slot_idx in 0..layer.round_robin_slots.len() {
            candidates.push((layer_idx, slot_idx, layer));
        }
    }

    let candidate_count = candidates.len();
    if candidate_count == 0 {
        return None;
    }

    let chosen_index = match pad.round_robin_mode {
        RoundRobinMode::Off => 0,
        RoundRobinMode::Cycle => (rr_counter as usize) % candidate_count,
        RoundRobinMode::PingPong => {
            if candidate_count == 1 {
                0
            } else {
                let period = 2 * (candidate_count - 1);
                let phase = (rr_counter as usize) % period;
                if phase < candidate_count {
                    phase
                } else {
                    period - phase
                }
            }
        }
        RoundRobinMode::DeterministicRandom => {
            let mixed = seed
                ^ rr_counter.wrapping_mul(0x9E37_79B9_7F4A_7C15)
                ^ (u64::from(pad.id.get()) << 32)
                ^ u64::from(velocity);
            (splitmix64(mixed) as usize) % candidate_count
        }
    };

    let (layer_idx, slot_idx, layer) = candidates.get(chosen_index).copied()?;
    let slot = layer.round_robin_slots.get(slot_idx)?;
    let effective_gain_db_centi = pad
        .gain_db_centi
        .saturating_add(layer.gain_db_centi)
        .saturating_add(slot.gain_db_centi);

    Some(SelectedSampleSlot {
        layer_index: u16::try_from(layer_idx).unwrap_or(u16::MAX),
        rr_slot_index: u16::try_from(slot_idx).unwrap_or(u16::MAX),
        slot: slot.clone(),
        effective_gain_db_centi,
    })
}
