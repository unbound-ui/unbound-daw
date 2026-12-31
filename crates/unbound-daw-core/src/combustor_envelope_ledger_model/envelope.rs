use crate::combustor_envelope_ledger_model::types::{
    CombustorEnvelopeError, CombustorEnvelopeThresholds, CombustorEnvelopeVerdict,
    CombustorOperatingPointRecord, EnvelopeProtectionGrade,
};

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

pub fn validate_envelope_thresholds(
    thresholds: &CombustorEnvelopeThresholds,
) -> Result<(), CombustorEnvelopeError> {
    if !thresholds.rumble_warn_kpa_rms.is_finite()
        || !thresholds.humming_warn_kpa_rms.is_finite()
        || !thresholds.screech_warn_kpa_rms.is_finite()
        || !thresholds.runback_pressure_kpa_rms.is_finite()
        || !thresholds.trip_pressure_kpa_rms.is_finite()
        || !thresholds.rayleigh_precursor_limit.is_finite()
        || !thresholds.lean_blowout_equiv_floor.is_finite()
        || thresholds.rumble_warn_kpa_rms <= 0.0
        || thresholds.humming_warn_kpa_rms <= 0.0
        || thresholds.screech_warn_kpa_rms <= 0.0
        || thresholds.runback_pressure_kpa_rms <= thresholds.humming_warn_kpa_rms
        || thresholds.trip_pressure_kpa_rms <= thresholds.runback_pressure_kpa_rms
        || !(0.05..=1.0).contains(&thresholds.rayleigh_precursor_limit)
        || !(0.1..=1.0).contains(&thresholds.lean_blowout_equiv_floor)
    {
        return Err(CombustorEnvelopeError::InvalidThresholdOrder);
    }
    Ok(())
}

pub fn evaluate_operating_point(
    rec: &CombustorOperatingPointRecord,
    thresholds: &CombustorEnvelopeThresholds,
) -> Result<CombustorEnvelopeVerdict, CombustorEnvelopeError> {
    validate_envelope_thresholds(thresholds)?;
    if !rec.load_pct.is_finite()
        || !(0.0..=120.0).contains(&rec.load_pct)
        || !rec.equivalence_ratio.is_finite()
        || !(0.05..=2.0).contains(&rec.equivalence_ratio)
        || !rec.pilot_fuel_split_pct.is_finite()
        || !(0.0..=100.0).contains(&rec.pilot_fuel_split_pct)
        || !rec.dominant_freq_hz.is_finite()
        || rec.dominant_freq_hz <= 0.0
        || !rec.dynamic_pressure_kpa_rms.is_finite()
        || rec.dynamic_pressure_kpa_rms < 0.0
        || !rec.normalized_rayleigh_index.is_finite()
        || !(-1.0..=1.0).contains(&rec.normalized_rayleigh_index)
        || !rec.lco_growth_rate_per_s.is_finite()
    {
        return Err(CombustorEnvelopeError::InvalidOperatingPointMetric);
    }
    let band_warn = if rec.dominant_freq_hz < 80.0 {
        thresholds.rumble_warn_kpa_rms
    } else if rec.dominant_freq_hz <= 600.0 {
        thresholds.humming_warn_kpa_rms
    } else {
        thresholds.screech_warn_kpa_rms
    };
    let lean_risk = rec.equivalence_ratio <= thresholds.lean_blowout_equiv_floor;
    let rayleigh_high = rec.normalized_rayleigh_index >= thresholds.rayleigh_precursor_limit;
    let (grade, recommended_pilot_delta_pct, max_hold_seconds, verdict_zh) =
        if rec.dynamic_pressure_kpa_rms >= thresholds.trip_pressure_kpa_rms
            || (rec.dynamic_pressure_kpa_rms >= thresholds.runback_pressure_kpa_rms
                && rayleigh_high
                && rec.lco_growth_rate_per_s >= 1.5)
        {
            (
                EnvelopeProtectionGrade::EmergencyTripProtection,
                5.0,
                3,
                String::from("触发极限环振荡高幅越限，立即执行燃烧室紧急跳机保护"),
            )
        } else if rec.dynamic_pressure_kpa_rms >= thresholds.runback_pressure_kpa_rms
            || (lean_risk && rayleigh_high)
        {
            (
                EnvelopeProtectionGrade::LoadRunbackTuning,
                3.0,
                30,
                String::from("超出安全工况包线，建议自动减负荷并提高值班燃料分级比例"),
            )
        } else if rec.dynamic_pressure_kpa_rms >= band_warn || rayleigh_high {
            (
                EnvelopeProtectionGrade::PrecursorWatch,
                1.5,
                300,
                String::from("检出正瑞利耦合或频段脉动前兆，保持加密趋势监视"),
            )
        } else {
            (
                EnvelopeProtectionGrade::NominalSafeEnvelope,
                0.0,
                3_600,
                String::from("当前工况位于燃烧室安全稳定包线内，允许稳态运行"),
            )
        };
    Ok(CombustorEnvelopeVerdict {
        record_id: rec.record_id,
        grade,
        recommended_pilot_delta_pct,
        max_hold_seconds,
        verdict_zh,
    })
}
