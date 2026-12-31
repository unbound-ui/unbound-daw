use super::compliance::{evaluate_leak_integrity, grade_label_zh};
use super::types::{PipeIntegrityError, PipeLeakIntegrityModel};

fn escape_csv_field(field: &str) -> String {
    if field.contains(',') || field.contains('"') || field.contains('\n') || field.contains('\r') {
        let escaped = field.replace('"', "\"\"");
        format!("\"{escaped}\"")
    } else {
        field.to_owned()
    }
}

pub fn export_pipe_dispatch_csv(
    model: &PipeLeakIntegrityModel,
) -> Result<String, PipeIntegrityError> {
    model.validate()?;
    let mut out = String::from(
        "事件编号,管段名称,定位里程_米,不确定度_米,相干度,峰旁瓣比_分贝,估算漏量_升每分,响应时限_小时,处置等级\n",
    );
    for obs in model.events.values() {
        let eval = evaluate_leak_integrity(obs, &model.thresholds)?;
        let segment = escape_csv_field(&obs.corridor_segment_zh);
        let grade_zh = grade_label_zh(eval.severity);
        out.push_str(&format!(
            "{},{},{:.2},{:.2},{:.3},{:.2},{:.2},{},{}\n",
            obs.event_id,
            segment,
            obs.estimated_chainage_m,
            obs.uncertainty_m,
            obs.peak_coherence,
            obs.peak_to_sidelobe_db,
            obs.estimated_leak_rate_lpm,
            eval.response_sla_hours,
            grade_zh
        ));
    }
    Ok(out)
}
