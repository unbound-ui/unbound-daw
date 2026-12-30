pub const COPY_VIEW_TITLE: &str = "播客降噪与自动剪气口审阅";
pub const COPY_VIEW_SUBTITLE: &str = "噪声指纹采样、频谱抑制曲线与气口标记审阅列表";

pub const COPY_SPEAKER_LABEL: &str = "当前说话人";
pub const COPY_SPEAKER_UNSELECTED: &str = "未选择说话人";
pub const COPY_STRENGTH_LABEL: &str = "降噪强度";
pub const COPY_STRENGTH_DECREASE: &str = "降低强度";
pub const COPY_STRENGTH_INCREASE: &str = "提高强度";

pub const COPY_BTN_CAPTURE_NOISE: &str = "采集噪声指纹";
pub const COPY_BTN_APPLY_BATCH_TRIM: &str = "批量应用剪气口";
pub const COPY_BTN_FILTER_EXEMPT_ON: &str = "仅看豁免项：开";
pub const COPY_BTN_FILTER_EXEMPT_OFF: &str = "仅看豁免项：关";

pub const COPY_PANEL_SPECTRUM_TITLE: &str = "频谱抑制曲线与噪声底噪";
pub const COPY_PANEL_SPECTRUM_SUBTITLE: &str = "纵轴表示抑制幅度，横轴表示频段中心频率";
pub const COPY_SPECTRUM_EMPTY: &str = "暂无频段数据，请先点击采集噪声指纹";
pub const COPY_LEGEND_NOISE_FLOOR: &str = "噪声底噪";
pub const COPY_LEGEND_REDUCTION_CURVE: &str = "抑制曲线";

pub const COPY_FREQ_LOW: &str = "低频";
pub const COPY_FREQ_LOW_MID: &str = "中低频";
pub const COPY_FREQ_MID: &str = "中频";
pub const COPY_FREQ_HIGH_MID: &str = "中高频";
pub const COPY_FREQ_HIGH: &str = "高频";

pub const COPY_PANEL_MARKERS_TITLE: &str = "自动剪气口标记审阅列表";
pub const COPY_COL_SPEAKER: &str = "说话人";
pub const COPY_COL_TIME: &str = "时间段";
pub const COPY_COL_KIND: &str = "标记类型";
pub const COPY_COL_CONFIDENCE: &str = "置信度";
pub const COPY_COL_STATUS: &str = "处理状态";

pub const COPY_STATUS_PENDING_TRIM: &str = "待处理";
pub const COPY_STATUS_EXEMPT: &str = "已豁免";

pub const COPY_EMPTY_MARKERS_TITLE: &str = "当前筛选条件下暂无气口标记";
pub const COPY_EMPTY_MARKERS_HINT: &str = "可关闭仅看豁免项筛选或重新扫描轨道";

pub const COPY_STATUS_READY: &str = "就绪：可采集噪声指纹并审阅待处理气口标记";
pub const COPY_STATUS_NOISE_CAPTURED: &str = "已采集当前说话人噪声指纹并刷新频谱抑制曲线";
pub const COPY_STATUS_NOISE_CAPTURE_NO_SPEAKER: &str = "未选择说话人，暂无法采集噪声指纹";
pub const COPY_STATUS_BATCH_TRIM_NONE: &str = "没有需要批量应用的非豁免气口标记";
pub const COPY_STATUS_FILTER_EXEMPT_ONLY: &str = "已切换为仅显示已豁免气口标记";
pub const COPY_STATUS_FILTER_ALL_MARKERS: &str = "已切换为显示全部气口标记";
pub const COPY_STATUS_MARKER_NOT_FOUND: &str = "未找到对应的气口标记编号";

