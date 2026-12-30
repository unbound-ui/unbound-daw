use super::radix2_fft::{Complex64, fft_in_place, ifft_in_place};
use super::spectral_morph::ZeroPhaseMode;
use super::{FRAME_SAMPLES, MAX_HARMONICS, PlannerError, TERRAIN_SUMMARY_POINTS};

const MIN_PHASE_LOG_FLOOR: f64 = 1e-9;

pub fn resynthesize_zero_phase_frame(
    mags: &[f64; MAX_HARMONICS],
    phase_mode: ZeroPhaseMode,
) -> Result<[f32; FRAME_SAMPLES], PlannerError> {
    let mut spectrum = vec![Complex64::zero(); FRAME_SAMPLES];
    let half_n = (FRAME_SAMPLES / 2) as f64;

    match phase_mode {
        ZeroPhaseMode::ZeroPhase => {
            for k in 1..MAX_HARMONICS {
                let amp = mags[k];
                if !amp.is_finite() {
                    return Err(PlannerError::InvalidSpec {
                        field: "magnitude_non_finite",
                    });
                }
                let scaled = amp.max(0.0) * half_n;
                spectrum[k] = Complex64::new(scaled, 0.0);
                spectrum[FRAME_SAMPLES - k] = Complex64::new(scaled, 0.0);
            }
        }
        ZeroPhaseMode::MinimumPhaseAligned => {
            let phases = compute_minimum_phase_table(mags)?;
            for k in 1..MAX_HARMONICS {
                let amp = mags[k];
                if !amp.is_finite() {
                    return Err(PlannerError::InvalidSpec {
                        field: "magnitude_non_finite",
                    });
                }
                let scaled = amp.max(0.0) * half_n;
                let ph = phases[k];
                let c = Complex64::new(scaled * ph.cos(), scaled * ph.sin());
                spectrum[k] = c;
                spectrum[FRAME_SAMPLES - k] = c.conj();
            }
        }
    }

    spectrum[0] = Complex64::zero();
    spectrum[FRAME_SAMPLES / 2] = Complex64::zero();
    ifft_in_place(&mut spectrum)?;

    let mut time = [0.0_f64; FRAME_SAMPLES];
    let mut sum = 0.0_f64;
    for (dst, c) in time.iter_mut().zip(spectrum.iter()) {
        *dst = c.re;
        sum += c.re;
    }
    let dc = sum / (FRAME_SAMPLES as f64);
    let mut peak = 0.0_f64;
    for sample in time.iter_mut() {
        *sample -= dc;
        let abs_v = sample.abs();
        if abs_v > peak {
            peak = abs_v;
        }
    }

    let mut out = [0.0_f32; FRAME_SAMPLES];
    if peak > 1e-12 {
        let inv_peak = 1.0 / peak;
        for (dst, &val) in out.iter_mut().zip(time.iter()) {
            let normalized = (val * inv_peak).clamp(-1.0, 1.0) as f32;
            *dst = if normalized == 0.0 { 0.0 } else { normalized };
        }
    }
    Ok(out)
}

fn compute_minimum_phase_table(
    mags: &[f64; MAX_HARMONICS],
) -> Result<[f64; MAX_HARMONICS], PlannerError> {
    let mut cepstrum = vec![Complex64::zero(); FRAME_SAMPLES];
    let dc_log = MIN_PHASE_LOG_FLOOR.ln();
    cepstrum[0] = Complex64::new(dc_log, 0.0);
    cepstrum[FRAME_SAMPLES / 2] = Complex64::new(dc_log, 0.0);
    for k in 1..MAX_HARMONICS {
        let log_mag = mags[k].max(MIN_PHASE_LOG_FLOOR).ln();
        cepstrum[k] = Complex64::new(log_mag, 0.0);
        cepstrum[FRAME_SAMPLES - k] = Complex64::new(log_mag, 0.0);
    }

    ifft_in_place(&mut cepstrum)?;
    for item in cepstrum.iter_mut().take(FRAME_SAMPLES / 2).skip(1) {
        *item = item.scale(2.0);
    }
    for item in cepstrum.iter_mut().skip(FRAME_SAMPLES / 2 + 1) {
        *item = Complex64::zero();
    }
    fft_in_place(&mut cepstrum)?;

    let mut phases = [0.0_f64; MAX_HARMONICS];
    for (k, slot) in phases.iter_mut().enumerate().skip(1) {
        *slot = cepstrum[k].im;
    }
    Ok(phases)
}

pub fn build_terrain_summary(frame: &[f32; FRAME_SAMPLES]) -> [f32; TERRAIN_SUMMARY_POINTS] {
    let mut summary = [0.0_f32; TERRAIN_SUMMARY_POINTS];
    let bucket_len = FRAME_SAMPLES / TERRAIN_SUMMARY_POINTS;
    for (idx, slot) in summary.iter_mut().enumerate() {
        let start = idx * bucket_len;
        let end = start + bucket_len;
        let mut best = 0.0_f32;
        for &sample in frame.iter().take(end).skip(start) {
            if sample.is_finite() && sample.abs() > best.abs() {
                best = sample;
            }
        }
        let clamped = best.clamp(-1.0, 1.0);
        *slot = if clamped == 0.0 { 0.0 } else { clamped };
    }
    summary
}
