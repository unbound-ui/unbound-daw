use std::collections::BTreeSet;

use super::types::{
    CryoseismArrivalPick, CryoseismMechanism, CryoseismRiftEvent, FNV1A_64_OFFSET_BASIS,
    FNV1A_64_PRIME, GlacierCryoseismRiftModel, GlacierSensorStation, GlacierVelocityModel,
    MAX_CRYOSEISM_EVENTS, MAX_GLACIER_STATIONS, RiftModelError,
};

const COARSE_XY_STEPS: usize = 11;
const COARSE_Z_STEPS: usize = 9;
const REFINE_STEPS: usize = 5;
const REFINE_ROUNDS: usize = 7;

fn hash_bytes(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
}

fn hash_u64(hash: &mut u64, value: u64) {
    hash_bytes(hash, &value.to_le_bytes());
}

fn hash_u16(hash: &mut u64, value: u16) {
    hash_bytes(hash, &value.to_le_bytes());
}

fn hash_f64(hash: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    let repr = format!("{normalized:.12e}");
    hash_bytes(hash, repr.as_bytes());
}

fn hash_str(hash: &mut u64, value: &str) {
    hash_u64(hash, value.len() as u64);
    hash_bytes(hash, value.as_bytes());
}

fn mechanism_code(mechanism: CryoseismMechanism) -> u8 {
    match mechanism {
        CryoseismMechanism::BasalStickSlip => 1,
        CryoseismMechanism::SurfaceTensileCrevasse => 2,
        CryoseismMechanism::EnglacialFracture => 3,
        CryoseismMechanism::IceShelfRiftBending => 4,
        CryoseismMechanism::SubmarineBubbleBurst => 5,
    }
}

fn zone_code(zone: super::types::GlacierZoneKind) -> u8 {
    match zone {
        super::types::GlacierZoneKind::ColdIceCore => 1,
        super::types::GlacierZoneKind::TemperateWetIce => 2,
        super::types::GlacierZoneKind::FirnLayer => 3,
        super::types::GlacierZoneKind::ShelfFrontRift => 4,
        super::types::GlacierZoneKind::BasalSubmarineCavity => 5,
    }
}

pub fn estimate_moment_magnitude_mw(seismic_moment_nm: f64) -> f64 {
    if !seismic_moment_nm.is_finite() || seismic_moment_nm <= 0.0 {
        return -10.0;
    }
    (2.0 / 3.0) * (seismic_moment_nm.log10() - 9.1)
}

pub fn classify_cryoseism_mechanism(
    dominant_freq_hz: f64,
    energy_ratio_low_high: f64,
    depth_m: f64,
) -> CryoseismMechanism {
    if dominant_freq_hz >= 500.0 {
        CryoseismMechanism::SubmarineBubbleBurst
    } else if depth_m <= 25.0 && dominant_freq_hz >= 40.0 {
        CryoseismMechanism::SurfaceTensileCrevasse
    } else if depth_m >= 150.0 && energy_ratio_low_high >= 2.0 {
        CryoseismMechanism::BasalStickSlip
    } else if dominant_freq_hz < 20.0 && energy_ratio_low_high >= 1.2 {
        CryoseismMechanism::IceShelfRiftBending
    } else {
        CryoseismMechanism::EnglacialFracture
    }
}

