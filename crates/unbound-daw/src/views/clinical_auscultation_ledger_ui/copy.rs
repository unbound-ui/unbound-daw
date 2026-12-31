pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "临床心肺听诊评估与归档台账"),
    ("filter_all", "全部听诊点位"),
    ("filter_normal", "仅看正常参考"),
    ("filter_abnormal", "仅看异常复核"),
    ("col_site", "解剖听诊区"),
    ("col_murmur", "杂音能量比"),
    ("col_wheeze", "哮鸣音占比"),
    ("col_crackle", "湿啰音计数"),
    ("action_verify", "医师复核归档"),
    ("action_recapture", "退回重新采集"),
    ("action_export_csv", "导出临床报表"),
    ("label_checksum", "归档校验摘要"),
    ("empty_rows", "当前筛选条件下无临床听诊观测记录"),
];

pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM: &str = "暖模拟";
pub const COPY_THEME_HC: &str = "高对比";

pub const COPY_CASE_PREFIX: &str = "归档病例编号";
pub const COPY_CASE_EMPTY: &str = "未指定病例";
pub const COPY_CHECKSUM_EMPTY: &str = "待计算校验摘要";

pub const COPY_KPI_TOTAL_SITES: &str = "当前筛选点位数";
pub const COPY_KPI_REVIEW_QUEUE: &str = "待临床复核异常";
pub const COPY_KPI_PEAK_MURMUR: &str = "峰值杂音能量比";
pub const COPY_KPI_LUNG_SUMMARY: &str = "平均哮鸣与湿啰音";

pub const COPY_SECTION_LEDGER: &str = "听诊点位定量评估明细";
pub const COPY_SECTION_INSPECTOR: &str = "选中点位定量指标与复核";
pub const COPY_SECTION_DISTRIBUTION: &str = "本次听诊异常分级分布";
pub const COPY_SECTION_ACTIONS: &str = "临床复核与归档操作";

pub const COPY_COL_ID: &str = "编号";
pub const COPY_COL_SEVERITY: &str = "分级状态";

pub const COPY_UNIT_SITE: &str = "处";
pub const COPY_UNIT_BREATH: &str = "次每呼吸";
pub const COPY_STATUS_NOMINAL: &str = "全部正常参考";
pub const COPY_STATUS_NEED_REVIEW: &str = "需临床复核";
pub const COPY_NO_SELECTION: &str = "请从左侧台账选择听诊观测点位";
pub const COPY_DIST_NORMAL: &str = "正常参考";
pub const COPY_DIST_ABNORMAL: &str = "异常复核";
pub const COPY_THRESHOLD_REF: &str = "参考阈值";

pub const COPY_FOOTER_RENDERED: &str = "已渲染台账";
pub const COPY_FOOTER_BUDGET_OK: &str = "图元预算正常";

pub fn copy_value(key: &str) -> &'static str {
    UI_COPY_CATALOG
        .iter()
        .find_map(|(k, v)| if *k == key { Some(*v) } else { None })
        .unwrap_or("")
}
