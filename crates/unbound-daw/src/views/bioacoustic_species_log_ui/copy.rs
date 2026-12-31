pub const COPY_TITLE: &str = "物种台账与人工复核";
pub const COPY_FILTER_ALL: &str = "全部记录";
pub const COPY_FILTER_PENDING: &str = "待复核";
pub const COPY_FILTER_CONFIRMED: &str = "已确认";
pub const COPY_FILTER_REJECTED: &str = "已驳回";
pub const COPY_STATE_UNCERTAIN: &str = "存疑";
pub const COPY_ACTION_CONFIRM: &str = "确认物种";
pub const COPY_ACTION_REJECT: &str = "驳回误报";
pub const COPY_ACTION_UNCERTAIN: &str = "标记存疑";
pub const COPY_EMPTY_RECORDS: &str = "当前筛选条件下无叫声事件记录";
pub const COPY_LABEL_CHECKSUM: &str = "台账校验和";
pub const COPY_LABEL_ALERTS: &str = "生态告警";

pub const COPY_SUBTITLE: &str = "多物种叫声事件审计、状态复核与校验和核验";
pub const COPY_SECTION_TABLE: &str = "叫声事件台账明细";
pub const COPY_SECTION_INSPECTOR: &str = "当前选中记录复核面板";
pub const COPY_SECTION_SUMMARY: &str = "校验摘要与告警状态";
pub const COPY_COL_ID: &str = "记录编号";
pub const COPY_COL_SPECIES: &str = "物种名称";
pub const COPY_COL_TIME: &str = "检测时刻";
pub const COPY_COL_FREQ: &str = "峰值频率";
pub const COPY_COL_SNR: &str = "信噪比";
pub const COPY_COL_STATE: &str = "复核状态";
pub const COPY_NO_SELECTION: &str = "请选择左侧台账记录以执行人工复核";
pub const COPY_UNIT_HZ: &str = "Hz";
pub const COPY_UNIT_DB: &str = "dB";
pub const COPY_UNIT_ITEMS: &str = "条";
pub const COPY_ALERT_CLEAR: &str = "当前无活动生态告警";
pub const COPY_ALERT_ACTIVE_PREFIX: &str = "存在待处置生态告警";
pub const COPY_EMPTY_CHECKSUM: &str = "未计算";
pub const COPY_DETAIL_RECORD_ID: &str = "事件编号";
pub const COPY_DETAIL_SPECIES: &str = "目标物种";
pub const COPY_DETAIL_TIMESTAMP: &str = "捕获时刻";
pub const COPY_DETAIL_PEAK_FREQ: &str = "特征峰频";
pub const COPY_DETAIL_SNR: &str = "估计信噪比";
pub const COPY_DETAIL_STATE: &str = "复核结论";
pub const COPY_CHECKSUM_OK: &str = "FNV-1a 64位确定性校验就绪";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("title", COPY_TITLE),
    ("filter_all", COPY_FILTER_ALL),
    ("filter_pending", COPY_FILTER_PENDING),
    ("filter_confirmed", COPY_FILTER_CONFIRMED),
    ("filter_rejected", COPY_FILTER_REJECTED),
    ("action_confirm", COPY_ACTION_CONFIRM),
    ("action_reject", COPY_ACTION_REJECT),
    ("action_uncertain", COPY_ACTION_UNCERTAIN),
    ("empty_records", COPY_EMPTY_RECORDS),
    ("label_checksum", COPY_LABEL_CHECKSUM),
    ("label_alerts", COPY_LABEL_ALERTS),
    ("subtitle", COPY_SUBTITLE),
    ("section_table", COPY_SECTION_TABLE),
    ("section_inspector", COPY_SECTION_INSPECTOR),
    ("section_summary", COPY_SECTION_SUMMARY),
    ("col_id", COPY_COL_ID),
    ("col_species", COPY_COL_SPECIES),
    ("col_time", COPY_COL_TIME),
    ("col_freq", COPY_COL_FREQ),
    ("col_snr", COPY_COL_SNR),
    ("col_state", COPY_COL_STATE),
    ("no_selection", COPY_NO_SELECTION),
    ("alert_clear", COPY_ALERT_CLEAR),
    ("checksum_ok", COPY_CHECKSUM_OK),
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
