use super::types::{
    CEMENT_BOND_SCHEMA_VERSION, CblCalibrationSpec, CementBondCblVdlModel, CementBondError,
    CementBondEvaluation, CementBondGrade, CementEvaluationStandard, CementIntervalRecord,
    MAX_CEMENT_INTERVALS,
};
use std::collections::BTreeMap;

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

pub fn validate_cbl_calibration(cal: &CblCalibrationSpec) -> Result<(), CementBondError> {
    if !cal.casing_outer_diameter_mm.is_finite()
        || cal.casing_outer_diameter_mm <= 0.0
        || !cal.casing_wall_thickness_mm.is_finite()
        || cal.casing_wall_thickness_mm <= 0.0
        || !cal.receiver_spacing_m.is_finite()
        || cal.receiver_spacing_m <= 0.0
        || !cal.free_pipe_amplitude_mv.is_finite()
        || cal.free_pipe_amplitude_mv <= 0.0
        || !cal.full_bond_attenuation_db_m.is_finite()
        || cal.full_bond_attenuation_db_m <= 0.0
        || !cal.excellent_bond_index_min.is_finite()
        || !cal.good_bond_index_min.is_finite()
        || !cal.moderate_bond_index_min.is_finite()
        || !cal.min_vdl_formation_arrival_ratio.is_finite()
        || !(0.0..=1.0).contains(&cal.min_vdl_formation_arrival_ratio)
        || cal.moderate_bond_index_min <= 0.0
        || cal.good_bond_index_min <= cal.moderate_bond_index_min
        || cal.excellent_bond_index_min <= cal.good_bond_index_min
        || cal.excellent_bond_index_min > 1.0
    {
        return Err(CementBondError::InvalidCalibrationSpec);
    }
    Ok(())
}

pub fn evaluate_cement_interval(
    record: &CementIntervalRecord,
    cal: &CblCalibrationSpec,
) -> Result<CementBondEvaluation, CementBondError> {
    validate_cbl_calibration(cal)?;
    if !record.top_depth_m.is_finite()
        || !record.bottom_depth_m.is_finite()
        || record.top_depth_m < 0.0
        || record.bottom_depth_m <= record.top_depth_m
        || !record.mean_cbl_amplitude_mv.is_finite()
        || record.mean_cbl_amplitude_mv <= 0.0
        || !record.vdl_casing_wave_ratio.is_finite()
        || !(0.0..=1.0).contains(&record.vdl_casing_wave_ratio)
        || !record.vdl_formation_arrival_ratio.is_finite()
        || !(0.0..=1.0).contains(&record.vdl_formation_arrival_ratio)
        || !record.transit_time_us.is_finite()
        || record.transit_time_us <= 0.0
    {
        return Err(CementBondError::InvalidIntervalRecord);
    }
    let ratio = (cal.free_pipe_amplitude_mv / record.mean_cbl_amplitude_mv).max(1.0);
    let attenuation_db_m = (20.0 / cal.receiver_spacing_m) * ratio.log10();
    let bond_index = (attenuation_db_m / cal.full_bond_attenuation_db_m).clamp(0.0, 1.0);
    let first_interface_good = bond_index >= cal.good_bond_index_min;
    let second_interface_good = record.vdl_formation_arrival_ratio
        >= cal.min_vdl_formation_arrival_ratio
        && record.vdl_casing_wave_ratio <= 0.45;
    let (grade, verdict_zh) = if bond_index >= cal.excellent_bond_index_min && second_interface_good
    {
        (
            CementBondGrade::ExcellentIsolation,
            String::from("一二界面胶结优质，层间封隔完整，允许射孔完井"),
        )
    } else if first_interface_good && second_interface_good {
        (
            CementBondGrade::GoodAcceptable,
            String::from("套管与地层双界面胶结合格，满足油气层封隔要求"),
        )
    } else if bond_index >= cal.moderate_bond_index_min {
        (
            CementBondGrade::ModerateMicroannulus,
            String::from("检出疑似第一界面微环隙或二界面胶结偏弱，建议加压复测"),
        )
    } else {
        (
            CementBondGrade::PoorChannelingReject,
            String::from("套管胶结指数偏低存在窜槽风险，判定不合格需挤水泥补救"),
        )
    };
    Ok(CementBondEvaluation {
        interval_id: record.interval_id,
        interval_length_m: record.bottom_depth_m - record.top_depth_m,
        attenuation_db_m,
        bond_index,
        first_interface_good,
        second_interface_good,
        grade,
        verdict_zh,
    })
}

impl CementBondCblVdlModel {
    pub fn default_completion_well() -> Self {
        Self {
            schema_version: CEMENT_BOND_SCHEMA_VERSION,
            well_completion_code: String::from("完井固井验收一号台账"),
            standard: CementEvaluationStandard::Syt6592ChinaCementBond,
            calibration: CblCalibrationSpec {
                casing_outer_diameter_mm: 139.7,
                casing_wall_thickness_mm: 9.17,
                receiver_spacing_m: 0.9144,
                free_pipe_amplitude_mv: 65.0,
                full_bond_attenuation_db_m: 24.0,
                excellent_bond_index_min: 0.85,
                good_bond_index_min: 0.65,
                moderate_bond_index_min: 0.45,
                min_vdl_formation_arrival_ratio: 0.55,
            },
            intervals: BTreeMap::new(),
            checksum_fnv1a_64: 0,
        }
    }

    pub fn validate(&self) -> Result<(), CementBondError> {
        if self.well_completion_code.trim().is_empty() {
            return Err(CementBondError::EmptyCompletionCode);
        }
        validate_cbl_calibration(&self.calibration)?;
        if self.intervals.len() > MAX_CEMENT_INTERVALS {
            return Err(CementBondError::IntervalCapacityExceeded);
        }
        for record in self.intervals.values() {
            let _ = evaluate_cement_interval(record, &self.calibration)?;
        }
        Ok(())
    }

    pub fn recompute_checksum(&mut self) -> Result<u64, CementBondError> {
        self.checksum_fnv1a_64 = 0;
        let bytes = serde_json::to_vec(self)
            .map_err(|err| CementBondError::CodecFailed(err.to_string()))?;
        let digest = fnv1a_64(&bytes);
        self.checksum_fnv1a_64 = digest;
        Ok(digest)
    }

    pub fn verify_checksum(&self) -> Result<(), CementBondError> {
        let mut copy = self.clone();
        let expected = copy.checksum_fnv1a_64;
        let actual = copy.recompute_checksum()?;
        if expected != actual {
            return Err(CementBondError::ChecksumMismatch { expected, actual });
        }
        Ok(())
    }

    pub fn to_extra_field_json(&self) -> Result<String, CementBondError> {
        self.validate()?;
        serde_json::to_string(self).map_err(|err| CementBondError::CodecFailed(err.to_string()))
    }

    pub fn from_extra_field_json(payload: &str) -> Result<Self, CementBondError> {
        let model: Self = serde_json::from_str(payload)
            .map_err(|err| CementBondError::CodecFailed(err.to_string()))?;
        model.validate()?;
        model.verify_checksum()?;
        Ok(model)
    }
}
