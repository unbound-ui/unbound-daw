use super::ledger::verify_dam_ledger;
use super::types::{DamLedgerError, DamSafetyLedgerModel};

pub const DAM_LEDGER_CSV_HEADERS_ZH: [&str; 10] = [
    "记录编号",
    "采集时间戳",
    "坝体分区",
    "当前库水位",
    "渗漏流量",
    "微震斜率最小值",
    "剪切裂纹占比",
    "预警等级",
    "处置状态",
    "处置摘要",
];

fn escape_csv_cell(cell: &str) -> String {
    if cell.contains([',', '"', '\n', '\r']) {
        let escaped = cell.replace('"', "\"\"");
        format!("\"{escaped}\"")
    } else {
        cell.to_owned()
    }
}

pub fn export_dam_ledger_csv(ledger: &DamSafetyLedgerModel) -> Result<String, DamLedgerError> {
    verify_dam_ledger(ledger)?;

    let mut lines = Vec::with_capacity(ledger.records.len().saturating_add(1));
    lines.push(DAM_LEDGER_CSV_HEADERS_ZH.join(","));

    for record in ledger.records.values() {
        let row = [
            record.record_id.to_string(),
            record.timestamp_epoch_s.to_string(),
            escape_csv_cell(&record.zone_label_zh),
            format!("{:.3}", record.reservoir_level_m),
            format!("{:.3}", record.seepage_flow_l_s),
            format!("{:.4}", record.min_b_value),
            format!("{:.4}", record.shear_crack_ratio),
            record.alert_level.label_zh().to_owned(),
            record.disposal_status.label_zh().to_owned(),
            escape_csv_cell(&record.summary_zh),
        ];
        lines.push(row.join(","));
    }

    Ok(lines.join("\n"))
}
