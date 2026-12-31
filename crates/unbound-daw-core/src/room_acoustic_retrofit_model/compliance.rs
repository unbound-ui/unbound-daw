use super::formulas::predict_rt60_seconds;
use super::types::{
    AcousticStandardTemplate, RETROFIT_OCTAVE_COUNT, RetrofitComplianceGrade, RetrofitError,
    RetrofitSimulationReport, RoomAcousticRetrofitModel, StandardTargetEnvelope,
};

pub fn standard_target_envelope(template: AcousticStandardTemplate) -> StandardTargetEnvelope {
    match template {
        AcousticStandardTemplate::Iso3382SymphonyHall => StandardTargetEnvelope {
            template,
            rt60_min_s: [1.8, 1.7, 1.7, 1.7, 1.5, 1.3],
            rt60_max_s: [2.4, 2.2, 2.1, 2.1, 1.9, 1.7],
            min_sti: 0.60,
            c80_min_db: -2.0,
            c80_max_db: 2.0,
        },
        AcousticStandardTemplate::GbT50356Theater => StandardTargetEnvelope {
            template,
            rt60_min_s: [1.1, 1.05, 1.0, 1.0, 0.9, 0.8],
            rt60_max_s: [1.65, 1.55, 1.45, 1.45, 1.35, 1.25],
            min_sti: 0.60,
            c80_min_db: -1.0,
            c80_max_db: 4.0,
        },
        AcousticStandardTemplate::AnsiS1260Classroom => StandardTargetEnvelope {
            template,
            rt60_min_s: [0.35, 0.35, 0.30, 0.30, 0.30, 0.25],
            rt60_max_s: [0.75, 0.65, 0.60, 0.60, 0.60, 0.55],
            min_sti: 0.75,
            c80_min_db: 3.0,
            c80_max_db: 10.0,
        },
        AcousticStandardTemplate::Bb93SchoolHall => StandardTargetEnvelope {
            template,
            rt60_min_s: [0.65, 0.60, 0.60, 0.60, 0.55, 0.50],
            rt60_max_s: [1.15, 1.05, 1.00, 1.00, 0.95, 0.90],
            min_sti: 0.65,
            c80_min_db: 1.0,
            c80_max_db: 7.0,
        },
    }
}

fn grade_band(projected_rt60: f64, min_s: f64, max_s: f64) -> RetrofitComplianceGrade {
    if projected_rt60 >= min_s && projected_rt60 <= max_s {
        RetrofitComplianceGrade::Pass
    } else if projected_rt60 >= min_s * 0.90 && projected_rt60 <= max_s * 1.10 {
        RetrofitComplianceGrade::Marginal
    } else {
        RetrofitComplianceGrade::Fail
    }
}

fn combine_grades(
    lhs: RetrofitComplianceGrade,
    rhs: RetrofitComplianceGrade,
) -> RetrofitComplianceGrade {
    match (lhs, rhs) {
        (RetrofitComplianceGrade::Fail, _) | (_, RetrofitComplianceGrade::Fail) => {
            RetrofitComplianceGrade::Fail
        }
        (RetrofitComplianceGrade::Marginal, _) | (_, RetrofitComplianceGrade::Marginal) => {
            RetrofitComplianceGrade::Marginal
        }
        (RetrofitComplianceGrade::Pass, RetrofitComplianceGrade::Pass) => {
            RetrofitComplianceGrade::Pass
        }
    }
}

