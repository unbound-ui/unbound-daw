pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "燃烧室安全工况包线与预警台账"),
    ("filter_all", "全部运行工况"),
    ("filter_watch", "前兆关注及以上"),
    ("filter_runback", "减负荷调优及以上"),
    ("filter_trip", "仅看紧急跳机"),
    ("col_condition", "运行工况"),
    ("col_load_equiv", "负荷与当量比"),
    ("col_pressure", "脉动压力"),
    ("col_rayleigh", "瑞利指数"),
    ("col_grade", "保护分级"),
    ("action_pilot_tune", "调整值班燃料"),
    ("action_runback", "确认减负荷回退"),
    ("action_export_csv", "导出包线台账"),
    ("label_checksum", "台账校验摘要"),
    ("empty_rows", "当前筛选条件下无燃烧室工况包线记录"),
    ("summary_total", "工况总数"),
    ("summary_watch", "前兆关注"),
    ("summary_runback", "减负荷调优"),
    ("summary_trip", "紧急跳机"),
    ("badge_trip_required", "需紧急跳机"),
    ("badge_selected", "当前选中"),
    ("label_budget", "图元预算"),
    ("label_visible_rows", "当前展示"),
    ("label_standard", "执行规范"),
    ("label_campaign", "试车批次"),
];

pub fn copy_text(key: &str) -> &'static str {
    for (entry_key, entry_val) in UI_COPY_CATALOG {
        if *entry_key == key {
            return entry_val;
        }
    }
    ""
}
