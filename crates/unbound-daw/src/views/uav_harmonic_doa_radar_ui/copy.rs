pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "低空多旋翼谐波与方位角雷达"),
    ("tab_doa_radar", "极坐标方位角雷达"),
    ("tab_bpf_comb", "旋翼谐波梳状谱"),
    ("metric_bpf", "检出基频"),
    ("metric_comb_snr", "梳状信噪比"),
    ("metric_azimuth", "目标方位角"),
    ("metric_range", "估算距离"),
    ("metric_harmonics", "匹配谐波阶数"),
    ("badge_alert", "检出低空多旋翼入侵"),
    ("badge_clear", "空域声学环境平稳"),
    ("label_north", "正北方向"),
    ("empty_radar", "当前暂无低空无人机声学阵列数据"),
];

pub fn copy_text(key: &str) -> &'static str {
    for &(entry_key, entry_val) in UI_COPY_CATALOG {
        if entry_key == key {
            return entry_val;
        }
    }
    ""
}
