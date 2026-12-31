pub const COPY_PANEL_TITLE: &str = "临床心肺听诊评估与归档台账";
pub const COPY_FILTER_ALL: &str = "全部听诊点位";
pub const COPY_FILTER_NORMAL: &str = "仅看正常参考";
pub const COPY_FILTER_ABNORMAL: &str = "仅看异常复核";
pub const COPY_COL_SITE: &str = "解剖听诊区";
pub const COPY_COL_MURMUR: &str = "杂音能量比";
pub const COPY_COL_WHEEZE: &str = "哮鸣音占比";
pub const COPY_COL_CRACKLE: &str = "湿啰音计数";
pub const COPY_ACTION_VERIFY: &str = "医师复核归档";
pub const COPY_ACTION_RECAPTURE: &str = "退回重新采集";
pub const COPY_ACTION_EXPORT_CSV: &str = "导出临床报表";
pub const COPY_LABEL_CHECKSUM: &str = "归档校验摘要";
pub const COPY_EMPTY_ROWS: &str = "当前筛选条件下无临床听诊观测记录";

pub const COPY_COL_ID: &str = "编号";
pub const COPY_COL_SEVERITY: &str = "临床分级";
pub const COPY_COL_REVIEW: &str = "复核状态";
pub const COPY_SECTION_LEDGER: &str = "解剖听诊点位评估清单";
pub const COPY_KPI_TOTAL: &str = "观测点位总数";
pub const COPY_KPI_NORMAL: &str = "正常参考点位";
pub const COPY_KPI_REVIEW: &str = "异常复核点位";
pub const COPY_KPI_PRIORITY: &str = "优先预警点位";
pub const COPY_UNIT_ITEM: &str = "项";
pub const COPY_UNIT_PER_BREATH: &str = "次";
pub const COPY_DEFAULT_CASE_ID: &str = "未编号临床病例";
pub const COPY_EMPTY_CHECKSUM: &str = "待计算";
pub const COPY_NO_SELECTION: &str = "未选中观测记录";
pub const COPY_SELECTED_PREFIX: &str = "当前选中编号";
pub const COPY_ARCHIVE_SUMMARY_PREFIX: &str = "病例归档汇总";
pub const COPY_REVIEW_PENDING: &str = "待医师复核";
pub const COPY_REVIEW_ARCHIVED: &str = "已归档参考";
pub const COPY_SEVERITY_PRIORITY_KW: &str = "优先";
pub const COPY_SEVERITY_BORDERLINE_KW: &str = "边缘";
pub const COPY_SEVERITY_REVIEW_KW: &str = "复核";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", COPY_PANEL_TITLE),
    ("filter_all", COPY_FILTER_ALL),
    ("filter_normal", COPY_FILTER_NORMAL),
    ("filter_abnormal", COPY_FILTER_ABNORMAL),
    ("col_site", COPY_COL_SITE),
    ("col_murmur", COPY_COL_MURMUR),
    ("col_wheeze", COPY_COL_WHEEZE),
    ("col_crackle", COPY_COL_CRACKLE),
    ("action_verify", COPY_ACTION_VERIFY),
    ("action_recapture", COPY_ACTION_RECAPTURE),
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
