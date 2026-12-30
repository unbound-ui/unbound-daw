pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "司法证据保管链与法庭增强审计台"),
    ("readonly_badge", "原始检材只读锁定"),
    ("chain_intact_badge", "哈希审计链完整无篡改"),
    ("chain_broken_badge", "警告：检测到保管链断裂"),
    ("sealed_badge", "案件已封存待出庭质证"),
    ("notch_control_label", "工频多阶谐波陷波"),
    ("bandpass_control_label", "人声清晰度带通聚焦"),
    ("action_verify_hash", "立即复核检材哈希"),
    ("action_seal_case", "封存保管链并归档"),
    ("action_export_court_report", "导出法庭质证报告"),
];

pub const COPY_READONLY_UNLOCKED: &str = "警告：检材只读保护未启用";
pub const COPY_ACTIVE_STATE_LABEL: &str = "未封存编辑态";
pub const COPY_NOTCH_ENABLED: &str = "已开启";
pub const COPY_NOTCH_DISABLED: &str = "已旁通";
pub const COPY_COL_SEQ: &str = "序号";
pub const COPY_COL_ACTION: &str = "操作类型";
pub const COPY_COL_OPERATOR: &str = "操作员编号";
pub const COPY_COL_SUMMARY: &str = "审计摘要";
pub const COPY_COL_HASH: &str = "链式摘要";
pub const COPY_STATUS_VERIFIED: &str = "已核验";
pub const COPY_STATUS_ALERT: &str = "异常";
pub const COPY_EMPTY_LEDGER: &str = "当前案件暂无保管链审计记录";
pub const COPY_CASE_PREFIX: &str = "案件编号";
pub const COPY_LAB_PREFIX: &str = "鉴定机构";
pub const COPY_HARMONIC_UNIT: &str = "阶";
pub const COPY_DB_UNIT: &str = "分贝";

pub fn copy_value(key: &str) -> &'static str {
    UI_COPY_CATALOG
        .iter()
        .find_map(|(k, v)| if *k == key { Some(*v) } else { None })
        .unwrap_or("")
}
