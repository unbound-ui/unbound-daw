use super::types::{RetrofitError, RetrofitSimulationReport, RoomAcousticRetrofitModel};

fn escape_csv_cell(raw: &str) -> String {
    if raw.contains(',') || raw.contains('"') || raw.contains('\n') || raw.contains('\r') {
        let escaped = raw.replace('"', "\"\"");
        format!("\"{}\"", escaped)
    } else {
        raw.to_string()
    }
}

pub fn export_retrofit_ledger_csv(
    model: &RoomAcousticRetrofitModel,
    report: &RetrofitSimulationReport,
) -> Result<String, RetrofitError> {
    let mut output = String::from("改造区域,材料名称,铺设面积_平方米,单价_元每平方米,小计_元\n");

    for patch in model.patches.values() {
        let material = model
            .catalog
            .get(&patch.material_id)
            .ok_or_else(|| RetrofitError::MaterialNotFound(patch.material_id.clone()))?;
        let subtotal = patch.area_m2 * material.unit_cost_cny_per_m2;
        output.push_str(&format!(
            "{},{},{:.2},{:.2},{:.2}\n",
            escape_csv_cell(&patch.surface_label_zh),
            escape_csv_cell(&material.display_name_zh),
            patch.area_m2,
            material.unit_cost_cny_per_m2,
            subtotal
        ));
    }

    output.push_str(&format!(
        "合计,共{}项改造,{:.2},-,{:.2}\n",
        model.patches.len(),
        report.total_added_area_m2,
        report.total_budget_cny
    ));

    Ok(output)
}
