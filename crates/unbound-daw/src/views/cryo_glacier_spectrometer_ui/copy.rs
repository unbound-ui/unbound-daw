pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "冰川崩解与冰下水文地震声学监测仪"),
    ("tab_spectrogram", "冰冻圈时频瀑布图"),
    ("tab_velocity_profile", "冰层冻土波速剖面"),
    ("metric_sta_lta", "短长窗比峰值"),
    ("metric_centroid", "谱质心频率"),
    ("metric_flatness", "震颤谱平坦度"),
    ("metric_ice_temp", "冰体与冻土温度"),
    ("badge_icequake", "检出冰裂脉冲"),
    ("badge_calving", "检出冰川崩解"),
    ("badge_tremor", "检出冰下水道震颤"),
    ("badge_nominal", "极地监测背景平稳"),
    ("empty_spectrogram", "当前暂无冰川地震声学实时采集数据"),
    ("empty_strata", "当前暂无冰层与冻土波速分层数据"),
    ("legend_low", "弱能"),
    ("legend_high", "强能"),
    ("legend_events", "事件标尺"),
    ("axis_time", "时间窗口"),
    ("axis_freq", "频率分层"),
    ("section_strata", "纵波波速分层剖面"),
    ("section_events", "活跃事件叠加"),
    ("label_station", "当前台站"),
    ("label_sector", "监测区域"),
    ("unit_hz", "赫兹"),
    ("unit_celsius", "摄氏度"),
    ("unit_speed", "米每秒"),
];

pub fn copy_text(key: &str) -> &'static str {
    for &(entry_key, entry_val) in UI_COPY_CATALOG {
        if entry_key == key {
            return entry_val;
        }
    }
    ""
}
