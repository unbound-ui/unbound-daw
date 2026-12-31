use std::collections::BTreeSet;

use crate::bess_thermal_vent_ae_model::types::{
    BessAeObservationFrame, BessModelError, BessThermalAssessment, CellChemistryKind,
    FNV1A_64_OFFSET_BASIS, FNV1A_64_PRIME, MAX_BESS_RACKS, ThermalRunawayStage,
};

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

fn chemistry_profile(chemistry: CellChemistryKind) -> (u8, f32, f32) {
    match chemistry {
        CellChemistryKind::LfpPrismatic => (1_u8, 75.0_f32, 110.0_f32),
        CellChemistryKind::NcmPouch => (2_u8, 65.0_f32, 95.0_f32),
        CellChemistryKind::NcmCylindrical => (3_u8, 68.0_f32, 98.0_f32),
        CellChemistryKind::SodiumIon => (4_u8, 72.0_f32, 105.0_f32),
    }
}

fn stage_code(stage: ThermalRunawayStage) -> u8 {
    match stage {
        ThermalRunawayStage::NominalIdle => 0_u8,
        ThermalRunawayStage::SwellingStrainPrecursor => 1_u8,
        ThermalRunawayStage::ElectrolyteBoilingWarning => 2_u8,
        ThermalRunawayStage::SafetyValveVentingAlarm => 3_u8,
        ThermalRunawayStage::PropagatingRunawayCritical => 4_u8,
    }
}

fn stage_lead_time_sec(stage: ThermalRunawayStage) -> u32 {
    match stage {
        ThermalRunawayStage::NominalIdle => 1800_u32,
        ThermalRunawayStage::SwellingStrainPrecursor => 600_u32,
        ThermalRunawayStage::ElectrolyteBoilingWarning => 240_u32,
        ThermalRunawayStage::SafetyValveVentingAlarm => 45_u32,
        ThermalRunawayStage::PropagatingRunawayCritical => 0_u32,
    }
}

fn validate_threshold(value: f32, upper_bound: Option<f32>) -> Result<(), BessModelError> {
    if !value.is_finite() {
        return Err(BessModelError::NonFiniteMetric);
    }
    if value < 0.0_f32 {
        return Err(BessModelError::OutOfRangeMetric);
    }
    if let Some(limit) = upper_bound
        && value > limit
    {
        return Err(BessModelError::OutOfRangeMetric);
    }
    Ok(())
}

fn validate_frame(frame: &BessAeObservationFrame) -> Result<(), BessModelError> {
    if usize::from(frame.rack_id) >= MAX_BESS_RACKS {
        return Err(BessModelError::RackCapacityExceeded);
    }
    let metrics = [
        frame.cell_temp_c,
        frame.temp_rise_rate_c_per_min,
        frame.ae_rms_norm,
        frame.boiling_hf_band_ratio,
        frame.venting_crest_factor,
        frame.kurtosis,
    ];
    for metric in metrics {
        if !metric.is_finite() {
            return Err(BessModelError::NonFiniteMetric);
        }
    }
    if frame.ae_rms_norm < 0.0_f32 || frame.ae_rms_norm > 1.0_f32 {
        return Err(BessModelError::OutOfRangeMetric);
    }
    if frame.boiling_hf_band_ratio < 0.0_f32 || frame.boiling_hf_band_ratio > 1.0_f32 {
        return Err(BessModelError::OutOfRangeMetric);
    }
    if frame.venting_crest_factor < 0.0_f32 || frame.kurtosis < 0.0_f32 {
        return Err(BessModelError::OutOfRangeMetric);
    }
    Ok(())
}

fn classify_frame_stage(
    frame: &BessAeObservationFrame,
    temp_warn: f32,
    temp_crit: f32,
    boiling_ratio_threshold: f32,
    venting_crest_threshold: f32,
) -> ThermalRunawayStage {
    let boiling_hit = frame.boiling_hf_band_ratio >= boiling_ratio_threshold;
    let venting_hit = frame.venting_crest_factor >= venting_crest_threshold;

    if frame.cell_temp_c >= temp_crit
        || frame.temp_rise_rate_c_per_min >= 10.0_f32
        || (frame.valve_pop_burst_count >= 4 && boiling_hit && venting_hit)
    {
        ThermalRunawayStage::PropagatingRunawayCritical
    } else if frame.valve_pop_burst_count >= 1 || (venting_hit && frame.kurtosis >= 6.0_f32) {
        ThermalRunawayStage::SafetyValveVentingAlarm
    } else if boiling_hit
        || (frame.cell_temp_c >= temp_warn && frame.temp_rise_rate_c_per_min >= 2.0_f32)
    {
        ThermalRunawayStage::ElectrolyteBoilingWarning
    } else if frame.ae_rms_norm >= 0.25_f32
        || frame.temp_rise_rate_c_per_min >= 0.8_f32
        || frame.kurtosis >= 4.0_f32
    {
        ThermalRunawayStage::SwellingStrainPrecursor
    } else {
        ThermalRunawayStage::NominalIdle
    }
}

