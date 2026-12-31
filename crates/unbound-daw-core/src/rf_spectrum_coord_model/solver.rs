use crate::rf_spectrum_coord_model::serialize::compute_plan_checksum;
use crate::rf_spectrum_coord_model::types::{
    AssignedCarrier, CoordinationRequest, FrequencyBandKhz, ImdCollision, ImdOrder,
    RF_SPECTRUM_SCHEMA_VERSION, RF_STEP_KHZ, RegulatoryRegion, RfDeviceClass, RfSpectrumError,
    RfSpectrumPlan, SpectrumScanPoint, TvExclusionRange,
};
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_NOISE_FLOOR_DBM: f32 = -105.0;
const DEFAULT_CARRIER_SPACING_KHZ: u32 = 350;
const DEFAULT_IMD_2TX_GUARD_KHZ: u32 = 100;
const DEFAULT_IMD_3TX_GUARD_KHZ: u32 = 50;

pub fn default_region_bands(region: RegulatoryRegion) -> BTreeMap<String, FrequencyBandKhz> {
    let mut bands = BTreeMap::new();
    match region {
        RegulatoryRegion::ChinaSrrc => {
            bands.insert(
                "cn_uhf_470_698".to_string(),
                FrequencyBandKhz {
                    id: "cn_uhf_470_698".to_string(),
                    start_khz: 470_000,
                    end_khz: 698_000,
                    tv_channel_width_khz: 8_000,
                },
            );
            bands.insert(
                "cn_uhf_470_606".to_string(),
                FrequencyBandKhz {
                    id: "cn_uhf_470_606".to_string(),
                    start_khz: 470_000,
                    end_khz: 606_000,
                    tv_channel_width_khz: 8_000,
                },
            );
            bands.insert(
                "cn_uhf_606_698".to_string(),
                FrequencyBandKhz {
                    id: "cn_uhf_606_698".to_string(),
                    start_khz: 606_000,
                    end_khz: 698_000,
                    tv_channel_width_khz: 8_000,
                },
            );
        }
        RegulatoryRegion::UsFcc => {
            bands.insert(
                "us_uhf_470_608".to_string(),
                FrequencyBandKhz {
                    id: "us_uhf_470_608".to_string(),
                    start_khz: 470_000,
                    end_khz: 608_000,
                    tv_channel_width_khz: 6_000,
                },
            );
            bands.insert(
                "us_guard_614_616".to_string(),
                FrequencyBandKhz {
                    id: "us_guard_614_616".to_string(),
                    start_khz: 614_000,
                    end_khz: 616_000,
                    tv_channel_width_khz: 6_000,
                },
            );
            bands.insert(
                "us_duplex_657_663".to_string(),
                FrequencyBandKhz {
                    id: "us_duplex_657_663".to_string(),
                    start_khz: 657_000,
                    end_khz: 663_000,
                    tv_channel_width_khz: 6_000,
                },
            );
        }
        RegulatoryRegion::EuEtsi => {
            bands.insert(
                "eu_uhf_470_694".to_string(),
                FrequencyBandKhz {
                    id: "eu_uhf_470_694".to_string(),
                    start_khz: 470_000,
                    end_khz: 694_000,
                    tv_channel_width_khz: 8_000,
                },
            );
            bands.insert(
                "eu_duplex_823_832".to_string(),
                FrequencyBandKhz {
                    id: "eu_duplex_823_832".to_string(),
                    start_khz: 823_000,
                    end_khz: 832_000,
                    tv_channel_width_khz: 8_000,
                },
            );
            bands.insert(
                "eu_ism_863_865".to_string(),
                FrequencyBandKhz {
                    id: "eu_ism_863_865".to_string(),
                    start_khz: 863_000,
                    end_khz: 865_000,
                    tv_channel_width_khz: 8_000,
                },
            );
        }
        RegulatoryRegion::Custom => {}
    }
    bands
}

pub fn occupied_tv_channels(exclusions: &[TvExclusionRange]) -> BTreeSet<u16> {
    let mut set = BTreeSet::new();
    for item in exclusions {
        set.insert(item.channel_number);
    }
    set
}

