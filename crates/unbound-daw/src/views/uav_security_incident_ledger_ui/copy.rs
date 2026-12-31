pub const COPY_PANEL_TITLE: &str = "低空安防事件处置台账";
pub const COPY_FILTER_ALL: &str = "全部入侵事件";
pub const COPY_FILTER_REVIEW: &str = "疑似复核及以上";
pub const COPY_FILTER_ALERT: &str = "预警追踪及以上";
pub const COPY_FILTER_CRITICAL: &str = "仅看紧急处置";
pub const COPY_COL_SECTOR: &str = "防区扇区";
pub const COPY_COL_PROFILE: &str = "疑似机型";
pub const COPY_COL_AZIMUTH: &str = "目标方位";
pub const COPY_COL_RANGE: &str = "估算距离";
pub const COPY_COL_SLA: &str = "响应时限";
pub const COPY_ACTION_CROSSCHECK: &str = "光电交叉复核";
pub const COPY_ACTION_COUNTERMEASURE: &str = "启动反制联动";
pub const COPY_ACTION_EXPORT_CSV: &str = "导出安防台账";
pub const COPY_LABEL_CHECKSUM: &str = "台账校验摘要";
pub const COPY_EMPTY_ROWS: &str = "当前筛选条件下无低空安防事件记录";

pub const COPY_KPI_TOTAL: &str = "事件总数";
pub const COPY_KPI_REVIEW: &str = "疑似复核";
pub const COPY_KPI_ALERT: &str = "预警追踪";
pub const COPY_KPI_CRITICAL: &str = "紧急处置";
pub const COPY_SECTION_LEDGER: &str = "低空入侵事件处置清单";
pub const COPY_COL_ID: &str = "编号";
pub const COPY_COL_THREAT: &str = "威胁等级";
pub const COPY_COL_ADVICE: &str = "处置建议";
pub const COPY_UNIT_COUNT: &str = "条";
pub const COPY_UNIT_METER: &str = "米";
pub const COPY_UNIT_SEC: &str = "秒";
pub const COPY_DEFAULT_SHIFT: &str = "未编号值班批次";
pub const COPY_DEFAULT_POLICY: &str = "核心禁飞区策略";
pub const COPY_EMPTY_CHECKSUM: &str = "待计算";
pub const COPY_NO_SELECTION: &str = "未选中事件记录";
pub const COPY_SELECTED_PREFIX: &str = "当前选中编号";
pub const COPY_SUMMARY_PREFIX: &str = "台账摘要";
pub const COPY_ADVICE_COUNTERMEASURE: &str = "立即反制联动";
pub const COPY_ADVICE_TRACK: &str = "持续跟踪预警";
pub const COPY_ADVICE_REVIEW: &str = "光电交叉复核";
pub const COPY_ADVICE_ROUTINE: &str = "维持常规监听";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", COPY_PANEL_TITLE),
    ("filter_all", COPY_FILTER_ALL),
    ("filter_review", COPY_FILTER_REVIEW),
    ("filter_alert", COPY_FILTER_ALERT),
    ("filter_critical", COPY_FILTER_CRITICAL),
    ("col_sector", COPY_COL_SECTOR),
    ("col_profile", COPY_COL_PROFILE),
    ("col_azimuth", COPY_COL_AZIMUTH),
    ("col_range", COPY_COL_RANGE),
    ("col_sla", COPY_COL_SLA),
    ("action_crosscheck", COPY_ACTION_CROSSCHECK),
    ("action_countermeasure", COPY_ACTION_COUNTERMEASURE),
    ("action_export_csv", COPY_ACTION_EXPORT_CSV),
    ("label_checksum", COPY_LABEL_CHECKSUM),
    ("empty_rows", COPY_EMPTY_ROWS),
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
