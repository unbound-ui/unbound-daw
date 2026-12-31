pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "航空器噪声适航合规台账"),
    ("filter_all", "全部测点"),
    ("filter_lateral", "边线全推力"),
    ("filter_flyover", "起飞飞越"),
    ("filter_approach", "进近着陆"),
    ("action_approve", "签认通过"),
    ("action_retest", "退回复测"),
    ("action_export_report", "导出适航报表"),
    ("label_cumulative_margin", "累计适航裕度"),
    ("label_checksum", "台账校验摘要"),
    ("badge_compliant", "适航达标"),
    ("badge_exceeded", "噪声超限"),
    ("empty_runs", "当前筛选条件下无适航试飞记录"),
    ("kpi_required_margin", "达标要求裕度"),
    ("kpi_visible_runs", "当前可见测点"),
    ("kpi_exceeded_runs", "超限预警条数"),
    ("kpi_overall_verdict", "适航审定结论"),
    ("col_run_id", "编号"),
    ("col_reg_code", "注册号"),
    ("col_point_type", "测点类型"),
    ("col_measured", "实测值"),
    ("col_limit", "限值"),
    ("col_margin", "裕度"),
    ("col_verdict", "审定结论"),
    ("col_audit", "签认状态"),
    ("footer_selected", "已选记录"),
    ("footer_none_selected", "未选择"),
    ("footer_budget_label", "图元占用"),
    ("unit_epndb", "等效感觉分贝"),
    ("unit_items", "条"),
    ("status_within_budget", "预算受控"),
    ("status_over_budget", "超出预算"),
];

pub fn lookup_copy(key: &str) -> &'static str {
    for &(k, v) in UI_COPY_CATALOG {
        if k == key {
            return v;
        }
    }
    ""
}
