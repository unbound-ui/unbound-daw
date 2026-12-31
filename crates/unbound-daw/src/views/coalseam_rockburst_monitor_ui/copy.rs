pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "煤矿工作面微震地压冲击前兆监测"),
    ("tab_spectrum", "煤岩破裂频谱分布"),
    ("tab_energy_trend", "能量指数与斜率趋势"),
    ("metric_b_value", "微震斜率指标"),
    ("metric_energy_index", "能量指数指标"),
    ("metric_event_rate", "小时微震频次"),
    ("metric_sta_lta", "短长窗比峰值"),
    ("grade_none", "无冲击危险"),
    ("grade_weak", "弱冲击危险"),
    ("grade_moderate", "中等冲击危险"),
    ("grade_strong", "强冲击危险"),
    ("badge_triggered", "检出微震破裂触发"),
    ("badge_nominal", "工作面矿压平稳"),
    ("empty_telemetry", "当前暂无井下微震检波器实时数据"),
];

pub fn copy_text(key: &str) -> &'static str {
    for &(entry_key, entry_val) in UI_COPY_CATALOG {
        if entry_key == key {
            return entry_val;
        }
    }
    ""
}
