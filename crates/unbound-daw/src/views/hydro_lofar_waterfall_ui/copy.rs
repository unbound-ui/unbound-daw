pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "水声低频窄带瀑布态势图"),
    ("tab_waterfall", "时频瀑布"),
    ("tab_tonals", "线谱特征标记"),
    ("metric_spl", "宽带接收级"),
    ("metric_snr", "信噪比估计"),
    ("metric_sound_speed", "当前声速"),
    ("metric_transients", "瞬态声学事件"),
    ("label_freq_cursor", "频率游标"),
    ("label_dynamic_range", "动态显示范围"),
    ("empty_waterfall", "当前暂无水听器瀑布数据"),
];

pub const COPY_ARRAY_PREFIX: &str = "阵列表记";
pub const COPY_UNIT_DBFS: &str = "分贝";
pub const COPY_UNIT_DB: &str = "分贝";
pub const COPY_UNIT_MS: &str = "米/秒";
pub const COPY_UNIT_EVENT: &str = "次";
pub const COPY_UNIT_HZ: &str = "赫兹";
pub const COPY_RANGE_LOW: &str = "底噪";
pub const COPY_RANGE_MID: &str = "中值";
pub const COPY_RANGE_HIGH: &str = "强谱";
pub const COPY_AXIS_FREQ: &str = "频率轴（赫兹）";
pub const COPY_AXIS_TIME: &str = "时间历程（新→旧）";
pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM: &str = "暖模拟";
pub const COPY_THEME_HC: &str = "高对比";
pub const COPY_CHANNEL_ONLINE: &str = "监测中";
pub const COPY_CHANNEL_IDLE: &str = "待机";
pub const COPY_NO_TONALS: &str = "暂无线谱特征标记";

pub fn copy_value(key: &str) -> &'static str {
    UI_COPY_CATALOG
        .iter()
        .find_map(|(k, v)| if *k == key { Some(*v) } else { None })
        .unwrap_or("")
}
