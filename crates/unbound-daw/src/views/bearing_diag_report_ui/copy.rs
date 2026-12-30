pub const COPY_PANEL_TITLE: &str = "轴承故障报告与预测性维护工单";
pub const COPY_SECTION_ISO: &str = "ISO 20816 烈度分区概览";
pub const COPY_SECTION_MATCHES: &str = "特征频率命中清单";
pub const COPY_SECTION_WORKORDERS: &str = "建议检修工单";
pub const COPY_ZONE_A: &str = "A 区良好";
pub const COPY_ZONE_B: &str = "B 区可接受";
pub const COPY_ZONE_C: &str = "C 区预警";
pub const COPY_ZONE_D: &str = "D 区危险";
pub const COPY_ACTION_EXPORT_CSV: &str = "导出诊断报表";
pub const COPY_EMPTY_MATCHES: &str = "当前未检出轴承特征频率异常";

pub const COPY_COL_ASSET: &str = "资产编号";
pub const COPY_COL_FAULT: &str = "故障特征";
pub const COPY_COL_HARMONIC: &str = "谐波阶次";
pub const COPY_COL_EXPECTED_HZ: &str = "理论频率";
pub const COPY_COL_OBSERVED_HZ: &str = "实测频率";
pub const COPY_COL_ERROR_PCT: &str = "频率偏差";
pub const COPY_TREND_TITLE: &str = "退化趋势评估";
pub const COPY_TREND_STABLE: &str = "当前运行平稳，无逼近限值趋势";
pub const COPY_TREND_URGENT: &str = "建议立即安排停机检修并复核包络谱";
pub const COPY_TREND_WATCH: &str = "建议缩短巡检周期并跟踪谐波幅值";
pub const COPY_UNIT_COUNT: &str = "台";
pub const COPY_UNIT_HZ: &str = "Hz";
pub const COPY_DEFAULT_ASSET: &str = "未指定监测资产";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", COPY_PANEL_TITLE),
    ("section_iso", COPY_SECTION_ISO),
    ("section_matches", COPY_SECTION_MATCHES),
    ("section_workorders", COPY_SECTION_WORKORDERS),
    ("zone_a", COPY_ZONE_A),
    ("zone_b", COPY_ZONE_B),
    ("zone_c", COPY_ZONE_C),
    ("zone_d", COPY_ZONE_D),
    ("action_export_csv", COPY_ACTION_EXPORT_CSV),
    ("empty_matches", COPY_EMPTY_MATCHES),
    ("col_asset", COPY_COL_ASSET),
    ("col_fault", COPY_COL_FAULT),
    ("col_harmonic", COPY_COL_HARMONIC),
    ("col_expected_hz", COPY_COL_EXPECTED_HZ),
    ("col_observed_hz", COPY_COL_OBSERVED_HZ),
    ("col_error_pct", COPY_COL_ERROR_PCT),
    ("trend_title", COPY_TREND_TITLE),
    ("trend_stable", COPY_TREND_STABLE),
    ("trend_urgent", COPY_TREND_URGENT),
    ("trend_watch", COPY_TREND_WATCH),
];

#[must_use]
pub fn copy_value(key: &str) -> &'static str {
    for &(entry_key, entry_val) in UI_COPY_CATALOG {
        if entry_key == key {
            return entry_val;
        }
    }
    ""
}
