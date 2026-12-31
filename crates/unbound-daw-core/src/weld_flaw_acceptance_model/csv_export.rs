use crate::weld_flaw_acceptance_model::types::{WeldAcceptanceError, WeldFlawAcceptanceModel};

fn escape_csv_field(field: &str) -> String {
    if field.contains(',') || field.contains('"') || field.contains('\n') || field.contains('\r') {
        let escaped = field.replace('"', "\"\"");
        format!("\"{escaped}\"")
    } else {
        field.to_string()
    }
}

pub fn export_weld_acceptance_csv(
    model: &WeldFlawAcceptanceModel,
) -> Result<String, WeldAcceptanceError> {
    model.validate()?;
    let mut out = String::from(
        "缺陷编号,焊缝编号,扫查位置_毫米,声程_毫米,埋深_毫米,长度_毫米,波幅_百分比,折射角_度\n",
    );
    for item in model.indications.values() {
        let seam = escape_csv_field(&item.weld_seam_id);
        out.push_str(&format!(
            "{},{},{:.2},{:.2},{:.2},{:.2},{:.1},{:.1}\n",
            item.indication_id,
            seam,
            item.scan_position_mm,
            item.sound_path_mm,
            item.depth_mm,
            item.length_mm,
            item.measured_amplitude_percent,
            item.beam_angle_deg
        ));
    }
    Ok(out)
}
