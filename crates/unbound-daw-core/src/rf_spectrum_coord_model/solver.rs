use std::collections::{BTreeMap, BTreeSet};

use crate::rf_spectrum_coord_model::serialize::compute_plan_checksum;
use crate::rf_spectrum_coord_model::types::{
    AssignedCarrier, CoordinationRequest, FrequencyBandKhz, ImdCollision, ImdOrder, RF_STEP_KHZ,
    RegulatoryRegion, RfDeviceClass, RfSpectrumError, RfSpectrumPlan, SpectrumScanPoint,
    TvExclusionRange,
};

struct PlacedCarrier {
    freq_khz: u32,
    min_spacing_khz: u32,
}

pub fn default_region_bands(region: RegulatoryRegion) -> BTreeMap<String, FrequencyBandKhz> {
    let mut bands = BTreeMap::new();
    match region {
        RegulatoryRegion::ChinaSrrc => {
            bands.insert(
                "cn_uhf_470_566".to_string(),
                FrequencyBandKhz {
                    id: "cn_uhf_470_566".to_string(),
                    start_khz: 470_000,
                    end_khz: 566_000,
                    tv_channel_width_khz: 8_000,
                },
            );
            bands.insert(
                "cn_uhf_566_698".to_string(),
                FrequencyBandKhz {
                    id: "cn_uhf_566_698".to_string(),
                    start_khz: 566_000,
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
                "us_uhf_657_663".to_string(),
                FrequencyBandKhz {
                    id: "us_uhf_657_663".to_string(),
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
                "eu_uhf_823_832".to_string(),
                FrequencyBandKhz {
                    id: "eu_uhf_823_832".to_string(),
                    start_khz: 823_000,
                    end_khz: 832_000,
                    tv_channel_width_khz: 8_000,
                },
            );
        }
        RegulatoryRegion::Custom => {}
    }
    bands
}

pub fn occupied_tv_channels(exclusions: &[TvExclusionRange]) -> BTreeSet<u16> {
    exclusions
        .iter()
        .map(|entry| entry.channel_number)
        .collect()
}

pub(crate) fn validate_plan_inputs(plan: &RfSpectrumPlan) -> Result<(), RfSpectrumError> {
    if !plan.max_noise_threshold_dbm.is_finite() {
        return Err(RfSpectrumError::NonFiniteScanSample);
    }
    for band in plan.bands.values() {
        if band.start_khz >= band.end_khz {
            return Err(RfSpectrumError::InvalidBandRange {
                start_khz: band.start_khz,
                end_khz: band.end_khz,
            });
        }
    }
    for point in &plan.scan_points {
        if !point.noise_floor_dbm.is_finite() {
            return Err(RfSpectrumError::NonFiniteScanSample);
        }
    }
    Ok(())
}

fn is_in_tv_exclusion(freq_khz: u32, exclusions: &[TvExclusionRange]) -> bool {
    exclusions
        .iter()
        .any(|entry| freq_khz >= entry.start_khz && freq_khz <= entry.end_khz)
}

fn interpolate_noise_dbm(freq_khz: u32, sorted_scan: &[SpectrumScanPoint]) -> f32 {
    if sorted_scan.is_empty() {
        return -110.0;
    }
    if freq_khz <= sorted_scan[0].freq_khz {
        return sorted_scan[0].noise_floor_dbm;
    }
    let last_idx = sorted_scan.len() - 1;
    if freq_khz >= sorted_scan[last_idx].freq_khz {
        return sorted_scan[last_idx].noise_floor_dbm;
    }
    let idx = sorted_scan.partition_point(|point| point.freq_khz < freq_khz);
    if idx < sorted_scan.len() && sorted_scan[idx].freq_khz == freq_khz {
        return sorted_scan[idx].noise_floor_dbm;
    }
    let left = &sorted_scan[idx - 1];
    let right = &sorted_scan[idx];
    let span = right.freq_khz.saturating_sub(left.freq_khz);
    if span == 0 {
        return left.noise_floor_dbm;
    }
    let ratio = (freq_khz - left.freq_khz) as f32 / span as f32;
    left.noise_floor_dbm + (right.noise_floor_dbm - left.noise_floor_dbm) * ratio
}

fn check_victims_for_product(
    product: i64,
    guard_khz: u32,
    order: ImdOrder,
    sources: &[String],
    sorted_carriers: &[&AssignedCarrier],
    excluded_indices: &[usize],
    collisions: &mut Vec<ImdCollision>,
) {
    if product <= 0 || product > i64::from(u32::MAX) {
        return;
    }
    let guard_i64 = i64::from(guard_khz);
    let low = product.saturating_sub(guard_i64);
    let start_idx = sorted_carriers.partition_point(|carrier| i64::from(carrier.freq_khz) < low);
    let mut idx = start_idx;
    while idx < sorted_carriers.len() {
        let victim = sorted_carriers[idx];
        let victim_freq = i64::from(victim.freq_khz);
        let diff = victim_freq - product;
        if diff > guard_i64 {
            break;
        }
        if !excluded_indices.contains(&idx) {
            let delta = product.abs_diff(victim_freq) as u32;
            if delta <= guard_khz {
                collisions.push(ImdCollision {
                    order,
                    product_freq_khz: product as u32,
                    victim_channel_id: victim.channel_id.clone(),
                    victim_freq_khz: victim.freq_khz,
                    source_channel_ids: sources.to_vec(),
                    delta_khz: delta,
                });
            }
        }
        idx += 1;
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
    let count = sorted.len();
    let mut collisions = Vec::new();

    for i in 0..count {
        let fi = i64::from(sorted[i].freq_khz);
        for j in 0..count {
            if i == j {
                continue;
            }
            let fj = i64::from(sorted[j].freq_khz);
            let product = 2 * fi - fj;
            let mut sources = vec![sorted[i].channel_id.clone(), sorted[j].channel_id.clone()];
            sources.sort();
            check_victims_for_product(
                product,
                guard_2tx_khz,
                ImdOrder::TwoTxThirdOrder,
                &sources,
                &sorted,
                &[i, j],
                &mut collisions,
            );
        }
    }

    for i in 0..count {
        let fi = i64::from(sorted[i].freq_khz);
        for j in (i + 1)..count {
            let fj = i64::from(sorted[j].freq_khz);
            for k in (j + 1)..count {
                let fk = i64::from(sorted[k].freq_khz);
                let mut sources = vec![
                    sorted[i].channel_id.clone(),
                    sorted[j].channel_id.clone(),
                    sorted[k].channel_id.clone(),
                ];
                sources.sort();
                let products = [fi + fj - fk, fi + fk - fj, fj + fk - fi];
                for product in products {
                    check_victims_for_product(
                        product,
                        guard_3tx_khz,
                        ImdOrder::ThreeTxThirdOrder,
                        &sources,
                        &sorted,
                        &[i, j, k],
                        &mut collisions,
                    );
                }
            }
        }
    }

    collisions
}

pub fn validate_plan_conflicts(plan: &RfSpectrumPlan) -> Vec<ImdCollision> {
    let mut all_carriers = Vec::with_capacity(plan.assigned.len() + plan.backup_spares.len());
    all_carriers.extend(plan.assigned.iter().cloned());
    all_carriers.extend(plan.backup_spares.iter().cloned());

    let guard_2tx = plan
        .requests
        .iter()
        .map(|req| req.imd_2tx_guard_khz)
        .max()
        .map_or(100, |value| value);
    let guard_3tx = plan
        .requests
        .iter()
        .map(|req| req.imd_3tx_guard_khz)
        .max()
        .map_or(50, |value| value);

    compute_imd_products(&all_carriers, guard_2tx, guard_3tx)
}

fn product_hits_existing(product: i64, guard_khz: u32, placed: &[PlacedCarrier]) -> bool {
    if product <= 0 || product > i64::from(u32::MAX) {
        return false;
    }
    let guard_i64 = i64::from(guard_khz);
    for carrier in placed {
        let freq = i64::from(carrier.freq_khz);
        if product.abs_diff(freq) <= guard_i64 as u64 {
            return true;
        }
    }
    false
}

fn candidate_is_clean(
    cand_khz: u32,
    min_spacing_khz: u32,
    guard_2tx_khz: u32,
    guard_3tx_khz: u32,
    max_2tx_guard_khz: u32,
    max_3tx_guard_khz: u32,
    placed: &[PlacedCarrier],
    min_grid_khz: u32,
    blocked_2tx: &[bool],
    blocked_3tx: &[bool],
) -> bool {
    let cand_i64 = i64::from(cand_khz);
    for carrier in placed {
        let required_spacing = min_spacing_khz.max(carrier.min_spacing_khz);
        if cand_khz.abs_diff(carrier.freq_khz) < required_spacing {
            return false;
        }
    }

    if cand_khz >= min_grid_khz && (cand_khz - min_grid_khz) % RF_STEP_KHZ == 0 {
        let slot = ((cand_khz - min_grid_khz) / RF_STEP_KHZ) as usize;
        if slot < blocked_2tx.len() && blocked_2tx[slot] {
            return false;
        }
        if slot < blocked_3tx.len() && blocked_3tx[slot] {
            return false;
        }
    } else {
        for i in 0..placed.len() {
            let fi = i64::from(placed[i].freq_khz);
            for j in 0..placed.len() {
                if i == j {
                    continue;
                }
                let fj = i64::from(placed[j].freq_khz);
                let prod = 2 * fi - fj;
                if prod > 0 && prod.abs_diff(cand_i64) <= u64::from(max_2tx_guard_khz) {
                    return false;
                }
            }
        }
        for i in 0..placed.len() {
            let fi = i64::from(placed[i].freq_khz);
            for j in (i + 1)..placed.len() {
                let fj = i64::from(placed[j].freq_khz);
                for k in (j + 1)..placed.len() {
                    let fk = i64::from(placed[k].freq_khz);
                    let products = [fi + fj - fk, fi + fk - fj, fj + fk - fi];
                    for prod in products {
                        if prod > 0 && prod.abs_diff(cand_i64) <= u64::from(max_3tx_guard_khz) {
                            return false;
                        }
                    }
                }
            }
        }
    }

    let effective_2tx = guard_2tx_khz.max(max_2tx_guard_khz);
    for a in placed {
        let fa = i64::from(a.freq_khz);
        let p1 = 2 * cand_i64 - fa;
        let p2 = 2 * fa - cand_i64;
        if product_hits_existing(p1, effective_2tx, placed)
            || product_hits_existing(p2, effective_2tx, placed)
        {
            return false;
        }
    }

    let effective_3tx = guard_3tx_khz.max(max_3tx_guard_khz);
    for i in 0..placed.len() {
        let fa = i64::from(placed[i].freq_khz);
        for j in (i + 1)..placed.len() {
            let fb = i64::from(placed[j].freq_khz);
            let p1 = cand_i64 + fa - fb;
            let p2 = cand_i64 + fb - fa;
            let p3 = fa + fb - cand_i64;
            if product_hits_existing(p1, effective_3tx, placed)
                || product_hits_existing(p2, effective_3tx, placed)
                || product_hits_existing(p3, effective_3tx, placed)
            {
                return false;
            }
        }
    }

    true
}

fn mark_product_range(product: i64, guard_khz: u32, min_grid_khz: u32, blocked: &mut [bool]) {
    if product <= 0 || blocked.is_empty() {
        return;
    }
    let min_i64 = i64::from(min_grid_khz);
    let max_i64 = min_i64 + ((blocked.len() - 1) as i64) * i64::from(RF_STEP_KHZ);
    let low = product.saturating_sub(i64::from(guard_khz));
    let high = product.saturating_add(i64::from(guard_khz));
    if high < min_i64 || low > max_i64 {
        return;
    }
    let clamped_low = low.max(min_i64);
    let clamped_high = high.min(max_i64);
    let step = i64::from(RF_STEP_KHZ);
    let start_slot = ((clamped_low - min_i64 + step - 1) / step) as usize;
    let end_slot = ((clamped_high - min_i64) / step) as usize;
    if start_slot <= end_slot && start_slot < blocked.len() {
        let stop = end_slot.min(blocked.len() - 1);
        for flag in &mut blocked[start_slot..=stop] {
            *flag = true;
        }
    }
}

fn record_placed_imd_masks(
    new_freq_khz: u32,
    max_2tx_guard_khz: u32,
    max_3tx_guard_khz: u32,
    placed: &[PlacedCarrier],
    min_grid_khz: u32,
    blocked_2tx: &mut [bool],
    blocked_3tx: &mut [bool],
) {
    let fn_i64 = i64::from(new_freq_khz);
    for a in placed {
        let fa = i64::from(a.freq_khz);
        mark_product_range(
            2 * fn_i64 - fa,
            max_2tx_guard_khz,
            min_grid_khz,
            blocked_2tx,
        );
        mark_product_range(
            2 * fa - fn_i64,
            max_2tx_guard_khz,
            min_grid_khz,
            blocked_2tx,
        );
    }
    for i in 0..placed.len() {
        let fa = i64::from(placed[i].freq_khz);
        for j in (i + 1)..placed.len() {
            let fb = i64::from(placed[j].freq_khz);
            mark_product_range(
                fn_i64 + fa - fb,
                max_3tx_guard_khz,
                min_grid_khz,
                blocked_3tx,
            );
            mark_product_range(
                fn_i64 + fb - fa,
                max_3tx_guard_khz,
                min_grid_khz,
                blocked_3tx,
            );
            mark_product_range(
                fa + fb - fn_i64,
                max_3tx_guard_khz,
                min_grid_khz,
                blocked_3tx,
            );
        }
    }
}

fn build_ordered_requests(
    plan: &RfSpectrumPlan,
    requested_backup_count: usize,
) -> Result<Vec<(CoordinationRequest, bool)>, RfSpectrumError> {
    let mut primary: Vec<&CoordinationRequest> = plan.requests.iter().collect();
    primary.sort_by(|a, b| {
        b.locked_freq_khz
            .is_some()
            .cmp(&a.locked_freq_khz.is_some())
            .then_with(|| b.priority.cmp(&a.priority))
            .then_with(|| a.channel_id.cmp(&b.channel_id))
    });

    let mut ordered = Vec::with_capacity(primary.len() + requested_backup_count);
    for req in primary {
        if !plan.bands.contains_key(&req.band_id) {
            return Err(RfSpectrumError::UnknownBand {
                band_id: req.band_id.clone(),
            });
        }
        ordered.push((req.clone(), false));
    }

    if requested_backup_count > 0 {
        let band_ids: Vec<String> = plan.bands.keys().cloned().collect();
        let Some(first_band_id) = band_ids.first().cloned() else {
            return Err(RfSpectrumError::UnknownBand {
                band_id: "默认频段".to_string(),
            });
        };
        let default_spacing = plan
            .requests
            .iter()
            .map(|req| req.min_carrier_spacing_khz)
            .max()
            .map_or(300, |value| value);
        let default_2tx = plan
            .requests
            .iter()
            .map(|req| req.imd_2tx_guard_khz)
            .max()
            .map_or(100, |value| value);
        let default_3tx = plan
            .requests
            .iter()
            .map(|req| req.imd_3tx_guard_khz)
            .max()
            .map_or(50, |value| value);

        for idx in 0..requested_backup_count {
            let band_id = match band_ids.get(idx % band_ids.len()) {
                Some(id) => id.clone(),
                None => first_band_id.clone(),
            };
            ordered.push((
                CoordinationRequest {
                    channel_id: format!("SPARE-{:02}", idx + 1),
                    label: format!("热备频点 {:02}", idx + 1),
                    device_class: RfDeviceClass::HandheldMic,
                    band_id,
                    min_carrier_spacing_khz: default_spacing,
                    imd_2tx_guard_khz: default_2tx,
                    imd_3tx_guard_khz: default_3tx,
                    priority: 0,
                    locked_freq_khz: None,
                },
                true,
            ));
        }
    }

    Ok(ordered)
}

fn align_up_step(freq_khz: u32) -> u32 {
    let rem = freq_khz % RF_STEP_KHZ;
    if rem == 0 {
        freq_khz
    } else {
        freq_khz.saturating_add(RF_STEP_KHZ - rem)
    }
}

fn build_band_candidate_freqs(start: u32, end: u32, step_mult: u32, reverse: bool) -> Vec<u32> {
    let coarse_step = RF_STEP_KHZ.saturating_mul(step_mult.max(1));
    let mut primary = Vec::new();
    let mut secondary = Vec::new();
    let mut freq = start;
    while freq <= end {
        if step_mult <= 1 || (freq - start) % coarse_step == 0 {
            primary.push(freq);
        } else {
            secondary.push(freq);
        }
        freq = freq.saturating_add(RF_STEP_KHZ);
    }
    if reverse {
        primary.reverse();
        secondary.reverse();
    }
    primary.extend(secondary);
    primary
}

fn solve_with_order(
    plan: &RfSpectrumPlan,
    ordered_requests: &[(CoordinationRequest, bool)],
    sorted_scan: &[SpectrumScanPoint],
    min_grid_khz: u32,
    total_slots: usize,
    max_2tx_guard_khz: u32,
    max_3tx_guard_khz: u32,
    step_mult: u32,
    reverse: bool,
) -> Result<RfSpectrumPlan, RfSpectrumError> {
    let mut blocked_2tx = vec![false; total_slots];
    let mut blocked_3tx = vec![false; total_slots];
    let mut placed: Vec<PlacedCarrier> = Vec::with_capacity(ordered_requests.len());
    let mut assigned = Vec::new();
    let mut backup_spares = Vec::new();
    let mut band_candidates: BTreeMap<String, Vec<u32>> = BTreeMap::new();

    for (req, is_backup_spare) in ordered_requests {
        let Some(band) = plan.bands.get(&req.band_id) else {
            return Err(RfSpectrumError::UnknownBand {
                band_id: req.band_id.clone(),
            });
        };

        let chosen = if let Some(locked) = req.locked_freq_khz {
            if locked < band.start_khz
                || locked > band.end_khz
                || is_in_tv_exclusion(locked, &plan.tv_exclusions)
            {
                return Err(RfSpectrumError::LockedFrequencyBlocked {
                    channel_id: req.channel_id.clone(),
                    freq_khz: locked,
                });
            }
            let noise = interpolate_noise_dbm(locked, sorted_scan);
            if noise > plan.max_noise_threshold_dbm
                || !candidate_is_clean(
                    locked,
                    req.min_carrier_spacing_khz,
                    req.imd_2tx_guard_khz,
                    req.imd_3tx_guard_khz,
                    max_2tx_guard_khz,
                    max_3tx_guard_khz,
                    &placed,
                    min_grid_khz,
                    &blocked_2tx,
                    &blocked_3tx,
                )
            {
                return Err(RfSpectrumError::CoordinationInfeasible {
                    channel_id: req.channel_id.clone(),
                });
            }
            (locked, noise)
        } else {
            let candidates = band_candidates
                .entry(req.band_id.clone())
                .or_insert_with(|| {
                    let start = align_up_step(band.start_khz);
                    build_band_candidate_freqs(start, band.end_khz, step_mult, reverse)
                });
            let mut found: Option<(u32, f32)> = None;
            for &freq in candidates.iter() {
                if !is_in_tv_exclusion(freq, &plan.tv_exclusions) {
                    let noise = interpolate_noise_dbm(freq, sorted_scan);
                    if noise <= plan.max_noise_threshold_dbm
                        && candidate_is_clean(
                            freq,
                            req.min_carrier_spacing_khz,
                            req.imd_2tx_guard_khz,
                            req.imd_3tx_guard_khz,
                            max_2tx_guard_khz,
                            max_3tx_guard_khz,
                            &placed,
                            min_grid_khz,
                            &blocked_2tx,
                            &blocked_3tx,
                        )
                    {
                        found = Some((freq, noise));
                        break;
                    }
                }
            }
            let Some(pair) = found else {
                return Err(RfSpectrumError::CoordinationInfeasible {
                    channel_id: req.channel_id.clone(),
                });
            };
            pair
        };

        let (chosen_freq, chosen_noise) = chosen;
        record_placed_imd_masks(
            chosen_freq,
            max_2tx_guard_khz,
            max_3tx_guard_khz,
            &placed,
            min_grid_khz,
            &mut blocked_2tx,
            &mut blocked_3tx,
        );
        placed.push(PlacedCarrier {
            freq_khz: chosen_freq,
            min_spacing_khz: req.min_carrier_spacing_khz,
        });

        let carrier = AssignedCarrier {
            channel_id: req.channel_id.clone(),
            label: req.label.clone(),
            device_class: req.device_class,
            freq_khz: chosen_freq,
            estimated_noise_dbm: chosen_noise,
            is_backup_spare: *is_backup_spare,
        };
        if *is_backup_spare {
            backup_spares.push(carrier);
        } else {
            assigned.push(carrier);
        }
    }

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
        schema_version: plan.schema_version,
        region: plan.region,
        max_noise_threshold_dbm: plan.max_noise_threshold_dbm,
        bands: plan.bands.clone(),
        tv_exclusions: plan.tv_exclusions.clone(),
        scan_points: plan.scan_points.clone(),
        requests: plan.requests.clone(),
        assigned,
        backup_spares,
        checksum_fnv1a_64: 0,
    };
    result.checksum_fnv1a_64 = compute_plan_checksum(&result);
    Ok(result)
}

pub fn solve_spectrum_coordination(
    plan: &RfSpectrumPlan,
    requested_backup_count: usize,
) -> Result<RfSpectrumPlan, RfSpectrumError> {
    validate_plan_inputs(plan)?;
    let ordered_requests = build_ordered_requests(plan, requested_backup_count)?;

    let mut sorted_scan = plan.scan_points.clone();
    sorted_scan.sort_by_key(|point| point.freq_khz);

    let min_grid_khz = plan
        .bands
        .values()
        .map(|band| align_up_step(band.start_khz))
        .min()
        .map_or(470_000, |value| value);
    let max_grid_khz = plan
        .bands
        .values()
        .map(|band| band.end_khz)
        .max()
        .map_or(min_grid_khz, |value| value);
    let total_slots = if max_grid_khz >= min_grid_khz {
        ((max_grid_khz - min_grid_khz) / RF_STEP_KHZ) as usize + 1
    } else {
        0
    };

    let max_2tx_guard_khz = ordered_requests
        .iter()
        .map(|(req, _)| req.imd_2tx_guard_khz)
        .max()
        .map_or(100, |value| value);
    let max_3tx_guard_khz = ordered_requests
        .iter()
        .map(|(req, _)| req.imd_3tx_guard_khz)
        .max()
        .map_or(50, |value| value);

    let strategies: [(u32, bool); 10] = [
        (1, false),
        (1, true),
        (3, false),
        (3, true),
        (2, false),
        (4, false),
        (5, false),
        (6, false),
        (8, false),
        (12, false),
    ];

    let mut last_err = RfSpectrumError::CoordinationInfeasible {
        channel_id: "未知".to_string(),
    };
    for (step_mult, reverse) in strategies {
        match solve_with_order(
            plan,
            &ordered_requests,
            &sorted_scan,
            min_grid_khz,
            total_slots,
            max_2tx_guard_khz,
            max_3tx_guard_khz,
            step_mult,
            reverse,
        ) {
            Ok(solved) => return Ok(solved),
            Err(err @ RfSpectrumError::UnknownBand { .. })
            | Err(err @ RfSpectrumError::LockedFrequencyBlocked { .. })
            | Err(err @ RfSpectrumError::InvalidBandRange { .. })
            | Err(err @ RfSpectrumError::NonFiniteScanSample) => return Err(err),
            Err(err) => {
                last_err = err;
            }
        }
    }
    Err(last_err)
}
