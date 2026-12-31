use super::evaluator::evaluate_mitigation_event;
use super::types::{MarineMitigationComplianceModel, MitigationAction, MitigationComplianceError};

fn escape_csv_field(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') || value.contains('\r') {
        let escaped = value.replace('"', "\"\"");
        format!("\"{escaped}\"")
    } else {
        value.to_owned()
    }
}

pub fn export_mitigation_ledger_csv(
    model: &MarineMitigationComplianceModel,
) -> Result<String, MitigationComplianceError> {
    model.validate()?;
    let mut out = String::from(
        "事件编号,物种类别,估算距离_米,禁区半径_米,累计声暴露级_分贝,峰值声压级_分贝,处置动作,合规结论\n",
    );
    for entry in model.events.values() {
        let outcome = evaluate_mitigation_event(entry, &model.threshold)?;
        let action_zh = match outcome.recommended_action {
            MitigationAction::ContinueNormal => "正常施工",
            MitigationAction::PreWatchActive => "预监测执行",
            MitigationAction::SoftStartRampUp => "软启动缓升",
            MitigationAction::DelayStart => "延迟开工",
            MitigationAction::ImmediateShutdown => "立即停工",
            MitigationAction::ResumeAfterClear => "静默后复工",
        };
        let species_field = escape_csv_field(&entry.species_label_zh);
        let conclusion_field = escape_csv_field(&outcome.conclusion_zh);
        out.push_str(&format!(
            "{},{},{:.1},{:.1},{:.2},{:.2},{},{}\n",
            entry.event_id,
            species_field,
            entry.estimated_range_meters,
            entry.exclusion_radius_meters,
            entry.measured_sel_cum_db,
            entry.measured_spl_pk_db,
            action_zh,
            conclusion_field
        ));
    }
    Ok(out)
}
