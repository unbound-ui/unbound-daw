use super::types::{
    BpfHarmonicSignature, DoaAzimuthEstimate, MAX_BPF_HARMONICS, UavRotorProfile,
    UavSignatureModelError,
};

pub fn speed_of_sound_air_m_s(temp_c: f64) -> Result<f64, UavSignatureModelError> {
    if !temp_c.is_finite() || !(-50.0..=60.0).contains(&temp_c) {
        return Err(UavSignatureModelError::InvalidArrayNode);
    }
    Ok(331.3 + 0.606 * temp_c)
}

pub fn compute_bpf_harmonic_signature(
    profile: &UavRotorProfile,
    rpm: f64,
    temp_c: f64,
    noise_floor_db: f64,
    required_snr_db: f64,
) -> Result<BpfHarmonicSignature, UavSignatureModelError> {
    if profile.rotor_count == 0
        || profile.blades_per_rotor == 0
        || profile.harmonic_count == 0
        || usize::from(profile.harmonic_count) > MAX_BPF_HARMONICS
        || !profile.hover_rpm_min.is_finite()
        || !profile.hover_rpm_max.is_finite()
        || profile.hover_rpm_min <= 0.0
        || profile.hover_rpm_max < profile.hover_rpm_min
        || !rpm.is_finite()
        || rpm <= 0.0
        || !profile.source_spl_1m_db.is_finite()
        || !noise_floor_db.is_finite()
        || !required_snr_db.is_finite()
    {
        return Err(UavSignatureModelError::InvalidRotorProfile);
    }
    let speed = speed_of_sound_air_m_s(temp_c)?;
    let fundamental = f64::from(profile.blades_per_rotor) * rpm / 60.0;
    let mut harmonics = Vec::with_capacity(usize::from(profile.harmonic_count));
    for idx in 1..=profile.harmonic_count {
        harmonics.push(fundamental * f64::from(idx));
    }
    let link_budget_db = (profile.source_spl_1m_db - noise_floor_db - required_snr_db).max(0.0);
    let max_range_m = 10.0_f64.powf(link_budget_db / 20.0);
    Ok(BpfHarmonicSignature {
        profile_id: profile.profile_id,
        fundamental_bpf_hz: fundamental,
        harmonic_freqs_hz: harmonics,
        speed_of_sound_m_s: speed,
        max_detection_range_m: max_range_m,
    })
}

pub fn solve_doa_azimuth_deg(
    tdoa_s: f64,
    baseline_m: f64,
    temp_c: f64,
) -> Result<DoaAzimuthEstimate, UavSignatureModelError> {
    if !tdoa_s.is_finite() || !baseline_m.is_finite() || baseline_m <= 0.0 {
        return Err(UavSignatureModelError::InvalidDoaObservation);
    }
    let speed = speed_of_sound_air_m_s(temp_c)?;
    let raw_sin = (speed * tdoa_s) / baseline_m;
    let clamped = !(-1.0..=1.0).contains(&raw_sin);
    let norm_sin = raw_sin.clamp(-1.0, 1.0);
    let azimuth_deg = norm_sin.asin().to_degrees();
    Ok(DoaAzimuthEstimate {
        azimuth_deg,
        tdoa_s,
        normalized_sin_theta: norm_sin,
        clamped,
    })
}
