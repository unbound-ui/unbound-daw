use crate::interp_compliance_model::types::{InterpComplianceError, InterpComplianceModel};

pub const COMPLIANCE_CSV_HEADER: &str = "译员间编号,译员姓名,8h等效声级_dBA,瞬态峰值_dBSPL,已抑制声震次数,本班时长_秒,中继跳数,端到端延迟_ms,串扰隔离度_dB,信噪比_dB\n";

fn escape_csv_field(field: &str) -> String {
    if field.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

pub fn export_compliance_csv(
    model: &InterpComplianceModel,
) -> Result<String, InterpComplianceError> {
    let mut out = String::from(COMPLIANCE_CSV_HEADER);
    for t in model.booth_telemetry.values() {
        let name = escape_csv_field(&t.interpreter_name);
        out.push_str(&format!(
            "{},{},{:.2},{:.2},{},{},{},{:.2},{:.2},{:.2}\n",
            t.booth_id,
            name,
            t.leq_8h_dba,
            t.max_peak_dbspl,
            t.shock_events_suppressed,
            t.active_shift_secs,
            t.relay_hops,
            t.end_to_end_latency_ms,
            t.crosstalk_isolation_db,
            t.snr_db
        ));
    }
    Ok(out)
}
