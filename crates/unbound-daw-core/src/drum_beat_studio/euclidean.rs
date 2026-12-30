use crate::drum_beat_studio::{
    BeatStepCell, DrumBeatStudioError, EuclideanConfig, MAX_STEP_COUNT, PadStepLane,
};

pub fn generate_euclidean_pattern(
    steps: u8,
    pulses: u8,
    rotation: u8,
) -> Result<Vec<bool>, DrumBeatStudioError> {
    if steps == 0 || steps > MAX_STEP_COUNT {
        return Err(DrumBeatStudioError::InvalidEuclideanSteps(steps));
    }
    if pulses > steps {
        return Err(DrumBeatStudioError::InvalidEuclideanPulses { steps, pulses });
    }
    if rotation >= steps {
        return Err(DrumBeatStudioError::InvalidEuclideanRotation { steps, rotation });
    }

    let total = usize::from(steps);
    let k = usize::from(pulses);
    if k == 0 {
        return Ok(vec![false; total]);
    }
    if k == total {
        return Ok(vec![true; total]);
    }

    let mut groups: Vec<Vec<bool>> = (0..k).map(|_| vec![true]).collect();
    let mut remainders: Vec<Vec<bool>> = (0..(total - k)).map(|_| vec![false]).collect();

    while remainders.len() > 1 {
        let pair_count = groups.len().min(remainders.len());
        let mut next_groups = Vec::with_capacity(pair_count);
        let mut next_remainders = Vec::new();

        for i in 0..pair_count {
            let mut combined = Vec::with_capacity(groups[i].len() + remainders[i].len());
            combined.extend_from_slice(&groups[i]);
            combined.extend_from_slice(&remainders[i]);
            next_groups.push(combined);
        }

        if groups.len() > pair_count {
            next_remainders.extend_from_slice(&groups[pair_count..]);
        } else if remainders.len() > pair_count {
            next_remainders.extend_from_slice(&remainders[pair_count..]);
        }

        groups = next_groups;
        remainders = next_remainders;
    }

    let mut pattern = Vec::with_capacity(total);
    for group in groups {
        pattern.extend_from_slice(&group);
    }
    for rem in remainders {
        pattern.extend_from_slice(&rem);
    }

    if rotation > 0 {
        pattern.rotate_right(usize::from(rotation));
    }
    Ok(pattern)
}

pub fn apply_euclidean_to_lane(
    lane: &mut PadStepLane,
    config: EuclideanConfig,
    default_velocity: u8,
) -> Result<(), DrumBeatStudioError> {
    let pulses = generate_euclidean_pattern(config.steps, config.pulses, config.rotation)?;
    let vel = default_velocity.clamp(1, 127);
    let target_len = pulses.len();
    if lane.steps.len() < target_len {
        lane.steps.resize_with(target_len, BeatStepCell::default);
    }
    for (idx, is_active) in pulses.into_iter().enumerate() {
        if let Some(cell) = lane.steps.get_mut(idx) {
            cell.active = is_active;
            if is_active && cell.velocity == 0 {
                cell.velocity = vel;
            }
        }
    }
    lane.euclidean = Some(config);
    Ok(())
}
