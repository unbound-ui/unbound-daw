pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("title", "桥梁长期服役安全评估台账"),
    ("subtitle", "汇总构件健康等级、断丝累计量与处置闭环状态"),
    ("col_member", "构件编号"),
    ("col_kind", "构件类型"),
    ("col_breaks", "累计断丝"),
    ("col_b_value", "风险斜率"),
    ("col_grade", "技术状况等级"),
    ("col_status", "处置状态"),
    ("status_scheduled", "已排期"),
    ("status_progress", "处置中"),
    ("status_closed", "已核销"),
    ("status_deferred", "待复核"),
    ("col_health", "健康评分"),
    ("col_margin", "安全裕度"),
    ("filter_all", "全部构件"),
    ("filter_alerts", "仅看预警"),
    ("filter_high_risk", "高危构件"),
    ("filter_closed", "已核销项"),
    ("action_dispatch", "派发巡检"),
    ("action_verify", "复核核销"),
    ("action_export", "导出台账"),
    ("kpi_total_members", "受控构件总数"),
    ("kpi_open_alerts", "未闭环预警"),
    ("kpi_mean_health", "综合健康均分"),
    ("kpi_wire_breaks", "累计断丝总数"),
    ("grade_one", "一类完好"),
    ("grade_two", "二类良好"),
    ("grade_three", "三类关注"),
    ("grade_four", "四类较差"),
    ("grade_five", "五类危桥"),
    ("kind_stay_cable", "斜拉索"),
    ("kind_main_girder", "主梁"),
    ("kind_pylon", "索塔"),
    ("kind_anchorage", "锚固区"),
    ("kind_deck_slab", "桥面板"),
    ("badge_safe", "服役受控"),
    ("badge_alert", "存在预警"),
    ("label_checksum", "台账校验摘要"),
    ("empty_hint", "当前筛选条件下暂无桥梁构件安全台账记录"),
    ("unit_items", "处"),
    ("unit_wires", "丝"),
    ("unit_points", "分"),
    ("footer_selected", "当前选中构件"),
    ("footer_none_selected", "未选择"),
    ("footer_budget", "图元占用"),
    ("budget_ok", "预算受控"),
    ("budget_over", "超出预算"),
];

pub fn lookup_copy(key: &str) -> &'static str {
    for &(k, v) in UI_COPY_CATALOG {
        if k == key {
            return v;
        }
    }
    ""
}
