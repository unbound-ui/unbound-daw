pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "大坝安全处置与防汛预警台账"),
    ("filter_all", "全部台账记录"),
    ("filter_watch", "渗漏关注及以上"),
    ("filter_alert", "结构警戒及以上"),
    ("filter_emergency", "仅看应急泄洪"),
    ("col_zone", "坝体分区"),
    ("col_flow", "渗漏流量"),
    ("col_bvalue", "微震斜率值"),
    ("col_level", "预警等级"),
    ("col_status", "处置状态"),
    ("level_normal", "常态巡检"),
    ("level_watch", "渗漏关注"),
    ("level_alert", "结构警戒"),
    ("level_emergency", "应急泄洪"),
    ("checksum_ok", "校验一致"),
    ("checksum_err", "校验异常"),
    ("empty_rows", "当前筛选条件下无大坝安全台账记录"),
];

pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM: &str = "暖模拟";
pub const COPY_THEME_HC: &str = "高对比";

pub const COPY_STATION_PREFIX: &str = "测站编码";
pub const COPY_STATION_EMPTY: &str = "未指定大坝测站";

pub const COPY_KPI_TOTAL_RECORDS: &str = "台账总记录数";
pub const COPY_KPI_UNCLOSED: &str = "未闭环预警数";
pub const COPY_KPI_EMERGENCY: &str = "应急与警戒项";
pub const COPY_KPI_CHECKSUM: &str = "校验完整性状态";

pub const COPY_UNIT_COUNT: &str = "条";
pub const COPY_SECTION_LEDGER: &str = "大坝安全预警与处置明细";
pub const COPY_SECTION_RISK_DIST: &str = "预警等级分布概览";
pub const COPY_SECTION_SIGNOFF: &str = "防汛值守签认状态";
pub const COPY_SECTION_CHECKSUM: &str = "台账校验摘要与预算";

pub const COPY_SIGNOFF_PENDING: &str = "存在待签认处置预警";
pub const COPY_SIGNOFF_CLEAR: &str = "全部预警已完成闭环";
pub const COPY_SIGNOFF_HINT_ALERT: &str = "请值守工程师优先核查渗漏流量与微震斜率变化";
pub const COPY_SIGNOFF_HINT_OK: &str = "当前防汛运行指标处于常态受控范围";

pub const COPY_CHECKSUM_DESC_OK: &str = "确定性校验和比对通过，记录完整可信";
pub const COPY_CHECKSUM_DESC_ERR: &str = "检测到台账数据校验偏差，请立即复核归档";
pub const COPY_FOOTER_RENDERED: &str = "已渲染明细行";
pub const COPY_FOOTER_BUDGET_OK: &str = "图元预算正常";
pub const COPY_FOOTER_BUDGET_OVER: &str = "图元预算超限";
pub const COPY_COMBINED_LIMIT_LABEL: &str = "联合预算上限";

pub fn copy_value(key: &str) -> &'static str {
    UI_COPY_CATALOG
        .iter()
        .find_map(|(k, v)| if *k == key { Some(*v) } else { None })
        .unwrap_or("")
}
