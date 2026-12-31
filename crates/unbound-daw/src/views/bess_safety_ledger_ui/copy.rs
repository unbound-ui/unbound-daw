pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "储能热失控安全处置审计台账"),
    ("filter_all", "全部安全事件"),
    ("filter_cooling", "加强液冷及以上"),
    ("filter_isolate", "簇级断开隔离及以上"),
    ("filter_suppression", "仅看消防联动"),
    ("col_time", "告警时间"),
    ("col_rack", "电池簇号"),
    ("col_temp", "峰值温度"),
    ("col_action", "处置措施"),
    ("col_status", "签认状态"),
    ("action_confirm", "确认执行处置"),
    ("action_close", "复核闭环归档"),
    ("action_export", "导出审计台账"),
    ("label_checksum", "台账校验摘要"),
    ("empty_rows", "当前筛选条件下无安全处置记录"),
];

pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM: &str = "暖模拟";
pub const COPY_THEME_HC: &str = "高对比";

pub const COPY_STATION_PREFIX: &str = "储能电站名称";
pub const COPY_STATION_EMPTY: &str = "未指定储能电站";

pub const COPY_KPI_TOTAL: &str = "台账安全事件总数";
pub const COPY_KPI_SUPPRESSION: &str = "消防联动触发项";
pub const COPY_KPI_ISOLATE: &str = "簇级隔离及以上";
pub const COPY_KPI_CHECKSUM: &str = "台账校验完整性";

pub const COPY_UNIT_COUNT: &str = "条";
pub const COPY_SECTION_LEDGER: &str = "热失控安全处置审计明细";
pub const COPY_SECTION_DIST: &str = "处置措施分级分布";
pub const COPY_SECTION_ACTION: &str = "值班签认与闭环操作";
pub const COPY_SECTION_AUDIT: &str = "哈希链校验与图元预算";

pub const COPY_DIST_NORMAL: &str = "持续监测";
pub const COPY_DIST_COOLING: &str = "加强液冷";
pub const COPY_DIST_ISOLATE: &str = "簇级断开隔离";
pub const COPY_DIST_SUPPRESSION: &str = "触发消防联动";

pub const COPY_CHECKSUM_READY: &str = "摘要已锁定";
pub const COPY_CHECKSUM_EMPTY: &str = "待计算摘要";
pub const COPY_SELECTED_PREFIX: &str = "当前选中事件";
pub const COPY_SELECTED_NONE: &str = "未选中安全事件";
pub const COPY_ACTION_HINT_SUPPRESSION: &str =
    "存在消防联动级热失控事件，请优先确认泄压隔离与消防闭环";
pub const COPY_ACTION_HINT_OK: &str = "当前电池簇热管理与防爆泄压监测处于受控状态";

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
