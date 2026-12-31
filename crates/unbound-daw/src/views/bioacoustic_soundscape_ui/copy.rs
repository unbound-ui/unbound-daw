pub const COPY_TITLE: &str = "生态声景监测主视图";
pub const COPY_SUBTITLE: &str = "多物种叫声检测与生态声学指数实时分析";
pub const COPY_METRIC_ACI: &str = "声学复杂度指数（ACI）";
pub const COPY_METRIC_ADI: &str = "声学多样性指数（ADI）";
pub const COPY_METRIC_NDSI: &str = "归一化声景差异（NDSI）";
pub const COPY_METRIC_BI: &str = "生物声学指数（BI）";
pub const COPY_METRIC_ENTROPY: &str = "归一化频谱熵（H）";
pub const COPY_BAND_BIOPHONY: &str = "生物声频带";
pub const COPY_BAND_ANTHROPHONY: &str = "人为声频带";
pub const COPY_STATUS_PRISTINE: &str = "原始优良";
pub const COPY_STATUS_HEALTHY: &str = "健康稳定";
pub const COPY_STATUS_MODERATE: &str = "轻度干扰";
pub const COPY_STATUS_HIGH: &str = "重度干扰";
pub const COPY_EMPTY_TIMELINE: &str = "当前样点暂无实时检测事件";

pub const COPY_MODE_OVERVIEW: &str = "总览仪表盘";
pub const COPY_MODE_TIMELINE: &str = "事件时间轴";
pub const COPY_MODE_BAND_BALANCE: &str = "频带能量平衡";
pub const COPY_ACTION_RESET: &str = "重置检测器";
pub const COPY_ACTION_NEXT_SITE: &str = "切换下一站点";
pub const COPY_DEFAULT_SITE: &str = "未选择监测样点";
pub const COPY_SITE_PREFIX: &str = "监测样点";
pub const COPY_BAND_SECTION_TITLE: &str = "生物声与人为声频带平衡";
pub const COPY_TIMELINE_SECTION_TITLE: &str = "实时叫声事件时间轴";
pub const COPY_BIOPHONY_RANGE: &str = "2000–8000 Hz";
pub const COPY_ANTHROPHONY_RANGE: &str = "1000–2000 Hz";
pub const COPY_NDSI_SCALE_TITLE: &str = "NDSI 平衡标尺";
pub const COPY_ACTIVE_EVENTS_LABEL: &str = "活跃检测事件";
pub const COPY_DROPPED_EVENTS_LABEL: &str = "溢出丢弃计数";
pub const COPY_HEALTH_LABEL: &str = "声景健康分级";
pub const COPY_FOOTER_HINT: &str = "ISO 12913 生态声景分析模型 · 实时零堆分配检测遥测";
pub const COPY_RANGE_ACI: &str = "参考区间 0–1000";
pub const COPY_RANGE_ADI: &str = "参考区间 0–3.0";
pub const COPY_RANGE_NDSI: &str = "参考区间 -1.0 至 +1.0";
pub const COPY_RANGE_BI: &str = "参考区间 0–50";
pub const COPY_RANGE_ENTROPY: &str = "参考区间 0.0–1.0";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("title", COPY_TITLE),
    ("subtitle", COPY_SUBTITLE),
    ("metric_aci", COPY_METRIC_ACI),
    ("metric_adi", COPY_METRIC_ADI),
    ("metric_ndsi", COPY_METRIC_NDSI),
    ("metric_bi", COPY_METRIC_BI),
    ("metric_entropy", COPY_METRIC_ENTROPY),
    ("band_biophony", COPY_BAND_BIOPHONY),
    ("band_anthrophony", COPY_BAND_ANTHROPHONY),
    ("status_pristine", COPY_STATUS_PRISTINE),
    ("status_healthy", COPY_STATUS_HEALTHY),
    ("status_moderate", COPY_STATUS_MODERATE),
    ("status_high", COPY_STATUS_HIGH),
    ("empty_timeline", COPY_EMPTY_TIMELINE),
];

#[must_use]
pub fn copy_value(key: &str) -> &'static str {
    for &(entry_key, entry_val) in UI_COPY_CATALOG {
        if entry_key == key {
            return entry_val;
        }
    }
    ""
}
