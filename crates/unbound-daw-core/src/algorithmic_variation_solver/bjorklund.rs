pub fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

pub fn bjorklund_pattern(pulses: usize, steps: usize) -> Result<Vec<bool>, super::SolverError> {
    if steps == 0 || steps > super::MAX_EUCLIDEAN_STEPS {
        return Err(super::SolverError::InvalidSteps { steps });
    }
    if pulses > steps {
        return Err(super::SolverError::InvalidPulses { pulses, steps });
    }
    if pulses == 0 {
        return Ok(vec![false; steps]);
    }
    if pulses == steps {
        return Ok(vec![true; steps]);
    }

    let mut pattern: Vec<Vec<bool>> = (0..pulses).map(|_| vec![true]).collect();
    let mut remainder: Vec<Vec<bool>> = (0..(steps - pulses)).map(|_| vec![false]).collect();

    while remainder.len() > 1 {
        let pair_count = pattern.len().min(remainder.len());
        let mut next_pattern: Vec<Vec<bool>> = Vec::with_capacity(pair_count);
        for i in 0..pair_count {
            let mut combined = pattern[i].clone();
            combined.extend_from_slice(&remainder[i]);
            next_pattern.push(combined);
        }

        let mut next_remainder: Vec<Vec<bool>> = Vec::new();
        if pattern.len() > pair_count {
            next_remainder.extend_from_slice(&pattern[pair_count..]);
        } else if remainder.len() > pair_count {
            next_remainder.extend_from_slice(&remainder[pair_count..]);
        }

        pattern = next_pattern;
        remainder = next_remainder;
    }

    let mut out = Vec::with_capacity(steps);
    for group in pattern {
        out.extend(group);
    }
    for group in remainder {
        out.extend(group);
    }
    Ok(out)
}

pub fn rotate_pattern(pattern: &[bool], rotation: usize) -> Vec<bool> {
    let len = pattern.len();
    if len == 0 {
        return Vec::new();
    }
    let shift = rotation % len;
    if shift == 0 {
        return pattern.to_vec();
    }
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let src = (i + len - shift) % len;
        out.push(pattern[src]);
    }
    out
}

pub fn bjorklund_rotated(
    pulses: usize,
    steps: usize,
    rotation: usize,
) -> Result<Vec<bool>, super::SolverError> {
    let base = bjorklund_pattern(pulses, steps)?;
    Ok(rotate_pattern(&base, rotation))
}

pub fn compute_accent_mask(
    pattern: &[bool],
    extra_accents: &std::collections::BTreeSet<usize>,
) -> Vec<bool> {
    let mut accents = vec![false; pattern.len()];
    for (idx, active) in pattern.iter().copied().enumerate() {
        if active && (idx == 0 || extra_accents.contains(&idx)) {
            accents[idx] = true;
        }
    }
    accents
}
