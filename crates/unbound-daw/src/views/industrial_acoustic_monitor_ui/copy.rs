pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "工业声学故障诊断与资产监测"),
    ("tab_fleet", "机台健康矩阵"),
    ("tab_envelope", "包络解调状态"),
    ("metric_rms", "有效值"),
    ("metric_crest", "波峰因数"),
    ("metric_kurtosis", "谱峭度"),
    ("metric_impacts", "异常冲击"),
    ("label_rpm", "额定转速"),
    ("filter_all", "全部机台"),
    ("filter_alert", "仅看预警"),
    ("empty_fleet", "当前暂无在网监测机台"),
];

pub const COPY_PLANT_PREFIX: &str = "监测厂站";
pub const COPY_BADGE_GOOD: &str = "良好";
pub const COPY_BADGE_ACCEPTABLE: &str = "可接受";
pub const COPY_BADGE_ALERT: &str = "预警";
pub const COPY_BADGE_DANGER: &str = "危险";
pub const COPY_SUMMARY_TOTAL: &str = "在网总数";
pub const COPY_SUMMARY_GOOD: &str = "良好机台";
pub const COPY_SUMMARY_ALERT: &str = "预警机台";
pub const COPY_SUMMARY_DANGER: &str = "危险机台";
pub const COPY_FREQ_BAR_TITLE: &str = "转速与特征故障频率标尺";
pub const COPY_ENVELOPE_CARD_TITLE: &str = "包络解调峭度状态卡";
pub const COPY_MARKER_1X: &str = "基频";
pub const COPY_MARKER_2X: &str = "二倍频";
pub const COPY_MARKER_BPFO: &str = "外圈";
pub const COPY_MARKER_BPFI: &str = "内圈";
pub const COPY_MARKER_BSF: &str = "滚动体";
pub const COPY_MARKER_FTF: &str = "保持架";
pub const COPY_NO_SELECTION: &str = "当前无选中机台";
pub const COPY_EMPTY_HINT: &str = "请接入旋转机械监测节点或切换筛选条件";

pub fn copy_value(key: &str) -> &'static str {
    for (entry_key, entry_val) in UI_COPY_CATALOG {
        if *entry_key == key {
            return entry_val;
        }
    }
    ""
}
