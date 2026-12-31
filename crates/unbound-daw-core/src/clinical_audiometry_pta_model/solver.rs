use super::types::{
    ABG_CONDUCTIVE_THRESHOLD_DB, AudiometryPtaError, EarAudiogram, EarPtaSummary, HearingLossType,
    MAX_HEARING_LEVEL_DB_HL, MIN_HEARING_LEVEL_DB_HL, PTA4_FREQS_HZ,
};

pub fn compute_ear_pta_summary(
    ear: &EarAudiogram,
    opposite_bone_best_db_hl: f64,
    interaural_attenuation_db: f64,
) -> Result<EarPtaSummary, AudiometryPtaError> {
    if !opposite_bone_best_db_hl.is_finite() || !interaural_attenuation_db.is_finite() {
        return Err(AudiometryPtaError::ThresholdOutOfRange);
    }
    let mut air_sum = 0.0;
    let mut bone_sum = 0.0;
    for freq in PTA4_FREQS_HZ {
        let air = ear
            .air_thresholds
            .get(&freq)
            .ok_or(AudiometryPtaError::MissingPta4Frequencies)?;
        let bone = ear
            .bone_thresholds
            .get(&freq)
            .ok_or(AudiometryPtaError::MissingPta4Frequencies)?;
        if !air.threshold_db_hl.is_finite()
            || !bone.threshold_db_hl.is_finite()
            || !(MIN_HEARING_LEVEL_DB_HL..=MAX_HEARING_LEVEL_DB_HL).contains(&air.threshold_db_hl)
            || !(MIN_HEARING_LEVEL_DB_HL..=MAX_HEARING_LEVEL_DB_HL).contains(&bone.threshold_db_hl)
        {
            return Err(AudiometryPtaError::ThresholdOutOfRange);
        }
        air_sum += air.threshold_db_hl;
        bone_sum += bone.threshold_db_hl;
    }
    let pta4_air_db_hl = air_sum / 4.0;
    let pta4_bone_db_hl = bone_sum / 4.0;
    let mean_air_bone_gap_db = pta4_air_db_hl - pta4_bone_db_hl;
    let loss_type = if pta4_air_db_hl <= 20.0 && mean_air_bone_gap_db < ABG_CONDUCTIVE_THRESHOLD_DB
    {
        HearingLossType::Normal
    } else if mean_air_bone_gap_db < ABG_CONDUCTIVE_THRESHOLD_DB {
        HearingLossType::Sensorineural
    } else if pta4_bone_db_hl <= 20.0 {
        HearingLossType::Conductive
    } else {
        HearingLossType::Mixed
    };
    let masking_recommended =
        (pta4_air_db_hl - opposite_bone_best_db_hl) >= interaural_attenuation_db;
    Ok(EarPtaSummary {
        side: ear.side,
        pta4_air_db_hl,
        pta4_bone_db_hl,
        mean_air_bone_gap_db,
        loss_type,
        masking_recommended,
    })
}

pub fn convert_db_hl_to_db_spl(db_hl: f64, retspl_db_spl: f64) -> Result<f64, AudiometryPtaError> {
    if !db_hl.is_finite()
        || !retspl_db_spl.is_finite()
        || !(MIN_HEARING_LEVEL_DB_HL..=MAX_HEARING_LEVEL_DB_HL).contains(&db_hl)
    {
        return Err(AudiometryPtaError::ThresholdOutOfRange);
    }
    Ok(db_hl + retspl_db_spl)
}
