pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "电驱声品质评估与合规台账"),
    ("panel_subtitle", "纯电动总成心理声学限值核验与试车签认记录"),
    ("filter_all", "全部工况"),
    ("filter_passed", "仅看合格"),
    ("filter_failed", "仅看越限"),
    ("col_run_id", "记录编号"),
    ("col_condition", "试车工况"),
    ("col_loudness", "总响度"),
    ("col_sharpness", "尖锐度"),
    ("col_tonality", "纯音突显比"),
    ("col_indicator", "合规裕度条"),
    ("col_grade", "评估评级"),
    ("col_status", "核验结论"),
    ("action_approve", "复核放行"),
    ("action_retest", "退回复测"),
    ("action_export_csv", "导出验收报表"),
    ("label_checksum", "台账校验摘要"),
    ("empty_rows", "当前筛选条件下无声品质试车记录"),
    ("kpi_total_runs", "可见工况记录"),
    ("kpi_exceeded_runs", "越限预警条数"),
    ("kpi_avg_loudness", "平均总响度"),
    ("kpi_peak_sharpness", "峰值尖锐度"),
    ("badge_pass", "达标合格"),
    ("badge_fail", "指标越限"),
    ("unit_items", "条"),
    ("unit_sone", "宋"),
    ("unit_acum", "阿库姆"),
    ("unit_db", "分贝"),
    ("footer_selected", "已选记录"),
    ("footer_none_selected", "未选择"),
    ("footer_budget_label", "图元占用"),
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
