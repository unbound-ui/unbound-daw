use std::collections::{BTreeMap, BTreeSet};

use super::types::{
    ConcertHallIso3382Model, HallGeometry, HallModelError, HallSpatialSummary, ModalFieldSummary,
    OCTAVE_BAND_COUNT, RoomEigenMode, RoomModeKind, SPEED_OF_SOUND_MPS,
};

pub const DEGENERATE_MODE_CLUSTER_HZ: f64 = 2.0;
pub const INR_VALID_MIN_DB: f64 = 35.0;

pub fn compute_schroeder_frequency_hz(
    rt60_mid_s: f64,
    volume_m3: f64,
) -> Result<f64, HallModelError> {
    if !rt60_mid_s.is_finite() || rt60_mid_s <= 0.0 || !volume_m3.is_finite() || volume_m3 <= 0.0 {
        return Err(HallModelError::InvalidGeometry(
            "混响时间与厅堂体积必须为正有限数".to_string(),
        ));
    }
    Ok(2000.0 * (rt60_mid_s / volume_m3).sqrt())
}

fn classify_mode_kind(nx: u8, ny: u8, nz: u8) -> RoomModeKind {
    let nonzero = usize::from(nx > 0) + usize::from(ny > 0) + usize::from(nz > 0);
    match nonzero {
        1 => RoomModeKind::Axial,
        2 => RoomModeKind::Tangential,
        _ => RoomModeKind::Oblique,
    }
}

fn count_degenerate_clusters(sorted_modes: &[RoomEigenMode]) -> usize {
    if sorted_modes.len() < 2 {
        return 0;
    }
    let mut clusters = 0usize;
    let mut in_cluster = false;
    for pair in sorted_modes.windows(2) {
        let gap = pair[1].freq_hz - pair[0].freq_hz;
        if gap < DEGENERATE_MODE_CLUSTER_HZ {
            if !in_cluster {
                clusters += 1;
                in_cluster = true;
            }
        } else {
            in_cluster = false;
        }
    }
    clusters
}

fn third_octave_band_index(freq_hz: f64) -> i32 {
    (3.0 * (freq_hz / 1000.0).log2()).round() as i32
}

fn third_octave_upper_edge_hz(band_index: i32) -> f64 {
    1000.0 * 2.0_f64.powf((f64::from(band_index) + 0.5) / 3.0)
}

fn evaluate_bonello_monotonic(sorted_modes: &[RoomEigenMode], max_freq_hz: f64) -> bool {
    if sorted_modes.is_empty() {
        return true;
    }
    let mut counts: BTreeMap<i32, usize> = BTreeMap::new();
    for mode in sorted_modes {
        let band = third_octave_band_index(mode.freq_hz);
        *counts.entry(band).or_insert(0) += 1;
    }
    let Some((&first_band, _)) = counts.first_key_value() else {
        return true;
    };
    let mut last_complete_band = first_band - 1;
    let mut probe = first_band;
    while third_octave_upper_edge_hz(probe) <= max_freq_hz + 1e-9 {
        last_complete_band = probe;
        probe += 1;
    }
    if last_complete_band <= first_band {
        return true;
    }
    let mut prev_count = counts.get(&first_band).copied().unwrap_or(0);
    for band in (first_band + 1)..=last_complete_band {
        let current_count = counts.get(&band).copied().unwrap_or(0);
        if current_count < prev_count {
            return false;
        }
        prev_count = current_count;
    }
    true
}

