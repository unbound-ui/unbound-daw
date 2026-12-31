use std::collections::BTreeMap;

use crate::seismic_event_bulletin_model::types::{
    BulletinAlertEvent, BulletinAlertKind, BulletinAlertThreshold, BulletinError,
    InfrasoundEventEntry, SourceEventKind,
};

pub fn slowness_to_apparent_velocity_mps(slowness_s_per_km: f32) -> Result<f32, BulletinError> {
    if !slowness_s_per_km.is_finite() || slowness_s_per_km <= 0.0 {
        return Err(BulletinError {
            code: "INVALID_SLOWNESS",
            message_zh: String::from("慢度数值必须是大于零的有限浮点数"),
        });
    }
    Ok(1000.0 / slowness_s_per_km)
}

pub fn angular_diff_deg(a_deg: f32, b_deg: f32) -> f32 {
    let diff = (a_deg - b_deg).rem_euclid(360.0);
    if diff > 180.0 { 360.0 - diff } else { diff }
}

pub fn evaluate_bulletin_alerts(
    entry: &InfrasoundEventEntry,
    threshold: &BulletinAlertThreshold,
) -> Vec<BulletinAlertEvent> {
    let mut alerts = Vec::new();

    if entry.duration_ms == 0
        || !entry.coherence_score.is_finite()
        || !entry.stalta_peak_ratio.is_finite()
        || !entry.peak_pressure_pa.is_finite()
        || !entry.dominant_freq_hz.is_finite()
    {
        alerts.push(BulletinAlertEvent {
            timestamp_ms: entry.arrival_timestamp_ms,
            event_id: entry.event_id,
            kind: BulletinAlertKind::StationDropout,
            measured_value: entry.duration_ms as f32,
            threshold_value: 1.0,
            message_zh: format!(
                "台站 {} 事件 {} 存在持续时长为零或非有限采样指标",
                entry.station_id, entry.event_id
            ),
        });
    }

    if entry.peak_pressure_pa.is_finite() && entry.peak_pressure_pa > threshold.max_peak_pressure_pa
    {
        alerts.push(BulletinAlertEvent {
            timestamp_ms: entry.arrival_timestamp_ms,
            event_id: entry.event_id,
            kind: BulletinAlertKind::HighAmplitudeSurge,
            measured_value: entry.peak_pressure_pa,
            threshold_value: threshold.max_peak_pressure_pa,
            message_zh: format!(
                "事件 {} 峰值声压 {:.2} Pa 超过阈值 {:.2} Pa",
                entry.event_id, entry.peak_pressure_pa, threshold.max_peak_pressure_pa
            ),
        });
    }

    if entry.coherence_score.is_finite()
        && entry.stalta_peak_ratio.is_finite()
        && entry.coherence_score >= threshold.min_coherence_score
        && entry.stalta_peak_ratio >= threshold.min_stalta_ratio
    {
        alerts.push(BulletinAlertEvent {
            timestamp_ms: entry.arrival_timestamp_ms,
            event_id: entry.event_id,
            kind: BulletinAlertKind::SustainedCoherentWave,
            measured_value: entry.coherence_score,
            threshold_value: threshold.min_coherence_score,
            message_zh: format!(
                "事件 {} 阵元相干度 {:.2} 且短长时窗峰值比 {:.2} 达到持续相干波告警条件",
                entry.event_id, entry.coherence_score, entry.stalta_peak_ratio
            ),
        });
    }

    if !entry.slowness_s_per_km.is_finite()
        || entry.slowness_s_per_km < threshold.min_slowness_s_per_km
        || entry.slowness_s_per_km > threshold.max_slowness_s_per_km
    {
        let boundary = if !entry.slowness_s_per_km.is_finite()
            || entry.slowness_s_per_km > threshold.max_slowness_s_per_km
        {
            threshold.max_slowness_s_per_km
        } else {
            threshold.min_slowness_s_per_km
        };
        alerts.push(BulletinAlertEvent {
            timestamp_ms: entry.arrival_timestamp_ms,
            event_id: entry.event_id,
            kind: BulletinAlertKind::AbnormalSlowness,
            measured_value: entry.slowness_s_per_km,
            threshold_value: boundary,
            message_zh: format!(
                "事件 {} 慢度 {:.2} s/km 超出正常区间 [{:.2}, {:.2}] s/km",
                entry.event_id,
                entry.slowness_s_per_km,
                threshold.min_slowness_s_per_km,
                threshold.max_slowness_s_per_km
            ),
        });
    }

    alerts
}

pub fn summarize_by_kind(
    entries: &BTreeMap<u64, InfrasoundEventEntry>,
) -> BTreeMap<SourceEventKind, usize> {
    let mut counts = BTreeMap::new();
    for entry in entries.values() {
        let current = counts.entry(entry.kind).or_insert(0);
        *current += 1;
    }
    counts
}
