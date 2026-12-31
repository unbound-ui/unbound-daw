use super::safety::evaluate_wall_arching_risk;
use super::types::{SiloArchingError, SiloArchingFlowSafetyModel};

fn escape_csv_cell(text: &str) -> String {
    if text.contains([',', '"', '\n', '\r']) {
        let escaped = text.replace('"', "\"\"");
        format!("\"{escaped}\"")
    } else {
        String::from(text)
    }
}

pub fn export_silo_arching_csv(
    model: &SiloArchingFlowSafetyModel,
) -> Result<String, SiloArchingError> {
    model.thresholds.validate()?;
    let mut out = String::from(
        "记录编号,仓体区域,作业阶段,黏滑脉冲率,侧压不平衡比,含水率百分比,微震斜率值,峰值加速度,风险等级\n",
    );
    for rec in model.records.values() {
        let verdict = evaluate_wall_arching_risk(rec, &model.thresholds)?;
        let zone_cell = escape_csv_cell(&rec.silo_zone_zh);
        let phase_zh = rec.flow_phase.label_zh();
        let grade_zh = verdict.grade.label_zh();
        out.push_str(&format!(
            "{},{},{},{:.2},{:.3},{:.1},{:.2},{:.3},{}\n",
            rec.record_id,
            zone_cell,
            phase_zh,
            rec.stick_slip_rate_per_min,
            rec.wall_pressure_asymmetry_ratio,
            rec.grain_moisture_pct,
            rec.microseismic_b_value,
            rec.peak_wall_accel_g,
            grade_zh
        ));
    }
    Ok(out)
}