pub fn analyze_room_eigenmodes(
    geometry: &HallGeometry,
    rt60_mid_s: f64,
    max_freq_hz: f64,
) -> Result<ModalFieldSummary, HallModelError> {
    geometry.validate()?;
    if !max_freq_hz.is_finite() || max_freq_hz <= 0.0 {
        return Err(HallModelError::InvalidGeometry(
            "简正模态分析上限频率必须为正有限数值".to_string(),
        ));
    }
    let schroeder_freq_hz = compute_schroeder_frequency_hz(rt60_mid_s, geometry.volume_m3)?;

    let max_nx = ((2.0 * max_freq_hz * geometry.length_m / SPEED_OF_SOUND_MPS).floor() as u32)
        .min(u32::from(u8::MAX)) as u8;
    let max_ny = ((2.0 * max_freq_hz * geometry.width_m / SPEED_OF_SOUND_MPS).floor() as u32)
        .min(u32::from(u8::MAX)) as u8;
    let max_nz = ((2.0 * max_freq_hz * geometry.height_m / SPEED_OF_SOUND_MPS).floor() as u32)
        .min(u32::from(u8::MAX)) as u8;

    let half_c = 0.5 * SPEED_OF_SOUND_MPS;
    let mut modes = Vec::new();
    let cutoff = max_freq_hz + 1e-9;

    for nx in 0..=max_nx {
        let tx = f64::from(nx) / geometry.length_m;
        let tx2 = tx * tx;
        for ny in 0..=max_ny {
            let ty = f64::from(ny) / geometry.width_m;
            let txy2 = tx2 + ty * ty;
            if half_c * txy2.sqrt() > cutoff {
                break;
            }
            for nz in 0..=max_nz {
                if nx == 0 && ny == 0 && nz == 0 {
                    continue;
                }
                let tz = f64::from(nz) / geometry.height_m;
                let freq_hz = half_c * (txy2 + tz * tz).sqrt();
                if freq_hz > cutoff {
                    break;
                }
                modes.push(RoomEigenMode {
                    nx,
                    ny,
                    nz,
                    freq_hz,
                    kind: classify_mode_kind(nx, ny, nz),
                });
            }
        }
    }

    modes.sort_by(|lhs, rhs| {
        lhs.freq_hz
            .total_cmp(&rhs.freq_hz)
            .then_with(|| lhs.nx.cmp(&rhs.nx))
            .then_with(|| lhs.ny.cmp(&rhs.ny))
            .then_with(|| lhs.nz.cmp(&rhs.nz))
    });

    let lowest_axial_hz = modes
        .iter()
        .find(|mode| mode.kind == RoomModeKind::Axial)
        .map_or(0.0, |mode| mode.freq_hz);
    let degenerate_cluster_count = count_degenerate_clusters(&modes);
    let bonello_monotonic = evaluate_bonello_monotonic(&modes, max_freq_hz);

    Ok(ModalFieldSummary {
        schroeder_freq_hz,
        lowest_axial_hz,
        modes,
        degenerate_cluster_count,
        bonello_monotonic,
    })
}

pub fn summarize_hall_spatial_metrics(
    model: &ConcertHallIso3382Model,
) -> Result<HallSpatialSummary, HallModelError> {
    model.validate()?;
    if model.points.is_empty() {
        return Err(HallModelError::InvalidGeometry(
            "厅堂尚未登记任何声学测点".to_string(),
        ));
    }

    let count = model.points.len() as f64;
    let mut sum_t30_band = [0.0_f64; OCTAVE_BAND_COUNT];
    let mut sum_mid_edt = 0.0_f64;
    let mut sum_mid_c80 = 0.0_f64;
    let mut sum_mid_d50 = 0.0_f64;
    let mut sum_sti = 0.0_f64;
    let mut point_mid_t30 = Vec::with_capacity(model.points.len());
    let mut invalid_inr_points = BTreeSet::new();

    for point in model.points.values() {
        for (band_idx, sum_slot) in sum_t30_band.iter_mut().enumerate() {
            *sum_slot += point.metrics.t30_s[band_idx];
        }
        let pt_t30 = 0.5 * (point.metrics.t30_s[2] + point.metrics.t30_s[3]);
        point_mid_t30.push(pt_t30);
        sum_mid_edt += 0.5 * (point.metrics.edt_s[2] + point.metrics.edt_s[3]);
        sum_mid_c80 += 0.5 * (point.metrics.c80_db[2] + point.metrics.c80_db[3]);
        sum_mid_d50 += 0.5 * (point.metrics.d50_ratio[2] + point.metrics.d50_ratio[3]);
        sum_sti += point.indirect_sti;

        if point
            .metrics
            .inr_db
            .iter()
            .any(|&val| val < INR_VALID_MIN_DB)
        {
            invalid_inr_points.insert(point.point_id);
        }
    }

    let mean_t30_band: [f64; OCTAVE_BAND_COUNT] = [
        sum_t30_band[0] / count,
        sum_t30_band[1] / count,
        sum_t30_band[2] / count,
        sum_t30_band[3] / count,
        sum_t30_band[4] / count,
        sum_t30_band[5] / count,
    ];

    let mid_t30_sum = mean_t30_band[2] + mean_t30_band[3];
    let mid_t30_s = 0.5 * mid_t30_sum;
    let bass_ratio = (mean_t30_band[0] + mean_t30_band[1]) / mid_t30_sum;
    let treble_ratio = (mean_t30_band[4] + mean_t30_band[5]) / mid_t30_sum;

    let variance = point_mid_t30
        .iter()
        .map(|&val| {
            let diff = val - mid_t30_s;
            diff * diff
        })
        .sum::<f64>()
        / count;

    Ok(HallSpatialSummary {
        mid_t30_s,
        mid_edt_s: sum_mid_edt / count,
        mid_c80_db: sum_mid_c80 / count,
        mid_d50_ratio: sum_mid_d50 / count,
        bass_ratio,
        treble_ratio,
        mean_sti: sum_sti / count,
        spatial_t30_std_s: variance.sqrt(),
        invalid_inr_points,
    })
}
