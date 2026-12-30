use std::collections::BTreeMap;
use std::fmt::Write;

use crate::stipa_intelligibility_compliance_model::types::{
    ComplianceStandardProfile, IntelligibilityGrade, OctaveBandTiBreakdown,
    STIPA_COMPLIANCE_SCHEMA_VERSION, STIPA_OCTAVE_BAND_COUNT, STIPA_OCTAVE_CENTERS_HZ,
    StipaComplianceError, StipaCompliancePlan, StipaFacilityComplianceReport, StipaVoiceProfile,
    ZoneStipaEvaluation, ZoneStipaMeasurement,
};

const MALE_ALPHA: [f64; STIPA_OCTAVE_BAND_COUNT] =
    [0.085, 0.127, 0.230, 0.233, 0.309, 0.224, 0.173];
const MALE_BETA: [f64; STIPA_OCTAVE_BAND_COUNT - 1] = [0.085, 0.078, 0.065, 0.011, 0.047, 0.095];
const FEMALE_ALPHA: [f64; STIPA_OCTAVE_BAND_COUNT] =
    [0.0, 0.117, 0.223, 0.216, 0.328, 0.250, 0.194];
const FEMALE_BETA: [f64; STIPA_OCTAVE_BAND_COUNT - 1] = [0.0, 0.099, 0.066, 0.062, 0.025, 0.076];

const SNR_MIN_DB: f64 = -15.0;
const SNR_MAX_DB: f64 = 15.0;
const SNR_SPAN_DB: f64 = 30.0;
const MTF_EPS: f64 = 1e-12;
const MAX_RT60_S: f64 = 15.0;
const MAX_SPL_DBA: f64 = 150.0;
const MAX_ANS_BOOST_LIMIT_DB: f64 = 30.0;

pub fn minimum_sti_for_standard(standard: ComplianceStandardProfile) -> f64 {
    match standard {
        ComplianceStandardProfile::En54StandardMinimum => 0.50,
        ComplianceStandardProfile::Nfpa72EmergencyVoice => 0.50,
        ComplianceStandardProfile::HighReverbTransitHub => 0.55,
    }
}

pub fn classify_sti_grade(sti_score: f64) -> IntelligibilityGrade {
    let clamped = if sti_score.is_finite() {
        sti_score.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if clamped < 0.30 {
        IntelligibilityGrade::Bad
    } else if clamped < 0.45 {
        IntelligibilityGrade::Poor
    } else if clamped < 0.60 {
        IntelligibilityGrade::Fair
    } else if clamped < 0.75 {
        IntelligibilityGrade::Good
    } else {
        IntelligibilityGrade::Excellent
    }
}

pub fn compute_cis_from_sti(sti_score: f64) -> f64 {
    if !sti_score.is_finite() || sti_score <= 0.0 {
        return 0.0;
    }
    let clamped = sti_score.clamp(0.0, 1.0);
    (1.0 + clamped.log10()).clamp(0.0, 1.0)
}

fn mtf_to_apparent_snr_db(mtf: f64) -> f64 {
    if mtf >= 1.0 - MTF_EPS {
        return SNR_MAX_DB;
    }
    if mtf <= MTF_EPS {
        return SNR_MIN_DB;
    }
    let snr = 10.0 * (mtf / (1.0 - mtf)).log10();
    snr.clamp(SNR_MIN_DB, SNR_MAX_DB)
}

fn grade_label_zh(grade: IntelligibilityGrade) -> &'static str {
    match grade {
        IntelligibilityGrade::Bad => "极差",
        IntelligibilityGrade::Poor => "较差",
        IntelligibilityGrade::Fair => "一般",
        IntelligibilityGrade::Good => "良好",
        IntelligibilityGrade::Excellent => "优异",
    }
}

fn csv_escape(input: &str) -> String {
    if input.contains(',') || input.contains('"') || input.contains('\n') || input.contains('\r') {
        let escaped = input.replace('"', "\"\"");
        format!("\"{escaped}\"")
    } else {
        input.to_string()
    }
}

