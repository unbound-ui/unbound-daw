pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "长输管网双传感器互相关测漏定位仪"),
    ("tab_correlation", "互相关峰值曲线"),
    ("tab_pipeline_map", "复合管段漏点分布"),
    ("metric_tdoa", "实测到达时间差"),
    ("metric_wave_speed", "色散补偿有效波速"),
    ("metric_leak_distance", "距上游测点距离"),
    ("metric_uncertainty", "定位置信半宽"),
    ("metric_coherence", "频带相干系数"),
    ("metric_psr", "峰值旁瓣比"),
    ("badge_leak_alert", "检出明确泄漏相关峰"),
    ("badge_nominal", "管段声学背景平稳"),
    ("label_upstream", "上游测点"),
    ("label_downstream", "下游测点"),
    ("empty_correlator", "当前暂无双传感器互相关测漏采集数据"),
];

pub fn copy_text(key: &str) -> &'static str {
    for &(entry_key, entry_val) in UI_COPY_CATALOG {
        if entry_key == key {
            return entry_val;
        }
    }
    ""
}
