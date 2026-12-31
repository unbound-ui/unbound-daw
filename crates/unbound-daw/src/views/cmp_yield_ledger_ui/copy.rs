pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "晶圆抛光良率与微划伤处置台账"),
    ("filter_all", "全部晶圆记录"),
    ("filter_rework", "返工与留置"),
    ("filter_hold", "光学复检留置"),
    ("filter_scrap", "仅看报废隔离"),
    ("col_wafer", "晶圆编号"),
    ("col_scratch", "微划伤数"),
    ("col_delta", "端点偏差"),
    ("col_semi_state", "设备运行分类"),
    ("col_disposition", "处置状态"),
    ("disp_pass", "合格放行"),
    ("disp_rework", "返工抛光"),
    ("disp_hold", "光学复检留置"),
    ("disp_scrap", "报废隔离"),
    ("semi_productive", "生产运行"),
    ("semi_standby", "待机等待"),
    ("semi_engineering", "工程试验"),
    ("semi_scheduled_down", "计划停机"),
    ("semi_unscheduled_down", "非计划停机"),
    ("semi_non_scheduled", "非排产停机"),
    ("checksum_ok", "台账校验一致"),
    ("checksum_err", "台账校验异常"),
    ("empty_rows", "当前筛选条件下无晶圆良率处置记录"),
];

pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM: &str = "暖模拟";
pub const COPY_THEME_HC: &str = "高对比";

pub const COPY_LOT_PREFIX: &str = "批次机台";
pub const COPY_LOT_EMPTY: &str = "未指定抛光批次";

pub const COPY_KPI_TOTAL_WAFERS: &str = "晶圆总片数";
pub const COPY_KPI_YIELD_RATE: &str = "批次合格良率";
pub const COPY_KPI_SCRATCH_HOLD: &str = "划伤复检待办";
pub const COPY_KPI_AUDIT_STATE: &str = "台账审计状态";

pub const COPY_UNIT_WAFER: &str = "片";
pub const COPY_UNIT_COUNT: &str = "次";
pub const COPY_UNIT_MS: &str = "毫秒";

pub const COPY_SECTION_LEDGER: &str = "微划伤复检与晶圆处置明细";
pub const COPY_SECTION_SEMI_BAR: &str = "设备可靠性停机分类占比";
pub const COPY_SECTION_DELTA_DIST: &str = "抛光端点偏差分布概览";
pub const COPY_SECTION_SUMMARY: &str = "处置状态汇总与审计指纹";

pub const COPY_BUCKET_EARLY: &str = "偏早触发";
pub const COPY_BUCKET_NOMINAL: &str = "正常窗口";
pub const COPY_BUCKET_OVERPOLISH: &str = "轻度过抛";
pub const COPY_BUCKET_ABORT: &str = "超限异常";

pub const COPY_AUDIT_DESC_OK: &str = "确定性指纹校验通过，批次记录完整可溯源";
pub const COPY_AUDIT_DESC_ERR: &str = "检测到台账指纹偏差，请立即复核微划伤工单";

pub const COPY_FOOTER_RENDERED: &str = "已渲染明细行";
pub const COPY_FOOTER_BUDGET_OK: &str = "图元预算正常";
pub const COPY_FOOTER_BUDGET_OVER: &str = "图元预算超限";
pub const COPY_COMBINED_LIMIT_LABEL: &str = "双视图联合上限";

pub fn copy_value(key: &str) -> &'static str {
    for (k, v) in UI_COPY_CATALOG {
        if *k == key {
            return v;
        }
    }
    ""
}
