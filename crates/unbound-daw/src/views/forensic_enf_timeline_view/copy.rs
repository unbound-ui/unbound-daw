pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "司法音频电网频率鉴真与篡改时间轴"),
    ("grid_50_label", "五十赫兹交流电网制式"),
    ("grid_60_label", "六十赫兹交流电网制式"),
    ("verdict_authentic", "鉴真结论：电网轨迹匹配且连续完整"),
    ("verdict_inconclusive", "鉴真结论：电网信号偏弱，结果待复核"),
    ("verdict_tampered", "鉴真结论：检出疑似剪辑或相位断层"),
    ("legend_extracted", "检材提取频率轨迹"),
    ("legend_reference", "地区电网基准轨迹"),
    ("legend_anomaly", "疑似篡改断层锚点"),
    ("ncc_score_label", "互相关匹配置信度"),
    ("audition_original", "只读原件监听"),
    ("audition_enhanced", "语音清晰度增强"),
    ("audition_enf_only", "电网交流声隔离"),
];

pub const COPY_EMPTY_TIMELINE: &str = "暂无电网频率轨迹数据，请先导入检材并执行分析";
pub const COPY_SNR_PREFIX: &str = "平均信噪比";
pub const COPY_SNR_UNIT: &str = "分贝";
pub const COPY_OFFSET_UNIT: &str = "毫赫兹";
pub const COPY_TIME_UNIT: &str = "秒";
pub const COPY_SEVERITY_PREFIX: &str = "严重度";
pub const COPY_FRAME_PREFIX: &str = "帧序";

#[must_use]
pub fn copy_by_key(key: &str) -> &'static str {
    let mut idx = 0;
    while idx < UI_COPY_CATALOG.len() {
        let entry = UI_COPY_CATALOG[idx];
        if entry.0 == key {
            return entry.1;
        }
        idx += 1;
    }
    ""
}

#[must_use]
pub fn audition_mode_label_zh(index: u8) -> &'static str {
    match index {
        0 => copy_by_key("audition_original"),
        1 => copy_by_key("audition_enhanced"),
        _ => copy_by_key("audition_enf_only"),
    }
}

#[must_use]
pub fn format_ncc_percent_zh(score: f32) -> String {
    let clamped = if score.is_finite() {
        score.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let label = copy_by_key("ncc_score_label");
    format!("{label}：{:.1}%", clamped * 100.0)
}

#[must_use]
pub fn format_snr_readout_zh(snr_db: f32) -> String {
    let value = if snr_db.is_finite() { snr_db } else { 0.0 };
    format!("{COPY_SNR_PREFIX}：{value:.1} {COPY_SNR_UNIT}")
}

#[must_use]
pub fn format_offset_tick_zh(offset_mhz: f32) -> String {
    let value = if offset_mhz.is_finite() {
        offset_mhz
    } else {
        0.0
    };
    format!("{value:+.0} {COPY_OFFSET_UNIT}")
}

#[must_use]
pub fn format_time_tick_zh(time_sec: f32) -> String {
    let value = if time_sec.is_finite() {
        time_sec.max(0.0)
    } else {
        0.0
    };
    format!("{value:.1} {COPY_TIME_UNIT}")
}

#[must_use]
pub fn format_pin_detail_zh(frame_index: u32, kind_label_zh: &str, severity_0_100: u8) -> String {
    format!(
        "{COPY_FRAME_PREFIX} {frame_index} · {kind_label_zh} · {COPY_SEVERITY_PREFIX} {severity_0_100}"
    )
}
