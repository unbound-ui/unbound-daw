pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "超导磁体失超声发射监测台"),
    ("tab_sector_map", "线圈扇区事件热点图"),
    ("tab_ae_spectrum", "声发射与沸腾能谱"),
    ("metric_felicity", "费利西蒂比值"),
    ("metric_current", "当前励磁电流"),
    ("metric_boiling_floor", "液氦沸腾底噪"),
    ("metric_burst_count", "块内突波计数"),
    ("risk_nominal", "低温运行平稳"),
    ("risk_watch", "锻炼励磁关注"),
    ("risk_warning", "失超前兆预警"),
    ("risk_dump", "快速泄能告警"),
    ("badge_boiling", "检出膜态沸腾"),
    ("badge_quiet", "沸腾背景稳定"),
    ("empty_telemetry", "当前暂无超导磁体声发射数据"),
];

pub fn copy_text(key: &str) -> &'static str {
    for &(entry_key, entry_val) in UI_COPY_CATALOG {
        if entry_key == key {
            return entry_val;
        }
    }
    ""
}
