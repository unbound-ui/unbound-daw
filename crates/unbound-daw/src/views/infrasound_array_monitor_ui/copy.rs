pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("title", "次声与地震台阵监测"),
    ("subtitle", "慢度反方位角雷达与实时触发遥测"),
    ("metric_stalta", "短长时窗比值"),
    ("metric_coherence", "阵元相干度"),
    ("metric_azimuth", "反方位角"),
    ("metric_slowness", "慢度"),
    ("metric_velocity", "视速度"),
    ("metric_aperture", "台阵孔径"),
    ("status_online", "阵元在线"),
    ("status_wind_noise", "风噪降级"),
    ("status_cal_expired", "校准过期"),
    ("status_offline", "阵元离线"),
    ("trigger_active", "正在触发事件"),
    ("trigger_idle", "监测平稳"),
    ("empty_station", "当前未选定监测台站"),
];

pub const COPY_MODE_RADAR: &str = "慢度雷达";
pub const COPY_MODE_ENERGY: &str = "波形能量";
pub const COPY_MODE_HEALTH: &str = "阵元健康";
pub const COPY_ACTION_RESET: &str = "复位检测器";
pub const COPY_ACTION_NEXT: &str = "切换台站";
pub const COPY_STATION_PREFIX: &str = "当前台站";
pub const COPY_ONLINE_PREFIX: &str = "在线阵元";
pub const COPY_DROPPED_PREFIX: &str = "丢弃触发";
pub const COPY_UNIT_DEG: &str = "度";
pub const COPY_UNIT_SLOWNESS: &str = "秒/千米";
pub const COPY_UNIT_VELOCITY: &str = "千米/秒";
pub const COPY_UNIT_METER: &str = "米";
pub const COPY_UNIT_RATIO: &str = "倍";
pub const COPY_UNIT_COUNT: &str = "次";
pub const COPY_UNIT_PERCENT: &str = "%";
pub const COPY_UNIT_NONE: &str = "—";
pub const COPY_CARDINAL_N: &str = "北";
pub const COPY_CARDINAL_E: &str = "东";
pub const COPY_CARDINAL_S: &str = "南";
pub const COPY_CARDINAL_W: &str = "西";
pub const COPY_RADAR_CENTER_TITLE: &str = "慢度反方位角极坐标雷达";
pub const COPY_ENERGY_PANEL_TITLE: &str = "短长时窗能量包络与触发门限";
pub const COPY_HEALTH_PANEL_TITLE: &str = "台阵阵元运行状态与风噪诊断";
pub const COPY_THRESHOLD_LABEL: &str = "触发门限";
pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM: &str = "暖模拟";
pub const COPY_THEME_HC: &str = "高对比";
pub const COPY_SIDE_PANEL_TITLE: &str = "实时遥测摘要";
pub const COPY_ARRAY_APERTURE_DEFAULT: &str = "1200";
pub const COPY_RING_INNER: &str = "0.2";
pub const COPY_RING_MID: &str = "0.4";
pub const COPY_RING_OUTER: &str = "0.6";
pub const COPY_EMPTY_HINT: &str = "请切换台站或等待监测数据接入";
pub const COPY_STATUS_TITLE: &str = "阵元状态分布";
pub const COPY_DETECTOR_STATE: &str = "检测器状态";

pub fn copy_value(key: &str) -> &'static str {
    for (k, v) in UI_COPY_CATALOG {
        if *k == key {
            return v;
        }
    }
    ""
}
