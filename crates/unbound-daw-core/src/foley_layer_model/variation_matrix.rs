use crate::bundle::sha256_hex;

use super::error::FoleyModelError;
use super::randomizer::{
    SLOT_CUTOFF, SLOT_GAIN, SLOT_PITCH, SLOT_POOL, SLOT_TIME, derive_param_seed,
    derive_variation_seed, sample_pool_index, sample_range_unit, sample_stratified_range,
};
use super::types::{
    FOLEY_LAYER_COUNT, FoleyLayerRole, FoleyLayerSpec, FoleyStudioDocument,
    MAX_CUTOFF_JITTER_OCTAVES, MAX_FILTER_CUTOFF_HZ, MAX_GAIN_JITTER_DB, MAX_LAYER_GAIN_DB,
    MAX_LAYER_OFFSET_MS, MAX_PITCH_JITTER_SEMITONES, MAX_TIME_JITTER_MS, MIN_CUTOFF_JITTER_OCTAVES,
    MIN_FILTER_CUTOFF_HZ, MIN_GAIN_JITTER_DB, MIN_LAYER_GAIN_DB, MIN_LAYER_OFFSET_MS,
    MIN_PITCH_JITTER_SEMITONES, MIN_TIME_JITTER_MS, ResolvedFoleyVariation, ResolvedLayerInstance,
};

const MAX_RESAMPLE_ATTEMPTS: u32 = 64;

pub(crate) fn resolve_single_variation(
    doc: &FoleyStudioDocument,
    variation_index: u16,
    attempt: u32,
) -> ResolvedFoleyVariation {
    resolve_with_strata(doc, variation_index, 1, None, attempt)
}

pub(crate) fn build_variation_matrix(
    doc: &FoleyStudioDocument,
    count: u16,
) -> Result<Vec<ResolvedFoleyVariation>, FoleyModelError> {
    let mut results = Vec::with_capacity(usize::from(count));
    let permutations = build_strata_permutations(doc.master_seed, count);
    let min_dist = doc.min_variation_distance;
    for idx in 0..count {
        let mut accepted: Option<ResolvedFoleyVariation> = None;
        for attempt in 0..MAX_RESAMPLE_ATTEMPTS {
            let candidate = resolve_with_strata(doc, idx, count, Some(&permutations), attempt);
            let far_enough = min_dist <= 0.0
                || results
                    .iter()
                    .all(|existing| variation_distance(existing, &candidate) >= min_dist);
            if far_enough {
                accepted = Some(candidate);
                break;
            }
        }
        if let Some(var) = accepted {
            results.push(var);
        } else {
            return Err(FoleyModelError::VariationDistanceUnsatisfied {
                count,
                min_distance: min_dist,
            });
        }
    }
    Ok(results)
}

pub fn variation_distance(a: &ResolvedFoleyVariation, b: &ResolvedFoleyVariation) -> f64 {
    let mut sum_sq = 0.0;
    let mut dims = 0.0;
    for idx in 0..FOLEY_LAYER_COUNT {
        let la = &a.layers[idx];
        let lb = &b.layers[idx];
        let dp = (la.effective_pitch_semitones - lb.effective_pitch_semitones)
            / (MAX_PITCH_JITTER_SEMITONES - MIN_PITCH_JITTER_SEMITONES);
        let dg = (la.effective_gain_db - lb.effective_gain_db)
            / (MAX_GAIN_JITTER_DB - MIN_GAIN_JITTER_DB);
        let dt = (la.effective_offset_ms - lb.effective_offset_ms)
            / (MAX_TIME_JITTER_MS - MIN_TIME_JITTER_MS);
        let ratio = (la.effective_filter_cutoff_hz / lb.effective_filter_cutoff_hz).max(1e-9);
        let dc = ratio.log2() / (MAX_CUTOFF_JITTER_OCTAVES - MIN_CUTOFF_JITTER_OCTAVES);
        sum_sq += dp * dp + dg * dg + dt * dt + dc * dc;
        dims += 4.0;
    }
    if dims <= 0.0 {
        0.0
    } else {
        (sum_sq / dims).sqrt() * 2.0
    }
}

