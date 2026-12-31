use super::types::{
    AudiologyLedgerError, DPOAE_PASS_SNR_DB, OaeFrequencyPoint, OaeModality, RealEarFittingPoint,
    TEOAE_PASS_REPRODUCIBILITY, VerificationVerdict, Who2021LossGrade,
};

pub fn classify_who_2021_grade(
    better_ear_pta4_db_hl: f64,
) -> Result<Who2021LossGrade, AudiologyLedgerError> {
    if !better_ear_pta4_db_hl.is_finite() || better_ear_pta4_db_hl < -10.0 {
        return Err(AudiologyLedgerError::InvalidClinicalMetric);
    }
    let grade = if better_ear_pta4_db_hl < 20.0 {
        Who2021LossGrade::Normal
    } else if better_ear_pta4_db_hl < 35.0 {
        Who2021LossGrade::Mild
    } else if better_ear_pta4_db_hl < 50.0 {
        Who2021LossGrade::Moderate
    } else if better_ear_pta4_db_hl < 65.0 {
        Who2021LossGrade::ModeratelySevere
    } else if better_ear_pta4_db_hl < 80.0 {
        Who2021LossGrade::Severe
    } else if better_ear_pta4_db_hl < 95.0 {
        Who2021LossGrade::Profound
    } else {
        Who2021LossGrade::Complete
    };
    Ok(grade)
}

pub fn evaluate_oae_point(
    point: &OaeFrequencyPoint,
) -> Result<(f64, VerificationVerdict), AudiologyLedgerError> {
    if !point.response_db_spl.is_finite()
        || !point.noise_floor_db_spl.is_finite()
        || !point.reproducibility.is_finite()
    {
        return Err(AudiologyLedgerError::InvalidClinicalMetric);
    }
    let snr_db = point.response_db_spl - point.noise_floor_db_spl;
    let verdict = match point.modality {
        OaeModality::Dpoae2f1MinusF2 => {
            if snr_db >= DPOAE_PASS_SNR_DB {
                VerificationVerdict::Pass
            } else if snr_db >= 3.0 {
                VerificationVerdict::BorderlineReview
            } else {
                VerificationVerdict::ReferRetest
            }
        }
        OaeModality::TeoaeClickEvoked => {
            if snr_db >= DPOAE_PASS_SNR_DB && point.reproducibility >= TEOAE_PASS_REPRODUCIBILITY {
                VerificationVerdict::Pass
            } else if snr_db >= 3.0 {
                VerificationVerdict::BorderlineReview
            } else {
                VerificationVerdict::ReferRetest
            }
        }
    };
    Ok((snr_db, verdict))
}

pub fn evaluate_rem_deviation(
    point: &RealEarFittingPoint,
) -> Result<(f64, f64, bool), AudiologyLedgerError> {
    if !point.reug_db.is_finite()
        || !point.reog_db.is_finite()
        || !point.rear_measured_db_spl.is_finite()
        || !point.rear_target_db_spl.is_finite()
        || !point.max_tolerance_db.is_finite()
        || point.max_tolerance_db <= 0.0
    {
        return Err(AudiologyLedgerError::InvalidClinicalMetric);
    }
    let reig_db = point.rear_measured_db_spl - point.reug_db;
    let target_error_db = point.rear_measured_db_spl - point.rear_target_db_spl;
    let within_tolerance = target_error_db.abs() <= point.max_tolerance_db;
    Ok((reig_db, target_error_db, within_tolerance))
}
