use std::collections::BTreeMap;

use crate::seismic_event_bulletin_model::eval::{
    evaluate_bulletin_alerts, slowness_to_apparent_velocity_mps, summarize_by_kind,
};

pub const EVENT_BULLETIN_EXTRA_FIELD_KEY: &str = "infrasound.event_bulletin.v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SourceEventKind {
    VolcanicEruption,
    BolideAirburst,
    ControlledExplosion,
    TectonicQuake,
    MicrobaromSwell,
    UnknownTransient,
}

impl SourceEventKind {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::VolcanicEruption => "火山喷发",
            Self::BolideAirburst => "火流星空爆",
            Self::ControlledExplosion => "人工爆破",
            Self::TectonicQuake => "构造地震",
            Self::MicrobaromSwell => "台风微压海浪",
            Self::UnknownTransient => "未分类瞬态",
        }
    }

    const fn discriminant_u8(self) -> u8 {
        match self {
            Self::VolcanicEruption => 1,
            Self::BolideAirburst => 2,
            Self::ControlledExplosion => 3,
            Self::TectonicQuake => 4,
            Self::MicrobaromSwell => 5,
            Self::UnknownTransient => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BulletinReviewState {
    PendingReview,
    ConfirmedEvent,
    RejectedNoise,
    EscalatedAlert,
}

impl BulletinReviewState {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::PendingReview => "待复核",
            Self::ConfirmedEvent => "已确认事件",
            Self::RejectedNoise => "已驳回噪声",
            Self::EscalatedAlert => "已升级告警",
        }
    }

    const fn discriminant_u8(self) -> u8 {
        match self {
            Self::PendingReview => 1,
            Self::ConfirmedEvent => 2,
            Self::RejectedNoise => 3,
            Self::EscalatedAlert => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BulletinAlertKind {
    HighAmplitudeSurge,
    SustainedCoherentWave,
    StationDropout,
    AbnormalSlowness,
}

impl BulletinAlertKind {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::HighAmplitudeSurge => "高幅值突变告警",
            Self::SustainedCoherentWave => "持续相干波告警",
            Self::StationDropout => "台站掉线或异常数据告警",
            Self::AbnormalSlowness => "慢度异常告警",
        }
    }

    const fn discriminant_u8(self) -> u8 {
        match self {
            Self::HighAmplitudeSurge => 1,
            Self::SustainedCoherentWave => 2,
            Self::StationDropout => 3,
            Self::AbnormalSlowness => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct InfrasoundEventEntry {
    pub event_id: u64,
    pub station_id: String,
    pub arrival_timestamp_ms: u64,
    pub duration_ms: u32,
    pub back_azimuth_deg: f32,
    pub slowness_s_per_km: f32,
    pub apparent_velocity_mps: f32,
    pub dominant_freq_hz: f32,
    pub peak_pressure_pa: f32,
    pub coherence_score: f32,
    pub stalta_peak_ratio: f32,
    pub kind: SourceEventKind,
    pub review_state: BulletinReviewState,
    pub reviewer_note_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BulletinAlertThreshold {
    pub max_peak_pressure_pa: f32,
    pub min_coherence_score: f32,
    pub min_stalta_ratio: f32,
    pub min_slowness_s_per_km: f32,
    pub max_slowness_s_per_km: f32,
}

impl Default for BulletinAlertThreshold {
    fn default() -> Self {
        Self {
            max_peak_pressure_pa: 5.0,
            min_coherence_score: 0.65,
            min_stalta_ratio: 4.5,
            min_slowness_s_per_km: 2.2,
            max_slowness_s_per_km: 3.6,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BulletinAlertEvent {
    pub timestamp_ms: u64,
    pub event_id: u64,
    pub kind: BulletinAlertKind,
    pub measured_value: f32,
    pub threshold_value: f32,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BulletinError {
    pub code: &'static str,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SeismicEventBulletin {
    pub thresholds: BulletinAlertThreshold,
    pub entries: BTreeMap<u64, InfrasoundEventEntry>,
    pub alerts: Vec<BulletinAlertEvent>,
    pub checksum_fnv1a64: u64,
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn push_f32_canonical(buf: &mut Vec<u8>, value: f32) {
    let bits = if value == 0.0 {
        0.0_f32.to_bits()
    } else if value.is_nan() {
        f32::NAN.to_bits()
    } else {
        value.to_bits()
    };
    buf.extend_from_slice(&bits.to_le_bytes());
}

fn push_str_canonical(buf: &mut Vec<u8>, text: &str) {
    let len = text.len() as u64;
    buf.extend_from_slice(&len.to_le_bytes());
    buf.extend_from_slice(text.as_bytes());
}

impl SeismicEventBulletin {
    pub fn new(thresholds: BulletinAlertThreshold) -> Self {
        Self {
            thresholds,
            entries: BTreeMap::new(),
            alerts: Vec::new(),
            checksum_fnv1a64: 0,
        }
    }

    pub fn upsert_entry(&mut self, mut entry: InfrasoundEventEntry) -> Result<(), BulletinError> {
        if entry.station_id.trim().is_empty() {
            return Err(BulletinError {
                code: "EMPTY_STATION_ID",
                message_zh: String::from("台站标识不能为空"),
            });
        }
        if !entry.back_azimuth_deg.is_finite() {
            return Err(BulletinError {
                code: "INVALID_BACK_AZIMUTH",
                message_zh: String::from("反方位角必须是有限浮点数"),
            });
        }
        let velocity = slowness_to_apparent_velocity_mps(entry.slowness_s_per_km)?;
        entry.back_azimuth_deg = entry.back_azimuth_deg.rem_euclid(360.0);
        entry.apparent_velocity_mps = velocity;
        self.entries.insert(entry.event_id, entry);
        self.refresh_alerts_and_checksum();
        Ok(())
    }

    pub fn update_review_state(
        &mut self,
        event_id: u64,
        review_state: BulletinReviewState,
        reviewer_note_zh: String,
    ) -> Result<(), BulletinError> {
        let Some(entry) = self.entries.get_mut(&event_id) else {
            return Err(BulletinError {
                code: "EVENT_NOT_FOUND",
                message_zh: format!("未找到编号为 {event_id} 的事件公报记录"),
            });
        };
        entry.review_state = review_state;
        entry.reviewer_note_zh = reviewer_note_zh;
        self.recompute_checksum();
        Ok(())
    }

    pub fn refresh_alerts_and_checksum(&mut self) -> u64 {
        self.alerts.clear();
        for entry in self.entries.values() {
            let mut item_alerts = evaluate_bulletin_alerts(entry, &self.thresholds);
            self.alerts.append(&mut item_alerts);
        }
        self.recompute_checksum()
    }

    pub fn summary_by_kind(&self) -> BTreeMap<SourceEventKind, usize> {
        summarize_by_kind(&self.entries)
    }

    pub fn canonical_digest_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::new();
        push_str_canonical(&mut buf, EVENT_BULLETIN_EXTRA_FIELD_KEY);
        push_f32_canonical(&mut buf, self.thresholds.max_peak_pressure_pa);
        push_f32_canonical(&mut buf, self.thresholds.min_coherence_score);
        push_f32_canonical(&mut buf, self.thresholds.min_stalta_ratio);
        push_f32_canonical(&mut buf, self.thresholds.min_slowness_s_per_km);
        push_f32_canonical(&mut buf, self.thresholds.max_slowness_s_per_km);
        buf.extend_from_slice(&(self.entries.len() as u64).to_le_bytes());
        for entry in self.entries.values() {
            buf.extend_from_slice(&entry.event_id.to_le_bytes());
            push_str_canonical(&mut buf, &entry.station_id);
            buf.extend_from_slice(&entry.arrival_timestamp_ms.to_le_bytes());
            buf.extend_from_slice(&entry.duration_ms.to_le_bytes());
            push_f32_canonical(&mut buf, entry.back_azimuth_deg);
            push_f32_canonical(&mut buf, entry.slowness_s_per_km);
            push_f32_canonical(&mut buf, entry.apparent_velocity_mps);
            push_f32_canonical(&mut buf, entry.dominant_freq_hz);
            push_f32_canonical(&mut buf, entry.peak_pressure_pa);
            push_f32_canonical(&mut buf, entry.coherence_score);
            push_f32_canonical(&mut buf, entry.stalta_peak_ratio);
            buf.push(entry.kind.discriminant_u8());
            buf.push(entry.review_state.discriminant_u8());
            push_str_canonical(&mut buf, &entry.reviewer_note_zh);
        }
        buf.extend_from_slice(&(self.alerts.len() as u64).to_le_bytes());
        for alert in &self.alerts {
            buf.extend_from_slice(&alert.timestamp_ms.to_le_bytes());
            buf.extend_from_slice(&alert.event_id.to_le_bytes());
            buf.push(alert.kind.discriminant_u8());
            push_f32_canonical(&mut buf, alert.measured_value);
            push_f32_canonical(&mut buf, alert.threshold_value);
            push_str_canonical(&mut buf, &alert.message_zh);
        }
        buf
    }

    pub fn recompute_checksum(&mut self) -> u64 {
        let digest = self.canonical_digest_bytes();
        self.checksum_fnv1a64 = fnv1a_64(&digest);
        self.checksum_fnv1a64
    }
}
