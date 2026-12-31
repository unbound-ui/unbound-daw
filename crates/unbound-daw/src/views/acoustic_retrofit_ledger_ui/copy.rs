pub const COPY_TITLE: &str = "建筑声学合规审查与改造方案对比台账";
pub const COPY_STANDARD_SECTION: &str = "厅堂声学标准达标矩阵";
pub const COPY_COMPARE_SECTION: &str = "改造前后倍频程混响对比";
pub const COPY_LEDGER_SECTION: &str = "吸声改造材料面积与造价明细";
pub const COPY_STATUS_PASS: &str = "全部达标";
pub const COPY_STATUS_MARGINAL: &str = "临界需微调";
pub const COPY_STATUS_FAIL: &str = "超出目标包络";
pub const COPY_TOTAL_AREA: &str = "改造总面积";
pub const COPY_TOTAL_BUDGET: &str = "估算总造价";
pub const COPY_EXPORT_LEDGER: &str = "导出声学改造台账";
pub const COPY_EMPTY_PATCHES: &str = "当前尚未添加吸声改造方案条目";

pub const COPY_DEFAULT_PROJECT: &str = "未命名厅堂改造工程";
pub const COPY_DEFAULT_STANDARD: &str = "演艺厅堂混响标准";
pub const COPY_DEFAULT_FORMULA: &str = "赛宾与艾润综合模型";

pub const COPY_COL_BAND: &str = "倍频程";
pub const COPY_COL_BASELINE: &str = "改造前";
pub const COPY_COL_PROJECTED: &str = "改造后";
pub const COPY_COL_ENVELOPE: &str = "目标包络";
pub const COPY_COL_STATUS: &str = "合规状态";

pub const COPY_LEGEND_BASELINE: &str = "改造前混响";
pub const COPY_LEGEND_PROJECTED: &str = "改造后混响";
pub const COPY_LEGEND_ENVELOPE: &str = "达标包络";
pub const COPY_STI_LABEL: &str = "语音传输指数";

pub const COPY_LEDGER_COL_ID: &str = "编号";
pub const COPY_LEDGER_COL_SURFACE: &str = "改造部位";
pub const COPY_LEDGER_COL_MATERIAL: &str = "吸声材料";
pub const COPY_LEDGER_COL_AREA: &str = "铺设面积";
pub const COPY_LEDGER_COL_SUBTOTAL: &str = "小计造价";
pub const COPY_LEDGER_COL_SHARE: &str = "面积占比";

pub const COPY_BADGE_PASS: &str = "达标";
pub const COPY_BADGE_MARGINAL: &str = "临界";
pub const COPY_BADGE_FAIL: &str = "超标";

pub const COPY_UNIT_SEC: &str = "秒";
pub const COPY_UNIT_SQM: &str = "平方米";
pub const COPY_UNIT_CNY: &str = "元";
pub const COPY_UNIT_ROW: &str = "项";
pub const COPY_UNIT_HZ: &str = "赫兹";

pub const OCTAVE_LABELS_ZH: [&str; 6] = ["125", "250", "500", "1000", "2000", "4000"];

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("title", COPY_TITLE),
    ("standard_section", COPY_STANDARD_SECTION),
    ("compare_section", COPY_COMPARE_SECTION),
    ("ledger_section", COPY_LEDGER_SECTION),
    ("status_pass", COPY_STATUS_PASS),
    ("status_marginal", COPY_STATUS_MARGINAL),
    ("status_fail", COPY_STATUS_FAIL),
    ("total_area", COPY_TOTAL_AREA),
    ("total_budget", COPY_TOTAL_BUDGET),
    ("export_ledger", COPY_EXPORT_LEDGER),
    ("empty_patches", COPY_EMPTY_PATCHES),
];