pub(crate) fn validate_measurement(
    measurement: &ZoneStipaMeasurement,
) -> Result<(), StipaComplianceError> {
    let acoustic_valid = measurement.ambient_noise_dba.is_finite()
        && (0.0..=MAX_SPL_DBA).contains(&measurement.ambient_noise_dba)
        && measurement.speech_spl_dba.is_finite()
        && (0.0..=MAX_SPL_DBA).contains(&measurement.speech_spl_dba)
        && measurement.rt60_midband_s.is_finite()
        && (0.0..=MAX_RT60_S).contains(&measurement.rt60_midband_s)
        && measurement.ans_policy.noise_floor_threshold_dba.is_finite()
        && (0.0..=MAX_SPL_DBA).contains(&measurement.ans_policy.noise_floor_threshold_dba)
        && measurement.ans_policy.target_speech_margin_db.is_finite()
        && (0.0..=60.0).contains(&measurement.ans_policy.target_speech_margin_db)
        && measurement.ans_policy.max_ans_boost_db.is_finite()
        && (0.0..=MAX_ANS_BOOST_LIMIT_DB).contains(&measurement.ans_policy.max_ans_boost_db);
    if !acoustic_valid {
        return Err(StipaComplianceError::InvalidAcousticParam {
            zone_id: measurement.zone_id.clone(),
        });
    }

    for pair in measurement.mtf_matrix {
        for value in pair {
            if !value.is_finite() || !(0.0..=1.0).contains(&value) {
                return Err(StipaComplianceError::InvalidMtfValue {
                    zone_id: measurement.zone_id.clone(),
                });
            }
        }
    }

    Ok(())
}

pub fn evaluate_zone_stipa(
    measurement: &ZoneStipaMeasurement,
    voice_profile: StipaVoiceProfile,
    standard: ComplianceStandardProfile,
) -> Result<ZoneStipaEvaluation, StipaComplianceError> {
    validate_measurement(measurement)?;

    let mut band_breakdown = [OctaveBandTiBreakdown {
        octave_hz: 0.0,
        mtf_low: 0.0,
        mtf_high: 0.0,
        apparent_snr_db: 0.0,
        transmission_index: 0.0,
    }; STIPA_OCTAVE_BAND_COUNT];
    let mut mti = [0.0_f64; STIPA_OCTAVE_BAND_COUNT];

    for band_idx in 0..STIPA_OCTAVE_BAND_COUNT {
        let mtf_low = measurement.mtf_matrix[band_idx][0];
        let mtf_high = measurement.mtf_matrix[band_idx][1];
        let snr_low = mtf_to_apparent_snr_db(mtf_low);
        let snr_high = mtf_to_apparent_snr_db(mtf_high);
        let ti_low = (snr_low - SNR_MIN_DB) / SNR_SPAN_DB;
        let ti_high = (snr_high - SNR_MIN_DB) / SNR_SPAN_DB;
        let mean_snr = 0.5 * (snr_low + snr_high);
        let mean_ti = 0.5 * (ti_low + ti_high);
        mti[band_idx] = mean_ti;
        band_breakdown[band_idx] = OctaveBandTiBreakdown {
            octave_hz: STIPA_OCTAVE_CENTERS_HZ[band_idx],
            mtf_low,
            mtf_high,
            apparent_snr_db: mean_snr,
            transmission_index: mean_ti,
        };
    }

    let (alpha, beta) = match voice_profile {
        StipaVoiceProfile::MaleIec60268 => (&MALE_ALPHA, &MALE_BETA),
        StipaVoiceProfile::FemaleIec60268 => (&FEMALE_ALPHA, &FEMALE_BETA),
    };

    let mut weighted_sum = 0.0_f64;
    for band_idx in 0..STIPA_OCTAVE_BAND_COUNT {
        weighted_sum += alpha[band_idx] * mti[band_idx];
    }
    let mut redundancy_sum = 0.0_f64;
    for band_idx in 0..(STIPA_OCTAVE_BAND_COUNT - 1) {
        redundancy_sum += beta[band_idx] * (mti[band_idx] * mti[band_idx + 1]).sqrt();
    }

    let sti_score = (weighted_sum - redundancy_sum).clamp(0.0, 1.0);
    let cis_score = compute_cis_from_sti(sti_score);
    let grade = classify_sti_grade(sti_score);

    let speech_to_noise_db = measurement.speech_spl_dba - measurement.ambient_noise_dba;
    let required_boost = (measurement.ambient_noise_dba
        + measurement.ans_policy.target_speech_margin_db
        - measurement.speech_spl_dba)
        .max(0.0);
    let recommended_ans_boost_db = required_boost.min(measurement.ans_policy.max_ans_boost_db);

    let min_sti = minimum_sti_for_standard(standard);
    let sti_compliant = sti_score >= min_sti;
    let ans_policy_compliant = measurement.ans_policy.freeze_during_paging
        && (speech_to_noise_db + recommended_ans_boost_db
            >= measurement.ans_policy.target_speech_margin_db - 1e-6
            || measurement.ambient_noise_dba < measurement.ans_policy.noise_floor_threshold_dba);
    let overall_pass = sti_compliant && ans_policy_compliant;

    Ok(ZoneStipaEvaluation {
        zone_id: measurement.zone_id.clone(),
        sti_score,
        cis_score,
        grade,
        speech_to_noise_db,
        recommended_ans_boost_db,
        sti_compliant,
        ans_policy_compliant,
        overall_pass,
        band_breakdown,
    })
}

