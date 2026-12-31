pub const COPY_PANEL_TITLE: &str = "管网完整性合规与抢修派单台账";
pub const COPY_FILTER_ALL: &str = "全部泄漏事件";
pub const COPY_FILTER_INSPECT: &str = "计划复核及以上";
pub const COPY_FILTER_EXCAVATION: &str = "优先开挖及以上";
pub const COPY_FILTER_EMERGENCY: &str = "仅看应急隔离";
pub const COPY_COL_SEGMENT: &str = "管段名称";
pub const COPY_COL_CHAINAGE: &str = "定位里程";
pub const COPY_COL_LEAK_RATE: &str = "估算漏量";
pub const COPY_COL_COHERENCE: &str = "相关置信度";
pub const COPY_COL_SLA: &str = "响应时限";
pub const COPY_ACTION_DISPATCH: &str = "派发抢修工单";
pub const COPY_ACTION_ISOLATE: &str = "确认关阀隔离";
pub const COPY_ACTION_EXPORT_CSV: &str = "导出抢修台账";
pub const COPY_LABEL_CHECKSUM: &str = "台账校验摘要";
pub const COPY_EMPTY_ROWS: &str = "当前筛选条件下无管网泄漏派单记录";

pub const COPY_COL_EVENT_ID: &str = "事件编号";
pub const COPY_COL_SEVERITY: &str = "处置等级";
pub const COPY_KPI_TOTAL_EVENTS: &str = "泄漏事件总数";
pub const COPY_KPI_EMERGENCY: &str = "应急隔离事件";
pub const COPY_KPI_EXCAVATION: &str = "优先开挖事件";
pub const COPY_KPI_TOTAL_LEAK_RATE: &str = "累计估算漏量";
pub const COPY_UNIT_COUNT: &str = "处";
pub const COPY_UNIT_METER: &str = "米";
pub const COPY_UNIT_LPM: &str = "升/分";
pub const COPY_UNIT_HOUR: &str = "小时";
pub const COPY_DEFAULT_BATCH: &str = "未编号巡检批次";
pub const COPY_DEFAULT_STANDARD: &str = "未指定合规标准";
pub const COPY_EMPTY_CHECKSUM: &str = "待计算";
pub const COPY_NO_SELECTION: &str = "未选中泄漏事件";
pub const COPY_SELECTED_PREFIX: &str = "当前选中事件";
pub const COPY_STATUS_EMERGENCY_PREFIX: &str = "应急隔离";
pub const COPY_STATUS_NORMAL: &str = "管网运行受控";
pub const COPY_FILTER_SHOWN_PREFIX: &str = "当前显示";
pub const COPY_ISOLATION_TAG: &str = "需关阀";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", COPY_PANEL_TITLE),
    ("filter_all", COPY_FILTER_ALL),
    ("filter_inspect", COPY_FILTER_INSPECT),
    ("filter_excavation", COPY_FILTER_EXCAVATION),
    ("filter_emergency", COPY_FILTER_EMERGENCY),
    ("col_segment", COPY_COL_SEGMENT),
    ("col_chainage", COPY_COL_CHAINAGE),
    ("col_leak_rate", COPY_COL_LEAK_RATE),
    ("col_coherence", COPY_COL_COHERENCE),
    ("col_sla", COPY_COL_SLA),
    ("action_dispatch", COPY_ACTION_DISPATCH),
    ("action_isolate", COPY_ACTION_ISOLATE),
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
