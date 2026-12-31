pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "回转窑异常处置与检修台账"),
    ("filter_all", "全部处置记录"),
    ("filter_trim", "空燃比调优及以上"),
    ("filter_patch", "计划补砖及以上"),
    ("filter_cooldown", "仅看紧急停窑"),
    ("col_time", "时间戳"),
    ("col_zone", "窑体区段"),
    ("col_category", "异常类别"),
    ("col_action", "处置等级"),
    ("col_status", "签认状态"),
    ("action_approve", "批准执行处置"),
    ("action_close", "确认闭环归档"),
    ("action_export", "导出检修台账"),
    ("label_checksum", "台账校验摘要"),
    ("empty_rows", "当前筛选条件下无异常处置记录"),
];

pub const COPY_PANEL_TITLE: &str = "回转窑异常处置与检修台账";
pub const COPY_FILTER_ALL: &str = "全部处置记录";
pub const COPY_FILTER_TRIM: &str = "空燃比调优及以上";
pub const COPY_FILTER_PATCH: &str = "计划补砖及以上";
pub const COPY_FILTER_COOLDOWN: &str = "仅看紧急停窑";
pub const COPY_COL_TIME: &str = "时间戳";
pub const COPY_COL_ZONE: &str = "窑体区段";
pub const COPY_COL_CATEGORY: &str = "异常类别";
pub const COPY_COL_ACTION: &str = "处置等级";
pub const COPY_COL_STATUS: &str = "签认状态";
pub const COPY_ACTION_APPROVE: &str = "批准执行处置";
pub const COPY_ACTION_CLOSE: &str = "确认闭环归档";
pub const COPY_ACTION_EXPORT: &str = "导出检修台账";
pub const COPY_LABEL_CHECKSUM: &str = "台账校验摘要";
pub const COPY_EMPTY_ROWS: &str = "当前筛选条件下无异常处置记录";

pub const COPY_KPI_TOTAL: &str = "处置记录总数";
pub const COPY_KPI_TRIM: &str = "空燃比调优";
pub const COPY_KPI_PATCH: &str = "计划补砖";
pub const COPY_KPI_COOLDOWN: &str = "紧急停窑";

pub const COPY_ACTION_NOMINAL: &str = "常规巡检";
pub const COPY_ACTION_TRIM: &str = "空燃比调优";
pub const COPY_ACTION_PATCH: &str = "计划补砖";
pub const COPY_ACTION_COOLDOWN: &str = "紧急停窑";

pub const COPY_CATEGORY_FLAME: &str = "火焰声压漂移";
pub const COPY_CATEGORY_COATING: &str = "窑皮局部脱落";
pub const COPY_CATEGORY_RINGING: &str = "结圈阻流共振";
pub const COPY_CATEGORY_BRICK: &str = "耐火砖剥落红窑";

pub const COPY_STATUS_PENDING: &str = "待班长签认";
pub const COPY_STATUS_APPROVED: &str = "已批准执行";
pub const COPY_STATUS_CLOSED: &str = "已闭环归档";
pub const COPY_STATUS_URGENT: &str = "紧急联锁待确认";

pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM: &str = "暖色模拟";
pub const COPY_THEME_HIGH_CONTRAST: &str = "高对比度";

pub const COPY_UNIT_PREFIX: &str = "回转窑机组：";
pub const COPY_SELECTED_PREFIX: &str = "已选台账编号：";
pub const COPY_NO_SELECTION: &str = "未选中处置记录";
pub const COPY_CHECKSUM_PENDING: &str = "待校验";
pub const COPY_UNIT_RECORD: &str = "条";
pub const COPY_FOOTER_SHOWN_PREFIX: &str = "显示 ";
pub const COPY_FOOTER_OF_PREFIX: &str = " / 共 ";
pub const COPY_FOOTER_BUDGET_PREFIX: &str = "图元预算：";
pub const COPY_EMPTY_HINT: &str = "可切换筛选条件或等待回转窑燃烧与窑皮声学监测回传新记录";
pub const COPY_COOLDOWN_TAG: &str = "停窑";

pub fn lookup_copy(key: &str) -> &'static str {
    for (entry_key, entry_val) in UI_COPY_CATALOG {
        if *entry_key == key {
            return entry_val;
        }
    }
    COPY_PANEL_TITLE
}
