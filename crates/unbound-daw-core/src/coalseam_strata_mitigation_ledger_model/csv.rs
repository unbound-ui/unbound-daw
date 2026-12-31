use std::fmt::Write as _;

use super::chain::verify_mitigation_chain;
use super::model::{CoalseamLedgerError, CoalseamStrataMitigationLedgerModel};

const CSV_HEADER_ZH: &str = "记录编号,时间戳毫秒,分区标签,触发能量焦耳,措施前斜率,措施后斜率,卸压措施类型,执行状态,处置备注,前序链哈希,当前记录哈希";

fn escape_csv_cell(value: &str) -> String {
    let needs_quotes = value
        .chars()
        .any(|ch| matches!(ch, ',' | '"' | '\n' | '\r'));
    if !needs_quotes {
        return value.to_owned();
    }
    let mut escaped = String::with_capacity(value.len() + 2);
    escaped.push('"');
    for ch in value.chars() {
        if ch == '"' {
            escaped.push('"');
        }
        escaped.push(ch);
    }
    escaped.push('"');
    escaped
}

pub fn export_mitigation_csv(
    model: &CoalseamStrataMitigationLedgerModel,
) -> Result<String, CoalseamLedgerError> {
    verify_mitigation_chain(model)?;

    let mut output = String::with_capacity(CSV_HEADER_ZH.len() + model.entries.len() * 128);
    output.push_str(CSV_HEADER_ZH);

    for entry in &model.entries {
        output.push('\n');
        let sector = escape_csv_cell(&entry.sector_label_zh);
        let measure = escape_csv_cell(entry.measure_kind.label_zh());
        let status = escape_csv_cell(entry.status.label_zh());
        let note = escape_csv_cell(&entry.note_zh);
        let _ = write!(
            output,
            "{},{},{},{:.3},{:.3},{:.3},{},{},{},{:016x},{:016x}",
            entry.entry_id,
            entry.timestamp_ms,
            sector,
            entry.trigger_energy_joules,
            entry.pre_measure_b_value,
            entry.post_measure_b_value,
            measure,
            status,
            note,
            entry.prev_chain_hash,
            entry.entry_hash
        );
    }

    Ok(output)
}
