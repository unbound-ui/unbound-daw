#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CutQcCopyKey {
    PanelTitle,
    RiaaMeterHeader,
    AccelWarningHeader,
    PhaseCorrHeader,
    ChecklistHeader,
    ReadyBadge,
    BlockedBadge,
}

pub const UI_COPY_CATALOG: &[(CutQcCopyKey, &str)] = &[
    (CutQcCopyKey::PanelTitle, "刻盘合规质检仪表"),
    (CutQcCopyKey::RiaaMeterHeader, "RIAA 频响偏移"),
    (CutQcCopyKey::AccelWarningHeader, "高频加速度预警"),
    (CutQcCopyKey::PhaseCorrHeader, "低频相位相关性"),
    (CutQcCopyKey::ChecklistHeader, "刻录质检清单"),
    (CutQcCopyKey::ReadyBadge, "可送漆盘刻录"),
    (CutQcCopyKey::BlockedBadge, "存在阻塞告警"),
];

pub const RIAA_BAND_LABELS_ZH: [&str; 8] = [
    "31赫兹",
    "63赫兹",
    "125赫兹",
    "500赫兹",
    "1千赫",
    "2.1千赫",
    "6千赫",
    "16千赫",
];

pub const COPY_PANEL_SUBTITLE: &str = "漆盘刻录前的频响、刻纹动力学与相位合规性核查";
pub const COPY_VELOCITY_LABEL: &str = "峰值刻纹速度";
pub const COPY_ACCEL_LABEL: &str = "峰值刻纹加速度";
pub const COPY_PHASE_LEGEND: &str = "反相风险 (-1.0)    零相关 (0.0)    单声道安全 (+1.0)";
pub const COPY_LEVEL_PASS: &str = "通过";
pub const COPY_LEVEL_WARN: &str = "预警";
pub const COPY_LEVEL_CRIT: &str = "阻塞";
pub const COPY_CHECKLIST_EMPTY: &str = "暂无质检条目";
pub const COPY_SUMMARY_SAFE: &str = "刻纹速度与加速度处于安全包络内";
pub const COPY_SUMMARY_WARN: &str = "刻纹动力学接近阈值，建议复核高频齿音";
pub const COPY_SUMMARY_CRIT: &str = "存在超限风险，禁止直接送交漆盘刻录";

#[must_use]
pub fn copy_text(key: CutQcCopyKey) -> &'static str {
    for &(entry_key, text) in UI_COPY_CATALOG {
        if entry_key == key {
            return text;
        }
    }
    ""
}

#[must_use]
pub const fn level_label_zh(level: u8) -> &'static str {
    match level {
        0 => COPY_LEVEL_PASS,
        1 => COPY_LEVEL_WARN,
        _ => COPY_LEVEL_CRIT,
    }
}

#[must_use]
pub fn format_db_offset(db: f32) -> String {
    let v = if db.is_finite() { db } else { 0.0 };
    if v >= 0.0 {
        format!("+{v:.1}dB")
    } else {
        format!("{v:.1}dB")
    }
}

#[must_use]
pub fn format_norm_percent(norm: f32) -> String {
    let clamped = if norm.is_finite() {
        norm.clamp(0.0, 1.5)
    } else {
        0.0
    };
    format!("{:.0}%", clamped * 100.0)
}

#[must_use]
pub fn format_phase_correlation(corr: f32) -> String {
    let clamped = if corr.is_finite() {
        corr.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    if clamped >= 0.0 {
        format!("+{clamped:.2}")
    } else {
        format!("{clamped:.2}")
    }
}