fn check_scan_points_finite(
    scan_points: &[SpectrumScanPoint],
) -> Result<Vec<SpectrumScanPoint>, RfSpectrumError> {
    let mut sorted = Vec::with_capacity(scan_points.len());
    for point in scan_points {
        if !point.noise_floor_dbm.is_finite() {
            return Err(RfSpectrumError::NonFiniteScanSample);
        }
        sorted.push(point.clone());
    }
    sorted.sort_by_key(|p| p.freq_khz);
    Ok(sorted)
}

fn interpolate_noise_dbm(freq_khz: u32, sorted_scan: &[SpectrumScanPoint]) -> f32 {
    let Some(first) = sorted_scan.first() else {
        return DEFAULT_NOISE_FLOOR_DBM;
    };
    let Some(last) = sorted_scan.last() else {
        return DEFAULT_NOISE_FLOOR_DBM;
    };
    if freq_khz <= first.freq_khz {
        return first.noise_floor_dbm;
    }
    if freq_khz >= last.freq_khz {
        return last.noise_floor_dbm;
    }
    let idx = sorted_scan.partition_point(|p| p.freq_khz < freq_khz);
    if idx == 0 {
        return first.noise_floor_dbm;
    }
    if idx >= sorted_scan.len() {
        return last.noise_floor_dbm;
    }
    let right = &sorted_scan[idx];
    if right.freq_khz == freq_khz {
        return right.noise_floor_dbm;
    }
    let left = &sorted_scan[idx - 1];
    let span = (right.freq_khz as f64) - (left.freq_khz as f64);
    if span <= 0.0 {
        return left.noise_floor_dbm;
    }
    let t = ((freq_khz as f64) - (left.freq_khz as f64)) / span;
    ((left.noise_floor_dbm as f64)
        + t * ((right.noise_floor_dbm as f64) - (left.noise_floor_dbm as f64))) as f32
}

fn is_in_exclusion(freq_khz: u32, exclusions: &[TvExclusionRange]) -> bool {
    exclusions
        .iter()
        .any(|ex| freq_khz >= ex.start_khz && freq_khz <= ex.end_khz)
}

fn candidate_grid_for_band(
    band: &FrequencyBandKhz,
    max_noise_dbm: f32,
    exclusions: &[TvExclusionRange],
    sorted_scan: &[SpectrumScanPoint],
) -> Vec<(u32, f32)> {
    let aligned_start = band.start_khz.div_ceil(RF_STEP_KHZ) * RF_STEP_KHZ;
    if aligned_start > band.end_khz {
        return Vec::new();
    }
    let mut grid = Vec::new();
    let mut freq = aligned_start;
    while freq <= band.end_khz {
        if !is_in_exclusion(freq, exclusions) {
            let noise = interpolate_noise_dbm(freq, sorted_scan);
            if noise <= max_noise_dbm {
                grid.push((freq, noise));
            }
        }
        match freq.checked_add(RF_STEP_KHZ) {
            Some(next) => freq = next,
            None => break,
        }
    }
    grid
}

