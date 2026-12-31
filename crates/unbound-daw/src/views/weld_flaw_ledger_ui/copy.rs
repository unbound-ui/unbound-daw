pub const COPY_PANEL_TITLE: &str = "焊缝缺陷评定与验收台账";
pub const COPY_FILTER_ALL: &str = "全部显示";
pub const COPY_FILTER_ACCEPT: &str = "合格放行";
pub const COPY_FILTER_RECORD: &str = "仅作记录";
pub const COPY_FILTER_REJECT: &str = "超标返修";
pub const COPY_ACTION_CONFIRM_ACCEPT: &str = "签认合格";
pub const COPY_ACTION_CONFIRM_REJECT: &str = "签认返修";
pub const COPY_ACTION_REINSPECT: &str = "退回复检";
pub const COPY_ACTION_EXPORT_CSV: &str = "导出探伤报表";
pub const COPY_LABEL_CHECKSUM: &str = "台账校验摘要";
pub const COPY_EMPTY_LEDGER: &str = "当前筛选条件下无焊缝缺陷记录";

pub const COPY_KPI_TOTAL: &str = "缺陷总数";
pub const COPY_SECTION_LEDGER: &str = "焊缝缺陷评定清单";
pub const COPY_UNIT_COUNT: &str = "条";
pub const COPY_UNIT_MM: &str = "毫米";
pub const COPY_UNIT_DB: &str = "分贝";
pub const COPY_DEFAULT_WORK_ORDER: &str = "未编号检验工单";
pub const COPY_DEFAULT_STANDARD: &str = "未指定验收标准";
pub const COPY_EMPTY_CHECKSUM: &str = "待计算";
pub const COPY_NO_SELECTION: &str = "未选中缺陷记录";
pub const COPY_SELECTED_PREFIX: &str = "当前选中编号";
pub const COPY_EXPORT_SUMMARY_PREFIX: &str = "导出摘要";

pub const COPY_COL_ID: &str = "编号";
pub const COPY_COL_SEAM: &str = "焊缝编号";
pub const COPY_COL_KIND: &str = "缺陷类型";
pub const COPY_COL_DEPTH: &str = "埋深";
pub const COPY_COL_LENGTH: &str = "长度";
pub const COPY_COL_REL_DB: &str = "相对波幅";
pub const COPY_COL_VERDICT: &str = "评定结论";
pub const COPY_COL_REVIEW: &str = "复核状态";

pub const COPY_VERDICT_RECORD_KW: &str = "记录";
pub const COPY_VERDICT_REJECT_KW: &str = "返修";
pub const COPY_VERDICT_EXCEED_KW: &str = "超标";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", COPY_PANEL_TITLE),
    ("filter_all", COPY_FILTER_ALL),
    ("filter_accept", COPY_FILTER_ACCEPT),
    ("filter_record", COPY_FILTER_RECORD),
    ("filter_reject", COPY_FILTER_REJECT),
    ("action_confirm_accept", COPY_ACTION_CONFIRM_ACCEPT),
    ("action_confirm_reject", COPY_ACTION_CONFIRM_REJECT),
    ("action_reinspect", COPY_ACTION_REINSPECT),
    ("action_export_csv", COPY_ACTION_EXPORT_CSV),
    ("label_checksum", COPY_LABEL_CHECKSUM),
    ("empty_ledger", COPY_EMPTY_LEDGER),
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
