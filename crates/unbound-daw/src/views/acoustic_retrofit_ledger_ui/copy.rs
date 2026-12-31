pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("title", "建筑声学合规审查与改造方案对比台账"),
    ("standard_section", "厅堂声学标准达标矩阵"),
    ("compare_section", "改造前后倍频程混响对比"),
    ("ledger_section", "吸声改造材料面积与造价明细"),
    ("status_pass", "全部达标"),
    ("status_marginal", "临界需微调"),
    ("status_fail", "超出目标包络"),
    ("total_area", "改造总面积"),
    ("total_budget", "估算总造价"),
    ("export_ledger", "导出声学改造台账"),
    ("empty_patches", "当前尚未添加吸声改造方案条目"),
];

pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM: &str = "暖模拟";
pub const COPY_THEME_HC: &str = "高对比";

pub const COPY_KPI_BASE_RT60: &str = "改造前中频混响";
pub const COPY_KPI_PROJ_RT60: &str = "改造后中频混响";
pub const COPY_KPI_STI: &str = "语音传输指数变化";

pub const COPY_UNIT_SEC: &str = "秒";
pub const COPY_UNIT_SQM: &str = "平方米";
pub const COPY_UNIT_CNY: &str = "元";

pub const COPY_LEGEND_BASE: &str = "改造前实测";
pub const COPY_LEGEND_PROJ: &str = "改造后预测";
pub const COPY_LEGEND_TARGET: &str = "标准目标包络";

pub const COPY_COL_ID: &str = "编号";
pub const COPY_COL_SURFACE: &str = "改造区域";
pub const COPY_COL_MATERIAL: &str = "吸声材料";
pub const COPY_COL_AREA: &str = "面积";
pub const COPY_COL_SUBTOTAL: &str = "造价小计";

pub const COPY_MATRIX_BAND: &str = "指标频段";
pub const COPY_MATRIX_TARGET: &str = "目标范围";
pub const COPY_MATRIX_PROJECTED: &str = "改造预测";
pub const COPY_MATRIX_GRADE: &str = "合规判定";
pub const COPY_MATRIX_STI: &str = "语音传输指数";

pub const COPY_GRADE_PASS_SHORT: &str = "达标";
pub const COPY_GRADE_MARGINAL_SHORT: &str = "临界";
pub const COPY_GRADE_FAIL_SHORT: &str = "超标";

pub const COPY_FOOTER_ROWS: &str = "渲染台账";
pub const COPY_FOOTER_STANDARD: &str = "执行标准";
pub const COPY_FOOTER_FORMULA: &str = "预测公式";
pub const COPY_FOOTER_BUDGET_OK: &str = "图元预算正常";

pub const OCTAVE_BAND_LABELS_ZH: [&str; 6] = [
    "125 赫兹",
    "250 赫兹",
    "500 赫兹",
    "1000 赫兹",
    "2000 赫兹",
    "4000 赫兹",
];

pub fn copy_value(key: &str) -> &'static str {
    UI_COPY_CATALOG
        .iter()
        .find_map(|(k, v)| if *k == key { Some(*v) } else { None })
        .unwrap_or("")
}
