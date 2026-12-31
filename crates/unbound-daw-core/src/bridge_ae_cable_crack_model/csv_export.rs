use crate::bridge_ae_cable_crack_model::types::{
    BRIDGE_AE_CABLE_CRACK_MODEL_EXTRA_KEY, BridgeAeCableCrackReport, fnv1a_64,
};
use std::collections::BTreeMap;

pub fn export_crack_report_csv(report: &BridgeAeCableCrackReport) -> String {
    let mut out = String::from("event_id,ra_ms_per_v,af_khz,crack_mode,damage_class\n");
    for item in &report.classifications {
        out.push_str(&format!(
            "{},{:.6},{:.3},{:?},{:?}\n",
            item.event_id, item.ra_ms_per_v, item.af_khz, item.crack_mode, item.damage_class
        ));
    }
    out
}

pub fn serialize_to_extra_field(
    extra_fields: &mut BTreeMap<String, String>,
    report: &BridgeAeCableCrackReport,
) -> Result<u64, serde_json::Error> {
    let json = serde_json::to_string(report)?;
    let checksum = fnv1a_64(json.as_bytes());
    extra_fields.insert(BRIDGE_AE_CABLE_CRACK_MODEL_EXTRA_KEY.to_string(), json);
    Ok(checksum)
}
