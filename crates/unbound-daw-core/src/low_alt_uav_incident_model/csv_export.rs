use crate::low_alt_uav_incident_model::policy::{
    evaluate_uav_incident_threat, validate_threat_thresholds,
};
use crate::low_alt_uav_incident_model::types::{
    LowAltUavIncidentModel, UavIncidentModelError, UavThreatLevel,
};

pub fn export_uav_incident_csv(
    model: &LowAltUavIncidentModel,
) -> Result<String, UavIncidentModelError> {
    validate_threat_thresholds(&model.thresholds)?;
    let mut out = String::from(
        "事件编号,防区扇区,疑似机型,基频_赫兹,匹配谐波数,梳状信噪比_分贝,方位角_度,估算距离_米,威胁等级\n",
    );
    for rec in model.incidents.values() {
        let eval = evaluate_uav_incident_threat(rec, model.policy, &model.thresholds)?;
        let level_zh = match eval.threat_level {
            UavThreatLevel::RoutineWatch => "常规监测",
            UavThreatLevel::SuspiciousReview => "疑似复核",
            UavThreatLevel::TrackedAlert => "预警追踪",
            UavThreatLevel::CriticalCountermeasure => "紧急处置",
        };
        out.push_str(&format!(
            "{},{},{},{:.1},{},{:.2},{:.1},{:.1},{}\n",
            rec.incident_id,
            rec.sector_label_zh,
            rec.matched_profile_zh,
            rec.fundamental_bpf_hz,
            rec.matched_harmonics,
            rec.comb_snr_db,
            rec.doa_azimuth_deg,
            rec.estimated_range_m,
            level_zh
        ));
    }
    Ok(out)
}
