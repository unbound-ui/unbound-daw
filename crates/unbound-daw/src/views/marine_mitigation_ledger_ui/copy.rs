pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "海上施工声学缓减合规台账"),
    ("filter_all", "全部记录"),
    ("filter_shutdown", "仅看停工"),
    ("filter_compliant", "仅看合规"),
    ("col_species", "鲸豚类别"),
    ("col_range", "估算距离"),
    ("col_sel", "累计声暴露级"),
    ("col_spl", "峰值声压级"),
    ("action_shutdown", "立即停工登记"),
    ("action_resume", "复工核准签认"),
    ("action_export", "导出审计报表"),
    ("label_checksum", "台账校验摘要"),
    ("empty_rows", "当前筛选条件下无声学缓减事件记录"),
];

pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM: &str = "暖模拟";
pub const COPY_THEME_HC: &str = "高对比";

pub const COPY_PERMIT_PREFIX: &str = "许可编号";
pub const COPY_PERMIT_UNSET: &str = "未登记";
pub const COPY_CHECKSUM_UNSET: &str = "待校验";

pub const COPY_STATUS_ALERT: &str = "存在越限停工";
pub const COPY_STATUS_CLEAR: &str = "全部监测合规";

pub const COPY_KPI_TOTAL: &str = "台账事件总数";
pub const COPY_KPI_SHUTDOWN: &str = "越限停工记录";
pub const COPY_KPI_MAX_LEVEL: &str = "最高声暴露峰值";
pub const COPY_KPI_MIN_RANGE: &str = "最近探测距离";

pub const COPY_SECTION_TABLE: &str = "声学缓减停工与复工事件明细";
pub const COPY_SECTION_THRESHOLD: &str = "声暴露阈值越限态势";
pub const COPY_SECTION_REVIEW: &str = "选中事件人工复核签认";

pub const COPY_COL_ID: &str = "编号";
pub const COPY_COL_ACTION: &str = "处置动作";
pub const COPY_COL_STATUS: &str = "合规判定";

pub const COPY_BADGE_EXCEEDED: &str = "越限停工";
pub const COPY_BADGE_COMPLIANT: &str = "合规放行";

pub const COPY_METRIC_SEL_LIMIT: &str = "累计声暴露级参考限值";
pub const COPY_METRIC_SPL_LIMIT: &str = "峰值声压级参考限值";
pub const COPY_METRIC_RANGE_LIMIT: &str = "禁区安全距离对照";

pub const COPY_REVIEW_EMPTY: &str = "未选中可复核事件";
pub const COPY_REVIEW_PREWATCH: &str = "打桩前预监测核验";
pub const COPY_REVIEW_THRESHOLD: &str = "双指标阈值复核";
pub const COPY_REVIEW_INTEGRITY: &str = "台账校验和完整";
pub const COPY_CHECK_DONE: &str = "已核验";
pub const COPY_CHECK_WARN: &str = "需处置";

pub const COPY_FOOTER_RENDERED: &str = "已渲染事件";
pub const COPY_FOOTER_BUDGET_OK: &str = "图元预算正常";

pub const COPY_UNIT_COUNT: &str = "条";
pub const COPY_UNIT_METER: &str = "米";
pub const COPY_UNIT_DB: &str = "分贝";

pub fn copy_value(key: &str) -> &'static str {
    UI_COPY_CATALOG
        .iter()
        .find_map(|(k, v)| if *k == key { Some(*v) } else { None })
        .unwrap_or("")
}
