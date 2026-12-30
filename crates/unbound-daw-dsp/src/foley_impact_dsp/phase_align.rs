use super::config::{MAX_PHASE_SHIFT_SAMPLES, PhaseAlignEstimate, sanitize_f64};
use super::error::FoleyDspError;

const DELAY_RING_LEN: usize = 1024;
const DELAY_RING_MASK: usize = DELAY_RING_LEN - 1;

#[derive(Debug, Clone)]
pub(crate) struct MicroPhaseDelayLine {
    ring: Vec<f64>,
    write_pos: usize,
}

impl MicroPhaseDelayLine {
    pub(crate) fn new() -> Self {
        Self {
            ring: vec![0.0; DELAY_RING_LEN],
            write_pos: 0,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.ring.fill(0.0);
        self.write_pos = 0;
    }

    #[inline]
    pub(crate) fn process(&mut self, input: f64, delay_samples_frac: f64) -> f64 {
        let x = sanitize_f64(input);
        self.ring[self.write_pos] = x;

        let delay = delay_samples_frac.clamp(0.0, MAX_PHASE_SHIFT_SAMPLES as f64);
        let out = if delay < 1e-9 {
            x
        } else if delay < 1.0 {
            let prev = self.ring[self.write_pos.wrapping_sub(1) & DELAY_RING_MASK];
            x + (prev - x) * delay
        } else {
            let d_int = delay.floor() as usize;
            let frac = delay - (d_int as f64);
            if frac < 1e-9 {
                self.ring[self.write_pos.wrapping_sub(d_int) & DELAY_RING_MASK]
            } else {
                let y_m1 = self.ring[self.write_pos.wrapping_sub(d_int - 1) & DELAY_RING_MASK];
                let y_0 = self.ring[self.write_pos.wrapping_sub(d_int) & DELAY_RING_MASK];
                let y_p1 = self.ring[self.write_pos.wrapping_sub(d_int + 1) & DELAY_RING_MASK];
                let y_p2 = self.ring[self.write_pos.wrapping_sub(d_int + 2) & DELAY_RING_MASK];

                let c0 = -frac * (frac - 1.0) * (frac - 2.0) / 6.0;
                let c1 = (frac + 1.0) * (frac - 1.0) * (frac - 2.0) * 0.5;
                let c2 = -(frac + 1.0) * frac * (frac - 2.0) * 0.5;
                let c3 = (frac + 1.0) * frac * (frac - 1.0) / 6.0;
                c0 * y_m1 + c1 * y_0 + c2 * y_p1 + c3 * y_p2
            }
        };

        self.write_pos = (self.write_pos + 1) & DELAY_RING_MASK;
        sanitize_f64(out)
    }
}

pub fn estimate_layer_phase_alignment(
    reference_mono: &[f32],
    target_mono: &[f32],
    max_shift_samples: usize,
) -> Result<PhaseAlignEstimate, FoleyDspError> {
    if reference_mono.is_empty() || target_mono.is_empty() {
        return Err(FoleyDspError::EmptyAnalysisBuffer);
    }
    if max_shift_samples > MAX_PHASE_SHIFT_SAMPLES {
        return Err(FoleyDspError::InvalidMaxShift {
            max_shift_samples,
            max_allowed: MAX_PHASE_SHIFT_SAMPLES,
        });
    }

    let len = reference_mono.len().min(target_mono.len());
    let max_shift = (max_shift_samples as i32).min((len.saturating_sub(1)) as i32);

    let mut best_shift: i32 = 0;
    let mut best_signed_corr: f64 = 0.0;
    let mut best_abs_corr: f64 = -1.0;

    for shift in -max_shift..=max_shift {
        let mut dot = 0.0_f64;
        let mut ref_energy = 0.0_f64;
        let mut tgt_energy = 0.0_f64;

        let start = shift.max(0) as usize;
        let end = if shift < 0 {
            len.saturating_sub((-shift) as usize)
        } else {
            len
        };

        for (i, &ref_sample) in reference_mono.iter().enumerate().take(end).skip(start) {
            let tgt_idx = (i as isize - shift as isize) as usize;
            let r = sanitize_f64(ref_sample as f64);
            let t = sanitize_f64(target_mono[tgt_idx] as f64);
            dot += r * t;
            ref_energy += r * r;
            tgt_energy += t * t;
        }

        let denom = (ref_energy * tgt_energy).sqrt();
        let corr = if denom > 1e-12 { dot / denom } else { 0.0 };
        let abs_corr = corr.abs();

        let is_better = abs_corr > best_abs_corr + 1e-12
            || ((abs_corr - best_abs_corr).abs() <= 1e-12 && shift.abs() < best_shift.abs());
        if is_better {
            best_abs_corr = abs_corr;
            best_signed_corr = corr;
            best_shift = shift;
        }
    }

    let invert_polarity = best_signed_corr < 0.0;
    let polarity_sign = if invert_polarity { -1.0 } else { 1.0 };

    let mut unaligned_peak = 0.0_f64;
    let mut aligned_peak = 0.0_f64;
    for i in 0..len {
        let r = sanitize_f64(reference_mono[i] as f64);
        let t_raw = sanitize_f64(target_mono[i] as f64);
        unaligned_peak = unaligned_peak.max((r + t_raw).abs());

        let shifted_idx = i as isize - best_shift as isize;
        let t_aligned = if shifted_idx >= 0 && (shifted_idx as usize) < len {
            sanitize_f64(target_mono[shifted_idx as usize] as f64) * polarity_sign
        } else {
            0.0
        };
        aligned_peak = aligned_peak.max((r + t_aligned).abs());
    }

    let energy_gain_db = if unaligned_peak > 1e-12 && aligned_peak > 1e-12 {
        20.0 * (aligned_peak / unaligned_peak).log10()
    } else {
        0.0
    };

    Ok(PhaseAlignEstimate {
        optimal_shift_samples: best_shift,
        invert_polarity,
        peak_correlation: best_abs_corr.max(0.0),
        energy_gain_db,
    })
}
