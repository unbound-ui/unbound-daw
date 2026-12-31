use super::types::MagquenchDispositionLedger;

pub const CSV_HEADER_ZH: &str = "记录编号,时间戳毫秒,线圈扇区,励磁电流安培,费利西蒂比值,峰值声发射分贝,处置等级,签认状态,处置备注,前序链哈希,记录哈希";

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

pub fn export_magquench_csv(ledger: &MagquenchDispositionLedger) -> String {
    let mut out = String::from(CSV_HEADER_ZH);
    out.push('\n');
    for item in &ledger.entries {
        let sector = escape_csv_cell(&item.sector_label_zh);
        let note = escape_csv_cell(&item.note_zh);
        out.push_str(&format!(
            "{},{},{},{:.2},{:.4},{:.2},{},{},{},{:#018x},{:#018x}\n",
            item.entry_id,
            item.timestamp_epoch_ms,
            sector,
            item.current_a,
            item.felicity_ratio,
            item.peak_ae_db,
            item.action.label_zh(),
            item.signoff_state.label_zh(),
            note,
            item.prev_chain_hash,
            item.entry_hash,
        ));
    }
    out
}