pub const COPY_THEME_DARK: &str = "深色演播室";
pub const COPY_THEME_LIGHT: &str = "明亮编辑室";
pub const COPY_THEME_WARM_ANALOG: &str = "暖色模拟";
pub const COPY_THEME_HIGH_CONTRAST: &str = "高对比度";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("view.title", COPY_VIEW_TITLE),
    ("view.subtitle", COPY_VIEW_SUBTITLE),
    ("speaker.label", COPY_SPEAKER_LABEL),
    ("speaker.unselected", COPY_SPEAKER_UNSELECTED),
    ("strength.label", COPY_STRENGTH_LABEL),
    ("strength.decrease", COPY_STRENGTH_DECREASE),
    ("strength.increase", COPY_STRENGTH_INCREASE),
    ("btn.capture_noise", COPY_BTN_CAPTURE_NOISE),
    ("btn.apply_batch_trim", COPY_BTN_APPLY_BATCH_TRIM),
    ("btn.filter_exempt_on", COPY_BTN_FILTER_EXEMPT_ON),
    ("btn.filter_exempt_off", COPY_BTN_FILTER_EXEMPT_OFF),
    ("panel.spectrum.title", COPY_PANEL_SPECTRUM_TITLE),
    ("panel.spectrum.subtitle", COPY_PANEL_SPECTRUM_SUBTITLE),
    ("panel.spectrum.empty", COPY_SPECTRUM_EMPTY),
    ("legend.noise_floor", COPY_LEGEND_NOISE_FLOOR),
    ("legend.reduction_curve", COPY_LEGEND_REDUCTION_CURVE),
    ("freq.low", COPY_FREQ_LOW),
    ("freq.low_mid", COPY_FREQ_LOW_MID),
    ("freq.mid", COPY_FREQ_MID),
    ("freq.high_mid", COPY_FREQ_HIGH_MID),
    ("freq.high", COPY_FREQ_HIGH),
    ("panel.markers.title", COPY_PANEL_MARKERS_TITLE),
    ("col.speaker", COPY_COL_SPEAKER),
    ("col.time", COPY_COL_TIME),
    ("col.kind", COPY_COL_KIND),
    ("col.confidence", COPY_COL_CONFIDENCE),
    ("col.status", COPY_COL_STATUS),
    ("status.pending_trim", COPY_STATUS_PENDING_TRIM),
    ("status.exempt", COPY_STATUS_EXEMPT),
    ("empty.markers.title", COPY_EMPTY_MARKERS_TITLE),
    ("empty.markers.hint", COPY_EMPTY_MARKERS_HINT),
    ("status.ready", COPY_STATUS_READY),
    ("status.noise_captured", COPY_STATUS_NOISE_CAPTURED),
    (
        "status.noise_capture_no_speaker",
        COPY_STATUS_NOISE_CAPTURE_NO_SPEAKER,
    ),
    ("status.batch_trim_none", COPY_STATUS_BATCH_TRIM_NONE),
    ("status.filter_exempt_only", COPY_STATUS_FILTER_EXEMPT_ONLY),
    ("status.filter_all_markers", COPY_STATUS_FILTER_ALL_MARKERS),
    ("status.marker_not_found", COPY_STATUS_MARKER_NOT_FOUND),
    ("theme.dark", COPY_THEME_DARK),
    ("theme.light", COPY_THEME_LIGHT),
    ("theme.warm_analog", COPY_THEME_WARM_ANALOG),
    ("theme.high_contrast", COPY_THEME_HIGH_CONTRAST),
];

#[must_use]
pub fn format_strength_percent(percent: u8) -> String {
    format!("{COPY_STRENGTH_LABEL} {percent}%")
}

#[must_use]
pub fn format_batch_trim_applied(count: usize) -> String {
    format!("已批量应用 {count} 条待处理气口标记")
}

#[must_use]
pub fn format_marker_exempt_changed(marker_id: u64, exempt: bool) -> String {
    let state_label = if exempt {
        COPY_STATUS_EXEMPT
    } else {
        COPY_STATUS_PENDING_TRIM
    };
    format!("气口标记 #{marker_id} 已设为{state_label}")
}

#[must_use]
pub fn format_strength_updated(percent: u8) -> String {
    format!("降噪强度已调整至 {percent}%")
}

#[must_use]
pub fn format_marker_count_badge(visible: usize, total: usize) -> String {
    format!("显示 {visible} / 共 {total} 条")
}
