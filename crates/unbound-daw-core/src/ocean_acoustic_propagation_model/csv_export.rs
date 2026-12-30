use crate::ocean_acoustic_propagation_model::types::{
    MAX_TRACK_TARGETS, OceanAcousticPropagationModel, OceanPropagationError,
};

pub const TRACK_CSV_HEADER: &str =
    "目标编号,目标名称,方位角_度,距离_米,声源级_dB,噪声级_dB,静止频率_Hz,观测频率_Hz";

fn escape_csv_field(field: &str) -> String {
    if field.contains(',') || field.contains('"') || field.contains('\n') || field.contains('\r') {
        let escaped = field.replace('"', "\"\"");
        format!("\"{escaped}\"")
    } else {
        field.to_string()
    }
}

pub fn export_tracks_csv(
    model: &OceanAcousticPropagationModel,
) -> Result<String, OceanPropagationError> {
    if model.observations.len() > MAX_TRACK_TARGETS {
        return Err(OceanPropagationError::TargetCapacityExceeded);
    }
    let mut out = String::from(TRACK_CSV_HEADER);
    out.push('\n');
    for obs in model.observations.values() {
        let id = escape_csv_field(&obs.target_id);
        let name = escape_csv_field(&obs.target_name);
        out.push_str(&format!(
            "{id},{name},{:.2},{:.1},{:.2},{:.2},{:.2},{:.2}\n",
            obs.bearing_deg,
            obs.range_m,
            obs.source_level_db,
            obs.noise_level_db,
            obs.rest_freq_hz,
            obs.observed_freq_hz
        ));
    }
    Ok(out)
}
