pub const COPY_PANEL_TITLE: &str = "听力分级与助听器真耳验配台账";
pub const COPY_FILTER_ALL: &str = "全部频点";
pub const COPY_FILTER_PASSED: &str = "仅看达标";
pub const COPY_FILTER_EXCEEDED: &str = "仅看超差";
pub const COPY_COL_FREQ: &str = "测试频点";
pub const COPY_COL_REUG: &str = "原耳无助听增益";
pub const COPY_COL_REIG: &str = "实测插入增益";
pub const COPY_COL_DEVIATION: &str = "目标偏差";
pub const COPY_COL_VERDICT: &str = "验收结论";
pub const COPY_ACTION_APPROVE: &str = "签认验配放行";
pub const COPY_ACTION_RETEST: &str = "标记复测微调";
pub const COPY_ACTION_EXPORT_CSV: &str = "导出验配报告";
pub const COPY_LABEL_CHECKSUM: &str = "台账校验摘要";
pub const COPY_EMPTY_ROWS: &str = "当前筛选条件下无真耳验配记录";
pub const COPY_DEFAULT_SESSION_CODE: &str = "未命名接诊档案";
pub const COPY_DEFAULT_GRADE_LABEL: &str = "待评定听力分级";
pub const COPY_EMPTY_CHECKSUM: &str = "待生成校验摘要";
pub const COPY_STATUS_ALL_PASSED: &str = "全频点验配达标";
pub const COPY_STATUS_HAS_EXCEEDED: &str = "存在超差频点待调";
pub const COPY_STATUS_NO_DATA: &str = "暂无真耳实测数据";
pub const COPY_KPI_TOTAL: &str = "测试频点总数";
pub const COPY_KPI_PASSED: &str = "达标频点数";
pub const COPY_KPI_EXCEEDED: &str = "超差待调数";
pub const COPY_KPI_MAX_DEV: &str = "最大目标偏差";
pub const COPY_CHART_TITLE: &str = "真耳目标偏差频点分布";
pub const COPY_CHART_ZERO_REF: &str = "零偏差基准";
pub const COPY_SECTION_LEDGER: &str = "真耳验配频点明细台账";
pub const COPY_VERDICT_PASS: &str = "达标放行";
pub const COPY_VERDICT_EXCEEDED: &str = "超差待调";
pub const COPY_UNIT_HZ: &str = "赫兹";
pub const COPY_UNIT_DB: &str = "分贝";
pub const COPY_UNIT_COUNT: &str = "项";
pub const COPY_FILTER_SHOWN_PREFIX: &str = "当前显示";
pub const COPY_GRADE_NORMAL_KW: &str = "正常";
pub const COPY_GRADE_MILD_KW: &str = "轻度";
pub const COPY_GRADE_MODERATE_KW: &str = "中度";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", COPY_PANEL_TITLE),
    ("filter_all", COPY_FILTER_ALL),
    ("filter_passed", COPY_FILTER_PASSED),
    ("filter_exceeded", COPY_FILTER_EXCEEDED),
    ("col_freq", COPY_COL_FREQ),
    ("col_reug", COPY_COL_REUG),
    ("col_reig", COPY_COL_REIG),
    ("col_deviation", COPY_COL_DEVIATION),
    ("col_verdict", COPY_COL_VERDICT),
    ("action_approve", COPY_ACTION_APPROVE),
    ("action_retest", COPY_ACTION_RETEST),
    ("action_export_csv", COPY_ACTION_EXPORT_CSV),
    ("label_checksum", COPY_LABEL_CHECKSUM),
    ("empty_rows", COPY_EMPTY_ROWS),
    ("default_session_code", COPY_DEFAULT_SESSION_CODE),
    ("default_grade_label", COPY_DEFAULT_GRADE_LABEL),
    ("empty_checksum", COPY_EMPTY_CHECKSUM),
    ("status_all_passed", COPY_STATUS_ALL_PASSED),
    ("status_has_exceeded", COPY_STATUS_HAS_EXCEEDED),
    ("status_no_data", COPY_STATUS_NO_DATA),
    ("kpi_total", COPY_KPI_TOTAL),
    ("kpi_passed", COPY_KPI_PASSED),
    ("kpi_exceeded", COPY_KPI_EXCEEDED),
    ("kpi_max_dev", COPY_KPI_MAX_DEV),
    ("chart_title", COPY_CHART_TITLE),
    ("chart_zero_ref", COPY_CHART_ZERO_REF),
    ("section_ledger", COPY_SECTION_LEDGER),
    ("verdict_pass", COPY_VERDICT_PASS),
    ("verdict_exceeded", COPY_VERDICT_EXCEEDED),
    ("unit_hz", COPY_UNIT_HZ),
    ("unit_db", COPY_UNIT_DB),
    ("unit_count", COPY_UNIT_COUNT),
    ("filter_shown_prefix", COPY_FILTER_SHOWN_PREFIX),
];
