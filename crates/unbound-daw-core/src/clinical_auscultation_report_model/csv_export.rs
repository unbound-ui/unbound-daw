use super::evaluator::evaluate_site_observation;
use super::types::{ClinicalAlertSeverity, ClinicalAuscultationReportModel, ClinicalReportError};

fn sanitize_csv_cell(text: &str) -> String {
    text.replace([',', '\r', '\n'], " ")
}

pub fn export_clinical_report_csv(
    model: &ClinicalAuscultationReportModel,
) -> Result<String, ClinicalReportError> {
    model.validate()?;
    let mut out = String::from(
        "观测编号,听诊点位,心率_次每分,收缩期杂音比,舒张期杂音比,哮鸣音占比_百分数,湿啰音计数,信号质量指数,判定等级\n",
    );
    for obs in model.observations.values() {
        let outcome = evaluate_site_observation(obs, &model.thresholds)?;
        let severity_zh = match outcome.severity {
            ClinicalAlertSeverity::NormalReference => "正常参考",
            ClinicalAlertSeverity::BorderlineObservation => "边缘复采",
            ClinicalAlertSeverity::ClinicalReviewNeeded => "临床复核",
            ClinicalAlertSeverity::PriorityEscalation => "优先预警",
        };
        let safe_site = sanitize_csv_cell(&obs.site_label_zh);
        out.push_str(&format!(
            "{},{},{:.1},{:.3},{:.3},{:.1},{:.1},{:.2},{}\n",
            obs.observation_id,
            safe_site,
            obs.heart_rate_bpm,
            obs.systolic_murmur_ratio,
            obs.diastolic_murmur_ratio,
            obs.wheeze_duty_cycle_pct,
            obs.crackle_count_per_breath,
            obs.signal_quality_index,
            severity_zh
        ));
    }
    Ok(out)
}