pub fn compute_model_checksum(model: &GlacierCryoseismRiftModel) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    hash_u16(&mut hash, model.schema_version);
    hash_str(&mut hash, &model.site_name_zh);
    hash_f64(&mut hash, model.velocity_model.p_wave_mps);
    hash_f64(&mut hash, model.velocity_model.s_wave_mps);
    hash_f64(&mut hash, model.velocity_model.seawater_sound_mps);
    hash_f64(&mut hash, model.velocity_model.bubble_gamma);
    hash_f64(&mut hash, model.velocity_model.ambient_pressure_pa);
    hash_f64(&mut hash, model.velocity_model.seawater_density_kg_m3);

    hash_u64(&mut hash, model.stations.len() as u64);
    for st in &model.stations {
        hash_str(&mut hash, &st.station_id);
        hash_str(&mut hash, &st.label_zh);
        hash_f64(&mut hash, st.east_m);
        hash_f64(&mut hash, st.north_m);
        hash_f64(&mut hash, st.depth_m);
        hash_bytes(&mut hash, &[zone_code(st.zone)]);
        hash_f64(&mut hash, st.sample_rate_hz);
    }

    hash_u64(&mut hash, model.events.len() as u64);
    for ev in &model.events {
        hash_u64(&mut hash, ev.event_id);
        hash_bytes(&mut hash, &[mechanism_code(ev.mechanism)]);
        hash_f64(&mut hash, ev.east_m);
        hash_f64(&mut hash, ev.north_m);
        hash_f64(&mut hash, ev.depth_m);
        hash_f64(&mut hash, ev.moment_magnitude_mw);
        hash_f64(&mut hash, ev.seismic_moment_nm);
        hash_f64(&mut hash, ev.rms_residual_s);
        hash_f64(&mut hash, ev.energy_ratio_low_high);
    }

    hash
}

pub fn verify_model_checksum(model: &GlacierCryoseismRiftModel) -> Result<(), RiftModelError> {
    let computed = compute_model_checksum(model);
    if model.checksum_fnv1a64 != computed {
        return Err(RiftModelError::ChecksumMismatch);
    }
    Ok(())
}

fn validate_station(station: &GlacierSensorStation) -> Result<(), RiftModelError> {
    if !station.east_m.is_finite() || !station.north_m.is_finite() || !station.depth_m.is_finite() {
        return Err(RiftModelError::InvalidCoordinate);
    }
    if !station.sample_rate_hz.is_finite() || station.sample_rate_hz <= 0.0 {
        return Err(RiftModelError::InvalidSampleRate);
    }
    Ok(())
}

fn validate_velocity_model(model: &GlacierVelocityModel) -> Result<(), RiftModelError> {
    if !model.p_wave_mps.is_finite()
        || model.p_wave_mps <= 0.0
        || !model.s_wave_mps.is_finite()
        || model.s_wave_mps <= 0.0
        || !model.seawater_sound_mps.is_finite()
        || model.seawater_sound_mps <= 0.0
        || !model.bubble_gamma.is_finite()
        || model.bubble_gamma <= 0.0
        || !model.ambient_pressure_pa.is_finite()
        || model.ambient_pressure_pa <= 0.0
        || !model.seawater_density_kg_m3.is_finite()
        || model.seawater_density_kg_m3 <= 0.0
    {
        return Err(RiftModelError::InvalidCoordinate);
    }
    Ok(())
}

pub fn validate_and_seal(model: &mut GlacierCryoseismRiftModel) -> Result<(), RiftModelError> {
    if model.stations.len() > MAX_GLACIER_STATIONS {
        return Err(RiftModelError::TooManyStations);
    }
    if model.events.len() > MAX_CRYOSEISM_EVENTS {
        return Err(RiftModelError::TooManyEvents);
    }
    validate_velocity_model(&model.velocity_model)?;
    for station in &model.stations {
        validate_station(station)?;
    }
    for event in &model.events {
        if !event.east_m.is_finite()
            || !event.north_m.is_finite()
            || !event.depth_m.is_finite()
            || !event.moment_magnitude_mw.is_finite()
            || !event.seismic_moment_nm.is_finite()
            || !event.rms_residual_s.is_finite()
            || !event.energy_ratio_low_high.is_finite()
        {
            return Err(RiftModelError::InvalidCoordinate);
        }
    }
    model.checksum_fnv1a64 = compute_model_checksum(model);
    Ok(())
}

