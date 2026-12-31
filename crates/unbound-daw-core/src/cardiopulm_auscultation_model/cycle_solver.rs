use super::types::{CardiacCycleMarker, CardiacCycleTimingSummary, CardiopulmModelError};

pub fn compute_cardiac_cycle_summary(
    cycles: &[CardiacCycleMarker],
) -> Result<CardiacCycleTimingSummary, CardiopulmModelError> {
    if cycles.is_empty() {
        return Err(CardiopulmModelError::InvalidCardiacCycleTiming);
    }
    let mut total_rr_ms = 0.0_f64;
    let mut total_systole_ms = 0.0_f64;
    let mut total_diastole_ms = 0.0_f64;
    let mut total_amp_ratio = 0.0_f64;
    for cycle in cycles {
        if !cycle.s1_onset_ms.is_finite()
            || !cycle.s2_onset_ms.is_finite()
            || !cycle.next_s1_onset_ms.is_finite()
            || !cycle.s1_peak_amplitude.is_finite()
            || !cycle.s2_peak_amplitude.is_finite()
            || cycle.s1_onset_ms < 0.0
            || cycle.s2_onset_ms <= cycle.s1_onset_ms
            || cycle.next_s1_onset_ms <= cycle.s2_onset_ms
            || cycle.s1_peak_amplitude <= 0.0
            || cycle.s2_peak_amplitude <= 0.0
        {
            return Err(CardiopulmModelError::InvalidCardiacCycleTiming);
        }
        let systole = cycle.s2_onset_ms - cycle.s1_onset_ms;
        let diastole = cycle.next_s1_onset_ms - cycle.s2_onset_ms;
        let rr_ms = cycle.next_s1_onset_ms - cycle.s1_onset_ms;
        total_systole_ms += systole;
        total_diastole_ms += diastole;
        total_rr_ms += rr_ms;
        total_amp_ratio += cycle.s1_peak_amplitude / cycle.s2_peak_amplitude;
    }
    let count_f = cycles.len() as f64;
    let mean_rr_ms = total_rr_ms / count_f;
    let mean_systole_ms = total_systole_ms / count_f;
    let mean_diastole_ms = total_diastole_ms / count_f;
    Ok(CardiacCycleTimingSummary {
        cycle_count: cycles.len(),
        mean_heart_rate_bpm: 60_000.0 / mean_rr_ms,
        mean_systole_ms,
        mean_diastole_ms,
        systole_to_diastole_ratio: mean_systole_ms / mean_diastole_ms,
        s1_to_s2_amplitude_ratio: total_amp_ratio / count_f,
    })
}