pub fn evaluate_facility_stipa_compliance(
    plan: &StipaCompliancePlan,
) -> Result<StipaFacilityComplianceReport, StipaComplianceError> {
    if plan.schema_version != STIPA_COMPLIANCE_SCHEMA_VERSION {
        return Err(StipaComplianceError::UnsupportedSchemaVersion {
            expected: STIPA_COMPLIANCE_SCHEMA_VERSION,
            actual: plan.schema_version,
        });
    }
    if plan.measurements.is_empty() {
        return Err(StipaComplianceError::EmptyMeasurements);
    }

    let mut zone_results = BTreeMap::new();
    let mut passed_zones = 0_usize;
    let mut worst_zone_sti = f64::INFINITY;
    let mut sum_sti = 0.0_f64;

    for (key, measurement) in &plan.measurements {
        let evaluation = evaluate_zone_stipa(measurement, plan.voice_profile, plan.standard)?;
        if evaluation.overall_pass {
            passed_zones += 1;
        }
        if evaluation.sti_score < worst_zone_sti {
            worst_zone_sti = evaluation.sti_score;
        }
        sum_sti += evaluation.sti_score;
        zone_results.insert(key.clone(), evaluation);
    }

    let evaluated_zones = zone_results.len();
    let mean_facility_sti = sum_sti / (evaluated_zones as f64);
    let facility_certified_pass = passed_zones == evaluated_zones;

    Ok(StipaFacilityComplianceReport {
        standard: plan.standard,
        min_required_sti: minimum_sti_for_standard(plan.standard),
        evaluated_zones,
        passed_zones,
        worst_zone_sti,
        mean_facility_sti,
        facility_certified_pass,
        zone_results,
    })
}

pub fn export_stipa_certification_csv(
    plan: &StipaCompliancePlan,
) -> Result<String, StipaComplianceError> {
    let report = evaluate_facility_stipa_compliance(plan)?;
    let mut out = String::new();
    let _ = writeln!(
        out,
        "分区编号,分区名称,清晰度指数,通用清晰度标度,清晰度评级,信噪比(分贝),推荐补偿增益(分贝),清晰度合格,补偿策略合格,综合验收"
    );

    for (zone_key, result) in &report.zone_results {
        let zone_name = plan
            .measurements
            .get(zone_key)
            .map(|item| item.zone_name.as_str())
            .unwrap_or("");
        let _ = writeln!(
            out,
            "{},{},{:.4},{:.4},{},{:.2},{:.2},{},{},{}",
            csv_escape(&result.zone_id),
            csv_escape(zone_name),
            result.sti_score,
            result.cis_score,
            grade_label_zh(result.grade),
            result.speech_to_noise_db,
            result.recommended_ans_boost_db,
            if result.sti_compliant {
                "合格"
            } else {
                "不合格"
            },
            if result.ans_policy_compliant {
                "合格"
            } else {
                "不合格"
            },
            if result.overall_pass {
                "通过"
            } else {
                "未通过"
            },
        );
    }

    Ok(out)
}