fn evaluate_tdoa_rms(
    stations: &[GlacierSensorStation],
    picks: &[CryoseismArrivalPick],
    p_wave_mps: f64,
    east_m: f64,
    north_m: f64,
    depth_m: f64,
) -> f64 {
    let mut sum_t0 = 0.0_f64;
    let count = picks.len() as f64;
    for pick in picks {
        if let Some(st) = stations.get(usize::from(pick.station_index)) {
            let de = st.east_m - east_m;
            let dn = st.north_m - north_m;
            let dd = st.depth_m - depth_m;
            let dist = (de * de + dn * dn + dd * dd).sqrt();
            sum_t0 += pick.arrival_time_s - dist / p_wave_mps;
        }
    }
    let mean_t0 = sum_t0 / count;

    let mut sum_sq = 0.0_f64;
    for pick in picks {
        if let Some(st) = stations.get(usize::from(pick.station_index)) {
            let de = st.east_m - east_m;
            let dn = st.north_m - north_m;
            let dd = st.depth_m - depth_m;
            let dist = (de * de + dn * dn + dd * dd).sqrt();
            let residual = (pick.arrival_time_s - mean_t0) - dist / p_wave_mps;
            sum_sq += residual * residual;
        }
    }
    (sum_sq / count).sqrt()
}

fn lerp(low: f64, high: f64, step: usize, total: usize) -> f64 {
    if total <= 1 {
        return 0.5 * (low + high);
    }
    let t = (step as f64) / ((total - 1) as f64);
    low + (high - low) * t
}

