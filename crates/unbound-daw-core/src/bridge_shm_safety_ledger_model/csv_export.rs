use std::collections::BTreeMap;

use super::ledger::fnv1a_64;
use super::types::{BRIDGE_SHM_SAFETY_LEDGER_EXTRA_KEY, BridgeSafetyLedgerSnapshot};

pub fn export_ledger_csv(snapshot: &BridgeSafetyLedgerSnapshot) -> String {
    let mut out = String::from(
        "member_id,member_kind,span_label,cumulative_wire_breaks,total_wires,latest_b_value,shear_crack_ratio,health_score,condition_grade,action_status,updated_epoch_s\n",
    );
    for rec in &snapshot.records {
        out.push_str(&format!(
            "{},{:?},{},{},{},{:.4},{:.4},{:.2},{:?},{:?},{}\n",
            rec.member_id,
            rec.member_kind,
            rec.span_label,
            rec.cumulative_wire_breaks,
            rec.total_wires,
            rec.latest_b_value,
            rec.shear_crack_ratio,
            rec.health_score,
            rec.condition_grade,
            rec.action_status,
            rec.updated_epoch_s,
        ));
    }
    out
}

pub fn serialize_to_extra_field(
    extra_fields: &mut BTreeMap<String, String>,
    snapshot: &BridgeSafetyLedgerSnapshot,
) -> Result<u64, serde_json::Error> {
    let json = serde_json::to_string(snapshot)?;
    let checksum = fnv1a_64(json.as_bytes());
    extra_fields.insert(BRIDGE_SHM_SAFETY_LEDGER_EXTRA_KEY.to_string(), json);
    Ok(checksum)
}

pub fn deserialize_from_extra_field(
    extra_fields: &BTreeMap<String, String>,
) -> Result<Option<(BridgeSafetyLedgerSnapshot, u64)>, serde_json::Error> {
    let Some(raw) = extra_fields.get(BRIDGE_SHM_SAFETY_LEDGER_EXTRA_KEY) else {
        return Ok(None);
    };
    let checksum = fnv1a_64(raw.as_bytes());
    let snapshot = serde_json::from_str(raw)?;
    Ok(Some((snapshot, checksum)))
}