fn resolve_with_strata(
    doc: &FoleyStudioDocument,
    variation_index: u16,
    stratum_count: u16,
    permutations: Option<&[[u16; FOLEY_LAYER_COUNT * 4]; 1]>,
    attempt: u32,
) -> ResolvedFoleyVariation {
    let derived_seed = derive_variation_seed(doc.master_seed, variation_index, attempt);
    let mut max_end_ms = 0.0_f64;
    let layers = std::array::from_fn(|idx| {
        let layer = &doc.layers[idx];
        let resolved = resolve_layer(
            doc,
            layer,
            variation_index,
            stratum_count,
            permutations,
            attempt,
        );
        if resolved.active {
            let clip_len = (layer.trim_end_ms - layer.trim_start_ms).max(0.0);
            let end_ms = resolved.effective_offset_ms.max(0.0) + clip_len;
            if end_ms > max_end_ms {
                max_end_ms = end_ms;
            }
        }
        resolved
    });
    let fingerprint_hex = compute_variation_fingerprint(variation_index, derived_seed, &layers);
    ResolvedFoleyVariation {
        variation_index,
        derived_seed,
        layers,
        total_duration_ms: max_end_ms,
        fingerprint_hex,
    }
}

fn resolve_layer(
    doc: &FoleyStudioDocument,
    layer: &FoleyLayerSpec,
    variation_index: u16,
    stratum_count: u16,
    permutations: Option<&[[u16; FOLEY_LAYER_COUNT * 4]; 1]>,
    attempt: u32,
) -> ResolvedLayerInstance {
    let role = layer.role;
    let locked = layer.randomize.seed_locked;
    let pitch_seed = derive_param_seed(
        doc.master_seed,
        variation_index,
        role,
        SLOT_PITCH,
        attempt,
        locked,
    );
    let gain_seed = derive_param_seed(
        doc.master_seed,
        variation_index,
        role,
        SLOT_GAIN,
        attempt,
        locked,
    );
    let time_seed = derive_param_seed(
        doc.master_seed,
        variation_index,
        role,
        SLOT_TIME,
        attempt,
        locked,
    );
    let cutoff_seed = derive_param_seed(
        doc.master_seed,
        variation_index,
        role,
        SLOT_CUTOFF,
        attempt,
        locked,
    );
    let pool_seed = derive_param_seed(
        doc.master_seed,
        variation_index,
        role,
        SLOT_POOL,
        attempt,
        locked,
    );

    let (pitch_delta, gain_delta, time_delta, cutoff_octaves) =
        if !locked && permutations.is_some() && stratum_count > 1 {
            let base_slot = role.as_index() * 4;
            let p_idx = stratum_for(variation_index, stratum_count, pitch_seed, base_slot);
            let g_idx = stratum_for(variation_index, stratum_count, gain_seed, base_slot + 1);
            let t_idx = stratum_for(variation_index, stratum_count, time_seed, base_slot + 2);
            let c_idx = stratum_for(variation_index, stratum_count, cutoff_seed, base_slot + 3);
            (
                sample_stratified_range(
                    layer.randomize.pitch_semitones,
                    p_idx,
                    stratum_count,
                    pitch_seed,
                ),
                sample_stratified_range(layer.randomize.gain_db, g_idx, stratum_count, gain_seed),
                sample_stratified_range(
                    layer.randomize.time_offset_ms,
                    t_idx,
                    stratum_count,
                    time_seed,
                ),
                sample_stratified_range(
                    layer.randomize.filter_cutoff_octaves,
                    c_idx,
                    stratum_count,
                    cutoff_seed,
                ),
            )
        } else {
            (
                sample_range_unit(layer.randomize.pitch_semitones, pitch_seed),
                sample_range_unit(layer.randomize.gain_db, gain_seed),
                sample_range_unit(layer.randomize.time_offset_ms, time_seed),
                sample_range_unit(layer.randomize.filter_cutoff_octaves, cutoff_seed),
            )
        };

    let selected_pool_index = sample_pool_index(
        layer.pool_assets.len(),
        layer.active_asset_index,
        layer.randomize.randomize_pool_asset,
        pool_seed,
    );
    let effective_offset_ms = (layer.sync_anchor_ms + layer.offset_ms + time_delta)
        .clamp(MIN_LAYER_OFFSET_MS, MAX_LAYER_OFFSET_MS);
    let effective_pitch_semitones = pitch_delta.clamp(-36.0, 36.0);
    let effective_gain_db =
        (layer.gain_db + gain_delta).clamp(MIN_LAYER_GAIN_DB - 36.0, MAX_LAYER_GAIN_DB);
    let effective_filter_cutoff_hz = (layer.filter_cutoff_hz * 2.0_f64.powf(cutoff_octaves))
        .clamp(MIN_FILTER_CUTOFF_HZ, MAX_FILTER_CUTOFF_HZ);

    ResolvedLayerInstance {
        role,
        active: doc.effective_layer_audible(role),
        selected_pool_index,
        effective_offset_ms,
        effective_pitch_semitones,
        effective_gain_db,
        effective_filter_cutoff_hz,
        fade_in_ms: layer.fade_in_ms,
        fade_out_ms: layer.fade_out_ms,
        polarity_invert: layer.polarity_invert,
    }
}

