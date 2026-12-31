pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "超导磁体失超处置与审计台账"),
    ("filter_all", "全部处置记录"),
    ("filter_hold", "保流记录及以上"),
    ("filter_ramp_down", "缓降电流及以上"),
    ("filter_dump", "仅看快速泄能"),
    ("col_time", "时间戳"),
    ("col_sector", "线圈扇区"),
    ("col_current", "励磁电流"),
    ("col_action", "处置等级"),
    ("col_status", "签认状态"),
    ("action_confirm", "确认执行处置"),
    ("action_close", "核验闭环归档"),
    ("action_export", "导出审计台账"),
    ("label_checksum", "台账校验摘要"),
    ("empty_rows", "当前筛选条件下无失超处置记录"),
];

pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM: &str = "暖模拟";
pub const COPY_THEME_HC: &str = "高对比";

pub const COPY_FACILITY_PREFIX: &str = "超导装置编号";
pub const COPY_FACILITY_EMPTY: &str = "未指定磁体装置";

pub const COPY_KPI_TOTAL: &str = "台账处置总记录";
pub const COPY_KPI_DUMP: &str = "快速泄能触发项";
pub const COPY_KPI_RAMP: &str = "缓降电流及以上";
pub const COPY_KPI_CHECKSUM: &str = "台账校验完整性";

pub const COPY_UNIT_COUNT: &str = "条";
pub const COPY_SECTION_LEDGER: &str = "超导磁体失超处置明细";
pub const COPY_SECTION_DIST: &str = "处置等级分布概览";
pub const COPY_SECTION_ACTION: &str = "值守签认与归档操作";
pub const COPY_SECTION_AUDIT: &str = "确定性校验与图元预算";

pub const COPY_DIST_NORMAL: &str = "常态监测";
pub const COPY_DIST_HOLD: &str = "保流观察";
pub const COPY_DIST_RAMP: &str = "缓降电流";
pub const COPY_DIST_DUMP: &str = "快速泄能";

pub const COPY_CHECKSUM_READY: &str = "摘要已锁定";
pub const COPY_CHECKSUM_EMPTY: &str = "待计算摘要";
pub const COPY_SELECTED_PREFIX: &str = "当前选中记录";
pub const COPY_SELECTED_NONE: &str = "未选中处置条目";
pub const COPY_ACTION_HINT_DUMP: &str = "存在快速泄能高危失超事件，请优先确认泄能回路与签认归档";
pub const COPY_ACTION_HINT_OK: &str = "当前超导磁体励磁与保护回路处于受控状态";

pub const COPY_FOOTER_RENDERED: &str = "已渲染明细行";
pub const COPY_FOOTER_BUDGET_OK: &str = "图元预算受控";
pub const COPY_FOOTER_BUDGET_OVER: &str = "图元预算超限";
pub const COPY_COMBINED_LIMIT: &str = "联合预算上限";

pub fn copy_value(key: &str) -> &'static str {
    for (k, v) in UI_COPY_CATALOG {
        if *k == key {
            return v;
        }
    }
    ""
}