fn compute_frame_risk_score(
    frame: &BessAeObservationFrame,
    stage: ThermalRunawayStage,
    temp_crit: f32,
    boiling_ratio_threshold: f32,
    venting_crest_threshold: f32,
) -> f32 {
    let stage_base = match stage {
        ThermalRunawayStage::NominalIdle => 5.0_f32,
        ThermalRunawayStage::SwellingStrainPrecursor => 25.0_f32,
        ThermalRunawayStage::ElectrolyteBoilingWarning => 55.0_f32,
        ThermalRunawayStage::SafetyValveVentingAlarm => 80.0_f32,
        ThermalRunawayStage::PropagatingRunawayCritical => 96.0_f32,
    };
    let temp_term = ((frame.cell_temp_c - 25.0_f32) / (temp_crit - 25.0_f32).max(1.0_f32))
        .clamp(0.0_f32, 1.0_f32)
        * 12.0_f32;
    let boil_denom = boiling_ratio_threshold.max(0.05_f32);
    let boil_term = (frame.boiling_hf_band_ratio / boil_denom).clamp(0.0_f32, 1.2_f32) * 8.0_f32;
    let crest_denom = venting_crest_threshold.max(1.0_f32);
    let vent_term = (frame.venting_crest_factor / crest_denom).clamp(0.0_f32, 1.2_f32) * 6.0_f32;
    let ae_term = frame.ae_rms_norm.clamp(0.0_f32, 1.0_f32) * 4.0_f32;
    (stage_base
        + temp_term * 0.4_f32
        + boil_term * 0.3_f32
        + vent_term * 0.2_f32
        + ae_term * 0.1_f32)
        .clamp(0.0_f32, 100.0_f32)
}

struct FingerprintInput {
    chemistry_code: u8,
    stage: ThermalRunawayStage,
    highest_risk_rack_id: u16,
    risk_score_pct: f32,
    boiling_confidence_pct: f32,
    valve_vent_detected: bool,
    estimated_lead_time_sec: u32,
    frame_count: usize,
}

fn compute_fingerprint(input: &FingerprintInput) -> u64 {
    let mut material = Vec::with_capacity(32);
    material.push(input.chemistry_code);
    material.push(stage_code(input.stage));
    material.extend_from_slice(&input.highest_risk_rack_id.to_le_bytes());
    material.extend_from_slice(&input.risk_score_pct.to_bits().to_le_bytes());
    material.extend_from_slice(&input.boiling_confidence_pct.to_bits().to_le_bytes());
    material.push(u8::from(input.valve_vent_detected));
    material.extend_from_slice(&input.estimated_lead_time_sec.to_le_bytes());
    material.extend_from_slice(&(input.frame_count as u64).to_le_bytes());
    fnv1a_64(&material)
}

pub fn active_rack_ids(frames: &[BessAeObservationFrame]) -> BTreeSet<u16> {
    let mut ids = BTreeSet::new();
    for frame in frames {
        ids.insert(frame.rack_id);
    }
    ids
}

pub fn evaluate_bess_thermal_stage(
    chemistry: CellChemistryKind,
    frames: &[BessAeObservationFrame],
    boiling_ratio_threshold: f32,
    venting_crest_threshold: f32,
) -> Result<BessThermalAssessment, BessModelError> {
    if frames.is_empty() {
        return Err(BessModelError::EmptyObservationFrames);
    }
    validate_threshold(boiling_ratio_threshold, Some(1.0_f32))?;
    validate_threshold(venting_crest_threshold, None)?;

    let (chem_code, temp_warn, temp_crit) = chemistry_profile(chemistry);

    let mut worst_stage = ThermalRunawayStage::NominalIdle;
    let mut highest_risk_rack_id = frames[0].rack_id;
    let mut max_risk_score = -1.0_f32;
    let mut max_boiling_ratio = 0.0_f32;
    let mut valve_vent_detected = false;

    for frame in frames {
        validate_frame(frame)?;
        let stage = classify_frame_stage(
            frame,
            temp_warn,
            temp_crit,
            boiling_ratio_threshold,
            venting_crest_threshold,
        );
        let score = compute_frame_risk_score(
            frame,
            stage,
            temp_crit,
            boiling_ratio_threshold,
            venting_crest_threshold,
        );
        if stage > worst_stage
            || (stage == worst_stage
                && (score > max_risk_score
                    || ((score - max_risk_score).abs() <= f32::EPSILON
                        && frame.rack_id < highest_risk_rack_id)))
        {
            worst_stage = stage;
            max_risk_score = score;
            highest_risk_rack_id = frame.rack_id;
        }
        if frame.boiling_hf_band_ratio > max_boiling_ratio {
            max_boiling_ratio = frame.boiling_hf_band_ratio;
        }
        if stage >= ThermalRunawayStage::SafetyValveVentingAlarm || frame.valve_pop_burst_count >= 1
        {
            valve_vent_detected = true;
        }
    }

    let boil_denom = boiling_ratio_threshold.max(0.05_f32);
    let boiling_confidence_pct =
        ((max_boiling_ratio / boil_denom) * 70.0_f32).clamp(0.0_f32, 100.0_f32);
    let risk_score_pct = max_risk_score.clamp(0.0_f32, 100.0_f32);
    let estimated_lead_time_sec = stage_lead_time_sec(worst_stage);
    let fingerprint_fnv1a64 = compute_fingerprint(&FingerprintInput {
        chemistry_code: chem_code,
        stage: worst_stage,
        highest_risk_rack_id,
        risk_score_pct,
        boiling_confidence_pct,
        valve_vent_detected,
        estimated_lead_time_sec,
        frame_count: frames.len(),
    });

    Ok(BessThermalAssessment {
        chemistry,
        stage: worst_stage,
        highest_risk_rack_id,
        risk_score_pct,
        boiling_confidence_pct,
        valve_vent_detected,
        estimated_lead_time_sec,
        fingerprint_fnv1a64,
    })
}