fn stratum_for(variation_index: u16, count: u16, seed: u64, dim: usize) -> u16 {
    let shift = ((seed ^ (dim as u64).wrapping_mul(0x9E37_79B9)) as u16) % count.max(1);
    let step = match count {
        0 | 1 => 1,
        _ => {
            let mut s = ((dim as u16) * 2 + 1) % count;
            while gcd_u16(s, count) != 1 {
                s = (s + 1) % count;
                if s == 0 {
                    s = 1;
                }
            }
            s
        }
    };
    (variation_index.wrapping_mul(step).wrapping_add(shift)) % count.max(1)
}

const fn gcd_u16(mut a: u16, mut b: u16) -> u16 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

fn build_strata_permutations(master_seed: u64, count: u16) -> [[u16; FOLEY_LAYER_COUNT * 4]; 1] {
    let mut out = [0u16; FOLEY_LAYER_COUNT * 4];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = ((master_seed.wrapping_add(i as u64)) % u64::from(count.max(1))) as u16;
    }
    [out]
}

fn compute_variation_fingerprint(
    variation_index: u16,
    derived_seed: u64,
    layers: &[ResolvedLayerInstance; FOLEY_LAYER_COUNT],
) -> String {
    let mut buf = Vec::with_capacity(256);
    buf.extend_from_slice(&variation_index.to_le_bytes());
    buf.extend_from_slice(&derived_seed.to_le_bytes());
    for layer in layers {
        buf.push(layer.role.as_index() as u8);
        buf.push(u8::from(layer.active));
        buf.extend_from_slice(&(layer.selected_pool_index as u64).to_le_bytes());
        buf.extend_from_slice(&canonical_f64_bits(layer.effective_offset_ms));
        buf.extend_from_slice(&canonical_f64_bits(layer.effective_pitch_semitones));
        buf.extend_from_slice(&canonical_f64_bits(layer.effective_gain_db));
        buf.extend_from_slice(&canonical_f64_bits(layer.effective_filter_cutoff_hz));
        buf.extend_from_slice(&canonical_f64_bits(layer.fade_in_ms));
        buf.extend_from_slice(&canonical_f64_bits(layer.fade_out_ms));
        buf.push(u8::from(layer.polarity_invert));
    }
    sha256_hex(&buf)
}

fn canonical_f64_bits(v: f64) -> [u8; 8] {
    let normalized = if v == 0.0 { 0.0 } else { v };
    normalized.to_le_bytes()
}

pub fn layer_role_order() -> [FoleyLayerRole; FOLEY_LAYER_COUNT] {
    FoleyLayerRole::ALL
}
