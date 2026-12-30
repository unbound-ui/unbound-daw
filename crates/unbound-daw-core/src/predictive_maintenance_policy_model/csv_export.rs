use super::types::{PdmPolicyError, PredictiveMaintenancePolicyModel};

fn escape_csv_field(field: &str) -> String {
    if field.contains(',') || field.contains('"') || field.contains('\n') || field.contains('\r') {
        let escaped = field.replace('"', "\"\"");
        format!("\"{}\"", escaped)
    } else {
        field.to_string()
    }
}

pub fn export_maintenance_csv(
    model: &PredictiveMaintenancePolicyModel,
) -> Result<String, PdmPolicyError> {
    model.validate()?;
    let mut out = String::from(
        "资产编号,资产名称,速度有效值_mm_s,声学有效值_dBFS,波峰因数,谱峭度,日退化斜率,命中故障数\n",
    );
    for s in model.snapshots.values() {
        out.push_str(&format!(
            "{},{},{:.3},{:.2},{:.2},{:.2},{:.4},{}\n",
            escape_csv_field(&s.asset_id),
            escape_csv_field(&s.asset_name),
            s.velocity_rms_mm_s,
            s.acoustic_rms_dbfs,
            s.crest_factor,
            s.spectral_kurtosis,
            s.trend_slope_mm_s_per_day,
            s.matched_fault_count
        ));
    }
    Ok(out)
}
