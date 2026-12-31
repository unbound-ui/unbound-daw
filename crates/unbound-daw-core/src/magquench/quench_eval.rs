use super::types::{
    CryoAeSensorNode, MAX_COIL_SECTORS, MagnetCoilSpec, MagquenchModelError, QuenchRiskLevel,
    QuenchSectorAssessment, QuenchSourceKind,
};

const MIN_HELIUM_TEMP_K: f64 = 1.0;
const MAX_HELIUM_TEMP_K: f64 = 20.0;
const MAX_COIL_DIAMETER_M: f64 = 50.0;
const MAX_NOMINAL_CURRENT_A: f64 = 200_000.0;
const MIN_ACOUSTIC_VELOCITY_M_S: f64 = 100.0;
const MAX_ACOUSTIC_VELOCITY_M_S: f64 = 15_000.0;
const MIN_BOILING_DB: f64 = -120.0;
const MAX_BOILING_DB: f64 = 180.0;
const MAX_FELICITY_RATIO: f64 = 2.0;
const MIN_SENSOR_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SENSOR_SAMPLE_RATE_HZ: u32 = 5_000_000;

pub(crate) fn validate_coil_spec(spec: &MagnetCoilSpec) -> Result<(), MagquenchModelError> {
    let diameter_ok = spec.coil_diameter_m.is_finite()
        && spec.coil_diameter_m > 0.0
        && spec.coil_diameter_m <= MAX_COIL_DIAMETER_M;
    let current_ok = spec.nominal_current_a.is_finite()
        && spec.nominal_current_a > 0.0
        && spec.nominal_current_a <= MAX_NOMINAL_CURRENT_A;
    let temp_ok = spec.helium_temp_k.is_finite()
        && spec.helium_temp_k >= MIN_HELIUM_TEMP_K
        && spec.helium_temp_k <= MAX_HELIUM_TEMP_K;
    let velocity_ok = spec.acoustic_velocity_m_s.is_finite()
        && spec.acoustic_velocity_m_s >= MIN_ACOUSTIC_VELOCITY_M_S
        && spec.acoustic_velocity_m_s <= MAX_ACOUSTIC_VELOCITY_M_S;
    let felicity_ok = spec.felicity_warn_ratio.is_finite()
        && spec.felicity_warn_ratio > 0.0
        && spec.felicity_warn_ratio <= 1.0;
    let boiling_ok = spec.boiling_floor_alarm_db.is_finite()
        && spec.boiling_floor_alarm_db >= MIN_BOILING_DB
        && spec.boiling_floor_alarm_db <= MAX_BOILING_DB;

    if diameter_ok && current_ok && temp_ok && velocity_ok && felicity_ok && boiling_ok {
        Ok(())
    } else {
        Err(MagquenchModelError::InvalidCoilSpec)
    }
}

pub(crate) fn validate_sensor_node(sensor: &CryoAeSensorNode) -> Result<(), MagquenchModelError> {
    let label_ok = !sensor.sector_label_zh.trim().is_empty();
    let azimuth_ok =
        sensor.azimuth_deg.is_finite() && sensor.azimuth_deg >= 0.0 && sensor.azimuth_deg < 360.0;
    let rate_ok = sensor.sample_rate_hz >= MIN_SENSOR_SAMPLE_RATE_HZ
        && sensor.sample_rate_hz <= MAX_SENSOR_SAMPLE_RATE_HZ;

    if label_ok && azimuth_ok && rate_ok {
        Ok(())
    } else {
        Err(MagquenchModelError::InvalidObservation)
    }
}

pub(crate) fn validate_assessment(
    assessment: &QuenchSectorAssessment,
    spec: &MagnetCoilSpec,
) -> Result<(), MagquenchModelError> {
    let sector_ok = usize::from(assessment.sector_id) < MAX_COIL_SECTORS;
    let ramp_ok = assessment.ramp_current_a.is_finite() && assessment.ramp_current_a >= 0.0;
    let prev_ok = assessment.prev_max_current_a.is_finite() && assessment.prev_max_current_a > 0.0;
    let felicity_ok = assessment.felicity_ratio.is_finite()
        && assessment.felicity_ratio >= 0.0
        && assessment.felicity_ratio <= MAX_FELICITY_RATIO;
    let boiling_ok = assessment.boiling_floor_db.is_finite()
        && assessment.boiling_floor_db >= MIN_BOILING_DB
        && assessment.boiling_floor_db <= MAX_BOILING_DB;

    if !(sector_ok && ramp_ok && prev_ok && felicity_ok && boiling_ok) {
        return Err(MagquenchModelError::InvalidObservation);
    }

    let _ = classify_quench_risk(
        assessment.felicity_ratio,
        assessment.boiling_floor_db,
        assessment.source_kind,
        spec,
    )?;

    Ok(())
}

pub fn compute_felicity_ratio(
    onset_current_a: f64,
    prev_max_current_a: f64,
) -> Result<f64, MagquenchModelError> {
    if !onset_current_a.is_finite()
        || !prev_max_current_a.is_finite()
        || onset_current_a < 0.0
        || prev_max_current_a <= 0.0
    {
        return Err(MagquenchModelError::InvalidObservation);
    }

    let ratio = onset_current_a / prev_max_current_a;
    if !ratio.is_finite() || ratio < 0.0 || ratio > MAX_FELICITY_RATIO {
        return Err(MagquenchModelError::InvalidObservation);
    }

    Ok(ratio)
}

pub fn classify_quench_risk(
    felicity_ratio: f64,
    boiling_floor_db: f64,
    source_kind: QuenchSourceKind,
    spec: &MagnetCoilSpec,
) -> Result<QuenchRiskLevel, MagquenchModelError> {
    validate_coil_spec(spec)?;

    if !felicity_ratio.is_finite()
        || felicity_ratio < 0.0
        || felicity_ratio > MAX_FELICITY_RATIO
        || !boiling_floor_db.is_finite()
        || boiling_floor_db < MIN_BOILING_DB
        || boiling_floor_db > MAX_BOILING_DB
    {
        return Err(MagquenchModelError::InvalidObservation);
    }

    let dump_ratio = spec.felicity_warn_ratio * 0.75;
    let warn_boiling_db = spec.boiling_floor_alarm_db - 6.0;
    let watch_boiling_db = spec.boiling_floor_alarm_db - 12.0;
    let watch_ratio = (spec.felicity_warn_ratio + 0.10).min(0.95);

    if boiling_floor_db >= spec.boiling_floor_alarm_db
        || felicity_ratio <= dump_ratio
        || (source_kind == QuenchSourceKind::HeliumFilmBoiling
            && (felicity_ratio <= spec.felicity_warn_ratio || boiling_floor_db >= warn_boiling_db))
    {
        return Ok(QuenchRiskLevel::ImmediateDumpAlarm);
    }

    if felicity_ratio <= spec.felicity_warn_ratio
        || boiling_floor_db >= warn_boiling_db
        || source_kind == QuenchSourceKind::HeliumFilmBoiling
    {
        return Ok(QuenchRiskLevel::PrecursorWarning);
    }

    if felicity_ratio <= watch_ratio
        || boiling_floor_db >= watch_boiling_db
        || source_kind == QuenchSourceKind::EpoxyMicroCrack
    {
        return Ok(QuenchRiskLevel::TrainingWatch);
    }

    Ok(QuenchRiskLevel::NominalCold)
}
