pub const COPY_TITLE: &str = "事件公报与复核台账";
pub const COPY_SUBTITLE: &str = "次声与地震事件筛选、人工复核与校验和摘要";
pub const COPY_FILTER_ALL: &str = "全部事件";
pub const COPY_FILTER_PENDING: &str = "待复核";
pub const COPY_FILTER_CONFIRMED: &str = "已确认";
pub const COPY_FILTER_REJECTED: &str = "已驳回";
pub const COPY_FILTER_ESCALATED: &str = "已升级告警";
pub const COPY_ACTION_CONFIRM: &str = "确认事件";
pub const COPY_ACTION_REJECT: &str = "驳回噪声";
pub const COPY_ACTION_ESCALATE: &str = "升级告警";
pub const COPY_EMPTY_ENTRIES: &str = "当前筛选条件下无事件公报记录";
pub const COPY_LABEL_CHECKSUM: &str = "公报校验和";
pub const COPY_LABEL_ALERTS: &str = "异常告警";

pub const COPY_COL_EVENT_ID: &str = "事件编号";
pub const COPY_COL_KIND: &str = "事件类别";
pub const COPY_COL_ARRIVAL: &str = "到达时刻";
pub const COPY_COL_AZIMUTH: &str = "反方位角";
pub const COPY_COL_PRESSURE: &str = "峰值声压";
pub const COPY_COL_REVIEW: &str = "复核状态";

pub const COPY_SECTION_LEDGER: &str = "事件公报台账";
pub const COPY_SECTION_REVIEW: &str = "复核处置与完整性校验";
pub const COPY_SELECTED_PREFIX: &str = "当前选中";
pub const COPY_SELECTED_NONE: &str = "未选中事件记录";
pub const COPY_SUMMARY_PREFIX: &str = "当前显示";
pub const COPY_UNIT_ENTRIES: &str = "条";
pub const COPY_UNIT_ITEMS: &str = "项";
pub const COPY_UNIT_PA: &str = "Pa";
pub const COPY_UNIT_DEG: &str = "°";
pub const COPY_CHECKSUM_EMPTY: &str = "无校验和";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("title", COPY_TITLE),
    ("filter_all", COPY_FILTER_ALL),
    ("filter_pending", COPY_FILTER_PENDING),
    ("filter_confirmed", COPY_FILTER_CONFIRMED),
    ("filter_rejected", COPY_FILTER_REJECTED),
    ("filter_escalated", COPY_FILTER_ESCALATED),
    ("action_confirm", COPY_ACTION_CONFIRM),
    ("action_reject", COPY_ACTION_REJECT),
    ("action_escalate", COPY_ACTION_ESCALATE),
    ("empty_entries", COPY_EMPTY_ENTRIES),
    ("label_checksum", COPY_LABEL_CHECKSUM),
    ("label_alerts", COPY_LABEL_ALERTS),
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
