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

pub const LABEL_READONLY_UNLOCKED: &str = "警告：原件未只读锁定";
pub const LABEL_UNSEALED_STATUS: &str = "案件审查中尚未封存";
pub const LABEL_TIMELINE_SECTION: &str = "保管链交接与滤波审计记录";
pub const LABEL_EMPTY_EVENTS: &str = "暂无保管链审计记录";
pub const LABEL_NOTCH_ENABLED: &str = "已启用";
pub const LABEL_NOTCH_DISABLED: &str = "已旁路";
pub const LABEL_HARMONICS_UNIT: &str = "阶";
pub const LABEL_CASE_PREFIX: &str = "案号";
pub const LABEL_LAB_PREFIX: &str = "机构";
pub const LABEL_BADGE_PREFIX: &str = "工号";
pub const LABEL_HASH_PREFIX: &str = "链哈希";
pub const LABEL_VERIFIED_TAG: &str = "已验";
pub const LABEL_BROKEN_TAG: &str = "异常";
pub const LABEL_PRESENCE_UNIT: &str = "分贝";

pub fn copy_text(key: &str) -> &'static str {
    for &(entry_key, value) in UI_COPY_CATALOG {
        if entry_key == key {
            return value;
        }
    }
    ""
}