pub fn locate_cryoseism_tdoa(
    stations: &[GlacierSensorStation],
    picks: &[CryoseismArrivalPick],
    model: &GlacierVelocityModel,
) -> Result<CryoseismRiftEvent, RiftModelError> {
    if stations.len() > MAX_GLACIER_STATIONS {
        return Err(RiftModelError::TooManyStations);
    }
    validate_velocity_model(model)?;
    for station in stations {
        validate_station(station)?;
    }

    let mut unique_indices = BTreeSet::new();
    let mut min_e = f64::INFINITY;
    let mut max_e = f64::NEG_INFINITY;
    let mut min_n = f64::INFINITY;
    let mut max_n = f64::NEG_INFINITY;
    let mut min_d = f64::INFINITY;
    let mut max_d = f64::NEG_INFINITY;
    let mut sum_freq = 0.0_f64;
    let mut sum_amp = 0.0_f64;

    for pick in picks {
        if !pick.arrival_time_s.is_finite()
            || !pick.peak_amplitude_pa.is_finite()
            || !pick.dominant_freq_hz.is_finite()
            || !pick.snr_db.is_finite()
        {
            return Err(RiftModelError::InvalidCoordinate);
        }
        let idx = usize::from(pick.station_index);
        let station = stations
            .get(idx)
            .ok_or(RiftModelError::InsufficientArrivals)?;
        unique_indices.insert(idx);
        min_e = min_e.min(station.east_m);
        max_e = max_e.max(station.east_m);
        min_n = min_n.min(station.north_m);
        max_n = max_n.max(station.north_m);
        min_d = min_d.min(station.depth_m);
        max_d = max_d.max(station.depth_m);
        sum_freq += pick.dominant_freq_hz.max(0.0);
        sum_amp += pick.peak_amplitude_pa.abs();
    }

    if unique_indices.len() < 4 {
        return Err(RiftModelError::InsufficientArrivals);
    }

    let span_e = (max_e - min_e).max(200.0);
    let span_n = (max_n - min_n).max(200.0);
    let span_d = (max_d - min_d).max(120.0);

    let low_e = min_e - 0.5 * span_e;
    let high_e = max_e + 0.5 * span_e;
    let low_n = min_n - 0.5 * span_n;
    let high_n = max_n + 0.5 * span_n;
    let low_d = (min_d - 0.25 * span_d).max(0.0);
    let high_d = max_d + 1.5 * span_d;

    let mut best_e = 0.5 * (low_e + high_e);
    let mut best_n = 0.5 * (low_n + high_n);
    let mut best_d = 0.5 * (low_d + high_d);
    let mut best_rms = f64::INFINITY;

    for ie in 0..COARSE_XY_STEPS {
        let e = lerp(low_e, high_e, ie, COARSE_XY_STEPS);
        for in_idx in 0..COARSE_XY_STEPS {
            let n = lerp(low_n, high_n, in_idx, COARSE_XY_STEPS);
            for id in 0..COARSE_Z_STEPS {
                let d = lerp(low_d, high_d, id, COARSE_Z_STEPS);
                let rms = evaluate_tdoa_rms(stations, picks, model.p_wave_mps, e, n, d);
                if rms < best_rms {
                    best_rms = rms;
                    best_e = e;
                    best_n = n;
                    best_d = d;
                }
            }
        }
    }

    let mut half_e = (high_e - low_e) / (COARSE_XY_STEPS as f64);
    let mut half_n = (high_n - low_n) / (COARSE_XY_STEPS as f64);
    let mut half_d = (high_d - low_d) / (COARSE_Z_STEPS as f64);

    for _ in 0..REFINE_ROUNDS {
        let cur_e = best_e;
        let cur_n = best_n;
        let cur_d = best_d;
        for ie in 0..REFINE_STEPS {
            let e = lerp(cur_e - half_e, cur_e + half_e, ie, REFINE_STEPS);
            for in_idx in 0..REFINE_STEPS {
                let n = lerp(cur_n - half_n, cur_n + half_n, in_idx, REFINE_STEPS);
                for id in 0..REFINE_STEPS {
                    let d_lo = (cur_d - half_d).max(0.0);
                    let d_hi = cur_d + half_d;
                    let d = lerp(d_lo, d_hi, id, REFINE_STEPS);
                    let rms = evaluate_tdoa_rms(stations, picks, model.p_wave_mps, e, n, d);
                    if rms < best_rms {
                        best_rms = rms;
                        best_e = e;
                        best_n = n;
                        best_d = d;
                    }
                }
            }
        }
        half_e *= 0.5;
        half_n *= 0.5;
        half_d *= 0.5;
    }

    let count = picks.len() as f64;
    let mean_freq = sum_freq / count;
    let mean_amp = (sum_amp / count).max(1e-6);

    let mut mean_dist = 0.0_f64;
    for pick in picks {
        if let Some(st) = stations.get(usize::from(pick.station_index)) {
            let de = st.east_m - best_e;
            let dn = st.north_m - best_n;
            let dd = st.depth_m - best_d;
            mean_dist += (de * de + dn * dn + dd * dd).sqrt();
        }
    }
    mean_dist = (mean_dist / count).max(1.0);

    let energy_ratio_low_high = if mean_freq <= 1.0 {
        5.0
    } else {
        (40.0 / mean_freq).clamp(0.05, 5.0)
    };

    let mechanism = classify_cryoseism_mechanism(mean_freq, energy_ratio_low_high, best_d);
    let seismic_moment_nm = (4.0
        * std::f64::consts::PI
        * model.seawater_density_kg_m3
        * model.p_wave_mps
        * model.p_wave_mps
        * mean_dist
        * mean_amp)
        .max(1.0);
    let moment_magnitude_mw = estimate_moment_magnitude_mw(seismic_moment_nm);

    let mut id_hash = FNV1A_64_OFFSET_BASIS;
    hash_f64(&mut id_hash, best_e);
    hash_f64(&mut id_hash, best_n);
    hash_f64(&mut id_hash, best_d);
    hash_f64(&mut id_hash, mean_freq);

    Ok(CryoseismRiftEvent {
        event_id: id_hash,
        mechanism,
        east_m: best_e,
        north_m: best_n,
        depth_m: best_d,
        moment_magnitude_mw,
        seismic_moment_nm,
        rms_residual_s: best_rms,
        energy_ratio_low_high,
    })
}
