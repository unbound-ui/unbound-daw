pub const KEY_HUD_TITLE: &str = "hud.title";
pub const KEY_HUD_SUBTITLE: &str = "hud.subtitle";
pub const KEY_STATUS_LOCKED: &str = "hud.status_locked";
pub const KEY_STATUS_UNLOCKED: &str = "hud.status_unlocked";
pub const KEY_METRIC_CONFIDENCE: &str = "hud.metric_confidence";
pub const KEY_METRIC_SNR: &str = "hud.metric_snr";
pub const KEY_METRIC_BER: &str = "hud.metric_ber";
pub const KEY_METRIC_ISRC: &str = "hud.metric_isrc";
pub const KEY_ISRC_UNMATCHED: &str = "hud.isrc_unmatched";
pub const KEY_CHART_TITLE: &str = "hud.chart_title";
pub const KEY_CHART_AXIS_START: &str = "hud.chart_axis_start";
pub const KEY_CHART_AXIS_THRESHOLD: &str = "hud.chart_axis_threshold";
pub const KEY_CHART_AXIS_END: &str = "hud.chart_axis_end";
pub const KEY_BER_TITLE: &str = "hud.ber_title";
pub const KEY_SUMMARY_VERIFIED: &str = "hud.summary_verified";
pub const KEY_SUMMARY_WARNING: &str = "hud.summary_warning";
pub const KEY_SUMMARY_PENDING: &str = "hud.summary_pending";
pub const KEY_REPORT_FOOTER: &str = "hud.report_footer";
pub const KEY_UNIT_DB: &str = "hud.unit_db";
pub const KEY_ACCESSIBLE_ROOT: &str = "hud.accessible_root";

pub const COPY_HUD_TITLE: &str = "版权鉴证实时监测";
pub const COPY_HUD_SUBTITLE: &str = "盲检置信度、误码率分布与版权归属核验状态";
pub const COPY_STATUS_LOCKED: &str = "帧同步已锁定";
pub const COPY_STATUS_UNLOCKED: &str = "等待帧同步锁定";
pub const COPY_METRIC_CONFIDENCE: &str = "盲检置信度";
pub const COPY_METRIC_SNR: &str = "估计信噪比";
pub const COPY_METRIC_BER: &str = "当前误码率";
pub const COPY_METRIC_ISRC: &str = "匹配版权编号";
pub const COPY_ISRC_UNMATCHED: &str = "未匹配到编号";
pub const COPY_CHART_TITLE: &str = "近期置信度评分曲线";
pub const COPY_CHART_AXIS_START: &str = "早期窗口";
pub const COPY_CHART_AXIS_THRESHOLD: &str = "锁定阈值";
pub const COPY_CHART_AXIS_END: &str = "当前帧";
pub const COPY_BER_TITLE: &str = "误码率质量与存证完整度";
pub const COPY_SUMMARY_VERIFIED: &str = "水印校验通过，可用于版权存证导出";
pub const COPY_SUMMARY_WARNING: &str = "置信度或误码率波动，建议延长采样窗口";
pub const COPY_SUMMARY_PENDING: &str = "尚未检测到稳定水印帧，请继续播放音频";
pub const COPY_REPORT_FOOTER: &str = "实时鉴证摘要";
pub const COPY_UNIT_DB: &str = "分贝";
pub const COPY_ACCESSIBLE_ROOT: &str = "数字音频版权鉴证实时监测面板";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    (KEY_HUD_TITLE, COPY_HUD_TITLE),
    (KEY_HUD_SUBTITLE, COPY_HUD_SUBTITLE),
    (KEY_STATUS_LOCKED, COPY_STATUS_LOCKED),
    (KEY_STATUS_UNLOCKED, COPY_STATUS_UNLOCKED),
    (KEY_METRIC_CONFIDENCE, COPY_METRIC_CONFIDENCE),
    (KEY_METRIC_SNR, COPY_METRIC_SNR),
    (KEY_METRIC_BER, COPY_METRIC_BER),
    (KEY_METRIC_ISRC, COPY_METRIC_ISRC),
    (KEY_ISRC_UNMATCHED, COPY_ISRC_UNMATCHED),
    (KEY_CHART_TITLE, COPY_CHART_TITLE),
    (KEY_CHART_AXIS_START, COPY_CHART_AXIS_START),
    (KEY_CHART_AXIS_THRESHOLD, COPY_CHART_AXIS_THRESHOLD),
    (KEY_CHART_AXIS_END, COPY_CHART_AXIS_END),
    (KEY_BER_TITLE, COPY_BER_TITLE),
    (KEY_SUMMARY_VERIFIED, COPY_SUMMARY_VERIFIED),
    (KEY_SUMMARY_WARNING, COPY_SUMMARY_WARNING),
    (KEY_SUMMARY_PENDING, COPY_SUMMARY_PENDING),
    (KEY_REPORT_FOOTER, COPY_REPORT_FOOTER),
    (KEY_UNIT_DB, COPY_UNIT_DB),
    (KEY_ACCESSIBLE_ROOT, COPY_ACCESSIBLE_ROOT),
];

#[must_use]
pub fn lookup_copy(key: &str) -> &'static str {
    for &(entry_key, entry_value) in UI_COPY_CATALOG {
        if entry_key == key {
            return entry_value;
        }
    }
    ""
}