fn gcd_usize(mut a: usize, mut b: usize) -> usize {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

fn coprime_stride(len: usize, attempt: usize) -> usize {
    if len <= 1 || attempt == 0 {
        return 1;
    }
    let mut step = match attempt {
        1 => (len * 618 / 1000).max(1),
        2 => (len * 382 / 1000).max(1),
        3 => (len / 7).max(1),
        _ => 1,
    };
    while gcd_usize(step, len) != 1 {
        step += 1;
        if step >= len {
            return 1;
        }
    }
    step
}

fn record_victims(
    sorted_carriers: &[&AssignedCarrier],
    order: ImdOrder,
    product_freq: i64,
    guard_khz: u64,
    excluded_indices: &[usize],
    source_ids: &[&str],
    collisions: &mut Vec<ImdCollision>,
) {
    if product_freq <= 0 || product_freq > u32::MAX as i64 {
        return;
    }
    let low = (product_freq - guard_khz as i64).max(0) as u32;
    let high = (product_freq + guard_khz as i64).min(u32::MAX as i64) as u32;
    let start_idx = sorted_carriers.partition_point(|c| c.freq_khz < low);
    let mut v_idx = start_idx;
    while v_idx < sorted_carriers.len() {
        let victim = sorted_carriers[v_idx];
        if victim.freq_khz > high {
            break;
        }
        if !excluded_indices.contains(&v_idx) {
            let delta = (product_freq - victim.freq_khz as i64).unsigned_abs();
            if delta <= guard_khz {
                let mut src_vec: Vec<String> =
                    source_ids.iter().map(|s| (*s).to_string()).collect();
                src_vec.sort();
                collisions.push(ImdCollision {
                    order,
                    product_freq_khz: product_freq as u32,
                    victim_channel_id: victim.channel_id.clone(),
                    victim_freq_khz: victim.freq_khz,
                    source_channel_ids: src_vec,
                    delta_khz: delta as u32,
                });
            }
        }
        v_idx += 1;
    }
}

pub fn compute_imd_products(
    carriers: &[AssignedCarrier],
    guard_2tx_khz: u32,
    guard_3tx_khz: u32,
) -> Vec<ImdCollision> {
    let mut sorted: Vec<&AssignedCarrier> = carriers.iter().collect();
    sorted.sort_by(|a, b| {
        a.freq_khz
            .cmp(&b.freq_khz)
            .then_with(|| a.channel_id.cmp(&b.channel_id))
    });
    let n = sorted.len();
    let g2 = guard_2tx_khz as u64;
    let g3 = guard_3tx_khz as u64;
    let mut collisions = Vec::new();

    for a in 0..n {
        let fa = sorted[a].freq_khz as i64;
        for b in 0..n {
            if a == b {
                continue;
            }
            let fb = sorted[b].freq_khz as i64;
            let prod = 2 * fa - fb;
            record_victims(
                &sorted,
                ImdOrder::TwoTxThirdOrder,
                prod,
                g2,
                &[a, b],
                &[sorted[a].channel_id.as_str(), sorted[b].channel_id.as_str()],
                &mut collisions,
            );
        }
    }

    for i in 0..n {
        let fi = sorted[i].freq_khz as i64;
        for j in (i + 1)..n {
            let fj = sorted[j].freq_khz as i64;
            let sum_ij = fi + fj;
            for k in 0..n {
                if k == i || k == j {
                    continue;
                }
                let fk = sorted[k].freq_khz as i64;
                let prod = sum_ij - fk;
                record_victims(
                    &sorted,
                    ImdOrder::ThreeTxThirdOrder,
                    prod,
                    g3,
                    &[i, j, k],
                    &[
                        sorted[i].channel_id.as_str(),
                        sorted[j].channel_id.as_str(),
                        sorted[k].channel_id.as_str(),
                    ],
                    &mut collisions,
                );
            }
        }
    }

    collisions.sort_by(|a, b| {
        a.order
            .cmp(&b.order)
            .then_with(|| a.product_freq_khz.cmp(&b.product_freq_khz))
            .then_with(|| a.victim_channel_id.cmp(&b.victim_channel_id))
            .then_with(|| a.source_channel_ids.cmp(&b.source_channel_ids))
    });
    collisions
}

pub fn validate_plan_conflicts(plan: &RfSpectrumPlan) -> Vec<ImdCollision> {
    let mut combined = Vec::with_capacity(plan.assigned.len() + plan.backup_spares.len());
    combined.extend(plan.assigned.iter().cloned());
    combined.extend(plan.backup_spares.iter().cloned());
    let (guard_2tx, guard_3tx) = if plan.requests.is_empty() {
        (DEFAULT_IMD_2TX_GUARD_KHZ, DEFAULT_IMD_3TX_GUARD_KHZ)
    } else {
        let mut g2 = 0u32;
        let mut g3 = 0u32;
        for req in &plan.requests {
            g2 = g2.max(req.imd_2tx_guard_khz);
            g3 = g3.max(req.imd_3tx_guard_khz);
        }
        (g2, g3)
    };
    compute_imd_products(&combined, guard_2tx, guard_3tx)
}

#[derive(Clone)]
struct PlacedCarrier {
    freq_khz: u32,
    min_spacing_khz: u32,
}

fn check_candidate_against_placed(
    cand: u32,
    cand_spacing: u32,
    cand_g2: u64,
    cand_g3: u64,
    placed: &[PlacedCarrier],
) -> bool {
    let fc = cand as i64;
    let n = placed.len();

    for p in placed {
        let min_sp = cand_spacing.max(p.min_spacing_khz) as u64;
        if (fc - p.freq_khz as i64).unsigned_abs() < min_sp {
            return false;
        }
    }

    for a in 0..n {
        let fa = placed[a].freq_khz as i64;
        for b in 0..n {
            if a == b {
                continue;
            }
            let fb = placed[b].freq_khz as i64;
            let prod = 2 * fa - fb;
            if prod > 0 && (prod - fc).unsigned_abs() <= cand_g2 {
                return false;
            }
        }
    }

    for a in 0..n {
        let fa = placed[a].freq_khz as i64;
        let p_ca = 2 * fc - fa;
        let p_ac = 2 * fa - fc;
        for (v_idx, victim) in placed.iter().enumerate() {
            if v_idx == a {
                continue;
            }
            let fv = victim.freq_khz as i64;
            if p_ca > 0 && (p_ca - fv).unsigned_abs() <= cand_g2 {
                return false;
            }
            if p_ac > 0 && (p_ac - fv).unsigned_abs() <= cand_g2 {
                return false;
            }
        }
    }

    if cand_g3 > 0 && n >= 3 {
        for i in 0..n {
            let fi = placed[i].freq_khz as i64;
            for j in (i + 1)..n {
                let fj = placed[j].freq_khz as i64;
                let sum_ij = fi + fj;
                for k in 0..n {
                    if k == i || k == j {
                        continue;
                    }
                    let fk = placed[k].freq_khz as i64;
                    let prod = sum_ij - fk;
                    if prod > 0 && (prod - fc).unsigned_abs() <= cand_g3 {
                        return false;
                    }
                }
            }
        }
    }

    if cand_g3 > 0 && n >= 3 {
        for i in 0..n {
            let fi = placed[i].freq_khz as i64;
            for j in (i + 1)..n {
                let fj = placed[j].freq_khz as i64;
                let p_ij_c = fi + fj - fc;
                let p_ci_j = fc + fi - fj;
                let p_cj_i = fc + fj - fi;
                for (v_idx, victim) in placed.iter().enumerate() {
                    if v_idx == i || v_idx == j {
                        continue;
                    }
                    let fv = victim.freq_khz as i64;
                    if p_ij_c > 0 && (p_ij_c - fv).unsigned_abs() <= cand_g3 {
                        return false;
                    }
                    if p_ci_j > 0 && (p_ci_j - fv).unsigned_abs() <= cand_g3 {
                        return false;
                    }
                    if p_cj_i > 0 && (p_cj_i - fv).unsigned_abs() <= cand_g3 {
                        return false;
                    }
                }
            }
        }
    }

    true
}

fn find_candidate_in_grid(
    grid: &[(u32, f32)],
    min_spacing: u32,
    g2: u64,
    g3: u64,
    placed: &[PlacedCarrier],
    attempt: usize,
) -> Option<(u32, f32)> {
    let len = grid.len();
    if len == 0 {
        return None;
    }
    let stride = coprime_stride(len, attempt);
    let offset = (attempt
        .saturating_mul(997)
        .saturating_add(placed.len().saturating_mul(131)))
        % len;
    for step_idx in 0..len {
        let idx = (offset + step_idx.saturating_mul(stride)) % len;
        let (freq, noise) = grid[idx];
        if check_candidate_against_placed(freq, min_spacing, g2, g3, placed) {
            return Some((freq, noise));
        }
    }
    None
}

fn try_solve_with_attempt(
    plan: &RfSpectrumPlan,
    ordered_requests: &[&CoordinationRequest],
    band_grids: &BTreeMap<String, Vec<(u32, f32)>>,
    sorted_scan: &[SpectrumScanPoint],
    global_g2: u64,
    global_g3: u64,
    max_spacing: u32,
    requested_backup_count: usize,
    attempt: usize,
) -> Result<(Vec<AssignedCarrier>, Vec<AssignedCarrier>), RfSpectrumError> {
    let mut placed: Vec<PlacedCarrier> =
        Vec::with_capacity(plan.requests.len() + requested_backup_count);
    let mut assigned: Vec<AssignedCarrier> = Vec::with_capacity(plan.requests.len());

    for req in ordered_requests {
        let Some(band) = plan.bands.get(&req.band_id) else {
            return Err(RfSpectrumError::UnknownBand {
                band_id: req.band_id.clone(),
            });
        };
        if let Some(locked_freq) = req.locked_freq_khz {
            if locked_freq < band.start_khz
                || locked_freq > band.end_khz
                || is_in_exclusion(locked_freq, &plan.tv_exclusions)
            {
                return Err(RfSpectrumError::LockedFrequencyBlocked {
                    channel_id: req.channel_id.clone(),
                    freq_khz: locked_freq,
                });
            }
            let noise = interpolate_noise_dbm(locked_freq, sorted_scan);
            placed.push(PlacedCarrier {
                freq_khz: locked_freq,
                min_spacing_khz: req.min_carrier_spacing_khz,
            });
            assigned.push(AssignedCarrier {
                channel_id: req.channel_id.clone(),
                label: req.label.clone(),
                device_class: req.device_class,
                freq_khz: locked_freq,
                estimated_noise_dbm: noise,
                is_backup_spare: false,
            });
        } else {
            let Some(grid) = band_grids.get(&req.band_id) else {
                return Err(RfSpectrumError::UnknownBand {
                    band_id: req.band_id.clone(),
                });
            };
            let g2 = global_g2.max(req.imd_2tx_guard_khz as u64);
            let g3 = global_g3.max(req.imd_3tx_guard_khz as u64);
            let Some((freq, noise)) =
                find_candidate_in_grid(grid, req.min_carrier_spacing_khz, g2, g3, &placed, attempt)
            else {
                return Err(RfSpectrumError::CoordinationInfeasible {
                    channel_id: req.channel_id.clone(),
                });
            };
            placed.push(PlacedCarrier {
                freq_khz: freq,
                min_spacing_khz: req.min_carrier_spacing_khz,
            });
            assigned.push(AssignedCarrier {
                channel_id: req.channel_id.clone(),
                label: req.label.clone(),
                device_class: req.device_class,
                freq_khz: freq,
                estimated_noise_dbm: noise,
                is_backup_spare: false,
            });
        }
    }

    let mut backup_spares: Vec<AssignedCarrier> = Vec::with_capacity(requested_backup_count);
    let band_ids: Vec<&String> = plan.bands.keys().collect();
    if requested_backup_count > 0 {
        if band_ids.is_empty() {
            return Err(RfSpectrumError::UnknownBand {
                band_id: "default".to_string(),
            });
        }
        for idx in 0..requested_backup_count {
            let spare_id = format!("spare_{:02}", idx + 1);
            let mut found = None;
            for offset in 0..band_ids.len() {
                let band_id = band_ids[(idx + offset) % band_ids.len()];
                if let Some(grid) = band_grids.get(band_id)
                    && let Some(res) = find_candidate_in_grid(
                        grid,
                        max_spacing,
                        global_g2,
                        global_g3,
                        &placed,
                        attempt,
                    )
                {
                    found = Some(res);
                    break;
                }
            }
            let Some((freq, noise)) = found else {
                return Err(RfSpectrumError::CoordinationInfeasible {
                    channel_id: spare_id,
                });
            };
            placed.push(PlacedCarrier {
                freq_khz: freq,
                min_spacing_khz: max_spacing,
            });
            backup_spares.push(AssignedCarrier {
                channel_id: spare_id,
                label: format!("热备频点 {:02}", idx + 1),
                device_class: RfDeviceClass::HandheldMic,
                freq_khz: freq,
                estimated_noise_dbm: noise,
                is_backup_spare: true,
            });
        }
    }

    Ok((assigned, backup_spares))
}

pub fn solve_spectrum_coordination(
    plan: &RfSpectrumPlan,
    requested_backup_count: usize,
) -> Result<RfSpectrumPlan, RfSpectrumError> {
    for band in plan.bands.values() {
        if band.start_khz >= band.end_khz {
            return Err(RfSpectrumError::InvalidBandRange {
                start_khz: band.start_khz,
                end_khz: band.end_khz,
            });
        }
    }
    if !plan.max_noise_threshold_dbm.is_finite() {
        return Err(RfSpectrumError::NonFiniteScanSample);
    }
    let sorted_scan = check_scan_points_finite(&plan.scan_points)?;

    let mut ordered_requests: Vec<&CoordinationRequest> = plan.requests.iter().collect();
    ordered_requests.sort_by(|a, b| {
        let a_locked = a.locked_freq_khz.is_some();
        let b_locked = b.locked_freq_khz.is_some();
        b_locked
            .cmp(&a_locked)
            .then_with(|| b.priority.cmp(&a.priority))
            .then_with(|| a.channel_id.cmp(&b.channel_id))
    });

    let mut global_g2 = 0u64;
    let mut global_g3 = 0u64;
    let mut max_spacing = DEFAULT_CARRIER_SPACING_KHZ;
    if plan.requests.is_empty() {
        global_g2 = DEFAULT_IMD_2TX_GUARD_KHZ as u64;
        global_g3 = DEFAULT_IMD_3TX_GUARD_KHZ as u64;
    } else {
        max_spacing = 0;
        for req in &plan.requests {
            global_g2 = global_g2.max(req.imd_2tx_guard_khz as u64);
            global_g3 = global_g3.max(req.imd_3tx_guard_khz as u64);
            max_spacing = max_spacing.max(req.min_carrier_spacing_khz);
        }
    }

    let mut band_grids: BTreeMap<String, Vec<(u32, f32)>> = BTreeMap::new();
    for (id, band) in &plan.bands {
        band_grids.insert(
            id.clone(),
            candidate_grid_for_band(
                band,
                plan.max_noise_threshold_dbm,
                &plan.tv_exclusions,
                &sorted_scan,
            ),
        );
    }

    let mut last_err = None;
    let mut solved_pair = None;
    for attempt in 0..4usize {
        match try_solve_with_attempt(
            plan,
            &ordered_requests,
            &band_grids,
            &sorted_scan,
            global_g2,
            global_g3,
            max_spacing,
            requested_backup_count,
            attempt,
        ) {
            Ok(pair) => {
                solved_pair = Some(pair);
                break;
            }
            Err(err @ RfSpectrumError::UnknownBand { .. })
            | Err(err @ RfSpectrumError::LockedFrequencyBlocked { .. })
            | Err(err @ RfSpectrumError::InvalidBandRange { .. })
            | Err(err @ RfSpectrumError::NonFiniteScanSample) => {
                return Err(err);
            }
            Err(err) => {
                last_err = Some(err);
            }
        }
    }

    let Some((mut assigned, mut backup_spares)) = solved_pair else {
        return Err(last_err.unwrap_or(RfSpectrumError::CoordinationInfeasible {
            channel_id: "unknown".to_string(),
        }));
    };

    assigned.sort_by(|a, b| {
        a.freq_khz
            .cmp(&b.freq_khz)
            .then_with(|| a.channel_id.cmp(&b.channel_id))
    });
    backup_spares.sort_by(|a, b| {
        a.freq_khz
            .cmp(&b.freq_khz)
            .then_with(|| a.channel_id.cmp(&b.channel_id))
    });

    let mut result = RfSpectrumPlan {
        schema_version: RF_SPECTRUM_SCHEMA_VERSION,
        region: plan.region,
        max_noise_threshold_dbm: plan.max_noise_threshold_dbm,
        bands: plan.bands.clone(),
        tv_exclusions: plan.tv_exclusions.clone(),
        scan_points: sorted_scan,
        requests: plan.requests.clone(),
        assigned,
        backup_spares,
        checksum_fnv1a_64: 0,
    };
    result.checksum_fnv1a_64 = compute_plan_checksum(&result);
    Ok(result)
}
