use serde::{Deserialize, Serialize};

use super::bark_grid::band_centers_hz;
use super::{MASKING_BAND_COUNT, MaskingPlannerConfig, SpectrumBandProfile};

const NEIGHBOR_HALF_WINDOW: usize = 3;
const MIN_SUGGESTED_Q: f64 = 2.5;
const MAX_SUGGESTED_Q: f64 = 12.0;
const MIN_DEPTH_DB: f64 = 1.5;
const MAX_DEPTH_DB: f64 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ResonanceHotspot {
    pub center_hz: f64,
    pub prominence_db: f64,
    pub suggested_q: f64,
    pub suggested_depth_db: f64,
}

pub fn diagnose_resonance_hotspots(
    main_profile: &SpectrumBandProfile,
    config: &MaskingPlannerConfig,
) -> Vec<ResonanceHotspot> {
    let centers = band_centers_hz();
    let energies = &main_profile.band_energy_db;
    let mut hotspots = Vec::new();

    let mut idx = 0;
    while idx < MASKING_BAND_COUNT {
        let energy = energies[idx];
        if energy <= config.noise_floor_db {
            idx += 1;
            continue;
        }

        let left_ok = idx == 0 || energy >= energies[idx - 1];
        let right_ok = idx + 1 == MASKING_BAND_COUNT || energy > energies[idx + 1];
        if !left_ok || !right_ok {
            idx += 1;
            continue;
        }

        let baseline = local_neighbor_median(energies, idx);
        let prominence = energy - baseline;
        if prominence >= config.resonance_prominence_threshold_db {
            let neighbor_spread = immediate_neighbor_elevation(energies, idx, baseline);
            let sharpness_factor =
                (1.0 - (neighbor_spread / prominence.max(1e-6)) * 0.55).clamp(0.45, 1.0);
            let suggested_q = ((3.5 + 0.45 * prominence) * sharpness_factor)
                .clamp(MIN_SUGGESTED_Q, MAX_SUGGESTED_Q);
            let suggested_depth_db = -(prominence * 0.65).clamp(MIN_DEPTH_DB, MAX_DEPTH_DB);

            hotspots.push(ResonanceHotspot {
                center_hz: centers[idx],
                prominence_db: prominence,
                suggested_q,
                suggested_depth_db,
            });
        }

        idx += 1;
    }

    hotspots.sort_by(|a, b| {
        b.prominence_db
            .total_cmp(&a.prominence_db)
            .then_with(|| a.center_hz.total_cmp(&b.center_hz))
    });

    hotspots
}

fn local_neighbor_median(energies: &[f64; MASKING_BAND_COUNT], center: usize) -> f64 {
    let start = center.saturating_sub(NEIGHBOR_HALF_WINDOW);
    let end = (center + NEIGHBOR_HALF_WINDOW).min(MASKING_BAND_COUNT - 1);
    let mut vals = [0.0; NEIGHBOR_HALF_WINDOW * 2];
    let mut count = 0usize;

    let mut idx = start;
    while idx <= end {
        if idx != center && count < vals.len() {
            vals[count] = energies[idx];
            count += 1;
        }
        idx += 1;
    }

    if count == 0 {
        return energies[center];
    }

    let slice = &mut vals[..count];
    slice.sort_by(f64::total_cmp);
    if count % 2 == 1 {
        slice[count / 2]
    } else {
        0.5 * (slice[count / 2 - 1] + slice[count / 2])
    }
}

fn immediate_neighbor_elevation(
    energies: &[f64; MASKING_BAND_COUNT],
    center: usize,
    baseline: f64,
) -> f64 {
    let mut sum = 0.0;
    let mut count = 0.0;
    if center > 0 {
        sum += (energies[center - 1] - baseline).max(0.0);
        count += 1.0;
    }
    if center + 1 < MASKING_BAND_COUNT {
        sum += (energies[center + 1] - baseline).max(0.0);
        count += 1.0;
    }
    if count > 0.0 { sum / count } else { 0.0 }
}
