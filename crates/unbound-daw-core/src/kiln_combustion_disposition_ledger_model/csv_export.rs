use super::types::KilnCombustionDispositionLedger;

pub const CSV_HEADER_ZH: &str = "记录编号,时间戳毫秒,窑体区段,异常类别,处置等级,签认状态,每转剥落冲击率,燃烧脉动分贝,壳体峰值温度摄氏度,处置备注,前序链哈希,记录哈希";

fn escape_csv_cell(text: &str) -> String {
    if text.contains(',') || text.contains('"') || text.contains('\n') || text.contains('\r') {
        let mut escaped = String::with_capacity(text.len() + 2);
        escaped.push('"');
        for ch in text.chars() {
            if ch == '"' {
                escaped.push('"');
                escaped.push('"');
            } else {
                escaped.push(ch);
            }
        }
        escaped.push('"');
        escaped
    } else {
        text.to_string()
    }
}

pub fn export_disposition_csv(ledger: &KilnCombustionDispositionLedger) -> String {
    let mut out = String::from(CSV_HEADER_ZH);
    out.push('\n');
    for rec in &ledger.records {
        let zone = escape_csv_cell(&rec.zone_label_zh);
        let note = escape_csv_cell(&rec.note_zh);
        out.push_str(&format!(
            "{},{},{},{},{},{},{:.3},{:.2},{:.2},{},{:#018x},{:#018x}\n",
            rec.record_id,
            rec.timestamp_epoch_ms,
            zone,
            rec.anomaly_category.label_zh(),
            rec.action_level.label_zh(),
            rec.signoff_status.label_zh(),
            rec.spall_impact_rate,
            rec.combustion_rms_db,
            rec.shell_peak_temp_c,
            note,
            rec.prev_chain_hash,
            rec.entry_hash,
        ));
    }
    out
}