pub fn evaluate_retrofit_plan(
    model: &RoomAcousticRetrofitModel,
) -> Result<RetrofitSimulationReport, RetrofitError> {
    if !model.volume_m3.is_finite()
        || model.volume_m3 <= 0.0
        || !model.total_surface_area_m2.is_finite()
        || model.total_surface_area_m2 <= 0.0
    {
        return Err(RetrofitError::InvalidRoomParameters(
            "体积与表面积必须为正有限数".to_string(),
        ));
    }
    if !model.baseline_sti.is_finite() || !(0.0..=1.0).contains(&model.baseline_sti) {
        return Err(RetrofitError::InvalidRoomParameters(
            "基准语音传输指数必须位于零至一之间".to_string(),
        ));
    }

    let mut baseline_rt60_s = [0.0; RETROFIT_OCTAVE_COUNT];
    for band in 0..RETROFIT_OCTAVE_COUNT {
        baseline_rt60_s[band] = predict_rt60_seconds(
            model.volume_m3,
            model.total_surface_area_m2,
            model.baseline_alpha_mean[band],
            model.formula,
        )?;
    }

    let mut total_added_area_m2 = 0.0;
    let mut total_budget_cny = 0.0;
    let mut delta_absorption_m2 = [0.0; RETROFIT_OCTAVE_COUNT];

    for patch in model.patches.values() {
        let material = model
            .catalog
            .get(&patch.material_id)
            .ok_or_else(|| RetrofitError::MaterialNotFound(patch.material_id.clone()))?;
        if !patch.area_m2.is_finite() || patch.area_m2 <= 0.0 {
            return Err(RetrofitError::InvalidRoomParameters(
                "改造铺设面积必须为正有限数".to_string(),
            ));
        }
        if !material.unit_cost_cny_per_m2.is_finite() || material.unit_cost_cny_per_m2 < 0.0 {
            return Err(RetrofitError::InvalidRoomParameters(
                "材料单价必须为非负有限数".to_string(),
            ));
        }
        for band in 0..RETROFIT_OCTAVE_COUNT {
            let new_alpha = material.alpha_6band[band];
            let old_alpha = patch.replaced_alpha_6band[band];
            if !new_alpha.is_finite()
                || !(0.0..=0.999).contains(&new_alpha)
                || !old_alpha.is_finite()
                || !(0.0..=0.999).contains(&old_alpha)
            {
                return Err(RetrofitError::InvalidAbsorptionValue(
                    "改造材料或被替换面吸声系数越界".to_string(),
                ));
            }
            delta_absorption_m2[band] += patch.area_m2 * (new_alpha - old_alpha);
        }
        total_added_area_m2 += patch.area_m2;
        total_budget_cny += patch.area_m2 * material.unit_cost_cny_per_m2;
    }

    if total_added_area_m2 > model.total_surface_area_m2 {
        return Err(RetrofitError::PatchAreaExceedsSurface {
            requested_m2: total_added_area_m2.ceil() as u64,
            surface_m2: model.total_surface_area_m2.floor() as u64,
        });
    }

    let envelope = standard_target_envelope(model.template);
    let mut projected_rt60_s = [0.0; RETROFIT_OCTAVE_COUNT];
    let mut band_grades = [RetrofitComplianceGrade::Pass; RETROFIT_OCTAVE_COUNT];
    let mut overall_grade = RetrofitComplianceGrade::Pass;

    for band in 0..RETROFIT_OCTAVE_COUNT {
        let projected_alpha = model.baseline_alpha_mean[band]
            + delta_absorption_m2[band] / model.total_surface_area_m2;
        let rt60 = predict_rt60_seconds(
            model.volume_m3,
            model.total_surface_area_m2,
            projected_alpha,
            model.formula,
        )?;
        projected_rt60_s[band] = rt60;
        let grade = grade_band(rt60, envelope.rt60_min_s[band], envelope.rt60_max_s[band]);
        band_grades[band] = grade;
        overall_grade = combine_grades(overall_grade, grade);
    }

    let base_mid_rt60 = 0.5 * (baseline_rt60_s[2] + baseline_rt60_s[3]);
    let proj_mid_rt60 = 0.5 * (projected_rt60_s[2] + projected_rt60_s[3]);
    let delta_sti = 0.45 * (base_mid_rt60 / proj_mid_rt60).log10();
    let projected_sti = (model.baseline_sti + delta_sti).clamp(0.0, 1.0);

    let sti_grade = if projected_sti >= envelope.min_sti {
        RetrofitComplianceGrade::Pass
    } else if projected_sti >= envelope.min_sti - 0.05 {
        RetrofitComplianceGrade::Marginal
    } else {
        RetrofitComplianceGrade::Fail
    };
    overall_grade = combine_grades(overall_grade, sti_grade);

    Ok(RetrofitSimulationReport {
        formula: model.formula,
        baseline_rt60_s,
        projected_rt60_s,
        projected_sti,
        total_added_area_m2,
        total_budget_cny,
        band_grades,
        overall_grade,
    })
}
