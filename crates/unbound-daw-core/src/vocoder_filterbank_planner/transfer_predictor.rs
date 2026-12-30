use super::{FilterBankPlan, PLANNER_MAX_BANDS};

pub fn predict_formant_band_mapping(
    plan: &FilterBankPlan,
    formant_shift_semitones: f64,
) -> [f32; PLANNER_MAX_BANDS] {
    let mut mapping = [0.0_f32; PLANNER_MAX_BANDS];
    let n = plan.active_bands.min(PLANNER_MAX_BANDS);
    if n <= 1 {
        return mapping;
    }

    let shift = if formant_shift_semitones.is_finite() {
        formant_shift_semitones.clamp(-24.0, 24.0)
    } else {
        0.0
    };
    let ratio = 2.0_f64.powf(shift / 12.0);
    let max_idx = (n - 1) as f64;
    let first_hz = plan.bands[0].center_hz;
    let last_hz = plan.bands[n - 1].center_hz;

    for (i, slot) in mapping.iter_mut().take(n).enumerate() {
        let shifted_hz = plan.bands[i].center_hz * ratio;
        let mapped = if !shifted_hz.is_finite() || shifted_hz <= first_hz {
            0.0
        } else if shifted_hz >= last_hz {
            max_idx
        } else {
            let mut lo = 0usize;
            let mut hi = n - 1;
            while hi - lo > 1 {
                let mid = lo + (hi - lo) / 2;
                if plan.bands[mid].center_hz <= shifted_hz {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let c_lo = plan.bands[lo].center_hz;
            let c_hi = plan.bands[lo + 1].center_hz;
            let span = c_hi - c_lo;
            let frac = if span > 1.0e-12 {
                ((shifted_hz - c_lo) / span).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (lo as f64) + frac
        };
        *slot = mapped.clamp(0.0, max_idx) as f32;
    }

    mapping
}
