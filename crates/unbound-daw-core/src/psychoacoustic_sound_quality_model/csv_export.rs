use crate::psychoacoustic_sound_quality_model::metrics::evaluate_sound_quality_run;
use crate::psychoacoustic_sound_quality_model::types::{
    PsychoacousticSoundQualityModel, SoundQualityError, SoundQualityGrade,
};

fn escape_csv_field(field: &str) -> String {
    if field.contains(',') || field.contains('"') || field.contains('\n') || field.contains('\r') {
        let escaped = field.replace('"', "\"\"");
        format!("\"{escaped}\"")
    } else {
        field.to_string()
    }
}

pub fn export_sound_quality_csv(
    model: &PsychoacousticSoundQualityModel,
) -> Result<String, SoundQualityError> {
    let mut out = String::from(
        "记录编号,试车工况,峰值转速,总响度_宋,尖锐度_阿库姆,纯音突显比_分贝,评级结论\n",
    );
    for entry in model.runs.values() {
        let eval = evaluate_sound_quality_run(entry, &model.thresholds)?;
        let grade_zh = match eval.grade {
            SoundQualityGrade::Excellent => "优良",
            SoundQualityGrade::Acceptable => "合格",
            SoundQualityGrade::MarginalWarning => "边缘预警",
            SoundQualityGrade::FailedReject => "不合格",
        };
        let condition = escape_csv_field(&entry.test_condition_zh);
        out.push_str(&format!(
            "{},{},{:.0},{:.2},{:.2},{:.2},{}\n",
            entry.run_id,
            condition,
            entry.sweep_rpm_peak,
            eval.total_loudness_sone,
            eval.sharpness_acum,
            eval.tonal_prominence_db,
            grade_zh
        ));
    }
    Ok(out)
}
