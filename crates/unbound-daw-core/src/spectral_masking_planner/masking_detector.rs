use serde::{Deserialize, Serialize};

use super::bark_grid::{band_centers_hz, compute_effective_masking_db};
use super::{MASKING_BAND_COUNT, MaskingPlannerConfig, SpectrumBandProfile};

pub const MILD_SEVERITY_THRESHOLD: f64 = 0.15;
pub const MODERATE_SEVERITY_THRESHOLD: f64 = 0.40;
pub const SEVERE_SEVERITY_THRESHOLD: f64 = 0.70;
pub const COLLISION_NORMALIZATION_DB: f64 = 24.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MaskingSeverity {
    Clear,
    Mild,
    Moderate,
    Severe,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MaskingCollisionBand {
    pub band_index: usize,
    pub center_hz: f64,
    pub masking_overlap_db: f64,
    pub severity_norm: f64,
    pub severity: MaskingSeverity,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CollisionCluster {
    pub start_band: usize,
    pub end_band: usize,
    pub peak_band: usize,
    pub center_hz: f64,
    pub max_severity_norm: f64,
    pub max_overlap_db: f64,
    pub max_crest_db: f64,
    pub severity: MaskingSeverity,
}

pub fn classify_severity(severity_norm: f64) -> MaskingSeverity {
    if severity_norm >= SEVERE_SEVERITY_THRESHOLD {
        MaskingSeverity::Severe
    } else if severity_norm >= MODERATE_SEVERITY_THRESHOLD {
        MaskingSeverity::Moderate
    } else if severity_norm >= MILD_SEVERITY_THRESHOLD {
        MaskingSeverity::Mild
    } else {
        MaskingSeverity::Clear
    }
}

pub fn detect_masking_collisions(
    main_profile: &SpectrumBandProfile,
    sidechain_profile: Option<&SpectrumBandProfile>,
    config: &MaskingPlannerConfig,
) -> [MaskingCollisionBand; MASKING_BAND_COUNT] {
    let centers = band_centers_hz();
    let mut bands = [MaskingCollisionBand {
        band_index: 0,
        center_hz: centers[0],
        masking_overlap_db: 0.0,
        severity_norm: 0.0,
        severity: MaskingSeverity::Clear,
    }; MASKING_BAND_COUNT];

    let effective_masking =
        sidechain_profile.map(|sc| compute_effective_masking_db(&sc.band_energy_db));

    let mut idx = 0;
    while idx < MASKING_BAND_COUNT {
        let mut overlap_db = 0.0;
        let mut severity_norm = 0.0;

        if let (Some(sc), Some(m_sc)) = (sidechain_profile, effective_masking.as_ref()) {
            let e_main = main_profile.band_energy_db[idx];
            let e_sc = sc.band_energy_db[idx];
            let mask_level = m_sc[idx];
            if e_main > config.noise_floor_db && mask_level > config.noise_floor_db {
                let raw_overlap =
                    e_main + mask_level - 2.0 * config.noise_floor_db - (e_main - e_sc).abs();
                if raw_overlap > 0.0 {
                    overlap_db = raw_overlap;
                    severity_norm = (raw_overlap / COLLISION_NORMALIZATION_DB).clamp(0.0, 1.0);
                }
            }
        }

        bands[idx] = MaskingCollisionBand {
            band_index: idx,
            center_hz: centers[idx],
            masking_overlap_db: overlap_db,
            severity_norm,
            severity: classify_severity(severity_norm),
        };
        idx += 1;
    }

    bands
}

pub fn aggregate_collision_clusters(
    bands: &[MaskingCollisionBand; MASKING_BAND_COUNT],
    main_profile: &SpectrumBandProfile,
    sidechain_profile: Option<&SpectrumBandProfile>,
) -> Vec<CollisionCluster> {
    let mut clusters = Vec::new();
    let mut idx = 0;

    while idx < MASKING_BAND_COUNT {
        if bands[idx].severity == MaskingSeverity::Clear {
            idx += 1;
            continue;
        }

        let start = idx;
        let mut peak_band = idx;
        let mut max_sev = bands[idx].severity_norm;
        let mut max_overlap = bands[idx].masking_overlap_db;
        let mut max_crest = band_joint_crest_db(idx, main_profile, sidechain_profile);

        while idx + 1 < MASKING_BAND_COUNT && bands[idx + 1].severity != MaskingSeverity::Clear {
            idx += 1;
            let cand_sev = bands[idx].severity_norm;
            let cand_overlap = bands[idx].masking_overlap_db;
            if cand_sev > max_sev
                || ((cand_sev - max_sev).abs() <= 1e-12 && cand_overlap > max_overlap)
            {
                max_sev = cand_sev;
                max_overlap = cand_overlap;
                peak_band = idx;
            }
            let crest = band_joint_crest_db(idx, main_profile, sidechain_profile);
            if crest > max_crest {
                max_crest = crest;
            }
        }

        let end = idx;
        clusters.push(CollisionCluster {
            start_band: start,
            end_band: end,
            peak_band,
            center_hz: bands[peak_band].center_hz,
            max_severity_norm: max_sev,
            max_overlap_db: max_overlap,
            max_crest_db: max_crest,
            severity: classify_severity(max_sev),
        });
        idx += 1;
    }

    clusters
}

fn band_joint_crest_db(
    band_index: usize,
    main_profile: &SpectrumBandProfile,
    sidechain_profile: Option<&SpectrumBandProfile>,
) -> f64 {
    let main_crest = main_profile.band_crest_db[band_index];
    match sidechain_profile {
        Some(sc) => main_crest.max(sc.band_crest_db[band_index]),
        None => main_crest,
    }
}
