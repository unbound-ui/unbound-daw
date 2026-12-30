use super::room_synth::biquad_bandpass;
use super::types::{AcousticSynthError, BAND_CENTERS_HZ, Iso3382Metrics, TrueStereoIrBuffer};

pub fn analyze_iso3382_metrics(
    ir: &TrueStereoIrBuffer,
) -> Result<Iso3382Metrics, AcousticSynthError> {
    ir.validate()?;

    let sr = ir.sample_rate as f64;
    let n = ir.frame_count;
    let mut energy = vec![0.0_f64; n];
    let mut max_e = 0.0_f64;
    let mut total_e = 0.0_f64;

    for i in 0..n {
        let ll = ir.ll[i] as f64;
        let lr = ir.lr[i] as f64;
        let rl = ir.rl[i] as f64;
        let rr = ir.rr[i] as f64;
        let e = 0.25 * (ll * ll + lr * lr + rl * rl + rr * rr);
        energy[i] = e;
        if e > max_e {
            max_e = e;
        }
        total_e += e;
    }

    if total_e <= 1e-20 || max_e <= 1e-20 {
        return Err(AcousticSynthError::SilentImpulseResponse);
    }

    let onset = find_onset_index(&energy, max_e);
    let tail_energy = &energy[onset..];
    let sch_db = schroeder_curve_db(tail_energy);

    let edt_s = fit_decay_rt60(&sch_db, sr, 0.0, -10.0).unwrap_or(0.0);
    let rt60_t20_s = fit_decay_rt60(&sch_db, sr, -5.0, -25.0).unwrap_or(edt_s);
    let rt60_t30_s = fit_decay_rt60(&sch_db, sr, -5.0, -35.0).unwrap_or(rt60_t20_s);

    let n_50 = ((0.050 * sr).round() as usize).min(tail_energy.len());
    let n_80 = ((0.080 * sr).round() as usize).min(tail_energy.len());

    let e_early_50: f64 = tail_energy[..n_50].iter().sum();
    let e_early_80: f64 = tail_energy[..n_80].iter().sum();
    let e_total_tail: f64 = tail_energy.iter().sum();
    let e_late_80 = (e_total_tail - e_early_80).max(1e-20);

    let clarity_c80_db = (10.0 * (e_early_80.max(1e-20) / e_late_80).log10()).clamp(-40.0, 40.0);
    let definition_d50_pct = (100.0 * e_early_50 / e_total_tail.max(1e-20)).clamp(0.0, 100.0);

    let mut weighted_time = 0.0_f64;
    for (i, &e) in tail_energy.iter().enumerate() {
        weighted_time += ((i as f64) / sr) * e;
    }
    let center_time_ts_ms = (weighted_time / e_total_tail.max(1e-20)) * 1000.0;

    let ch_f64: [Vec<f64>; 4] = [
        ir.ll.iter().map(|&v| v as f64).collect(),
        ir.lr.iter().map(|&v| v as f64).collect(),
        ir.rl.iter().map(|&v| v as f64).collect(),
        ir.rr.iter().map(|&v| v as f64).collect(),
    ];

    let mut band_rt60_s = [0.0_f64; 6];
    for (band_idx, &fc) in BAND_CENTERS_HZ.iter().enumerate() {
        let mut band_energy = vec![0.0_f64; n];
        for ch in &ch_f64 {
            let filtered = biquad_bandpass(ch, sr, fc, std::f64::consts::SQRT_2);
            for (dst, &v) in band_energy.iter_mut().zip(filtered.iter()) {
                *dst += 0.25 * v * v;
            }
        }
        let b_max = band_energy.iter().fold(0.0_f64, |a, &b| a.max(b));
        if b_max <= 1e-20 {
            band_rt60_s[band_idx] = rt60_t30_s;
            continue;
        }
        let b_onset = find_onset_index(&band_energy, b_max);
        let b_sch = schroeder_curve_db(&band_energy[b_onset..]);
        band_rt60_s[band_idx] = fit_decay_rt60(&b_sch, sr, -5.0, -35.0)
            .or_else(|| fit_decay_rt60(&b_sch, sr, -5.0, -25.0))
            .or_else(|| fit_decay_rt60(&b_sch, sr, 0.0, -10.0))
            .unwrap_or(rt60_t30_s);
    }

    Ok(Iso3382Metrics {
        rt60_t20_s,
        rt60_t30_s,
        edt_s,
        clarity_c80_db,
        definition_d50_pct,
        center_time_ts_ms,
        band_rt60_s,
    })
}

fn find_onset_index(energy: &[f64], max_e: f64) -> usize {
    let threshold = max_e * 0.01;
    for (i, &e) in energy.iter().enumerate() {
        if e >= threshold {
            return i;
        }
    }
    0
}

fn schroeder_curve_db(energy: &[f64]) -> Vec<f64> {
    let n = energy.len();
    if n == 0 {
        return Vec::new();
    }
    let mut cumulative = vec![0.0_f64; n];
    let mut acc = 0.0_f64;
    for i in (0..n).rev() {
        acc += energy[i];
        cumulative[i] = acc;
    }
    let total = cumulative[0].max(1e-30);
    cumulative
        .into_iter()
        .map(|v| {
            let ratio = (v / total).max(1e-15);
            10.0 * ratio.log10()
        })
        .collect()
}

fn fit_decay_rt60(curve_db: &[f64], sr: f64, start_db: f64, end_db: f64) -> Option<f64> {
    let mut sum_t = 0.0_f64;
    let mut sum_y = 0.0_f64;
    let mut sum_tt = 0.0_f64;
    let mut sum_ty = 0.0_f64;
    let mut count = 0usize;
    let mut started = false;

    for (i, &y) in curve_db.iter().enumerate() {
        if !started && y <= start_db {
            started = true;
        }
        if started {
            if y < end_db {
                break;
            }
            let t = (i as f64) / sr;
            sum_t += t;
            sum_y += y;
            sum_tt += t * t;
            sum_ty += t * y;
            count += 1;
        }
    }

    if count < 2 {
        return None;
    }
    let c = count as f64;
    let denom = c * sum_tt - sum_t * sum_t;
    if denom.abs() <= 1e-18 {
        return None;
    }
    let slope = (c * sum_ty - sum_t * sum_y) / denom;
    if slope >= -1e-9 || !slope.is_finite() {
        return None;
    }
    Some((-60.0 / slope).clamp(0.01, 60.0))
}
