pub const UI_COPY_CATALOG: [(&str, &str); 8] = [
    ("panel_title", "轨旁通过声学监控"),
    ("doppler_track", "多普勒解调轨迹"),
    ("impact_series", "车轮踏面擦伤冲击"),
    ("corrugation_spec", "钢轨波磨波长谱"),
    ("speed_label", "列车速度"),
    ("peak_label", "峰值声压"),
    ("crest_label", "波峰因数"),
    ("status_normal", "运行正常"),
];

pub fn copy_text(key: &str) -> &'static str {
    for &(entry_key, entry_val) in &UI_COPY_CATALOG {
        if entry_key == key {
            return entry_val;
        }
    }
    ""
}
