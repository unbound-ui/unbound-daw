use super::types::{FoleyLayerRole, ParamJitterRange, RandomDistributionKind};

pub(crate) const LOCKED_LAYER_SEED_DOMAIN: u64 = 0x464F_4C45_595F_4C4B;
pub(crate) const SLOT_PITCH: u64 = 1;
pub(crate) const SLOT_GAIN: u64 = 2;
pub(crate) const SLOT_TIME: u64 = 3;
pub(crate) const SLOT_CUTOFF: u64 = 4;
pub(crate) const SLOT_POOL: u64 = 5;

pub const fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

pub const fn next_master_seed(current_seed: u64) -> u64 {
    let candidate = splitmix64(current_seed.wrapping_add(0x517C_C1B7_2722_0A95));
    if candidate == current_seed {
        splitmix64(candidate.wrapping_add(1))
    } else {
        candidate
    }
}

pub const fn derive_variation_seed(master_seed: u64, variation_index: u16, attempt: u32) -> u64 {
    let s1 = splitmix64(master_seed ^ (variation_index as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93));
    splitmix64(s1 ^ (attempt as u64).wrapping_mul(0xA076_1D64_78BD_642F))
}

pub const fn derive_param_seed(
    master_seed: u64,
    variation_index: u16,
    role: FoleyLayerRole,
    param_slot: u64,
    attempt: u32,
    seed_locked: bool,
) -> u64 {
    let base_seed = if seed_locked {
        LOCKED_LAYER_SEED_DOMAIN
    } else {
        master_seed
    };
    let effective_attempt = if seed_locked { 0 } else { attempt as u64 };
    let h1 = splitmix64(base_seed.wrapping_add(param_slot.wrapping_mul(0x9E37_79B9_7F4A_7C15)));
    let h2 = splitmix64(h1 ^ (variation_index as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9));
    let h3 = splitmix64(h2 ^ ((role.as_index() as u64) + 1).wrapping_mul(0x94D0_49BB_1331_11EB));
    splitmix64(h3 ^ effective_attempt.wrapping_mul(0xA076_1D64_78BD_642F))
}

pub fn hash_to_unit_f64(hash: u64) -> f64 {
    let top53 = hash >> 11;
    (top53 as f64) * (1.0 / ((1u64 << 53) as f64))
}

pub fn sample_range_unit(range: ParamJitterRange, seed: u64) -> f64 {
    if !range.enabled || (range.max_delta - range.min_delta).abs() <= f64::EPSILON {
        return 0.0;
    }
    let u = match range.distribution {
        RandomDistributionKind::Uniform => hash_to_unit_f64(seed),
        RandomDistributionKind::TruncatedGaussian => {
            let u1 = hash_to_unit_f64(splitmix64(seed));
            let u2 = hash_to_unit_f64(splitmix64(seed.wrapping_add(1)));
            let u3 = hash_to_unit_f64(splitmix64(seed.wrapping_add(2)));
            ((u1 + u2 + u3) / 3.0).clamp(0.0, 1.0)
        }
    };
    range.min_delta + (range.max_delta - range.min_delta) * u
}

pub fn sample_stratified_range(
    range: ParamJitterRange,
    stratum_index: u16,
    stratum_count: u16,
    seed: u64,
) -> f64 {
    if !range.enabled || (range.max_delta - range.min_delta).abs() <= f64::EPSILON {
        return 0.0;
    }
    let total = stratum_count.max(1) as f64;
    let base_slot = (stratum_index % stratum_count.max(1)) as f64;
    let local_u = match range.distribution {
        RandomDistributionKind::Uniform => hash_to_unit_f64(seed),
        RandomDistributionKind::TruncatedGaussian => {
            let u1 = hash_to_unit_f64(splitmix64(seed));
            let u2 = hash_to_unit_f64(splitmix64(seed.wrapping_add(1)));
            let u3 = hash_to_unit_f64(splitmix64(seed.wrapping_add(2)));
            ((u1 + u2 + u3) / 3.0).clamp(0.0, 1.0)
        }
    };
    let stratified_u = ((base_slot + local_u) / total).clamp(0.0, 1.0);
    range.min_delta + (range.max_delta - range.min_delta) * stratified_u
}

pub fn sample_pool_index(
    pool_len: usize,
    fallback_index: usize,
    randomize: bool,
    seed: u64,
) -> usize {
    if pool_len == 0 {
        return 0;
    }
    if !randomize || pool_len == 1 {
        return fallback_index.min(pool_len - 1);
    }
    (seed as usize) % pool_len
}
