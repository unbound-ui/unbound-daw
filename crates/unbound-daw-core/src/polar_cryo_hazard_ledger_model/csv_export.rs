use super::classifier::classify_and_assess_cryo_event;
use super::types::{
    CryoEventCategory, PolarCryoHazardLedgerModel, PolarHazardLedgerError, PolarHazardSeverity,
};

fn escape_csv_field(field: &str) -> String {
    if field.contains([',', '"', '\n', '\r']) {
        let escaped = field.replace('"', "\"\"");
        format!("\"{escaped}\"")
    } else {
        String::from(field)
    }
}

pub fn export_polar_hazard_csv(
    model: &PolarCryoHazardLedgerModel,
) -> Result<String, PolarHazardLedgerError> {
    let mut out = String::from(
        "事件编号,监测台站,事件类别,主频_赫兹,持续时长_秒,短长窗比峰值,谱平坦度,辐射能对数,冻土温度_摄氏度,响应时限_分,预警等级\n",
    );
    for obs in model.events.values() {
        let eval = classify_and_assess_cryo_event(obs, &model.thresholds)?;
        let category_zh = match eval.category {
            CryoEventCategory::BackgroundIceNoise => "本底噪声",
            CryoEventCategory::CrevasseIcequakeImpulse => "冰裂脉冲",
            CryoEventCategory::GlacierFrontCalving => "冰川崩解",
            CryoEventCategory::SubglacialConduitTremor => "冰下水道震颤",
            CryoEventCategory::PermafrostThawSlumpAe => "冻土融沉微裂",
            CryoEventCategory::GlacialLakeOutburstPrecursor => "冰湖溃决前兆",
        };
        let severity_zh = match eval.severity {
            PolarHazardSeverity::RoutineObservation => "常规观测",
            PolarHazardSeverity::ThawAccelerationWatch => "融沉关注",
            PolarHazardSeverity::CalvingOutburstWarning => "崩解预警",
            PolarHazardSeverity::PolarEmergencyEvacuation => "紧急避险",
        };
        let station_escaped = escape_csv_field(&obs.station_label_zh);
        out.push_str(&format!(
            "{},{},{},{:.2},{:.1},{:.2},{:.3},{:.2},{:.2},{},{}\n",
            obs.event_id,
            station_escaped,
            category_zh,
            obs.dominant_freq_hz,
            obs.duration_s,
            obs.sta_lta_peak,
            obs.spectral_flatness,
            obs.radiated_energy_log10_j,
            obs.active_layer_temp_c,
            eval.response_window_min,
            severity_zh
        ));
    }
    Ok(out)
}
